//! Phase 3.2.3: template deprecation (`set_template_status`, spec §12.4,
//! §21.2). Governance only; Active → Deprecated is the only change
//! [Proposed]; the account is never deleted. The INV-10 and INV-14 halves
//! (existing records still resolve; new registrations are refused) live in
//! those files.

use solana_signer::Signer;
use trayse_invariants::flows::Env;
use trayse_invariants::harness::TxAssert;
use trayse_invariants::ix::{r, res_ix};
use trayse_invariants::{fixtures, harness};
use trayse_resolution::{self as res, ResolutionError as R};

#[test]
fn governance_deprecates_once_and_never_reactivates() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let t = fixtures::crypto_gte();
    let before: res::Template = e.h.get(&t.address());
    assert_eq!(before.status, res::TemplateStatus::Active);

    e.h.set_template_status(&t, res::TemplateStatus::Active)
        .expect_res(R::InvalidTemplateStatusTransition, "Active → Active");
    e.h.warp(10);
    e.h.set_template_status(&t, res::TemplateStatus::Deprecated)
        .expect_ok("deprecate");
    let after: res::Template = e.h.get(&t.address());
    assert_eq!(after.status, res::TemplateStatus::Deprecated);
    assert_eq!(after.status_changed_at, e.h.now());
    assert_eq!(
        (after.template_id, after.template_version, after.spec_hash),
        (
            before.template_id,
            before.template_version,
            before.spec_hash
        ),
        "deprecation changes nothing but the status"
    );

    e.h.warp(1);
    e.h.set_template_status(&t, res::TemplateStatus::Deprecated)
        .expect_res(R::InvalidTemplateStatusTransition, "deprecate twice");
    e.h.set_template_status(&t, res::TemplateStatus::Active)
        .expect_res(R::InvalidTemplateStatusTransition, "reactivate");
    assert!(e.h.exists(&t.address()), "never deleted");
}

#[test]
fn only_governance_changes_template_status() {
    let mut e = Env::real_protocol_or_panic(harness!());
    let t = fixtures::crypto_gte();
    let impostor = e.h.funded();
    let ix = res_ix(
        r::set_template_status(impostor.pubkey(), t.address()),
        res::instruction::SetTemplateStatus {
            _status: res::TemplateStatus::Deprecated,
        },
    );
    e.h.send(&[ix], &[&impostor])
        .expect_res(R::NotGovernance, "non-governance deprecates");
    let tpl: res::Template = e.h.get(&t.address());
    assert_eq!(tpl.status, res::TemplateStatus::Active);
}
