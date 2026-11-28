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

"""Typing stubs for the native ``openpit._openpit`` extension module."""

from __future__ import annotations

import datetime
import decimal
import typing

from . import param, pretrade
from .pretrade import Policy

def _reject_code_is_evaluation_failure(value: str) -> bool: ...

class _AccountInfo(typing.Protocol):
    """Any object that exposes an ``account_group`` property.

    Engine contexts (``Context``, ``PostTradeContext``,
    ``AccountAdjustmentContext``) satisfy this protocol automatically via their
    ``account_group`` property.  A minimal stub for testing::

        class _Stub:
            @property
            def account_group(self) -> AccountGroupId | None:
                return None
    """

    @property
    def account_group(self) -> AccountGroupId | None: ...

class _Mutation(typing.Protocol):
    """Finalizing commit and rollback callbacks for eagerly applied state."""

    commit: typing.Callable[[], None]
    rollback: typing.Callable[[], None]

_ROUNDING_STRATEGY_DEFAULT: str
_ROUNDING_STRATEGY_BANKER: str
_ROUNDING_STRATEGY_CONSERVATIVE_PROFIT: str
_ROUNDING_STRATEGY_CONSERVATIVE_LOSS: str
_LEVERAGE_SCALE: int
_LEVERAGE_MIN: int
_LEVERAGE_MAX: int
_LEVERAGE_STEP: float

def _validate_asset(value: str) -> None: ...
def _check_review_rule_level(rule: object, level: str) -> None: ...

class RejectError(Exception):
    """Base exception type raised by the library."""

class ParamError(ValueError):
    """Numeric parameter validation and arithmetic error."""

class MarketDataError(Exception):
    """Base exception for market-data read failures."""

class UnknownInstrument(MarketDataError):
    """Requested market-data instrument is not registered."""

class QuoteUnavailable(MarketDataError):
    """No usable quote is available."""

class QuoteExpired(MarketDataError):
    """The selected quote aged past TTL.

    The stale quote selected before the TTL check is available as ``quote``.
    """

    quote: Quote

class AlreadyRegistered(Exception):
    """Instrument is already registered."""

    instrument: Instrument

class RegistrationError(Exception):
    """Explicit market-data registration conflicts with existing state."""

    instrument: Instrument | None
    instrument_id: InstrumentId | None

class UnknownInstrumentId(Exception):
    """Instrument id is unknown to the market-data service."""

    instrument_id: InstrumentId

class ReferenceBookRegistrationError(Exception):
    """Reference-book registration conflicts with existing state."""

    instrument: Instrument | None
    instrument_id: InstrumentId | None

class UnknownReferenceBookInstrumentId(Exception):
    """Instrument id is unknown to the reference book."""

    instrument_id: InstrumentId

class AccountGroupRegistrationError(Exception):
    """Account-group registration conflicts with existing state."""

class AccountBlockError(Exception):
    """Admin block/unblock operation failed."""

class ConfigureErrorKind:
    """Classifies why a runtime policy reconfiguration failed.

    Integer values are stable and match the C ``OpenPitConfigureErrorKind``
    discriminants.
    """

    UNKNOWN: typing.ClassVar[ConfigureErrorKind]
    """No registered policy carries the requested name."""
    TYPE_MISMATCH: typing.ClassVar[ConfigureErrorKind]
    """The named policy exists but its settings type differs from the target."""
    VALIDATION: typing.ClassVar[ConfigureErrorKind]
    """The update was rejected; the prior value still applies."""

class PolicyConfigureError(Exception):
    """Runtime policy reconfiguration failed.

    Raised by ``Configurator`` methods when the policy name is unknown,
    has the wrong type, the new settings fail validation, or configuration is
    re-entered on the same thread.
    """

    kind: ConfigureErrorKind
    """Classifies the configuration failure."""

class InstrumentId:
    """Stable identifier shared by OpenPit subsystems."""

    def __init__(self, value: int) -> None: ...
    @property
    def value(self) -> int: ...
    def __eq__(self, other: object) -> bool: ...
    def __ne__(self, other: object) -> bool: ...
    def __hash__(self) -> int: ...
    def __repr__(self) -> str: ...

class SettlementUnit:
    """Unit used to express a settlement delay."""

    BUSINESS_DAYS: typing.ClassVar[SettlementUnit]
    CALENDAR_DAYS: typing.ClassVar[SettlementUnit]

class SettlementLag:
    """Settlement delay for one delivery or payment leg."""

    def __init__(self, n: int, unit: SettlementUnit) -> None: ...
    @property
    def n(self) -> int: ...
    @property
    def unit(self) -> SettlementUnit: ...

class SettlementScheme:
    """Independent delivery and payment settlement delays."""

    def __init__(self, delivery: SettlementLag, payment: SettlementLag) -> None: ...
    @staticmethod
    def uniform(n: int) -> SettlementScheme: ...
    @property
    def delivery(self) -> SettlementLag: ...
    @property
    def payment(self) -> SettlementLag: ...

class ReferenceBook:
    """Instrument registry and typed reference attributes."""

    def __init__(self) -> None: ...
    def register(self, instrument: typing.Any) -> InstrumentId: ...
    def register_with_id(
        self, instrument: typing.Any, instrument_id: InstrumentId
    ) -> InstrumentId: ...
    def resolve(self, instrument: typing.Any) -> InstrumentId | None: ...
    def set_settlement_scheme(
        self, instrument_id: InstrumentId, settlement_scheme: SettlementScheme
    ) -> None: ...
    def clear_settlement_scheme(self, instrument_id: InstrumentId) -> None: ...
    def settlement_scheme(
        self, instrument_id: InstrumentId
    ) -> SettlementScheme | None: ...

class QuoteTtl:
    """Quote lifetime policy."""

    @staticmethod
    def infinite() -> QuoteTtl: ...
    @staticmethod
    def within(duration: datetime.timedelta) -> QuoteTtl: ...

class Quote:
    """Market snapshot with optional mark, bid, and ask prices."""

    def __init__(
        self,
        *,
        mark: Price | decimal.Decimal | str | int | float | None = None,
        bid: Price | decimal.Decimal | str | int | float | None = None,
        ask: Price | decimal.Decimal | str | int | float | None = None,
    ) -> None: ...
    @property
    def mark(self) -> Price | None: ...
    @property
    def bid(self) -> Price | None: ...
    @property
    def ask(self) -> Price | None: ...
    def __eq__(self, other: object) -> bool: ...

class QuoteResolution:
    """Controls which quote buckets a read may fall through to."""

    ACCOUNT_ONLY: typing.ClassVar[QuoteResolution]
    """Consult only the per-account bucket."""
    ACCOUNT_THEN_GROUP: typing.ClassVar[QuoteResolution]
    """Consult the per-account bucket, then the account's group bucket."""
    ACCOUNT_THEN_GROUP_THEN_DEFAULT: typing.ClassVar[QuoteResolution]
    """Consult the account, group, and default buckets in that order.

    The default bucket holds "everyone-else" quotes.
    """

    def __eq__(self, other: object) -> bool: ...
    def __hash__(self) -> int: ...

class MarketDataService:
    """Live market-data service."""

    def register(self, instrument: Instrument) -> InstrumentId: ...
    def register_with_ttl(
        self,
        instrument: Instrument,
        ttl: QuoteTtl,
    ) -> InstrumentId: ...
    def register_with_id(
        self,
        instrument: Instrument,
        id: InstrumentId,
    ) -> InstrumentId: ...
    def register_with_id_and_ttl(
        self,
        instrument: Instrument,
        id: InstrumentId,
        ttl: QuoteTtl,
    ) -> InstrumentId: ...
    # ── TTL setters / clearers ────────────────────────────────────────────────
    def set_account_ttl(self, account_id: AccountId, ttl: QuoteTtl) -> None: ...
    def clear_account_ttl(self, account_id: AccountId) -> None: ...
    def set_account_group_ttl(
        self, account_group_id: AccountGroupId, ttl: QuoteTtl
    ) -> None:
        """Set the TTL override for the given account group.

        Passing ``AccountGroupId.DEFAULT`` targets the service-level
        default-group TTL (the "everyone-else" bucket).
        """

    def clear_account_group_ttl(self, account_group_id: AccountGroupId) -> None:
        """Clear the TTL override for the given account group.

        Passing ``AccountGroupId.DEFAULT`` targets the service-level
        default-group TTL (the "everyone-else" bucket).
        """

    def set_instrument_ttl(
        self, instrument_id: InstrumentId, ttl: QuoteTtl
    ) -> None: ...
    def clear_instrument_ttl(self, instrument_id: InstrumentId) -> None: ...
    def set_instrument_account_ttl(
        self,
        instrument_id: InstrumentId,
        account_id: AccountId,
        ttl: QuoteTtl,
    ) -> None: ...
    def clear_instrument_account_ttl(
        self,
        instrument_id: InstrumentId,
        account_id: AccountId,
    ) -> None: ...
    def set_instrument_account_group_ttl(
        self,
        instrument_id: InstrumentId,
        account_group_id: AccountGroupId,
        ttl: QuoteTtl,
    ) -> None:
        """Set the per-instrument TTL override for the given account group.

        Passing ``AccountGroupId.DEFAULT`` targets the instrument-level
        default-group TTL (the "everyone-else" bucket for this instrument).
        """

    def clear_instrument_account_group_ttl(
        self,
        instrument_id: InstrumentId,
        account_group_id: AccountGroupId,
    ) -> None:
        """Clear the per-instrument TTL override for the given account group.

        Passing ``AccountGroupId.DEFAULT`` targets the instrument-level
        default-group TTL (the "everyone-else" bucket for this instrument).
        """
    # ── Clear ─────────────────────────────────────────────────────────────────
    def clear(self, instrument_id: InstrumentId) -> None: ...
    # ── Push (default bucket) ─────────────────────────────────────────────────
    def push(
        self,
        instrument_id: InstrumentId,
        quote: Quote,
        source_age: datetime.timedelta,
    ) -> None:
        """Publish a quote and clamp negative source_age to zero."""

    def push_by_instrument(
        self,
        instrument: Instrument,
        quote: Quote,
        source_age: datetime.timedelta,
    ) -> InstrumentId: ...
    # ── Targeted fan-out push ─────────────────────────────────────────────────
    def push_for(
        self,
        instrument_id: InstrumentId,
        quote: Quote,
        source_age: datetime.timedelta,
        account_ids: typing.Iterable[AccountId],
        account_group_ids: typing.Iterable[AccountGroupId],
    ) -> None:
        """Push one quote observation to specific accounts and/or groups.

        To target the default ("everyone-else") bucket, include
        ``AccountGroupId.DEFAULT`` in ``account_group_ids``.
        Negative ``source_age`` is clamped to zero.
        """
    # ── Get ───────────────────────────────────────────────────────────────────
    def get(
        self,
        instrument_id: InstrumentId,
        account_id: AccountId,
        account_info: _AccountInfo,
        resolution: QuoteResolution,
    ) -> Quote:
        """Return the best available quote for the instrument.

        Raises:
            QuoteExpired: when the quote exists but its TTL has elapsed;
                the stale quote is available as ``exception.quote``.
        """

    def get_optional(
        self,
        instrument_id: InstrumentId,
        account_id: AccountId,
        account_info: _AccountInfo,
        resolution: QuoteResolution,
    ) -> Quote | None: ...
    # ── Resolve ───────────────────────────────────────────────────────────────
    def resolve(self, instrument: Instrument) -> InstrumentId | None: ...

class MarketDataBuilder:
    """Builder for a market-data service.

    Obtain via ``SyncedEngineBuilder.market_data(default_ttl)`` or
    ``ReadyEngineBuilder.market_data(default_ttl)``. Do not construct directly.
    """

    def no_sync(self) -> MarketDataBuilder:
        """Downgrade to no-sync mode (no-op locks, zero overhead).

        Use only when the market-data service is written from a single thread
        and never read concurrently. Returns ``self`` for chaining.
        """
        ...

    def full_sync(self) -> MarketDataBuilder:
        """Enable full synchronization with locks for concurrent feeds.

        No-op when already Full. Returns ``self`` for chaining.
        """
        ...

    def build(self) -> MarketDataService: ...

class Reject:
    """Reject or review mark returned by pre-trade checks."""

    @property
    def code(self) -> str:
        """Reject code string."""

    @property
    def reason(self) -> str:
        """Human-readable reason."""

    @property
    def details(self) -> str:
        """Additional reject details."""

    @property
    def policy(self) -> str:
        """Policy name that produced the reject."""

    @property
    def scope(self) -> str:
        """Reject scope (``order`` or ``account``)."""

    @property
    def mode(self) -> str:
        """Enforcement mode for the pre-trade start and main stages.

        Returns ``"Reject"``, ``"ReviewWithHold"``, or ``"ReviewWithoutHold"``.
        Both stages report evaluation failures as ``"Reject"``.
        Any account-adjustment entry rejects the batch and is reported as
        ``"Reject"``. Drop copy applies bookkeeping in every mode,
        aborts on evaluation failures, and omits review marks and their
        account blocks.
        """

    @property
    def user_data(self) -> int:
        """Opaque caller-defined integer token. ``0`` means "not set". The SDK
        never
        inspects, dereferences, or frees it."""

class Leverage:
    """Per-order leverage multiplier."""

    SCALE: typing.ClassVar[int]
    MIN: typing.ClassVar[int]
    MAX: typing.ClassVar[int]
    STEP: typing.ClassVar[float]

    def __init__(self, value: int | float) -> None:
        """WARNING: passing ``float`` is imprecise and may yield inconsistent
        results across platforms; prefer ``int`` or ``from_int``."""

    @staticmethod
    def from_int(value: int) -> Leverage: ...
    @staticmethod
    def from_float(value: float) -> Leverage:
        """WARNING: float inputs are imprecise and may yield inconsistent
        results across platforms; prefer ``from_int`` with an integer value."""

    @property
    def value(self) -> float: ...
    def calculate_margin_required(
        self,
        notional: Notional | decimal.Decimal | str | int | float,
    ) -> Notional: ...

class AccountId:
    """Type-safe account identifier."""

    @staticmethod
    def from_int(value: int) -> AccountId: ...
    @staticmethod
    def from_string(value: str) -> AccountId: ...
    @property
    def value(self) -> int: ...
    def __eq__(self, other: object) -> bool: ...
    def __ne__(self, other: object) -> bool: ...
    def __hash__(self) -> int: ...
    def __repr__(self) -> str: ...

class AccountGroupId:
    """Type-safe account-group identifier."""

    DEFAULT: typing.ClassVar[AccountGroupId]
    """The reserved default group an account belongs to until assigned."""

    @staticmethod
    def from_int(value: int) -> AccountGroupId:
        """Raise ``ValueError`` for the reserved default group (0).

        Raise ``OverflowError`` for values outside ``1..=4294967295``.
        """

    @staticmethod
    def from_string(value: str) -> AccountGroupId: ...
    @property
    def value(self) -> int: ...
    def __eq__(self, other: object) -> bool: ...
    def __ne__(self, other: object) -> bool: ...
    def __hash__(self) -> int: ...
    def __repr__(self) -> str: ...

class Quantity:
    """Instrument quantity value type."""

    ZERO: typing.ClassVar[Quantity]

    def __init__(self, value: decimal.Decimal | str | int | float) -> None:
        """WARNING: passing ``float`` is imprecise and may yield inconsistent
        results across platforms; prefer ``str`` or ``decimal.Decimal``."""

    @staticmethod
    def from_decimal(value: decimal.Decimal) -> Quantity: ...
    @staticmethod
    def from_string(value: str) -> Quantity: ...
    @staticmethod
    def from_int(value: int) -> Quantity: ...
    @staticmethod
    def from_float(value: float) -> Quantity:
        """WARNING: float inputs are imprecise and may yield inconsistent
        results across platforms; prefer ``str`` or ``decimal.Decimal``."""

    @staticmethod
    def from_string_rounded(value: str, scale: int, strategy: str) -> Quantity: ...
    @staticmethod
    def from_float_rounded(value: float, scale: int, strategy: str) -> Quantity:
        """WARNING: float inputs are imprecise and may yield inconsistent
        results across platforms; prefer ``str`` or ``decimal.Decimal``."""

    @staticmethod
    def from_decimal_rounded(
        value: decimal.Decimal,
        scale: int,
        strategy: str,
    ) -> Quantity:
        """The Decimal must fit the core decimal exactly: at most 28 fractional
        digits and a mantissa within 96 bits; otherwise ParamError is raised.
        Quantize a wider Decimal first, for example a default-context division
        result such as ``Decimal(1) / Decimal(365)``."""

    @property
    def decimal(self) -> decimal.Decimal: ...
    def to_json_value(self) -> str: ...
    def calculate_volume(self, price: Price) -> Volume: ...
    def to_position_size(self) -> PositionSize: ...
    def __add__(self, other: Quantity) -> Quantity: ...
    def __sub__(self, other: Quantity) -> Quantity: ...
    def __mul__(self, other: int | float) -> Quantity: ...
    def __rmul__(self, other: int | float) -> Quantity: ...
    def __truediv__(self, other: int | float) -> Quantity: ...
    def __mod__(self, other: int | float) -> Quantity: ...

class Price:
    """Instrument price value type."""

    ZERO: typing.ClassVar[Price]

    def __init__(self, value: decimal.Decimal | str | int | float) -> None:
        """WARNING: passing ``float`` is imprecise and may yield inconsistent
        results across platforms; prefer ``str`` or ``decimal.Decimal``."""

    @staticmethod
    def from_decimal(value: decimal.Decimal) -> Price: ...
    @staticmethod
    def from_string(value: str) -> Price: ...
    @staticmethod
    def from_int(value: int) -> Price: ...
    @staticmethod
    def from_float(value: float) -> Price:
        """WARNING: float inputs are imprecise and may yield inconsistent
        results across platforms; prefer ``str`` or ``decimal.Decimal``."""

    @staticmethod
    def from_string_rounded(value: str, scale: int, strategy: str) -> Price: ...
    @staticmethod
    def from_float_rounded(value: float, scale: int, strategy: str) -> Price:
        """WARNING: float inputs are imprecise and may yield inconsistent
        results across platforms; prefer ``str`` or ``decimal.Decimal``."""

    @staticmethod
    def from_decimal_rounded(
        value: decimal.Decimal,
        scale: int,
        strategy: str,
    ) -> Price:
        """The Decimal must fit the core decimal exactly: at most 28 fractional
        digits and a mantissa within 96 bits; otherwise ParamError is raised.
        Quantize a wider Decimal first, for example a default-context division
        result such as ``Decimal(1) / Decimal(365)``."""

    @property
    def decimal(self) -> decimal.Decimal: ...
    def to_json_value(self) -> str: ...
    def calculate_volume(self, quantity: Quantity) -> Volume: ...
    def calculate_position_size(self, quantity: Quantity) -> PositionSize: ...
    def __add__(self, other: Price) -> Price: ...
    def __sub__(self, other: Price) -> Price: ...
    def __neg__(self) -> Price: ...
    def __mul__(self, other: int | float) -> Price: ...
    def __rmul__(self, other: int | float) -> Price: ...
    def __truediv__(self, other: int | float) -> Price: ...
    def __mod__(self, other: int | float) -> Price: ...

class Pnl:
    """Profit and loss value type."""

    ZERO: typing.ClassVar[Pnl]

    def __init__(self, value: decimal.Decimal | str | int | float) -> None:
        """WARNING: passing ``float`` is imprecise and may yield inconsistent
        results across platforms; prefer ``str`` or ``decimal.Decimal``."""

    @staticmethod
    def from_decimal(value: decimal.Decimal) -> Pnl: ...
    @staticmethod
    def from_string(value: str) -> Pnl: ...
    @staticmethod
    def from_int(value: int) -> Pnl: ...
    @staticmethod
    def from_float(value: float) -> Pnl:
        """WARNING: float inputs are imprecise and may yield inconsistent
        results across platforms; prefer ``str`` or ``decimal.Decimal``."""

    @staticmethod
    def from_string_rounded(value: str, scale: int, strategy: str) -> Pnl: ...
    @staticmethod
    def from_float_rounded(value: float, scale: int, strategy: str) -> Pnl:
        """WARNING: float inputs are imprecise and may yield inconsistent
        results across platforms; prefer ``str`` or ``decimal.Decimal``."""

    @staticmethod
    def from_decimal_rounded(
        value: decimal.Decimal,
        scale: int,
        strategy: str,
    ) -> Pnl:
        """The Decimal must fit the core decimal exactly: at most 28 fractional
        digits and a mantissa within 96 bits; otherwise ParamError is raised.
        Quantize a wider Decimal first, for example a default-context division
        result such as ``Decimal(1) / Decimal(365)``."""

    @staticmethod
    def from_fee(fee: Fee) -> Pnl: ...
    @property
    def decimal(self) -> decimal.Decimal: ...
    def to_json_value(self) -> str: ...
    def to_cash_flow(self) -> CashFlow: ...
    def to_position_size(self) -> PositionSize: ...
    def __add__(self, other: Pnl) -> Pnl: ...
    def __sub__(self, other: Pnl) -> Pnl: ...
    def __neg__(self) -> Pnl: ...
    def __mul__(self, other: int | float) -> Pnl: ...
    def __rmul__(self, other: int | float) -> Pnl: ...
    def __truediv__(self, other: int | float) -> Pnl: ...
    def __mod__(self, other: int | float) -> Pnl: ...

class Fee:
    """Fee value type."""

    ZERO: typing.ClassVar[Fee]

    def __init__(self, value: decimal.Decimal | str | int | float) -> None:
        """WARNING: passing ``float`` is imprecise and may yield inconsistent
        results across platforms; prefer ``str`` or ``decimal.Decimal``."""

    @staticmethod
    def from_decimal(value: decimal.Decimal) -> Fee: ...
    @staticmethod
    def from_string(value: str) -> Fee: ...
    @staticmethod
    def from_int(value: int) -> Fee: ...
    @staticmethod
    def from_float(value: float) -> Fee:
        """WARNING: float inputs are imprecise and may yield inconsistent
        results across platforms; prefer ``str`` or ``decimal.Decimal``."""

    @staticmethod
    def from_string_rounded(value: str, scale: int, strategy: str) -> Fee: ...
    @staticmethod
    def from_float_rounded(value: float, scale: int, strategy: str) -> Fee:
        """WARNING: float inputs are imprecise and may yield inconsistent
        results across platforms; prefer ``str`` or ``decimal.Decimal``."""

    @staticmethod
    def from_decimal_rounded(
        value: decimal.Decimal,
        scale: int,
        strategy: str,
    ) -> Fee:
        """The Decimal must fit the core decimal exactly: at most 28 fractional
        digits and a mantissa within 96 bits; otherwise ParamError is raised.
        Quantize a wider Decimal first, for example a default-context division
        result such as ``Decimal(1) / Decimal(365)``."""

    @property
    def decimal(self) -> decimal.Decimal: ...
    def to_json_value(self) -> str: ...
    def to_pnl(self) -> Pnl: ...
    def to_position_size(self) -> PositionSize: ...
    def to_cash_flow(self) -> CashFlow: ...
    def __add__(self, other: Fee) -> Fee: ...
    def __sub__(self, other: Fee) -> Fee: ...
    def __neg__(self) -> Fee: ...
    def __mul__(self, other: int | float) -> Fee: ...
    def __rmul__(self, other: int | float) -> Fee: ...
    def __truediv__(self, other: int | float) -> Fee: ...
    def __mod__(self, other: int | float) -> Fee: ...

class Volume:
    """Notional volume value type."""

    ZERO: typing.ClassVar[Volume]

    def __init__(self, value: decimal.Decimal | str | int | float) -> None:
        """WARNING: passing ``float`` is imprecise and may yield inconsistent
        results across platforms; prefer ``str`` or ``decimal.Decimal``."""

    @staticmethod
    def from_decimal(value: decimal.Decimal) -> Volume: ...
    @staticmethod
    def from_string(value: str) -> Volume: ...
    @staticmethod
    def from_int(value: int) -> Volume: ...
    @staticmethod
    def from_float(value: float) -> Volume:
        """WARNING: float inputs are imprecise and may yield inconsistent
        results across platforms; prefer ``str`` or ``decimal.Decimal``."""

    @staticmethod
    def from_string_rounded(value: str, scale: int, strategy: str) -> Volume: ...
    @staticmethod
    def from_float_rounded(value: float, scale: int, strategy: str) -> Volume:
        """WARNING: float inputs are imprecise and may yield inconsistent
        results across platforms; prefer ``str`` or ``decimal.Decimal``."""

    @staticmethod
    def from_decimal_rounded(
        value: decimal.Decimal,
        scale: int,
        strategy: str,
    ) -> Volume:
        """The Decimal must fit the core decimal exactly: at most 28 fractional
        digits and a mantissa within 96 bits; otherwise ParamError is raised.
        Quantize a wider Decimal first, for example a default-context division
        result such as ``Decimal(1) / Decimal(365)``."""

    @property
    def decimal(self) -> decimal.Decimal: ...
    def to_json_value(self) -> str: ...
    def to_cash_flow_inflow(self) -> CashFlow: ...
    def to_cash_flow_outflow(self) -> CashFlow: ...
    def calculate_quantity(self, price: Price) -> Quantity:
        """Calculate exposure from a legal zero, positive, or negative price.

        Zero returns zero; otherwise returns ``volume / abs(price)``.
        """

    def to_position_size(self) -> PositionSize: ...
    def __add__(self, other: Volume) -> Volume: ...
    def __sub__(self, other: Volume) -> Volume: ...
    def __mul__(self, other: int | float) -> Volume: ...
    def __rmul__(self, other: int | float) -> Volume: ...
    def __truediv__(self, other: int | float) -> Volume: ...
    def __mod__(self, other: int | float) -> Volume: ...

class Notional:
    """Monetary position exposure value type.

    Represents the absolute monetary value of a position in the settlement
    currency: ``|price| × quantity``. Always non-negative. Used for margin
    and risk calculation.
    """

    ZERO: typing.ClassVar[Notional]

    def __init__(self, value: decimal.Decimal | str | int | float) -> None:
        """WARNING: passing ``float`` is imprecise and may yield inconsistent
        results across platforms; prefer ``str`` or ``decimal.Decimal``."""

    @staticmethod
    def from_decimal(value: decimal.Decimal) -> Notional: ...
    @staticmethod
    def from_string(value: str) -> Notional: ...
    @staticmethod
    def from_int(value: int) -> Notional: ...
    @staticmethod
    def from_float(value: float) -> Notional:
        """WARNING: float inputs are imprecise and may yield inconsistent
        results across platforms; prefer ``str`` or ``decimal.Decimal``."""

    @staticmethod
    def from_string_rounded(value: str, scale: int, strategy: str) -> Notional: ...
    @staticmethod
    def from_float_rounded(value: float, scale: int, strategy: str) -> Notional:
        """WARNING: float inputs are imprecise and may yield inconsistent
        results across platforms; prefer ``str`` or ``decimal.Decimal``."""

    @staticmethod
    def from_decimal_rounded(
        value: decimal.Decimal,
        scale: int,
        strategy: str,
    ) -> Notional:
        """The Decimal must fit the core decimal exactly: at most 28 fractional
        digits and a mantissa within 96 bits; otherwise ParamError is raised.
        Quantize a wider Decimal first, for example a default-context division
        result such as ``Decimal(1) / Decimal(365)``."""

    @staticmethod
    def from_volume(volume: Volume) -> Notional: ...
    @staticmethod
    def from_price_quantity(price: Price, quantity: Quantity) -> Notional: ...
    @property
    def decimal(self) -> decimal.Decimal: ...
    def to_json_value(self) -> str: ...
    def to_volume(self) -> Volume: ...
    def calculate_margin_required(
        self,
        leverage: Leverage | int | float,
    ) -> Notional: ...
    def __add__(self, other: Notional) -> Notional: ...
    def __sub__(self, other: Notional) -> Notional: ...
    def __mul__(self, other: int | float) -> Notional: ...
    def __rmul__(self, other: int | float) -> Notional: ...
    def __truediv__(self, other: int | float) -> Notional: ...
    def __mod__(self, other: int | float) -> Notional: ...

class CashFlow:
    """Cash-flow contribution value type."""

    ZERO: typing.ClassVar[CashFlow]

    def __init__(self, value: decimal.Decimal | str | int | float) -> None:
        """WARNING: passing ``float`` is imprecise and may yield inconsistent
        results across platforms; prefer ``str`` or ``decimal.Decimal``."""

    @staticmethod
    def from_decimal(value: decimal.Decimal) -> CashFlow: ...
    @staticmethod
    def from_string(value: str) -> CashFlow: ...
    @staticmethod
    def from_int(value: int) -> CashFlow: ...
    @staticmethod
    def from_float(value: float) -> CashFlow:
        """WARNING: float inputs are imprecise and may yield inconsistent
        results across platforms; prefer ``str`` or ``decimal.Decimal``."""

    @staticmethod
    def from_string_rounded(value: str, scale: int, strategy: str) -> CashFlow: ...
    @staticmethod
    def from_float_rounded(value: float, scale: int, strategy: str) -> CashFlow:
        """WARNING: float inputs are imprecise and may yield inconsistent
        results across platforms; prefer ``str`` or ``decimal.Decimal``."""

    @staticmethod
    def from_decimal_rounded(
        value: decimal.Decimal,
        scale: int,
        strategy: str,
    ) -> CashFlow:
        """The Decimal must fit the core decimal exactly: at most 28 fractional
        digits and a mantissa within 96 bits; otherwise ParamError is raised.
        Quantize a wider Decimal first, for example a default-context division
        result such as ``Decimal(1) / Decimal(365)``."""

    @staticmethod
    def from_pnl(pnl: Pnl) -> CashFlow: ...
    @staticmethod
    def from_fee(fee: Fee) -> CashFlow: ...
    @staticmethod
    def from_volume_inflow(volume: Volume) -> CashFlow: ...
    @staticmethod
    def from_volume_outflow(volume: Volume) -> CashFlow: ...
    @property
    def decimal(self) -> decimal.Decimal: ...
    def to_json_value(self) -> str: ...
    def __add__(self, other: CashFlow) -> CashFlow: ...
    def __sub__(self, other: CashFlow) -> CashFlow: ...
    def __neg__(self) -> CashFlow: ...
    def __mul__(self, other: int | float) -> CashFlow: ...
    def __rmul__(self, other: int | float) -> CashFlow: ...
    def __truediv__(self, other: int | float) -> CashFlow: ...
    def __mod__(self, other: int | float) -> CashFlow: ...

class PositionSize:
    """Signed position-size value type."""

    ZERO: typing.ClassVar[PositionSize]

    def __init__(self, value: decimal.Decimal | str | int | float) -> None:
        """WARNING: passing ``float`` is imprecise and may yield inconsistent
        results across platforms; prefer ``str`` or ``decimal.Decimal``."""

    @staticmethod
    def from_decimal(value: decimal.Decimal) -> PositionSize: ...
    @staticmethod
    def from_string(value: str) -> PositionSize: ...
    @staticmethod
    def from_int(value: int) -> PositionSize: ...
    @staticmethod
    def from_float(value: float) -> PositionSize:
        """WARNING: float inputs are imprecise and may yield inconsistent
        results across platforms; prefer ``str`` or ``decimal.Decimal``."""

    @staticmethod
    def from_string_rounded(value: str, scale: int, strategy: str) -> PositionSize: ...
    @staticmethod
    def from_float_rounded(value: float, scale: int, strategy: str) -> PositionSize:
        """WARNING: float inputs are imprecise and may yield inconsistent
        results across platforms; prefer ``str`` or ``decimal.Decimal``."""

    @staticmethod
    def from_decimal_rounded(
        value: decimal.Decimal,
        scale: int,
        strategy: str,
    ) -> PositionSize:
        """The Decimal must fit the core decimal exactly: at most 28 fractional
        digits and a mantissa within 96 bits; otherwise ParamError is raised.
        Quantize a wider Decimal first, for example a default-context division
        result such as ``Decimal(1) / Decimal(365)``."""

    @staticmethod
    def from_quantity_and_side(quantity: Quantity, side: str) -> PositionSize: ...
    @staticmethod
    def from_pnl(pnl: Pnl) -> PositionSize: ...
    @staticmethod
    def from_fee(fee: Fee) -> PositionSize: ...
    @property
    def decimal(self) -> decimal.Decimal: ...
    def to_json_value(self) -> str: ...
    def to_open_quantity(self) -> tuple[Quantity, str]: ...
    def to_close_quantity(self) -> tuple[Quantity, str | None]: ...
    def checked_add_quantity(self, qty: Quantity, side: str) -> PositionSize: ...
    def __add__(self, other: PositionSize) -> PositionSize: ...
    def __sub__(self, other: PositionSize) -> PositionSize: ...
    def __neg__(self) -> PositionSize: ...
    def __mul__(self, other: int | float) -> PositionSize: ...
    def __rmul__(self, other: int | float) -> PositionSize: ...
    def __truediv__(self, other: int | float) -> PositionSize: ...
    def __mod__(self, other: int | float) -> PositionSize: ...

class Instrument:
    """Trading instrument with underlying and settlement assets."""

    def __init__(
        self,
        underlying_asset: param.Asset,
        settlement_asset: param.Asset,
    ) -> None:
        """Create an instrument."""
        _ = (underlying_asset, settlement_asset)

    @property
    def underlying_asset(self) -> param.Asset:
        """Underlying asset symbol string."""

    @property
    def settlement_asset(self) -> param.Asset:
        """Settlement asset symbol string."""

class OrderOperation:
    """Main order parameters group."""

    def __init__(
        self,
        *,
        underlying_asset: param.Asset | None = None,
        settlement_asset: param.Asset | None = None,
        account_id: param.AccountId | None = None,
        side: param.Side | None = None,
        trade_amount: TradeAmount | None = None,
        price: param.Price | None = None,
    ) -> None:
        """Create an order operation group."""
        _ = (underlying_asset, settlement_asset, account_id, side, trade_amount, price)

    @property
    def underlying_asset(self) -> param.Asset | None:
        """Underlying asset symbol string."""

    @underlying_asset.setter
    def underlying_asset(self, value: param.Asset | None) -> None: ...
    @property
    def settlement_asset(self) -> param.Asset | None:
        """Settlement asset symbol string."""

    @settlement_asset.setter
    def settlement_asset(self, value: param.Asset | None) -> None: ...
    @property
    def account_id(self) -> param.AccountId | None:
        """Account identifier."""

    @account_id.setter
    def account_id(self, value: param.AccountId | None) -> None: ...
    @property
    def side(self) -> param.Side | None:
        """Order side."""

    @side.setter
    def side(self, value: param.Side | None) -> None: ...
    @property
    def trade_amount(self) -> TradeAmount | None: ...
    @trade_amount.setter
    def trade_amount(self, value: TradeAmount | None) -> None: ...
    @property
    def price(self) -> param.Price | None:
        """Order price."""

    @price.setter
    def price(self, value: param.Price | None) -> None: ...

class OrderPosition:
    """Position-management parameters group."""

    def __init__(
        self,
        *,
        position_side: param.PositionSide | None = None,
        reduce_only: bool = False,
        close_position: bool = False,
    ) -> None:
        """Create an order position group."""
        _ = (position_side, reduce_only, close_position)

    @property
    def position_side(self) -> param.PositionSide | None:
        """Position side."""

    @position_side.setter
    def position_side(self, value: param.PositionSide | None) -> None: ...
    @property
    def reduce_only(self) -> bool:
        """Reduce-only flag."""

    @reduce_only.setter
    def reduce_only(self, value: bool) -> None: ...
    @property
    def close_position(self) -> bool:
        """Close-position flag."""

    @close_position.setter
    def close_position(self, value: bool) -> None: ...

class OrderMargin:
    """Margin-trading parameters group."""

    def __init__(
        self,
        *,
        leverage: param.Leverage | int | float | None = None,
        collateral_asset: param.Asset | None = None,
        auto_borrow: bool = False,
    ) -> None:
        """Create an order margin group."""
        _ = (leverage, collateral_asset, auto_borrow)

    @property
    def leverage(self) -> param.Leverage | None:
        """Optional leverage override."""

    @leverage.setter
    def leverage(self, value: param.Leverage | int | float | None) -> None: ...
    @property
    def collateral_asset(self) -> param.Asset | None:
        """Collateral asset string."""

    @collateral_asset.setter
    def collateral_asset(self, value: param.Asset | None) -> None: ...
    @property
    def auto_borrow(self) -> bool:
        """Auto-borrow flag."""

    @auto_borrow.setter
    def auto_borrow(self, value: bool) -> None: ...

class OrderReview:
    """Review flags supplied by the caller for a pre-trade run.

    ``already_held`` is the caller's assertion that Spot Funds already holds
    this order's funds from an earlier committed review.
    """

    def __init__(
        self, *, confirmed: bool = False, already_held: bool = False
    ) -> None: ...
    @property
    def confirmed(self) -> bool:
        """Whether the caller has confirmed the order. Defaults to ``False``."""

    @confirmed.setter
    def confirmed(self, value: bool) -> None: ...
    @property
    def already_held(self) -> bool:
        """Whether the caller asserts that Spot Funds already holds this order's
        funds from an earlier committed review.

        Defaults to ``False``.
        """

    @already_held.setter
    def already_held(self, value: bool) -> None: ...

class Order:
    """Extensible order model accepted by ``Engine.start_pre_trade``."""

    def __init__(
        self,
        *,
        operation: OrderOperation | None = None,
        position: OrderPosition | None = None,
        margin: OrderMargin | None = None,
        review: OrderReview | None = None,
    ) -> None:
        """Create an order with optional groups."""
        _ = (operation, position, margin, review)

    @property
    def operation(self) -> OrderOperation | None:
        """Main order parameters group."""

    @operation.setter
    def operation(self, value: OrderOperation | None) -> None: ...
    @property
    def position(self) -> OrderPosition | None:
        """Position-management parameters group."""

    @position.setter
    def position(self, value: OrderPosition | None) -> None: ...
    @property
    def margin(self) -> OrderMargin | None:
        """Margin-trading parameters group."""

    @margin.setter
    def margin(self, value: OrderMargin | None) -> None: ...
    @property
    def review(self) -> OrderReview | None:
        """Pre-trade review group.

        When absent, the order is unconfirmed and not held.
        """

    @review.setter
    def review(self, value: OrderReview | None) -> None: ...

class ExecutionReportOperation:
    """Execution-report instrument and side group."""

    def __init__(
        self,
        *,
        underlying_asset: param.Asset | None = None,
        settlement_asset: param.Asset | None = None,
        account_id: param.AccountId | None = None,
        side: param.Side | None = None,
    ) -> None:
        """Create an execution report operation group."""
        _ = (underlying_asset, settlement_asset, account_id, side)

    @property
    def underlying_asset(self) -> param.Asset | None:
        """Underlying asset symbol string."""

    @underlying_asset.setter
    def underlying_asset(self, value: param.Asset | None) -> None: ...
    @property
    def settlement_asset(self) -> param.Asset | None:
        """Settlement asset symbol string."""

    @settlement_asset.setter
    def settlement_asset(self, value: param.Asset | None) -> None: ...
    @property
    def account_id(self) -> param.AccountId | None:
        """Account identifier."""

    @account_id.setter
    def account_id(self, value: param.AccountId | None) -> None: ...
    @property
    def side(self) -> param.Side | None:
        """Trade side."""

    @side.setter
    def side(self, value: param.Side | None) -> None: ...

class FinancialImpact:
    """Realized P&L and fee group."""

    def __init__(
        self,
        *,
        pnl: param.Pnl,
        fee: param.Fee,
    ) -> None:
        """Create a financial impact group."""
        _ = (pnl, fee)

    @property
    def pnl(self) -> param.Pnl:
        """Realized PnL value."""

    @pnl.setter
    def pnl(self, value: param.Pnl) -> None: ...
    @property
    def fee(self) -> param.Fee:
        """Fee value."""

    @fee.setter
    def fee(self, value: param.Fee) -> None: ...

class ExecutionReportFillDetails:
    """Fill execution details group."""

    def __init__(
        self,
        *,
        last_trade: Trade | None = None,
        fee: param.MonetaryAmount | None = None,
        remaining_reserved_quantity: param.Quantity | None = None,
        lock: Lock,
        is_final: bool | None = None,
    ) -> None:
        """Create a fill details group."""
        _ = (last_trade, fee, remaining_reserved_quantity, lock, is_final)

    @property
    def last_trade(self) -> Trade | None:
        """Last executed trade."""

    @last_trade.setter
    def last_trade(self, value: Trade | None) -> None: ...
    @property
    def fee(self) -> param.MonetaryAmount | None:
        """Fee amount and currency."""

    @fee.setter
    def fee(self, value: param.MonetaryAmount | None) -> None: ...
    @property
    def remaining_reserved_quantity(self) -> param.Quantity | None:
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

    @remaining_reserved_quantity.setter
    def remaining_reserved_quantity(self, value: param.Quantity | None) -> None: ...
    @property
    def lock(self) -> Lock:
        """Order lock payload."""

    @lock.setter
    def lock(self, value: Lock) -> None: ...
    @property
    def is_final(self) -> bool | None:
        """Whether this report closes the order's report stream.

        The order is filled, cancelled, or rejected.
        """

    @is_final.setter
    def is_final(self, value: bool | None) -> None: ...

class ExecutionReportPositionImpact:
    """Position-impact data group."""

    def __init__(
        self,
        *,
        position_effect: param.PositionEffect | None = None,
        position_side: param.PositionSide | None = None,
    ) -> None:
        """Create a position impact group."""
        _ = (position_effect, position_side)

    @property
    def position_effect(self) -> param.PositionEffect | None:
        """Position effect."""

    @position_effect.setter
    def position_effect(self, value: param.PositionEffect | None) -> None: ...
    @property
    def position_side(self) -> param.PositionSide | None:
        """Position side."""

    @position_side.setter
    def position_side(self, value: param.PositionSide | None) -> None: ...

class ExecutionReport:
    """Extensible execution report model.

    Accepted by ``Engine.apply_execution_report``.
    """

    def __init__(
        self,
        *,
        operation: ExecutionReportOperation | None = None,
        financial_impact: FinancialImpact | None = None,
        fill: ExecutionReportFillDetails | None = None,
        position_impact: ExecutionReportPositionImpact | None = None,
    ) -> None:
        """Create an execution report with optional groups."""
        _ = (operation, financial_impact, fill, position_impact)

    @property
    def operation(self) -> ExecutionReportOperation | None:
        """Execution-report instrument and side group."""

    @operation.setter
    def operation(self, value: ExecutionReportOperation | None) -> None: ...
    @property
    def financial_impact(self) -> FinancialImpact | None:
        """Realized P&L and fee group."""

    @financial_impact.setter
    def financial_impact(self, value: FinancialImpact | None) -> None: ...
    @property
    def fill(self) -> ExecutionReportFillDetails | None:
        """Fill execution details group."""

    @fill.setter
    def fill(self, value: ExecutionReportFillDetails | None) -> None: ...
    @property
    def position_impact(self) -> ExecutionReportPositionImpact | None:
        """Position-impact data group."""

    @position_impact.setter
    def position_impact(self, value: ExecutionReportPositionImpact | None) -> None: ...

class TradeAmount:
    """Quantity- or volume-based trade amount."""

    def __init__(self, other: TradeAmount) -> None:
        """Copy / subclass constructor."""
        _ = other

    @staticmethod
    def quantity(value: param.Quantity | str | int | float) -> TradeAmount:
        """Create a quantity-based trade amount."""
        _ = value

    @staticmethod
    def volume(value: param.Volume | str | int | float) -> TradeAmount:
        """Create a volume-based trade amount."""
        _ = value

    @property
    def is_quantity(self) -> bool:
        """True when the amount is expressed as quantity (instrument units)."""

    @property
    def is_volume(self) -> bool:
        """True when the amount is expressed as volume (notional units)."""

    @property
    def as_quantity(self) -> param.Quantity | None:
        """Inner quantity, or None when the amount is volume-based."""

    @property
    def as_volume(self) -> param.Volume | None:
        """Inner volume, or None when the amount is quantity-based."""

class AdjustmentAmount:
    """Delta-or-absolute adjustment payload."""

    def __init__(self, other: AdjustmentAmount) -> None:
        """Copy / subclass constructor."""
        _ = other

    @staticmethod
    def delta(value: param.PositionSize) -> AdjustmentAmount:
        _ = value

    @staticmethod
    def absolute(value: param.PositionSize) -> AdjustmentAmount:
        """Create an absolute-type adjustment."""
        _ = value

    @property
    def is_delta(self) -> bool:
        """True when the adjustment is a signed delta."""

    @property
    def is_absolute(self) -> bool:
        """True when the adjustment sets an absolute value."""

    @property
    def as_delta(self) -> param.PositionSize | None:
        """Inner position size when delta, otherwise None."""

    @property
    def as_absolute(self) -> param.PositionSize | None:
        """Inner position size when absolute, otherwise None."""

class Trade:
    """Trade payload with price and quantity."""

    def __init__(self, *, price: param.Price, quantity: param.Quantity) -> None:
        _ = (price, quantity)

    @property
    def price(self) -> param.Price:
        """Trade price."""

    @property
    def quantity(self) -> param.Quantity:
        """Trade quantity."""

class AccountAdjustmentAmount:
    """Grouped amount payload (balance + held + incoming)."""

    def __init__(
        self,
        *,
        balance: AdjustmentAmount | None = None,
        held: AdjustmentAmount | None = None,
        incoming: AdjustmentAmount | None = None,
    ) -> None:
        _ = (balance, held, incoming)

    @property
    def balance(self) -> AdjustmentAmount | None: ...
    @balance.setter
    def balance(self, value: AdjustmentAmount | None) -> None: ...
    @property
    def held(self) -> AdjustmentAmount | None: ...
    @held.setter
    def held(self, value: AdjustmentAmount | None) -> None: ...
    @property
    def incoming(self) -> AdjustmentAmount | None: ...
    @incoming.setter
    def incoming(self, value: AdjustmentAmount | None) -> None: ...

class AccountAdjustmentBalanceOperation:
    """Physical-balance account-adjustment operation group."""

    def __init__(
        self,
        *,
        asset: param.Asset | None = None,
        average_entry_price: param.Price | None = None,
        realized_pnl: param.Pnl | PnlHaltReason | None = None,
        short_proceeds: AccountAdjustmentShortProceeds | None = None,
    ) -> None:
        _ = (asset, average_entry_price, realized_pnl, short_proceeds)

    @property
    def asset(self) -> param.Asset | None: ...
    @asset.setter
    def asset(self, value: param.Asset | None) -> None: ...
    @property
    def average_entry_price(self) -> param.Price | None:
        """Average entry price force-set in account currency.

        The value is caller supplied; no FX is applied.
        """

    @average_entry_price.setter
    def average_entry_price(self, value: param.Price | None) -> None: ...
    @property
    def realized_pnl(self) -> param.Pnl | PnlHaltReason | None:
        """Optional account-currency realized PnL replacement or halt."""

    @realized_pnl.setter
    def realized_pnl(self, value: param.Pnl | PnlHaltReason | None) -> None: ...
    @property
    def short_proceeds(self) -> AccountAdjustmentShortProceeds | None:
        """Optional correction of the short-sale proceeds held for the asset."""

    @short_proceeds.setter
    def short_proceeds(self, value: AccountAdjustmentShortProceeds | None) -> None: ...

class AccountAdjustmentShortProceeds:
    """Correction of the short-sale proceeds held for an open short."""

    def __init__(
        self,
        *,
        currency: param.Asset,
        amount: AdjustmentAmount,
    ) -> None:
        _ = (currency, amount)

    @property
    def currency(self) -> param.Asset:
        """Currency the proceeds are held in."""

    @property
    def amount(self) -> AdjustmentAmount:
        """Absolute amount or delta to apply to the held proceeds."""

class AccountAdjustmentPositionOperation:
    """Derivatives-like position account-adjustment operation group."""

    def __init__(
        self,
        *,
        underlying_asset: param.Asset | None = None,
        settlement_asset: param.Asset | None = None,
        collateral_asset: param.Asset | None = None,
        average_entry_price: param.Price | None = None,
        mode: param.PositionMode | None = None,
        leverage: param.Leverage | int | float | None = None,
    ) -> None:
        _ = (
            underlying_asset,
            settlement_asset,
            collateral_asset,
            average_entry_price,
            mode,
            leverage,
        )

    @property
    def underlying_asset(self) -> param.Asset | None: ...
    @underlying_asset.setter
    def underlying_asset(self, value: param.Asset | None) -> None: ...
    @property
    def settlement_asset(self) -> param.Asset | None: ...
    @settlement_asset.setter
    def settlement_asset(self, value: param.Asset | None) -> None: ...
    @property
    def collateral_asset(self) -> param.Asset | None: ...
    @collateral_asset.setter
    def collateral_asset(self, value: param.Asset | None) -> None: ...
    @property
    def average_entry_price(self) -> param.Price | None:
        """Average entry price force-set in account currency.

        The value is caller supplied; no FX is applied.
        """

    @average_entry_price.setter
    def average_entry_price(self, value: param.Price | None) -> None: ...
    @property
    def mode(self) -> param.PositionMode | None: ...
    @mode.setter
    def mode(self, value: param.PositionMode | None) -> None: ...
    @property
    def leverage(self) -> param.Leverage | None: ...
    @leverage.setter
    def leverage(self, value: param.Leverage | int | float | None) -> None: ...

class AccountAdjustmentAccountPnlOperation:
    """Account-wide PnL account-adjustment operation group."""

    def __init__(self, *, state: param.Pnl | PnlHaltReason) -> None: ...
    @property
    def state(self) -> param.Pnl | PnlHaltReason: ...
    @state.setter
    def state(self, value: param.Pnl | PnlHaltReason) -> None: ...

class AccountAdjustmentBounds:
    """Optional post-adjustment bounds group."""

    def __init__(
        self,
        *,
        balance_upper: param.PositionSize | None = None,
        balance_lower: param.PositionSize | None = None,
        held_upper: param.PositionSize | None = None,
        held_lower: param.PositionSize | None = None,
        incoming_upper: param.PositionSize | None = None,
        incoming_lower: param.PositionSize | None = None,
    ) -> None:
        _ = (
            balance_upper,
            balance_lower,
            held_upper,
            held_lower,
            incoming_upper,
            incoming_lower,
        )

    @property
    def balance_upper(self) -> param.PositionSize | None: ...
    @balance_upper.setter
    def balance_upper(self, value: param.PositionSize | None) -> None: ...
    @property
    def balance_lower(self) -> param.PositionSize | None: ...
    @balance_lower.setter
    def balance_lower(self, value: param.PositionSize | None) -> None: ...
    @property
    def held_upper(self) -> param.PositionSize | None: ...
    @held_upper.setter
    def held_upper(self, value: param.PositionSize | None) -> None: ...
    @property
    def held_lower(self) -> param.PositionSize | None: ...
    @held_lower.setter
    def held_lower(self, value: param.PositionSize | None) -> None: ...
    @property
    def incoming_upper(self) -> param.PositionSize | None: ...
    @incoming_upper.setter
    def incoming_upper(self, value: param.PositionSize | None) -> None: ...
    @property
    def incoming_lower(self) -> param.PositionSize | None: ...
    @incoming_lower.setter
    def incoming_lower(self, value: param.PositionSize | None) -> None: ...

class AccountAdjustment:
    """Extensible non-trading account-adjustment record."""

    def __init__(
        self,
        *,
        operation: (
            AccountAdjustmentBalanceOperation
            | AccountAdjustmentPositionOperation
            | AccountAdjustmentAccountPnlOperation
            | None
        ) = None,
        amount: AccountAdjustmentAmount | None = None,
        bounds: AccountAdjustmentBounds | None = None,
    ) -> None:
        _ = (operation, amount, bounds)

    @property
    def operation(
        self,
    ) -> (
        AccountAdjustmentBalanceOperation
        | AccountAdjustmentPositionOperation
        | AccountAdjustmentAccountPnlOperation
        | None
    ): ...
    @operation.setter
    def operation(
        self,
        value: (
            AccountAdjustmentBalanceOperation
            | AccountAdjustmentPositionOperation
            | AccountAdjustmentAccountPnlOperation
            | None
        ),
    ) -> None: ...
    @property
    def amount(self) -> AccountAdjustmentAmount | None: ...
    @amount.setter
    def amount(self, value: AccountAdjustmentAmount | None) -> None: ...
    @property
    def bounds(self) -> AccountAdjustmentBounds | None: ...
    @bounds.setter
    def bounds(self, value: AccountAdjustmentBounds | None) -> None: ...

class Request:
    """
    Deferred main-stage request handle produced by ``Engine.start_pre_trade``.

    The handle is single-use: calling ``execute`` more than once is a lifecycle
    error.
    """

    @property
    def reviews(self) -> list[Reject]:
        """Start-stage marks requiring a human decision before submission.

        Check ``ExecuteResult.reviews`` after execution. Raises ``RuntimeError``
        after the request is consumed.
        """

    def execute(self) -> ExecuteResult:
        """Run main-stage pre-trade checks.

        If discarding a review instance's tentative state fails, returns a
        rejected ExecuteResult with policy "Engine", scope RejectScope.ORDER,
        code RejectCode.SYSTEM_UNAVAILABLE, and reason "review rollback failed",
        instead of raising the rollback callback's exception. The kill switch is
        armed and later policies still ran. A policy callback exception raised
        in the same call still propagates with its original type and wins.
        Other mutation rollback failures, including ordinary reject
        compensation, still propagate with their original type, unless a review
        rollback in the same call also failed: then the full reject list is
        returned and nothing is raised.

        This identity is the engine's reserved report. A custom policy emitting
        it is treated as the engine: a mutation rollback exception parked in
        the same call is then not raised.

        Raises:
            RuntimeError: If the request has already been executed.
            TypeError: If a policy return value has a non-iterable collection
                or an incompatible field type.
            ValueError: If a policy return value has an invalid field.
            openpit.param.ParamError: If a numeric field in a policy return
                value fails domain parsing or exceeds the supported decimal
                range.
            AttributeError: If a policy return value lacks a required attribute.
            OverflowError: If a policy return value has a ``user_data`` token
                that fits in 64 bits but exceeds the platform's word size.
            Exception: Policy callback errors, other mutation rollback errors,
                and errors while reading policy return values keep their
                original type, subject to the reserved report above.
        """

PolicyGroupId: typing.TypeAlias = int
"""Group identifier used to tag policies and their outcomes."""

class Lock:
    """Pre-trade lock payload: grouped `(policy_group_id, price)` records."""

    def __init__(
        self,
        entries: (
            Lock | typing.Iterable[tuple[PolicyGroupId, param.Price]] | None
        ) = None,
    ) -> None:
        _ = entries

    def push(self, policy_group_id: PolicyGroupId, price: param.Price) -> None:
        """Append `price` under `policy_group_id`."""

    def push_many(
        self,
        policy_group_id: PolicyGroupId,
        prices: typing.Iterable[param.Price],
    ) -> None:
        """Append every price under `policy_group_id`."""

    def extend(
        self, entries: typing.Iterable[tuple[PolicyGroupId, param.Price]]
    ) -> None:
        """Append every `(policy_group_id, price)` pair from the iterable."""

    def merge(self, other: Lock) -> None:
        """Append all entries from another lock."""

    def __len__(self) -> int:
        """Number of stored price entries."""

    def prices_of(self, policy_group_id: PolicyGroupId) -> list[param.Price]:
        """All prices stored under `policy_group_id`, in insertion order."""

    def entries(self) -> list[tuple[PolicyGroupId, param.Price]]:
        """Every `(policy_group_id, price)` pair, default group first."""

    def to_json(self) -> str:
        """Serialize to compact JSON."""

    @staticmethod
    def from_json(text: str) -> Lock:
        """Deserialize from compact JSON."""

    def to_msgpack(self) -> bytes:
        """Serialize to MessagePack."""

    @staticmethod
    def from_msgpack(data: bytes) -> Lock:
        """Deserialize from MessagePack."""

    def to_cbor(self) -> bytes:
        """Serialize to CBOR."""

    @staticmethod
    def from_cbor(data: bytes) -> Lock:
        """Deserialize from CBOR."""

class Reservation:
    """
    Single-use reservation handle returned by successful main-stage execution.

    Finalize the reserved state with ``commit`` or ``rollback``.
    A without-hold review carries no reserved state.

    If ``reviews`` is non-empty, leave the order unsent and call ``commit``
    immediately. The reservation retains holds only when every mark is
    ``RuleMode.REVIEW_WITH_HOLD``.
    A policy instance registered in a review mode that marked the order in its
    main-stage check retains none of its own. Save the first run's ``lock``
    before committing.
    ``already_held`` asserts Spot Funds' own hold. Spot Funds kept it only when
    every mark of that first run is with-hold and no Spot Funds instance
    registered in a review mode marked the order. On approval, rerun with
    ``confirmed=True``, and also set ``already_held=True`` only if Spot Funds
    kept its hold. Otherwise the rerun carries ``confirmed=True`` only.
    With ``already_held=True``, Spot Funds runs every check against the current
    balance with this order's own hold given back, writes nothing, and adds no
    prices to the rerun's lock. For a market order, this run prices the hold it
    gives back, so a price move since the first run shifts that amount. Keep a
    clean rerun's reservation until sending, and commit once the venue accepts
    the order. If it is not sent or the venue does not accept it, call
    ``rollback`` and, if Spot Funds kept its hold in the review, release that
    hold as described below.

    Once an already-held rerun is committed, for each report of the order use
    the rerun's lock supplemented with the first run's Spot Funds prices. Read
    each Spot Funds group's prices with ``Lock.prices_of`` and append them with
    ``Lock.push_many``. Merging the whole first lock would duplicate prices for
    groups recorded in both runs. If Spot Funds is the only policy that locks
    prices, use the first lock directly. Passing only the rerun's lock blocks
    the account with ``RejectCode.MISSING_REQUIRED_FIELD``.

    Once a review in which Spot Funds kept its hold is committed, only a final
    cancel execution report carrying the remaining reserved quantity releases
    that hold. Send it whenever the order ends without a committed rerun: the
    reviewer rejects it, the rerun rejects it, or the rerun is rolled back
    because the order is not sent or the venue does not accept it.
    That report carries the first run's lock.
    Rolling back or rejecting the rerun does not touch the first run's hold.
    A without-hold review of a first run holds nothing and needs no cancel
    report.
    When a Spot Funds instance registered in a review mode marked the order in
    a first run, that instance holds nothing, and a final cancel report that
    carries the first run's lock and a remaining reserved quantity blocks the
    account with ``RejectCode.MISSING_REQUIRED_FIELD``, because that lock has no
    price for that instance.
    A review of an already-held rerun changes no Spot Funds hold: whatever its
    marks, the hold the first review kept stays. On approval, rerun with
    ``confirmed=True`` and ``already_held=True`` again; if the order ends
    without a committed approval rerun, release that hold with a final cancel
    report carrying the remaining reserved quantity and the first run's Spot
    Funds lock prices.
    The engine trusts ``already_held`` without checking whether a matching hold
    exists. Setting it when Spot Funds kept no hold leaves the order without a
    Spot Funds hold.

    Finalization must not fail. A mutation callable that raises is re-raised to
    the caller once the rest of the batch has run, and independently arms the
    engine kill switch: every :class:`openpit.Mutation` registered from Python
    belongs to a custom policy whose state reach the engine cannot bound, so
    **every** account is blocked until an operator calls
    :meth:`openpit.Accounts.unblock_all`.
    """

    @property
    def lock(self) -> Lock:
        """Current reservation lock payload."""

    @property
    def account_adjustments(self) -> list[AccountAdjustmentOutcome]:
        """Account adjustment outcomes captured by the reservation."""

    @property
    def reviews(self) -> list[Reject]:
        """Marks requiring a human decision before submission.

        If there are review marks, commit immediately and keep the order
        unsent. On approval, rerun with ``confirmed=True`` and add
        ``already_held=True`` only if Spot Funds kept its own hold in the
        committed review.
        See ``Reservation`` for the lifecycle.

        Raises ``RuntimeError`` once the reservation is finalized.
        """

    def commit(self) -> None:
        """Finalize reservation as committed.

        Raises:
            Exception: Re-raises the original exception from a mutation commit
                callback, once every callback has run.
            RuntimeError: The reservation has already been finalized.
        """

    def rollback(self) -> None:
        """Finalize reservation as rolled back.

        Raises:
            Exception: Re-raises the original exception from a mutation
                rollback callback, once every callback has run.
            RuntimeError: The reservation has already been finalized.
        """

class DropCopyOperation:
    """
    Single-use handle for applied drop-copy bookkeeping.

    Exactly one of ``commit`` or ``rollback`` must be called to finalize the
    applied bookkeeping. Every accessor raises ``RuntimeError`` afterwards.

    Finalization must not fail, exactly as on :class:`Reservation`: a mutation
    callable that raises is re-raised to the caller once the rest of the batch
    has run, and independently arms the engine kill switch, blocking **every**
    account until an operator calls :meth:`openpit.Accounts.unblock_all`.
    """

    @property
    def lock(self) -> Lock:
        """Lock context produced by the applied request.

        Raises:
            RuntimeError: The operation has already been finalized.
        """

    @property
    def account_adjustments(self) -> list[AccountAdjustmentOutcome]:
        """Applied account-adjustment outcomes.

        Raises:
            RuntimeError: The operation has already been finalized.
        """

    @property
    def account_block(self) -> AccountBlock | None:
        """First account block requested by this operation.

        This is request-local history; ``is_account_blocked`` reports the
        apply-time registry snapshot captured before ``apply_drop_copy``
        returned.

        Raises:
            RuntimeError: The operation has already been finalized.
        """

    @property
    def is_account_blocked(self) -> bool:
        """Apply-time blocked-state snapshot for the order account.

        The snapshot does not track later registry changes.

        Raises:
            RuntimeError: The operation has already been finalized.
        """

    def commit(self) -> None:
        """Finalize the applied bookkeeping as committed.

        Raises:
            Exception: Re-raises the original exception from a mutation commit
                callback, once every callback has run.
            RuntimeError: The operation has already been finalized.
        """

    def rollback(self) -> None:
        """Finalize the applied bookkeeping as rolled back.

        Raises:
            Exception: Re-raises the original exception from a mutation
                rollback callback, once every callback has run.
            RuntimeError: The operation has already been finalized.
        """

class DropCopyResult:
    """Result of ``Engine.apply_drop_copy``."""

    @property
    def ok(self) -> bool:
        """Whether the historical order was applied."""

    @property
    def operation(self) -> DropCopyOperation | None:
        """Single-use operation handle when ``ok`` is true."""

    @property
    def rejects(self) -> list[Reject]:
        """Fatal evaluation rejects, empty on success."""

    def __bool__(self) -> bool:
        """Boolean convenience alias for ``ok``."""

class StartResult:
    """
    Result of ``Engine.start_pre_trade``.

    On success it exposes a deferred request handle; on failure it exposes the
    merged reject list from all rejecting start-stage checks.
    """

    @property
    def ok(self) -> bool:
        """Whether the start stage found no rejects. Check ``reviews``."""

    @property
    def request(self) -> Request | None:
        """Request handle when checks pass."""

    @property
    def rejects(self) -> list[Reject]:
        """Reject list when checks fail."""

    @property
    def reviews(self) -> list[Reject]:
        """Start-stage marks requiring a human decision before submission.

        Execute the request to get the final verdict. See ``Reservation``
        for the review lifecycle.
        """

    def __bool__(self) -> bool:
        """Same as ``ok``. Check ``reviews`` before submission."""

class ExecuteResult:
    """
    Result of ``Request.execute`` or ``Engine.execute_pre_trade``.

    Carries the effective rejects or the single-use reservation and its review
    marks. See ``Reservation`` for the review lifecycle.
    """

    @property
    def ok(self) -> bool:
        """Whether the evaluated stages found no rejects. Check ``reviews``."""

    @property
    def reservation(self) -> Reservation | None:
        """Reservation when checks pass."""

    @property
    def rejects(self) -> list[Reject]:
        """Reject list when checks fail."""

    @property
    def reviews(self) -> list[Reject]:
        """Marks requiring a human decision before submission.

        See ``Reservation`` for the review lifecycle.
        """

    def __bool__(self) -> bool:
        """Same as ``ok``. Check ``reviews`` before submission."""

class DryRunReport:
    """
    Inert verdict of a non-mutating pre-trade dry-run.

    Describes what a real pre-trade call would have produced for the same order
    and engine state, with zero effect on that state.
    """

    @property
    def is_pass(self) -> bool:
        """Whether the evaluated stages would find no rejects.

        Check ``reviews``.
        """

    @property
    def rejects(self) -> list[Reject] | None:
        """Reject list when checks would fail."""

    @property
    def reviews(self) -> list[Reject]:
        """Review marks a live run would return.

        These marks require a decision before submission. See ``Reservation``
        for the live review lifecycle.
        """

    @property
    def lock(self) -> Lock:
        """Lock payload the main stage would have produced."""

    @property
    def account_adjustments(self) -> list[AccountAdjustmentOutcome]:
        """Account adjustment outcomes the main stage would have produced."""

    @property
    def account_block(self) -> AccountBlock | None:
        """Account block a real account-scope reject would have recorded."""

    def __bool__(self) -> bool:
        """Same as ``is_pass``. Check ``reviews`` before submission."""

class OutcomeAmount:
    """Delta and absolute values for one account position field."""

    def __init__(
        self,
        *,
        delta: param.PositionSize,
        absolute: param.PositionSize,
    ) -> None: ...
    @property
    def delta(self) -> param.PositionSize:
        """Signed change applied by this operation."""

    @property
    def absolute(self) -> param.PositionSize:
        """Field value at the moment the policy returned."""

class PnlOutcomeAmount:
    """Account-currency delta and absolute values for one realized PnL field."""

    def __init__(
        self,
        *,
        delta: param.Pnl,
        absolute: param.Pnl,
    ) -> None: ...
    @property
    def delta(self) -> param.Pnl:
        """Signed account-currency PnL change applied by this operation."""

    @property
    def absolute(self) -> param.Pnl:
        """Cumulative account-currency realized PnL after this operation."""

class PnlHaltReason:
    """Reason why a realized-PnL value could not be calculated.

    When failures coincide, SpotFunds uses this priority from highest to lowest:
    ``ARITHMETIC_OVERFLOW``, ``MISSING_ACCOUNT_CURRENCY``, ``MISSING_FX``,
    ``MISSING_COST_BASIS``, then ``MISSING_INITIAL_PNL``.
    """

    MISSING_FX: typing.ClassVar[PnlHaltReason]
    """A required FX quote was unavailable."""
    MISSING_ACCOUNT_CURRENCY: typing.ClassVar[PnlHaltReason]
    """The account currency required for the PnL ledger was unavailable."""
    MISSING_INITIAL_PNL: typing.ClassVar[PnlHaltReason]
    """No authoritative initial PnL was available for a position."""
    MISSING_COST_BASIS: typing.ClassVar[PnlHaltReason]
    """The position cost basis required for realized PnL was unavailable."""
    ARITHMETIC_OVERFLOW: typing.ClassVar[PnlHaltReason]
    """PnL arithmetic exceeded the affected accumulator's numeric range."""

class PnlOutcome:
    """Realized-PnL result: either the amount or a halt reason."""

    def __init__(
        self,
        *,
        pnl: PnlOutcomeAmount | None = None,
        halt_reason: PnlHaltReason | None = None,
    ) -> None: ...
    @property
    def pnl(self) -> PnlOutcomeAmount | None:
        """Computed PnL, absent when a halt reason is present."""

    @property
    def halt_reason(self) -> PnlHaltReason | None:
        """Why PnL is unavailable, or ``None`` when available."""

class AccountPnlOutcome:
    """Account-level realized-PnL outcome reported by one policy.

    SpotFunds engages the account line only for a realizing fill or a nonzero
    fee. Opening, same-direction, and zero-quantity fills without a nonzero fee,
    plus zero fees alone, emit no account outcome and require no account
    currency or FX for this line. A nonzero fee engages both position and
    account rows regardless of fill quantity.

    SpotFunds emits a halted outcome only for the report that transitions the
    account accumulator to halted. Later reports omit the unchanged halt until
    it is explicitly force-set. Re-arming a position PnL does not re-arm account
    PnL, and re-arming account PnL does not re-arm any position.
    """

    def __init__(
        self,
        *,
        policy_group_id: PolicyGroupId,
        account_id: AccountId,
        pnl: PnlOutcomeAmount | None = None,
        halt_reason: PnlHaltReason | None = None,
    ) -> None: ...
    @property
    def policy_group_id(self) -> PolicyGroupId:
        """Policy-group tag of the policy that produced this outcome."""

    @property
    def account_id(self) -> AccountId:
        """Account that owns the realized-PnL ledger."""

    @property
    def pnl(self) -> PnlOutcomeAmount | None:
        """Computed PnL, absent when a halt reason is present."""

    @property
    def halt_reason(self) -> PnlHaltReason | None:
        """Why PnL is unavailable, or ``None`` when available."""

class ShortProceedsOutcome:
    """Short-sale proceeds of one asset's open short in one currency."""

    def __init__(
        self,
        *,
        currency: str,
        amount: OutcomeAmount,
    ) -> None: ...
    @property
    def currency(self) -> str:
        """Currency the proceeds are held in: the settlement asset of sales."""

    @property
    def amount(self) -> OutcomeAmount:
        """Change of the held proceeds and their amount after the operation."""

class AccountOutcomeEntry:
    """Account position outcome for one asset."""

    def __init__(
        self,
        *,
        asset: str,
        balance: OutcomeAmount | None = None,
        held: OutcomeAmount | None = None,
        incoming: OutcomeAmount | None = None,
        realized_pnl: PnlOutcome | None = None,
        average_entry_price: param.Price | None = None,
        short_proceeds: ShortProceedsOutcome | None = None,
    ) -> None: ...
    @property
    def asset(self) -> str:
        """Asset this outcome refers to."""

    @property
    def balance(self) -> OutcomeAmount | None:
        """Balance outcome."""

    @property
    def held(self) -> OutcomeAmount | None:
        """Held amount outcome."""

    @property
    def incoming(self) -> OutcomeAmount | None:
        """Incoming amount outcome."""

    @property
    def realized_pnl(self) -> PnlOutcome | None:
        """Account-currency realized PnL outcome.

        Reservations, cancels, settlement legs, opening, same-direction, and
        zero-quantity fills without a non-zero fee omit it, as do non-PnL
        adjustments. A realizing fill reports an authoritative result even
        when its exact contribution is zero. A non-zero fee reports the
        underlying asset even if the account never held it. The first failed
        calculation reports a halt reason; later operations omit the field
        until an asset-scoped adjustment force-sets this position's PnL.
        Re-arming account PnL or another position does not re-arm it.
        """

    @property
    def average_entry_price(self) -> param.Price | None:
        """Account-currency average entry price outcome.

        ``None`` means average entry price was not tracked or not emitted.
        Missing inputs may prevent the operation from emitting an average.
        """

    @property
    def short_proceeds(self) -> ShortProceedsOutcome | None:
        """Change of the short-sale proceeds held for this asset's open short.

        ``None`` when the operation left them unchanged. Proceeds of the part
        of a sale that takes the position below zero are held apart from free
        funds and released to them, in proportion to the covered quantity,
        when a buy covers the short. When one operation changes the proceeds
        in several currencies, the first currency is reported on this entry
        and each further currency on an additional entry for the same asset
        that carries only this field.
        """

class AccountAdjustmentOutcome:
    """Account position outcome tagged with a policy group."""

    def __init__(
        self,
        *,
        policy_group_id: PolicyGroupId,
        entry: AccountOutcomeEntry,
    ) -> None: ...
    @property
    def policy_group_id(self) -> PolicyGroupId:
        """Policy group tag of the policy that produced this outcome."""

    @property
    def entry(self) -> AccountOutcomeEntry:
        """Account outcome entry."""

class AccountAdjustmentBatchResult:
    """Result of ``Engine.apply_account_adjustment``."""

    @property
    def ok(self) -> bool:
        """Whether the full batch passed."""

    @property
    def failed_index(self) -> int | None:
        """Zero-based index of the failing adjustment."""

    @property
    def rejects(self) -> list[Reject]:
        """Reject list when validation fails."""

    @property
    def outcomes(self) -> list[AccountAdjustmentOutcome]:
        """Account position outcomes returned on success."""

    @property
    def account_blocks(self) -> list[AccountBlock]:
        """Committed blocks on success; empty when the batch is rejected."""

    def __bool__(self) -> bool:
        """Boolean convenience alias for ``ok``."""

class AccountBlock:
    """An account-level block record returned by a policy callback."""

    def __init__(
        self,
        *,
        policy: str,
        code: str,
        reason: str,
        details: str,
        user_data: int = 0,
    ) -> None: ...
    @property
    def code(self) -> str:
        """Stable machine-readable reject code."""

    @property
    def policy(self) -> str:
        """Policy name that produced the block."""

    @property
    def reason(self) -> str:
        """Human-readable reject reason."""

    @property
    def details(self) -> str:
        """Case-specific reject details."""

    @property
    def user_data(self) -> int:
        """Opaque caller-defined integer token.

        Constructing ``AccountBlock`` raises ``ValueError`` for an unrecognized
        code and ``OverflowError`` for a token outside ``0..2**64-1``.
        ``Accounts.block_with_cause`` and ``AccountControl.block`` raise
        ``OverflowError`` only where the platform word is narrower than 64 bits.
        """

class AccountBlockOutcome:
    """Account block inserted for an account selected by the engine."""

    @property
    def account_id(self) -> AccountId:
        """Account for which the engine inserted the block."""

    @property
    def block(self) -> AccountBlock:
        """Account block inserted into engine state."""

class AccountBlockOutcomes:
    """Account-block outcomes for accounts selected by the engine."""

    @property
    def account_blocks(self) -> list[AccountBlockOutcome]:
        """Newly inserted blocks paired with their affected accounts."""

class PolicyConfigurationResult:
    """Accepted runtime policy configuration result.

    A SpotFunds account-PnL force-set exposes its policy-reported breach or halt
    block even when the account already has a block. The engine processes each
    block request before returning and preserves the existing first cause. The
    caller supplied the affected account, so the blocks do not repeat it.
    """

    @property
    def account_blocks(self) -> list[AccountBlock]:
        """Account blocks exposed by the accepted configuration operation."""

class PostTradeResult:
    """
    Result of ``Engine.apply_execution_report``.

    A non-empty ``account_blocks`` list means at least one policy entered a
    blocked state after the report was applied.

    Post-trade processing is **not** atomic: ``account_pnls`` and
    ``account_adjustments`` reflect storage mutations that have already been
    applied, so callers must propagate both downstream even when
    ``account_blocks`` is non-empty.
    """

    def __init__(
        self,
        *,
        account_blocks: typing.Iterable[AccountBlock] | None = None,
        account_pnls: typing.Iterable[AccountPnlOutcome] | None = None,
        account_adjustments: typing.Iterable[AccountAdjustmentOutcome] | None = None,
    ) -> None: ...
    @property
    def account_blocks(self) -> list[AccountBlock]:
        """Account blocks reported by policies.

        Non-empty when a kill switch fired.
        """

    @property
    def account_pnls(self) -> list[AccountPnlOutcome]:
        """Account-level PnL outcomes reported by policies.

        A computed outcome with a nonzero delta changed its ledger; a zero delta
        recomputed it unchanged. A halt-reason outcome has no authoritative PnL
        value and must not be interpreted as zero. SpotFunds engages this line
        only for a realizing fill or a nonzero fee. Opening, same-direction,
        and zero-quantity fills without a nonzero fee, plus zero fees alone,
        emit no outcome and require no account currency or FX for this line. A
        nonzero fee engages both position and account rows regardless of fill
        quantity. SpotFunds emits a halt reason only when the current report
        transitions the account accumulator to halted; later reports omit the
        unchanged halt. Position force-sets do not re-arm it.
        """

    @property
    def account_adjustments(self) -> list[AccountAdjustmentOutcome]:
        """Per-asset policy position outcomes in registration order."""

class AccountControl:
    """Per-account handle to the engine's account-block facility.

    Valid to use only within the pre-trade processing of the request it belongs
    to - from the callback that produced it through the commit or rollback of
    that request's reservation (so it may be retained for a deferred mutation
    commit/rollback callback). Recording a block through it after that pre-trade
    transaction has completed is unspecified and must not be relied upon.
    """

    def block(self, block: AccountBlock) -> None:
        """Record this callback's block against its bound account.

        Constructing ``AccountBlock`` raises ``ValueError`` for an unrecognized
        code and ``OverflowError`` for a token outside ``0..2**64-1``. This
        method raises ``OverflowError`` only where the platform word is
        narrower than 64 bits.
        """

class Context:
    """Context of the current pre-trade operation."""

    @property
    def account_id(self) -> AccountId:
        """Account read at engine entry; ValueError if unreadable.

        The engine reads the account once.
        """

    @property
    def is_drop_copy(self) -> bool: ...
    def record_drop_copy_start_mutation(self, mutation: _Mutation) -> None: ...
    @property
    def account_control(self) -> AccountControl | None: ...
    @property
    def account_group(self) -> AccountGroupId | None: ...

class AccountAdjustmentContext:
    """Context of the current account-adjustment operation."""

    @property
    def account_control(self) -> AccountControl: ...
    @property
    def account_group(self) -> AccountGroupId | None: ...

class PostTradeContext:
    """Context of the current post-trade operation."""

    @property
    def account_id(self) -> AccountId:
        """Account read at engine entry; ValueError if unreadable.

        The engine reads the account once.
        """

    @property
    def account_group(self) -> AccountGroupId | None: ...

class OrderSizeLimit:
    """Optional quantity and notional caps for one order.

    Quantity resolves by underlying asset and notional by settlement asset.
    An absent cap constrains nothing, and within a metric's account-and-asset
    then asset chain a matching barrier without that metric is skipped. The
    broker barrier is additive: each cap it carries applies to every order in
    addition to both asset chains. A cap rejects an order whose metric value is
    above it; a cap of zero rejects positive metric values and admits a value of
    exactly zero. At least one cap must be set.
    """

    def __init__(
        self,
        *,
        max_quantity: param.Quantity | None = None,
        max_notional: param.Volume | None = None,
    ) -> None:
        """Create order size limits."""
        _ = (max_quantity, max_notional)

class SyncedEngineBuilder:
    """Second stage of the engine builder (sync policy already chosen). Add at
    least one
    policy to obtain a ReadyEngineBuilder."""

    def pre_trade(
        self,
        policy: Policy,
        *,
        name: str | None = None,
        mode: pretrade.RuleMode | None = None,
    ) -> ReadyEngineBuilder:
        """Register a policy; None or empty name uses the policy name.

        None mode means Reject.
        Mode strings use exact PascalCase; invalid modes raise ValueError.

        A policy that keeps its own state - Spot Funds, the rate limit, the
        P&L bounds kill switch, or a custom policy that holds funds or counts -
        is registered in "Reject" mode; a custom one that needs review sets a
        review mode in :attr:`openpit.pretrade.policy.PolicyReject.mode` on the
        reject records it returns. Registered in a review mode, the changes it
        records as main-stage
        :attr:`openpit.pretrade.policy.PolicyPreTradeResult.mutations` for an
        order it marks in pre-trade are rolled back, also after the reviewer
        confirms that order; changes it makes at once, such as rate-limit
        counters, stay.
        For Spot Funds this means nothing is held, no lock price is recorded,
        balances and positions are not updated, and a later fill or cancel of
        that order can block the account for a missing lock price. The rejects
        and account blocks it returns become marks or are dropped unless their
        code is an evaluation failure, so a P&L kill switch registered this way
        does not block the account on a fill; a block it writes directly through
        :class:`openpit.pretrade.AccountControl` and a block from an accepted
        account adjustment latch in any mode.
        """
        _ = (policy, name, mode)

    def builtin(
        self,
        builtin_ready_builder: typing.Any,
        *,
        name: str | None = None,
        mode: pretrade.RuleMode | None = None,
    ) -> ReadyEngineBuilder:
        """Register a built-in policy; None or empty name uses the policy name.

        None mode means Reject.
        Mode strings use exact PascalCase; invalid modes raise ValueError.

        A policy that keeps its own state - Spot Funds, the rate limit, the
        P&L bounds kill switch, or a custom policy that holds funds or counts -
        is registered in "Reject" mode; a custom one that needs review sets a
        review mode in :attr:`openpit.pretrade.policy.PolicyReject.mode` on the
        reject records it returns. Registered in a review mode, the changes it
        records as main-stage
        :attr:`openpit.pretrade.policy.PolicyPreTradeResult.mutations` for an
        order it marks in pre-trade are rolled back, also after the reviewer
        confirms that order; changes it makes at once, such as rate-limit
        counters, stay.
        For Spot Funds this means nothing is held, no lock price is recorded,
        balances and positions are not updated, and a later fill or cancel of
        that order can block the account for a missing lock price. The rejects
        and account blocks it returns become marks or are dropped unless their
        code is an evaluation failure, so a P&L kill switch registered this way
        does not block the account on a fill; a block it writes directly through
        :class:`openpit.pretrade.AccountControl` and a block from an accepted
        account adjustment latch in any mode.
        """
        _ = (builtin_ready_builder, name, mode)

    def market_data(self, default_ttl: QuoteTtl) -> MarketDataBuilder:
        """Create a market-data service builder."""

class ReadyEngineBuilder:
    """Third stage of the engine builder (at least one policy registered).
    Accepts more
    policies and builds the engine."""

    def pre_trade(
        self,
        policy: Policy,
        *,
        name: str | None = None,
        mode: pretrade.RuleMode | None = None,
    ) -> ReadyEngineBuilder:
        """Register a policy; None or empty name uses the policy name.

        None mode means Reject.
        Mode strings use exact PascalCase; invalid modes raise ValueError.

        A policy that keeps its own state - Spot Funds, the rate limit, the
        P&L bounds kill switch, or a custom policy that holds funds or counts -
        is registered in "Reject" mode; a custom one that needs review sets a
        review mode in :attr:`openpit.pretrade.policy.PolicyReject.mode` on the
        reject records it returns. Registered in a review mode, the changes it
        records as main-stage
        :attr:`openpit.pretrade.policy.PolicyPreTradeResult.mutations` for an
        order it marks in pre-trade are rolled back, also after the reviewer
        confirms that order; changes it makes at once, such as rate-limit
        counters, stay.
        For Spot Funds this means nothing is held, no lock price is recorded,
        balances and positions are not updated, and a later fill or cancel of
        that order can block the account for a missing lock price. The rejects
        and account blocks it returns become marks or are dropped unless their
        code is an evaluation failure, so a P&L kill switch registered this way
        does not block the account on a fill; a block it writes directly through
        :class:`openpit.pretrade.AccountControl` and a block from an accepted
        account adjustment latch in any mode.
        """
        _ = (policy, name, mode)

    def builtin(
        self,
        builtin_ready_builder: typing.Any,
        *,
        name: str | None = None,
        mode: pretrade.RuleMode | None = None,
    ) -> ReadyEngineBuilder:
        """Register a built-in policy; None or empty name uses the policy name.

        None mode means Reject.
        Mode strings use exact PascalCase; invalid modes raise ValueError.

        A policy that keeps its own state - Spot Funds, the rate limit, the
        P&L bounds kill switch, or a custom policy that holds funds or counts -
        is registered in "Reject" mode; a custom one that needs review sets a
        review mode in :attr:`openpit.pretrade.policy.PolicyReject.mode` on the
        reject records it returns. Registered in a review mode, the changes it
        records as main-stage
        :attr:`openpit.pretrade.policy.PolicyPreTradeResult.mutations` for an
        order it marks in pre-trade are rolled back, also after the reviewer
        confirms that order; changes it makes at once, such as rate-limit
        counters, stay.
        For Spot Funds this means nothing is held, no lock price is recorded,
        balances and positions are not updated, and a later fill or cancel of
        that order can block the account for a missing lock price. The rejects
        and account blocks it returns become marks or are dropped unless their
        code is an evaluation failure, so a P&L kill switch registered this way
        does not block the account on a fill; a block it writes directly through
        :class:`openpit.pretrade.AccountControl` and a block from an accepted
        account adjustment latch in any mode.
        """
        _ = (builtin_ready_builder, name, mode)

    def market_data(self, default_ttl: QuoteTtl) -> MarketDataBuilder:
        """Create a market-data service builder."""

    def build(self) -> Engine:
        """Build an engine instance."""

class Engine:
    """Pre-trade risk engine.

    Account retirement is not exposed in Python. Python custom policies are
    treated as holding no account-scoped state during retirement.
    """

    @staticmethod
    def builder() -> EngineBuilder:
        """Create a new EngineBuilder."""

    def start_pre_trade(self, order: object) -> StartResult: ...
    def start_pre_trade_dry_run(self, order: object) -> DryRunReport:
        """Run a non-mutating simulation of the pre-trade start stage.

        Raises:
            TypeError: If ``order`` is not an order object or a policy returns
                a non-iterable value other than ``None``.
            ValueError: If a policy return value has an invalid reject field.
            AttributeError: If a policy return value lacks a required reject
                field.
            OverflowError: If a policy return value has a ``user_data`` token
                that fits in 64 bits but exceeds the platform's word size.
            Exception: Exceptions from policy callbacks or from Python code
                invoked while reading their return values keep their original
                type.
        """

    def execute_pre_trade(self, order: object) -> ExecuteResult:
        """Run start- and main-stage pre-trade checks.

        If discarding a review instance's tentative state fails, returns a
        rejected ExecuteResult with policy "Engine", scope RejectScope.ORDER,
        code RejectCode.SYSTEM_UNAVAILABLE, and reason "review rollback failed",
        instead of raising the rollback callback's exception. The kill switch is
        armed and later policies still ran. A policy callback exception raised
        in the same call still propagates with its original type and wins.
        Other mutation rollback failures, including ordinary reject
        compensation, still propagate with their original type, unless a review
        rollback in the same call also failed: then the full reject list is
        returned and nothing is raised.

        This identity is the engine's reserved report. A custom policy emitting
        it is treated as the engine: a mutation rollback exception parked in
        the same call is then not raised.
        """

    def apply_drop_copy(
        self,
        order: object,
    ) -> DropCopyResult:
        """Apply drop copy without enforcing ordinary rejects.

        ``order`` must carry a readable account id. An order whose account id
        cannot be read is reported as a ``MISSING_REQUIRED_FIELD`` reject in
        ``DropCopyResult.rejects`` before any policy runs.

        On success the result carries a single-use ``DropCopyOperation`` to
        commit or roll back; fatal evaluation failures are returned in
        ``DropCopyResult.rejects``. Account-control operations and rate-limit
        attempts are applied before this method returns and stay outside the
        operation's finalization boundary.

        A fully synchronized engine accepts concurrent calls for the same
        account, but individual storage accesses may interleave. Callers that
        require whole-pipeline isolation must serialize those calls externally.

        Raises:
            Exception: Re-raises the original exception from a custom policy
                or mutation callback. No successful result is returned.
            TypeError: The order does not expose the required Python model
                interface.
        """
        ...

    def execute_pre_trade_dry_run(self, order: object) -> DryRunReport:
        """Run a non-mutating simulation of the pre-trade start and main stages.

        Raises:
            TypeError: If ``order`` is not an order object, a start-stage policy
                returns a non-iterable value other than ``None``, or a
                main-stage
                policy return value has a non-iterable collection or an
                incompatible field type.
            ValueError: If a policy return value has an invalid field.
            openpit.param.ParamError: If a numeric field in a policy return
                value fails domain parsing or exceeds the supported decimal
                range.
            AttributeError: If a policy return value lacks a required attribute.
            OverflowError: If a policy return value has a ``user_data`` token
                that fits in 64 bits but exceeds the platform's word size.
            Exception: Exceptions from policy callbacks or from Python code
                invoked while reading their return values keep their original
                type.
        """

    def apply_execution_report(self, report: object) -> PostTradeResult: ...
    def apply_account_adjustment(
        self,
        account_id: param.AccountId,
        adjustments: typing.Iterable[AccountAdjustment],
    ) -> AccountAdjustmentBatchResult:
        """Apply an atomic account-adjustment batch.

        Returns:
            AccountAdjustmentBatchResult: The committed outcomes and blocks on
                success. A business reject is returned with ``ok`` false,
                ``failed_index`` set to the rejected item, and ``rejects``
                populated; it is not raised as an exception.

        Raises:
            TypeError: If the account ID, batch, or an adjustment has an
                incompatible Python type.
            Exception: A programming or runtime exception raised by a custom
                policy callback is propagated unchanged.
        """

    def accounts(self) -> Accounts:
        """Return a handle to the engine's account controls."""

    def configure(self) -> Configurator:
        """Return a handle to the engine's runtime policy settings registry."""

class Accounts:
    """Handle to the engine's account groups and pre-trade block controls.

    For an example of good practice in building a control plane on this SDK,
    see `Pit Officer <http://officer.openpit.dev/>`_.
    """

    def register_group(
        self,
        accounts: typing.Iterable[AccountId],
        group: AccountGroupId,
    ) -> None:
        """Register accounts in a group atomically.

        If joining changes effective currency, stored PnL and cost basis
        accumulated under the previous one lose their meaning; the SDK
        guarantees nothing about them.
        If membership changes the effective PnL barrier, this call checks
        current account PnL, treating an unset ledger as zero and halted state
        as a breach, and latches any resulting account block before returning.
        An unchanged effective barrier is not checked again.
        """

    def unregister_group(
        self,
        accounts: typing.Iterable[AccountId],
        group: AccountGroupId,
    ) -> None:
        """Remove accounts from a group atomically.

        If leaving changes effective currency, stored PnL and cost basis
        accumulated under the previous one lose their meaning; the SDK
        guarantees nothing about them.
        If membership changes the effective PnL barrier, this call checks
        current account PnL, treating an unset ledger as zero and halted state
        as a breach, and latches any resulting account block before returning.
        An unchanged effective barrier is not checked again.
        """

    def group_of(self, account: AccountId) -> AccountGroupId | None: ...
    def set_currency(self, account: AccountId, asset: param.Asset | str) -> None:
        """Set an account's explicit currency.

        Effective currency resolves through the account, then its group, then
        ``AccountGroupId.DEFAULT``.

        This write is unchecked and re-evaluates nothing. Stored PnL and cost
        basis accumulated under a different effective currency lose their
        meaning; the SDK guarantees nothing about them and does not convert,
        detect, or report the change. Barrier selection itself stays
        deterministic: new operations resolve the new effective currency;
        in-flight operations keep values already resolved in their snapshot.
        """

    def clear_currency(self, account: AccountId) -> None:
        """Clear an account's explicit currency.

        Effective currency resolves through the account, then its group, then
        ``AccountGroupId.DEFAULT``.

        This write is unchecked and re-evaluates nothing. Stored PnL and cost
        basis accumulated under a different effective currency lose their
        meaning; the SDK guarantees nothing about them and does not convert,
        detect, or report the change. Barrier selection itself stays
        deterministic: new operations resolve the new effective currency;
        in-flight operations keep values already resolved in their snapshot.
        """

    def set_group_currency(
        self, group: AccountGroupId | int, asset: param.Asset | str
    ) -> None:
        """Set the currency inherited by accounts in a group.

        ``AccountGroupId.DEFAULT`` is allowed and represents the global default
        tier. Effective currency resolves through the account, then its group,
        then ``AccountGroupId.DEFAULT``. This write is unchecked and
        re-evaluates nothing. Stored PnL and cost basis accumulated under a
        different effective currency lose their meaning; the SDK guarantees
        nothing about them and does not convert, detect, or report the change.
        New operations resolve the new effective currency; in-flight operations
        retain values already resolved in their operation snapshot.
        """

    def clear_group_currency(self, group: AccountGroupId | int) -> None:
        """Clear the currency inherited by accounts in a group.

        ``AccountGroupId.DEFAULT`` is allowed and represents the global default
        tier. Effective currency resolves through the account, then its group,
        then ``AccountGroupId.DEFAULT``. This write is unchecked and
        re-evaluates nothing. Stored PnL and cost basis accumulated under a
        different effective currency lose their meaning; the SDK guarantees
        nothing about them and does not convert, detect, or report the change.
        New operations resolve the new effective currency; in-flight operations
        retain values already resolved in their operation snapshot.
        """

    def block(self, account: AccountId, reason: str) -> None: ...
    def block_with_cause(self, account: AccountId, cause: AccountBlock) -> None:
        """Restore a persisted account block with its original cause.

        Later pre-trade requests reject with that cause before policies run.
        Provenance is not restored, so rollback cannot remove it; only
        ``unblock`` can. The first cause in the account's own slot wins; group
        and engine-wide blocks leave that slot free, and checks prefer account,
        group, then engine-wide causes. User data remains opaque bits with no
        engine-known referent after restart.

        Call on a newly built engine before pre-trade, adjustments, reports,
        drop copy, policy reconfiguration, or group changes can record a cause
        for the account. Do not race those operations with this call: a
        provisional cause can win, then roll back and leave no block.

        Constructing ``AccountBlock`` raises ``ValueError`` for an unrecognized
        code and ``OverflowError`` for a token outside ``0..2**64-1``. This
        method raises ``OverflowError`` only where the platform word is
        narrower than 64 bits.
        """

    def unblock(self, account: AccountId) -> None: ...
    def unblock_all(self) -> None: ...
    def replace_block_reason(self, account: AccountId, reason: str) -> None: ...
    def block_group(self, group: AccountGroupId, reason: str) -> None: ...
    def unblock_group(self, group: AccountGroupId) -> None: ...
    def replace_group_block_reason(
        self, group: AccountGroupId, reason: str
    ) -> None: ...

class Configurator:
    """Handle to the engine's runtime policy settings registry.

    Obtained from ``Engine.configure()``. The handle shares the engine's single
    settings registry, so changes made through it are visible to running
    policies immediately. It inherits the engine's synchronization mode.
    """

    def rate_limit(
        self,
        name: str,
        *,
        broker_barriers: list[pretrade.policies.RateLimitBrokerBarrier] | None = None,
        asset_barriers: list[pretrade.policies.RateLimitAssetBarrier] | None = None,
        account_barriers: list[pretrade.policies.RateLimitAccountBarrier] | None = None,
        account_asset_barriers: (
            list[pretrade.policies.RateLimitAccountAssetBarrier] | None
        ) = None,
    ) -> None:
        """Retune a registered rate-limit policy at runtime.

        *name* must match the name given to the policy at registration time.

        Axes passed as ``None`` are left unchanged. A supplied list REPLACES
        that axis wholesale: an empty list clears it. Clearing every axis is
        valid; the policy then admits every order without reading order fields.
        Barriers may be added and removed at runtime; a (key, mode) pair that
        survives a replacement keeps its live counter (no reset).
        *broker_barriers* replaces every mode on the broker axis; an empty
        list clears all broker modes. Repeated (key, mode) pairs and invalid
        modes raise ``PolicyConfigureError`` without changing any settings.
        A barrier's omitted mode or ``None`` means ``Reject``.
        Clearing an account or account-and-asset barrier keeps its
        sliding-window log; re-adding the key resumes counting orders still in
        its window, including rejected orders. Re-added broker and asset
        barriers start fresh windows.

        Policy settings use the named rate-limit entities from
        ``openpit.pretrade.policies``.

        Raises:
            PolicyConfigureError: If the policy is not found, has the wrong
                type, or the new settings fail validation.
        """

    def pnl_bounds_killswitch(
        self,
        name: str,
        *,
        broker_barriers: list[pretrade.policies.PnlBoundsBrokerBarrier] | None = None,
        account_barriers: (
            list[pretrade.policies.PnlBoundsAccountAssetBarrierUpdate] | None
        ) = None,
    ) -> None:
        """Retune a registered P&L bounds kill-switch policy at runtime.

        *name* must match the name given to the policy at registration time.

        Broker keys are (settlement asset, mode). Account keys are (account,
        settlement asset, mode), with the mode taken from ``barrier.mode``.
        Runtime updates preserve live accumulated P&L.

        An axis passed as ``None`` is left unchanged; an empty list replaces
        the axis with an empty set (subject to the at-least-one-barrier rule).

        See :class:`openpit.pretrade.policies.PnlBoundsKillswitchBuilder`
        for how barrier breaches are handled.

        Raises:
            PolicyConfigureError: If the policy is not found, has the wrong
                type, or the new settings fail validation. Duplicate barrier
                keys give kind ``Validation`` and leave both axes unchanged.
        """

    def set_account_pnl(
        self,
        name: str,
        *,
        account: param.AccountId,
        settlement_asset: param.Asset,
        pnl: param.Pnl,
    ) -> None:
        """Force-set the live accumulated P&L for one account entry.

        ``name`` must match the name given to the P&L bounds kill-switch policy
        at
        registration time.

        Unlike :meth:`pnl_bounds_killswitch`, which retunes bounds and never
        touches accumulated P&L, this is an absolute assignment (upsert) of the
        live accumulator for ``(account, settlement_asset)``. The new value is
        evaluated against the live bounds on the next order. This call never
        clears an existing account block.

        Raises:
            PolicyConfigureError: If the policy is not found or has a different
                type than a P&L bounds kill-switch policy.
        """

    def review_rule(
        self,
        name: str,
        *,
        global_rule: pretrade.policies.ReviewRule | None = None,
        clear_global_rule: bool = False,
        account_group_rules: list[pretrade.policies.ReviewRule] | None = None,
        account_rules: list[pretrade.policies.ReviewRule] | None = None,
    ) -> None:
        """Update the rules of a named review-rule policy.

        None keeps the corresponding level. A list replaces the entire
        level and an empty list clears it. Set clear_global_rule=True to
        remove the global rule.

        Raises:
            ValueError: A rule has incompatible IDs for its level, or
                global_rule and clear_global_rule are given together.
            PolicyConfigureError: The policy name, type, or rules are invalid.
        """

    def order_size_limit(
        self,
        name: str,
        *,
        broker: pretrade.policies.OrderSizeBrokerBarrier | None = None,
        clear_broker: bool = False,
        asset_barriers: list[pretrade.policies.OrderSizeAssetBarrier] | None = None,
        account_asset_barriers: (
            list[pretrade.policies.OrderSizeAccountAssetBarrier] | None
        ) = None,
    ) -> None:
        """Retune a registered order-size-limit policy at runtime.

        *name* must match the name given to the policy at registration time.

        Policy settings use the named order-size entities from
        ``openpit.pretrade.policies``.

        Quantity caps resolve by underlying asset and notional caps by
        settlement asset. An absent cap constrains nothing, within a metric's
        account-and-asset then asset chain a matching barrier without that
        metric is skipped, broker caps apply to every order in addition to
        both asset chains, and a zero cap rejects positive metric values while
        admitting a value of exactly zero.

        ``broker=None`` and axis arguments passed as ``None`` are left
        unchanged; ``clear_broker=True`` removes the broker barrier. An empty
        list replaces that axis with an empty set. Clearing every axis is valid;
        the policy then admits every order without reading order fields.

        Raises:
            PolicyConfigureError: If the policy is not found, has the wrong
                type, or the new settings fail validation.
        """

    def spot_funds(
        self,
        name: str,
        *,
        global_slippage_bps: int | None = None,
        pricing_source: pretrade.policies.SpotFundsPricingSource | None = None,
        overrides: list[pretrade.policies.SpotFundsOverrideEntry] = ...,
        global_limit_mode: pretrade.policies.SpotFundsLimitMode | None = None,
        account_limit_modes: list[
            pretrade.policies.SpotFundsLimitModeAccountEntry
        ] = ...,
        account_group_limit_modes: list[
            pretrade.policies.SpotFundsLimitModeAccountGroupEntry
        ] = ...,
        position_limits: list[pretrade.policies.SpotFundsPositionLimitEntry] = ...,
        short_limits: list[pretrade.policies.SpotFundsPositionLimitEntry] = ...,
    ) -> None:
        """Retune a registered spot-funds policy at runtime.

        *name* must match the name given to the policy at registration time.

        *global_slippage_bps* replaces the global slippage when provided.

        *pricing_source* is a
        :class:`~openpit.pretrade.policies.SpotFundsPricingSource`, or ``None``
        to leave the current source unchanged.

        *overrides* contains
        :class:`~openpit.pretrade.policies.SpotFundsOverrideEntry` entries that
        replace individual cascade entries.

        *global_limit_mode* is a
        :class:`~openpit.pretrade.policies.SpotFundsLimitMode`, or ``None`` to
        leave the global insufficient-funds limit mode unchanged.
        Its values are ``ENFORCE``, ``TRACK_ONLY``, ``REVIEW_WITH_HOLD`` and
        ``REVIEW_WITHOUT_HOLD``. Review modes request review on insufficient
        funds with or without a hold respectively; sufficient funds produce
        a normal hold without a mark.

        *account_limit_modes* and *account_group_limit_modes* contain
        :class:`~openpit.pretrade.policies.SpotFundsLimitModeAccountEntry` and
        :class:`~openpit.pretrade.policies.SpotFundsLimitModeAccountGroupEntry`
        entries; each pins the entry's ``mode`` for that scope, or clears the
        pin (deferring to the next cascade tier) when ``mode`` is ``None``.

        *short_limits* uses the same entries as *position_limits*. A value
        authorizes sales beyond inventory while the projected position stays
        at or above minus the depth; the depth also applies in track-only
        mode and never authorizes spending the quote asset. The mode defaults
        to ``RuleMode.REJECT``; use ``None`` as the limit to clear that mode.
        Repeated (account, asset, mode) keys raise ``PolicyConfigureError``
        without applying any changes. A Reject breach is
        ``PositionLimitExceeded`` at Order scope; a review breach adds a
        ``PositionLimitExceeded`` review mark with the depth's mode. With no
        remaining short limit the ordinary funds check applies again. A
        change applies from the next order.

        *position_limits* contains
        :class:`~openpit.pretrade.policies.SpotFundsPositionLimitEntry`
        entries. Each pins or replaces an inclusive long and short position
        magnitude keyed by account, asset and rule mode. The mode is normalized
        and validated when ``SpotFundsPositionLimitEntry`` is constructed;
        omitted or explicit ``None`` is stored as ``RuleMode.REJECT``.
        Each entry requires a ``limit``; explicit ``None``
        clears only that mode's bound, leaving other modes unchanged.
        Repeated (account, asset, mode) keys raise ``PolicyConfigureError``
        without applying any changes.
        The checked position starts with recorded
        available plus held. Long projections
        add open incoming, and short projections subtract open held. Fills
        and releases never take either below zero; when an account
        adjustment leaves the order side's one negative, that projection is
        undefined and every configured limit reports
        ``PositionLimitExceeded`` in its own mode. Only the side the order
        moves toward is checked, so a
        reducing order passes while its projection stays within the bound.
        A Reject breach is ``PositionLimitExceeded`` at Order scope; a review
        breach adds a ``PositionLimitExceeded`` review mark with the limit's
        mode. An inexact projection rejects with ``ArithmeticOverflow`` at
        Order scope in every mode. Changes apply
        from the next order without re-evaluating open reservations.

        Raises:
            PolicyConfigureError: If the policy is not found, has the wrong
                type, or the new settings fail validation.
        """

    def spot_funds_pnl_bounds_killswitch(
        self,
        name: str,
        *,
        global_barriers: (
            list[pretrade.policies.SpotFundsPnlBoundsBarrier] | None
        ) = None,
        account_group_barriers: (
            list[pretrade.policies.SpotFundsPnlBoundsAccountGroupBarrier] | None
        ) = None,
        account_barriers: (
            list[pretrade.policies.SpotFundsPnlBoundsAccountBarrier] | None
        ) = None,
    ) -> AccountBlockOutcomes:
        """Retune the account P&L bounds axis of a spot-funds policy.

        *name* must match the name given to the spot-funds policy at
        registration time.

        Omitted lists or ``None`` stay unchanged. A supplied global list
        replaces
        every mode of the global slot. A supplied group or account list replaces
        that tier wholesale: every group or account, every mode. An empty list
        clears the corresponding tier or global slot.
        Repeated modes for the same target raise ``PolicyConfigureError`` and
        leave all settings unchanged. Each barrier must specify its currency
        and configure at least one bound.

        With a known effective account currency, an account-tier mismatch
        fails closed and blocks the account; account-group and global
        mismatches are skipped. A known-currency account with no account
        barrier and no matching fallback has no effective barrier, but its PnL
        keeps accumulating and publishing. Without an effective currency, the
        first in-scope barrier applies. Bounds are compared as stored and are
        never FX-converted.

        An account whose effective barrier changed is evaluated against its
        stored account P&L before this call returns: an already halted account,
        or one already beyond the new Reject-mode barrier, is blocked here
        before
        its next fill, and the result carries the block the engine has already
        recorded. Each ``AccountBlockOutcome`` identifies the affected account
        together with its newly inserted block. Removing the last effective
        barrier reports no block and does not release an existing block.
        Clearing an override can expose a fallback barrier; the fallback is
        evaluated normally and may record and report a block.

        Raises:
            ValueError: If a barrier value is invalid. Validation happens
                during this call, before core configuration is attempted.
            PolicyConfigureError: If the policy is not found, has the wrong
                type, or the new settings fail validation.
        """

    def set_spot_funds_account_pnl(
        self,
        name: str,
        *,
        account: param.AccountId,
        state: param.Pnl | PnlHaltReason,
    ) -> PolicyConfigurationResult:
        """Force-set live spot-funds account P&L state for one account.

        *name* must match the name given to the spot-funds policy at
        registration time.

        Unlike :meth:`spot_funds_pnl_bounds_killswitch`, which retunes bounds
        and never touches accumulated P&L, this is an absolute assignment
        (upsert) of the live accumulator for ``account``. A numeric assignment
        beyond an effective Reject-mode bound returns the policy-reported block.
        A review-mode breach returns no block and no review mark: configuration
        emits no marks. A halted assignment with an effective barrier of any
        mode returns the block, even when the account is already blocked. The
        engine processes the block before returning and preserves the existing
        first cause.

        Raises:
            PolicyConfigureError: If the policy is not found or has a different
                type than a spot-funds policy.
        """

class EngineBuilder:
    """First stage of the engine builder."""

    def full_sync(self) -> SyncedEngineBuilder:
        """Use full synchronization (concurrent cross-thread calls safe)."""

    def no_sync(self) -> SyncedEngineBuilder:
        """Keep the handle on its creating thread with no synchronization.

        This mode adds no synchronization overhead.
        """

    def account_sync(self) -> SyncedEngineBuilder:
        """Use account synchronization.

        Concurrent use is safe when the caller pins each account to one chain.
        """
