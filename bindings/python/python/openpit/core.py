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

import dataclasses
import typing

from ._openpit import AccountAdjustmentContext as AccountAdjustmentContext
from ._openpit import AccountControl as AccountControl
from ._openpit import ExecutionReport as _ExecutionReport
from ._openpit import ExecutionReportFillDetails as _ExecutionReportFillDetails
from ._openpit import ExecutionReportOperation as _ExecutionReportOperation
from ._openpit import ExecutionReportPositionImpact as _ExecutionReportPositionImpact
from ._openpit import FinancialImpact as _FinancialImpact
from ._openpit import Instrument as _Instrument
from ._openpit import InstrumentId as InstrumentId
from ._openpit import Order as _Order
from ._openpit import OrderMargin as _OrderMargin
from ._openpit import OrderOperation as _OrderOperation
from ._openpit import OrderPosition as _OrderPosition
from ._openpit import OrderReview as _OrderReview
from ._openpit import ReferenceBook as ReferenceBook
from ._openpit import ReferenceBookRegistrationError as ReferenceBookRegistrationError
from ._openpit import SettlementLag as SettlementLag
from ._openpit import SettlementScheme as SettlementScheme
from ._openpit import SettlementUnit as SettlementUnit
from ._openpit import (
    UnknownReferenceBookInstrumentId as UnknownReferenceBookInstrumentId,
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

if typing.TYPE_CHECKING:
    from .pretrade import Lock

AccountAdjustmentContext.__doc__ = """
Opaque context object passed to account-adjustment check callbacks.

The object identifies the current account-adjustment evaluation context. Treat
it as read-only and do not instantiate it directly.

``account_control`` is an :class:`openpit.AccountControl` handle to the engine's
account-block facility for the evaluated account. A policy may use it to block
the account directly or capture it into a :class:`openpit.Mutation`
rollback/commit closure to block on a deferred failure. The handle is valid only
within the processing of this account-adjustment request (through its commit or
rollback); using it afterwards is unspecified.
"""

InstrumentId.__doc__ = """Stable identifier shared by OpenPit subsystems."""
SettlementUnit.__doc__ = """Unit used to express a settlement delay."""
SettlementLag.__doc__ = """Settlement delay for one delivery or payment leg."""
SettlementScheme.__doc__ = """Independent delivery and payment settlement delays."""
ReferenceBook.__doc__ = """Instrument registry and typed reference attributes.

It is independent from ``openpit.marketdata``. To use the same identity in a
market-data service, register a caller-assigned ``InstrumentId`` in both.
"""


def _require_instance(
    value: typing.Any,
    expected_type: type[typing.Any],
    *,
    name: str,
) -> typing.Any:
    if value is None:
        return None
    if not isinstance(value, expected_type):
        raise TypeError(
            f"{name} must be {expected_type.__module__}.{expected_type.__name__}"
        )
    return value


@dataclasses.dataclass(frozen=True)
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

    commit: typing.Callable[[], None]
    rollback: typing.Callable[[], None]


class Instrument:
    """
    Trading instrument definition.

    ``underlying_asset`` is the asset that is actually bought or sold.
    Order quantity, position size, and exposure are expressed in this asset.

    ``settlement_asset`` is the asset used for monetary settlement.
    P&L, fees, and cash flows are expressed in this asset.
    """

    def __init__(self, underlying_asset: Asset, settlement_asset: Asset) -> None:
        self._inner = _Instrument(
            underlying_asset=underlying_asset,
            settlement_asset=settlement_asset,
        )

    @property
    def underlying_asset(self) -> Asset:
        """Returns the asset that is bought or sold.

        This is the asset in which order quantity and resulting position are
        measured.
        """
        return self._inner.underlying_asset

    @property
    def settlement_asset(self) -> Asset:
        """Returns the asset used for monetary settlement.

        This is the asset in which cash flow, fees, and P&L are measured.
        """
        return self._inner.settlement_asset

    def __repr__(self) -> str:
        return repr(self._inner)

    def __eq__(self, other: object) -> bool:
        if not isinstance(other, Instrument):
            return NotImplemented
        return (
            self.underlying_asset == other.underlying_asset
            and self.settlement_asset == other.settlement_asset
        )

    def __hash__(self) -> int:
        return hash((self.underlying_asset, self.settlement_asset))


class OrderOperation(_OrderOperation):
    """Main order parameters cover side, instrument, price, and amount."""

    # @typing.override
    def __new__(cls, *args: typing.Any, **kwargs: typing.Any) -> OrderOperation:
        _ = args, kwargs
        return _OrderOperation.__new__(cls)

    # @typing.override
    def __init__(
        self,
        *,
        instrument: Instrument,
        side: Side,
        trade_amount: TradeAmount,
        account_id: AccountId,
        price: Price | None = None,
    ) -> None:
        # Structural aggregate check is intentionally kept in Python so
        # aggregate misuse fails with a clear contract error instead of
        # indirect attribute/field errors during aggregation.
        _require_instance(instrument, Instrument, name="instrument")
        _OrderOperation.underlying_asset.__set__(self, instrument.underlying_asset)
        _OrderOperation.settlement_asset.__set__(self, instrument.settlement_asset)
        _OrderOperation.account_id.__set__(self, account_id)
        _OrderOperation.side.__set__(self, side)
        _OrderOperation.trade_amount.__set__(self, trade_amount)
        _OrderOperation.price.__set__(self, price)
        self.__dict__["_py_instrument"] = instrument

    @property
    def instrument(self) -> Instrument:
        """Traded instrument."""
        return self.__dict__["_py_instrument"]

    # @typing.override
    @property
    def account_id(self) -> AccountId:
        """Account identifier associated with the order."""
        return _OrderOperation.account_id.__get__(self, type(self))

    # @typing.override
    @property
    def side(self) -> Side:
        """Order side."""
        return _OrderOperation.side.__get__(self, type(self))

    # @typing.override
    @property
    def trade_amount(self) -> TradeAmount:
        """Requested trade amount; context is determined by value type."""
        return _OrderOperation.trade_amount.__get__(self, type(self))

    # @typing.override
    @property
    def price(self) -> Price | None:
        """Requested worst execution price used for size translation and
        price-sensitive checks.

        ``None`` means the order should execute at market price.
        """
        value = _OrderOperation.price.__get__(self, type(self))
        return value

    def __repr__(self) -> str:
        return _OrderOperation.__repr__(self)


class OrderPosition(_OrderPosition):
    """Position management parameters."""

    # @typing.override
    def __new__(cls, *args: typing.Any, **kwargs: typing.Any) -> OrderPosition:
        _ = args, kwargs
        return _OrderPosition.__new__(cls)

    # @typing.override
    def __init__(
        self,
        *,
        position_side: PositionSide | None = None,
        reduce_only: bool = False,
        close_position: bool = False,
    ) -> None:
        _OrderPosition.position_side.__set__(self, position_side)
        _OrderPosition.reduce_only.__set__(self, reduce_only)
        _OrderPosition.close_position.__set__(self, close_position)

    # @typing.override
    @property
    def position_side(self) -> PositionSide | None:
        """Hedge-mode leg targeted by the order.

        ``None`` uses one-way mode semantics.
        """
        value = _OrderPosition.position_side.__get__(self, type(self))
        return None if value is None else PositionSide(value)

    # @typing.override
    @property
    def reduce_only(self) -> bool:
        """Restricts the order to exposure-reducing execution only."""
        return _OrderPosition.reduce_only.__get__(self, type(self))

    # @typing.override
    @property
    def close_position(self) -> bool:
        """Marks intent to close the entire open position for the targeted
        leg/symbol.
        """
        return _OrderPosition.close_position.__get__(self, type(self))

    def __repr__(self) -> str:
        return _OrderPosition.__repr__(self)


class OrderMargin(_OrderMargin):
    """Margin configuration parameters."""

    # @typing.override
    def __new__(cls, *args: typing.Any, **kwargs: typing.Any) -> OrderMargin:
        _ = args, kwargs
        return _OrderMargin.__new__(cls)

    # @typing.override
    def __init__(
        self,
        *,
        leverage: Leverage | int | float | None = None,
        collateral_asset: Asset | None = None,
        auto_borrow: bool = False,
    ) -> None:
        _OrderMargin.leverage.__set__(self, leverage)
        _OrderMargin.collateral_asset.__set__(
            self,
            collateral_asset,
        )
        _OrderMargin.auto_borrow.__set__(self, auto_borrow)

    # @typing.override
    @property
    def leverage(self) -> Leverage | None:
        """Per-order leverage target used for margin requirement calculation.

        ``None`` means "use integration/account default leverage configuration".
        """
        return _OrderMargin.leverage.__get__(self, type(self))

    # @typing.override
    @property
    def collateral_asset(self) -> Asset | None:
        """Collateral currency intended to fund this specific order.

        ``None`` means "use default collateral asset selected by integration".
        """
        value = _OrderMargin.collateral_asset.__get__(self, type(self))
        return value

    # @typing.override
    @property
    def auto_borrow(self) -> bool:
        """Whether temporary collateral shortage may be covered by auto-borrow.

        Defaults to ``False``.
        """
        return _OrderMargin.auto_borrow.__get__(self, type(self))

    def __repr__(self) -> str:
        return _OrderMargin.__repr__(self)


class OrderReview(_OrderReview):
    """Review flags supplied by the caller for a pre-trade run.

    The engine reads ``confirmed`` and ``already_held`` through its order
    review reader. For a confirmed order, every policy instance still runs
    and the engine discards review marks. Reject-mode instances and evaluation
    failures still reject.
    ``already_held`` is the caller's assertion that Spot Funds already holds
    this order's funds from an earlier committed review.
    """

    # @typing.override
    def __new__(cls, *args: typing.Any, **kwargs: typing.Any) -> OrderReview:
        _ = args, kwargs
        return _OrderReview.__new__(cls)

    # @typing.override
    def __init__(self, *, confirmed: bool = False, already_held: bool = False) -> None:
        _OrderReview.confirmed.__set__(self, confirmed)
        _OrderReview.already_held.__set__(self, already_held)

    # @typing.override
    @property
    def confirmed(self) -> bool:
        """Whether the caller has confirmed the order. Defaults to ``False``."""
        return _OrderReview.confirmed.__get__(self, type(self))

    # @typing.override
    @property
    def already_held(self) -> bool:
        """Whether the caller asserts that Spot Funds already holds this order's
        funds from an earlier committed review.

        Defaults to ``False``.
        """
        return _OrderReview.already_held.__get__(self, type(self))


class Order(_Order):
    """
    Extensible order model accepted by ``openpit.Engine.start_pre_trade``.

    All groups are optional. The engine's built-in policies validate at
    runtime that the groups they need are present and produce a standard
    ``MissingRequiredField`` reject when they are not.

    Snapshot semantics:
    When an order is submitted to the engine, an internal snapshot of its
    current group fields is created for policy evaluation. Later mutations of
    the same ``Order`` object do not affect that in-flight evaluation.
    """

    # @typing.override
    def __new__(cls, *args: typing.Any, **kwargs: typing.Any) -> Order:
        _ = args, kwargs
        return _Order.__new__(cls)

    # @typing.override
    def __init__(
        self,
        *,
        operation: OrderOperation | None = None,
        position: OrderPosition | None = None,
        margin: OrderMargin | None = None,
        review: OrderReview | None = None,
    ) -> None:
        # Structural checks for aggregate groups stay at Python boundary to keep
        # explicit API-contract errors for wrong wrapper types.
        _require_instance(operation, OrderOperation, name="operation")
        _require_instance(position, OrderPosition, name="position")
        _require_instance(margin, OrderMargin, name="margin")
        _require_instance(review, OrderReview, name="review")
        _Order.operation.__set__(self, operation)
        _Order.position.__set__(self, position)
        _Order.margin.__set__(self, margin)
        _Order.review.__set__(self, review)
        self.__dict__["_py_operation"] = operation
        self.__dict__["_py_position"] = position
        self.__dict__["_py_margin"] = margin
        self.__dict__["_py_review"] = review

    # @typing.override
    @property
    def operation(self) -> OrderOperation | None:
        """Main operation parameters group."""
        return self.__dict__.get("_py_operation")

    # @typing.override
    @property
    def position(self) -> OrderPosition | None:
        """Position management parameters group."""
        return self.__dict__.get("_py_position")

    # @typing.override
    @property
    def margin(self) -> OrderMargin | None:
        """Margin configuration parameters group."""
        return self.__dict__.get("_py_margin")

    # @typing.override
    @property
    def review(self) -> OrderReview | None:
        """Pre-trade review group.

        When absent, the order is unconfirmed and not held.
        """
        return self.__dict__.get("_py_review")

    def __repr__(self) -> str:
        return _Order.__repr__(self)


class ExecutionReportOperation(_ExecutionReportOperation):
    """Main operation parameters reported by the execution."""

    # @typing.override
    def __new__(
        cls, *args: typing.Any, **kwargs: typing.Any
    ) -> ExecutionReportOperation:
        _ = args, kwargs
        return _ExecutionReportOperation.__new__(cls)

    # @typing.override
    def __init__(
        self,
        *,
        instrument: Instrument,
        side: Side,
        account_id: AccountId,
    ) -> None:
        # Structural aggregate check is intentionally kept in Python so
        # aggregate misuse fails with a clear contract error instead of
        # indirect attribute/field errors during aggregation.
        _require_instance(instrument, Instrument, name="instrument")
        _ExecutionReportOperation.underlying_asset.__set__(
            self, instrument.underlying_asset
        )
        _ExecutionReportOperation.settlement_asset.__set__(
            self, instrument.settlement_asset
        )
        _ExecutionReportOperation.account_id.__set__(self, account_id)
        _ExecutionReportOperation.side.__set__(self, side)
        self.__dict__["_py_instrument"] = instrument

    @property
    def instrument(self) -> Instrument:
        """Traded instrument."""
        return self.__dict__["_py_instrument"]

    # @typing.override
    @property
    def account_id(self) -> AccountId:
        """Account identifier associated with the execution report."""
        return _ExecutionReportOperation.account_id.__get__(self, type(self))

    # @typing.override
    @property
    def side(self) -> Side:
        """Economic direction of the reported execution event."""
        return _ExecutionReportOperation.side.__get__(self, type(self))

    def __repr__(self) -> str:
        return _ExecutionReportOperation.__repr__(self)


class FinancialImpact(_FinancialImpact):
    """Financial impact parameters reported by the execution."""

    # @typing.override
    def __new__(cls, *args: typing.Any, **kwargs: typing.Any) -> FinancialImpact:
        return _FinancialImpact.__new__(cls, *args, **kwargs)

    # @typing.override
    def __init__(self, *, pnl: Pnl, fee: Fee) -> None:
        _FinancialImpact.pnl.__set__(self, pnl)
        _FinancialImpact.fee.__set__(self, fee)

    # @typing.override
    @property
    def pnl(self) -> Pnl:
        """Realized trading result contributed by this report.

        Positive values for gains, negative values for losses.
        """
        return _FinancialImpact.pnl.__get__(self, type(self))

    # @typing.override
    @property
    def fee(self) -> Fee:
        """Fee or rebate associated with this report event.

        Negative values for fees, positive values for rebates.
        """
        return _FinancialImpact.fee.__get__(self, type(self))

    def __repr__(self) -> str:
        return _FinancialImpact.__repr__(self)


class ExecutionReportFillDetails(_ExecutionReportFillDetails):
    """Trade reported by the execution."""

    # @typing.override
    def __new__(
        cls, *args: typing.Any, **kwargs: typing.Any
    ) -> ExecutionReportFillDetails:
        if "fee" in kwargs:
            _require_instance(kwargs["fee"], MonetaryAmount, name="fee")
        return _ExecutionReportFillDetails.__new__(cls, *args, **kwargs)

    # @typing.override
    def __init__(
        self,
        *,
        last_trade: Trade | None = None,
        fee: MonetaryAmount | None = None,
        remaining_reserved_quantity: Quantity | None = None,
        lock: Lock,
        is_final: bool | None = None,
    ) -> None:
        _require_instance(fee, MonetaryAmount, name="fee")
        _ExecutionReportFillDetails.last_trade.__set__(self, last_trade)
        _ExecutionReportFillDetails.fee.__set__(self, fee)
        _ExecutionReportFillDetails.remaining_reserved_quantity.__set__(
            self, remaining_reserved_quantity
        )
        _ExecutionReportFillDetails.lock.__set__(self, lock)
        _ExecutionReportFillDetails.is_final.__set__(self, is_final)

    # @typing.override
    @property
    def last_trade(self) -> Trade | None:
        """Actual execution trade."""
        value = _ExecutionReportFillDetails.last_trade.__get__(self, type(self))
        if value is None:
            return None
        return Trade(price=value.price, quantity=value.quantity)

    # @typing.override
    @property
    def fee(self) -> MonetaryAmount | None:
        """Fee amount and currency reported for this fill."""
        return _ExecutionReportFillDetails.fee.__get__(self, type(self))

    # @typing.override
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
        return _ExecutionReportFillDetails.remaining_reserved_quantity.__get__(
            self, type(self)
        )

    # @typing.override
    @property
    def lock(self) -> Lock:
        """Order lock payload."""
        # Lazy import avoids runtime import cycles between core and pretrade
        # modules.
        from .pretrade import Lock as _PythonLock

        value = _ExecutionReportFillDetails.lock.__get__(self, type(self))
        return _PythonLock(value)

    # @typing.override
    @property
    def is_final(self) -> bool | None:
        """Whether this report closes the order's report stream.

        The order is filled, cancelled, or rejected.
        """
        return _ExecutionReportFillDetails.is_final.__get__(self, type(self))

    def __repr__(self) -> str:
        return _ExecutionReportFillDetails.__repr__(self)


class ExecutionReportPositionImpact(_ExecutionReportPositionImpact):
    """Position impact parameters reported by the execution."""

    # @typing.override
    def __new__(
        cls, *args: typing.Any, **kwargs: typing.Any
    ) -> ExecutionReportPositionImpact:
        _ = args, kwargs
        return _ExecutionReportPositionImpact.__new__(cls)

    # @typing.override
    def __init__(
        self,
        *,
        position_effect: PositionEffect | None = None,
        position_side: PositionSide | None = None,
    ) -> None:
        _ExecutionReportPositionImpact.position_effect.__set__(self, position_effect)
        _ExecutionReportPositionImpact.position_side.__set__(self, position_side)

    # @typing.override
    @property
    def position_effect(self) -> PositionEffect | None:
        """Whether this execution opened or closed exposure."""
        value = _ExecutionReportPositionImpact.position_effect.__get__(self, type(self))
        return value

    # @typing.override
    @property
    def position_side(self) -> PositionSide | None:
        """Hedge-mode leg affected by this execution, when provided."""
        value = _ExecutionReportPositionImpact.position_side.__get__(self, type(self))
        return value

    def __repr__(self) -> str:
        return _ExecutionReportPositionImpact.__repr__(self)


class ExecutionReport(_ExecutionReport):
    """
    Extensible execution-report model consumed by post-trade policies.

    All groups are optional. Policies that need specific data validate
    group presence at runtime.

    Snapshot semantics:
    When ``Engine.apply_execution_report(...)`` is called, a snapshot of the
    report groups is captured for processing. Mutating the same object after
    the call does not alter the already-submitted report.
    """

    # @typing.override
    def __new__(cls, *args: typing.Any, **kwargs: typing.Any) -> ExecutionReport:
        _ = args, kwargs
        return _ExecutionReport.__new__(cls)

    # @typing.override
    def __init__(
        self,
        *,
        operation: ExecutionReportOperation | None = None,
        financial_impact: FinancialImpact | None = None,
        fill: ExecutionReportFillDetails | None = None,
        position_impact: ExecutionReportPositionImpact | None = None,
    ) -> None:
        # Structural checks for aggregate groups stay at Python boundary to keep
        # explicit API-contract errors for wrong wrapper types.
        _require_instance(operation, ExecutionReportOperation, name="operation")
        _require_instance(financial_impact, FinancialImpact, name="financial_impact")
        _require_instance(fill, ExecutionReportFillDetails, name="fill")
        _require_instance(
            position_impact, ExecutionReportPositionImpact, name="position_impact"
        )
        _ExecutionReport.operation.__set__(self, operation)
        _ExecutionReport.financial_impact.__set__(self, financial_impact)
        _ExecutionReport.fill.__set__(self, fill)
        _ExecutionReport.position_impact.__set__(self, position_impact)
        self.__dict__["_py_operation"] = operation
        self.__dict__["_py_financial_impact"] = financial_impact
        self.__dict__["_py_fill"] = fill
        self.__dict__["_py_position_impact"] = position_impact

    # @typing.override
    @property
    def operation(self) -> ExecutionReportOperation | None:
        """Main operation parameters group."""
        return self.__dict__.get("_py_operation")

    # @typing.override
    @property
    def financial_impact(self) -> FinancialImpact | None:
        """Financial impact parameters group."""
        return self.__dict__.get("_py_financial_impact")

    # @typing.override
    @property
    def fill(self) -> ExecutionReportFillDetails | None:
        """Fill details group."""
        return self.__dict__.get("_py_fill")

    # @typing.override
    @property
    def position_impact(self) -> ExecutionReportPositionImpact | None:
        """Position impact data group."""
        return self.__dict__.get("_py_position_impact")

    def __repr__(self) -> str:
        return _ExecutionReport.__repr__(self)


def __getattr__(name: str) -> typing.Any:
    account_adjustment_names = {
        "AccountAdjustment": "Adjustment",
        "AccountAdjustmentAccountPnlOperation": "AccountPnlOperation",
        "AccountAdjustmentAmount": "Amount",
        "AccountAdjustmentBalanceOperation": "BalanceOperation",
        "AccountAdjustmentBounds": "Bounds",
        "AccountAdjustmentPositionOperation": "PositionOperation",
        "AccountAdjustmentShortProceeds": "ShortProceeds",
    }
    if name in account_adjustment_names:
        from . import account_adjustment

        return getattr(account_adjustment, account_adjustment_names[name])
    raise AttributeError(name)


if typing.TYPE_CHECKING:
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
__all__ = [
    "AccountAdjustment",
    "AccountAdjustmentAccountPnlOperation",
    "AccountAdjustmentAmount",
    "AccountAdjustmentBalanceOperation",
    "AccountAdjustmentBounds",
    "AccountAdjustmentContext",
    "AccountAdjustmentPositionOperation",
    "AccountAdjustmentShortProceeds",
    "AccountControl",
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
