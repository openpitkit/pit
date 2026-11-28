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

use crate::param::{
    AccountId, AdjustmentAmount, Asset, Fee, Leverage, MonetaryAmount, Pnl, PositionEffect,
    PositionMode, PositionSide, PositionSize, Price, Quantity, Side, Trade, TradeAmount,
};
use crate::pretrade::PreTradeLock;

use super::{Instrument, PnlState};

/// Returned when a request field could not be delivered to the caller.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestFieldAccessError {
    pub field: &'static str,
}

impl RequestFieldAccessError {
    pub fn new(field: &'static str) -> Self {
        Self { field }
    }
}

impl std::fmt::Display for RequestFieldAccessError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "failed to access field '{}'", self.field)
    }
}

impl std::error::Error for RequestFieldAccessError {}

/// A macro to generate the trait that requests a specific field from the
/// request.
#[macro_export]
macro_rules! has_request_field_trait {
    (
        $(#[$meta:meta])*
        $trait:ident,
        $method:ident -> $ret:ty
    ) => {
        $(#[$meta])*
        pub trait $trait {
            fn $method(
                &self,
            ) -> ::std::result::Result<$ret, $crate::RequestFieldAccessError>;
        }

        // The generic is in scope for caller tokens. `T` is least likely
        // to collide with a caller's type name.
        // nosemgrep: short-generic-parameter-rust
        impl<T> $trait for T
        where
            T: std::ops::Deref,
            T::Target: $trait,
        {
            fn $method(
                &self,
            ) -> ::std::result::Result<$ret, $crate::RequestFieldAccessError> {
                self.deref().$method()
            }
        }
    };
}

has_request_field_trait!(HasAccountId, account_id -> AccountId);

has_request_field_trait!(HasBalanceAsset, balance_asset -> &Asset);

has_request_field_trait!(HasCollateralAsset, collateral_asset -> &Asset);

has_request_field_trait!(HasInstrument, instrument -> &Instrument);

has_request_field_trait!(HasPositionInstrument, position_instrument -> &Instrument);

has_request_field_trait!(HasSide, side -> Side);

has_request_field_trait!(HasTradeAmount, trade_amount -> TradeAmount);

has_request_field_trait!(HasReduceOnly, reduce_only -> bool);

has_request_field_trait!(HasClosePosition, close_position -> bool);

has_request_field_trait!(
    /// Provides the caller's confirmation for pre-trade review.
    ///
    /// An absent confirmation means `false`. An access failure is returned
    /// as a [`RequestFieldAccessError`].
    HasConfirmed,
    confirmed -> bool
);

has_request_field_trait!(
    /// Provides the caller's assertion that Spot Funds already holds this
    /// order's funds from an earlier committed review.
    ///
    /// An absent value means `false`. An access failure is returned as a
    /// [`RequestFieldAccessError`].
    HasAlreadyHeld,
    already_held -> bool
);

has_request_field_trait!(HasAutoBorrow, auto_borrow -> bool);

has_request_field_trait!(HasPnl, pnl -> Pnl);

has_request_field_trait!(HasFee, fee -> Fee);

has_request_field_trait!(
    /// Caller-calculated remainder of the order's pre-trade reservation.
    ///
    /// The engine releases this remainder when the order's final execution
    /// report arrives. It is not the venue-reported remaining order quantity
    /// (FIX `LeavesQty`): never copy venue leaves into it, since a money-sized
    /// order's venue leaves may be a money amount.
    ///
    /// It is always a quantity of the instrument's underlying (base) asset,
    /// even for an order sized by volume (money), never a settlement or money
    /// amount.
    ///
    /// For an order sized with `TradeAmount::Volume` (money), the reserved
    /// quantity is what the engine sized during pre-trade: volume divided by
    /// the absolute lock price, using the engine's decimal division (zero for a
    /// drop-copy order recorded at a zero price). Do not re-derive it from
    /// unspent volume at fill prices.
    ///
    /// On every execution report, pass max(0, reserved quantity - sum of all
    /// fill quantities recorded for the order so far, including this report's
    /// fill).
    ///
    /// - On a non-final report, such as a partial fill, pass the remainder
    ///   after this fill. The engine releases nothing.
    /// - On a final report cancelling a partially filled order, pass the same
    ///   remainder. The engine releases exactly that part of the reservation,
    ///   valued at the lock price, using the same side and price-sign rules as
    ///   when reserving.
    /// - On a final report of an order the venue reports fully filled, pass the
    ///   remainder too. It is zero only once the recorded fills reach or exceed
    ///   the reserved quantity; an order sized by volume can be fully filled
    ///   while its recorded fills stay below the reserved quantity, and the
    ///   final report must carry that remainder for the engine to release it.
    ///
    /// For example, a buy sized at 1000 USD by volume with lock price 100
    /// reserves 10 units. A partial fill of 6 passes 4 and releases nothing; a
    /// later cancel passes 4 and releases the rest of the reservation (400 USD
    /// at the lock price).
    HasRemainingReservedQuantity,
    remaining_reserved_quantity -> Quantity
);

has_request_field_trait!(
    /// Reservation lock context captured during pre-trade.
    ///
    /// This is not generic user metadata. It is policy-produced context that
    /// must be preserved across the order lifecycle when later execution-report
    /// handling depends on reservation-time details.
    HasPreTradeLock,
    lock -> PreTradeLock
);

has_request_field_trait!(
    /// Position accounting mode where exposure is represented either as one net
    /// position or as separate hedged legs.
    HasPositionMode,
    position_mode -> PositionMode
);

has_request_field_trait!(
    /// Requested worst execution price used for size translation and
    /// price-sensitive checks.
    ///
    /// `None` means the order should execute at market price.
    HasOrderPrice,
    price -> Option<Price>
);

has_request_field_trait!(HasOrderPositionSide, position_side -> Option<PositionSide>);

has_request_field_trait!(HasOrderLeverage, leverage -> Option<Leverage>);

has_request_field_trait!(HasOrderCollateralAsset, collateral_asset -> Option<&Asset>);

has_request_field_trait!(HasExecutionReportLastTrade, last_trade -> Option<Trade>);

has_request_field_trait!(HasExecutionReportIsFinal, is_final -> bool);

has_request_field_trait!(
    /// Optional fee amount reported with an execution fill.
    HasExecutionReportFillFee,
    fill_fee -> Option<MonetaryAmount>
);

has_request_field_trait!(
    HasExecutionReportPositionEffect,
    position_effect -> Option<PositionEffect>
);

has_request_field_trait!(HasExecutionReportPositionSide, position_side -> Option<PositionSide>);

has_request_field_trait!( HasAverageEntryPrice, average_entry_price -> Price);

has_request_field_trait!(
    HasAccountAdjustmentBalanceAverageEntryPrice,
    balance_average_entry_price -> Option<Price>
);

/// Provides balance fields for an account adjustment.
pub trait HasAccountAdjustmentBalance {
    /// Actual resulting balance/position value after applying the adjustment.
    fn balance(&self) -> Result<Option<AdjustmentAmount>, RequestFieldAccessError>;

    /// Optional force-set of the realized PnL for the selected balance slot.
    ///
    /// Request shapes that do not carry a PnL correction use the default and
    /// remain valid balance adjustments.
    fn balance_realized_pnl(&self) -> Result<Option<PnlState>, RequestFieldAccessError> {
        Ok(None)
    }

    /// Optional correction of the short-sale proceeds held for the selected
    /// balance slot's open short, in one currency.
    ///
    /// Request shapes that do not carry a proceeds correction use the default
    /// and remain valid balance adjustments.
    fn balance_short_proceeds(
        &self,
    ) -> Result<Option<crate::core::AccountAdjustmentShortProceeds>, RequestFieldAccessError> {
        Ok(None)
    }
}

impl<Request> HasAccountAdjustmentBalance for Request
where
    Request: std::ops::Deref,
    Request::Target: HasAccountAdjustmentBalance,
{
    fn balance(&self) -> Result<Option<AdjustmentAmount>, RequestFieldAccessError> {
        self.deref().balance()
    }

    fn balance_realized_pnl(&self) -> Result<Option<PnlState>, RequestFieldAccessError> {
        self.deref().balance_realized_pnl()
    }

    fn balance_short_proceeds(
        &self,
    ) -> Result<Option<crate::core::AccountAdjustmentShortProceeds>, RequestFieldAccessError> {
        self.deref().balance_short_proceeds()
    }
}

has_request_field_trait!(
    /// Amount earmarked for outgoing settlement and unavailable for immediate
    /// use.
    HasAccountAdjustmentHeld,
    held -> Option<AdjustmentAmount>
);

has_request_field_trait!(
    /// Amount in-flight for incoming acquisition and not yet finalized.
    HasAccountAdjustmentIncoming,
    incoming -> Option<AdjustmentAmount>
);

has_request_field_trait!(
    /// Allowed post-adjustment range for the corresponding component.
    HasAccountAdjustmentBalanceUpperBound,
    balance_upper -> Option<PositionSize>
);

has_request_field_trait!(
    /// Allowed post-adjustment range for the corresponding component.
    HasAccountAdjustmentBalanceLowerBound,
    balance_lower -> Option<PositionSize>
);

has_request_field_trait!(
    /// Allowed post-adjustment range for the corresponding component.
    HasAccountAdjustmentHeldUpperBound,
    held_upper -> Option<PositionSize>
);

has_request_field_trait!(
    /// Allowed post-adjustment range for the corresponding component.
    HasAccountAdjustmentHeldLowerBound,
    held_lower -> Option<PositionSize>
);

has_request_field_trait!(
    /// Allowed post-adjustment range for the corresponding component.
    HasAccountAdjustmentIncomingUpperBound,
    incoming_upper -> Option<PositionSize>
);

has_request_field_trait!(
    /// Allowed post-adjustment range for the corresponding component.
    HasAccountAdjustmentIncomingLowerBound,
    incoming_lower -> Option<PositionSize>
);

has_request_field_trait!(HasAccountAdjustmentPositionLeverage, position_leverage -> Option<Leverage>);

has_request_field_trait!(
    /// Optional account-wide realized-PnL operation carried by an account
    /// adjustment.
    HasAccountAdjustmentPnlOperation,
    account_adjustment_pnl_operation -> Option<PnlState>
);

#[cfg(test)]
mod tests {
    use super::{HasSide, RequestFieldAccessError};
    use crate::core::order::OrderOperation;
    use crate::param::{Asset, Quantity, Side, TradeAmount};
    use crate::Instrument;

    fn operation() -> OrderOperation {
        use crate::param::AccountId;
        OrderOperation {
            instrument: Instrument::new(
                Asset::new("SPX").expect("must be valid"),
                Asset::new("USD").expect("must be valid"),
            ),
            account_id: AccountId::from_u64(99224416),
            side: Side::Buy,
            trade_amount: TradeAmount::Quantity(Quantity::from_str("1").expect("must be valid")),
            price: None,
        }
    }

    #[test]
    fn deref_dispatch_calls_method_on_target() {
        let boxed: Box<OrderOperation> = Box::new(operation());
        assert_eq!(boxed.side(), Ok(Side::Buy));
    }

    #[test]
    fn display_is_stable() {
        let err = RequestFieldAccessError::new("instrument");
        assert_eq!(err.to_string(), "failed to access field 'instrument'");
    }

    #[test]
    fn equality() {
        assert_eq!(
            RequestFieldAccessError::new("side"),
            RequestFieldAccessError::new("side")
        );
        assert_ne!(
            RequestFieldAccessError::new("side"),
            RequestFieldAccessError::new("instrument")
        );
    }
}
