-- Newer Supabase projects give the API's roles nothing on new tables, while
-- older and local ones give everything. From here on they all give nothing,
-- so a grant that is missing shows in the tests.
alter default privileges for role postgres in schema public
    revoke all on tables from anon, authenticated, service_role;
alter default privileges for role postgres in schema public
    revoke all on sequences from anon, authenticated, service_role;
alter default privileges for role postgres in schema public
    revoke all on functions from anon, authenticated, service_role;

revoke all on public.operations, public.logs, public.push_tokens, public.push_subscriptions
    from anon, authenticated, service_role;
revoke all on sequence public.log_changes from anon, authenticated, service_role;

grant select, insert on public.operations to service_role;
grant select, insert, update on public.logs to service_role;
grant usage on sequence public.log_changes to service_role;
grant select on public.push_subscriptions to service_role;
grant select, delete on public.push_tokens to service_role;

grant select, insert, update, delete on public.push_tokens to authenticated;
grant select, insert, delete on public.push_subscriptions to authenticated;
