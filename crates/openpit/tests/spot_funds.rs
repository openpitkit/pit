// Copyright The Pit Project Owners. All rights reserved.
// SPDX-License-Identifier: Apache-2.0
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.
//
// Please see https://openpit.dev and the OWNERS file for details.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use openpit::param::{
    AccountGroupId, AccountId, AdjustmentAmount, Asset, Fee, MonetaryAmount, Pnl, PositionSize,
    Price, Quantity, Side, Trade, TradeAmount,
};
use openpit::pretrade::policies::{
    RateLimit, RateLimitBrokerBarrier, RateLimitPolicy, RateLimitSettings, SpotFundsConfigError,
    SpotFundsPnlBoundsAccountBarrier, SpotFundsPnlBoundsAccountGroupBarrier,
    SpotFundsPnlBoundsBarrier, SpotFundsPolicy, SpotFundsPricingSource, SpotFundsSettings,
};
use openpit::pretrade::SpotFundsLimitMode;
use openpit::pretrade::{
    DropCopyOperation, PolicyPreTradeResult, PreTradeContext, PreTradeDryRunReport, PreTradeLock,
    PreTradePolicy, PreTradeReservation, Reject, RejectCode, RejectScope, Rejects, RuleMode,
    DEFAULT_POLICY_GROUP_ID,
};
use openpit::{
    Engine, FullSync, FullSyncEngine, HasAccountAdjustmentBalance,
    HasAccountAdjustmentBalanceAverageEntryPrice, HasAccountAdjustmentBalanceLowerBound,
    HasAccountAdjustmentBalanceUpperBound, HasAccountAdjustmentHeld,
    HasAccountAdjustmentHeldLowerBound, HasAccountAdjustmentHeldUpperBound,
    HasAccountAdjustmentIncoming, HasAccountAdjustmentIncomingLowerBound,
    HasAccountAdjustmentIncomingUpperBound, HasAccountId, HasAlreadyHeld, HasBalanceAsset,
    HasConfirmed, HasExecutionReportFillFee, HasExecutionReportIsFinal,
    HasExecutionReportLastTrade, HasInstrument, HasPreTradeLock, HasReservedAmountBefore, HasSide,
    Instrument, Mutations, OrderOperation, OrderReview, OutcomeAmount, ReadyEngineBuilder,
    RequestFieldAccessError, SpotFundsMarketData, StorageBuilder, SyncMode, WithOrderOperation,
    WithOrderReview,
};

type TestOrder = OrderOperation;
type TestEngine<Order = TestOrder> = FullSyncEngine<Order, TestReport, TestAdjustment>;

const ACC: u64 = 99224416;

fn commit_drop_copy(engine: &TestEngine, order: TestOrder, message: &str) -> DropCopyOperation {
    let mut operation = engine.apply_drop_copy(order).expect(message);
    operation.commit();
    operation
}

fn settlement_balance_and_held(operation: &DropCopyOperation) -> (OutcomeAmount, OutcomeAmount) {
    let settlement = operation
        .account_adjustments()
        .iter()
        .find(|outcome| outcome.entry.asset == asset("USD"))
        .expect("settlement outcome must be present");
    (
        settlement
            .entry
            .balance
            .expect("settlement balance outcome must be present"),
        settlement
            .entry
            .held
            .expect("settlement held outcome must be present"),
    )
}

// ── TestReport ───────────────────────────────────────────────────────────────

struct TestReport {
    instrument: Instrument,
    account_id: AccountId,
    side: Side,
    last_trade: Option<Trade>,
    fee: Option<MonetaryAmount>,
    reserved_amount_before: TradeAmount,
    is_final: bool,
    lock: PreTradeLock,
}

impl HasInstrument for TestReport {
    fn instrument(&self) -> Result<&Instrument, RequestFieldAccessError> {
        Ok(&self.instrument)
    }
}

impl HasAccountId for TestReport {
    fn account_id(&self) -> Result<AccountId, RequestFieldAccessError> {
        Ok(self.account_id)
    }
}

impl HasSide for TestReport {
    fn side(&self) -> Result<Side, RequestFieldAccessError> {
        Ok(self.side)
    }
}

impl HasExecutionReportLastTrade for TestReport {
    fn last_trade(&self) -> Result<Option<Trade>, RequestFieldAccessError> {
        Ok(self.last_trade)
    }
}

impl HasExecutionReportFillFee for TestReport {
    fn fill_fee(&self) -> Result<Option<MonetaryAmount>, RequestFieldAccessError> {
        Ok(self.fee.clone())
    }
}

impl HasReservedAmountBefore for TestReport {
    fn reserved_amount_before(&self) -> Result<TradeAmount, RequestFieldAccessError> {
        Ok(self.reserved_amount_before)
    }
}

impl HasExecutionReportIsFinal for TestReport {
    fn is_final(&self) -> Result<bool, RequestFieldAccessError> {
        Ok(self.is_final)
    }
}

impl HasPreTradeLock for TestReport {
    fn lock(&self) -> Result<PreTradeLock, RequestFieldAccessError> {
        Ok(self.lock.clone())
    }
}

// ── TestAdjustment ───────────────────────────────────────────────────────────

struct TestAdjustment {
    asset: Asset,
    balance: Option<AdjustmentAmount>,
    balance_average_entry_price: Option<Price>,
    pnl_operation: Option<openpit::PnlState>,
    /// Account-level P&L force-set; `pnl_operation` is the per-position one.
    account_pnl_operation: Option<openpit::PnlState>,
    balance_lower: Option<PositionSize>,
    balance_upper: Option<PositionSize>,
    held: Option<AdjustmentAmount>,
    incoming: Option<AdjustmentAmount>,
}

impl HasBalanceAsset for TestAdjustment {
    fn balance_asset(&self) -> Result<&Asset, RequestFieldAccessError> {
        Ok(&self.asset)
    }
}

impl openpit::HasAccountAdjustmentPnlOperation for TestAdjustment {
    fn account_adjustment_pnl_operation(
        &self,
    ) -> Result<Option<openpit::PnlState>, RequestFieldAccessError> {
        Ok(self.account_pnl_operation)
    }
}

impl HasAccountAdjustmentBalance for TestAdjustment {
    fn balance(&self) -> Result<Option<AdjustmentAmount>, RequestFieldAccessError> {
        Ok(self.balance)
    }

    fn balance_realized_pnl(&self) -> Result<Option<openpit::PnlState>, RequestFieldAccessError> {
        Ok(self.pnl_operation)
    }
}

impl HasAccountAdjustmentBalanceAverageEntryPrice for TestAdjustment {
    fn balance_average_entry_price(&self) -> Result<Option<Price>, RequestFieldAccessError> {
        Ok(self.balance_average_entry_price)
    }
}

impl HasAccountAdjustmentBalanceLowerBound for TestAdjustment {
    fn balance_lower(&self) -> Result<Option<PositionSize>, RequestFieldAccessError> {
        Ok(self.balance_lower)
    }
}

impl HasAccountAdjustmentBalanceUpperBound for TestAdjustment {
    fn balance_upper(&self) -> Result<Option<PositionSize>, RequestFieldAccessError> {
        Ok(self.balance_upper)
    }
}

impl HasAccountAdjustmentHeld for TestAdjustment {
    fn held(&self) -> Result<Option<AdjustmentAmount>, RequestFieldAccessError> {
        Ok(self.held)
    }
}

impl HasAccountAdjustmentHeldLowerBound for TestAdjustment {
    fn held_lower(&self) -> Result<Option<PositionSize>, RequestFieldAccessError> {
        Ok(None)
    }
}

impl HasAccountAdjustmentHeldUpperBound for TestAdjustment {
    fn held_upper(&self) -> Result<Option<PositionSize>, RequestFieldAccessError> {
        Ok(None)
    }
}

impl HasAccountAdjustmentIncoming for TestAdjustment {
    fn incoming(&self) -> Result<Option<AdjustmentAmount>, RequestFieldAccessError> {
        Ok(self.incoming)
    }
}

impl HasAccountAdjustmentIncomingLowerBound for TestAdjustment {
    fn incoming_lower(&self) -> Result<Option<PositionSize>, RequestFieldAccessError> {
        Ok(None)
    }
}

impl HasAccountAdjustmentIncomingUpperBound for TestAdjustment {
    fn incoming_upper(&self) -> Result<Option<PositionSize>, RequestFieldAccessError> {
        Ok(None)
    }
}

// ── value helpers ────────────────────────────────────────────────────────────

fn asset(s: &str) -> Asset {
    Asset::new(s).expect("valid asset")
}

fn instr(under: &str, sett: &str) -> Instrument {
    Instrument::new(asset(under), asset(sett))
}

fn ps(s: &str) -> PositionSize {
    PositionSize::from_str(s).expect("valid position size")
}

fn px(s: &str) -> Price {
    Price::from_str(s).expect("valid price")
}

fn pnl(s: &str) -> Pnl {
    Pnl::from_str(s).expect("valid pnl")
}

fn qty(s: &str) -> Quantity {
    Quantity::from_str(s).expect("valid quantity")
}

fn account() -> AccountId {
    AccountId::from_u64(ACC)
}

// ── request builders ─────────────────────────────────────────────────────────

fn make_order(
    side: Side,
    instrument: Instrument,
    trade_amount: TradeAmount,
    price: Option<Price>,
) -> TestOrder {
    OrderOperation {
        instrument,
        account_id: account(),
        side,
        trade_amount,
        price,
    }
}

fn make_report(
    instrument: Instrument,
    side: Side,
    last_trade: Option<Trade>,
    reserved_amount_before: TradeAmount,
    is_final: bool,
    order_price: Option<Price>,
) -> TestReport {
    let lock = order_price
        .map(|p| PreTradeLock::from_entries([(DEFAULT_POLICY_GROUP_ID, p)]))
        .unwrap_or_default();
    TestReport {
        instrument,
        account_id: account(),
        side,
        last_trade,
        fee: None,
        reserved_amount_before,
        is_final,
        lock,
    }
}

fn balance_adjustment(asset_code: &str, amount: AdjustmentAmount) -> TestAdjustment {
    TestAdjustment {
        asset: asset(asset_code),
        balance: Some(amount),
        balance_average_entry_price: None,
        pnl_operation: None,
        account_pnl_operation: None,
        balance_lower: None,
        balance_upper: None,
        held: None,
        incoming: None,
    }
}

fn held_adj(asset_code: &str, amount: AdjustmentAmount) -> TestAdjustment {
    TestAdjustment {
        asset: asset(asset_code),
        balance: None,
        balance_average_entry_price: None,
        pnl_operation: None,
        account_pnl_operation: None,
        balance_lower: None,
        balance_upper: None,
        held: Some(amount),
        incoming: None,
    }
}

/// Builds a balance adjustment carrying an average entry price.
fn adj_with_avg(
    asset_code: &str,
    balance: Option<AdjustmentAmount>,
    average_entry_price: Option<Price>,
) -> TestAdjustment {
    TestAdjustment {
        asset: asset(asset_code),
        balance,
        balance_average_entry_price: average_entry_price,
        pnl_operation: None,
        account_pnl_operation: None,
        balance_lower: None,
        balance_upper: None,
        held: None,
        incoming: None,
    }
}

fn position_pnl_adjustment(asset_code: &str, value: Pnl) -> TestAdjustment {
    TestAdjustment {
        asset: asset(asset_code),
        balance: None,
        balance_average_entry_price: None,
        pnl_operation: Some(openpit::PnlState::Value(value)),
        account_pnl_operation: None,
        balance_lower: None,
        balance_upper: None,
        held: None,
        incoming: None,
    }
}

/// Force-sets the account-level P&L, the operation guarded by the P&L barrier.
fn account_pnl_adjustment(value: Pnl) -> TestAdjustment {
    TestAdjustment {
        // Account P&L is not asset-scoped; the field is unread on this path.
        asset: asset("USD"),
        balance: None,
        balance_average_entry_price: None,
        pnl_operation: None,
        account_pnl_operation: Some(openpit::PnlState::Value(value)),
        balance_lower: None,
        balance_upper: None,
        held: None,
        incoming: None,
    }
}

/// Builds a balance adjustment with an upper bound, used to force a reject.
fn bounded_balance_adjustment(
    asset_code: &str,
    amount: AdjustmentAmount,
    upper: PositionSize,
) -> TestAdjustment {
    TestAdjustment {
        asset: asset(asset_code),
        balance: Some(amount),
        balance_average_entry_price: None,
        pnl_operation: None,
        account_pnl_operation: None,
        balance_lower: None,
        balance_upper: Some(upper),
        held: None,
        incoming: None,
    }
}

// ── engine builder ───────────────────────────────────────────────────────────

fn build_engine() -> TestEngine {
    spot_funds_builder(None, SpotFundsLimitMode::Enforce, true)
        .build()
        .expect("engine must build")
}

fn spot_funds_policy(
    storage_builder: &StorageBuilder<<FullSync as SyncMode>::StorageLockingPolicyFactory>,
    limit_mode: SpotFundsLimitMode,
) -> SpotFundsPolicy<FullSync, FullSync> {
    let mut settings = SpotFundsSettings::new(0, SpotFundsPricingSource::Mark, std::iter::empty())
        .expect("settings must build");
    settings.set_global_limit_mode(limit_mode);
    SpotFundsPolicy::<FullSync, FullSync>::new(
        settings,
        None::<SpotFundsMarketData<FullSync>>,
        storage_builder,
    )
}

fn spot_funds_builder<
    Order: HasAccountId + HasInstrument + HasConfirmed + HasAlreadyHeld + 'static,
>(
    broker_max_orders: Option<usize>,
    limit_mode: SpotFundsLimitMode,
    order_review: bool,
) -> ReadyEngineBuilder<Order, TestReport, TestAdjustment, FullSync>
where
    SpotFundsPolicy<FullSync, FullSync>:
        PreTradePolicy<Order, TestReport, TestAdjustment, FullSync>,
{
    let builder = Engine::builder::<Order, TestReport, TestAdjustment>();
    let builder = if order_review {
        builder.with_order_review()
    } else {
        builder
    }
    .full_sync();
    let policy = spot_funds_policy(builder.storage_builder(), limit_mode);
    if let Some(max_orders) = broker_max_orders {
        let rate_limit = RateLimitPolicy::new(
            RateLimitSettings::new(
                [RateLimitBrokerBarrier {
                    mode: RuleMode::Reject,
                    limit: RateLimit {
                        max_orders,
                        window: std::time::Duration::from_secs(60),
                    },
                }],
                [],
                [],
                [],
            )
            .expect("rate-limit settings must build"),
            builder.storage_builder(),
        );
        builder.pre_trade(rate_limit).pre_trade(policy)
    } else {
        builder.pre_trade(policy)
    }
}

fn seed<Order: 'static>(engine: &TestEngine<Order>, asset_code: &str, amount: &str) {
    let adj = balance_adjustment(asset_code, AdjustmentAmount::Absolute(ps(amount)));
    engine
        .apply_account_adjustment(account(), &[adj])
        .expect("seed must succeed");
}

// ═════════════════════════════════════════════════════════════════════════════
// Tests
// ═════════════════════════════════════════════════════════════════════════════

// Verifies the full pipeline: reserve → fill → credit.
// After a complete fill the settlement asset decreases by the filled notional
// and the underlying asset is credited by the filled quantity.
// Indirect: subsequent orders whose outcome depends on the expected state.
#[test]
fn buy_limit_full_fill_reduces_settlement_and_credits_underlying() {
    let engine = build_engine();
    seed(&engine, "USD", "10000");

    let aapl_usd = instr("AAPL", "USD");

    // Reserve Buy 10 AAPL @ 200 → holds 2000 USD; available drops to 8000.
    let mut reservation = engine
        .execute_pre_trade(make_order(
            Side::Buy,
            aapl_usd.clone(),
            TradeAmount::Quantity(qty("10")),
            Some(px("200")),
        ))
        .expect("pre-trade must accept");
    reservation.commit();

    // Final fill: 10 @ 200, reserved amount before = 10.
    // Consumes 2000 from held; credits 10 AAPL.
    let report = make_report(
        aapl_usd.clone(),
        Side::Buy,
        Some(Trade {
            price: px("200"),
            quantity: qty("10"),
        }),
        TradeAmount::Quantity(qty("10")),
        true,
        Some(px("200")),
    );
    let post = engine.apply_execution_report(&report);
    assert!(post.account_blocks.is_empty());

    // USD available = 8000: Buy 40 @ 200 (notional 8000) must fit.
    assert!(
        engine
            .execute_pre_trade(make_order(
                Side::Buy,
                aapl_usd.clone(),
                TradeAmount::Quantity(qty("40")),
                Some(px("200")),
            ))
            .is_ok(),
        "Buy 40 @ 200 must fit USD available = 8000"
    );

    // Buy 41 @ 200 = 8200 > 8000 must be rejected.
    assert!(
        engine
            .execute_pre_trade(make_order(
                Side::Buy,
                aapl_usd.clone(),
                TradeAmount::Quantity(qty("41")),
                Some(px("200")),
            ))
            .is_err(),
        "Buy 41 @ 200 must exceed USD available = 8000"
    );

    // AAPL available = 10: Sell 10 must fit.
    assert!(
        engine
            .execute_pre_trade(make_order(
                Side::Sell,
                aapl_usd.clone(),
                TradeAmount::Quantity(qty("10")),
                Some(px("200")),
            ))
            .is_ok(),
        "Sell 10 AAPL must fit available = 10"
    );

    // Sell 11 AAPL = 11 > 10 must be rejected.
    assert!(
        engine
            .execute_pre_trade(make_order(
                Side::Sell,
                aapl_usd,
                TradeAmount::Quantity(qty("11")),
                Some(px("200")),
            ))
            .is_err(),
        "Sell 11 AAPL must exceed available = 10"
    );
}

// Verifies that a rejected order leaves holdings unchanged.
// A Buy whose notional exceeds available funds must be rejected and the
// subsequent order must still see the original available amount.
#[test]
fn buy_insufficient_funds_rejects_with_state_unchanged() {
    let engine = build_engine();
    seed(&engine, "USD", "10000");

    let aapl_usd = instr("AAPL", "USD");

    // Buy 100 AAPL @ 200 = 20000 notional > 10000 available → reject.
    let result = engine.execute_pre_trade(make_order(
        Side::Buy,
        aapl_usd.clone(),
        TradeAmount::Quantity(qty("100")),
        Some(px("200")),
    ));
    let Err(rejects) = result else {
        panic!("must reject: notional exceeds available")
    };
    assert_eq!(rejects[0].code, RejectCode::InsufficientFunds);

    // State is unchanged: USD = 10000 is still fully available after the
    // rejection.
    assert!(
        engine
            .execute_pre_trade(make_order(
                Side::Buy,
                aapl_usd,
                TradeAmount::Quantity(qty("50")),
                Some(px("200")),
            ))
            .is_ok(),
        "Buy 50 @ 200 (= 10000 notional) must succeed after rejection: USD available = 10000"
    );
}

// Verifies the funds limit mode is switchable at runtime through
// the same `Configurator::spot_funds` surface as slippage: an under-funded buy
// is rejected under the default Enforce mode and accepted after the global mode
// is flipped to TrackOnly, then rejected again after flipping back.
#[test]
fn runtime_limit_mode_switch_toggles_insufficient_funds_gating() {
    let engine = build_engine();
    seed(&engine, "USD", "1000");

    let aapl_usd = instr("AAPL", "USD");
    let name = SpotFundsPolicy::<FullSync, FullSync>::NAME;
    let under_funded = || {
        make_order(
            Side::Buy,
            aapl_usd.clone(),
            // Buy 10 @ 200 = 2000 notional > 1000 available.
            TradeAmount::Quantity(qty("10")),
            Some(px("200")),
        )
    };

    // Default Enforce: the under-funded buy is rejected.
    let Err(rejects) = engine.execute_pre_trade(under_funded()) else {
        panic!("enforce must reject: notional exceeds available")
    };
    assert_eq!(rejects[0].code, RejectCode::InsufficientFunds);

    // Flip the global mode to TrackOnly at runtime.
    engine
        .configure()
        .spot_funds(name, |s| {
            s.set_global_limit_mode(SpotFundsLimitMode::TrackOnly);
            Ok::<(), SpotFundsConfigError>(())
        })
        .expect("runtime limit-mode update must publish");

    // The same under-funded buy now passes and records its reservation.
    engine
        .execute_pre_trade(under_funded())
        .expect("track-only must accept the under-funded buy")
        .commit();

    // Flip back to Enforce: the available balance is now -1000 (held 2000), so
    // a further buy is rejected on insufficiency once gating is restored.
    engine
        .configure()
        .spot_funds(name, |s| {
            s.set_global_limit_mode(SpotFundsLimitMode::Enforce);
            Ok::<(), SpotFundsConfigError>(())
        })
        .expect("runtime limit-mode update must publish");
    let Err(rejects) = engine.execute_pre_trade(under_funded()) else {
        panic!("enforce must reject again after switching back")
    };
    assert_eq!(rejects[0].code, RejectCode::InsufficientFunds);
}

#[test]
fn drop_copy_applies_underfunded_spot_funds_changes() {
    let engine = build_engine();
    seed(&engine, "USD", "1000");
    let aapl_usd = instr("AAPL", "USD");

    let result = commit_drop_copy(
        &engine,
        make_order(
            Side::Buy,
            aapl_usd.clone(),
            TradeAmount::Quantity(qty("10")),
            Some(px("200")),
        ),
        "limit drop-copy must be admitted",
    );

    let settlement = result
        .account_adjustments()
        .iter()
        .find(|outcome| outcome.entry.asset == asset("USD"))
        .expect("settlement outcome must be present");
    let balance = settlement
        .entry
        .balance
        .expect("settlement balance outcome must be present");
    assert_eq!(balance.delta, ps("-2000"));
    assert_eq!(balance.absolute, ps("-1000"));
    let held = settlement
        .entry
        .held
        .expect("settlement held outcome must be present");
    assert_eq!(held.delta, ps("2000"));
    assert_eq!(held.absolute, ps("2000"));

    let underlying = result
        .account_adjustments()
        .iter()
        .find(|outcome| outcome.entry.asset == asset("AAPL"))
        .expect("underlying outcome must be present");
    let incoming = underlying
        .entry
        .incoming
        .expect("underlying incoming outcome must be present");
    assert_eq!(incoming.delta, ps("10"));
    assert_eq!(incoming.absolute, ps("10"));

    let Err(rejects) = engine.execute_pre_trade(make_order(
        Side::Buy,
        aapl_usd,
        TradeAmount::Quantity(qty("1")),
        Some(px("1")),
    )) else {
        panic!("ordinary pre-trade must enforce the negative available balance")
    };
    assert_eq!(rejects[0].code, RejectCode::InsufficientFunds);
}

#[test]
fn drop_copy_rollback_restores_spot_funds_held_and_available() {
    let engine = build_engine();
    seed(&engine, "USD", "1000");
    let order = make_order(
        Side::Buy,
        instr("AAPL", "USD"),
        TradeAmount::Quantity(qty("5")),
        Some(px("200")),
    );

    let mut operation = engine
        .apply_drop_copy(order.clone())
        .expect("limit drop-copy must be admitted");
    let (balance, held) = settlement_balance_and_held(&operation);
    assert_eq!(balance.absolute, ps("0"));
    assert_eq!(held.absolute, ps("1000"));

    operation.rollback();

    // The whole notional is spendable again, which is only true when both the
    // balance debit and the hold were compensated.
    let mut reservation = engine
        .execute_pre_trade(order.clone())
        .expect("rolled-back drop-copy must release the spot-funds hold");
    reservation.rollback();

    let replayed = commit_drop_copy(&engine, order, "limit drop-copy must be admitted");
    let (balance, held) = settlement_balance_and_held(&replayed);
    assert_eq!(balance.delta, ps("-1000"));
    assert_eq!(balance.absolute, ps("0"));
    assert_eq!(held.delta, ps("1000"));
    assert_eq!(held.absolute, ps("1000"));
}

#[test]
fn drop_copy_market_order_is_rejected_as_missing_required_field() {
    let engine = build_engine();
    seed(&engine, "USD", "1000");

    let rejects = engine
        .apply_drop_copy(make_order(
            Side::Buy,
            instr("AAPL", "USD"),
            TradeAmount::Quantity(qty("10")),
            None,
        ))
        .expect_err("SpotFunds needs a limit price for drop-copy accounting");

    assert_eq!(rejects.len(), 1);
    assert_eq!(rejects[0].code, RejectCode::MissingRequiredField);
    assert_eq!(rejects[0].policy, "SpotFundsPolicy");
    assert_eq!(rejects[0].reason, "limit price is required for drop-copy");
    assert_eq!(
        rejects[0].details,
        "historical market orders cannot be valued at the current market price"
    );
}

fn assert_insufficient_funds<Outcome>(result: Result<Outcome, Rejects>, ctx: &str) {
    let Err(rejects) = result else {
        panic!("{ctx}: expected InsufficientFunds rejection")
    };
    assert_eq!(rejects[0].code, RejectCode::InsufficientFunds, "{ctx}");
}

fn seed_for(engine: &TestEngine, account_id: AccountId, asset_code: &str, amount: &str) {
    let adj = balance_adjustment(asset_code, AdjustmentAmount::Absolute(ps(amount)));
    engine
        .apply_account_adjustment(account_id, &[adj])
        .expect("seed must succeed");
}

fn make_order_for(
    account_id: AccountId,
    side: Side,
    instrument: Instrument,
    trade_amount: TradeAmount,
    price: Option<Price>,
) -> TestOrder {
    OrderOperation {
        instrument,
        account_id,
        side,
        trade_amount,
        price,
    }
}

// Verifies that a per-account TrackOnly override lets the overridden account
// through an under-funded reservation while another account without an override
// remains gated by the global Enforce mode. Clearing the per-account override
// makes the formerly-overridden account fall back to global Enforce.
#[test]
fn per_account_limit_mode_overrides_global_and_clears() {
    let acc1 = AccountId::from_u64(10000001);
    let acc2 = AccountId::from_u64(10000002);
    let engine = build_engine();
    let aapl_usd = instr("AAPL", "USD");
    let name = SpotFundsPolicy::<FullSync, FullSync>::NAME;

    seed_for(&engine, acc1, "USD", "500");
    seed_for(&engine, acc2, "USD", "500");

    let under_funded = |id: AccountId| {
        make_order_for(
            id,
            Side::Buy,
            aapl_usd.clone(),
            TradeAmount::Quantity(qty("5")),
            Some(px("200")),
        )
    };

    // Default Enforce: both accounts reject on insufficient funds.
    assert_insufficient_funds(
        engine.execute_pre_trade(under_funded(acc1)),
        "default: acc1",
    );
    assert_insufficient_funds(
        engine.execute_pre_trade(under_funded(acc2)),
        "default: acc2",
    );

    // Pin acc1 to TrackOnly; acc2 stays on global Enforce.
    engine
        .configure()
        .spot_funds(name, |s| {
            s.set_account_limit_mode(acc1, Some(SpotFundsLimitMode::TrackOnly));
            Ok::<(), SpotFundsConfigError>(())
        })
        .expect("per-account limit-mode update must publish");

    engine
        .execute_pre_trade(under_funded(acc1))
        .expect("acc1 TrackOnly must accept")
        .commit();
    assert_insufficient_funds(
        engine.execute_pre_trade(under_funded(acc2)),
        "acc2 no override",
    );

    // Clear the per-account override: acc1 falls back to global Enforce.
    engine
        .configure()
        .spot_funds(name, |s| {
            s.set_account_limit_mode(acc1, None);
            Ok::<(), SpotFundsConfigError>(())
        })
        .expect("per-account limit-mode clear must publish");

    assert_insufficient_funds(
        engine.execute_pre_trade(under_funded(acc1)),
        "acc1 after clear",
    );
}

// Verifies that a per-account-group TrackOnly override lets all accounts in
// the group through while accounts outside the group remain on global Enforce.
// Clearing the per-group override makes group members fall back to global
// Enforce.
#[test]
fn per_account_group_limit_mode_overrides_global_and_clears() {
    let acc1 = AccountId::from_u64(20000001); // will be in group 7
    let acc2 = AccountId::from_u64(20000002); // no group
    let grp = AccountGroupId::from_u32(7).expect("valid group id");
    let engine = build_engine();
    let aapl_usd = instr("AAPL", "USD");
    let name = SpotFundsPolicy::<FullSync, FullSync>::NAME;

    engine
        .accounts()
        .register_group(&[acc1], grp)
        .expect("registration must succeed");
    seed_for(&engine, acc1, "USD", "500");
    seed_for(&engine, acc2, "USD", "500");

    let under_funded = |id: AccountId| {
        make_order_for(
            id,
            Side::Buy,
            aapl_usd.clone(),
            TradeAmount::Quantity(qty("5")),
            Some(px("200")),
        )
    };

    // Default Enforce: both accounts reject.
    assert_insufficient_funds(
        engine.execute_pre_trade(under_funded(acc1)),
        "default: acc1",
    );
    assert_insufficient_funds(
        engine.execute_pre_trade(under_funded(acc2)),
        "default: acc2",
    );

    // Pin group 7 to TrackOnly; acc2 (outside the group) stays on global
    // Enforce.
    engine
        .configure()
        .spot_funds(name, |s| {
            s.set_account_group_limit_mode(grp, Some(SpotFundsLimitMode::TrackOnly));
            Ok::<(), SpotFundsConfigError>(())
        })
        .expect("per-group limit-mode update must publish");

    engine
        .execute_pre_trade(under_funded(acc1))
        .expect("acc1 in group 7 TrackOnly must accept")
        .commit();
    assert_insufficient_funds(
        engine.execute_pre_trade(under_funded(acc2)),
        "acc2 no group",
    );

    // Clear the group override: acc1 falls back to global Enforce.
    engine
        .configure()
        .spot_funds(name, |s| {
            s.set_account_group_limit_mode(grp, None);
            Ok::<(), SpotFundsConfigError>(())
        })
        .expect("per-group limit-mode clear must publish");

    assert_insufficient_funds(
        engine.execute_pre_trade(under_funded(acc1)),
        "acc1 after clear",
    );
}

// Verifies that a per-account Enforce override wins over a per-account-group
// TrackOnly override, keeping the account gated even when its group is relaxed.
#[test]
fn per_account_limit_mode_wins_over_group_limit_mode() {
    let acc = AccountId::from_u64(30000001);
    let grp = AccountGroupId::from_u32(9).expect("valid group id");
    let engine = build_engine();
    let aapl_usd = instr("AAPL", "USD");
    let name = SpotFundsPolicy::<FullSync, FullSync>::NAME;

    engine
        .accounts()
        .register_group(&[acc], grp)
        .expect("registration must succeed");
    seed_for(&engine, acc, "USD", "500");

    let under_funded = || {
        make_order_for(
            acc,
            Side::Buy,
            aapl_usd.clone(),
            TradeAmount::Quantity(qty("5")),
            Some(px("200")),
        )
    };

    // Set group to TrackOnly and account to explicit Enforce.
    engine
        .configure()
        .spot_funds(name, |s| {
            s.set_account_group_limit_mode(grp, Some(SpotFundsLimitMode::TrackOnly));
            s.set_account_limit_mode(acc, Some(SpotFundsLimitMode::Enforce));
            Ok::<(), SpotFundsConfigError>(())
        })
        .expect("limit-mode update must publish");

    // The per-account Enforce wins over the group TrackOnly.
    assert_insufficient_funds(
        engine.execute_pre_trade(under_funded()),
        "account wins over group",
    );
}

// Verifies that a partial fill followed by a cancel releases only the unfilled
// portion from held back to available, and that the filled underlying is
// credited.
#[test]
fn cancel_with_leftover_releases_unfilled_held() {
    // Init: USD = 10000.
    // Reserve Buy 10 @ 200 → held = 2000, available = 8000.
    // Partial fill 4 @ 200: consume 800 from held → held = 1200; AAPL available
    // = 4. Cancel with reserved amount before 6: release 6 * 200 = 1200,
    // leaving held = 0 and available = 8000 + 1200 = 9200.
    let engine = build_engine();
    seed(&engine, "USD", "10000");

    let aapl_usd = instr("AAPL", "USD");

    let mut reservation = engine
        .execute_pre_trade(make_order(
            Side::Buy,
            aapl_usd.clone(),
            TradeAmount::Quantity(qty("10")),
            Some(px("200")),
        ))
        .expect("pre-trade must accept");
    reservation.commit();

    // Partial fill 4 @ 200, not final.
    engine.apply_execution_report(&make_report(
        aapl_usd.clone(),
        Side::Buy,
        Some(Trade {
            price: px("200"),
            quantity: qty("4"),
        }),
        TradeAmount::Quantity(qty("10")),
        false,
        Some(px("200")),
    ));

    // Final cancel: reserved amount before = 6, no new trade.
    engine.apply_execution_report(&make_report(
        aapl_usd.clone(),
        Side::Buy,
        None,
        TradeAmount::Quantity(qty("6")),
        true,
        Some(px("200")),
    ));

    // USD available = 9200: Buy 46 @ 200 (notional 9200) must fit.
    assert!(
        engine
            .execute_pre_trade(make_order(
                Side::Buy,
                aapl_usd.clone(),
                TradeAmount::Quantity(qty("46")),
                Some(px("200")),
            ))
            .is_ok(),
        "USD available must be 9200 after release"
    );

    // Buy 47 @ 200 = 9400 > 9200 must be rejected.
    assert!(
        engine
            .execute_pre_trade(make_order(
                Side::Buy,
                aapl_usd.clone(),
                TradeAmount::Quantity(qty("47")),
                Some(px("200")),
            ))
            .is_err(),
        "Buy 47 @ 200 must exceed USD available = 9200"
    );

    // AAPL available = 4: Sell 4 must fit.
    assert!(
        engine
            .execute_pre_trade(make_order(
                Side::Sell,
                aapl_usd.clone(),
                TradeAmount::Quantity(qty("4")),
                Some(px("200")),
            ))
            .is_ok(),
        "AAPL available must be 4 from partial fill"
    );

    // Sell 5 AAPL > 4 must be rejected.
    assert!(
        engine
            .execute_pre_trade(make_order(
                Side::Sell,
                aapl_usd,
                TradeAmount::Quantity(qty("5")),
                Some(px("200")),
            ))
            .is_err(),
        "Sell 5 AAPL must exceed available = 4"
    );
}

// Verifies that a Delta adjustment adds to available funds.
// After Delta(+5000) on an account with USD = 10000 the total becomes 15000.
#[test]
fn limits_adjustment_delta_adds_to_available() {
    let engine = build_engine();
    seed(&engine, "USD", "10000");

    let adj = balance_adjustment("USD", AdjustmentAmount::Delta(ps("5000")));
    engine
        .apply_account_adjustment(account(), &[adj])
        .expect("delta adjustment must succeed");

    let aapl_usd = instr("AAPL", "USD");

    // USD available = 15000: Buy 75 @ 200 (notional 15000) must pass; 76 must
    // fail.
    assert!(
        engine
            .execute_pre_trade(make_order(
                Side::Buy,
                aapl_usd.clone(),
                TradeAmount::Quantity(qty("75")),
                Some(px("200")),
            ))
            .is_ok(),
        "Buy 75 @ 200 must fit USD available = 15000"
    );
    assert!(
        engine
            .execute_pre_trade(make_order(
                Side::Buy,
                aapl_usd,
                TradeAmount::Quantity(qty("76")),
                Some(px("200")),
            ))
            .is_err(),
        "Buy 76 @ 200 must exceed USD available = 15000"
    );
}

// Verifies that an Absolute adjustment creates a new asset entry from scratch.
// An account that had no EUR balance can receive funds via Absolute adjustment
// and subsequently use those funds in EUR-settled orders.
#[test]
fn limits_adjustment_absolute_creates_entry() {
    let engine = build_engine();

    // No EUR seeded initially; create entry via Absolute(1000).
    let adj = balance_adjustment("EUR", AdjustmentAmount::Absolute(ps("1000")));
    engine
        .apply_account_adjustment(account(), &[adj])
        .expect("absolute adjustment must succeed");

    let aapl_eur = instr("AAPL", "EUR");

    // EUR available = 1000: Buy 5 @ 200 EUR (notional 1000) must pass; 6 must
    // fail.
    assert!(
        engine
            .execute_pre_trade(make_order(
                Side::Buy,
                aapl_eur.clone(),
                TradeAmount::Quantity(qty("5")),
                Some(px("200")),
            ))
            .is_ok(),
        "Buy 5 @ 200 EUR must fit newly created EUR balance = 1000"
    );
    assert!(
        engine
            .execute_pre_trade(make_order(
                Side::Buy,
                aapl_eur,
                TradeAmount::Quantity(qty("6")),
                Some(px("200")),
            ))
            .is_err(),
        "Buy 6 @ 200 EUR must exceed EUR available = 1000"
    );
}

// Verifies that a manager-initiated held=-2000 adjustment reduces the
// spendable capacity below available. Even though available=2000, the net
// spendable is 0 and any buy must be rejected with InsufficientFunds.
#[test]
fn negative_held_blocks_buy_despite_positive_available() {
    let engine = build_engine();

    // Seed balance=2000 USD.
    seed(&engine, "USD", "2000");

    // Manager sets held=-2000 USD (indicates a shortfall / reconciliation
    // adjustment). Net spendable = available(2000) + held(-2000) = 0.
    let adj = held_adj("USD", AdjustmentAmount::Absolute(ps("-2000")));
    engine
        .apply_account_adjustment(account(), &[adj])
        .expect("held adjustment must be accepted");

    let aapl_usd = instr("AAPL", "USD");

    // Any buy, however small, must be rejected since spendable = 0.
    let result = engine.execute_pre_trade(make_order(
        Side::Buy,
        aapl_usd,
        TradeAmount::Quantity(qty("1")),
        Some(px("1")),
    ));
    let Err(rejects) = result else {
        panic!("buy must be rejected when held=-2000 cancels out available=2000")
    };
    assert_eq!(rejects[0].code, RejectCode::InsufficientFunds);
}

// ── pre-trade dry-run idempotency (rate-limit + spot-funds) ──────────────────

// Engine wiring both an immediate-side-effect start-stage policy (rate limit,
// broker max 1) and an immediate-side-effect main-stage policy (spot funds).
fn build_rate_limited_engine() -> TestEngine {
    spot_funds_builder(Some(1), SpotFundsLimitMode::Enforce, true)
        .build()
        .expect("engine must build")
}

fn seed_rate_limited(engine: &TestEngine, asset_code: &str, amount: &str) {
    let adj = balance_adjustment(asset_code, AdjustmentAmount::Absolute(ps(amount)));
    engine
        .apply_account_adjustment(account(), &[adj])
        .expect("seed must succeed");
}

#[test]
fn dry_run_does_not_spend_rate_limit_budget_or_reserve_spot_funds() {
    let engine = build_rate_limited_engine();
    seed_rate_limited(&engine, "USD", "10000");
    let aapl_usd = instr("AAPL", "USD");

    // Many dry-runs of a valid order: every one passes (rate-limit dry-run
    // never rejects) and none moves engine state.
    for _ in 0..5 {
        let report: PreTradeDryRunReport = engine.execute_pre_trade_dry_run(make_order(
            Side::Buy,
            aapl_usd.clone(),
            TradeAmount::Quantity(qty("10")),
            Some(px("200")),
        ));
        assert!(report.is_pass(), "dry-run of a valid order must pass");
        assert!(report.account_block().is_none());
        // The would-be settlement hold and base incoming are reported without
        // being applied.
        assert_eq!(report.account_adjustments().len(), 2);
    }

    // The broker limit is 1, so if the five dry-runs had each consumed a slot,
    // this first real order would be the sixth and would be rejected. It must
    // succeed, proving the dry-runs spent no rate-limit budget. It reserving
    // the full 10000 notional also proves no spot-funds hold leaked from the
    // dry-runs (available is still the seeded 10000).
    let mut reservation = engine
        .execute_pre_trade(make_order(
            Side::Buy,
            aapl_usd.clone(),
            TradeAmount::Quantity(qty("50")),
            Some(px("200")),
        ))
        .expect("first real order must pass: dry-runs consumed no budget or funds");
    reservation.commit();

    // The broker counter now holds exactly one real order; the next real order
    // is rejected on the rate limit, confirming the budget reflects only real
    // calls.
    let Err(rejects) = engine.execute_pre_trade(make_order(
        Side::Buy,
        aapl_usd,
        TradeAmount::Quantity(qty("1")),
        Some(px("200")),
    )) else {
        panic!("second real order must breach the broker limit of 1");
    };
    assert_eq!(rejects[0].code, RejectCode::RateLimitExceeded);
}

#[test]
fn drop_copy_spends_rate_limit_budget_and_ignores_its_reject() {
    let engine = build_rate_limited_engine();
    seed_rate_limited(&engine, "USD", "10000");
    let aapl_usd = instr("AAPL", "USD");

    commit_drop_copy(
        &engine,
        make_order(
            Side::Buy,
            aapl_usd.clone(),
            TradeAmount::Quantity(qty("1")),
            Some(px("100")),
        ),
        "limit drop-copy must be admitted",
    );

    commit_drop_copy(
        &engine,
        make_order(
            Side::Buy,
            aapl_usd.clone(),
            TradeAmount::Quantity(qty("1")),
            Some(px("100")),
        ),
        "limit drop-copy must be admitted",
    );

    let Err(rejects) = engine.execute_pre_trade(make_order(
        Side::Buy,
        aapl_usd,
        TradeAmount::Quantity(qty("1")),
        Some(px("100")),
    )) else {
        panic!("ordinary pre-trade must observe the drop-copy rate-limit charge")
    };
    assert_eq!(rejects[0].code, RejectCode::RateLimitExceeded);
}

#[test]
fn fatal_drop_copy_rolls_back_spot_funds_but_spends_rate_limit_budget() {
    let builder = Engine::builder::<TestOrder, TestReport, TestAdjustment>().full_sync();
    let rate_limit = RateLimitPolicy::new(
        RateLimitSettings::new(
            [RateLimitBrokerBarrier {
                mode: openpit::pretrade::RuleMode::Reject,
                limit: RateLimit {
                    max_orders: 2,
                    window: std::time::Duration::from_secs(60),
                },
            }],
            [],
            [],
            [],
        )
        .expect("rate-limit settings must build"),
        builder.storage_builder(),
    );
    let spot_funds = SpotFundsPolicy::<FullSync, FullSync>::new(
        SpotFundsSettings::new(0, SpotFundsPricingSource::Mark, std::iter::empty())
            .expect("spot-funds settings must build"),
        None::<SpotFundsMarketData<FullSync>>,
        builder.storage_builder(),
    );
    let engine = builder
        .pre_trade(rate_limit)
        .pre_trade(spot_funds)
        .pre_trade(ConditionalFatalMainStagePolicy {
            reject_next: Arc::new(AtomicBool::new(true)),
        })
        .build()
        .expect("engine must build");
    seed_rate_limited(&engine, "USD", "10000");
    let order = make_order(
        Side::Buy,
        instr("AAPL", "USD"),
        TradeAmount::Quantity(qty("50")),
        Some(px("200")),
    );

    let rejects = engine
        .apply_drop_copy(order.clone())
        .expect_err("late evaluation failure must reject drop-copy");
    assert_eq!(rejects[0].code, RejectCode::MissingRequiredField);

    let mut reservation = engine
        .execute_pre_trade(order.clone())
        .expect("spot-funds hold from failed drop-copy must be rolled back");
    reservation.rollback();

    let rejects = engine
        .start_pre_trade(order)
        .expect_err("failed drop-copy must remain counted by rate limit");
    assert_eq!(rejects[0].code, RejectCode::RateLimitExceeded);
}

#[test]
fn dry_run_insufficient_funds_reports_reject_and_leaves_state_for_real_call() {
    let engine = build_rate_limited_engine();
    seed_rate_limited(&engine, "USD", "1000");
    let aapl_usd = instr("AAPL", "USD");

    // Buy 10 @ 200 = 2000 notional > 1000 available: the dry-run rejects with
    // InsufficientFunds and records nothing.
    let report = engine.execute_pre_trade_dry_run(make_order(
        Side::Buy,
        aapl_usd.clone(),
        TradeAmount::Quantity(qty("10")),
        Some(px("200")),
    ));
    assert!(!report.is_pass());
    let rejects = report.rejects().expect("dry-run must report rejects");
    assert_eq!(rejects[0].code, RejectCode::InsufficientFunds);

    // A real order that fits the untouched 1000 available still succeeds, and
    // is the first to consume the broker slot.
    let mut reservation = engine
        .execute_pre_trade(make_order(
            Side::Buy,
            aapl_usd,
            TradeAmount::Quantity(qty("5")),
            Some(px("200")),
        ))
        .expect("real order within available must pass after a rejecting dry-run");
    reservation.commit();
}

#[test]
fn spot_funds_dry_run_same_asset_negative_sell_rejects_like_real_and_leaves_state() {
    let usd_usd = instr("USD", "USD");

    let dry_run_engine = build_engine();
    seed(&dry_run_engine, "USD", "10");

    let report = dry_run_engine.execute_pre_trade_dry_run(make_order(
        Side::Sell,
        usd_usd.clone(),
        TradeAmount::Quantity(qty("8")),
        Some(px("-1")),
    ));
    assert!(!report.is_pass());
    let rejects = report.rejects().expect("dry-run must report rejects");
    assert_eq!(rejects[0].code, RejectCode::InsufficientFunds);
    assert!(report.account_adjustments().is_empty());

    let mut reservation = dry_run_engine
        .execute_pre_trade(make_order(
            Side::Sell,
            usd_usd.clone(),
            TradeAmount::Quantity(qty("5")),
            Some(px("-1")),
        ))
        .expect("dry-run must leave the original USD balance available");
    reservation.commit();

    let real_engine = build_engine();
    seed(&real_engine, "USD", "10");

    let Err(rejects) = real_engine.execute_pre_trade(make_order(
        Side::Sell,
        usd_usd.clone(),
        TradeAmount::Quantity(qty("8")),
        Some(px("-1")),
    )) else {
        panic!("real pre-trade must reject after the first same-asset hold")
    };
    assert_eq!(rejects[0].code, RejectCode::InsufficientFunds);

    let mut reservation = real_engine
        .execute_pre_trade(make_order(
            Side::Sell,
            usd_usd,
            TradeAmount::Quantity(qty("5")),
            Some(px("-1")),
        ))
        .expect("real rejection rollback must restore the USD balance");
    reservation.commit();
}

// ── drop-copy reject semantics ───────────────────────────────────────────────

struct StartStageRejectPolicy;

impl<Sync> PreTradePolicy<TestOrder, TestReport, TestAdjustment, Sync> for StartStageRejectPolicy
where
    Sync: SyncMode,
{
    fn name(&self) -> &str {
        "StartStageRejectPolicy"
    }

    fn check_pre_trade_start(
        &self,
        _ctx: &PreTradeContext<<Sync as SyncMode>::StorageLockingPolicyFactory>,
        _order: &TestOrder,
    ) -> Result<(), Rejects> {
        Err(Rejects::from(Reject::new(
            "StartStageRejectPolicy",
            RejectScope::Order,
            RejectCode::RiskLimitExceeded,
            "start-stage test reject",
            "start-stage test policy always rejects",
        )))
    }
}

struct MainStageRejectPolicy;

struct ConditionalFatalMainStagePolicy {
    reject_next: Arc<AtomicBool>,
}

impl<Sync> PreTradePolicy<TestOrder, TestReport, TestAdjustment, Sync> for MainStageRejectPolicy
where
    Sync: SyncMode,
{
    fn name(&self) -> &str {
        "MainStageRejectPolicy"
    }

    fn perform_pre_trade_check(
        &self,
        _ctx: &PreTradeContext<<Sync as SyncMode>::StorageLockingPolicyFactory>,
        _order: &TestOrder,
        _mutations: &mut Mutations,
    ) -> Result<Option<PolicyPreTradeResult>, Rejects> {
        Err(Rejects::from(Reject::new(
            "MainStageRejectPolicy",
            RejectScope::Order,
            RejectCode::RiskLimitExceeded,
            "main-stage test reject",
            "main-stage test policy always rejects",
        )))
    }
}

impl<Sync> PreTradePolicy<TestOrder, TestReport, TestAdjustment, Sync>
    for ConditionalFatalMainStagePolicy
where
    Sync: SyncMode,
{
    fn name(&self) -> &str {
        "ConditionalFatalMainStagePolicy"
    }

    fn perform_pre_trade_check(
        &self,
        _ctx: &PreTradeContext<<Sync as SyncMode>::StorageLockingPolicyFactory>,
        _order: &TestOrder,
        _mutations: &mut Mutations,
    ) -> Result<Option<PolicyPreTradeResult>, Rejects> {
        if self.reject_next.swap(false, Ordering::Relaxed) {
            return Err(Rejects::from(Reject::new(
                "ConditionalFatalMainStagePolicy",
                RejectScope::Order,
                RejectCode::MissingRequiredField,
                "fatal test reject",
                "fatal test policy rejects the first request",
            )));
        }
        Ok(None)
    }
}

fn build_start_stage_reject_engine() -> TestEngine {
    Engine::builder::<TestOrder, TestReport, TestAdjustment>()
        .full_sync()
        .pre_trade(StartStageRejectPolicy)
        .build()
        .expect("start-stage reject engine must build")
}

fn build_main_stage_reject_engine() -> TestEngine {
    Engine::builder::<TestOrder, TestReport, TestAdjustment>()
        .full_sync()
        .pre_trade(MainStageRejectPolicy)
        .build()
        .expect("main-stage reject engine must build")
}

// Only account-scoped rejects surface through a drop-copy result: a plain
// policy reject requests no account block, in either pipeline stage.
#[test]
fn drop_copy_plain_policy_reject_latches_no_account_block() {
    let aapl_usd = instr("AAPL", "USD");

    let start_engine = build_start_stage_reject_engine();
    let rejects = start_engine
        .execute_pre_trade(make_order(
            Side::Buy,
            aapl_usd.clone(),
            TradeAmount::Quantity(qty("1")),
            Some(px("100")),
        ))
        .err()
        .expect("the start-stage policy must reject an ordinary order");
    assert_eq!(rejects[0].code, RejectCode::RiskLimitExceeded);

    let start_reject = commit_drop_copy(
        &start_engine,
        make_order(
            Side::Buy,
            aapl_usd.clone(),
            TradeAmount::Quantity(qty("1")),
            Some(px("100")),
        ),
        "limit drop-copy must be admitted",
    );
    assert!(
        start_reject.account_block().is_none(),
        "an order-scoped start-stage reject must latch no account block"
    );

    let main_engine = build_main_stage_reject_engine();
    let rejects = main_engine
        .execute_pre_trade(make_order(
            Side::Buy,
            aapl_usd.clone(),
            TradeAmount::Quantity(qty("1")),
            Some(px("100")),
        ))
        .err()
        .expect("the main-stage policy must reject an ordinary order");
    assert_eq!(rejects[0].code, RejectCode::RiskLimitExceeded);

    let main_reject = commit_drop_copy(
        &main_engine,
        make_order(
            Side::Buy,
            aapl_usd,
            TradeAmount::Quantity(qty("1")),
            Some(px("100")),
        ),
        "limit drop-copy must be admitted",
    );
    assert!(
        main_reject.account_block().is_none(),
        "an order-scoped main-stage reject must latch no account block"
    );
}

// A drop-copy that breaches nothing carries no account block.
#[test]
fn drop_copy_clean_order_latches_no_account_block() {
    let engine = build_engine();
    seed(&engine, "USD", "10000");

    let result = commit_drop_copy(
        &engine,
        make_order(
            Side::Buy,
            instr("AAPL", "USD"),
            TradeAmount::Quantity(qty("10")),
            Some(px("200")),
        ),
        "limit drop-copy must be admitted",
    );
    assert!(result.account_block().is_none());
    assert_eq!(result.account_adjustments().len(), 2);
}

// ── realized PnL / average entry price outcomes (public API) ─────────────────

// Happy path: separate average-entry-price and position-PnL operations surface
// their values in the same batch outcome.
#[test]
fn adjustment_outcome_surfaces_average_and_realized_pnl() {
    let engine = build_engine();
    // Seed a non-flat slot with an average and then set realized PnL to 30.
    engine
        .apply_account_adjustment(
            account(),
            &[
                adj_with_avg(
                    "AAPL",
                    Some(AdjustmentAmount::Absolute(ps("10"))),
                    Some(px("100")),
                ),
                position_pnl_adjustment("AAPL", pnl("30")),
            ],
        )
        .expect("seed must succeed");

    // Force realized PnL to 50 (delta +20) and the average to 150.
    let result = engine
        .apply_account_adjustment(
            account(),
            &[
                adj_with_avg("AAPL", None, Some(px("150"))),
                position_pnl_adjustment("AAPL", pnl("50")),
            ],
        )
        .expect("force-set must succeed");

    let entry = &result
        .outcomes
        .iter()
        .find(|outcome| outcome.entry.realized_pnl.is_some())
        .expect("position PnL outcome entry expected")
        .entry;
    assert_eq!(entry.asset, asset("AAPL"));
    assert_eq!(entry.average_entry_price, Some(px("150")));
    let pnl_outcome = entry
        .realized_pnl
        .expect("realized PnL must be surfaced on a force-set")
        .expect("force-set realized PnL must be computed");
    assert_eq!(pnl_outcome.delta, pnl("20"));
    assert_eq!(pnl_outcome.absolute, pnl("50"));
}

// Boundary: force-setting realized PnL to exactly zero on a previously
// untracked slot still surfaces a tracked outcome (absolute 0), distinct from
// the "untracked, no outcome" case.
#[test]
fn adjustment_outcome_realized_pnl_zero_boundary_is_tracked() {
    let engine = build_engine();
    let result = engine
        .apply_account_adjustment(
            account(),
            &[
                balance_adjustment("AAPL", AdjustmentAmount::Absolute(ps("10"))),
                position_pnl_adjustment("AAPL", pnl("0")),
            ],
        )
        .expect("force-set must succeed");

    let entry = &result
        .outcomes
        .iter()
        .find(|outcome| outcome.entry.realized_pnl.is_some())
        .expect("position PnL outcome entry expected")
        .entry;
    let pnl_outcome = entry
        .realized_pnl
        .expect("a zero force-set still surfaces a tracked realized PnL")
        .expect("force-set realized PnL must be computed");
    assert_eq!(pnl_outcome.delta, pnl("0"));
    assert_eq!(pnl_outcome.absolute, pnl("0"));
}

// Regression for the realized-PnL rollback bug, via the public batch API: a
// batch whose later element rejects is rolled back as a whole. A realized-PnL
// value force-set earlier in the batch must not survive that rejection.
//
// The public surface cannot tell an unset ledger from `Value(0)` here by
// design: emission follows realization, so both states publish the same
// outcome for a realizing fill and nothing for a non-realizing one. The unit
// guard on the restored state is
// `spot_funds::tests::realized_pnl_starts_after_rollback_restores_unset_state`.
#[test]
fn rejected_batch_does_not_leak_force_set_pnl_into_first_realization() {
    let engine = build_engine();
    engine.accounts().set_currency(account(), asset("USD"));
    // Seed a long with an average but no realized-PnL tracking, plus an
    // unrelated asset whose bound the second batch element will breach.
    engine
        .apply_account_adjustment(
            account(),
            &[
                adj_with_avg(
                    "AAPL",
                    Some(AdjustmentAmount::Absolute(ps("10"))),
                    Some(px("100")),
                ),
                balance_adjustment("USD", AdjustmentAmount::Absolute(ps("1000"))),
            ],
        )
        .expect("seed must succeed");

    // Batch: [force-set AAPL realized to 25, then a USD adjustment that
    // breaches an upper bound]. The whole batch must reject and roll back.
    let err = engine
        .apply_account_adjustment(
            account(),
            &[
                position_pnl_adjustment("AAPL", pnl("25")),
                bounded_balance_adjustment("USD", AdjustmentAmount::Delta(ps("5000")), ps("2000")),
            ],
        )
        .expect_err("second element must breach its upper bound");
    assert_eq!(err.failed_adjustment_index, 1);

    // The first closing fill reports 120. An absolute 145 would prove the
    // rejected force-set of 25 survived rollback.
    let aapl_usd = instr("AAPL", "USD");
    let mut reservation = engine
        .execute_pre_trade(make_order(
            Side::Sell,
            aapl_usd.clone(),
            TradeAmount::Quantity(qty("4")),
            Some(px("130")),
        ))
        .expect("sell pre-trade must accept");
    reservation.commit();
    let post = engine.apply_execution_report(&make_report(
        aapl_usd,
        Side::Sell,
        Some(Trade {
            price: px("130"),
            quantity: qty("4"),
        }),
        TradeAmount::Quantity(qty("4")),
        true,
        Some(px("130")),
    ));
    let aapl_entry = post
        .account_adjustments
        .iter()
        .find(|o| o.entry.asset == asset("AAPL"))
        .expect("AAPL post-trade entry must exist");
    assert_eq!(
        aapl_entry.entry.realized_pnl,
        Some(Ok(openpit::PnlOutcomeAmount {
            delta: pnl("120"),
            absolute: pnl("120"),
        })),
        "the rejected force-set must not contribute to the first realization",
    );
}

// ── PnL kill-switch (public engine surface) ──────────────────────────────────

fn money_fee(amount: &str, currency: &str) -> MonetaryAmount {
    MonetaryAmount {
        amount: Fee::from_str(amount).expect("valid fee"),
        currency: asset(currency),
    }
}

/// Builds a final buy fill carrying `fee`, locked at `price` so the settlement
/// leg reconciles cleanly.
fn fill_with_fee(
    account_id: AccountId,
    instrument: Instrument,
    price: &str,
    quantity: &str,
    fee: MonetaryAmount,
) -> TestReport {
    let price = px(price);
    TestReport {
        instrument,
        account_id,
        side: Side::Buy,
        last_trade: Some(Trade {
            price,
            quantity: qty(quantity),
        }),
        fee: Some(fee),
        reserved_amount_before: TradeAmount::Quantity(qty(quantity)),
        is_final: true,
        lock: PreTradeLock::from_entries([(DEFAULT_POLICY_GROUP_ID, price)]),
    }
}

/// Builds an engine whose spot-funds policy carries a P&L kill-switch cascade:
/// a loose global USD barrier and a tighter account-group USD barrier. The
/// account-group tier is most specific for members of `grp` and wins over the
/// global tier.
fn build_pnl_killswitch_engine(grp: AccountGroupId) -> TestEngine {
    pnl_killswitch_builder(grp)
        .build()
        .expect("engine must build")
}

fn pnl_killswitch_builder<Order: HasConfirmed + HasAlreadyHeld + 'static>(
    grp: AccountGroupId,
) -> ReadyEngineBuilder<Order, TestReport, TestAdjustment, FullSync>
where
    SpotFundsPolicy<FullSync, FullSync>:
        PreTradePolicy<Order, TestReport, TestAdjustment, FullSync>,
{
    let builder = Engine::builder::<Order, TestReport, TestAdjustment>()
        .with_order_review()
        .full_sync();
    let policy = SpotFundsPolicy::<FullSync, FullSync>::pnl_bounds_kill_switch(
        [SpotFundsPnlBoundsBarrier {
            currency: asset("USD"),
            lower_bound: Some(pnl_value("-1000")),
            upper_bound: None,
            mode: openpit::pretrade::RuleMode::Reject,
        }],
        [SpotFundsPnlBoundsAccountGroupBarrier {
            account_group_id: grp,
            barrier: SpotFundsPnlBoundsBarrier {
                currency: asset("USD"),
                lower_bound: Some(pnl_value("-10")),
                upper_bound: None,
                mode: openpit::pretrade::RuleMode::Reject,
            },
        }],
        std::iter::empty::<SpotFundsPnlBoundsAccountBarrier>(),
        None::<SpotFundsMarketData<FullSync>>,
        builder.storage_builder(),
    )
    .expect("P&L kill-switch preset must build");
    builder.pre_trade(policy)
}

fn pnl_value(s: &str) -> Pnl {
    Pnl::from_str(s).expect("valid pnl")
}

// End-to-end through the public engine surface: an account in the group
// breaches the tighter account-group P&L barrier (-10) after cumulative USD
// fees, while a looser global barrier (-1000) alone would not have triggered.
// The account is blocked with PnlKillSwitchTriggered and its next order
// rejects.
#[test]
fn pnl_killswitch_account_group_barrier_blocks_on_cumulative_fee_loss() {
    let acc = AccountId::from_u64(40000001);
    let grp = AccountGroupId::from_u32(11).expect("valid group id");
    let aapl_usd = instr("AAPL", "USD");
    let engine = build_pnl_killswitch_engine(grp);

    engine
        .accounts()
        .register_group(&[acc], grp)
        .expect("registration must succeed");
    engine.accounts().set_currency(acc, asset("USD"));

    // First fill: 6 USD fee -> realized P&L -6, inside the -10 group barrier.
    let first = fill_with_fee(acc, aapl_usd.clone(), "100", "1", money_fee("6", "USD"));
    let first_post = engine.apply_execution_report(&first);
    assert!(
        first_post.account_blocks.is_empty(),
        "P&L -6 is inside the -10 group barrier"
    );

    // Second fill: another 6 USD fee -> cumulative -12, breaching the -10 group
    // barrier (still inside the -1000 global barrier).
    let second = fill_with_fee(acc, aapl_usd.clone(), "100", "1", money_fee("6", "USD"));
    let second_post = engine.apply_execution_report(&second);
    assert_eq!(second_post.account_blocks.len(), 1);
    assert_eq!(
        second_post.account_blocks[0].code,
        RejectCode::PnlKillSwitchTriggered
    );

    // The engine has latched the account block: the next order rejects.
    let rejects = engine
        .execute_pre_trade(make_order_for(
            acc,
            Side::Buy,
            aapl_usd,
            TradeAmount::Quantity(qty("1")),
            Some(px("100")),
        ))
        .err()
        .expect("blocked account must reject");
    assert_eq!(rejects[0].code, RejectCode::PnlKillSwitchTriggered);
}

// End-to-end through the public engine surface: the account has no effective
// currency at any level, so no barrier is filtered out and the first in-scope
// one - the account group's - resolves. The account P&L halts with
// `MissingAccountCurrency`, and that halt blocks the account under the resolved
// barrier.
#[test]
fn pnl_killswitch_without_effective_currency_uses_the_first_in_scope_barrier() {
    let acc = AccountId::from_u64(40000006);
    let grp = AccountGroupId::from_u32(16).expect("valid group id");
    let aapl_usd = instr("AAPL", "USD");
    let engine = build_pnl_killswitch_engine(grp);
    engine
        .accounts()
        .register_group(&[acc], grp)
        .expect("registration must succeed");

    assert!(engine
        .execute_pre_trade(make_order_for(
            acc,
            Side::Buy,
            aapl_usd.clone(),
            TradeAmount::Quantity(qty("1")),
            Some(px("100")),
        ))
        .is_ok());

    let post = engine.apply_execution_report(&fill_with_fee(
        acc,
        aapl_usd.clone(),
        "100",
        "1",
        money_fee("1", "USD"),
    ));
    assert_eq!(post.account_blocks.len(), 1);
    assert_eq!(
        post.account_blocks[0].code,
        RejectCode::PnlKillSwitchTriggered
    );

    let rejects = engine
        .execute_pre_trade(make_order_for(
            acc,
            Side::Buy,
            aapl_usd,
            TradeAmount::Quantity(qty("1")),
            Some(px("100")),
        ))
        .err()
        .expect("blocked account must reject");
    assert_eq!(rejects[0].code, RejectCode::PnlKillSwitchTriggered);
}

// End-to-end through the public engine surface: an account-scope barrier always
// controls its own account, so a currency its bounds cannot be compared against
// is a configuration fault. The mismatch blocks the account instead of being
// skipped like a group or global tier.
#[test]
fn pnl_killswitch_account_barrier_currency_mismatch_blocks_through_the_public_engine() {
    let acc = AccountId::from_u64(40000007);
    let aapl_usd = instr("AAPL", "USD");
    let builder = Engine::builder::<TestOrder, TestReport, TestAdjustment>().full_sync();
    let policy = SpotFundsPolicy::<FullSync, FullSync>::pnl_bounds_kill_switch(
        [SpotFundsPnlBoundsBarrier {
            currency: asset("USD"),
            lower_bound: Some(pnl_value("-1000")),
            upper_bound: None,
            mode: openpit::pretrade::RuleMode::Reject,
        }],
        std::iter::empty::<SpotFundsPnlBoundsAccountGroupBarrier>(),
        [SpotFundsPnlBoundsAccountBarrier {
            account_id: acc,
            barrier: SpotFundsPnlBoundsBarrier {
                currency: asset("EUR"),
                lower_bound: Some(pnl_value("-1000")),
                upper_bound: None,
                mode: openpit::pretrade::RuleMode::Reject,
            },
        }],
        None::<SpotFundsMarketData<FullSync>>,
        builder.storage_builder(),
    )
    .expect("P&L kill-switch preset must build");
    let engine = builder
        .pre_trade(policy)
        .build()
        .expect("engine must build");
    engine.accounts().set_currency(acc, asset("USD"));

    // Well inside the -1000 bound: only the currency mismatch can block here.
    let post = engine.apply_execution_report(&fill_with_fee(
        acc,
        aapl_usd.clone(),
        "100",
        "1",
        money_fee("1", "USD"),
    ));
    assert_eq!(post.account_blocks.len(), 1);
    assert_eq!(
        post.account_blocks[0].code,
        RejectCode::PnlKillSwitchTriggered
    );
    assert_eq!(
        post.account_blocks[0].reason,
        "pnl barrier currency mismatch"
    );
    assert_eq!(
        post.account_blocks[0].details,
        "account currency USD, barrier currency EUR"
    );

    // The engine has latched the account block: the next order rejects.
    let rejects = engine
        .execute_pre_trade(make_order_for(
            acc,
            Side::Buy,
            aapl_usd,
            TradeAmount::Quantity(qty("1")),
            Some(px("100")),
        ))
        .err()
        .expect("blocked account must reject");
    assert_eq!(rejects[0].code, RejectCode::PnlKillSwitchTriggered);
}

#[test]
fn pnl_killswitch_skips_nonmatching_currency_through_the_public_engine() {
    let acc = AccountId::from_u64(40000005);
    let grp = AccountGroupId::from_u32(15).expect("valid group id");
    let aapl_usd = instr("AAPL", "USD");
    let engine = build_pnl_killswitch_engine(grp);
    engine
        .accounts()
        .register_group(&[acc], grp)
        .expect("registration must succeed");
    engine.accounts().set_currency(acc, asset("EUR"));

    assert!(engine
        .execute_pre_trade(make_order_for(
            acc,
            Side::Buy,
            aapl_usd.clone(),
            TradeAmount::Quantity(qty("1")),
            Some(px("100")),
        ))
        .is_ok());

    let post = engine.apply_execution_report(&fill_with_fee(
        acc,
        aapl_usd.clone(),
        "100",
        "1",
        money_fee("12", "EUR"),
    ));
    assert!(post.account_blocks.is_empty());

    assert!(engine
        .execute_pre_trade(make_order_for(
            acc,
            Side::Buy,
            aapl_usd,
            TradeAmount::Quantity(qty("1")),
            Some(px("100")),
        ))
        .is_ok());
}

#[test]
fn drop_copy_reinstates_spot_funds_pnl_block_and_accepts_current_order() {
    let acc = AccountId::from_u64(40000004);
    let grp = AccountGroupId::from_u32(14).expect("valid group id");
    let instrument = instr("AAPL", "USD");
    let engine = build_pnl_killswitch_engine(grp);
    engine
        .accounts()
        .register_group(&[acc], grp)
        .expect("registration must succeed");

    let result = engine
        .apply_account_adjustment(acc, &[account_pnl_adjustment(pnl("-50"))])
        .expect("force-set must commit");
    assert_eq!(result.account_blocks.len(), 1);
    engine.accounts().unblock(acc);

    let result = commit_drop_copy(
        &engine,
        make_order_for(
            acc,
            Side::Buy,
            instrument.clone(),
            TradeAmount::Quantity(qty("1")),
            Some(px("100")),
        ),
        "limit drop-copy must be admitted",
    );
    let block = result
        .account_block()
        .expect("drop-copy must expose the restored account block");
    assert_eq!(block.code, RejectCode::AccountBlocked);
    assert_eq!(block.reason, "pnl kill switch triggered");
    let rejects = match engine.execute_pre_trade(make_order_for(
        acc,
        Side::Buy,
        instrument,
        TradeAmount::Quantity(qty("1")),
        Some(px("100")),
    )) {
        Ok(_) => panic!("drop-copy policy block must affect later orders"),
        Err(rejects) => rejects,
    };
    assert_eq!(rejects[0].code, RejectCode::AccountBlocked);
    assert_eq!(rejects[0].reason, "pnl kill switch triggered");
    assert!(rejects[0].details.contains("lower bound breached"));
}

// A drop-copy ignores the pre-existing block on the account: the request is
// still executed, and the reservation reports the block this pipeline derived
// even though the registry already holds an earlier one.
#[test]
fn drop_copy_on_already_blocked_account_ignores_the_existing_block() {
    let acc = AccountId::from_u64(40000005);
    let grp = AccountGroupId::from_u32(15).expect("valid group id");
    let instrument = instr("AAPL", "USD");
    let engine = build_pnl_killswitch_engine(grp);
    engine
        .accounts()
        .register_group(&[acc], grp)
        .expect("registration must succeed");

    let result = engine
        .apply_account_adjustment(acc, &[account_pnl_adjustment(pnl("-50"))])
        .expect("force-set must commit");
    assert_eq!(result.account_blocks.len(), 1);

    // The account stays blocked; a regular pre-trade would reject outright.
    let rejects = engine
        .execute_pre_trade(make_order_for(
            acc,
            Side::Buy,
            instrument.clone(),
            TradeAmount::Quantity(qty("1")),
            Some(px("100")),
        ))
        .err()
        .expect("blocked account must reject a regular pre-trade");
    assert_eq!(rejects[0].code, RejectCode::PnlKillSwitchTriggered);

    let result = commit_drop_copy(
        &engine,
        make_order_for(
            acc,
            Side::Buy,
            instrument,
            TradeAmount::Quantity(qty("1")),
            Some(px("100")),
        ),
        "limit drop-copy must be admitted",
    );
    let block = result
        .account_block()
        .expect("the still-breaching account re-derives its block");
    assert_eq!(block.code, RejectCode::AccountBlocked);
    assert_eq!(block.reason, "pnl kill switch triggered");
    assert_eq!(
        result.account_adjustments().len(),
        2,
        "the pipeline still ran: settlement hold plus base incoming"
    );
}

#[test]
fn drop_copy_spot_funds_pnl_block_is_applied_before_return() {
    let acc = AccountId::from_u64(40000006);
    let grp = AccountGroupId::from_u32(16).expect("valid group id");
    let instrument = instr("AAPL", "USD");
    let engine = build_pnl_killswitch_engine(grp);
    engine
        .accounts()
        .register_group(&[acc], grp)
        .expect("registration must succeed");

    let result = engine
        .apply_account_adjustment(acc, &[account_pnl_adjustment(pnl("-50"))])
        .expect("force-set must commit");
    assert_eq!(result.account_blocks.len(), 1);
    engine.accounts().unblock(acc);

    let result = commit_drop_copy(
        &engine,
        make_order_for(
            acc,
            Side::Buy,
            instrument.clone(),
            TradeAmount::Quantity(qty("1")),
            Some(px("100")),
        ),
        "limit drop-copy must be admitted",
    );
    let block = result
        .account_block()
        .expect("drop-copy must expose the restored account block");
    assert_eq!(block.code, RejectCode::AccountBlocked);
    let rejects = engine
        .start_pre_trade(make_order_for(
            acc,
            Side::Buy,
            instrument,
            TradeAmount::Quantity(qty("1")),
            Some(px("100")),
        ))
        .expect_err("the applied drop-copy must leave the account blocked");
    assert_eq!(rejects[0].code, RejectCode::AccountBlocked);
    assert_eq!(rejects[0].reason, "pnl kill switch triggered");
}

// Public surface of the operator's overwrite: an account holds one cause, so
// replacing the reason of an engine-raised block makes that block the
// operator's, and the engine reports their reason from then on.
#[test]
fn replacing_an_engine_block_reason_makes_it_the_reported_one() {
    let acc = AccountId::from_u64(40000002);
    let grp = AccountGroupId::from_u32(12).expect("valid group id");
    let engine = build_pnl_killswitch_engine(grp);
    engine
        .accounts()
        .register_group(&[acc], grp)
        .expect("registration must succeed");

    // Force-set account P&L to -50, breaching the -10 group barrier.
    let result = engine
        .apply_account_adjustment(acc, &[account_pnl_adjustment(pnl("-50"))])
        .expect("force-set must commit");
    assert_eq!(result.account_blocks.len(), 1);
    assert_eq!(
        result.account_blocks[0].code,
        RejectCode::PnlKillSwitchTriggered
    );

    engine
        .accounts()
        .replace_block_reason(acc, "under manual review".to_owned())
        .expect("a blocked account must accept a replaced reason");

    let rejects = engine
        .execute_pre_trade(make_order_for(
            acc,
            Side::Buy,
            instr("AAPL", "USD"),
            TradeAmount::Quantity(qty("1")),
            Some(px("100")),
        ))
        .err()
        .expect("blocked account must reject");
    assert_eq!(
        rejects[0].reason, "under manual review",
        "the operator's replaced reason must be the one the engine reports"
    );
}

// An account holds one cause and the first wins, so the block a still-breaching
// account re-emits on every execution report is a no-op and cannot displace the
// operator's reason.
#[test]
fn repeated_engine_blocks_do_not_displace_the_operators_reason() {
    let acc = AccountId::from_u64(40000003);
    let grp = AccountGroupId::from_u32(13).expect("valid group id");
    let aapl_usd = instr("AAPL", "USD");
    let engine = build_pnl_killswitch_engine(grp);
    engine
        .accounts()
        .register_group(&[acc], grp)
        .expect("registration must succeed");
    engine.accounts().set_currency(acc, asset("USD"));

    // Force-set account P&L to -50, breaching the -10 group barrier.
    let result = engine
        .apply_account_adjustment(acc, &[account_pnl_adjustment(pnl("-50"))])
        .expect("force-set must commit");
    assert_eq!(result.account_blocks.len(), 1);

    engine
        .accounts()
        .replace_block_reason(acc, "under manual review".to_owned())
        .expect("a blocked account must accept a replaced reason");

    // Every further report on a still-breaching account re-emits a block.
    for _ in 0..4 {
        let fill = fill_with_fee(acc, aapl_usd.clone(), "100", "1", money_fee("6", "USD"));
        let post = engine.apply_execution_report(&fill);
        assert_eq!(
            post.account_blocks.len(),
            1,
            "a breaching account keeps re-emitting its block"
        );
    }

    let rejects = engine
        .execute_pre_trade(make_order_for(
            acc,
            Side::Buy,
            aapl_usd,
            TradeAmount::Quantity(qty("1")),
            Some(px("100")),
        ))
        .err()
        .expect("blocked account must reject");
    assert_eq!(
        rejects[0].reason, "under manual review",
        "repeated blocks must not displace the first cause"
    );
}

// ── review with hold ─────────────────────────────────────────────────────────

type ReviewOrder = WithOrderOperation<WithOrderReview<()>>;

const INITIAL_REVIEW: OrderReview = OrderReview {
    confirmed: false,
    already_held: false,
};
const HELD_RERUN: OrderReview = OrderReview {
    confirmed: true,
    already_held: true,
};
const REVIEW_QUANTITY: &str = "10";

struct ReviewWithHoldPolicy;

impl PreTradePolicy<ReviewOrder, TestReport, TestAdjustment, FullSync> for ReviewWithHoldPolicy {
    fn name(&self) -> &str {
        "ReviewWithHoldPolicy"
    }

    fn check_pre_trade_start(
        &self,
        _ctx: &PreTradeContext<<FullSync as SyncMode>::StorageLockingPolicyFactory>,
        order: &ReviewOrder,
    ) -> Result<(), Rejects> {
        if order
            .confirmed()
            .expect("review confirmation must be present")
        {
            return Ok(());
        }
        Err(Reject::new(
            self.name(),
            RejectScope::Order,
            RejectCode::RiskLimitExceeded,
            "operator review required",
            "test policy reviews every unconfirmed order",
        )
        .with_mode(RuleMode::ReviewWithHold)
        .into())
    }
}

fn build_review_engine(
    builder: ReadyEngineBuilder<ReviewOrder, TestReport, TestAdjustment, FullSync>,
    sibling_review: bool,
) -> TestEngine<ReviewOrder> {
    let builder = if sibling_review {
        builder.pre_trade(ReviewWithHoldPolicy)
    } else {
        builder
    };
    let engine = builder.build().expect("review engine must build");
    seed(&engine, "USD", "10000");
    seed(&engine, "AAPL", "3");
    engine
}

fn make_review_order(review: OrderReview) -> ReviewOrder {
    WithOrderOperation {
        operation: make_order(
            Side::Buy,
            instr("AAPL", "USD"),
            TradeAmount::Quantity(qty(REVIEW_QUANTITY)),
            Some(px("200")),
        ),
        inner: WithOrderReview { review, inner: () },
    }
}

fn commit_review_run(engine: &TestEngine<ReviewOrder>, review: OrderReview) -> PreTradeReservation {
    let mut reservation = engine
        .execute_pre_trade(make_review_order(review))
        .expect("review order must reserve successfully");
    reservation.commit();
    reservation
}

fn review_cancel_report(lock: &PreTradeLock) -> TestReport {
    TestReport {
        lock: lock.clone(),
        ..make_report(
            instr("AAPL", "USD"),
            Side::Buy,
            None,
            TradeAmount::Quantity(qty(REVIEW_QUANTITY)),
            true,
            None,
        )
    }
}

fn assert_review_balances(engine: &TestEngine<ReviewOrder>, usd: [&str; 3], aapl: [&str; 3]) {
    // Zero deltas expose the stored balances in the public adjustment outcome.
    let zero = AdjustmentAmount::Delta(PositionSize::ZERO);
    let adjustments = ["USD", "AAPL"].map(|asset_code| TestAdjustment {
        held: Some(zero),
        incoming: Some(zero),
        ..balance_adjustment(asset_code, zero)
    });
    let balances = engine
        .apply_account_adjustment(account(), &adjustments)
        .expect("zero-delta balance read must succeed");
    assert_eq!(balances.outcomes.len(), 2);

    for (asset_code, [available, held, incoming]) in [("USD", usd), ("AAPL", aapl)] {
        let entry = &balances
            .outcomes
            .iter()
            .find(|outcome| outcome.entry.asset == asset(asset_code))
            .expect("asset outcome must be present")
            .entry;
        assert_eq!(
            entry
                .balance
                .expect("available outcome must be present")
                .absolute,
            ps(available),
            "{asset_code} available"
        );
        assert_eq!(
            entry.held.expect("held outcome must be present").absolute,
            ps(held),
            "{asset_code} held"
        );
        assert_eq!(
            entry
                .incoming
                .expect("incoming outcome must be present")
                .absolute,
            ps(incoming),
            "{asset_code} incoming"
        );
    }
}

#[test]
fn funds_review_with_hold_commits_and_cancel_releases() {
    let engine = build_review_engine(
        spot_funds_builder(None, SpotFundsLimitMode::ReviewWithHold, true),
        false,
    );
    seed(&engine, "USD", "100");
    let dry = engine.execute_pre_trade_dry_run(make_review_order(INITIAL_REVIEW));
    assert!(dry.is_pass(), "short funds must be reviewable");
    assert_review_balances(&engine, ["100", "0", "0"], ["3", "0", "0"]);

    let mut reservation = engine
        .execute_pre_trade(make_review_order(INITIAL_REVIEW))
        .expect("short funds with hold must return a reservation");
    assert_eq!(reservation.reviews().len(), 1, "one funds mark per mode");
    let mark = &reservation.reviews()[0];
    assert_eq!(mark.code, RejectCode::InsufficientFunds);
    assert_eq!(mark.mode, RuleMode::ReviewWithHold);
    assert_eq!(mark.scope, RejectScope::Order);
    assert_eq!(mark.policy, SpotFundsPolicy::<FullSync, FullSync>::NAME);
    assert_eq!(dry.reviews(), reservation.reviews());
    assert_eq!(dry.lock(), reservation.lock());
    assert_eq!(dry.account_adjustments(), reservation.account_adjustments());
    assert!(
        !reservation.lock().is_empty(),
        "held review must carry its lock"
    );
    assert_eq!(reservation.account_adjustments().len(), 2);
    reservation.commit();
    assert_review_balances(&engine, ["-1900", "2000", "0"], ["3", "0", "10"]);

    let post = engine.apply_execution_report(&review_cancel_report(reservation.lock()));
    assert!(
        post.account_blocks.is_empty(),
        "held review cancel must succeed"
    );
    assert_review_balances(&engine, ["100", "0", "0"], ["3", "0", "0"]);
}

#[test]
fn funds_review_with_hold_rollback_restores_seed() {
    let engine = build_review_engine(
        spot_funds_builder(None, SpotFundsLimitMode::ReviewWithHold, true),
        false,
    );
    seed(&engine, "USD", "100");
    let mut reservation = engine
        .execute_pre_trade(make_review_order(INITIAL_REVIEW))
        .expect("short funds with hold must return a reservation");
    assert_eq!(reservation.reviews().len(), 1);
    assert_eq!(reservation.reviews()[0].code, RejectCode::InsufficientFunds);
    assert_eq!(reservation.reviews()[0].mode, RuleMode::ReviewWithHold);
    assert_review_balances(&engine, ["-1900", "2000", "0"], ["3", "0", "10"]);
    reservation.rollback();
    assert_review_balances(&engine, ["100", "0", "0"], ["3", "0", "0"]);
}

#[test]
fn funds_review_without_hold_rolls_back_every_leg() {
    for short_second_leg in [false, true] {
        let engine = build_review_engine(
            spot_funds_builder(None, SpotFundsLimitMode::ReviewWithoutHold, true),
            false,
        );
        seed(&engine, "USD", "100");
        seed(&engine, "AAPL", "10");
        let mut order = make_review_order(INITIAL_REVIEW);
        if short_second_leg {
            // Selling at a negative price holds AAPL first, then USD.
            order.operation.side = Side::Sell;
            order.operation.price = Some(px("-200"));
        }
        let dry = engine.execute_pre_trade_dry_run(order.clone());
        assert!(dry.is_pass(), "without-hold shortfall must be reviewable");
        assert!(dry.lock().is_empty());
        assert!(dry.account_adjustments().is_empty());
        assert_review_balances(&engine, ["100", "0", "0"], ["10", "0", "0"]);

        let mut reservation = engine
            .execute_pre_trade(order)
            .expect("short funds without hold must return a reservation");
        assert_eq!(reservation.reviews().len(), 1, "one funds mark per mode");
        assert_eq!(reservation.reviews()[0].code, RejectCode::InsufficientFunds);
        assert_eq!(reservation.reviews()[0].mode, RuleMode::ReviewWithoutHold);
        assert_eq!(reservation.reviews()[0].scope, RejectScope::Order);
        assert_eq!(dry.reviews(), reservation.reviews());
        assert!(
            reservation.lock().is_empty(),
            "without-hold lock must be empty"
        );
        assert!(
            reservation.account_adjustments().is_empty(),
            "without-hold outcomes must be empty"
        );
        assert_review_balances(&engine, ["100", "0", "0"], ["10", "0", "0"]);
        reservation.commit();
        assert_review_balances(&engine, ["100", "0", "0"], ["10", "0", "0"]);
    }
}

#[test]
fn funds_review_confirmed_rerun_holds_without_marks() {
    for mode in [
        SpotFundsLimitMode::ReviewWithHold,
        SpotFundsLimitMode::ReviewWithoutHold,
    ] {
        let engine = build_review_engine(spot_funds_builder(None, mode, true), false);
        seed(&engine, "USD", "100");
        let mut pending = engine
            .execute_pre_trade(make_review_order(INITIAL_REVIEW))
            .expect("the first short order must be reviewable");
        assert_eq!(pending.reviews().len(), 1);
        pending.rollback();
        assert_review_balances(&engine, ["100", "0", "0"], ["3", "0", "0"]);
        let reservation = commit_review_run(
            &engine,
            OrderReview {
                confirmed: true,
                already_held: false,
            },
        );
        assert!(
            reservation.reviews().is_empty(),
            "confirmed funds must not mark"
        );
        assert!(
            !reservation.lock().is_empty(),
            "confirmed funds must retain the lock"
        );
        assert_eq!(reservation.account_adjustments().len(), 2);
        assert_review_balances(&engine, ["-1900", "2000", "0"], ["3", "0", "10"]);
    }
}

#[test]
fn funds_review_already_held_rerun_keeps_the_first_hold() {
    let engine = build_review_engine(
        spot_funds_builder(None, SpotFundsLimitMode::ReviewWithHold, true),
        false,
    );
    seed(&engine, "USD", "100");
    let first = commit_review_run(&engine, INITIAL_REVIEW);
    assert_eq!(first.reviews().len(), 1);
    assert_eq!(first.reviews()[0].mode, RuleMode::ReviewWithHold);
    assert_review_balances(&engine, ["-1900", "2000", "0"], ["3", "0", "10"]);
    let rerun = commit_review_run(&engine, HELD_RERUN);
    assert!(
        rerun.reviews().is_empty(),
        "held funds rerun must drop review marks"
    );
    assert!(
        rerun.lock().is_empty(),
        "held funds rerun must not return another lock"
    );
    assert!(rerun.account_adjustments().is_empty());
    assert_review_balances(&engine, ["-1900", "2000", "0"], ["3", "0", "10"]);
}

#[test]
fn already_held_funds_review_returns_marks_without_a_policy_result() {
    let engine = build_review_engine(
        spot_funds_builder(None, SpotFundsLimitMode::ReviewWithHold, true),
        false,
    );
    seed(&engine, "USD", "100");
    commit_review_run(&engine, INITIAL_REVIEW);
    let review = OrderReview {
        confirmed: false,
        already_held: true,
    };
    let dry = engine.execute_pre_trade_dry_run(make_review_order(review.clone()));
    assert!(dry.is_pass());
    assert_eq!(
        dry.reviews().len(),
        1,
        "already-held dry run must keep the funds mark"
    );
    let rerun = commit_review_run(&engine, review);
    assert_eq!(rerun.reviews().len(), 1);
    let mark = &rerun.reviews()[0];
    assert_eq!(mark.code, RejectCode::InsufficientFunds);
    assert_eq!(mark.mode, RuleMode::ReviewWithHold);
    assert_eq!(mark.scope, RejectScope::Order);
    assert_eq!(mark.policy, SpotFundsPolicy::<FullSync, FullSync>::NAME);
    assert_eq!(dry.reviews(), rerun.reviews());
    assert!(dry.lock().is_empty());
    assert!(dry.account_adjustments().is_empty());
    assert!(rerun.lock().is_empty());
    assert!(rerun.account_adjustments().is_empty());
    assert_review_balances(&engine, ["-1900", "2000", "0"], ["3", "0", "10"]);
}

fn assert_already_held_review_lifecycle(rule_mode: RuleMode, instance_mode: RuleMode) {
    for approve in [true, false] {
        let builder = Engine::builder::<ReviewOrder, TestReport, TestAdjustment>()
            .with_order_review()
            .full_sync();
        let policy = spot_funds_policy(builder.storage_builder(), SpotFundsLimitMode::Enforce);
        let engine = build_review_engine(
            builder.pre_trade_instance(
                policy,
                openpit::PolicyInstance {
                    mode: instance_mode,
                    ..openpit::PolicyInstance::default()
                },
            ),
            true,
        );
        assert_review_balances(&engine, ["10000", "0", "0"], ["3", "0", "0"]);
        let first = commit_review_run(&engine, INITIAL_REVIEW);
        assert_eq!(first.reviews().len(), 1);
        assert_eq!(first.reviews()[0].policy, "ReviewWithHoldPolicy");
        assert!(!first.lock().is_empty());
        assert_review_balances(&engine, ["8000", "2000", "0"], ["3", "0", "10"]);
        engine
            .configure()
            .spot_funds(SpotFundsPolicy::<FullSync, FullSync>::NAME, |settings| {
                settings.set_position_limit(account(), asset("AAPL"), rule_mode, Some(qty("12")));
                Ok::<_, std::convert::Infallible>(())
            })
            .expect("position limit must update");
        let review = OrderReview {
            confirmed: false,
            already_held: true,
        };
        let dry = engine.execute_pre_trade_dry_run(make_review_order(review.clone()));
        assert!(dry.is_pass());
        let rerun = commit_review_run(&engine, review);
        let marks: Vec<_> = rerun
            .reviews()
            .iter()
            .filter(|mark| mark.policy == SpotFundsPolicy::<FullSync, FullSync>::NAME)
            .collect();
        assert_eq!(
            marks.len(),
            1,
            "already-held rerun must carry its own Spot Funds mark"
        );
        assert_eq!(marks[0].code, RejectCode::PositionLimitExceeded);
        assert_eq!(marks[0].scope, RejectScope::Order);
        assert_eq!(marks[0].mode, rule_mode);
        assert_eq!(dry.reviews(), rerun.reviews());
        assert!(dry.lock().is_empty());
        assert!(dry.account_adjustments().is_empty());
        assert!(rerun.lock().is_empty());
        assert!(rerun.account_adjustments().is_empty());
        assert_review_balances(&engine, ["8000", "2000", "0"], ["3", "0", "10"]);
        if approve {
            let approved = commit_review_run(&engine, HELD_RERUN);
            assert!(approved.reviews().is_empty());
            assert!(approved.lock().is_empty());
            assert!(approved.account_adjustments().is_empty());
            assert_review_balances(&engine, ["8000", "2000", "0"], ["3", "0", "10"]);
        } else {
            let post = engine.apply_execution_report(&review_cancel_report(first.lock()));
            assert!(
                post.account_blocks.is_empty(),
                "held review cancel must succeed"
            );
            assert_review_balances(&engine, ["10000", "0", "0"], ["3", "0", "0"]);
        }
    }
}

#[test]
fn already_held_review_with_hold_survives_commit_approval_and_cancel() {
    assert_already_held_review_lifecycle(RuleMode::ReviewWithHold, RuleMode::Reject);
}

#[test]
fn already_held_review_without_hold_survives_commit_approval_and_cancel() {
    assert_already_held_review_lifecycle(RuleMode::ReviewWithoutHold, RuleMode::Reject);
}

#[test]
fn already_held_review_instance_survives_commit_approval_and_cancel() {
    assert_already_held_review_lifecycle(RuleMode::ReviewWithHold, RuleMode::ReviewWithoutHold);
}

#[test]
fn funds_review_without_reader_returns_the_engine_reject() {
    let expected = vec![Reject::new(
        "Engine",
        RejectScope::Order,
        RejectCode::MissingRequiredField,
        "order review flags unavailable",
        "engine is built without with_order_review",
    )];
    for mode in [
        SpotFundsLimitMode::ReviewWithHold,
        SpotFundsLimitMode::ReviewWithoutHold,
    ] {
        let engine = build_review_engine(spot_funds_builder(None, mode, false), false);
        seed(&engine, "USD", "100");
        let dry = engine.execute_pre_trade_dry_run(make_review_order(INITIAL_REVIEW));
        assert!(!dry.is_pass());
        assert_eq!(dry.rejects().unwrap().to_vec(), expected);
        assert!(dry.reviews().is_empty());
        let rejects = engine
            .execute_pre_trade(make_review_order(INITIAL_REVIEW))
            .err()
            .expect("funds review requires the engine's order review reader");
        assert_eq!(rejects.to_vec(), expected);
        assert_review_balances(&engine, ["100", "0", "0"], ["3", "0", "0"]);
    }
}

#[test]
fn funds_review_sufficient_funds_match_enforce() {
    for mode in [
        SpotFundsLimitMode::Enforce,
        SpotFundsLimitMode::ReviewWithHold,
        SpotFundsLimitMode::ReviewWithoutHold,
    ] {
        let engine = build_review_engine(spot_funds_builder(None, mode, true), false);
        let dry = engine.execute_pre_trade_dry_run(make_review_order(INITIAL_REVIEW));
        assert!(dry.is_pass());
        assert!(dry.reviews().is_empty(), "sufficient funds must not mark");
        let reservation = commit_review_run(&engine, INITIAL_REVIEW);
        assert!(
            reservation.reviews().is_empty(),
            "sufficient funds must not mark"
        );
        assert_eq!(dry.lock(), reservation.lock());
        assert_eq!(dry.account_adjustments(), reservation.account_adjustments());
        assert_eq!(reservation.account_adjustments().len(), 2);
        assert_review_balances(&engine, ["8000", "2000", "0"], ["3", "0", "10"]);
    }
}

#[test]
fn review_with_hold_records_the_hold() {
    let engine = build_review_engine(
        spot_funds_builder(None, SpotFundsLimitMode::Enforce, true),
        true,
    );
    let mut reservation = engine
        .execute_pre_trade(make_review_order(INITIAL_REVIEW))
        .expect("review with hold must return a reservation");
    assert_eq!(reservation.reviews().len(), 1);
    assert_eq!(reservation.reviews()[0].mode, RuleMode::ReviewWithHold);
    assert_eq!(reservation.reviews()[0].policy, "ReviewWithHoldPolicy");
    reservation.commit();

    assert_review_balances(&engine, ["8000", "2000", "0"], ["3", "0", "10"]);
    let mut prices = reservation.lock().prices_of(DEFAULT_POLICY_GROUP_ID);
    assert_eq!(prices.len(), 1);
    assert_eq!(
        prices.next().expect("Spot Funds price must be present"),
        px("200")
    );
}

#[test]
fn rerun_with_both_flags_leaves_balances_unchanged() {
    let engine = build_review_engine(
        spot_funds_builder(None, SpotFundsLimitMode::Enforce, true),
        true,
    );
    commit_review_run(&engine, INITIAL_REVIEW);
    assert_review_balances(&engine, ["8000", "2000", "0"], ["3", "0", "10"]);

    let rerun = commit_review_run(&engine, HELD_RERUN);
    assert_review_balances(&engine, ["8000", "2000", "0"], ["3", "0", "10"]);
    assert!(rerun.reviews().is_empty());
    assert!(rerun
        .lock()
        .prices_of(DEFAULT_POLICY_GROUP_ID)
        .next()
        .is_none());
    assert!(rerun.account_adjustments().is_empty());
}

#[test]
fn rerun_rejects_on_a_breached_pnl_barrier_and_keeps_the_hold() {
    let group = AccountGroupId::from_u32(17).expect("valid group id");
    let engine = build_review_engine(pnl_killswitch_builder(group), true);
    engine
        .accounts()
        .register_group(&[account()], group)
        .expect("account group registration must succeed");
    engine.accounts().set_currency(account(), asset("USD"));
    commit_review_run(&engine, INITIAL_REVIEW);
    assert_review_balances(&engine, ["8000", "2000", "0"], ["3", "0", "10"]);

    let result = engine
        .apply_account_adjustment(account(), &[account_pnl_adjustment(pnl("-50"))])
        .expect("force-set account P&L must commit");
    assert_eq!(result.account_blocks.len(), 1);
    let block = &result.account_blocks[0];
    assert_eq!(block.code, RejectCode::PnlKillSwitchTriggered);
    // Clear the latched block so the rerun itself must evaluate the barrier.
    engine.accounts().unblock(account());

    let rejects = engine
        .execute_pre_trade(make_review_order(HELD_RERUN))
        .err()
        .expect("rerun must reject on the breached P&L barrier");
    assert_eq!(rejects.len(), 1);
    assert_eq!(rejects[0], Reject::from(block.clone()));
    assert_review_balances(&engine, ["8000", "2000", "0"], ["3", "0", "10"]);
}

#[test]
fn cancel_with_the_first_lock_releases_the_held_review() {
    let engine = build_review_engine(
        spot_funds_builder(None, SpotFundsLimitMode::Enforce, true),
        true,
    );
    assert_review_balances(&engine, ["10000", "0", "0"], ["3", "0", "0"]);
    let first = commit_review_run(&engine, INITIAL_REVIEW);
    assert_eq!(first.reviews().len(), 1);
    assert_eq!(first.reviews()[0].mode, RuleMode::ReviewWithHold);
    commit_review_run(&engine, HELD_RERUN);
    assert_review_balances(&engine, ["8000", "2000", "0"], ["3", "0", "10"]);

    let report = review_cancel_report(first.lock());
    let post = engine.apply_execution_report(&report);
    assert!(
        post.account_blocks.is_empty(),
        "cancel with the first lock must succeed"
    );
    assert_review_balances(&engine, ["10000", "0", "0"], ["3", "0", "0"]);
}

#[test]
fn execution_report_with_the_rerun_lock_blocks_loudly() {
    let engine = build_review_engine(
        spot_funds_builder(None, SpotFundsLimitMode::Enforce, true),
        true,
    );
    commit_review_run(&engine, INITIAL_REVIEW);
    let rerun = commit_review_run(&engine, HELD_RERUN);
    assert_review_balances(&engine, ["8000", "2000", "0"], ["3", "0", "10"]);

    let report = review_cancel_report(rerun.lock());
    let post = engine.apply_execution_report(&report);
    assert_eq!(post.account_blocks.len(), 1);
    assert_eq!(
        post.account_blocks[0].code,
        RejectCode::MissingRequiredField
    );
    assert_eq!(
        post.account_blocks[0].reason,
        "pre-trade lock has no price for settlement release"
    );
    assert_review_balances(&engine, ["8000", "2000", "0"], ["3", "0", "10"]);
}

#[test]
fn review_run_and_rerun_each_spend_rate_limit() {
    for max_orders in [1, 2] {
        let engine = build_review_engine(
            spot_funds_builder(Some(max_orders), SpotFundsLimitMode::Enforce, true),
            true,
        );
        let first = commit_review_run(&engine, INITIAL_REVIEW);
        assert_eq!(first.reviews().len(), 1);
        assert_eq!(first.reviews()[0].mode, RuleMode::ReviewWithHold);
        let rerun = engine.execute_pre_trade(make_review_order(HELD_RERUN));
        let rejects = if max_orders == 1 {
            rerun
                .err()
                .expect("the review run already spent the broker rate limit budget")
        } else {
            let mut rerun = rerun.expect("rerun must fit within the two-order broker rate limit");
            assert!(rerun.reviews().is_empty());
            rerun.commit();
            engine
                .execute_pre_trade(make_review_order(INITIAL_REVIEW))
                .err()
                .expect("third order must exceed the broker rate limit")
        };
        assert_eq!(rejects.len(), 1);
        assert_eq!(rejects[0].code, RejectCode::RateLimitExceeded);
        assert_eq!(rejects[0].mode, RuleMode::Reject);
        assert_review_balances(&engine, ["8000", "2000", "0"], ["3", "0", "10"]);
    }
}
