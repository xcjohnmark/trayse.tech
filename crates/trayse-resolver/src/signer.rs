//! The outcome signing policy (phase 3.4.5, Flow 13 step 4).
//!
//! The signing service holds the resolver key and signs a transaction
//! message only if it is exactly one `post_outcome` to the Resolution
//! program, paid for and signed by that key alone, and only one result per
//! Resolution record. It parses the raw message bytes itself: it trusts
//! nothing the worker says about them.
//!
//! The service runs as its own process (`trayse-signer`): the worker hands
//! it the message on standard input and gets back the signature, and never
//! reads the key. The standby key is a second registered resolver
//! (`setup -- resolver <address>`); switching to it is pointing the signer
//! at the other key file.
//!
//! **[Proposed]** The "one result per record" ledger is a local JSON file.
//! Re-signing the same result and evidence hash is allowed (a retry needs a
//! fresh blockhash, hence a new message); a different result or evidence
//! hash for a record already signed is refused. The program's own
//! single-submission rule (INV-12) still applies on-chain.

use std::collections::BTreeMap;
use std::path::Path;

use ed25519_dalek::{Signer as _, SigningKey};
use serde::{Deserialize, Serialize};

/// The Resolution program.
pub const RESOLUTION_PROGRAM: [u8; 32] = trayse_client::trayse_resolution::ID.to_bytes();
/// `post_outcome`'s discriminator (`idls/trayse_resolution.json`).
pub const POST_OUTCOME: [u8; 8] = [39, 57, 207, 38, 238, 248, 46, 248];
const TEMPLATE_ID_LEN: usize = 48;

/// What a signed `post_outcome` says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Approved {
    /// The Resolution record (base58).
    pub resolution: String,
    pub template_id: String,
    pub template_version: u16,
    /// `outcome:<index>` or `void:<reason>`.
    pub result: String,
    /// Hex.
    pub evidence_hash: String,
}

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.at.checked_add(n).filter(|e| *e <= self.b.len());
        let end = end.ok_or("message truncated")?;
        let s = &self.b[self.at..end];
        self.at = end;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    /// Solana's compact-u16 ("short vec") length.
    fn len(&mut self) -> Result<usize, String> {
        let mut v = 0usize;
        for i in 0..3 {
            let b = self.u8()?;
            v |= usize::from(b & 0x7f) << (7 * i);
            if b & 0x80 == 0 {
                return Ok(v);
            }
        }
        Err("bad compact-u16".into())
    }
    fn key(&mut self) -> Result<[u8; 32], String> {
        Ok(self.take(32)?.try_into().expect("32 bytes"))
    }
}

fn b58(k: &[u8; 32]) -> String {
    bs58::encode(k).into_string()
}

/// A parsed legacy transaction message.
#[derive(Debug, Clone)]
pub struct LegacyMessage {
    pub required_signatures: u8,
    pub readonly_signed: u8,
    pub readonly_unsigned: u8,
    pub keys: Vec<[u8; 32]>,
    pub blockhash: [u8; 32],
    pub instructions: Vec<ParsedInstruction>,
}

#[derive(Debug, Clone)]
pub struct ParsedInstruction {
    pub program: [u8; 32],
    pub accounts: Vec<[u8; 32]>,
    pub data: Vec<u8>,
}

impl LegacyMessage {
    /// The keys that must sign (the first `required_signatures`).
    pub fn signers(&self) -> &[[u8; 32]] {
        &self.keys[..usize::from(self.required_signatures).min(self.keys.len())]
    }
}

/// Parses a legacy message strictly: versioned messages, bad indices and
/// trailing bytes are refused.
pub fn parse_legacy(message: &[u8]) -> Result<LegacyMessage, String> {
    let mut r = Reader { b: message, at: 0 };
    let first = r.u8()?;
    if first & 0x80 != 0 {
        return Err("versioned messages are refused".into());
    }
    let (readonly_signed, readonly_unsigned) = (r.u8()?, r.u8()?);
    let n_keys = r.len()?;
    let keys: Vec<[u8; 32]> = (0..n_keys).map(|_| r.key()).collect::<Result<_, _>>()?;
    if usize::from(first) > keys.len() || first == 0 {
        return Err("bad signature count".into());
    }
    let blockhash = r.key()?;
    let n_ix = r.len()?;
    let mut instructions = Vec::with_capacity(n_ix.min(16));
    for _ in 0..n_ix {
        let program = *keys.get(usize::from(r.u8()?)).ok_or("bad program index")?;
        let n_acc = r.len()?;
        let accounts: Vec<[u8; 32]> = (0..n_acc)
            .map(|_| {
                let i = usize::from(r.u8()?);
                keys.get(i)
                    .copied()
                    .ok_or_else(|| "bad account index".to_string())
            })
            .collect::<Result<_, _>>()?;
        let data_len = r.len()?;
        let data = r.take(data_len)?.to_vec();
        instructions.push(ParsedInstruction {
            program,
            accounts,
            data,
        });
    }
    if r.at != message.len() {
        return Err("trailing bytes after the instructions".into());
    }
    Ok(LegacyMessage {
        required_signatures: first,
        readonly_signed,
        readonly_unsigned,
        keys,
        blockhash,
        instructions,
    })
}

/// Checks a legacy transaction message against the policy for `signer`.
pub fn check(message: &[u8], signer: &[u8; 32]) -> Result<Approved, String> {
    let m = parse_legacy(message)?;
    if m.required_signatures != 1 || m.readonly_signed != 0 {
        return Err("the resolver key must be the only signer".into());
    }
    if m.keys.first() != Some(signer) {
        return Err("the resolver key must be the fee payer".into());
    }
    let [ix] = m.instructions.as_slice() else {
        return Err("exactly one instruction is allowed".into());
    };
    if ix.program != RESOLUTION_PROGRAM {
        return Err(format!(
            "program {} is not the Resolution program",
            b58(&ix.program)
        ));
    }
    let (accounts, data) = (&ix.accounts, ix.data.as_slice());

    if data.get(..8) != Some(&POST_OUTCOME[..]) {
        return Err("the instruction is not post_outcome".into());
    }
    let mut d = Reader { b: data, at: 8 };
    let template_id = d.take(TEMPLATE_ID_LEN)?;
    let version = u16::from_le_bytes(d.take(2)?.try_into().expect("2 bytes"));
    let result = match d.u8()? {
        0 => format!("outcome:{}", d.u8()?),
        1 => format!(
            "void:{}",
            u16::from_le_bytes(d.take(2)?.try_into().expect("2 bytes"))
        ),
        t => return Err(format!("unknown result variant {t}")),
    };
    let evidence: [u8; 32] = d.take(32)?.try_into().expect("32 bytes");
    if d.at != data.len() {
        return Err("trailing bytes in the instruction data".into());
    }
    if evidence == [0; 32] {
        return Err("the evidence hash is zero".into());
    }
    // post_outcome accounts: resolver_authority, resolver, resolution,
    // template, event_authority, program.
    if accounts.len() != 6 || accounts[0] != *signer {
        return Err("unexpected post_outcome account list".into());
    }
    let signer_pk = anchor_lang::prelude::Pubkey::new_from_array(*signer);
    if accounts[1] != trayse_client::pda::resolver(&signer_pk).to_bytes() {
        return Err("the resolver account is not this key's".into());
    }
    let id_text = String::from_utf8_lossy(template_id)
        .trim_end_matches('\0')
        .to_string();
    Ok(Approved {
        resolution: b58(&accounts[2]),
        template_id: id_text,
        template_version: version,
        result,
        evidence_hash: crate::providers::hex(&evidence),
    })
}

/// Records which result was signed for each record.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Ledger {
    pub signed: BTreeMap<String, Approved>,
}

impl Ledger {
    pub fn load(path: &Path) -> Result<Self, String> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, text).map_err(|e| e.to_string())
    }

    /// Allows a first signature for a record, or a retry of the same one.
    pub fn admit(&mut self, a: &Approved) -> Result<(), String> {
        match self.signed.get(&a.resolution) {
            Some(prev) if prev != a => Err(format!(
                "record {} already signed with {} (evidence {})",
                a.resolution, prev.result, prev.evidence_hash
            )),
            _ => {
                self.signed.insert(a.resolution.clone(), a.clone());
                Ok(())
            }
        }
    }
}

/// Applies the policy and the ledger, then signs.
pub fn sign(key: &SigningKey, ledger: &mut Ledger, message: &[u8]) -> Result<[u8; 64], String> {
    let approved = check(message, key.verifying_key().as_bytes())?;
    ledger.admit(&approved)?;
    Ok(key.sign(message).to_bytes())
}
