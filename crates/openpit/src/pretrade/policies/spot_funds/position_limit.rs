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

//! Worst-case position limit for spot-funds reservations.
//!
//! The owned position is `available + held`. Long projections add the open
//! `incoming`; short projections subtract the open `held`. Fills and releases
//! never take either below zero, so a negative value on the order's side comes
//! from an account adjustment or a rerun giving back more of this order's hold
//! than the slot still holds. That side's projection is undefined and every
//! configured limit reports `PositionLimitExceeded` in its own mode.

use crate::param::{AccountId, Asset, PositionSize, Quantity};
use crate::pretrade::holdings::Holdings;
use crate::pretrade::{Reject, RejectCode, RejectScope, Rejects, RuleMode};

use super::market_data::SpotFundsSettings;
use super::pre_trade::ReservationStep;
use super::rejects::{arithmetic_overflow_reject, collect_review_mark};
use super::SPOT_FUNDS_POLICY_NAME;

pub(super) type Limits = [Option<(RuleMode, Quantity)>; 3];

#[derive(Clone, Copy)]
pub(super) enum Check {
    FirstStepTransition,
    Position {
        limits: Limits,
        earlier_held: PositionSize,
        earlier_incoming: PositionSize,
    },
}

#[derive(Clone, Copy)]
enum ExactArithmeticError {
    Overflow,
    Inexact,
}

pub(super) fn plan(
    settings: &SpotFundsSettings,
    account_id: AccountId,
    steps: &[ReservationStep; 2],
    short: Limits,
) -> [Option<Check>; 2] {
    if steps[0].asset != steps[1].asset {
        return [
            check_for(settings, account_id, &steps[0], None, short),
            check_for(settings, account_id, &steps[1], None, [None; 3]),
        ];
    }

    let first_touches = touches(&steps[0]);
    let second_touches = touches(&steps[1]);
    // A same-asset order touching its slot in both steps gets its verdict on
    // the second step against the pre-order slot rebuilt by undoing the first
    // step.
    // That rebuild is valid only if the first step's own write was exact, so a
    // non-zero net makes the first step prove exactness and fail closed
    // otherwise.
    match (first_touches, second_touches) {
        (false, false) => [None, None],
        (true, false) => [
            check_for(settings, account_id, &steps[0], None, short),
            None,
        ],
        (false, true) => [
            None,
            check_for(settings, account_id, &steps[1], None, [None; 3]),
        ],
        (true, true) => {
            let final_check = check_for(settings, account_id, &steps[1], Some(&steps[0]), short);
            let first_check = final_check.and_then(|_| {
                match aggregate_net(
                    steps[1].held,
                    steps[1].incoming,
                    steps[0].held,
                    steps[0].incoming,
                ) {
                    Ok(net) if net.is_zero() => None,
                    Ok(_) | Err(_) => Some(Check::FirstStepTransition),
                }
            });
            [first_check, final_check]
        }
    }
}

pub(super) fn verify(
    check: Option<Check>,
    asset: &Asset,
    current: Holdings,
    held: PositionSize,
    incoming: PositionSize,
    marks: &mut Vec<Reject>,
) -> Result<(), Rejects> {
    let Some(check) = check else {
        return Ok(());
    };

    let Check::Position {
        limits,
        earlier_held,
        earlier_incoming,
    } = check
    else {
        return verify_first_step_transition(asset, current, held, incoming);
    };

    let net = aggregate_net(held, incoming, earlier_held, earlier_incoming)
        .map_err(|cause| arithmetic_reject(asset, "net", cause))?;
    if net.is_zero() {
        return Ok(());
    }

    let available = exact_add(current.available(), earlier_held)
        .map_err(|cause| arithmetic_reject(asset, "pre-order reconstruction", cause))?;
    let held_before_order = exact_sub(current.held(), earlier_held)
        .map_err(|cause| arithmetic_reject(asset, "pre-order reconstruction", cause))?;
    let incoming_before_order = exact_sub(current.incoming(), earlier_incoming)
        .map_err(|cause| arithmetic_reject(asset, "pre-order reconstruction", cause))?;
    let owned = exact_add(available, held_before_order)
        .map_err(|cause| arithmetic_reject(asset, "pre-order reconstruction", cause))?;
    let (side, field, open) = if net > PositionSize::ZERO {
        ("long", "incoming", incoming_before_order)
    } else {
        ("short", "held", held_before_order)
    };
    // Fills and releases never take `held` or `incoming` below zero, so a
    // negative value on the order's side comes from an account adjustment or
    // a rerun giving back more of this order's hold than the slot still holds.
    // The policy cannot tell how much belongs to open orders, so that side's
    // projection is undefined and every configured limit is breached in its
    // own mode.
    if open < PositionSize::ZERO {
        return report_breaches(limits, marks, |limit| {
            Reject::new(
                SPOT_FUNDS_POLICY_NAME,
                RejectScope::Order,
                RejectCode::PositionLimitExceeded,
                "position projection undefined",
                format!(
                    "asset {asset}, side {side}, negative {field} residual {open}, \
                     limit {limit}"
                ),
            )
        });
    }
    let projected = if net > PositionSize::ZERO {
        exact_add(owned, open).and_then(|position| exact_add(position, net))
    } else {
        exact_sub(owned, open).and_then(|position| exact_add(position, net))
    }
    .map_err(|cause| arithmetic_reject(asset, "projection", cause))?;

    let exceeded = limits.map(|bound| {
        bound.filter(|(_, limit)| {
            let limit = limit.to_position_size();
            if net > PositionSize::ZERO {
                projected > limit
            } else {
                projected < -limit
            }
        })
    });
    report_breaches(exceeded, marks, |limit| {
        Reject::new(
            SPOT_FUNDS_POLICY_NAME,
            RejectScope::Order,
            RejectCode::PositionLimitExceeded,
            "position limit exceeded",
            format!(
                "asset {asset}, side {side}, projected worst-case position \
                 {projected}, limit {limit}"
            ),
        )
    })
}

/// Reports every limit in `breached`: a `Reject` limit rejects the order at
/// once, a review limit adds a mark in its own mode and the check continues.
fn report_breaches(
    breached: Limits,
    marks: &mut Vec<Reject>,
    reject_for: impl Fn(PositionSize) -> Reject,
) -> Result<(), Rejects> {
    for (mode, limit) in breached.into_iter().flatten() {
        let reject = reject_for(limit.to_position_size()).with_mode(mode);
        if mode == RuleMode::Reject {
            return Err(reject.into());
        }
        collect_review_mark(marks, reject);
    }
    Ok(())
}

fn check_for(
    settings: &SpotFundsSettings,
    account_id: AccountId,
    step: &ReservationStep,
    earlier: Option<&ReservationStep>,
    short: Limits,
) -> Option<Check> {
    let mut limits = settings.position_limit_for(account_id, &step.asset);
    if short.iter().any(Option::is_some) {
        let net = aggregate_net(
            step.held,
            step.incoming,
            earlier.map_or(PositionSize::ZERO, |s| s.held),
            earlier.map_or(PositionSize::ZERO, |s| s.incoming),
        );
        // An inexact projection must still enter verify and fail closed.
        if !matches!(net, Ok(value) if value >= PositionSize::ZERO) {
            for (bound, candidate) in limits.iter_mut().zip(short) {
                if let Some((mode, depth)) = candidate {
                    *bound = Some((mode, bound.map_or(depth, |(_, limit)| limit.min(depth))));
                }
            }
        }
    }
    limits.iter().any(Option::is_some).then(|| Check::Position {
        limits,
        earlier_held: earlier.map_or(PositionSize::ZERO, |step| step.held),
        earlier_incoming: earlier.map_or(PositionSize::ZERO, |step| step.incoming),
    })
}

fn touches(step: &ReservationStep) -> bool {
    !step.held.is_zero() || !step.incoming.is_zero()
}

fn verify_first_step_transition(
    asset: &Asset,
    current: Holdings,
    held: PositionSize,
    incoming: PositionSize,
) -> Result<(), Rejects> {
    exact_sub(current.available(), held)
        .and_then(|_| exact_add(current.held(), held))
        .and_then(|_| exact_add(current.incoming(), incoming))
        .map(|_| ())
        .map_err(|cause| arithmetic_reject(asset, "first-step transition", cause))
}

fn arithmetic_reject(asset: &Asset, stage: &str, error: ExactArithmeticError) -> Rejects {
    let cause = match error {
        ExactArithmeticError::Overflow => "overflow",
        ExactArithmeticError::Inexact => "inexact",
    };
    Rejects::from(arithmetic_overflow_reject(
        SPOT_FUNDS_POLICY_NAME,
        RejectScope::Order,
        format!(
            "position-limit arithmetic failure: asset {asset}, stage {stage}, \
             cause {cause}",
        ),
    ))
}

fn step_net(
    held: PositionSize,
    incoming: PositionSize,
) -> Result<PositionSize, ExactArithmeticError> {
    exact_sub(incoming, held)
}

fn aggregate_net(
    held: PositionSize,
    incoming: PositionSize,
    earlier_held: PositionSize,
    earlier_incoming: PositionSize,
) -> Result<PositionSize, ExactArithmeticError> {
    step_net(held, incoming).and_then(|net| {
        step_net(earlier_held, earlier_incoming).and_then(|earlier| exact_add(earlier, net))
    })
}

fn exact_add(
    left: PositionSize,
    right: PositionSize,
) -> Result<PositionSize, ExactArithmeticError> {
    let result = left
        .checked_add(right)
        .map_err(|_| ExactArithmeticError::Overflow)?;
    // Each round trip catches precision lost from one operand order.
    if result.checked_sub(left).ok() == Some(right) && result.checked_sub(right).ok() == Some(left)
    {
        Ok(result)
    } else {
        Err(ExactArithmeticError::Inexact)
    }
}

fn exact_sub(
    left: PositionSize,
    right: PositionSize,
) -> Result<PositionSize, ExactArithmeticError> {
    let result = left
        .checked_sub(right)
        .map_err(|_| ExactArithmeticError::Overflow)?;
    // Each round trip catches precision lost from one operand order.
    if result.checked_add(right).ok() == Some(left) && left.checked_sub(result).ok() == Some(right)
    {
        Ok(result)
    } else {
        Err(ExactArithmeticError::Inexact)
    }
}

#[cfg(test)]
mod tests;
