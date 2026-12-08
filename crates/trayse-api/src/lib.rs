//! Trayse protocol API (phase 3.5, spec §23.2), base `/protocol/v1`.
//!
//! Reads need no authentication. Writes need an integrator credential:
//! `Authorization: Bearer <key>`, looked up by the key's SHA-256
//! (`integrator_credentials`, `migrations/0002_protocol_api.sql`).
//! The OpenAPI document is `openapi/protocol-v1.json`.

pub mod approve;
pub mod catalog;
pub mod error;
pub mod ports;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use ed25519_dalek::SigningKey;
use serde::Deserialize;
use serde_json::{json, Value};

use catalog::Template;
use error::{ApiError, ApiResult};
use ports::{Chain, Fixtures, ResolutionView, Store, TemplateStatus};
use trayse_resolver::providers::hex;

pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;
pub type SaltSource = Arc<dyn Fn() -> [u8; 32] + Send + Sync>;

/// Largest dispute evidence document accepted (bytes, canonical form);
/// under the free Arweave upload limit with room for the item header.
pub const MAX_DISPUTE_EVIDENCE: usize = 64 * 1024;
/// How long fixture options are cached (API-Football's free plan allows
/// 100 requests a day).
pub const OPTIONS_TTL_SECS: i64 = 600;

pub struct Inner {
    pub catalog: Vec<Template>,
    pub chain: Arc<dyn Chain>,
    pub fixtures: Arc<dyn Fixtures>,
    pub store: Arc<dyn Store>,
    /// The registrar key; approvals are refused without one.
    pub registrar: Option<SigningKey>,
    pub clock: Clock,
    pub salt: SaltSource,
    pub options_cache: Mutex<HashMap<String, (i64, Value)>>,
}

pub type AppState = Arc<Inner>;

/// Runs blocking port calls off the async runtime.
async fn blocking<T: Send + 'static>(
    s: &AppState,
    f: impl FnOnce(&Inner) -> ApiResult<T> + Send + 'static,
) -> ApiResult<T> {
    let s = s.clone();
    tokio::task::spawn_blocking(move || f(&s))
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
}

pub fn router(state: AppState) -> Router {
    let v1 = Router::new()
        .route("/templates", get(list_templates))
        .route("/templates/{id}/{version}", get(get_template))
        .route("/templates/{id}/{version}/options", get(template_options))
        .route("/registrations/approve", post(approve_registration))
        .route("/registrations/{address}/disclose", post(disclose))
        .route("/resolutions", get(list_resolutions))
        .route("/resolutions/{address}", get(get_resolution))
        .route("/resolutions/{address}/evidence", get(get_evidence))
        .route(
            "/resolutions/{address}/dispute-evidence",
            post(dispute_evidence),
        )
        .with_state(state);
    Router::new().nest("/protocol/v1", v1)
}

fn find<'a>(s: &'a Inner, id: &str, version: &str) -> ApiResult<&'a Template> {
    let v: u16 = version
        .parse()
        .map_err(|_| ApiError::not_found("unknown template version"))?;
    s.catalog
        .iter()
        .find(|t| t.id == id && t.version == v)
        .ok_or_else(|| ApiError::not_found(format!("no template {id}@{version}")))
}

fn status(s: &Inner, t: &Template) -> ApiResult<TemplateStatus> {
    s.chain
        .template_status(&t.address)
        .map_err(ApiError::upstream)
}

fn summary(t: &Template, status: &TemplateStatus) -> Value {
    json!({
        "id": t.id,
        "version": t.version,
        "name": t.name,
        "category": t.category,
        "market_type": t.market_type,
        "mode": t.mode,
        "registration": t.registration,
        "status": status.as_str(),
        "spec_sha256": t.spec_sha256,
    })
}

// ------------------------------------------------------------- templates

#[derive(Debug, Deserialize)]
struct TemplateFilter {
    category: Option<String>,
    market_type: Option<String>,
    status: Option<String>,
}

async fn list_templates(
    State(s): State<AppState>,
    Query(f): Query<TemplateFilter>,
) -> ApiResult<Json<Value>> {
    blocking(&s, move |s| {
        let mut items = Vec::new();
        for t in &s.catalog {
            if f.category.as_ref().is_some_and(|c| *c != t.category)
                || f.market_type.as_ref().is_some_and(|m| *m != t.market_type)
            {
                continue;
            }
            let st = status(s, t)?;
            if f.status.as_ref().is_some_and(|x| x != st.as_str()) {
                continue;
            }
            items.push(summary(t, &st));
        }
        Ok(Json(json!({ "items": items })))
    })
    .await
}

async fn get_template(
    State(s): State<AppState>,
    Path((id, version)): Path<(String, String)>,
) -> ApiResult<Json<Value>> {
    blocking(&s, move |s| {
        let t = find(s, &id, &version)?;
        let st = status(s, t)?;
        let replaced_by = s
            .catalog
            .iter()
            .filter(|o| o.id == t.id && o.version > t.version)
            .map(|o| o.version)
            .min();
        let mut v = summary(t, &st);
        v["address"] = json!(t.address);
        v["parameter_schema"] = t.spec["question"]["parameters"].clone();
        v["specification"] = t.spec.clone();
        v["replaced_by"] = json!(replaced_by);
        Ok(Json(v))
    })
    .await
}

#[derive(Debug, Deserialize)]
struct OptionsQuery {
    date: Option<String>,
}

fn valid_date(d: &str) -> bool {
    let b = d.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && d.chars()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

async fn template_options(
    State(s): State<AppState>,
    Path((id, version)): Path<(String, String)>,
    Query(q): Query<OptionsQuery>,
) -> ApiResult<Json<Value>> {
    blocking(&s, move |s| {
        let t = find(s, &id, &version)?;
        let now = (s.clock)();
        if t.category == "sports/football" {
            let date = q
                .date
                .unwrap_or_else(|| trayse_resolver::providers::utc_date(now));
            if !valid_date(&date) {
                return Err(ApiError::field("date", "expected YYYY-MM-DD"));
            }
            if let Some((at, v)) = s.options_cache.lock().expect("lock").get(&date) {
                if now - at < OPTIONS_TTL_SECS {
                    return Ok(Json(v.clone()));
                }
            }
            let fixtures = s.fixtures.on_date(&date, now).map_err(ApiError::upstream)?;
            let v = json!({
                "parameter": "fixture_id",
                "date": date,
                "items": fixtures,
            });
            s.options_cache
                .lock()
                .expect("lock")
                .insert(date, (now, v.clone()));
            return Ok(Json(v));
        }
        // Price templates: the feed allowlist.
        let feeds = t.spec["data_sources"]["primary"]["feed_allowlist"].clone();
        Ok(Json(json!({ "parameter": "feed_id", "items": feeds })))
    })
    .await
}

// --------------------------------------------------------- registrations

fn bearer(headers: &HeaderMap) -> Option<String> {
    let h = headers.get("authorization")?.to_str().ok()?;
    let key = h.strip_prefix("Bearer ")?.trim();
    (!key.is_empty()).then(|| hex(&trayse_commit::sha256(key.as_bytes())))
}

fn authenticate(s: &Inner, key_sha256: Option<String>) -> ApiResult<String> {
    let unauthorized = || {
        ApiError::new(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "an integrator credential is required",
        )
    };
    let key = key_sha256.ok_or_else(unauthorized)?;
    s.store
        .integrator_for(&key)
        .map_err(ApiError::upstream)?
        .ok_or_else(unauthorized)
}

async fn approve_registration(
    State(s): State<AppState>,
    headers: HeaderMap,
    body: Result<Json<approve::ApproveRequest>, axum::extract::rejection::JsonRejection>,
) -> ApiResult<Json<approve::ApproveResponse>> {
    let key = bearer(&headers);
    let Json(req) = body.map_err(|e| ApiError::bad_request(e.body_text()))?;
    blocking(&s, move |s| {
        let integrator = authenticate(s, key)?;
        let t = find(s, &req.template_id, &req.template_version.to_string())
            .map_err(|_| ApiError::field("template_id", "unknown template version"))?;
        let salt = match &req.salt {
            Some(h) => {
                let mut out = [0u8; 32];
                if h.len() != 64 {
                    return Err(ApiError::field("salt", "expected 64 hex characters"));
                }
                for (i, b) in out.iter_mut().enumerate() {
                    *b = u8::from_str_radix(&h[2 * i..2 * i + 2], 16)
                        .map_err(|_| ApiError::field("salt", "expected 64 hex characters"))?;
                }
                out
            }
            None if req.transaction.is_some() => {
                return Err(ApiError::field(
                    "salt",
                    "send back the salt from the first call with the transaction",
                ))
            }
            None => (s.salt)(),
        };
        let st = status(s, t)?;
        let now = (s.clock)();
        let mut quote = approve::quote(t, st, s.fixtures.as_ref(), &req, &integrator, salt, now)?;
        if let Some(tx) = &req.transaction {
            let key = s.registrar.as_ref().ok_or_else(|| {
                ApiError::new(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "registrar_unavailable",
                    "no registrar key configured",
                )
            })?;
            let on_chain = s.chain.registrar().map_err(ApiError::upstream)?;
            let mine = bs58::encode(key.verifying_key().as_bytes()).into_string();
            if on_chain != mine {
                return Err(ApiError::new(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "registrar_unavailable",
                    "this server's key is not the configured registrar",
                ));
            }
            quote.approval = Some(approve::cosign(&quote, t, key, tx)?);
        }
        Ok(Json(quote))
    })
    .await
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DiscloseRequest {
    /// The committed parameter document, exactly as committed.
    parameters_json: String,
    salt: String,
}

async fn disclose(
    State(s): State<AppState>,
    headers: HeaderMap,
    Path(address): Path<String>,
    body: Result<Json<DiscloseRequest>, axum::extract::rejection::JsonRejection>,
) -> ApiResult<Json<Value>> {
    let key = bearer(&headers);
    let Json(req) = body.map_err(|e| ApiError::bad_request(e.body_text()))?;
    blocking(&s, move |s| {
        let integrator = authenticate(s, key)?;
        let r = s
            .chain
            .resolution(&address)
            .map_err(ApiError::upstream)?
            .ok_or_else(|| ApiError::not_found("no such registration"))?;
        if r.integrator != integrator {
            return Err(ApiError::not_found("no such registration"));
        }
        let mut salt = [0u8; 32];
        if req.salt.len() != 64 {
            return Err(ApiError::field("salt", "expected 64 hex characters"));
        }
        for (i, b) in salt.iter_mut().enumerate() {
            *b = u8::from_str_radix(&req.salt[2 * i..2 * i + 2], 16)
                .map_err(|_| ApiError::field("salt", "expected 64 hex characters"))?;
        }
        let c = trayse_commit::market_params_commitment(req.parameters_json.as_bytes(), &salt)
            .map_err(|e| ApiError::field("parameters_json", format!("{e:?}")))?;
        if hex(&c) != r.parameter_commitment {
            return Err(ApiError::field(
                "parameters_json",
                "does not match the record's parameter commitment",
            ));
        }
        s.store
            .put_disclosure(&address, &req.parameters_json, &req.salt)
            .map_err(ApiError::upstream)?;
        Ok(Json(json!({ "accepted": true, "resolution": address })))
    })
    .await
}

// ----------------------------------------------------------- resolutions

#[derive(Debug, Deserialize)]
struct ResolutionFilter {
    integrator: Option<String>,
    /// `id` or `id@version`.
    template: Option<String>,
    state: Option<String>,
    /// Registered at or after (Unix seconds).
    from: Option<i64>,
    /// Registered before (Unix seconds).
    to: Option<i64>,
    limit: Option<usize>,
    cursor: Option<usize>,
}

fn template_name(s: &Inner, r: &ResolutionView) -> Option<String> {
    s.catalog
        .iter()
        .find(|t| t.id == r.template_id && t.version == r.template_version)
        .map(|t| t.name.clone())
}

async fn list_resolutions(
    State(s): State<AppState>,
    Query(f): Query<ResolutionFilter>,
) -> ApiResult<Json<Value>> {
    blocking(&s, move |s| {
        let limit = f.limit.unwrap_or(50).clamp(1, 100);
        let start = f.cursor.unwrap_or(0);
        let mut all: Vec<ResolutionView> = s
            .chain
            .resolutions()
            .map_err(ApiError::upstream)?
            .into_iter()
            .filter(|r| f.integrator.as_ref().is_none_or(|i| *i == r.integrator))
            .filter(|r| {
                f.template.as_ref().is_none_or(|t| match t.split_once('@') {
                    Some((id, v)) => *id == r.template_id && v == r.template_version.to_string(),
                    None => *t == r.template_id,
                })
            })
            .filter(|r| f.state.as_ref().is_none_or(|x| *x == r.state))
            .filter(|r| f.from.is_none_or(|t| r.registered_at >= t))
            .filter(|r| f.to.is_none_or(|t| r.registered_at < t))
            .collect();
        all.sort_by(|a, b| {
            b.registered_at
                .cmp(&a.registered_at)
                .then(a.address.cmp(&b.address))
        });
        let total = all.len();
        let items: Vec<Value> = all
            .into_iter()
            .skip(start)
            .take(limit)
            .map(|r| {
                let mut v = serde_json::to_value(&r).expect("serialisable");
                v["template_name"] = json!(template_name(s, &r));
                v
            })
            .collect();
        let next = (start + items.len() < total).then_some(start + items.len());
        Ok(Json(
            json!({ "items": items, "total": total, "next_cursor": next }),
        ))
    })
    .await
}

async fn get_resolution(
    State(s): State<AppState>,
    Path(address): Path<String>,
) -> ApiResult<Json<Value>> {
    blocking(&s, move |s| {
        let r = s
            .chain
            .resolution(&address)
            .map_err(ApiError::upstream)?
            .ok_or_else(|| ApiError::not_found("no such resolution"))?;
        let mut v = serde_json::to_value(&r).map_err(|e| ApiError::internal(e.to_string()))?;
        v["template_name"] = json!(template_name(s, &r));
        Ok(Json(v))
    })
    .await
}

async fn get_evidence(
    State(s): State<AppState>,
    Path(address): Path<String>,
) -> ApiResult<Json<Value>> {
    blocking(&s, move |s| {
        let r = s
            .chain
            .resolution(&address)
            .map_err(ApiError::upstream)?
            .ok_or_else(|| ApiError::not_found("no such resolution"))?;
        if r.restricted {
            return Err(ApiError::new(
                StatusCode::FORBIDDEN,
                "restricted",
                "this registration's evidence is disclosed by its integrator",
            ));
        }
        let hash = r
            .evidence_hash
            .clone()
            .ok_or_else(|| ApiError::not_found("no outcome posted yet"))?;
        let stored = s
            .store
            .evidence(&address, &hash)
            .map_err(ApiError::upstream)?
            .ok_or_else(|| ApiError::not_found("the evidence bundle is not stored here"))?;
        // Serve only bytes that match the on-chain hash (T22).
        if hex(&trayse_commit::sha256(&stored.bytes)) != hash {
            return Err(ApiError::new(
                StatusCode::BAD_GATEWAY,
                "evidence_mismatch",
                "the stored bundle does not match the on-chain hash",
            ));
        }
        let bundle: Value =
            serde_json::from_slice(&stored.bytes).map_err(|e| ApiError::internal(e.to_string()))?;
        Ok(Json(json!({
            "resolution": address,
            "evidence_hash": hash,
            "location": stored.location,
            "bundle": bundle,
        })))
    })
    .await
}

async fn dispute_evidence(
    State(s): State<AppState>,
    headers: HeaderMap,
    Path(address): Path<String>,
    body: axum::body::Bytes,
) -> ApiResult<Json<Value>> {
    let key = bearer(&headers);
    blocking(&s, move |s| {
        authenticate(s, key)?;
        let r = s
            .chain
            .resolution(&address)
            .map_err(ApiError::upstream)?
            .ok_or_else(|| ApiError::not_found("no such resolution"))?;
        if r.state != "outcome_posted" && r.state != "disputed" {
            return Err(ApiError::new(
                StatusCode::CONFLICT,
                "not_disputable",
                format!("the record is {}", r.state),
            ));
        }
        let canonical = trayse_commit::canonicalize(&body)
            .map_err(|e| ApiError::field("document", format!("not valid JSON: {e:?}")))?;
        if canonical.len() > MAX_DISPUTE_EVIDENCE {
            return Err(ApiError::field(
                "document",
                format!("over {MAX_DISPUTE_EVIDENCE} bytes"),
            ));
        }
        let hash = hex(&trayse_commit::dispute_evidence_hash(&canonical)
            .map_err(|e| ApiError::field("document", format!("{e:?}")))?);
        let location = s
            .store
            .put_dispute_evidence(&address, &hash, &canonical)
            .map_err(ApiError::upstream)?;
        Ok(Json(json!({
            "resolution": address,
            "evidence_hash": hash,
            "location": location,
            "bytes": canonical.len(),
        })))
    })
    .await
}
