-- The relay keeps only operations the store-operations Edge Function has
-- verified as their author's own, each at the place its header names, and
-- every log without gaps, so a log's height counts only what is there.
-- Devices store through that function; only its key reaches this one.

drop function public.store_operations(jsonb);

-- `operations` lists each operation as
-- `{ topic, log, seq, header, body }`, its log and sequence number read
-- from its verified header. A place held already stays as it is. An
-- operation that is not the next of its log, counting those before it in
-- the same call, refuses the whole call with SQLSTATE `EBGAP` and, in its
-- detail, `{ topic, log, seq, next }`.
create function public.store_operations(operations jsonb) returns void
language plpgsql
set search_path = ''
as $$
declare
    given record;
    next_seq bigint;
begin
    for given in
        select operation->>'topic' as topic,
               operation->>'log' as log,
               (operation->>'seq')::bigint as seq,
               decode(operation->>'header', 'base64') as header,
               decode(operation->>'body', 'base64') as body
        from jsonb_array_elements(store_operations.operations) as operation
        -- Two calls storing the same logs at once lock them in the same
        -- order.
        order by 1, 2, 3
    loop
        perform pg_advisory_xact_lock(hashtextextended(given.topic || ' ' || given.log, 0));
        select held.height + 1 into next_seq
        from public.logs held
        where held.topic = given.topic and held.log = given.log;
        next_seq := coalesce(next_seq, 0);
        continue when given.seq < next_seq;
        if given.seq > next_seq then
            raise exception 'operation % of log % of topic % is not the next one, %',
                given.seq, given.log, given.topic, next_seq
                using errcode = 'EBGAP',
                      detail = jsonb_build_object(
                          'topic', given.topic,
                          'log', given.log,
                          'seq', given.seq,
                          'next', next_seq
                      )::text;
        end if;
        insert into public.operations (topic, log, seq, header, body)
        values (given.topic, given.log, given.seq, given.header, given.body);
        insert into public.logs (topic, log, height)
        values (given.topic, given.log, given.seq)
        on conflict (topic, log) do update set height = excluded.height;
    end loop;
end;
$$;

-- Supabase grants every new function in `public` to anon and authenticated
-- by default.
revoke all on function public.store_operations(jsonb) from public, anon, authenticated;
grant execute on function public.store_operations(jsonb) to service_role;
