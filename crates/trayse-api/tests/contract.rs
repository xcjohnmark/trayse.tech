//! Phase 3.5.4 contract test: every response the API gives, in every case
//! below, validates against `openapi/protocol-v1.json` for its path, method
//! and status; every documented operation is exercised. The API runs
//! in-process against fake ports, so the test needs no network.
//!
//! Also checks the approval policy (3.5.2): the registrar co-signs exactly
//! the approved registration and nothing else.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

use anchor_lang::prelude::Pubkey;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use base64::Engine;
use ed25519_dalek::{SigningKey, Verifier};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

use trayse_api::catalog;
use trayse_api::ports::{
    Chain, FixtureOption, Fixtures, ResolutionView, Store, StoredEvidence, TemplateStatus,
};
use trayse_client::{trayse_markets as mkt, trayse_resolution as res};
use trayse_resolver::providers::hex;
use trayse_resolver::report::{MatchReport, MatchStatus};

const NOW: i64 = 1_796_700_000;
const KICKOFF: i64 = 1_796_751_900;
const KEY: &str = "test-integrator-key";

fn addr(n: u8) -> String {
    Pubkey::new_from_array([n; 32]).to_string()
}
fn registrar() -> SigningKey {
    SigningKey::from_bytes(&[42; 32])
}
fn app_integrator() -> String {
    trayse_client::pda::app_integrator().to_string()
}

// ------------------------------------------------------------------ fakes

struct FakeChain {
    deprecated: String,
    resolutions: Vec<ResolutionView>,
}

impl Chain for FakeChain {
    fn template_status(&self, address: &str) -> Result<TemplateStatus, String> {
        Ok(if address == self.deprecated {
            TemplateStatus::Deprecated
        } else {
            TemplateStatus::Active
        })
    }
    fn resolution(&self, address: &str) -> Result<Option<ResolutionView>, String> {
        Ok(self
            .resolutions
            .iter()
            .find(|r| r.address == address)
            .cloned())
    }
    fn resolutions(&self) -> Result<Vec<ResolutionView>, String> {
        Ok(self.resolutions.clone())
    }
    fn registrar(&self) -> Result<String, String> {
        Ok(bs58::encode(registrar().verifying_key().as_bytes()).into_string())
    }
}

fn report(provider: &str, id: &str) -> MatchReport {
    MatchReport {
        provider: provider.into(),
        fixture_id: id.into(),
        request: String::new(),
        read_at: NOW,
        response_sha256: "00".repeat(32),
        status: MatchStatus::NotStarted,
        provider_status: "TIMED".into(),
        provider_kickoff: Some(KICKOFF),
        actual_kickoff: None,
        home_team: "Villarreal CF".into(),
        away_team: "Sabah FK".into(),
        competition: "UEFA Champions League".into(),
        regulation: None,
    }
}

struct FakeFixtures;
impl Fixtures for FakeFixtures {
    fn on_date(&self, date: &str, _now: i64) -> Result<Vec<FixtureOption>, String> {
        if date == "2000-01-01" {
            return Err("provider unavailable".into());
        }
        Ok(vec![FixtureOption {
            fixture_id: "575413".into(),
            secondary_fixture_id: Some("1635749".into()),
            competition_code: "CL".into(),
            competition: "UEFA Champions League".into(),
            home_team: "Villarreal CF".into(),
            away_team: "Sabah FK".into(),
            scheduled_kickoff_utc: KICKOFF,
            status: "TIMED".into(),
        }])
    }
    fn resolve(&self, id: &str, _now: i64) -> Result<(MatchReport, MatchReport), String> {
        match id {
            "575413" => Ok((
                report("football-data.org", "575413"),
                report("api-football", "1635749"),
            )),
            _ => Err("no such fixture at the primary".into()),
        }
    }
}

#[derive(Default)]
struct FakeStore {
    evidence: HashMap<String, StoredEvidence>,
    disclosures: Mutex<Vec<String>>,
}
impl Store for FakeStore {
    fn integrator_for(&self, key_sha256: &str) -> Result<Option<String>, String> {
        Ok((key_sha256 == hex(&trayse_commit::sha256(KEY.as_bytes()))).then(app_integrator))
    }
    fn evidence(&self, resolution: &str, _hash: &str) -> Result<Option<StoredEvidence>, String> {
        Ok(self.evidence.get(resolution).cloned())
    }
    fn put_dispute_evidence(&self, _r: &str, hash: &str, _b: &[u8]) -> Result<String, String> {
        Ok(format!("ar://dispute-{}", &hash[..8]))
    }
    fn put_disclosure(&self, r: &str, _p: &str, _s: &str) -> Result<(), String> {
        self.disclosures.lock().unwrap().push(r.into());
        Ok(())
    }
}

fn view(n: u8, state: &str, restricted: bool, commitment: [u8; 32]) -> ResolutionView {
    let posted = state != "registered";
    ResolutionView {
        address: addr(n),
        integrator: app_integrator(),
        market_ref: addr(n + 100),
        template: addr(7),
        template_id: "football.match_result.ft".into(),
        template_version: 1,
        parameter_commitment: hex(&commitment),
        declared_creator: addr(9),
        outcome_count: 3,
        trading_cutoff: KICKOFF,
        earliest_resolution: KICKOFF + 6600,
        resolve_deadline: KICKOFF + 604_800,
        restricted,
        registered_at: NOW - i64::from(n),
        state: state.into(),
        posted: posted.then(|| json!({ "kind": "outcome", "index": 0 })),
        evidence_hash: posted.then(|| hex(&trayse_commit::sha256(&bundle_bytes()))),
        posted_by: posted.then(|| addr(8)),
        posted_at: posted.then_some(KICKOFF + 7000),
        dispute_deadline: posted.then_some(KICKOFF + 93_400),
        dispute_count: 0,
        ruling: "none".into(),
        final_result: None,
        final_at: None,
    }
}

fn bundle_bytes() -> Vec<u8> {
    trayse_commit::canonicalize(br#"{"schema":"trayse.evidence@1","reads":[]}"#).unwrap()
}

const SALT: [u8; 32] = [3; 32];
const DISCLOSED: &str =
    r#"{"parameters":{"fixture_id":"1"},"template":"football.match_result.ft@1"}"#;

fn app() -> axum::Router {
    let templates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates");
    let catalog = catalog::load(&templates).unwrap();
    let btts = catalog
        .iter()
        .find(|t| t.id == "football.btts")
        .unwrap()
        .address
        .clone();
    let commitment = trayse_commit::market_params_commitment(DISCLOSED.as_bytes(), &SALT).unwrap();
    let mut store = FakeStore::default();
    store.evidence.insert(
        addr(2),
        StoredEvidence {
            hash: String::new(),
            location: "ar://bundle".into(),
            bytes: bundle_bytes(),
        },
    );
    store.evidence.insert(
        addr(5),
        StoredEvidence {
            hash: String::new(),
            location: "ar://tampered".into(),
            bytes: b"{}".to_vec(),
        },
    );
    let state = Arc::new(trayse_api::Inner {
        catalog,
        chain: Arc::new(FakeChain {
            deprecated: btts,
            resolutions: vec![
                view(1, "registered", false, commitment),
                view(2, "outcome_posted", false, [1; 32]),
                view(3, "outcome_posted", true, [1; 32]),
                view(4, "final", false, [1; 32]),
                view(5, "outcome_posted", false, [1; 32]),
            ],
        }),
        fixtures: Arc::new(FakeFixtures),
        store: Arc::new(store),
        registrar: Some(registrar()),
        clock: Arc::new(|| NOW),
        salt: Arc::new(|| SALT),
        options_cache: Mutex::new(HashMap::new()),
    });
    trayse_api::router(state)
}

// --------------------------------------------------------------- contract

struct Contract {
    doc: Value,
    seen: BTreeSet<(String, String)>,
}

impl Contract {
    fn load() -> Self {
        let p =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../openapi/protocol-v1.json");
        Self {
            doc: serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap(),
            seen: BTreeSet::new(),
        }
    }

    fn template_for(&self, path: &str) -> String {
        let segs: Vec<&str> = path.trim_matches('/').split('/').collect();
        let mut best: Option<(usize, String)> = None;
        for (tpl, _) in self.doc["paths"].as_object().unwrap() {
            let t: Vec<&str> = tpl.trim_matches('/').split('/').collect();
            if t.len() != segs.len() {
                continue;
            }
            let mut literal = 0;
            let ok = t.iter().zip(&segs).all(|(a, b)| {
                if a.starts_with('{') {
                    true
                } else {
                    literal += usize::from(a == b);
                    a == b
                }
            });
            if ok && best.as_ref().is_none_or(|(l, _)| literal > *l) {
                best = Some((literal, tpl.clone()));
            }
        }
        best.unwrap_or_else(|| panic!("{path} is not in the OpenAPI document"))
            .1
    }

    fn check(&mut self, method: &str, path: &str, status: StatusCode, body: &Value) {
        let tpl = self.template_for(path.split('?').next().unwrap());
        let op = &self.doc["paths"][&tpl][method];
        assert!(op.is_object(), "{method} {tpl} not documented");
        let mut resp = op["responses"][status.as_str()].clone();
        assert!(
            resp.is_object(),
            "{method} {tpl}: status {status} not documented"
        );
        if let Some(r) = resp["$ref"].as_str() {
            let name = r.rsplit('/').next().unwrap();
            resp = self.doc["components"]["responses"][name].clone();
        }
        let schema = resp["content"]["application/json"]["schema"].clone();
        let root = json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "allOf": [schema],
            "components": self.doc["components"],
        });
        let v = jsonschema::validator_for(&root).expect("valid schema");
        let errors: Vec<String> = v
            .iter_errors(body)
            .map(|e| format!("{e} at {}", e.instance_path))
            .collect();
        assert!(
            errors.is_empty(),
            "{method} {path} {status}: body does not match the document: {errors:?}\n{body}"
        );
        self.seen.insert((method.into(), tpl));
    }

    fn assert_all_operations_seen(&self) {
        for (tpl, ops) in self.doc["paths"].as_object().unwrap() {
            for m in ops.as_object().unwrap().keys() {
                assert!(
                    self.seen.contains(&(m.clone(), tpl.clone())),
                    "{m} {tpl} documented but never exercised"
                );
            }
        }
    }
}

async fn call(
    app: &axum::Router,
    c: &mut Contract,
    method: &str,
    path: &str,
    auth: bool,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut req = Request::builder()
        .method(method.to_uppercase().as_str())
        .uri(format!("/protocol/v1{path}"));
    if auth {
        req = req.header("authorization", format!("Bearer {KEY}"));
    }
    let req = match body {
        Some(b) => req
            .header("content-type", "application/json")
            .body(Body::from(b.to_string())),
        None => req.body(Body::empty()),
    }
    .unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let v: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    c.check(method, path, status, &v);
    (status, v)
}

fn approve_body(extra: Value) -> Value {
    let mut b = json!({
        "integrator": app_integrator(),
        "market_ref": addr(200),
        "template_id": "football.match_result.ft",
        "template_version": 1,
        "parameters": { "fixture_id": "575413" },
        "declared_creator": addr(9),
    });
    for (k, v) in extra.as_object().unwrap() {
        b[k] = v.clone();
    }
    b
}

fn h32(s: &str) -> [u8; 32] {
    let mut o = [0u8; 32];
    for (i, b) in o.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap();
    }
    o
}

/// A create_market message for a quote, with knobs to break it.
fn create_market_message(
    q: &Value,
    fee_payer_is_registrar: bool,
    commitment_override: Option<[u8; 32]>,
) -> String {
    let creator = trayse_resolver::chain::pubkey(q["declared_creator"].as_str().unwrap()).unwrap();
    let market = trayse_resolver::chain::pubkey(q["market_ref"].as_str().unwrap()).unwrap();
    let reg = Pubkey::new_from_array(registrar().verifying_key().to_bytes());
    let id = catalog::padded_id("football.match_result.ft");
    let ix = trayse_client::instruction(
        mkt::ID,
        mkt::client::accounts::CreateMarket {
            creator,
            config: trayse_client::pda::app_config(),
            creator_account: trayse_client::pda::creator(&creator),
            channel: None,
            market,
            integrator_authority: trayse_client::pda::integrator_authority(),
            resolution_config: trayse_client::pda::resolution_config(),
            integrator: trayse_client::pda::app_integrator(),
            template: trayse_client::pda::template(&id, 1),
            registrar: Some(reg),
            resolution: trayse_client::pda::market_resolution(&market),
            resolution_event_authority: trayse_client::pda::event_authority(&res::ID),
            resolution_program: res::ID,
            system_program: anchor_lang::system_program::ID,
            event_authority: trayse_client::pda::event_authority(&mkt::ID),
            program: mkt::ID,
        },
        mkt::client::args::CreateMarket {
            _args: mkt::types::CreateMarketArgs {
                visibility: mkt::types::Visibility::Public,
                question_commitment: h32(q["question_commitment"].as_str().unwrap()),
                rule_commitment: [0; 32],
                template_id: id,
                template_version: 1,
                parameter_commitment: commitment_override
                    .unwrap_or_else(|| h32(q["parameter_commitment"].as_str().unwrap())),
                outcome_count: q["outcome_count"].as_u64().unwrap() as u8,
                trading_cutoff: q["trading_cutoff"].as_i64().unwrap(),
                earliest_resolution: q["earliest_resolution"].as_i64().unwrap(),
                resolve_deadline: q["resolve_deadline"].as_i64().unwrap(),
                restricted: false,
                price: mkt::types::ResolutionPriceParams {
                    feed_id: [0; 32],
                    strike_price: 0,
                    strike_expo: 0,
                },
            },
        },
    );
    let payer = if fee_payer_is_registrar { reg } else { creator };
    let msg = solana_message::Message::new_with_blockhash(
        &[ix],
        Some(&payer),
        &solana_hash::Hash::new_from_array([7; 32]),
    );
    base64::engine::general_purpose::STANDARD.encode(msg.serialize())
}

fn register_resolution_message(q: &Value) -> String {
    let creator = trayse_resolver::chain::pubkey(q["declared_creator"].as_str().unwrap()).unwrap();
    // The integrator's own authority pays; the registrar only co-signs.
    let authority = Pubkey::new_from_array([77; 32]);
    let integrator = trayse_client::pda::app_integrator();
    let market_ref = trayse_resolver::chain::decode32(q["market_ref"].as_str().unwrap()).unwrap();
    let reg = Pubkey::new_from_array(registrar().verifying_key().to_bytes());
    let id = catalog::padded_id("football.match_result.ft");
    let ix = trayse_client::instruction(
        res::ID,
        res::client::accounts::RegisterResolution {
            authority,
            payer: authority,
            config: trayse_client::pda::resolution_config(),
            integrator,
            template: trayse_client::pda::template(&id, 1),
            registrar: Some(reg),
            resolution: trayse_client::pda::resolution(&integrator, &market_ref),
            system_program: anchor_lang::system_program::ID,
            event_authority: trayse_client::pda::event_authority(&res::ID),
            program: res::ID,
        },
        res::client::args::RegisterResolution {
            _args: res::types::RegisterResolutionArgs {
                market_ref,
                template_id: id,
                template_version: 1,
                parameter_commitment: h32(q["parameter_commitment"].as_str().unwrap()),
                declared_creator: creator,
                outcome_count: q["outcome_count"].as_u64().unwrap() as u8,
                trading_cutoff: q["trading_cutoff"].as_i64().unwrap(),
                earliest_resolution: q["earliest_resolution"].as_i64().unwrap(),
                resolve_deadline: q["resolve_deadline"].as_i64().unwrap(),
                restricted: false,
                price: res::types::PriceParams {
                    feed_id: [0; 32],
                    strike_price: 0,
                    strike_expo: 0,
                },
            },
        },
    );
    let msg = solana_message::Message::new_with_blockhash(
        &[ix],
        Some(&authority),
        &solana_hash::Hash::new_from_array([7; 32]),
    );
    base64::engine::general_purpose::STANDARD.encode(msg.serialize())
}

fn verify_approval(q: &Value, tx_b64: &str) {
    let a = &q["approval"];
    let sig: [u8; 64] = bs58::decode(a["signature"].as_str().unwrap())
        .into_vec()
        .unwrap()
        .try_into()
        .unwrap();
    let msg = base64::engine::general_purpose::STANDARD
        .decode(tx_b64)
        .unwrap();
    registrar()
        .verifying_key()
        .verify(&msg, &ed25519_dalek::Signature::from_bytes(&sig))
        .unwrap();
}

#[tokio::test]
async fn every_response_matches_the_openapi_document() {
    let app = app();
    let mut c = Contract::load();

    // Templates.
    let (s, v) = call(&app, &mut c, "get", "/templates", false, None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["items"].as_array().unwrap().len(), 5);
    let (_, v) = call(
        &app,
        &mut c,
        "get",
        "/templates?category=sports/football&status=active",
        false,
        None,
    )
    .await;
    assert_eq!(
        v["items"].as_array().unwrap().len(),
        2,
        "btts is deprecated in the fake"
    );
    let (s, v) = call(
        &app,
        &mut c,
        "get",
        "/templates/football.match_result.ft/1",
        false,
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        v["spec_sha256"],
        "5ebe38f3ed21bf097204d5128e88430352b33822045e34461065feaa3c0f7538"
    );
    assert!(v["parameter_schema"]["fixture_id"].is_object());
    let (s, _) = call(&app, &mut c, "get", "/templates/nope/1", false, None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);

    // Options.
    let (s, v) = call(
        &app,
        &mut c,
        "get",
        "/templates/football.match_result.ft/1/options?date=2026-12-08",
        false,
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["items"][0]["secondary_fixture_id"], "1635749");
    let (s, _) = call(
        &app,
        &mut c,
        "get",
        "/templates/football.match_result.ft/1/options?date=8-12-2026",
        false,
        None,
    )
    .await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    let (s, _) = call(
        &app,
        &mut c,
        "get",
        "/templates/football.match_result.ft/1/options?date=2000-01-01",
        false,
        None,
    )
    .await;
    assert_eq!(s, StatusCode::SERVICE_UNAVAILABLE);
    let (s, v) = call(
        &app,
        &mut c,
        "get",
        "/templates/crypto.price_at_time.gte/1/options",
        false,
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["parameter"], "feed_id");

    // Approval: authentication and validation.
    let (s, _) = call(
        &app,
        &mut c,
        "post",
        "/registrations/approve",
        false,
        Some(approve_body(json!({}))),
    )
    .await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _) = call(
        &app,
        &mut c,
        "post",
        "/registrations/approve",
        true,
        Some(json!({ "nonsense": 1 })),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, v) = call(
        &app,
        &mut c,
        "post",
        "/registrations/approve",
        true,
        Some(approve_body(
            json!({ "parameters": { "fixture_id": "575413", "home_team": "X" } }),
        )),
    )
    .await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(v["error"]["fields"][0]["field"], "parameters.home_team");
    let (s, _) = call(
        &app,
        &mut c,
        "post",
        "/registrations/approve",
        true,
        Some(approve_body(
            json!({ "parameters": { "fixture_id": "999" } }),
        )),
    )
    .await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    let (s, v) = call(
        &app,
        &mut c,
        "post",
        "/registrations/approve",
        true,
        Some(approve_body(json!({ "template_id": "football.btts" }))),
    )
    .await;
    assert_eq!(s, StatusCode::CONFLICT);
    assert_eq!(v["error"]["code"], "template_deprecated");
    let (s, _) = call(
        &app,
        &mut c,
        "post",
        "/registrations/approve",
        true,
        Some(approve_body(
            json!({ "template_id": "crypto.price_at_time.gte", "parameters": {} }),
        )),
    )
    .await;
    assert_eq!(
        s,
        StatusCode::UNPROCESSABLE_ENTITY,
        "permissionless templates need no approval"
    );
    let (s, _) = call(
        &app,
        &mut c,
        "post",
        "/registrations/approve",
        true,
        Some(approve_body(json!({ "integrator": addr(66) }))),
    )
    .await;
    assert_eq!(s, StatusCode::FORBIDDEN);

    // Approval: quote, then co-signature.
    let (s, q) = call(
        &app,
        &mut c,
        "post",
        "/registrations/approve",
        true,
        Some(approve_body(json!({}))),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert!(q["approval"].is_null());
    assert_eq!(q["salt"], hex(&SALT));
    assert_eq!(q["parameters"]["secondary_fixture_id"], "1635749");
    assert_eq!(q["trading_cutoff"], KICKOFF);
    let pc = trayse_commit::market_params_commitment(
        q["parameters_json"].as_str().unwrap().as_bytes(),
        &SALT,
    )
    .unwrap();
    assert_eq!(q["parameter_commitment"], hex(&pc));

    let tx = create_market_message(&q, false, None);
    let (s, a) = call(
        &app,
        &mut c,
        "post",
        "/registrations/approve",
        true,
        Some(approve_body(
            json!({ "salt": q["salt"], "transaction": tx }),
        )),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{a}");
    verify_approval(&a, &tx);

    let tx = register_resolution_message(&q);
    let (s, v) = call(
        &app,
        &mut c,
        "post",
        "/registrations/approve",
        true,
        Some(approve_body(
            json!({ "salt": q["salt"], "transaction": tx }),
        )),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "register_resolution: {v}");
    verify_approval(&v, &tx);

    // Refused messages.
    for (tx, why) in [
        (create_market_message(&q, true, None), "fee payer"),
        (
            create_market_message(&q, false, Some([9; 32])),
            "parameter_commitment",
        ),
    ] {
        let (s, v) = call(
            &app,
            &mut c,
            "post",
            "/registrations/approve",
            true,
            Some(approve_body(
                json!({ "salt": q["salt"], "transaction": tx }),
            )),
        )
        .await;
        assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(
            v["error"]["fields"][0]["reason"]
                .as_str()
                .unwrap()
                .contains(why),
            "{v}"
        );
    }
    let (s, _) = call(
        &app,
        &mut c,
        "post",
        "/registrations/approve",
        true,
        Some(approve_body(
            json!({ "transaction": create_market_message(&q, false, None) }),
        )),
    )
    .await;
    assert_eq!(
        s,
        StatusCode::UNPROCESSABLE_ENTITY,
        "a transaction without its salt"
    );

    // Resolutions.
    let (s, v) = call(&app, &mut c, "get", "/resolutions", false, None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["total"], 5);
    assert_eq!(
        v["items"][0]["template_name"],
        "Football: full-time match result"
    );
    let (_, v) = call(
        &app,
        &mut c,
        "get",
        "/resolutions?state=outcome_posted&limit=2",
        false,
        None,
    )
    .await;
    assert_eq!(v["total"], 3);
    assert_eq!(v["next_cursor"], 2);
    let (_, v) = call(
        &app,
        &mut c,
        "get",
        "/resolutions?state=outcome_posted&limit=2&cursor=2",
        false,
        None,
    )
    .await;
    assert!(v["next_cursor"].is_null());
    let (s, _) = call(
        &app,
        &mut c,
        "get",
        &format!("/resolutions/{}", addr(4)),
        false,
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let (s, _) = call(
        &app,
        &mut c,
        "get",
        &format!("/resolutions/{}", addr(99)),
        false,
        None,
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);

    // Evidence.
    let (s, v) = call(
        &app,
        &mut c,
        "get",
        &format!("/resolutions/{}/evidence", addr(2)),
        false,
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["bundle"]["schema"], "trayse.evidence@1");
    let (s, _) = call(
        &app,
        &mut c,
        "get",
        &format!("/resolutions/{}/evidence", addr(1)),
        false,
        None,
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND, "not posted yet");
    let (s, _) = call(
        &app,
        &mut c,
        "get",
        &format!("/resolutions/{}/evidence", addr(3)),
        false,
        None,
    )
    .await;
    assert_eq!(s, StatusCode::FORBIDDEN, "restricted");
    let (s, _) = call(
        &app,
        &mut c,
        "get",
        &format!("/resolutions/{}/evidence", addr(5)),
        false,
        None,
    )
    .await;
    assert_eq!(
        s,
        StatusCode::BAD_GATEWAY,
        "stored bytes do not match the hash"
    );

    // Dispute evidence.
    let doc = json!({ "statement": "the official site lists 1-1", "url": "https://example.org" });
    let (s, v) = call(
        &app,
        &mut c,
        "post",
        &format!("/resolutions/{}/dispute-evidence", addr(2)),
        true,
        Some(doc.clone()),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let canonical = trayse_commit::canonicalize(doc.to_string().as_bytes()).unwrap();
    assert_eq!(
        v["evidence_hash"],
        hex(&trayse_commit::dispute_evidence_hash(&canonical).unwrap())
    );
    let (s, _) = call(
        &app,
        &mut c,
        "post",
        &format!("/resolutions/{}/dispute-evidence", addr(1)),
        true,
        Some(doc.clone()),
    )
    .await;
    assert_eq!(s, StatusCode::CONFLICT);
    let (s, _) = call(
        &app,
        &mut c,
        "post",
        &format!("/resolutions/{}/dispute-evidence", addr(2)),
        false,
        Some(doc),
    )
    .await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);

    // Disclosure.
    let body = json!({ "parameters_json": DISCLOSED, "salt": hex(&SALT) });
    let (s, _) = call(
        &app,
        &mut c,
        "post",
        &format!("/registrations/{}/disclose", addr(1)),
        true,
        Some(body),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let bad = json!({ "parameters_json": DISCLOSED.replace('1', "2"), "salt": hex(&SALT) });
    let (s, _) = call(
        &app,
        &mut c,
        "post",
        &format!("/registrations/{}/disclose", addr(1)),
        true,
        Some(bad),
    )
    .await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    let (s, _) = call(
        &app,
        &mut c,
        "post",
        &format!("/registrations/{}/disclose", addr(99)),
        true,
        Some(json!({ "parameters_json": DISCLOSED, "salt": hex(&SALT) })),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);

    c.assert_all_operations_seen();
}

/// The checker itself rejects bodies that break the document.
#[test]
#[should_panic(expected = "does not match the document")]
fn contract_check_rejects_a_wrong_body() {
    let mut c = Contract::load();
    // `funds_could_have_moved` must be false.
    let body = json!({ "error": { "code": "not_found", "message": "x", "fields": [], "funds_could_have_moved": true } });
    c.check("get", "/templates/x/1", StatusCode::NOT_FOUND, &body);
}

#[test]
#[should_panic(expected = "does not match the document")]
fn contract_check_rejects_a_missing_field() {
    let mut c = Contract::load();
    c.check(
        "get",
        "/resolutions",
        StatusCode::OK,
        &json!({ "items": [], "total": 0 }),
    );
}
