-- The relay: dumb storage of every topic's logs and of blobs, so devices that
-- are never online together still catch up. It checks nothing; every device
-- checks what it takes in.

create table public.operations (
    topic text not null,
    log text not null,
    seq bigint not null,
    header bytea not null,
    body bytea,
    primary key (topic, log, seq)
);

-- Reached only through the functions below.
alter table public.operations enable row level security;

-- Postgres wraps base64 every 76 characters.
create function public.base64(bytes bytea) returns text
language sql immutable
set search_path = ''
as $$ select replace(encode(bytes, 'base64'), E'\n', '') $$;

-- Keeps the operations; what is held already stays as it is.
create function public.store_operations(topic text, operations jsonb) returns void
language sql
security definer
set search_path = ''
as $$
    insert into public.operations (topic, log, seq, header, body)
    select store_operations.topic,
           operation->>'log',
           (operation->>'seq')::bigint,
           decode(operation->>'header', 'base64'),
           decode(operation->>'body', 'base64')
    from jsonb_array_elements(store_operations.operations) as operation
    on conflict do nothing;
$$;

-- The highest sequence number held of each of the topic's logs, and the first
-- 1000 operations above `ours` (a map from log to height), by log then
-- sequence number; logs missing from `ours` come whole. Asked again from
-- where they end until none are left.
create function public.sync_operations(topic text, ours jsonb) returns jsonb
language sql
stable
security definer
set search_path = ''
as $$
    select jsonb_build_object(
        'heights', coalesce((
            select jsonb_object_agg(held.log, held.height)
            from (
                select o.log, max(o.seq) as height
                from public.operations o
                where o.topic = sync_operations.topic
                group by o.log
            ) held
        ), '{}'::jsonb),
        'operations', coalesce((
            select jsonb_agg(jsonb_build_object(
                'log', above.log,
                'seq', above.seq,
                'header', public.base64(above.header),
                'body', public.base64(above.body)
            ) order by above.log, above.seq)
            from (
                select o.log, o.seq, o.header, o.body
                from public.operations o
                where o.topic = sync_operations.topic
                  and o.seq > coalesce((sync_operations.ours->>o.log)::bigint, -1)
                order by o.log, o.seq
                limit 1000
            ) above
        ), '[]'::jsonb)
    );
$$;

revoke all on function public.store_operations(text, jsonb) from public;
revoke all on function public.sync_operations(text, jsonb) from public;
grant execute on function public.store_operations(text, jsonb) to anon, authenticated;
grant execute on function public.sync_operations(text, jsonb) to anon, authenticated;

-- Blobs, named by their BLAKE3 hash and kept in their verified streaming
-- (BAO) encoding: 16 MiB of data and its tree. Anyone reads them; anyone adds
-- one, but nobody replaces or removes it.
insert into storage.buckets (id, name, public, file_size_limit)
values ('blobs', 'blobs', true, 17 * 1024 * 1024)
on conflict (id) do nothing;

create policy "anyone adds a blob"
on storage.objects for insert
to anon, authenticated
with check (bucket_id = 'blobs');
