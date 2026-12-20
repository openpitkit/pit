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

#[test]
fn foreign_proceeds_round_trip_restores_account_pnl() {
    for (sale_rate, cover_rate) in [("50000", "60000"), ("50000", "40000")] {
        let market = MarketDataBuilder::<FullSync>::new(QuoteTtl::Infinite).build();
        let btc = market.register(instr("BTC", "USD")).unwrap();
        market
            .push(btc, Quote::new().with_mark(px(sale_rate)), Duration::ZERO)
            .unwrap();
        let policy: TestPolicy = SpotFundsPolicy::new(
            settings(0),
            Some(SpotFundsMarketData::new(market.clone())),
            engine_builder().storage_builder(),
        );
        let account_id = account(99224416);
        for (side, rate) in [(Side::Sell, sale_rate), (Side::Buy, cover_rate)] {
            market
                .push(btc, Quote::new().with_mark(px(rate)), Duration::ZERO)
                .unwrap();
            let execution = make_report(
                account_id,
                instr("ETH", "BTC"),
                side,
                Some(Trade {
                    price: px("0.05"),
                    quantity: qty("1"),
                }),
                TradeAmount::Quantity(qty("0")),
                false,
                Some(PreTradeLock::from_entries([(
                    DEFAULT_POLICY_GROUP_ID,
                    px("0.05"),
                )])),
            );
            let result = run_report_with_currency(&policy, &execution, asset("USD"));
            assert!(
                result.account_blocks.is_empty(),
                "{:?}",
                result.account_blocks
            );
            if side == Side::Buy {
                assert_eq!(
                    result.account_pnls[0].result.unwrap().absolute,
                    pnl_value("0")
                );
            }
        }
    }
}

const ACCOUNT: u64 = 99224416;

fn fixture(rate: Option<&str>) -> TestPolicy {
    let market = MarketDataBuilder::<FullSync>::new(QuoteTtl::Infinite).build();
    let btc = market.register(instr("BTC", "USD")).unwrap();
    if let Some(rate) = rate {
        market
            .push(btc, Quote::new().with_mark(px(rate)), Duration::ZERO)
            .unwrap();
    }
    let eth = market.register(instr("ETH", "USD")).unwrap();
    market
        .push(eth, Quote::new().with_mark(px("2500")), Duration::ZERO)
        .unwrap();
    SpotFundsPolicy::new(
        settings(0),
        Some(SpotFundsMarketData::new(market)),
        engine_builder().storage_builder(),
    )
}

fn set_realized_floor(policy: &mut TestPolicy, floor: &str) {
    let mut configured = settings(0);
    configured
        .set_pnl_global_barriers([SpotFundsPnlBoundsBarrier {
            currency: asset("USD"),
            lower_bound: Some(pnl_value(floor)),
            upper_bound: None,
            mode: RuleMode::Reject,
        }])
        .unwrap();
    policy.settings = crate::storage::ConfigCell::new(configured);
}

fn mark(policy: &TestPolicy, currency: &str, rate: &str) {
    let market = &policy.market_orders.as_ref().unwrap().market_data;
    market.push_by_instrument(
        &instr(currency, "USD"),
        Quote::new().with_mark(px(rate)),
        Duration::ZERO,
    );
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
        &report("ETH", "BTC", side, quantity, price),
        asset("USD"),
    )
}

fn cost(value: &str) -> crate::param::CashFlow {
    crate::param::CashFlow::new(ps(value).to_decimal())
}

#[test]
fn large_foreign_proceeds_cover_applies() {
    let policy = fixture(Some("1"));
    trade(&policy, Side::Sell, "2", "1000000000000000");
    let result = trade(&policy, Side::Buy, "1", "1000000000000000");
    assert!(
        result.account_blocks.is_empty(),
        "{:?}",
        result.account_blocks
    );
    assert_eq!(
        holdings_of(&policy, account(ACCOUNT), &asset("ETH"))
            .unwrap()
            .available(),
        ps("-1")
    );
    let held = bucket(&policy, "ETH", "BTC").unwrap();
    assert_eq!(held.amount, ps("1000000000000000"));
    assert_eq!(held.cost, Some(cost("1000000000000000")));
}

#[test]
fn fractional_rate_covers_have_exact_zero_pnl() {
    let mut policy = fixture(None);
    let market = &policy.market_orders.as_ref().unwrap().market_data;
    market.push_by_instrument(
        &instr("USD", "BTC"),
        Quote::new().with_mark(px("3")),
        Duration::ZERO,
    );
    set_realized_floor(&mut policy, "0");
    trade(&policy, Side::Sell, "3", "0.1");
    for index in 0..3 {
        let before = bucket(&policy, "ETH", "BTC");
        let result = trade(&policy, Side::Buy, "1", "0.1");
        assert_eq!(
            result.account_pnls[0].result.unwrap().absolute,
            pnl_value("0"),
            "cover {index}, before {before:?}, after {:?}, outcomes {:?}",
            bucket(&policy, "ETH", "BTC"),
            result.account_adjustments,
        );
        assert!(
            result.account_blocks.is_empty(),
            "{:?}",
            result.account_blocks
        );
    }
}

#[test]
fn account_currency_release_creates_no_zero_outcome() {
    let policy = fixture(Some("1"));
    seed(&policy, account(ACCOUNT), asset("BTC"), "-1");
    policy
        .holdings
        .with_mut_if_present(&(account(ACCOUNT), asset("BTC")), |slot| {
            *slot = slot.with_avg_entry_price(Some(px("10")))
        });
    apply(&policy, &adjustment("BTC", "USD", "10", Some("10")));
    seed_with_avg(&policy, account(ACCOUNT), asset("X"), "1", px("1"));
    let mut execution = report("X", "BTC", Side::Sell, "1", "1");
    execution.fee = Some(money_fee("1", "BTC"));
    let result = run_report_with_currency(&policy, &execution, asset("USD"));
    assert!(result
        .account_adjustments
        .iter()
        .filter(|outcome| outcome.entry.asset == asset("BTC"))
        .all(|outcome| outcome.entry.realized_pnl.is_none()));
    assert_eq!(
        holdings_of(&policy, account(ACCOUNT), &asset("BTC"))
            .unwrap()
            .realized_pnl(),
        None
    );
}

#[test]
fn adjustment_normalizes_only_known_account_currency() {
    for currency in [Some("USD"), None] {
        let policy = fixture(None);
        seed_with_avg(&policy, account(ACCOUNT), asset("ETH"), "-1", px("100"));
        let mut mutations = Mutations::new();
        let outcome = <TestPolicy as PreTradePolicy<
            TestOrder,
            TestReport,
            ProceedsAdjustment,
            crate::core::FullSync,
        >>::apply_account_adjustment(
            &policy,
            &adjustment_context(account(ACCOUNT), currency),
            account(ACCOUNT),
            &adjustment("ETH", "USD", "100", Some("777")),
            &mut mutations,
        )
        .unwrap();
        assert!(!mutations.commit_all().failed());
        let expected = Some(cost(if currency.is_some() { "100" } else { "777" }));
        assert_eq!(bucket(&policy, "ETH", "USD").unwrap().cost, expected);
        assert_eq!(
            outcome.account_adjustments[0]
                .short_proceeds
                .as_ref()
                .unwrap()
                .cost_basis,
            expected
        );
    }
}

#[test]
fn rejected_cost_adjustment_restores_exact_value() {
    let policy = fixture(Some("1"));
    seed_with_avg(&policy, account(ACCOUNT), asset("ETH"), "-1", px("1"));
    let original = "0.9999999999999999999999999999";
    apply(&policy, &adjustment("ETH", "BTC", "1", Some(original)));
    let mut mutations = Mutations::new();
    run_proceeds_adjustment(
        &policy,
        account(ACCOUNT),
        &adjustment("ETH", "BTC", "1", Some("101")),
        &mut mutations,
    )
    .unwrap();
    assert!(!mutations.rollback_all().failure().failed());
    assert_eq!(
        bucket(&policy, "ETH", "BTC").unwrap().cost,
        Some(cost(original))
    );
}

#[test]
fn noop_rollback_preserves_parallel_cost() {
    let policy = fixture(Some("50000"));
    seed_with_avg(&policy, account(ACCOUNT), asset("ETH"), "-1", px("2500"));
    apply(&policy, &adjustment("ETH", "BTC", "0.05", None));
    let mut mutations = Mutations::new();
    run_proceeds_adjustment(
        &policy,
        account(ACCOUNT),
        &adjustment("ETH", "BTC", "0.05", None),
        &mut mutations,
    )
    .unwrap();
    apply(&policy, &adjustment("ETH", "BTC", "0.05", Some("2500")));
    assert!(!mutations.rollback_all().failure().failed());
    assert_eq!(
        bucket(&policy, "ETH", "BTC").unwrap().cost,
        Some(cost("2500"))
    );
}

fn bucket(
    policy: &TestPolicy,
    shorted: &str,
    currency: &str,
) -> Option<super::super::short_proceeds::HeldProceeds> {
    policy
        .short_proceeds
        .with(&(account(ACCOUNT), asset(shorted)), |bucket| {
            bucket.get(&asset(currency)).copied()
        })
        .flatten()
}

fn adjustment(
    shorted: &str,
    currency: &str,
    amount: &str,
    basis: Option<&str>,
) -> ProceedsAdjustment {
    let mut adjustment = proceeds_adj(
        all_fields_adj(asset(shorted), None, None, None),
        currency,
        AdjustmentAmount::Absolute(ps(amount)),
    );
    adjustment.short_proceeds.cost_basis = basis.map(cost);
    adjustment
}

fn apply(
    policy: &TestPolicy,
    adjustment: &ProceedsAdjustment,
) -> crate::pretrade::PolicyAccountAdjustmentResult {
    let mut mutations = Mutations::new();
    let outcome =
        run_proceeds_adjustment(policy, account(ACCOUNT), adjustment, &mut mutations).unwrap();
    assert!(!mutations.commit_all().failed());
    outcome
}

#[test]
fn published_cost_survives_restart_and_partial_covers_without_rounding_drift() {
    for restart in [false, true] {
        let mut original = fixture(Some("1.10"));
        set_realized_floor(&mut original, "0");
        trade(&original, Side::Sell, "1", "100");
        mark(&original, "BTC", "1.11");
        let sale = trade(&original, Side::Sell, "1", "200");
        let entry = &sale
            .account_adjustments
            .iter()
            .find(|outcome| outcome.entry.asset == asset("ETH"))
            .unwrap()
            .entry;
        let published = entry.short_proceeds.as_ref().unwrap();
        assert_eq!(published.cost_basis, Some(cost("332")));
        assert_eq!(entry.average_entry_price, Some(px("166")));
        let mut restored = fixture(Some("1.11"));
        set_realized_floor(&mut restored, "0");
        let policy = if restart {
            let mut seed = adjustment("ETH", "BTC", "300", Some("332"));
            seed.inner = adj_with_avg(
                asset("ETH"),
                Some(AdjustmentAmount::Absolute(ps("-2"))),
                entry.average_entry_price,
            );
            seed.short_proceeds.amount = AdjustmentAmount::Absolute(published.amount.absolute);
            seed.short_proceeds.cost_basis = published.cost_basis;
            apply(&restored, &seed);
            &restored
        } else {
            &original
        };
        for (held, basis) in [("150", Some("166")), ("0", None)] {
            let covered = trade(policy, Side::Buy, "1", "150");
            assert!(
                covered.account_blocks.is_empty(),
                "{:?}",
                covered.account_blocks
            );
            assert_eq!(
                covered.account_pnls[0].result.unwrap().absolute,
                pnl_value("0")
            );
            let published = covered
                .account_adjustments
                .iter()
                .find_map(|outcome| outcome.entry.short_proceeds.as_ref())
                .unwrap();
            assert_eq!(published.amount.absolute, ps(held));
            assert_eq!(published.cost_basis, basis.map(cost));
        }
        assert_eq!(bucket(policy, "ETH", "BTC"), None);
    }
}

#[test]
fn proportional_releases_take_the_full_published_cost() {
    for (amount, basis, kept) in [
        ("300", Some("333"), "333"),
        ("600", None, "664"),
        ("150", None, "166"),
    ] {
        let policy = fixture(Some("1.11"));
        trade(&policy, Side::Sell, "3", "100");
        apply(&policy, &adjustment("ETH", "BTC", "300", Some("332")));
        apply(&policy, &adjustment("ETH", "BTC", amount, basis));
        let published = bucket(&policy, "ETH", "BTC").unwrap().cost;
        assert_eq!(published, Some(cost(kept)));
        for size in ["1", "1", "1"] {
            trade(&policy, Side::Buy, size, "100");
        }
        assert_eq!(bucket(&policy, "ETH", "BTC"), None);
        let pnl = account_pnl_of(&policy, account(ACCOUNT)).unwrap();
        assert_eq!(
            pnl,
            pnl_value(if amount == "300" {
                "0"
            } else if amount == "600" {
                "2"
            } else {
                "0.5"
            })
        );
    }
}

#[test]
fn adjustments_restore_amount_and_cost_by_inverse_delta() {
    for (amount, basis) in [
        ("0.05", Some("2000")),
        ("0.10", None),
        ("0.025", None),
        ("0", None),
        ("0.05", None),
    ] {
        for concurrent in [false, true] {
            let policy = fixture(Some("50000"));
            trade(&policy, Side::Sell, "1", "0.05");
            let mut mutations = Mutations::new();
            run_proceeds_adjustment(
                &policy,
                account(ACCOUNT),
                &adjustment("ETH", "BTC", amount, basis),
                &mut mutations,
            )
            .unwrap();
            if concurrent {
                mark(&policy, "BTC", "40000");
                trade(&policy, Side::Sell, "1", "0.05");
            }
            assert!(!mutations.rollback_all().failure().failed());
            let held = bucket(&policy, "ETH", "BTC").unwrap();
            assert_eq!(held.amount, ps(if concurrent { "0.10" } else { "0.05" }));
            assert_eq!(
                held.cost,
                Some(cost(if concurrent { "4500" } else { "2500" }))
            );
        }
    }
}

#[test]
fn missing_sale_and_release_inputs_halt_with_the_matching_reason() {
    for (sale_rate, release_rate, reason) in [
        (None, Some("60000"), crate::PnlHaltReason::MissingCostBasis),
        (Some("50000"), None, crate::PnlHaltReason::MissingFx),
        (None, None, crate::PnlHaltReason::MissingFx),
    ] {
        let policy = fixture(sale_rate);
        trade(&policy, Side::Sell, "1", "0.05");
        // Restore the short's own accounting independently of its proceeds.
        seed_with_avg(&policy, account(ACCOUNT), asset("ETH"), "-1", px("2500"));
        policy.pnl.remove_if(&account(ACCOUNT), |_| true);
        if let Some(rate) = release_rate {
            mark(&policy, "BTC", rate);
        }
        if release_rate.is_none() {
            // A fresh fixture represents a restart without a usable quote.
            let restored = fixture(None);
            seed_with_avg(&restored, account(ACCOUNT), asset("ETH"), "-1", px("2500"));
            apply(
                &restored,
                &adjustment("ETH", "BTC", "0.05", sale_rate.map(|_| "2500")),
            );
            let covered = trade(&restored, Side::Buy, "1", "0.05");
            assert_eq!(covered.account_pnls[0].result, Err(reason));
            assert_eq!(
                covered
                    .account_adjustments
                    .iter()
                    .find(|outcome| outcome.entry.asset == asset("ETH")
                        && outcome.entry.balance.is_some())
                    .unwrap()
                    .entry
                    .realized_pnl,
                Some(Err(reason))
            );
        } else {
            let covered = trade(&policy, Side::Buy, "1", "0.05");
            assert_eq!(covered.account_pnls[0].result, Err(reason));
            assert_eq!(
                covered
                    .account_adjustments
                    .iter()
                    .find(|outcome| outcome.entry.asset == asset("ETH")
                        && outcome.entry.balance.is_some())
                    .unwrap()
                    .entry
                    .realized_pnl,
                Some(Err(reason))
            );
        }
    }
}

#[test]
fn unpriced_release_alone_halts_a_cover_paid_in_account_currency() {
    // Only the released BTC needs the missing quote: the cover is paid in USD.
    let policy = fixture(None);
    seed_with_avg(&policy, account(ACCOUNT), asset("ETH"), "-1", px("2500"));
    apply(&policy, &adjustment("ETH", "BTC", "0.05", Some("2500")));
    let covered = run_report_with_currency(
        &policy,
        &report("ETH", "USD", Side::Buy, "1", "2500"),
        asset("USD"),
    );
    let halted = Err(crate::PnlHaltReason::MissingFx);
    assert_eq!(covered.account_pnls[0].result, halted);
    assert!(covered.account_adjustments.iter().any(|outcome| {
        outcome.entry.asset == asset("ETH")
            && outcome.entry.realized_pnl == Some(Err(crate::PnlHaltReason::MissingFx))
    }));
}

#[test]
fn axes_include_the_bucket_and_still_detect_the_assets_own_loss() {
    for axis in SpotFundsPnlBoundsAxis::ALL {
        for eth_mark in ["3000", "3500"] {
            let policy = fixture(Some("50000"));
            trade(&policy, Side::Sell, "1", "0.05");
            mark(&policy, "BTC", "60000");
            mark(&policy, "ETH", eth_mark);
            let mut configured = settings(0);
            configured
                .set_pnl_axis_global_barriers(
                    axis,
                    [SpotFundsPnlBoundsBarrier {
                        currency: asset("USD"),
                        lower_bound: Some(pnl_value("-400")),
                        upper_bound: None,
                        mode: RuleMode::Reject,
                    }],
                )
                .unwrap();
            let blocked = policy.pnl_axis_block(
                &configured,
                account(ACCOUNT),
                None,
                Some(&asset("USD")),
                false,
            );
            assert_eq!(blocked.is_some(), eth_mark == "3500", "{axis:?}");
        }
    }
}

#[test]
fn released_proceeds_follow_the_kind_of_short_before_the_movement() {
    for (average, lost, currency, counts) in [
        (true, false, "USD", true),
        (false, true, "USD", true),
        (false, false, "BTC", true),
        (false, false, "USD", false),
    ] {
        let policy = fixture(Some("2"));
        seed(&policy, account(ACCOUNT), asset("BTC"), "-1");
        policy
            .holdings
            .with_mut_if_present(&(account(ACCOUNT), asset("BTC")), |slot| {
                if average {
                    *slot = slot.with_avg_entry_price(Some(px("2")));
                }
                if lost {
                    *slot = slot.with_lost_cost_basis(true);
                }
            });
        apply(&policy, &adjustment("BTC", "ETH", "1", None));
        seed(&policy, account(ACCOUNT), asset("X"), "1");
        let result = run_report_with_currency(
            &policy,
            &report("X", "BTC", Side::Sell, "1", "1"),
            asset(currency),
        );
        let short = holdings_of(&policy, account(ACCOUNT), &asset("BTC"));
        assert_eq!(
            short.is_some_and(|short| short.realized_pnl_is_halted()),
            counts
        );
        if counts {
            assert!(result.account_pnls[0].result.is_err());
        }
    }
}

proptest::proptest! {
    #[test]
    fn priced_round_trips_restore_pnl_at_arbitrary_rates(
        quantity in 1u32..20,
        sale_rate in 1u32..10000,
        cover_rate in 1u32..10000,
    ) {
        let policy = fixture(Some(&sale_rate.to_string()));
        trade(&policy, Side::Sell, &quantity.to_string(), "0.05");
        mark(&policy, "BTC", &cover_rate.to_string());
        let covered = trade(&policy, Side::Buy, &quantity.to_string(), "0.05");
        proptest::prop_assert_eq!(covered.account_pnls[0].result.unwrap().absolute, pnl_value("0"));
    }
}

#[test]
fn a_lost_basis_with_zero_net_movement_still_accounts_for_its_bucket() {
    for basis in [Some("2000"), None] {
        let policy = fixture(Some("50000"));
        seed(&policy, account(ACCOUNT), asset("BTC"), "-1");
        policy
            .holdings
            .with_mut_if_present(&(account(ACCOUNT), asset("BTC")), |slot| {
                *slot = slot.with_lost_cost_basis(true)
            });
        apply(&policy, &adjustment("BTC", "ETH", "1", basis));
        seed_with_avg(&policy, account(ACCOUNT), asset("X"), "1", px("50000"));
        let mut execution = report("X", "BTC", Side::Sell, "1", "1");
        execution.fee = Some(money_fee("1", "BTC"));
        let result = run_report_with_currency(&policy, &execution, asset("USD"));
        let pnl = result
            .account_adjustments
            .iter()
            .find(|outcome| outcome.entry.asset == asset("BTC"))
            .unwrap()
            .entry
            .realized_pnl
            .unwrap();
        match basis {
            Some(_) => {
                assert_eq!(pnl.unwrap().delta, pnl_value("500"));
                assert_eq!(
                    result.account_pnls[0].result.unwrap().delta,
                    pnl_value("-49500")
                );
            }
            None => {
                assert_eq!(pnl, Err(crate::PnlHaltReason::MissingCostBasis));
                assert_eq!(
                    result.account_pnls[0].result,
                    Err(crate::PnlHaltReason::MissingCostBasis)
                );
            }
        }
        assert_eq!(
            holdings_of(&policy, account(ACCOUNT), &asset("BTC"))
                .unwrap()
                .available(),
            ps("-1")
        );
    }
}

#[test]
fn account_currency_short_without_an_average_owns_its_foreign_proceeds() {
    for basis in [Some("10000"), None] {
        let market = MarketDataBuilder::<FullSync>::new(QuoteTtl::Infinite).build();
        let id = market.register(instr("USD", "EUR")).unwrap();
        market
            .push(id, Quote::new().with_mark(px("0.80")), Duration::ZERO)
            .unwrap();
        let policy: TestPolicy = SpotFundsPolicy::new(
            settings(0),
            Some(SpotFundsMarketData::new(market)),
            engine_builder().storage_builder(),
        );
        seed(&policy, account(ACCOUNT), asset("EUR"), "-10000");
        apply(&policy, &adjustment("EUR", "USD", "11000", basis));
        let mut configured = settings(0);
        configured
            .set_pnl_axis_global_barriers(
                SpotFundsPnlBoundsAxis::AccountUnrealized,
                [SpotFundsPnlBoundsBarrier {
                    currency: asset("EUR"),
                    lower_bound: Some(pnl_value("-1100")),
                    upper_bound: None,
                    mode: RuleMode::Reject,
                }],
            )
            .unwrap();
        assert!(policy
            .pnl_axis_block(
                &configured,
                account(ACCOUNT),
                None,
                Some(&asset("EUR")),
                false
            )
            .is_some());
        seed_with_avg(&policy, account(ACCOUNT), asset("SAP"), "1", px("10000"));
        let result = run_report_with_currency(
            &policy,
            &report("SAP", "EUR", Side::Sell, "1", "10000"),
            asset("EUR"),
        );
        match basis {
            Some(_) => assert_eq!(
                result.account_pnls[0].result.unwrap().delta,
                pnl_value("-1200")
            ),
            None => assert_eq!(
                result.account_pnls[0].result,
                Err(crate::PnlHaltReason::MissingCostBasis)
            ),
        }
    }
}

proptest::proptest! {
    #[test]
    fn fixed_rate_partial_covers_preserve_realized_plus_unrealized(
        quantity in 2u32..20, covered in 1u32..20,
        sale_rate in 1u32..1000, rate_change in 1u32..1000,
        sale_price in 1u32..200, price_change in 1u32..200,
    ) {
        let covered = covered.min(quantity);
        let cover_rate = sale_rate + rate_change;
        let cover_price = sale_price + price_change;
        let policy = fixture(Some(&sale_rate.to_string()));
        trade(&policy, Side::Sell, &quantity.to_string(), &sale_price.to_string());
        mark(&policy, "BTC", &cover_rate.to_string());
        trade(&policy, Side::Buy, &covered.to_string(), &cover_price.to_string());
        let slot = holdings_of(&policy, account(ACCOUNT), &asset("ETH")).unwrap();
        let marked = i64::from(cover_price) * i64::from(cover_rate);
        let own = slot.avg_entry_price().map(|average| {
            (ps(&marked.to_string()).to_decimal() - average.to_decimal())
                * slot.available().to_decimal()
        }).unwrap_or_default();
        let held = bucket(&policy, "ETH", "BTC");
        let proceeds = held.map(|held| {
            held.amount.to_decimal() * ps(&cover_rate.to_string()).to_decimal()
                - held.cost.unwrap().to_decimal()
        }).unwrap_or_default();
        let total = own + proceeds + slot.realized_pnl().unwrap().to_decimal();
        // Liquidating the remaining short at the cover price leaves this cash.
        let expected = -i64::from(quantity) * i64::from(price_change) * i64::from(cover_rate);
        proptest::prop_assert_eq!(total, ps(&expected.to_string()).to_decimal());
        let remaining_cost = i64::from(quantity - covered)
            * i64::from(sale_price) * i64::from(sale_rate);
        proptest::prop_assert_eq!(
            held.map(|value| value.cost.unwrap()).unwrap_or(cost("0")),
            cost(&remaining_cost.to_string()),
        );
    }
}

#[test]
fn several_proceeds_currencies_release_against_a_third_payment_currency() {
    let policy = fixture(Some("100"));
    mark(&policy, "EUR", "10");
    run_report_with_currency(
        &policy,
        &report("X", "BTC", Side::Sell, "1", "1"),
        asset("USD"),
    );
    run_report_with_currency(
        &policy,
        &report("X", "EUR", Side::Sell, "1", "2"),
        asset("USD"),
    );
    assert_eq!(bucket(&policy, "X", "BTC").unwrap().cost, Some(cost("100")));
    assert_eq!(bucket(&policy, "X", "EUR").unwrap().cost, Some(cost("20")));
    mark(&policy, "EUR", "20");
    let result = run_report_with_currency(
        &policy,
        &report("X", "USD", Side::Buy, "2", "60"),
        asset("USD"),
    );
    assert_eq!(
        result.account_pnls[0].result.unwrap().delta,
        pnl_value("20")
    );
    assert_eq!(
        holdings_of(&policy, account(ACCOUNT), &asset("X"))
            .unwrap()
            .realized_pnl(),
        Some(pnl_value("20"))
    );
    assert_eq!(bucket(&policy, "X", "BTC"), None);
    assert_eq!(bucket(&policy, "X", "EUR"), None);
}

#[test]
fn a_sale_across_flat_holds_only_the_new_shorts_cost() {
    let policy = fixture(Some("50000"));
    seed_with_avg(&policy, account(ACCOUNT), asset("ETH"), "2", px("2500"));
    trade(&policy, Side::Sell, "3", "0.05");
    let held = bucket(&policy, "ETH", "BTC").unwrap();
    assert_eq!(held.amount, ps("0.05"));
    assert_eq!(held.cost, Some(cost("2500")));
    mark(&policy, "BTC", "60000");
    let result = trade(&policy, Side::Buy, "1", "0.05");
    assert_eq!(
        result.account_pnls[0].result.unwrap().absolute,
        pnl_value("0")
    );
}

#[test]
fn a_rejected_unknown_cost_step_leaves_concurrent_proceeds_unknown() {
    let policy = fixture(Some("50000"));
    seed(&policy, account(ACCOUNT), asset("ETH"), "-1");
    let mut mutations = Mutations::new();
    run_proceeds_adjustment(
        &policy,
        account(ACCOUNT),
        &adjustment("ETH", "BTC", "0.05", None),
        &mut mutations,
    )
    .unwrap();
    trade(&policy, Side::Sell, "1", "0.05");
    assert!(!mutations.rollback_all().failure().failed());
    let held = bucket(&policy, "ETH", "BTC").unwrap();
    assert_eq!(held.amount, ps("0.05"));
    assert_eq!(held.cost, None);
}

#[test]
fn account_currency_proceeds_do_not_read_the_stored_cost() {
    for basis in [
        None,
        Some("79228162514264337593543950335"),
        Some("-79228162514264337593543950335"),
    ] {
        let policy = fixture(None);
        seed_with_avg(&policy, account(ACCOUNT), asset("ETH"), "-3", px("0"));
        apply(
            &policy,
            &adjustment("ETH", "USD", "79228162514264337593543950335", basis),
        );
        let result = run_report_with_currency(
            &policy,
            &report("ETH", "USD", Side::Buy, "1", "0"),
            asset("USD"),
        );
        assert!(
            result.account_blocks.is_empty(),
            "{:?}",
            result.account_blocks
        );
        assert_eq!(result.account_pnls[0].result.unwrap().delta, pnl_value("0"));
    }
}

#[test]
fn btc_proceeds_cover_checks_the_final_account_bound() {
    for (price, expected, blocked) in [("3000", "0", false), ("3500", "-500", true)] {
        let mut policy = fixture(Some("50000"));
        set_realized_floor(&mut policy, "-400");
        trade(&policy, Side::Sell, "1", "0.05");
        mark(&policy, "BTC", "60000");
        let result = run_report_with_currency(
            &policy,
            &report("ETH", "USD", Side::Buy, "1", price),
            asset("USD"),
        );
        assert_eq!(
            result.account_pnls[0].result.unwrap().absolute,
            pnl_value(expected)
        );
        assert_eq!(!result.account_blocks.is_empty(), blocked);
        if blocked {
            assert_eq!(
                result.account_blocks[0].code,
                RejectCode::PnlKillSwitchTriggered
            );
        }
    }
}

#[test]
fn rebate_and_credit_releases_book_nonzero_revaluation() {
    let policy = fixture(Some("50000"));
    seed_with_avg(&policy, account(ACCOUNT), asset("BTC"), "-1", px("50000"));
    apply(&policy, &adjustment("BTC", "ETH", "1", Some("2000")));
    let mut execution = report("X", "USD", Side::Buy, "0", "0");
    execution.fee = Some(money_fee("-1", "BTC"));
    let result = run_report_with_currency(&policy, &execution, asset("USD"));
    assert_eq!(
        result.account_pnls[0].result.unwrap().delta,
        pnl_value("50500")
    );
    assert_eq!(
        holdings_of(&policy, account(ACCOUNT), &asset("BTC"))
            .unwrap()
            .realized_pnl(),
        Some(pnl_value("500"))
    );
    assert_eq!(bucket(&policy, "BTC", "ETH"), None);

    let policy = fixture(Some("50000"));
    seed_with_avg(&policy, account(ACCOUNT), asset("ETH"), "-1", px("2500"));
    apply(&policy, &adjustment("ETH", "BTC", "1", Some("45000")));
    seed_with_avg(&policy, account(ACCOUNT), asset("BTC"), "-1", px("50000"));
    apply(&policy, &adjustment("BTC", "EUR", "1", Some("1")));
    mark(&policy, "EUR", "2");
    let result = run_report_with_currency(
        &policy,
        &report("ETH", "USD", Side::Buy, "1", "2500"),
        asset("USD"),
    );
    assert_eq!(
        result.account_pnls[0].result.unwrap().delta,
        pnl_value("5001")
    );
    assert_eq!(
        holdings_of(&policy, account(ACCOUNT), &asset("BTC"))
            .unwrap()
            .realized_pnl(),
        Some(pnl_value("1"))
    );
    assert_eq!(bucket(&policy, "ETH", "BTC"), None);
    assert_eq!(bucket(&policy, "BTC", "EUR"), None);
}

#[test]
fn axes_report_proceeds_input_failures_and_omit_unpriced_remainders() {
    for axis in SpotFundsPnlBoundsAxis::ALL {
        for (rate, basis, currency, reason) in [
            (
                Some("79228162514264337593543950335"),
                Some("0"),
                Some("USD"),
                crate::PnlHaltReason::ArithmeticOverflow,
            ),
            (
                Some("1"),
                Some("1"),
                None,
                crate::PnlHaltReason::MissingAccountCurrency,
            ),
            (
                None,
                Some("1"),
                Some("USD"),
                crate::PnlHaltReason::MissingFx,
            ),
            (
                Some("1"),
                None,
                Some("USD"),
                crate::PnlHaltReason::MissingCostBasis,
            ),
        ] {
            for counted in [false, true] {
                let policy = fixture(rate);
                if counted {
                    seed_with_avg(&policy, account(ACCOUNT), asset("ETH"), "-1", px("0"));
                } else {
                    seed(&policy, account(ACCOUNT), asset("ETH"), "-1");
                }
                apply(&policy, &adjustment("ETH", "BTC", "2", basis));
                let mut configured = settings(0);
                configured
                    .set_pnl_axis_global_barriers(
                        axis,
                        [SpotFundsPnlBoundsBarrier {
                            currency: asset("USD"),
                            lower_bound: Some(pnl_value("-79228162514264337593543950335")),
                            upper_bound: None,
                            mode: RuleMode::Reject,
                        }],
                    )
                    .unwrap();
                let currency = currency.map(asset);
                let block = policy.pnl_axis_block(
                    &configured,
                    account(ACCOUNT),
                    None,
                    currency.as_ref(),
                    false,
                );
                assert_eq!(block.is_some(), counted, "{axis:?}, {reason:?}");
                if let Some(block) = block {
                    assert_eq!(block.code, RejectCode::PnlKillSwitchTriggered);
                    assert!(
                        block.details.contains(&format!("halt reason {reason:?}")),
                        "{}",
                        block.details
                    );
                }
            }
        }
    }
}
