-- A tool may have several authors, and all of them lead its invite link to the
-- versions they publish, and reset it. Its row stays under whoever made the
-- tool, which is where whoever has the tool looks for it.

-- Who may change the link. Whoever may says who else does: the relay does not
-- check it against the tool's operations.
alter table public.invite_links add column authors text[];
update public.invite_links set authors = array[author];
alter table public.invite_links
    alter column authors set not null,
    -- `array_to_string` leaves nulls out.
    add check (
        cardinality(authors) between 1 and 1000
        and array_position(authors, null) is null
        and array_to_string(authors, ',') ~ '^[0-9a-f]{64}(,[0-9a-f]{64})*$'
    );

drop function public.publish_invite_link(text, text);
drop function public.reset_invite_link(text, text);

-- The link's code, which stays the same from one version to the next. Only
-- whoever made the tool publishes its first link. Null for a caller who may
-- not change it, as one who did not sign in with a p2panda key, who has no
-- `signed_in_key`.
create function public.publish_invite_link(
    author text, network_id text, bundle text, authors text[]
) returns text
language sql
security definer
set search_path = ''
as $$
    insert into public.invite_links as l (author, network_id, bundle, authors)
    select
        publish_invite_link.author,
        publish_invite_link.network_id,
        publish_invite_link.bundle,
        publish_invite_link.authors
    where public.signed_in_key() = publish_invite_link.author
        or exists (
            select from public.invite_links held
            where held.author = publish_invite_link.author
                and held.network_id = publish_invite_link.network_id
        )
    on conflict (author, network_id) do update
        set bundle = excluded.bundle, authors = excluded.authors
        where public.signed_in_key() = any (l.authors)
    returning l.code;
$$;

-- Gives the tool a new code. The one before leads nowhere.
create function public.reset_invite_link(
    author text, network_id text, bundle text, authors text[]
) returns text
language sql
security definer
set search_path = ''
as $$
    insert into public.invite_links as l (author, network_id, bundle, authors)
    select
        reset_invite_link.author,
        reset_invite_link.network_id,
        reset_invite_link.bundle,
        reset_invite_link.authors
    where public.signed_in_key() = reset_invite_link.author
        or exists (
            select from public.invite_links held
            where held.author = reset_invite_link.author
                and held.network_id = reset_invite_link.network_id
        )
    on conflict (author, network_id) do update
        set code = excluded.code, bundle = excluded.bundle, authors = excluded.authors
        where public.signed_in_key() = any (l.authors)
    returning l.code;
$$;

revoke all on function public.publish_invite_link(text, text, text, text[]) from public, anon;
revoke all on function public.reset_invite_link(text, text, text, text[]) from public, anon;
grant execute on function public.publish_invite_link(text, text, text, text[]) to authenticated;
grant execute on function public.reset_invite_link(text, text, text, text[]) to authenticated;
