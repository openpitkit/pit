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
use crate::{FullSync, Instrument, DEFAULT_POLICY_GROUP_ID};

fn published_movement_pnl(leg: &LegDelta) -> Option<crate::PnlOutcome> {
    let mut outcomes = Vec::new();
    super::super::execution::push_leg_outcome(
        &mut outcomes,
        DEFAULT_POLICY_GROUP_ID,
        asset("BTC"),
        leg,
        None,
    );
    outcomes[0].entry.realized_pnl
}

#[test]
fn zero_movement_publishes_the_latest_absolute_after_a_foreign_realization() {
    let policy = fixture(true);
    let deltas = movement_deltas();
    let before = Holdings::new(ps("3"), ps("0")).with_avg_entry_price(Some(px("110")));
    let (left, leg) = step(
        &policy,
        before,
        before.apply_fill_inflow(ps("-1")).unwrap(),
        deltas.settlement,
        &deltas,
        false,
    );
    let foreign = left
        .realize_position_fill(ps("-0.01"), px("100"))
        .unwrap()
        .holdings()
        .apply_fill_inflow(ps("-0.01"))
        .unwrap();
    let (end, mut leg) = step(&policy, foreign, foreign, leg, &deltas, false);
    leg.final_holdings = Some(end);
    assert_eq!(end, foreign);
    assert_eq!(
        published_movement_pnl(&leg),
        Some(Ok(PnlOutcomeAmount {
            delta: pnl_value("-10"),
            absolute: pnl_value("-10.1"),
        }))
    );
}

const ACCOUNT: u64 = 99_224_416;
fn account(value: u64) -> AccountId {
    AccountId::from_u64(value)
}
fn asset(value: &str) -> Asset {
    Asset::new(value).unwrap()
}
fn px(value: &str) -> Price {
    Price::from_str(value).unwrap()
}
fn ps(value: &str) -> PositionSize {
    PositionSize::from_str(value).unwrap()
}
fn pnl_value(value: &str) -> Pnl {
    Pnl::from_str(value).unwrap()
}
fn instr(base: &str, cash: &str) -> Instrument {
    Instrument::new(asset(base), asset(cash))
}
use super::super::tests::movement_cost_basis::fixture;

fn movement_deltas() -> super::super::views::FillCancelDeltas {
    let mut deltas = super::super::views::FillCancelDeltas::new(&instr("ETH", "BTC"));
    deltas.account_currency = Some(asset("USD"));
    deltas
}

#[test]
fn missing_movement_inputs_halt_the_account_only_when_realizing() {
    use super::super::{SpotFundsPnlBoundsBarrier, SpotFundsSettings};
    for source in ["settlement", "fee", "credit"] {
        for currency_known in [false, true] {
            for (initial, change, realizes) in [
                ("-10", "4", true),
                ("-10", "10", true),
                ("-10", "15", true),
                ("10", "4", false),
                ("0", "4", false),
            ] {
                let policy = fixture(false);
                let mut deltas = movement_deltas();
                if !currency_known {
                    deltas.account_currency = None;
                }
                policy.holdings.with_mut(
                    (account(ACCOUNT), asset("BTC")),
                    Holdings::zero,
                    |slot, _| {
                        *slot = Holdings::new(ps(initial), PositionSize::ZERO)
                            .with_avg_entry_price((initial != "0").then(|| px("80")));
                    },
                );
                match source {
                    "settlement" => {
                        policy
                            .settle_fill_leg(
                                account(ACCOUNT),
                                &asset("BTC"),
                                LegKind::Settlement,
                                PositionSize::ZERO,
                                ps(change),
                                PositionSize::ZERO,
                                None,
                                None,
                                None,
                                false,
                                &mut deltas,
                            )
                            .unwrap();
                    }
                    "fee" => {
                        // Isolate the quantity movement from the fee expense.
                        let fee = MonetaryAmount {
                            amount: crate::param::Fee::from_str(&format!("-{change}")).unwrap(),
                            currency: asset("BTC"),
                        };
                        policy
                            .apply_fee_debit(
                                account(ACCOUNT),
                                &asset("ETH"),
                                &asset("BTC"),
                                &fee,
                                &mut deltas,
                            )
                            .unwrap();
                    }
                    "credit" => {
                        deltas.pending.insert(asset("BTC"), ps(change));
                        let mut blocks = Vec::new();
                        policy.credit_released_short_proceeds(
                            account(ACCOUNT),
                            &asset("ETH"),
                            &asset("BTC"),
                            &mut deltas,
                            &mut blocks,
                        );
                        assert!(blocks.is_empty());
                    }
                    _ => unreachable!(),
                }
                let mut settings =
                    SpotFundsSettings::new(0, super::super::SpotFundsPricingSource::Mark, [])
                        .unwrap();
                settings
                    .set_pnl_global_barriers([SpotFundsPnlBoundsBarrier {
                        currency: asset("USD"),
                        lower_bound: Some(pnl_value("-1")),
                        upper_bound: None,
                        mode: RuleMode::Reject,
                    }])
                    .unwrap();
                let application =
                    policy.finalize_report_pnl(account(ACCOUNT), &settings, &deltas, false);
                let account_pnls: Vec<_> = application.account_pnl.into_iter().collect();
                let reason = if currency_known {
                    PnlHaltReason::MissingFx
                } else {
                    PnlHaltReason::MissingAccountCurrency
                };
                assert_eq!(
                    account_pnls.len(),
                    usize::from(realizes),
                    "{source} {currency_known} {initial} {change}"
                );
                if realizes {
                    assert_eq!(account_pnls[0].result, Err(reason));
                    assert_eq!(
                        application.account_block.unwrap().code,
                        RejectCode::PnlKillSwitchTriggered
                    );
                } else {
                    assert!(application.account_block.is_none());
                }
            }
        }
    }
}

#[test]
fn net_movements_restore_zero_and_restart_after_an_intervening_write() {
    for changed in [false, true] {
        let policy = fixture(true);
        let deltas = movement_deltas();
        let before =
            Holdings::new(ps("2"), PositionSize::ZERO).with_avg_entry_price(Some(px("70")));
        let after = before.apply_fill_inflow(ps("-1")).unwrap();
        let (left, leg) = policy.movement_accounting(
            account(ACCOUNT),
            &asset("BTC"),
            before,
            after,
            deltas.settlement,
            &deltas,
            false,
        );
        assert_eq!(
            leg.movement.unwrap().contribution,
            Ok(Some(pnl_value("30")))
        );
        let current = if changed {
            // Another report sold half of what remained at the same rate.
            let operation = left.realize_position_fill(ps("-0.5"), px("100")).unwrap();
            operation.holdings().apply_fill_inflow(ps("-0.5")).unwrap()
        } else {
            left
        };
        let after = current.apply_fill_inflow(ps("1")).unwrap();
        let (ending, mut leg) = policy.movement_accounting(
            account(ACCOUNT),
            &asset("BTC"),
            current,
            after,
            leg,
            &deltas,
            false,
        );
        if changed {
            assert_eq!(ending.available(), ps("1.5"));
            assert_eq!(ending.avg_entry_price(), Some(px("90")));
            assert_eq!(ending.realized_pnl(), Some(pnl_value("45")));
            assert_eq!(leg.account_pnl, Ok(Some(pnl_value("30"))));
            leg.final_holdings = Some(ending);
            assert_eq!(
                published_movement_pnl(&leg),
                Some(Ok(PnlOutcomeAmount {
                    delta: pnl_value("30"),
                    absolute: pnl_value("45")
                }))
            );
        } else {
            assert_eq!(ending, before);
            assert_eq!(leg.pnl_outcome, None);
            assert_eq!(leg.movement.unwrap().contribution, Ok(None));
        }
    }
}

#[test]
fn account_currency_quantity_only_close_clears_the_lost_basis_flag() {
    let policy = fixture(false);
    let mut deltas = movement_deltas();
    deltas.account_currency = Some(asset("BTC"));
    let before = Holdings::new(ps("1"), PositionSize::ZERO).force_set_realized_pnl_state(
        crate::pretrade::holdings::PositionPnlState::Halted(
            crate::PnlHaltReason::MissingInitialPnl,
        ),
    );
    assert!(before.lost_cost_basis());
    let (ending, leg) = policy.movement_accounting(
        account(ACCOUNT),
        &asset("BTC"),
        before,
        before.apply_fill_inflow(ps("-1")).unwrap(),
        deltas.settlement,
        &deltas,
        false,
    );
    assert!(!ending.lost_cost_basis());
    assert_eq!(leg.movement.unwrap().contribution, Ok(None));
}

#[test]
fn missing_inputs_apply_only_to_tracked_movements() {
    for currency_known in [false, true] {
        for (initial, average, change, ending_average, halt) in [
            ("10", Some("80"), "-4", Some("80"), true),
            ("10", Some("80"), "-10", None, true),
            ("10", Some("80"), "-15", None, true),
            ("10", Some("80"), "4", None, true),
            ("0", None, "4", None, true),
            ("10", None, "-4", None, false),
            ("10", None, "-15", None, true),
        ] {
            let policy = fixture(false);
            let mut deltas = movement_deltas();
            if !currency_known {
                deltas.account_currency = None;
            }
            let before = Holdings::new(ps(initial), PositionSize::ZERO)
                .with_avg_entry_price(average.map(px));
            let (after, leg) = policy.movement_accounting(
                account(ACCOUNT),
                &asset("BTC"),
                before,
                before.apply_fill_inflow(ps(change)).unwrap(),
                deltas.settlement,
                &deltas,
                false,
            );
            let engaged = halt && (currency_known || average.is_some());
            assert_eq!(
                after.realized_pnl_is_halted(),
                engaged,
                "{initial} {change} {currency_known}"
            );
            assert_eq!(after.avg_entry_price(), ending_average.map(px));
            if engaged {
                assert_eq!(
                    after.realized_pnl_halt_reason(),
                    Some(if currency_known {
                        PnlHaltReason::MissingFx
                    } else {
                        PnlHaltReason::MissingAccountCurrency
                    })
                );
            }
            if average.is_none() {
                assert_eq!(leg.movement.unwrap().contribution, Ok(None));
            }
            assert!(
                !after.lost_cost_basis()
                    || (after.available() != -after.held() && after.avg_entry_price().is_none())
            );
        }
    }
}

#[test]
fn report_halts_fold_by_priority_but_an_older_halt_stays() {
    let reasons = [
        PnlHaltReason::ArithmeticOverflow,
        PnlHaltReason::MissingAccountCurrency,
        PnlHaltReason::MissingFx,
        PnlHaltReason::MissingCostBasis,
        PnlHaltReason::MissingInitialPnl,
    ];
    for (i, left) in reasons.iter().enumerate() {
        for (j, right) in reasons.iter().enumerate() {
            let result =
                SpotFundsPolicy::<FullSync, FullSync>::sum_contributions(Err(*left), Err(*right));
            assert_eq!(result, Err(reasons[i.min(j)]));
        }
    }
    for report_owned in [false, true] {
        let policy = fixture(false);
        let deltas = movement_deltas();
        let before = Holdings::new(ps("2"), PositionSize::ZERO)
            .with_avg_entry_price(Some(px("70")))
            .halt_realized_pnl_preserving_average(PnlHaltReason::MissingInitialPnl)
            .holdings();
        let mut leg = deltas.settlement;
        if report_owned {
            leg.pnl_outcome = Some(Err(PnlHaltReason::MissingInitialPnl));
            leg.final_holdings = Some(before);
            leg.position_left = Some(before);
        }
        let (after, leg) = policy.movement_accounting(
            account(ACCOUNT),
            &asset("BTC"),
            before,
            before.apply_fill_inflow(ps("-1")).unwrap(),
            leg,
            &deltas,
            false,
        );
        assert_eq!(
            after.realized_pnl_halt_reason(),
            Some(if report_owned {
                PnlHaltReason::MissingFx
            } else {
                PnlHaltReason::MissingInitialPnl
            })
        );
        assert_eq!(
            leg.pnl_outcome,
            if report_owned {
                Some(Err(PnlHaltReason::MissingFx))
            } else {
                None
            }
        );
        assert_eq!(
            leg.movement.unwrap().contribution,
            Err(PnlHaltReason::MissingFx)
        );
    }
}

#[test]
fn movement_formula_overflow_clears_the_average_even_on_a_halted_slot() {
    for halted in [false, true] {
        let policy = fixture(true);
        let deltas = movement_deltas();
        let mut before = Holdings::new(ps("2"), PositionSize::ZERO)
            .with_avg_entry_price(Some(px("79228162514264337593543950335")));
        if halted {
            before = before
                .halt_realized_pnl_preserving_average(PnlHaltReason::MissingInitialPnl)
                .holdings();
        }
        let (after, _) = policy.movement_accounting(
            account(ACCOUNT),
            &asset("BTC"),
            before,
            before.apply_fill_inflow(ps("1")).unwrap(),
            deltas.settlement,
            &deltas,
            false,
        );
        assert_eq!(after.available(), ps("3"));
        assert_eq!(after.avg_entry_price(), None);
        assert!(after.lost_cost_basis());
        assert_eq!(
            after.realized_pnl_halt_reason(),
            Some(if halted {
                PnlHaltReason::MissingInitialPnl
            } else {
                PnlHaltReason::ArithmeticOverflow
            })
        );
    }
}

#[test]
fn net_zero_keeps_the_fee_halt_without_a_provisional_movement_halt() {
    let policy = fixture(true);
    let mut deltas = FillCancelDeltas::new(&instr("BTC", "ETH"));
    deltas.account_currency = Some(asset("USD"));
    let before = Holdings::new(ps("2"), PositionSize::ZERO)
        .with_avg_entry_price(Some(px("79228162514264337593543950335")));
    let (left, mut leg) = policy.movement_accounting(
        account(ACCOUNT),
        &asset("BTC"),
        before,
        before.apply_fill_inflow(ps("1")).unwrap(),
        deltas.underlying,
        &deltas,
        false,
    );
    leg.final_holdings = Some(left);
    deltas.underlying = leg;
    policy.holdings.with_mut(
        (account(ACCOUNT), asset("BTC")),
        Holdings::zero,
        |slot, _| *slot = left,
    );
    policy.halt_position_pnl(
        account(ACCOUNT),
        &asset("BTC"),
        PnlHaltReason::MissingFx,
        &mut deltas,
    );
    let current = policy
        .holdings
        .with(&(account(ACCOUNT), asset("BTC")), |h| *h)
        .unwrap();
    let (after, leg) = policy.movement_accounting(
        account(ACCOUNT),
        &asset("BTC"),
        current,
        current.apply_fill_inflow(ps("-1")).unwrap(),
        deltas.underlying,
        &deltas,
        false,
    );
    assert_eq!(after.available(), before.available());
    assert_eq!(after.avg_entry_price(), before.avg_entry_price());
    assert_eq!(
        after.realized_pnl_halt_reason(),
        Some(PnlHaltReason::MissingFx)
    );
    assert_eq!(leg.pnl_outcome, Some(Err(PnlHaltReason::MissingFx)));
}

#[test]
fn overflowing_owned_quantity_marks_a_lost_basis_after_the_quantity_write() {
    let policy = fixture(true);
    let deltas = movement_deltas();
    let before = Holdings::new(ps("79228162514264337593543950335"), ps("1"))
        .with_avg_entry_price(Some(px("70")));
    let (after, leg) = policy.movement_accounting(
        account(ACCOUNT),
        &asset("BTC"),
        before,
        before.apply_fill_inflow(ps("-1")).unwrap(),
        deltas.settlement,
        &deltas,
        false,
    );
    assert_eq!(after.available(), ps("79228162514264337593543950334"));
    assert_eq!(after.held(), ps("1"));
    assert_eq!(after.avg_entry_price(), None);
    assert!(after.lost_cost_basis());
    assert_eq!(
        leg.movement.unwrap().contribution,
        Err(PnlHaltReason::ArithmeticOverflow)
    );
}

pub(super) fn step(
    policy: &SpotFundsPolicy<FullSync, FullSync>,
    before: Holdings,
    after: Holdings,
    leg: LegDelta,
    deltas: &FillCancelDeltas,
    open: bool,
) -> (Holdings, LegDelta) {
    policy.movement_accounting(
        account(ACCOUNT),
        &asset("BTC"),
        before,
        after,
        leg,
        deltas,
        open,
    )
}

#[test]
fn written_flatness_wins_over_the_requested_net_movement() {
    let policy = fixture(true);
    let deltas = movement_deltas();
    let before = Holdings::new(ps("0.0000000000000000000000000001"), ps("0"))
        .with_avg_entry_price(Some(px("70")));
    let (left, leg) = step(
        &policy,
        before,
        before.apply_fill_inflow(ps("-10")).unwrap(),
        deltas.settlement,
        &deltas,
        false,
    );
    let (end, _) = step(
        &policy,
        left,
        left.apply_fill_inflow(ps("10")).unwrap(),
        leg,
        &deltas,
        false,
    );
    assert_eq!(end.available().checked_add(end.held()).unwrap(), ps("0"));
    assert_eq!(end.avg_entry_price(), None);
}

#[test]
fn an_unrepresentable_net_change_keeps_the_quantity_write() {
    let policy = fixture(true);
    let deltas = movement_deltas();
    let before = Holdings::new(ps("-79228162514264337593543950335"), ps("0"))
        .with_avg_entry_price(Some(px("70")));
    let (left, leg) = step(
        &policy,
        before,
        Holdings::zero().with_position_accounting(before),
        deltas.settlement,
        &deltas,
        false,
    );
    let (end, leg) = step(
        &policy,
        left,
        Holdings::new(ps("1"), ps("0")).with_position_accounting(left),
        leg,
        &deltas,
        false,
    );
    assert_eq!(end.available(), ps("1"));
    assert_eq!(
        end.realized_pnl_halt_reason(),
        Some(PnlHaltReason::ArithmeticOverflow)
    );
    assert_eq!(
        leg.movement.unwrap().contribution,
        Err(PnlHaltReason::ArithmeticOverflow)
    );
}

#[test]
fn overflowing_owned_is_replaceable_and_unchanged_buckets_are_a_noop() {
    for halted in [false, true] {
        let policy = fixture(true);
        let deltas = movement_deltas();
        let mut before = Holdings::new(ps("79228162514264337593543950334"), ps("1"))
            .with_avg_entry_price(Some(px("70")));
        if halted {
            before = before
                .halt_realized_pnl_preserving_average(PnlHaltReason::MissingInitialPnl)
                .holdings();
        }
        let (left, leg) = step(
            &policy,
            before,
            before.apply_fill_inflow(ps("1")).unwrap(),
            deltas.settlement,
            &deltas,
            false,
        );
        assert_eq!(left.avg_entry_price(), None);
        let (unchanged, same_leg) = step(&policy, left, left, leg, &deltas, false);
        assert_eq!(unchanged, left);
        assert_eq!(same_leg.account_pnl, leg.account_pnl);
        let (end, leg) = step(
            &policy,
            left,
            left.apply_fill_inflow(ps("-1")).unwrap(),
            leg,
            &deltas,
            false,
        );
        assert_eq!(end, before);
        assert_eq!(leg.account_pnl, Ok(None));
        assert_eq!(leg.movement.unwrap().contribution, Ok(None));
    }
}

#[test]
fn own_account_currency_opening_permission_survives_a_fee() {
    let policy = fixture(true);
    let mut deltas = movement_deltas();
    deltas.account_currency = Some(asset("BTC"));
    let before = Holdings::zero();
    let (left, leg) = step(
        &policy,
        before,
        before.apply_fill_inflow(ps("10")).unwrap(),
        deltas.settlement,
        &deltas,
        true,
    );
    let (end, _) = step(
        &policy,
        left,
        left.apply_fill_inflow(ps("-1")).unwrap(),
        leg,
        &deltas,
        false,
    );
    assert_eq!(end.avg_entry_price(), Some(px("1")));
}

#[test]
fn report_delta_overflow_halts_the_written_slot() {
    let policy = fixture(true);
    let deltas = movement_deltas();
    let before = Holdings::new(ps("1"), ps("0"))
        .with_avg_entry_price(Some(px("0")))
        .with_realized_pnl(pnl_value("-79228162514264337593543950335"));
    let mut leg = deltas.settlement;
    leg.pnl_outcome = Some(Ok(PnlOutcomeAmount {
        delta: pnl_value("79228162514264337593543950335"),
        absolute: before.realized_pnl().unwrap(),
    }));
    let (end, leg) = step(
        &policy,
        before,
        before.apply_fill_inflow(ps("-1")).unwrap(),
        leg,
        &deltas,
        false,
    );
    assert_eq!(
        leg.pnl_outcome,
        Some(Err(PnlHaltReason::ArithmeticOverflow))
    );
    assert_eq!(
        end.realized_pnl_halt_reason(),
        Some(PnlHaltReason::ArithmeticOverflow)
    );
}

#[test]
fn rounding_during_release_does_not_break_the_accumulation() {
    let policy = fixture(true);
    let mut deltas = movement_deltas();
    let before = Holdings::new(ps("-1"), ps("0.0000000000000000000000000001"))
        .with_avg_entry_price(Some(px("70")));
    let (left, mut leg) = step(
        &policy,
        before,
        before.apply_fill_inflow(ps("-9")).unwrap(),
        deltas.settlement,
        &deltas,
        false,
    );
    leg.final_holdings = Some(left);
    deltas.settlement = leg;
    policy.holdings.with_mut(
        (account(ACCOUNT), asset("BTC")),
        Holdings::zero,
        |slot, _| *slot = left,
    );
    policy
        .release_leg(
            account(ACCOUNT),
            &asset("BTC"),
            LegKind::Settlement,
            left.held(),
            ps("0"),
            &mut deltas,
        )
        .unwrap();
    let released = policy
        .holdings
        .with(&(account(ACCOUNT), asset("BTC")), |h| *h)
        .unwrap();
    assert_eq!(deltas.settlement.movement.unwrap().left, released);
}

#[test]
fn a_halt_receipt_does_not_acquire_a_later_assertions_provenance() {
    let policy = fixture(true);
    let receipt = policy.halt_account_pnl(account(ACCOUNT), PnlHaltReason::MissingFx);
    let owner = crate::core::mutation::next_mutation_owner_id();
    let (_, token, lease) = policy.acquire_account_pnl_assertion(
        account(ACCOUNT),
        owner,
        crate::PnlState::Halted(PnlHaltReason::MissingInitialPnl),
    );
    assert_eq!(receipt, (PnlHaltReason::MissingFx, true, None));
    drop(lease);
    assert_eq!(
        policy.halt_account_pnl(account(ACCOUNT), PnlHaltReason::ArithmeticOverflow),
        (PnlHaltReason::MissingInitialPnl, false, Some(token))
    );
}

#[test]
fn fee_delta_aggregation_overflow_halts_the_same_slot() {
    let policy = fixture(true);
    let mut deltas = FillCancelDeltas::new(&instr("BTC", "USD"));
    let before = Holdings::new(ps("1"), ps("0"))
        .with_avg_entry_price(Some(px("70")))
        .with_realized_pnl(pnl_value("-79228162514264337593543950335"));
    policy.holdings.with_mut(
        (account(ACCOUNT), asset("BTC")),
        Holdings::zero,
        |slot, _| *slot = before,
    );
    deltas.underlying.pnl_outcome = Some(Ok(PnlOutcomeAmount {
        delta: pnl_value("79228162514264337593543950335"),
        absolute: before.realized_pnl().unwrap(),
    }));
    policy.fold_fee_into_realized_pnl(
        account(ACCOUNT),
        &asset("BTC"),
        Some(pnl_value("100")),
        &mut deltas,
    );
    let end = policy
        .holdings
        .with(&(account(ACCOUNT), asset("BTC")), |h| *h)
        .unwrap();
    assert_eq!(
        end.realized_pnl_halt_reason(),
        Some(PnlHaltReason::ArithmeticOverflow)
    );
    assert_eq!(
        deltas.underlying.pnl_outcome,
        Some(Err(PnlHaltReason::ArithmeticOverflow))
    );
}

#[test]
fn a_zero_owned_movement_preserves_the_lost_basis_through_bucket_writes() {
    let policy = fixture(false);
    let deltas = movement_deltas();
    let before = Holdings::new(ps("1"), ps("0")).force_set_realized_pnl_state(
        crate::pretrade::holdings::PositionPnlState::Halted(PnlHaltReason::MissingInitialPnl),
    );
    let after = before
        .apply_fill_inflow(ps("-1"))
        .unwrap()
        .hold_allow_negative(ps("1"))
        .unwrap()
        .apply_fill_inflow(ps("1"))
        .unwrap();
    assert_eq!(
        before.available().checked_add(before.held()),
        after.available().checked_add(after.held())
    );
    let (end, leg) = step(&policy, before, after, deltas.settlement, &deltas, false);
    assert!(end.lost_cost_basis());
    assert!(leg.movement.is_none());
    assert_eq!(leg.pnl_outcome, None);
}

#[test]
fn a_foreign_rearm_is_not_overwritten_by_the_reports_previous_halt() {
    let policy = fixture(true);
    let deltas = movement_deltas();
    let before = Holdings::new(ps("1"), ps("0"))
        .with_avg_entry_price(Some(px("70")))
        .with_realized_pnl(pnl_value("0"));
    let mut leg = deltas.settlement;
    leg.pnl_outcome = Some(Err(PnlHaltReason::MissingFx));
    let (end, leg) = step(
        &policy,
        before,
        before.apply_fill_inflow(ps("-0.5")).unwrap(),
        leg,
        &deltas,
        false,
    );
    assert_eq!(end.realized_pnl(), Some(pnl_value("15")));
    assert_eq!(leg.pnl_outcome, Some(Err(PnlHaltReason::MissingFx)));
}

#[test]
fn an_overflowing_owned_sum_still_ignores_reservation_transfers() {
    let policy = fixture(true);
    let deltas = movement_deltas();
    let before = Holdings::new(ps("79228162514264337593543950334"), ps("1"))
        .with_avg_entry_price(Some(px("70")));
    let (left, leg) = step(
        &policy,
        before,
        before.apply_fill_inflow(ps("1")).unwrap(),
        deltas.settlement,
        &deltas,
        false,
    );
    let reserved = left.hold_allow_negative(ps("1")).unwrap();
    assert!(SpotFundsPolicy::<FullSync, FullSync>::same_position(
        left, reserved
    ));
    let (end, leg) = step(
        &policy,
        reserved,
        reserved.apply_fill_inflow(ps("-1")).unwrap(),
        leg,
        &deltas,
        false,
    );
    assert_eq!(end.avg_entry_price(), before.avg_entry_price());
    assert_eq!(end.realized_pnl_outcome(), before.realized_pnl_outcome());
    assert_eq!(leg.account_pnl, Ok(None));
    assert_eq!(leg.movement.unwrap().contribution, Ok(None));
    let different =
        Holdings::new(ps("79228162514264337593543950335"), ps("3")).with_position_accounting(left);
    assert!(!SpotFundsPolicy::<FullSync, FullSync>::same_position(
        left, different
    ));
}

#[test]
fn foreign_write_ends_netting_before_fee_halt_or_release() {
    for action in ["fee", "halt", "release"] {
        let policy = fixture(true);
        let mut deltas = movement_deltas();
        let before = Holdings::new(ps("2"), ps("0")).with_avg_entry_price(Some(px("70")));
        let (left, leg) = step(
            &policy,
            before,
            before.apply_fill_inflow(ps("-1")).unwrap(),
            deltas.underlying,
            &deltas,
            false,
        );
        deltas.underlying = leg;
        let foreign = left.with_realized_pnl(pnl_value("40"));
        policy.holdings.with_mut(
            (account(ACCOUNT), asset("BTC")),
            Holdings::zero,
            |slot, _| *slot = foreign,
        );
        match action {
            "fee" => policy.fold_fee_into_realized_pnl(
                account(ACCOUNT),
                &asset("BTC"),
                Some(pnl_value("-10")),
                &mut deltas,
            ),
            "halt" => policy.halt_position_pnl(
                account(ACCOUNT),
                &asset("BTC"),
                PnlHaltReason::MissingFx,
                &mut deltas,
            ),
            "release" => policy
                .release_leg(
                    account(ACCOUNT),
                    &asset("BTC"),
                    LegKind::Underlying,
                    ps("0"),
                    ps("1"),
                    &mut deltas,
                )
                .unwrap(),
            _ => unreachable!(),
        }
        assert!(deltas.underlying.movement.is_none(), "{action}");
        assert_eq!(
            deltas.underlying.account_pnl,
            Ok(Some(pnl_value("30"))),
            "{action}"
        );
    }
}

#[test]
fn release_does_not_claim_a_foreign_halt() {
    let policy = fixture(false);
    let mut deltas = movement_deltas();
    let before = Holdings::new(ps("2"), ps("1")).with_avg_entry_price(Some(px("70")));
    let (left, leg) = step(
        &policy,
        before,
        before.apply_fill_inflow(ps("-1")).unwrap(),
        deltas.underlying,
        &deltas,
        false,
    );
    deltas.underlying = leg;
    deltas.underlying.final_holdings = Some(left);
    let foreign = left.force_set_realized_pnl_state(
        crate::pretrade::holdings::PositionPnlState::Halted(PnlHaltReason::MissingInitialPnl),
    );
    policy.holdings.with_mut(
        (account(ACCOUNT), asset("BTC")),
        Holdings::zero,
        |slot, _| *slot = foreign,
    );
    policy
        .release_leg(
            account(ACCOUNT),
            &asset("BTC"),
            LegKind::Underlying,
            ps("1"),
            ps("0"),
            &mut deltas,
        )
        .unwrap();
    policy.halt_position_pnl(
        account(ACCOUNT),
        &asset("BTC"),
        PnlHaltReason::ArithmeticOverflow,
        &mut deltas,
    );
    let end = policy
        .holdings
        .with(&(account(ACCOUNT), asset("BTC")), |h| *h)
        .unwrap();
    assert_eq!(
        end.realized_pnl_halt_reason(),
        Some(PnlHaltReason::MissingInitialPnl)
    );
}

#[test]
fn written_tiny_reversal_opens_at_the_rate() {
    for quoted in [true, false] {
        let policy = fixture(quoted);
        let deltas = movement_deltas();
        let before =
            Holdings::new(ps("0"), ps("100000000000")).with_avg_entry_price(Some(px("70")));
        let after = Holdings::new(ps("-100000000.000000000000000001"), ps("100000000"))
            .with_position_accounting(before);
        let (end, _) = step(&policy, before, after, deltas.settlement, &deltas, false);
        assert_eq!(
            end.available().checked_add(end.held()).unwrap(),
            ps("-0.000000000000000001")
        );
        assert_eq!(end.avg_entry_price(), quoted.then_some(px("100")));
        assert_eq!(end.lost_cost_basis(), !quoted);
    }
}

#[test]
fn fee_expense_alone_does_not_publish_an_average() {
    let policy = fixture(true);
    let mut deltas = movement_deltas();
    policy.holdings.with_mut(
        (account(ACCOUNT), asset("BTC")),
        Holdings::zero,
        |slot, _| *slot = Holdings::new(ps("2"), ps("0")).with_avg_entry_price(Some(px("70"))),
    );
    policy.fold_fee_into_realized_pnl(
        account(ACCOUNT),
        &asset("BTC"),
        Some(pnl_value("-10")),
        &mut deltas,
    );
    assert!(!deltas.underlying.position_touched);
}

#[test]
fn a_fee_fold_publishes_the_average_after_a_foreign_close() {
    let policy = fixture(true);
    let mut deltas = movement_deltas();
    let before = Holdings::new(ps("2"), ps("0")).with_avg_entry_price(Some(px("70")));
    let (left, leg) = step(
        &policy,
        before,
        before.apply_fill_inflow(ps("-1")).unwrap(),
        deltas.underlying,
        &deltas,
        false,
    );
    deltas.underlying = leg;
    let closed = left
        .realize_position_fill(ps("-1"), px("100"))
        .unwrap()
        .holdings()
        .apply_fill_inflow(ps("-1"))
        .unwrap();
    policy.holdings.with_mut(
        (account(ACCOUNT), asset("BTC")),
        Holdings::zero,
        |slot, _| *slot = closed,
    );
    policy.fold_fee_into_realized_pnl(
        account(ACCOUNT),
        &asset("BTC"),
        Some(pnl_value("-10")),
        &mut deltas,
    );
    let mut outcomes = Vec::new();
    super::push_leg_outcome(
        &mut outcomes,
        crate::DEFAULT_POLICY_GROUP_ID,
        asset("BTC"),
        &deltas.underlying,
        None,
    );
    assert_eq!(outcomes[0].entry.average_entry_price, None);
}

#[test]
fn a_written_tiny_reduction_keeps_its_original_average() {
    for quoted in [true, false] {
        let policy = fixture(quoted);
        let deltas = movement_deltas();
        let before =
            Holdings::new(ps("0"), ps("100000000000")).with_avg_entry_price(Some(px("0.01")));
        let (left, leg) = step(
            &policy,
            before,
            before.apply_fill_inflow(ps("-100000000000")).unwrap(),
            deltas.settlement,
            &deltas,
            false,
        );
        let (end, _) = step(
            &policy,
            left,
            Holdings::new(ps("0.000000000000000001"), ps("0")).with_position_accounting(left),
            leg,
            &deltas,
            false,
        );
        assert_eq!(
            end.available().checked_add(end.held()).unwrap(),
            ps("0.000000000000000001")
        );
        assert_eq!(end.avg_entry_price(), Some(px("0.01")));
        assert!(!end.lost_cost_basis());
    }
}

#[test]
fn release_refreshes_absolute_after_a_foreign_realization() {
    let policy = fixture(true);
    let mut deltas = movement_deltas();
    let before = Holdings::new(ps("1"), ps("2")).with_avg_entry_price(Some(px("110")));
    let (left, leg) = step(
        &policy,
        before,
        before.apply_fill_inflow(ps("-1")).unwrap(),
        deltas.settlement,
        &deltas,
        false,
    );
    deltas.settlement = leg;
    let foreign = left
        .realize_position_fill(ps("-0.01"), px("100"))
        .unwrap()
        .holdings()
        .apply_fill_inflow(ps("-0.01"))
        .unwrap();
    policy.holdings.with_mut(
        (account(ACCOUNT), asset("BTC")),
        Holdings::zero,
        |slot, _| *slot = foreign,
    );
    policy
        .release_leg(
            account(ACCOUNT),
            &asset("BTC"),
            LegKind::Settlement,
            ps("1"),
            ps("0"),
            &mut deltas,
        )
        .unwrap();
    assert_eq!(
        published_movement_pnl(&deltas.settlement),
        Some(Ok(PnlOutcomeAmount {
            delta: pnl_value("-10"),
            absolute: pnl_value("-10.1"),
        }))
    );
    assert_eq!(
        deltas.settlement.final_holdings.unwrap().realized_pnl(),
        Some(pnl_value("-10.1"))
    );
}
