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

//! Small constructors for [`Reject`] / [`AccountBlock`] values used by
//! [`SpotFundsPolicy`](super::SpotFundsPolicy).

use crate::param::{Asset, PositionSize};
use crate::pretrade::policy::{field_access_error_account_adjustment_reject, PolicyName};
use crate::pretrade::{AccountBlock, Reject, RejectCode, RejectScope, Rejects, RuleMode};
use crate::{PnlHaltReason, PnlState};

/// Blocks the account when `barrier` is denominated in another currency than
/// the effective account currency it was resolved with.
///
/// Callers must pass the effective currency the barrier was resolved with.
/// `SpotFundsSettings::pnl_barrier_for` already drops group and global
/// barriers whose currency does not match, so a mismatch reaching here can only
/// come from an account-scope barrier, which always controls its account and
/// therefore faults instead of being skipped. No provenance: the mismatch is a
/// static configuration condition, independent of the asserted mutation, so a
/// rollback must not clear it.
pub(super) fn account_pnl_barrier_currency_mismatch_block(
    account_currency: Option<&Asset>,
    barrier: &super::SpotFundsPnlBoundsBarrier,
) -> Option<AccountBlock> {
    let account_currency = account_currency.filter(|currency| *currency != &barrier.currency)?;
    Some(
        super::super::pnl_bounds::pnl_barrier_currency_mismatch_account_block(
            super::SPOT_FUNDS_POLICY_NAME,
            format!(
                "account currency {account_currency}, barrier currency {}",
                barrier.currency,
            ),
        ),
    )
}

pub(super) fn account_pnl_block_for_barriers<'a>(
    barriers: impl IntoIterator<
        Item = (
            crate::pretrade::RuleMode,
            &'a super::SpotFundsPnlBoundsBarrier,
        ),
    >,
    account_currency: Option<&Asset>,
    state: crate::PnlState,
    provenance: Option<u64>,
) -> Option<AccountBlock> {
    barriers.into_iter().find_map(|(mode, barrier)| {
        account_pnl_block_for_state(account_currency, state, mode, barrier, provenance, None)
    })
}

pub(super) fn account_pnl_block_for_state(
    account_currency: Option<&Asset>,
    state: PnlState,
    mode: RuleMode,
    barrier: &super::SpotFundsPnlBoundsBarrier,
    provenance: Option<u64>,
    marks: Option<&mut Vec<Reject>>,
) -> Option<AccountBlock> {
    if let Some(block) = account_pnl_barrier_currency_mismatch_block(account_currency, barrier) {
        return Some(block);
    }
    let block =
        labelled_pnl_block_for_state(state, barrier, super::super::pnl_bounds::REALIZED_PNL_LABEL)?
            .with_provenance(provenance);
    classify_pnl_block(mode, state, block, marks)
}

pub(super) fn classify_pnl_block(
    mode: RuleMode,
    state: PnlState,
    block: AccountBlock,
    marks: Option<&mut Vec<Reject>>,
) -> Option<AccountBlock> {
    if mode == RuleMode::Reject || matches!(state, PnlState::Halted(_)) {
        return Some(block);
    }
    if let Some(marks) = marks {
        collect_review_mark(marks, Reject::from(block).with_mode(mode));
    }
    None
}

fn labelled_pnl_block_for_state(
    state: PnlState,
    barrier: &super::SpotFundsPnlBoundsBarrier,
    label: &str,
) -> Option<AccountBlock> {
    match state {
        PnlState::Value(absolute) => {
            let sides = super::super::pnl_bounds::breached_sides(
                barrier.lower_bound,
                barrier.upper_bound,
                absolute,
            );
            (!sides.is_empty()).then(|| {
                super::super::pnl_bounds::pnl_breach_account_block(
                    super::SPOT_FUNDS_POLICY_NAME,
                    super::super::pnl_bounds::labelled_barrier_breach_details(
                        &sides,
                        barrier.lower_bound,
                        barrier.upper_bound,
                        absolute,
                        label,
                        "currency",
                        &barrier.currency,
                    ),
                )
            })
        }
        PnlState::Halted(reason) => Some(account_pnl_halted_block(
            super::SPOT_FUNDS_POLICY_NAME,
            reason,
        )),
    }
}

pub(super) fn insufficient_funds_reject(
    policy: &str,
    asset: &Asset,
    available: PositionSize,
    requested: PositionSize,
) -> Reject {
    Reject::new(
        policy,
        RejectScope::Order,
        RejectCode::InsufficientFunds,
        "spot funds insufficient",
        format!("asset {asset}: available {available}, requested {requested}"),
    )
}

pub(super) fn adj_field<Policy: PolicyName + ?Sized, Field>(
    policy: &Policy,
    name: &str,
    result: Result<Field, crate::RequestFieldAccessError>,
) -> Result<Field, Rejects> {
    result.map_err(|e| {
        Rejects::from(field_access_error_account_adjustment_reject(
            policy, name, &e,
        ))
    })
}

pub(super) fn order_value_calculation_failed_reject(
    policy: &str,
    details: impl Into<String>,
) -> Reject {
    Reject::new(
        policy,
        RejectScope::Order,
        RejectCode::OrderValueCalculationFailed,
        "order value calculation failed",
        details.into(),
    )
}

fn pnl_axis_label(axis: super::SpotFundsPnlBoundsAxis) -> &'static str {
    match axis {
        super::SpotFundsPnlBoundsAxis::AccountUnrealized => "account unrealized pnl",
        super::SpotFundsPnlBoundsAxis::AccountTotal => "account total pnl",
        super::SpotFundsPnlBoundsAxis::PositionUnrealized => "position unrealized pnl",
        super::SpotFundsPnlBoundsAxis::PositionTotal => "position total pnl",
    }
}

pub(super) fn pnl_axis_currency_mismatch_block(
    axis: super::SpotFundsPnlBoundsAxis,
    account_currency: Option<&Asset>,
    barrier: &super::SpotFundsPnlBoundsBarrier,
) -> Option<AccountBlock> {
    account_pnl_barrier_currency_mismatch_block(account_currency, barrier).map(|mut block| {
        block.details = format!("{}: {}", pnl_axis_label(axis), block.details);
        block
    })
}

pub(super) fn pnl_axis_block_for_state(
    axis: super::SpotFundsPnlBoundsAxis,
    asset: Option<&Asset>,
    state: PnlState,
    barrier: &super::SpotFundsPnlBoundsBarrier,
) -> Option<AccountBlock> {
    let label = pnl_axis_label(axis);
    let mut block = labelled_pnl_block_for_state(state, barrier, label)?;
    if matches!(state, PnlState::Halted(_)) {
        block.details = format!("{label}: {}", block.details);
    }
    if let Some(asset) = asset {
        block.details.push_str(&format!(", asset {asset}"));
    }
    Some(block)
}

pub(super) fn account_pnl_halted_block(policy: &str, reason: PnlHaltReason) -> AccountBlock {
    AccountBlock::new(
        policy,
        RejectCode::PnlKillSwitchTriggered,
        "account pnl calculation halted",
        format!("halt reason {reason:?}"),
    )
}

pub(super) fn arithmetic_overflow_reject(
    policy: &str,
    scope: RejectScope,
    details: impl Into<String>,
) -> Reject {
    Reject::new(
        policy,
        scope,
        RejectCode::ArithmeticOverflow,
        "arithmetic overflow",
        details.into(),
    )
}

pub(super) fn arithmetic_overflow_account_block(
    policy: &str,
    details: impl Into<String>,
) -> AccountBlock {
    AccountBlock::new(
        policy,
        RejectCode::ArithmeticOverflow,
        "arithmetic overflow",
        details.into(),
    )
}

pub(super) fn account_adjustment_bounds_exceeded_reject(
    policy: &str,
    asset: &Asset,
    field: &str,
    actual: PositionSize,
    lower: Option<PositionSize>,
    upper: Option<PositionSize>,
) -> Reject {
    Reject::new(
        policy,
        RejectScope::Account,
        RejectCode::AccountAdjustmentBoundsExceeded,
        "account adjustment bounds exceeded",
        format!(
            "asset {asset}: {field} {actual}, \
             lower {lower:?}, upper {upper:?}"
        ),
    )
}

/// A short-sale proceeds correction whose result is negative.
pub(super) fn short_proceeds_negative_reject(
    policy: &str,
    asset: &Asset,
    currency: &Asset,
    amount: PositionSize,
) -> Reject {
    Reject::new(
        policy,
        RejectScope::Account,
        RejectCode::InvalidFieldValue,
        "short-sale proceeds cannot be negative",
        format!("asset {asset}: proceeds in {currency} would be {amount}"),
    )
}

/// An adjustment that leaves short-sale proceeds held for a position that is
/// not short.
pub(super) fn short_proceeds_without_short_reject(
    policy: &str,
    asset: &Asset,
    available: PositionSize,
    held: PositionSize,
) -> Reject {
    Reject::new(
        policy,
        RejectScope::Account,
        RejectCode::InvalidFieldValue,
        "short-sale proceeds held without a short position",
        format!(
            "asset {asset}: available {available}, held {held} is not short, \
             but short-sale proceeds remain held"
        ),
    )
}

/// A sale that opens or extends a short while free funds are negative.
pub(super) fn short_sale_with_negative_funds_reject(
    policy: &str,
    settlement_asset: &Asset,
    available: PositionSize,
    held: PositionSize,
) -> Reject {
    Reject::new(
        policy,
        RejectScope::Order,
        RejectCode::ShortSaleRestriction,
        "short sale while free funds are negative",
        format!(
            "the sale opens or extends a short, \
             asset {settlement_asset}: available {available}, held {held}"
        ),
    )
}

/// A buy whose short cover, exempt from the funds gate, was taken by another
/// order before its reservation completed.
pub(super) fn short_cover_taken_reject(
    policy: &str,
    asset: &Asset,
    uncovered: PositionSize,
    cover: PositionSize,
) -> Reject {
    Reject::new(
        policy,
        RejectScope::Order,
        RejectCode::InsufficientFunds,
        "spot funds insufficient",
        format!(
            "asset {asset}: uncovered short {uncovered}, \
             cover reserved without funds check {cover}"
        ),
    )
}

/// Keeps the first violated rule of each review mode in evaluation order.
pub(super) fn collect_review_mark(marks: &mut Vec<Reject>, mark: Reject) {
    if !marks.iter().any(|existing| existing.mode == mark.mode) {
        marks.push(mark);
    }
}
