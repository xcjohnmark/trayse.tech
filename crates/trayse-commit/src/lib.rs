//! Canonical hashing and commitments for Trayse.
//!
//! This crate is the single implementation of the byte-exact hashing rules
//! that the on-chain programs, the backend, the resolver and the browser
//! "Verify" checks must agree on (product-detail.md §12.3, §13.4, §23.5,
//! §24.1). It is `no_std` (it needs `alloc`) so the same code builds for the
//! host, for Solana SBF and for WebAssembly.
//!
//! # Pieces
//!
//! * [`jcs`]: RFC 8785 JSON Canonicalization Scheme. Parses a JSON text
//!   (strict RFC 8259 / I-JSON) and re-serialises it canonically: no
//!   whitespace, object members sorted by UTF-16 code units, ECMAScript
//!   number formatting and the ECMAScript string escaping rules.
//! * [`hash`]: SHA-256 content hashes and salted commitments.
//!
//! # Content hashes (spec §12.3, §13.4, §23.5)
//!
//! Template specifications, source declarations, evidence bundles and
//! dispute evidence are hashed as plain `SHA-256(canonical bytes)`: no tag,
//! no framing. Anyone can verify one with `sha256sum` over the RFC 8785
//! canonical file. These hashes are stored in distinct, typed account fields
//! (template hash, evidence hash, ...), so they are never compared across
//! contexts and need no domain tag.
//!
//! # Salted commitments **[Proposed]** layout
//!
//! Market parameters, question text and custom rule text use a tagged,
//! length-framed construction (phase task 1.1.4). The spec does not fix tags,
//! framing or salt length; the choices below are Proposed, not agreed.
//!
//! ```text
//! commitment = SHA-256(
//!     tag_len      : u8              number of bytes in tag
//!     tag          : [u8; tag_len]   ASCII domain tag, e.g. "trayse:v1:market-params"
//!     content_len  : u64, little-endian
//!     content      : [u8; content_len]
//!                    market params: the RFC 8785 canonical UTF-8 bytes
//!                    text: the exact UTF-8 bytes (no Unicode normalisation)
//!     salt_len     : u8              always 32
//!     salt         : [u8; 32]
//! )
//! ```
//!
//! | Domain | Tag | Content |
//! |---|---|---|
//! | Market parameters | `trayse:v1:market-params` | canonical JSON |
//! | Question text | `trayse:v1:question-text` | UTF-8 text |
//! | Custom rule text | `trayse:v1:rule-text` | UTF-8 text |
//!
//! Every variable-length field is length-prefixed, so bytes cannot be moved
//! between tag, content and salt to produce a second preimage, and each use
//! has its own tag ([`hash::Domain`]), so a commitment made for one purpose is
//! never valid for another. Salts must come from a cryptographically secure
//! random generator; this crate never generates them (spec §24.1: the backend
//! generates the salt and stores it with the content).
//!
//! # On-chain use
//!
//! Parsing and canonicalising JSON is off-chain only (backend, resolver, SDK,
//! browser); see [`jcs::MAX_DEPTH`] for why it is unsuitable for SBF.
//! On-chain programs store the 32-byte digests computed off-chain and do not
//! recompute them; the crate builds for SBF so shared types and constants can
//! be used there. Any future on-chain verification must hash with the
//! `sol_sha256` syscall over byte-identical input (the same canonical bytes
//! for content hashes, the same framing for commitments), not with this
//! crate's software SHA-256, which is far more expensive in compute units.
//!
//! # Numbers
//!
//! Numbers must survive canonicalisation exactly ([`jcs::NumberMode`]);
//! large integers in Trayse documents must be JSON strings.

#![no_std]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

extern crate alloc;

pub mod hash;
pub mod jcs;

pub use hash::{
    commitment_of_canonical, commitment_preimage_of_canonical, content_hash, dispute_evidence_hash,
    evidence_bundle_hash, market_params_commitment, pyth_price_evidence_hash,
    question_text_commitment, rule_text_commitment, sha256, source_declaration_hash,
    template_spec_hash, Digest, Domain, Salt, DIGEST_LEN, PYTH_PRICE_EVIDENCE_TAG,
    PYTH_PRICE_MESSAGE_LEN, SALT_LEN,
};
pub use jcs::{canonicalize, NumberMode, Value};

use core::fmt;

/// Errors returned by canonicalisation and hashing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The input is not valid UTF-8.
    InvalidUtf8,
    /// The input ended in the middle of a JSON value.
    UnexpectedEnd,
    /// A byte that is not allowed at this position.
    UnexpectedChar {
        /// Byte offset in the input.
        offset: usize,
    },
    /// A number that does not follow the RFC 8259 grammar.
    InvalidNumber {
        /// Byte offset in the input.
        offset: usize,
    },
    /// A number outside the IEEE 754 double range (I-JSON), or NaN/infinity
    /// in a programmatically built [`Value`].
    NumberOutOfRange {
        /// Byte offset in the input (0 for a built [`Value`]).
        offset: usize,
    },
    /// A malformed escape sequence in a string.
    InvalidEscape {
        /// Byte offset in the input.
        offset: usize,
    },
    /// A `\uXXXX` escape that encodes an unpaired UTF-16 surrogate.
    LoneSurrogate {
        /// Byte offset in the input.
        offset: usize,
    },
    /// An unescaped control character (U+0000..U+001F) inside a string.
    ControlCharacter {
        /// Byte offset in the input.
        offset: usize,
    },
    /// The same member name appears twice in one object (forbidden by I-JSON
    /// and therefore by RFC 8785).
    DuplicateKey {
        /// Byte offset in the input (0 for a built [`Value`]).
        offset: usize,
    },
    /// Non-whitespace content after the top-level value.
    TrailingCharacters {
        /// Byte offset in the input.
        offset: usize,
    },
    /// Arrays/objects nested deeper than [`jcs::MAX_DEPTH`].
    TooDeep {
        /// Byte offset in the input (0 for a built [`Value`]).
        offset: usize,
    },
    /// A number whose decimal value would change in canonicalisation (it is
    /// not exactly representable as the double it rounds to), rejected in
    /// [`jcs::NumberMode::Exact`]. Large integers must be JSON strings.
    InexactNumber {
        /// Byte offset in the input.
        offset: usize,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InvalidUtf8 => f.write_str("input is not valid UTF-8"),
            Error::UnexpectedEnd => f.write_str("unexpected end of JSON input"),
            Error::UnexpectedChar { offset } => write!(f, "unexpected character at byte {offset}"),
            Error::InvalidNumber { offset } => write!(f, "invalid number at byte {offset}"),
            Error::NumberOutOfRange { offset } => {
                write!(f, "number out of IEEE 754 double range at byte {offset}")
            }
            Error::InvalidEscape { offset } => write!(f, "invalid escape at byte {offset}"),
            Error::LoneSurrogate { offset } => write!(f, "unpaired surrogate at byte {offset}"),
            Error::ControlCharacter { offset } => {
                write!(f, "unescaped control character at byte {offset}")
            }
            Error::DuplicateKey { offset } => write!(f, "duplicate object key at byte {offset}"),
            Error::TrailingCharacters { offset } => {
                write!(f, "trailing characters at byte {offset}")
            }
            Error::TooDeep { offset } => write!(f, "nesting too deep at byte {offset}"),
            Error::InexactNumber { offset } => write!(
                f,
                "number at byte {offset} is not exactly representable; use a string"
            ),
        }
    }
}

impl core::error::Error for Error {}
