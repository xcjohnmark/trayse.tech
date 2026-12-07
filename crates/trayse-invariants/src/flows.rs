//! Real instruction paths, and the two ways to build a test environment:
//! [`Env::real`] (every account created by the programs' own instructions)
//! and [`Env::seeded`] (the same accounts written directly, exactly as the
//! handler contracts say they are written).
//!
//! Real flows return [`TxResult`]. With the Phase 1.4/1.5 stub handlers they
//! fail with `NotImplemented`, which is why tests that use them are ignored
//! until the phase that implements the handlers.

use anchor_lang::prelude::Pubkey;
use solana_keypair::Keypair;
use solana_signer::Signer;
use trayse_markets as mkt;
use trayse_resolution as res;

use crate::fixtures::{self, TemplateFixture};
use crate::harness::{Harness, TxFailure, TxResult, USDC};
use crate::ix::{m, mkt_ix, r, res_ix};
use crate::pda;
use anchor_lang::solana_program::instruction::Instruction;

// ===========================================================================
// Resolution program
// ===========================================================================

/// A resolution record registered directly by a (third-party) integrator,
/// without the Markets program. Resolution-only tests use these, so they
/// depend only on the Resolution program's phase.
#[derive(Clone, Debug)]
pub struct RecordRef {
    pub record: Pubkey,
    pub integrator_authority: Pubkey,
    pub integrator: Pubkey,
    pub market_ref: [u8; 32],
    pub template: TemplateFixture,
    pub declared_creator: Pubkey,
    pub outcome_count: u8,
    pub trading_cutoff: i64,
    pub earliest_resolution: i64,
    pub resolve_deadline: i64,
    pub price: res::PriceParams,
}

impl RecordRef {
    /// `register_resolution` arguments for this record.
    pub fn args(&self) -> res::RegisterResolutionArgs {
        res::RegisterResolutionArgs {
            market_ref: self.market_ref,
            template_id: self.template.id,
            template_version: self.template.version,
            parameter_commitment: trayse_commit::sha256(&self.market_ref),
            declared_creator: self.declared_creator,
            outcome_count: self.outcome_count,
            trading_cutoff: self.trading_cutoff,
            earliest_resolution: self.earliest_resolution,
            resolve_deadline: self.resolve_deadline,
            restricted: false,
            price: self.price,
        }
    }

    /// `post_outcome` arguments naming this record's template.
    pub fn outcome(&self, index: u8) -> res::PostOutcomeArgs {
        res::PostOutcomeArgs {
            template_id: self.template.id,
            template_version: self.template.version,
            result: res::PostedResult::Outcome { index },
            evidence_hash: evidence(index as u64),
        }
    }

    /// `post_outcome` arguments for a void with `reason`.
    pub fn void(&self, reason: u16) -> res::PostOutcomeArgs {
        res::PostOutcomeArgs {
            template_id: self.template.id,
            template_version: self.template.version,
            result: res::PostedResult::Void { reason },
            evidence_hash: evidence(1000 + reason as u64),
        }
    }
}

/// A non-zero evidence hash.
pub fn evidence(n: u64) -> [u8; 32] {
    trayse_commit::sha256(&n.to_le_bytes())
}

/// Clear price parameters for the crypto templates: BTC/USD, strike
/// 100,000 USD at exponent -8.
pub fn btc_price_params() -> res::PriceParams {
    res::PriceParams {
        feed_id: fixtures::btc_feed(),
        strike_price: 100_000 * 100_000_000,
        strike_expo: -8,
    }
}

impl Harness {
    pub fn init_protocol(&mut self) -> TxResult {
        let params = fixtures::protocol_params(self);
        let ix = res_ix(
            r::initialize(self.upgrade_authority.pubkey(), self.mint, self.treasury),
            res::instruction::Initialize { _params: params },
        );
        let ua = self.upgrade_authority.insecure_clone();
        self.send(&[ix], &[&ua])
    }

    pub fn add_resolver(&mut self, authority: &Pubkey) -> TxResult {
        let gov = self.governance.insecure_clone();
        let ix = res_ix(
            r::add_resolver(gov.pubkey(), gov.pubkey(), authority),
            res::instruction::AddResolver {
                _resolver_authority: *authority,
            },
        );
        self.send(&[ix], &[&gov])
    }

    pub fn remove_resolver(&mut self, authority: &Pubkey) -> TxResult {
        let gov = self.governance.insecure_clone();
        let ix = res_ix(
            r::remove_resolver(gov.pubkey(), authority),
            res::instruction::RemoveResolver {},
        );
        self.send(&[ix], &[&gov])
    }

    pub fn register_template(&mut self, t: &TemplateFixture) -> TxResult {
        let gov = self.governance.insecure_clone();
        let ix = res_ix(
            r::register_template(gov.pubkey(), gov.pubkey(), t.address()),
            res::instruction::RegisterTemplate { _args: t.args() },
        );
        self.send(&[ix], &[&gov])
    }

    pub fn set_template_status(
        &mut self,
        t: &TemplateFixture,
        status: res::TemplateStatus,
    ) -> TxResult {
        let gov = self.governance.insecure_clone();
        let ix = res_ix(
            r::set_template_status(gov.pubkey(), t.address()),
            res::instruction::SetTemplateStatus { _status: status },
        );
        self.send(&[ix], &[&gov])
    }

    /// `register_integrator` for `authority` (registration open: no
    /// governance co-signature).
    pub fn register_integrator(&mut self, authority: &Keypair) -> TxResult {
        let ix = res_ix(
            r::register_integrator(authority.pubkey(), authority.pubkey(), None),
            res::instruction::RegisterIntegrator {},
        );
        self.send(&[ix], &[authority])
    }

    /// `register_resolution` by the integrator `authority`, optionally
    /// co-signed by the registrar.
    pub fn register_resolution(
        &mut self,
        authority: &Keypair,
        rec: &RecordRef,
        registrar: bool,
    ) -> TxResult {
        let reg = self.registrar.insecure_clone();
        let ix = res_ix(
            r::register_resolution(
                authority.pubkey(),
                authority.pubkey(),
                rec.template.address(),
                registrar.then(|| reg.pubkey()),
                &rec.market_ref,
            ),
            res::instruction::RegisterResolution { _args: rec.args() },
        );
        if registrar {
            self.send(&[ix], &[authority, &reg])
        } else {
            self.send(&[ix], &[authority])
        }
    }

    pub fn cancel_resolution(&mut self, authority: &Keypair, record: &Pubkey) -> TxResult {
        let ix = res_ix(
            r::cancel_resolution(authority.pubkey(), *record),
            res::instruction::CancelResolution {},
        );
        self.send(&[ix], &[authority])
    }

    pub fn post_outcome(
        &mut self,
        resolver: &Keypair,
        record: &Pubkey,
        template: &Pubkey,
        args: res::PostOutcomeArgs,
    ) -> TxResult {
        let ix = res_ix(
            r::post_outcome(resolver.pubkey(), *record, *template),
            res::instruction::PostOutcome { _args: args },
        );
        self.send(&[ix], &[resolver])
    }

    pub fn resolve_with_pyth(
        &mut self,
        payer: &Keypair,
        record: &Pubkey,
        template: &Pubkey,
        price_update: &Pubkey,
    ) -> TxResult {
        let ix = res_ix(
            r::resolve_with_pyth(*record, *template, *price_update),
            res::instruction::ResolveWithPyth {},
        );
        self.send(&[ix], &[payer])
    }

    pub fn finalize(&mut self, payer: &Keypair, record: &Pubkey) -> TxResult {
        let ix = res_ix(r::finalize(*record), res::instruction::Finalize {});
        self.send(&[ix], &[payer])
    }

    pub fn expire(&mut self, payer: &Keypair, record: &Pubkey) -> TxResult {
        let ix = res_ix(r::expire(*record), res::instruction::Expire {});
        self.send(&[ix], &[payer])
    }

    pub fn dispute(
        &mut self,
        disputer: &Keypair,
        record: &Pubkey,
        token_account: &Pubkey,
        n: u64,
    ) -> TxResult {
        let ix = res_ix(
            r::dispute(disputer.pubkey(), *record, self.mint, *token_account),
            res::instruction::Dispute {
                _args: res::DisputeArgs {
                    evidence_hash: evidence(5_000 + n),
                },
            },
        );
        self.send(&[ix], &[disputer])
    }

    pub fn open_review(&mut self, record: &Pubkey) -> TxResult {
        let arb = self.arbiter.insecure_clone();
        let ix = res_ix(
            r::open_review(arb.pubkey(), *record),
            res::instruction::OpenReview {},
        );
        self.send(&[ix], &[&arb])
    }

    pub fn rule_dispute(
        &mut self,
        record: &Pubkey,
        template: &Pubkey,
        ruling: res::RulingArg,
    ) -> TxResult {
        let arb = self.arbiter.insecure_clone();
        let ix = res_ix(
            r::rule_dispute(arb.pubkey(), *record, *template),
            res::instruction::RuleDispute {
                _args: res::RuleDisputeArgs {
                    ruling,
                    reasons_hash: evidence(9_999),
                },
            },
        );
        self.send(&[ix], &[&arb])
    }

    pub fn settle_bond(
        &mut self,
        payer: &Keypair,
        record: &Pubkey,
        disputer: &Pubkey,
        disputer_ta: &Pubkey,
    ) -> TxResult {
        let ix = res_ix(
            r::settle_bond(*record, disputer, self.mint, *disputer_ta, self.treasury),
            res::instruction::SettleBond {},
        );
        self.send(&[ix], &[payer])
    }

    /// Reads a Resolution record.
    pub fn record(&self, address: &Pubkey) -> res::Resolution {
        self.get(address)
    }
}

// ===========================================================================
// Markets program
// ===========================================================================

/// What a test asks `create_market` for.
#[derive(Clone, Debug)]
pub struct MarketSpec {
    pub template: TemplateFixture,
    pub visibility: mkt::Visibility,
    pub channel: Option<Pubkey>,
    pub outcome_count: u8,
    pub trading_cutoff: i64,
    pub restricted: bool,
    pub price: res::PriceParams,
}

impl MarketSpec {
    /// Public BTC/USD >= 100,000 market (`crypto.price_at_time.gte@1`),
    /// expiry `cutoff`. Permissionless: no registrar approval.
    pub fn crypto_public(cutoff: i64) -> Self {
        MarketSpec {
            template: fixtures::crypto_gte(),
            visibility: mkt::Visibility::Public,
            channel: None,
            outcome_count: 2,
            trading_cutoff: cutoff,
            restricted: false,
            price: btc_price_params(),
        }
    }

    /// Private (restricted) crypto market, optionally in a channel.
    pub fn crypto_private(cutoff: i64, channel: Option<Pubkey>) -> Self {
        MarketSpec {
            visibility: mkt::Visibility::Private,
            channel,
            restricted: true,
            ..Self::crypto_public(cutoff)
        }
    }

    /// Public market on the test-only multi-outcome template (registrar
    /// approval, resolved by a resolver's `post_outcome`).
    pub fn multi_public(cutoff: i64, outcome_count: u8) -> Self {
        MarketSpec {
            template: fixtures::test_multi_outcome(),
            visibility: mkt::Visibility::Public,
            channel: None,
            outcome_count,
            trading_cutoff: cutoff,
            restricted: false,
            price: res::PriceParams::default(),
        }
    }

    pub fn needs_registrar(&self) -> bool {
        self.template.registration_mode == res::RegistrationMode::Approval
    }

    pub fn create_args(&self, salt: u8) -> mkt::CreateMarketArgs {
        mkt::CreateMarketArgs {
            visibility: self.visibility,
            question_commitment: trayse_commit::question_text_commitment(
                "Will it happen?",
                &[salt; 32],
            ),
            rule_commitment: [0; 32],
            template_id: self.template.id,
            template_version: self.template.version,
            parameter_commitment: trayse_commit::sha256(&[salt, self.outcome_count]),
            outcome_count: self.outcome_count,
            trading_cutoff: self.trading_cutoff,
            earliest_resolution: self.trading_cutoff + self.template.earliest_after_cutoff,
            resolve_deadline: self.trading_cutoff + self.template.deadline_after_cutoff,
            restricted: self.restricted,
            price: mkt::ResolutionPriceParams {
                feed_id: self.price.feed_id,
                strike_price: self.price.strike_price,
                strike_expo: self.price.strike_expo,
            },
        }
    }
}

/// A market and the addresses tests need.
#[derive(Clone, Debug)]
pub struct MarketRef {
    pub market: Pubkey,
    pub record: Pubkey,
    pub vault: Pubkey,
    pub creator: Pubkey,
    pub number: u64,
    pub template: TemplateFixture,
    pub outcome_count: u8,
    pub trading_cutoff: i64,
    pub earliest_resolution: i64,
    pub resolve_deadline: i64,
    pub visibility: mkt::Visibility,
    pub channel: Option<Pubkey>,
}

impl MarketRef {
    fn new(creator: Pubkey, number: u64, spec: &MarketSpec) -> Self {
        let market = pda::market(&creator, number);
        MarketRef {
            market,
            record: pda::market_resolution(&market),
            vault: pda::vault(&market),
            creator,
            number,
            template: spec.template.clone(),
            outcome_count: spec.outcome_count,
            trading_cutoff: spec.trading_cutoff,
            earliest_resolution: spec.trading_cutoff + spec.template.earliest_after_cutoff,
            resolve_deadline: spec.trading_cutoff + spec.template.deadline_after_cutoff,
            visibility: spec.visibility,
            channel: spec.channel,
        }
    }

    /// `post_outcome` arguments naming the market's template.
    pub fn outcome(&self, index: u8) -> res::PostOutcomeArgs {
        res::PostOutcomeArgs {
            template_id: self.template.id,
            template_version: self.template.version,
            result: res::PostedResult::Outcome { index },
            evidence_hash: evidence(index as u64),
        }
    }

    pub fn void(&self, reason: u16) -> res::PostOutcomeArgs {
        res::PostOutcomeArgs {
            template_id: self.template.id,
            template_version: self.template.version,
            result: res::PostedResult::Void { reason },
            evidence_hash: evidence(1000 + reason as u64),
        }
    }
}

impl Harness {
    pub fn init_app(&mut self) -> TxResult {
        let params = fixtures::app_params(self);
        let ix = mkt_ix(
            m::initialize(
                self.upgrade_authority.pubkey(),
                self.mint,
                self.fee_destination,
            ),
            mkt::instruction::Initialize { _params: params },
        );
        let ua = self.upgrade_authority.insecure_clone();
        self.send(&[ix], &[&ua])
    }

    pub fn register_app_integrator(&mut self) -> TxResult {
        let admin = self.admin.insecure_clone();
        let ix = mkt_ix(
            m::register_integrator(admin.pubkey(), admin.pubkey(), None),
            mkt::instruction::RegisterIntegrator {},
        );
        self.send(&[ix], &[&admin])
    }

    pub fn set_pause(&mut self, paused: bool) -> TxResult {
        let admin = self.admin.insecure_clone();
        let ix = mkt_ix(
            m::set_pause(admin.pubkey()),
            mkt::instruction::SetPause { _paused: paused },
        );
        self.send(&[ix], &[&admin])
    }

    pub fn grant_creator(&mut self, wallet: &Pubkey) -> TxResult {
        let ca = self.creator_admin.insecure_clone();
        let ix = mkt_ix(
            m::grant_creator(ca.pubkey(), ca.pubkey(), wallet),
            mkt::instruction::GrantCreator { _wallet: *wallet },
        );
        self.send(&[ix], &[&ca])
    }

    pub fn revoke_creator(&mut self, wallet: &Pubkey) -> TxResult {
        let ca = self.creator_admin.insecure_clone();
        let ix = mkt_ix(
            m::revoke_creator(ca.pubkey(), wallet),
            mkt::instruction::RevokeCreator {},
        );
        self.send(&[ix], &[&ca])
    }

    /// The creator's next market and channel numbers (0 if no record).
    pub fn creator_counts(&self, wallet: &Pubkey) -> (u64, u64) {
        self.fetch::<mkt::Creator>(&pda::creator(wallet))
            .map(|c| (c.market_count, c.channel_count))
            .unwrap_or((0, 0))
    }

    pub fn create_channel(&mut self, creator: &Keypair) -> Result<Pubkey, TxFailure> {
        let (_, n) = self.creator_counts(&creator.pubkey());
        let ix = mkt_ix(
            m::create_channel(creator.pubkey(), n),
            mkt::instruction::CreateChannel {},
        );
        self.send(&[ix], &[creator])?;
        Ok(pda::channel(&creator.pubkey(), n))
    }

    pub fn approve_member(
        &mut self,
        creator: &Keypair,
        channel: &Pubkey,
        wallet: &Pubkey,
    ) -> TxResult {
        let ix = mkt_ix(
            m::approve_member(creator.pubkey(), *channel, wallet),
            mkt::instruction::ApproveMember { _wallet: *wallet },
        );
        self.send(&[ix], &[creator])
    }

    pub fn remove_member(
        &mut self,
        creator: &Keypair,
        channel: &Pubkey,
        wallet: &Pubkey,
    ) -> TxResult {
        let ix = mkt_ix(
            m::remove_member(creator.pubkey(), *channel, wallet),
            mkt::instruction::RemoveMember {},
        );
        self.send(&[ix], &[creator])
    }

    pub fn leave_channel(&mut self, wallet: &Keypair, channel: &Pubkey) -> TxResult {
        let ix = mkt_ix(
            m::leave_channel(wallet.pubkey(), *channel),
            mkt::instruction::LeaveChannel {},
        );
        self.send(&[ix], &[wallet])
    }

    /// The `create_market` instruction for the creator's next market.
    pub fn create_market_ix(
        &self,
        creator: &Pubkey,
        spec: &MarketSpec,
        salt: u8,
    ) -> (Instruction, MarketRef) {
        let (n, _) = self.creator_counts(creator);
        let mref = MarketRef::new(*creator, n, spec);
        let ix = mkt_ix(
            m::create_market(
                *creator,
                n,
                spec.channel,
                spec.template.address(),
                spec.needs_registrar().then(|| self.registrar.pubkey()),
            ),
            mkt::instruction::CreateMarket {
                _args: spec.create_args(salt),
            },
        );
        (ix, mref)
    }

    /// `create_market` (co-signed by the registrar for approval templates).
    pub fn create_market(
        &mut self,
        creator: &Keypair,
        spec: &MarketSpec,
    ) -> Result<MarketRef, TxFailure> {
        let (ix, mref) = self.create_market_ix(&creator.pubkey(), spec, mref_salt(spec));
        let reg = self.registrar.insecure_clone();
        if spec.needs_registrar() {
            self.send(&[ix], &[creator, &reg])?;
        } else {
            self.send(&[ix], &[creator])?;
        }
        Ok(mref)
    }

    pub fn fund_market(
        &mut self,
        creator: &Keypair,
        creator_ta: &Pubkey,
        mr: &MarketRef,
        amount: u64,
    ) -> TxResult {
        let ix = mkt_ix(
            m::fund_market(creator.pubkey(), mr.market, self.mint, *creator_ta),
            mkt::instruction::FundMarket { _amount: amount },
        );
        self.send(&[ix], &[creator])
    }

    pub fn approve_trader(
        &mut self,
        creator: &Keypair,
        mr: &MarketRef,
        wallet: &Pubkey,
    ) -> TxResult {
        let ix = approve_trader_ix(&creator.pubkey(), mr, wallet);
        self.send(&[ix], &[creator])
    }

    pub fn revoke_trader(
        &mut self,
        creator: &Keypair,
        mr: &MarketRef,
        wallet: &Pubkey,
    ) -> TxResult {
        let ix = mkt_ix(
            m::revoke_trader(creator.pubkey(), mr.market, wallet),
            mkt::instruction::RevokeTrader {},
        );
        self.send(&[ix], &[creator])
    }

    pub fn cancel_market(
        &mut self,
        creator: &Keypair,
        creator_ta: &Pubkey,
        mr: &MarketRef,
        funded: bool,
    ) -> TxResult {
        let ix = mkt_ix(
            m::cancel_market(
                creator.pubkey(),
                mr.market,
                funded.then_some(mr.vault),
                funded.then_some(*creator_ta),
            ),
            mkt::instruction::CancelMarket {},
        );
        self.send(&[ix], &[creator])
    }

    /// The `buy` instruction, with the approval accounts the route needs:
    /// the signer's `MarketAccess` and `ChannelMember` PDAs are supplied
    /// when they exist.
    pub fn buy_ix(
        &self,
        trader: &Pubkey,
        trader_ta: &Pubkey,
        mr: &MarketRef,
        outcome: u8,
        amount: u64,
        min_shares: u64,
    ) -> Instruction {
        let access = pda::market_access(&mr.market, trader);
        let member = mr.channel.map(|c| pda::channel_member(&c, trader));
        let accounts = mkt::accounts::Buy {
            market_access: self.exists(&access).then_some(access),
            channel_member: member.filter(|m| self.exists(m)),
            ..m::buy(*trader, mr.market, self.mint, *trader_ta)
        };
        mkt_ix(
            accounts,
            mkt::instruction::Buy {
                _args: mkt::BuyArgs {
                    outcome,
                    amount,
                    min_shares,
                },
            },
        )
    }

    pub fn buy(
        &mut self,
        trader: &Keypair,
        trader_ta: &Pubkey,
        mr: &MarketRef,
        outcome: u8,
        amount: u64,
        min_shares: u64,
    ) -> TxResult {
        let ix = self.buy_ix(&trader.pubkey(), trader_ta, mr, outcome, amount, min_shares);
        self.send(&[ix], &[trader])
    }

    pub fn sell_ix(
        &self,
        trader: &Pubkey,
        trader_ta: &Pubkey,
        mr: &MarketRef,
        outcome: u8,
        shares: u64,
        min_proceeds: u64,
    ) -> Instruction {
        mkt_ix(
            m::sell(*trader, mr.market, self.mint, *trader_ta),
            mkt::instruction::Sell {
                _args: mkt::SellArgs {
                    outcome,
                    shares,
                    min_proceeds,
                },
            },
        )
    }

    pub fn sell(
        &mut self,
        trader: &Keypair,
        trader_ta: &Pubkey,
        mr: &MarketRef,
        outcome: u8,
        shares: u64,
        min_proceeds: u64,
    ) -> TxResult {
        let ix = self.sell_ix(
            &trader.pubkey(),
            trader_ta,
            mr,
            outcome,
            shares,
            min_proceeds,
        );
        self.send(&[ix], &[trader])
    }

    pub fn settle_market(&mut self, payer: &Keypair, mr: &MarketRef) -> TxResult {
        let ix = mkt_ix(
            m::settle_market(mr.market, mr.record),
            mkt::instruction::SettleMarket {},
        );
        self.send(&[ix], &[payer])
    }

    pub fn redeem(&mut self, owner: &Keypair, owner_ta: &Pubkey, mr: &MarketRef) -> TxResult {
        let ix = mkt_ix(
            m::redeem(owner.pubkey(), mr.market, mr.record, self.mint, *owner_ta),
            mkt::instruction::Redeem {},
        );
        self.send(&[ix], &[owner])
    }

    pub fn claim_refund(&mut self, owner: &Keypair, owner_ta: &Pubkey, mr: &MarketRef) -> TxResult {
        let ix = mkt_ix(
            m::claim_refund(owner.pubkey(), mr.market, mr.record, self.mint, *owner_ta),
            mkt::instruction::ClaimRefund {},
        );
        self.send(&[ix], &[owner])
    }

    pub fn withdraw_liquidity(
        &mut self,
        creator: &Keypair,
        creator_ta: &Pubkey,
        mr: &MarketRef,
    ) -> TxResult {
        let ix = mkt_ix(
            m::withdraw_liquidity(creator.pubkey(), mr.market, self.mint, *creator_ta),
            mkt::instruction::WithdrawLiquidity {},
        );
        self.send(&[ix], &[creator])
    }

    pub fn claim_fees(
        &mut self,
        claimant: &Keypair,
        mr: &MarketRef,
        share: mkt::FeeShare,
        destination: &Pubkey,
    ) -> TxResult {
        let ix = mkt_ix(
            m::claim_fees(claimant.pubkey(), mr.market, self.mint, *destination),
            mkt::instruction::ClaimFees { _share: share },
        );
        self.send(&[ix], &[claimant])
    }

    /// Reads a Market.
    pub fn market(&self, mr: &MarketRef) -> mkt::Market {
        self.get(&mr.market)
    }

    /// Reads a position, if any.
    pub fn position(&self, mr: &MarketRef, owner: &Pubkey) -> Option<mkt::Position> {
        self.fetch(&pda::position(&mr.market, owner))
    }
}

pub fn approve_trader_ix(creator: &Pubkey, mr: &MarketRef, wallet: &Pubkey) -> Instruction {
    mkt_ix(
        m::approve_trader(*creator, mr.market, wallet),
        mkt::instruction::ApproveTrader { _wallet: *wallet },
    )
}

fn mref_salt(spec: &MarketSpec) -> u8 {
    (spec.trading_cutoff as u8) ^ spec.outcome_count
}

// ===========================================================================
// Environments
// ===========================================================================

/// One week, in seconds.
pub const WEEK: i64 = 7 * 24 * 3600;

/// A test environment: the harness, an active resolver, an active creator
/// with a funded token account, and every template registered (both crypto
/// templates, the football result template and the test-only multi-outcome
/// template).
pub struct Env {
    pub h: Harness,
    /// An active resolver.
    pub resolver: Keypair,
    /// An active creator.
    pub creator: Keypair,
    /// The creator's collateral account (1,000,000 USDC).
    pub creator_ta: Pubkey,
    /// A funded wallet with no role, for permissionless calls.
    pub anyone: Keypair,
}

impl Env {
    fn keys(mut h: Harness) -> Env {
        let resolver = h.funded();
        let creator = h.funded();
        let creator_ta = h.token_account(&creator.pubkey(), 1_000_000 * USDC);
        let anyone = h.funded();
        Env {
            h,
            resolver,
            creator,
            creator_ta,
            anyone,
        }
    }

    /// Every account created by the programs' own instructions:
    /// Resolution `initialize`, `add_resolver`, four `register_template`;
    /// Markets `initialize`, `register_integrator`, `grant_creator`.
    /// Fails (with the stub handlers: `NotImplemented`) at the first step
    /// that is not implemented.
    pub fn real(h: Harness) -> Result<Env, TxFailure> {
        let mut e = Env::keys(h);
        e.h.init_protocol()?;
        let r = e.resolver.pubkey();
        e.h.add_resolver(&r)?;
        for t in all_templates() {
            e.h.register_template(&t)?;
        }
        e.h.init_app()?;
        e.h.register_app_integrator()?;
        let c = e.creator.pubkey();
        e.h.grant_creator(&c)?;
        Ok(e)
    }

    /// Resolution program only: `initialize`, `add_resolver` and every
    /// template. For Resolution-only tests (Phase 2.1), which use records
    /// registered directly by a third-party integrator.
    pub fn real_protocol(h: Harness) -> Result<Env, TxFailure> {
        let mut e = Env::keys(h);
        e.h.init_protocol()?;
        let r = e.resolver.pubkey();
        e.h.add_resolver(&r)?;
        for t in all_templates() {
            e.h.register_template(&t)?;
        }
        Ok(e)
    }

    /// [`Env::real_protocol`], panicking with the failure.
    pub fn real_protocol_or_panic(h: Harness) -> Env {
        Env::real_protocol(h).ok_or_panic("protocol setup")
    }

    /// [`Env::real`], panicking with the failure (for test setup).
    pub fn real_or_panic(h: Harness) -> Env {
        match Env::real(h) {
            Ok(e) => e,
            Err(f) => panic!(
                "environment setup failed: {:?}\nlogs:\n{}",
                f.error(),
                f.logs()
            ),
        }
    }

    /// The same state as [`Env::real`], written directly.
    pub fn seeded(h: Harness) -> Env {
        let mut e = Env::keys(h);
        let pp = fixtures::protocol_params(&e.h);
        e.h.seed_protocol_config(&pp);
        let r = e.resolver.pubkey();
        e.h.seed_resolver(&r, res::ResolverStatus::Active);
        for t in all_templates() {
            e.h.seed_template(&t, res::TemplateStatus::Active);
        }
        let ap = fixtures::app_params(&e.h);
        e.h.seed_app_config(&ap, false);
        e.h.seed_integrator(&pda::integrator_authority());
        let c = e.creator.pubkey();
        e.h.seed_creator(&c, mkt::CreatorStatus::Active, 0, 0);
        e
    }

    /// A trader wallet with `amount` collateral.
    pub fn trader(&mut self, amount: u64) -> (Keypair, Pubkey) {
        let kp = self.h.funded();
        let ta = self.h.token_account(&kp.pubkey(), amount);
        (kp, ta)
    }

    /// Real: `create_market` + `fund_market` by the environment's creator.
    pub fn open_market(&mut self, spec: &MarketSpec, funding: u64) -> Result<MarketRef, TxFailure> {
        let creator = self.creator.insecure_clone();
        let mr = self.h.create_market(&creator, spec)?;
        let ta = self.creator_ta;
        self.h.fund_market(&creator, &ta, &mr, funding)?;
        Ok(mr)
    }

    /// [`Env::open_market`], panicking with the failure.
    pub fn open_market_or_panic(&mut self, spec: &MarketSpec, funding: u64) -> MarketRef {
        self.open_market(spec, funding)
            .unwrap_or_else(|f| panic!("market setup failed: {:?}\nlogs:\n{}", f.error(), f.logs()))
    }

    /// Seeded: the Market (funded if `funding` is given, with its vault),
    /// its Registered Resolution record, and the creator's next market
    /// number, exactly as `create_market` (+ `fund_market`) write them.
    pub fn seed_market(
        &mut self,
        creator: &Pubkey,
        spec: &MarketSpec,
        funding: Option<u64>,
    ) -> MarketRef {
        let (n, channels) = self.h.creator_counts(creator);
        let mref = MarketRef::new(*creator, n, spec);
        let ap = fixtures::app_params(&self.h);
        let now = self.h.now();
        let mut market = fixtures::unfunded_market(
            &ap,
            *creator,
            n,
            spec.visibility,
            spec.channel.unwrap_or_default(),
            spec.outcome_count,
            spec.trading_cutoff,
            now,
        );
        if let Some(f) = funding {
            market = fixtures::funded(market, f, now);
            self.h.seed_vault(&mref.market, f);
        }
        self.h.seed_market(&market);
        let record = fixtures::registered_record(
            pda::app_integrator(),
            mref.market.to_bytes(),
            &spec.template,
            *creator,
            spec.outcome_count,
            spec.trading_cutoff,
            spec.price,
            now,
            spec.restricted,
        );
        self.h.seed_resolution(&record);
        self.h
            .seed_creator(creator, mkt::CreatorStatus::Active, n + 1, channels);
        mref
    }

    /// A direct (non-Markets) integrator and a record for it, with the
    /// given template, declared creator and cut-off. Real path:
    /// `register_integrator` + `register_resolution`.
    pub fn record_spec(
        &mut self,
        template: &TemplateFixture,
        declared_creator: Pubkey,
        cutoff: i64,
        n: u8,
    ) -> (Keypair, RecordRef) {
        let integrator_kp = self.h.funded();
        let ia = integrator_kp.pubkey();
        let integrator = pda::integrator(&ia);
        let market_ref =
            trayse_commit::sha256(&[ia.as_ref(), &cutoff.to_le_bytes(), &[n]].concat());
        let price = if template.resolver_mode == res::ResolverMode::OnChainVerified {
            btc_price_params()
        } else {
            res::PriceParams::default()
        };
        let rec = RecordRef {
            record: pda::resolution(&integrator, &market_ref),
            integrator_authority: ia,
            integrator,
            market_ref,
            template: template.clone(),
            declared_creator,
            outcome_count: n,
            trading_cutoff: cutoff,
            earliest_resolution: cutoff + template.earliest_after_cutoff,
            resolve_deadline: cutoff + template.deadline_after_cutoff,
            price,
        };
        (integrator_kp, rec)
    }

    /// Real: registers the integrator and the record (registrar co-signs
    /// approval templates).
    pub fn register_record(
        &mut self,
        integrator: &Keypair,
        rec: &RecordRef,
    ) -> Result<(), TxFailure> {
        self.h.register_integrator(integrator)?;
        let approval = rec.template.registration_mode == res::RegistrationMode::Approval;
        self.h.register_resolution(integrator, rec, approval)?;
        Ok(())
    }

    /// Real: a registered record on `template` (Registered state).
    pub fn real_record(
        &mut self,
        template: &TemplateFixture,
        declared_creator: Pubkey,
        cutoff: i64,
    ) -> RecordRef {
        let n = template.min_outcomes;
        let (kp, rec) = self.record_spec(template, declared_creator, cutoff, n);
        self.register_record(&kp, &rec)
            .ok_or_panic("register record");
        rec
    }

    /// Seeded: the same record and integrator, written directly.
    pub fn seed_record(
        &mut self,
        template: &TemplateFixture,
        declared_creator: Pubkey,
        cutoff: i64,
    ) -> RecordRef {
        let n = template.min_outcomes;
        let (_kp, rec) = self.record_spec(template, declared_creator, cutoff, n);
        self.h.seed_integrator(&rec.integrator_authority);
        let now = self.h.now();
        let record = fixtures::registered_record(
            rec.integrator,
            rec.market_ref,
            template,
            declared_creator,
            n,
            cutoff,
            rec.price,
            now,
            false,
        );
        self.h.seed_resolution(&record);
        rec
    }
}

/// The templates every environment registers: both crypto templates, a
/// second version of `crypto.price_at_time.gte` (for INV-10), the football
/// result template and the test-only multi-outcome template.
pub fn all_templates() -> Vec<TemplateFixture> {
    vec![
        fixtures::crypto_gte(),
        fixtures::crypto_gte_v2(),
        fixtures::crypto_lt(),
        fixtures::football_result(),
        fixtures::test_multi_outcome(),
    ]
}

/// `.ok_or_panic(what)` on a result, printing logs.
pub trait OkOrPanic<T> {
    fn ok_or_panic(self, what: &str) -> T;
}

impl<T> OkOrPanic<T> for Result<T, TxFailure> {
    fn ok_or_panic(self, what: &str) -> T {
        match self {
            Ok(v) => v,
            Err(f) => panic!("{what}: {:?}\nlogs:\n{}", f.error(), f.logs()),
        }
    }
}

// ===========================================================================
// Test conveniences
// ===========================================================================

impl Harness {
    /// Rewrites a Resolution record after applying `f` (owner unchanged).
    pub fn update_record(&mut self, address: &Pubkey, f: impl FnOnce(&mut res::Resolution)) {
        let mut r: res::Resolution = self.get(address);
        f(&mut r);
        self.seed_resolution(&r);
    }

    /// Rewrites a Market after applying `f`.
    pub fn update_market(&mut self, mr: &MarketRef, f: impl FnOnce(&mut mkt::Market)) {
        let mut m: mkt::Market = self.get(&mr.market);
        f(&mut m);
        self.seed_market(&m);
    }
}

/// Moves a record to `state` with outcome 0 posted (and, for Final, the
/// final fields set), as the Resolution handlers would leave it.
pub fn record_in_state(r: &mut res::Resolution, state: res::ResolutionState, now: i64) {
    r.state = state;
    if state == res::ResolutionState::Registered {
        return;
    }
    r.posted_outcome = 0;
    r.evidence_hash = evidence(0);
    r.posted_by = Pubkey::new_from_array([9; 32]);
    r.posted_at = now;
    r.dispute_deadline = now + 24 * 3600;
    if state == res::ResolutionState::Disputed {
        r.disputed_at = now;
        r.dispute_count = 1;
    }
    if state == res::ResolutionState::Final {
        r.outcome = 0;
        r.final_at = now;
    }
}

impl Env {
    /// Seeded: a direct record on `football.match_result.ft@1` (resolved by
    /// `post_outcome`), cut-off one week ahead. Resolution-only tests use it
    /// because real registration on an approval template needs Phase 3.2.
    pub fn football_record(&mut self, declared_creator: Pubkey) -> RecordRef {
        let cutoff = self.h.now() + WEEK;
        self.seed_record(&fixtures::football_result(), declared_creator, cutoff)
    }
}

/// The binding fields of a registration (INV-2): template, version,
/// parameter commitment, declared creator, outcome count and timing.
#[allow(clippy::type_complexity)]
pub fn record_binding(
    r: &res::Resolution,
) -> (
    Pubkey,
    [u8; res::TEMPLATE_ID_LEN],
    u16,
    [u8; 32],
    Pubkey,
    u8,
    i64,
    i64,
    i64,
) {
    (
        r.template,
        r.template_id,
        r.template_version,
        r.parameter_commitment,
        r.declared_creator,
        r.outcome_count,
        r.trading_cutoff,
        r.earliest_resolution,
        r.resolve_deadline,
    )
}

/// The binding fields of a market (INV-2): visibility, channel, resolution
/// address, liquidity parameter, outcome count and cut-off.
pub fn market_binding(m: &mkt::Market) -> (mkt::Visibility, Pubkey, Pubkey, u64, u8, i64) {
    (
        m.visibility,
        m.channel,
        m.resolution,
        m.b,
        m.outcome_count,
        m.trading_cutoff,
    )
}
