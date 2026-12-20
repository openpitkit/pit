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

"""Built-in pre-trade policy builders for the Python binding."""

from __future__ import annotations

import dataclasses
import datetime
import enum
import typing

from .. import _enum, marketdata
from .._openpit import OrderSizeLimit, _check_review_rule_level
from ._enum import RuleMode

if typing.TYPE_CHECKING:
    from .. import param
    from ..core import Instrument
    from ._enum import RuleMode

DEFAULT_POLICY_GROUP_ID = 0


def _normalize_rule_mode(value: object, owner: str) -> RuleMode:
    if value is None:
        return RuleMode.REJECT
    message = f"{owner}.mode must be 'Reject', 'ReviewWithHold', or 'ReviewWithoutHold'"
    if not issubclass(type(value), str):
        raise ValueError(message)
    try:
        return RuleMode(str.__str__(value))
    except ValueError:
        raise ValueError(f"{message}, got {str.__repr__(value)}") from None


OrderSizeLimit.__doc__ = """
Optional quantity and notional caps for one order.

Args:
    max_quantity: Maximum quantity, resolved by underlying asset. ``None``
        does not constrain quantity.
    max_notional: Maximum notional, resolved by settlement asset. ``None``
        does not constrain notional.

Each metric resolves its own account-and-asset, then asset chain. A matching
barrier that does not carry that metric is skipped within that chain. The broker
barrier applies each cap it carries to every order in addition to both asset
chains. A cap rejects an order whose metric value is above it; a cap of zero
rejects positive metric values and admits a value of exactly zero. At least one
cap must be set; the core reports an error otherwise.

Use as ``limit`` inside :class:`OrderSizeBrokerBarrier`,
:class:`OrderSizeAssetBarrier`, or :class:`OrderSizeAccountAssetBarrier`.
"""

# ---------------------------------------------------------------------------
# Rate limit
# ---------------------------------------------------------------------------


@dataclasses.dataclass(frozen=True)
class RateLimit:
    """Maximum orders within a time window.

    Broker and asset barriers count orders with an approximate fixed-window
    counter: at a window boundary the observed burst can briefly reach up to
    ``2 * max_orders``. Account and account+asset barriers count them with a
    precise sliding-window log.

    Every attempt that reaches the start hook counts on every threshold,
    a confirmed re-run included; under ``confirmed`` the engine ignores
    review marks.

    Args:
        max_orders: Maximum number of orders accepted within *window*.
        window: Length of the time window.
    """

    max_orders: int
    window: datetime.timedelta


@dataclasses.dataclass(frozen=True)
class RateLimitBrokerBarrier:
    """Rate limit applied across the entire broker.

    Args:
        limit: The rate limit definition.
        mode: Rule mode, part of the barrier's key. None means Reject.
    """

    limit: RateLimit
    mode: RuleMode | None = None


@dataclasses.dataclass(frozen=True)
class RateLimitAssetBarrier:
    """Rate limit applied per settlement asset.

    Args:
        limit: The rate limit definition.
        settlement_asset: Settlement asset symbol this barrier tracks.
        mode: Rule mode, part of the barrier's key. None means Reject.
    """

    limit: RateLimit
    settlement_asset: param.Asset
    mode: RuleMode | None = None


@dataclasses.dataclass(frozen=True)
class RateLimitAccountBarrier:
    """Rate limit applied per account.

    Args:
        limit: The rate limit definition.
        account_id: Account this barrier applies to.
        mode: Rule mode, part of the barrier's key. None means Reject.
    """

    limit: RateLimit
    account_id: param.AccountId
    mode: RuleMode | None = None


@dataclasses.dataclass(frozen=True)
class RateLimitAccountAssetBarrier:
    """Rate limit applied per (account, settlement asset) pair.

    Args:
        limit: The rate limit definition.
        account_id: Account this barrier applies to.
        settlement_asset: Settlement asset symbol this barrier tracks.
        mode: Rule mode, part of the barrier's key. None means Reject.
    """

    limit: RateLimit
    account_id: param.AccountId
    settlement_asset: param.Asset
    mode: RuleMode | None = None


class RateLimitReadyBuilder:
    """Fully-configured rate-limit policy builder.

    Obtain an instance via :func:`build_rate_limit` and one of its axis
    methods.  All axis methods return ``self`` so they can be chained.
    Pass to ``SyncedEngineBuilder.builtin()`` or
    ``ReadyEngineBuilder.builtin()`` to register on an engine.
    A mode is part of each barrier's key; repeated (key, mode) pairs fail
    the engine build with ``ValueError``.
    """

    def __init__(self) -> None:
        self._broker: list[RateLimitBrokerBarrier] = []
        self._asset: list[RateLimitAssetBarrier] = []
        self._account: list[RateLimitAccountBarrier] = []
        self._account_asset: list[RateLimitAccountAssetBarrier] = []
        self._policy_group_id = DEFAULT_POLICY_GROUP_ID

    def with_policy_group_id(self, policy_group_id: int) -> RateLimitReadyBuilder:
        """Assign the policy group tag."""
        self._policy_group_id = policy_group_id
        return self

    def broker_barriers(
        self, *barriers: RateLimitBrokerBarrier
    ) -> RateLimitReadyBuilder:
        """Append broker-wide barriers, one per mode.

        A repeated mode fails the engine build with ``ValueError``.
        """
        self._broker.extend(barriers)
        return self

    def asset_barriers(self, *barriers: RateLimitAssetBarrier) -> RateLimitReadyBuilder:
        """Append per-settlement-asset rate-limit barriers."""
        self._asset.extend(barriers)
        return self

    def account_barriers(
        self, *barriers: RateLimitAccountBarrier
    ) -> RateLimitReadyBuilder:
        """Append per-account rate-limit barriers."""
        self._account.extend(barriers)
        return self

    def account_asset_barriers(
        self, *barriers: RateLimitAccountAssetBarrier
    ) -> RateLimitReadyBuilder:
        """Append per-(account, settlement-asset) rate-limit barriers."""
        self._account_asset.extend(barriers)
        return self

    def _build(
        self,
        builder: typing.Any,
        *,
        name: str | None = None,
        mode: RuleMode | None = None,
    ) -> None:
        """Contract hook invoked by ``builtin()`` to register this policy."""
        builder._add_builtin_rate_limit(
            name=name,
            mode=mode,
            policy_group_id=self._policy_group_id,
            broker_barriers=self._broker,
            asset_barriers=self._asset,
            account_barriers=self._account,
            account_asset_barriers=self._account_asset,
        )


class RateLimitBuilder:
    """Entry point for the rate-limit policy builder.

    Call :func:`build_rate_limit` to obtain an instance, then call one of
    the axis methods to obtain a :class:`RateLimitReadyBuilder`.
    """

    #: Registration name of the rate-limit policy. Pass to
    #: ``engine.configure().rate_limit`` to retune it at runtime.
    NAME: str = "RateLimitPolicy"

    def __init__(self) -> None:
        self._ready = RateLimitReadyBuilder()

    def with_policy_group_id(self, policy_group_id: int) -> RateLimitBuilder:
        """Assign the policy group tag."""
        self._ready.with_policy_group_id(policy_group_id)
        return self

    def broker_barriers(
        self, *barriers: RateLimitBrokerBarrier
    ) -> RateLimitReadyBuilder:
        """Add one broker barrier per mode and return a ready builder.

        A repeated mode fails the engine build with ``ValueError``.
        """
        return self._ready.broker_barriers(*barriers)

    def asset_barriers(self, *barriers: RateLimitAssetBarrier) -> RateLimitReadyBuilder:
        """Add per-settlement-asset barriers and return a ready builder."""
        return self._ready.asset_barriers(*barriers)

    def account_barriers(
        self, *barriers: RateLimitAccountBarrier
    ) -> RateLimitReadyBuilder:
        """Add per-account barriers and return a ready builder."""
        return self._ready.account_barriers(*barriers)

    def account_asset_barriers(
        self, *barriers: RateLimitAccountAssetBarrier
    ) -> RateLimitReadyBuilder:
        """Add per-account/asset barriers and return a ready builder.

        The asset is the settlement asset.
        """
        return self._ready.account_asset_barriers(*barriers)


def build_rate_limit() -> RateLimitBuilder:
    """Return a new rate-limit policy builder.

    Calling an axis method with no barriers, such as ``asset_barriers()``,
    returns a ready builder for registering an empty policy. It admits every
    order without reading order fields and can be configured later through
    the engine's configurator.
    """
    return RateLimitBuilder()


# ---------------------------------------------------------------------------
# Order size limit
# ---------------------------------------------------------------------------


@dataclasses.dataclass(frozen=True)
class OrderSizeBrokerBarrier:
    """Broker-wide quantity and notional caps applied to every order.

    Args:
        limit: Optional caps. An absent cap constrains nothing, while a cap set
            to zero rejects positive metric values and admits a value of exactly
            zero.

    Each cap applies in addition to that metric's account-and-asset then asset
    chain.
    """

    limit: OrderSizeLimit


@dataclasses.dataclass(frozen=True)
class OrderSizeAssetBarrier:
    """Quantity and notional caps keyed independently by asset.

    Args:
        limit: Optional caps. A missing metric is skipped during its lookup
            chain; a zero cap rejects positive metric values and admits a value
            of exactly zero.
        asset: Underlying key for quantity and settlement key for notional.
    """

    limit: OrderSizeLimit
    asset: param.Asset


@dataclasses.dataclass(frozen=True)
class OrderSizeAccountAssetBarrier:
    """Quantity and notional caps keyed independently by account and asset.

    Args:
        limit: Optional caps. A missing metric is skipped during its lookup
            chain; a zero cap rejects positive metric values and admits a value
            of exactly zero.
        account_id: Account this barrier applies to.
        asset: Underlying key for quantity and settlement key for notional.
    """

    limit: OrderSizeLimit
    account_id: param.AccountId
    asset: param.Asset


class OrderSizeLimitReadyBuilder:
    """Fully-configured order-size-limit policy builder.

    Obtain via :func:`build_order_size_limit` followed by any axis method. All
    axis methods return ``self`` for chaining. Quantity resolves by underlying
    asset and notional by settlement asset. Within its account-and-asset then
    asset chain, each metric skips a matching barrier that omits its cap. An
    absent cap constrains nothing, while a zero cap rejects positive metric
    values and admits a value of exactly zero. Pass to
    ``SyncedEngineBuilder.builtin()`` or ``ReadyEngineBuilder.builtin()``.
    """

    def __init__(self) -> None:
        self._broker: OrderSizeBrokerBarrier | None = None
        self._asset: list[OrderSizeAssetBarrier] = []
        self._account_asset: list[OrderSizeAccountAssetBarrier] = []
        self._policy_group_id = DEFAULT_POLICY_GROUP_ID

    def with_policy_group_id(self, policy_group_id: int) -> OrderSizeLimitReadyBuilder:
        """Assign the policy group tag."""
        self._policy_group_id = policy_group_id
        return self

    def broker_barrier(
        self, barrier: OrderSizeBrokerBarrier
    ) -> OrderSizeLimitReadyBuilder:
        """Set or replace the additive broker-wide caps.

        Each cap applies to every order in addition to both asset chains. An
        absent cap constrains nothing; a zero cap rejects positive metric
        values and admits a value of exactly zero.
        """
        self._broker = barrier
        return self

    def asset_barriers(
        self, *barriers: OrderSizeAssetBarrier
    ) -> OrderSizeLimitReadyBuilder:
        """Append barriers keyed by underlying or settlement asset.

        Quantity uses the underlying key, notional uses the settlement key,
        and each chain skips a matching barrier that omits its metric.
        """
        self._asset.extend(barriers)
        return self

    def account_asset_barriers(
        self, *barriers: OrderSizeAccountAssetBarrier
    ) -> OrderSizeLimitReadyBuilder:
        """Append barriers keyed independently by account and asset.

        Quantity uses ``(account, underlying)`` and notional uses ``(account,
        settlement)``. Each chain skips a matching barrier that omits its
        metric.
        """
        self._account_asset.extend(barriers)
        return self

    def _build(
        self,
        builder: typing.Any,
        *,
        name: str | None = None,
        mode: RuleMode | None = None,
    ) -> None:
        """Contract hook invoked by ``builtin()`` to register this policy."""
        builder._add_builtin_order_size_limit(
            name=name,
            mode=mode,
            policy_group_id=self._policy_group_id,
            broker=self._broker.limit if self._broker is not None else None,
            asset_barriers=[(b.limit, b.asset) for b in self._asset],
            account_asset_barriers=[
                (b.limit, b.account_id.value, b.asset) for b in self._account_asset
            ],
        )


class OrderSizeLimitBuilder:
    """Entry point for the order-size-limit policy builder.

    Call :func:`build_order_size_limit` to obtain an instance, then call any
    axis method to obtain an :class:`OrderSizeLimitReadyBuilder`. Quantity caps
    resolve by underlying asset and notional caps by settlement asset. An
    absent cap constrains nothing. Within the account-and-asset then asset
    chain, matching barriers without that metric are skipped. A zero cap rejects
    positive metric values and admits a value of exactly zero.
    """

    #: Registration name of the order-size-limit policy. Pass to
    #: ``engine.configure().order_size_limit`` to retune it at runtime.
    NAME: str = "OrderSizeLimitPolicy"

    def __init__(self) -> None:
        self._ready = OrderSizeLimitReadyBuilder()

    def with_policy_group_id(self, policy_group_id: int) -> OrderSizeLimitBuilder:
        """Assign the policy group tag."""
        self._ready.with_policy_group_id(policy_group_id)
        return self

    def broker_barrier(
        self, barrier: OrderSizeBrokerBarrier
    ) -> OrderSizeLimitReadyBuilder:
        """Set additive broker-wide caps and return a ready builder.

        Each cap applies to every order in addition to both asset chains. An
        absent cap constrains nothing; a zero cap rejects positive metric
        values and admits a value of exactly zero.
        """
        return self._ready.broker_barrier(barrier)

    def asset_barriers(
        self, *barriers: OrderSizeAssetBarrier
    ) -> OrderSizeLimitReadyBuilder:
        """Add barriers keyed by underlying or settlement asset.

        Quantity uses the underlying key, notional uses the settlement key,
        and each chain skips a matching barrier that omits its metric.
        """
        return self._ready.asset_barriers(*barriers)

    def account_asset_barriers(
        self, *barriers: OrderSizeAccountAssetBarrier
    ) -> OrderSizeLimitReadyBuilder:
        """Add barriers keyed independently by account and asset.

        Quantity uses ``(account, underlying)`` and notional uses ``(account,
        settlement)``. Each chain skips a matching barrier that omits its
        metric.
        """
        return self._ready.account_asset_barriers(*barriers)


def build_order_size_limit() -> OrderSizeLimitBuilder:
    """Return a new order-size-limit policy builder.

    Calling an axis method with no barriers, such as ``asset_barriers()``,
    returns a ready builder for registering an empty policy. It admits every
    order without reading order fields and can be configured later through
    the engine's configurator.
    """
    return OrderSizeLimitBuilder()


# ---------------------------------------------------------------------------
# Review rules
# ---------------------------------------------------------------------------


@dataclasses.dataclass(frozen=True)
class ReviewRule:
    """Match orders at one account, account-group, or global level.

    Set only the ID required by the chosen level. Global rules have neither
    ID. With no instrument list, the rule matches every instrument. A list
    matches exact instrument pairs and must be non-empty and contain no
    duplicates.
    """

    account_id: param.AccountId | None = None
    account_group_id: param.AccountGroupId | None = None
    instruments: list[Instrument] | None = None


class ReviewRuleReadyBuilder:
    """Review-rule policy builder ready for ``builtin()``.

    A matching order yields one ``COMPLIANCE_RESTRICTION`` per instance. Its
    registration mode determines whether it rejects the order or marks it for
    review.
    """

    def __init__(self) -> None:
        self._global: ReviewRule | None = None
        self._groups: list[ReviewRule] = []
        self._accounts: list[ReviewRule] = []
        self._policy_group_id = DEFAULT_POLICY_GROUP_ID

    def with_policy_group_id(self, policy_group_id: int) -> ReviewRuleReadyBuilder:
        """Assign the policy group tag."""
        self._policy_group_id = policy_group_id
        return self

    def global_rule(self, rule: ReviewRule) -> ReviewRuleReadyBuilder:
        """Set or replace the rule for all accounts."""
        _check_review_rule_level(rule, "global")
        self._global = rule
        return self

    def account_group_rules(self, *rules: ReviewRule) -> ReviewRuleReadyBuilder:
        """Append rules keyed by account group."""
        for rule in rules:
            _check_review_rule_level(rule, "account group")
        self._groups.extend(rules)
        return self

    def account_rules(self, *rules: ReviewRule) -> ReviewRuleReadyBuilder:
        """Append rules keyed by account."""
        for rule in rules:
            _check_review_rule_level(rule, "account")
        self._accounts.extend(rules)
        return self

    def _build(
        self,
        builder: typing.Any,
        *,
        name: str | None = None,
        mode: RuleMode | None = None,
    ) -> None:
        """Register this instance through the engine builder."""
        builder._add_builtin_review_rule(
            name=name,
            mode=mode,
            policy_group_id=self._policy_group_id,
            global_rule=self._global,
            account_group_rules=self._groups,
            account_rules=self._accounts,
        )


class ReviewRuleBuilder:
    """Entry point for building a review-rule policy.

    Use a rule method to obtain a :class:`ReviewRuleReadyBuilder`.
    """

    #: Default registration name used for runtime configuration.
    NAME: str = "ReviewRulePolicy"

    def __init__(self) -> None:
        self._ready = ReviewRuleReadyBuilder()

    def with_policy_group_id(self, policy_group_id: int) -> ReviewRuleBuilder:
        """Assign the policy group tag."""
        self._ready.with_policy_group_id(policy_group_id)
        return self

    def global_rule(self, rule: ReviewRule) -> ReviewRuleReadyBuilder:
        """Set a global rule and return a ready builder."""
        return self._ready.global_rule(rule)

    def account_group_rules(self, *rules: ReviewRule) -> ReviewRuleReadyBuilder:
        """Add account-group rules and return a ready builder."""
        return self._ready.account_group_rules(*rules)

    def account_rules(self, *rules: ReviewRule) -> ReviewRuleReadyBuilder:
        """Add account rules and return a ready builder."""
        return self._ready.account_rules(*rules)


def build_review_rule() -> ReviewRuleBuilder:
    """Return a new review-rule policy builder.

    Call ``account_group_rules()`` or ``account_rules()`` without rules to
    register an empty policy. It admits every order and can be configured
    later through the engine's configurator.
    """
    return ReviewRuleBuilder()


# ---------------------------------------------------------------------------
# P&L bounds kill-switch
# ---------------------------------------------------------------------------


@dataclasses.dataclass(frozen=True)
class PnlBoundsBrokerBarrier:
    """Broker-level P&L bounds barrier.

    Args:
        settlement_asset: Settlement asset tracked by this barrier.
        lower_bound: Optional lower P&L bound (typically a negative loss limit).
        upper_bound: Optional upper P&L bound (typically a positive profit
        limit).
        mode: Enforcement mode. Defaults to ``None``, which means
            ``RuleMode.REJECT``. The exact strings ``"Reject"``,
            ``"ReviewWithHold"``, and ``"ReviewWithoutHold"`` are also accepted.

    At least one of *lower_bound* or *upper_bound* must be provided.
    The broker list accepts one barrier per (settlement asset, mode), so
    Reject and review barriers for the same settlement asset can coexist.

    Raises:
        ValueError: If *mode* is invalid.
    """

    settlement_asset: param.Asset
    lower_bound: param.Pnl | None = None
    upper_bound: param.Pnl | None = None
    mode: RuleMode | None = dataclasses.field(default=None, kw_only=True)

    def __post_init__(self) -> None:
        object.__setattr__(
            self, "mode", _normalize_rule_mode(self.mode, "PnlBoundsBrokerBarrier")
        )


@dataclasses.dataclass(frozen=True)
class PnlBoundsAccountAssetBarrier:
    """Per-(account, settlement asset, mode) P&L bounds refinement.

    The account list accepts one barrier per (account, settlement asset, mode).
    Reject and review barriers for the same account and settlement asset can
    coexist and must have equal *initial_pnl* values.

    Args:
        barrier: Settlement asset, bounds, and mode for this account barrier.
        account_id: Account this barrier applies to.
        initial_pnl: Starting accumulated P&L, consumed at construction only.
            Seeds P&L accrued before the engine started.
    """

    barrier: PnlBoundsBrokerBarrier
    account_id: param.AccountId
    initial_pnl: param.Pnl


@dataclasses.dataclass(frozen=True)
class PnlBoundsAccountAssetBarrierUpdate:
    """Runtime replacement for a per-account P&L bounds barrier.

    Runtime updates preserve the live accumulated P&L. The account list accepts
    one barrier per (account, settlement asset, mode), so Reject and review
    barriers for the same account and settlement asset can coexist.

    Args:
        barrier: Settlement asset, replacement bounds, and mode for this
        account.
        account_id: Account this replacement barrier applies to.
    """

    barrier: PnlBoundsBrokerBarrier
    account_id: param.AccountId


class PnlBoundsKillswitchReadyBuilder:
    """Fully-configured P&L bounds kill-switch policy builder.

    Obtain via :func:`build_pnl_bounds_killswitch` and one axis method.
    All axis methods return ``self`` for chaining.  Pass to
    ``SyncedEngineBuilder.builtin()`` or ``ReadyEngineBuilder.builtin()``.
    ``builtin()`` raises ``ValueError`` for duplicate barrier keys or
    conflicting initial P&L values.
    """

    def __init__(self) -> None:
        self._broker: list[PnlBoundsBrokerBarrier] = []
        self._account: list[PnlBoundsAccountAssetBarrier] = []
        self._policy_group_id = DEFAULT_POLICY_GROUP_ID

    def with_policy_group_id(
        self, policy_group_id: int
    ) -> PnlBoundsKillswitchReadyBuilder:
        """Assign the policy group tag."""
        self._policy_group_id = policy_group_id
        return self

    def broker_barriers(
        self, *barriers: PnlBoundsBrokerBarrier
    ) -> PnlBoundsKillswitchReadyBuilder:
        """Append broker-level P&L bounds barriers."""
        self._broker.extend(barriers)
        return self

    def account_barriers(
        self, *barriers: PnlBoundsAccountAssetBarrier
    ) -> PnlBoundsKillswitchReadyBuilder:
        """Append per-account P&L bounds barriers."""
        self._account.extend(barriers)
        return self

    def _build(
        self,
        builder: typing.Any,
        *,
        name: str | None = None,
        mode: RuleMode | None = None,
    ) -> None:
        """Contract hook invoked by ``builtin()`` to register this policy."""
        builder._add_builtin_pnl_bounds_killswitch(
            name=name,
            mode=mode,
            policy_group_id=self._policy_group_id,
            broker_barriers=self._broker,
            account_barriers=self._account,
        )


class PnlBoundsKillswitchBuilder:
    """Entry point for the P&L bounds kill-switch policy builder.

    Call :func:`build_pnl_bounds_killswitch` to obtain an instance, then
    call one of the axis methods to obtain a
    :class:`PnlBoundsKillswitchReadyBuilder`.

    Broker barrier keys are (settlement asset, mode). Account barrier keys are
    (account, settlement asset, mode).

    With a Reject-mode registration (the default), a Reject barrier breach
    rejects the order and blocks the account in pre-trade, and blocks it on an
    execution report. With a review-mode registration, the breach yields a
    pre-trade mark of the instance's mode for an unconfirmed order without
    blocking on either path. Review barrier breaches yield pre-trade marks
    for unconfirmed orders without blocking.

    A missing required order field rejects the order. A missing required
    execution-report field or P&L that cannot be computed blocks the account.
    Both apply in every mode.
    """

    #: Registration name of the P&L bounds kill-switch policy. Pass to
    #: ``engine.configure().pnl_bounds_killswitch`` (or ``set_account_pnl``)
    #: to retune it at runtime.
    NAME: str = "PnlBoundsKillSwitchPolicy"

    def __init__(self) -> None:
        self._ready = PnlBoundsKillswitchReadyBuilder()

    def with_policy_group_id(self, policy_group_id: int) -> PnlBoundsKillswitchBuilder:
        """Assign the policy group tag."""
        self._ready.with_policy_group_id(policy_group_id)
        return self

    def broker_barriers(
        self, *barriers: PnlBoundsBrokerBarrier
    ) -> PnlBoundsKillswitchReadyBuilder:
        """Add broker-level barriers and return a ready builder."""
        return self._ready.broker_barriers(*barriers)

    def account_barriers(
        self, *barriers: PnlBoundsAccountAssetBarrier
    ) -> PnlBoundsKillswitchReadyBuilder:
        """Add per-account barriers and return a ready builder."""
        return self._ready.account_barriers(*barriers)


def build_pnl_bounds_killswitch() -> PnlBoundsKillswitchBuilder:
    """Return a new P&L bounds kill-switch policy builder."""
    return PnlBoundsKillswitchBuilder()


# ---------------------------------------------------------------------------
# Spot funds
# ---------------------------------------------------------------------------


@enum.unique
class SpotFundsPricingSource(_enum.StrEnum):
    """Market-data quote field used as the base for market-order pricing.

    A buy sized by quantity reserves at no less than the same quote's ask,
    when present. The configured base must still exist and be positive.
    Buys by volume and sells use the slippage-adjusted base price as-is.
    """

    MARK = "Mark"
    BOOK_TOP = "BookTop"


@enum.unique
class SpotFundsLimitMode(_enum.StrEnum):
    """How the policy treats an order that exceeds available settlement funds.

    ``ENFORCE`` (the default) rejects the order with
    ``RejectCode.INSUFFICIENT_FUNDS`` and records no reservation.
    ``TRACK_ONLY`` always records the reservation,
    letting available funds go negative, and never rejects on insufficiency;
    arithmetic overflow is still surfaced.
    ``REVIEW_WITH_HOLD`` requests review on insufficiency while recording the
    full hold, letting available go negative. The ``InsufficientFunds`` mark
    has mode ``ReviewWithHold``; a final cancel report releases the hold.
    ``REVIEW_WITHOUT_HOLD`` requests review on insufficiency without writing
    that leg or later reservation legs. The mark has mode ``ReviewWithoutHold``.
    Remaining checks use temporary holdings; earlier order mutations are rolled
    back and the reservation has empty lock and outcomes. With sufficient
    funds, both review modes produce a normal hold without a mark. Confirmed
    orders and drop-copy use ``TRACK_ONLY`` without a mark. Overflow remains
    a reject in both review modes.
    """

    ENFORCE = "Enforce"
    TRACK_ONLY = "TrackOnly"
    REVIEW_WITH_HOLD = "ReviewWithHold"
    REVIEW_WITHOUT_HOLD = "ReviewWithoutHold"


@dataclasses.dataclass(frozen=True)
class SpotFundsLimitModeAccountEntry:
    """Per-account limit-mode override for the runtime cascade.

    Args:
        account_id: Account the override applies to.
        mode: Limit mode to pin for the account, or ``None`` to clear the
            account pin and defer to the account-group or global tier.
    """

    account_id: param.AccountId
    mode: SpotFundsLimitMode | None = None


@dataclasses.dataclass(frozen=True)
class SpotFundsPositionLimitEntry:
    """Position bound keyed by account, asset and rule mode.

    The checked position begins with recorded available plus held. A long
    projection adds open incoming; a short projection subtracts open held.
    Fills and releases never take either below zero; when an account
    adjustment leaves the order side's one negative, that projection is
    undefined and every configured limit reports ``PositionLimitExceeded`` in
    its own mode. Only the side an order moves toward is checked, so a
    position-reducing order passes while that projection stays within the
    inclusive bound. A Reject breach rejects with ``PositionLimitExceeded``
    at Order scope; a review breach adds a ``PositionLimitExceeded`` review
    mark with the limit's mode. An inexact projection rejects with
    ``ArithmeticOverflow`` at Order scope in any mode. Changes take effect
    on the next order without re-evaluating open reservations.

    Args:
        account_id: Account to bound.
        asset: Asset to bound.
        limit: Required non-negative long and short magnitude to pin. Pass
            ``None`` explicitly to clear only this mode's bound. Upsert and
            clear leave other modes' bounds unchanged.
        mode: Enforcement mode. Defaults to ``None``, which means
            ``RuleMode.REJECT``. The exact strings ``"Reject"``,
            ``"ReviewWithHold"``, and ``"ReviewWithoutHold"`` are also accepted.

    Raises:
        ValueError: If *mode* is invalid.
    """

    account_id: param.AccountId
    asset: param.Asset
    limit: param.Quantity | None
    mode: RuleMode | None = dataclasses.field(default=None, kw_only=True)

    def __post_init__(self) -> None:
        object.__setattr__(
            self, "mode", _normalize_rule_mode(self.mode, "SpotFundsPositionLimitEntry")
        )


@dataclasses.dataclass(frozen=True)
class SpotFundsLimitModeAccountGroupEntry:
    """Per-account-group limit-mode override for the runtime cascade.

    Args:
        account_group_id: Account group the override applies to.
        mode: Limit mode to pin for the account group, or ``None`` to clear the
            account-group pin and defer to the global tier.
    """

    account_group_id: param.AccountGroupId
    mode: SpotFundsLimitMode | None = None


@dataclasses.dataclass(frozen=True)
class SpotFundsOverrideTargetInstrument:
    """Instrument-level slippage override target.

    Args:
        instrument: Instrument the override applies to.
    """

    instrument: marketdata.InstrumentId


@dataclasses.dataclass(frozen=True)
class SpotFundsOverrideTargetInstrumentAccount:
    """Account-scoped slippage override target.

    Args:
        instrument: Instrument the override applies to.
        account_id: Account the override applies to.
    """

    instrument: marketdata.InstrumentId
    account_id: param.AccountId


@dataclasses.dataclass(frozen=True)
class SpotFundsOverrideTargetInstrumentAccountGroup:
    """Account-group-scoped slippage override target.

    Args:
        instrument: Instrument the override applies to.
        account_group_id: Account group the override applies to.
    """

    instrument: marketdata.InstrumentId
    account_group_id: param.AccountGroupId


SpotFundsOverrideTarget: typing.TypeAlias = (
    SpotFundsOverrideTargetInstrument
    | SpotFundsOverrideTargetInstrumentAccount
    | SpotFundsOverrideTargetInstrumentAccountGroup
)
"""Union of all valid spot-funds cascade override target types."""


@dataclasses.dataclass(frozen=True)
class SpotFundsOverride:
    """Override value applied at a ``SpotFundsOverrideTarget``.

    When ``slippage_bps`` is ``None`` the entry is ignored and the cascade
    falls through to the next tier.

    Args:
        slippage_bps: Slippage in basis points applied at the target. ``None``
            defers to the next tier of the cascade (and ultimately the global
            slippage).
    """

    slippage_bps: int | None = None


@dataclasses.dataclass(frozen=True)
class SpotFundsOverrideEntry:
    """Pairs a cascade target with its override value.

    Resolution order: ``(instrument, account_id)`` ->
    ``(instrument, account_group_id)`` -> ``(instrument)`` -> global.

    Args:
        target: Cascade target selecting the instrument and account scope.
        override: Override value applied at the target.
    """

    target: SpotFundsOverrideTarget
    override: SpotFundsOverride


@dataclasses.dataclass(frozen=True)
class SpotFundsPnlBoundsBarrier:
    """Account P&L bounds used by the spot-funds policy.

    With a known effective account currency, an account-tier mismatch fails
    closed and blocks the account; account-group and global mismatches are
    skipped. A known-currency account with no account barrier and no matching
    fallback has no effective barrier, but its P&L keeps accumulating and
    publishing. Without an effective currency, the first in-scope barrier
    applies. Bounds are compared as stored and are never FX-converted.

    Args:
        currency: Currency matched when the account has an effective currency.
        lower_bound: Optional lower P&L bound (typically a negative loss limit).
        upper_bound: Optional upper P&L bound (typically a positive profit
        limit).
        mode: Enforcement mode. Defaults to ``None``, which means
            ``RuleMode.REJECT``. The exact strings ``"Reject"``,
            ``"ReviewWithHold"``, and ``"ReviewWithoutHold"`` are also accepted.
            A review breach produces a review mark without blocking the account.
            Halted P&L and account-tier currency mismatch block in any mode.

    At least one of *lower_bound* or *upper_bound* must be provided.

    Raises:
        ValueError: If *mode* is invalid.
    """

    currency: param.Asset
    lower_bound: param.Pnl | None = None
    upper_bound: param.Pnl | None = None
    mode: RuleMode | None = dataclasses.field(default=None, kw_only=True)

    def __post_init__(self) -> None:
        object.__setattr__(
            self, "mode", _normalize_rule_mode(self.mode, "SpotFundsPnlBoundsBarrier")
        )


@dataclasses.dataclass(frozen=True)
class SpotFundsPnlBoundsAccountGroupBarrier:
    """Per-account-group account P&L bounds refinement.

    Pairs bounds with an account-group identity; the nested barrier carries
    the rule mode. Repeated (account group, mode) pairs raise ``ValueError``
    when the policy is built and ``PolicyConfigureError`` during runtime
    configuration.

    Args:
        barrier: Bounds for this account-group barrier.
        account_group_id: Account group this barrier applies to.
    """

    barrier: SpotFundsPnlBoundsBarrier
    account_group_id: param.AccountGroupId


@dataclasses.dataclass(frozen=True)
class SpotFundsPnlBoundsAccountBarrier:
    """Per-account P&L bounds refinement.

    Pairs bounds with an account identity; the nested barrier carries the
    rule mode. Repeated (account, mode) pairs raise ``ValueError`` when the
    policy is built and ``PolicyConfigureError`` during runtime configuration.

    Args:
        barrier: Bounds for this account barrier.
        account_id: Account this barrier applies to.
    """

    barrier: SpotFundsPnlBoundsBarrier
    account_id: param.AccountId


class SpotFundsReadyBuilder:
    """Fully-configured spot funds policy builder.

    Obtain via :func:`build_spot_funds`.  Pass to
    ``SyncedEngineBuilder.builtin()`` or ``ReadyEngineBuilder.builtin()``
    to register on an engine.

    Initial balances are seeded through the account-adjustment pipeline,
    not via the builder.
    """

    def __init__(self) -> None:
        self._market_data: marketdata.MarketDataService | None = None
        self._global_slippage_bps: int | None = None
        self._pricing_source: SpotFundsPricingSource = SpotFundsPricingSource.MARK
        self._overrides: tuple[SpotFundsOverrideEntry, ...] = ()
        self._policy_group_id = DEFAULT_POLICY_GROUP_ID

    def with_policy_group_id(self, policy_group_id: int) -> SpotFundsReadyBuilder:
        """Assign the policy group tag."""
        self._policy_group_id = policy_group_id
        return self

    def market_data(
        self,
        service: marketdata.MarketDataService,
        global_slippage_bps: int,
        pricing_source: SpotFundsPricingSource = SpotFundsPricingSource.MARK,
        overrides: typing.Iterable[SpotFundsOverrideEntry] = (),
    ) -> SpotFundsReadyBuilder:
        """Enable market orders through a live market-data service.

        Each override uses one explicit instrument, account, or account-group
        target variant. Resolution order: (instrument, account_id) ->
        (instrument, account_group_id) -> (instrument) -> global.

        Calling it more than once replaces the service handle and all
        market-data bundle parameters.
        """
        self._market_data = service
        self._global_slippage_bps = global_slippage_bps
        self._pricing_source = SpotFundsPricingSource(pricing_source)
        self._overrides = tuple(overrides)
        return self

    def _build(
        self,
        builder: typing.Any,
        *,
        name: str | None = None,
        mode: RuleMode | None = None,
    ) -> None:
        """Contract hook invoked by ``builtin()`` to register this policy."""
        builder._add_builtin_spot_funds(
            name=name,
            mode=mode,
            policy_group_id=self._policy_group_id,
            market_data=self._market_data,
            global_slippage_bps=self._global_slippage_bps,
            pricing_source=(
                None if self._market_data is None else self._pricing_source.value
            ),
            overrides=self._overrides,
        )


class SpotFundsBuilder:
    """Entry point for the spot funds policy.

    By default, market orders (orders without a limit price, executed at
    the prevailing market price) are rejected with
    ``UnsupportedOrderType`` and the policy operates in limit-only mode.
    Call :meth:`market_data` to enable market orders through a live
    market-data service.
    """

    #: Registration name of the spot funds policy. Pass to
    #: ``engine.configure().spot_funds`` to retune it at runtime.
    NAME: str = "SpotFundsPolicy"

    def __init__(self) -> None:
        self._ready = SpotFundsReadyBuilder()

    def with_policy_group_id(self, policy_group_id: int) -> SpotFundsBuilder:
        """Assign the policy group tag."""
        self._ready.with_policy_group_id(policy_group_id)
        return self

    def market_data(
        self,
        service: marketdata.MarketDataService,
        global_slippage_bps: int,
        pricing_source: SpotFundsPricingSource = SpotFundsPricingSource.MARK,
        overrides: typing.Iterable[SpotFundsOverrideEntry] = (),
    ) -> SpotFundsReadyBuilder:
        """Enable market orders through a live market-data service.

        Each override uses one explicit instrument, account, or account-group
        target variant.
        """
        return self._ready.market_data(
            service,
            global_slippage_bps,
            pricing_source,
            overrides,
        )

    def _build(
        self,
        builder: typing.Any,
        *,
        name: str | None = None,
        mode: RuleMode | None = None,
    ) -> None:
        """Contract hook invoked by ``builtin()`` to register this policy."""
        self._ready._build(builder, name=name, mode=mode)


def build_spot_funds() -> SpotFundsBuilder:
    """Return a new spot funds policy builder.

    Initial balances are seeded through the account-adjustment pipeline,
    not via the builder.
    """
    return SpotFundsBuilder()


class SpotFundsPnlBoundsKillswitchReadyBuilder:
    """Fully-configured spot-funds account P&L bounds builder.

    The resulting preset uses ``SpotFundsLimitMode.TRACK_ONLY`` funds limits
    and does not produce ``RejectCode.INSUFFICIENT_FUNDS`` rejects.
    With a known effective account currency, an account-tier mismatch fails
    closed and blocks the account; account-group and global mismatches are
    skipped. A known-currency account with no account barrier and no matching
    fallback has no effective barrier, but its P&L keeps accumulating and
    publishing. Without an effective currency, the first in-scope barrier
    applies. Bounds are compared as stored and are never FX-converted.
    """

    def __init__(self) -> None:
        self._market_data: marketdata.MarketDataService | None = None
        self._global: list[SpotFundsPnlBoundsBarrier] = []
        self._account_group: list[SpotFundsPnlBoundsAccountGroupBarrier] = []
        self._account: list[SpotFundsPnlBoundsAccountBarrier] = []
        self._policy_group_id = DEFAULT_POLICY_GROUP_ID

    def with_policy_group_id(
        self, policy_group_id: int
    ) -> SpotFundsPnlBoundsKillswitchReadyBuilder:
        """Assign the policy group tag."""
        self._policy_group_id = policy_group_id
        return self

    def market_data(
        self, service: marketdata.MarketDataService
    ) -> SpotFundsPnlBoundsKillswitchReadyBuilder:
        """Configure the market-data service used for FX conversion."""
        self._market_data = service
        return self

    def global_barriers(
        self, *barriers: SpotFundsPnlBoundsBarrier
    ) -> SpotFundsPnlBoundsKillswitchReadyBuilder:
        """Append global P&L bounds; repeated modes fail with ``ValueError``."""
        self._global.extend(barriers)
        return self

    def account_group_barriers(
        self, *barriers: SpotFundsPnlBoundsAccountGroupBarrier
    ) -> SpotFundsPnlBoundsKillswitchReadyBuilder:
        """Append per-account-group account P&L bounds barriers."""
        self._account_group.extend(barriers)
        return self

    def account_barriers(
        self, *barriers: SpotFundsPnlBoundsAccountBarrier
    ) -> SpotFundsPnlBoundsKillswitchReadyBuilder:
        """Append per-account account P&L bounds barriers."""
        self._account.extend(barriers)
        return self

    def _build(
        self,
        builder: typing.Any,
        *,
        name: str | None = None,
        mode: RuleMode | None = None,
    ) -> None:
        """Contract hook invoked by ``builtin()`` to register this policy."""
        builder._add_builtin_spot_funds_pnl_bounds_killswitch(
            name=name,
            mode=mode,
            policy_group_id=self._policy_group_id,
            market_data=self._market_data,
            global_barriers=self._global,
            account_group_barriers=self._account_group,
            account_barriers=self._account,
        )


class SpotFundsPnlBoundsKillswitchBuilder:
    """Entry point for the spot-funds account P&L bounds preset.

    The preset uses ``SpotFundsLimitMode.TRACK_ONLY`` funds limits: it records
    reservations and may let available funds go negative instead of rejecting
    an order with ``RejectCode.INSUFFICIENT_FUNDS``. Arithmetic overflow is
    still surfaced.
    """

    #: Registration name of the underlying spot funds policy.
    NAME: str = "SpotFundsPolicy"

    def __init__(self) -> None:
        self._ready = SpotFundsPnlBoundsKillswitchReadyBuilder()

    def with_policy_group_id(
        self, policy_group_id: int
    ) -> SpotFundsPnlBoundsKillswitchBuilder:
        """Assign the policy group tag."""
        self._ready.with_policy_group_id(policy_group_id)
        return self

    def market_data(
        self, service: marketdata.MarketDataService
    ) -> SpotFundsPnlBoundsKillswitchReadyBuilder:
        """Configure the market-data service used for FX conversion."""
        return self._ready.market_data(service)

    def global_barriers(
        self, *barriers: SpotFundsPnlBoundsBarrier
    ) -> SpotFundsPnlBoundsKillswitchReadyBuilder:
        """Append global P&L bounds; repeated modes fail with ``ValueError``."""
        return self._ready.global_barriers(*barriers)

    def account_group_barriers(
        self, *barriers: SpotFundsPnlBoundsAccountGroupBarrier
    ) -> SpotFundsPnlBoundsKillswitchReadyBuilder:
        """Add account-group P&L bounds and return a ready builder."""
        return self._ready.account_group_barriers(*barriers)

    def account_barriers(
        self, *barriers: SpotFundsPnlBoundsAccountBarrier
    ) -> SpotFundsPnlBoundsKillswitchReadyBuilder:
        """Add account P&L bounds and return a ready builder."""
        return self._ready.account_barriers(*barriers)

    def _build(
        self,
        builder: typing.Any,
        *,
        name: str | None = None,
        mode: RuleMode | None = None,
    ) -> None:
        """Contract hook invoked by ``builtin()`` to register this policy."""
        self._ready._build(builder, name=name, mode=mode)


def build_spot_funds_pnl_bounds_killswitch() -> SpotFundsPnlBoundsKillswitchBuilder:
    """Return a track-only spot-funds P&L bounds policy builder."""
    return SpotFundsPnlBoundsKillswitchBuilder()


# ---------------------------------------------------------------------------
# Order validation
# ---------------------------------------------------------------------------


class OrderValidationBuilder:
    """Order-validation policy builder.

    Pass to ``SyncedEngineBuilder.builtin()`` or
    ``ReadyEngineBuilder.builtin()`` to register on an engine.
    """

    def __init__(self) -> None:
        self._policy_group_id = DEFAULT_POLICY_GROUP_ID

    def with_policy_group_id(self, policy_group_id: int) -> OrderValidationBuilder:
        """Assign the policy group tag."""
        self._policy_group_id = policy_group_id
        return self

    def _build(
        self,
        builder: typing.Any,
        *,
        name: str | None = None,
        mode: RuleMode | None = None,
    ) -> None:
        """Contract hook invoked by ``builtin()`` to register this policy."""
        builder._add_builtin_order_validation(
            policy_group_id=self._policy_group_id, name=name, mode=mode
        )


def build_order_validation() -> OrderValidationBuilder:
    """Return an order-validation policy builder."""
    return OrderValidationBuilder()


# ---------------------------------------------------------------------------

__all__ = [
    "OrderSizeLimit",
    "OrderSizeBrokerBarrier",
    "OrderSizeAssetBarrier",
    "OrderSizeAccountAssetBarrier",
    "OrderSizeLimitReadyBuilder",
    "OrderSizeLimitBuilder",
    "build_order_size_limit",
    "ReviewRule",
    "ReviewRuleBuilder",
    "ReviewRuleReadyBuilder",
    "build_review_rule",
    "PnlBoundsBrokerBarrier",
    "PnlBoundsAccountAssetBarrier",
    "PnlBoundsAccountAssetBarrierUpdate",
    "PnlBoundsKillswitchReadyBuilder",
    "PnlBoundsKillswitchBuilder",
    "build_pnl_bounds_killswitch",
    "SpotFundsPricingSource",
    "SpotFundsLimitMode",
    "SpotFundsLimitModeAccountEntry",
    "SpotFundsPositionLimitEntry",
    "SpotFundsLimitModeAccountGroupEntry",
    "SpotFundsOverrideTarget",
    "SpotFundsOverrideTargetInstrument",
    "SpotFundsOverrideTargetInstrumentAccount",
    "SpotFundsOverrideTargetInstrumentAccountGroup",
    "SpotFundsOverride",
    "SpotFundsOverrideEntry",
    "SpotFundsPnlBoundsBarrier",
    "SpotFundsPnlBoundsAccountGroupBarrier",
    "SpotFundsPnlBoundsAccountBarrier",
    "SpotFundsReadyBuilder",
    "SpotFundsBuilder",
    "SpotFundsPnlBoundsKillswitchReadyBuilder",
    "SpotFundsPnlBoundsKillswitchBuilder",
    "build_spot_funds",
    "build_spot_funds_pnl_bounds_killswitch",
    "RateLimit",
    "RateLimitBrokerBarrier",
    "RateLimitAssetBarrier",
    "RateLimitAccountBarrier",
    "RateLimitAccountAssetBarrier",
    "RateLimitReadyBuilder",
    "RateLimitBuilder",
    "build_rate_limit",
    "OrderValidationBuilder",
    "build_order_validation",
]
