-- Phase 3.4.6: the resolver work queue, evidence bundles and reviewer
-- decisions (spec §22.2 `resolution_jobs`, `evidence_bundles`; §13.3 step 6).
-- Idempotent, so 4.1.1's migration tooling can adopt it as its first step.
-- **[Proposed]** column names and status values; `reviewer_decisions` is not
-- named in §22.2, which leaves the reviewer record's shape open.

create table if not exists resolution_jobs (
  resolution        text primary key,          -- Resolution record address
  market            text not null,             -- market_ref (Markets market address)
  cluster           text not null,
  template_id       text not null,
  template_version  integer not null,
  status            text not null check (status in ('waiting', 'escalated', 'decided', 'posted', 'closed')),
  due_at            timestamptz,
  attempts          integer not null default 0,
  escalation_reason text,
  escalation_detail jsonb,
  assigned_reviewer text,
  job               jsonb not null,            -- the worker's full job state
  evidence_hash     text,
  post_signature    text,
  created_at        timestamptz not null default now(),
  updated_at        timestamptz not null default now()
);

create index if not exists resolution_jobs_status_due on resolution_jobs (status, due_at);

create table if not exists evidence_bundles (
  hash              text primary key,          -- on-chain evidence hash (hex)
  resolution        text not null references resolution_jobs (resolution),
  storage_location  text not null,             -- e.g. ar://<data item id>
  public            boolean not null,
  bytes             integer not null,
  created_at        timestamptz not null default now()
);

create index if not exists evidence_bundles_resolution on evidence_bundles (resolution);

-- One decision per escalated record; append-only by convention (the admin
-- console in 4.8 writes here, the worker only reads).
create table if not exists reviewer_decisions (
  resolution        text primary key references resolution_jobs (resolution),
  reviewer          text not null,
  decided_at        timestamptz not null default now(),
  result_kind       text not null check (result_kind in ('outcome', 'void')),
  result_value      integer not null check (result_value >= 0),
  reasoning         text not null check (length(reasoning) > 0),
  documents         jsonb not null default '[]'::jsonb
);
