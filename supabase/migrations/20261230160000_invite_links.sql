-- A tool's invite link: a code, which stands for the tool here and nowhere
-- else. Its author gives it another code to have the link that went around
-- lead nowhere, on the web and in the app alike.

create table public.invite_links (
    -- The device that made the tool, as its genesis says. Taken from the
    -- session, not checked against the genesis: a row somebody else wrote
    -- for the tool is under their own key, where nobody who has the tool
    -- looks for it, and whoever opens its code compares `author` with the
    -- genesis of `bundle`.
    author text not null check (author ~ '^[0-9a-f]{64}$'),
    tool_id text not null check (tool_id ~ '^[0-9a-f]{64}$'),
    -- 122 random bits, as a version 4 UUID has.
    code text not null unique default replace(gen_random_uuid()::text, '-', '')
        check (code ~ '^[0-9a-f]{32}$'),
    -- What whoever is invited installs: a version the author published.
    bundle text not null check (bundle ~ '^[0-9a-f]{64}$'),
    primary key (author, tool_id)
);

-- Reached only through the functions below, so that nobody lists the codes.
alter table public.invite_links enable row level security;
revoke all on public.invite_links from public, anon, authenticated, service_role;

-- `{ author, bundle }`, or null for a code that is no tool's, or not any more.
create function public.open_invite_link(code text) returns jsonb
language sql
stable
security definer
set search_path = ''
as $$
    select jsonb_build_object('author', l.author, 'bundle', l.bundle)
    from public.invite_links l
    where l.code = open_invite_link.code;
$$;

-- For everyone who has the tool to invite others, not only its author. Null
-- while its author has published no link.
create function public.invite_code_of(author text, tool_id text) returns text
language sql
stable
security definer
set search_path = ''
as $$
    select l.code
    from public.invite_links l
    where l.author = invite_code_of.author
      and l.tool_id = invite_code_of.tool_id;
$$;

-- The code of the caller's own tool, which stays the same from one version to
-- the next. A caller who did not sign in with a p2panda key has no
-- `signed_in_key`, and is refused as `author` can't be null.
create function public.publish_invite_link(tool_id text, bundle text) returns text
language sql
security definer
set search_path = ''
as $$
    insert into public.invite_links as l (author, tool_id, bundle)
    values (
        public.signed_in_key(),
        publish_invite_link.tool_id,
        publish_invite_link.bundle
    )
    on conflict (author, tool_id) do update set bundle = excluded.bundle
    returning l.code;
$$;

-- Gives the caller's own tool a new code. The one before leads nowhere.
create function public.reset_invite_link(tool_id text, bundle text) returns text
language sql
security definer
set search_path = ''
as $$
    insert into public.invite_links as l (author, tool_id, bundle)
    values (
        public.signed_in_key(),
        reset_invite_link.tool_id,
        reset_invite_link.bundle
    )
    on conflict (author, tool_id) do update
        set code = excluded.code, bundle = excluded.bundle
    returning l.code;
$$;

revoke all on function public.open_invite_link(text) from public;
revoke all on function public.invite_code_of(text, text) from public;
revoke all on function public.publish_invite_link(text, text) from public, anon;
revoke all on function public.reset_invite_link(text, text) from public, anon;
grant execute on function public.open_invite_link(text) to anon, authenticated;
grant execute on function public.invite_code_of(text, text) to anon, authenticated;
grant execute on function public.publish_invite_link(text, text) to authenticated;
grant execute on function public.reset_invite_link(text, text) to authenticated;
