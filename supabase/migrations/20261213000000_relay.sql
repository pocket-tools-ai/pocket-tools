-- The relay: storage of every topic's logs and of blobs, so devices that are
-- never online together still catch up. What it checks before keeping
-- anything, later migrations and the Edge Functions add; every device still
-- checks what it takes in.

create table public.operations (
    topic text not null,
    log text not null,
    seq bigint not null,
    header bytea not null,
    body bytea,
    primary key (topic, log, seq)
);

-- Kept as operations are stored, so a device that asks while nothing changes
-- costs a look at its topics' logs, not at their operations.
create table public.logs (
    topic text not null,
    log text not null,
    -- The highest sequence number held of it.
    height bigint not null,
    primary key (topic, log)
);

-- Reached only through the functions below.
alter table public.operations enable row level security;
alter table public.logs enable row level security;

-- Postgres wraps base64 every 76 characters.
create function public.base64(bytes bytea) returns text
language sql immutable
set search_path = ''
as $$ select replace(encode(bytes, 'base64'), E'\n', '') $$;

-- `operations` maps each topic to the operations to keep of it, so a device
-- makes one request however many topics it has open; what is held already
-- stays as it is.
create function public.store_operations(operations jsonb) returns void
language sql
security definer
set search_path = ''
as $$
    with given as (
        select of_topic.key as topic,
               operation->>'log' as log,
               (operation->>'seq')::bigint as seq,
               decode(operation->>'header', 'base64') as header,
               decode(operation->>'body', 'base64') as body
        from jsonb_each(store_operations.operations) as of_topic,
             jsonb_array_elements(of_topic.value) as operation
    ), kept as (
        insert into public.operations (topic, log, seq, header, body)
        select topic, log, seq, header, body from given
        on conflict do nothing
    )
    insert into public.logs as held (topic, log, height)
    select topic, log, max(seq) from given group by topic, log
    -- Two devices storing the same logs at once take them in the same order.
    order by topic, log
    on conflict (topic, log) do update
        set height = greatest(held.height, excluded.height);
$$;

-- `ours` maps each topic asked about to the device's map from log to height.
-- The answer has only the topics held otherwise than that, and for each:
-- `differing`, the height of each log held to another height than the
-- device's, null for a log the device has and the relay does not; and
-- `operations`, the first 1000 above the device's heights, by log then
-- sequence number, logs the device did not name whole. Asked again from where
-- they end until none are left.
create function public.sync_operations(ours jsonb) returns jsonb
language sql
stable
security definer
set search_path = ''
as $$
    select coalesce(
        jsonb_object_agg(asked.key, jsonb_build_object(
            'differing', answer.differing,
            'operations', answer.operations
        )) filter (
            where answer.differing <> '{}'::jsonb or answer.operations <> '[]'::jsonb
        ),
        '{}'::jsonb
    )
    from jsonb_each(sync_operations.ours) as asked,
    lateral (
        select coalesce((
            select jsonb_object_agg(coalesce(held.log, sent.key), held.height)
            from (
                select l.log, l.height from public.logs l where l.topic = asked.key
            ) held
            full join jsonb_each_text(asked.value) as sent on sent.key = held.log
            where held.height is distinct from sent.value::bigint
        ), '{}'::jsonb) as differing,
        coalesce((
            select jsonb_agg(jsonb_build_object(
                'log', above.log,
                'seq', above.seq,
                'header', public.base64(above.header),
                'body', public.base64(above.body)
            ) order by above.log, above.seq)
            from (
                select o.log, o.seq, o.header, o.body
                from public.logs l
                join public.operations o
                  on o.topic = l.topic
                 and o.log = l.log
                 and o.seq > coalesce((asked.value->>l.log)::bigint, -1)
                where l.topic = asked.key
                  and l.height > coalesce((asked.value->>l.log)::bigint, -1)
                order by o.log, o.seq
                limit 1000
            ) above
        ), '[]'::jsonb) as operations
    ) as answer;
$$;

revoke all on function public.store_operations(jsonb) from public;
revoke all on function public.sync_operations(jsonb) from public;
grant execute on function public.store_operations(jsonb) to anon, authenticated;
grant execute on function public.sync_operations(jsonb) to anon, authenticated;

-- Blobs, named by their BLAKE3 hash and kept in their verified streaming
-- (BAO) encoding: 16 MiB of data and its tree. Anyone reads them; nobody
-- replaces or removes one.
insert into storage.buckets (id, name, public, file_size_limit)
values ('blobs', 'blobs', true, 17 * 1024 * 1024)
on conflict (id) do nothing;

create policy "anyone adds a blob"
on storage.objects for insert
to anon, authenticated
with check (bucket_id = 'blobs');
