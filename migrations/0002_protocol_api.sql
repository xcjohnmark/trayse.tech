-- Phase 3.5: protocol API storage. **[Proposed]** names; §22.2 has
-- `integrators` (address, name, contact, status) but no credential table.

create table if not exists integrators (
  address           text primary key,          -- Integrator account (PDA)
  name              text not null,
  contact           text,
  status            text not null default 'active' check (status in ('active', 'suspended')),
  created_at        timestamptz not null default now()
);

-- Write-endpoint credentials: only the SHA-256 of each key is stored.
create table if not exists integrator_credentials (
  key_sha256        text primary key,
  integrator        text not null references integrators (address),
  label             text,
  created_at        timestamptz not null default now(),
  revoked_at        timestamptz
);

create table if not exists dispute_evidence (
  hash              text not null,             -- dispute_evidence_hash (hex)
  resolution        text not null,
  storage_location  text not null,
  bytes             integer not null,
  created_at        timestamptz not null default now(),
  primary key (hash, resolution)
);

-- Parameters an integrator disclosed for a restricted registration,
-- checked against the on-chain commitment before storing (§23.2).
create table if not exists disclosed_parameters (
  resolution        text primary key,
  parameters_json   text not null,
  salt              text not null,
  created_at        timestamptz not null default now()
);
