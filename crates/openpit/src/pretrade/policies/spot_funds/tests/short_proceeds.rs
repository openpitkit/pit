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
        .with(&(acc(), asset(shorted)), Clone::clone)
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

#[test]
fn proceeds_are_held_until_covered_and_covers_settle_the_difference() {
    let btc_usd = instr("BTC", "USD");
    let policy = short_policy(&[("BTC", "2")], SpotFundsLimitMode::Enforce);

    let sale = trade(&policy, &order(btc_usd.clone(), Side::Sell, "2", "100"));
    assert_eq!(held_proceeds(&policy, "BTC"), proceeds(&[("USD", "200")]));
    assert_eq!(available(&policy, "USD"), PositionSize::ZERO);
    assert_eq!(
        fill_changes(&sale),
        vec![(asset("BTC"), change("USD", "200", "200"))]
    );

    // A dearer cover needs no free cash and takes the shortfall from it.
    let dear = trade(&policy, &order(btc_usd.clone(), Side::Buy, "1", "150"));
    assert_eq!(held_proceeds(&policy, "BTC"), proceeds(&[("USD", "100")]));
    assert_eq!(available(&policy, "USD"), ps("-50"));
    assert_eq!(
        fill_changes(&dear),
        vec![(asset("BTC"), change("USD", "-100", "100"))]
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
            held.insert(asset("USD"), ps("1"));
        });
    let mut mutations = Mutations::new();
    assert_eq!(
        policy.retire_account_state(acc(), &mut mutations),
        Err(AccountRetirementRefusal::NonZeroState)
    );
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
