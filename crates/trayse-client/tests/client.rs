//! Phase 2.4.2 check: the IDL-generated Rust client calls both programs.
//!
//! Both programs run in LiteSVM from `target/deploy/*.so` (run `anchor
//! build` first). Every instruction marked "client" below is built only from
//! `trayse_client` types (generated from `idls/*.json`); the invariant
//! harness supplies the network, the funded wallets, and the steps this test
//! is not about (resolver, templates, `create_market`). Accounts written by
//! the programs are decoded with the client and compared with the program
//! crates' own types, so a layout drift between the IDL and the program
//! fails here.
use anchor_lang::prelude::Pubkey;
use anchor_lang::system_program;
use solana_keypair::Keypair;
use solana_signer::Signer;
use trayse_client::{decode, instruction, pda, trayse_markets as m, trayse_resolution as r};
use trayse_invariants::flows::{all_templates, MarketSpec};
use trayse_invariants::harness::{GENESIS_UNIX, TOKEN_PROGRAM_ID, USDC};
use trayse_invariants::{harness, Harness};

fn account<T: anchor_lang::AccountDeserialize>(h: &Harness, address: &Pubkey) -> T {
    let acc = h
        .svm
        .get_account(address)
        .unwrap_or_else(|| panic!("account {address} missing"));
    decode::<T>(&acc.data).expect("client decodes the account")
}

fn send(
    h: &mut Harness,
    ix: anchor_lang::solana_program::instruction::Instruction,
    signer: &Keypair,
    what: &str,
) {
    if let Err(f) = h.send(&[ix], &[signer]) {
        panic!("{what}: {:?}\nlogs:\n{}", f.error(), f.logs());
    }
}

#[test]
fn addresses_match_the_program_crates() {
    use trayse_invariants::pda as p;
    assert_eq!(r::ID, trayse_invariants::resolution::ID);
    assert_eq!(m::ID, trayse_invariants::markets::ID);
    let w = Pubkey::new_unique();
    let mk = p::market(&w, 7);
    assert_eq!(pda::resolution_config(), p::res_config());
    assert_eq!(pda::bond_vault(), p::bond_vault());
    assert_eq!(pda::resolver(&w), p::resolver(&w));
    assert_eq!(pda::integrator(&w), p::integrator(&w));
    assert_eq!(pda::app_config(), p::app_config());
    assert_eq!(pda::creator(&w), p::creator(&w));
    assert_eq!(pda::market(&w, 7), mk);
    assert_eq!(pda::market_access(&mk, &w), p::market_access(&mk, &w));
    assert_eq!(pda::position(&mk, &w), p::position(&mk, &w));
    assert_eq!(pda::vault(&mk), p::vault(&mk));
    assert_eq!(pda::integrator_authority(), p::integrator_authority());
    assert_eq!(pda::app_integrator(), p::app_integrator());
    assert_eq!(pda::market_resolution(&mk), p::market_resolution(&mk));
    assert_eq!(pda::program_data(&m::ID), p::programdata(&m::ID));
    assert_eq!(pda::event_authority(&r::ID), p::event_authority(&r::ID));
    for t in all_templates() {
        assert_eq!(pda::template(&t.id, t.version), t.address());
    }
}

#[test]
fn client_calls_both_programs() {
    let mut h = harness!();
    let ua = h.upgrade_authority.insecure_clone();
    let admin = h.admin.insecure_clone();
    let creator_admin = h.creator_admin.insecure_clone();

    // Resolution `initialize` (client).
    let ix = instruction(
        r::ID,
        r::client::accounts::Initialize {
            authority: ua.pubkey(),
            resolution_program: r::ID,
            program_data: pda::program_data(&r::ID),
            config: pda::resolution_config(),
            bond_mint: h.mint,
            bond_vault: pda::bond_vault(),
            treasury: h.treasury,
            token_program: TOKEN_PROGRAM_ID,
            system_program: system_program::ID,
            event_authority: pda::event_authority(&r::ID),
            program: r::ID,
        },
        r::client::args::Initialize {
            _params: r::types::ConfigParams {
                governance: h.governance.pubkey(),
                registrar: h.registrar.pubkey(),
                arbiter: h.arbiter.pubkey(),
                default_dispute_window: 24 * 3600,
                max_ruling_period: 7 * 24 * 3600,
                dispute_bond_amount: 50 * USDC,
                integrator_registration_open: true,
            },
        },
    );
    send(&mut h, ix, &ua, "resolution initialize");
    let config: r::accounts::ProtocolConfig = account(&h, &pda::resolution_config());
    assert_eq!(config.governance, h.governance.pubkey());
    assert_eq!(config.dispute_bond_amount, 50 * USDC);

    // Resolver and templates: harness (not part of this check).
    let resolver = h.funded();
    let rk = resolver.pubkey();
    h.add_resolver(&rk).expect("add_resolver");
    for t in all_templates() {
        h.register_template(&t).expect("register_template");
    }

    // Markets `initialize`, `register_integrator` (CPI into Resolution) and
    // `grant_creator` (client).
    let ix = instruction(
        m::ID,
        m::client::accounts::Initialize {
            authority: ua.pubkey(),
            markets_program: m::ID,
            program_data: pda::program_data(&m::ID),
            config: pda::app_config(),
            collateral_mint: h.mint,
            fee_destination: h.fee_destination,
            integrator_authority: pda::integrator_authority(),
            integrator: pda::app_integrator(),
            resolution_program: r::ID,
            system_program: system_program::ID,
            event_authority: pda::event_authority(&m::ID),
            program: m::ID,
        },
        m::client::args::Initialize {
            _params: m::types::ConfigParams {
                admin: admin.pubkey(),
                creator_admin: creator_admin.pubkey(),
                fee_rate_bps: 100,
                creator_fee_share_bps: 5_000,
                min_funding: 10 * USDC,
                min_trade: 10_000,
                price_min_ppm: 10_000,
                price_max_ppm: 990_000,
            },
        },
    );
    send(&mut h, ix, &ua, "markets initialize");

    let ix = instruction(
        m::ID,
        m::client::accounts::RegisterIntegrator {
            admin: admin.pubkey(),
            payer: admin.pubkey(),
            config: pda::app_config(),
            integrator_authority: pda::integrator_authority(),
            resolution_config: pda::resolution_config(),
            resolution_governance: None,
            integrator: pda::app_integrator(),
            resolution_event_authority: pda::event_authority(&r::ID),
            resolution_program: r::ID,
            system_program: system_program::ID,
        },
        m::client::args::RegisterIntegrator {},
    );
    send(&mut h, ix, &admin, "register_integrator");
    let integrator: r::accounts::Integrator = account(&h, &pda::app_integrator());
    assert_eq!(integrator.authority, pda::integrator_authority());

    let creator = h.funded();
    let creator_ta = h.token_account(&creator.pubkey(), 1_000 * USDC);
    let ix = instruction(
        m::ID,
        m::client::accounts::GrantCreator {
            creator_admin: creator_admin.pubkey(),
            payer: creator_admin.pubkey(),
            config: pda::app_config(),
            creator: pda::creator(&creator.pubkey()),
            system_program: system_program::ID,
            event_authority: pda::event_authority(&m::ID),
            program: m::ID,
        },
        m::client::args::GrantCreator {
            _wallet: creator.pubkey(),
        },
    );
    send(&mut h, ix, &creator_admin, "grant_creator");
    let app: m::accounts::AppConfig = account(&h, &pda::app_config());
    assert_eq!(app.admin, admin.pubkey());
    assert_eq!(app.collateral_mint, h.mint);

    // create_market + fund_market: harness.
    let spec = MarketSpec::crypto_public(GENESIS_UNIX + 3600);
    let mr = h.create_market(&creator, &spec).expect("create_market");
    h.fund_market(&creator, &creator_ta, &mr, 100 * USDC)
        .expect("fund_market");
    assert_eq!(pda::market(&creator.pubkey(), 0), mr.market);

    // buy and sell (client).
    let trader = h.funded();
    let trader_ta = h.token_account(&trader.pubkey(), 100 * USDC);
    let ix = instruction(
        m::ID,
        m::client::accounts::Buy {
            trader: trader.pubkey(),
            config: pda::app_config(),
            market: mr.market,
            position: pda::position(&mr.market, &trader.pubkey()),
            market_access: None,
            channel_member: None,
            collateral_mint: h.mint,
            trader_token_account: trader_ta,
            vault: pda::vault(&mr.market),
            token_program: TOKEN_PROGRAM_ID,
            system_program: system_program::ID,
            event_authority: pda::event_authority(&m::ID),
            program: m::ID,
        },
        m::client::args::Buy {
            _args: m::types::BuyArgs {
                outcome: 0,
                amount: 10 * USDC,
                min_shares: 1,
            },
        },
    );
    send(&mut h, ix, &trader, "buy");
    let position: m::accounts::Position = account(&h, &pda::position(&mr.market, &trader.pubkey()));
    let bought = position.shares[0];
    assert!(bought > 0);

    let ix = instruction(
        m::ID,
        m::client::accounts::Sell {
            trader: trader.pubkey(),
            market: mr.market,
            position: pda::position(&mr.market, &trader.pubkey()),
            collateral_mint: h.mint,
            trader_token_account: trader_ta,
            vault: pda::vault(&mr.market),
            token_program: TOKEN_PROGRAM_ID,
            event_authority: pda::event_authority(&m::ID),
            program: m::ID,
        },
        m::client::args::Sell {
            _args: m::types::SellArgs {
                outcome: 0,
                shares: bought / 2,
                min_proceeds: 0,
            },
        },
    );
    send(&mut h, ix, &trader, "sell");

    // The client's decoding agrees with the program crate's.
    let client_market: m::accounts::Market = account(&h, &mr.market);
    let program_market = h.market(&mr);
    assert_eq!(client_market.q, program_market.q);
    assert_eq!(client_market.reserve, program_market.reserve);
    assert_eq!(client_market.accrued_fees, program_market.accrued_fees);
    assert_eq!(client_market.b, program_market.b);
    assert_eq!(client_market.q[0], bought - bought / 2);
    let record: r::accounts::Resolution = account(&h, &mr.record);
    assert_eq!(record.integrator, pda::app_integrator());
}
