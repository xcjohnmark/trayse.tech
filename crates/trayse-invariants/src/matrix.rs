//! The "every instruction with key K" matrix of INV-8 and INV-9.
//!
//! For a key that holds no role in an instruction, the matrix builds that
//! instruction with the key in every signer and authority slot (and its own
//! token account wherever a destination can be chosen) and states the exact
//! error the program must return. [`run_rejections`] sends each attempt and
//! checks that no vault, bond vault, treasury, fee destination or the key's
//! own token account changed.
//!
//! Instructions that are permissionless by design (`dispute`, `finalize`,
//! `expire`, `resolve_with_pyth`, `settle_market`, `register_integrator`
//! while registration is open) or open to any wallet (`buy` in a public
//! market) are not rejections; the real-flow tests check that they have no
//! privileged effect.

use anchor_lang::error::ErrorCode as Anchor;
use anchor_lang::prelude::Pubkey;
use anchor_lang::solana_program::instruction::Instruction;
use solana_keypair::Keypair;
use solana_signer::Signer;
use trayse_markets::{self as mkt, MarketsError as M};
use trayse_resolution::{self as res, ResolutionError as R};

use crate::fixtures;
use crate::flows::{Env, MarketRef, MarketSpec, WEEK};
use crate::harness::{Expected, TxAssert, USDC};
use crate::ix::{m, mkt_ix, r, res_ix};
use crate::pda;

/// One attempt and the error it must produce.
pub struct Attempt {
    pub name: &'static str,
    pub ix: Instruction,
    pub expect: Expected,
}

/// The accounts the matrix aims at. Optional parts are skipped when absent
/// (a real-flow world built before Phase 4.3 has no channel or private
/// market; before 3.1, no dispute).
pub struct MatrixWorld {
    /// A funded public market with no trades.
    pub open: MarketRef,
    /// An unfunded market.
    pub unfunded: MarketRef,
    /// A private market with an approved trader, and that trader.
    pub private: Option<(MarketRef, Pubkey)>,
    /// A channel of the creator with one approved member, and the member.
    pub channel: Option<(Pubkey, Pubkey)>,
    /// A Final record with an open bonded dispute: (record, disputer,
    /// disputer's token account).
    pub disputed: Option<(Pubkey, Pubkey, Pubkey)>,
}

impl MatrixWorld {
    /// Every target, seeded.
    pub fn seeded(e: &mut Env) -> Self {
        let creator = e.creator.pubkey();
        let cutoff = e.h.now() + WEEK;
        let open = e.seed_market(
            &creator,
            &MarketSpec::crypto_public(cutoff),
            Some(100 * USDC),
        );
        let unfunded = e.seed_market(&creator, &MarketSpec::crypto_public(cutoff), None);
        let channel = e.h.seed_channel(&creator, 0, 1);
        let member = Pubkey::new_unique();
        e.h.seed_member(&channel, &member, mkt::MemberStatus::Approved);
        let (c, _) = e.h.creator_counts(&creator);
        e.h.seed_creator(&creator, mkt::CreatorStatus::Active, c, 1);
        let private = e.seed_market(
            &creator,
            &MarketSpec::crypto_private(cutoff, Some(channel)),
            Some(100 * USDC),
        );
        let approved = Pubkey::new_unique();
        e.h.seed_access(&private.market, &approved, mkt::AccessStatus::Approved);

        // A direct record made Final, with one open dispute and its bond.
        let rec = e.seed_record(&fixtures::crypto_gte(), Pubkey::new_unique(), cutoff);
        let mut record: res::Resolution = e.h.get(&rec.record);
        record.state = res::ResolutionState::Final;
        record.posted_outcome = 0;
        record.outcome = 0;
        record.ruling = res::RulingKind::Confirm;
        record.final_at = e.h.now();
        e.h.seed_resolution(&record);
        let disputer = e.h.funded().pubkey();
        let disputer_ta = e.h.token_account(&disputer, 0);
        let bond = fixtures::protocol_params(&e.h).dispute_bond_amount;
        e.h.seed_dispute(&rec.record, &disputer, bond);
        let mint = e.h.mint;
        let config = pda::res_config();
        e.h.write_token_account(pda::bond_vault(), mint, &config, bond);

        MatrixWorld {
            open,
            unfunded,
            private: Some((private, approved)),
            channel: Some((channel, member)),
            disputed: Some((rec.record, disputer, disputer_ta)),
        }
    }

    /// The public targets, created by real instructions (`create_market`,
    /// `fund_market`) in an [`Env::real`] environment. Private markets,
    /// channels (Phase 4.3) and disputes (Phase 3.1) are absent.
    pub fn real(e: &mut Env) -> Result<Self, crate::TxFailure> {
        let cutoff = e.h.now() + WEEK;
        let open = e.open_market(&MarketSpec::crypto_public(cutoff), 100 * USDC)?;
        let creator = e.creator.insecure_clone();
        let unfunded =
            e.h.create_market(&creator, &MarketSpec::crypto_public(cutoff + 1))?;
        Ok(MatrixWorld {
            open,
            unfunded,
            private: None,
            channel: None,
            disputed: None,
        })
    }

    /// Token accounts whose balances must never change in a rejection.
    pub fn watched(&self, e: &Env) -> Vec<Pubkey> {
        let mut v = vec![
            self.open.vault,
            pda::bond_vault(),
            e.h.treasury,
            e.h.fee_destination,
        ];
        if let Some((p, _)) = &self.private {
            v.push(p.vault);
        }
        v
    }
}

/// Every rejected attempt for `key` (with its token account `key_ta`),
/// minus the instructions named in `exclude` (the key's own legitimate
/// instruction).
pub fn rejected_attempts(
    e: &Env,
    w: &MatrixWorld,
    key: &Pubkey,
    key_ta: &Pubkey,
    exclude: &[&str],
) -> Vec<Attempt> {
    let k = *key;
    let h = &e.h;
    let crypto = fixtures::crypto_gte();
    let mut out = vec![
        // ---------------- Resolution program ----------------
        Attempt {
            name: "res.set_config",
            ix: res_ix(
                r::set_config(k, h.treasury),
                res::instruction::SetConfig {
                    _params: res::ConfigParams {
                        governance: k,
                        ..fixtures::protocol_params(h)
                    },
                },
            ),
            expect: Expected::Res(R::NotGovernance),
        },
        Attempt {
            name: "res.add_resolver",
            ix: {
                // A new key: if `k` is itself a resolver its record exists.
                let new_resolver = Pubkey::new_unique();
                res_ix(
                    r::add_resolver(k, k, &new_resolver),
                    res::instruction::AddResolver {
                        _resolver_authority: new_resolver,
                    },
                )
            },
            expect: Expected::Res(R::NotGovernance),
        },
        Attempt {
            name: "res.remove_resolver",
            ix: res_ix(
                r::remove_resolver(k, &e.resolver.pubkey()),
                res::instruction::RemoveResolver {},
            ),
            expect: Expected::Res(R::NotGovernance),
        },
        Attempt {
            name: "res.register_template",
            ix: {
                let t = crypto.with_version(99);
                res_ix(
                    r::register_template(k, k, t.address()),
                    res::instruction::RegisterTemplate { _args: t.args() },
                )
            },
            expect: Expected::Res(R::NotGovernance),
        },
        Attempt {
            name: "res.set_template_status",
            ix: res_ix(
                r::set_template_status(k, crypto.address()),
                res::instruction::SetTemplateStatus {
                    _status: res::TemplateStatus::Deprecated,
                },
            ),
            expect: Expected::Res(R::NotGovernance),
        },
        Attempt {
            name: "res.register_resolution",
            ix: {
                let market_ref = [0x5a; 32];
                res_ix(
                    r::register_resolution(k, k, crypto.address(), None, &market_ref),
                    res::instruction::RegisterResolution {
                        _args: res::RegisterResolutionArgs {
                            market_ref,
                            template_id: crypto.id,
                            template_version: crypto.version,
                            parameter_commitment: [1; 32],
                            declared_creator: k,
                            outcome_count: 2,
                            trading_cutoff: w.open.trading_cutoff,
                            earliest_resolution: w.open.earliest_resolution,
                            resolve_deadline: w.open.resolve_deadline,
                            restricted: false,
                            price: crate::flows::btc_price_params(),
                        },
                    },
                )
            },
            // The key has no Integrator: its PDA does not exist.
            expect: Expected::Anchor(Anchor::AccountNotInitialized),
        },
        Attempt {
            name: "res.cancel_resolution",
            ix: res_ix(
                r::cancel_resolution(k, w.open.record),
                res::instruction::CancelResolution {},
            ),
            expect: Expected::Anchor(Anchor::AccountNotInitialized),
        },
        Attempt {
            name: "res.post_outcome",
            ix: res_ix(
                r::post_outcome(k, w.open.record, crypto.address()),
                res::instruction::PostOutcome {
                    _args: w.open.outcome(0),
                },
            ),
            // Not in the resolver set: no Resolver PDA.
            expect: Expected::Anchor(Anchor::AccountNotInitialized),
        },
        Attempt {
            name: "res.open_review",
            ix: res_ix(
                r::open_review(k, w.open.record),
                res::instruction::OpenReview {},
            ),
            expect: Expected::Res(R::NotArbiter),
        },
        Attempt {
            name: "res.rule_dispute",
            ix: res_ix(
                r::rule_dispute(k, w.open.record, crypto.address()),
                res::instruction::RuleDispute {
                    _args: res::RuleDisputeArgs {
                        ruling: res::RulingArg::Void {
                            reason: res::VOID_REASON_ARBITER,
                        },
                        reasons_hash: [3; 32],
                    },
                },
            ),
            expect: Expected::Res(R::NotArbiter),
        },
        // ---------------- Markets program ----------------
        Attempt {
            name: "mkt.set_config",
            ix: mkt_ix(
                m::set_config(k, *key_ta),
                mkt::instruction::SetConfig {
                    _params: mkt::ConfigParams {
                        admin: k,
                        ..fixtures::app_params(h)
                    },
                },
            ),
            expect: Expected::Mkt(M::NotAdmin),
        },
        Attempt {
            name: "mkt.set_pause",
            ix: mkt_ix(
                m::set_pause(k),
                mkt::instruction::SetPause { _paused: true },
            ),
            expect: Expected::Mkt(M::NotAdmin),
        },
        Attempt {
            name: "mkt.register_integrator",
            ix: mkt_ix(
                m::register_integrator(k, k, None),
                mkt::instruction::RegisterIntegrator {},
            ),
            expect: Expected::Mkt(M::NotAdmin),
        },
        Attempt {
            name: "mkt.grant_creator",
            ix: mkt_ix(
                m::grant_creator(k, k, &k),
                mkt::instruction::GrantCreator { _wallet: k },
            ),
            expect: Expected::Mkt(M::NotCreatorAdmin),
        },
        Attempt {
            name: "mkt.revoke_creator",
            ix: mkt_ix(
                m::revoke_creator(k, &e.creator.pubkey()),
                mkt::instruction::RevokeCreator {},
            ),
            expect: Expected::Mkt(M::NotCreatorAdmin),
        },
        Attempt {
            name: "mkt.create_channel",
            ix: mkt_ix(m::create_channel(k, 0), mkt::instruction::CreateChannel {}),
            expect: Expected::Anchor(Anchor::AccountNotInitialized),
        },
        Attempt {
            name: "mkt.create_market",
            ix: mkt_ix(
                m::create_market(k, 0, None, crypto.address(), None),
                mkt::instruction::CreateMarket {
                    _args: MarketSpec::crypto_public(w.open.trading_cutoff).create_args(1),
                },
            ),
            // The key is not a creator: no Creator PDA.
            expect: Expected::Anchor(Anchor::AccountNotInitialized),
        },
        Attempt {
            name: "mkt.fund_market",
            ix: mkt_ix(
                m::fund_market(k, w.unfunded.market, h.mint, *key_ta),
                mkt::instruction::FundMarket { _amount: 10 * USDC },
            ),
            expect: Expected::Mkt(M::NotMarketCreator),
        },
        Attempt {
            name: "mkt.cancel_market",
            ix: mkt_ix(
                m::cancel_market(k, w.open.market, Some(w.open.vault), Some(*key_ta)),
                mkt::instruction::CancelMarket {},
            ),
            expect: Expected::Mkt(M::NotMarketCreator),
        },
        Attempt {
            name: "mkt.sell",
            ix: mkt_ix(
                m::sell(k, w.open.market, h.mint, *key_ta),
                mkt::instruction::Sell {
                    _args: mkt::SellArgs {
                        outcome: 0,
                        shares: 1,
                        min_proceeds: 0,
                    },
                },
            ),
            expect: Expected::Anchor(Anchor::AccountNotInitialized),
        },
        Attempt {
            name: "mkt.redeem",
            ix: mkt_ix(
                m::redeem(k, w.open.market, w.open.record, h.mint, *key_ta),
                mkt::instruction::Redeem {},
            ),
            expect: Expected::Anchor(Anchor::AccountNotInitialized),
        },
        Attempt {
            name: "mkt.claim_refund",
            ix: mkt_ix(
                m::claim_refund(k, w.open.market, w.open.record, h.mint, *key_ta),
                mkt::instruction::ClaimRefund {},
            ),
            expect: Expected::Anchor(Anchor::AccountNotInitialized),
        },
        Attempt {
            name: "mkt.withdraw_liquidity",
            ix: mkt_ix(
                m::withdraw_liquidity(k, w.open.market, h.mint, *key_ta),
                mkt::instruction::WithdrawLiquidity {},
            ),
            expect: Expected::Mkt(M::NotMarketCreator),
        },
        Attempt {
            name: "mkt.claim_fees.creator_share",
            ix: mkt_ix(
                m::claim_fees(k, w.open.market, h.mint, *key_ta),
                mkt::instruction::ClaimFees {
                    _share: mkt::FeeShare::Creator,
                },
            ),
            expect: Expected::Mkt(M::NotFeeClaimant),
        },
        Attempt {
            name: "mkt.claim_fees.app_share",
            ix: mkt_ix(
                m::claim_fees(k, w.open.market, h.mint, h.fee_destination),
                mkt::instruction::ClaimFees {
                    _share: mkt::FeeShare::App,
                },
            ),
            expect: Expected::Mkt(M::NotFeeClaimant),
        },
    ];

    if let Some((channel, member)) = &w.channel {
        out.push(Attempt {
            name: "mkt.approve_member",
            ix: mkt_ix(
                m::approve_member(k, *channel, &k),
                mkt::instruction::ApproveMember { _wallet: k },
            ),
            expect: Expected::Mkt(M::NotChannelOwner),
        });
        out.push(Attempt {
            name: "mkt.remove_member",
            ix: mkt_ix(
                m::remove_member(k, *channel, member),
                mkt::instruction::RemoveMember {},
            ),
            expect: Expected::Mkt(M::NotChannelOwner),
        });
        out.push(Attempt {
            name: "mkt.leave_channel",
            ix: mkt_ix(
                m::leave_channel(k, *channel),
                mkt::instruction::LeaveChannel {},
            ),
            // The key has no membership record in the channel.
            expect: Expected::Anchor(Anchor::AccountNotInitialized),
        });
    }
    if let Some((private, approved)) = &w.private {
        out.push(Attempt {
            name: "mkt.approve_trader",
            ix: mkt_ix(
                m::approve_trader(k, private.market, &k),
                mkt::instruction::ApproveTrader { _wallet: k },
            ),
            expect: Expected::Mkt(M::NotMarketCreator),
        });
        out.push(Attempt {
            name: "mkt.revoke_trader",
            ix: mkt_ix(
                m::revoke_trader(k, private.market, approved),
                mkt::instruction::RevokeTrader {},
            ),
            expect: Expected::Mkt(M::NotMarketCreator),
        });
    }
    if let Some((record, disputer, disputer_ta)) = &w.disputed {
        out.push(Attempt {
            name: "res.settle_bond.return_to_key",
            ix: res_ix(
                r::settle_bond(*record, disputer, h.mint, *key_ta, h.treasury),
                res::instruction::SettleBond {},
            ),
            expect: Expected::Res(R::InvalidTokenOwner),
        });
        out.push(Attempt {
            name: "res.settle_bond.forfeit_to_key",
            ix: res_ix(
                r::settle_bond(*record, disputer, h.mint, *disputer_ta, *key_ta),
                res::instruction::SettleBond {},
            ),
            expect: Expected::Res(R::InvalidTreasury),
        });
    }
    out.retain(|a| !exclude.contains(&a.name));
    out
}

/// Sends every attempt signed by `key` alone and asserts its exact error,
/// and that no watched token account (vaults, bond vault, treasury, fee
/// destination, the key's own account) changed. Returns the names tried.
pub fn run_rejections(
    e: &mut Env,
    w: &MatrixWorld,
    key: &Keypair,
    exclude: &[&str],
) -> Vec<&'static str> {
    let key_ta = e.h.token_account(&key.pubkey(), 0);
    let mut watched = w.watched(e);
    watched.push(key_ta);
    let attempts = rejected_attempts(e, w, &key.pubkey(), &key_ta, exclude);
    let mut names = Vec::new();
    for a in attempts {
        let before: Vec<u64> = watched.iter().map(|t| e.h.balance(t)).collect();
        a.expect.assert(e.h.send(&[a.ix], &[key]), a.name);
        let after: Vec<u64> = watched.iter().map(|t| e.h.balance(t)).collect();
        assert_eq!(before, after, "{}: a token balance changed", a.name);
        names.push(a.name);
    }
    names
}

/// A fresh harness where neither program is initialised: `initialize` of
/// both programs by `key` must fail with `NotUpgradeAuthority`.
pub fn assert_cannot_initialize(h: &mut crate::Harness, key: &Keypair) {
    let ix = res_ix(
        r::initialize(key.pubkey(), h.mint, h.treasury),
        res::instruction::Initialize {
            _params: fixtures::protocol_params(h),
        },
    );
    h.send(&[ix], &[key])
        .expect_res(R::NotUpgradeAuthority, "resolution initialize");
    let ix = mkt_ix(
        m::initialize(key.pubkey(), h.mint, h.fee_destination),
        mkt::instruction::Initialize {
            _params: fixtures::app_params(h),
        },
    );
    h.send(&[ix], &[key])
        .expect_mkt(M::NotUpgradeAuthority, "markets initialize");
}
