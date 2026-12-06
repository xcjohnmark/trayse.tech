//! Known-answer tests for the hashing helpers (task 1.1.3) and salted
//! commitments (task 1.1.4).
//!
//! Expected digests were computed independently of this crate with Python
//! 3.14 `hashlib.sha256` (script reproduced in the crate README): the
//! canonical bytes came from `json.dumps(obj, sort_keys=True,
//! separators=(",", ":"), ensure_ascii=False)` (identical to RFC 8785 output
//! for these inputs: ASCII keys, integers, plain strings). Content hashes are
//! `hashlib.sha256(canonical)`; commitments hash the framing
//! `u8 len(tag) ‖ tag ‖ u64_le len(content) ‖ content ‖ u8 len(salt) ‖ salt`.
//!
//! The Rust inputs below are deliberately written with different whitespace
//! and key order from the canonical form, so the tests also cover
//! canonicalise-then-hash.

use trayse_commit::{
    commitment_of_canonical, content_hash, dispute_evidence_hash, evidence_bundle_hash, jcs,
    market_params_commitment, question_text_commitment, rule_text_commitment, sha256,
    source_declaration_hash, template_spec_hash, Digest, Domain, Error, Salt,
};

fn hex(d: &Digest) -> String {
    d.iter().map(|b| format!("{b:02x}")).collect()
}

const SPEC: &str = r#"{
  "template_id": "football.match_result.ft",
  "version": 1,
  "status": "illustrative",
  "outcomes": [
    { "index": 0, "label": "Home win" },
    { "label": "Draw", "index": 1 },
    { "index": 2, "label": "Away win" }
  ]
}"#;
const SPEC_CANONICAL: &str = r#"{"outcomes":[{"index":0,"label":"Home win"},{"index":1,"label":"Draw"},{"index":2,"label":"Away win"}],"status":"illustrative","template_id":"football.match_result.ft","version":1}"#;

const SOURCE: &str = r#"{"version": 1.0, "source_id": "pyth.crypto.btc_usd", "kind": "price_feed",
  "fields": ["price", "conf", "publish_time"]}"#;

const EVIDENCE: &str = r#"{"version":1,"template_id":"crypto.price_at_time.gte","outcome":0,
  "reads":[{"provider":"pyth","fields":{"price":10150000000000,"expo":-8E0},
  "raw_sha256":"0000000000000000000000000000000000000000000000000000000000000000"}]}"#;

const DISPUTE: &str =
    r#"{"documents":["https:\/\/example.invalid\/report"],"claim":"wrong outcome"}"#;

const PARAMS: &str =
    r#"{ "kickoff_utc": 1798761600, "fixture_id": "fx-12345", "competition": "Premier League" }"#;

const QUESTION: &str = "Arsenal v Chelsea, Premier League, 2027-01-01: full-time result";
const RULE: &str =
    "Settles on the score at the end of regulation time. Extra time and penalties excluded.";

fn salt_a() -> Salt {
    core::array::from_fn(|i| i as u8)
}
const SALT_B: Salt = [0xab; 32];

#[test]
fn sha256_fips_180_2_abc() {
    // FIPS 180-2 Appendix B.1 example.
    assert_eq!(
        hex(&sha256(b"abc")),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn canonical_form_of_spec() {
    assert_eq!(
        jcs::canonicalize(SPEC.as_bytes()).unwrap(),
        SPEC_CANONICAL.as_bytes()
    );
}

#[test]
fn template_spec_kat() {
    let h = template_spec_hash(SPEC.as_bytes()).unwrap();
    assert_eq!(
        hex(&h),
        "976327f1b17cac8279a10672a9ae2229023457bb3ccb4969b5f648dff06766fd"
    );
    // The spec hash is plain SHA-256 of the canonical file (what `sha256sum`
    // prints for it), with no tag or framing.
    assert_eq!(sha256(SPEC_CANONICAL.as_bytes()), h);
    assert_eq!(
        hex(&template_spec_hash(b"{ }").unwrap()),
        "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"
    );
}

#[test]
fn source_declaration_kat() {
    assert_eq!(
        hex(&source_declaration_hash(SOURCE.as_bytes()).unwrap()),
        "25faa759d33dc9a226893ea7db13956efa187e09a1c9ebd3f4b36ad55c2beb7c"
    );
}

#[test]
fn evidence_bundle_kat() {
    assert_eq!(
        hex(&evidence_bundle_hash(EVIDENCE.as_bytes()).unwrap()),
        "bbd3845950f29968880abaf74a089fb624d99f8a13b5c9a85f276b170971d830"
    );
}

#[test]
fn dispute_evidence_kat() {
    assert_eq!(
        hex(&dispute_evidence_hash(DISPUTE.as_bytes()).unwrap()),
        "d74b53a982bf9c127e317af4c85ecb623cb980dd33208536fb670c090c6bf6b9"
    );
}

#[test]
fn content_hashes_equal_sha256_of_canonical_bytes() {
    type Helper = fn(&[u8]) -> Result<Digest, Error>;
    let helpers: [Helper; 5] = [
        content_hash,
        template_spec_hash,
        source_declaration_hash,
        evidence_bundle_hash,
        dispute_evidence_hash,
    ];
    for doc in [SPEC, SOURCE, EVIDENCE, DISPUTE, PARAMS] {
        let canonical = jcs::canonicalize(doc.as_bytes()).unwrap();
        for f in helpers {
            assert_eq!(f(doc.as_bytes()).unwrap(), sha256(&canonical));
        }
    }
}

#[test]
fn market_params_commitment_kat() {
    assert_eq!(
        hex(&market_params_commitment(PARAMS.as_bytes(), &salt_a()).unwrap()),
        "cd447c45ca475c70576387065d06a14bd505941eb33b5b8a9cdfb2e0780e8e08"
    );
    assert_eq!(
        hex(&market_params_commitment(PARAMS.as_bytes(), &SALT_B).unwrap()),
        "76ac8c70c8c2d2ac7206d6098a295c127186d6fed5e44c8f195644c9a1382d4c"
    );
}

#[test]
fn text_commitment_kats() {
    assert_eq!(
        hex(&question_text_commitment(QUESTION, &SALT_B)),
        "364a8bd0df19eb25e62ed6a3f01c8c625c401fef05dd0a270835e5b48acab654"
    );
    assert_eq!(
        hex(&rule_text_commitment(RULE, &salt_a())),
        "a6e7089736655a9c0174075529e54517db5d33645f83660092646eaea3ae348d"
    );
}

// --- Task 1.1.4: every input to a commitment changes the digest ----------

#[test]
fn changing_params_changes_commitment() {
    let base = market_params_commitment(PARAMS.as_bytes(), &SALT_B).unwrap();
    for changed in [
        r#"{"kickoff_utc":1798761601,"fixture_id":"fx-12345","competition":"Premier League"}"#,
        r#"{"kickoff_utc":1798761600,"fixture_id":"fx-12346","competition":"Premier League"}"#,
        r#"{"kickoff_utc":1798761600,"fixture_id":"fx-12345"}"#,
        r#"{"kickoff_utc":"1798761600","fixture_id":"fx-12345","competition":"Premier League"}"#,
    ] {
        assert_ne!(
            market_params_commitment(changed.as_bytes(), &SALT_B).unwrap(),
            base
        );
    }
    // Reformatting the same parameters does not change it.
    let same =
        r#"{"competition":"Premier League","fixture_id":"fx-12345","kickoff_utc":1.7987616e9}"#;
    assert_eq!(
        market_params_commitment(same.as_bytes(), &SALT_B).unwrap(),
        base
    );
}

#[test]
fn changing_salt_changes_commitment() {
    let base = market_params_commitment(PARAMS.as_bytes(), &SALT_B).unwrap();
    for i in 0..32 {
        let mut s = SALT_B;
        s[i] ^= 0x01;
        assert_ne!(
            market_params_commitment(PARAMS.as_bytes(), &s).unwrap(),
            base,
            "byte {i}"
        );
    }
    let q = question_text_commitment(QUESTION, &SALT_B);
    assert_ne!(question_text_commitment(QUESTION, &salt_a()), q);
}

#[test]
fn changing_text_changes_commitment() {
    let q = question_text_commitment(QUESTION, &SALT_B);
    assert_ne!(question_text_commitment("Arsenal v Chelsea", &SALT_B), q);
    // No Unicode normalisation: precomposed and decomposed forms differ.
    let nfc = question_text_commitment("Caf\u{e9}", &SALT_B);
    let nfd = question_text_commitment("Cafe\u{301}", &SALT_B);
    assert_ne!(nfc, nfd);
}

#[test]
fn changing_tag_changes_hash() {
    // The same canonical content and salt committed under every domain gives
    // different digests, so no commitment can be replayed across contexts.
    let content = jcs::canonicalize(PARAMS.as_bytes()).unwrap();
    let mut seen = Vec::new();
    for d in Domain::ALL {
        let h = commitment_of_canonical(d, &content, &SALT_B);
        assert!(!seen.contains(&h), "{d:?} collides");
        seen.push(h);
    }
    // A commitment is never equal to the plain content hash of the same bytes.
    assert_ne!(seen[0], sha256(&content));
    assert_ne!(seen[0], content_hash(PARAMS.as_bytes()).unwrap());
    // Question text and rule text with identical text and salt differ.
    assert_ne!(
        question_text_commitment(RULE, &SALT_B),
        rule_text_commitment(RULE, &SALT_B)
    );
}

#[test]
fn json_helpers_reject_invalid_json() {
    assert!(matches!(
        template_spec_hash(b"{\"a\":1,\"a\":1}"),
        Err(Error::DuplicateKey { .. })
    ));
    assert!(matches!(
        market_params_commitment(b"{", &SALT_B),
        Err(Error::UnexpectedEnd)
    ));
}

#[test]
fn lossy_numbers_cannot_collide_commitments() {
    // In plain RFC 8785 these two documents canonicalise identically, so
    // they would share a commitment. Exact mode rejects the lossy one.
    let a = br#"{"amount":9007199254740993}"#;
    let b = br#"{"amount":9007199254740992}"#;
    assert_eq!(
        market_params_commitment(a, &SALT_B),
        Err(Error::InexactNumber { offset: 10 })
    );
    assert!(market_params_commitment(b, &SALT_B).is_ok());
    assert_eq!(
        template_spec_hash(br#"{"x":1.00000000000000001}"#),
        Err(Error::InexactNumber { offset: 5 })
    );
    // Large integers as strings are exact and distinct.
    assert_ne!(
        market_params_commitment(br#"{"amount":"9007199254740993"}"#, &SALT_B).unwrap(),
        market_params_commitment(br#"{"amount":"9007199254740992"}"#, &SALT_B).unwrap()
    );
}
