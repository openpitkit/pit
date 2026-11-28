# Copyright The Pit Project Owners. All rights reserved.
# SPDX-License-Identifier: Apache-2.0
#
# Licensed under the Apache License, Version 2.0 (the "License");
# you may not use this file except in compliance with the License.
# You may obtain a copy of the License at
#
#     http://www.apache.org/licenses/LICENSE-2.0
#
# Unless required by applicable law or agreed to in writing, software
# distributed under the License is distributed on an "AS IS" BASIS,
# WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
# See the License for the specific language governing permissions and
# limitations under the License.
#
# Please see https://openpit.dev and the OWNERS file for details.

from __future__ import annotations

import collections.abc

from ._openpit import (
    AccountGroupId,
    InstrumentId,
    ReferenceBook,
    ReferenceBookRegistrationError,
    SettlementLag,
    SettlementScheme,
    SettlementUnit,
    UnknownReferenceBookInstrumentId,
)
from .account_adjustment import (
    AccountPnlOperation as AccountAdjustmentAccountPnlOperation,
)
from .account_adjustment import (
    Adjustment as AccountAdjustment,
)
from .account_adjustment import (
    Amount as AccountAdjustmentAmount,
)
from .account_adjustment import (
    BalanceOperation as AccountAdjustmentBalanceOperation,
)
from .account_adjustment import (
    Bounds as AccountAdjustmentBounds,
)
from .account_adjustment import (
    PositionOperation as AccountAdjustmentPositionOperation,
)
from .account_adjustment import (
    ShortProceeds as AccountAdjustmentShortProceeds,
)
from .param import (
    AccountId,
    Asset,
    Fee,
    Leverage,
    MonetaryAmount,
    Pnl,
    PositionEffect,
    PositionSide,
    Price,
    Quantity,
    Side,
    Trade,
    TradeAmount,
)
from .pretrade import Lock

class AccountAdjustmentContext:
    """Context of the current account-adjustment operation."""

    @property
    def account_group(self) -> AccountGroupId | None: ...

class Mutation:
    """Commit/rollback action pair registered by a policy.

    Apply tentative state before registering the pair. Reservation and
    drop-copy finalization each call one callback. A rollback also runs for
    pairs whose commit was not reached, because their tentative state was
    already applied.

    Neither callable has the right to fail: by the time a finalizer runs the
    decision is already made and the state it finalizes was applied eagerly,
    so there is nothing left to compensate. A callable that raises anyway
    never stops the batch, and the failure is reported on two independent
    channels. The exception is re-raised to the caller of ``commit()`` /
    ``rollback()`` once the rest of the batch has run. Separately the engine
    arms its kill switch, because its own bookkeeping is now in an unknown
    state; every :class:`Mutation` registered from Python belongs to a custom
    policy whose state reach the engine cannot bound, so **every** account is
    blocked, not only the order's own. That block reaches nobody directly - it
    surfaces when the next pre-trade call is rejected with
    :attr:`openpit.pretrade.RejectCode.SYSTEM_UNAVAILABLE` - and an operator
    clears it with :meth:`openpit.Accounts.unblock_all`.
    """

    def __init__(
        self,
        commit: collections.abc.Callable[[], None],
        rollback: collections.abc.Callable[[], None],
    ) -> None: ...

class Instrument:
    """Trading instrument definition."""

    def __init__(
        self,
        underlying_asset: Asset,
        settlement_asset: Asset,
    ) -> None: ...
    @property
    def underlying_asset(self) -> Asset:
        """Returns the asset that is bought or sold."""

    @property
    def settlement_asset(self) -> Asset:
        """Returns the asset used for monetary settlement."""

class OrderOperation:
    """Main order parameters cover side, instrument, price, and amount."""

    def __init__(
        self,
        *,
        instrument: Instrument,
        side: Side,
        trade_amount: TradeAmount,
        account_id: AccountId,
        price: Price | None = None,
    ) -> None: ...
    @property
    def instrument(self) -> Instrument:
        """Traded instrument."""

    @property
    def account_id(self) -> AccountId:
        """Account identifier associated with the order."""

    @property
    def side(self) -> Side:
        """Order side."""

    @property
    def trade_amount(self) -> TradeAmount:
        """Requested trade amount; context is determined by value type."""

    @property
    def price(self) -> Price | None:
        """Requested worst execution price. ``None`` means market price."""

class OrderPosition:
    """Position management parameters."""

    def __init__(
        self,
        *,
        position_side: PositionSide | None = None,
        reduce_only: bool = False,
        close_position: bool = False,
    ) -> None: ...
    @property
    def position_side(self) -> PositionSide | None:
        """Hedge-mode leg targeted by the order."""

    @property
    def reduce_only(self) -> bool:
        """Restricts the order to exposure-reducing execution only."""

    @property
    def close_position(self) -> bool:
        """Marks intent to close the entire open position."""

class OrderMargin:
    """Margin configuration parameters."""

    def __init__(
        self,
        *,
        leverage: Leverage | int | float | None = None,
        collateral_asset: Asset | None = None,
        auto_borrow: bool = False,
    ) -> None: ...
    @property
    def leverage(self) -> Leverage | None:
        """Per-order leverage target."""

    @property
    def collateral_asset(self) -> Asset | None:
        """Collateral currency for this order."""

    @property
    def auto_borrow(self) -> bool:
        """Whether auto-borrow may cover a temporary collateral shortage."""

class OrderReview:
    """Review flags supplied by the caller for a pre-trade run.

    The engine reads ``confirmed`` and ``already_held`` through its order
    review reader. For a confirmed order, every policy instance still runs
    and the engine discards review marks. Reject-mode instances and evaluation
    failures still reject.
    ``already_held`` is the caller's assertion that Spot Funds already holds
    this order's funds from an earlier committed review.
    """

    def __init__(
        self, *, confirmed: bool = False, already_held: bool = False
    ) -> None: ...
    @property
    def confirmed(self) -> bool:
        """Whether the caller has confirmed the order."""

    @property
    def already_held(self) -> bool:
        """Whether the caller asserts that Spot Funds already holds this order's
        funds from an earlier committed review.

        Defaults to ``False``.
        """

class Order:
    """Extensible order model for ``openpit.Engine.start_pre_trade``."""

    def __init__(
        self,
        *,
        operation: OrderOperation | None = None,
        position: OrderPosition | None = None,
        margin: OrderMargin | None = None,
        review: OrderReview | None = None,
    ) -> None: ...
    @property
    def operation(self) -> OrderOperation | None:
        """Main operation parameters group."""

    @property
    def position(self) -> OrderPosition | None:
        """Position management parameters group."""

    @property
    def margin(self) -> OrderMargin | None:
        """Margin configuration parameters group."""

    @property
    def review(self) -> OrderReview | None:
        """Pre-trade review group.

        When absent, the order is unconfirmed and not held.
        """

class ExecutionReportOperation:
    """Main operation parameters reported by the execution."""

    def __init__(
        self,
        *,
        instrument: Instrument,
        side: Side,
        account_id: AccountId,
    ) -> None: ...
    @property
    def instrument(self) -> Instrument:
        """Traded instrument."""

    @property
    def account_id(self) -> AccountId:
        """Account identifier associated with the execution report."""

    @property
    def side(self) -> Side:
        """Economic direction of the reported execution event."""

class FinancialImpact:
    """Financial impact parameters reported by the execution."""

    def __init__(self, *, pnl: Pnl, fee: Fee) -> None: ...
    @property
    def pnl(self) -> Pnl:
        """Realized trading result contributed by this report."""

    @property
    def fee(self) -> Fee:
        """Fee or rebate associated with this report event."""

class ExecutionReportFillDetails:
    """Trade reported by the execution."""

    def __init__(
        self,
        *,
        last_trade: Trade | None = None,
        fee: MonetaryAmount | None = None,
        remaining_reserved_quantity: Quantity | None = None,
        lock: Lock,
        is_final: bool | None = None,
    ) -> None: ...
    @property
    def last_trade(self) -> Trade | None:
        """Actual execution trade."""

    @property
    def fee(self) -> MonetaryAmount | None:
        """Fee amount and currency reported for this fill."""

    @property
    def remaining_reserved_quantity(self) -> Quantity | None:
        """Caller-calculated remainder of the order's pre-trade reservation.

        The engine releases this remainder when the order's final execution
        report arrives. It is not the venue-reported remaining order quantity
        (FIX `LeavesQty`): never copy venue leaves into it, since a money-sized
        order's venue leaves may be a money amount.

        It is always a quantity of the instrument's underlying (base) asset,
        even for an order sized by volume (money), never a settlement or money
        amount.

        For an order sized with ``TradeAmount.volume(...)`` (money), the
        reserved quantity is what the engine sized during pre-trade: volume
        divided by the absolute lock price, using the engine's decimal division
        (zero for a drop-copy order recorded at a zero price). Do not re-derive
        it from unspent volume at fill prices.

        On every execution report, pass max(0, reserved quantity - sum of all
        fill quantities recorded for the order so far, including this report's
        fill).

        - On a non-final report, such as a partial fill, pass the remainder
          after this fill. The engine releases nothing.
        - On a final report cancelling a partially filled order, pass the same
          remainder. The engine releases exactly that part of the reservation,
          valued at the lock price, using the same side and price-sign rules as
          when reserving.
        - On a final report of an order the venue reports fully filled, pass the
          remainder too. It is zero only once the recorded fills reach or exceed
          the reserved quantity; an order sized by volume can be fully filled
          while its recorded fills stay below the reserved quantity, and the
          final report must carry that remainder for the engine to release it.

        For example, a buy sized at 1000 USD by volume with lock price 100
        reserves 10 units. A partial fill of 6 passes 4 and releases nothing; a
        later cancel passes 4 and releases the rest of the reservation (400 USD
        at the lock price).
        """

    @property
    def lock(self) -> Lock:
        """Order lock payload."""

    @property
    def is_final(self) -> bool | None:
        """Whether this report closes the order's report stream.

        The order is filled, cancelled, or rejected.
        """

class ExecutionReportPositionImpact:
    """Position impact parameters reported by the execution."""

    def __init__(
        self,
        *,
        position_effect: PositionEffect | None = None,
        position_side: PositionSide | None = None,
    ) -> None: ...
    @property
    def position_effect(self) -> PositionEffect | None:
        """Whether this execution opened or closed exposure."""

    @property
    def position_side(self) -> PositionSide | None:
        """Hedge-mode leg affected by this execution."""

class ExecutionReport:
    """Extensible Python execution report for post-trade callbacks."""

    def __init__(
        self,
        *,
        operation: ExecutionReportOperation | None = None,
        financial_impact: FinancialImpact | None = None,
        fill: ExecutionReportFillDetails | None = None,
        position_impact: ExecutionReportPositionImpact | None = None,
    ) -> None: ...
    @property
    def operation(self) -> ExecutionReportOperation | None:
        """Main operation parameters group."""

    @property
    def financial_impact(self) -> FinancialImpact | None:
        """Financial impact parameters group."""

    @property
    def fill(self) -> ExecutionReportFillDetails | None:
        """Fill details group."""

    @property
    def position_impact(self) -> ExecutionReportPositionImpact | None:
        """Position impact data group."""

__all__ = [
    "AccountAdjustment",
    "AccountAdjustmentAccountPnlOperation",
    "AccountAdjustmentAmount",
    "AccountAdjustmentBalanceOperation",
    "AccountAdjustmentBounds",
    "AccountAdjustmentPositionOperation",
    "AccountAdjustmentShortProceeds",
    "ExecutionReport",
    "ExecutionReportFillDetails",
    "ExecutionReportOperation",
    "ExecutionReportPositionImpact",
    "FinancialImpact",
    "Instrument",
    "InstrumentId",
    "Order",
    "OrderMargin",
    "OrderOperation",
    "OrderPosition",
    "OrderReview",
    "ReferenceBook",
    "ReferenceBookRegistrationError",
    "SettlementLag",
    "SettlementScheme",
    "SettlementUnit",
    "UnknownReferenceBookInstrumentId",
]
