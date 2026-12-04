//! Smoke test: the compiled program loads into LiteSVM at its declared ID.

use litesvm::LiteSVM;

#[test]
fn program_loads_at_declared_id() {
    let program_id = trayse_resolution::id();
    let mut svm = LiteSVM::new();
    let bytes = include_bytes!(concat!(
        env!("CARGO_TARGET_TMPDIR"),
        "/../deploy/trayse_resolution.so"
    ));
    svm.add_program(program_id, bytes).unwrap();

    let account = svm
        .get_account(&program_id)
        .expect("program account exists");
    assert!(account.executable);
}
