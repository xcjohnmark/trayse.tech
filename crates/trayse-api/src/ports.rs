//! What the API reads and writes outside itself, behind traits so the
//! contract tests run offline: the chain, the football providers and the
//! database. The real implementations are blocking (ureq); handlers call
//! them on tokio's blocking pool.

use serde::Serialize;
use serde_json::{json, Value};

use trayse_client::trayse_resolution as res;
use trayse_resolver::chain::Rpc;
use trayse_resolver::db::Db;
use trayse_resolver::matching::{find_secondary, secondary_league, Match};
use trayse_resolver::providers::api_football::ApiFootball;
use trayse_resolver::providers::football_data::FootballData;
use trayse_resolver::providers::{hex, FixtureSource};
use trayse_resolver::report::MatchReport;

/// A Resolution record as the API returns it (§23.2 "Mirror of the
/// on-chain record").
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ResolutionView {
    pub address: String,
    pub integrator: String,
    pub market_ref: String,
    pub template: String,
    pub template_id: String,
    pub template_version: u16,
    pub parameter_commitment: String,
    pub declared_creator: String,
    pub outcome_count: u8,
    pub trading_cutoff: i64,
    pub earliest_resolution: i64,
    pub resolve_deadline: i64,
    pub restricted: bool,
    pub registered_at: i64,
    pub state: String,
    /// The posted result, once posted: `{"kind":"outcome","index":i}` or
    /// `{"kind":"void","reason":r}`.
    pub posted: Option<Value>,
    pub evidence_hash: Option<String>,
    pub posted_by: Option<String>,
    pub posted_at: Option<i64>,
    pub dispute_deadline: Option<i64>,
    pub dispute_count: u32,
    pub ruling: String,
    /// The final result, once Final.
    pub final_result: Option<Value>,
    pub final_at: Option<i64>,
}

fn b58(b: &[u8; 32]) -> String {
    anchor_lang::prelude::Pubkey::new_from_array(*b).to_string()
}

impl ResolutionView {
    pub fn from_account(address: &str, r: &res::accounts::Resolution) -> Self {
        use res::types::{ResolutionState as S, RulingKind as R};
        let state = match r.state {
            S::Registered => "registered",
            S::OutcomePosted => "outcome_posted",
            S::Disputed => "disputed",
            S::Final => "final",
            S::Cancelled => "cancelled",
        };
        let posted = r.posted_at != 0;
        let result = |void: bool, reason: u16, outcome: u8| {
            if void {
                json!({ "kind": "void", "reason": reason })
            } else {
                json!({ "kind": "outcome", "index": outcome })
            }
        };
        let is_final = matches!(r.state, S::Final);
        Self {
            address: address.into(),
            integrator: r.integrator.to_string(),
            market_ref: b58(&r.market_ref),
            template: r.template.to_string(),
            template_id: String::from_utf8_lossy(&r.template_id)
                .trim_end_matches('\0')
                .into(),
            template_version: r.template_version,
            parameter_commitment: hex(&r.parameter_commitment),
            declared_creator: r.declared_creator.to_string(),
            outcome_count: r.outcome_count,
            trading_cutoff: r.trading_cutoff,
            earliest_resolution: r.earliest_resolution,
            resolve_deadline: r.resolve_deadline,
            restricted: r.restricted,
            registered_at: r.registered_at,
            state: state.into(),
            posted: posted.then(|| result(r.posted_void, r.posted_void_reason, r.posted_outcome)),
            evidence_hash: posted.then(|| hex(&r.evidence_hash)),
            posted_by: posted.then(|| r.posted_by.to_string()),
            posted_at: posted.then_some(r.posted_at),
            dispute_deadline: posted.then_some(r.dispute_deadline),
            dispute_count: r.dispute_count,
            ruling: match r.ruling {
                R::None => "none",
                R::Confirm => "confirm",
                R::Correct => "correct",
                R::Void => "void",
            }
            .into(),
            final_result: is_final.then(|| result(r.void, r.void_reason, r.outcome)),
            final_at: is_final.then_some(r.final_at),
        }
    }
}

/// On-chain state of a template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateStatus {
    Active,
    Deprecated,
    /// No Template account at the address.
    Unregistered,
}

impl TemplateStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Deprecated => "deprecated",
            Self::Unregistered => "unregistered",
        }
    }
}

pub trait Chain: Send + Sync {
    fn template_status(&self, address: &str) -> Result<TemplateStatus, String>;
    fn resolution(&self, address: &str) -> Result<Option<ResolutionView>, String>;
    fn resolutions(&self) -> Result<Vec<ResolutionView>, String>;
    fn registrar(&self) -> Result<String, String>;
}

/// A selectable fixture: the primary's facts plus the matched secondary.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct FixtureOption {
    pub fixture_id: String,
    pub secondary_fixture_id: Option<String>,
    pub competition_code: String,
    pub competition: String,
    pub home_team: String,
    pub away_team: String,
    pub scheduled_kickoff_utc: i64,
    pub status: String,
}

pub trait Fixtures: Send + Sync {
    /// Fixtures on one UTC date in competitions both providers cover.
    fn on_date(&self, date: &str, now: i64) -> Result<Vec<FixtureOption>, String>;
    /// One primary fixture with its matched secondary, as reports.
    fn resolve(&self, fixture_id: &str, now: i64) -> Result<(MatchReport, MatchReport), String>;
}

/// A stored evidence bundle.
#[derive(Debug, Clone)]
pub struct StoredEvidence {
    pub hash: String,
    pub location: String,
    pub bytes: Vec<u8>,
}

pub trait Store: Send + Sync {
    /// The integrator a credential belongs to (by SHA-256 of the key).
    fn integrator_for(&self, key_sha256: &str) -> Result<Option<String>, String>;
    /// The evidence bundle stored for a record.
    fn evidence(&self, resolution: &str, hash: &str) -> Result<Option<StoredEvidence>, String>;
    /// Stores a disputer's document; returns where.
    fn put_dispute_evidence(
        &self,
        resolution: &str,
        hash: &str,
        bytes: &[u8],
    ) -> Result<String, String>;
    /// Stores disclosed parameters for a restricted record.
    fn put_disclosure(
        &self,
        resolution: &str,
        parameters_json: &str,
        salt_hex: &str,
    ) -> Result<(), String>;
}

// ------------------------------------------------------------ real: chain

pub struct RpcChain {
    pub rpc: Rpc,
}

const RESOLUTION_DISC: [u8; 8] = [31, 13, 235, 201, 17, 66, 5, 138];

impl Chain for RpcChain {
    fn template_status(&self, address: &str) -> Result<TemplateStatus, String> {
        let pk = trayse_resolver::chain::pubkey(address)?;
        let Some(data) = self.rpc.account(&pk)? else {
            return Ok(TemplateStatus::Unregistered);
        };
        let t =
            trayse_client::decode::<res::accounts::Template>(&data).map_err(|e| e.to_string())?;
        Ok(match t.status {
            res::types::TemplateStatus::Active => TemplateStatus::Active,
            res::types::TemplateStatus::Deprecated => TemplateStatus::Deprecated,
        })
    }

    fn resolution(&self, address: &str) -> Result<Option<ResolutionView>, String> {
        let Ok(pk) = trayse_resolver::chain::pubkey(address) else {
            return Ok(None);
        };
        let Some(data) = self.rpc.account(&pk)? else {
            return Ok(None);
        };
        if data.get(..8) != Some(&RESOLUTION_DISC[..]) {
            return Ok(None);
        }
        let r =
            trayse_client::decode::<res::accounts::Resolution>(&data).map_err(|e| e.to_string())?;
        Ok(Some(ResolutionView::from_account(address, &r)))
    }

    fn resolutions(&self) -> Result<Vec<ResolutionView>, String> {
        let accounts = self.rpc.program_accounts(&res::ID, &RESOLUTION_DISC)?;
        let mut out = Vec::new();
        for (address, data) in accounts {
            if let Ok(r) = trayse_client::decode::<res::accounts::Resolution>(&data) {
                out.push(ResolutionView::from_account(&address, &r));
            }
        }
        Ok(out)
    }

    fn registrar(&self) -> Result<String, String> {
        let pk = trayse_client::pda::resolution_config();
        let data = self.rpc.account(&pk)?.ok_or("no protocol config")?;
        let c = trayse_client::decode::<res::accounts::ProtocolConfig>(&data)
            .map_err(|e| e.to_string())?;
        Ok(c.registrar.to_string())
    }
}

// --------------------------------------------------------- real: fixtures

pub struct ProviderFixtures {
    pub primary: FootballData,
    pub secondary: ApiFootball,
}

fn kickoff_date(t: i64) -> String {
    trayse_resolver::providers::utc_date(t)
}

impl Fixtures for ProviderFixtures {
    fn on_date(&self, date: &str, now: i64) -> Result<Vec<FixtureOption>, String> {
        let p = self.primary.all_on(date, now).map_err(|e| e.to_string())?;
        // The secondary is optional here: its free plan answers only near
        // today. A fixture without a match is listed but cannot be approved.
        let s = self.secondary.all_on(date, now).unwrap_or_default();
        let mut out = Vec::new();
        for (code, m) in p {
            let Some(league) = secondary_league(&code) else {
                continue;
            };
            let candidates: Vec<MatchReport> = s
                .iter()
                .filter(|(l, _)| *l == league)
                .map(|(_, r)| r.clone())
                .collect();
            let kickoff = m.provider_kickoff.unwrap_or_default();
            let secondary = match find_secondary(&m, kickoff, &candidates) {
                Match::Found(id) => Some(id),
                _ => None,
            };
            out.push(FixtureOption {
                fixture_id: m.fixture_id.clone(),
                secondary_fixture_id: secondary,
                competition_code: code,
                competition: m.competition.clone(),
                home_team: m.home_team.clone(),
                away_team: m.away_team.clone(),
                scheduled_kickoff_utc: kickoff,
                status: m.provider_status.clone(),
            });
        }
        Ok(out)
    }

    fn resolve(&self, fixture_id: &str, now: i64) -> Result<(MatchReport, MatchReport), String> {
        let first = self
            .primary
            .read(fixture_id, now)
            .map_err(|e| e.to_string())?;
        let kickoff = first
            .provider_kickoff
            .ok_or("the primary has no kick-off time")?;
        let date = kickoff_date(kickoff);
        let code = self
            .primary
            .all_on(&date, now)
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|(_, m)| m.fixture_id == fixture_id)
            .map(|(c, _)| c)
            .ok_or("the fixture is not in the primary's date listing")?;
        let league = secondary_league(&code).ok_or("competition not covered by both providers")?;
        let candidates = self
            .secondary
            .fixtures_on(league, &date, now)
            .map_err(|e| e.to_string())?;
        match find_secondary(&first, kickoff, &candidates) {
            Match::Found(id) => {
                let second = candidates
                    .into_iter()
                    .find(|c| c.fixture_id == id)
                    .ok_or("matched fixture missing")?;
                Ok((first, second))
            }
            Match::NotFound => Err("no matching fixture at the secondary source".into()),
            Match::Ambiguous(ids) => Err(format!("ambiguous secondary match: {ids:?}")),
        }
    }
}

// ------------------------------------------------------------ real: store

pub struct NeonStore {
    pub db: Db,
}

fn gateway_get(location: &str) -> Result<Vec<u8>, String> {
    let id = location
        .strip_prefix("ar://")
        .ok_or("unknown storage location")?;
    let url = format!("{}/{id}", trayse_resolver::arweave::GATEWAY);
    let resp = ureq::get(&url)
        .timeout(std::time::Duration::from_secs(30))
        .call()
        .map_err(|e| format!("gateway: {e}"))?;
    let mut buf = Vec::new();
    std::io::Read::read_to_end(&mut resp.into_reader().take(1 << 20), &mut buf)
        .map_err(|e| e.to_string())?;
    Ok(buf)
}

use std::io::Read as _;

impl Store for NeonStore {
    fn integrator_for(&self, key_sha256: &str) -> Result<Option<String>, String> {
        let rows = self.db.query(
            "select integrator from integrator_credentials where key_sha256 = $1 and revoked_at is null",
            vec![json!(key_sha256)],
        )?;
        Ok(rows
            .first()
            .and_then(|r| r["integrator"].as_str().map(String::from)))
    }

    fn evidence(&self, resolution: &str, hash: &str) -> Result<Option<StoredEvidence>, String> {
        let rows = self.db.query(
            "select storage_location from evidence_bundles where resolution = $1 and hash = $2",
            vec![json!(resolution), json!(hash)],
        )?;
        let Some(location) = rows.first().and_then(|r| r["storage_location"].as_str()) else {
            return Ok(None);
        };
        let bytes = gateway_get(location)?;
        Ok(Some(StoredEvidence {
            hash: hash.into(),
            location: location.into(),
            bytes,
        }))
    }

    fn put_dispute_evidence(
        &self,
        resolution: &str,
        hash: &str,
        bytes: &[u8],
    ) -> Result<String, String> {
        let key = trayse_resolver::arweave::load_key(&evidence_key_path())?;
        let item = trayse_resolver::arweave::data_item(
            &key,
            &[
                ("Content-Type", "application/json"),
                ("App-Name", "Trayse"),
                ("Type", "dispute-evidence"),
                ("Evidence-Hash", hash),
                ("Resolution", resolution),
            ],
            bytes,
        );
        let receipt = trayse_resolver::arweave::upload(&item)?;
        let location = format!("ar://{}", receipt.id);
        self.db.query(
            "insert into dispute_evidence (hash, resolution, storage_location, bytes) values ($1, $2, $3, $4) \
             on conflict (hash, resolution) do nothing",
            vec![json!(hash), json!(resolution), json!(location), json!(bytes.len())],
        )?;
        Ok(location)
    }

    fn put_disclosure(
        &self,
        resolution: &str,
        parameters_json: &str,
        salt_hex: &str,
    ) -> Result<(), String> {
        self.db.query(
            "insert into disclosed_parameters (resolution, parameters_json, salt) values ($1, $2, $3) \
             on conflict (resolution) do nothing",
            vec![json!(resolution), json!(parameters_json), json!(salt_hex)],
        )?;
        Ok(())
    }
}

/// The Arweave upload key (`EVIDENCE_KEYPAIR`), as the resolver uses.
pub fn evidence_key_path() -> String {
    trayse_resolver::config::var("EVIDENCE_KEYPAIR").unwrap_or_else(|| {
        format!(
            "{}/.config/solana/trayse/evidence.json",
            std::env::var("HOME").unwrap_or_default()
        )
    })
}
