-- The relay is asked about several topics in one request, so a device makes
-- one however many topics it has open.

drop function public.sync_operations(text, jsonb);
drop function public.store_operations(text, jsonb);

-- `operations` maps each topic to the operations to keep of it; what is held
-- already stays as it is.
create function public.store_operations(operations jsonb) returns void
language sql
security definer
set search_path = ''
as $$
    insert into public.operations (topic, log, seq, header, body)
    select given.key,
           operation->>'log',
           (operation->>'seq')::bigint,
           decode(operation->>'header', 'base64'),
           decode(operation->>'body', 'base64')
    from jsonb_each(store_operations.operations) as given,
         jsonb_array_elements(given.value) as operation
    on conflict do nothing;
$$;

-- `ours` maps each topic asked about to its map from log to height. For
-- each, the highest sequence number held of each of its logs, and the first
-- 1000 operations above ours, by log then sequence number; logs missing from
-- ours come whole. Asked again from where they end until none are left.
create function public.sync_operations(ours jsonb) returns jsonb
language sql
stable
security definer
set search_path = ''
as $$
    select coalesce(jsonb_object_agg(asked.key, jsonb_build_object(
        'heights', coalesce((
            select jsonb_object_agg(held.log, held.height)
            from (
                select o.log, max(o.seq) as height
                from public.operations o
                where o.topic = asked.key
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
                where o.topic = asked.key
                  and o.seq > coalesce((asked.value->>o.log)::bigint, -1)
                order by o.log, o.seq
                limit 1000
            ) above
        ), '[]'::jsonb)
    )), '{}'::jsonb)
    from jsonb_each(sync_operations.ours) as asked;
$$;

revoke all on function public.store_operations(jsonb) from public;
revoke all on function public.sync_operations(jsonb) from public;
grant execute on function public.store_operations(jsonb) to anon, authenticated;
grant execute on function public.sync_operations(jsonb) to anon, authenticated;
