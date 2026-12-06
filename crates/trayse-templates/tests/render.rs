//! Tasks 1.3.3-1.3.5: questions render from fields, deterministically, and the
//! rendering is covered by the template hash.

mod common;

use common::{read_template, vectors};
use trayse_templates::{render_to_canonical_json, Error, TemplateSpec};

const TEMPLATES: [&str; 5] = [
    "crypto.price_at_time.gte/1.json",
    "crypto.price_at_time.lt/1.json",
    "football.match_result.ft/1.json",
    "football.total_goals.ou/1.json",
    "football.btts/1.json",
];

#[test]
fn all_five_templates_load() {
    for t in TEMPLATES {
        let spec = TemplateSpec::load(&read_template(t)).unwrap_or_else(|e| panic!("{t}: {e}"));
        assert_eq!(format!("{}/{}.json", spec.template_id(), spec.version()), t);
    }
}

#[test]
fn render_vectors() {
    let vs = vectors();
    assert!(vs.len() >= 30);
    for v in vs {
        let spec = TemplateSpec::load(&read_template(&v.template)).unwrap();
        let got = spec.render(v.params_json.as_bytes(), v.derived_json.as_bytes());
        match (&v.expect, &v.expect_error, got) {
            (Some((q, outs)), None, Ok(r)) => {
                assert_eq!(&r.question, q, "{}", v.name);
                assert_eq!(&r.outcomes, outs, "{}", v.name);
            }
            (None, Some(msg), Err(e)) => {
                assert!(
                    e.to_string().contains(msg.as_str()),
                    "{}: got error {e}",
                    v.name
                )
            }
            (_, _, got) => panic!("{}: unexpected result {got:?}", v.name),
        }
    }
}

#[test]
fn rendering_is_deterministic() {
    for v in vectors().iter().filter(|v| v.expect.is_some()) {
        let spec = read_template(&v.template);
        let a =
            render_to_canonical_json(&spec, v.params_json.as_bytes(), v.derived_json.as_bytes())
                .unwrap();
        let b =
            render_to_canonical_json(&spec, v.params_json.as_bytes(), v.derived_json.as_bytes())
                .unwrap();
        assert_eq!(a, b);
        // The output is itself canonical JSON.
        assert_eq!(trayse_commit::canonicalize(&a).unwrap(), a);
    }
}

fn btc_params() -> &'static [u8] {
    br#"{"feed_id":"e62df6c8b4a85fe1a67db44dc12de5db330f7ac66b72dc658afedf0f4a415b43","strike":"100000","expiry_utc":1798732800}"#
}

/// The pattern lives inside the hashed specification: changing the wording
/// changes both the rendered text and the template hash.
#[test]
fn rendering_is_covered_by_the_template_hash() {
    let original = read_template("crypto.price_at_time.gte/1.json");
    let text = String::from_utf8(original.clone()).unwrap();
    let edited = text.replace(
        "Will {asset}/USD be at or above {strike} at {expiry_utc}?",
        "Will {asset}/USD be above {strike} at {expiry_utc}?",
    );
    assert_ne!(text, edited, "pattern not found");

    let a = TemplateSpec::load(&original).unwrap();
    let b = TemplateSpec::load(edited.as_bytes()).unwrap();
    assert_ne!(a.hash(), b.hash());
    assert_ne!(
        a.render(btc_params(), b"{}").unwrap().question,
        b.render(btc_params(), b"{}").unwrap().question
    );
    assert_eq!(
        a.hash(),
        trayse_commit::template_spec_hash(&original).unwrap()
    );

    // An outcome label is covered too.
    let edited_label = text.replacen("\"label\": \"Yes\"", "\"label\": \"Yes!\"", 1);
    assert_ne!(text, edited_label);
    assert_ne!(
        TemplateSpec::load(edited_label.as_bytes()).unwrap().hash(),
        a.hash()
    );

    // So is the renderer version: an unknown one is refused.
    let edited_renderer = text.replace("trayse.render.v1", "trayse.render.v2");
    assert!(matches!(
        TemplateSpec::load(edited_renderer.as_bytes()),
        Err(Error::UnsupportedRenderer(_))
    ));
}

/// Reformatting the file (whitespace, key order) changes neither the hash nor
/// the text, because the hash is over the RFC 8785 canonical form.
#[test]
fn formatting_does_not_change_hash_or_text() {
    let original = read_template("crypto.price_at_time.gte/1.json");
    let canonical = trayse_commit::canonicalize(&original).unwrap();
    assert_ne!(original, canonical);
    let a = TemplateSpec::load(&original).unwrap();
    let b = TemplateSpec::load(&canonical).unwrap();
    assert_eq!(a.hash(), b.hash());
    assert_eq!(
        a.render(btc_params(), b"{}").unwrap(),
        b.render(btc_params(), b"{}").unwrap()
    );
}

fn with_renderer(example: &[u8]) -> Vec<u8> {
    String::from_utf8(example.to_vec())
        .unwrap()
        .replacen(
            "\"pattern\":",
            "\"renderer\": \"trayse.render.v1\",\n    \"pattern\":",
            1,
        )
        .into_bytes()
}

/// Spec gap found by the semantic check: the §12.3 example's pattern uses
/// {competition} and {kickoff_date}, which it does not declare as parameters.
#[test]
fn spec_12_3_example_has_undeclared_placeholders() {
    let ex = with_renderer(&read_template(
        "examples/football.match_result.ft.example.json",
    ));
    assert_eq!(
        TemplateSpec::load(&ex).unwrap_err(),
        Error::UndeclaredPlaceholder("competition".into())
    );
}

/// The §12.4 example renders once a renderer is named. Its asset parameter
/// has no allowlist to derive from, so it is provider-derived: supplied in
/// the derived input, never by the creator.
#[test]
fn spec_12_4_example_renders() {
    let ex = with_renderer(&read_template(
        "examples/crypto.price_at_time.gte.example.json",
    ));
    let spec = TemplateSpec::load(&ex).unwrap();
    let r = spec
        .render(
            br#"{"feed_id":"e62df6c8b4a85fe1a67db44dc12de5db330f7ac66b72dc658afedf0f4a415b43","strike":"64000","expiry_utc":1798732800}"#,
            br#"{"asset":"BTC"}"#,
        )
        .unwrap();
    assert_eq!(
        r.question,
        "Will BTC/USD be at or above 64000 at 2026-12-31T16:00:00Z?"
    );
}

type Check = fn(&Error) -> bool;

#[test]
fn semantic_checks_reject_bad_specs() {
    let text = String::from_utf8(read_template("football.match_result.ft/1.json")).unwrap();
    let cases: [(&str, &str, Check); 5] = [
        ("{home_team} win", "{home_side} win", |e| {
            matches!(e, Error::UndeclaredPlaceholder(_))
        }),
        (
            "\"void_reason\": \"POSTPONED\"",
            "\"void_reason\": \"RAIN\"",
            |e| matches!(e, Error::UnlistedVoidReason(_)),
        ),
        (
            "\"resolution_deadline\": \"scheduled_kickoff_utc + 7 days\"",
            "\"resolution_deadline\": \"home_team + 7 days\"",
            |e| matches!(e, Error::BadTimeExpression(_)),
        ),
        ("\"index\": 2", "\"index\": 3", |e| {
            matches!(e, Error::BadOutcomes)
        }),
        (
            "\"derived_from\": \"fixture_id\",\n        \"description\": \"Home team",
            "\"derived_from\": \"away_team\",\n        \"description\": \"Home team",
            |e| matches!(e, Error::BadParameterDeclaration(_)),
        ),
    ];
    for (from, to, want) in cases {
        let edited = text.replacen(from, to, 1);
        assert_ne!(edited, text, "pattern not found: {from}");
        let err = TemplateSpec::load(edited.as_bytes()).unwrap_err();
        assert!(want(&err), "{from} -> {to}: got {err}");
    }
}

fn gte_text() -> String {
    String::from_utf8(read_template("crypto.price_at_time.gte/1.json")).unwrap()
}

/// `required: false` is honoured: an absent optional parameter is fine unless
/// a placeholder uses it.
#[test]
fn optional_parameters_are_honoured() {
    let with_optional = gte_text().replacen(
        "\"expiry_utc\": {",
        "\"note\": { \"type\": \"string\", \"required\": false },\n      \"expiry_utc\": {",
        1,
    );
    let spec = TemplateSpec::load(with_optional.as_bytes()).unwrap();
    let plain = spec.render(btc_params(), b"{}").unwrap();
    assert_eq!(
        plain.question,
        "Will BTC/USD be at or above 100000 at 2026-12-31T16:00:00Z?"
    );
    let with_note = br#"{"feed_id":"e62df6c8b4a85fe1a67db44dc12de5db330f7ac66b72dc658afedf0f4a415b43","strike":"100000","expiry_utc":1798732800,"note":"x"}"#;
    assert_eq!(spec.render(with_note, b"{}").unwrap(), plain);

    let used = with_optional.replace("at {expiry_utc}?\"", "at {expiry_utc} ({note})?\"");
    assert_ne!(used, with_optional);
    let spec = TemplateSpec::load(used.as_bytes()).unwrap();
    assert_eq!(
        spec.render(btc_params(), b"{}").unwrap_err(),
        Error::MissingParameter("note".into())
    );
    assert_eq!(
        spec.render(with_note, b"{}").unwrap().question,
        "Will BTC/USD be at or above 100000 at 2026-12-31T16:00:00Z (x)?"
    );
}

/// A derived parameter must come from a required creator parameter.
#[test]
fn derivation_source_must_be_required() {
    let text = String::from_utf8(read_template("football.match_result.ft/1.json")).unwrap();
    let edited = text.replacen(
        "\"type\": \"provider_fixture_ref\",\n        \"required\": true",
        "\"type\": \"provider_fixture_ref\",\n        \"required\": false",
        1,
    );
    assert_ne!(edited, text);
    assert!(matches!(
        TemplateSpec::load(edited.as_bytes()),
        Err(Error::BadParameterDeclaration(_))
    ));
}

/// Same-anchor timing must satisfy cutoff <= earliest < deadline.
#[test]
fn timing_order_is_checked() {
    let gte = gte_text();
    let ft = String::from_utf8(read_template("football.match_result.ft/1.json")).unwrap();
    let bad = [
        // earliest before cutoff
        gte.replace(
            "\"earliest_resolution\": \"expiry_utc\"",
            "\"earliest_resolution\": \"expiry_utc - 1 hours\"",
        ),
        // deadline equal to earliest
        gte.replace(
            "\"resolution_deadline\": \"expiry_utc + 24 hours\"",
            "\"resolution_deadline\": \"expiry_utc\"",
        ),
        // deadline before earliest
        ft.replace(
            "\"resolution_deadline\": \"scheduled_kickoff_utc + 7 days\"",
            "\"resolution_deadline\": \"scheduled_kickoff_utc + 100 minutes\"",
        ),
        // cutoff after earliest
        ft.replace(
            "\"trading_cutoff\": \"scheduled_kickoff_utc\"",
            "\"trading_cutoff\": \"scheduled_kickoff_utc + 2 hours\"",
        ),
    ];
    for t in &bad {
        assert!(t != &gte && t != &ft, "edit not applied");
        assert_eq!(
            TemplateSpec::load(t.as_bytes()).unwrap_err(),
            Error::BadTimingOrder
        );
    }
    // cutoff == earliest is allowed (the crypto templates do this).
    TemplateSpec::load(gte.as_bytes()).unwrap();
}
