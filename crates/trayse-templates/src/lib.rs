//! Trayse template specifications (phase 1.3; product-detail.md §12, §12.10).
//!
//! * [`TemplateSpec::load`] parses a template specification (JSON, strict
//!   I-JSON through [`trayse_commit::jcs`]), computes its hash with
//!   [`trayse_commit::template_spec_hash`], and checks what JSON Schema cannot:
//!   every placeholder names a declared parameter, derivations point at real
//!   parameters, outcome indices run 0..n, timing expressions use timestamp
//!   parameters, every void reason in an edge case is a listed reason.
//! * [`TemplateSpec::render`] generates the question and outcome labels from
//!   the pattern, the creator's parameters and the provider-derived values
//!   (§12.10 principle 1). The output is deterministic: the same specification
//!   bytes and inputs give the same text on every platform, natively and in
//!   WebAssembly.
//! * [`manifest`] (not in WebAssembly builds) recomputes `templates/hashes.json`.
//!
//! # Rendering rules `trayse.render.v1` **[Proposed]**
//!
//! A specification names its rules in `question.renderer`. The name is inside
//! the hashed document, and the pattern and outcome labels are too, so the
//! rendering is covered by the template hash: changing either changes the hash.
//!
//! | Parameter type | JSON value | Rendered as |
//! |---|---|---|
//! | `string` | string, 1–120 characters, no control characters, no `{` `}`, no leading or trailing whitespace | the string, unchanged |
//! | `decimal` | canonical decimal string: `^(0\|[1-9][0-9]*)(\.[0-9]*[1-9])?$`, at most 40 characters, not zero | the string, unchanged (no rounding, no grouping, no currency symbol) |
//! | `timestamp` | integer Unix seconds, 0 to 253402300799 | ISO 8601 UTC with seconds: `2026-12-31T16:00:00Z` |
//! | `pyth_feed_id` | 64 lower-case hex characters, no `0x` | the string |
//! | `provider_fixture_ref` | string, 1–64 characters from `[A-Za-z0-9._:-]` | the string |
//!
//! Text also may not contain Unicode format characters that change how text
//! displays without being visible: U+200B–U+200F, U+202A–U+202E,
//! U+2060–U+2064, U+2066–U+2069 and U+FEFF.
//!
//! # Three kinds of parameter **[Proposed]**
//!
//! | Kind | Declared as | Comes from |
//! |---|---|---|
//! | Creator | no `derived_from` | `params_json`, typed by the creator. `required: true` must be present; `required: false` may be absent, unless a placeholder uses it, in which case rendering fails |
//! | Provider-derived | `derived_from`, no `derived_field` | `derived_json`, filled by the backend or resolver from the data source |
//! | Allowlist-derived | `derived_from` and `derived_field` | computed here from the template's own feed allowlist; never supplied |
//!
//! Derived values are never typed (§12.4): a derived name in `params_json` is
//! rejected, and so is a creator or allowlist-derived name in `derived_json`.
//! **The renderer cannot verify provider-derived values.** It checks their
//! type and form only; that `home_team` really is the home team of
//! `fixture_id` is the job of the backend that fetches it and of the resolver
//! and evidence bundle (§13.4). A derived parameter must be derived from a
//! required creator parameter.
//!
//! Timing: when `trading_cutoff`, `earliest_resolution` and
//! `resolution_deadline` use the same anchor parameter, their offsets must
//! satisfy cutoff <= earliest < deadline (checked pairwise at load).
//!
//! Unknown parameters are rejected. Pattern text outside placeholders is
//! copied byte for byte; there is no escaping and no Unicode normalisation.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::collections::BTreeMap;
use std::fmt;

use trayse_commit::jcs::{self, Value};
use trayse_commit::Digest;

#[cfg(not(target_arch = "wasm32"))]
pub mod manifest;
#[cfg(target_arch = "wasm32")]
mod wasm;

/// The only rendering rules this crate implements.
pub const RENDERER_V1: &str = "trayse.render.v1";

/// Largest timestamp accepted: 9999-12-31T23:59:59Z.
pub const MAX_TIMESTAMP: i64 = 253_402_300_799;

const MAX_STRING_CHARS: usize = 120;
const MAX_DECIMAL_LEN: usize = 40;
const MAX_FIXTURE_REF_LEN: usize = 64;

/// Errors from loading a specification or rendering a question.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The document is not strict I-JSON, or a number is not exact.
    Json(trayse_commit::Error),
    /// A required field is missing or has the wrong JSON type.
    Field(String),
    /// `question.renderer` is missing or names rules this crate does not implement.
    UnsupportedRenderer(String),
    /// A pattern or outcome label is malformed (unbalanced braces, bad name).
    BadPattern(String),
    /// A placeholder names a parameter the specification does not declare.
    UndeclaredPlaceholder(String),
    /// A parameter declaration is inconsistent (bad derivation, unknown type).
    BadParameterDeclaration(String),
    /// Outcomes are not indexed 0, 1, 2, ... in order.
    BadOutcomes,
    /// A timing expression does not parse or does not use a timestamp parameter.
    BadTimeExpression(String),
    /// The feed allowlist is malformed.
    BadAllowlist(String),
    /// An edge case names a void reason that `invalidation.reasons` does not list.
    UnlistedVoidReason(String),
    /// A supplied parameter is not declared by the template.
    UnknownParameter(String),
    /// A declared parameter was not supplied.
    MissingParameter(String),
    /// A parameter value is not valid for its type.
    InvalidParameter {
        /// Parameter name.
        name: String,
        /// What is wrong.
        reason: &'static str,
    },
    /// A feed identifier is not on the template's allowlist.
    NotOnAllowlist(String),
    /// A derived parameter was supplied in the creator's parameters.
    DerivedInParameters(String),
    /// A name in the derived input is not a provider-derived parameter.
    NotProviderDerived(String),
    /// Timing offsets on the same anchor are out of order.
    BadTimingOrder,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Json(e) => write!(f, "invalid JSON: {e}"),
            Error::Field(p) => write!(f, "missing or mistyped field: {p}"),
            Error::UnsupportedRenderer(r) => write!(f, "unsupported renderer: {r}"),
            Error::BadPattern(p) => write!(f, "malformed pattern: {p}"),
            Error::UndeclaredPlaceholder(n) => {
                write!(f, "placeholder names undeclared parameter: {n}")
            }
            Error::BadParameterDeclaration(n) => {
                write!(f, "inconsistent parameter declaration: {n}")
            }
            Error::BadOutcomes => f.write_str("outcomes must be indexed 0, 1, 2, ... in order"),
            Error::BadTimeExpression(t) => write!(f, "bad timing expression: {t}"),
            Error::BadAllowlist(m) => write!(f, "bad feed allowlist: {m}"),
            Error::UnlistedVoidReason(c) => {
                write!(f, "void reason not listed in invalidation: {c}")
            }
            Error::UnknownParameter(n) => write!(f, "unknown parameter: {n}"),
            Error::MissingParameter(n) => write!(f, "missing parameter: {n}"),
            Error::InvalidParameter { name, reason } => {
                write!(f, "invalid parameter {name}: {reason}")
            }
            Error::NotOnAllowlist(id) => write!(f, "feed id not on the template allowlist: {id}"),
            Error::DerivedInParameters(n) => {
                write!(
                    f,
                    "derived parameter may not be supplied by the creator: {n}"
                )
            }
            Error::NotProviderDerived(n) => {
                write!(f, "not a provider-derived parameter: {n}")
            }
            Error::BadTimingOrder => f.write_str(
                "timing must satisfy trading_cutoff <= earliest_resolution < resolution_deadline",
            ),
        }
    }
}

impl std::error::Error for Error {}

impl From<trayse_commit::Error> for Error {
    fn from(e: trayse_commit::Error) -> Self {
        Error::Json(e)
    }
}

/// Parameter types (`question.parameters.*.type`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamType {
    /// Free text taken from a data source (team, competition, asset).
    String,
    /// Canonical positive decimal string.
    Decimal,
    /// Unix seconds, UTC.
    Timestamp,
    /// Pyth feed identifier, 32 bytes as lower-case hex.
    PythFeedId,
    /// A data provider's fixture identifier.
    ProviderFixtureRef,
}

impl ParamType {
    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "string" => ParamType::String,
            "decimal" => ParamType::Decimal,
            "timestamp" => ParamType::Timestamp,
            "pyth_feed_id" => ParamType::PythFeedId,
            "provider_fixture_ref" => ParamType::ProviderFixtureRef,
            _ => return None,
        })
    }
}

/// Where a parameter's value comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamSource {
    /// Typed by the creator (`params_json`).
    Creator,
    /// Read from the data source by the backend or resolver (`derived_json`).
    Provider,
    /// Copied from the template's feed allowlist by the renderer.
    Allowlist,
}

/// One declared parameter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamDef {
    /// Its type.
    pub ty: ParamType,
    /// Typed by the creator.
    pub required: bool,
    /// The parameter it is derived from, if any.
    pub derived_from: Option<String>,
    /// The allowlist entry field it is copied from, if any.
    pub derived_field: Option<String>,
    /// Whether the value must be an identifier on the primary feed allowlist.
    pub on_allowlist: bool,
    /// If non-empty, the only values accepted.
    pub allowed_values: Vec<String>,
}

impl ParamDef {
    /// Where this parameter's value comes from.
    pub fn source(&self) -> ParamSource {
        match (&self.derived_from, &self.derived_field) {
            (None, _) => ParamSource::Creator,
            (Some(_), None) => ParamSource::Provider,
            (Some(_), Some(_)) => ParamSource::Allowlist,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Segment {
    Text(String),
    Param(String),
}

/// A loaded and checked template specification.
#[derive(Debug, Clone)]
pub struct TemplateSpec {
    template_id: String,
    version: u32,
    hash: Digest,
    pattern: Vec<Segment>,
    outcomes: Vec<Vec<Segment>>,
    params: BTreeMap<String, ParamDef>,
    /// feed_id -> (field -> value), string fields of each allowlist entry.
    allowlist: BTreeMap<String, BTreeMap<String, String>>,
}

/// A rendered question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendered {
    /// The question text.
    pub question: String,
    /// Outcome labels, by index.
    pub outcomes: Vec<String>,
}

fn obj<'a>(v: &'a Value, path: &str) -> Result<&'a [(String, Value)], Error> {
    match v {
        Value::Object(m) => Ok(m),
        _ => Err(Error::Field(path.to_string())),
    }
}

fn get<'a>(m: &'a [(String, Value)], key: &str) -> Option<&'a Value> {
    m.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

fn get_str<'a>(m: &'a [(String, Value)], key: &str, path: &str) -> Result<&'a str, Error> {
    match get(m, key) {
        Some(Value::String(s)) => Ok(s),
        _ => Err(Error::Field(format!("{path}.{key}"))),
    }
}

fn get_obj<'a>(
    m: &'a [(String, Value)],
    key: &str,
    path: &str,
) -> Result<&'a [(String, Value)], Error> {
    match get(m, key) {
        Some(Value::Object(o)) => Ok(o),
        _ => Err(Error::Field(format!("{path}.{key}"))),
    }
}

/// An exact integer from a JSON number, if it is one within `[min, max]`.
fn as_int(v: &Value, min: i64, max: i64) -> Option<i64> {
    match v {
        Value::Number(x) if x.fract() == 0.0 && *x >= min as f64 && *x <= max as f64 => {
            Some(*x as i64)
        }
        _ => None,
    }
}

fn is_name(s: &str) -> bool {
    let mut cs = s.chars();
    matches!(cs.next(), Some('a'..='z')) && cs.all(|c| matches!(c, 'a'..='z' | '0'..='9' | '_'))
}

fn parse_pattern(p: &str) -> Result<Vec<Segment>, Error> {
    let mut out = Vec::new();
    let mut rest = p;
    while !rest.is_empty() {
        match rest.find(['{', '}']) {
            None => {
                out.push(Segment::Text(rest.to_string()));
                break;
            }
            Some(i) => {
                if i > 0 {
                    out.push(Segment::Text(rest[..i].to_string()));
                }
                if rest.as_bytes()[i] == b'}' {
                    return Err(Error::BadPattern(p.to_string()));
                }
                let after = &rest[i + 1..];
                let end = after
                    .find('}')
                    .ok_or_else(|| Error::BadPattern(p.to_string()))?;
                let name = &after[..end];
                if !is_name(name) {
                    return Err(Error::BadPattern(p.to_string()));
                }
                out.push(Segment::Param(name.to_string()));
                rest = &after[end + 1..];
            }
        }
    }
    if out.is_empty() {
        return Err(Error::BadPattern(p.to_string()));
    }
    Ok(out)
}

fn check_placeholders(segs: &[Segment], params: &BTreeMap<String, ParamDef>) -> Result<(), Error> {
    for s in segs {
        if let Segment::Param(n) = s {
            if !params.contains_key(n) {
                return Err(Error::UndeclaredPlaceholder(n.clone()));
            }
        }
    }
    Ok(())
}

/// Parse `name` or `name (+|-) N (seconds|minutes|hours|days)`; returns the
/// anchor name and the offset in seconds.
pub fn parse_time_expression(e: &str) -> Option<(&str, i64)> {
    let parts: Vec<&str> = e.split(' ').collect();
    let anchor = *parts.first()?;
    if !is_name(anchor) {
        return None;
    }
    match parts.as_slice() {
        [_] => Some((anchor, 0)),
        [_, sign, n, unit] => {
            if n.is_empty()
                || !n.bytes().all(|b| b.is_ascii_digit())
                || (n.len() > 1 && n.starts_with('0'))
            {
                return None;
            }
            let n: i64 = n.parse().ok()?;
            let unit = match *unit {
                "seconds" => 1,
                "minutes" => 60,
                "hours" => 3_600,
                "days" => 86_400,
                _ => return None,
            };
            let secs = n.checked_mul(unit)?;
            match *sign {
                "+" => Some((anchor, secs)),
                "-" => Some((anchor, -secs)),
                _ => None,
            }
        }
        _ => None,
    }
}

impl TemplateSpec {
    /// Parse and check a template specification. The hash is computed over the
    /// exact input bytes' canonical form.
    pub fn load(json: &[u8]) -> Result<Self, Error> {
        let hash = trayse_commit::template_spec_hash(json)?;
        let doc = jcs::parse(json)?;
        let root = obj(&doc, "$")?;
        let template_id = get_str(root, "template_id", "$")?.to_string();
        let version = get(root, "version")
            .and_then(|v| as_int(v, 1, 65_535))
            .ok_or_else(|| Error::Field("$.version".into()))? as u32;

        let question = get_obj(root, "question", "$")?;
        let params = Self::load_params(get_obj(question, "parameters", "$.question")?)?;
        let pattern = parse_pattern(get_str(question, "pattern", "$.question")?)?;
        check_placeholders(&pattern, &params)?;

        let outcomes = match get(root, "outcomes") {
            Some(Value::Array(a)) if a.len() >= 2 => a,
            _ => return Err(Error::Field("$.outcomes".into())),
        };
        let mut labels = Vec::with_capacity(outcomes.len());
        for (i, o) in outcomes.iter().enumerate() {
            let o = obj(o, "$.outcomes[]")?;
            let index = get(o, "index").and_then(|v| as_int(v, 0, 15));
            if index != Some(i as i64) {
                return Err(Error::BadOutcomes);
            }
            let label = parse_pattern(get_str(o, "label", "$.outcomes[]")?)?;
            check_placeholders(&label, &params)?;
            labels.push(label);
        }

        let allowlist = Self::load_allowlist(root, &params)?;
        Self::check_timing(root, &params)?;
        Self::check_void_reasons(root)?;

        match get(question, "renderer") {
            Some(Value::String(r)) if r == RENDERER_V1 => {}
            Some(Value::String(r)) => return Err(Error::UnsupportedRenderer(r.clone())),
            _ => return Err(Error::UnsupportedRenderer("(missing)".into())),
        }

        Ok(TemplateSpec {
            template_id,
            version,
            hash,
            pattern,
            outcomes: labels,
            params,
            allowlist,
        })
    }

    fn load_params(m: &[(String, Value)]) -> Result<BTreeMap<String, ParamDef>, Error> {
        let mut params = BTreeMap::new();
        for (name, def) in m {
            let bad = || Error::BadParameterDeclaration(name.clone());
            if !is_name(name) {
                return Err(bad());
            }
            let d = obj(def, "$.question.parameters.*")?;
            let ty = ParamType::parse(get_str(d, "type", name)?).ok_or_else(bad)?;
            let required = match get(d, "required") {
                None => false,
                Some(Value::Bool(b)) => *b,
                Some(_) => return Err(bad()),
            };
            let opt_str = |k: &str| match get(d, k) {
                None => Ok(None),
                Some(Value::String(s)) => Ok(Some(s.clone())),
                Some(_) => Err(bad()),
            };
            let derived_from = opt_str("derived_from")?;
            let derived_field = opt_str("derived_field")?;
            let on_allowlist = match opt_str("allowlist")?.as_deref() {
                None => false,
                Some("primary") => true,
                Some(_) => return Err(bad()),
            };
            let allowed_values = match get(d, "allowed_values") {
                None => Vec::new(),
                Some(Value::Array(a)) if !a.is_empty() => {
                    let mut vs = Vec::new();
                    for v in a {
                        match v {
                            Value::String(s) if is_canonical_decimal(s) => vs.push(s.clone()),
                            _ => return Err(bad()),
                        }
                    }
                    vs
                }
                Some(_) => return Err(bad()),
            };
            if (required && derived_from.is_some())
                || (derived_field.is_some() && derived_from.is_none())
                || (on_allowlist && ty != ParamType::PythFeedId)
                || (!allowed_values.is_empty() && ty != ParamType::Decimal)
            {
                return Err(bad());
            }
            params.insert(
                name.clone(),
                ParamDef {
                    ty,
                    required,
                    derived_from,
                    derived_field,
                    on_allowlist,
                    allowed_values,
                },
            );
        }
        for (name, def) in &params {
            if let Some(src) = &def.derived_from {
                let src_def = params
                    .get(src)
                    .ok_or_else(|| Error::BadParameterDeclaration(name.clone()))?;
                if src == name
                    || src_def.derived_from.is_some()
                    || !src_def.required
                    || (def.derived_field.is_some() && !src_def.on_allowlist)
                {
                    return Err(Error::BadParameterDeclaration(name.clone()));
                }
            }
        }
        Ok(params)
    }

    fn load_allowlist(
        root: &[(String, Value)],
        params: &BTreeMap<String, ParamDef>,
    ) -> Result<BTreeMap<String, BTreeMap<String, String>>, Error> {
        let mut out = BTreeMap::new();
        let entries = get(root, "data_sources")
            .and_then(|d| match d {
                Value::Object(m) => get(m, "primary"),
                _ => None,
            })
            .and_then(|p| match p {
                Value::Object(m) => get(m, "feed_allowlist"),
                _ => None,
            });
        if let Some(entries) = entries {
            let Value::Array(entries) = entries else {
                return Err(Error::BadAllowlist("not an array".into()));
            };
            for e in entries {
                let e = obj(e, "$.data_sources.primary.feed_allowlist[]")?;
                let id = get_str(e, "feed_id", "feed_allowlist[]")?;
                if !is_feed_id(id) {
                    return Err(Error::BadAllowlist(format!("feed_id {id}")));
                }
                let fields: BTreeMap<String, String> = e
                    .iter()
                    .filter_map(|(k, v)| match v {
                        Value::String(s) => Some((k.clone(), s.clone())),
                        _ => None,
                    })
                    .collect();
                if out.insert(id.to_string(), fields).is_some() {
                    return Err(Error::BadAllowlist(format!("duplicate feed_id {id}")));
                }
            }
            if out.is_empty() {
                return Err(Error::BadAllowlist("empty".into()));
            }
        }
        for (name, def) in params {
            if def.on_allowlist && out.is_empty() {
                return Err(Error::BadAllowlist(format!(
                    "{name} needs a feed allowlist"
                )));
            }
            if let Some(field) = &def.derived_field {
                if let Some((id, _)) = out.iter().find(|(_, f)| !f.contains_key(field)) {
                    return Err(Error::BadAllowlist(format!(
                        "entry {id} has no field {field}"
                    )));
                }
            }
        }
        Ok(out)
    }

    fn check_timing(
        root: &[(String, Value)],
        params: &BTreeMap<String, ParamDef>,
    ) -> Result<(), Error> {
        let timing = get_obj(root, "timing", "$")?;
        let mut parsed = Vec::with_capacity(3);
        for key in [
            "trading_cutoff",
            "earliest_resolution",
            "resolution_deadline",
        ] {
            let e = get_str(timing, key, "$.timing")?;
            let (anchor, offset) =
                parse_time_expression(e).ok_or_else(|| Error::BadTimeExpression(e.to_string()))?;
            match params.get(anchor) {
                Some(d) if d.ty == ParamType::Timestamp => {}
                _ => return Err(Error::BadTimeExpression(e.to_string())),
            }
            parsed.push((anchor, offset));
        }
        let (cutoff, earliest, deadline) = (parsed[0], parsed[1], parsed[2]);
        let out_of_order = (cutoff.0 == earliest.0 && cutoff.1 > earliest.1)
            || (earliest.0 == deadline.0 && earliest.1 >= deadline.1)
            || (cutoff.0 == deadline.0 && cutoff.1 >= deadline.1);
        if out_of_order {
            return Err(Error::BadTimingOrder);
        }
        Ok(())
    }

    fn check_void_reasons(root: &[(String, Value)]) -> Result<(), Error> {
        let reasons = match get(root, "invalidation") {
            Some(Value::Object(m)) => match get(m, "reasons") {
                Some(Value::Array(a)) => a,
                _ => return Err(Error::Field("$.invalidation.reasons".into())),
            },
            _ => return Err(Error::Field("$.invalidation".into())),
        };
        let codes: Vec<&str> = reasons
            .iter()
            .filter_map(|r| match r {
                Value::String(s) => Some(s.as_str()),
                Value::Object(m) => match get(m, "code") {
                    Some(Value::String(s)) => Some(s.as_str()),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        if let Some(Value::Object(cases)) = get(root, "edge_cases") {
            for (_, case) in cases {
                if let Value::Object(c) = case {
                    if let Some(Value::String(code)) = get(c, "void_reason") {
                        if !codes.contains(&code.as_str()) {
                            return Err(Error::UnlistedVoidReason(code.clone()));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// `template_id`.
    pub fn template_id(&self) -> &str {
        &self.template_id
    }

    /// `version`.
    pub fn version(&self) -> u32 {
        self.version
    }

    /// `template_id@version`.
    pub fn reference(&self) -> String {
        format!("{}@{}", self.template_id, self.version)
    }

    /// SHA-256 of the specification's RFC 8785 canonical form
    /// ([`trayse_commit::template_spec_hash`]).
    pub fn hash(&self) -> Digest {
        self.hash
    }

    /// Declared parameters.
    pub fn parameters(&self) -> &BTreeMap<String, ParamDef> {
        &self.params
    }

    /// Render the question and outcome labels.
    ///
    /// `params_json` is a JSON object of the creator's parameters only.
    /// `derived_json` is a JSON object of the provider-derived values, filled
    /// by the backend or resolver from the data source (`{}` when the template
    /// has none). See the crate documentation for the three kinds of
    /// parameter; the renderer cannot verify provider-derived values.
    pub fn render(&self, params_json: &[u8], derived_json: &[u8]) -> Result<Rendered, Error> {
        let params_doc = jcs::parse(params_json)?;
        let params = obj(&params_doc, "parameters")?;
        let derived_doc = jcs::parse(derived_json)?;
        let derived = obj(&derived_doc, "derived")?;
        for (k, _) in params {
            match self.params.get(k) {
                None => return Err(Error::UnknownParameter(k.clone())),
                Some(d) if d.source() != ParamSource::Creator => {
                    return Err(Error::DerivedInParameters(k.clone()))
                }
                Some(_) => {}
            }
        }
        for (k, _) in derived {
            match self.params.get(k) {
                None => return Err(Error::UnknownParameter(k.clone())),
                Some(d) if d.source() != ParamSource::Provider => {
                    return Err(Error::NotProviderDerived(k.clone()))
                }
                Some(_) => {}
            }
        }
        let mut text: BTreeMap<&str, String> = BTreeMap::new();
        for (name, def) in &self.params {
            let input = match def.source() {
                ParamSource::Creator => params,
                ParamSource::Provider => derived,
                ParamSource::Allowlist => continue,
            };
            match get(input, name) {
                Some(v) => {
                    text.insert(name, self.render_value(name, def, v)?);
                }
                None if def.source() == ParamSource::Creator && !def.required => {}
                None => return Err(Error::MissingParameter(name.clone())),
            }
        }
        // Allowlist-derived values, from a required creator parameter (checked at load).
        for (name, def) in &self.params {
            let (Some(src), Some(field)) =
                (def.derived_from.as_deref(), def.derived_field.as_deref())
            else {
                continue;
            };
            let id = text
                .get(src)
                .ok_or_else(|| Error::MissingParameter(src.to_string()))?;
            let value = self
                .allowlist
                .get(id)
                .and_then(|e| e.get(field))
                .ok_or_else(|| Error::NotOnAllowlist(id.clone()))?
                .clone();
            check_string(name, &value)?;
            text.insert(name, value);
        }
        let fill = |segs: &[Segment]| -> Result<String, Error> {
            let mut out = String::new();
            for s in segs {
                match s {
                    Segment::Text(t) => out.push_str(t),
                    Segment::Param(p) => out.push_str(
                        text.get(p.as_str())
                            .ok_or_else(|| Error::MissingParameter(p.clone()))?,
                    ),
                }
            }
            Ok(out)
        };
        Ok(Rendered {
            question: fill(&self.pattern)?,
            outcomes: self
                .outcomes
                .iter()
                .map(|o| fill(o))
                .collect::<Result<_, _>>()?,
        })
    }

    fn render_value(&self, name: &str, def: &ParamDef, v: &Value) -> Result<String, Error> {
        let invalid = |reason| Error::InvalidParameter {
            name: name.to_string(),
            reason,
        };
        match def.ty {
            ParamType::Timestamp => {
                let t = as_int(v, 0, MAX_TIMESTAMP)
                    .ok_or_else(|| invalid("expected integer Unix seconds in range"))?;
                Ok(format_timestamp(t))
            }
            _ => {
                let Value::String(s) = v else {
                    return Err(invalid("expected a string"));
                };
                match def.ty {
                    ParamType::String => check_string(name, s)?,
                    ParamType::Decimal => {
                        if s.len() > MAX_DECIMAL_LEN || !is_canonical_decimal(s) {
                            return Err(invalid("expected a canonical decimal string"));
                        }
                        if !s.bytes().any(|b| (b'1'..=b'9').contains(&b)) {
                            return Err(invalid("must be greater than zero"));
                        }
                        if !def.allowed_values.is_empty()
                            && !def.allowed_values.iter().any(|a| a == s)
                        {
                            return Err(invalid("not one of the allowed values"));
                        }
                    }
                    ParamType::PythFeedId => {
                        if !is_feed_id(s) {
                            return Err(invalid("expected 64 lower-case hex characters"));
                        }
                        if def.on_allowlist && !self.allowlist.contains_key(s.as_str()) {
                            return Err(Error::NotOnAllowlist(s.clone()));
                        }
                    }
                    ParamType::ProviderFixtureRef => {
                        if s.is_empty()
                            || s.len() > MAX_FIXTURE_REF_LEN
                            || !s
                                .bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b"._:-".contains(&b))
                        {
                            return Err(invalid("expected 1-64 characters from [A-Za-z0-9._:-]"));
                        }
                    }
                    ParamType::Timestamp => unreachable!("handled above"),
                }
                Ok(s.clone())
            }
        }
    }
}

fn check_string(name: &str, s: &str) -> Result<(), Error> {
    let invalid = |reason| Error::InvalidParameter {
        name: name.to_string(),
        reason,
    };
    let n = s.chars().count();
    if n == 0 || n > MAX_STRING_CHARS {
        return Err(invalid("text must be 1-120 characters"));
    }
    if s.chars().any(|c| c.is_control() || c == '{' || c == '}') {
        return Err(invalid("text contains a control character or brace"));
    }
    if s.chars().any(is_hidden_format_char) {
        return Err(invalid(
            "text contains an invisible Unicode format character",
        ));
    }
    if s.starts_with(char::is_whitespace) || s.ends_with(char::is_whitespace) {
        return Err(invalid("text has leading or trailing whitespace"));
    }
    Ok(())
}

/// Zero-width and bidirectional format characters that can make displayed
/// text differ from what it says: U+200B–U+200F, U+202A–U+202E,
/// U+2060–U+2064, U+2066–U+2069 and U+FEFF.
pub fn is_hidden_format_char(c: char) -> bool {
    matches!(
        c,
        '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{2069}'
            | '\u{FEFF}'
    )
}

/// `^(0|[1-9][0-9]*)(\.[0-9]*[1-9])?$`
pub fn is_canonical_decimal(s: &str) -> bool {
    let (int, frac) = match s.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (s, None),
    };
    let int_ok = int == "0"
        || (!int.is_empty() && !int.starts_with('0') && int.bytes().all(|b| b.is_ascii_digit()));
    let frac_ok = match frac {
        None => true,
        Some(f) => !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()) && !f.ends_with('0'),
    };
    int_ok && frac_ok
}

fn is_feed_id(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// ISO 8601 UTC, `YYYY-MM-DDTHH:MM:SSZ`, for `0 <= t <= MAX_TIMESTAMP`
/// (proleptic Gregorian calendar, no leap seconds, as Unix time defines).
pub fn format_timestamp(t: i64) -> String {
    let days = t.div_euclid(86_400);
    let secs = t.rem_euclid(86_400);
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        secs / 3_600,
        secs % 3_600 / 60,
        secs % 60
    )
}

/// Load `spec_json`, render `params_json` (creator) and `derived_json`
/// (provider-derived, from the backend), and return the result as RFC 8785
/// canonical JSON: `{"outcomes":[...],"question":"...","template":"id@v",
/// "template_hash":"<hex>"}`. This is the function the WebAssembly build
/// exposes, so native and WebAssembly output can be compared byte for byte.
pub fn render_to_canonical_json(
    spec_json: &[u8],
    params_json: &[u8],
    derived_json: &[u8],
) -> Result<Vec<u8>, Error> {
    let spec = TemplateSpec::load(spec_json)?;
    let r = spec.render(params_json, derived_json)?;
    let v = Value::Object(vec![
        ("question".into(), Value::String(r.question)),
        (
            "outcomes".into(),
            Value::Array(r.outcomes.into_iter().map(Value::String).collect()),
        ),
        ("template".into(), Value::String(spec.reference())),
        ("template_hash".into(), Value::String(hex(&spec.hash()))),
    ]);
    Ok(v.to_canonical()?)
}

/// Lower-case hex.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps() {
        // Expected values computed independently with Python's datetime.
        for (t, s) in [
            (0, "1970-01-01T00:00:00Z"),
            (951_782_400, "2000-02-29T00:00:00Z"),
            (1_709_210_096, "2024-02-29T12:34:56Z"),
            (1_798_732_800, "2026-12-31T16:00:00Z"),
            (1_800_043_200, "2027-01-15T20:00:00Z"),
            (MAX_TIMESTAMP, "9999-12-31T23:59:59Z"),
        ] {
            assert_eq!(format_timestamp(t), s);
        }
    }

    #[test]
    fn hidden_format_characters() {
        for c in [
            '\u{200B}', '\u{200F}', '\u{202A}', '\u{202E}', '\u{2060}', '\u{2064}', '\u{2066}',
            '\u{2069}', '\u{FEFF}',
        ] {
            assert!(is_hidden_format_char(c), "{c:?}");
            assert!(check_string("t", &format!("Arsenal{c}")).is_err(), "{c:?}");
        }
        for c in ['\u{200A}', '\u{2010}', '\u{2065}', '\u{206A}', '\u{E9}'] {
            assert!(!is_hidden_format_char(c), "{c:?}");
        }
    }

    #[test]
    fn decimals() {
        for ok in ["0", "1", "100000", "0.5", "2.5", "64000.25", "10.01"] {
            assert!(is_canonical_decimal(ok), "{ok}");
        }
        for bad in [
            "", "01", "1.", ".5", "1.50", "-1", "+1", "1e3", "1,000", " 1", "0.0", "1.0",
        ] {
            assert!(!is_canonical_decimal(bad), "{bad}");
        }
    }

    #[test]
    fn time_expressions() {
        assert_eq!(parse_time_expression("expiry_utc"), Some(("expiry_utc", 0)));
        assert_eq!(
            parse_time_expression("expiry_utc + 24 hours"),
            Some(("expiry_utc", 86_400))
        );
        assert_eq!(parse_time_expression("k - 2 minutes"), Some(("k", -120)));
        for bad in [
            "",
            "Expiry",
            "x + 1.5 days",
            "x + 01 days",
            "x +  1 days",
            "x * 1 days",
            "x + 1 weeks",
        ] {
            assert_eq!(parse_time_expression(bad), None, "{bad}");
        }
    }

    #[test]
    fn patterns() {
        assert_eq!(
            parse_pattern("a {b} c").unwrap(),
            vec![
                Segment::Text("a ".into()),
                Segment::Param("b".into()),
                Segment::Text(" c".into())
            ]
        );
        for bad in ["{", "}", "a {B}", "a {}", "a {b", "a b}", "{a{b}}"] {
            assert!(parse_pattern(bad).is_err(), "{bad}");
        }
    }
}
