-- The relay: storage of every topic's logs and of blobs, so devices that are
-- never online together still catch up. It keeps only operations the
-- store-operations Edge Function has verified as their author's own, each at
-- the place its header names and linked to the one before it, so a log it
-- holds is a chain without gaps or forks. Blobs arrive only through the
-- store-blob Edge Function, which checks each against its name. Every device
-- still checks what it takes in.

create table public.operations (
    topic text not null,
    log text not null,
    seq bigint not null,
    hash bytea not null,
    header bytea not null,
    body bytea,
    primary key (topic, log, seq)
);

-- Every change to a log is numbered, so a device asks only what changed
-- since it last asked.
create sequence public.log_changes;

-- Kept as operations are stored, so a device that asks while nothing changes
-- costs a look at its topics' logs, not at their operations.
create table public.logs (
    topic text not null,
    log text not null,
    -- The highest sequence number held of it.
    height bigint not null,
    changed bigint not null default nextval('public.log_changes'),
    primary key (topic, log)
);

create index logs_changed on public.logs (topic, changed);

-- Reached only through the functions below.
alter table public.operations enable row level security;
alter table public.logs enable row level security;

-- Postgres wraps base64 every 76 characters.
create function public.base64(bytes bytea) returns text
language sql immutable
set search_path = ''
as $$ select replace(encode(bytes, 'base64'), E'\n', '') $$;

-- `operations` lists each operation as
-- `{ topic, log, seq, hash, backlink, header, body }`, all read from its
-- verified header by the store-operations Edge Function: `hash` and
-- `backlink` in hex, `backlink` null for the first of a log. A place held
-- already stays as it is. A log whose operation is not the next one, or is
-- not linked to the one held before it, is refused from there on, and the
-- rest is kept. Gives each refusal as
-- `{ topic, log, reason: 'not-next', seq, next }` or
-- `{ topic, log, reason: 'not-linked', seq }`.
create function public.store_operations(operations jsonb) returns jsonb
language plpgsql
set search_path = ''
as $$
declare
    given record;
    next_seq bigint;
    held_before bytea;
    locked_topic text;
    refused_log text;
    refused jsonb := '[]'::jsonb;
begin
    for given in
        select operation->>'topic' as topic,
               operation->>'log' as log,
               (operation->>'seq')::bigint as seq,
               decode(operation->>'hash', 'hex') as hash,
               decode(operation->>'backlink', 'hex') as backlink,
               decode(operation->>'header', 'base64') as header,
               decode(operation->>'body', 'base64') as body
        from jsonb_array_elements(store_operations.operations) as operation
        -- Two calls storing the same topics at once lock them in the same
        -- order.
        order by 1, 2, 3
    loop
        -- Held until the call commits: a topic's changes are numbered in
        -- the order they commit, so whoever read up to a number missed none
        -- below it.
        if locked_topic is distinct from given.topic then
            perform pg_advisory_xact_lock(hashtextextended(given.topic, 0));
            locked_topic := given.topic;
        end if;
        continue when refused_log = given.topic || ' ' || given.log;
        select held.height + 1 into next_seq
        from public.logs held
        where held.topic = given.topic and held.log = given.log;
        next_seq := coalesce(next_seq, 0);
        continue when given.seq < next_seq;
        if given.seq > next_seq then
            refused := refused || jsonb_build_object(
                'topic', given.topic,
                'log', given.log,
                'reason', 'not-next',
                'seq', given.seq,
                'next', next_seq
            );
            refused_log := given.topic || ' ' || given.log;
            continue;
        end if;
        if given.seq > 0 then
            select held.hash into held_before
            from public.operations held
            where held.topic = given.topic
              and held.log = given.log
              and held.seq = given.seq - 1;
            if given.backlink is distinct from held_before then
                refused := refused || jsonb_build_object(
                    'topic', given.topic,
                    'log', given.log,
                    'reason', 'not-linked',
                    'seq', given.seq
                );
                refused_log := given.topic || ' ' || given.log;
                continue;
            end if;
        end if;
        insert into public.operations (topic, log, seq, hash, header, body)
        values (given.topic, given.log, given.seq, given.hash, given.header, given.body);
        insert into public.logs (topic, log, height)
        values (given.topic, given.log, given.seq)
        on conflict (topic, log) do update
            set height = excluded.height,
                changed = nextval('public.log_changes');
    end loop;
    return refused;
end;
$$;

-- `since` maps each topic asked about to the last change of it the device
-- has seen, 0 for none. The answer has only the topics changed since, each
-- as `{ heights, last }`: the height of every log changed since, and the
-- last change among them.
create function public.changed_logs(since jsonb) returns jsonb
language sql
stable
security definer
set search_path = ''
as $$
    select coalesce(jsonb_object_agg(asked.key, changes.changes), '{}'::jsonb)
    from jsonb_each_text(changed_logs.since) as asked
    cross join lateral (
        select jsonb_build_object(
            'heights', jsonb_object_agg(l.log, l.height),
            'last', max(l.changed)
        ) as changes
        from public.logs l
        where l.topic = asked.key and l.changed > asked.value::bigint
        having count(*) > 0
    ) as changes;
$$;

-- `above` maps each topic to the logs wanted of it, each to the height the
-- device holds, null for none. The answer maps each topic to its first
-- 1000 operations above those heights, by log then sequence number, as
-- `{ header, body }`. Asked again from where they end until none are left.
create function public.operations_above(above jsonb) returns jsonb
language sql
stable
security definer
set search_path = ''
as $$
    select coalesce(jsonb_object_agg(first.topic, first.operations), '{}'::jsonb)
    from (
        select above_heights.topic,
               jsonb_agg(jsonb_build_object(
                   'header', public.base64(above_heights.header),
                   'body', public.base64(above_heights.body)
               ) order by above_heights.log, above_heights.seq) as operations
        from (
            select o.topic, o.log, o.seq, o.header, o.body
            from jsonb_each(operations_above.above) as asked
            cross join lateral jsonb_each_text(asked.value) as held
            join public.operations o
              on o.topic = asked.key
             and o.log = held.key
             and o.seq > coalesce(held.value::bigint, -1)
            order by o.topic, o.log, o.seq
            limit 1000
        ) as above_heights
        group by above_heights.topic
    ) as first;
$$;

-- Supabase grants every new function in `public` to anon and authenticated
-- by default; only the Edge Function's key stores.
revoke all on function public.store_operations(jsonb) from public, anon, authenticated;
grant execute on function public.store_operations(jsonb) to service_role;
revoke all on function public.changed_logs(jsonb) from public;
revoke all on function public.operations_above(jsonb) from public;
grant execute on function public.changed_logs(jsonb) to anon, authenticated;
grant execute on function public.operations_above(jsonb) to anon, authenticated;

-- Blobs, named by their BLAKE3 hash and kept in their verified streaming
-- (BAO) encoding: 16 MiB of data and its tree. Anyone reads them; only the
-- store-blob Edge Function adds one, and nobody replaces or removes one.
insert into storage.buckets (id, name, public, file_size_limit)
values ('blobs', 'blobs', true, 17 * 1024 * 1024);
