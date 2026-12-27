-- The agent gateway's: who pays for the models, and what each account has
-- spent. Nothing here is the relay's, nor does the relay use it. Only the
-- agent-gateway Edge Function reads or writes it, with the service key.

create table public.plan_purchases (
    store text not null check (store in ('app-store', 'google-play')),
    -- The App Store's original transaction id, or Google Play's purchase token.
    purchase_id text not null check (length(purchase_id) between 1 and 4096),
    account text not null,
    is_test boolean not null,
    -- Weeks are counted from it: it stays as first seen, whatever a renewal says.
    started_at timestamptz not null,
    expires_at timestamptz not null,
    renews boolean not null,
    on_trial boolean not null,
    checked_at timestamptz not null default now(),
    primary key (store, purchase_id)
);

create index plan_purchases_of_account on public.plan_purchases (account, expires_at);

-- A coding call is charged the most it may cost before it is made, and what it
-- did cost once that is known: one cut off by surprise stays charged. A talk is
-- charged nothing until it is over.
create table public.model_charges (
    id uuid primary key default gen_random_uuid(),
    account text not null,
    credits bigint not null check (credits >= 0),
    settled boolean not null default false,
    made_at timestamptz not null default now(),
    talk_id text unique,
    talk_asked_about_at timestamptz
);

create index model_charges_of_account on public.model_charges (account, made_at);

alter table public.plan_purchases enable row level security;
alter table public.model_charges enable row level security;
revoke all on public.plan_purchases, public.model_charges from anon, authenticated;
grant select, insert, update, delete on public.plan_purchases, public.model_charges to service_role;

-- False if the purchase is another account's: a copied one takes no plan away.
create function public.keep_plan_purchase(
    store text,
    purchase_id text,
    account text,
    is_test boolean,
    started_at timestamptz,
    expires_at timestamptz,
    renews boolean,
    on_trial boolean
) returns boolean
language plpgsql
set search_path = ''
as $$
begin
    delete from public.model_charges charge
    where charge.account = keep_plan_purchase.account
      and charge.made_at < now() - interval '60 days';
    insert into public.plan_purchases as held
        (store, purchase_id, account, is_test, started_at, expires_at, renews, on_trial)
    values (
        keep_plan_purchase.store,
        keep_plan_purchase.purchase_id,
        keep_plan_purchase.account,
        keep_plan_purchase.is_test,
        keep_plan_purchase.started_at,
        keep_plan_purchase.expires_at,
        keep_plan_purchase.renews,
        keep_plan_purchase.on_trial
    )
    on conflict on constraint plan_purchases_pkey do update
        set expires_at = excluded.expires_at,
            renews = excluded.renews,
            on_trial = excluded.on_trial,
            checked_at = now()
        where held.account = excluded.account;
    return found;
end;
$$;

create function public.latest_plan_purchase(account text) returns jsonb
language sql
stable
set search_path = ''
as $$
    select to_jsonb(plan)
    from public.plan_purchases plan
    where plan.account = latest_plan_purchase.account
    order by plan.expires_at desc
    limit 1;
$$;

-- No row without a plan that is running.
create function public.plan_week(
    account text,
    weekly_credits bigint,
    trial_weekly_credits bigint
) returns table (began_at timestamptz, ends_at timestamptz, credits bigint, more_after boolean)
language sql
stable
set search_path = ''
as $$
    select week.began_at,
           week.began_at + interval '168 hours',
           case when plan.on_trial then plan_week.trial_weekly_credits else plan_week.weekly_credits end,
           plan.renews or plan.expires_at > week.began_at + interval '168 hours'
    from public.plan_purchases plan
    cross join lateral (
        select plan.started_at
            + floor(extract(epoch from now() - plan.started_at) / 604800) * interval '168 hours'
            as began_at
    ) week
    where plan.account = plan_week.account
      and plan.expires_at > now()
    order by plan.expires_at desc
    limit 1;
$$;

create function public.credits_spent_since(account text, since timestamptz) returns bigint
language sql
stable
set search_path = ''
as $$
    select coalesce(sum(charge.credits), 0)::bigint
    from public.model_charges charge
    where charge.account = credits_spent_since.account
      and charge.made_at >= credits_spent_since.since;
$$;

-- `{ left, renews }`, `renews` null when no week follows. A call under way
-- counts for nothing here: what it holds back is not what it will cost.
create function public.plan_credits(
    account text,
    weekly_credits bigint,
    trial_weekly_credits bigint
) returns jsonb
language sql
stable
set search_path = ''
as $$
    select coalesce(
        (
            select jsonb_build_object(
                'left', greatest(0, week.credits
                    - public.credits_spent_since(plan_credits.account, week.began_at)
                    + (
                        select coalesce(sum(charge.credits), 0)
                        from public.model_charges charge
                        where charge.account = plan_credits.account
                          and not charge.settled
                          -- An Edge Function lives 400 seconds at most.
                          and charge.made_at >= greatest(week.began_at, now() - interval '400 seconds')
                    )),
                'renews', case when week.more_after
                    then floor(extract(epoch from week.ends_at) * 1000)::bigint end
            )
            from public.plan_week(
                plan_credits.account,
                plan_credits.weekly_credits,
                plan_credits.trial_weekly_credits
            ) week
        ),
        jsonb_build_object('left', 0, 'renews', null)
    );
$$;

-- Lets a call write as many tokens as what is left pays for, up to
-- `most_tokens`, past `reading_credits`: `{ charge, tokens }`, or `{ refused }`
-- with `unpaid` or `too-few`.
create function public.charge_coding_call(
    account text,
    weekly_credits bigint,
    trial_weekly_credits bigint,
    reading_credits numeric,
    credits_per_token numeric,
    most_tokens bigint,
    fewest_tokens bigint
) returns jsonb
language plpgsql
set search_path = ''
as $$
declare
    week record;
    credits_left bigint;
    tokens bigint;
    charge_id uuid;
begin
    -- Calls side by side would otherwise each miss what the others take.
    perform pg_advisory_xact_lock(hashtextextended('model_charges ' || charge_coding_call.account, 0));
    select * into week from public.plan_week(
        charge_coding_call.account,
        charge_coding_call.weekly_credits,
        charge_coding_call.trial_weekly_credits
    );
    if not found then
        return jsonb_build_object('refused', 'unpaid');
    end if;
    credits_left := week.credits
        - public.credits_spent_since(charge_coding_call.account, week.began_at);
    if credits_left <= 0 then
        return jsonb_build_object('refused', 'unpaid');
    end if;
    tokens := least(
        charge_coding_call.most_tokens,
        floor((credits_left - charge_coding_call.reading_credits) / charge_coding_call.credits_per_token)
    );
    if tokens < charge_coding_call.fewest_tokens then
        return jsonb_build_object('refused', 'too-few');
    end if;
    insert into public.model_charges (account, credits)
    values (
        charge_coding_call.account,
        ceil(charge_coding_call.reading_credits + tokens * charge_coding_call.credits_per_token)
    )
    returning id into charge_id;
    return jsonb_build_object('charge', charge_id, 'tokens', tokens);
end;
$$;

-- What refuses the talk, or null: `unpaid`, or `too-many` while that many of
-- the account's talks have not said what they cost.
create function public.begin_talk(
    account text,
    weekly_credits bigint,
    trial_weekly_credits bigint,
    talk_id text,
    most_unsettled bigint
) returns text
language plpgsql
set search_path = ''
as $$
declare
    week record;
begin
    perform pg_advisory_xact_lock(hashtextextended('model_charges ' || begin_talk.account, 0));
    select * into week from public.plan_week(
        begin_talk.account,
        begin_talk.weekly_credits,
        begin_talk.trial_weekly_credits
    );
    if not found
        or week.credits <= public.credits_spent_since(begin_talk.account, week.began_at) then
        return 'unpaid';
    end if;
    if (
        select count(*) from public.model_charges charge
        where charge.account = begin_talk.account
          and charge.talk_id is not null
          and not charge.settled
    ) >= begin_talk.most_unsettled then
        return 'too-many';
    end if;
    insert into public.model_charges (account, credits, talk_id)
    values (begin_talk.account, 0, begin_talk.talk_id);
    return null;
end;
$$;

-- The account's talks not settled yet, each at most every `every_seconds`.
create function public.talks_to_ask_about(account text, every_seconds int)
returns table (id uuid, talk_id text, made_at timestamptz)
language sql
set search_path = ''
as $$
    update public.model_charges charge
    set talk_asked_about_at = now()
    where charge.account = talks_to_ask_about.account
      and charge.talk_id is not null
      and not charge.settled
      and (
          charge.talk_asked_about_at is null
          or charge.talk_asked_about_at <= now() - make_interval(secs => talks_to_ask_about.every_seconds)
      )
    returning charge.id, charge.talk_id, charge.made_at;
$$;

create function public.settle_model_charge(id uuid, credits bigint) returns void
language sql
set search_path = ''
as $$
    update public.model_charges charge
    set credits = settle_model_charge.credits, settled = true
    where charge.id = settle_model_charge.id;
$$;

do $$
declare
    signature regprocedure;
begin
    for signature in
        select oid::regprocedure from pg_proc
        where pronamespace = 'public'::regnamespace
          and proname in (
              'keep_plan_purchase', 'latest_plan_purchase', 'plan_week', 'credits_spent_since', 'plan_credits',
              'charge_coding_call', 'begin_talk', 'talks_to_ask_about', 'settle_model_charge'
          )
    loop
        execute format('revoke all on function %s from public, anon, authenticated', signature);
        execute format('grant execute on function %s to service_role', signature);
    end loop;
end;
$$;
