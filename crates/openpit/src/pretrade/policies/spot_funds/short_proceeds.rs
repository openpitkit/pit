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
//! proceeds currency. A buy or settlement inflow releases a proportional
//! share; other inflows empty the bucket when they close the short. The
//! difference between the released share and the cover cost is the cover's gain
//! or loss. An instrument whose underlying is its settlement asset pays in the
//! asset it trades: its sale holds no proceeds apart, and its trades release a
//! bucket only by closing the short.

use std::collections::BTreeMap;

use crate::core::AccountAdjustmentShortProceeds;
use crate::param::{AccountId, AdjustmentAmount, Asset, CashFlow, PositionSize, Price, Quantity};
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
pub(super) type ShortProceeds = BTreeMap<Asset, HeldProceeds>;

/// Amount and its total acquisition cost, rounded only when a share changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct HeldProceeds {
    pub(super) amount: PositionSize,
    pub(super) cost: Option<CashFlow>,
}

impl HeldProceeds {
    pub(super) const EMPTY: Self = Self {
        amount: PositionSize::ZERO,
        cost: Some(CashFlow::ZERO),
    };

    fn resized(self, amount: PositionSize) -> Result<Self, AdjustmentOverflowError> {
        let cost = if amount.is_zero() {
            Some(CashFlow::ZERO)
        } else if amount == self.amount {
            self.cost
        } else if self.amount.is_zero() {
            None
        } else {
            self.cost
                .map(|cost| proportional_share(cost, amount, self.amount))
                .transpose()?
        };
        Ok(Self { amount, cost })
    }
}

pub(super) fn held_value(proceeds: &ShortProceeds, currency: &Asset) -> HeldProceeds {
    match proceeds.get(currency) {
        Some(value) => *value,
        None => HeldProceeds::EMPTY,
    }
}

/// Keep the usual rounding of a cost share unless the intermediate product
/// overflows.
fn proportional_share(
    whole: CashFlow,
    part: PositionSize,
    total: PositionSize,
) -> Result<CashFlow, AdjustmentOverflowError> {
    let whole = whole.to_decimal();
    let part = part.to_decimal();
    let total = total.to_decimal();
    match whole.checked_mul(part) {
        Some(product) => product.checked_div(total),
        None => part
            .checked_div(total)
            .and_then(|share| whole.checked_mul(share)),
    }
    .map(CashFlow::new)
    .ok_or(AdjustmentOverflowError::ArithmeticOverflow)
}

/// One applied release, valued by the change of the bucket at one rate.
pub(super) struct ReleasedProceeds {
    pub(super) asset: Asset,
    pub(super) currency: Asset,
    pub(super) before: PositionSize,
    pub(super) after: PositionSize,
    pub(super) cost: Option<CashFlow>,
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
    pub(super) cost: Option<CashFlow>,
}

/// How a movement of the shorted asset's slot touches its held proceeds.
#[derive(Clone, Copy)]
pub(super) enum ShortProceedsFill<'a> {
    /// A sale: the part below a flat position adds its proceeds in `currency`.
    Sale {
        quantity: Quantity,
        price: Price,
        currency: &'a Asset,
    },
    /// An inflow: the part within the open short releases a proportional share.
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
pub(super) fn is_not_short(holdings: &Holdings) -> bool {
    holdings.available() >= -holdings.held()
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

/// New proceeds amounts after `fill`, given the shorted asset's slot before it.
///
/// Returns only the currencies the fill changes, each with its new amount.
fn plan_fill(
    proceeds: &ShortProceeds,
    before: &Holdings,
    fill: ShortProceedsFill<'_>,
    rate: Option<rust_decimal::Decimal>,
    account_currency: Option<&Asset>,
) -> Result<Vec<(Asset, HeldProceeds)>, AdjustmentOverflowError> {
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
            let current = held_value(proceeds, currency);
            let amount = current.amount.checked_add(added).map_err(overflow)?;
            let added_cost = rate
                .and_then(|rate| added.to_decimal().checked_mul(rate))
                .map(CashFlow::new);
            // An unrepresentable acquisition cost is unknown, not zero.
            let cost = if account_currency == Some(currency) {
                Some(CashFlow::new(amount.to_decimal()))
            } else {
                current
                    .cost
                    .zip(added_cost)
                    .and_then(|(old, added)| old.checked_add(added).ok())
            };
            Ok(vec![(currency.clone(), HeldProceeds { amount, cost })])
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
                .map(|(currency, &value)| {
                    let amount = value.amount;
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
                    let remaining = if remaining.is_zero() {
                        HeldProceeds::EMPTY
                    } else if account_currency == Some(currency) {
                        HeldProceeds {
                            amount: remaining,
                            cost: Some(CashFlow::new(remaining.to_decimal())),
                        }
                    } else {
                        let cost = value
                            .cost
                            .map(|cost| {
                                let released = proportional_share(cost, cover, short)?;
                                cost.checked_sub(released).map_err(overflow)
                            })
                            .transpose()?;
                        HeldProceeds {
                            amount: remaining,
                            cost,
                        }
                    };
                    Ok((currency.clone(), remaining))
                })
                .collect()
        }
    }
}

/// Applies new amounts to `proceeds` and returns the changes they make.
///
/// The caller supplies a scratch copy, discarded if a delta is not
/// representable.
fn apply_plan(
    proceeds: &mut ShortProceeds,
    plan: Vec<(Asset, HeldProceeds)>,
) -> Result<Vec<ShortProceedsChange>, AdjustmentOverflowError> {
    let mut changes = Vec::with_capacity(plan.len());
    for (currency, value) in plan {
        let absolute = value.amount;
        let old = held_value(proceeds, &currency);
        let delta = absolute
            .checked_sub(old.amount)
            .map_err(|_| AdjustmentOverflowError::ArithmeticOverflow)?;
        if delta.is_zero() && value.cost == old.cost {
            continue;
        }
        if absolute.is_zero() {
            proceeds.remove(&currency);
        } else {
            proceeds.insert(currency.clone(), value);
        }
        changes.push(ShortProceedsChange {
            currency,
            delta,
            absolute,
            cost: value.cost,
        });
    }
    Ok(changes)
}

/// Adds `changes` to an accumulated change list, one entry per currency.
fn merge_changes(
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
                existing.cost = change.cost;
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

    /// Updates a slot's bucket and queues its actual reductions as credits.
    ///
    /// `before` is the slot of `key` before the fill. The caller runs this
    /// from inside that slot's mutation, so the proceeds and the position
    /// change together; the lock order is always holdings first, then
    /// proceeds. The merged publication and pending credits are checked
    /// before writing the bucket. An error leaves all three untouched.
    pub(super) fn fill_short_proceeds(
        &self,
        key: super::HoldingsKey,
        before: &Holdings,
        after: &Holdings,
        fill: Option<ShortProceedsFill<'_>>,
        deltas: &mut super::views::FillCancelDeltas,
    ) -> Result<(), AdjustmentOverflowError> {
        if is_not_short(before) && is_not_short(after) {
            return Ok(());
        }
        if fill.is_none() && !is_not_short(after) {
            return Ok(());
        }
        let touches = match fill {
            Some(ShortProceedsFill::Sale {
                quantity, price, ..
            }) => !sale_proceeds(before, quantity, price)?.is_zero(),
            Some(ShortProceedsFill::Cover { .. }) | None => self.holds_short_proceeds(&key),
        };
        if !touches {
            return Ok(());
        }
        let rate = match fill {
            Some(ShortProceedsFill::Sale { currency, .. }) => deltas
                .account_currency
                .as_ref()
                .and_then(|account_currency| {
                    self.account_currency_factor(
                        key.0,
                        deltas.account_group,
                        currency,
                        account_currency,
                    )
                }),
            Some(ShortProceedsFill::Cover { .. }) | None => None,
        };
        let key_for_remove = key.clone();
        let emptied = self.short_proceeds.with_mut_or_insert_prune_new_if(
            key,
            ShortProceeds::new,
            ShortProceeds::is_empty,
            |proceeds, is_new| {
                let mut next = proceeds.clone();
                // Planned under the write lock, so a concurrent rollback of an
                // adjustment is never overwritten by a stale plan.
                let plan = if is_not_short(after) {
                    next.keys()
                        .map(|currency| (currency.clone(), HeldProceeds::EMPTY))
                        .collect()
                } else if let Some(fill) = fill {
                    plan_fill(&next, before, fill, rate, deltas.account_currency.as_ref())?
                } else {
                    Vec::new()
                };
                let mut released = Vec::new();
                let counts = before.avg_entry_price().is_some()
                    || before.lost_cost_basis()
                    || deltas.account_currency.as_ref() == Some(&key_for_remove.1);
                for (currency, value) in &plan {
                    let old = held_value(&next, currency);
                    if counts
                        && value.amount < old.amount
                        && deltas.account_currency.as_ref() != Some(currency)
                    {
                        let cost = old
                            .cost
                            .zip(value.cost)
                            .map(|(before, after)| {
                                before
                                    .checked_sub(after)
                                    .map_err(|_| AdjustmentOverflowError::ArithmeticOverflow)
                            })
                            .transpose()?;
                        released.push(ReleasedProceeds {
                            asset: key_for_remove.1.clone(),
                            currency: currency.clone(),
                            before: old.amount,
                            after: value.amount,
                            cost,
                        });
                    }
                }
                let changes = apply_plan(&mut next, plan)?;
                let mut credits = deltas.pending.clone();
                for change in &changes {
                    if change.delta < PositionSize::ZERO {
                        let credit = credits
                            .entry(change.currency.clone())
                            .or_insert(PositionSize::ZERO);
                        *credit = credit
                            .checked_sub(change.delta)
                            .map_err(|_| AdjustmentOverflowError::ArithmeticOverflow)?;
                    }
                }
                if !changes.is_empty() {
                    let mut merged = match deltas.short_proceeds.get(&key_for_remove.1) {
                        Some(accumulated) => accumulated.clone(),
                        None => Vec::new(),
                    };
                    merge_changes(&mut merged, changes)?;
                    merged.sort_by(|left, right| left.currency.cmp(&right.currency));
                    deltas
                        .short_proceeds
                        .insert(key_for_remove.1.clone(), merged);
                }
                *proceeds = next;
                deltas.pending = credits;
                deltas.released.extend(released);
                Ok(!is_new && proceeds.is_empty())
            },
        )?;
        if emptied {
            self.short_proceeds
                .remove_if(&key_for_remove, ShortProceeds::is_empty);
        }
        Ok(())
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
        account_currency: Option<&Asset>,
    ) -> Result<Option<(ShortProceedsChange, HeldProceeds)>, Rejects> {
        let asset = key.1.clone();
        let overflow = |field: &str| {
            Rejects::from(arithmetic_overflow_reject(
                Self::NAME,
                RejectScope::Account,
                format!("account adjustment overflow: asset {asset}, field {field}"),
            ))
        };
        let not_short = || {
            net_position(after)
                .map(|position| position.is_none_or(|position| position >= PositionSize::ZERO))
                .map_err(|_| overflow("net position"))
        };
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
                let old = held_value(proceeds, &request.currency);
                let current = old.amount;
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
                let value = if account_currency == Some(&request.currency) {
                    HeldProceeds {
                        amount: absolute,
                        cost: Some(CashFlow::new(absolute.to_decimal())),
                    }
                } else {
                    match request.cost_basis {
                        Some(cost) if !absolute.is_zero() => HeldProceeds {
                            amount: absolute,
                            cost: Some(cost),
                        },
                        Some(_) | None => old
                            .resized(absolute)
                            .map_err(|_| overflow("short-sale proceeds cost"))?,
                    }
                };
                if absolute.is_zero() {
                    proceeds.remove(&request.currency);
                } else {
                    proceeds.insert(request.currency.clone(), value);
                }
                let change = ShortProceedsChange {
                    currency: request.currency.clone(),
                    delta,
                    absolute,
                    cost: value.cost,
                };
                Ok(((change, old), !is_new && proceeds.is_empty()))
            },
        )?;
        if emptied {
            self.short_proceeds
                .remove_if(&key_for_remove, ShortProceeds::is_empty);
        }
        Ok(Some(change))
    }
}
