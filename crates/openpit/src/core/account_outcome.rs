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

use crate::core::PolicyGroupId;
use crate::param::{AccountId, Asset, Pnl, PositionSize, Price};
use crate::pretrade::AccountBlock;

/// A delta/absolute pair for one position field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutcomeAmount {
    /// Signed change applied by this operation relative to the field value at
    /// operation start.
    ///
    /// This is the authoritative value for position bookkeeping. Apply each
    /// operation's `delta` sequentially to an external position store to
    /// maintain consistency regardless of operation ordering or concurrency.
    pub delta: PositionSize,
    /// Field value at the moment the policy returned, **before** deferred
    /// commit.
    ///
    /// This snapshot is taken under the policy's internal lock, but it may be
    /// superseded by the time the caller reads it - a concurrent operation on
    /// another thread can change the slot between the policy write and the
    /// caller's read. Use `delta` as the source of truth for position
    /// bookkeeping; treat `absolute` as a convenience hint only.
    pub absolute: PositionSize,
}

/// A delta/absolute pair for a realized PnL field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PnlOutcomeAmount {
    /// Signed PnL change applied by this operation.
    pub delta: Pnl,
    /// Cumulative realized PnL after this operation.
    pub absolute: Pnl,
}

/// Result of one realized-PnL calculation.
///
/// The value is authoritative only when the result is `Ok`. An `Err` explains
/// why the calculation halted for the current operation.
pub type PnlOutcome = Result<PnlOutcomeAmount, PnlHaltReason>;

/// Current state of a realized-PnL accumulator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PnlState {
    /// Authoritative accumulated PnL value.
    Value(Pnl),
    /// Calculation is stopped until an explicit numeric correction re-arms it.
    /// A halted correction keeps it halted and replaces the stored reason.
    /// For a non-zero balance without an average, `MissingCostBasis` in an
    /// adjustment means movements book no realized PnL. The halted position
    /// still counts on the unrealized and total PnL axes. Any other reason
    /// marks a lost position basis; reducing it halts account PnL.
    /// A lost basis keeps the position halted on the unrealized and total
    /// PnL axes until an average is supplied or the position closes;
    /// numeric PnL alone does not remove it.
    /// An account-currency balance without an average is cash worth one for
    /// its own trades, for movements and on the unrealized axes, including
    /// when its basis was lost. Its halted position PnL halts only the
    /// position total.
    Halted(PnlHaltReason),
}

/// Account-level realized PnL outcome for one account ledger.
///
/// SpotFunds sums the report's own trade, fee and net asset movements into
/// at most one account outcome. An opening trade can emit one when its payment
/// reduces a position in the settlement asset.
/// An own trade of the account currency emits one as well and halts
/// the account line when its price cannot be quoted.
/// Without a contribution or halt, the account line is omitted.
///
/// SpotFunds emits a halted outcome only for the operation that transitions
/// the ledger to halted. Later operations omit the unchanged halt until an
/// explicit account-PnL correction re-arms the ledger.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountPnlOutcome {
    /// Account PnL, or the reason why it is unavailable.
    pub result: PnlOutcome,
    /// Account that owns the realized-PnL ledger.
    pub account_id: AccountId,
    /// Policy-group tag of the policy that produced this outcome.
    pub policy_group_id: PolicyGroupId,
}

/// Reason why a realized-PnL calculation halted.
///
/// When one operation encounters multiple failures, SpotFunds selects one
/// reason in this priority order:
///
/// 1. [`ArithmeticOverflow`](Self::ArithmeticOverflow)
/// 2. [`MissingAccountCurrency`](Self::MissingAccountCurrency)
/// 3. [`MissingFx`](Self::MissingFx)
/// 4. [`MissingCostBasis`](Self::MissingCostBasis)
/// 5. [`MissingInitialPnl`](Self::MissingInitialPnl)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PnlHaltReason {
    /// A required FX quote was unavailable.
    MissingFx,
    /// The current account currency was unavailable.
    MissingAccountCurrency,
    /// A non-flat position had no initial realized-PnL value.
    MissingInitialPnl,
    /// A position realization required an unavailable average cost basis.
    MissingCostBasis,
    /// Exact PnL arithmetic exceeded the supported decimal range.
    ArithmeticOverflow,
}

/// Raw outcome data produced by a policy for one asset.
///
/// Policies return `Vec<AccountOutcomeEntry>` without group information;
/// the engine attaches the policy's [`PolicyGroupId`] when assembling the final
/// [`AccountAdjustmentBatchResult`] (for batch hooks) or
/// [`crate::pretrade::PreTradeReservation::account_adjustments`] (for regular
/// pre-trade) or
/// [`crate::pretrade::DropCopyOperation::account_adjustments`] (for
/// an applied drop-copy operation).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountOutcomeEntry {
    /// Asset this outcome refers to.
    pub asset: Asset,
    /// Settled balance/position outcome; see [`OutcomeAmount`].
    pub balance: Option<OutcomeAmount>,
    /// Held (reserved) amount outcome; see [`OutcomeAmount`].
    ///
    /// Covers both working-order reservations and outgoing T+N settlements.
    pub held: Option<OutcomeAmount>,
    /// Incoming (pending inflow) amount outcome; see [`OutcomeAmount`].
    ///
    /// Covers both working-order expected fills and incoming T+N settlements.
    pub incoming: Option<OutcomeAmount>,
    /// Position realized-PnL result, denominated in the account currency.
    ///
    /// `delta` is the PnL change booked by this operation; `absolute` is the
    /// cumulative account-currency realized PnL for the `(account, asset)`
    /// holdings slot. Underlying-leg fills book `delta` as the realized PnL
    /// they produce; an asset-scoped balance adjustment can force-set the
    /// supplied account-currency value. `Err` reports
    /// the halt reason for the operation that first failed; later operations
    /// omit the value entirely while the position remains halted. It is `None`
    /// for reservations, cancels, opening, same-direction,
    /// and zero-quantity fills without a non-zero fee, and non-PnL adjustments.
    /// A realizing fill with an exact-zero contribution still reports an
    /// authoritative zero. A non-zero fee is an economic contribution to this
    /// line regardless of the reported quantity, so it produces an entry for
    /// the report's underlying asset even when the account never held it. An
    /// asset-scoped balance adjustment is required to re-arm a halted slot.
    /// An own trade of the account currency reports its result at once, also
    /// when it opens or adds.
    /// Settlement, fee and released-proceeds entries also publish their asset's
    /// realized PnL when its net movement realizes a position.
    pub realized_pnl: Option<PnlOutcome>,
    /// Absolute account-currency average entry price of the current net
    /// position for this `(account, asset)` holdings slot, or `None` when the
    /// position is flat, the average is absent, or the operation does not carry
    /// an average (e.g. reservations or cancels).
    /// The underlying asset identifies one holdings slot even when
    /// it is traded against multiple quote currencies. A missing input that
    /// prevents only position-PnL calculation is reported through
    /// [`Self::realized_pnl`] and does not halt account PnL; later operations
    /// omit the unchanged position halt until an explicit force-set re-arms it.
    /// Settlement, fee and released-proceeds entries carry the slot's final
    /// average when their movement touches position accounting.
    /// A trade or movement of this asset also publishes an average retained
    /// after a halt.
    /// A fee expense alone publishes no average.
    /// An adjustment that sets the balance, held, the average or the PnL
    /// publishes the resulting average; absent there means the position has
    /// none.
    pub average_entry_price: Option<Price>,
    /// Change of the short-sale proceeds held for this asset's open short in
    /// one currency, or `None` when the operation neither set nor changed them.
    ///
    /// Proceeds in another asset from the part of a sale that takes the
    /// position below zero are held apart from free funds and released to them,
    /// in proportion to the covered quantity, when a buy or a settlement inflow
    /// of an instrument with distinct assets covers the short. Any other inflow
    /// of an execution report, including an own-asset trade, releases all of
    /// them when it closes the short. The entry belongs to the shorted asset,
    /// including settlement, fee and released-proceeds currencies. When one
    /// operation changes the proceeds in several currencies, the first currency
    /// in currency order is reported on this entry and each further currency on
    /// an additional entry for the same asset that carries only this field.
    pub short_proceeds: Option<ShortProceedsOutcome>,
}

/// Short-sale proceeds of one asset's open short in one currency.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShortProceedsOutcome {
    /// Cost in account currency of the amount held after this operation.
    /// Absent when unknown or empty. Store it with the proceeds: without it, a
    /// cover after a restart halts account P&L, unless the proceeds are in
    /// account currency.
    pub cost_basis: Option<crate::param::CashFlow>,

    /// Currency the proceeds are held in: the settlement asset of the sales
    /// that produced them.
    pub currency: Asset,
    /// Change of the held proceeds and their amount after the operation; see
    /// [`OutcomeAmount`].
    pub amount: OutcomeAmount,
}

/// Account position outcome with the group tag of the business entity that
/// produced it.
///
/// The engine wraps each [`AccountOutcomeEntry`] returned by a policy with
/// that business entity's [`PolicyGroupId`] before appending it to the result
/// list. Business entities sharing a group tag produce adjacent entries with
/// the same `policy_group_id`, in business entity registration order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountAdjustmentOutcome {
    /// Policy-group tag of the policy that produced this outcome.
    pub policy_group_id: PolicyGroupId,
    /// Account adjustment outcome entry.
    pub entry: AccountOutcomeEntry,
}

/// Outcome of a successful [`crate::Engine::apply_account_adjustment`] batch.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AccountAdjustmentBatchResult {
    /// Flat list of per-policy outcomes in policy registration order.
    ///
    /// A single asset may appear more than once. Policies that report nothing
    /// contribute no entries.
    pub outcomes: Vec<AccountAdjustmentOutcome>,
    /// Account blocks reported by policies after the batch was accepted.
    ///
    /// The engine records each entry for the adjusted account before returning
    /// this result. The first recorded cause remains the account's stored
    /// blocking reason.
    pub account_blocks: Vec<AccountBlock>,
}

impl IntoIterator for AccountAdjustmentBatchResult {
    type Item = AccountAdjustmentOutcome;
    type IntoIter = std::vec::IntoIter<AccountAdjustmentOutcome>;

    fn into_iter(self) -> Self::IntoIter {
        self.outcomes.into_iter()
    }
}

impl<'a> IntoIterator for &'a AccountAdjustmentBatchResult {
    type Item = &'a AccountAdjustmentOutcome;
    type IntoIter = std::slice::Iter<'a, AccountAdjustmentOutcome>;

    fn into_iter(self) -> Self::IntoIter {
        self.outcomes.iter()
    }
}
