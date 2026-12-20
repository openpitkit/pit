from __future__ import annotations

from .core import Instrument
from .param import (
    AdjustmentAmount,
    Asset,
    CashFlow,
    Leverage,
    Pnl,
    PositionMode,
    PositionSize,
    Price,
)
from .pretrade import PnlHaltReason

class Amount:
    """Grouped balance/held/incoming adjustment payload."""

    def __init__(
        self,
        *,
        balance: AdjustmentAmount | None = None,
        held: AdjustmentAmount | None = None,
        incoming: AdjustmentAmount | None = None,
    ) -> None: ...
    @property
    def balance(self) -> AdjustmentAmount | None:
        """Actual resulting balance/position value."""

    @property
    def held(self) -> AdjustmentAmount | None:
        """Amount earmarked for outgoing settlement.

        Unavailable for immediate use.
        """

    @property
    def incoming(self) -> AdjustmentAmount | None:
        """Amount in-flight for incoming acquisition and not yet finalized."""

class ShortProceeds:
    """Correction of the short-sale proceeds held for an open short.

    The proceeds in another asset from the part of a sale that takes a position
    below zero are held apart from free funds, per currency, until the short is
    covered or closed. Only an asset with an open short may hold proceeds, and
    the resulting amount must not be negative; the engine rejects the
    adjustment otherwise.
    """

    def __new__(
        cls,
        *,
        currency: Asset,
        amount: AdjustmentAmount,
        cost_basis: CashFlow | None = None,
    ) -> ShortProceeds: ...
    @property
    def currency(self) -> Asset:
        """Currency the proceeds are held in."""

    @property
    def amount(self) -> AdjustmentAmount:
        """Absolute amount or delta to apply to the held proceeds."""

    @property
    def cost_basis(self) -> CashFlow | None:
        """Cost in account currency of the whole resulting amount.

        None keeps the cost per unit; from nothing the cost is unknown.
        Store it with the proceeds: without it, a cover after a restart halts
        account P&L, unless the proceeds are in account currency: those always
        cost their own amount, whatever this field states.
        """

class BalanceOperation:
    """Direct physical balance adjustment."""

    def __init__(
        self,
        *,
        asset: Asset,
        average_entry_price: Price | None = None,
        realized_pnl: Pnl | PnlHaltReason | None = None,
        short_proceeds: ShortProceeds | None = None,
    ) -> None: ...
    @property
    def asset(self) -> Asset: ...
    @property
    def average_entry_price(self) -> Price | None:
        """Optional account-currency cost basis force-set.

        The value is caller supplied; no FX is applied. Without it, a change on
        the same side keeps the average, a flat result clears it, and a change
        of sign of ``available + held`` loses the cost basis; the effective
        account currency then gets 1 if it had an average. A slot without an
        average stays without one. A halted PnL in the same record always
        clears the average, even one sent with it. Send balance, held and
        average of one asset in one record: the sign is compared per record.
        """

    @property
    def realized_pnl(self) -> Pnl | PnlHaltReason | None:
        """Optional account-currency realized PnL replacement or halt."""

    @property
    def short_proceeds(self) -> ShortProceeds | None:
        """Optional correction of the short-sale proceeds held for the asset."""

class PositionOperation:
    """Direct derivatives-like position adjustment."""

    def __init__(
        self,
        *,
        instrument: Instrument,
        collateral_asset: Asset,
        average_entry_price: Price,
        mode: PositionMode,
        leverage: Leverage | int | float | None = None,
    ) -> None: ...
    @property
    def instrument(self) -> Instrument: ...
    @property
    def collateral_asset(self) -> Asset: ...
    @property
    def average_entry_price(self) -> Price:
        """Account-currency average entry price for the adjusted position state.

        The value is caller supplied; no FX is applied.
        """

    @property
    def mode(self) -> PositionMode:
        """Netting vs hedged position representation."""

    @property
    def leverage(self) -> Leverage | None:
        """Optional leverage snapshot or setting for the adjustment."""

class AccountPnlOperation:
    """Direct account-wide PnL state adjustment."""

    def __init__(self, *, state: Pnl | PnlHaltReason) -> None: ...
    @property
    def state(self) -> Pnl | PnlHaltReason:
        """Replacement account PnL value or explicit halt reason."""

class Bounds:
    """Optional post-adjustment inclusive limits."""

    def __init__(
        self,
        *,
        balance_upper: PositionSize | None = None,
        balance_lower: PositionSize | None = None,
        held_upper: PositionSize | None = None,
        held_lower: PositionSize | None = None,
        incoming_upper: PositionSize | None = None,
        incoming_lower: PositionSize | None = None,
    ) -> None: ...
    @property
    def balance_upper(self) -> PositionSize | None:
        """Allowed post-adjustment inclusive upper bound for balance."""

    @property
    def balance_lower(self) -> PositionSize | None:
        """Allowed post-adjustment inclusive lower bound for balance."""

    @property
    def held_upper(self) -> PositionSize | None:
        """Allowed post-adjustment inclusive upper bound for held."""

    @property
    def held_lower(self) -> PositionSize | None:
        """Allowed post-adjustment inclusive lower bound for held."""

    @property
    def incoming_upper(self) -> PositionSize | None:
        """Allowed post-adjustment inclusive upper bound for incoming."""

    @property
    def incoming_lower(self) -> PositionSize | None:
        """Allowed post-adjustment inclusive lower bound for incoming."""

class Adjustment:
    """Extensible non-trading account-adjustment model."""

    def __init__(
        self,
        *,
        operation: (
            BalanceOperation | PositionOperation | AccountPnlOperation | None
        ) = None,
        amount: Amount | None = None,
        bounds: Bounds | None = None,
    ) -> None: ...
    @property
    def operation(
        self,
    ) -> BalanceOperation | PositionOperation | AccountPnlOperation | None: ...
    @property
    def amount(self) -> Amount | None: ...
    @property
    def bounds(self) -> Bounds | None: ...

__all__ = [
    "AccountPnlOperation",
    "Adjustment",
    "Amount",
    "BalanceOperation",
    "Bounds",
    "PositionOperation",
]
