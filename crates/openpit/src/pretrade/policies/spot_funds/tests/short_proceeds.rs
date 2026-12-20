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
use crate::pretrade::RuleMode;
use crate::{AccountRetirementRefusal, OutcomeAmount, ShortProceedsOutcome};

use std::collections::BTreeMap;

use proptest::prelude::*;

use crate::pretrade::policies::proptest_config::config;

const ACCOUNT: u64 = 99_224_416;
const CASES: u32 = 512;

fn acc() -> AccountId {
    account(ACCOUNT)
}

fn short_policy(limits: &[(&str, &str)], mode: SpotFundsLimitMode) -> TestPolicy {
    let mut configured = settings(0);
    configured.set_global_limit_mode(mode);
    for (shorted, depth) in limits {
        configured.set_short_limit(acc(), asset(shorted), RuleMode::Reject, Some(qty(depth)));
    }
    build_policy_from_settings(configured, None)
}

fn order(instrument: Instrument, side: Side, quantity: &str, price: &str) -> TestOrder {
    make_order(
        acc(),
        instrument,
        side,
        TradeAmount::Quantity(qty(quantity)),
        Some(px(price)),
    )
}

/// Admits `order` and fills it whole at its price in one final report.
fn trade(policy: &TestPolicy, order: &TestOrder) -> crate::pretrade::PostTradeResult {
    let mut mutations = Mutations::with_capacity(2);
    pre_trade_check(policy, order, &mut mutations).expect("the order must pass");
    assert!(!mutations.commit_all().failed());
    let price = order.price.expect("test orders carry a price");
    let TradeAmount::Quantity(quantity) = order.trade_amount else {
        panic!("test orders carry a quantity");
    };
    let report = make_report(
        order.account_id,
        order.instrument.clone(),
        order.side,
        Some(Trade { price, quantity }),
        TradeAmount::Quantity(quantity),
        true,
        Some(PreTradeLock::from_entries([(
            DEFAULT_POLICY_GROUP_ID,
            price,
        )])),
    );
    let result = run_report(policy, &report);
    assert!(
        result.account_blocks.is_empty(),
        "the fill must not block the account"
    );
    result
}

fn held_proceeds(policy: &TestPolicy, shorted: &str) -> Option<BTreeMap<Asset, PositionSize>> {
    policy
        .short_proceeds
        .with(&(acc(), asset(shorted)), |bucket| {
            bucket
                .iter()
                .map(|(currency, value)| (currency.clone(), value.amount))
                .collect()
        })
}

fn proceeds(amounts: &[(&str, &str)]) -> Option<BTreeMap<Asset, PositionSize>> {
    Some(
        amounts
            .iter()
            .map(|(currency, amount)| (asset(currency), ps(amount)))
            .collect(),
    )
}

fn available(policy: &TestPolicy, asset_code: &str) -> PositionSize {
    holdings_of(policy, acc(), &asset(asset_code))
        .unwrap_or_else(Holdings::zero)
        .available()
}

fn change(currency: &str, delta: &str, absolute: &str) -> ShortProceedsOutcome {
    ShortProceedsOutcome {
        cost_basis: None,
        currency: asset(currency),
        amount: OutcomeAmount {
            delta: ps(delta),
            absolute: ps(absolute),
        },
    }
}

/// The proceeds changes an operation reported, by the asset of their entry.
fn reported_changes<'a>(
    entries: impl IntoIterator<Item = &'a crate::AccountOutcomeEntry>,
) -> Vec<(Asset, ShortProceedsOutcome)> {
    entries
        .into_iter()
        .filter_map(|entry| {
            entry
                .short_proceeds
                .clone()
                .map(|change| (entry.asset.clone(), change))
        })
        .collect()
}

fn fill_changes(result: &crate::pretrade::PostTradeResult) -> Vec<(Asset, ShortProceedsOutcome)> {
    reported_changes(
        result
            .account_adjustments
            .iter()
            .map(|outcome| &outcome.entry),
    )
}

fn movement(
    policy: &TestPolicy,
    base: &str,
    cash: &str,
    side: Side,
    quantity: &str,
    price: &str,
    rebate: Option<(&str, &str)>,
) -> crate::pretrade::PostTradeResult {
    let mut report = make_report(
        acc(),
        instr(base, cash),
        side,
        Some(Trade {
            quantity: qty(quantity),
            price: px(price),
        }),
        TradeAmount::Quantity(qty("0")),
        false,
        Some(PreTradeLock::from_entries([(
            DEFAULT_POLICY_GROUP_ID,
            px(price),
        )])),
    );
    report.fee = rebate.map(|(currency, amount)| money_fee(amount, currency));
    run_report(policy, &report)
}

#[test]
fn a_settlement_close_allows_a_plain_adjustment_and_snapshot_restore() {
    let policy = short_policy(&[], SpotFundsLimitMode::TrackOnly);
    movement(&policy, "ETH", "USD", Side::Sell, "1", "2000", None);
    seed(&policy, acc(), asset("BTC"), "1");
    let result = movement(&policy, "BTC", "ETH", Side::Sell, "1", "1", None);
    assert!(result.account_blocks.is_empty());
    assert_eq!(held_proceeds(&policy, "ETH"), None);
    assert_eq!(available(&policy, "USD"), ps("2000"));
    let mut mutations = Mutations::new();
    run_adjustment_result(
        &policy,
        acc(),
        &adj(asset("ETH"), Some(AdjustmentAmount::Absolute(ps("0")))),
        &mut mutations,
    )
    .unwrap();
    assert!(!mutations.commit_all().failed());
    let restored = short_policy(&[], SpotFundsLimitMode::TrackOnly);
    for code in ["BTC", "ETH", "USD"] {
        let entry = &result
            .account_adjustments
            .iter()
            .find(|outcome| outcome.entry.asset == asset(code))
            .expect("the report moves each asset")
            .entry;
        reseed_fields(
            &restored,
            acc(),
            asset(code),
            entry
                .balance
                .expect("each asset has a balance change")
                .absolute,
            entry
                .held
                .map_or(PositionSize::ZERO, |amount| amount.absolute),
            entry
                .incoming
                .map_or(PositionSize::ZERO, |amount| amount.absolute),
            &BTreeMap::new(),
        );
        assert_eq!(available(&restored, code), available(&policy, code));
    }
}

#[test]
fn settlement_inflow_releases_each_currency_proportionally() {
    let policy = short_policy(&[], SpotFundsLimitMode::TrackOnly);
    adjust(
        &policy,
        &proceeds_change(
            "ETH",
            Some("-1"),
            "USD",
            AdjustmentAmount::Absolute(ps("2000")),
        ),
    )
    .unwrap();
    adjust(
        &policy,
        &proceeds_change("ETH", None, "EUR", AdjustmentAmount::Absolute(ps("100"))),
    )
    .unwrap();
    seed(&policy, acc(), asset("BTC"), "2");
    let first = movement(&policy, "BTC", "ETH", Side::Sell, "1", "0.4", None);
    assert!(first.account_blocks.is_empty());
    assert_eq!(
        held_proceeds(&policy, "ETH"),
        proceeds(&[("EUR", "60"), ("USD", "1200")])
    );
    assert_eq!(available(&policy, "USD"), ps("800"));
    let primary = first
        .account_adjustments
        .iter()
        .find(|outcome| outcome.entry.asset == asset("ETH") && outcome.entry.balance.is_some())
        .unwrap();
    assert_eq!(
        primary.entry.realized_pnl,
        Some(Err(crate::PnlHaltReason::MissingFx))
    );
    assert!(primary.entry.average_entry_price.is_none());
    assert_eq!(
        fill_changes(&first),
        vec![
            (asset("ETH"), change("EUR", "-40", "60")),
            (asset("ETH"), change("USD", "-800", "1200"))
        ]
    );
    movement(&policy, "BTC", "ETH", Side::Sell, "1", "0.7", None);
    assert_eq!(held_proceeds(&policy, "ETH"), None);
    assert_eq!(available(&policy, "USD"), ps("2000"));
    let mut mutations = Mutations::new();
    run_adjustment_result(
        &policy,
        acc(),
        &adj(asset("ETH"), Some(AdjustmentAmount::Absolute(ps("0.1")))),
        &mut mutations,
    )
    .unwrap();
    assert!(!mutations.commit_all().failed());
    let restored = short_policy(&[], SpotFundsLimitMode::TrackOnly);
    for code in ["BTC", "ETH", "USD", "EUR"] {
        reseed_slot(
            &restored,
            acc(),
            asset(code),
            holdings_of(&policy, acc(), &asset(code)).unwrap_or_else(Holdings::zero),
            &held_proceeds(&policy, code).unwrap_or_default(),
        );
        assert_eq!(available(&restored, code), available(&policy, code));
    }
}

#[test]
fn sale_and_closing_rebate_credit_the_sale_proceeds_once() {
    let policy = short_policy(&[], SpotFundsLimitMode::TrackOnly);
    seed(&policy, acc(), asset("ETH"), "1");
    let result = movement(
        &policy,
        "ETH",
        "USD",
        Side::Sell,
        "1.001",
        "2000",
        Some(("ETH", "-0.001")),
    );
    assert!(result.account_blocks.is_empty());
    assert_eq!(held_proceeds(&policy, "ETH"), None);
    assert_eq!(available(&policy, "USD"), ps("2002"));
}

#[test]
fn own_asset_partial_inflow_keeps_the_bucket() {
    let policy = short_policy(&[], SpotFundsLimitMode::TrackOnly);
    adjust(
        &policy,
        &proceeds_change(
            "ETH",
            Some("-2"),
            "USD",
            AdjustmentAmount::Absolute(ps("200")),
        ),
    )
    .unwrap();
    let result = movement(&policy, "ETH", "ETH", Side::Buy, "1", "0.5", None);
    let total = result
        .account_adjustments
        .iter()
        .filter_map(|outcome| outcome.entry.balance)
        .fold(PositionSize::ZERO, |sum, amount| {
            sum.checked_add(amount.delta).unwrap()
        });
    assert_eq!(total, ps("0.5"));
    assert_eq!(held_proceeds(&policy, "ETH"), proceeds(&[("USD", "200")]));
    movement(&policy, "ETH", "ETH", Side::Buy, "3", "0", None);
    assert_eq!(held_proceeds(&policy, "ETH"), None);
    assert_eq!(available(&policy, "USD"), ps("200"));
}

fn bucket(policy: &TestPolicy, shorted: &str, position: &str, currency: &str, amount: &str) {
    adjust(
        policy,
        &proceeds_change(
            shorted,
            Some(position),
            currency,
            AdjustmentAmount::Absolute(ps(amount)),
        ),
    )
    .unwrap();
}

#[test]
fn released_cash_checks_its_short_after_the_fee() {
    let policy = short_policy(&[], SpotFundsLimitMode::TrackOnly);
    bucket(&policy, "BTC", "-1", "USD", "1000");
    bucket(&policy, "USD", "-100", "EUR", "90");
    let result = movement(
        &policy,
        "BTC",
        "USD",
        Side::Buy,
        "1",
        "899",
        Some(("USD", "2")),
    );
    assert!(result.account_blocks.is_empty());
    assert_eq!(available(&policy, "USD"), ps("-1"));
    assert_eq!(held_proceeds(&policy, "USD"), proceeds(&[("EUR", "90")]));
}

#[test]
fn releases_follow_a_chain_and_mutually_held_currencies() {
    let policy = short_policy(&[], SpotFundsLimitMode::TrackOnly);
    bucket(&policy, "BTC", "-1", "ETH", "2");
    bucket(&policy, "ETH", "-2", "EUR", "3");
    bucket(&policy, "EUR", "-3", "BTC", "1");
    let result = movement(&policy, "BTC", "USD", Side::Buy, "1", "0", None);
    assert!(result.account_blocks.is_empty());
    for code in ["BTC", "ETH", "EUR"] {
        assert_eq!(held_proceeds(&policy, code), None);
    }
    assert_eq!(available(&policy, "BTC"), ps("1"));
    let pair = short_policy(&[], SpotFundsLimitMode::TrackOnly);
    bucket(&pair, "BTC", "-1", "ETH", "1");
    bucket(&pair, "ETH", "-1", "BTC", "1");
    let result = movement(&pair, "BTC", "USD", Side::Buy, "1", "0", None);
    assert!(result.account_blocks.is_empty());
    assert_eq!(held_proceeds(&pair, "BTC"), None);
    assert_eq!(held_proceeds(&pair, "ETH"), None);
    assert_eq!(available(&pair, "BTC"), ps("1"));
    assert_eq!(available(&pair, "ETH"), ps("0"));
}

#[test]
fn settlement_outflow_keeps_proceeds_and_the_return_releases_half() {
    let policy = short_policy(&[], SpotFundsLimitMode::TrackOnly);
    bucket(&policy, "ETH", "-1", "USD", "2000");
    movement(&policy, "BTC", "ETH", Side::Buy, "0.05", "20", None);
    assert_eq!(held_proceeds(&policy, "ETH"), proceeds(&[("USD", "2000")]));
    movement(&policy, "BTC", "ETH", Side::Sell, "0.05", "20", None);
    assert_eq!(available(&policy, "ETH"), ps("-1"));
    assert_eq!(held_proceeds(&policy, "ETH"), proceeds(&[("USD", "1000")]));
    assert_eq!(available(&policy, "USD"), ps("1000"));
    movement(&policy, "BTC", "ETH", Side::Buy, "1", "-1", None);
    assert_eq!(held_proceeds(&policy, "ETH"), None);
    assert_eq!(available(&policy, "USD"), ps("2000"));
    let empty = short_policy(&[], SpotFundsLimitMode::TrackOnly);
    movement(&empty, "BTC", "ETH", Side::Buy, "1", "1", None);
    assert_eq!(available(&empty, "ETH"), ps("-1"));
    assert_eq!(held_proceeds(&empty, "ETH"), None);
    movement(&empty, "BTC", "ETH", Side::Sell, "1", "2", None);
    assert_eq!(available(&empty, "ETH"), ps("1"));
    assert_eq!(held_proceeds(&empty, "ETH"), None);
}

#[test]
fn a_later_leg_block_does_not_lose_a_release() {
    let policy = short_policy(&[], SpotFundsLimitMode::TrackOnly);
    bucket(&policy, "ETH", "-1", "USD", "100");
    seed(
        &policy,
        acc(),
        asset("BTC"),
        &rust_decimal::Decimal::MAX.to_string(),
    );
    let result = movement(&policy, "BTC", "ETH", Side::Buy, "1", "-1", None);
    assert!(!result.account_blocks.is_empty());
    assert_eq!(held_proceeds(&policy, "ETH"), None);
    assert_eq!(available(&policy, "USD"), ps("100"));
    let fee_policy = short_policy(&[], SpotFundsLimitMode::TrackOnly);
    bucket(&fee_policy, "ETH", "-1", "USD", "100");
    seed(
        &fee_policy,
        acc(),
        asset("AAA"),
        &rust_decimal::Decimal::MIN.to_string(),
    );
    let result = movement(
        &fee_policy,
        "BTC",
        "ETH",
        Side::Buy,
        "1",
        "-1",
        Some(("AAA", "1")),
    );
    assert!(result
        .account_blocks
        .iter()
        .any(|block| block.code == RejectCode::ArithmeticOverflow));
    assert_eq!(held_proceeds(&fee_policy, "ETH"), None);
    assert_eq!(available(&fee_policy, "USD"), ps("100"));
}

#[test]
fn only_the_free_sale_proceeds_cover_the_settlement_short() {
    for (owned, released) in [("0.05", "2000"), ("0", "0")] {
        let policy = short_policy(&[], SpotFundsLimitMode::TrackOnly);
        bucket(&policy, "ETH", "-2", "USD", "4000");
        seed(&policy, acc(), asset("BTC"), owned);
        movement(&policy, "BTC", "ETH", Side::Sell, "0.1", "20", None);
        assert_eq!(available(&policy, "USD"), ps(released));
        let (position, held) = if owned == "0.05" {
            ("-0.05", "1")
        } else {
            ("-0.1", "2")
        };
        assert_eq!(available(&policy, "BTC"), ps(position));
        assert_eq!(held_proceeds(&policy, "BTC"), proceeds(&[("ETH", held)]));
    }
}

#[test]
fn returned_reservation_is_not_a_settlement_cover() {
    let policy = short_policy(&[], SpotFundsLimitMode::TrackOnly);
    bucket(&policy, "ETH", "-1", "USD", "100");
    let open = order(instr("BTC", "ETH"), Side::Buy, "1", "1");
    let mut mutations = Mutations::new();
    pre_trade_check(&policy, &open, &mut mutations).unwrap();
    assert!(!mutations.commit_all().failed());
    let report = make_report(
        acc(),
        open.instrument,
        Side::Buy,
        Some(Trade {
            quantity: qty("1"),
            price: px("-0.4"),
        }),
        TradeAmount::Quantity(qty("1")),
        true,
        Some(PreTradeLock::from_entries([(
            DEFAULT_POLICY_GROUP_ID,
            px("1"),
        )])),
    );
    assert!(run_report(&policy, &report).account_blocks.is_empty());
    assert_eq!(available(&policy, "USD"), ps("40"));
    assert_eq!(held_proceeds(&policy, "ETH"), proceeds(&[("USD", "60")]));
}

#[test]
fn rounded_releases_of_one_currency_are_credited_together() {
    let policy = short_policy(&[], SpotFundsLimitMode::TrackOnly);
    bucket(&policy, "A", "-3", "B", "1");
    reseed_fields(
        &policy,
        acc(),
        asset("B"),
        ps("-8.5"),
        ps("7.5"),
        ps("0"),
        &BTreeMap::from([(asset("USD"), ps("100"))]),
    );
    seed(&policy, acc(), asset("X"), "1");
    let result = movement(&policy, "X", "A", Side::Sell, "1", "1", Some(("A", "-2")));
    assert!(result.account_blocks.is_empty());
    assert_eq!(available(&policy, "B"), ps("-7.5"));
    let delta = result
        .account_adjustments
        .iter()
        .filter(|entry| entry.entry.asset == asset("B"))
        .filter_map(|entry| entry.entry.balance)
        .fold(PositionSize::ZERO, |sum, amount| {
            sum.checked_add(amount.delta).unwrap()
        });
    assert_eq!(delta, ps("1"));
    assert_eq!(held_proceeds(&policy, "B"), None);
    assert_eq!(available(&policy, "USD"), ps("100"));
}

#[test]
fn rebates_release_only_when_the_short_closes_with_or_without_a_trade() {
    for with_trade in [false, true] {
        let policy = short_policy(&[], SpotFundsLimitMode::TrackOnly);
        bucket(&policy, "ETH", "-1", "USD", "100");
        for rebate in ["-0.4", "-0.6"] {
            let result = if with_trade {
                movement(
                    &policy,
                    "X",
                    "Y",
                    Side::Buy,
                    "1",
                    "0",
                    Some(("ETH", rebate)),
                )
            } else {
                run_report(
                    &policy,
                    &fee_only_report(
                        acc(),
                        instr("X", "Y"),
                        Side::Buy,
                        "0",
                        false,
                        money_fee(rebate, "ETH"),
                    ),
                )
            };
            assert!(result.account_blocks.is_empty());
            if rebate == "-0.4" {
                assert_eq!(held_proceeds(&policy, "ETH"), proceeds(&[("USD", "100")]));
            }
        }
        assert_eq!(held_proceeds(&policy, "ETH"), None);
        assert_eq!(available(&policy, "USD"), ps("100"));
    }
}

#[test]
fn a_partial_cover_and_a_closing_rebate_release_exactly_once() {
    let policy = short_policy(&[], SpotFundsLimitMode::TrackOnly);
    bucket(&policy, "ETH", "-1", "USD", "100");
    seed(&policy, acc(), asset("BTC"), "1");
    let result = movement(
        &policy,
        "BTC",
        "ETH",
        Side::Sell,
        "1",
        "0.4",
        Some(("ETH", "-0.6")),
    );
    assert!(result.account_blocks.is_empty());
    assert_eq!(held_proceeds(&policy, "ETH"), None);
    assert_eq!(available(&policy, "USD"), ps("100"));
    assert_eq!(
        fill_changes(&result),
        vec![(asset("ETH"), change("USD", "-100", "0"))]
    );
}

#[test]
fn overflowing_credit_does_not_stop_another_currency() {
    let policy = short_policy(&[], SpotFundsLimitMode::TrackOnly);
    bucket(&policy, "ETH", "-1", "AAA", "100");
    adjust(
        &policy,
        &proceeds_change("ETH", None, "USD", AdjustmentAmount::Absolute(ps("50"))),
    )
    .unwrap();
    seed(
        &policy,
        acc(),
        asset("AAA"),
        &rust_decimal::Decimal::MAX.to_string(),
    );
    let result = movement(&policy, "ETH", "BTC", Side::Buy, "1", "0", None);
    assert!(result
        .account_blocks
        .iter()
        .any(|block| block.code == RejectCode::ArithmeticOverflow));
    assert_eq!(available(&policy, "USD"), ps("50"));
    assert_eq!(held_proceeds(&policy, "ETH"), None);
}

#[test]
fn extreme_short_sign_check_needs_no_representable_sum() {
    for with_bucket in [false, true] {
        let policy = short_policy(&[], SpotFundsLimitMode::TrackOnly);
        let min = rust_decimal::Decimal::MIN.to_string();
        // Set the extreme fields together through the public adjustment path.
        let mut inner = adj(asset("ETH"), Some(AdjustmentAmount::Absolute(ps(&min))));
        inner.held = Some(AdjustmentAmount::Absolute(ps("-2")));
        let mut mutations = Mutations::new();
        if with_bucket {
            let before = holdings_of(&policy, acc(), &asset("ETH"));
            let error = run_proceeds_adjustment(
                &policy,
                acc(),
                &proceeds_adj(inner, "USD", AdjustmentAmount::Absolute(ps("100"))),
                &mut mutations,
            )
            .unwrap_err();
            assert!(error.iter().any(|reject| {
                reject.code == RejectCode::ArithmeticOverflow
                    && reject.details.contains("field net position")
            }));
            assert_eq!(holdings_of(&policy, acc(), &asset("ETH")), before);
            assert_eq!(held_proceeds(&policy, "ETH"), None);
        } else {
            run_adjustment_result(&policy, acc(), &inner, &mut mutations).unwrap();
        }
        assert!(!mutations.commit_all().failed());
        if !with_bucket {
            let result = run_report(
                &policy,
                &fee_only_report(
                    acc(),
                    instr("BTC", "ETH"),
                    Side::Buy,
                    "0",
                    false,
                    money_fee("-1", "ETH"),
                ),
            );
            assert!(result.account_blocks.is_empty());
            let before = holdings_of(&policy, acc(), &asset("ETH"));
            let bucket_before = held_proceeds(&policy, "ETH");
            let result = movement(&policy, "ETH", "USD", Side::Sell, "1", "100", None);
            assert!(result
                .account_blocks
                .iter()
                .any(|block| block.code == RejectCode::ArithmeticOverflow));
            assert_eq!(holdings_of(&policy, acc(), &asset("ETH")), before);
            assert_eq!(held_proceeds(&policy, "ETH"), bucket_before);
        }
    }
}

#[test]
fn admitted_round_trip_releases_half_of_the_settlement_bucket() {
    let policy = short_policy(&[("ETH", "2")], SpotFundsLimitMode::Enforce);
    seed(&policy, acc(), asset("ETH"), "1");
    let buy = order(instr("BTC", "ETH"), Side::Buy, "0.05", "20");
    let mut mutations = Mutations::new();
    pre_trade_check(&policy, &buy, &mut mutations).unwrap();
    assert!(!mutations.commit_all().failed());
    trade(
        &policy,
        &order(instr("ETH", "USD"), Side::Sell, "2", "2000"),
    );
    let report = make_report(
        acc(),
        buy.instrument,
        Side::Buy,
        Some(Trade {
            quantity: qty("0.05"),
            price: px("20"),
        }),
        TradeAmount::Quantity(qty("0.05")),
        true,
        Some(PreTradeLock::from_entries([(
            DEFAULT_POLICY_GROUP_ID,
            px("20"),
        )])),
    );
    assert!(run_report(&policy, &report).account_blocks.is_empty());
    trade(
        &policy,
        &order(instr("BTC", "ETH"), Side::Sell, "0.05", "20"),
    );
    assert_eq!(available(&policy, "ETH"), ps("-1"));
    assert_eq!(available(&policy, "USD"), ps("3000"));
    assert_eq!(held_proceeds(&policy, "ETH"), proceeds(&[("USD", "1000")]));
}

#[test]
fn released_proceeds_are_not_projected_by_the_currency_position_limit() {
    for settlement_cover in [false, true] {
        let mut configured = settings(0);
        configured.set_global_limit_mode(SpotFundsLimitMode::TrackOnly);
        configured.set_position_limit(acc(), asset("USD"), RuleMode::Reject, Some(qty("10")));
        let policy = build_policy_from_settings(configured, None);
        bucket(&policy, "ETH", "-1", "USD", "100");
        if settlement_cover {
            seed(&policy, acc(), asset("BTC"), "1");
            movement(&policy, "BTC", "ETH", Side::Sell, "1", "1", None);
        } else {
            movement(&policy, "ETH", "BTC", Side::Buy, "1", "0", None);
        }
        assert_eq!(available(&policy, "USD"), ps("100"));
    }
}

#[test]
fn concurrent_sales_and_settlement_covers_keep_exact_proceeds() {
    let policy = short_policy(&[], SpotFundsLimitMode::TrackOnly);
    bucket(&policy, "ETH", "-1", "USD", "100");
    seed(&policy, acc(), asset("BTC"), "64");
    std::thread::scope(|scope| {
        for side in [true, false, true, false] {
            let policy = &policy;
            scope.spawn(move || {
                for _ in 0..32 {
                    let result = if side {
                        movement(policy, "ETH", "USD", Side::Sell, "1", "100", None)
                    } else {
                        movement(policy, "BTC", "ETH", Side::Sell, "1", "1", None)
                    };
                    assert!(result.account_blocks.is_empty());
                }
            });
        }
    });
    let position = available(&policy, "ETH");
    let held = held_proceeds(&policy, "ETH")
        .unwrap_or_default()
        .get(&asset("USD"))
        .copied()
        .unwrap_or(PositionSize::ZERO);
    assert_eq!(
        held,
        PositionSize::new(
            px("100")
                .to_decimal()
                .checked_mul((-position).max(PositionSize::ZERO).to_decimal())
                .unwrap()
        )
    );
    assert_eq!(
        available(&policy, "USD").checked_add(held).unwrap(),
        ps("6500")
    );
}

#[test]
fn concurrent_reverse_pairs_conserve_each_currency() {
    let policy = short_policy(&[], SpotFundsLimitMode::TrackOnly);
    bucket(&policy, "ETH", "-1", "USD", "100");
    seed(&policy, acc(), asset("BTC"), "1000");
    std::thread::scope(|scope| {
        for (base, cash) in [("BTC", "ETH"), ("ETH", "BTC")] {
            let policy = &policy;
            scope.spawn(move || {
                for _ in 0..64 {
                    assert!(movement(policy, base, cash, Side::Sell, "1", "1", None)
                        .account_blocks
                        .is_empty());
                }
            });
        }
    });
    let mut total = BTreeMap::new();
    for code in ["BTC", "ETH", "USD"] {
        total.insert(asset(code), available(&policy, code));
    }
    for code in ["BTC", "ETH", "USD"] {
        if let Some(bucket) = held_proceeds(&policy, code) {
            assert!(available(&policy, code) < PositionSize::ZERO);
            for (currency, amount) in bucket {
                let value = total.entry(currency).or_insert(PositionSize::ZERO);
                *value = value.checked_add(amount).unwrap();
            }
        }
    }
    let tolerance = ps("0.000000000000000001");
    for (currency, initial) in [("BTC", "1000"), ("ETH", "-1"), ("USD", "100")] {
        assert!(
            total[&asset(currency)]
                .checked_sub(ps(initial))
                .unwrap()
                .to_decimal()
                .abs()
                <= tolerance.to_decimal()
        );
    }
}

#[test]
fn final_reservation_release_and_credit_both_reach_the_underlying() {
    let policy = short_policy(&[], SpotFundsLimitMode::TrackOnly);
    bucket(&policy, "ETH", "-1", "BTC", "2");
    seed(&policy, acc(), asset("BTC"), "2");
    let open = order(instr("BTC", "ETH"), Side::Sell, "2", "1");
    let mut mutations = Mutations::new();
    pre_trade_check(&policy, &open, &mut mutations).unwrap();
    assert!(!mutations.commit_all().failed());
    let report = make_report(
        acc(),
        open.instrument,
        Side::Sell,
        Some(Trade {
            quantity: qty("1"),
            price: px("1"),
        }),
        TradeAmount::Quantity(qty("2")),
        true,
        Some(PreTradeLock::from_entries([(
            DEFAULT_POLICY_GROUP_ID,
            px("1"),
        )])),
    );
    let result = run_report(&policy, &report);
    assert!(result.account_blocks.is_empty());
    let delta = result
        .account_adjustments
        .iter()
        .filter(|entry| entry.entry.asset == asset("BTC"))
        .filter_map(|entry| entry.entry.balance)
        .fold(PositionSize::ZERO, |total, amount| {
            total.checked_add(amount.delta).unwrap()
        });
    assert_eq!(delta, ps("3"));
    assert_eq!(available(&policy, "BTC"), ps("3"));
}

#[test]
fn published_engine_state_seeds_a_new_engine() {
    let build = || {
        let builder =
            crate::Engine::builder::<TestOrder, TestReport, ProceedsAdjustment>().full_sync();
        let mut configured = settings(0);
        configured.set_global_limit_mode(SpotFundsLimitMode::TrackOnly);
        let policy: TestPolicy = SpotFundsPolicy::new(configured, None, builder.storage_builder());
        let holdings = policy.holdings.clone();
        let buckets = policy.short_proceeds.clone();
        (
            builder.pre_trade(policy).build().unwrap(),
            holdings,
            buckets,
        )
    };
    let (engine, holdings, buckets) = build();
    engine
        .apply_account_adjustment(
            acc(),
            &[proceeds_adj(
                adj(asset("BTC"), Some(AdjustmentAmount::Absolute(ps("2")))),
                "USD",
                AdjustmentAmount::Absolute(ps("0")),
            )],
        )
        .unwrap();
    let mut balances = BTreeMap::from([(asset("BTC"), ps("2"))]);
    let mut proceeds: BTreeMap<Asset, BTreeMap<Asset, PositionSize>> = BTreeMap::new();
    for (base, cash, side, quantity, price) in [
        ("ETH", "USD", Side::Sell, "1", "2000"),
        ("ETH", "EUR", Side::Sell, "1", "1800"),
        ("BTC", "ETH", Side::Sell, "1", "0.4"),
    ] {
        let report = make_report(
            acc(),
            instr(base, cash),
            side,
            Some(Trade {
                quantity: qty(quantity),
                price: px(price),
            }),
            TradeAmount::Quantity(qty("0")),
            false,
            Some(PreTradeLock::from_entries([(
                DEFAULT_POLICY_GROUP_ID,
                px(price),
            )])),
        );
        let result = engine.apply_execution_report(&report);
        assert!(result.account_blocks.is_empty());
        for outcome in result.account_adjustments {
            let entry = outcome.entry;
            if let Some(balance) = entry.balance {
                let total = balances
                    .entry(entry.asset.clone())
                    .or_insert(PositionSize::ZERO);
                *total = total.checked_add(balance.delta).unwrap();
            }
            if let Some(change) = entry.short_proceeds {
                let total = proceeds
                    .entry(entry.asset)
                    .or_default()
                    .entry(change.currency)
                    .or_insert(PositionSize::ZERO);
                *total = total.checked_add(change.amount.delta).unwrap();
            }
        }
    }
    let (restored, restored_holdings, restored_buckets) = build();
    for code in ["BTC", "ETH", "USD", "EUR"] {
        let key = (acc(), asset(code));
        let balance = balances.get(&key.1).copied().unwrap_or(PositionSize::ZERO);
        let mut bucket = proceeds.get(&key.1).cloned().unwrap_or_default();
        bucket.retain(|_, amount| !amount.is_zero());
        let currencies = if bucket.is_empty() {
            BTreeMap::from([(asset("USD"), PositionSize::ZERO)])
        } else {
            bucket
        };
        let mut first = true;
        for (currency, amount) in currencies {
            let mut inner = adj(
                key.1.clone(),
                first.then_some(AdjustmentAmount::Absolute(balance)),
            );
            if first {
                inner.held = Some(AdjustmentAmount::Absolute(ps("0")));
                inner.incoming = Some(AdjustmentAmount::Absolute(ps("0")));
            }
            let adjustment = crate::WithAccountAdjustmentBalanceShortProceeds {
                inner,
                short_proceeds: crate::AccountAdjustmentShortProceeds {
                    cost_basis: None,
                    currency,
                    amount: AdjustmentAmount::Absolute(amount),
                },
            };
            restored
                .apply_account_adjustment(acc(), &[adjustment])
                .unwrap();
            first = false;
        }
        let values = |h: Holdings| (h.available(), h.held(), h.incoming());
        assert_eq!(
            holdings
                .with(&key, |h| values(*h))
                .unwrap_or_else(|| values(Holdings::zero())),
            restored_holdings
                .with(&key, |h| values(*h))
                .unwrap_or_else(|| values(Holdings::zero()))
        );
        assert_eq!(
            buckets.with(&key, Clone::clone),
            restored_buckets.with(&key, Clone::clone)
        );
    }
}

#[test]
fn proceeds_are_held_until_covered_and_covers_settle_the_difference() {
    let btc_usd = instr("BTC", "USD");
    let policy = short_policy(&[("BTC", "2")], SpotFundsLimitMode::Enforce);

    let sale = trade(&policy, &order(btc_usd.clone(), Side::Sell, "2", "100"));
    assert_eq!(held_proceeds(&policy, "BTC"), proceeds(&[("USD", "200")]));
    assert_eq!(available(&policy, "USD"), PositionSize::ZERO);
    assert_eq!(
        fill_changes(&sale),
        vec![(asset("BTC"), priced_change("USD", "200", "200"))]
    );

    // A dearer cover needs no free cash and takes the shortfall from it.
    let dear = trade(&policy, &order(btc_usd.clone(), Side::Buy, "1", "150"));
    assert_eq!(held_proceeds(&policy, "BTC"), proceeds(&[("USD", "100")]));
    assert_eq!(available(&policy, "USD"), ps("-50"));
    assert_eq!(
        fill_changes(&dear),
        vec![(asset("BTC"), priced_change("USD", "-100", "100"))]
    );

    // With free cash negative, the last cover still passes and its gain
    // returns to free cash.
    trade(&policy, &order(btc_usd, Side::Buy, "1", "80"));
    assert_eq!(held_proceeds(&policy, "BTC"), None);
    assert_eq!(available(&policy, "USD"), ps("-30"));
    assert_eq!(available(&policy, "BTC"), PositionSize::ZERO);
}

#[test]
fn a_sale_from_a_long_position_holds_only_its_short_part() {
    let aapl_usd = instr("AAPL", "USD");
    let policy = short_policy(&[("AAPL", "10")], SpotFundsLimitMode::Enforce);
    seed(&policy, acc(), asset("AAPL"), "4");
    trade(&policy, &order(aapl_usd.clone(), Side::Sell, "10", "50"));
    assert_eq!(available(&policy, "USD"), ps("200"));
    assert_eq!(held_proceeds(&policy, "AAPL"), proceeds(&[("USD", "300")]));

    // A buy beyond the short releases everything and the rest goes long.
    seed(&policy, acc(), asset("USD"), "1000");
    trade(&policy, &order(aapl_usd, Side::Buy, "8", "40"));
    assert_eq!(held_proceeds(&policy, "AAPL"), None);
    assert_eq!(available(&policy, "USD"), ps("980"));
    assert_eq!(available(&policy, "AAPL"), ps("2"));
}

#[test]
fn a_cover_in_another_currency_pays_from_that_currency() {
    let policy = short_policy(&[("AAPL", "10")], SpotFundsLimitMode::Enforce);
    trade(
        &policy,
        &order(instr("AAPL", "USD"), Side::Sell, "10", "100"),
    );
    trade(&policy, &order(instr("AAPL", "EUR"), Side::Buy, "10", "90"));
    assert_eq!(held_proceeds(&policy, "AAPL"), None);
    assert_eq!(available(&policy, "EUR"), ps("-900"));
    assert_eq!(available(&policy, "USD"), ps("1000"));
}

#[test]
fn covers_release_every_currency_in_proportion_and_the_last_one_the_rest() {
    let policy = short_policy(&[("AAPL", "3")], SpotFundsLimitMode::Enforce);
    trade(
        &policy,
        &order(instr("AAPL", "USD"), Side::Sell, "1", "100"),
    );
    trade(&policy, &order(instr("AAPL", "EUR"), Side::Sell, "2", "50"));
    assert_eq!(
        held_proceeds(&policy, "AAPL"),
        proceeds(&[("EUR", "100"), ("USD", "100")])
    );

    let third = ps("100")
        .to_decimal()
        .checked_div(ps("3").to_decimal())
        .map(PositionSize::new)
        .expect("a third of the proceeds");
    let left = ps("100").checked_sub(third).expect("the rest");
    let first = trade(&policy, &order(instr("AAPL", "USD"), Side::Buy, "1", "90"));
    assert_eq!(
        fill_changes(&first),
        vec![
            (
                asset("AAPL"),
                ShortProceedsOutcome {
                    cost_basis: Some(crate::param::CashFlow::new(left.to_decimal())),
                    currency: asset("EUR"),
                    amount: OutcomeAmount {
                        delta: -third,
                        absolute: left,
                    },
                },
            ),
            (
                asset("AAPL"),
                ShortProceedsOutcome {
                    cost_basis: Some(crate::param::CashFlow::new(left.to_decimal())),
                    currency: asset("USD"),
                    amount: OutcomeAmount {
                        delta: -third,
                        absolute: left,
                    },
                },
            ),
        ],
        "each currency gets its own entry of the shorted asset"
    );
    assert_eq!(available(&policy, "EUR"), third);

    trade(&policy, &order(instr("AAPL", "USD"), Side::Buy, "2", "90"));
    assert_eq!(held_proceeds(&policy, "AAPL"), None);
    assert_eq!(available(&policy, "EUR"), ps("100"));
    assert_eq!(available(&policy, "USD"), ps("-170"));
}

#[test]
fn only_the_part_of_a_buy_beyond_the_short_needs_free_cash() {
    let aapl_usd = instr("AAPL", "USD");
    let policy = short_policy(&[("AAPL", "5")], SpotFundsLimitMode::Enforce);
    trade(&policy, &order(aapl_usd.clone(), Side::Sell, "5", "100"));

    let mut mutations = Mutations::with_capacity(2);
    let rejects = pre_trade_check(
        &policy,
        &order(aapl_usd.clone(), Side::Buy, "6", "100"),
        &mut mutations,
    )
    .expect_err("the excess of the cover needs free cash");
    assert_eq!(rejects[0].code, RejectCode::InsufficientFunds);
    assert!(!mutations.rollback_all().failure().failed());

    seed(&policy, acc(), asset("USD"), "100");
    let mut mutations = Mutations::with_capacity(2);
    pre_trade_check(
        &policy,
        &order(aapl_usd.clone(), Side::Buy, "6", "100"),
        &mut mutations,
    )
    .expect("free cash pays for the excess");
    assert!(!mutations.rollback_all().failure().failed());

    // A pending cover claims the short: the next buy is all excess.
    let mut pending = Mutations::with_capacity(2);
    pre_trade_check(
        &policy,
        &order(aapl_usd.clone(), Side::Buy, "5", "100"),
        &mut pending,
    )
    .expect("the cover needs no free cash");
    let mut mutations = Mutations::with_capacity(2);
    let rejects = pre_trade_check(
        &policy,
        &order(aapl_usd, Side::Buy, "2", "100"),
        &mut mutations,
    )
    .expect_err("the short is already covered");
    assert_eq!(rejects[0].code, RejectCode::InsufficientFunds);
    assert!(!mutations.rollback_all().failure().failed());
    assert!(!pending.rollback_all().failure().failed());
}

#[test]
fn a_short_sale_with_negative_free_cash_is_restricted_per_mode() {
    for mode in [
        SpotFundsLimitMode::Enforce,
        SpotFundsLimitMode::ReviewWithHold,
        SpotFundsLimitMode::ReviewWithoutHold,
        SpotFundsLimitMode::TrackOnly,
    ] {
        let mut configured = settings(0);
        configured.set_global_limit_mode(mode);
        configured.set_short_limit(acc(), asset("AAPL"), RuleMode::Reject, Some(qty("10")));
        let engine = order_review_engine(configured);
        seed_balance_via_engine(&engine, acc(), asset("USD"), ps("-10"));
        seed_balance_via_engine(&engine, acc(), asset("AAPL"), ps("1"));
        let sale = order(instr("AAPL", "USD"), Side::Sell, "2", "100");

        let dry = engine.execute_pre_trade_dry_run(sale.clone());
        let live = engine.execute_pre_trade(sale.clone());
        match mode {
            SpotFundsLimitMode::Enforce => {
                assert!(!dry.is_pass());
                let rejects = live.err().expect("the short sale must reject");
                assert_eq!(rejects[0].code, RejectCode::ShortSaleRestriction);
            }
            SpotFundsLimitMode::ReviewWithHold | SpotFundsLimitMode::ReviewWithoutHold => {
                assert!(dry.is_pass());
                assert_eq!(dry.reviews().len(), 1);
                assert_eq!(dry.reviews()[0].code, RejectCode::ShortSaleRestriction);
                let mut live = live.expect("a review mode only marks the sale");
                assert_eq!(live.reviews(), dry.reviews());
                live.rollback();
            }
            SpotFundsLimitMode::TrackOnly => {
                assert!(dry.is_pass() && dry.reviews().is_empty());
                let mut live = live.expect("track-only passes the sale");
                assert!(live.reviews().is_empty());
                live.rollback();
            }
        }

        // A sale within the long position opens no short.
        let long_sale = order(instr("AAPL", "USD"), Side::Sell, "1", "100");
        let mut live = engine
            .execute_pre_trade(long_sale)
            .expect("a sale from the long position passes");
        assert!(live.reviews().is_empty());
        live.rollback();

        // A drop-copy reports a sale that already happened.
        let mut copied = engine
            .apply_drop_copy(sale)
            .expect("a drop-copy is never restricted");
        copied.rollback();
    }
}

#[test]
fn an_instrument_settling_in_its_own_asset_holds_no_proceeds() {
    let policy = short_policy(&[("USD", "100")], SpotFundsLimitMode::Enforce);
    trade(&policy, &order(instr("USD", "USD"), Side::Sell, "10", "1"));
    assert_eq!(held_proceeds(&policy, "USD"), None);
}

fn assert_own_asset_report(
    side: Side,
    reserved: Option<&str>,
    fill: &str,
    fee: bool,
    short: bool,
    available: &str,
) {
    let policy = short_policy(&[], SpotFundsLimitMode::TrackOnly);
    if short {
        bucket(&policy, "ETH", "-1", "USD", "100");
        bucket(&policy, "ETH", "-1", "EUR", "90");
    } else {
        seed_with_avg(&policy, acc(), asset("ETH"), "100", px("1"));
    }
    if let Some(quantity) = reserved {
        let open = order(instr("ETH", "ETH"), side, quantity, "1");
        let mut mutations = Mutations::new();
        pre_trade_check(&policy, &open, &mut mutations).unwrap();
        assert!(!mutations.commit_all().failed());
        let slot = holdings_of(&policy, acc(), &asset("ETH")).unwrap();
        assert_eq!(slot.available(), ps("90"));
        assert_eq!(slot.held(), ps(quantity));
        assert_eq!(slot.incoming(), ps(quantity));
    }
    let before = holdings_of(&policy, acc(), &asset("ETH")).unwrap();
    let mut report = make_report(
        acc(),
        instr("ETH", "ETH"),
        side,
        Some(Trade {
            quantity: qty(fill),
            price: px("0.5"),
        }),
        TradeAmount::Quantity(qty(reserved.unwrap_or("0"))),
        true,
        Some(PreTradeLock::from_entries([(
            DEFAULT_POLICY_GROUP_ID,
            px("1"),
        )])),
    );
    if fee {
        report.fee = Some(money_fee("1", "ETH"));
    }
    let result = run_report(&policy, &report);
    assert!(
        result.account_blocks.is_empty(),
        "{:?}",
        result.account_blocks
    );
    let after = holdings_of(&policy, acc(), &asset("ETH")).unwrap();
    assert_eq!(after.available(), ps(available));
    assert_eq!(after.held(), PositionSize::ZERO);
    assert_eq!(after.incoming(), PositionSize::ZERO);
    let entries: Vec<_> = result
        .account_adjustments
        .iter()
        .map(|outcome| &outcome.entry)
        .filter(|entry| entry.asset == asset("ETH"))
        .collect();
    assert_eq!(entries.len(), if short { 2 } else { 1 });
    let entry = entries[0];
    for (amount, old, stored) in [
        (entry.balance, before.available(), after.available()),
        (entry.held, before.held(), after.held()),
        (entry.incoming, before.incoming(), after.incoming()),
    ] {
        let delta = stored.checked_sub(old).unwrap();
        if let Some(amount) = amount {
            assert_eq!(amount.delta, delta);
            assert_eq!(amount.absolute, stored);
        } else {
            assert_eq!(delta, PositionSize::ZERO);
        }
    }
    if short {
        assert_eq!(held_proceeds(&policy, "ETH"), None);
        assert_eq!(
            fill_changes(&result),
            vec![
                (asset("ETH"), change("EUR", "-90", "0")),
                (asset("ETH"), change("USD", "-100", "0")),
            ]
        );
        let further = entries[1];
        assert!(further.balance.is_none());
        assert!(further.held.is_none());
        assert!(further.incoming.is_none());
        assert!(further.realized_pnl.is_none());
        assert!(further.average_entry_price.is_none());
    } else {
        if side == Side::Sell {
            assert!(entry.realized_pnl.is_some());
            assert_eq!(after.realized_pnl(), Some(pnl_value("-6")));
            assert_eq!(after.avg_entry_price(), Some(px("1")));
        }
        assert!(entry.average_entry_price.is_some());
    }
}

#[test]
fn own_asset_unreserved_buy_publishes_one_final_balance() {
    assert_own_asset_report(Side::Buy, None, "10", false, false, "105");
}

#[test]
fn own_asset_reserved_buy_at_changed_price_publishes_final_fields() {
    assert_own_asset_report(Side::Buy, Some("10"), "10", false, false, "105");
}

#[test]
fn own_asset_sale_with_fee_publishes_one_net_balance() {
    assert_own_asset_report(Side::Sell, None, "10", true, false, "94");
}

#[test]
fn own_asset_partial_final_fill_merges_released_reservation() {
    assert_own_asset_report(Side::Buy, Some("10"), "4", false, false, "102");
}

#[test]
fn own_asset_short_close_publishes_second_currency_on_proceeds_only_entry() {
    assert_own_asset_report(Side::Buy, None, "10", false, true, "4");
}

fn proceeds_change(
    asset_code: &str,
    balance: Option<&str>,
    currency: &str,
    amount: AdjustmentAmount,
) -> ProceedsAdjustment {
    proceeds_adj(
        all_fields_adj(
            asset(asset_code),
            balance.map(|value| AdjustmentAmount::Absolute(ps(value))),
            None,
            None,
        ),
        currency,
        amount,
    )
}

fn adjust(
    policy: &TestPolicy,
    adjustment: &ProceedsAdjustment,
) -> Result<crate::pretrade::PolicyAccountAdjustmentResult, crate::pretrade::Rejects> {
    let mut mutations = Mutations::with_capacity(2);
    let result = run_proceeds_adjustment(policy, acc(), adjustment, &mut mutations);
    if result.is_ok() {
        assert!(!mutations.commit_all().failed());
    } else {
        assert!(!mutations.rollback_all().failure().failed());
    }
    result
}

fn assert_without_short(rejects: &crate::pretrade::Rejects) {
    assert_eq!(rejects[0].code, RejectCode::InvalidFieldValue);
    assert_eq!(
        rejects[0].reason,
        "short-sale proceeds held without a short position"
    );
}

#[test]
fn adjustments_set_proceeds_only_for_an_open_short() {
    let policy = short_policy(&[], SpotFundsLimitMode::Enforce);
    let rejects = adjust(
        &policy,
        &proceeds_change("AAPL", None, "USD", AdjustmentAmount::Absolute(ps("100"))),
    )
    .expect_err("a flat position holds no proceeds");
    assert_without_short(&rejects);
    assert_eq!(held_proceeds(&policy, "AAPL"), None);

    let result = adjust(
        &policy,
        &proceeds_change(
            "AAPL",
            Some("-5"),
            "USD",
            AdjustmentAmount::Absolute(ps("500")),
        ),
    )
    .expect("a short holds proceeds");
    assert_eq!(
        reported_changes(&result.account_adjustments),
        vec![(asset("AAPL"), change("USD", "500", "500"))]
    );
    adjust(
        &policy,
        &proceeds_change("AAPL", None, "EUR", AdjustmentAmount::Delta(ps("10"))),
    )
    .expect("a delta adds to a currency");
    assert_eq!(
        held_proceeds(&policy, "AAPL"),
        proceeds(&[("EUR", "10"), ("USD", "500")])
    );

    let rejects = adjust(
        &policy,
        &proceeds_change("AAPL", None, "USD", AdjustmentAmount::Delta(ps("-501"))),
    )
    .expect_err("proceeds never go negative");
    assert_eq!(rejects[0].code, RejectCode::InvalidFieldValue);

    // Flattening the short must clear every currency in the same adjustment.
    let mut mutations = Mutations::with_capacity(1);
    let rejects = run_adjustment_result(
        &policy,
        acc(),
        &adj(
            asset("AAPL"),
            Some(AdjustmentAmount::Absolute(PositionSize::ZERO)),
        ),
        &mut mutations,
    )
    .expect_err("proceeds remain held");
    assert_without_short(&rejects);
    assert!(!mutations.rollback_all().failure().failed());
    let rejects = adjust(
        &policy,
        &proceeds_change(
            "AAPL",
            Some("0"),
            "USD",
            AdjustmentAmount::Absolute(PositionSize::ZERO),
        ),
    )
    .expect_err("EUR proceeds remain held");
    assert_without_short(&rejects);
    assert_eq!(
        held_proceeds(&policy, "AAPL"),
        proceeds(&[("EUR", "10"), ("USD", "500")])
    );
    assert_eq!(available(&policy, "AAPL"), ps("-5"));

    adjust(
        &policy,
        &proceeds_change(
            "AAPL",
            None,
            "EUR",
            AdjustmentAmount::Absolute(PositionSize::ZERO),
        ),
    )
    .expect("a short may drop a currency");
    adjust(
        &policy,
        &proceeds_change(
            "AAPL",
            Some("0"),
            "USD",
            AdjustmentAmount::Absolute(PositionSize::ZERO),
        ),
    )
    .expect("flattening with the last currency cleared");
    assert_eq!(held_proceeds(&policy, "AAPL"), None);
}

#[test]
fn a_rolled_back_adjustment_restores_the_proceeds() {
    let policy = short_policy(&[], SpotFundsLimitMode::Enforce);
    adjust(
        &policy,
        &proceeds_change(
            "AAPL",
            Some("-5"),
            "USD",
            AdjustmentAmount::Absolute(ps("500")),
        ),
    )
    .expect("a short holds proceeds");
    let mut mutations = Mutations::with_capacity(2);
    run_proceeds_adjustment(
        &policy,
        acc(),
        &proceeds_change(
            "AAPL",
            Some("0"),
            "USD",
            AdjustmentAmount::Absolute(PositionSize::ZERO),
        ),
        &mut mutations,
    )
    .expect("flattening clears the proceeds");
    assert_eq!(held_proceeds(&policy, "AAPL"), None);
    assert!(!mutations.rollback_all().failure().failed());
    assert_eq!(held_proceeds(&policy, "AAPL"), proceeds(&[("USD", "500")]));
    assert_eq!(available(&policy, "AAPL"), ps("-5"));
}

#[test]
fn held_proceeds_refuse_retirement() {
    let policy = short_policy(&[], SpotFundsLimitMode::Enforce);
    policy
        .short_proceeds
        .with_mut((acc(), asset("AAPL")), BTreeMap::new, |held, _| {
            held.insert(
                asset("USD"),
                super::super::short_proceeds::HeldProceeds {
                    amount: ps("1"),
                    cost: None,
                },
            );
        });
    let mut mutations = Mutations::new();
    assert_eq!(
        policy.retire_account_state(acc(), &mut mutations),
        Err(AccountRetirementRefusal::NonZeroState)
    );
}

fn adjustment_proceeds_rollback_case(
    initial: Option<&str>,
    settlement_price: Option<&str>,
    expected_held: &str,
    expected_missing: Option<&str>,
    expected_remaining: Option<&str>,
    expected_eth: &str,
) {
    let policy = short_policy(&[], SpotFundsLimitMode::TrackOnly);
    let engine = build_engine_with_spot_funds_policy();
    let control = crate::core::AccountControl::new(
        crate::core::AccountBlockHandle::from_inner(engine.inner.blocked_accounts.clone()),
        acc(),
    );
    seed(&policy, acc(), asset("BTC"), "1");
    seed(&policy, acc(), asset("ETH"), "0");
    seed(&policy, acc(), asset("USD"), "0");
    if let Some(initial) = initial {
        adjust(
            &policy,
            &proceeds_change(
                "ETH",
                Some("-1"),
                "USD",
                AdjustmentAmount::Absolute(ps(initial)),
            ),
        )
        .unwrap();
    }
    let mut mutations = Mutations::new();
    <TestPolicy as PreTradePolicy<TestOrder, TestReport, ProceedsAdjustment, FullSync>>::apply_account_adjustment(
        &policy,
        &AccountAdjustmentContext::new_test(control),
        acc(),
        &proceeds_change("ETH", Some("-1"), "USD", AdjustmentAmount::Delta(ps("2000"))),
        &mut mutations,
    ).unwrap();
    if let Some(price) = settlement_price {
        let report = movement(&policy, "BTC", "ETH", Side::Sell, "0.05", price, None);
        assert!(report.account_blocks.is_empty());
    }
    assert_eq!(
        held_proceeds(&policy, "ETH"),
        if expected_held == "0" {
            None
        } else {
            proceeds(&[("USD", expected_held)])
        }
    );
    assert!(engine.inner.blocked_accounts.account_block(acc()).is_none());
    assert!(!mutations.rollback_all().failure().failed());
    assert_eq!(available(&policy, "ETH"), ps(expected_eth));
    assert_eq!(
        held_proceeds(&policy, "ETH"),
        expected_remaining.map(|amount| BTreeMap::from([(asset("USD"), ps(amount))]))
    );
    let cause = engine.inner.blocked_accounts.account_block(acc());
    if let Some(missing) = expected_missing {
        let cause = cause.expect("released adjustment proceeds must block the account");
        assert_eq!(cause.policy, SPOT_FUNDS_POLICY_NAME);
        assert_eq!(cause.code, RejectCode::AccountBlocked);
        assert_eq!(
            cause.reason,
            "rejected adjustment could not take back released short-sale proceeds"
        );
        assert_eq!(
            cause.details,
            format!("asset ETH, currency USD, added 2000, held {expected_held}, missing {missing}")
        );
        assert!(!format!("{cause:?}").contains(&ACCOUNT.to_string()));
        let rejects = engine
            .start_pre_trade(order(instr("BTC", "USD"), Side::Sell, "0", "1"))
            .expect_err("rollback block must reject orders");
        assert!(rejects
            .iter()
            .any(|reject| reject.code == RejectCode::AccountBlocked));
    } else {
        assert!(cause.is_none(), "a complete rollback must not block");
    }
}

#[test]
fn blocking_own_asset_report_publishes_all_bucket_changes() {
    let policy = short_policy(&[], SpotFundsLimitMode::TrackOnly);
    bucket(&policy, "ETH", "-1", "USD", "100");
    bucket(&policy, "ETH", "-1", "EUR", "90");
    let before = available(&policy, "ETH");
    let result = movement(
        &policy,
        "ETH",
        "ETH",
        Side::Buy,
        "5",
        "-15845632502852867518708790067",
        None,
    );
    assert!(result
        .account_blocks
        .iter()
        .any(|block| block.code == RejectCode::ArithmeticOverflow));
    for (code, initial) in [
        ("ETH", before),
        ("USD", PositionSize::ZERO),
        ("EUR", PositionSize::ZERO),
    ] {
        let delta = result
            .account_adjustments
            .iter()
            .filter(|outcome| outcome.entry.asset == asset(code))
            .filter_map(|outcome| outcome.entry.balance)
            .fold(PositionSize::ZERO, |sum, amount| {
                sum.checked_add(amount.delta).unwrap()
            });
        assert_eq!(
            delta,
            available(&policy, code).checked_sub(initial).unwrap()
        );
    }
    assert_eq!(held_proceeds(&policy, "ETH"), None);
    assert_eq!(
        fill_changes(&result),
        vec![
            (asset("ETH"), change("EUR", "-90", "0")),
            (asset("ETH"), change("USD", "-100", "0")),
        ]
    );
    let applied = result
        .account_adjustments
        .iter()
        .find(|outcome| outcome.entry.asset == asset("ETH") && outcome.entry.balance.is_some())
        .unwrap();
    assert_eq!(
        applied.entry.short_proceeds,
        Some(change("EUR", "-90", "0"))
    );
    let additional = result
        .account_adjustments
        .iter()
        .find(|outcome| outcome.entry.short_proceeds == Some(change("USD", "-100", "0")))
        .unwrap();
    assert!(additional.entry.balance.is_none());
    assert!(additional.entry.held.is_none());
    assert!(additional.entry.incoming.is_none());
    assert!(additional.entry.realized_pnl.is_none());
    assert!(additional.entry.average_entry_price.is_none());
}

#[test]
fn own_asset_report_blocked_between_legs_publishes_one_holdings_entry() {
    let policy = short_policy(&[], SpotFundsLimitMode::TrackOnly);
    seed_with_avg(&policy, acc(), asset("ETH"), "100", px("1"));
    let mut mutations = Mutations::new();
    pre_trade_check(
        &policy,
        &order(instr("ETH", "ETH"), Side::Buy, "6", "1"),
        &mut mutations,
    )
    .unwrap();
    assert!(!mutations.commit_all().failed());

    // The settlement leg lifts `available` from 94 to one below the maximum,
    // so the underlying leg overflows and the release of the last unit fits.
    let result = run_report(
        &policy,
        &make_report(
            acc(),
            instr("ETH", "ETH"),
            Side::Buy,
            Some(Trade {
                quantity: qty("5"),
                price: px("-15845632502852867518708790047"),
            }),
            TradeAmount::Quantity(qty("6")),
            true,
            Some(PreTradeLock::from_entries([(
                DEFAULT_POLICY_GROUP_ID,
                px("1"),
            )])),
        ),
    );
    assert_eq!(result.account_blocks.len(), 1);
    assert_eq!(
        result.account_blocks[0].code,
        RejectCode::ArithmeticOverflow
    );

    let max = ps("79228162514264337593543950335");
    let after = holdings_of(&policy, acc(), &asset("ETH")).unwrap();
    assert_eq!(after.available(), max);
    assert_eq!(after.held(), PositionSize::ZERO);
    assert_eq!(after.incoming(), ps("5"));
    assert_eq!(result.account_adjustments.len(), 1);
    let entry = &result.account_adjustments[0].entry;
    assert_eq!(
        entry.balance,
        Some(OutcomeAmount {
            delta: max.checked_sub(ps("94")).unwrap(),
            absolute: max,
        })
    );
    assert_eq!(
        entry.held,
        Some(OutcomeAmount {
            delta: ps("-6"),
            absolute: PositionSize::ZERO,
        })
    );
    assert_eq!(
        entry.incoming,
        Some(OutcomeAmount {
            delta: ps("-1"),
            absolute: ps("5"),
        })
    );
}

fn shortfall_with_existing_cause(case: u8) {
    let policy = build_policy_with_market_data(instr("USD", "ETH"), px("1"), 0);
    let market = &policy.market_orders.as_ref().unwrap().market_data;
    let id = market.register(instr("EUR", "ETH")).unwrap();
    market
        .push(id, Quote::new().with_mark(px("1")), Duration::ZERO)
        .unwrap();
    policy
        .settings
        .update::<std::convert::Infallible>(|settings| {
            settings
                .set_pnl_global_barriers([SpotFundsPnlBoundsBarrier {
                    currency: asset("ETH"),
                    lower_bound: Some(pnl_value("-3")),
                    upper_bound: None,
                    mode: RuleMode::Reject,
                }])
                .unwrap();
            Ok(())
        })
        .unwrap();
    let engine = build_engine_with_spot_funds_policy();
    let control = crate::core::AccountControl::new(
        crate::core::AccountBlockHandle::from_inner(engine.inner.blocked_accounts.clone()),
        acc(),
    );
    let ctx = AccountAdjustmentContext::new(control.clone(), acc());
    seed_with_avg(&policy, acc(), asset("BTC"), "1", px("100"));
    let mut mutations = Mutations::new();
    if case == 0 {
        <TestPolicy as PreTradePolicy<TestOrder, TestReport, AccountPnlAdjustment, FullSync>>::apply_account_adjustment(
            &policy, &ctx, acc(), &account_pnl_adjustment(crate::PnlState::Value(pnl_value("100"))), &mut mutations).unwrap();
        assert!(!mutations.commit_all().failed());
        mutations = Mutations::new();
        <TestPolicy as PreTradePolicy<TestOrder, TestReport, AccountPnlAdjustment, FullSync>>::apply_account_adjustment(
            &policy, &ctx, acc(), &account_pnl_adjustment(crate::PnlState::Value(Pnl::ZERO)), &mut mutations).unwrap();
    }
    for (currency, amount) in [("USD", "2000"), ("EUR", "3000")]
        .into_iter()
        .take(if case == 1 { 2 } else { 1 })
    {
        let mut adjustment = proceeds_change(
            "ETH",
            Some("-1"),
            currency,
            AdjustmentAmount::Delta(ps(amount)),
        );
        adjustment.short_proceeds.cost_basis =
            Some(crate::param::CashFlow::new(ps(amount).to_decimal()));
        <TestPolicy as PreTradePolicy<TestOrder, TestReport, ProceedsAdjustment, FullSync>>::apply_account_adjustment(
            &policy, &ctx, acc(), &adjustment, &mut mutations).unwrap();
    }
    let report = movement(&policy, "BTC", "ETH", Side::Sell, "0.05", "20", None);
    if case == 0 {
        assert_eq!(
            account_pnl_state_of(&policy, acc()),
            Some(crate::PnlState::Value(pnl_value("-4.00")))
        );
        let block = report
            .account_blocks
            .into_iter()
            .find(|block| block.provenance().is_some())
            .expect("assertion-owned barrier breach");
        control.block(block);
    } else if case == 2 {
        control.block(
            crate::pretrade::AccountBlock::new(
                "Operator",
                RejectCode::SystemUnavailable,
                "manual review",
                "original",
            )
            .with_user_data(7),
        );
    }
    <TestPolicy as PreTradePolicy<TestOrder, TestReport, ProceedsAdjustment, FullSync>>::apply_account_adjustment(
        &policy, &ctx, acc(), &proceeds_change("ETH", None, "USD", AdjustmentAmount::Delta(ps("-1"))), &mut mutations).expect_err("the last batch entry must reject");
    assert!(!mutations.rollback_all().failure().failed());
    assert_eq!(held_proceeds(&policy, "ETH"), None);
    assert_eq!(available(&policy, "USD"), ps("2000"));
    assert_eq!(available(&policy, "ETH"), ps("1"));
    assert_eq!(available(&policy, "BTC"), ps("0.95"));
    if case == 0 {
        assert_eq!(
            account_pnl_state_of(&policy, acc()),
            Some(crate::PnlState::Value(pnl_value("96")))
        );
    }
    let cause = engine
        .inner
        .blocked_accounts
        .account_block(acc())
        .expect("shortfall must survive rollback");
    assert!(
        cause
            .details
            .contains("currency USD, added 2000, held 0, missing 2000"),
        "{}",
        cause.details
    );
    assert_eq!(cause.provenance(), None);
    if case == 1 {
        assert!(
            cause
                .details
                .contains("currency EUR, added 3000, held 0, missing 3000"),
            "{}",
            cause.details
        );
        assert_eq!(available(&policy, "EUR"), ps("3000"));
    } else if case == 2 {
        assert_eq!(
            (
                cause.policy.as_str(),
                cause.code,
                cause.reason.as_str(),
                cause.user_data
            ),
            (
                "Operator",
                RejectCode::SystemUnavailable,
                "manual review",
                7
            )
        );
    }
}

#[test]
fn shortfall_survives_batch_pnl_rollback() {
    shortfall_with_existing_cause(0);
}

#[test]
fn shortfall_preserves_both_missing_amounts() {
    shortfall_with_existing_cause(1);
}

#[test]
fn shortfall_preserves_operator_cause() {
    shortfall_with_existing_cause(2);
}

#[test]
fn adjustment_proceeds_rollback_full_shortfall_blocks_account() {
    adjustment_proceeds_rollback_case(None, Some("20"), "0", Some("2000"), None, "1");
}

#[test]
fn adjustment_proceeds_rollback_partial_shortfall_blocks_account() {
    adjustment_proceeds_rollback_case(None, Some("5"), "1500.00", Some("500.00"), None, "0.25");
}

#[test]
fn adjustment_proceeds_rollback_without_fill_does_not_block() {
    adjustment_proceeds_rollback_case(None, None, "2000", None, None, "0");
}

#[test]
fn adjustment_proceeds_rollback_with_sufficient_remainder_does_not_block() {
    adjustment_proceeds_rollback_case(Some("2000"), Some("5"), "3000", None, Some("1000"), "-0.75");
}

proptest! {
    #![proptest_config(config(CASES))]

    // Free cash and held proceeds together move only by what the trades pay,
    // and a buy pays from free cash only for its part beyond the short.
    #[test]
    fn covers_conserve_funds_and_never_need_cash_within_the_short(
        short in 1i64..=20,
        sale_price in 1i64..=1_000,
        cover in 1i64..=40,
        cover_price in 1i64..=1_000,
        cash in -5_000i64..=5_000,
    ) {
        let aapl_usd = instr("AAPL", "USD");
        let policy = short_policy(&[("AAPL", "20")], SpotFundsLimitMode::Enforce);
        trade(&policy, &order(aapl_usd.clone(), Side::Sell, &short.to_string(), &sale_price.to_string()));
        seed(&policy, acc(), asset("USD"), &cash.to_string());

        let buy = order(aapl_usd.clone(), Side::Buy, &cover.to_string(), &cover_price.to_string());
        let cost = PositionSize::new(rust_decimal::Decimal::from(cover * cover_price));
        let covered = cover.min(short);
        let excess = if covered == cover {
            PositionSize::ZERO
        } else {
            let share = cost
                .to_decimal()
                .checked_mul(rust_decimal::Decimal::from(covered))
                .and_then(|value| value.checked_div(rust_decimal::Decimal::from(cover)))
                .map(PositionSize::new)
                .expect("cover cost");
            cost.checked_sub(share).expect("excess")
        };
        let funded = excess.is_zero() || excess <= PositionSize::new(rust_decimal::Decimal::from(cash));
        let mut mutations = Mutations::with_capacity(2);
        let verdict = pre_trade_check(&policy, &buy, &mut mutations);
        prop_assert_eq!(verdict.is_ok(), funded);
        prop_assert!(!mutations.rollback_all().failure().failed());
        if !funded {
            return Ok(());
        }
        trade(&policy, &buy);
        let bucket = held_proceeds(&policy, "AAPL")
            .and_then(|held| held.get(&asset("USD")).copied())
            .unwrap_or(PositionSize::ZERO);
        let total = available(&policy, "USD").checked_add(bucket).expect("total funds");
        prop_assert_eq!(
            total,
            PositionSize::new(rust_decimal::Decimal::from(cash + short * sale_price))
                .checked_sub(cost)
                .expect("expected total")
        );
        prop_assert_eq!(bucket.is_zero(), cover >= short);
    }
}

fn priced_change(currency: &str, delta: &str, absolute: &str) -> ShortProceedsOutcome {
    ShortProceedsOutcome {
        cost_basis: Some(crate::param::CashFlow::new(ps(absolute).to_decimal())),
        ..change(currency, delta, absolute)
    }
}
