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

//! Short-sale proceeds held apart from free funds until the short is covered.
//!
//! A sale that takes a position below zero opens a short; its proceeds do not
//! become spendable cash. They are held per `(account, shorted asset)` and per
//! proceeds currency, and a buy that covers the short releases them to free
//! cash in proportion to the covered quantity. The difference between the
//! released share and the cover cost is the cover's gain or loss. An instrument
//! whose underlying is its settlement asset pays in the asset it trades and
//! holds no proceeds apart.

use std::collections::BTreeMap;

use crate::core::AccountAdjustmentShortProceeds;
use crate::param::{AccountId, AdjustmentAmount, Asset, PositionSize, Price, Quantity};
use crate::pretrade::holdings::{AdjustmentOverflowError, Holdings};
use crate::pretrade::{RejectScope, Rejects};
use crate::storage::{LockingPolicyFactory, Storage};

use super::rejects::{
    arithmetic_overflow_reject, short_proceeds_negative_reject, short_proceeds_without_short_reject,
};

/// Proceeds held for one asset's open short, by proceeds currency.
///
/// Holds only positive amounts: a currency whose proceeds reach zero is
/// removed, and an empty map is removed from the storage.
pub(super) type ShortProceeds = BTreeMap<Asset, PositionSize>;

/// The proceeds `proceeds` hold in `currency`.
///
/// The map stores only positive amounts, so a currency it lacks holds none:
/// this reads the encoding and stands in for no missing value.
pub(super) fn held_in(proceeds: &ShortProceeds, currency: &Asset) -> PositionSize {
    match proceeds.get(currency) {
        Some(amount) => *amount,
        None => PositionSize::ZERO,
    }
}

pub(crate) type ShortProceedsStorage<Factory> = <Factory as LockingPolicyFactory>::Shared<
    Storage<(AccountId, Asset), ShortProceeds, <Factory as LockingPolicyFactory>::Policy>,
>;

/// One currency's change of held proceeds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ShortProceedsChange {
    pub(super) currency: Asset,
    pub(super) delta: PositionSize,
    pub(super) absolute: PositionSize,
}

/// How a fill of the underlying leg touches the held proceeds.
#[derive(Clone, Copy)]
pub(super) enum ShortProceedsFill<'a> {
    /// A sale: the part below a flat position adds its proceeds in `currency`.
    Sale {
        quantity: Quantity,
        price: Price,
        currency: &'a Asset,
    },
    /// A buy: the part within the open short releases a proportional share.
    Cover { quantity: Quantity },
}

/// A slot's net position `available + held`; `None` when it lies beyond the
/// decimal range on the long side.
///
/// An overflowing sum has the sign of both terms, so a long one is known to
/// hold no short. A short beyond the range is an overflow.
fn net_position(holdings: &Holdings) -> Result<Option<PositionSize>, AdjustmentOverflowError> {
    match holdings.available().checked_add(holdings.held()) {
        Ok(position) => Ok(Some(position)),
        Err(_) if holdings.available() > PositionSize::ZERO => Ok(None),
        Err(_) => Err(AdjustmentOverflowError::ArithmeticOverflow),
    }
}

/// Whether a slot holds no short: its net position is not negative.
pub(super) fn is_not_short(holdings: &Holdings) -> Result<bool, AdjustmentOverflowError> {
    Ok(net_position(holdings)?.is_none_or(|position| position >= PositionSize::ZERO))
}

/// The open short of a slot: `max(0, -(available + held))`.
pub(super) fn open_short(holdings: &Holdings) -> Result<PositionSize, AdjustmentOverflowError> {
    Ok(
        net_position(holdings)?.map_or(PositionSize::ZERO, |position| {
            (-position).max(PositionSize::ZERO)
        }),
    )
}

/// The part of a slot's open short that no pending buy covers yet:
/// `max(0, open short - max(incoming, 0))`.
pub(super) fn uncovered_short(
    holdings: &Holdings,
) -> Result<PositionSize, AdjustmentOverflowError> {
    let claimed = holdings.incoming().max(PositionSize::ZERO);
    Ok(open_short(holdings)?
        .checked_sub(claimed)
        .map_err(|_| AdjustmentOverflowError::ArithmeticOverflow)?
        .max(PositionSize::ZERO))
}

/// The proceeds a sale of `quantity` at `price` adds: those of the part below
/// a flat position, given the slot before the sale.
///
/// Only positive proceeds are held: a sale at a negative price pays to dispose
/// of the asset and leaves nothing to hold.
fn sale_proceeds(
    before: &Holdings,
    quantity: Quantity,
    price: Price,
) -> Result<PositionSize, AdjustmentOverflowError> {
    let quantity = quantity.to_position_size();
    let long = net_position(before)?.map_or(quantity, |position| {
        position.max(PositionSize::ZERO).min(quantity)
    });
    let short_quantity = quantity
        .checked_sub(long)
        .map_err(|_| AdjustmentOverflowError::ArithmeticOverflow)?;
    Ok(price
        .to_decimal()
        .checked_mul(short_quantity.to_decimal())
        .map(PositionSize::new)
        .ok_or(AdjustmentOverflowError::ArithmeticOverflow)?
        .max(PositionSize::ZERO))
}

/// New proceeds amounts after `fill`, given the underlying slot before it.
///
/// Returns only the currencies the fill changes, each with its new amount.
fn plan_fill(
    proceeds: &ShortProceeds,
    before: &Holdings,
    fill: ShortProceedsFill<'_>,
) -> Result<Vec<(Asset, PositionSize)>, AdjustmentOverflowError> {
    let overflow = |_| AdjustmentOverflowError::ArithmeticOverflow;
    match fill {
        ShortProceedsFill::Sale {
            quantity,
            price,
            currency,
        } => {
            let added = sale_proceeds(before, quantity, price)?;
            if added.is_zero() {
                return Ok(Vec::new());
            }
            let amount = held_in(proceeds, currency)
                .checked_add(added)
                .map_err(overflow)?;
            Ok(vec![(currency.clone(), amount)])
        }
        ShortProceedsFill::Cover { quantity } => {
            if proceeds.is_empty() {
                return Ok(Vec::new());
            }
            let short = open_short(before)?;
            let cover = quantity.to_position_size().min(short);
            if cover.is_zero() {
                return Ok(Vec::new());
            }
            proceeds
                .iter()
                .map(|(currency, &amount)| {
                    // The cover of the whole short takes the remainder, so
                    // rounding never leaves proceeds behind a flat position.
                    let released = if cover == short {
                        amount
                    } else {
                        amount
                            .to_decimal()
                            .checked_mul(cover.to_decimal())
                            .and_then(|value| value.checked_div(short.to_decimal()))
                            .map(PositionSize::new)
                            .ok_or(AdjustmentOverflowError::ArithmeticOverflow)?
                            // A rounded share never exceeds what is held.
                            .min(amount)
                    };
                    let remaining = amount.checked_sub(released).map_err(overflow)?;
                    Ok((currency.clone(), remaining))
                })
                .collect()
        }
    }
}

/// Applies new amounts to `proceeds` and returns the changes they make.
///
/// Fails without touching `proceeds` when a delta is not representable.
fn apply_plan(
    proceeds: &mut ShortProceeds,
    plan: Vec<(Asset, PositionSize)>,
) -> Result<Vec<ShortProceedsChange>, AdjustmentOverflowError> {
    let mut next = proceeds.clone();
    let mut changes = Vec::with_capacity(plan.len());
    for (currency, absolute) in plan {
        let delta = absolute
            .checked_sub(held_in(&next, &currency))
            .map_err(|_| AdjustmentOverflowError::ArithmeticOverflow)?;
        if delta.is_zero() {
            continue;
        }
        if absolute.is_zero() {
            next.remove(&currency);
        } else {
            next.insert(currency.clone(), absolute);
        }
        changes.push(ShortProceedsChange {
            currency,
            delta,
            absolute,
        });
    }
    *proceeds = next;
    Ok(changes)
}

/// Adds `changes` to an accumulated change list, one entry per currency.
pub(super) fn merge_changes(
    accumulated: &mut Vec<ShortProceedsChange>,
    changes: Vec<ShortProceedsChange>,
) -> Result<(), AdjustmentOverflowError> {
    for change in changes {
        match accumulated
            .iter_mut()
            .find(|existing| existing.currency == change.currency)
        {
            Some(existing) => {
                existing.delta = existing
                    .delta
                    .checked_add(change.delta)
                    .map_err(|_| AdjustmentOverflowError::ArithmeticOverflow)?;
                existing.absolute = change.absolute;
            }
            None => accumulated.push(change),
        }
    }
    Ok(())
}

impl<Sync, MarketDataSyncMode> super::SpotFundsPolicy<Sync, MarketDataSyncMode>
where
    Sync: crate::core::sync_mode::SyncMode,
    Sync::StorageLockingPolicyFactory: LockingPolicyFactory,
    MarketDataSyncMode: crate::marketdata::MarketDataSync,
{
    /// Whether proceeds are held for `key`: the storage keeps no entry for an
    /// asset without them.
    fn holds_short_proceeds(&self, key: &super::HoldingsKey) -> bool {
        self.short_proceeds
            .with(key, |proceeds| !proceeds.is_empty())
            .is_some_and(|held| held)
    }

    /// Changes the proceeds held for `key` by a fill of its underlying leg and
    /// returns the changes.
    ///
    /// `before` is the slot of `key` before the fill. The caller runs this
    /// from inside that slot's mutation, so the proceeds and the position
    /// change together; the lock order is always holdings first, then
    /// proceeds. An error leaves the proceeds untouched. A fill that cannot
    /// change them takes no write lock.
    pub(super) fn fill_short_proceeds(
        &self,
        key: super::HoldingsKey,
        before: &Holdings,
        fill: ShortProceedsFill<'_>,
    ) -> Result<Vec<ShortProceedsChange>, AdjustmentOverflowError> {
        let touches = match fill {
            ShortProceedsFill::Sale {
                quantity, price, ..
            } => !sale_proceeds(before, quantity, price)?.is_zero(),
            ShortProceedsFill::Cover { .. } => self.holds_short_proceeds(&key),
        };
        if !touches {
            return Ok(Vec::new());
        }
        let key_for_remove = key.clone();
        let (changes, emptied) = self.short_proceeds.with_mut_or_insert_prune_new_if(
            key,
            ShortProceeds::new,
            ShortProceeds::is_empty,
            |proceeds, is_new| {
                // Planned under the write lock, so a concurrent rollback of an
                // adjustment is never overwritten by a stale plan.
                let plan = plan_fill(proceeds, before, fill)?;
                let changes = apply_plan(proceeds, plan)?;
                Ok((changes, !is_new && proceeds.is_empty()))
            },
        )?;
        if emptied {
            self.short_proceeds
                .remove_if(&key_for_remove, ShortProceeds::is_empty);
        }
        Ok(changes)
    }

    /// Applies an account adjustment to the proceeds held for `key`.
    ///
    /// `after` is the slot of `key` the adjustment leaves; the caller runs
    /// this from inside that slot's mutation, before writing it, so a reject
    /// leaves both unchanged. `request` is the adjustment's proceeds field,
    /// when it has one. Rejects a negative result, and proceeds left held for
    /// a position that is not short. Returns the requested currency's change,
    /// zero when the amount stays.
    pub(super) fn adjust_short_proceeds(
        &self,
        key: super::HoldingsKey,
        request: Option<&AccountAdjustmentShortProceeds>,
        after: &Holdings,
    ) -> Result<Option<ShortProceedsChange>, Rejects> {
        let asset = key.1.clone();
        let overflow = |field: &str| {
            Rejects::from(arithmetic_overflow_reject(
                Self::NAME,
                RejectScope::Account,
                format!("account adjustment overflow: asset {asset}, field {field}"),
            ))
        };
        let not_short = || is_not_short(after).map_err(|_| overflow("net position"));
        let without_short = || {
            Rejects::from(short_proceeds_without_short_reject(
                Self::NAME,
                &asset,
                after.available(),
                after.held(),
            ))
        };
        let Some(request) = request else {
            if self.holds_short_proceeds(&key) && not_short()? {
                return Err(without_short());
            }
            return Ok(None);
        };
        let key_for_remove = key.clone();
        let (change, emptied) = self.short_proceeds.with_mut_or_insert_prune_new_if(
            key,
            ShortProceeds::new,
            ShortProceeds::is_empty,
            |proceeds, is_new| {
                let current = held_in(proceeds, &request.currency);
                let absolute = match request.amount {
                    AdjustmentAmount::Absolute(value) => value,
                    AdjustmentAmount::Delta(delta) => current
                        .checked_add(delta)
                        .map_err(|_| overflow("short-sale proceeds"))?,
                };
                if absolute < PositionSize::ZERO {
                    return Err(Rejects::from(short_proceeds_negative_reject(
                        Self::NAME,
                        &asset,
                        &request.currency,
                        absolute,
                    )));
                }
                let delta = absolute
                    .checked_sub(current)
                    .map_err(|_| overflow("short-sale proceeds"))?;
                let others_held = proceeds
                    .keys()
                    .any(|currency| currency != &request.currency);
                if (others_held || !absolute.is_zero()) && not_short()? {
                    return Err(without_short());
                }
                if absolute.is_zero() {
                    proceeds.remove(&request.currency);
                } else {
                    proceeds.insert(request.currency.clone(), absolute);
                }
                let change = ShortProceedsChange {
                    currency: request.currency.clone(),
                    delta,
                    absolute,
                };
                Ok((change, !is_new && proceeds.is_empty()))
            },
        )?;
        if emptied {
            self.short_proceeds
                .remove_if(&key_for_remove, ShortProceeds::is_empty);
        }
        Ok(Some(change))
    }
}
