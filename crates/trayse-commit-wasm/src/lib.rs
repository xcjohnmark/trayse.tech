//! WebAssembly bindings for [`trayse_commit`], used by the browser "Verify"
//! checks (spec §19, §23.5) and the TypeScript SDK.
//!
//! Every function takes and returns raw bytes (`Uint8Array` in JavaScript).
//! JSON documents and text are passed as their UTF-8 bytes rather than as JS
//! strings, because a JS string can hold unpaired surrogates that would be
//! silently replaced during conversion and so hash differently. Digests are
//! returned as 32-byte arrays; salts must be exactly 32 bytes.
//!
//! Content hashes (template specification, source declaration, evidence
//! bundle, dispute evidence) are plain SHA-256 of the canonical bytes;
//! commitments (market parameters, question text, rule text) are tagged and
//! salted. See the `trayse-commit` crate documentation.

use trayse_commit::{Domain, Salt, SALT_LEN};
use wasm_bindgen::prelude::*;

fn js_err(e: trayse_commit::Error) -> JsError {
    JsError::new(&e.to_string())
}

fn salt(bytes: &[u8]) -> Result<Salt, JsError> {
    Salt::try_from(bytes).map_err(|_| JsError::new(&format!("salt must be {SALT_LEN} bytes")))
}

fn text(bytes: &[u8]) -> Result<&str, JsError> {
    core::str::from_utf8(bytes).map_err(|_| js_err(trayse_commit::Error::InvalidUtf8))
}

fn domain(name: &str) -> Result<Domain, JsError> {
    Domain::ALL
        .into_iter()
        .find(|d| d.tag() == name)
        .ok_or_else(|| JsError::new("unknown domain tag"))
}

/// RFC 8785 canonical form of a UTF-8 JSON document, rejecting numbers whose
/// value would change (exact mode, used by every Trayse hash).
#[wasm_bindgen]
pub fn canonicalize(json: &[u8]) -> Result<Vec<u8>, JsError> {
    trayse_commit::canonicalize(json).map_err(js_err)
}

/// Plain RFC 8785 canonical form (numbers rounded to the nearest double).
/// For conformance checks only; not used by any Trayse hash.
#[wasm_bindgen(js_name = canonicalizeRfc8785)]
pub fn canonicalize_rfc8785(json: &[u8]) -> Result<Vec<u8>, JsError> {
    trayse_commit::jcs::canonicalize_with(json, trayse_commit::NumberMode::Rfc8785).map_err(js_err)
}

/// Plain SHA-256 (no framing).
#[wasm_bindgen]
pub fn sha256(data: &[u8]) -> Vec<u8> {
    trayse_commit::sha256(data).to_vec()
}

/// Template specification hash.
#[wasm_bindgen(js_name = templateSpecHash)]
pub fn template_spec_hash(json: &[u8]) -> Result<Vec<u8>, JsError> {
    trayse_commit::template_spec_hash(json)
        .map(|d| d.to_vec())
        .map_err(js_err)
}

/// Source capability declaration hash.
#[wasm_bindgen(js_name = sourceDeclarationHash)]
pub fn source_declaration_hash(json: &[u8]) -> Result<Vec<u8>, JsError> {
    trayse_commit::source_declaration_hash(json)
        .map(|d| d.to_vec())
        .map_err(js_err)
}

/// Evidence bundle hash.
#[wasm_bindgen(js_name = evidenceBundleHash)]
pub fn evidence_bundle_hash(json: &[u8]) -> Result<Vec<u8>, JsError> {
    trayse_commit::evidence_bundle_hash(json)
        .map(|d| d.to_vec())
        .map_err(js_err)
}

/// Dispute evidence hash.
#[wasm_bindgen(js_name = disputeEvidenceHash)]
pub fn dispute_evidence_hash(json: &[u8]) -> Result<Vec<u8>, JsError> {
    trayse_commit::dispute_evidence_hash(json)
        .map(|d| d.to_vec())
        .map_err(js_err)
}

/// Evidence hash of a Pyth-settled resolution record, from the 84-byte
/// price message of the update.
#[wasm_bindgen(js_name = pythPriceEvidenceHash)]
pub fn pyth_price_evidence_hash(price_message: &[u8]) -> Result<Vec<u8>, JsError> {
    let m: &[u8; trayse_commit::PYTH_PRICE_MESSAGE_LEN] = price_message
        .try_into()
        .map_err(|_| JsError::new("price message must be 84 bytes"))?;
    Ok(trayse_commit::pyth_price_evidence_hash(m).to_vec())
}

/// Salted commitment to market parameters (JSON).
#[wasm_bindgen(js_name = marketParamsCommitment)]
pub fn market_params_commitment(json: &[u8], salt_bytes: &[u8]) -> Result<Vec<u8>, JsError> {
    trayse_commit::market_params_commitment(json, &salt(salt_bytes)?)
        .map(|d| d.to_vec())
        .map_err(js_err)
}

/// Salted commitment to question text (UTF-8 bytes).
#[wasm_bindgen(js_name = questionTextCommitment)]
pub fn question_text_commitment(text_bytes: &[u8], salt_bytes: &[u8]) -> Result<Vec<u8>, JsError> {
    Ok(trayse_commit::question_text_commitment(text(text_bytes)?, &salt(salt_bytes)?).to_vec())
}

/// Salted commitment to custom rule text (UTF-8 bytes).
#[wasm_bindgen(js_name = ruleTextCommitment)]
pub fn rule_text_commitment(text_bytes: &[u8], salt_bytes: &[u8]) -> Result<Vec<u8>, JsError> {
    Ok(trayse_commit::rule_text_commitment(text(text_bytes)?, &salt(salt_bytes)?).to_vec())
}

/// Content hash of any JSON document: SHA-256 of its RFC 8785 canonical
/// bytes (no tag or framing).
#[wasm_bindgen(js_name = contentHash)]
pub fn content_hash(json: &[u8]) -> Result<Vec<u8>, JsError> {
    trayse_commit::content_hash(json)
        .map(|d| d.to_vec())
        .map_err(js_err)
}

/// Low-level salted commitment, by domain tag (e.g. `"trayse:v1:market-params"`),
/// to content that is already in final form: RFC 8785 canonical bytes for
/// market parameters, exact UTF-8 for text. The content is hashed as given;
/// prefer the typed helpers.
#[wasm_bindgen(js_name = commitmentOfCanonical)]
pub fn commitment_of_canonical(
    tag: &str,
    content: &[u8],
    salt_bytes: &[u8],
) -> Result<Vec<u8>, JsError> {
    Ok(trayse_commit::commitment_of_canonical(domain(tag)?, content, &salt(salt_bytes)?).to_vec())
}

/// All commitment domain tags, in [`Domain::ALL`] order.
#[wasm_bindgen(js_name = domainTags)]
pub fn domain_tags() -> Vec<String> {
    Domain::ALL.iter().map(|d| d.tag().to_string()).collect()
}

/// Format one double with the RFC 8785 / ECMAScript algorithm (for
/// cross-checking against the JS engine's `String(x)`).
#[wasm_bindgen(js_name = formatNumber)]
pub fn format_number(x: f64) -> Result<String, JsError> {
    trayse_commit::jcs::format_number(x).map_err(js_err)
}
