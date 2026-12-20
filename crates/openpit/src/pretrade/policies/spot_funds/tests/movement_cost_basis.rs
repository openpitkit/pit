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

use super::*;
use crate::{PnlHaltReason, PnlOutcomeAmount};
use proptest::prelude::*;

#[test]
fn quantity_rollback_classifies_positions_opened_while_pending() {
    let mut failures = Vec::new();
    for (initial, adjustment, own_trade, payment, ending, lost) in [
        ("0", "3", false, "1", "-1", true),
        ("2", "3", false, "5", "-3", true),
        ("0", "2", true, "1", "1", true),
        ("10", "3", false, "1", "9", false),
    ] {
        let policy = fixture(true);
        seed(&policy, account(ACCOUNT), asset("BTC"), initial);
        let mut pending = Mutations::new();
        run_adjustment_result(
            &policy,
            account(ACCOUNT),
            &all_fields_adj(
                asset("BTC"),
                Some(AdjustmentAmount::Delta(ps(adjustment))),
                None,
                None,
            ),
            &mut pending,
        )
        .unwrap();
        let execution = if own_trade {
            report("BTC", "USD", Side::Buy, "1", "100")
        } else {
            report("ETH", "BTC", Side::Buy, "1", payment)
        };
        run_report_with_currency(&policy, &execution, asset("USD"));
        assert!(!pending.rollback_all().failure().failed());
        let end = holdings_of(&policy, account(ACCOUNT), &asset("BTC")).unwrap();
        assert_eq!(end.available(), ps(ending));
        assert_eq!(end.avg_entry_price(), None);
        let execution = report(
            "ETH",
            "BTC",
            Side::Buy,
            "1",
            if ending.starts_with('-') { "-1" } else { "1" },
        );
        let result = run_report_with_currency(&policy, &execution, asset("USD"));
        let halted = result
            .account_pnls
            .iter()
            .any(|entry| entry.result == Err(PnlHaltReason::MissingCostBasis));
        if end.lost_cost_basis() != lost
            || halted != lost
            || (!lost && !result.account_pnls.is_empty())
        {
            failures.push((
                initial,
                adjustment,
                own_trade,
                end.lost_cost_basis(),
                halted,
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "rollback classifications: {failures:?}"
    );
}

const ACCOUNT: u64 = 99_224_416;

pub(in crate::pretrade::policies::spot_funds) fn fixture(quote: bool) -> TestPolicy {
    let market = MarketDataBuilder::<FullSync>::new(QuoteTtl::Infinite).build();
    if quote {
        let id = market.register(instr("BTC", "USD")).unwrap();
        market
            .push(id, Quote::new().with_mark(px("100")), Duration::ZERO)
            .unwrap();
    }
    let id = market.register(instr("ETH", "USD")).unwrap();
    market
        .push(id, Quote::new().with_mark(px("1")), Duration::ZERO)
        .unwrap();
    SpotFundsPolicy::new(
        settings(0),
        Some(SpotFundsMarketData::new(market)),
        engine_builder().storage_builder(),
    )
}

fn report(base: &str, cash: &str, side: Side, quantity: &str, price: &str) -> TestReport {
    make_report(
        account(ACCOUNT),
        instr(base, cash),
        side,
        Some(Trade {
            price: px(price),
            quantity: qty(quantity),
        }),
        TradeAmount::Quantity(qty("0")),
        false,
        Some(PreTradeLock::from_entries([(
            DEFAULT_POLICY_GROUP_ID,
            px(price),
        )])),
    )
}

fn seed_proceeds_cost(policy: &TestPolicy, adjustment: &mut ProceedsAdjustment) {
    if let AdjustmentAmount::Absolute(amount) = adjustment.short_proceeds.amount {
        adjustment.short_proceeds.cost_basis = policy
            .account_currency_factor(
                account(ACCOUNT),
                None,
                &adjustment.short_proceeds.currency,
                &asset("USD"),
            )
            .and_then(|rate| amount.to_decimal().checked_mul(rate))
            .map(crate::param::CashFlow::new);
    }
}

fn seed_bucket(policy: &TestPolicy, currency: &str, amount: &str) {
    let mut adjustment = proceeds_adj(
        all_fields_adj(
            asset("ETH"),
            Some(AdjustmentAmount::Absolute(ps("-1"))),
            None,
            None,
        ),
        currency,
        AdjustmentAmount::Absolute(ps(amount)),
    );
    seed_proceeds_cost(policy, &mut adjustment);

    let mut mutations = Mutations::new();
    run_proceeds_adjustment(policy, account(ACCOUNT), &adjustment, &mut mutations).unwrap();
    assert!(!mutations.commit_all().failed());
}

#[test]
fn settlement_fee_and_credit_share_position_accounting() {
    for source in ["settlement", "fee", "credit"] {
        for (initial, change, ending, average, realized) in [
            ("-10", "4", "-6", Some("80"), "-80"),
            ("-10", "10", "0", None, "-200"),
            ("-10", "15", "5", Some("100"), "-200"),
            ("10", "10", "20", Some("90"), "0"),
            ("0", "10", "10", Some("100"), "0"),
        ] {
            for quoted in [true, false] {
                let policy = fixture(quoted);
                if initial != "0" {
                    seed_with_avg(&policy, account(ACCOUNT), asset("BTC"), initial, px("80"));
                }
                let mut execution = report("ETH", "USD", Side::Buy, "0", "1");
                execution.last_trade = None;
                match source {
                    "settlement" => {
                        seed(&policy, account(ACCOUNT), asset("ETH"), "1");
                        execution = report("ETH", "BTC", Side::Sell, "1", change);
                    }
                    "fee" => {
                        execution.fee = Some(money_fee(&format!("-{change}"), "BTC"));
                    }
                    "credit" => {
                        seed_bucket(&policy, "BTC", change);
                        execution.fee = Some(money_fee("-1", "ETH"));
                    }
                    _ => unreachable!(),
                }
                let result = run_report_with_currency(&policy, &execution, asset("USD"));
                assert!(
                    result.account_blocks.is_empty(),
                    "{source} {initial} {change} {quoted}"
                );
                let slot = holdings_of(&policy, account(ACCOUNT), &asset("BTC")).unwrap();
                assert_eq!(slot.available(), ps(ending));
                assert_eq!(slot.held(), PositionSize::ZERO);
                if quoted {
                    assert_eq!(
                        slot.avg_entry_price(),
                        average.map(px),
                        "{source} {initial} {change}"
                    );
                    assert_eq!(
                        slot.realized_pnl(),
                        if initial == "0" {
                            None
                        } else {
                            Some(pnl_value(realized))
                        }
                    );
                } else {
                    assert_eq!(
                        slot.realized_pnl_halt_reason(),
                        Some(crate::PnlHaltReason::MissingFx)
                    );
                    assert_eq!(
                        slot.avg_entry_price(),
                        if initial == "-10" && change == "4" {
                            Some(px("80"))
                        } else {
                            None
                        }
                    );
                }
            }
        }
    }
}

#[test]
fn break_even_cover_restores_each_kind_of_payment_slot() {
    for (initial, average) in [
        ("2", Some("80")),
        ("0", None),
        ("-1", Some("80")),
        ("2", None),
        ("1", None),
        ("0.5", None),
    ] {
        let policy = fixture(true);
        seed_bucket(&policy, "BTC", "1");
        seed_with_avg(&policy, account(ACCOUNT), asset("ETH"), "-1", px("100"));
        match average {
            Some(average) => seed_with_avg(
                &policy,
                account(ACCOUNT),
                asset("BTC"),
                initial,
                px(average),
            ),
            None => seed(&policy, account(ACCOUNT), asset("BTC"), initial),
        }
        let before = holdings_of(&policy, account(ACCOUNT), &asset("BTC"));
        let result = run_report_with_currency(
            &policy,
            &report("ETH", "BTC", Side::Buy, "1", "1"),
            asset("USD"),
        );
        assert!(result.account_blocks.is_empty());
        assert_eq!(
            holdings_of(&policy, account(ACCOUNT), &asset("BTC")),
            before
        );
        assert_eq!(account_pnl_of(&policy, account(ACCOUNT)), Some(Pnl::ZERO));
    }
}

#[test]
fn untracked_payments_do_not_engage_the_account_ledger() {
    for reason in [None, Some(crate::PnlHaltReason::MissingCostBasis)] {
        let policy = fixture(false);
        seed(&policy, account(ACCOUNT), asset("BTC"), "20");
        policy
            .settings
            .update::<std::convert::Infallible>(|settings| {
                settings
                    .set_pnl_global_barriers([SpotFundsPnlBoundsBarrier {
                        currency: asset("USD"),
                        lower_bound: Some(pnl_value("-1")),
                        upper_bound: None,
                        mode: crate::pretrade::RuleMode::Reject,
                    }])
                    .unwrap();
                Ok(())
            })
            .unwrap();
        if let Some(reason) = reason {
            let mut mutations = Mutations::new();
            run_adjustment_result(
                &policy,
                account(ACCOUNT),
                &adj_with_pnl_state(asset("BTC"), crate::PnlState::Halted(reason)),
                &mut mutations,
            )
            .unwrap();
            assert!(!mutations.commit_all().failed());
        }
        for amount in ["1", "2"] {
            let result = run_report_with_currency(
                &policy,
                &report("ETH", "BTC", Side::Buy, amount, "1"),
                asset("USD"),
            );
            assert!(result.account_blocks.is_empty());
            assert!(result.account_pnls.is_empty());
            let slot = holdings_of(&policy, account(ACCOUNT), &asset("BTC")).unwrap();
            assert!(!slot.lost_cost_basis());
        }
    }
}

#[test]
fn zero_settlement_movement_needs_no_quote() {
    let policy = fixture(false);
    seed_with_avg(&policy, account(ACCOUNT), asset("BTC"), "1", px("80"));
    let before = holdings_of(&policy, account(ACCOUNT), &asset("BTC"));
    let result = run_report_with_currency(
        &policy,
        &report("ETH", "BTC", Side::Sell, "1", "1"),
        asset("USD"),
    );
    assert_eq!(
        holdings_of(&policy, account(ACCOUNT), &asset("BTC")),
        before
    );
    assert!(result.account_pnls.is_empty());
    let eth = holdings_of(&policy, account(ACCOUNT), &asset("ETH")).unwrap();
    assert_eq!(
        eth.realized_pnl_halt_reason(),
        Some(crate::PnlHaltReason::MissingFx)
    );
}

#[test]
fn a_lost_basis_survives_an_older_deposit_halt_and_adjustment_rollback() {
    let policy = fixture(false);
    seed(&policy, account(ACCOUNT), asset("BTC"), "1");
    let mut mutations = Mutations::new();
    run_adjustment_result(
        &policy,
        account(ACCOUNT),
        &adj_with_pnl_state(
            asset("BTC"),
            crate::PnlState::Halted(crate::PnlHaltReason::MissingCostBasis),
        ),
        &mut mutations,
    )
    .unwrap();
    assert!(!mutations.commit_all().failed());
    run_report_with_currency(
        &policy,
        &report("ETH", "BTC", Side::Buy, "2", "1"),
        asset("USD"),
    );
    let lost = holdings_of(&policy, account(ACCOUNT), &asset("BTC")).unwrap();
    assert!(lost.lost_cost_basis());
    let mut mutations = Mutations::new();
    run_adjustment_result(
        &policy,
        account(ACCOUNT),
        &adj_with_pnl_state(
            asset("BTC"),
            crate::PnlState::Halted(crate::PnlHaltReason::MissingCostBasis),
        ),
        &mut mutations,
    )
    .unwrap();
    assert!(!holdings_of(&policy, account(ACCOUNT), &asset("BTC"))
        .unwrap()
        .lost_cost_basis());
    assert!(!mutations.rollback_all().failure().failed());
    assert_eq!(
        holdings_of(&policy, account(ACCOUNT), &asset("BTC")),
        Some(lost)
    );
    let market = policy.market_orders.as_ref().unwrap();
    let id = market.market_data.register(instr("BTC", "USD")).unwrap();
    market
        .market_data
        .push(id, Quote::new().with_mark(px("100")), Duration::ZERO)
        .unwrap();
    seed_with_avg(&policy, account(ACCOUNT), asset("ETH"), "2", px("100"));
    let result = run_report_with_currency(
        &policy,
        &report("ETH", "BTC", Side::Sell, "1", "1"),
        asset("USD"),
    );
    assert_eq!(
        holdings_of(&policy, account(ACCOUNT), &asset("ETH"))
            .unwrap()
            .realized_pnl(),
        Some(pnl_value("0"))
    );
    assert_eq!(
        result.account_pnls[0].result,
        Err(crate::PnlHaltReason::MissingCostBasis)
    );
}

#[test]
fn own_account_currency_instruments_track_both_legs_from_flat() {
    for (side, ending, realized, average) in [
        (Side::Buy, "-1", "-1", Some("1")),
        (Side::Sell, "1", "1", Some("1")),
    ] {
        let policy = fixture(false);
        let result =
            run_report_with_currency(&policy, &report("USD", "USD", side, "1", "2"), asset("USD"));
        assert!(result.account_blocks.is_empty());
        let slot = holdings_of(&policy, account(ACCOUNT), &asset("USD")).unwrap();
        assert_eq!(slot.available(), ps(ending));
        assert_eq!(slot.avg_entry_price(), average.map(px));
        assert_eq!(slot.realized_pnl(), Some(pnl_value(realized)));
    }
}

proptest! {
    #![proptest_config(crate::pretrade::policies::proptest_config::config(128))]
    #[test]
    fn movements_conserve_value_at_a_fixed_rate(
        size in 1i64..1000,
        short in any::<bool>(),
        multiple in -3i64..4,
    ) {
        prop_assume!(multiple != 0);
        let initial = if short { -size } else { size };
        let change = size * multiple;
        let policy = fixture(true);
        seed_with_avg(&policy, account(ACCOUNT), asset("BTC"), &initial.to_string(), px("70"));
        seed_with_avg(&policy, account(ACCOUNT), asset("ETH"), "10000", px("100"));
        let side = if change < 0 { Side::Buy } else { Side::Sell };
        let execution = report("ETH", "BTC", side, &change.abs().to_string(), "1");
        let result = run_report_with_currency(&policy, &execution, asset("USD"));
        prop_assert!(result.account_blocks.is_empty());
        let slot = holdings_of(&policy, account(ACCOUNT), &asset("BTC")).unwrap();
        let owned = slot.available().checked_add(slot.held()).unwrap();
        prop_assert_eq!(owned, ps(&(initial + change).to_string()));
        prop_assert_eq!(slot.avg_entry_price().is_some(), !owned.is_zero());
        let unrealized = match slot.avg_entry_price() {
            Some(average) => pnl_value("100").to_decimal()
                .checked_sub(average.to_decimal()).unwrap()
                .checked_mul(owned.to_decimal()).unwrap(),
            None => rust_decimal::Decimal::ZERO,
        };
        let realized = slot.realized_pnl().unwrap().to_decimal();
        let initial_unrealized = rust_decimal::Decimal::from(30 * initial);
        prop_assert_eq!(realized + unrealized, initial_unrealized);
        let account_delta = result.account_pnls.iter().map(|outcome|
            outcome.result.unwrap().delta.to_decimal()).sum::<rust_decimal::Decimal>();
        let closed = if initial.signum() != change.signum() {
            initial.abs().min(change.abs()) * initial.signum()
        } else { 0 };
        prop_assert_eq!(account_delta, rust_decimal::Decimal::from(30 * closed));
    }
}

#[test]
fn settlement_reversal_reprices_the_position_before_its_next_sale() {
    let account_id = account(99224416);
    let builder = engine_builder();
    let market = MarketDataBuilder::<FullSync>::new(QuoteTtl::Infinite).build();
    let btc_usd = market.register(instr("BTC", "USD")).unwrap();
    market
        .push(btc_usd, Quote::new().with_mark(px("55000")), Duration::ZERO)
        .unwrap();
    let policy = SpotFundsPolicy::new(
        settings(0),
        Some(SpotFundsMarketData::new(Arc::clone(&market))),
        builder.storage_builder(),
    );
    seed_with_avg(&policy, account_id, asset("BTC"), "-1", px("50000"));
    seed_with_avg(&policy, account_id, asset("ETH"), "1", px("165000"));

    for (base, cash, quantity, price) in [("ETH", "BTC", "1", "3"), ("BTC", "USD", "2", "60000")] {
        let report = make_report(
            account_id,
            instr(base, cash),
            Side::Sell,
            Some(Trade {
                price: px(price),
                quantity: qty(quantity),
            }),
            TradeAmount::Quantity(qty("0")),
            false,
            Some(PreTradeLock::from_entries([(
                DEFAULT_POLICY_GROUP_ID,
                px(price),
            )])),
        );
        let result = run_report_with_currency(&policy, &report, asset("USD"));
        assert!(result.account_blocks.is_empty());
    }

    assert_eq!(account_pnl_of(&policy, account_id), Some(pnl_value("5000")));
}

#[test]
fn sale_fee_and_release_in_underlying_preserve_the_fee_expense() {
    let policy = fixture(true);
    let market = &policy.market_orders.as_ref().unwrap().market_data;
    for (base, rate) in [("BTC", "60000"), ("ETH", "3000")] {
        let id = market.resolve(&instr(base, "USD")).unwrap();
        market
            .push(id, Quote::new().with_mark(px(rate)), Duration::ZERO)
            .unwrap();
    }
    let mut adjustment = proceeds_adj(
        all_fields_adj(
            asset("BTC"),
            Some(AdjustmentAmount::Absolute(ps("-0.005"))),
            None,
            None,
        ),
        "ETH",
        AdjustmentAmount::Absolute(ps("0.1")),
    );
    seed_proceeds_cost(&policy, &mut adjustment);

    let mut mutations = Mutations::new();
    run_proceeds_adjustment(&policy, account(ACCOUNT), &adjustment, &mut mutations).unwrap();
    assert!(!mutations.commit_all().failed());
    seed_with_avg(
        &policy,
        account(ACCOUNT),
        asset("BTC"),
        "-0.005",
        px("60000"),
    );
    seed_with_avg(&policy, account(ACCOUNT), asset("ETH"), "200", px("3500"));
    let mut execution = report("ETH", "BTC", Side::Sell, "100", "0.05");
    execution.fee = Some(money_fee("0.1", "ETH"));
    let result = run_report_with_currency(&policy, &execution, asset("USD"));
    assert!(result.account_blocks.is_empty());
    let eth = holdings_of(&policy, account(ACCOUNT), &asset("ETH")).unwrap();
    // Sale: -50000; fee expense: -300; fee quantity and credit net to zero.
    assert_eq!(eth.available(), ps("100"));
    assert_eq!(eth.avg_entry_price(), Some(px("3500")));
    assert_eq!(eth.realized_pnl(), Some(pnl_value("-50300")));
    assert_eq!(
        account_pnl_of(&policy, account(ACCOUNT)),
        Some(pnl_value("-50300"))
    );
    assert_eq!(result.account_pnls.len(), 1);
}

#[test]
fn quantity_writers_clear_a_lost_basis_at_flat_and_rollback_restores_it() {
    use crate::pretrade::holdings::{AdjustmentTarget, PositionPnlState};
    let before = Holdings::new(ps("1"), PositionSize::ZERO).force_set_realized_pnl_state(
        PositionPnlState::Halted(crate::PnlHaltReason::MissingInitialPnl),
    );
    assert!(before.lost_cost_basis());
    assert!(!before
        .apply_fill_inflow(ps("-1"))
        .unwrap()
        .lost_cost_basis());
    assert!(!before
        .apply_delta_rollback(ps("1"), ps("0"), ps("0"))
        .unwrap()
        .lost_cost_basis());
    assert!(!before
        .apply_adjustment(
            AdjustmentTarget::Available,
            AdjustmentAmount::Absolute(ps("0"))
        )
        .unwrap()
        .lost_cost_basis());
    let held = before.hold_allow_negative(ps("1")).unwrap();
    assert!(held.lost_cost_basis());
    assert!(held.release(ps("1")).unwrap().lost_cost_basis());
    assert!(!held.apply_fill_outflow(ps("1")).unwrap().lost_cost_basis());
}

#[test]
fn plain_cancel_does_not_reassert_stored_account_halt_or_currency_mismatch() {
    let mut unexpected_blocks = Vec::new();
    for (currency, stored_halt, reason) in [
        ("USD", true, "account pnl calculation halted"),
        ("EUR", false, "pnl barrier currency mismatch"),
    ] {
        let mut configured = settings(0);
        configured
            .set_pnl_account_barriers([SpotFundsPnlBoundsAccountBarrier {
                account_id: account(ACCOUNT),
                barrier: SpotFundsPnlBoundsBarrier {
                    currency: asset(currency),
                    lower_bound: Some(pnl_value("-10")),
                    upper_bound: None,
                    mode: crate::pretrade::RuleMode::Reject,
                },
            }])
            .unwrap();
        let policy = build_policy_from_settings(configured, None);
        if stored_halt {
            policy.halt_account_pnl(account(ACCOUNT), crate::PnlHaltReason::MissingFx);
        }
        let mut probe = report("ETH", "USD", Side::Buy, "0", "1");
        probe.last_trade = None;
        probe.fee = Some(money_fee("1", "USD"));
        let live = run_report_with_currency(&policy, &probe, asset("USD"));
        assert_eq!(live.account_blocks.len(), 1, "{currency}");
        assert_eq!(live.account_blocks[0].reason, reason, "{currency}");
        assert_eq!(
            holdings_of(&policy, account(ACCOUNT), &asset("USD"))
                .unwrap()
                .available(),
            ps("-1")
        );
        if stored_halt {
            assert_eq!(
                account_pnl_state_of(&policy, account(ACCOUNT)),
                Some(crate::PnlState::Halted(crate::PnlHaltReason::MissingFx))
            );
        } else {
            assert_eq!(live.account_pnls.len(), 1);
            assert_eq!(
                live.account_pnls[0].result.as_ref().unwrap().delta,
                pnl_value("-1")
            );
        }
        let mut execution = report("ETH", "USD", Side::Buy, "0", "1");
        execution.last_trade = None;
        seed_with_avg(&policy, account(ACCOUNT), asset("USD"), "1", px("1"));
        let mut holds = Mutations::new();
        let mut adjustment = adj(asset("USD"), None);
        adjustment.held = Some(AdjustmentAmount::Absolute(ps("1")));
        run_adjustment_result(&policy, account(ACCOUNT), &adjustment, &mut holds).unwrap();
        assert!(!holds.commit_all().failed());
        execution.is_final = true;
        execution.reserved_amount_before = TradeAmount::Quantity(qty("1"));
        let result = run_report_with_currency(&policy, &execution, asset("USD"));
        if !result.account_blocks.is_empty() {
            unexpected_blocks.push((currency, result.account_blocks));
        }
        assert!(result.account_pnls.is_empty(), "{currency}");
        assert!(
            result
                .account_adjustments
                .iter()
                .all(|outcome| outcome.entry.realized_pnl.is_none()
                    && outcome.entry.average_entry_price.is_none()),
            "{currency}"
        );
    }
    assert!(unexpected_blocks.is_empty(), "{unexpected_blocks:?}");
}

#[test]
fn older_position_halt_is_not_republished_by_a_fee() {
    let policy = fixture(false);
    seed(&policy, account(ACCOUNT), asset("ETH"), "1");
    let mut mutations = Mutations::new();
    run_adjustment_result(
        &policy,
        account(ACCOUNT),
        &adj_with_pnl_state(
            asset("ETH"),
            crate::PnlState::Halted(crate::PnlHaltReason::MissingInitialPnl),
        ),
        &mut mutations,
    )
    .unwrap();
    assert!(!mutations.commit_all().failed());
    let mut execution = report("ETH", "USD", Side::Buy, "0", "1");
    execution.last_trade = None;
    execution.fee = Some(money_fee("1", "BTC"));
    let result = run_report_with_currency(&policy, &execution, asset("USD"));
    let eth = holdings_of(&policy, account(ACCOUNT), &asset("ETH")).unwrap();
    assert_eq!(
        eth.realized_pnl_halt_reason(),
        Some(crate::PnlHaltReason::MissingInitialPnl)
    );
    assert!(result
        .account_adjustments
        .iter()
        .filter(|o| o.entry.asset == asset("ETH"))
        .all(|o| o.entry.realized_pnl.is_none()));
    assert_eq!(
        result.account_pnls[0].result,
        Err(crate::PnlHaltReason::MissingFx)
    );
}

#[test]
fn covering_with_a_rebate_realizes_only_the_net_credit() {
    let policy = fixture(true);
    let market = &policy.market_orders.as_ref().unwrap().market_data;
    for (base, rate) in [("BTC", "60000"), ("ETH", "3000")] {
        market
            .push(
                market.resolve(&instr(base, "USD")).unwrap(),
                Quote::new().with_mark(px(rate)),
                Duration::ZERO,
            )
            .unwrap();
    }
    let mut mutations = Mutations::new();
    let mut adjustment = proceeds_adj(
        all_fields_adj(
            asset("ETH"),
            Some(AdjustmentAmount::Absolute(ps("-200"))),
            None,
            None,
        ),
        "BTC",
        AdjustmentAmount::Absolute(ps("10")),
    );
    seed_proceeds_cost(&policy, &mut adjustment);

    run_proceeds_adjustment(&policy, account(ACCOUNT), &adjustment, &mut mutations).unwrap();
    assert!(!mutations.commit_all().failed());
    seed_with_avg(&policy, account(ACCOUNT), asset("ETH"), "-200", px("3000"));
    seed_with_avg(
        &policy,
        account(ACCOUNT),
        asset("BTC"),
        "-0.001",
        px("50000"),
    );
    let mut execution = report("ETH", "BTC", Side::Buy, "200", "0.05");
    execution.fee = Some(money_fee("-0.002", "BTC"));
    let result = run_report_with_currency(&policy, &execution, asset("USD"));
    assert!(result.account_blocks.is_empty());
    let btc = holdings_of(&policy, account(ACCOUNT), &asset("BTC")).unwrap();
    assert_eq!(btc.available(), ps("0.001"));
    assert_eq!(btc.avg_entry_price(), Some(px("60000")));
    assert_eq!(btc.realized_pnl(), Some(pnl_value("-10")));
    // ETH breaks even; rebate expense is +120; BTC closes at -10.
    assert_eq!(
        account_pnl_of(&policy, account(ACCOUNT)),
        Some(pnl_value("110"))
    );
}

#[test]
fn payment_loss_blocks_but_a_provisional_net_loss_does_not() {
    for release in [false, true] {
        let policy = fixture(true);
        seed_with_avg(&policy, account(ACCOUNT), asset("BTC"), "2", px("120"));
        seed_with_avg(&policy, account(ACCOUNT), asset("ETH"), "-1", px("100"));
        if release {
            seed_bucket(&policy, "BTC", "1");
            seed_with_avg(&policy, account(ACCOUNT), asset("ETH"), "-1", px("100"));
        }
        policy
            .settings
            .update::<std::convert::Infallible>(|settings| {
                settings
                    .set_pnl_global_barriers([SpotFundsPnlBoundsBarrier {
                        currency: asset("USD"),
                        lower_bound: Some(pnl_value("-10")),
                        upper_bound: None,
                        mode: crate::pretrade::RuleMode::Reject,
                    }])
                    .unwrap();
                Ok(())
            })
            .unwrap();
        let result = run_report_with_currency(
            &policy,
            &report("ETH", "BTC", Side::Buy, "1", "1"),
            asset("USD"),
        );
        assert_eq!(result.account_blocks.is_empty(), release);
        assert_eq!(result.account_pnls.len(), 1);
        assert_eq!(
            account_pnl_of(&policy, account(ACCOUNT)),
            Some(pnl_value(if release { "0" } else { "-20" }))
        );
    }
}

#[test]
fn a_flat_settlement_round_trip_closes_at_the_second_rate() {
    let policy = fixture(true);
    let market = &policy.market_orders.as_ref().unwrap().market_data;
    let id = market.resolve(&instr("BTC", "USD")).unwrap();
    market
        .push(id, Quote::new().with_mark(px("50000")), Duration::ZERO)
        .unwrap();
    run_report_with_currency(
        &policy,
        &report("ETH", "BTC", Side::Buy, "1", "0.05"),
        asset("USD"),
    );
    market
        .push(id, Quote::new().with_mark(px("60000")), Duration::ZERO)
        .unwrap();
    let result = run_report_with_currency(
        &policy,
        &report("ETH", "BTC", Side::Sell, "1", "0.05"),
        asset("USD"),
    );
    assert!(result.account_blocks.is_empty());
    // ETH gains 500; the payment short in BTC loses 500.
    assert_eq!(account_pnl_of(&policy, account(ACCOUNT)), Some(Pnl::ZERO));
    assert_eq!(
        holdings_of(&policy, account(ACCOUNT), &asset("BTC"))
            .unwrap()
            .avg_entry_price(),
        None
    );
}

#[test]
fn multi_currency_bucket_and_fee_net_before_realization() {
    let policy = fixture(true);
    let market = &policy.market_orders.as_ref().unwrap().market_data;
    market
        .push(
            market.resolve(&instr("BTC", "USD")).unwrap(),
            Quote::new().with_mark(px("60000")),
            Duration::ZERO,
        )
        .unwrap();
    seed_with_avg(&policy, account(ACCOUNT), asset("BTC"), "1", px("70000"));
    for (cash, amount, price) in [("USD", "999", "3000"), ("BTC", "1", "0.05")] {
        run_report_with_currency(
            &policy,
            &report("ETH", cash, Side::Sell, amount, price),
            asset("USD"),
        );
    }
    let mut execution = report("ETH", "USD", Side::Buy, "1000", "2997");
    execution.fee = Some(money_fee("0.05", "BTC"));
    let result = run_report_with_currency(&policy, &execution, asset("USD"));
    assert!(result.account_blocks.is_empty());
    assert_eq!(account_pnl_of(&policy, account(ACCOUNT)), Some(Pnl::ZERO));
    let btc = holdings_of(&policy, account(ACCOUNT), &asset("BTC")).unwrap();
    assert_eq!(btc.available(), ps("1"));
    assert_eq!(btc.avg_entry_price(), Some(px("70000")));
}

proptest! {
    #![proptest_config(crate::pretrade::policies::proptest_config::config(128))]
    #[test]
    fn report_contributions_match_an_independent_net_movement_model(
        initial in -100i64..101,
        payment in -150i64..151,
        fee in -10i64..11,
        initial_scale in 0u32..5,
        payment_scale in 0u32..5,
        fee_scale in 0u32..5,
    ) {
        prop_assume!(initial != 0 && payment != 0);
        let initial = rust_decimal::Decimal::new(initial, initial_scale);
        let payment = rust_decimal::Decimal::new(payment, payment_scale);
        let fee = rust_decimal::Decimal::new(fee, fee_scale);
        for fee in [fee, payment] {
            let zero = rust_decimal::Decimal::ZERO;
            let hundred = rust_decimal::Decimal::from(100);
            let thirty = rust_decimal::Decimal::from(30);
            let policy = fixture(true);
            seed_with_avg(&policy, account(ACCOUNT), asset("BTC"), &initial.to_string(), px("70"));
            seed_with_avg(&policy, account(ACCOUNT), asset("ETH"), "10000", px("100"));
            let mut execution = report("ETH", "BTC", if payment < zero { Side::Buy } else { Side::Sell },
                &payment.abs().to_string(), "1");
            execution.fee = Some(money_fee(&fee.to_string(), "BTC"));
            let result = run_report_with_currency(&policy, &execution, asset("USD"));
            prop_assert!(result.account_blocks.is_empty());
            prop_assert!(result.account_pnls.len() <= 1);
            for outcome in &result.account_adjustments {
                let slot = holdings_of(&policy, account(ACCOUNT), &outcome.entry.asset).unwrap();
                prop_assert_eq!(outcome.entry.average_entry_price, slot.avg_entry_price());
            }
            let movement = payment - fee;
            let closing = if initial.is_sign_negative() != movement.is_sign_negative() {
                initial.abs().min(movement.abs()) * if initial.is_sign_negative() { -rust_decimal::Decimal::ONE } else { rust_decimal::Decimal::ONE }
            } else { zero };
            let expected = thirty * closing - hundred * fee;
            let booked = result.account_pnls.iter().map(|o| o.result.unwrap().delta.to_decimal())
                .sum::<rust_decimal::Decimal>();
            prop_assert_eq!(booked, expected);
            let btc = holdings_of(&policy, account(ACCOUNT), &asset("BTC")).unwrap();
            prop_assert!(
                result.account_adjustments.iter().any(|outcome| outcome.entry.asset == asset("BTC")),
                "BTC moved but its position entry is absent"
            );
            let owned = initial + movement;
            prop_assert_eq!(btc.available(), ps(&owned.to_string()));
            prop_assert_eq!(btc.avg_entry_price().is_some(), owned != zero);
            prop_assert!(!btc.lost_cost_basis());
            let unrealized = btc.avg_entry_price().map(|average|
                (rust_decimal::Decimal::from(100) - average.to_decimal()) * owned)
                .unwrap_or(rust_decimal::Decimal::ZERO);
            // The stored weighted average rounds to Decimal's finite precision.
            let conserved = btc.realized_pnl().unwrap().to_decimal()
                + unrealized;
            prop_assert!((conserved - thirty * initial).abs()
                <= rust_decimal::Decimal::new(1, 20));
        }
    }
}

#[test]
fn a_movement_position_enters_unrealized_axes_and_prevents_retirement() {
    let policy = fixture(true);
    seed_with_avg(&policy, account(ACCOUNT), asset("ETH"), "1", px("100"));
    run_report_with_currency(
        &policy,
        &report("ETH", "BTC", Side::Sell, "1", "1"),
        asset("USD"),
    );
    let market = &policy.market_orders.as_ref().unwrap().market_data;
    market
        .push(
            market.resolve(&instr("BTC", "USD")).unwrap(),
            Quote::new().with_mark(px("90")),
            Duration::ZERO,
        )
        .unwrap();
    let mut configured = settings(0);
    configured
        .set_pnl_axis_global_barriers(
            super::super::SpotFundsPnlBoundsAxis::PositionUnrealized,
            [SpotFundsPnlBoundsBarrier {
                currency: asset("USD"),
                lower_bound: Some(pnl_value("-5")),
                upper_bound: None,
                mode: crate::pretrade::RuleMode::Reject,
            }],
        )
        .unwrap();
    let block = policy.pnl_axis_block(
        &configured,
        account(ACCOUNT),
        None,
        Some(&asset("USD")),
        true,
    );
    assert!(block.is_some());
    run_report_with_currency(
        &policy,
        &report("ETH", "BTC", Side::Buy, "1", "1"),
        asset("USD"),
    );
    let btc = holdings_of(&policy, account(ACCOUNT), &asset("BTC")).unwrap();
    assert_eq!(btc.available(), PositionSize::ZERO);
    assert_eq!(btc.realized_pnl(), Some(pnl_value("-10")));
    policy.holdings.with_mut(
        (account(ACCOUNT), asset("ETH")),
        Holdings::zero,
        |slot, _| *slot = Holdings::zero(),
    );
    policy.set_account_pnl_state(account(ACCOUNT), crate::PnlState::Value(pnl_value("0")));
    let mut mutations = Mutations::new();
    assert_eq!(
        policy.retire_account_state(account(ACCOUNT), &mut mutations),
        Err(crate::AccountRetirementRefusal::NonZeroState)
    );
    run_adjustment_result(
        &policy,
        account(ACCOUNT),
        &adj_with_pnl_state(asset("BTC"), crate::PnlState::Value(pnl_value("0"))),
        &mut mutations,
    )
    .unwrap();
    assert!(!mutations.commit_all().failed());
    let mut mutations = Mutations::new();
    assert!(policy
        .retire_account_state(account(ACCOUNT), &mut mutations)
        .is_ok());
    assert!(!mutations.commit_all().failed());
}

#[test]
fn credit_overflow_survives_rollback_of_a_provisional_pnl_block() {
    let policy = fixture(true);
    let market = &policy.market_orders.as_ref().unwrap().market_data;
    let id = market.register(instr("AAA", "USD")).unwrap();
    market
        .push(id, Quote::new().with_mark(px("1")), Duration::ZERO)
        .unwrap();
    seed_bucket(&policy, "AAA", "100");
    seed_with_avg(&policy, account(ACCOUNT), asset("ETH"), "-1", px("1"));
    seed(
        &policy,
        account(ACCOUNT),
        asset("AAA"),
        "79228162514264337593543950335",
    );
    policy
        .settings
        .update::<std::convert::Infallible>(|settings| {
            settings
                .set_pnl_global_barriers([SpotFundsPnlBoundsBarrier {
                    currency: asset("USD"),
                    lower_bound: Some(pnl_value("-1")),
                    upper_bound: None,
                    mode: crate::pretrade::RuleMode::Reject,
                }])
                .unwrap();
            Ok(())
        })
        .unwrap();
    let entered = Arc::new(std::sync::Barrier::new(2));
    let release = Arc::new(std::sync::Barrier::new(2));
    let engine = Arc::new(
        crate::Engine::builder::<TestOrder, TestReport, AccountPnlAdjustment>()
            .full_sync()
            .pre_trade(policy)
            .pre_trade(BlockingAdjustmentRejectPolicy {
                entered: Arc::clone(&entered),
                release: Arc::clone(&release),
            })
            .build()
            .unwrap(),
    );
    engine
        .accounts()
        .set_currency(account(ACCOUNT), asset("USD"));
    let adjustment = {
        let engine = Arc::clone(&engine);
        std::thread::spawn(move || {
            engine.apply_account_adjustment(
                account(ACCOUNT),
                &[account_pnl_adjustment(crate::PnlState::Value(pnl_value(
                    "-10",
                )))],
            )
        })
    };
    entered.wait();
    let result = engine.apply_execution_report(&report("ETH", "USD", Side::Buy, "1", "1"));
    // Release before assertions so a failed assertion cannot strand the worker.
    release.wait();
    adjustment.join().unwrap().unwrap_err();
    assert_eq!(result.account_blocks.len(), 2);
    assert_eq!(
        result.account_blocks[0].code,
        RejectCode::ArithmeticOverflow
    );
    assert_eq!(
        result.account_blocks[1].code,
        RejectCode::PnlKillSwitchTriggered
    );
    let block = engine
        .inner
        .blocked_accounts
        .account_block(account(ACCOUNT))
        .unwrap();
    assert_eq!(block.code, RejectCode::ArithmeticOverflow);
    assert_eq!(block.provenance(), None);
}

#[test]
fn credit_smaller_equal_or_larger_than_payment_uses_the_net_quantity() {
    for (payment, ending, average, realized) in [
        ("0.5", "1", Some("85"), Some("0")),
        ("1", "0.5", Some("70"), Some("0")),
        ("1.5", "0", None, Some("15")),
    ] {
        let policy = fixture(true);
        seed_bucket(&policy, "BTC", "1");
        seed_with_avg(
            &policy,
            account(ACCOUNT),
            asset("ETH"),
            "-1",
            px(&ps(payment)
                .to_decimal()
                .checked_mul(rust_decimal::Decimal::from(100))
                .unwrap()
                .to_string()),
        );
        seed_with_avg(&policy, account(ACCOUNT), asset("BTC"), "0.5", px("70"));
        let result = run_report_with_currency(
            &policy,
            &report("ETH", "BTC", Side::Buy, "1", payment),
            asset("USD"),
        );
        assert!(result.account_blocks.is_empty());
        let btc = holdings_of(&policy, account(ACCOUNT), &asset("BTC")).unwrap();
        assert_eq!(btc.available(), ps(ending));
        assert_eq!(btc.avg_entry_price(), average.map(px));
        assert_eq!(btc.realized_pnl(), realized.map(pnl_value));
    }
}

#[test]
fn fee_in_released_currency_nets_on_buy_and_settlement_covering_sale() {
    for sale in [false, true] {
        let policy = fixture(true);
        seed_bucket(&policy, "BTC", "1");
        seed_with_avg(&policy, account(ACCOUNT), asset("BTC"), "1", px("70"));
        seed_with_avg(&policy, account(ACCOUNT), asset("ETH"), "-1", px("1"));
        seed_with_avg(&policy, account(ACCOUNT), asset("XRP"), "1", px("1"));
        let before = holdings_of(&policy, account(ACCOUNT), &asset("BTC"));
        let mut execution = if sale {
            report("XRP", "ETH", Side::Sell, "1", "1")
        } else {
            report("ETH", "USD", Side::Buy, "1", "1")
        };
        execution.fee = Some(money_fee("1", "BTC"));
        let result = run_report_with_currency(&policy, &execution, asset("USD"));
        assert!(result.account_blocks.is_empty());
        assert_eq!(
            holdings_of(&policy, account(ACCOUNT), &asset("BTC")),
            before
        );
        assert_eq!(
            account_pnl_of(&policy, account(ACCOUNT)),
            Some(pnl_value("-100"))
        );
    }
}

#[test]
fn an_own_trade_separates_settlement_and_fee_movements() {
    let policy = fixture(true);
    let mut execution = report("BTC", "BTC", Side::Buy, "1", "2");
    execution.fee = Some(money_fee("0.5", "BTC"));
    let result = run_report_with_currency(&policy, &execution, asset("USD"));
    assert!(result.account_blocks.is_empty());
    let btc = holdings_of(&policy, account(ACCOUNT), &asset("BTC")).unwrap();
    assert_eq!(btc.available(), ps("-1.5"));
    assert_eq!(btc.avg_entry_price(), Some(px("100")));
    // Settlement opens at 100; the own buy closes one at 200; fee costs 50.
    assert_eq!(btc.realized_pnl(), Some(pnl_value("-150")));
    assert_eq!(
        account_pnl_of(&policy, account(ACCOUNT)),
        Some(pnl_value("-150"))
    );
}

#[test]
fn a_break_even_cover_restores_a_lost_basis_without_halting_the_account() {
    let policy = fixture(true);
    seed_bucket(&policy, "BTC", "1");
    seed_with_avg(&policy, account(ACCOUNT), asset("ETH"), "-1", px("100"));
    seed(&policy, account(ACCOUNT), asset("BTC"), "1");
    let mut mutations = Mutations::new();
    run_adjustment_result(
        &policy,
        account(ACCOUNT),
        &adj_with_pnl_state(
            asset("BTC"),
            crate::PnlState::Halted(crate::PnlHaltReason::MissingInitialPnl),
        ),
        &mut mutations,
    )
    .unwrap();
    assert!(!mutations.commit_all().failed());
    let before = holdings_of(&policy, account(ACCOUNT), &asset("BTC"));
    assert!(before.unwrap().lost_cost_basis());
    let result = run_report_with_currency(
        &policy,
        &report("ETH", "BTC", Side::Buy, "1", "1"),
        asset("USD"),
    );
    assert!(result.account_blocks.is_empty());
    assert_eq!(
        holdings_of(&policy, account(ACCOUNT), &asset("BTC")),
        before
    );
    assert_eq!(account_pnl_of(&policy, account(ACCOUNT)), Some(Pnl::ZERO));
}

#[test]
fn adjustment_preserves_lost_basis_across_a_flat_intermediate_state() {
    let policy = fixture(false);
    seed(&policy, account(ACCOUNT), asset("BTC"), "1");
    let mut mutations = Mutations::new();
    run_adjustment_result(
        &policy,
        account(ACCOUNT),
        &adj_with_pnl_state(
            asset("BTC"),
            crate::PnlState::Halted(crate::PnlHaltReason::MissingInitialPnl),
        ),
        &mut mutations,
    )
    .unwrap();
    assert!(!mutations.commit_all().failed());
    let mut mutations = Mutations::new();
    run_adjustment_result(
        &policy,
        account(ACCOUNT),
        &all_fields_adj(
            asset("BTC"),
            Some(AdjustmentAmount::Absolute(ps("0"))),
            Some(AdjustmentAmount::Absolute(ps("1"))),
            None,
        ),
        &mut mutations,
    )
    .unwrap();
    let moved = holdings_of(&policy, account(ACCOUNT), &asset("BTC")).unwrap();
    assert!(moved.lost_cost_basis());
    assert!(!mutations.rollback_all().failure().failed());
    let restored = holdings_of(&policy, account(ACCOUNT), &asset("BTC")).unwrap();
    assert!(restored.lost_cost_basis());
    assert_eq!(restored.available(), ps("1"));
}

#[test]
fn deposit_topups_and_fee_halts_do_not_turn_payments_into_positions() {
    for topup in [false, true] {
        let policy = fixture(false);
        seed(&policy, account(ACCOUNT), asset("BTC"), "20");
        policy
            .settings
            .update::<std::convert::Infallible>(|settings| {
                settings
                    .set_pnl_global_barriers([SpotFundsPnlBoundsBarrier {
                        currency: asset("USD"),
                        lower_bound: Some(pnl_value("-1")),
                        upper_bound: None,
                        mode: RuleMode::Reject,
                    }])
                    .unwrap();
                Ok(())
            })
            .unwrap();
        if topup {
            seed(&policy, account(ACCOUNT), asset("USDT"), "1000");
            run_report_with_currency(
                &policy,
                &report("BTC", "USDT", Side::Buy, "1", "100"),
                asset("USD"),
            );
        } else {
            let mut execution = report("ETH", "USD", Side::Buy, "0", "1");
            execution.fee = Some(money_fee("1", "BTC"));
            run_report_with_currency(&policy, &execution, asset("USD"));
        }
        let slot = holdings_of(&policy, account(ACCOUNT), &asset("BTC")).unwrap();
        assert!(!slot.lost_cost_basis());
        assert_eq!(
            slot.realized_pnl_halt_reason(),
            topup.then_some(crate::PnlHaltReason::MissingFx)
        );
        policy.set_account_pnl_state(account(ACCOUNT), crate::PnlState::Value(pnl_value("0")));
        let result = run_report_with_currency(
            &policy,
            &report("ETH", "BTC", Side::Buy, "1", "1"),
            asset("USD"),
        );
        assert!(result.account_pnls.is_empty());
        assert!(result.account_blocks.is_empty());
        assert!(!holdings_of(&policy, account(ACCOUNT), &asset("BTC"))
            .unwrap()
            .lost_cost_basis());
    }
}

#[test]
fn crossing_a_deposit_in_one_or_two_fills_opens_the_same_basis() {
    let mut endings = Vec::new();
    for payments in [vec!["3"], vec!["1", "2"]] {
        let policy = fixture(true);
        seed(&policy, account(ACCOUNT), asset("BTC"), "2");
        for quantity in payments {
            let result = run_report_with_currency(
                &policy,
                &report("ETH", "BTC", Side::Buy, quantity, "1"),
                asset("USD"),
            );
            assert!(result.account_blocks.is_empty());
            assert!(result.account_pnls.is_empty());
        }
        let slot = holdings_of(&policy, account(ACCOUNT), &asset("BTC")).unwrap();
        assert_eq!(slot.available(), ps("-1"));
        assert_eq!(slot.avg_entry_price(), Some(px("100")));
        endings.push(slot);
    }
    assert_eq!(endings[0], endings[1]);
}

#[test]
fn chained_credits_book_each_positions_pnl() {
    let policy = fixture(true);
    let market = &policy.market_orders.as_ref().unwrap().market_data;
    let id = market.register(instr("EUR", "USD")).unwrap();
    market
        .push(id, Quote::new().with_mark(px("2")), Duration::ZERO)
        .unwrap();
    for (code, size, average, currency, proceeds, basis) in [
        ("BTC", "-1", "70", "ETH", "2", "1"),
        ("ETH", "-2", "1", "EUR", "3", "4"),
        ("EUR", "-3", "1", "BTC", "1", "90"),
    ] {
        seed_with_avg(&policy, account(ACCOUNT), asset(code), size, px(average));
        let mut adjustment = proceeds_adj(
            all_fields_adj(asset(code), None, None, None),
            currency,
            AdjustmentAmount::Absolute(ps(proceeds)),
        );
        adjustment.short_proceeds.cost_basis =
            Some(crate::param::CashFlow::new(ps(basis).to_decimal()));

        let mut mutations = Mutations::new();
        run_proceeds_adjustment(&policy, account(ACCOUNT), &adjustment, &mut mutations).unwrap();
        assert!(!mutations.commit_all().failed());
    }
    let result = run_report_with_currency(
        &policy,
        &report("BTC", "USD", Side::Buy, "1", "0"),
        asset("USD"),
    );
    assert!(result.account_blocks.is_empty());
    assert_eq!(
        result.account_pnls[0].result.unwrap().delta,
        pnl_value("80")
    );
    assert_eq!(
        holdings_of(&policy, account(ACCOUNT), &asset("EUR"))
            .unwrap()
            .realized_pnl(),
        Some(pnl_value("7"))
    );
    for (code, expected) in [("BTC", "71"), ("ETH", "2")] {
        assert_eq!(
            holdings_of(&policy, account(ACCOUNT), &asset(code))
                .unwrap()
                .realized_pnl(),
            Some(pnl_value(expected))
        );
    }
    assert_eq!(
        holdings_of(&policy, account(ACCOUNT), &asset("BTC"))
            .unwrap()
            .avg_entry_price(),
        Some(px("100"))
    );
}

#[test]
fn settlement_contribution_survives_a_later_quantity_overflow() {
    let policy = fixture(true);
    seed_with_avg(&policy, account(ACCOUNT), asset("BTC"), "2", px("70"));
    seed_with_avg(
        &policy,
        account(ACCOUNT),
        asset("ETH"),
        "79228162514264337593543950335",
        px("100"),
    );
    let result = run_report_with_currency(
        &policy,
        &report("ETH", "BTC", Side::Buy, "1", "1"),
        asset("USD"),
    );
    assert_eq!(
        result.account_blocks[0].code,
        RejectCode::ArithmeticOverflow
    );
    assert_eq!(
        result.account_pnls[0].result.unwrap().delta,
        pnl_value("30")
    );
    assert_eq!(
        holdings_of(&policy, account(ACCOUNT), &asset("BTC"))
            .unwrap()
            .available(),
        ps("1")
    );
}

#[test]
fn lost_basis_rollback_ignores_incoming_and_reservation_transfers() {
    for incoming in [true, false] {
        let policy = fixture(false);
        let lost = Holdings::new(ps("2"), ps("0")).force_set_realized_pnl_state(
            crate::pretrade::holdings::PositionPnlState::Halted(PnlHaltReason::MissingInitialPnl),
        );
        policy.holdings.with_mut(
            (account(ACCOUNT), asset("BTC")),
            Holdings::zero,
            |slot, _| *slot = lost,
        );
        let mut mutations = Mutations::new();
        run_adjustment_result(
            &policy,
            account(ACCOUNT),
            &adj_with_pnl_state(
                asset("BTC"),
                crate::PnlState::Halted(PnlHaltReason::MissingCostBasis),
            ),
            &mut mutations,
        )
        .unwrap();
        policy.holdings.with_mut(
            (account(ACCOUNT), asset("BTC")),
            Holdings::zero,
            |slot, _| {
                *slot = if incoming {
                    slot.reserve_incoming(ps("1")).unwrap()
                } else {
                    slot.hold_allow_negative(ps("1")).unwrap()
                };
            },
        );
        assert!(!mutations.rollback_all().failure().failed());
        let end = policy
            .holdings
            .with(&(account(ACCOUNT), asset("BTC")), |h| *h)
            .unwrap();
        assert!(end.lost_cost_basis(), "incoming={incoming}");
        assert_eq!(end.available().checked_add(end.held()).unwrap(), ps("2"));
        assert_eq!(end.incoming(), if incoming { ps("1") } else { ps("0") });
        assert_eq!(end.held(), if incoming { ps("0") } else { ps("1") });
    }
}

#[test]
fn movement_entries_publish_their_own_pnl_and_average() {
    let mut mismatches = Vec::new();
    for source in ["trade", "settlement", "fee", "credit"] {
        for (change, quantity) in [
            ("reduction", "1"),
            ("increase", "1"),
            ("close", "2"),
            ("reversal", "3"),
        ] {
            for quoted in [true, false] {
                let policy = fixture(quoted);
                let initial = if (source == "credit") != (change == "increase") {
                    "-2"
                } else {
                    "2"
                };
                seed_with_avg(&policy, account(ACCOUNT), asset("BTC"), initial, px("70"));
                if quoted && source == "trade" {
                    let market = &policy.market_orders.as_ref().unwrap().market_data;
                    let id = market.register(instr("EUR", "USD")).unwrap();
                    market
                        .push(id, Quote::new().with_mark(px("1")), Duration::ZERO)
                        .unwrap();
                }
                let mut execution = make_report(
                    account(ACCOUNT),
                    instr("ETH", "USD"),
                    Side::Buy,
                    None,
                    TradeAmount::Quantity(qty("0")),
                    false,
                    None,
                );
                match source {
                    "trade" => execution = report("BTC", "EUR", Side::Sell, quantity, "100"),
                    "settlement" => {
                        execution = fill_with_fee(
                            account(ACCOUNT),
                            instr("ETH", "BTC"),
                            Side::Buy,
                            quantity,
                            "1",
                            money_fee("0", "USD"),
                        );
                    }
                    "fee" => execution.fee = Some(money_fee(quantity, "BTC")),
                    "credit" => {
                        let mut adjustment = proceeds_adj(
                            all_fields_adj(
                                asset("ETH"),
                                Some(AdjustmentAmount::Absolute(ps("-1"))),
                                None,
                                None,
                            ),
                            "BTC",
                            AdjustmentAmount::Absolute(ps(quantity)),
                        );
                        seed_proceeds_cost(&policy, &mut adjustment);

                        let mut mutations = Mutations::new();
                        run_proceeds_adjustment(
                            &policy,
                            account(ACCOUNT),
                            &adjustment,
                            &mut mutations,
                        )
                        .unwrap();
                        assert!(!mutations.commit_all().failed());
                        execution.fee = Some(money_fee("-1", "ETH"));
                    }
                    _ => unreachable!(),
                }
                let result = run_report_with_currency(&policy, &execution, asset("USD"));
                let entry = &result
                    .account_adjustments
                    .iter()
                    .find(|o| o.entry.asset == asset("BTC"))
                    .unwrap()
                    .entry;
                if quoted && change == "reduction" {
                    let expected = if source == "credit" { "-30" } else { "30" };
                    assert_eq!(
                        entry.realized_pnl,
                        Some(Ok(PnlOutcomeAmount {
                            delta: pnl_value(expected),
                            absolute: pnl_value(expected)
                        })),
                        "{source}"
                    );
                    assert_eq!(entry.average_entry_price, Some(px("70")), "{source}");
                } else if !quoted {
                    assert_eq!(
                        entry.realized_pnl,
                        Some(Err(PnlHaltReason::MissingFx)),
                        "{source}"
                    );
                }
                let slot = holdings_of(&policy, account(ACCOUNT), &asset("BTC")).unwrap();
                if entry.average_entry_price != slot.avg_entry_price() {
                    mismatches.push((
                        source,
                        change,
                        quoted,
                        entry.average_entry_price,
                        slot.avg_entry_price(),
                    ));
                }
            }
        }
    }
    assert!(
        mismatches.is_empty(),
        "published averages differ from slots: {mismatches:?}"
    );
}

#[test]
fn a_fee_only_report_and_a_plain_cancel_publish_no_underlying_average() {
    for (fee, quoted) in [(true, false), (true, true), (false, true)] {
        let policy = fixture(quoted);
        seed_with_avg(&policy, account(ACCOUNT), asset("ETH"), "2", px("70"));
        let execution = if fee {
            fee_only_report(
                account(ACCOUNT),
                instr("ETH", "USD"),
                Side::Sell,
                "0",
                false,
                money_fee("1", if quoted { "USD" } else { "BTC" }),
            )
        } else {
            let order = make_order(
                account(ACCOUNT),
                instr("ETH", "USD"),
                Side::Sell,
                TradeAmount::Quantity(qty("1")),
                Some(px("100")),
            );
            let mut mutations = Mutations::new();
            pre_trade_check(&policy, &order, &mut mutations).unwrap();
            assert!(!mutations.commit_all().failed());
            make_report(
                account(ACCOUNT),
                instr("ETH", "USD"),
                Side::Sell,
                None,
                TradeAmount::Quantity(qty("1")),
                true,
                Some(PreTradeLock::from_entries([(
                    DEFAULT_POLICY_GROUP_ID,
                    px("100"),
                )])),
            )
        };
        let result = run_report_with_currency(&policy, &execution, asset("USD"));
        assert!(result.account_blocks.is_empty());
        let entry = &result
            .account_adjustments
            .iter()
            .find(|o| o.entry.asset == asset("ETH"))
            .unwrap()
            .entry;
        assert_eq!(entry.average_entry_price, None);
        assert_eq!(entry.realized_pnl.is_some(), fee);
        if !quoted {
            assert_eq!(entry.realized_pnl, Some(Err(PnlHaltReason::MissingFx)));
        }
        let slot = holdings_of(&policy, account(ACCOUNT), &asset("ETH")).unwrap();
        assert_eq!(slot.avg_entry_price(), Some(px("70")));
    }
}

#[test]
fn rollback_keeps_a_position_tracked_after_a_foreign_write() {
    for incoming in [true, false] {
        let policy = fixture(false);
        seed_with_avg(&policy, account(ACCOUNT), asset("BTC"), "1", px("70"));
        let mut mutations = Mutations::new();
        run_adjustment_result(
            &policy,
            account(ACCOUNT),
            &adj_with_pnl_state(
                asset("BTC"),
                crate::PnlState::Halted(PnlHaltReason::MissingFx),
            ),
            &mut mutations,
        )
        .unwrap();
        policy.holdings.with_mut(
            (account(ACCOUNT), asset("BTC")),
            Holdings::zero,
            |slot, _| {
                *slot = if incoming {
                    slot.reserve_incoming(ps("1")).unwrap()
                } else {
                    slot.hold_allow_negative(ps("1")).unwrap()
                };
            },
        );
        assert!(!mutations.rollback_all().failure().failed());
        let end = holdings_of(&policy, account(ACCOUNT), &asset("BTC")).unwrap();
        assert_eq!(end.avg_entry_price(), None);
        assert!(end.lost_cost_basis(), "incoming={incoming}");
    }
}

#[test]
fn rollback_keeps_a_lost_basis_after_a_fee_changes_the_flat_slot() {
    let policy = fixture(false);
    seed(&policy, account(ACCOUNT), asset("BTC"), "2");
    let mut mutations = Mutations::new();
    run_adjustment_result(
        &policy,
        account(ACCOUNT),
        &adj_with_pnl_state(
            asset("BTC"),
            crate::PnlState::Halted(PnlHaltReason::MissingInitialPnl),
        ),
        &mut mutations,
    )
    .unwrap();
    assert!(!mutations.commit_all().failed());
    let mut mutations = Mutations::new();
    run_adjustment_result(
        &policy,
        account(ACCOUNT),
        &adj_with_pnl_state(asset("BTC"), crate::PnlState::Value(Pnl::ZERO)),
        &mut mutations,
    )
    .unwrap();
    assert!(!mutations.commit_all().failed());
    let mut mutations = Mutations::new();
    run_adjustment_result(
        &policy,
        account(ACCOUNT),
        &all_fields_adj(
            asset("BTC"),
            Some(AdjustmentAmount::Absolute(ps("0"))),
            None,
            None,
        ),
        &mut mutations,
    )
    .unwrap();
    let execution = fee_only_report(
        account(ACCOUNT),
        instr("BTC", "USD"),
        Side::Buy,
        "0",
        false,
        money_fee("1", "USD"),
    );
    run_report_with_currency(&policy, &execution, asset("USD"));
    assert!(!mutations.rollback_all().failure().failed());
    let end = holdings_of(&policy, account(ACCOUNT), &asset("BTC")).unwrap();
    assert_eq!(end.available(), ps("2"));
    assert!(end.lost_cost_basis());
}

#[test]
fn incoming_rollback_preserves_a_later_cash_classification() {
    let policy = fixture(false);
    seed_with_avg(&policy, account(ACCOUNT), asset("BTC"), "2", px("70"));
    let mut pending = Mutations::new();
    run_adjustment_result(
        &policy,
        account(ACCOUNT),
        &all_fields_adj(
            asset("BTC"),
            None,
            None,
            Some(AdjustmentAmount::Delta(ps("1"))),
        ),
        &mut pending,
    )
    .unwrap();
    let mut committed = Mutations::new();
    run_adjustment_result(
        &policy,
        account(ACCOUNT),
        &adj_with_pnl_state(
            asset("BTC"),
            crate::PnlState::Halted(PnlHaltReason::MissingCostBasis),
        ),
        &mut committed,
    )
    .unwrap();
    assert!(!committed.commit_all().failed());
    assert!(!pending.rollback_all().failure().failed());
    let result = run_report_with_currency(
        &policy,
        &report("ETH", "BTC", Side::Buy, "1", "1"),
        asset("USD"),
    );
    assert!(result.account_pnls.is_empty());
    assert!(!holdings_of(&policy, account(ACCOUNT), &asset("BTC"))
        .unwrap()
        .lost_cost_basis());
}

#[test]
fn halt_rollback_restores_cash_despite_a_foreign_incoming_write() {
    let policy = fixture(false);
    seed(&policy, account(ACCOUNT), asset("BTC"), "2");
    let mut pending = Mutations::new();
    run_adjustment_result(
        &policy,
        account(ACCOUNT),
        &adj_with_pnl_state(
            asset("BTC"),
            crate::PnlState::Halted(PnlHaltReason::MissingInitialPnl),
        ),
        &mut pending,
    )
    .unwrap();
    policy.holdings.with_mut(
        (account(ACCOUNT), asset("BTC")),
        Holdings::zero,
        |slot, _| *slot = slot.reserve_incoming(ps("1")).unwrap(),
    );
    assert!(!pending.rollback_all().failure().failed());
    let end = holdings_of(&policy, account(ACCOUNT), &asset("BTC")).unwrap();
    assert!(!end.lost_cost_basis());
    assert_eq!(end.incoming(), ps("1"));
}

#[test]
fn unapplied_fee_cannot_change_the_trades_halt_reason() {
    let policy = fixture(true);
    seed_with_avg(&policy, account(ACCOUNT), asset("ETH"), "2", px("1"));
    seed(
        &policy,
        account(ACCOUNT),
        asset("BTC"),
        "-79228162514264337593543950335",
    );
    let mut execution = report("ETH", "EUR", Side::Sell, "1", "1");
    execution.fee = Some(money_fee("79228162514264337593543950335", "BTC"));
    let result = run_report_with_currency(&policy, &execution, asset("USD"));
    assert!(!result.account_blocks.is_empty());
    assert_eq!(
        holdings_of(&policy, account(ACCOUNT), &asset("ETH"))
            .unwrap()
            .realized_pnl_halt_reason(),
        Some(PnlHaltReason::MissingFx)
    );
}

fn assert_payment_halts_after_rollback(policy: &TestPolicy, short: bool) {
    assert!(holdings_of(policy, account(ACCOUNT), &asset("BTC"))
        .unwrap()
        .lost_cost_basis());
    let execution = if short {
        report("ETH", "BTC", Side::Buy, "1", "-1")
    } else {
        report("ETH", "BTC", Side::Buy, "1", "1")
    };
    let result = run_report_with_currency(policy, &execution, asset("USD"));
    assert_eq!(result.account_pnls.len(), 1);
    assert_eq!(
        result.account_pnls[0].result,
        Err(PnlHaltReason::MissingCostBasis)
    );
}

#[test]
fn halt_rollback_preserves_a_later_lost_basis_classification() {
    let policy = fixture(true);
    seed(&policy, account(ACCOUNT), asset("BTC"), "2");
    let mut pending = Mutations::new();
    run_adjustment_result(
        &policy,
        account(ACCOUNT),
        &adj_with_pnl_state(
            asset("BTC"),
            crate::PnlState::Halted(PnlHaltReason::MissingInitialPnl),
        ),
        &mut pending,
    )
    .unwrap();
    let mut committed = Mutations::new();
    run_adjustment_result(
        &policy,
        account(ACCOUNT),
        &adj_with_pnl_state(
            asset("BTC"),
            crate::PnlState::Halted(PnlHaltReason::MissingFx),
        ),
        &mut committed,
    )
    .unwrap();
    assert!(!committed.commit_all().failed());
    assert!(!pending.rollback_all().failure().failed());
    assert_payment_halts_after_rollback(&policy, false);
}

#[test]
fn quantity_rollback_restores_lost_basis_after_a_later_close() {
    let policy = fixture(true);
    seed(&policy, account(ACCOUNT), asset("BTC"), "2");
    let mut committed = Mutations::new();
    run_adjustment_result(
        &policy,
        account(ACCOUNT),
        &adj_with_pnl_state(
            asset("BTC"),
            crate::PnlState::Halted(PnlHaltReason::MissingInitialPnl),
        ),
        &mut committed,
    )
    .unwrap();
    assert!(!committed.commit_all().failed());
    let debit = all_fields_adj(
        asset("BTC"),
        Some(AdjustmentAmount::Delta(ps("-1"))),
        None,
        None,
    );
    let mut pending = Mutations::new();
    run_adjustment_result(&policy, account(ACCOUNT), &debit, &mut pending).unwrap();
    let mut committed = Mutations::new();
    run_adjustment_result(&policy, account(ACCOUNT), &debit, &mut committed).unwrap();
    assert!(!committed.commit_all().failed());
    assert!(!pending.rollback_all().failure().failed());
    assert_payment_halts_after_rollback(&policy, false);
}

#[test]
fn quantity_rollback_marks_the_short_created_after_a_later_sale() {
    let policy = fixture(true);
    seed_with_avg(&policy, account(ACCOUNT), asset("BTC"), "2", px("70"));
    let mut pending = Mutations::new();
    run_adjustment_result(
        &policy,
        account(ACCOUNT),
        &all_fields_adj(
            asset("BTC"),
            Some(AdjustmentAmount::Delta(ps("3"))),
            None,
            None,
        ),
        &mut pending,
    )
    .unwrap();
    run_report_with_currency(
        &policy,
        &report("BTC", "USD", Side::Sell, "5", "100"),
        asset("USD"),
    );
    assert!(!pending.rollback_all().failure().failed());
    assert_payment_halts_after_rollback(&policy, true);
}
