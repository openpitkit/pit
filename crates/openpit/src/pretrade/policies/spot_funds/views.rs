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

//! View structs that flatten policy inputs into compact, locally-named bundles
//! so the per-stage helpers do not have to thread trait-object accessors.

use crate::core::instrument::Instrument;
use crate::core::{PnlHaltReason, PnlOutcome, PnlState};
use crate::param::{
    AccountGroupId, AccountId, AdjustmentAmount, Asset, MonetaryAmount, Pnl, PositionSize, Price,
    Side, Trade, TradeAmount,
};
use crate::pretrade::holdings::Holdings;
use crate::pretrade::PreTradeLock;

/// Money without a stated basis is worth one, including after a lost trade.
pub(super) fn account_currency_basis(holdings: Holdings, account_currency: bool) -> Holdings {
    if account_currency && holdings.avg_entry_price().is_none() {
        holdings.with_avg_entry_price(Some(Price::new(rust_decimal::Decimal::ONE)))
    } else {
        holdings
    }
}

/// Identifies which side of an instrument an asset leg settles.
///
/// A spot order touches at most two legs: the underlying it delivers or
/// receives, and the settlement cash it pays or receives. Reservation,
/// fill and cancel are computed independently per leg with the same signed
/// arithmetic, so the side only selects the asset and the per-unit outflow
/// sign.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LegKind {
    /// The instrument's underlying asset (delivered on buy fills, received on
    /// sell fills, sign convention `+1` outflow per unit when given away).
    Underlying,
    /// The instrument's settlement asset (cash paid or received).
    Settlement,
}

/// View over an order required for pre-trade reservation.
pub(super) struct OrderRequestView<'i> {
    pub(super) instrument: &'i Instrument,
    pub(super) account_id: AccountId,
    pub(super) side: Side,
    pub(super) trade_amount: TradeAmount,
    pub(super) price: Option<Price>,
    /// The caller asserts that Spot Funds already holds this order's funds.
    pub(super) already_held: bool,
}

/// View over an account adjustment payload, with every field already read.
pub(super) struct AdjustmentRequestView {
    pub(super) asset: Asset,
    pub(super) balance: Option<AdjustmentAmount>,
    pub(super) balance_average_entry_price: Option<Price>,
    pub(super) balance_realized_pnl: Option<PnlState>,
    pub(super) balance_lower: Option<PositionSize>,
    pub(super) balance_upper: Option<PositionSize>,
    pub(super) held: Option<AdjustmentAmount>,
    pub(super) held_lower: Option<PositionSize>,
    pub(super) held_upper: Option<PositionSize>,
    pub(super) incoming: Option<AdjustmentAmount>,
    pub(super) incoming_lower: Option<PositionSize>,
    pub(super) incoming_upper: Option<PositionSize>,
    pub(super) short_proceeds: Option<crate::core::AccountAdjustmentShortProceeds>,
}

/// View over an execution report required for post-trade settlement.
pub(super) struct ExecutionRequestView<'i> {
    pub(super) instrument: &'i Instrument,
    pub(super) account_id: AccountId,
    pub(super) side: Side,
    pub(super) last_trade: Option<Trade>,
    pub(super) fee: Option<MonetaryAmount>,
    pub(super) reserved_amount_before: TradeAmount,
    pub(super) is_final: bool,
    pub(super) lock: PreTradeLock,
}

/// Per-asset accumulator for the `held`, `balance`, and realized-PnL changes
/// produced by an execution report.
///
/// A single asset can be touched by both the fill and the cancel phase (and,
/// for a two-leg order, by both legs), so the deltas accumulate additively and
/// the snapshot tracks the most recent post-mutation `Holdings`.
/// `final_holdings` is `None` until the asset has been touched at least once.
/// `pnl_outcome` carries this asset's report delta and the slot's PnL after
/// its last operation, or the report's folded halt reason. Settlement, fee and
/// proceeds movements also publish position accounting. `position_touched`
/// records whether a trade or movement engaged the position. `incoming_delta`
/// accumulates the acquiring leg's projected inflow consumed on fills or
/// released on cancels (negative as it drains toward zero).
#[derive(Clone, Copy)]
pub(super) struct LegDelta {
    pub(super) held_delta: PositionSize,
    pub(super) balance_delta: PositionSize,
    pub(super) incoming_delta: PositionSize,
    pub(super) pnl_outcome: Option<PnlOutcome>,
    pub(super) position_touched: bool,
    pub(super) final_holdings: Option<Holdings>,
    // Last position operation, independent of quantity-only reserve releases.
    pub(super) position_left: Option<Holdings>,
    pub(super) movement: Option<MovementAccumulation>,
    pub(super) account_pnl: Result<Option<Pnl>, PnlHaltReason>,
}

#[derive(Clone, Copy)]
pub(super) struct MovementAccumulation {
    // Net movement's origin, including this report's fee expense.
    pub(super) before: Holdings,
    // Last position state written here; detects intervening writes.
    pub(super) left: Holdings,
    // Earlier published result, restored before each recomputation.
    pub(super) prior_outcome: Option<PnlOutcome>,
    pub(super) contribution: Result<Option<Pnl>, PnlHaltReason>,
    pub(super) open_account_currency: bool,
}

impl LegDelta {
    fn new() -> Self {
        Self {
            held_delta: PositionSize::ZERO,
            balance_delta: PositionSize::ZERO,
            incoming_delta: PositionSize::ZERO,
            pnl_outcome: None,
            position_touched: false,
            final_holdings: None,
            position_left: None,
            movement: None,
            account_pnl: Ok(None),
        }
    }
}

/// Accumulator carried across an execution report's two settlement legs.
///
/// Each leg (underlying, settlement) reconciles its flows: a fill consumes
/// the reserved `held` and credits/debits `balance` in the signed flow
/// direction; a cancel releases the unfilled reserved remainder. The two legs
/// share the underlying accumulator when they move the same asset. The
/// per-asset accumulators feed the final
/// [`crate::core::AccountAdjustmentOutcome`]
/// entries. `other` collects the assets outside the instrument that the report
/// moves: a fee currency, or a currency of short-sale proceeds a cover
/// releases. `short_proceeds` collects the changes of the proceeds held for the
/// shorted assets, one entry per currency. `pending` holds credits separately
/// from the published net changes.
pub(super) struct FillCancelDeltas {
    pub(super) underlying: LegDelta,
    pub(super) settlement: LegDelta,
    pub(super) other: std::collections::BTreeMap<Asset, LegDelta>,
    pub(super) short_proceeds:
        std::collections::BTreeMap<Asset, Vec<super::short_proceeds::ShortProceedsChange>>,
    pub(super) released: Vec<super::short_proceeds::ReleasedProceeds>,
    pub(super) pending: std::collections::BTreeMap<Asset, PositionSize>,
    pub(super) account_currency: Option<Asset>,
    pub(super) account_group: Option<AccountGroupId>,
    own_asset: bool,
}

impl FillCancelDeltas {
    pub(super) fn new(instrument: &Instrument) -> Self {
        Self {
            underlying: LegDelta::new(),
            settlement: LegDelta::new(),
            other: std::collections::BTreeMap::new(),
            short_proceeds: std::collections::BTreeMap::new(),
            released: Vec::new(),
            pending: std::collections::BTreeMap::new(),
            account_currency: None,
            account_group: None,
            own_asset: instrument.underlying_asset() == instrument.settlement_asset(),
        }
    }

    pub(super) fn leg_mut(&mut self, kind: LegKind) -> &mut LegDelta {
        match kind {
            LegKind::Underlying => &mut self.underlying,
            LegKind::Settlement if self.own_asset => &mut self.underlying,
            LegKind::Settlement => &mut self.settlement,
        }
    }

    /// The accumulator of `asset`: an instrument leg, or an entry of `other`.
    pub(super) fn asset_leg_mut(
        &mut self,
        asset: &Asset,
        underlying_asset: &Asset,
        settlement_asset: &Asset,
    ) -> &mut LegDelta {
        if asset == underlying_asset {
            return &mut self.underlying;
        }
        if asset == settlement_asset {
            return &mut self.settlement;
        }
        self.other
            .entry(asset.clone())
            .or_insert_with(LegDelta::new)
    }
}
