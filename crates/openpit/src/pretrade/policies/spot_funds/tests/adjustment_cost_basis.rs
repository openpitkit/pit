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
use crate::PnlHaltReason;

const ACCOUNT: u64 = 99_224_416;

fn fixture() -> TestPolicy {
    movement_cost_basis::fixture(true)
}

fn apply(policy: &TestPolicy, adjustment: &TestAdjustment) {
    let mut mutations = Mutations::new();
    run_adjustment_result(policy, account(ACCOUNT), adjustment, &mut mutations).unwrap();
    assert!(!mutations.commit_all().failed());
}

fn trade(
    policy: &TestPolicy,
    base: &str,
    cash: &str,
    side: Side,
    quantity: &str,
    price: &str,
) -> crate::pretrade::PostTradeResult {
    let report = make_report(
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
    );
    run_report_with_currency(policy, &report, asset("USD"))
}

fn adjustment_context(
    currency: Option<&str>,
) -> AccountAdjustmentContext<crate::storage::FullLocking> {
    use crate::core::{
        AccountBlockHandle, AccountControl, AccountCurrencies, AccountGroups, AccountGroupsHandle,
        Accounts, BlockedAccounts, ConfigRegistry,
    };
    use crate::storage::{FullLocking, LockingPolicyFactory};
    let builder = engine_builder();
    let storage = builder.storage_builder();
    let groups =
        AccountGroupsHandle::from_inner(FullLocking::new_shared(AccountGroups::new(storage)));
    let blocks =
        AccountBlockHandle::from_inner(FullLocking::new_shared(BlockedAccounts::new(storage)));
    let accounts = Accounts::new(
        groups.clone(),
        blocks.clone(),
        FullLocking::new_shared(AccountCurrencies::new(storage)),
        FullLocking::new_shared(ConfigRegistry::empty()),
    );
    if let Some(currency) = currency {
        accounts.set_currency(account(ACCOUNT), asset(currency));
    }
    AccountAdjustmentContext::with_accounts(
        AccountControl::new(blocks, account(ACCOUNT)),
        accounts,
        groups,
        account(ACCOUNT),
    )
}

fn assert_held_only_average(
    asset_name: &str,
    initial_average: &str,
    held: &str,
    expected: Option<&str>,
) {
    let ctx = adjustment_context(Some("USD"));
    let policy = fixture();
    let target = asset(asset_name);
    seed_with_avg(
        &policy,
        account(ACCOUNT),
        target.clone(),
        "10",
        px(initial_average),
    );
    let adjustment = held_adj(
        target.clone(),
        Some(AdjustmentAmount::Absolute(ps(held))),
        None,
        None,
    );
    let mut mutations = Mutations::new();
    let result = <TestPolicy as PreTradePolicy<
        TestOrder,
        TestReport,
        TestAdjustment,
        crate::FullSync,
    >>::apply_account_adjustment(
        &policy, &ctx, account(ACCOUNT), &adjustment, &mut mutations
    )
    .unwrap();
    assert!(result.account_blocks.is_empty());
    let slot = holdings_of(&policy, account(ACCOUNT), &target).unwrap();
    assert_eq!(slot.available(), ps("10"));
    assert_eq!(slot.held(), ps(held));
    assert_eq!(slot.avg_entry_price(), expected.map(px));
    assert_eq!(result.account_adjustments.len(), 1);
    let entry = &result.account_adjustments[0];
    assert_eq!(entry.asset, target);
    assert_eq!(entry.average_entry_price, expected.map(px));
    assert_eq!(entry.realized_pnl, None);
    assert!(!mutations.commit_all().failed());
}

#[test]
fn held_only_record_publishes_account_currency_average_after_flip() {
    assert_held_only_average("USD", "0.99", "-15", Some("1"));
}

#[test]
fn held_only_record_publishes_no_average_after_other_asset_flip() {
    assert_held_only_average("BTC", "50000", "-15", None);
}

#[test]
fn incoming_bounds_and_proceeds_alone_do_not_publish_average() {
    let policy = fixture();
    let acc = account(ACCOUNT);
    seed_with_avg(&policy, acc, asset("BTC"), "10", px("50000"));
    for (adjustment, outcomes) in [
        (
            incoming_adj(
                asset("BTC"),
                Some(AdjustmentAmount::Absolute(ps("2"))),
                Some(ps("0")),
                Some(ps("20")),
            ),
            1,
        ),
        (
            bounded_adj(asset("BTC"), None, Some(ps("0")), Some(ps("20"))),
            0,
        ),
        (
            held_adj(asset("BTC"), None, Some(ps("0")), Some(ps("20"))),
            0,
        ),
        (
            incoming_adj(asset("BTC"), None, Some(ps("0")), Some(ps("20"))),
            0,
        ),
    ] {
        let mut mutations = Mutations::new();
        let result = run_adjustment_result(&policy, acc, &adjustment, &mut mutations).unwrap();
        assert!(result.account_blocks.is_empty());
        assert_eq!(result.account_adjustments.len(), outcomes);
        for entry in result.account_adjustments {
            assert_eq!(entry.average_entry_price, None);
        }
        assert!(!mutations.commit_all().failed());
        assert_eq!(
            holdings_of(&policy, acc, &asset("BTC"))
                .unwrap()
                .avg_entry_price(),
            Some(px("50000"))
        );
    }
    let policy = fixture();
    seed_with_avg(&policy, acc, asset("BTC"), "-10", px("50000"));
    let adjustment = proceeds_adj(
        adj(asset("BTC"), None),
        "USD",
        AdjustmentAmount::Absolute(ps("100")),
    );
    let mut mutations = Mutations::new();
    let result = run_proceeds_adjustment(&policy, acc, &adjustment, &mut mutations).unwrap();
    assert!(result.account_blocks.is_empty());
    assert_eq!(result.account_adjustments.len(), 1);
    assert_eq!(result.account_adjustments[0].average_entry_price, None);
    assert!(!mutations.commit_all().failed());
    assert_eq!(
        holdings_of(&policy, acc, &asset("BTC"))
            .unwrap()
            .avg_entry_price(),
        Some(px("50000"))
    );
}

#[test]
fn flipped_adjustment_does_not_invent_a_closing_loss() {
    let policy = fixture();
    seed_with_avg(&policy, account(ACCOUNT), asset("BTC"), "10", px("50000"));
    apply(
        &policy,
        &adj(asset("BTC"), Some(AdjustmentAmount::Absolute(ps("-5")))),
    );
    let result = trade(&policy, "BTC", "USD", Side::Buy, "5", "60000");
    assert!(
        result
            .account_pnls
            .iter()
            .any(|entry| entry.result == Err(PnlHaltReason::MissingCostBasis)),
        "{:?}",
        result.account_pnls
    );
}

#[test]
fn each_quantity_field_and_direction_classifies_the_final_record() {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Field {
        Balance,
        Held,
        Both,
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Metadata {
        Absent,
        Average,
        Numeric,
        Missing,
        Overflow,
    }
    for (initial, ending, change) in [("10", "-5", "-15"), ("-10", "5", "15")] {
        for field in [Field::Balance, Field::Held, Field::Both] {
            for delta in [false, true] {
                for basis in ["average", "absent", "lost"] {
                    for metadata in [
                        Metadata::Absent,
                        Metadata::Average,
                        Metadata::Numeric,
                        Metadata::Missing,
                        Metadata::Overflow,
                    ] {
                        let policy = fixture();
                        let start = Holdings::new(ps(initial), PositionSize::ZERO)
                            .with_avg_entry_price((basis == "average").then(|| px("50000")))
                            .with_lost_cost_basis(basis == "lost");
                        policy.holdings.with_mut(
                            (account(ACCOUNT), asset("BTC")),
                            Holdings::zero,
                            |slot, _| *slot = start,
                        );
                        let amount = |absolute: &str| {
                            if delta {
                                AdjustmentAmount::Delta(ps(change))
                            } else {
                                AdjustmentAmount::Absolute(ps(absolute))
                            }
                        };
                        let mut adjustment = adj(asset("BTC"), None);
                        match field {
                            Field::Balance => adjustment.balance = Some(amount(ending)),
                            Field::Held => adjustment.held = Some(amount(change)),
                            Field::Both => {
                                let (available, held, available_delta) = if initial == "10" {
                                    ("-10", "5", "-20")
                                } else {
                                    ("10", "-5", "20")
                                };
                                adjustment.balance = Some(if delta {
                                    AdjustmentAmount::Delta(ps(available_delta))
                                } else {
                                    AdjustmentAmount::Absolute(ps(available))
                                });
                                adjustment.held = Some(if delta {
                                    AdjustmentAmount::Delta(ps(held))
                                } else {
                                    AdjustmentAmount::Absolute(ps(held))
                                });
                            }
                        }
                        match metadata {
                            Metadata::Average => {
                                adjustment.balance_average_entry_price = Some(px("60000"))
                            }
                            Metadata::Numeric => {
                                adjustment.pnl_operation =
                                    Some(crate::PnlState::Value(pnl_value("7")))
                            }
                            Metadata::Missing => {
                                adjustment.pnl_operation =
                                    Some(crate::PnlState::Halted(PnlHaltReason::MissingCostBasis))
                            }
                            Metadata::Overflow => {
                                adjustment.pnl_operation =
                                    Some(crate::PnlState::Halted(PnlHaltReason::ArithmeticOverflow))
                            }
                            Metadata::Absent => {}
                        }
                        let mut mutations = Mutations::new();
                        let result = run_adjustment_result(
                            &policy,
                            account(ACCOUNT),
                            &adjustment,
                            &mut mutations,
                        )
                        .unwrap();
                        assert!(result.account_blocks.is_empty());
                        let end = holdings_of(&policy, account(ACCOUNT), &asset("BTC")).unwrap();
                        let expected_avg = (metadata == Metadata::Average).then(|| px("60000"));
                        let expected_lost = match metadata {
                            Metadata::Average | Metadata::Missing => false,
                            Metadata::Overflow => true,
                            Metadata::Absent | Metadata::Numeric => basis != "absent",
                        };
                        assert_eq!(
                            end.avg_entry_price(),
                            expected_avg,
                            "{initial} {field:?} {delta} {basis} {metadata:?}"
                        );
                        assert_eq!(
                            end.lost_cost_basis(),
                            expected_lost,
                            "{initial} {field:?} {delta} {basis} {metadata:?}"
                        );
                        if metadata == Metadata::Absent {
                            let entry = result
                                .account_adjustments
                                .iter()
                                .find(|entry| entry.asset == asset("BTC"))
                                .expect("the adjusted asset must have an outcome");
                            assert_eq!(entry.average_entry_price, None);
                        }
                        assert!(!mutations.rollback_all().failure().failed());
                        assert_eq!(
                            holdings_of(&policy, account(ACCOUNT), &asset("BTC")).unwrap(),
                            start
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn same_side_flat_and_split_records_obey_their_own_boundaries() {
    for (initial, held, records, average, lost) in [
        ("10", "0", vec![(Some("15"), None)], Some("50000"), false),
        ("10", "0", vec![(Some("5"), None)], Some("50000"), false),
        ("10", "0", vec![(Some("10"), None)], Some("50000"), false),
        ("10", "0", vec![(Some("0"), None)], None, false),
        (
            "10",
            "0",
            vec![(Some("0"), None), (Some("-5"), None)],
            None,
            false,
        ),
        (
            "-15",
            "10",
            vec![(Some("-5"), None), (None, Some("0"))],
            None,
            true,
        ),
        (
            "-15",
            "10",
            vec![(None, Some("0")), (Some("-5"), None)],
            Some("50000"),
            false,
        ),
        (
            "-15",
            "10",
            vec![(Some("-5"), Some("0"))],
            Some("50000"),
            false,
        ),
    ] {
        let policy = fixture();
        let mut initial_record = adj_with_avg(
            asset("BTC"),
            Some(AdjustmentAmount::Absolute(ps(initial))),
            Some(px("50000")),
        );
        initial_record.held = Some(AdjustmentAmount::Absolute(ps(held)));
        apply(&policy, &initial_record);
        for (balance, held) in records {
            let mut adjustment = adj(
                asset("BTC"),
                balance.map(|v| AdjustmentAmount::Absolute(ps(v))),
            );
            adjustment.held = held.map(|v| AdjustmentAmount::Absolute(ps(v)));
            apply(&policy, &adjustment);
        }
        let slot = holdings_of(&policy, account(ACCOUNT), &asset("BTC"));
        assert_eq!(
            slot.and_then(|slot| slot.avg_entry_price()),
            average.map(px)
        );
        assert_eq!(slot.is_some_and(|slot| slot.lost_cost_basis()), lost);
    }
    let policy = fixture();
    seed_with_avg(&policy, account(ACCOUNT), asset("BTC"), "10", px("50000"));
    apply(
        &policy,
        &adj(asset("BTC"), Some(AdjustmentAmount::Absolute(ps("15")))),
    );
    trade(&policy, "BTC", "USD", Side::Sell, "5", "60000");
    assert_eq!(
        holdings_of(&policy, account(ACCOUNT), &asset("BTC"))
            .unwrap()
            .realized_pnl(),
        Some(pnl_value("50000"))
    );
}

#[test]
fn rollback_and_later_average_restore_numeric_closes() {
    for rollback in [false, true] {
        let policy = fixture();
        seed_with_avg(&policy, account(ACCOUNT), asset("BTC"), "10", px("50000"));
        let mut mutations = Mutations::new();
        run_adjustment_result(
            &policy,
            account(ACCOUNT),
            &adj(asset("BTC"), Some(AdjustmentAmount::Absolute(ps("-5")))),
            &mut mutations,
        )
        .unwrap();
        if rollback {
            assert!(!mutations.rollback_all().failure().failed());
            let slot = holdings_of(&policy, account(ACCOUNT), &asset("BTC")).unwrap();
            assert_eq!(slot.avg_entry_price(), Some(px("50000")));
            assert!(!slot.lost_cost_basis());
            trade(&policy, "BTC", "USD", Side::Sell, "10", "60000");
            assert_eq!(
                holdings_of(&policy, account(ACCOUNT), &asset("BTC"))
                    .unwrap()
                    .realized_pnl(),
                Some(pnl_value("100000"))
            );
        } else {
            assert!(!mutations.commit_all().failed());
            apply(
                &policy,
                &adj_with_avg(asset("BTC"), None, Some(px("55000"))),
            );
            trade(&policy, "BTC", "USD", Side::Buy, "5", "60000");
            assert_eq!(
                holdings_of(&policy, account(ACCOUNT), &asset("BTC"))
                    .unwrap()
                    .realized_pnl(),
                Some(pnl_value("-25000"))
            );
        }
    }
}

#[test]
fn batch_rollback_restores_the_original_average_and_scale() {
    for replace_scale in [false, true] {
        let policy = fixture();
        seed_with_avg(
            &policy,
            account(ACCOUNT),
            asset("BTC"),
            "10",
            px("50000.00"),
        );
        let before = holdings_of(&policy, account(ACCOUNT), &asset("BTC")).unwrap();
        let mut mutations = Mutations::new();
        if replace_scale {
            run_adjustment_result(
                &policy,
                account(ACCOUNT),
                &adj_with_avg(asset("BTC"), None, Some(px("50000"))),
                &mut mutations,
            )
            .unwrap();
        }
        for balance in ["-5", "-3"] {
            run_adjustment_result(
                &policy,
                account(ACCOUNT),
                &adj(asset("BTC"), Some(AdjustmentAmount::Absolute(ps(balance)))),
                &mut mutations,
            )
            .unwrap();
        }
        assert!(!mutations.rollback_all().failure().failed());
        let restored = holdings_of(&policy, account(ACCOUNT), &asset("BTC")).unwrap();
        assert_eq!(restored, before, "replace_scale={replace_scale}");
        assert_eq!(
            restored.avg_entry_price().unwrap().to_decimal().scale(),
            2,
            "replace_scale={replace_scale}"
        );
    }
}

#[test]
fn rollback_restores_an_equal_average_with_its_original_scale() {
    let policy = fixture();
    seed_with_avg(
        &policy,
        account(ACCOUNT),
        asset("BTC"),
        "10",
        px("50000.00"),
    );
    let mut mutations = Mutations::new();
    run_adjustment_result(
        &policy,
        account(ACCOUNT),
        &adj_with_avg(asset("BTC"), None, Some(px("50000"))),
        &mut mutations,
    )
    .unwrap();
    assert_eq!(
        holdings_of(&policy, account(ACCOUNT), &asset("BTC"))
            .unwrap()
            .avg_entry_price()
            .unwrap()
            .to_decimal()
            .scale(),
        0
    );
    assert!(!mutations.rollback_all().failure().failed());
    let restored = holdings_of(&policy, account(ACCOUNT), &asset("BTC")).unwrap();
    assert_eq!(restored.avg_entry_price(), Some(px("50000.00")));
    assert_eq!(restored.avg_entry_price().unwrap().to_decimal().scale(), 2);
}

#[test]
fn lost_basis_halts_all_valuation_axes() {
    for axis in SpotFundsPnlBoundsAxis::ALL {
        let policy = fixture();
        seed_with_avg(&policy, account(ACCOUNT), asset("BTC"), "10", px("50000"));
        apply(
            &policy,
            &adj(asset("BTC"), Some(AdjustmentAmount::Absolute(ps("-5")))),
        );
        let mut configured = settings(0);
        configured
            .set_pnl_axis_global_barriers(
                axis,
                [SpotFundsPnlBoundsBarrier {
                    currency: asset("USD"),
                    lower_bound: Some(pnl_value("-999999")),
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
        assert!(block.is_some(), "{axis:?}");
        assert!(format!("{block:?}").contains("MissingCostBasis"));
    }
}

#[test]
fn known_account_currency_reopens_at_one_and_unknown_currency_loses_basis() {
    for known in [false, true] {
        let ctx = adjustment_context(known.then_some("USD"));
        let policy = fixture();
        seed_with_avg(
            &policy,
            account(ACCOUNT),
            asset("USD"),
            "100000",
            px("0.99"),
        );
        for rollback in [true, false] {
            let mut mutations = Mutations::new();
            let adjustment_result = <TestPolicy as PreTradePolicy<
                TestOrder,
                TestReport,
                TestAdjustment,
                crate::FullSync,
            >>::apply_account_adjustment(
                &policy,
                &ctx,
                account(ACCOUNT),
                &adj(asset("USD"), Some(AdjustmentAmount::Absolute(ps("-20000")))),
                &mut mutations,
            )
            .unwrap();
            let slot = holdings_of(&policy, account(ACCOUNT), &asset("USD")).unwrap();
            assert_eq!(slot.avg_entry_price(), known.then(|| px("1")));
            assert_eq!(slot.lost_cost_basis(), !known);
            let entry = adjustment_result
                .account_adjustments
                .iter()
                .find(|entry| entry.asset == asset("USD"))
                .expect("the balance adjustment must publish an outcome");
            assert_eq!(entry.average_entry_price, known.then(|| px("1")));
            assert_eq!(entry.realized_pnl, None);
            assert!(adjustment_result.account_blocks.is_empty());
            if rollback {
                assert!(!mutations.rollback_all().failure().failed());
                let restored = holdings_of(&policy, account(ACCOUNT), &asset("USD")).unwrap();
                assert_eq!(restored.avg_entry_price(), Some(px("0.99")));
                assert!(!restored.lost_cost_basis());
            } else {
                assert!(!mutations.commit_all().failed());
            }
        }
        if known {
            let result = trade(&policy, "USD", "USD", Side::Buy, "10000", "1");
            let pnl = result
                .account_pnls
                .iter()
                .find(|entry| entry.account_id == account(ACCOUNT))
                .expect("the own trade must publish account PnL")
                .result
                .as_ref()
                .unwrap();
            assert_eq!(pnl.delta, pnl_value("0"));
            assert_eq!(pnl.absolute, pnl_value("0"));
            assert_eq!(
                holdings_of(&policy, account(ACCOUNT), &asset("USD"))
                    .unwrap()
                    .realized_pnl(),
                Some(pnl_value("0"))
            );
        }
    }
}

#[test]
fn an_average_in_an_earlier_record_does_not_cover_a_later_flip() {
    let policy = fixture();
    seed(&policy, account(ACCOUNT), asset("BTC"), "10");
    apply(
        &policy,
        &adj_with_avg(asset("BTC"), None, Some(px("50000"))),
    );
    apply(
        &policy,
        &adj(asset("BTC"), Some(AdjustmentAmount::Absolute(ps("-5")))),
    );
    let slot = holdings_of(&policy, account(ACCOUNT), &asset("BTC")).unwrap();
    assert_eq!(slot.avg_entry_price(), None);
    assert!(slot.lost_cost_basis());
}

#[test]
fn lost_basis_halts_a_settlement_inflow() {
    let policy = fixture();
    seed_with_avg(&policy, account(ACCOUNT), asset("BTC"), "10", px("50000"));
    apply(
        &policy,
        &adj(asset("BTC"), Some(AdjustmentAmount::Absolute(ps("-5")))),
    );
    seed_with_avg(&policy, account(ACCOUNT), asset("ETH"), "1", px("100"));
    let result = trade(&policy, "ETH", "BTC", Side::Sell, "1", "1");
    assert!(
        result
            .account_pnls
            .iter()
            .any(|entry| entry.result == Err(PnlHaltReason::MissingCostBasis)),
        "{:?}",
        result.account_pnls
    );
}

#[test]
fn a_rejected_flip_does_not_change_position_accounting() {
    let policy = fixture();
    seed_with_avg(&policy, account(ACCOUNT), asset("BTC"), "10", px("50000"));
    let before = holdings_of(&policy, account(ACCOUNT), &asset("BTC")).unwrap();
    let mut adjustment = adj(asset("BTC"), Some(AdjustmentAmount::Absolute(ps("-5"))));
    adjustment.balance_lower = Some(ps("0"));
    let mut mutations = Mutations::new();
    assert!(run_adjustment_result(&policy, account(ACCOUNT), &adjustment, &mut mutations).is_err());
    assert_eq!(
        holdings_of(&policy, account(ACCOUNT), &asset("BTC")).unwrap(),
        before
    );
    assert!(!mutations.rollback_all().failure().failed());
}
