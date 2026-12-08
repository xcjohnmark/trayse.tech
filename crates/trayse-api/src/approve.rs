//! `POST /registrations/approve` (phase 3.5.2, spec §11.3, §23.2, U7).
//!
//! The registrar approves by co-signing the registration transaction
//! (`docs/protocol/accounts.md`, "Registrar approval: co-signature"). So the
//! endpoint works in two calls, **[Proposed]**:
//!
//! 1. Without `transaction`: validates the parameters (schema, then the
//!    data source: the fixture exists at the primary, has a kick-off time,
//!    and is matched at the secondary), derives the provider fields,
//!    renders the question, and returns the salt, the commitments and the
//!    timing. No signature.
//! 2. With `transaction` (a base64 legacy message the integrator built from
//!    those values, with the same `salt`): validates everything again, then
//!    checks the message and co-signs it.
//!
//! The registrar signs only a message that is exactly one `create_market`
//! (Markets) or `register_resolution` (Resolution) for this approval, plus
//! at most two Compute Budget instructions, and in which the registrar is a
//! signer but not the fee payer. Its signature binds every argument;
//! it lasts as long as the message's blockhash (about a minute).
//!
//! The full compatibility check of §12.10 is part of R34, not approved
//! (phase 3.3 skipped); this is the basic check of §11.3 step 2.

use ed25519_dalek::{Signer as _, SigningKey};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::catalog::{padded_id, Template};
use crate::error::{ApiError, ApiResult, FieldError};
use crate::ports::{Fixtures, TemplateStatus};
use trayse_resolver::admission;
use trayse_resolver::providers::hex;
use trayse_resolver::signer::{parse_legacy, ParsedInstruction};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApproveRequest {
    /// The Integrator account (the Trayse application's is the Markets
    /// program's integrator PDA).
    pub integrator: String,
    /// The integrator's market reference (Markets: the market address).
    pub market_ref: String,
    pub template_id: String,
    pub template_version: u16,
    /// The creator-supplied parameters only (`question.parameters` without
    /// `derived_from`).
    pub parameters: Value,
    pub declared_creator: String,
    /// Hex, 32 bytes. Generated when absent; send it back with the
    /// transaction.
    pub salt: Option<String>,
    #[serde(default)]
    pub restricted: bool,
    /// Base64 legacy message to co-sign.
    pub transaction: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Approval {
    pub registrar: String,
    /// Base58 ed25519 signature over the message.
    pub signature: String,
    pub message_sha256: String,
    /// The message's blockhash; the approval lapses with it.
    pub blockhash: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ApproveResponse {
    pub template_id: String,
    pub template_version: u16,
    pub integrator: String,
    pub market_ref: String,
    pub resolution: String,
    pub declared_creator: String,
    pub parameters: Value,
    pub parameters_json: String,
    pub salt: String,
    pub parameter_commitment: String,
    pub question: String,
    pub question_commitment: String,
    pub outcomes: Vec<String>,
    pub outcome_count: u8,
    pub trading_cutoff: i64,
    pub earliest_resolution: i64,
    pub resolve_deadline: i64,
    pub restricted: bool,
    pub approval: Option<Approval>,
}

pub const MARKETS_CREATE_MARKET: [u8; 8] = [103, 226, 97, 235, 200, 188, 251, 254];
pub const RESOLUTION_REGISTER: [u8; 8] = [3, 43, 189, 186, 125, 5, 75, 243];
/// `ComputeBudget111111111111111111111111111111`.
const COMPUTE_BUDGET: &str = "ComputeBudget111111111111111111111111111111";

fn pk(field: &str, s: &str) -> ApiResult<[u8; 32]> {
    trayse_resolver::chain::pubkey(s)
        .map(|p| p.to_bytes())
        .map_err(|_| ApiError::field(field, "not a base58 address"))
}

fn unhex32(field: &str, s: &str) -> ApiResult<[u8; 32]> {
    let bad = || ApiError::field(field, "expected 64 hex characters");
    if s.len() != 64 {
        return Err(bad());
    }
    let mut out = [0u8; 32];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).map_err(|_| bad())?;
    }
    Ok(out)
}

/// Step 1: validation, derivation and commitments.
pub fn quote(
    t: &Template,
    status: TemplateStatus,
    fixtures: &dyn Fixtures,
    req: &ApproveRequest,
    caller_integrator: &str,
    salt: [u8; 32],
    now: i64,
) -> ApiResult<ApproveResponse> {
    match status {
        TemplateStatus::Active => {}
        TemplateStatus::Deprecated => {
            return Err(ApiError::new(
                axum::http::StatusCode::CONFLICT,
                "template_deprecated",
                format!("{} is deprecated", t.key()),
            ))
        }
        TemplateStatus::Unregistered => {
            return Err(ApiError::field(
                "template_version",
                "not registered on-chain",
            ))
        }
    }
    if !t.needs_approval() {
        return Err(ApiError::field(
            "template_id",
            "registration is permissionless for this template: no approval is needed",
        ));
    }
    if req.integrator != caller_integrator {
        return Err(ApiError::new(
            axum::http::StatusCode::FORBIDDEN,
            "wrong_integrator",
            "the credential belongs to another integrator",
        ));
    }
    let integrator = pk("integrator", &req.integrator)?;
    let market_ref = pk("market_ref", &req.market_ref)?;
    let creator = pk("declared_creator", &req.declared_creator)?;
    if creator == [0; 32] {
        return Err(ApiError::field(
            "declared_creator",
            "must not be the default address",
        ));
    }

    // Creator parameters: only those the template lets a creator type.
    let defs = t.spec["question"]["parameters"]
        .as_object()
        .cloned()
        .unwrap_or_default();
    let given = req
        .parameters
        .as_object()
        .ok_or_else(|| ApiError::field("parameters", "must be an object"))?;
    let mut errors = Vec::new();
    for (k, _) in given {
        match defs.get(k) {
            None => errors.push(FieldError {
                field: format!("parameters.{k}"),
                reason: "unknown parameter".into(),
            }),
            Some(d) if d.get("derived_from").is_some() => errors.push(FieldError {
                field: format!("parameters.{k}"),
                reason: "derived from the data source; never supplied".into(),
            }),
            _ => {}
        }
    }
    for (k, d) in &defs {
        if d["required"].as_bool() == Some(true) && !given.contains_key(k) {
            errors.push(FieldError {
                field: format!("parameters.{k}"),
                reason: "required".into(),
            });
        }
    }
    if !errors.is_empty() {
        return Err(ApiError::unprocessable(errors));
    }
    if t.category != "sports/football" {
        return Err(ApiError::field(
            "template_id",
            "no approval path for this category",
        ));
    }
    let fixture = given["fixture_id"]
        .as_str()
        .ok_or_else(|| ApiError::field("parameters.fixture_id", "must be a string"))?;
    let line = match given.get("line") {
        None => None,
        Some(Value::String(l)) => Some(l.as_str()),
        Some(_) => {
            return Err(ApiError::field(
                "parameters.line",
                "must be a string like \"2.5\"",
            ))
        }
    };

    // The data source: both providers know the fixture.
    let (primary, secondary) = fixtures
        .resolve(fixture, now)
        .map_err(|e| ApiError::field("parameters.fixture_id", e))?;
    let p = admission::prepare(
        &t.spec_bytes,
        &t.id,
        t.version,
        primary,
        secondary,
        line,
        salt,
    )
    .map_err(|e| ApiError::field("parameters", e))?;
    if p.trading_cutoff <= now + 60 {
        return Err(ApiError::field(
            "parameters.fixture_id",
            "kick-off is less than a minute away or past",
        ));
    }
    let doc: Value =
        serde_json::from_str(&p.parameters_json).map_err(|e| ApiError::internal(e.to_string()))?;
    let resolution = trayse_client::pda::resolution(
        &anchor_lang::prelude::Pubkey::new_from_array(integrator),
        &market_ref,
    );
    Ok(ApproveResponse {
        template_id: t.id.clone(),
        template_version: t.version,
        integrator: req.integrator.clone(),
        market_ref: req.market_ref.clone(),
        resolution: resolution.to_string(),
        declared_creator: req.declared_creator.clone(),
        parameters: doc["parameters"].clone(),
        parameters_json: p.parameters_json,
        salt: p.salt,
        parameter_commitment: p.parameter_commitment,
        question: p.question,
        question_commitment: p.question_commitment,
        outcome_count: u8::try_from(p.outcomes.len()).unwrap_or(u8::MAX),
        outcomes: p.outcomes,
        trading_cutoff: p.trading_cutoff,
        earliest_resolution: p.earliest_resolution,
        resolve_deadline: p.resolve_deadline,
        restricted: req.restricted,
        approval: None,
    })
}

struct Fields {
    market_ref: [u8; 32],
    template_id: [u8; 48],
    template_version: u16,
    parameter_commitment: [u8; 32],
    declared_creator: [u8; 32],
    outcome_count: u8,
    trading_cutoff: i64,
    earliest_resolution: i64,
    resolve_deadline: i64,
    restricted: bool,
    price_zero: bool,
    integrator: [u8; 32],
    template: [u8; 32],
    registrar: [u8; 32],
    resolution: [u8; 32],
    question_commitment: Option<[u8; 32]>,
    rule_commitment_zero: bool,
}

struct D<'a>(&'a [u8], usize);
impl D<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let s = self
            .0
            .get(self.1..self.1 + N)
            .ok_or("instruction data too short")?;
        self.1 += N;
        Ok(s.try_into().expect("N bytes"))
    }
    fn i64(&mut self) -> Result<i64, String> {
        Ok(i64::from_le_bytes(self.take::<8>()?))
    }
}

fn price_zero(d: &mut D) -> Result<bool, String> {
    let feed = d.take::<32>()?;
    let strike = d.take::<8>()?;
    let expo = d.take::<4>()?;
    Ok(feed == [0; 32] && strike == [0; 8] && expo == [0; 4])
}

fn acc(ix: &ParsedInstruction, i: usize) -> Result<[u8; 32], String> {
    ix.accounts
        .get(i)
        .copied()
        .ok_or_else(|| "account list too short".into())
}

/// Reads the registration fields from `create_market` or
/// `register_resolution`.
fn fields(ix: &ParsedInstruction) -> Result<Fields, String> {
    let markets = trayse_client::trayse_markets::ID.to_bytes();
    let resolution_prog = trayse_client::trayse_resolution::ID.to_bytes();
    let mut d = D(&ix.data, 8);
    if ix.program == markets && ix.data.get(..8) == Some(&MARKETS_CREATE_MARKET[..]) {
        // creator, config, creator_account, channel, market,
        // integrator_authority, resolution_config, integrator, template,
        // registrar, resolution, ...
        let visibility = d.take::<1>()?[0];
        if visibility > 1 {
            return Err("bad visibility".into());
        }
        let question = d.take::<32>()?;
        let rule = d.take::<32>()?;
        let f = Fields {
            template_id: d.take::<48>()?,
            template_version: u16::from_le_bytes(d.take::<2>()?),
            parameter_commitment: d.take::<32>()?,
            outcome_count: d.take::<1>()?[0],
            trading_cutoff: d.i64()?,
            earliest_resolution: d.i64()?,
            resolve_deadline: d.i64()?,
            restricted: match d.take::<1>()?[0] {
                0 => false,
                1 => true,
                _ => return Err("bad bool".into()),
            },
            price_zero: price_zero(&mut d)?,
            market_ref: acc(ix, 4)?,
            declared_creator: acc(ix, 0)?,
            integrator: acc(ix, 7)?,
            template: acc(ix, 8)?,
            registrar: acc(ix, 9)?,
            resolution: acc(ix, 10)?,
            question_commitment: Some(question),
            rule_commitment_zero: rule == [0; 32],
        };
        if d.1 != ix.data.len() {
            return Err("trailing instruction data".into());
        }
        Ok(f)
    } else if ix.program == resolution_prog && ix.data.get(..8) == Some(&RESOLUTION_REGISTER[..]) {
        // authority, payer, config, integrator, template, registrar,
        // resolution, ...
        let f = Fields {
            market_ref: d.take::<32>()?,
            template_id: d.take::<48>()?,
            template_version: u16::from_le_bytes(d.take::<2>()?),
            parameter_commitment: d.take::<32>()?,
            declared_creator: d.take::<32>()?,
            outcome_count: d.take::<1>()?[0],
            trading_cutoff: d.i64()?,
            earliest_resolution: d.i64()?,
            resolve_deadline: d.i64()?,
            restricted: match d.take::<1>()?[0] {
                0 => false,
                1 => true,
                _ => return Err("bad bool".into()),
            },
            price_zero: price_zero(&mut d)?,
            integrator: acc(ix, 3)?,
            template: acc(ix, 4)?,
            registrar: acc(ix, 5)?,
            resolution: acc(ix, 6)?,
            question_commitment: None,
            rule_commitment_zero: true,
        };
        if d.1 != ix.data.len() {
            return Err("trailing instruction data".into());
        }
        Ok(f)
    } else {
        Err("the instruction is neither create_market nor register_resolution".into())
    }
}

/// Step 2: checks the message against the quote and co-signs it.
pub fn cosign(
    quote: &ApproveResponse,
    t: &Template,
    registrar: &SigningKey,
    message_b64: &str,
) -> ApiResult<Approval> {
    use base64::Engine;
    let reject = |r: String| ApiError::field("transaction", r);
    let message = base64::engine::general_purpose::STANDARD
        .decode(message_b64.trim())
        .map_err(|_| reject("not base64".into()))?;
    let m = parse_legacy(&message).map_err(reject)?;
    let me = registrar.verifying_key().to_bytes();
    if m.keys.first() == Some(&me) {
        return Err(reject("the registrar must not be the fee payer".into()));
    }
    if !m.signers().contains(&me) {
        return Err(reject(
            "the registrar is not a signer of this message".into(),
        ));
    }
    let budget = trayse_resolver::chain::decode32(COMPUTE_BUDGET).expect("valid address");
    let mut target = None;
    let mut budget_count = 0;
    for ix in &m.instructions {
        if ix.program == budget {
            budget_count += 1;
            if !ix.accounts.is_empty() {
                return Err(reject(
                    "compute budget instructions take no accounts".into(),
                ));
            }
        } else if target.replace(ix).is_some() {
            return Err(reject("more than one registration instruction".into()));
        }
    }
    if budget_count > 2 {
        return Err(reject("at most two compute budget instructions".into()));
    }
    let ix = target.ok_or_else(|| reject("no registration instruction".into()))?;
    let f = fields(ix).map_err(reject)?;

    let mismatch = |what: &str| reject(format!("{what} differs from the approval"));
    let b = |s: &str| trayse_resolver::chain::decode32(s).map_err(reject);
    let hx = |s: &str| unhex32("transaction", s);
    if f.market_ref != b(&quote.market_ref)? {
        return Err(mismatch("market_ref"));
    }
    if f.template_id != padded_id(&t.id) || f.template_version != t.version {
        return Err(mismatch("template"));
    }
    if f.template != b(&t.address)? {
        return Err(mismatch("template account"));
    }
    if f.parameter_commitment != hx(&quote.parameter_commitment)? {
        return Err(mismatch("parameter_commitment"));
    }
    if f.declared_creator != b(&quote.declared_creator)? {
        return Err(mismatch("declared creator"));
    }
    if f.outcome_count != quote.outcome_count
        || f.trading_cutoff != quote.trading_cutoff
        || f.earliest_resolution != quote.earliest_resolution
        || f.resolve_deadline != quote.resolve_deadline
    {
        return Err(mismatch("outcome count or timing"));
    }
    if f.restricted != quote.restricted {
        return Err(mismatch("restricted flag"));
    }
    if !f.price_zero || !f.rule_commitment_zero {
        return Err(reject(
            "price parameters and rule commitment must be zero".into(),
        ));
    }
    if let Some(q) = f.question_commitment {
        if q != hx(&quote.question_commitment)? {
            return Err(mismatch("question_commitment"));
        }
    }
    if f.integrator != b(&quote.integrator)? {
        return Err(mismatch("integrator"));
    }
    if f.registrar != me {
        return Err(mismatch("registrar account"));
    }
    if f.resolution != b(&quote.resolution)? {
        return Err(mismatch("resolution account"));
    }
    let sig = registrar.sign(&message).to_bytes();
    Ok(Approval {
        registrar: bs58::encode(me).into_string(),
        signature: bs58::encode(sig).into_string(),
        message_sha256: hex(&trayse_commit::sha256(&message)),
        blockhash: bs58::encode(m.blockhash).into_string(),
    })
}
