-- What an invite link is for is named by its tool's network, and no longer by
-- the tool's id: that one is in the tool's address, which pages of other
-- domains see, and must lead nobody to its invite code.

drop function public.invite_code_of(text, text);
drop function public.publish_invite_link(text, text);
drop function public.reset_invite_link(text, text);

-- A tool's id was its network's until now, so the links there are stay good.
alter table public.invite_links rename column tool_id to network_id;

-- For everyone who has the tool to invite others, not only its author. Null
-- while its author has published no link.
create function public.invite_code_of(author text, network_id text) returns text
language sql
stable
security definer
set search_path = ''
as $$
    select l.code
    from public.invite_links l
    where l.author = invite_code_of.author
      and l.network_id = invite_code_of.network_id;
$$;

-- The code of the caller's own tool, which stays the same from one version to
-- the next. A caller who did not sign in with a p2panda key has no
-- `signed_in_key`, and is refused as `author` can't be null.
create function public.publish_invite_link(network_id text, bundle text) returns text
language sql
security definer
set search_path = ''
as $$
    insert into public.invite_links as l (author, network_id, bundle)
    values (
        public.signed_in_key(),
        publish_invite_link.network_id,
        publish_invite_link.bundle
    )
    on conflict (author, network_id) do update set bundle = excluded.bundle
    returning l.code;
$$;

-- Gives the caller's own tool a new code. The one before leads nowhere.
create function public.reset_invite_link(network_id text, bundle text) returns text
language sql
security definer
set search_path = ''
as $$
    insert into public.invite_links as l (author, network_id, bundle)
    values (
        public.signed_in_key(),
        reset_invite_link.network_id,
        reset_invite_link.bundle
    )
    on conflict (author, network_id) do update
        set code = excluded.code, bundle = excluded.bundle
    returning l.code;
$$;

revoke all on function public.invite_code_of(text, text) from public;
revoke all on function public.publish_invite_link(text, text) from public, anon;
revoke all on function public.reset_invite_link(text, text) from public, anon;
grant execute on function public.invite_code_of(text, text) to anon, authenticated;
grant execute on function public.publish_invite_link(text, text) to authenticated;
grant execute on function public.reset_invite_link(text, text) to authenticated;
