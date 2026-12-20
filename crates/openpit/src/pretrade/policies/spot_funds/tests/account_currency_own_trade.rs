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
use crate::{PnlHaltReason, PnlOutcomeAmount, PnlState};

const ACCOUNT: u64 = 99_224_416;

fn fixture(mark: Option<&str>) -> TestPolicy {
    let market = MarketDataBuilder::<FullSync>::new(QuoteTtl::Infinite).build();
    if let Some(mark) = mark {
        let id = market.register(instr("EUR", "USD")).unwrap();
        market
            .push(id, Quote::new().with_mark(px(mark)), Duration::ZERO)
            .unwrap();
    }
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

fn trade(
    policy: &TestPolicy,
    side: Side,
    quantity: &str,
    price: &str,
) -> crate::pretrade::PostTradeResult {
    run_report_with_currency(
        policy,
        &report("EUR", "USD", side, quantity, price),
        asset("EUR"),
    )
}

fn slot(policy: &TestPolicy) -> Holdings {
    holdings_of(policy, account(ACCOUNT), &asset("EUR")).unwrap()
}

#[test]
fn deposited_account_currency_sells_at_market_without_a_halt() {
    for (currency, cash, mark, tolerance) in [
        ("EUR", "USD", "1.25", "0"),
        ("USD", "JPY", "140", "0.00000000000000000001"),
    ] {
        let market = MarketDataBuilder::<FullSync>::new(QuoteTtl::Infinite).build();
        let id = market.register(instr(currency, cash)).unwrap();
        market
            .push(id, Quote::new().with_mark(px(mark)), Duration::ZERO)
            .unwrap();
        let policy: TestPolicy = SpotFundsPolicy::new(
            settings(0),
            Some(SpotFundsMarketData::new(market)),
            engine_builder().storage_builder(),
        );
        let mut limits = settings(0);
        limits
            .set_pnl_global_barriers([SpotFundsPnlBoundsBarrier {
                currency: asset(currency),
                lower_bound: Some(pnl_value("-1")),
                upper_bound: Some(pnl_value("1")),
                mode: RuleMode::Reject,
            }])
            .unwrap();
        policy
            .settings
            .update::<std::convert::Infallible>(|s| {
                *s = limits;
                Ok(())
            })
            .unwrap();
        seed(&policy, account(ACCOUNT), asset(currency), "100000");
        let result = run_report_with_currency(
            &policy,
            &report(currency, cash, Side::Sell, "10000", mark),
            asset(currency),
        );
        assert!(
            result.account_blocks.is_empty(),
            "{:?}",
            result.account_blocks
        );
        assert_eq!(result.account_pnls.len(), 1);
        let amount = result.account_pnls[0].result.unwrap();
        assert!(amount.delta.to_decimal().abs() <= ps(tolerance).to_decimal());
        assert!(amount.absolute.to_decimal().abs() <= ps(tolerance).to_decimal());
        let current = holdings_of(&policy, account(ACCOUNT), &asset(currency)).unwrap();
        assert_eq!(current.available(), ps("90000"));
        assert_eq!(current.avg_entry_price(), Some(px("1")));
        assert!(!current.realized_pnl_is_halted());
    }
}

fn adjust(
    policy: &TestPolicy,
    adjustment: &TestAdjustment,
    mutations: &mut Mutations,
) -> Result<crate::pretrade::PolicyAccountAdjustmentResult, crate::pretrade::Rejects> {
    <TestPolicy as PreTradePolicy<TestOrder, TestReport, TestAdjustment, crate::core::FullSync>>::apply_account_adjustment(
        policy,
        &adjustment_context(account(ACCOUNT), Some("EUR")),
        account(ACCOUNT),
        adjustment,
        mutations,
    )
}

fn apply(policy: &TestPolicy, adjustment: &TestAdjustment) {
    let mut mutations = Mutations::new();
    adjust(policy, adjustment, &mut mutations).unwrap();
    assert!(!mutations.commit_all().failed());
}

fn bounds() -> SpotFundsPnlBoundsBarrier {
    SpotFundsPnlBoundsBarrier {
        currency: asset("EUR"),
        lower_bound: Some(pnl_value("-1000000")),
        upper_bound: Some(pnl_value("1000000")),
        mode: RuleMode::Reject,
    }
}

fn configure(policy: &TestPolicy, settings: SpotFundsSettings) {
    policy
        .settings
        .update::<std::convert::Infallible>(|current| {
            *current = settings;
            Ok(())
        })
        .unwrap();
}

fn assert_result(result: &crate::pretrade::PostTradeResult, delta: &str, absolute: &str) {
    assert!(
        result.account_blocks.is_empty(),
        "{:?}",
        result.account_blocks
    );
    assert_eq!(result.account_pnls.len(), 1);
    assert_eq!(
        result.account_pnls[0].result,
        Ok(PnlOutcomeAmount {
            delta: pnl_value(delta),
            absolute: pnl_value(absolute),
        })
    );
    let entry = result
        .account_adjustments
        .iter()
        .find(|entry| entry.entry.asset == asset("EUR"))
        .unwrap();
    assert_eq!(
        entry.entry.realized_pnl,
        Some(Ok(PnlOutcomeAmount {
            delta: pnl_value(delta),
            absolute: pnl_value(absolute),
        }))
    );
}

#[test]
fn every_quantity_transition_uses_cash_basis_and_immediate_result() {
    for (initial, held, side, quantity, price, ending, realized) in [
        ("100", "0", Side::Sell, "10", "1.225", "90", "-0.2"),
        ("100", "0", Side::Sell, "10", "1.275", "90", "0.2"),
        ("-20", "0", Side::Sell, "10", "1.275", "-30", "0.2"),
        ("-20", "0", Side::Buy, "10", "1.275", "-10", "-0.2"),
        ("-20", "0", Side::Buy, "20", "1.275", "0", "-0.4"),
        ("-20", "0", Side::Buy, "25", "1.275", "5", "-0.5"),
        ("100", "0", Side::Buy, "10", "1.275", "110", "-0.2"),
        ("0", "0", Side::Buy, "10", "1.275", "10", "-0.2"),
        ("0", "0", Side::Sell, "10", "1.225", "-10", "-0.2"),
        ("20", "0", Side::Sell, "25", "1.275", "-5", "0.5"),
        ("60", "40", Side::Sell, "10", "1.275", "90", "0.2"),
    ] {
        for average in [None, Some("1")] {
            let policy = fixture(Some("1.25"));
            apply(
                &policy,
                &all_fields_adj(
                    asset("EUR"),
                    Some(AdjustmentAmount::Absolute(ps(initial))),
                    Some(AdjustmentAmount::Absolute(ps(held))),
                    None,
                ),
            );
            if let Some(average) = average {
                apply(
                    &policy,
                    &adj_with_avg(asset("EUR"), None, Some(px(average))),
                );
            }
            let result = trade(&policy, side, quantity, price);
            assert_result(&result, realized, realized);
            let slot = slot(&policy);
            assert_eq!(
                slot.available().checked_add(slot.held()).unwrap(),
                ps(ending)
            );
            let expected_average = if ending == "0" { None } else { Some(px("1")) };
            assert_eq!(slot.avg_entry_price(), expected_average);
            let entry = result
                .account_adjustments
                .iter()
                .find(|entry| entry.entry.asset == asset("EUR"))
                .unwrap();
            assert_eq!(entry.entry.average_entry_price, expected_average);
        }
    }
}

#[test]
fn quoted_sale_and_cash_fee_publish_the_whole_result() {
    let policy = fixture(Some("1.25"));
    seed(&policy, account(ACCOUNT), asset("EUR"), "100");
    let mut execution = report("EUR", "USD", Side::Sell, "10", "1.225");
    execution.fee = Some(money_fee("1", "EUR"));
    let result = run_report_with_currency(&policy, &execution, asset("EUR"));
    // Ten euros lose 0.02 each; the cash fee costs another euro.
    assert_result(&result, "-1.2", "-1.2");
    assert_eq!(slot(&policy).available(), ps("89"));
    assert_eq!(slot(&policy).avg_entry_price(), Some(px("1")));
}

#[test]
fn cover_releases_proceeds_and_combines_fee_before_the_barrier() {
    for (fee, expected, blocked, cash) in [
        ("0.125", "-0.3", true, "-0.375"),
        ("-0.125", "-0.1", false, "-0.125"),
    ] {
        let policy = fixture(Some("1.25"));
        let mut limits = settings(0);
        limits
            .set_pnl_global_barriers([SpotFundsPnlBoundsBarrier {
                lower_bound: Some(pnl_value("-0.15")),
                upper_bound: None,
                ..bounds()
            }])
            .unwrap();
        configure(&policy, limits);
        assert_result(&trade(&policy, Side::Sell, "10", "1.25"), "0", "0");
        assert_eq!(
            policy
                .short_proceeds
                .with(&(account(ACCOUNT), asset("EUR")), Clone::clone)
                .unwrap()
                .get(&asset("USD"))
                .map(|value| (value.amount, value.cost)),
            Some((
                ps("12.5"),
                Some(crate::param::CashFlow::from_str("10").unwrap())
            ))
        );
        let mut execution = report("EUR", "USD", Side::Buy, "10", "1.275");
        execution.fee = Some(money_fee(fee, "USD"));
        let result = run_report_with_currency(&policy, &execution, asset("EUR"));
        // The cover loses 0.20 EUR; the fee or rebate is 0.10 EUR.
        assert_eq!(!result.account_blocks.is_empty(), blocked);
        assert_eq!(result.account_pnls.len(), 1);
        let amount = Ok(PnlOutcomeAmount {
            delta: pnl_value(expected),
            absolute: pnl_value(expected),
        });
        assert_eq!(result.account_pnls[0].result, amount);
        let entry = result
            .account_adjustments
            .iter()
            .find(|entry| entry.entry.asset == asset("EUR"))
            .unwrap();
        assert_eq!(entry.entry.realized_pnl, Some(amount));
        assert_eq!(slot(&policy).available(), ps("0"));
        assert_eq!(slot(&policy).avg_entry_price(), None);
        assert_eq!(
            holdings_of(&policy, account(ACCOUNT), &asset("USD"))
                .unwrap()
                .available(),
            ps(cash)
        );
        assert!(policy
            .short_proceeds
            .with(&(account(ACCOUNT), asset("EUR")), Clone::clone)
            .is_none_or(|buckets| buckets.values().all(|value| value.amount.is_zero())));
    }
}

#[test]
fn stated_average_addition_and_reversal_are_split_invariant() {
    let policy = fixture(Some("1.25"));
    seed_with_avg(&policy, account(ACCOUNT), asset("EUR"), "20", px("0.993"));
    assert_result(&trade(&policy, Side::Sell, "10", "1.275"), "0.27", "0.27");
    for (initial, side, first, second, whole, ending, average, realized) in [
        ("20", Side::Buy, "8", "12", "20", "40", "0.9965", "-0.4"),
        ("-20", Side::Buy, "20", "10", "30", "10", "1", "-0.74"),
    ] {
        let mut final_slots = Vec::new();
        for split in [false, true] {
            let policy = fixture(Some("1.25"));
            seed_with_avg(
                &policy,
                account(ACCOUNT),
                asset("EUR"),
                initial,
                px("0.993"),
            );
            if split {
                trade(&policy, side, first, "1.275");
                trade(&policy, side, second, "1.275");
            } else {
                trade(&policy, side, whole, "1.275");
            }
            assert_eq!(
                account_pnl_of(&policy, account(ACCOUNT)),
                Some(pnl_value(realized))
            );
            assert_eq!(slot(&policy).available(), ps(ending));
            assert_eq!(slot(&policy).avg_entry_price(), Some(px(average)));
            final_slots.push(slot(&policy));
            if initial == "-20" {
                apply(
                    &policy,
                    &adj(asset("EUR"), Some(AdjustmentAmount::Delta(ps("1000000")))),
                );
                assert_result(&trade(&policy, Side::Sell, "1000", "1.25"), "0", realized);
            }
        }
        assert_eq!(final_slots[0], final_slots[1]);
    }
}

#[test]
fn unquoted_open_add_reduce_and_reverse_halt_once_and_keep_cash_basis() {
    for (initial, side, quantity) in [
        ("0", Side::Buy, "10"),
        ("20", Side::Buy, "10"),
        ("-20", Side::Buy, "10"),
        ("-20", Side::Buy, "20"),
        ("-20", Side::Buy, "25"),
        ("20", Side::Sell, "10"),
        ("20", Side::Sell, "25"),
    ] {
        for fee in [false, true] {
            let market = MarketDataBuilder::<FullSync>::new(QuoteTtl::Infinite).build();
            let quote = market.register(instr("EUR", "USD")).unwrap();
            let policy = SpotFundsPolicy::new(
                settings(0),
                Some(SpotFundsMarketData::new(Arc::clone(&market))),
                engine_builder().storage_builder(),
            );
            let mut limits = settings(0);
            limits.set_pnl_global_barriers([bounds()]).unwrap();
            configure(&policy, limits);
            seed(&policy, account(ACCOUNT), asset("EUR"), initial);
            let holdings = policy.holdings.clone();
            let engine = crate::Engine::builder::<TestOrder, TestReport, TestAdjustment>()
                .full_sync()
                .pre_trade(policy)
                .build()
                .unwrap();
            engine
                .accounts()
                .set_currency(account(ACCOUNT), asset("EUR"));
            let mut execution = report("EUR", "USD", side, quantity, "1.25");
            if fee {
                execution.fee = Some(money_fee("1", "EUR"));
            }
            let result = engine.apply_execution_report(&execution);
            assert_eq!(result.account_pnls.len(), 1, "{initial} {quantity} {fee}");
            assert_eq!(result.account_pnls[0].result, Err(PnlHaltReason::MissingFx));
            assert!(!result.account_blocks.is_empty());
            let entry = result
                .account_adjustments
                .iter()
                .find(|entry| entry.entry.asset == asset("EUR"))
                .unwrap();
            assert_eq!(
                entry.entry.realized_pnl,
                Some(Err(PnlHaltReason::MissingFx))
            );
            let current = holdings.get(&(account(ACCOUNT), asset("EUR"))).unwrap();
            assert_eq!(
                current.avg_entry_price(),
                if initial == "-20" && quantity == "20" {
                    None
                } else {
                    Some(px("1"))
                }
            );
            market
                .push(quote, Quote::new().with_mark(px("1.25")), Duration::ZERO)
                .unwrap();
            let sticky =
                engine.apply_execution_report(&report("EUR", "USD", Side::Buy, "1", "1.25"));
            assert!(sticky.account_pnls.is_empty());
            assert!(sticky
                .account_adjustments
                .iter()
                .filter(|entry| entry.entry.asset == asset("EUR"))
                .all(|entry| entry.entry.realized_pnl.is_none()));
            engine
                .apply_account_adjustment(
                    account(ACCOUNT),
                    &[adj_with_realized_pnl(asset("EUR"), Pnl::ZERO)],
                )
                .unwrap();
            engine
                .configure()
                .set_spot_funds_account_pnl(
                    TestPolicy::NAME,
                    account(ACCOUNT),
                    PnlState::Value(Pnl::ZERO),
                )
                .unwrap();
            if side == Side::Sell {
                // The unquoted proceeds also lost their independent USD basis.
                engine
                    .apply_account_adjustment(
                        account(ACCOUNT),
                        &[
                            adj_with_realized_pnl(asset("USD"), Pnl::ZERO),
                            adj_with_avg(asset("USD"), None, Some(px("0.8"))),
                        ],
                    )
                    .unwrap();
            }
            let resumed =
                engine.apply_execution_report(&report("EUR", "USD", Side::Buy, "1", "1.275"));
            // An unquoted sale below zero holds proceeds of unknown cost, and
            // the cover releases them.
            let expected = if side == Side::Sell && quantity == "25" {
                Err(PnlHaltReason::MissingCostBasis)
            } else {
                Ok(PnlOutcomeAmount {
                    delta: pnl_value("-0.02"),
                    absolute: pnl_value("-0.02"),
                })
            };
            assert_eq!(resumed.account_pnls[0].result, expected);
            let entry = resumed
                .account_adjustments
                .iter()
                .find(|entry| entry.entry.asset == asset("EUR"))
                .unwrap();
            assert_eq!(entry.entry.realized_pnl, Some(expected));
        }
    }
}

#[test]
fn lost_cash_basis_is_not_a_lost_trade_result() {
    for (initial, side, quantity, ending, realized) in [
        ("20", Side::Sell, "4", "16", "0.08"),
        ("-20", Side::Buy, "4", "-16", "-0.08"),
        ("20", Side::Sell, "25", "-5", "0.5"),
        ("-20", Side::Buy, "25", "5", "-0.5"),
    ] {
        let policy = fixture(Some("1.25"));
        seed(&policy, account(ACCOUNT), asset("EUR"), initial);
        apply(
            &policy,
            &adj_with_pnl_state(
                asset("EUR"),
                PnlState::Halted(PnlHaltReason::MissingInitialPnl),
            ),
        );
        apply(&policy, &adj_with_realized_pnl(asset("EUR"), Pnl::ZERO));
        assert!(slot(&policy).lost_cost_basis());
        assert_result(&trade(&policy, side, quantity, "1.275"), realized, realized);
        assert_eq!(slot(&policy).available(), ps(ending));
        assert_eq!(slot(&policy).avg_entry_price(), Some(px("1")));
        assert!(!slot(&policy).lost_cost_basis());
    }
}

#[test]
fn full_sync_pending_deposit_rollback_does_not_poison_cash_basis() {
    let policy = fixture(Some("1.25"));
    let mut pending = Mutations::new();
    adjust(
        &policy,
        &adj(asset("EUR"), Some(AdjustmentAmount::Delta(ps("10000")))),
        &mut pending,
    )
    .unwrap();
    assert_result(&trade(&policy, Side::Sell, "4000", "1.25"), "0", "0");
    assert!(!pending.rollback_all().failure().failed());
    assert_eq!(slot(&policy).available(), ps("-4000"));
    assert_result(&trade(&policy, Side::Buy, "1000", "1.25"), "0", "0");
    assert_eq!(slot(&policy).avg_entry_price(), Some(px("1")));
}

#[test]
fn halted_cash_without_average_has_numeric_unrealized_but_halted_total() {
    for average in [None, Some("0.993")] {
        let policy = fixture(None);
        seed(&policy, account(ACCOUNT), asset("EUR"), "100");
        seed(&policy, account(ACCOUNT), asset("USD"), "100");
        let mut execution = report("EUR", "USD", Side::Buy, "0", "1.25");
        execution.last_trade = None;
        execution.fee = Some(money_fee("1", "USD"));
        run_report_with_currency(&policy, &execution, asset("EUR"));
        assert_eq!(slot(&policy).avg_entry_price(), None);
        assert_eq!(
            slot(&policy).realized_pnl_halt_reason(),
            Some(PnlHaltReason::MissingFx)
        );
        if let Some(average) = average {
            apply(
                &policy,
                &adj_with_avg(asset("EUR"), None, Some(px(average))),
            );
        }
        let expected = if average.is_some() { "0.7" } else { "0" };
        for axis in [
            SpotFundsPnlBoundsAxis::AccountUnrealized,
            SpotFundsPnlBoundsAxis::PositionUnrealized,
            SpotFundsPnlBoundsAxis::PositionTotal,
        ] {
            let mut limits = settings(0);
            limits
                .set_pnl_axis_global_barriers(
                    axis,
                    [SpotFundsPnlBoundsBarrier {
                        lower_bound: Some(pnl_value(expected)),
                        upper_bound: Some(pnl_value(expected)),
                        ..bounds()
                    }],
                )
                .unwrap();
            let block =
                policy.pnl_axis_block(&limits, account(ACCOUNT), None, Some(&asset("EUR")), false);
            if axis == SpotFundsPnlBoundsAxis::PositionTotal {
                assert!(block.unwrap().details.contains("MissingFx"));
            } else {
                assert!(block.is_none(), "{axis:?}: {block:?}");
            }
        }
    }
}

#[test]
fn same_currency_instrument_preserves_both_legs_with_a_deposit() {
    for initial in ["0", "100"] {
        for (side, ending, realized) in [
            (Side::Buy, if initial == "0" { "-1" } else { "99" }, "-1"),
            (Side::Sell, if initial == "0" { "1" } else { "101" }, "1"),
        ] {
            let policy = fixture(None);
            seed(&policy, account(ACCOUNT), asset("EUR"), initial);
            let result = run_report_with_currency(
                &policy,
                &report("EUR", "EUR", side, "1", "2"),
                asset("EUR"),
            );
            assert_result(&result, realized, realized);
            assert_eq!(slot(&policy).available(), ps(ending));
            assert_eq!(slot(&policy).avg_entry_price(), Some(px("1")));
        }
    }
}

#[test]
fn other_assets_and_unknown_account_currency_keep_their_halts() {
    let policy = fixture(Some("1.25"));
    seed(&policy, account(ACCOUNT), asset("AAPL"), "20");
    let result = run_report_with_currency(
        &policy,
        &report("AAPL", "USD", Side::Sell, "1", "100"),
        asset("EUR"),
    );
    assert_eq!(
        result.account_pnls[0].result,
        Err(PnlHaltReason::MissingCostBasis)
    );
    let policy = fixture(Some("1.25"));
    seed(&policy, account(ACCOUNT), asset("EUR"), "20");
    let result = run_report_without_account_currency(
        &policy,
        &report("EUR", "USD", Side::Sell, "1", "1.25"),
    );
    assert_eq!(
        result.account_pnls[0].result,
        Err(PnlHaltReason::MissingAccountCurrency)
    );
    assert_eq!(
        slot(&policy).realized_pnl_halt_reason(),
        Some(PnlHaltReason::MissingAccountCurrency)
    );
}

fn history_realized(policy: &TestPolicy) -> Pnl {
    match account_pnl_state_of(policy, account(ACCOUNT)) {
        Some(PnlState::Value(value)) => value,
        None => Pnl::ZERO,
        Some(PnlState::Halted(reason)) => panic!("history halted: {reason:?}"),
    }
}

fn conserved_history(initial: i64, average: bool, operations: &[(u8, i64, usize)]) -> (Pnl, Pnl) {
    let market = MarketDataBuilder::<FullSync>::new(QuoteTtl::Infinite).build();
    for (base, cash, mark) in [("EUR", "USD", "1.25"), ("AAPL", "EUR", "2")] {
        let id = market.register(instr(base, cash)).unwrap();
        market
            .push(id, Quote::new().with_mark(px(mark)), Duration::ZERO)
            .unwrap();
    }
    let policy = SpotFundsPolicy::new(
        settings(0),
        Some(SpotFundsMarketData::new(market)),
        engine_builder().storage_builder(),
    );
    seed(
        &policy,
        account(ACCOUNT),
        asset("EUR"),
        &initial.to_string(),
    );
    if average {
        apply(&policy, &adj_with_avg(asset("EUR"), None, Some(px("1"))));
    }
    seed_with_avg(&policy, account(ACCOUNT), asset("AAPL"), "1000", px("2"));
    let mut external = rust_decimal::Decimal::ZERO;
    let mut unrealized = rust_decimal::Decimal::ZERO;
    for &(kind, quantity, price) in operations {
        let size = quantity.to_string();
        match kind {
            0 | 1 | 6 | 7 => {
                let mut execution = report(
                    "EUR",
                    "USD",
                    if kind == 0 || kind == 6 {
                        Side::Buy
                    } else {
                        Side::Sell
                    },
                    &size,
                    ["1", "1.25", "1.5"][price],
                );
                if kind >= 6 {
                    execution.fee = Some(money_fee("0.125", "USD"));
                }
                let result = run_report_with_currency(&policy, &execution, asset("EUR"));
                assert!(result.account_blocks.is_empty());
            }
            2 | 3 => {
                let signed = if kind == 2 { quantity } else { -quantity };
                let adjustment = adj(
                    asset("EUR"),
                    Some(AdjustmentAmount::Delta(ps(&signed.to_string()))),
                );
                let mut mutations = Mutations::new();
                match adjust(&policy, &adjustment, &mut mutations) {
                    Ok(_) => {
                        assert!(!mutations.commit_all().failed());
                        external += rust_decimal::Decimal::from(signed);
                    }
                    Err(rejects) => {
                        assert!(
                            rejects.to_string().contains("short-sale proceeds"),
                            "{rejects:?}"
                        );
                        assert!(!mutations.rollback_all().failure().failed());
                    }
                }
            }
            4 => {
                let execution = report("AAPL", "EUR", Side::Buy, &size, "2");
                let result = run_report_with_currency(&policy, &execution, asset("EUR"));
                assert!(result.account_blocks.is_empty());
            }
            5 => {
                let mut execution = report("EUR", "USD", Side::Buy, "0", "1.25");
                execution.last_trade = None;
                execution.fee = Some(money_fee(&size, "EUR"));
                let result = run_report_with_currency(&policy, &execution, asset("EUR"));
                assert!(result.account_blocks.is_empty());
            }
            _ => unreachable!(),
        }
        let mut capital = rust_decimal::Decimal::ZERO;
        unrealized = rust_decimal::Decimal::ZERO;
        for (code, mark) in [("EUR", "1"), ("USD", "0.8"), ("AAPL", "2")] {
            let Some(holdings) = holdings_of(&policy, account(ACCOUNT), &asset(code)) else {
                continue;
            };
            let owned = holdings
                .available()
                .checked_add(holdings.held())
                .unwrap()
                .to_decimal();
            let mark = px(mark).to_decimal();
            capital += owned * mark;
            if let Some(basis) = holdings.avg_entry_price() {
                unrealized += owned * (mark - basis.to_decimal());
            }
        }
        if let Some(buckets) = policy
            .short_proceeds
            .with(&(account(ACCOUNT), asset("EUR")), Clone::clone)
        {
            for (currency, value) in buckets {
                assert_eq!(currency, asset("USD"));
                capital += value.amount.to_decimal() * px("0.8").to_decimal();
            }
        }
        let realized = history_realized(&policy);
        let tolerance = ps("0.00000000000000000001").to_decimal();
        assert!(
            (capital
                - rust_decimal::Decimal::from(initial + 2000)
                - external
                - realized.to_decimal()
                - unrealized)
                .abs()
                <= tolerance
        );
        let mut limits = settings(0);
        let mut barrier = bounds();
        barrier.lower_bound = Some(Pnl::new(unrealized - tolerance));
        barrier.upper_bound = Some(Pnl::new(unrealized + tolerance));
        limits
            .set_pnl_axis_global_barriers(SpotFundsPnlBoundsAxis::AccountUnrealized, [barrier])
            .unwrap();
        assert!(policy
            .pnl_axis_block(&limits, account(ACCOUNT), None, Some(&asset("EUR")), false)
            .is_none());
    }
    let realized = history_realized(&policy);
    (realized, Pnl::new(unrealized))
}

proptest::proptest! {
    #![proptest_config(crate::pretrade::policies::proptest_config::config(128))]
    #[test]
    fn mixed_reports_conserve_capital_and_ignore_absent_cash_average(
        initial in 0i64..21,
        operations in proptest::collection::vec((0u8..8, 1i64..31, 0usize..3), 1..40),
    ) {
        let absent = conserved_history(initial, false, &operations);
        let stated = conserved_history(initial, true, &operations);
        proptest::prop_assert_eq!(absent, stated);
    }
}

#[test]
fn price_product_and_event_sum_overflow_halt_both_lines() {
    for (mark, initial, quantity, price) in [
        ("0.0000000000000000000000000001", "100", "1", "10"),
        ("-0.0000000000000000000000000001", "100", "10", "1"),
    ] {
        let policy = fixture(Some(mark));
        seed(&policy, account(ACCOUNT), asset("EUR"), initial);
        let result = trade(&policy, Side::Buy, quantity, price);
        assert_eq!(
            result.account_pnls[0].result,
            Err(PnlHaltReason::ArithmeticOverflow)
        );
        assert_eq!(
            slot(&policy).realized_pnl_halt_reason(),
            Some(PnlHaltReason::ArithmeticOverflow)
        );
        assert_eq!(slot(&policy).avg_entry_price(), Some(px("1")));
    }
    let policy = fixture(Some("1"));
    seed_with_avg(
        &policy,
        account(ACCOUNT),
        asset("EUR"),
        "1",
        px("-40000000000000000000000000000"),
    );
    apply(
        &policy,
        &adj_with_realized_pnl(asset("EUR"), pnl_value("-40000000000000000000000000000")),
    );
    let result = trade(&policy, Side::Sell, "1", "40000000000000000000000000000");
    assert_eq!(
        result.account_pnls[0].result,
        Err(PnlHaltReason::ArithmeticOverflow)
    );
    assert_eq!(
        slot(&policy).realized_pnl_halt_reason(),
        Some(PnlHaltReason::ArithmeticOverflow)
    );
    assert_eq!(slot(&policy).avg_entry_price(), None);
}

#[test]
fn prior_position_halt_keeps_its_reason_while_account_books_the_trade() {
    let policy = fixture(Some("1.25"));
    seed(&policy, account(ACCOUNT), asset("EUR"), "100");
    apply(
        &policy,
        &adj_with_pnl_state(
            asset("EUR"),
            PnlState::Halted(PnlHaltReason::MissingInitialPnl),
        ),
    );
    let result = trade(&policy, Side::Sell, "10", "1.275");
    assert_eq!(
        result.account_pnls[0].result,
        Ok(PnlOutcomeAmount {
            delta: pnl_value("0.2"),
            absolute: pnl_value("0.2")
        })
    );
    assert_eq!(
        slot(&policy).realized_pnl_halt_reason(),
        Some(PnlHaltReason::MissingInitialPnl)
    );
    assert_eq!(slot(&policy).avg_entry_price(), Some(px("1")));
    assert!(result
        .account_adjustments
        .iter()
        .filter(|entry| entry.entry.asset == asset("EUR"))
        .all(|entry| entry.entry.realized_pnl.is_none()));
}

#[test]
fn zero_quantity_leaves_an_unpriced_cash_deposit_untouched() {
    let policy = fixture(None);
    seed(&policy, account(ACCOUNT), asset("EUR"), "100");
    let before = slot(&policy);
    let execution = report("EUR", "USD", Side::Buy, "0", "1.275");
    let result = <TestPolicy as PreTradePolicy<TestOrder, TestReport, TestAdjustment, FullSync>>::apply_execution_report(
        &policy,
        &crate::pretrade::PostTradeContext::with_account_currency(account(ACCOUNT), asset("EUR")),
        &execution,
    );
    assert!(result.is_none());
    assert_eq!(slot(&policy), before);
}
