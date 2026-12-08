//! Permanent storage of evidence bundles on Arweave through ArDrive Turbo
//! (phase 3.4.4, decision O11).
//!
//! An upload is an ANS-104 data item signed with a dedicated ed25519 key
//! (never the resolver key, which signs only `post_outcome`). Layout,
//! signed message and deep hash follow ANS-104 and the reference
//! implementation (arbundles): signature type 2 (ed25519, 64-byte
//! signature, 32-byte owner), the signature over the 48-byte deep hash of
//! `["dataitem", "1", "2", owner, target, anchor, avro_tags, data]`, and
//! the item ID is base64url(SHA-256(signature)). Turbo verifies the
//! signature on upload, so an accepted upload confirms the encoding.
//!
//! Uploads under `freeUploadLimitBytes` (107,520 bytes on 8 Dec 2026, from
//! `GET https://turbo.ardrive.io/info`) cost nothing.

use base64::Engine;
use ed25519_dalek::{Signer, SigningKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256, Sha384};

/// Turbo's upload service. Upload routes sit at the root (no `/v1`).
pub const TURBO_UPLOAD: &str = "https://turbo.ardrive.io/tx/solana";
/// Where an uploaded item can be read back at once (Turbo's gateway, from
/// `/info`); arweave.net serves it once it has propagated.
pub const GATEWAY: &str = "https://turbo-gateway.com";
/// Free upload limit at the time of writing; larger bundles are refused
/// here rather than paid for.
pub const FREE_LIMIT_BYTES: usize = 107_520;

const SIG_TYPE_ED25519: u16 = 2;

/// ANS-104 deep hash (SHA-384).
pub enum Deep<'a> {
    Blob(&'a [u8]),
    List(Vec<Deep<'a>>),
}

pub fn deep_hash(d: &Deep) -> [u8; 48] {
    match d {
        Deep::Blob(b) => {
            let tag = Sha384::digest(format!("blob{}", b.len()).as_bytes());
            let data = Sha384::digest(b);
            Sha384::new()
                .chain_update(tag)
                .chain_update(data)
                .finalize()
                .into()
        }
        Deep::List(items) => {
            let mut acc: [u8; 48] =
                Sha384::digest(format!("list{}", items.len()).as_bytes()).into();
            for item in items {
                acc = Sha384::new()
                    .chain_update(acc)
                    .chain_update(deep_hash(item))
                    .finalize()
                    .into();
            }
            acc
        }
    }
}

fn avro_long(out: &mut Vec<u8>, n: i64) {
    let mut z = ((n << 1) ^ (n >> 63)) as u64;
    loop {
        let b = (z & 0x7f) as u8;
        z >>= 7;
        if z == 0 {
            out.push(b);
            break;
        }
        out.push(b | 0x80);
    }
}

/// Avro array of `{name, value}` records; empty for no tags.
pub fn avro_tags(tags: &[(&str, &str)]) -> Vec<u8> {
    let mut out = Vec::new();
    if tags.is_empty() {
        return out;
    }
    avro_long(&mut out, tags.len() as i64);
    for (name, value) in tags {
        avro_long(&mut out, name.len() as i64);
        out.extend_from_slice(name.as_bytes());
        avro_long(&mut out, value.len() as i64);
        out.extend_from_slice(value.as_bytes());
    }
    avro_long(&mut out, 0);
    out
}

/// A signed ANS-104 data item.
pub struct DataItem {
    pub id: String,
    pub bytes: Vec<u8>,
}

/// Builds and signs a data item with no target and no anchor.
pub fn data_item(key: &SigningKey, tags: &[(&str, &str)], data: &[u8]) -> DataItem {
    let owner = key.verifying_key().to_bytes();
    let raw_tags = avro_tags(tags);
    let msg = deep_hash(&Deep::List(vec![
        Deep::Blob(b"dataitem"),
        Deep::Blob(b"1"),
        Deep::Blob(SIG_TYPE_ED25519.to_string().as_bytes()),
        Deep::Blob(&owner),
        Deep::Blob(&[]),
        Deep::Blob(&[]),
        Deep::Blob(&raw_tags),
        Deep::Blob(data),
    ]));
    let sig = key.sign(&msg).to_bytes();
    let mut bytes = Vec::with_capacity(116 + raw_tags.len() + data.len());
    bytes.extend_from_slice(&SIG_TYPE_ED25519.to_le_bytes());
    bytes.extend_from_slice(&sig);
    bytes.extend_from_slice(&owner);
    bytes.push(0); // no target
    bytes.push(0); // no anchor
    bytes.extend_from_slice(&(tags.len() as u64).to_le_bytes());
    bytes.extend_from_slice(&(raw_tags.len() as u64).to_le_bytes());
    bytes.extend_from_slice(&raw_tags);
    bytes.extend_from_slice(data);
    let id = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(sig));
    DataItem { id, bytes }
}

/// Turbo's answer to an upload (the fields this worker records).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Receipt {
    pub id: String,
    pub owner: Option<String>,
    pub timestamp: Option<i64>,
    #[serde(rename = "deadlineHeight")]
    pub deadline_height: Option<i64>,
}

/// Uploads a signed item to Turbo. Refuses items over the free limit.
pub fn upload(item: &DataItem) -> Result<Receipt, String> {
    if item.bytes.len() > FREE_LIMIT_BYTES {
        return Err(format!(
            "data item is {} bytes, over the free limit of {FREE_LIMIT_BYTES}",
            item.bytes.len()
        ));
    }
    let resp = ureq::post(TURBO_UPLOAD)
        .timeout(std::time::Duration::from_secs(60))
        .set("Content-Type", "application/octet-stream")
        .send_bytes(&item.bytes)
        .map_err(|e| match e {
            ureq::Error::Status(code, r) => {
                format!("turbo {code}: {}", r.into_string().unwrap_or_default())
            }
            other => format!("turbo: {other}"),
        })?;
    let receipt: Receipt = resp
        .into_json()
        .map_err(|e| format!("turbo response: {e}"))?;
    if receipt.id != item.id {
        return Err(format!(
            "turbo stored {} but the item ID is {}",
            receipt.id, item.id
        ));
    }
    Ok(receipt)
}

/// Loads an ed25519 key from a Solana keypair file (a JSON array of 64
/// bytes: secret seed, then public key).
pub fn load_key(path: &str) -> Result<SigningKey, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let bytes: Vec<u8> = serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))?;
    let seed: [u8; 32] = bytes
        .get(..32)
        .and_then(|s| s.try_into().ok())
        .ok_or_else(|| format!("{path}: not a 64-byte keypair"))?;
    let key = SigningKey::from_bytes(&seed);
    if bytes.get(32..64) != Some(key.verifying_key().as_bytes().as_slice()) {
        return Err(format!("{path}: public key does not match the secret"));
    }
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::Verifier;

    #[test]
    fn avro_tags_encoding() {
        assert!(avro_tags(&[]).is_empty());
        let t = avro_tags(&[("Content-Type", "application/json")]);
        assert_eq!(t[0], 0x02); // one record
        assert_eq!(t[1], 0x18); // 12-byte name
        assert_eq!(&t[2..14], b"Content-Type");
        assert_eq!(t[14], 0x20); // 16-byte value
        assert_eq!(*t.last().unwrap(), 0);
        let mut long = Vec::new();
        avro_long(&mut long, 64);
        assert_eq!(long, [0x80, 0x01]);
    }

    #[test]
    fn data_item_layout_and_signature() {
        let key = SigningKey::from_bytes(&[9; 32]);
        let data = br#"{"a":1}"#;
        let tags = [("Content-Type", "application/json")];
        let item = data_item(&key, &tags, data);
        let b = &item.bytes;
        assert_eq!(&b[0..2], &[2, 0]);
        assert_eq!(&b[66..98], key.verifying_key().as_bytes());
        assert_eq!((b[98], b[99]), (0, 0));
        assert_eq!(u64::from_le_bytes(b[100..108].try_into().unwrap()), 1);
        let n = u64::from_le_bytes(b[108..116].try_into().unwrap()) as usize;
        assert_eq!(&b[116 + n..], data);
        // The signature verifies over the deep hash of the item's fields.
        let msg = deep_hash(&Deep::List(vec![
            Deep::Blob(b"dataitem"),
            Deep::Blob(b"1"),
            Deep::Blob(b"2"),
            Deep::Blob(&b[66..98]),
            Deep::Blob(&[]),
            Deep::Blob(&[]),
            Deep::Blob(&b[116..116 + n]),
            Deep::Blob(data),
        ]));
        let sig = ed25519_dalek::Signature::from_bytes(b[2..66].try_into().unwrap());
        key.verifying_key().verify(&msg, &sig).unwrap();
        assert_eq!(item.id.len(), 43);
    }

    #[test]
    fn deep_hash_distinguishes_blob_and_list() {
        let a = deep_hash(&Deep::Blob(b""));
        let b = deep_hash(&Deep::List(vec![]));
        assert_ne!(a, b);
    }
}
