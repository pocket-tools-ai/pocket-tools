-- Push notifications: each device's FCM token, and the topics it follows in
-- each network, so that the store-operations Edge Function can wake every
-- other device of a topic when it stores an operation it did not hold. A
-- device signs in with its p2panda key (Sign in with Solana) and writes only
-- its own rows; the function reads them all with the service key.

-- The p2panda key `user_id` signed in with, in hex as the relay writes keys,
-- or null for none. Read from the user's Web3 identity, which only Supabase
-- Auth writes: `user_metadata` the user may change.
create function public.key_of_user(user_id uuid) returns text
language plpgsql
stable
security definer
set search_path = ''
as $$
declare
    alphabet constant text := '123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz';
    address text;
    digit int;
    n numeric := 0;
    hex text := '';
begin
    select substr(i.provider_id, length('web3:solana:') + 1) into address
    from auth.identities i
    where i.user_id = key_of_user.user_id
      and i.provider = 'web3'
      and i.provider_id like 'web3:solana:%'
    limit 1;
    if address is null then
        return null;
    end if;
    for position in 1..length(address) loop
        digit := strpos(alphabet, substr(address, position, 1)) - 1;
        if digit < 0 then
            return null;
        end if;
        n := n * 58 + digit;
    end loop;
    -- An ed25519 key is 32 bytes.
    for byte in 1..32 loop
        hex := lpad(to_hex(mod(n, 256)::int), 2, '0') || hex;
        n := div(n, 256);
    end loop;
    if n <> 0 then
        return null;
    end if;
    return hex;
end;
$$;

revoke all on function public.key_of_user(uuid) from public, anon, authenticated;
grant execute on function public.key_of_user(uuid) to service_role;

-- The p2panda key the session signed in with.
create function public.signed_in_key() returns text
language sql
stable
security definer
set search_path = ''
as $$
    select public.key_of_user(auth.uid());
$$;

revoke all on function public.signed_in_key() from public, anon;
grant execute on function public.signed_in_key() to authenticated;

-- One row per key: a key is one device, so a new token replaces the old.
create table public.push_tokens (
    public_key text primary key check (public_key ~ '^[0-9a-f]{64}$'),
    fcm_token text not null check (length(fcm_token) between 1 and 4096),
    updated_at timestamptz not null default now()
);

-- The topics a key wants pushes for, per network: a topic's ID is only
-- unique within its tool's network.
create table public.push_subscriptions (
    network_id text not null check (network_id ~ '^[0-9a-f]{64}$'),
    topic_id text not null check (topic_id ~ '^[0-9a-f]{64}$'),
    public_key text not null check (public_key ~ '^[0-9a-f]{64}$'),
    primary key (network_id, topic_id, public_key)
);

create index push_subscriptions_of_key on public.push_subscriptions (public_key);

-- A token is as fresh as its last registration, which may replace it.
create function public.push_token_updated() returns trigger
language plpgsql
set search_path = ''
as $$
begin
    new.updated_at := now();
    return new;
end;
$$;

create trigger push_token_updated before update on public.push_tokens
    for each row execute function public.push_token_updated();

alter table public.push_tokens enable row level security;
alter table public.push_subscriptions enable row level security;

create policy "a key keeps its own token" on public.push_tokens
    for all to authenticated
    using (public_key = (select public.signed_in_key()))
    with check (public_key = (select public.signed_in_key()));

create policy "a key keeps its own subscriptions" on public.push_subscriptions
    for all to authenticated
    using (public_key = (select public.signed_in_key()))
    with check (public_key = (select public.signed_in_key()));

grant select, insert, update, delete on public.push_tokens to authenticated;
grant select, insert, delete on public.push_subscriptions to authenticated;

-- Replaces everything the key follows with `followed`, a JSON object of
-- each network to the topic IDs followed in it, all in hex: what a device
-- follows now, in every tool it has, whatever it followed before, in tools
-- it no longer has too. As the caller, so the policies above hold.
create function public.set_push_subscriptions(followed jsonb) returns void
language sql
set search_path = ''
as $$
    with now_followed as (
        select network.key as network_id, topic.value as topic_id
        from jsonb_each(set_push_subscriptions.followed) as network,
             jsonb_array_elements_text(network.value) as topic
    )
    delete from public.push_subscriptions s
    where s.public_key = public.signed_in_key()
      and not exists (
          select 1 from now_followed f
          where f.network_id = s.network_id and f.topic_id = s.topic_id
      );
    insert into public.push_subscriptions (network_id, topic_id, public_key)
    select network.key, topic.value, public.signed_in_key()
    from jsonb_each(set_push_subscriptions.followed) as network,
         jsonb_array_elements_text(network.value) as topic
    on conflict do nothing;
$$;

revoke all on function public.set_push_subscriptions(jsonb) from public, anon;
grant execute on function public.set_push_subscriptions(jsonb) to authenticated;

-- Who to push for `stored`, the operations store-operations just stored in
-- `network` for `uploader`, each `{ topic, log, seq, hash }` as
-- `store_operations` gives them: for each, every subscriber of its topic with
-- a token, but its author (the key before the dot of `log`) and the key that
-- uploaded it, which a device may do for someone else's operations it holds.
-- Only the Edge Function asks.
create function public.push_targets(network text, uploader uuid, stored jsonb)
returns table (public_key text, fcm_token text, topic text, log text, seq bigint, hash text)
language sql
stable
set search_path = ''
as $$
    select s.public_key, t.fcm_token, o.topic, o.log, o.seq, o.hash
    from jsonb_to_recordset(push_targets.stored)
        as o (topic text, log text, seq bigint, hash text)
    join public.push_subscriptions s
      on s.network_id = push_targets.network
     and s.topic_id = o.topic
     and s.public_key <> split_part(o.log, '.', 1)
     and s.public_key is distinct from public.key_of_user(push_targets.uploader)
    join public.push_tokens t on t.public_key = s.public_key;
$$;

revoke all on function public.push_targets(text, uuid, jsonb) from public, anon, authenticated;
grant execute on function public.push_targets(text, uuid, jsonb) to service_role;

-- Drops a token FCM no longer knows, unless the key registered another since.
create function public.forget_push_token(key text, token text) returns void
language sql
set search_path = ''
as $$
    delete from public.push_tokens
    where public_key = forget_push_token.key and fcm_token = forget_push_token.token;
$$;

revoke all on function public.forget_push_token(text, text) from public, anon, authenticated;
grant execute on function public.forget_push_token(text, text) to service_role;

-- Same as before, but the answer also says what this call stored, so that
-- only operations the relay did not hold set off pushes: `{ refused, stored }`,
-- each stored one as `{ topic, log, seq, hash }`, `hash` in hex.
create or replace function public.store_operations(operations jsonb) returns jsonb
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
    stored jsonb := '[]'::jsonb;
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
        order by 1, 2, 3
    loop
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
        stored := stored || jsonb_build_object(
            'topic', given.topic,
            'log', given.log,
            'seq', given.seq,
            'hash', encode(given.hash, 'hex')
        );
    end loop;
    return jsonb_build_object('refused', refused, 'stored', stored);
end;
$$;
