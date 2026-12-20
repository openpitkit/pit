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

//! Execution-report fixation path for [`SpotFundsPolicy`].

use crate::core::account_outcome::{
    AccountAdjustmentOutcome, AccountPnlOutcome, OutcomeAmount, PnlHaltReason, PnlOutcomeAmount,
    ShortProceedsOutcome,
};
use crate::pretrade::RuleMode;
use rust_decimal::Decimal;

use crate::core::sync_mode::SyncMode;
use crate::core::{
    AccountOutcomeEntry, HasExecutionReportFillFee, HasExecutionReportIsFinal,
    HasExecutionReportLastTrade, HasInstrument, HasPreTradeLock, HasReservedAmountBefore, HasSide,
    Instrument,
};
use crate::marketdata::{MarketDataError, MarketDataSync, Quote, QuoteResolution};
use crate::param::{
    AccountGroupId, AccountId, Asset, MonetaryAmount, Pnl, PositionSize, Price, Side, Trade,
    TradeAmount, Volume,
};
use crate::pretrade::holdings::{AdjustmentOverflowError, Holdings, PositionPnlOperation};
use crate::pretrade::policy::{missing_required_field_account_block, PolicyGroupId};
use crate::pretrade::{AccountBlock, PostTradeContext, PostTradeResult, PreTradeLock, RejectCode};
use crate::storage::ConfigCell;

struct AccountPnlApplication {
    account_pnl: Option<AccountPnlOutcome>,
    account_block: Option<AccountBlock>,
}

use super::pre_trade::ReservationLegs;
use super::rejects::arithmetic_overflow_account_block;
use super::short_proceeds::{ShortProceedsChange, ShortProceedsFill};
use super::views::{
    ExecutionRequestView, FillCancelDeltas, LegDelta, LegKind, MovementAccumulation,
};
use super::{HoldingsKey, SpotFundsPolicy};

impl<Sync, MarketDataSyncMode> SpotFundsPolicy<Sync, MarketDataSyncMode>
where
    Sync: SyncMode,
    Sync::StorageLockingPolicyFactory: crate::storage::LockingPolicyFactory,
    MarketDataSyncMode: MarketDataSync,
{
    /// Creates or modifies the slot at `key` via `mutation`, then prunes
    /// the entry if the resulting `Holdings` is all-zero.
    ///
    /// When the slot was absent, the pruning happens atomically inside the
    /// same exclusive-index lock that would have inserted it, so a zero-valued
    /// entry is never transiently visible to other threads. When the slot
    /// already existed and becomes zero, `remove_if_zero` is used for the
    /// follow-up removal.
    pub(super) fn mutate_slot<Mutation>(
        &self,
        key: HoldingsKey,
        mutation: Mutation,
    ) -> Result<Holdings, AdjustmentOverflowError>
    where
        Mutation: FnOnce(Holdings) -> Result<Holdings, AdjustmentOverflowError>,
        <<Sync as SyncMode>::StorageLockingPolicyFactory as crate::storage::LockingPolicyFactory>::Policy: 'static,
    {
        let key_for_remove = key.clone();
        let (result, was_new) = self.holdings.with_mut_or_insert_prune_new_if_zero(
            key,
            Holdings::zero,
            |slot, is_new| {
                let new = mutation(*slot)?;
                *slot = new;
                Ok((new, is_new))
            },
        )?;
        // New slots that became zero were already removed atomically above.
        // Existing slots that became zero need a separate remove_if_zero.
        if result.is_zero() && !was_new {
            self.holdings.remove_if_zero(&key_for_remove);
        }
        Ok(result)
    }

    fn accounting_quote(
        &self,
        account_id: AccountId,
        account_group: Option<AccountGroupId>,
        instrument: &Instrument,
    ) -> Option<Quote> {
        let market_orders = self.market_orders.as_ref()?;
        let instrument_id = market_orders.resolve(instrument)?;
        match market_orders.market_data.get(
            instrument_id,
            account_id,
            &account_group,
            QuoteResolution::AccountThenGroupThenDefault,
        ) {
            Ok(quote) | Err(MarketDataError::QuoteExpired(quote)) => Some(quote),
            Err(MarketDataError::QuoteUnavailable | MarketDataError::UnknownInstrument) => None,
        }
    }

    pub(super) fn account_currency_factor(
        &self,
        account_id: AccountId,
        account_group: Option<AccountGroupId>,
        source_asset: &Asset,
        account_currency: &Asset,
    ) -> Option<Decimal> {
        if source_asset == account_currency {
            return Some(Decimal::ONE);
        }

        let direct = Instrument::new(source_asset.clone(), account_currency.clone());
        if let Some(mark) = self
            .accounting_quote(account_id, account_group, &direct)
            .and_then(|quote| quote.mark)
        {
            return Some(mark.to_decimal());
        }

        let inverse = Instrument::new(account_currency.clone(), source_asset.clone());
        if let Some(mark) = self
            .accounting_quote(account_id, account_group, &inverse)
            .and_then(|quote| quote.mark)
        {
            // A zero reverse quote denotes a zero converted value, not missing
            // FX.
            if mark.to_decimal().is_zero() {
                return Some(Decimal::ZERO);
            }
            let factor = Decimal::ONE.checked_div(mark.to_decimal())?;
            return Some(factor);
        }

        None
    }

    fn account_currency_price(
        &self,
        account_id: AccountId,
        account_group: Option<AccountGroupId>,
        quote_asset: &Asset,
        account_currency: &Asset,
        trade_price: Price,
    ) -> Result<Option<Price>, PnlHaltReason> {
        let Some(factor) =
            self.account_currency_factor(account_id, account_group, quote_asset, account_currency)
        else {
            return Ok(None);
        };
        trade_price_with_factor(trade_price, factor).map(Some)
    }

    fn fee_pnl_delta(
        &self,
        account_id: AccountId,
        account_group: Option<AccountGroupId>,
        fee: &MonetaryAmount,
        account_currency: &Asset,
    ) -> Result<Option<Pnl>, PnlHaltReason> {
        let Some(factor) = self.account_currency_factor(
            account_id,
            account_group,
            &fee.currency,
            account_currency,
        ) else {
            return Ok(None);
        };
        let Some(value) = fee.amount.to_pnl().to_decimal().checked_mul(factor) else {
            return Err(PnlHaltReason::ArithmeticOverflow);
        };
        Ok(Some(Pnl::new(value)))
    }

    fn fee_account_pnl_delta(
        &self,
        account_id: AccountId,
        account_group: Option<AccountGroupId>,
        fee: &MonetaryAmount,
        account_currency: &Asset,
    ) -> Result<Pnl, PnlHaltReason> {
        if fee.amount.is_zero() {
            return Ok(Pnl::ZERO);
        }
        match self.fee_pnl_delta(account_id, account_group, fee, account_currency)? {
            Some(delta) => Ok(delta),
            None => Err(PnlHaltReason::MissingFx),
        }
    }

    // Available and held quantities both belong to the position.
    pub(super) fn owned_quantity(holdings: Holdings) -> Result<PositionSize, PnlHaltReason> {
        holdings
            .available()
            .checked_add(holdings.held())
            .map_err(|_| PnlHaltReason::ArithmeticOverflow)
    }

    // A fill realizes P&L only when it reduces, closes or reverses what is
    // owned. Yields the signed owned size for such a fill, and `None` when the
    // fill realizes nothing, which leaves the account line unengaged.
    fn position_pnl_realizing_owned(
        holdings: Holdings,
        signed_quantity: PositionSize,
    ) -> Result<Option<PositionSize>, PnlHaltReason> {
        let owned = Self::owned_quantity(holdings)?;
        let owned_decimal = owned.to_decimal();
        let signed_quantity = signed_quantity.to_decimal();
        let realizes = owned_decimal != Decimal::ZERO
            && signed_quantity != Decimal::ZERO
            && (owned_decimal > Decimal::ZERO) != (signed_quantity > Decimal::ZERO);
        Ok(realizes.then_some(owned))
    }

    // Halt reasons name the operator action to take, so their choice follows
    // the contract priority rather than the order of cascade evaluation.
    fn pnl_halt_reason_priority(reason: PnlHaltReason) -> u8 {
        match reason {
            PnlHaltReason::ArithmeticOverflow => 0,
            PnlHaltReason::MissingAccountCurrency => 1,
            PnlHaltReason::MissingFx => 2,
            PnlHaltReason::MissingCostBasis => 3,
            PnlHaltReason::MissingInitialPnl => 4,
        }
    }

    pub(super) fn select_pnl_halt_reason(
        halt_reason: &mut Option<PnlHaltReason>,
        candidate: PnlHaltReason,
    ) {
        let replace = match *halt_reason {
            Some(current) => {
                Self::pnl_halt_reason_priority(candidate) < Self::pnl_halt_reason_priority(current)
            }
            None => true,
        };
        if replace {
            *halt_reason = Some(candidate);
        }
    }

    fn preferred_pnl_halt_reason(left: PnlHaltReason, right: PnlHaltReason) -> PnlHaltReason {
        if Self::pnl_halt_reason_priority(left) <= Self::pnl_halt_reason_priority(right) {
            left
        } else {
            right
        }
    }

    fn sum_contributions(
        left: Result<Option<Pnl>, PnlHaltReason>,
        right: Result<Option<Pnl>, PnlHaltReason>,
    ) -> Result<Option<Pnl>, PnlHaltReason> {
        match (left, right) {
            (Err(left), Err(right)) => Err(Self::preferred_pnl_halt_reason(left, right)),
            (Err(reason), Ok(_)) | (Ok(_), Err(reason)) => Err(reason),
            (Ok(None), value) | (value, Ok(None)) => value,
            (Ok(Some(left)), Ok(Some(right))) => left
                .checked_add(right)
                .map(Some)
                .map_err(|_| PnlHaltReason::ArithmeticOverflow),
        }
    }

    fn finalize_report_pnl(
        &self,
        account_id: AccountId,
        settings: &super::SpotFundsSettings,
        deltas: &FillCancelDeltas,
        recheck_stored_halt: bool,
    ) -> AccountPnlApplication
    where
        <<Sync as SyncMode>::StorageLockingPolicyFactory as crate::storage::LockingPolicyFactory>::Policy: 'static,
    {
        let barriers = settings
            .pnl_barriers()
            .barriers_for(
                account_id,
                deltas.account_group,
                deltas.account_currency.as_ref(),
            )
            .map(|(mode, barrier)| (mode, barrier.clone()))
            .collect::<Vec<_>>();
        let mismatch = barriers.iter().find_map(|(_, barrier)| {
            super::rejects::account_pnl_barrier_currency_mismatch_block(
                deltas.account_currency.as_ref(),
                barrier,
            )
        });
        let mut contribution = Ok(None);
        for leg in [&deltas.underlying, &deltas.settlement]
            .into_iter()
            .chain(deltas.other.values())
        {
            contribution = Self::sum_contributions(contribution, leg.account_pnl);
            if let Some(accumulation) = leg.movement {
                contribution = Self::sum_contributions(contribution, accumulation.contribution);
            }
        }
        let (result, block) = match contribution {
            Ok(Some(delta)) => self.apply_account_pnl_delta(
                account_id,
                deltas.account_currency.as_ref(),
                &barriers,
                delta,
            ),
            Err(reason) => {
                let (reason, changed, provenance) = self.halt_account_pnl(account_id, reason);
                let block = super::rejects::account_pnl_block_for_barriers(
                    barriers.iter().map(|(mode, barrier)| (*mode, barrier)),
                    deltas.account_currency.as_ref(),
                    crate::PnlState::Halted(reason),
                    provenance,
                );
                (changed.then_some(Err(reason)), block)
            }
            Ok(None) => {
                let block = self
                    .pnl
                    .with(&account_id, |entry| match entry.state {
                        crate::PnlState::Halted(_) if recheck_stored_halt => {
                            super::rejects::account_pnl_block_for_barriers(
                                barriers.iter().map(|(mode, barrier)| (*mode, barrier)),
                                deltas.account_currency.as_ref(),
                                entry.state,
                                entry.assertion_token,
                            )
                        }
                        crate::PnlState::Value(_) | crate::PnlState::Halted(_) => None,
                    })
                    .flatten();
                (None, block)
            }
        };
        AccountPnlApplication {
            account_pnl: result.map(|result| AccountPnlOutcome {
                account_id,
                policy_group_id: self.group_id(),
                result,
            }),
            account_block: mismatch.or(block),
        }
    }

    pub(super) fn same_position(left: Holdings, right: Holdings) -> bool {
        (match (Self::owned_quantity(left), Self::owned_quantity(right)) {
            (Ok(left), Ok(right)) => left == right,
            (Err(_), Err(_)) => match (
                left.available().checked_sub(right.available()),
                right.held().checked_sub(left.held()),
            ) {
                (Ok(available), Ok(held)) => available == held,
                (Err(_), _) | (_, Err(_)) => false,
            },
            (Ok(_), Err(_)) | (Err(_), Ok(_)) => false,
        }) && left.avg_entry_price() == right.avg_entry_price()
            && left.realized_pnl_outcome() == right.realized_pnl_outcome()
            && left.lost_cost_basis() == right.lost_cost_basis()
    }

    fn report_owns_position_halt(leg: &LegDelta, current: Holdings) -> bool {
        matches!(leg.pnl_outcome, Some(Err(_)))
            && leg
                .position_left
                .is_some_and(|left| Self::same_position(left, current))
    }

    /// Re-evaluates the report's net movement while preserving bucket writes.
    #[allow(clippy::too_many_arguments)]
    fn movement_accounting(
        &self,
        account_id: AccountId,
        asset: &Asset,
        before: Holdings,
        after: Holdings,
        leg: LegDelta,
        deltas: &FillCancelDeltas,
        open_account_currency: bool,
    ) -> (Holdings, LegDelta) {
        if before.available() == after.available() && before.held() == after.held() {
            return (after.with_position_accounting(before), leg);
        }
        if matches!((Self::owned_quantity(before), Self::owned_quantity(after)),
            (Ok(left), Ok(right)) if left == right)
        {
            return (after.with_position_accounting(before), leg);
        }
        let mut updated = leg;
        let mut accumulation = if let Some(accumulation) = leg
            .movement
            .filter(|entry| Self::same_position(before, entry.left))
        {
            accumulation
        } else {
            if let Some(accumulation) = leg.movement {
                updated.account_pnl =
                    Self::sum_contributions(updated.account_pnl, accumulation.contribution);
            }
            MovementAccumulation {
                before,
                left: before,
                open_account_currency,
                prior_outcome: leg.pnl_outcome,
                contribution: Ok(None),
            }
        };
        accumulation.open_account_currency |= open_account_currency;
        let base = accumulation.before;
        let evaluation = (|| -> Result<_, AdjustmentOverflowError> {
            let owned = Self::owned_quantity(base)
                .map_err(|_| AdjustmentOverflowError::ArithmeticOverflow)?;
            let end = Self::owned_quantity(after)
                .map_err(|_| AdjustmentOverflowError::ArithmeticOverflow)?;
            let quantity = end
                .checked_sub(owned)
                .map_err(|_| AdjustmentOverflowError::ArithmeticOverflow)?;
            if end == owned {
                return Ok((base, Ok(None), None));
            }
            let account_asset = deltas.account_currency.as_ref() == Some(asset);
            let tracked = base.avg_entry_price().is_some() || base.lost_cost_basis();
            let crosses = !owned.is_zero()
                && !end.is_zero()
                && (owned > PositionSize::ZERO) != (end > PositionSize::ZERO);
            let quantity_only = (account_asset
                && base.avg_entry_price().is_none()
                && !(accumulation.open_account_currency && owned.is_zero()))
                || (!tracked && !owned.is_zero() && !crosses)
                || (deltas.account_currency.is_none() && !tracked);
            if quantity_only {
                Ok((base, Ok(None), None))
            } else {
                let rate = match deltas.account_currency.as_ref() {
                    Some(currency) => self
                        .account_currency_factor(account_id, deltas.account_group, asset, currency)
                        .map(Price::new)
                        .ok_or(PnlHaltReason::MissingFx),
                    None => Err(PnlHaltReason::MissingAccountCurrency),
                };
                let realizes = tracked
                    && !owned.is_zero()
                    && (owned > PositionSize::ZERO) != (quantity > PositionSize::ZERO);
                let contribution = if realizes {
                    match rate {
                        Ok(price) => {
                            Self::account_position_pnl_contribution(base, quantity, Some(price))
                        }
                        Err(reason) => Err(reason),
                    }
                } else {
                    Ok(None)
                };
                // Only the part beyond an untracked or lost basis opens.
                let opening_without_basis =
                    base.avg_entry_price().is_none() && (owned.is_zero() || crosses);
                let formula_base = if opening_without_basis {
                    Holdings::zero().with_position_accounting(base)
                } else {
                    base
                };
                let formula_quantity = if opening_without_basis { end } else { quantity };
                let mut failure = rate.err();
                let operation = match rate {
                    Ok(price) => {
                        match formula_base.realize_position_fill(formula_quantity, price) {
                            Ok(operation) => operation,
                            Err(_) => {
                                failure = Some(PnlHaltReason::ArithmeticOverflow);
                                formula_base.halt_realized_pnl_for_unpriced_fill(
                                    formula_quantity,
                                    PnlHaltReason::ArithmeticOverflow,
                                )?
                            }
                        }
                    }
                    Err(reason) => formula_base
                        .halt_realized_pnl_for_unpriced_fill(formula_quantity, reason)?,
                };
                let mut accounted = operation.holdings();
                // The written remainder can survive a rounded formula close.
                if crosses || (realizes && !end.is_zero()) {
                    accounted = accounted.with_avg_entry_price(if crosses {
                        match rate {
                            Ok(price) if failure != Some(PnlHaltReason::ArithmeticOverflow) => {
                                Some(price)
                            }
                            Ok(_) | Err(_) => None,
                        }
                    } else {
                        base.avg_entry_price()
                    });
                }
                if realizes && base.avg_entry_price().is_none() {
                    let reason = match rate {
                        Ok(_) => PnlHaltReason::MissingCostBasis,
                        Err(reason) => reason,
                    };
                    Self::select_pnl_halt_reason(&mut failure, reason);
                    accounted = accounted
                        .halt_realized_pnl_preserving_average(reason)
                        .holdings();
                }
                if Self::report_owns_position_halt(&leg, before) {
                    if let (Some(Err(previous)), Some(candidate)) = (leg.pnl_outcome, failure) {
                        let reason = Self::preferred_pnl_halt_reason(previous, candidate);
                        accounted = accounted
                            .with_realized_pnl_state(None)
                            .halt_realized_pnl_preserving_average(reason)
                            .holdings();
                    }
                }
                let outcome = match (
                    base.realized_pnl_halt_reason(),
                    accounted.realized_pnl_halt_reason(),
                ) {
                    (None, Some(reason)) => Some(Err(reason)),
                    (Some(_), Some(reason)) => {
                        Self::report_owns_position_halt(&leg, before).then_some(Err(reason))
                    }
                    (None, None) | (Some(_), None) => operation.outcome(),
                };
                let accounted = after
                    .with_position_accounting(accounted)
                    .after_position_change(base);
                Ok((accounted, contribution, outcome))
            }
        })();
        let (accounted, contribution, outcome) = match evaluation {
            Ok(value) => value,
            Err(AdjustmentOverflowError::ArithmeticOverflow) => {
                let operation = Self::position_halt_for_report(
                    base,
                    accumulation.prior_outcome,
                    PnlHaltReason::ArithmeticOverflow,
                );
                (
                    after
                        .with_position_accounting(operation.holdings())
                        .with_avg_entry_price(None)
                        .after_position_change(base),
                    Err(PnlHaltReason::ArithmeticOverflow),
                    operation.outcome(),
                )
            }
        };
        let mut result = after.with_position_accounting(accounted);
        updated.pnl_outcome = accumulation.prior_outcome;
        let overflowed = Self::merge_position_outcome(&mut updated, outcome);
        if after.available() == -after.held() {
            result = result.with_avg_entry_price(None);
        }
        result = Self::finish_position_outcome(result, overflowed);
        updated.position_touched = true;
        updated.position_left =
            if before.realized_pnl_is_halted() && !Self::report_owns_position_halt(&leg, before) {
                None
            } else {
                Some(result)
            };
        accumulation.left = result;
        accumulation.contribution = contribution;
        updated.movement = Some(accumulation);
        (result, updated)
    }

    fn finish_position_outcome(holdings: Holdings, overflowed: bool) -> Holdings {
        if overflowed {
            return holdings
                .halt_realized_pnl_preserving_average(PnlHaltReason::ArithmeticOverflow)
                .holdings();
        }
        holdings
    }

    fn merge_position_outcome(leg: &mut LegDelta, outcome: Option<crate::PnlOutcome>) -> bool {
        let numeric_pair = matches!((leg.pnl_outcome, outcome), (Some(Ok(_)), Some(Ok(_))));
        leg.pnl_outcome = match (leg.pnl_outcome, outcome) {
            (current, None) => current,
            (Some(Err(left)), Some(Err(right))) => {
                let reason = Self::preferred_pnl_halt_reason(left, right);
                Some(Err(reason))
            }
            (Some(Err(reason)), Some(Ok(_))) | (_, Some(Err(reason))) => Some(Err(reason)),
            (None, Some(Ok(amount))) => Some(Ok(amount)),
            (Some(Ok(previous)), Some(Ok(amount))) => Some(
                previous
                    .delta
                    .checked_add(amount.delta)
                    .map(|delta| PnlOutcomeAmount {
                        delta,
                        absolute: amount.absolute,
                    })
                    .map_err(|_| PnlHaltReason::ArithmeticOverflow),
            ),
        };
        numeric_pair && leg.pnl_outcome == Some(Err(PnlHaltReason::ArithmeticOverflow))
    }

    // Account PnL derives the event contribution from quantity and cost basis,
    // never from the position ledger's sticky state or emitted delta.
    pub(super) fn account_position_pnl_contribution(
        holdings: Holdings,
        signed_quantity: PositionSize,
        price: Option<Price>,
    ) -> Result<Option<Pnl>, PnlHaltReason> {
        let Some(owned) = Self::position_pnl_realizing_owned(holdings, signed_quantity)? else {
            return Ok(None);
        };
        let price = price.ok_or(PnlHaltReason::MissingFx)?;
        let owned = owned.to_decimal();
        let signed_quantity = signed_quantity.to_decimal();
        let average_entry_price = holdings
            .avg_entry_price()
            .ok_or(PnlHaltReason::MissingCostBasis)?;
        let closing_quantity = if signed_quantity.abs() <= owned.abs() {
            -signed_quantity
        } else {
            owned
        };
        let price_difference = price
            .to_decimal()
            .checked_sub(average_entry_price.to_decimal())
            .ok_or(PnlHaltReason::ArithmeticOverflow)?;
        let realized = price_difference
            .checked_mul(closing_quantity)
            .ok_or(PnlHaltReason::ArithmeticOverflow)?;
        Ok(Some(Pnl::new(realized)))
    }

    fn record_position_pnl_operation(
        leg: &mut LegDelta,
        operation: PositionPnlOperation,
    ) -> Holdings {
        debug_assert!(
            operation.outcome().is_some()
                || operation.holdings().realized_pnl_is_halted()
                || operation
                    .realized_delta()
                    .is_none_or(|delta| delta.is_zero())
        );
        let overflowed = Self::merge_position_outcome(leg, operation.outcome());
        let holdings = Self::finish_position_outcome(operation.holdings(), overflowed);
        if operation.outcome().is_some() {
            leg.position_left = Some(holdings);
        }
        holdings
    }

    fn fold_fee_into_realized_pnl(
        &self,
        account_id: AccountId,
        underlying_asset: &Asset,
        fee_contribution: Option<Pnl>,
        deltas: &mut FillCancelDeltas,
    )
    where
        <<Sync as SyncMode>::StorageLockingPolicyFactory as crate::storage::LockingPolicyFactory>::Policy: 'static,
    {
        let Some(fee_delta) = fee_contribution else {
            return;
        };
        // Presence is the engagement signal. The converted contribution may
        // legitimately be zero because zero FX rates are valid domain inputs.
        let (holdings, operation) = self.holdings.with_mut(
            (account_id, underlying_asset.clone()),
            Holdings::zero,
            |slot, _is_new| {
                let operation = slot.add_realized_pnl_contribution(fee_delta);
                if let Some(mut accumulation) = deltas.underlying.movement {
                    if Self::same_position(*slot, accumulation.left) {
                        let base_operation =
                            accumulation.before.add_realized_pnl_contribution(fee_delta);
                        accumulation.before = base_operation.holdings();
                        accumulation.left = operation.holdings();
                        let mut prior = deltas.underlying;
                        prior.pnl_outcome = accumulation.prior_outcome;
                        accumulation.before =
                            Self::record_position_pnl_operation(&mut prior, base_operation);
                        accumulation.prior_outcome = prior.pnl_outcome;
                        deltas.underlying.movement = Some(accumulation);
                    } else {
                        deltas.underlying.account_pnl = Self::sum_contributions(
                            deltas.underlying.account_pnl,
                            accumulation.contribution,
                        );
                        deltas.underlying.movement = None;
                    }
                }
                *slot = Self::record_position_pnl_operation(&mut deltas.underlying, operation);
                if let Some(accumulation) = &mut deltas.underlying.movement {
                    if Self::same_position(operation.holdings(), accumulation.left) {
                        accumulation.left = *slot;
                    }
                }
                (*slot, operation)
            },
        );
        if operation.outcome().is_some() {
            deltas.underlying.final_holdings = Some(holdings);
        }
    }

    fn position_halt_for_report(
        holdings: Holdings,
        prior_outcome: Option<crate::PnlOutcome>,
        reason: PnlHaltReason,
    ) -> PositionPnlOperation {
        match (holdings.realized_pnl_halt_reason(), prior_outcome) {
            (Some(previous), Some(Err(_))) => {
                let selected = Self::preferred_pnl_halt_reason(previous, reason);
                holdings
                    .with_realized_pnl_state(None)
                    .halt_realized_pnl_preserving_average(selected)
            }
            (None, _) | (Some(_), None | Some(Ok(_))) => {
                holdings.halt_realized_pnl_preserving_average(reason)
            }
        }
    }

    fn halt_position_pnl(
        &self,
        account_id: AccountId,
        underlying_asset: &Asset,
        halt_reason: PnlHaltReason,
        deltas: &mut FillCancelDeltas,
    )
    where
        <<Sync as SyncMode>::StorageLockingPolicyFactory as crate::storage::LockingPolicyFactory>::Policy: 'static,
    {
        let (holdings, operation) = self.holdings.with_mut(
            (account_id, underlying_asset.clone()),
            Holdings::zero,
            |slot, _is_new| {
                let prior_outcome = if Self::report_owns_position_halt(&deltas.underlying, *slot) {
                    deltas.underlying.pnl_outcome
                } else {
                    None
                };
                let operation = Self::position_halt_for_report(*slot, prior_outcome, halt_reason);
                if let Some(mut accumulation) = deltas.underlying.movement {
                    if Self::same_position(*slot, accumulation.left) {
                        let base_operation = Self::position_halt_for_report(
                            accumulation.before,
                            accumulation.prior_outcome,
                            halt_reason,
                        );
                        accumulation.before = base_operation.holdings();
                        accumulation.left = operation.holdings();
                        let mut prior = deltas.underlying;
                        prior.pnl_outcome = accumulation.prior_outcome;
                        Self::merge_position_outcome(&mut prior, base_operation.outcome());
                        accumulation.prior_outcome = prior.pnl_outcome;
                        deltas.underlying.movement = Some(accumulation);
                    } else {
                        deltas.underlying.account_pnl = Self::sum_contributions(
                            deltas.underlying.account_pnl,
                            accumulation.contribution,
                        );
                        deltas.underlying.movement = None;
                    }
                }
                *slot = operation.holdings();
                (*slot, operation)
            },
        );
        let _ = Self::record_position_pnl_operation(&mut deltas.underlying, operation);
        if operation.outcome().is_some() {
            deltas.underlying.final_holdings = Some(holdings);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_fee_debit(
        &self,
        account_id: AccountId,
        underlying_asset: &Asset,
        settlement_asset: &Asset,
        fee: &MonetaryAmount,
        deltas: &mut FillCancelDeltas,
    ) -> Result<(), AccountBlock>
    where
        <<Sync as SyncMode>::StorageLockingPolicyFactory as crate::storage::LockingPolicyFactory>::Policy: 'static,
    {
        let amount = fee.amount.to_position_size();
        if amount.is_zero() {
            return Ok(());
        }
        // The leg's aggregate is checked before the slot moves, so an
        // unrepresentable outcome never leaves a fee applied that the outcome
        // does not report.
        let leg = deltas.asset_leg_mut(&fee.currency, underlying_asset, settlement_asset);
        let balance_delta = leg.balance_delta.checked_add(amount).map_err(|_| {
            arithmetic_overflow_account_block(
                Self::NAME,
                format!(
                    "fee balance delta overflow: \
                     currency {}, fee {}",
                    fee.currency, fee.amount
                ),
            )
        })?;
        let mut movement_update = None;
        let new_h = self
            .mutate_slot((account_id, fee.currency.clone()), |h| {
                let after = h.apply_fill_inflow(amount)?;
                let leg = *deltas.asset_leg_mut(&fee.currency, underlying_asset, settlement_asset);
                let (after, updated) = self.movement_accounting(
                    account_id,
                    &fee.currency,
                    h,
                    after,
                    leg,
                    deltas,
                    false,
                );
                movement_update = Some(updated);
                self.fill_short_proceeds(
                    (account_id, fee.currency.clone()),
                    &h,
                    &after,
                    None,
                    deltas,
                )?;
                Ok(after)
            })
            .map_err(|_| {
                arithmetic_overflow_account_block(
                    Self::NAME,
                    format!(
                        "fee debit overflow: currency {}, \
                         fee {}",
                        fee.currency, fee.amount
                    ),
                )
            })?;
        let leg = deltas.asset_leg_mut(&fee.currency, underlying_asset, settlement_asset);
        if let Some(updated) = movement_update {
            *leg = updated;
        }
        leg.balance_delta = balance_delta;
        leg.final_holdings = Some(new_h);
        Ok(())
    }

    /// Applies a structured execution-report fee as a standalone economic
    /// event. A venue may report a commission correction without a trade, so
    /// fee accounting must not depend on last_trade being present.
    #[allow(clippy::too_many_arguments)]
    fn apply_execution_fee(
        &self,
        account_group: Option<AccountGroupId>,
        account_currency: &Option<Asset>,
        account_id: AccountId,
        underlying_asset: &Asset,
        settlement_asset: &Asset,
        fee: &MonetaryAmount,
        deltas: &mut FillCancelDeltas,
    ) -> Result<(), AccountBlock>
    where
        <<Sync as SyncMode>::StorageLockingPolicyFactory as crate::storage::LockingPolicyFactory>::Policy: 'static,
    {
        if fee.amount.is_zero() {
            return Ok(());
        }

        let mut pnl_halt_reason = None;
        let fee_pnl_delta = match account_currency.as_ref() {
            Some(account_currency) => {
                match self.fee_account_pnl_delta(account_id, account_group, fee, account_currency) {
                    Ok(delta) => Some(delta),
                    Err(reason) => {
                        pnl_halt_reason = Some(reason);
                        None
                    }
                }
            }
            None => {
                pnl_halt_reason = Some(PnlHaltReason::MissingAccountCurrency);
                None
            }
        };

        self.apply_fee_debit(account_id, underlying_asset, settlement_asset, fee, deltas)?;
        if let Some(reason) = pnl_halt_reason {
            self.halt_position_pnl(account_id, underlying_asset, reason, deltas);
        }
        self.fold_fee_into_realized_pnl(account_id, underlying_asset, fee_pnl_delta, deltas);
        let contribution = match pnl_halt_reason {
            Some(reason) => Err(reason),
            None => Ok(fee_pnl_delta),
        };
        deltas.underlying.account_pnl =
            Self::sum_contributions(deltas.underlying.account_pnl, contribution);
        Ok(())
    }

    pub(super) fn update_account_pnl(
        &self,
        account_id: AccountId,
        delta: Pnl,
    ) -> (
        Option<crate::core::PnlOutcome>,
        crate::PnlState,
        Option<u64>,
    )
    where
        <<Sync as SyncMode>::StorageLockingPolicyFactory as crate::storage::LockingPolicyFactory>::Policy: 'static,
    {
        let first_attempt = self.pnl.with_mut(
            account_id,
            super::AccountPnlEntry::zero,
            |entry, _is_new| {
                let previous = match entry.state {
                    crate::PnlState::Value(previous) => previous,
                    crate::PnlState::Halted(reason) => {
                        return Some((
                            None,
                            crate::PnlState::Halted(reason),
                            entry.assertion_token,
                        ));
                    }
                };
                match previous.checked_add(delta) {
                    Ok(updated) => {
                        entry.state = crate::PnlState::Value(updated);
                        Some((
                            Some(Ok(PnlOutcomeAmount {
                                delta,
                                absolute: updated,
                            })),
                            crate::PnlState::Value(updated),
                            entry.assertion_token,
                        ))
                    }
                    Err(_) => None,
                }
            },
        );
        if let Some(result) = first_attempt {
            return result;
        }

        // Overflow is an absolute transition. Wait for any provisional
        // force-set to finalize, then recompute from the standing base before
        // committing the halt.
        let owner_id = crate::core::mutation::next_mutation_owner_id();
        let _lease = self.acquire_account_pnl_lease(account_id, owner_id);
        self.pnl.with_mut(
            account_id,
            super::AccountPnlEntry::zero,
            |entry, _is_new| match entry.state {
                crate::PnlState::Value(previous) => match previous.checked_add(delta) {
                    Ok(updated) => {
                        entry.state = crate::PnlState::Value(updated);
                        (
                            Some(Ok(PnlOutcomeAmount {
                                delta,
                                absolute: updated,
                            })),
                            crate::PnlState::Value(updated),
                            None,
                        )
                    }
                    Err(_) => {
                        *entry = super::AccountPnlEntry {
                            state: crate::PnlState::Halted(PnlHaltReason::ArithmeticOverflow),
                            assertion_token: None,
                        };
                        (
                            Some(Err(PnlHaltReason::ArithmeticOverflow)),
                            crate::PnlState::Halted(PnlHaltReason::ArithmeticOverflow),
                            None,
                        )
                    }
                },
                crate::PnlState::Halted(reason) => (None, crate::PnlState::Halted(reason), None),
            },
        )
    }

    pub(super) fn halt_account_pnl(
        &self,
        account_id: AccountId,
        reason: PnlHaltReason,
    ) -> (PnlHaltReason, bool, Option<u64>) {
        let owner_id = crate::core::mutation::next_mutation_owner_id();
        let _lease = self.acquire_account_pnl_lease(account_id, owner_id);
        self.pnl.with_mut(
            account_id,
            super::AccountPnlEntry::zero,
            |entry, _is_new| match entry.state {
                crate::PnlState::Value(_) => {
                    *entry = super::AccountPnlEntry {
                        state: crate::PnlState::Halted(reason),
                        assertion_token: None,
                    };
                    (reason, true, None)
                }
                crate::PnlState::Halted(existing) => (existing, false, entry.assertion_token),
            },
        )
    }

    fn apply_account_pnl_delta(
        &self,
        account_id: AccountId,
        account_currency: Option<&Asset>,
        barriers: &[(RuleMode, super::SpotFundsPnlBoundsBarrier)],
        delta: Pnl,
    ) -> (Option<crate::core::PnlOutcome>, Option<AccountBlock>)
    where
        <<Sync as SyncMode>::StorageLockingPolicyFactory as crate::storage::LockingPolicyFactory>::Policy: 'static,
    {
        let (result, state, provenance) = self.update_account_pnl(account_id, delta);
        let block = super::rejects::account_pnl_block_for_barriers(
            barriers.iter().map(|(mode, barrier)| (*mode, barrier)),
            account_currency,
            state,
            provenance,
        );
        (result, block)
    }

    pub(super) fn read_execution_request<'i, ExecutionReport>(
        &self,
        ctx: &PostTradeContext<<Sync as SyncMode>::StorageLockingPolicyFactory>,
        report: &'i ExecutionReport,
    ) -> Result<ExecutionRequestView<'i>, AccountBlock>
    where
        ExecutionReport: HasInstrument
            + HasSide
            + HasExecutionReportLastTrade
            + HasExecutionReportFillFee
            + HasReservedAmountBefore
            + HasExecutionReportIsFinal
            + HasPreTradeLock,
    {
        let account_id = ctx
            .account_id()
            .map_err(|e| missing_required_field_account_block(self, "account ID", &e))?;
        let instrument = report
            .instrument()
            .map_err(|e| missing_required_field_account_block(self, "instrument", &e))?;
        let side = report
            .side()
            .map_err(|e| missing_required_field_account_block(self, "side", &e))?;
        let last_trade = report
            .last_trade()
            .map_err(|e| missing_required_field_account_block(self, "last fill", &e))?;
        let fee = report
            .fill_fee()
            .map_err(|e| missing_required_field_account_block(self, "fill fee", &e))?;
        let reserved_amount_before = report.reserved_amount_before().map_err(|e| {
            missing_required_field_account_block(self, "reserved amount before", &e)
        })?;
        let is_final = report
            .is_final()
            .map_err(|e| missing_required_field_account_block(self, "order finality", &e))?;
        let lock = report
            .lock()
            .map_err(|e| missing_required_field_account_block(self, "pre-trade lock", &e))?;
        Ok(ExecutionRequestView {
            instrument,
            account_id,
            side,
            last_trade,
            fee,
            reserved_amount_before,
            is_final,
            lock,
        })
    }

    fn reservation_after_report(
        before: TradeAmount,
        trade: Option<Trade>,
    ) -> Result<TradeAmount, AccountBlock> {
        let Some(trade) = trade else {
            return Ok(before);
        };
        let overflow =
            |_| arithmetic_overflow_account_block(Self::NAME, "reservation remainder overflow");
        Ok(match before {
            TradeAmount::Quantity(q) => {
                TradeAmount::Quantity(q.checked_sub(q.min(trade.quantity)).map_err(overflow)?)
            }
            TradeAmount::Volume(budget) => {
                let spent = match trade.price.calculate_volume(trade.quantity) {
                    Ok(spent) => spent,
                    // An unrepresentable |price × quantity| exceeds every
                    // budget. The fill still blocks on notional overflow.
                    Err(crate::param::Error::Overflow { .. }) => {
                        return Ok(TradeAmount::Volume(Volume::ZERO));
                    }
                    Err(error) => return Err(overflow(error)),
                };
                TradeAmount::Volume(budget.checked_sub(budget.min(spent)).map_err(overflow)?)
            }
        })
    }

    /// Applies a venue-authoritative fill, reconciling both the underlying and
    /// settlement legs in signed terms.
    ///
    /// A quantity order consumes the full filled quantity at the lock price,
    /// uncapped by the order's remaining reservation. For a volume order,
    /// [Self::fill_legs] consumes `F(before) - F(after)` on each leg, where
    /// `F` projects the reservation at the lock price. Available absorbs the
    /// consumed reservation plus the actual signed flow.
    ///
    /// Any [AccountBlock] returned (for example, overflow or a missing lock
    /// price on either side) is propagated up to
    /// [Self::apply_execution_request_impl] and collected into
    /// [PostTradeResult::account_blocks]; the engine's
    /// [BlockedAccounts](crate::core::BlockedAccounts) records the first block
    /// for the account, so policy code does not need to wire a separate sink.
    #[allow(clippy::too_many_arguments)]
    fn apply_trade_fill(
        &self,
        account_group: Option<AccountGroupId>,
        account_currency: &Option<Asset>,
        account_id: AccountId,
        underlying_asset: &Asset,
        settlement_asset: &Asset,
        side: Side,
        trade: Trade,
        before: TradeAmount,
        after: TradeAmount,
        fee: Option<&MonetaryAmount>,
        lock: &PreTradeLock,
        deltas: &mut FillCancelDeltas,
    ) -> Result<(), AccountBlock>
    where
        <<Sync as SyncMode>::StorageLockingPolicyFactory as crate::storage::LockingPolicyFactory>::Policy: 'static,
    {
        // A zero fee is a complete P&L no-op: keeping only the economic fee
        // here prevents that fee from engaging either ledger or requiring an
        // account currency later in this fill.
        let nonzero_fee = fee.filter(|fee| !fee.amount.is_zero());
        let qty_pos = trade.quantity.to_position_size();
        let settlement_notional = trade
            .price
            .calculate_position_size(trade.quantity)
            .map_err(|_| {
                arithmetic_overflow_account_block(
                    Self::NAME,
                    format!(
                        "fill notional volume overflow: \
                         asset {settlement_asset}, px {}, qty {}",
                        trade.price, trade.quantity,
                    ),
                )
            })?;
        let underlying_flow = match side {
            Side::Buy => qty_pos,
            Side::Sell => neg(qty_pos),
        };
        let touches_position_accounting = !underlying_flow.is_zero();
        let mut position_pnl_halt_reason = None;
        let mut fee_pnl_halt_reason = None;
        let mut account_pnl_fill_halt_reason = None;
        if nonzero_fee.is_some() && account_currency.is_none() {
            Self::select_pnl_halt_reason(
                &mut fee_pnl_halt_reason,
                PnlHaltReason::MissingAccountCurrency,
            );
        }
        if touches_position_accounting && account_currency.is_none() {
            Self::select_pnl_halt_reason(
                &mut position_pnl_halt_reason,
                PnlHaltReason::MissingAccountCurrency,
            );
        }
        let account_currency_price = if touches_position_accounting {
            match account_currency.as_ref() {
                Some(account_currency) => match self.account_currency_price(
                    account_id,
                    account_group,
                    settlement_asset,
                    account_currency,
                    trade.price,
                ) {
                    Ok(Some(price)) => Some(price),
                    Ok(None) => {
                        Self::select_pnl_halt_reason(
                            &mut position_pnl_halt_reason,
                            PnlHaltReason::MissingFx,
                        );
                        Self::select_pnl_halt_reason(
                            &mut account_pnl_fill_halt_reason,
                            PnlHaltReason::MissingFx,
                        );
                        None
                    }
                    Err(reason) => {
                        Self::select_pnl_halt_reason(&mut position_pnl_halt_reason, reason);
                        Self::select_pnl_halt_reason(&mut account_pnl_fill_halt_reason, reason);
                        None
                    }
                },
                None => None,
            }
        } else {
            None
        };
        let price = single_lock_price(Self::NAME, lock, self.group_id(), "settlement fill")?;
        let consume = Self::fill_legs(settlement_asset, side, price, before, trade, after)?;
        let settlement_flow = match side {
            Side::Buy => neg(settlement_notional),
            Side::Sell => settlement_notional,
        };

        let fee_pnl_delta = match (account_currency.as_ref(), nonzero_fee) {
            (Some(account_currency), Some(fee)) => {
                match self.fee_account_pnl_delta(account_id, account_group, fee, account_currency) {
                    Ok(delta) => Some(delta),
                    Err(reason) => {
                        Self::select_pnl_halt_reason(&mut fee_pnl_halt_reason, reason);
                        None
                    }
                }
            }
            _ => None,
        };

        // Every non-zero fill must either update the account-currency cost
        // basis or carry the trade's halt reason.
        let underlying_pnl_halt_reason = if touches_position_accounting {
            position_pnl_halt_reason
        } else {
            None
        };
        let underlying_leg = (
            LegKind::Underlying,
            underlying_asset,
            consume.underlying,
            underlying_flow,
            consume.base_incoming,
            account_currency_price,
            underlying_pnl_halt_reason,
        );
        let settlement_leg = (
            LegKind::Settlement,
            settlement_asset,
            consume.settlement,
            settlement_flow,
            consume.settlement_incoming,
            None,
            None,
        );
        let ordered = match side {
            Side::Buy => [settlement_leg, underlying_leg],
            Side::Sell => [underlying_leg, settlement_leg],
        };
        // An instrument settling in the asset it trades holds no proceeds
        // apart: its sale proceeds are the asset itself.
        let short_proceeds_fill = (underlying_asset != settlement_asset).then_some(match side {
            Side::Sell => ShortProceedsFill::Sale {
                quantity: trade.quantity,
                price: trade.price,
                currency: settlement_asset,
            },
            Side::Buy => ShortProceedsFill::Cover {
                quantity: trade.quantity,
            },
        });
        for (
            kind,
            asset,
            consume,
            flow,
            incoming_consume,
            realize_price,
            position_pnl_halt_reason,
        ) in ordered
        {
            let flow = match (kind, side) {
                // A sell settles its underlying leg first. The proceeds of the
                // part that went below a flat position are held for the
                // short, so only the rest of the sale reaches free cash.
                (LegKind::Settlement, Side::Sell) => {
                    let held =
                        Self::short_proceeds_delta(deltas, underlying_asset, settlement_asset);
                    flow.checked_sub(held).map_err(|_| {
                        arithmetic_overflow_account_block(
                            Self::NAME,
                            format!(
                                "fill proceeds split overflow: asset {asset}, \
                                 flow {flow}, held proceeds {held}"
                            ),
                        )
                    })?
                }
                (LegKind::Settlement, Side::Buy)
                | (LegKind::Underlying, Side::Buy)
                | (LegKind::Underlying, Side::Sell) => flow,
            };
            let operation = if kind == LegKind::Underlying {
                short_proceeds_fill
            } else if underlying_asset != settlement_asset && flow > PositionSize::ZERO {
                Some(ShortProceedsFill::Cover {
                    quantity: flow.to_open_quantity().0,
                })
            } else {
                None
            };
            let contribution = self.settle_fill_leg(
                account_id,
                asset,
                kind,
                consume,
                flow,
                incoming_consume,
                realize_price,
                position_pnl_halt_reason,
                operation,
                underlying_asset == settlement_asset,
                deltas,
            )?;
            if kind == LegKind::Underlying {
                let contribution = match contribution {
                    Some(Err(PnlHaltReason::ArithmeticOverflow)) => {
                        Err(PnlHaltReason::ArithmeticOverflow)
                    }
                    Some(Ok(None)) | None => Ok(None),
                    Some(value) => {
                        if account_currency.is_none() {
                            Err(PnlHaltReason::MissingAccountCurrency)
                        } else if let Some(reason) = account_pnl_fill_halt_reason {
                            Err(reason)
                        } else {
                            value
                        }
                    }
                };
                deltas.underlying.account_pnl =
                    Self::sum_contributions(deltas.underlying.account_pnl, contribution);
            }
        }
        if let Some(fee) = nonzero_fee {
            self.apply_fee_debit(account_id, underlying_asset, settlement_asset, fee, deltas)?;
            if let Some(reason) = fee_pnl_halt_reason {
                self.halt_position_pnl(account_id, underlying_asset, reason, deltas);
            }
            self.fold_fee_into_realized_pnl(account_id, underlying_asset, fee_pnl_delta, deltas);
            let contribution = match fee_pnl_halt_reason {
                Some(reason) => Err(reason),
                None => Ok(fee_pnl_delta),
            };
            deltas.underlying.account_pnl =
                Self::sum_contributions(deltas.underlying.account_pnl, contribution);
        }
        Ok(())
    }

    /// Reconciles one asset leg of a fill: `held -= covered`,
    /// `available += covered + flow_received`, and `incoming -= drained`,
    /// recorded into `deltas`.
    ///
    /// `consume` is the (non-negative) reservation this fill is priced to
    /// release from `held`; `flow_received` is the signed cash/asset flow into
    /// `available` (positive inflow, negative outflow); `incoming_consume` is
    /// the acquiring leg's projected inflow this fill drains (never folded
    /// into `available`). Only the positive part of each bucket is drained:
    /// `covered = min(consume, max(held, 0))` and
    /// `drained = min(incoming_consume, max(incoming, 0))`, so a fill never
    /// drives `held` or `incoming` negative. The uncovered outflow leaves
    /// `available` through `flow_received`, and `available + held` still moves
    /// by exactly `flow_received`. When all three inputs are zero this leg
    /// adds no changes to the report's per-asset accumulator.
    ///
    /// `short_proceeds` describes a sale or a proportional cover on either
    /// leg. Every movement checks for a closed short within the slot mutation.
    /// The changes are recorded into `deltas` before the bucket is written.
    #[allow(clippy::too_many_arguments)]
    fn settle_fill_leg(
        &self,
        account_id: AccountId,
        asset: &Asset,
        kind: LegKind,
        consume: PositionSize,
        flow_received: PositionSize,
        incoming_consume: PositionSize,
        realize_price: Option<Price>,
        position_pnl_halt_reason: Option<PnlHaltReason>,
        short_proceeds: Option<ShortProceedsFill<'_>>,
        own_asset: bool,
        deltas: &mut FillCancelDeltas,
    ) -> Result<Option<Result<Option<Pnl>, PnlHaltReason>>, AccountBlock>
    where
        <<Sync as SyncMode>::StorageLockingPolicyFactory as crate::storage::LockingPolicyFactory>::Policy: 'static,
    {
        if consume.is_zero() && flow_received.is_zero() && incoming_consume.is_zero() {
            return Ok(None);
        }

        let mut movement_update = None;
        let mut pnl_operation = None;
        let mut trade_contribution = None;
        let mut position_update = None;
        let mut account_pnl_delta = None;
        let mut applied = (PositionSize::ZERO, PositionSize::ZERO, PositionSize::ZERO);
        let new_h = self
            .mutate_slot((account_id, asset.clone()), |h| {
                let account_currency_trade = kind == LegKind::Underlying
                    && deltas.account_currency.as_ref() == Some(asset)
                    && !flow_received.is_zero();
                let basis = super::views::account_currency_basis(h, account_currency_trade);
                let basis_price = if account_currency_trade {
                    Some(Price::new(Decimal::ONE))
                } else {
                    realize_price
                };
                let realized = match (kind, basis_price, position_pnl_halt_reason) {
                    (LegKind::Underlying, Some(price), _) => {
                        let updated = match basis.realize_position_fill(flow_received, price) {
                            Ok(updated) => updated,
                            Err(AdjustmentOverflowError::ArithmeticOverflow) => {
                                basis.halt_realized_pnl(PnlHaltReason::ArithmeticOverflow)
                            }
                        };
                        pnl_operation = Some(updated);
                        updated.holdings()
                    }
                    (LegKind::Underlying, None, Some(reason)) => {
                        let updated =
                            match h.halt_realized_pnl_for_unpriced_fill(flow_received, reason) {
                                Ok(updated) => updated,
                                Err(AdjustmentOverflowError::ArithmeticOverflow) => {
                                    h.halt_realized_pnl(PnlHaltReason::ArithmeticOverflow)
                                }
                            };
                        pnl_operation = Some(updated);
                        updated.holdings()
                    }
                    (LegKind::Underlying, None, None) => h.with_avg_entry_price(None),
                    (LegKind::Settlement, _, _) => h,
                };
                if account_currency_trade {
                    // Money moves at one; recognize the exchange result now.
                    let contribution = match (realize_price, position_pnl_halt_reason) {
                        (Some(price), _) => Decimal::ONE
                            .checked_sub(price.to_decimal())
                            .and_then(|difference| {
                                flow_received.to_decimal().checked_mul(difference)
                            })
                            .map(Pnl::new)
                            .ok_or(PnlHaltReason::ArithmeticOverflow),
                        (None, Some(reason)) => Err(reason),
                        (None, None) => Err(PnlHaltReason::MissingFx),
                    };
                    trade_contribution = Some(contribution);
                }
                if kind == LegKind::Underlying {
                    let contribution =
                        Self::account_position_pnl_contribution(basis, flow_received, basis_price);
                    account_pnl_delta = Some(match trade_contribution {
                        Some(trade) => Self::sum_contributions(contribution, trade.map(Some)),
                        None => contribution,
                    });
                }
                // Only the positive part of `held` is this slot's open
                // reservation; the rest of the outflow is taken from
                // `available` below, so the fill never leaves `held` negative.
                let covered = covered_part(consume, realized.held());
                // `balance_credit` is the net change to available: the covered
                // reservation handed back, plus (or minus) the real signed
                // flow. For a fully reserved outflow this is the price-
                // improvement savings; for an unreserved inflow it is the
                // whole flow.
                let balance_credit = covered
                    .checked_add(flow_received)
                    .map_err(|_| AdjustmentOverflowError::ArithmeticOverflow)?;
                let after_outflow = realized.apply_fill_outflow(covered)?;
                let after_credit = if balance_credit.is_zero() {
                    after_outflow
                } else {
                    after_outflow.apply_fill_inflow(balance_credit)?
                };
                // Drain the projected inflow independently of the available
                // credit; this never adds back to available and never drains
                // past zero.
                let drained = covered_part(incoming_consume, after_credit.incoming());
                let mut after = if drained.is_zero() {
                    after_credit
                } else {
                    after_credit.consume_incoming(drained)?
                };
                if kind == LegKind::Settlement {
                    let leg = *deltas.leg_mut(kind);
                    let (accounted, updated) = self
                        .movement_accounting(account_id, asset, h, after, leg, deltas, own_asset);
                    after = accounted;
                    movement_update = Some(updated);
                }
                // Last, so a failure above leaves the proceeds untouched; a
                // failure here leaves the slot unwritten.
                let leg = deltas.leg_mut(kind);
                let balance_total = leg
                    .balance_delta
                    .checked_add(balance_credit)
                    .map_err(|_| AdjustmentOverflowError::ArithmeticOverflow)?;
                let held_total = leg
                    .held_delta
                    .checked_sub(covered)
                    .map_err(|_| AdjustmentOverflowError::ArithmeticOverflow)?;
                let incoming_total = leg
                    .incoming_delta
                    .checked_sub(drained)
                    .map_err(|_| AdjustmentOverflowError::ArithmeticOverflow)?;
                self.fill_short_proceeds(
                    (account_id, asset.clone()),
                    &h,
                    &after,
                    short_proceeds,
                    deltas,
                )?;
                if let Some(operation) = pnl_operation {
                    let mut updated = deltas.underlying;
                    if let Some(accumulation) = updated.movement.take() {
                        updated.account_pnl =
                            Self::sum_contributions(updated.account_pnl, accumulation.contribution);
                    }
                    let mut accounted =
                        Self::record_position_pnl_operation(&mut updated, operation);
                    if let Some(contribution) = trade_contribution {
                        let operation = match contribution {
                            Ok(delta) => accounted.add_realized_pnl_contribution(delta),
                            Err(reason) => accounted.halt_realized_pnl_preserving_average(reason),
                        };
                        accounted = Self::record_position_pnl_operation(&mut updated, operation);
                    }
                    after = after
                        .with_position_accounting(accounted)
                        .after_position_change(h);
                    updated.position_touched = true;
                    updated.position_left = if h.realized_pnl_is_halted()
                        && !Self::report_owns_position_halt(&deltas.underlying, h)
                    {
                        None
                    } else {
                        Some(after)
                    };
                    position_update = Some(updated);
                }
                applied = (balance_total, held_total, incoming_total);
                Ok(after)
            })
            .map_err(|_| {
                arithmetic_overflow_account_block(
                    Self::NAME,
                    format!(
                        "fill leg mutation overflow: asset {asset}, \
                         consume {consume}, flow {flow_received}"
                    ),
                )
            })?;
        let (balance_total, held_total, incoming_total) = applied;

        if let Some(updated) = movement_update {
            *deltas.leg_mut(kind) = updated;
        }
        if let Some(updated) = position_update {
            deltas.underlying = updated;
        }

        let leg = deltas.leg_mut(kind);
        leg.balance_delta = balance_total;
        leg.held_delta = held_total;
        leg.incoming_delta = incoming_total;
        leg.final_holdings = Some(new_h);
        Ok(account_pnl_delta)
    }

    fn short_proceeds_delta(
        deltas: &FillCancelDeltas,
        asset: &Asset,
        currency: &Asset,
    ) -> PositionSize {
        deltas
            .short_proceeds
            .get(asset)
            .into_iter()
            .flatten()
            .find(|change| &change.currency == currency)
            .map_or(PositionSize::ZERO, |change| change.delta)
    }

    fn book_released_proceeds(
        &self,
        account_id: AccountId,
        underlying: &Asset,
        settlement: &Asset,
        deltas: &mut FillCancelDeltas,
    ) {
        let mut contributions = std::collections::BTreeMap::new();
        for release in std::mem::take(&mut deltas.released) {
            let rate = deltas
                .account_currency
                .as_ref()
                .ok_or(PnlHaltReason::MissingAccountCurrency)
                .and_then(|currency| {
                    self.account_currency_factor(
                        account_id,
                        deltas.account_group,
                        &release.currency,
                        currency,
                    )
                    .ok_or(PnlHaltReason::MissingFx)
                });
            let contribution =
                Self::proceeds_contribution(release.before, release.after, release.cost, rate)
                    .map(Some);
            let total = contributions.entry(release.asset).or_insert(Ok(None));
            *total = Self::sum_contributions(*total, contribution);
        }
        for (asset, contribution) in contributions {
            let leg = deltas.asset_leg_mut(&asset, underlying, settlement);
            leg.account_pnl = Self::sum_contributions(leg.account_pnl, contribution);
            let after = self.holdings.with_mut(
                (account_id, asset.clone()),
                Holdings::zero,
                |slot, _is_new| {
                    let operation = match contribution {
                        Ok(Some(value)) => slot.add_realized_pnl_contribution(value),
                        Ok(None) => return *slot,
                        Err(reason) => {
                            let prior = if Self::report_owns_position_halt(leg, *slot) {
                                leg.pnl_outcome
                            } else {
                                None
                            };
                            Self::position_halt_for_report(*slot, prior, reason)
                        }
                    };
                    *slot = Self::record_position_pnl_operation(leg, operation);
                    *slot
                },
            );
            leg.final_holdings = Some(after);
        }
    }

    pub(super) fn proceeds_contribution(
        before: PositionSize,
        after: PositionSize,
        cost: Option<crate::param::CashFlow>,
        rate: Result<rust_decimal::Decimal, PnlHaltReason>,
    ) -> Result<Pnl, PnlHaltReason> {
        let rate = rate?;
        let current = before
            .to_decimal()
            .checked_mul(rate)
            .zip(after.to_decimal().checked_mul(rate))
            .and_then(|(before, after)| before.checked_sub(after))
            .ok_or(PnlHaltReason::ArithmeticOverflow)?;
        let cost = cost.ok_or(PnlHaltReason::MissingCostBasis)?;
        current
            .checked_sub(cost.to_decimal())
            .map(Pnl::new)
            .ok_or(PnlHaltReason::ArithmeticOverflow)
    }

    /// Drains pending short-sale proceeds releases into free cash.
    ///
    /// A cover's settlement leg debits its cost independently, so the net cash
    /// movement is its gain or loss. A rebate or another credit can also
    /// release proceeds, with no accompanying cover cost.
    fn credit_released_short_proceeds(
        &self,
        account_id: AccountId,
        underlying_asset: &Asset,
        settlement_asset: &Asset,
        deltas: &mut FillCancelDeltas,
        blocks: &mut Vec<AccountBlock>,
    )
    where
        <<Sync as SyncMode>::StorageLockingPolicyFactory as crate::storage::LockingPolicyFactory>::Policy: 'static,
    {
        while let Some((currency, amount)) = deltas.pending.pop_first() {
            let overflow = || {
                arithmetic_overflow_account_block(
                    Self::NAME,
                    format!(
                        "released short-sale proceeds overflow: \
                         currency {currency}, amount {amount}"
                    ),
                )
            };
            let mut movement_update = None;
            let applied = self.mutate_slot((account_id, currency.clone()), |h| {
                let after = h.apply_fill_inflow(amount)?;
                let leg = *deltas.asset_leg_mut(&currency, underlying_asset, settlement_asset);
                let (after, updated) =
                    self.movement_accounting(account_id, &currency, h, after, leg, deltas, false);
                movement_update = Some(updated);
                let delta = after
                    .available()
                    .checked_sub(h.available())
                    .map_err(|_| AdjustmentOverflowError::ArithmeticOverflow)?;
                let leg = deltas.asset_leg_mut(&currency, underlying_asset, settlement_asset);
                let total = leg
                    .balance_delta
                    .checked_add(delta)
                    .map_err(|_| AdjustmentOverflowError::ArithmeticOverflow)?;
                self.fill_short_proceeds((account_id, currency.clone()), &h, &after, None, deltas)?;
                let leg = deltas.asset_leg_mut(&currency, underlying_asset, settlement_asset);
                leg.balance_delta = total;
                Ok(after)
            });
            match applied {
                Ok(after) => {
                    if let Some(updated) = movement_update {
                        let leg =
                            deltas.asset_leg_mut(&currency, underlying_asset, settlement_asset);
                        let balance_delta = leg.balance_delta;
                        *leg = updated;
                        leg.balance_delta = balance_delta;
                    }
                    deltas
                        .asset_leg_mut(&currency, underlying_asset, settlement_asset)
                        .final_holdings = Some(after)
                }
                Err(_) => blocks.push(overflow()),
            }
        }
    }

    fn release_legs(
        asset: &Asset,
        side: Side,
        price: Price,
        amount: TradeAmount,
    ) -> Result<ReservationLegs, AccountBlock> {
        ReservationLegs::at_price(side, amount, price).map_err(|_| {
            let detail = match amount {
                TradeAmount::Quantity(q) => {
                    format!("settlement notional overflow: asset {asset}, lock_px {price}, qty {q}")
                }
                TradeAmount::Volume(v) => {
                    format!("reservation overflow: asset {asset}, lock_px {price}, volume {v}")
                }
            };
            arithmetic_overflow_account_block(Self::NAME, detail)
        })
    }

    fn fill_legs(
        asset: &Asset,
        side: Side,
        price: Price,
        before: TradeAmount,
        trade: Trade,
        after: TradeAmount,
    ) -> Result<ReservationLegs, AccountBlock> {
        if let TradeAmount::Quantity(_) = before {
            // Quantity overfills still consume the full fill at the lock.
            return Self::release_legs(asset, side, price, TradeAmount::Quantity(trade.quantity));
        }
        // Subtract projections, since sizing the spent amount separately
        // rounds at different points and can leave part of the hold behind.
        let start = Self::release_legs(asset, side, price, before)?;
        let end = Self::release_legs(asset, side, price, after)?;
        let difference = |a: PositionSize, b| {
            a.checked_sub(b).map_err(|_| {
                arithmetic_overflow_account_block(Self::NAME, "reservation difference overflow")
            })
        };
        Ok(ReservationLegs {
            underlying: difference(start.underlying, end.underlying)?,
            settlement: difference(start.settlement, end.settlement)?,
            base_incoming: difference(start.base_incoming, end.base_incoming)?,
            settlement_incoming: difference(start.settlement_incoming, end.settlement_incoming)?,
            lock_price: Some(price),
        })
    }

    /// Releases the unfilled remainder of an order back to `available`,
    /// reconciling both reserved legs.
    ///
    /// Any [`AccountBlock`] returned propagates up to
    /// [`Self::apply_execution_request_impl`] for the engine's
    /// [`BlockedAccounts`](crate::core::BlockedAccounts) to record.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_cancel_release(
        &self,
        account_id: AccountId,
        underlying_asset: &Asset,
        settlement_asset: &Asset,
        side: Side,
        remainder: TradeAmount,
        lock: &PreTradeLock,
        deltas: &mut FillCancelDeltas,
    ) -> Result<(), AccountBlock>
    where
        <<Sync as SyncMode>::StorageLockingPolicyFactory as crate::storage::LockingPolicyFactory>::Policy: 'static,
    {
        // Resolve the settlement lock up-front, before any leg mutation, so a
        // missing lock blocks the account with no holdings touched - symmetric
        // to the fill path. The settlement release amounts depend on the
        // mandatory lock price; computing them first keeps the block ahead of
        // the underlying mutation below.
        let price = single_lock_price(Self::NAME, lock, self.group_id(), "settlement release")?;
        let release = Self::release_legs(settlement_asset, side, price, remainder)?;
        self.release_leg(
            account_id,
            underlying_asset,
            LegKind::Underlying,
            release.underlying,
            release.base_incoming,
            deltas,
        )?;

        // Settlement release: the unfilled reserved settlement held remainder
        // (negative-price case) and the projected quote-incoming remainder
        // (priced sell).
        self.release_leg(
            account_id,
            settlement_asset,
            LegKind::Settlement,
            release.settlement,
            release.settlement_incoming,
            deltas,
        )?;
        Ok(())
    }

    /// Reconciles one asset leg of a cancel: `held -= released`,
    /// `available += released`, and `incoming -= drained`, recorded into
    /// `deltas`. Only the positive part of each bucket is released:
    /// `released = min(held_release, max(held, 0))` and
    /// `drained = min(incoming_release, max(incoming, 0))`, so a cancel never
    /// drives `held` or `incoming` negative. When both requested releases are
    /// zero the leg is a no-op. Held and incoming are folded into a single slot
    /// mutation so no concurrent check observes a half-released leg.
    fn release_leg(
        &self,
        account_id: AccountId,
        asset: &Asset,
        kind: LegKind,
        held_release: PositionSize,
        incoming_release: PositionSize,
        deltas: &mut FillCancelDeltas,
    ) -> Result<(), AccountBlock>
    where
        <<Sync as SyncMode>::StorageLockingPolicyFactory as crate::storage::LockingPolicyFactory>::Policy: 'static,
    {
        if held_release.is_zero() && incoming_release.is_zero() {
            return Ok(());
        }
        let mut movement_update = None;
        let mut applied = (PositionSize::ZERO, PositionSize::ZERO, PositionSize::ZERO);
        let new_h = self
            .mutate_slot((account_id, asset.clone()), |h| {
                let released = covered_part(held_release, h.held());
                let after_held = h.release(released)?;
                let drained = covered_part(incoming_release, after_held.incoming());
                let mut leg = *deltas.leg_mut(kind);
                let balance_total = leg
                    .balance_delta
                    .checked_add(released)
                    .map_err(|_| AdjustmentOverflowError::ArithmeticOverflow)?;
                let held_total = leg
                    .held_delta
                    .checked_sub(released)
                    .map_err(|_| AdjustmentOverflowError::ArithmeticOverflow)?;
                let incoming_total = leg
                    .incoming_delta
                    .checked_sub(drained)
                    .map_err(|_| AdjustmentOverflowError::ArithmeticOverflow)?;
                applied = (balance_total, held_total, incoming_total);
                let after = if drained.is_zero() {
                    after_held
                } else {
                    after_held.consume_incoming(drained)?
                };
                if let Some(mut accumulation) = leg.movement {
                    if Self::same_position(h, accumulation.left) {
                        accumulation.left = after;
                        leg.movement = Some(accumulation);
                    } else {
                        leg.account_pnl =
                            Self::sum_contributions(leg.account_pnl, accumulation.contribution);
                        leg.movement = None;
                    }
                }
                if leg
                    .position_left
                    .is_some_and(|left| Self::same_position(h, left))
                {
                    leg.position_left = Some(after);
                }
                movement_update = Some(leg);
                Ok(after)
            })
            .map_err(|_| {
                arithmetic_overflow_account_block(
                    Self::NAME,
                    format!(
                        "cancel release overflow: asset {asset}, \
                         held {held_release}, incoming {incoming_release}"
                    ),
                )
            })?;
        let (balance_total, held_total, incoming_total) = applied;
        let leg = deltas.leg_mut(kind);
        if let Some(updated) = movement_update {
            *leg = updated;
        }
        leg.balance_delta = balance_total;
        leg.held_delta = held_total;
        leg.incoming_delta = incoming_total;
        leg.final_holdings = Some(new_h);
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn apply_execution_report_impl<ExecutionReport>(
        &self,
        ctx: &PostTradeContext<<Sync as SyncMode>::StorageLockingPolicyFactory>,
        report: &ExecutionReport,
    ) -> Option<PostTradeResult>
    where
        ExecutionReport: HasInstrument
            + HasSide
            + HasExecutionReportLastTrade
            + HasExecutionReportFillFee
            + HasReservedAmountBefore
            + HasExecutionReportIsFinal
            + HasPreTradeLock,
        <<Sync as SyncMode>::StorageLockingPolicyFactory as crate::storage::LockingPolicyFactory>::Policy: 'static,
    {
        let request = match self.read_execution_request(ctx, report) {
            Ok(v) => v,
            Err(block) => return Some(PostTradeResult::blocks_only(vec![block])),
        };

        self.apply_execution_request_impl(ctx, request)
    }

    pub(super) fn apply_execution_request_impl(
        &self,
        ctx: &PostTradeContext<<Sync as SyncMode>::StorageLockingPolicyFactory>,
        request: ExecutionRequestView<'_>,
    ) -> Option<PostTradeResult>
    where
        <<Sync as SyncMode>::StorageLockingPolicyFactory as crate::storage::LockingPolicyFactory>::Policy: 'static,
    {
        let underlying_asset = request.instrument.underlying_asset().clone();
        let settlement_asset = request.instrument.settlement_asset().clone();

        let mut account_blocks: Vec<AccountBlock> = Vec::new();
        let mut account_pnls: Vec<AccountPnlOutcome> = Vec::with_capacity(1);
        let mut deltas = FillCancelDeltas::new(request.instrument);

        let mut apply = |settings: Option<&super::SpotFundsSettings>| {
            let remainder = match Self::reservation_after_report(
                request.reserved_amount_before,
                request.last_trade,
            ) {
                Ok(amount) => amount,
                Err(block) => {
                    account_blocks.push(block);
                    return;
                }
            };
            let scope = settings.map(|settings| {
                let account_group = ctx.account_group();
                let account_currency = ctx.account_currency();
                (account_group, account_currency, settings)
            });
            if let Some((account_group, ref account_currency, _)) = scope {
                deltas.account_group = account_group;
                deltas.account_currency = account_currency.clone();
                if let Some(trade) = request.last_trade {
                    match self.apply_trade_fill(
                        account_group,
                        account_currency,
                        request.account_id,
                        &underlying_asset,
                        &settlement_asset,
                        request.side,
                        trade,
                        request.reserved_amount_before,
                        remainder,
                        request.fee.as_ref(),
                        &request.lock,
                        &mut deltas,
                    ) {
                        Ok(()) => {}
                        Err(block) => account_blocks.push(block),
                    }
                } else if let Some(fee) = request.fee.as_ref() {
                    // A structured fee belongs to the execution report, not
                    // to its optional last trade. Fee-only corrections must
                    // reach balances and account PnL through the same
                    // accounting rules.
                    match self.apply_execution_fee(
                        account_group,
                        account_currency,
                        request.account_id,
                        &underlying_asset,
                        &settlement_asset,
                        fee,
                        &mut deltas,
                    ) {
                        Ok(()) => {}
                        Err(block) => account_blocks.push(block),
                    }
                }
            }

            if request.is_final
                && match remainder {
                    TradeAmount::Quantity(q) => !q.is_zero(),
                    TradeAmount::Volume(v) => !v.is_zero(),
                }
            {
                if let Err(block) = self.apply_cancel_release(
                    request.account_id,
                    &underlying_asset,
                    &settlement_asset,
                    request.side,
                    remainder,
                    &request.lock,
                    &mut deltas,
                ) {
                    account_blocks.push(block);
                }
            }

            self.credit_released_short_proceeds(
                request.account_id,
                &underlying_asset,
                &settlement_asset,
                &mut deltas,
                &mut account_blocks,
            );

            self.book_released_proceeds(
                request.account_id,
                &underlying_asset,
                &settlement_asset,
                &mut deltas,
            );
            if let Some((account_group, account_currency, settings)) = scope {
                let application = self.finalize_report_pnl(
                    request.account_id,
                    settings,
                    &deltas,
                    request
                        .last_trade
                        .is_some_and(|trade| !trade.quantity.is_zero())
                        || request
                            .fee
                            .as_ref()
                            .is_some_and(|fee| !fee.amount.is_zero()),
                );
                if let Some(outcome) = application.account_pnl {
                    account_pnls.push(outcome);
                }
                if let Some(block) = application.account_block {
                    account_blocks.push(block);
                }
                if account_blocks.is_empty() {
                    if let Some(block) = self.pnl_axis_block(
                        settings,
                        request.account_id,
                        account_group,
                        account_currency.as_ref(),
                        true,
                    ) {
                        account_blocks.push(block);
                    }
                }
            }
        };
        if request.last_trade.is_some()
            || request
                .fee
                .as_ref()
                .is_some_and(|fee| !fee.amount.is_zero())
        {
            self.settings
                .with_snapshot(|settings| apply(Some(settings)));
        } else {
            apply(None);
        }

        let group_id = self.group_id();
        let mut adjustments: Vec<AccountAdjustmentOutcome> = Vec::with_capacity(2);
        let underlying_changes = deltas.short_proceeds.remove(&underlying_asset);
        push_asset_outcome(
            &mut adjustments,
            group_id,
            underlying_asset.clone(),
            &deltas.underlying,
            underlying_changes,
        );
        let settlement_changes = deltas.short_proceeds.remove(&settlement_asset);
        push_asset_outcome(
            &mut adjustments,
            group_id,
            settlement_asset,
            &deltas.settlement,
            settlement_changes,
        );
        for (asset, delta) in deltas.other {
            let changes = deltas.short_proceeds.remove(&asset);
            push_asset_outcome(&mut adjustments, group_id, asset, &delta, changes);
        }

        if account_blocks.is_empty() && account_pnls.is_empty() && adjustments.is_empty() {
            None
        } else {
            Some(PostTradeResult {
                account_blocks,
                account_pnls,
                account_adjustments: adjustments,
            })
        }
    }
}

/// Returns the single price recorded under `group_id`, treating a missing or
/// duplicate entry as an account-blocking error.
///
/// Pre-trade records a price for every accepted order. Fills and cancels
/// require it on both sides to reconcile settlement `held` and base
/// `incoming` for buys, or settlement `incoming` (or `held` at a negative
/// price) for sells. A missing price blocks the account with
/// [`RejectCode::MissingRequiredField`].
pub(super) fn single_lock_price(
    policy: &str,
    lock: &PreTradeLock,
    group_id: PolicyGroupId,
    purpose: &str,
) -> Result<Price, AccountBlock> {
    match optional_lock_price(policy, lock, group_id, purpose)? {
        Some(price) => Ok(price),
        None => Err(AccountBlock::new(
            policy,
            RejectCode::MissingRequiredField,
            format!("pre-trade lock has no price for {purpose}"),
            format!("group {}", group_id.value()),
        )),
    }
}

/// Returns the price recorded under `group_id`, if any. `None` means no price
/// was stored (a leg that reserved no settlement); a duplicate entry is an
/// account-blocking misconfiguration (two policies sharing a `group_id`).
pub(super) fn optional_lock_price(
    policy: &str,
    lock: &PreTradeLock,
    group_id: PolicyGroupId,
    purpose: &str,
) -> Result<Option<Price>, AccountBlock> {
    let mut iter = lock.prices_of(group_id);
    match (iter.next(), iter.next()) {
        (Some(p), None) => Ok(Some(p)),
        (None, _) => Ok(None),
        (Some(_), Some(_)) => Err(AccountBlock::new(
            policy,
            RejectCode::Other,
            format!(
                "pre-trade lock has multiple prices for {purpose}; \
                 two SpotFundsPolicies share a group_id"
            ),
            format!("group {}", group_id.value()),
        )),
    }
}

/// Returns `max(0, value)`: the non-negative portion of a signed outflow.
fn non_negative(value: PositionSize) -> PositionSize {
    value.max(PositionSize::ZERO)
}

/// Returns `min(requested, max(bucket, 0))`: the part of a non-negative
/// `requested` drain that a reservation bucket (`held` or `incoming`) covers.
///
/// Execution and the pre-trade hold rollback drain only the bucket's positive
/// part, so a fill, a release or a rollback never drives the bucket negative; a
/// negative bucket, written by an account adjustment, covers nothing and is
/// left as recorded.
pub(super) fn covered_part(requested: PositionSize, bucket: PositionSize) -> PositionSize {
    requested.min(non_negative(bucket))
}

/// Negates a position size.
fn neg(value: PositionSize) -> PositionSize {
    -value
}

fn trade_price_with_factor(price: Price, factor: Decimal) -> Result<Price, PnlHaltReason> {
    price
        .to_decimal()
        .checked_mul(factor)
        .map(Price::new)
        .ok_or(PnlHaltReason::ArithmeticOverflow)
}

/// Attaches the first proceeds currency to a touched leg's outcome and
/// publishes all other changes as separate entries for the same asset.
fn push_asset_outcome(
    adjustments: &mut Vec<AccountAdjustmentOutcome>,
    group_id: PolicyGroupId,
    asset: Asset,
    leg: &LegDelta,
    changes: Option<Vec<ShortProceedsChange>>,
) {
    let mut changes = changes
        .into_iter()
        .flatten()
        .filter(|change| !change.delta.is_zero())
        .map(short_proceeds_outcome);
    let first = changes.next();
    push_leg_outcome(adjustments, group_id, asset.clone(), leg, first);
    for outcome in changes {
        adjustments.push(AccountAdjustmentOutcome {
            policy_group_id: group_id,
            entry: AccountOutcomeEntry {
                asset: asset.clone(),
                balance: None,
                held: None,
                incoming: None,
                realized_pnl: None,
                average_entry_price: None,
                short_proceeds: Some(outcome),
            },
        });
    }
}

/// Appends a per-asset outcome entry for a leg, omitting zero-delta fields and
/// the entry entirely when the leg was never touched.
///
/// Each asset publishes its own realized PnL and final average, including
/// settlement, fee and released-proceeds movements.
fn push_leg_outcome(
    adjustments: &mut Vec<AccountAdjustmentOutcome>,
    group_id: PolicyGroupId,
    asset: Asset,
    leg: &LegDelta,
    short_proceeds: Option<ShortProceedsOutcome>,
) {
    if let Some(h) = leg.final_holdings {
        let average_entry_price = if leg.position_touched {
            h.avg_entry_price()
        } else {
            None
        };
        let realized_pnl = match leg.pnl_outcome {
            Some(Err(reason)) => Some(Err(reason)),
            Some(Ok(mut amount)) => {
                if let Some(absolute) = h.realized_pnl() {
                    amount.absolute = absolute;
                }
                Some(Ok(amount))
            }
            None => None,
        };
        let balance = nonzero_outcome(leg.balance_delta, h.available());
        let held = nonzero_outcome(leg.held_delta, h.held());
        let incoming = nonzero_outcome(leg.incoming_delta, h.incoming());
        if balance.is_none()
            && held.is_none()
            && incoming.is_none()
            && realized_pnl.is_none()
            && average_entry_price.is_none()
            && short_proceeds.is_none()
        {
            return;
        }
        adjustments.push(AccountAdjustmentOutcome {
            policy_group_id: group_id,
            entry: AccountOutcomeEntry {
                asset,
                balance,
                held,
                incoming,
                realized_pnl,
                average_entry_price,
                short_proceeds,
            },
        });
    }
}

pub(super) fn short_proceeds_outcome(change: ShortProceedsChange) -> ShortProceedsOutcome {
    ShortProceedsOutcome {
        cost_basis: if change.absolute.is_zero() {
            None
        } else {
            change.cost
        },
        currency: change.currency,
        amount: OutcomeAmount {
            delta: change.delta,
            absolute: change.absolute,
        },
    }
}
fn nonzero_outcome(delta: PositionSize, absolute: PositionSize) -> Option<OutcomeAmount> {
    if delta.is_zero() {
        None
    } else {
        Some(OutcomeAmount { delta, absolute })
    }
}

#[cfg(test)]
#[path = "tests/movement_accounting.rs"]
mod movement_accounting_tests;
