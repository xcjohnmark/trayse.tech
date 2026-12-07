//! SHA-256 content hashes and domain-separated salted commitments.
//!
//! * **Content hashes** (template specifications, source declarations,
//!   evidence bundles, dispute evidence): plain `SHA-256(canonical bytes)`,
//!   with no tag or framing, as spec §12.3, §13.4 and §23.5 require. Anyone
//!   can verify one with `sha256sum` over the RFC 8785 canonical file.
//! * **Salted commitments** (market parameters, question text, custom rule
//!   text): `SHA-256( u8 tag_len ‖ tag ‖ u64_le content_len ‖ content ‖
//!   u8 salt_len ‖ salt )` with a distinct tag per use (task 1.1.4). Tags,
//!   framing and the 32-byte salt length are **[Proposed]**.

use alloc::vec::Vec;

use sha2::{Digest as _, Sha256};

use crate::{jcs, Error};

/// Length of a SHA-256 digest in bytes.
pub const DIGEST_LEN: usize = 32;

/// Length of a commitment salt in bytes. **[Proposed]**
pub const SALT_LEN: usize = 32;

/// A SHA-256 digest.
pub type Digest = [u8; DIGEST_LEN];

/// A commitment salt. Must be generated with a cryptographically secure
/// random number generator.
pub type Salt = [u8; SALT_LEN];

/// What a salted commitment is for. Each domain has its own tag, so a
/// commitment computed for one domain is never valid for another.
/// **[Proposed]** tag strings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Domain {
    /// Market parameters (spec §23.5 step 5, §24.1). Canonical JSON.
    MarketParams,
    /// Market question text (spec §24.1). UTF-8 text.
    QuestionText,
    /// Custom rule text (spec §24.1). UTF-8 text.
    RuleText,
}

impl Domain {
    /// Every domain, for tests and tooling.
    pub const ALL: [Domain; 3] = [Domain::MarketParams, Domain::QuestionText, Domain::RuleText];

    /// The ASCII domain tag hashed into every commitment of this domain.
    pub const fn tag(self) -> &'static str {
        match self {
            Domain::MarketParams => "trayse:v1:market-params",
            Domain::QuestionText => "trayse:v1:question-text",
            Domain::RuleText => "trayse:v1:rule-text",
        }
    }

    /// Whether the content is canonical JSON (otherwise it is UTF-8 text).
    pub const fn is_json(self) -> bool {
        matches!(self, Domain::MarketParams)
    }
}

/// Plain SHA-256 of `data`, no framing.
pub fn sha256(data: &[u8]) -> Digest {
    Sha256::digest(data).into()
}

/// Content hash of a JSON document: `SHA-256(RFC 8785 canonical bytes)`.
/// Equivalent to `sha256sum` over the canonical file.
pub fn content_hash(json: &[u8]) -> Result<Digest, Error> {
    Ok(sha256(&jcs::canonicalize(json)?))
}

/// Hash of a template specification (spec §12.3): [`content_hash`].
pub fn template_spec_hash(json: &[u8]) -> Result<Digest, Error> {
    content_hash(json)
}

/// Hash of a source capability declaration (spec §12.10): [`content_hash`].
pub fn source_declaration_hash(json: &[u8]) -> Result<Digest, Error> {
    content_hash(json)
}

/// Hash of a resolver evidence bundle (spec §13.4): [`content_hash`].
pub fn evidence_bundle_hash(json: &[u8]) -> Result<Digest, Error> {
    content_hash(json)
}

/// Hash of a disputer's evidence document (spec §13.5): [`content_hash`].
pub fn dispute_evidence_hash(json: &[u8]) -> Result<Digest, Error> {
    content_hash(json)
}

/// Domain tag of the evidence hash the Resolution program stores when it
/// settles a record from a Pyth update (`resolve_with_pyth`, Phase 2.2).
pub const PYTH_PRICE_EVIDENCE_TAG: &[u8] = b"trayse.evidence.pyth_price_message.v1";

/// Length of a Borsh `PriceFeedMessage` (Pyth): feed id, price, conf,
/// exponent, publish time, previous publish time, EMA price, EMA conf.
pub const PYTH_PRICE_MESSAGE_LEN: usize = 84;

/// Evidence hash of a Pyth-settled record:
/// `SHA-256(PYTH_PRICE_EVIDENCE_TAG ‖ price_message)`, where `price_message`
/// is the 84-byte Borsh `PriceFeedMessage` of the update (bytes 41..125 of a
/// fully verified `PriceUpdateV2` account).
pub fn pyth_price_evidence_hash(price_message: &[u8; PYTH_PRICE_MESSAGE_LEN]) -> Digest {
    let mut h = Sha256::new();
    h.update(PYTH_PRICE_EVIDENCE_TAG);
    h.update(price_message);
    h.finalize().into()
}

/// The domain-separated, salted commitment to content that is **already in
/// its final form**: RFC 8785 canonical bytes ([`jcs::canonicalize`], exact
/// number mode) for JSON domains, or the exact UTF-8 text for text domains.
///
/// This function hashes `content` as given and does not canonicalise. Passing
/// non-canonical JSON for [`Domain::MarketParams`] gives a commitment that
/// [`market_params_commitment`] never reproduces; prefer the typed helpers.
/// Debug builds assert the precondition for JSON domains.
pub fn commitment_of_canonical(domain: Domain, content: &[u8], salt: &Salt) -> Digest {
    debug_assert_canonical(domain, content);
    let mut h = Sha256::new();
    frame(domain.tag().as_bytes(), content, salt, |part| {
        h.update(part)
    });
    h.finalize().into()
}

/// The exact bytes that [`commitment_of_canonical`] hashes, under the same
/// precondition. For debugging and for checking other-language
/// implementations.
pub fn commitment_preimage_of_canonical(domain: Domain, content: &[u8], salt: &Salt) -> Vec<u8> {
    debug_assert_canonical(domain, content);
    let mut out = Vec::new();
    frame(domain.tag().as_bytes(), content, salt, |part| {
        out.extend_from_slice(part)
    });
    out
}

fn debug_assert_canonical(domain: Domain, content: &[u8]) {
    if cfg!(debug_assertions) && domain.is_json() {
        debug_assert!(
            jcs::canonicalize(content).as_deref() == Ok(content),
            "commitment_of_canonical: content for {} is not canonical JSON",
            domain.tag()
        );
    }
}

/// Feed `u8 tag_len ‖ tag ‖ u64_le content_len ‖ content ‖ u8 salt_len ‖ salt`
/// to `sink`, in order. Callers pass tags of at most 255 bytes and salts of
/// [`SALT_LEN`] bytes (both checked by unit tests); longer values would
/// truncate the length byte, so they are clamped by construction here.
fn frame(tag: &[u8], content: &[u8], salt: &[u8], mut sink: impl FnMut(&[u8])) {
    let tag_len = u8::try_from(tag.len()).unwrap_or(u8::MAX);
    let salt_len = u8::try_from(salt.len()).unwrap_or(u8::MAX);
    let content_len = content.len() as u64;
    sink(&[tag_len]);
    sink(&tag[..usize::from(tag_len)]);
    sink(&content_len.to_le_bytes());
    sink(content);
    sink(&[salt_len]);
    sink(&salt[..usize::from(salt_len)]);
}

/// Salted commitment to a market's parameters (`trayse:v1:market-params`):
/// `H(tag ‖ canonical(params) ‖ salt)` with the crate's framing. Fails if the
/// JSON is invalid or a number would lose precision ([`Error::InexactNumber`]).
pub fn market_params_commitment(json: &[u8], salt: &Salt) -> Result<Digest, Error> {
    let canonical = jcs::canonicalize(json)?;
    Ok(commitment_of_canonical(
        Domain::MarketParams,
        &canonical,
        salt,
    ))
}

/// Salted commitment to a market's question text (`trayse:v1:question-text`).
/// The text is hashed as its exact UTF-8 bytes, without Unicode normalisation.
pub fn question_text_commitment(text: &str, salt: &Salt) -> Digest {
    debug_assert!(!Domain::QuestionText.is_json());
    commitment_of_canonical(Domain::QuestionText, text.as_bytes(), salt)
}

/// Salted commitment to custom rule text (`trayse:v1:rule-text`).
/// The text is hashed as its exact UTF-8 bytes, without Unicode normalisation.
pub fn rule_text_commitment(text: &str, salt: &Salt) -> Digest {
    debug_assert!(!Domain::RuleText.is_json());
    commitment_of_canonical(Domain::RuleText, text.as_bytes(), salt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_distinct_ascii_and_fit_u8() {
        for (i, a) in Domain::ALL.iter().enumerate() {
            let t = a.tag();
            assert!(t.is_ascii() && !t.is_empty() && t.len() <= 255);
            assert!(t.starts_with("trayse:v1:"));
            for b in &Domain::ALL[i + 1..] {
                assert_ne!(t, b.tag());
            }
        }
        const { assert!(SALT_LEN <= 255) };
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "not canonical JSON")]
    fn non_canonical_market_params_trip_debug_assert() {
        let s = [7u8; SALT_LEN];
        let _ = commitment_of_canonical(Domain::MarketParams, b"{ \"a\" : 1 }", &s);
    }

    #[test]
    fn text_domains_accept_any_utf8() {
        let s = [7u8; SALT_LEN];
        // Not JSON at all: fine for a text domain, no assertion.
        let _ = commitment_of_canonical(Domain::QuestionText, b"{ not json", &s);
    }

    fn framed(tag: &[u8], content: &[u8], salt: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        frame(tag, content, salt, |p| out.extend_from_slice(p));
        out
    }

    fn naive(tag: &[u8], content: &[u8], salt: &[u8]) -> Vec<u8> {
        [tag, content, salt].concat()
    }

    /// Decode a framed preimage back into its three fields. Succeeding with
    /// no bytes left over for every preimage shows the framing is injective:
    /// two different triples can never share a preimage.
    fn unframe(p: &[u8]) -> Option<(&[u8], &[u8], &[u8])> {
        let (&tl, rest) = p.split_first()?;
        let (tag, rest) = rest.split_at_checked(usize::from(tl))?;
        let (cl, rest) = rest.split_at_checked(8)?;
        let cl = usize::try_from(u64::from_le_bytes(cl.try_into().ok()?)).ok()?;
        let (content, rest) = rest.split_at_checked(cl)?;
        let (&sl, rest) = rest.split_first()?;
        let (salt, rest) = rest.split_at_checked(usize::from(sl))?;
        rest.is_empty().then_some((tag, content, salt))
    }

    #[test]
    fn framing_blocks_boundary_shifts() {
        // Tag/content boundary: naive concatenation collides, framing does not.
        assert_eq!(
            naive(b"trayse:v1:x", b"yz", b""),
            naive(b"trayse:v1:xy", b"z", b"")
        );
        assert_ne!(
            framed(b"trayse:v1:x", b"yz", b""),
            framed(b"trayse:v1:xy", b"z", b"")
        );
        // Content/salt boundary.
        let s = [9u8; 32];
        let mut c1 = b"params".to_vec();
        c1.push(s[0]);
        assert_eq!(naive(b"t", &c1, &s[1..]), naive(b"t", b"params", &s));
        assert_ne!(framed(b"t", &c1, &s[1..]), framed(b"t", b"params", &s));
        // A commitment preimage never equals a bare content hash input.
        let p = commitment_preimage_of_canonical(Domain::MarketParams, b"{}", &s);
        assert_ne!(p.as_slice(), b"{}");
    }

    #[test]
    fn framing_is_injective() {
        let tags: [&[u8]; 3] = [b"", b"a", b"trayse:v1:market-params"];
        let contents: [&[u8]; 4] = [b"", b"\x00", b"{}", &[0xffu8; 300]];
        let salts: [&[u8]; 3] = [b"", &[0u8; 32], &[0xffu8; 32]];
        let mut seen = alloc::collections::BTreeSet::new();
        for t in tags {
            for c in contents {
                for s in salts {
                    let p = framed(t, c, s);
                    assert_eq!(unframe(&p), Some((t, c, s)));
                    assert!(seen.insert(p), "duplicate preimage");
                }
            }
        }
    }

    #[test]
    fn preimage_matches_commitment() {
        let s = [3u8; SALT_LEN];
        for d in Domain::ALL {
            let p = commitment_preimage_of_canonical(d, b"{\"a\":1}", &s);
            assert_eq!(sha256(&p), commitment_of_canonical(d, b"{\"a\":1}", &s));
            let (tag, content, salt) = unframe(&p).unwrap();
            assert_eq!(tag, d.tag().as_bytes());
            assert_eq!(content, b"{\"a\":1}");
            assert_eq!(salt, &s);
        }
    }
}
