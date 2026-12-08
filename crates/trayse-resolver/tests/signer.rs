//! Phase 3.4.5: the signing policy signs exactly one `post_outcome` per
//! record and nothing else.

use anchor_lang::prelude::Pubkey;
use anchor_lang::solana_program::instruction::{AccountMeta, Instruction};
use ed25519_dalek::{SigningKey, Verifier};
use trayse_resolver::chain::post_outcome_message;
use trayse_resolver::evidence::PostedResult;
use trayse_resolver::signer::{check, sign, Ledger, POST_OUTCOME};

fn key() -> SigningKey {
    SigningKey::from_bytes(&[5; 32])
}
fn pk(k: &SigningKey) -> Pubkey {
    Pubkey::new_from_array(k.verifying_key().to_bytes())
}
const RECORD: Pubkey = Pubkey::new_from_array([3; 32]);

fn msg_with(
    k: &SigningKey,
    record: &Pubkey,
    result: PostedResult,
    evidence: [u8; 32],
    blockhash: [u8; 32],
) -> Vec<u8> {
    post_outcome_message(
        &pk(k),
        record,
        "football.match_result.ft",
        1,
        result,
        evidence,
        blockhash,
    )
    .unwrap()
}

fn msg(k: &SigningKey, record: &Pubkey, result: PostedResult, evidence: [u8; 32]) -> Vec<u8> {
    msg_with(k, record, result, evidence, [1; 32])
}

#[test]
fn signs_one_post_outcome_and_the_signature_verifies() {
    let k = key();
    let m = msg(&k, &RECORD, PostedResult::Outcome { index: 2 }, [9; 32]);
    let a = check(&m, k.verifying_key().as_bytes()).unwrap();
    assert_eq!(a.resolution, RECORD.to_string());
    assert_eq!(a.template_id, "football.match_result.ft");
    assert_eq!(a.template_version, 1);
    assert_eq!(a.result, "outcome:2");
    assert_eq!(a.evidence_hash, "09".repeat(32));
    let mut ledger = Ledger::default();
    let sig = sign(&k, &mut ledger, &m).unwrap();
    k.verifying_key()
        .verify(&m, &ed25519_dalek::Signature::from_bytes(&sig))
        .unwrap();

    let v = msg(&k, &RECORD, PostedResult::Void { reason: 1 }, [9; 32]);
    assert_eq!(
        check(&v, k.verifying_key().as_bytes()).unwrap().result,
        "void:1"
    );
}

#[test]
fn one_result_per_record_but_retries_allowed() {
    let k = key();
    let mut ledger = Ledger::default();
    let first = msg(&k, &RECORD, PostedResult::Outcome { index: 0 }, [9; 32]);
    sign(&k, &mut ledger, &first).unwrap();
    // A retry with a fresh blockhash and the same content is signed.
    let retry = msg_with(
        &k,
        &RECORD,
        PostedResult::Outcome { index: 0 },
        [9; 32],
        [2; 32],
    );
    assert_ne!(retry, first);
    sign(&k, &mut ledger, &retry).unwrap();
    // A different result or evidence for the same record is refused.
    let other = msg(&k, &RECORD, PostedResult::Outcome { index: 1 }, [9; 32]);
    assert!(sign(&k, &mut ledger, &other)
        .unwrap_err()
        .contains("already signed"));
    let other_ev = msg(&k, &RECORD, PostedResult::Outcome { index: 0 }, [8; 32]);
    assert!(sign(&k, &mut ledger, &other_ev).is_err());
    // Another record is fine.
    let r2 = Pubkey::new_from_array([4; 32]);
    sign(
        &k,
        &mut ledger,
        &msg(&k, &r2, PostedResult::Outcome { index: 1 }, [9; 32]),
    )
    .unwrap();
}

#[test]
fn refuses_everything_else() {
    let k = key();
    let me = k.verifying_key().to_bytes();
    let good = msg(&k, &RECORD, PostedResult::Outcome { index: 0 }, [9; 32]);

    // Zero evidence hash.
    let zero = msg(&k, &RECORD, PostedResult::Outcome { index: 0 }, [0; 32]);
    assert!(check(&zero, &me).unwrap_err().contains("zero"));

    // Another key as signer and fee payer.
    let other = SigningKey::from_bytes(&[6; 32]);
    assert!(check(&good, other.verifying_key().as_bytes()).is_err());

    // A System transfer: alone, and twice in one message.
    let payer = pk(&k);
    let transfer = Instruction {
        program_id: Pubkey::new_from_array([0; 32]),
        accounts: vec![AccountMeta::new(payer, true)],
        data: vec![2, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0],
    };
    let one = solana_message::Message::new(std::slice::from_ref(&transfer), Some(&payer));
    assert!(check(&one.serialize(), &me)
        .unwrap_err()
        .contains("not the Resolution program"));
    let two = solana_message::Message::new(&[transfer.clone(), transfer], Some(&payer));
    assert!(check(&two.serialize(), &me)
        .unwrap_err()
        .contains("exactly one instruction"));

    // Another Resolution instruction (discriminator changed).
    let mut wrong = good.clone();
    let pos = wrong.windows(8).position(|w| w == POST_OUTCOME).unwrap();
    wrong[pos] ^= 1;
    assert!(check(&wrong, &me).unwrap_err().contains("not post_outcome"));

    // Truncated or extended messages.
    assert!(check(&good[..good.len() - 1], &me).is_err());
    let mut long = good.clone();
    long.push(0);
    assert!(check(&long, &me).is_err());

    // A versioned message.
    let mut v0 = vec![0x80];
    v0.extend_from_slice(&good);
    assert!(check(&v0, &me).unwrap_err().contains("versioned"));
}
