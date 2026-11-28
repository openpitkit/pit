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

//! Pre-trade reservation path for [`SpotFundsPolicy`].

use crate::core::account_outcome::OutcomeAmount;
use crate::core::instrument::Instrument;
use crate::core::sync_mode::SyncMode;
use crate::core::{
    AccountControl, AccountOutcomeEntry, HasInstrument, HasOrderPrice, HasSide, HasTradeAmount,
};
use crate::marketdata::{AccountInfo, MarketDataSync};
use crate::pretrade::RuleMode;

use super::market_data::SpotFundsPriceError;
use super::{SpotFundsLimitMode, SpotFundsSettings};
use crate::param::{AccountId, Asset, PositionSize, Price, Quantity, Side, TradeAmount};
use crate::pretrade::holdings::{HoldError, Holdings};
use crate::pretrade::policy::missing_required_field_reject;
use crate::pretrade::{
    PolicyPreTradeResult, PreTradeContext, Reject, RejectCode, RejectScope, Rejects,
};
use crate::storage::ConfigCell;
use crate::Mutations;

use super::rejects::{
    arithmetic_overflow_reject, collect_review_mark, insufficient_funds_reject,
    order_value_calculation_failed_reject, short_cover_taken_reject,
    short_sale_with_negative_funds_reject,
};
use super::short_proceeds::uncovered_short;
use super::views::OrderRequestView;
use super::SpotFundsPolicy;

impl<Sync, MarketDataSyncMode> SpotFundsPolicy<Sync, MarketDataSyncMode>
where
    Sync: SyncMode,
    Sync::StorageLockingPolicyFactory: crate::storage::LockingPolicyFactory,
    MarketDataSyncMode: MarketDataSync,
{
    pub(super) fn reject_halted_account_pnl(
        &self,
        ctx: &PreTradeContext<<Sync as SyncMode>::StorageLockingPolicyFactory>,
        settings: &SpotFundsSettings,
        account_id: AccountId,
        account_group_id: Option<crate::param::AccountGroupId>,
    ) -> Result<Vec<Reject>, Rejects> {
        let mut marks = Vec::new();
        // Avoid currency resolution only; this guard decides nothing else.
        if settings
            .pnl_barriers()
            .barriers_for(account_id, account_group_id, None)
            .next()
            .is_none()
            && super::SpotFundsPnlBoundsAxis::ALL.into_iter().all(|axis| {
                settings
                    .pnl_axis_barriers(axis)
                    .barriers_for(account_id, account_group_id, None)
                    .next()
                    .is_none()
            })
        {
            return Ok(marks);
        }
        let account_currency = ctx.account_currency();
        let mut realized_state = None;
        for (mode, barrier) in settings.pnl_barriers().barriers_for(
            account_id,
            account_group_id,
            account_currency.as_ref(),
        ) {
            let state = *realized_state.get_or_insert_with(|| self.account_pnl_state(account_id));
            if let Some(block) = super::rejects::account_pnl_block_for_state(
                account_currency.as_ref(),
                state,
                mode,
                barrier,
                None,
                Some(&mut marks),
            ) {
                return Err(Reject::from(block).into());
            }
        }
        let barriers = super::SpotFundsPnlBoundsAxis::ALL.map(|axis| {
            settings
                .pnl_axis_barriers(axis)
                .barriers_for(account_id, account_group_id, account_currency.as_ref())
                .collect::<Vec<_>>()
        });
        if let Some(block) = self.pnl_axis_block_for_barriers(
            barriers,
            account_id,
            account_group_id,
            account_currency.as_ref(),
            false,
            Some(&mut marks),
        ) {
            return Err(Reject::from(block).into());
        }
        Ok(marks)
    }

    /// Returns a [`Reject`] appropriate for the given [`SpotFundsPriceError`].
    pub(super) fn reject_from_price_err(err: SpotFundsPriceError) -> Reject {
        match err {
            SpotFundsPriceError::QuoteUnavailable => Reject::new(
                Self::NAME,
                RejectScope::Order,
                RejectCode::MarkPriceUnavailable,
                "mark price unavailable",
                "",
            ),
            SpotFundsPriceError::CalculationFailed => Reject::new(
                Self::NAME,
                RejectScope::Order,
                RejectCode::OrderValueCalculationFailed,
                "price calculation failed",
                "",
            ),
        }
    }

    /// Returns the market-orders-unsupported reject.
    pub(super) fn reject_market_orders_unsupported() -> Reject {
        Reject::new(
            Self::NAME,
            RejectScope::Order,
            RejectCode::UnsupportedOrderType,
            "market orders not supported",
            "",
        )
    }

    /// Resolves the effective buy price for a market order.
    ///
    /// The instrument is resolved and the quote fetched through the
    /// market-data service handle, then the slippage cascade is applied from
    /// the scope's settings snapshot - allocation-free and
    /// without acquiring a per-order lock.
    ///
    /// `account_id` and `account_info` select the per-account / per-group /
    /// default quote and the TTL cascade tier (widest [`QuoteResolution`]).
    ///
    /// [`QuoteResolution`]: crate::marketdata::QuoteResolution
    pub(super) fn compute_buy_with_md(
        &self,
        settings: &SpotFundsSettings,
        instrument: &Instrument,
        account_id: AccountId,
        account_info: &impl AccountInfo,
    ) -> Result<Price, Reject> {
        let bundle = self
            .market_orders
            .as_ref()
            .ok_or_else(Self::reject_market_orders_unsupported)?;
        let instrument_id = bundle
            .resolve(instrument)
            .ok_or_else(|| Self::reject_from_price_err(SpotFundsPriceError::QuoteUnavailable))?;
        let quote = bundle
            .quote(instrument_id, account_id, account_info)
            .ok_or_else(|| Self::reject_from_price_err(SpotFundsPriceError::QuoteUnavailable))?;
        settings
            .effective_buy_price(&quote, instrument_id, account_id, account_info)
            .map_err(Self::reject_from_price_err)
    }

    /// Resolves the effective sell price for a market order.
    ///
    /// The instrument is resolved and the quote fetched through the
    /// market-data service handle, then the slippage cascade is applied from
    /// the scope's settings snapshot - allocation-free and
    /// without acquiring a per-order lock.
    ///
    /// `account_id` and `account_info` select the per-account / per-group /
    /// default quote and the TTL cascade tier (widest [`QuoteResolution`]).
    ///
    /// [`QuoteResolution`]: crate::marketdata::QuoteResolution
    pub(super) fn compute_sell_with_md(
        &self,
        settings: &SpotFundsSettings,
        instrument: &Instrument,
        account_id: AccountId,
        account_info: &impl AccountInfo,
    ) -> Result<Price, Reject> {
        let bundle = self
            .market_orders
            .as_ref()
            .ok_or_else(Self::reject_market_orders_unsupported)?;
        let instrument_id = bundle
            .resolve(instrument)
            .ok_or_else(|| Self::reject_from_price_err(SpotFundsPriceError::QuoteUnavailable))?;
        let quote = bundle
            .quote(instrument_id, account_id, account_info)
            .ok_or_else(|| Self::reject_from_price_err(SpotFundsPriceError::QuoteUnavailable))?;
        settings
            .effective_sell_price(&quote, instrument_id, account_id, account_info)
            .map_err(Self::reject_from_price_err)
    }

    pub(super) fn read_order_request<'i, Order>(
        &self,
        ctx: &PreTradeContext<<Sync as SyncMode>::StorageLockingPolicyFactory>,
        order: &'i Order,
    ) -> Result<OrderRequestView<'i>, Rejects>
    where
        Order: HasInstrument + HasSide + HasTradeAmount + HasOrderPrice,
    {
        let instrument = order
            .instrument()
            .map_err(|e| Rejects::from(missing_required_field_reject(self, "instrument", &e)))?;
        let account_id = ctx
            .account_id()
            .map_err(|e| Rejects::from(missing_required_field_reject(self, "account ID", &e)))?;
        let side = order
            .side()
            .map_err(|e| Rejects::from(missing_required_field_reject(self, "side", &e)))?;
        let trade_amount = order
            .trade_amount()
            .map_err(|e| Rejects::from(missing_required_field_reject(self, "trade amount", &e)))?;
        let price = order
            .price()
            .map_err(|e| Rejects::from(missing_required_field_reject(self, "price", &e)))?;
        let already_held = ctx
            .already_held()
            .map_err(|e| Rejects::from(missing_required_field_reject(self, "already held", &e)))?;
        Ok(OrderRequestView {
            instrument,
            account_id,
            side,
            trade_amount,
            price,
            already_held,
        })
    }

    /// Computes the two signed settlement legs reserved for an order.
    ///
    /// A spot order owes, per asset, the net outflow it would incur:
    /// `max(0, amount_owed)`. The underlying leg is owed only when giving the
    /// asset away (sells); the settlement leg is owed only when net cash flows
    /// out. A negative price is fully legitimate and never rejected: it merely
    /// flips which legs carry a positive reservation. A zero price is equally
    /// valid for a Quantity order; for a Volume one the quantity `v / 0` is
    /// undefined, so the answer depends on the caller. Pre-trade admission
    /// rejects it with [`RejectCode::OrderValueCalculationFailed`], while drop
    /// copy records what the venue already did and sizes an empty leg instead:
    /// no base inflow projection for a buy, zero quantity for a sell.
    ///
    /// - `Buy`:  underlying owed `0`; settlement owed `max(0, p*q)`.
    /// - `Sell`: underlying owed `q`; settlement owed `max(0, -p*q)`.
    ///
    /// In parallel with the `held` outflow legs the order projects the
    /// acquiring leg's expected inflow into `incoming` (purely informational,
    /// never gating): a buy projects `base_incoming = q` base units, a priced
    /// sell projects `settlement_incoming = max(0, p*q)` quote proceeds.
    ///
    /// The returned [`ReservationLegs::lock_price`] is the effective settlement
    /// price the execution path must persist to reconcile the settlement `held`
    /// or `incoming` later. It is always `Some`: every accepted order resolves
    /// a price (buys and sells alike), so a dropped lock on a later fill/cancel
    /// is always caught as an account block. A Quantity sell with no order
    /// price and no market-data price is unpriceable and rejected here with
    /// [`RejectCode::MarkPriceUnavailable`], never accepted without a lock.
    pub(super) fn compute_reservation_legs(
        &self,
        request: &OrderRequestView<'_>,
        account_info: &impl AccountInfo,
        ctx: &PreTradeContext<<Sync as SyncMode>::StorageLockingPolicyFactory>,
        settings: &SpotFundsSettings,
    ) -> Result<ReservationLegs, Reject> {
        match request.side {
            Side::Buy => {
                let buy_price = match request.price {
                    Some(p) => p,
                    None => self.compute_buy_with_md(
                        settings,
                        request.instrument,
                        request.account_id,
                        account_info,
                    )?,
                };
                let (settlement_notional, base_incoming) = match request.trade_amount {
                    TradeAmount::Quantity(q) => {
                        let notional = buy_price
                            .calculate_position_size(q)
                            .map_err(|_| order_value_calculation_failed_reject(Self::NAME, ""))?;
                        (notional, q.to_position_size())
                    }
                    TradeAmount::Volume(v) => {
                        // A Volume buy spends `v` of settlement, carrying the
                        // price sign: positive price pays `v`, negative price
                        // receives it. The acquired base quantity is `v / |p|`,
                        // undefined at a zero price: admission rejects such an
                        // order, while drop copy may not refuse a historical
                        // event, so its base inflow projection stays empty.
                        let base_incoming = if buy_price.is_zero() {
                            if ctx.is_drop_copy() {
                                PositionSize::ZERO
                            } else {
                                return Err(order_value_calculation_failed_reject(
                                    Self::NAME,
                                    "price or volume could not be used to evaluate order quantity",
                                ));
                            }
                        } else {
                            let quantity = v.calculate_quantity(buy_price).map_err(|_| {
                                order_value_calculation_failed_reject(
                                    Self::NAME,
                                    "price or volume could not be used to evaluate order quantity",
                                )
                            })?;
                            quantity.to_position_size()
                        };
                        (signed_volume(v, buy_price), base_incoming)
                    }
                };
                Ok(ReservationLegs {
                    underlying: PositionSize::ZERO,
                    settlement: non_negative(settlement_notional),
                    base_incoming,
                    settlement_incoming: PositionSize::ZERO,
                    // Buys always persist the lock price so a missing lock on a
                    // later fill/cancel is treated as a reconciliation error.
                    lock_price: Some(buy_price),
                })
            }
            Side::Sell => {
                // Every accepted sell must resolve a price: a Quantity sell
                // uses its order price or the market-data bundle, rejecting as
                // unpriceable when neither is present (exactly like the buy
                // path); a Volume sell needs a price to size the quantity. This
                // guarantees a recorded lock price the settlement leg can
                // reconcile against later, and a missing lock on a later
                // fill/cancel is then a reconciliation error, not a valid
                // order.
                let sell_price = match request.price {
                    Some(p) => p,
                    None => self.compute_sell_with_md(
                        settings,
                        request.instrument,
                        request.account_id,
                        account_info,
                    )?,
                };
                let quantity = match request.trade_amount {
                    TradeAmount::Quantity(q) => q,
                    // Sizing a Volume sell needs `v / |p|`, undefined at a zero
                    // price: admission rejects such an order, while drop copy
                    // may not refuse a historical event, so the sell sizes
                    // nothing and still records the resolved price as its lock.
                    TradeAmount::Volume(v) => {
                        if sell_price.is_zero() {
                            if ctx.is_drop_copy() {
                                Quantity::ZERO
                            } else {
                                return Err(order_value_calculation_failed_reject(
                                    Self::NAME,
                                    "price or volume could not be used to evaluate order quantity",
                                ));
                            }
                        } else {
                            v.calculate_quantity(sell_price).map_err(|_| {
                                order_value_calculation_failed_reject(
                                    Self::NAME,
                                    "price or volume could not be used to evaluate order quantity",
                                )
                            })?
                        }
                    }
                };
                let notional = sell_price
                    .calculate_position_size(quantity)
                    .map_err(|_| order_value_calculation_failed_reject(Self::NAME, ""))?;
                // Settlement owed = max(0, -p*q): positive only when the sell
                // price is negative (paying to dispose of the asset). The
                // mirror projection settlement incoming = max(0, p*q) is the
                // expected proceeds, positive only for a non-negative price.
                // The two are mutually exclusive by the price sign.
                let settlement_owed = non_negative(neg(notional));
                let settlement_incoming = non_negative(notional);
                Ok(ReservationLegs {
                    underlying: quantity.to_position_size(),
                    settlement: settlement_owed,
                    base_incoming: PositionSize::ZERO,
                    settlement_incoming,
                    // Every accepted sell records its resolved price so the
                    // fill/cancel path can reconcile the settlement leg. A sell
                    // execution report arriving without this lock is a
                    // reconciliation error and blocks the account, symmetric to
                    // a buy.
                    lock_price: Some(sell_price),
                })
            }
        }
    }

    pub(super) fn perform_pre_trade_check_impl<Order>(
        &self,
        ctx: &PreTradeContext<<Sync as SyncMode>::StorageLockingPolicyFactory>,
        order: &Order,
        mutations: &mut Mutations,
    ) -> Result<Option<PolicyPreTradeResult>, Rejects>
    where
        Order: HasInstrument + HasSide + HasTradeAmount + HasOrderPrice,
        <<Sync as SyncMode>::StorageLockingPolicyFactory as crate::storage::LockingPolicyFactory>::Policy: 'static,
    {
        let request = self.read_order_request(ctx, order)?;
        self.settings.with_snapshot(|settings| {
            self.perform_pre_trade_request_impl(ctx, settings, request, mutations)
        })
    }

    fn perform_pre_trade_request_impl(
        &self,
        ctx: &PreTradeContext<<Sync as SyncMode>::StorageLockingPolicyFactory>,
        settings: &SpotFundsSettings,
        request: OrderRequestView<'_>,
        mutations: &mut Mutations,
    ) -> Result<Option<PolicyPreTradeResult>, Rejects>
    where
        <<Sync as SyncMode>::StorageLockingPolicyFactory as crate::storage::LockingPolicyFactory>::Policy: 'static,
    {
        let account_group = ctx.account_group();
        if ctx.is_drop_copy() && request.price.is_none() {
            return Err(Reject::new(
                Self::NAME,
                RejectScope::Order,
                RejectCode::MissingRequiredField,
                "limit price is required for drop-copy",
                "historical market orders cannot be valued at the current market price",
            )
            .into());
        }
        let pnl_rejects =
            self.reject_halted_account_pnl(ctx, settings, request.account_id, account_group);
        if ctx.is_drop_copy() {
            if let Err(rejects) = &pnl_rejects {
                if let Some(reject) = rejects
                    .iter()
                    .find(|reject| reject.scope == RejectScope::Account)
                {
                    ctx.record_drop_copy_account_block(
                        reject.account_block_with_code(RejectCode::AccountBlocked),
                    );
                }
            }
        }
        let mut marks = match pnl_rejects {
            Ok(marks) => marks,
            Err(_) if ctx.is_drop_copy() => Vec::new(),
            Err(rejects) => return Err(rejects),
        };

        if request.already_held {
            return self.check_reservation_dry_run(ctx, settings, request, marks);
        }

        let legs = self
            .compute_reservation_legs(&request, &account_group, ctx, settings)
            .map_err(Rejects::from)?;

        let underlying_asset = request.instrument.underlying_asset().clone();
        let settlement_asset = request.instrument.settlement_asset().clone();
        let mut steps =
            reservation_steps(&legs, &underlying_asset, &settlement_asset, request.side);

        // The funds limit mode resolves once per order along the
        // account-centric cascade (account -> account group -> global). From a
        // short `ReviewWithoutHold` leg on, nothing is written: that leg and
        // every later one go through `reserve_asset_dry_run`.
        let (modes, position_limits) =
            self.reservation_controls(settings, &request, &account_group, ctx, &steps)?;
        self.short_cover(&request, &legs, modes[0], None)?
            .apply(&mut steps);

        let mut outcome =
            PolicyPreTradeResult::with_capacity(2, legs.lock_price.is_some() as usize);

        // Each reserved asset is held independently and registers its own
        // delta-based rollback. If a later step's hold fails the engine rolls
        // back every mutation pushed so far (see the pre-trade pipeline),
        // undoing earlier steps, so partial reservations never escape. The step
        // order is shared with the dry-run twin so emission order cannot drift.
        let mut pure_path = false;
        let mut previous = None;
        let mut opens_short = false;
        for ((step, position_limit), limit_mode) in
            steps.into_iter().zip(position_limits).zip(modes)
        {
            if !pure_path {
                if let Some(current) = self.reserve_asset(
                    request.account_id,
                    &step,
                    limit_mode,
                    position_limit,
                    &mut opens_short,
                    ctx.account_control.clone(),
                    mutations,
                    &mut outcome,
                    &mut marks,
                )? {
                    pure_path = true;
                    previous = Some((step.asset.clone(), current));
                }
            }
            if pure_path {
                let current = previous
                    .as_ref()
                    .and_then(|(asset, holdings)| (asset == &step.asset).then_some(*holdings));
                let after = self.reserve_asset_dry_run(
                    request.account_id,
                    &step,
                    limit_mode,
                    position_limit,
                    &mut opens_short,
                    current,
                    &mut outcome,
                    &mut marks,
                )?;
                previous = after.map(|holdings| (step.asset, holdings));
            }
        }

        if let Some(p) = legs.lock_price {
            outcome.lock_prices.push(p);
        }

        if marks.is_empty() {
            Ok(Some(outcome))
        } else {
            Err(Rejects::new(marks).with_policy_result(outcome))
        }
    }

    /// Read-only twin of [`Self::perform_pre_trade_check_impl`] for dry-runs.
    ///
    /// Reuses [`Self::read_order_request`] and
    /// [`Self::compute_reservation_legs`], then computes the would-be holds
    /// according to the resolved limit mode, without writing them back.
    /// A temporary per-call view carries the first leg into the second when
    /// both legs touch the same account/asset key, matching the mutating path's
    /// ordered checks while leaving engine state untouched. It pushes nothing
    /// to storage and nothing to `mutations`.
    pub(super) fn perform_pre_trade_check_dry_run_impl<Order>(
        &self,
        ctx: &PreTradeContext<<Sync as SyncMode>::StorageLockingPolicyFactory>,
        order: &Order,
    ) -> Result<Option<PolicyPreTradeResult>, Rejects>
    where
        Order: HasInstrument + HasSide + HasTradeAmount + HasOrderPrice,
    {
        let request = self.read_order_request(ctx, order)?;
        self.settings.with_snapshot(|settings| {
            self.perform_pre_trade_request_dry_run_impl(ctx, settings, request)
        })
    }

    fn perform_pre_trade_request_dry_run_impl(
        &self,
        ctx: &PreTradeContext<<Sync as SyncMode>::StorageLockingPolicyFactory>,
        settings: &SpotFundsSettings,
        request: OrderRequestView<'_>,
    ) -> Result<Option<PolicyPreTradeResult>, Rejects> {
        let account_group = ctx.account_group();
        let marks =
            self.reject_halted_account_pnl(ctx, settings, request.account_id, account_group)?;

        self.check_reservation_dry_run(ctx, settings, request, marks)
    }

    fn check_reservation_dry_run(
        &self,
        ctx: &PreTradeContext<<Sync as SyncMode>::StorageLockingPolicyFactory>,
        settings: &SpotFundsSettings,
        request: OrderRequestView<'_>,
        mut marks: Vec<Reject>,
    ) -> Result<Option<PolicyPreTradeResult>, Rejects> {
        let account_group = ctx.account_group();
        let legs = self
            .compute_reservation_legs(&request, &account_group, ctx, settings)
            .map_err(Rejects::from)?;

        let underlying_asset = request.instrument.underlying_asset().clone();
        let settlement_asset = request.instrument.settlement_asset().clone();
        let mut steps =
            reservation_steps(&legs, &underlying_asset, &settlement_asset, request.side);

        let rebuild = |step: &ReservationStep, other: Option<&ReservationStep>| {
            if !request.already_held {
                return Ok(None);
            }
            let asset = &step.asset;
            let overflow = |details| {
                Rejects::from(arithmetic_overflow_reject(
                    Self::NAME,
                    RejectScope::Order,
                    details,
                ))
            };
            let (held, incoming) = match other {
                Some(other) => (
                    step.held.checked_add(other.held).map_err(|_| {
                        overflow(format!(
                            "pre-trade hold rebuild sum overflow: asset {asset}, held {} + {}",
                            step.held, other.held,
                        ))
                    })?,
                    step.incoming.checked_add(other.incoming).map_err(|_| {
                        overflow(format!(
                            "pre-trade hold rebuild sum overflow: asset {asset}, incoming {} + {}",
                            step.incoming, other.incoming,
                        ))
                    })?,
                ),
                None => (step.held, step.incoming),
            };
            if held.is_zero() && incoming.is_zero() {
                return Ok(None);
            }
            let current = self
                .holdings
                .get(&(request.account_id, step.asset.clone()))
                .unwrap_or_else(Holdings::zero);
            current
                .apply_delta_rollback(-held, held, incoming)
                .map(Some)
                .map_err(|_| {
                    overflow(format!(
                        "pre-trade hold rebuild rollback overflow: asset {asset}, \
                         held {held}, incoming {incoming}, slot {current:?}",
                    ))
                })
        };
        // Resolve the funds limit mode once, exactly as the mutating path does,
        // so a track-only dry-run mirrors a track-only reservation byte for
        // byte.
        let (modes, position_limits) =
            self.reservation_controls(settings, &request, &account_group, ctx, &steps)?;
        // The cover of a buy is judged against the underlying slot without
        // this order's own projection, as the mutating path saw it. A buy's
        // underlying is its second step.
        let underlying_before = match request.side {
            Side::Buy => rebuild(&steps[1], None)?,
            Side::Sell => None,
        };
        self.short_cover(&request, &legs, modes[0], underlying_before)?
            .apply(&mut steps);

        let mut outcome =
            PolicyPreTradeResult::with_capacity(2, legs.lock_price.is_some() as usize);

        // Same ordered steps as the mutating path. When both steps touch the
        // same asset (synthetic base == settlement), the first step's would-be
        // holdings are threaded into the second so it observes the first step's
        // held and incoming, matching the mutating path byte-for-byte.
        let [first, second] = steps;
        let [first_position_limit, second_position_limit] = position_limits;
        let mut opens_short = false;
        // A shared slot must have both legs undone before either check runs.
        let first_current = rebuild(&first, (first.asset == second.asset).then_some(&second))?;
        let first_after = self.reserve_asset_dry_run(
            request.account_id,
            &first,
            modes[0],
            first_position_limit,
            &mut opens_short,
            first_current,
            &mut outcome,
            &mut marks,
        )?;
        let second_current = if first.asset == second.asset {
            first_after
        } else {
            rebuild(&second, None)?
        };
        self.reserve_asset_dry_run(
            request.account_id,
            &second,
            modes[1],
            second_position_limit,
            &mut opens_short,
            second_current,
            &mut outcome,
            &mut marks,
        )?;

        if request.already_held {
            return if marks.is_empty() {
                Ok(None)
            } else {
                Err(Rejects::new(marks))
            };
        }
        if let Some(p) = legs.lock_price {
            outcome.lock_prices.push(p);
        }

        if marks.is_empty() {
            Ok(Some(outcome))
        } else {
            Err(Rejects::new(marks).with_policy_result(outcome))
        }
    }

    /// The part of a buy that covers the account's open short in its
    /// underlying.
    ///
    /// `funds_mode` is the settlement step's funds limit mode: track-only
    /// holds without a gate, so it needs no cover. `underlying_before` is the
    /// underlying slot without this order's own projection; `None` reads it
    /// from storage. The cover is the order's base quantity up to the short no
    /// pending buy covers yet, and its cost is the matching share of the
    /// order's settlement hold. An instrument whose underlying is its
    /// settlement asset pays with the asset it acquires and covers nothing.
    fn short_cover(
        &self,
        request: &OrderRequestView<'_>,
        legs: &ReservationLegs,
        funds_mode: SpotFundsLimitMode,
        underlying_before: Option<Holdings>,
    ) -> Result<ShortCover, Rejects> {
        let underlying = request.instrument.underlying_asset();
        if request.side != Side::Buy
            || funds_mode == SpotFundsLimitMode::TrackOnly
            || legs.base_incoming <= PositionSize::ZERO
            || underlying == request.instrument.settlement_asset()
        {
            return Ok(ShortCover::NONE);
        }
        let before = underlying_before.unwrap_or_else(|| {
            self.holdings
                .get(&(request.account_id, underlying.clone()))
                .unwrap_or_else(Holdings::zero)
        });
        let overflow = || {
            Rejects::from(arithmetic_overflow_reject(
                Self::NAME,
                RejectScope::Order,
                format!("pre-trade short cover overflow: asset {underlying}"),
            ))
        };
        let uncovered = uncovered_short(&before).map_err(|_| overflow())?;
        let quantity = legs.base_incoming.min(uncovered);
        if quantity.is_zero() {
            return Ok(ShortCover::NONE);
        }
        let cost = if quantity == legs.base_incoming {
            legs.settlement
        } else {
            legs.settlement
                .to_decimal()
                .checked_mul(quantity.to_decimal())
                .and_then(|value| value.checked_div(legs.base_incoming.to_decimal()))
                .map(PositionSize::new)
                .ok_or_else(overflow)?
                // A rounded share never exceeds the whole hold.
                .min(legs.settlement)
        };
        Ok(ShortCover { quantity, cost })
    }

    fn reservation_controls(
        &self,
        settings: &SpotFundsSettings,
        request: &OrderRequestView<'_>,
        account_info: &impl AccountInfo,
        ctx: &PreTradeContext<<Sync as SyncMode>::StorageLockingPolicyFactory>,
        steps: &[ReservationStep; 2],
    ) -> Result<
        (
            [SpotFundsLimitMode; 2],
            [Option<super::position_limit::Check>; 2],
        ),
        Rejects,
    > {
        if ctx.is_drop_copy() {
            return Ok(([SpotFundsLimitMode::TrackOnly; 2], [None, None]));
        }

        let account_id = request.account_id;
        let mode = settings.limit_mode_for(account_id, account_info);
        let mode = match mode {
            SpotFundsLimitMode::ReviewWithHold | SpotFundsLimitMode::ReviewWithoutHold => {
                if ctx.confirmed().map_err(|error| {
                    Rejects::from(missing_required_field_reject(self, "confirmed", &error))
                })? {
                    SpotFundsLimitMode::TrackOnly
                } else {
                    mode
                }
            }
            SpotFundsLimitMode::Enforce | SpotFundsLimitMode::TrackOnly => mode,
        };
        let mut modes = [mode; 2];
        let mut short = [None; 3];
        if request.side == Side::Sell {
            short = settings.short_limit_for(account_id, &steps[0].asset);
            if short.iter().any(Option::is_some) {
                // A short grant replaces only the underlying funds gate.
                // The settlement leg can still need cash at a negative price.
                modes[0] = SpotFundsLimitMode::TrackOnly;
            }
        }
        Ok((
            modes,
            super::position_limit::plan(settings, account_id, steps, short),
        ))
    }

    /// Read-only twin of [`Self::reserve_asset`].
    ///
    /// Computes the would-be hold of `held_amount` for one asset leg and
    /// [`Holdings::reserve_incoming`] on the supplied temporary holdings or
    /// current storage holdings, emits the same outcome entry and the same
    /// rejects as the live reservation path, and mutates nothing. A step with
    /// both amounts zero is a clean no-op.
    ///
    /// `limit_mode` selects the hold semantics exactly as the mutating path:
    /// [`SpotFundsLimitMode::Enforce`] gates on available funds through
    /// [`Holdings::try_hold`]; [`SpotFundsLimitMode::TrackOnly`] records the
    /// hold even when it drives `available` negative. Both review modes compute
    /// that same would-be hold on a shortfall and collect the corresponding
    /// mark. Arithmetic overflow remains a reject in every mode.
    #[allow(clippy::too_many_arguments)]
    fn reserve_asset_dry_run(
        &self,
        account_id: AccountId,
        step: &ReservationStep,
        limit_mode: SpotFundsLimitMode,
        position_limit: Option<super::position_limit::Check>,
        opens_short: &mut bool,
        current: Option<Holdings>,
        outcome: &mut PolicyPreTradeResult,
        marks: &mut Vec<Reject>,
    ) -> Result<Option<Holdings>, Rejects> {
        let asset = &step.asset;
        let held_amount = step.held;
        let incoming_amount = step.incoming;
        if !step.touches_slot(*opens_short) {
            return Ok(current);
        }

        let current = current.unwrap_or_else(|| {
            self.holdings
                .get(&(account_id, asset.clone()))
                .unwrap_or_else(Holdings::zero)
        });
        verify_short_step(step, &current, limit_mode, opens_short, marks)?;
        if held_amount.is_zero() && incoming_amount.is_zero() {
            return Ok(Some(current));
        }
        let new_holdings = if held_amount.is_zero() {
            current
        } else {
            hold_with_mode(
                &current,
                held_amount,
                step.cover_cost,
                limit_mode,
                asset,
                marks,
            )
            .map_err(|err| reserve_hold_reject(Self::NAME, err, asset, held_amount))?
            .0
        };
        // `reserve_incoming` has no solvency gate; the only failure is
        // overflow, mapped to a pre-trade reject like the hold overflow.
        let new_holdings = new_holdings
            .reserve_incoming(incoming_amount)
            .map_err(|_| {
                Rejects::from(arithmetic_overflow_reject(
                    Self::NAME,
                    RejectScope::Order,
                    format!(
                        "pre-trade incoming overflow: asset {asset}, \
                         requested {incoming_amount}",
                    ),
                ))
            })?;

        super::position_limit::verify(
            position_limit,
            asset,
            current,
            held_amount,
            incoming_amount,
            marks,
        )?;

        outcome.account_adjustments.push(reservation_outcome_entry(
            asset,
            held_amount,
            incoming_amount,
            &new_holdings,
        ));
        Ok(Some(new_holdings))
    }

    /// Holds `held_amount` from `available` to `held` and projects
    /// `incoming_amount` into `incoming` for one asset, pushes the matching
    /// delta rollback, and appends the asset's outcome entry.
    ///
    /// A step with both amounts zero is a clean no-op: no slot is created, no
    /// rollback is registered, and no outcome entry is emitted.
    /// A short `ReviewWithoutHold` leg writes nothing and returns `Some` with
    /// its current holdings, handing this and later legs to
    /// [`Self::reserve_asset_dry_run`]. `None` means no handoff: the leg was
    /// written or both amounts were zero.
    #[allow(clippy::too_many_arguments)]
    fn reserve_asset(
        &self,
        account_id: AccountId,
        step: &ReservationStep,
        limit_mode: SpotFundsLimitMode,
        position_limit: Option<super::position_limit::Check>,
        opens_short: &mut bool,
        account_control: Option<AccountControl<<Sync as SyncMode>::StorageLockingPolicyFactory>>,
        mutations: &mut Mutations,
        outcome: &mut PolicyPreTradeResult,
        marks: &mut Vec<Reject>,
    ) -> Result<Option<Holdings>, Rejects>
    where
        <<Sync as SyncMode>::StorageLockingPolicyFactory as crate::storage::LockingPolicyFactory>::Policy: 'static,
    {
        let asset = &step.asset;
        let held_amount = step.held;
        let incoming_amount = step.incoming;
        if !step.touches_slot(*opens_short) {
            return Ok(None);
        }

        #[cfg(test)]
        self.wait_pre_trade_reservation_hook(account_id);

        let active_mutation = self.begin_holdings_mutation(account_id);
        let key = (account_id, asset.clone());
        let key_for_remove = key.clone();
        let (new_holdings, before, was_new, pure_path) = self
            .holdings
            .with_mut_or_insert_prune_new_if_zero(key.clone(), Holdings::zero, |slot, is_new| {
                let current = *slot;
                // Short-sale conditions are judged in this slot mutation, like
                // the hold, so a concurrent order cannot slip between them.
                if verify_short_step(step, &current, limit_mode, opens_short, marks)? {
                    return Ok((current, current, is_new, true));
                }
                // Hold then project incoming within one slot mutation so no
                // concurrent check observes a half-applied step. A short
                // without-hold review also leaves incoming unwritten.
                let (held, pure_path) = if held_amount.is_zero() {
                    (*slot, false)
                } else {
                    hold_with_mode(slot, held_amount, step.cover_cost, limit_mode, asset, marks)
                        .map_err(|err| reserve_hold_reject(Self::NAME, err, asset, held_amount))?
                };
                if pure_path {
                    return Ok((current, current, is_new, true));
                }

                held.reserve_incoming(incoming_amount)
                    .map_err(|_| {
                        Rejects::from(arithmetic_overflow_reject(
                            Self::NAME,
                            RejectScope::Order,
                            format!(
                                "pre-trade incoming overflow: asset {asset}, \
                                 requested {incoming_amount}",
                            ),
                        ))
                    })
                    .and_then(|new| {
                        // Keep verification inside this slot mutation, after
                        // the hold and before the write: same-account
                        // pre-trades run concurrently under a shared lock.
                        super::position_limit::verify(
                            position_limit,
                            asset,
                            current,
                            held_amount,
                            incoming_amount,
                            marks,
                        )?;
                        *slot = new;
                        Ok((new, current, is_new, false))
                    })
            })?;
        if pure_path {
            return Ok(Some(new_holdings));
        }
        if held_amount.is_zero() && incoming_amount.is_zero() {
            // The step only judged its slot: nothing was reserved.
            if new_holdings.is_zero() && !was_new {
                self.holdings.remove_if_zero(&key_for_remove);
            }
            return Ok(None);
        }
        // Mirror `mutate_slot`: the prune-new variant only handles freshly
        // inserted entries, so an existing slot that ends up at zero needs an
        // explicit follow-up removal to avoid a phantom entry. An incoming-only
        // step keeps a non-zero `incoming`, so its slot stays alive here.
        if new_holdings.is_zero() && !was_new {
            self.holdings.remove_if_zero(&key_for_remove);
        }
        self.register_hold_rollback(
            mutations,
            account_control,
            key,
            (held_amount, incoming_amount),
            (before.held(), before.incoming()),
            active_mutation,
        );

        outcome.account_adjustments.push(reservation_outcome_entry(
            asset,
            held_amount,
            incoming_amount,
            &new_holdings,
        ));
        Ok(None)
    }
}

/// Computes a hold and collects the first insufficient-funds mark per mode.
///
/// `ungated` is the part of `amount` that covers an open short: it is held
/// without the funds gate in every mode, so only the rest of the hold is
/// checked, and a hold that only covers is never checked, even against
/// negative funds. Review modes try the enforcing hold first, then compute a
/// negative-available hold on a shortfall. The returned flag requests the pure
/// path for a short `ReviewWithoutHold` leg. Arithmetic overflow remains an
/// error in every mode.
fn hold_with_mode(
    holdings: &Holdings,
    amount: PositionSize,
    ungated: PositionSize,
    limit_mode: SpotFundsLimitMode,
    asset: &Asset,
    marks: &mut Vec<Reject>,
) -> Result<(Holdings, bool), HoldError> {
    let gated = amount
        .checked_sub(ungated)
        .map_err(|_| HoldError::ArithmeticOverflow)?;
    let gated_hold = |holdings: &Holdings| {
        if ungated.is_zero() {
            holdings.try_hold(gated)
        } else if gated.is_zero() {
            holdings.hold_allow_negative(ungated)
        } else {
            holdings
                .try_hold(gated)
                .and_then(|held| held.hold_allow_negative(ungated))
        }
    };
    match limit_mode {
        SpotFundsLimitMode::Enforce => gated_hold(holdings).map(|held| (held, false)),
        SpotFundsLimitMode::TrackOnly => holdings
            .hold_allow_negative(amount)
            .map(|held| (held, false)),
        SpotFundsLimitMode::ReviewWithHold | SpotFundsLimitMode::ReviewWithoutHold => {
            match gated_hold(holdings) {
                Ok(held) => Ok((held, false)),
                Err(HoldError::InsufficientAvailable {
                    available,
                    requested,
                }) => {
                    let held = holdings.hold_allow_negative(amount)?;
                    let mode = if limit_mode == SpotFundsLimitMode::ReviewWithHold {
                        RuleMode::ReviewWithHold
                    } else {
                        RuleMode::ReviewWithoutHold
                    };
                    collect_review_mark(
                        marks,
                        insufficient_funds_reject(
                            super::SPOT_FUNDS_POLICY_NAME,
                            asset,
                            available,
                            requested,
                        )
                        .with_mode(mode),
                    );
                    Ok((held, mode == RuleMode::ReviewWithoutHold))
                }
                Err(error @ HoldError::ArithmeticOverflow) => Err(error),
            }
        }
    }
}

/// Maps a [`HoldError`] from the reserve hold into the policy reject.
fn reserve_hold_reject(
    policy: &str,
    err: HoldError,
    asset: &Asset,
    amount: PositionSize,
) -> Rejects {
    Rejects::from(match err {
        HoldError::ArithmeticOverflow => arithmetic_overflow_reject(
            policy,
            RejectScope::Order,
            format!(
                "pre-trade hold overflow: asset {asset}, \
                 requested {amount}",
            ),
        ),
        HoldError::InsufficientAvailable {
            available,
            requested,
        } => insufficient_funds_reject(policy, asset, available, requested),
    })
}

/// Builds the reservation outcome entry for one asset, populating only the
/// fields the step actually moved: `balance` + `held` when it held, `incoming`
/// when it projected an inflow. In this policy held and incoming never co-occur
/// on the same asset, but the entry is built generically.
fn reservation_outcome_entry(
    asset: &Asset,
    held_amount: PositionSize,
    incoming_amount: PositionSize,
    new_holdings: &Holdings,
) -> AccountOutcomeEntry {
    let (balance, held) = if held_amount.is_zero() {
        (None, None)
    } else {
        (
            Some(OutcomeAmount {
                delta: neg(held_amount),
                absolute: new_holdings.available(),
            }),
            Some(OutcomeAmount {
                delta: held_amount,
                absolute: new_holdings.held(),
            }),
        )
    };
    let incoming = if incoming_amount.is_zero() {
        None
    } else {
        Some(OutcomeAmount {
            delta: incoming_amount,
            absolute: new_holdings.incoming(),
        })
    };
    AccountOutcomeEntry {
        asset: asset.clone(),
        balance,
        held,
        incoming,
        // Reservation moves funds between available, held and incoming only; it
        // realizes no PnL and does not change the average entry price.
        realized_pnl: None,
        average_entry_price: None,
        short_proceeds: None,
    }
}

/// The signed legs a single order reserves: the `held` outflow legs plus the
/// `incoming` inflow projection of the acquiring leg.
///
/// `underlying` and `settlement` are each `max(0, amount_owed)` in their
/// respective asset units, so a held leg with no outflow reserves zero.
/// `base_incoming` and `settlement_incoming` project the expected inflow of the
/// acquiring leg: a buy acquires base units (`base_incoming = q`), a priced
/// sell acquires quote proceeds (`settlement_incoming = max(0, p*q)`). They
/// never gate the order - `incoming` is informational. `lock_price` is the
/// effective settlement price persisted for later `held` / `incoming`
/// reconciliation (see [`SpotFundsPolicy::compute_reservation_legs`]).
pub(super) struct ReservationLegs {
    pub(super) underlying: PositionSize,
    pub(super) settlement: PositionSize,
    pub(super) base_incoming: PositionSize,
    pub(super) settlement_incoming: PositionSize,
    pub(super) lock_price: Option<Price>,
}

/// One asset leg to reserve: its `held` outflow and `incoming` inflow amounts.
///
/// In this policy a single asset never carries both a non-zero `held` and a
/// non-zero `incoming` at once (a buy's quote leg holds, its base leg projects
/// incoming; a sell's underlying leg holds, its settlement leg either holds on
/// a negative price or projects incoming on a non-negative price). The combined
/// shape is kept so the reserve helper stays uniform.
#[derive(Clone)]
pub(super) struct ReservationStep {
    pub(super) asset: Asset,
    pub(super) held: PositionSize,
    pub(super) incoming: PositionSize,
    /// The part of `held` that pays for covering an open short: held
    /// without the funds gate.
    pub(super) cover_cost: PositionSize,
    /// The part of `incoming` that covers an open short: the step finds that
    /// much of the short still uncovered, or the cover exemption is void.
    pub(super) cover_quantity: PositionSize,
    pub(super) short_sale: ShortSaleLeg,
}

impl ReservationStep {
    /// Whether the step reads its slot: it reserves something, or it is a
    /// short sale's settlement that must find free funds non-negative.
    fn touches_slot(&self, opens_short: bool) -> bool {
        !self.held.is_zero()
            || !self.incoming.is_zero()
            || (opens_short && self.short_sale == ShortSaleLeg::Settlement)
    }
}

/// The part a sell's step plays in the short-sale check.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ShortSaleLeg {
    /// Not a sell's step.
    None,
    /// A sell's underlying: a hold beyond what the account can spend opens or
    /// extends a short.
    Underlying,
    /// A sell's settlement: a sale that shorts needs non-negative free funds.
    Settlement,
}

/// The part of a buy that covers the account's open short in its underlying.
#[derive(Clone, Copy)]
pub(super) struct ShortCover {
    /// Base quantity of the order that covers the short.
    quantity: PositionSize,
    /// Settlement that quantity costs.
    cost: PositionSize,
}

impl ShortCover {
    const NONE: Self = Self {
        quantity: PositionSize::ZERO,
        cost: PositionSize::ZERO,
    };

    /// Puts the cover on a buy's steps: the settlement step holds its cost
    /// without the funds gate, the underlying step finds its quantity still
    /// uncovered. A sell carries no cover.
    pub(super) fn apply(self, steps: &mut [ReservationStep; 2]) {
        if self.quantity.is_zero() {
            return;
        }
        steps[0].cover_cost = self.cost;
        steps[1].cover_quantity = self.quantity;
    }
}

/// Judges a step's short-sale conditions against its slot before the step.
///
/// A sell's underlying step records whether the sale opens or extends a short:
/// its hold exceeds what the account can spend. A sell's settlement step that
/// follows such a sale needs non-negative free funds. A buy's underlying step
/// needs the short its cover assumed still uncovered. A failed condition
/// rejects in `Enforce`, marks the order in the review modes and passes in
/// `TrackOnly`. Returns whether a `ReviewWithoutHold` mark puts the order on
/// the pure path.
fn verify_short_step(
    step: &ReservationStep,
    current: &Holdings,
    limit_mode: SpotFundsLimitMode,
    opens_short: &mut bool,
    marks: &mut Vec<Reject>,
) -> Result<bool, Rejects> {
    let policy = super::SPOT_FUNDS_POLICY_NAME;
    let overflow = |details: String| {
        Rejects::from(arithmetic_overflow_reject(
            policy,
            RejectScope::Order,
            details,
        ))
    };
    // `spendable` overflows only below the decimal range, where every
    // non-negative amount exceeds it.
    let exceeds_spendable = |amount: PositionSize| {
        current
            .spendable()
            .map_or(true, |spendable| amount > spendable)
    };
    let failed = match step.short_sale {
        ShortSaleLeg::Underlying => {
            *opens_short = exceeds_spendable(step.held);
            None
        }
        ShortSaleLeg::Settlement if *opens_short => {
            exceeds_spendable(PositionSize::ZERO).then(|| {
                short_sale_with_negative_funds_reject(
                    policy,
                    &step.asset,
                    current.available(),
                    current.held(),
                )
            })
        }
        ShortSaleLeg::Settlement | ShortSaleLeg::None => None,
    };
    let failed = match failed {
        Some(reject) => Some(reject),
        None if step.cover_quantity.is_zero() => None,
        None => {
            let uncovered = uncovered_short(current).map_err(|_| {
                overflow(format!(
                    "pre-trade uncovered short overflow: asset {}",
                    step.asset
                ))
            })?;
            (uncovered < step.cover_quantity).then(|| {
                short_cover_taken_reject(policy, &step.asset, uncovered, step.cover_quantity)
            })
        }
    };
    let Some(reject) = failed else {
        return Ok(false);
    };
    match limit_mode {
        SpotFundsLimitMode::Enforce => Err(Rejects::from(reject)),
        SpotFundsLimitMode::TrackOnly => Ok(false),
        SpotFundsLimitMode::ReviewWithHold => {
            collect_review_mark(marks, reject.with_mode(RuleMode::ReviewWithHold));
            Ok(false)
        }
        SpotFundsLimitMode::ReviewWithoutHold => {
            collect_review_mark(marks, reject.with_mode(RuleMode::ReviewWithoutHold));
            Ok(true)
        }
    }
}

/// Builds the ordered per-asset reservation steps for an order, shared by the
/// mutating and dry-run paths so their emission order and amounts cannot drift.
///
/// Ordering matches the outcome contract: a buy emits `[settlement, base]`
/// (settlement held, then base incoming); a sell emits `[underlying,
/// settlement]` (underlying held, then settlement incoming or held).
pub(super) fn reservation_steps(
    legs: &ReservationLegs,
    underlying_asset: &Asset,
    settlement_asset: &Asset,
    side: Side,
) -> [ReservationStep; 2] {
    let step = |asset: &Asset, held, incoming, short_sale| ReservationStep {
        asset: asset.clone(),
        held,
        incoming,
        cover_cost: PositionSize::ZERO,
        cover_quantity: PositionSize::ZERO,
        short_sale,
    };
    match side {
        Side::Buy => [
            step(
                settlement_asset,
                legs.settlement,
                legs.settlement_incoming,
                ShortSaleLeg::None,
            ),
            step(
                underlying_asset,
                legs.underlying,
                legs.base_incoming,
                ShortSaleLeg::None,
            ),
        ],
        // An instrument settling in the asset it trades holds no short-sale
        // proceeds apart, so its sale needs no short-sale check.
        Side::Sell if underlying_asset == settlement_asset => [
            step(
                underlying_asset,
                legs.underlying,
                legs.base_incoming,
                ShortSaleLeg::None,
            ),
            step(
                settlement_asset,
                legs.settlement,
                legs.settlement_incoming,
                ShortSaleLeg::None,
            ),
        ],
        Side::Sell => [
            step(
                underlying_asset,
                legs.underlying,
                legs.base_incoming,
                ShortSaleLeg::Underlying,
            ),
            step(
                settlement_asset,
                legs.settlement,
                legs.settlement_incoming,
                ShortSaleLeg::Settlement,
            ),
        ],
    }
}

/// Returns `max(0, value)`: the non-negative outflow that must be reserved.
fn non_negative(value: PositionSize) -> PositionSize {
    value.max(PositionSize::ZERO)
}

/// Negates a position size (sign flip of a settlement flow).
fn neg(value: PositionSize) -> PositionSize {
    -value
}

/// Converts a non-negative `Volume` magnitude into a signed settlement notional
/// carrying the price's sign.
fn signed_volume(volume: crate::param::Volume, price: Price) -> PositionSize {
    let magnitude = volume.to_position_size();
    if price > Price::ZERO {
        // Positive price: the volume is a settlement outflow (cash paid).
        magnitude
    } else {
        // A negative price is a cash inflow, so the buy owes no settlement.
        // Zero also costs nothing. In both cases `non_negative` collapses the
        // signed notional to a zero reservation.
        neg(magnitude)
    }
}
