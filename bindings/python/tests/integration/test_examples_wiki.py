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


import typing
from datetime import timedelta

import openpit
import openpit.marketdata
import openpit.pretrade.policies
import pytest

# Mirrors public Python examples from:
# - https://wiki.openpit.dev/Account-Adjustments/
# - https://wiki.openpit.dev/Account-Blocking/
# - https://wiki.openpit.dev/Account-Groups/
# - https://wiki.openpit.dev/Balance-Reconciliation/
# - https://wiki.openpit.dev/Domain-Types/
# - https://wiki.openpit.dev/Dynamic-Policy-Reconfiguration/
# - https://wiki.openpit.dev/Getting-Started/
# - https://wiki.openpit.dev/Non-Mutating-Dry-Run/
# - https://wiki.openpit.dev/Policies/
# - https://wiki.openpit.dev/Policy-API/
# - https://wiki.openpit.dev/Pre-trade-Pipeline/
# - https://wiki.openpit.dev/Pre-Trade-Lock/
# - https://wiki.openpit.dev/Review-Mode/
# - https://wiki.openpit.dev/Review-Rules/
# - https://wiki.openpit.dev/Spot-Funds/
# If this file changes, update every linked documentation snippet.

# --- Shared helpers ---


def _aapl_usd_order(quantity: str, price: str) -> openpit.Order:
    return openpit.Order(
        operation=openpit.OrderOperation(
            instrument=openpit.Instrument(
                "AAPL",
                "USD",
            ),
            account_id=openpit.param.AccountId.from_int(99224416),
            side=openpit.param.Side.BUY,
            trade_amount=openpit.param.TradeAmount.quantity(quantity),
            price=openpit.param.Price(price),
        ),
    )


def persist_historical_order_metadata(_order: openpit.Order) -> None:
    pass


def _aapl_usd_report(pnl: str, fee: str) -> openpit.ExecutionReport:
    return openpit.ExecutionReport(
        operation=openpit.ExecutionReportOperation(
            instrument=openpit.Instrument(
                "AAPL",
                "USD",
            ),
            account_id=openpit.param.AccountId.from_int(99224416),
            side=openpit.param.Side.BUY,
        ),
        financial_impact=openpit.FinancialImpact(
            pnl=openpit.param.Pnl(pnl),
            fee=openpit.param.Fee(fee),
        ),
    )


# --- Policy-API: Rollback Safety Pattern ---


class ReserveThenValidatePolicy(openpit.pretrade.Policy):
    def __init__(self) -> None:
        self._reserved = openpit.param.Volume(0.0)
        self._limit = openpit.param.Volume(50.0)

    @property
    def name(self) -> str:
        return "ReserveThenValidatePolicy"

    def perform_pre_trade_check(
        self,
        ctx: openpit.pretrade.Context,
        order: openpit.Order,
    ) -> openpit.pretrade.PolicyPreTradeResult:
        assert order.operation is not None
        prev_reserved = self._reserved
        next_reserved = openpit.param.Volume(100.0)
        self._reserved = next_reserved
        rollback = openpit.Mutation(
            commit=lambda: None,  # Commit is empty: state was applied eagerly.
            rollback=lambda: setattr(self, "_reserved", prev_reserved),
        )
        if next_reserved > self._limit:
            return openpit.pretrade.PolicyPreTradeResult.reject(
                rejects=[
                    openpit.pretrade.PolicyReject(
                        code=openpit.pretrade.RejectCode.RISK_LIMIT_EXCEEDED,
                        reason="temporary reservation exceeds limit",
                        details=(f"reserved {next_reserved}, limit: {self._limit}"),
                        scope=openpit.pretrade.RejectScope.ORDER,
                    )
                ],
                mutations=[rollback],
            )

        return openpit.pretrade.PolicyPreTradeResult.accept(mutations=[rollback])

    def apply_execution_report(
        self,
        ctx: openpit.pretrade.PostTradeContext,
        report: openpit.ExecutionReport,
    ) -> openpit.pretrade.PostTradeResult | None:
        _ = ctx, report
        return None


# --- Policy-API: Custom Main-Stage Check ---


class NotionalCapPolicy(openpit.pretrade.Policy):
    def __init__(self, max_abs_notional: openpit.param.Volume) -> None:
        # Policy-local config: reject any order above this absolute notional.
        self._max_abs_notional = max_abs_notional

    @property
    def name(self) -> str:
        return "NotionalCapPolicy"

    def perform_pre_trade_check(
        self,
        ctx: openpit.pretrade.Context,
        order: openpit.Order,
    ) -> openpit.pretrade.PolicyPreTradeResult:
        assert order.operation is not None

        # Translate the public order surface into one number that this policy
        # can reason about: requested notional.
        trade_amount = order.operation.trade_amount
        if trade_amount.is_volume:
            requested_notional = trade_amount.as_volume
        else:
            assert trade_amount.is_quantity
            assert order.operation.price is not None
            requested_notional = order.operation.price.calculate_volume(
                trade_amount.as_quantity
            )

        if requested_notional > self._max_abs_notional:
            # Business validation failures should become explicit rejects,
            # not exceptions.
            return openpit.pretrade.PolicyPreTradeResult.reject(
                rejects=[
                    openpit.pretrade.PolicyReject(
                        code=openpit.pretrade.RejectCode.RISK_LIMIT_EXCEEDED,
                        reason="strategy cap exceeded",
                        details=(
                            "requested notional "
                            f"{requested_notional}, "
                            f"max allowed: {self._max_abs_notional}"
                        ),
                        scope=openpit.pretrade.RejectScope.ORDER,
                    )
                ]
            )

        # This policy only validates. It does not reserve mutable state.
        return openpit.pretrade.PolicyPreTradeResult.accept()

    def apply_execution_report(
        self,
        ctx: openpit.pretrade.PostTradeContext,
        report: openpit.ExecutionReport,
    ) -> openpit.pretrade.PostTradeResult | None:
        _ = ctx, report
        return None


# --- Account-Adjustments: CumulativeLimitPolicy ---


class CumulativeLimitPolicy(openpit.pretrade.Policy):
    """Tracks cumulative totals per asset, rejects batch on limit breach."""

    def __init__(self, max_cumulative: openpit.param.PositionSize) -> None:
        self._max = max_cumulative
        self._totals: dict[str, openpit.param.PositionSize] = {}

    @property
    def name(self) -> str:
        return "CumulativeLimitPolicy"

    def apply_account_adjustment(
        self,
        ctx: openpit.AccountAdjustmentContext,
        account_id: openpit.param.AccountId,
        adjustment: openpit.AccountAdjustment,
    ) -> openpit.pretrade.PolicyAccountAdjustmentResult:
        del ctx, account_id
        operation = adjustment.operation
        if not isinstance(operation, openpit.AccountAdjustmentBalanceOperation):
            return openpit.pretrade.PolicyAccountAdjustmentResult()

        asset_id = operation.asset
        amount = adjustment.amount
        balance = amount.balance if amount is not None else None
        if asset_id is None or balance is None:
            return openpit.pretrade.PolicyAccountAdjustmentResult()

        previous = self._totals.get(asset_id)
        current = previous if previous is not None else openpit.param.PositionSize("0")
        absolute = balance.as_absolute
        if absolute is not None:
            new_total = absolute
        else:
            delta = balance.as_delta
            if delta is None:
                return openpit.pretrade.PolicyAccountAdjustmentResult()
            new_total = current + delta

        # Reject if the limit is breached.
        if new_total > self._max:
            return openpit.pretrade.PolicyAccountAdjustmentResult(
                rejects=(
                    openpit.pretrade.PolicyReject(
                        code=openpit.pretrade.RejectCode.RISK_LIMIT_EXCEEDED,
                        reason="cumulative limit exceeded",
                        details=f"{asset_id}: {new_total} > {self._max}",
                        scope=openpit.pretrade.RejectScope.ACCOUNT,
                    ),
                ),
            )

        # Apply immediately so later adjustments in the same batch see it.
        self._totals[asset_id] = new_total

        def rollback() -> None:
            if previous is None:
                self._totals.pop(asset_id, None)
            else:
                self._totals[asset_id] = previous

        return openpit.pretrade.PolicyAccountAdjustmentResult(
            mutations=(
                openpit.Mutation(
                    commit=lambda: None,
                    rollback=rollback,
                ),
            ),
        )


# --- Policy-API: Block an Account from an Adjustment Callback ---


class BlockOnAdjustmentPolicy(openpit.pretrade.Policy):
    @property
    def name(self) -> str:
        return "BlockOnAdjustmentPolicy"

    def apply_account_adjustment(
        self,
        _ctx: openpit.AccountAdjustmentContext,
        account_id: openpit.param.AccountId,
        adjustment: openpit.AccountAdjustment,
    ) -> openpit.pretrade.PolicyAccountAdjustmentResult:
        del account_id, adjustment
        return openpit.pretrade.PolicyAccountAdjustmentResult(
            account_blocks=(
                openpit.pretrade.AccountBlock(
                    policy=self.name,
                    code=openpit.pretrade.RejectCode.ACCOUNT_BLOCKED,
                    reason="blocked by account-adjustment policy",
                    details="custom policy reported an account block from a callback",
                ),
            ),
        )


# --- Tests ---


# Source: https://wiki.openpit.dev/Review-Mode/#python
# Keep this example in sync with the matching wiki example.
class ApprovalPolicy(openpit.pretrade.Policy):
    @property
    def name(self) -> str:
        return "ApprovalPolicy"

    def perform_pre_trade_check(
        self, _ctx: openpit.pretrade.Context, _order: openpit.Order
    ) -> openpit.pretrade.PolicyPreTradeResult:
        return openpit.pretrade.PolicyPreTradeResult.reject(
            rejects=[
                openpit.pretrade.PolicyReject(
                    code=openpit.pretrade.RejectCode.COMPLIANCE_RESTRICTION,
                    reason="approval required",
                    details="obtain a human decision before sending",
                )
            ],
        )


@pytest.mark.integration
def test_example_wiki_review_mode() -> None:
    # Source: https://wiki.openpit.dev/Review-Mode/#python
    policy = ApprovalPolicy()
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(
            policy=policy,
            name="approval",
            mode=openpit.pretrade.RuleMode.REVIEW_WITHOUT_HOLD,
        )
        .build()
    )
    operation = openpit.OrderOperation(
        instrument=openpit.Instrument("AAPL", "USD"),
        account_id=openpit.param.AccountId.from_int(99224416),
        side=openpit.param.Side.BUY,
        trade_amount=openpit.param.TradeAmount.quantity("10"),
        price=openpit.param.Price("25"),
    )
    sent_orders: list[openpit.Order] = []

    def run(order: openpit.Order) -> list[openpit.pretrade.Reject]:
        result = engine.execute_pre_trade(order=order)
        reservation = result.reservation
        if not result.ok or reservation is None:
            raise RuntimeError(f"order rejected: {result.rejects}")
        reviews = result.reviews
        if reviews:
            reservation.commit()
            return reviews

        # Stand-in for a successful venue send.
        sent_orders.append(order)
        reservation.commit()
        return reviews

    reviews = run(openpit.Order(operation=operation))
    assert [review.mode for review in reviews] == [
        openpit.pretrade.RuleMode.REVIEW_WITHOUT_HOLD
    ]
    assert not sent_orders

    # A human approved the same order.
    confirmed_order = openpit.Order(
        operation=operation, review=openpit.OrderReview(confirmed=True)
    )
    confirmed_reviews = run(confirmed_order)
    assert not confirmed_reviews
    assert len(sent_orders) == 1


@pytest.mark.integration
def test_example_wiki_review_rules() -> None:
    # Source: https://wiki.openpit.dev/Review-Rules/#python
    # Keep this example in sync with the matching wiki example.
    from openpit.pretrade.policies import ReviewRule, build_review_rule

    group = openpit.param.AccountGroupId.from_int(7)
    new_client = openpit.param.AccountId.from_int(1001)
    restricted = openpit.param.AccountId.from_int(1002)
    aapl = openpit.Instrument("AAPL", "USD")
    msft = openpit.Instrument("MSFT", "USD")
    tsla = openpit.Instrument("TSLA", "USD")
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            build_review_rule().account_group_rules(ReviewRule(account_group_id=group)),
            name="new-clients-review",
            mode=openpit.pretrade.RuleMode.REVIEW_WITH_HOLD,
        )
        .builtin(
            build_review_rule().account_rules(
                ReviewRule(account_id=restricted, instruments=[msft])
            ),
            name="restricted-instruments",
            mode=openpit.pretrade.RuleMode.REJECT,
        )
        .build()
    )
    engine.accounts().register_group([new_client], group)

    def run(account: openpit.param.AccountId, instrument: openpit.Instrument):
        return engine.execute_pre_trade_dry_run(
            openpit.Order(
                operation=openpit.OrderOperation(
                    account_id=account,
                    instrument=instrument,
                    side=openpit.param.Side.BUY,
                    trade_amount=openpit.param.TradeAmount.quantity("10"),
                    price=openpit.param.Price("25"),
                )
            )
        )

    review = run(new_client, aapl)
    assert review.is_pass
    assert not review.rejects
    assert [mark.mode for mark in review.reviews] == [
        openpit.pretrade.RuleMode.REVIEW_WITH_HOLD
    ]

    def check_rejected(
        account: openpit.param.AccountId, instrument: openpit.Instrument
    ):
        result = run(account, instrument)
        assert result.rejects
        assert [reject.code for reject in result.rejects] == [
            openpit.pretrade.RejectCode.COMPLIANCE_RESTRICTION
        ]
        assert not result.reviews

    check_rejected(restricted, msft)
    passed = run(restricted, aapl)
    assert passed.is_pass and not passed.rejects and not passed.reviews

    engine.configure().review_rule(
        "restricted-instruments", global_rule=ReviewRule(instruments=[tsla])
    )
    check_rejected(openpit.param.AccountId.from_int(1003), tsla)
    check_rejected(restricted, msft)


@pytest.mark.integration
def test_example_wiki_domain_types_create_validated_values() -> None:
    # Source: https://wiki.openpit.dev/Domain-Types/ - Create Validated Values
    from decimal import Decimal

    import openpit

    # Build validated value objects at the integration boundary.
    asset = openpit.param.Asset("AAPL")
    quantity = openpit.param.Quantity("10.5")
    price = openpit.param.Price(185)
    pnl = openpit.param.Pnl(-12.5)

    # Domain types with exact decimal semantics.
    assert asset == "AAPL"
    assert str(quantity) == "10.5"
    assert str(price) == "185"
    assert str(pnl) == "-12.5"
    assert quantity.decimal == Decimal("10.5")
    assert isinstance(price.decimal, Decimal)


@pytest.mark.integration
def test_example_wiki_domain_types_directional_types() -> None:
    # Source: https://wiki.openpit.dev/Domain-Types/
    # - Work With Directional Types
    import openpit

    # Directional helpers keep side logic explicit instead of comparing raw
    # strings.
    side = openpit.param.Side.BUY
    position_side = openpit.param.PositionSide.LONG

    assert side.opposite().value == "SELL"
    assert side.sign() == 1
    assert position_side.opposite().value == "SHORT"


@pytest.mark.integration
def test_example_wiki_domain_types_leverage() -> None:
    # Source: https://wiki.openpit.dev/Domain-Types/ - Create Leverage
    import openpit

    # Leverage is a plain multiplier with direct int/float constructors.
    from_multiplier = openpit.param.Leverage(100)
    from_float = openpit.param.Leverage(100.5)

    # Both constructors end up with the same strongly typed leverage wrapper.
    assert from_multiplier.value == 100.0
    assert from_float.value == 100.5


@pytest.mark.integration
def test_example_wiki_pipeline_start_stage_reject() -> None:
    # Source: https://wiki.openpit.dev/Pre-trade-Pipeline/
    # - Handle a Start-Stage Reject
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(openpit.pretrade.policies.build_order_validation())
        .build()
    )
    order = _aapl_usd_order("100", "185")

    # Start stage returns either a reject or a deferred request handle.
    start_result = engine.start_pre_trade(order=order)
    if not start_result:
        for reject in start_result.rejects:
            print(
                f"rejected by {reject.policy} "
                f"[{reject.code}]: {reject.reason}: {reject.details}"
            )
    else:
        # Keep the request object if later code wants to enter the main stage.
        request = start_result.request

    assert start_result and request is not None


@pytest.mark.integration
def test_example_wiki_pipeline_main_stage_finalize() -> None:
    # Source: https://wiki.openpit.dev/Pre-trade-Pipeline/
    # - Execute the Main Stage and Finalize the Reservation
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(openpit.pretrade.policies.build_order_validation())
        .build()
    )
    order = _aapl_usd_order("100", "185")

    start_result = engine.start_pre_trade(order=order)
    # Main stage consumes the deferred request and returns reservation or
    # rejects.
    execute_result = start_result.request.execute()

    if execute_result:
        # Commit only after the caller knows the reservation should become
        # durable.
        execute_result.reservation.commit()
    else:
        for reject in execute_result.rejects:
            print(
                f"rejected by {reject.policy} "
                f"[{reject.code}]: {reject.reason}: {reject.details}"
            )


@pytest.mark.integration
def test_example_wiki_pipeline_shortcut_start_and_main() -> None:
    # Source: https://wiki.openpit.dev/Pre-trade-Pipeline/
    # - Shortcut for Start + Main Stages
    # Source: https://wiki.openpit.dev/Getting-Started/
    # - Shortcut for Start + Main Stages
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(openpit.pretrade.policies.build_order_validation())
        .build()
    )
    order = _aapl_usd_order("100", "185")

    # The shortcut runs start stage and main stage as one convenience call.
    execute_result = engine.execute_pre_trade(order=order)
    if execute_result:
        # Finalization is still explicit even when the two stages are composed.
        execute_result.reservation.commit()
    else:
        for reject in execute_result.rejects:
            print(
                f"rejected by {reject.policy} "
                f"[{reject.code}]: {reject.reason}: {reject.details}"
            )


@pytest.mark.integration
def test_example_wiki_pipeline_apply_drop_copy() -> None:
    # Source: https://wiki.openpit.dev/Pre-trade-Pipeline/
    # - Apply a Historical Order with Drop Copy
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(openpit.pretrade.policies.build_order_validation())
        .build()
    )
    order = _aapl_usd_order("100", "185")

    result = engine.apply_drop_copy(order=order)
    if result:
        operation = result.operation
        print(f"applied; account blocked: {operation.is_account_blocked}")
        # Store the historical order, then make the bookkeeping durable.
        try:
            persist_historical_order_metadata(order)
        except Exception:
            operation.rollback()
            raise
        else:
            operation.commit()
    else:
        for reject in result.rejects:
            print(
                "could not apply historical order: "
                f"{reject.policy} [{reject.code}]: {reject.reason}"
            )

    assert result.ok


@pytest.mark.integration
def test_example_wiki_account_adjustments() -> None:
    # Source: https://wiki.openpit.dev/Account-Adjustments/ - Examples → Python
    # Build one batch that mixes balance and position adjustments.
    account_id = openpit.param.AccountId.from_int(99224416)

    adjustments = [
        openpit.AccountAdjustment(
            operation=openpit.AccountAdjustmentBalanceOperation(
                asset="USD",
            ),
            amount=openpit.AccountAdjustmentAmount(
                balance=openpit.param.AdjustmentAmount.absolute(
                    openpit.param.PositionSize(10000)
                )
            ),
        ),
        openpit.AccountAdjustment(
            operation=openpit.AccountAdjustmentPositionOperation(
                instrument=openpit.Instrument(
                    "SPX",
                    "USD",
                ),
                collateral_asset="USD",
                average_entry_price=openpit.param.Price(95000),
                mode=openpit.param.PositionMode.HEDGED,
            ),
            amount=openpit.AccountAdjustmentAmount(
                balance=openpit.param.AdjustmentAmount.absolute(
                    openpit.param.PositionSize(-3)
                )
            ),
        ),
    ]

    # The engine validates the whole batch atomically.
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(openpit.pretrade.policies.build_order_validation())
        .build()
    )
    result = engine.apply_account_adjustment(
        account_id=account_id, adjustments=adjustments
    )
    assert result.ok
    assert not result.account_blocks


@pytest.mark.integration
def test_example_wiki_account_adjustments_cumulative_limit() -> None:
    # Source: https://wiki.openpit.dev/Account-Adjustments/
    # - Example: Balance Limit Policy;
    # bindings/python/docs/examples/index.md - Account-adjustment check.
    def balance_adjustment(
        amount: openpit.param.AdjustmentAmount,
    ) -> openpit.AccountAdjustment:
        return openpit.AccountAdjustment(
            operation=openpit.AccountAdjustmentBalanceOperation(asset="USD"),
            amount=openpit.AccountAdjustmentAmount(balance=amount),
        )

    policy = CumulativeLimitPolicy(openpit.param.PositionSize("100"))
    engine = openpit.Engine.builder().no_sync().pre_trade(policy=policy).build()
    account_id = openpit.param.AccountId.from_int(99224416)

    seed = engine.apply_account_adjustment(
        account_id=account_id,
        adjustments=[
            balance_adjustment(
                openpit.param.AdjustmentAmount.absolute(
                    openpit.param.PositionSize("40")
                )
            )
        ],
    )
    rejected = engine.apply_account_adjustment(
        account_id=account_id,
        adjustments=[
            balance_adjustment(
                openpit.param.AdjustmentAmount.delta(openpit.param.PositionSize("30"))
            ),
            balance_adjustment(
                openpit.param.AdjustmentAmount.delta(openpit.param.PositionSize("40"))
            ),
        ],
    )
    after_rollback = engine.apply_account_adjustment(
        account_id=account_id,
        adjustments=[
            balance_adjustment(
                openpit.param.AdjustmentAmount.delta(openpit.param.PositionSize("60"))
            )
        ],
    )

    assert seed.ok
    assert not rejected.ok
    assert rejected.failed_index == 1
    assert rejected.rejects[0].code == openpit.pretrade.RejectCode.RISK_LIMIT_EXCEEDED
    assert after_rollback.ok


@pytest.mark.integration
def test_example_wiki_account_control_block() -> None:
    # Source: https://wiki.openpit.dev/Policy-API/
    # - Block an Account from an Adjustment Callback
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(policy=BlockOnAdjustmentPolicy())
        .build()
    )

    # The accepted adjustment reports a block that the engine has already
    # recorded.
    result = engine.apply_account_adjustment(
        account_id=openpit.param.AccountId.from_int(99224416),
        adjustments=[
            openpit.AccountAdjustment(
                operation=openpit.AccountAdjustmentBalanceOperation(asset="USD")
            )
        ],
    )
    assert result.ok
    assert len(result.account_blocks) == 1

    # A later order on the same account is rejected with ACCOUNT_BLOCKED,
    # without any start-check involvement.
    blocked = engine.start_pre_trade(
        order=openpit.Order(
            operation=openpit.OrderOperation(
                instrument=openpit.Instrument("AAPL", "USD"),
                account_id=openpit.param.AccountId.from_int(99224416),
                side=openpit.param.Side.BUY,
                trade_amount=openpit.param.TradeAmount.quantity(10),
                price=openpit.param.Price(25),
            ),
        )
    )
    assert not blocked.ok
    assert blocked.rejects[0].code == openpit.pretrade.RejectCode.ACCOUNT_BLOCKED


@pytest.mark.integration
def test_example_wiki_policy_rollback_safety() -> None:
    # Source: https://wiki.openpit.dev/Policy-API/
    # - Example: Rollback Safety Pattern
    reserve_policy = ReserveThenValidatePolicy()
    engine = openpit.Engine.builder().no_sync().pre_trade(policy=reserve_policy).build()

    start_result = engine.start_pre_trade(order=_aapl_usd_order("10", "25"))
    assert start_result.ok
    execute_result = start_result.request.execute()
    assert execute_result.ok is False
    assert (
        execute_result.rejects[0].code
        == openpit.pretrade.RejectCode.RISK_LIMIT_EXCEEDED
    )
    assert reserve_policy._reserved == openpit.param.Volume("0")


@pytest.mark.integration
def test_example_wiki_policy_notional_cap() -> None:
    # Source: https://wiki.openpit.dev/Policy-API/
    # - Example: Custom Main-Stage Policy
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(
            policy=NotionalCapPolicy(
                max_abs_notional=openpit.param.Volume("1000"),
            )
        )
        .build()
    )

    start_result = engine.start_pre_trade(order=_aapl_usd_order("10", "25"))
    assert start_result.ok

    execute_result = start_result.request.execute()
    assert execute_result.ok
    execute_result.reservation.commit()

    blocked_result = engine.start_pre_trade(order=_aapl_usd_order("100", "25"))
    assert blocked_result.ok

    blocked_execute_result = blocked_result.request.execute()
    assert blocked_execute_result.ok is False
    assert (
        blocked_execute_result.rejects[0].code
        == openpit.pretrade.RejectCode.RISK_LIMIT_EXCEEDED
    )


# --- Policy-API: Custom Models ---


class StrategyOrder(openpit.Order):
    def __init__(
        self,
        *,
        operation: openpit.OrderOperation,
        strategy_tag: str,
    ) -> None:
        super().__init__(operation=operation)
        # Project-specific metadata carried alongside the standard order fields.
        self.strategy_tag = strategy_tag


class StrategyReport(openpit.ExecutionReport):
    def __init__(
        self,
        *,
        operation: openpit.ExecutionReportOperation,
        financial_impact: openpit.FinancialImpact,
        venue_exec_id: str,
    ) -> None:
        super().__init__(operation=operation, financial_impact=financial_impact)
        # Project-specific metadata alongside the standard report fields.
        self.venue_exec_id = venue_exec_id


class StrategyTagPolicy(openpit.pretrade.Policy):
    def __init__(self) -> None:
        self.last_venue_exec_id: str | None = None

    @property
    def name(self) -> str:
        return "StrategyTagPolicy"

    def check_pre_trade_start(
        self,
        ctx: openpit.pretrade.Context,
        order: openpit.Order,
    ) -> list[openpit.pretrade.PolicyReject]:
        # The original subclass instance reaches the callback unchanged.
        strategy_order = typing.cast(StrategyOrder, order)
        if strategy_order.strategy_tag == "blocked":
            return [
                openpit.pretrade.PolicyReject(
                    code=openpit.pretrade.RejectCode.COMPLIANCE_RESTRICTION,
                    reason="strategy blocked",
                    details=(
                        f"strategy tag {strategy_order.strategy_tag!r} is not allowed"
                    ),
                    scope=openpit.pretrade.RejectScope.ORDER,
                )
            ]
        return []

    def apply_execution_report(
        self,
        ctx: openpit.pretrade.PostTradeContext,
        report: openpit.ExecutionReport,
    ) -> openpit.pretrade.PostTradeResult | None:
        del ctx
        strategy_report = typing.cast(StrategyReport, report)
        self.last_venue_exec_id = strategy_report.venue_exec_id
        return None


@pytest.mark.integration
def test_example_wiki_custom_python_models() -> None:
    # Source: https://wiki.openpit.dev/Policy-API/ - Python Custom Models
    policy = StrategyTagPolicy()
    engine = openpit.Engine.builder().no_sync().pre_trade(policy).build()

    order = StrategyOrder(
        operation=openpit.OrderOperation(
            instrument=openpit.Instrument("AAPL", "USD"),
            account_id=openpit.param.AccountId.from_int(99224416),
            side=openpit.param.Side.BUY,
            trade_amount=openpit.param.TradeAmount.quantity(10),
            price=openpit.param.Price(25),
        ),
        strategy_tag="alpha",
    )

    start_result = engine.start_pre_trade(order=order)
    if not start_result:
        messages = ", ".join(
            f"{r.policy} [{r.code}]: {r.reason}: {r.details}"
            for r in start_result.rejects
        )
        raise RuntimeError(messages)

    execute_result = start_result.request.execute()
    if not execute_result:
        messages = ", ".join(
            f"{r.policy} [{r.code}]: {r.reason}: {r.details}"
            for r in execute_result.rejects
        )
        raise RuntimeError(messages)

    execute_result.reservation.commit()

    order.strategy_tag = "blocked"
    blocked = engine.start_pre_trade(order=order)
    assert not blocked
    assert blocked.rejects[0].code == openpit.pretrade.RejectCode.COMPLIANCE_RESTRICTION

    report = StrategyReport(
        operation=openpit.ExecutionReportOperation(
            instrument=openpit.Instrument("AAPL", "USD"),
            account_id=openpit.param.AccountId.from_int(99224416),
            side=openpit.param.Side.BUY,
        ),
        financial_impact=openpit.FinancialImpact(
            pnl=openpit.param.Pnl(0),
            fee=openpit.param.Fee(0),
        ),
        venue_exec_id="venue-123",
    )
    engine.apply_execution_report(report=report)
    assert policy.last_venue_exec_id == "venue-123"


@pytest.mark.integration
def test_example_wiki_policies_order_validation() -> None:
    # Source: https://wiki.openpit.dev/Policies/ - OrderValidationPolicy
    # Keep this example in sync with the matching wiki example.
    import openpit
    import openpit.pretrade.policies

    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            openpit.pretrade.policies.build_order_validation(),
        )
        .build()
    )

    order = _aapl_usd_order("100", "185")
    start_result = engine.start_pre_trade(order=order)
    assert start_result.ok
    start_result.request.execute().reservation.commit()


@pytest.mark.integration
def test_example_wiki_rate_limit_review_modes() -> None:
    # Source: https://wiki.openpit.dev/Policies/ - RateLimitPolicy review modes
    # Keep this example in sync with the matching wiki example.
    import datetime

    import openpit
    from openpit.pretrade import RuleMode, policies

    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_rate_limit().broker_barriers(
                policies.RateLimitBrokerBarrier(
                    limit=policies.RateLimit(3, datetime.timedelta(hours=1)),
                    mode=RuleMode.REJECT,
                ),
                policies.RateLimitBrokerBarrier(
                    limit=policies.RateLimit(1, datetime.timedelta(hours=1)),
                    mode=RuleMode.REVIEW_WITHOUT_HOLD,
                ),
            )
        )
        .build()
    )
    order = openpit.Order(
        operation=openpit.OrderOperation(
            instrument=openpit.Instrument("AAPL", "USD"),
            account_id=openpit.param.AccountId.from_int(99224416),
            side=openpit.param.Side.BUY,
            trade_amount=openpit.param.TradeAmount.quantity("1"),
            price=openpit.param.Price("100"),
        )
    )

    # The first order is accepted without review marks.
    first = engine.execute_pre_trade(order=order)
    assert first.ok and first.reviews == []
    first.reservation.commit()

    # The second order is accepted with one review mark.
    second = engine.execute_pre_trade(order=order)
    assert second.ok and len(second.reviews) == 1
    assert second.reviews[0].mode == RuleMode.REVIEW_WITHOUT_HOLD
    assert second.reviews[0].code == openpit.pretrade.RejectCode.RATE_LIMIT_EXCEEDED
    second.reservation.commit()

    # Confirm the second order: no mark, but the attempt still counts.
    confirmed_order = openpit.Order(
        operation=order.operation, review=openpit.OrderReview(confirmed=True)
    )
    confirmed = engine.execute_pre_trade(order=confirmed_order)
    assert confirmed.ok and confirmed.reviews == []
    confirmed.reservation.commit()

    # The third order is rejected after the confirmed attempt spent a unit.
    third = engine.execute_pre_trade(order=order)
    assert not third.ok
    assert third.rejects[0].mode == RuleMode.REJECT
    assert third.rejects[0].code == openpit.pretrade.RejectCode.RATE_LIMIT_EXCEEDED


@pytest.mark.integration
def test_example_wiki_policies_rate_limit() -> None:
    # Source: https://wiki.openpit.dev/Policies/ - RateLimitPolicy
    # Keep this example in sync with the matching wiki example.
    import datetime

    import openpit
    import openpit.pretrade.policies

    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            openpit.pretrade.policies.build_rate_limit().broker_barriers(
                openpit.pretrade.policies.RateLimitBrokerBarrier(
                    limit=openpit.pretrade.policies.RateLimit(
                        max_orders=100,
                        window=datetime.timedelta(seconds=1),
                    ),
                ),
            )
        )
        .build()
    )

    order = _aapl_usd_order("1", "100")
    start_result = engine.start_pre_trade(order=order)
    assert start_result.ok
    start_result.request.execute().reservation.commit()


@pytest.mark.integration
def test_example_wiki_policies_order_size_limit() -> None:
    # Source: https://wiki.openpit.dev/Policies/ - OrderSizeLimitPolicy
    # Keep this example in sync with the matching wiki example.
    import openpit
    import openpit.pretrade.policies

    # Quantity is keyed by the underlying asset, notional by the
    # settlement asset; broker caps apply on top.
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            openpit.pretrade.policies.build_order_size_limit()
            .asset_barriers(
                openpit.pretrade.policies.OrderSizeAssetBarrier(
                    limit=openpit.pretrade.policies.OrderSizeLimit(
                        max_quantity=openpit.param.Quantity(100),
                        max_notional=None,
                    ),
                    asset="AAPL",
                ),
                openpit.pretrade.policies.OrderSizeAssetBarrier(
                    limit=openpit.pretrade.policies.OrderSizeLimit(
                        max_quantity=None,
                        max_notional=openpit.param.Volume(50000),
                    ),
                    asset="USD",
                ),
            )
            .broker_barrier(
                openpit.pretrade.policies.OrderSizeBrokerBarrier(
                    limit=openpit.pretrade.policies.OrderSizeLimit(
                        max_quantity=openpit.param.Quantity(500),
                        max_notional=openpit.param.Volume(100000),
                    ),
                ),
            )
        )
        .build()
    )

    order = _aapl_usd_order("10", "100")
    start_result = engine.start_pre_trade(order=order)
    assert start_result.ok
    start_result.request.execute().reservation.commit()


@pytest.mark.integration
def test_example_wiki_pipeline_apply_post_trade_feedback() -> None:
    # Source: https://wiki.openpit.dev/Pre-trade-Pipeline/
    # - Apply Post-Trade Feedback
    # Source: https://wiki.openpit.dev/Getting-Started/
    # - Apply Post-Trade Feedback
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(openpit.pretrade.policies.build_order_validation())
        .build()
    )
    report = _aapl_usd_report("-50", "3.4")

    # Execution reports feed realized outcomes back into cumulative policy
    # state.
    result = engine.apply_execution_report(report=report)
    for outcome in result.account_pnls:
        print(f"account P&L outcome for {outcome.account_id}")
    for outcome in result.account_adjustments:
        print(f"account adjustment from group {outcome.policy_group_id}")
    if result.account_blocks:
        print("halt new orders until the blocked state is cleared")

    assert not result.account_blocks


@pytest.mark.integration
def test_example_wiki_getting_started_run_order() -> None:
    # Source: https://wiki.openpit.dev/Getting-Started/
    # - Run an Order Through the Engine
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(openpit.pretrade.policies.build_order_validation())
        .build()
    )
    order = _aapl_usd_order("100", "185")

    start_result = engine.start_pre_trade(order=order)
    if not start_result:
        messages = ", ".join(
            f"{r.policy} [{r.code}]: {r.reason}: {r.details}"
            for r in start_result.rejects
        )
        raise RuntimeError(messages)

    execute_result = start_result.request.execute()
    if not execute_result:
        messages = ", ".join(
            f"{reject.policy} [{reject.code}]: {reject.reason}: {reject.details}"
            for reject in execute_result.rejects
        )
        raise RuntimeError(messages)
    execute_result.reservation.commit()


@pytest.mark.integration
def test_example_wiki_policies_pnl_bounds_killswitch() -> None:
    # Source: https://wiki.openpit.dev/Policies/ - PnlBoundsKillSwitchPolicy
    # Keep this example in sync with the matching wiki example.
    import openpit
    import openpit.pretrade.policies

    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            openpit.pretrade.policies.build_pnl_bounds_killswitch().broker_barriers(
                openpit.pretrade.policies.PnlBoundsBrokerBarrier(
                    settlement_asset=openpit.param.Asset("USD"),
                    lower_bound=openpit.param.Pnl(-1000),
                    upper_bound=openpit.param.Pnl(500),
                ),
            )
        )
        .build()
    )

    order = _aapl_usd_order("1", "100")
    start_result = engine.start_pre_trade(order=order)
    assert start_result.ok
    start_result.request.execute().reservation.commit()


@pytest.mark.integration
def test_example_wiki_policies_spot_funds() -> None:
    # Source: https://wiki.openpit.dev/Policies/ - SpotFundsPolicy → Python
    # Limit-only spot funds, registered first in the policy list.
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(openpit.pretrade.policies.build_spot_funds())
        .build()
    )
    assert engine is not None


@pytest.mark.integration
def test_example_wiki_spot_funds_limit_only() -> None:
    # Source: https://wiki.openpit.dev/Spot-Funds/ - Limit-Only Mode → Python
    # Limit-only spot funds: register first in the policy list.
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(openpit.pretrade.policies.build_spot_funds())
        .build()
    )

    account_id = openpit.param.AccountId.from_int(99224416)

    # Seed 10000 USD of available funds through the account-adjustment pipeline.
    seed = openpit.AccountAdjustment(
        operation=openpit.AccountAdjustmentBalanceOperation(asset="USD"),
        amount=openpit.AccountAdjustmentAmount(
            balance=openpit.param.AdjustmentAmount.absolute(
                openpit.param.PositionSize(10000)
            )
        ),
    )
    seed_result = engine.apply_account_adjustment(
        account_id=account_id, adjustments=[seed]
    )
    assert seed_result.ok

    # Buy 10 AAPL @ 200 holds 2000 USD; available drops to 8000.
    order = openpit.Order(
        operation=openpit.OrderOperation(
            instrument=openpit.Instrument("AAPL", "USD"),
            account_id=account_id,
            side=openpit.param.Side.BUY,
            trade_amount=openpit.param.TradeAmount.quantity("10"),
            price=openpit.param.Price("200"),
        ),
    )
    result = engine.execute_pre_trade(order=order)
    assert result.ok
    result.reservation.commit()


@pytest.mark.integration
def test_example_wiki_spot_funds_pnl_kill_switch_builder() -> None:
    # Source: https://wiki.openpit.dev/Spot-Funds/
    # - Self-Computed PnL Kill Switch / Configuring Barriers → Python
    account_id = openpit.param.AccountId.from_int(99224416)

    # The PnL kill switch is a distinct spot-funds builder entry point; it
    # produces the same SpotFundsPolicy, registered under the same name.
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            openpit.pretrade.policies.build_spot_funds_pnl_bounds_killswitch()
            .global_barriers(
                openpit.pretrade.policies.SpotFundsPnlBoundsBarrier(
                    currency=openpit.param.Asset("USD"),
                    lower_bound=openpit.param.Pnl(-1000),
                ),
            )
            .account_barriers(
                openpit.pretrade.policies.SpotFundsPnlBoundsAccountBarrier(
                    account_id=account_id,
                    barrier=openpit.pretrade.policies.SpotFundsPnlBoundsBarrier(
                        currency=openpit.param.Asset("USD"),
                        lower_bound=openpit.param.Pnl(-250),
                    ),
                ),
            )
        )
        .build()
    )
    assert engine is not None


@pytest.mark.integration
def test_example_wiki_spot_funds_pnl_kill_switch_reconfigure() -> None:
    # Source: https://wiki.openpit.dev/Spot-Funds/
    # - Self-Computed PnL Kill Switch / Runtime Reconfiguration → Python
    # Harness scaffolding: the wiki snippet starts with a global -1000 barrier.
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            openpit.pretrade.policies.build_spot_funds_pnl_bounds_killswitch().global_barriers(
                openpit.pretrade.policies.SpotFundsPnlBoundsBarrier(
                    currency=openpit.param.Asset("USD"),
                    lower_bound=openpit.param.Pnl(-1000),
                ),
            )
        )
        .build()
    )

    retuned_account = openpit.param.AccountId.from_int(99224416)
    forced_account = openpit.param.AccountId.from_int(99224417)

    # Seed live PnL inside the current -1000 barrier.
    seed = engine.configure().set_spot_funds_account_pnl(
        openpit.pretrade.policies.SpotFundsPnlBoundsKillswitchBuilder.NAME,
        account=retuned_account,
        state=openpit.param.Pnl(-600),
    )
    assert not seed.account_blocks

    # Tightening the barrier checks the known account and records the block now.
    retune = engine.configure().spot_funds_pnl_bounds_killswitch(
        openpit.pretrade.policies.SpotFundsPnlBoundsKillswitchBuilder.NAME,
        global_barriers=[
            openpit.pretrade.policies.SpotFundsPnlBoundsBarrier(
                currency=openpit.param.Asset("USD"),
                lower_bound=openpit.param.Pnl(-500),
            )
        ],
    )
    assert len(retune.account_blocks) == 1
    assert retune.account_blocks[0].account_id == retuned_account

    # A force-set beyond the current barrier also returns its recorded block.
    forced = engine.configure().set_spot_funds_account_pnl(
        openpit.pretrade.policies.SpotFundsPnlBoundsKillswitchBuilder.NAME,
        account=forced_account,
        state=openpit.param.Pnl(-600),
    )
    assert len(forced.account_blocks) == 1


@pytest.mark.integration
def test_example_wiki_spot_funds_market_orders() -> None:
    # Source: https://wiki.openpit.dev/Spot-Funds/ - Market Orders → Python
    builder = openpit.Engine.builder().no_sync()

    # A shared market-data service feeds the policy's market-order pricing.
    market_data = builder.market_data(openpit.marketdata.QuoteTtl.infinite()).build()
    aapl = openpit.Instrument("AAPL", "USD")
    aapl_id = market_data.register(aapl)
    market_data.push(
        aapl_id,
        openpit.marketdata.Quote(mark="200"),
        timedelta(),
    )

    # Spot funds with market orders enabled at 1500 bps worst-case slippage.
    engine = builder.builtin(
        openpit.pretrade.policies.build_spot_funds().market_data(
            market_data,
            global_slippage_bps=1500,
            pricing_source=openpit.pretrade.policies.SpotFundsPricingSource.MARK,
        )
    ).build()

    account_id = openpit.param.AccountId.from_int(99224416)
    seed = openpit.AccountAdjustment(
        operation=openpit.AccountAdjustmentBalanceOperation(asset="USD"),
        amount=openpit.AccountAdjustmentAmount(
            balance=openpit.param.AdjustmentAmount.absolute(
                openpit.param.PositionSize(10000)
            )
        ),
    )
    engine.apply_account_adjustment(account_id=account_id, adjustments=[seed])

    # Market buy (no price): priced at mark 200 + 15% = 230 per unit worst case.
    order = openpit.Order(
        operation=openpit.OrderOperation(
            instrument=aapl,
            account_id=account_id,
            side=openpit.param.Side.BUY,
            trade_amount=openpit.param.TradeAmount.quantity("5"),
            price=None,
        ),
    )
    result = engine.execute_pre_trade(order=order)
    assert result.ok
    result.reservation.commit()


@pytest.mark.integration
def test_example_wiki_pre_trade_lock_persistence() -> None:
    # Source: https://wiki.openpit.dev/Pre-Trade-Lock/
    # - Persisting and Restoring a Lock → Python
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(openpit.pretrade.policies.build_spot_funds())
        .build()
    )

    account_id = openpit.param.AccountId.from_int(99224416)

    # Seed 10000 USD so the buy can be reserved.
    seed = openpit.AccountAdjustment(
        operation=openpit.AccountAdjustmentBalanceOperation(asset="USD"),
        amount=openpit.AccountAdjustmentAmount(
            balance=openpit.param.AdjustmentAmount.absolute(
                openpit.param.PositionSize(10000)
            )
        ),
    )
    engine.apply_account_adjustment(account_id=account_id, adjustments=[seed])

    # Buy 10 AAPL @ 200 holds 2000 USD and records the lock price (200).
    order = openpit.Order(
        operation=openpit.OrderOperation(
            instrument=openpit.Instrument("AAPL", "USD"),
            account_id=account_id,
            side=openpit.param.Side.BUY,
            trade_amount=openpit.param.TradeAmount.quantity("10"),
            price=openpit.param.Price("200"),
        ),
    )
    result = engine.execute_pre_trade(order=order)

    # Persist the lock with its built-in JSON serialization before committing.
    payload = result.reservation.lock.to_json()
    result.reservation.commit()

    # --- After a process restart, rebuild the lock from your store. ---
    restored = openpit.pretrade.Lock.from_json(payload)

    # The final fill must carry the restored lock so the policy reconciles the
    # 2000 USD it held against the real fill instead of blocking the account.
    report = openpit.ExecutionReport(
        operation=openpit.ExecutionReportOperation(
            instrument=openpit.Instrument("AAPL", "USD"),
            account_id=account_id,
            side=openpit.param.Side.BUY,
        ),
        fill=openpit.ExecutionReportFillDetails(
            last_trade=openpit.param.Trade(
                price=openpit.param.Price("200"),
                quantity=openpit.param.Quantity("10"),
            ),
            remaining_reserved_quantity=openpit.param.Quantity("0"),
            lock=restored,
            is_final=True,
        ),
    )
    post = engine.apply_execution_report(report=report)
    assert not post.account_blocks


@pytest.mark.integration
def test_example_wiki_balance_reconciliation_delta_absolute() -> None:
    # Source: https://wiki.openpit.dev/Balance-Reconciliation/
    # - Delta Versus Absolute → Python
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(openpit.pretrade.policies.build_spot_funds())
        .build()
    )
    account_id = openpit.param.AccountId.from_int(99224416)

    def seed(amount: int) -> openpit.AccountAdjustment:
        return openpit.AccountAdjustment(
            operation=openpit.AccountAdjustmentBalanceOperation(asset="USD"),
            amount=openpit.AccountAdjustmentAmount(
                balance=openpit.param.AdjustmentAmount.absolute(
                    openpit.param.PositionSize(amount)
                )
            ),
        )

    # First seed: available USD goes from 0 to 10000.
    first = engine.apply_account_adjustment(
        account_id=account_id, adjustments=[seed(10000)]
    )
    assert first.ok
    usd = first.outcomes[0].entry.balance
    assert usd.delta == openpit.param.PositionSize(10000)
    assert usd.absolute == openpit.param.PositionSize(10000)

    # Second seed: available USD goes from 10000 to 15000.
    second = engine.apply_account_adjustment(
        account_id=account_id, adjustments=[seed(15000)]
    )
    assert second.ok
    usd = second.outcomes[0].entry.balance
    # delta is the change to add to your own ledger; absolute is just a
    # snapshot.
    assert usd.delta == openpit.param.PositionSize(5000)
    assert usd.absolute == openpit.param.PositionSize(15000)


@pytest.mark.integration
def test_example_wiki_account_block_unblock() -> None:
    # Source: https://wiki.openpit.dev/Account-Blocking/ - Examples → Python
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(openpit.pretrade.policies.build_order_validation())
        .build()
    )

    accounts = engine.accounts()

    # Block account 99224416 - all subsequent pre-trade orders are rejected.
    accounts.block(openpit.param.AccountId.from_int(99224416), "compliance hold")

    # Unblock account 99224416 - pre-trade orders are allowed again.
    accounts.unblock(openpit.param.AccountId.from_int(99224416))

    # Block every current and future member of a group in one call.
    desk = openpit.param.AccountGroupId.from_int(7)
    accounts.block_group(desk, "desk suspended")
    accounts.unblock_group(desk)


@pytest.mark.integration
def test_example_wiki_account_groups_register_and_read() -> None:
    # Source: https://wiki.openpit.dev/Account-Groups/ - Examples → Python
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(openpit.pretrade.policies.build_order_validation())
        .build()
    )

    # Group two accounts under one compact identifier.
    hedge_book = openpit.param.AccountGroupId.from_int(7)
    accounts = [
        openpit.param.AccountId.from_int(10),
        openpit.param.AccountId.from_int(11),
    ]
    engine.accounts().register_group(accounts, hedge_book)

    # Membership is readable by id, without enumerating the accounts.
    assert (
        engine.accounts().group_of(openpit.param.AccountId.from_int(10)) == hedge_book
    )
    assert engine.accounts().group_of(openpit.param.AccountId.from_int(99)) is None

    # Removing the group is atomic too: every listed account must be a member.
    engine.accounts().unregister_group(accounts, hedge_book)
    assert engine.accounts().group_of(openpit.param.AccountId.from_int(10)) is None


@pytest.mark.integration
def test_example_wiki_spot_funds_global_limit_mode() -> None:
    # Source: https://wiki.openpit.dev/Dynamic-Policy-Reconfiguration/
    # Section: Spot Funds: Global Limit Mode
    # This mirror is intentionally wider than the wiki snippet: it adds the test
    # harness (seed adjustment via helper) so the example runs. Keep the shared
    # user-code flow in sync with the wiki.
    import openpit
    import openpit.pretrade.policies

    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(openpit.pretrade.policies.build_spot_funds())
        .build()
    )

    account_id = openpit.param.AccountId.from_int(99224416)
    # Seed 1 000 USD - not enough for 10 AAPL @ 200 (= 2 000 notional).
    seed = openpit.AccountAdjustment(
        operation=openpit.AccountAdjustmentBalanceOperation(asset="USD"),
        amount=openpit.AccountAdjustmentAmount(
            balance=openpit.param.AdjustmentAmount.absolute(
                openpit.param.PositionSize(1000)
            )
        ),
    )
    engine.apply_account_adjustment(account_id=account_id, adjustments=[seed])

    order = openpit.Order(
        operation=openpit.OrderOperation(
            instrument=openpit.Instrument("AAPL", "USD"),
            account_id=account_id,
            side=openpit.param.Side.BUY,
            trade_amount=openpit.param.TradeAmount.quantity("10"),
            price=openpit.param.Price("200"),
        ),
    )

    # Default Enforce: 2 000 notional exceeds 1 000 available - rejected.
    result = engine.execute_pre_trade(order=order)
    assert not result.ok
    assert result.rejects[0].reason == "spot funds insufficient"

    # Switch to TrackOnly: the same order now passes and reserves against
    # deficit.
    engine.configure().spot_funds(
        openpit.pretrade.policies.SpotFundsBuilder.NAME,
        global_limit_mode=openpit.pretrade.policies.SpotFundsLimitMode.TRACK_ONLY,
    )
    result = engine.execute_pre_trade(order=order)
    assert result.ok
    result.reservation.commit()  # available: 1 000 - 2 000 = -1 000

    # Restore Enforce: available is negative - still rejected.
    engine.configure().spot_funds(
        openpit.pretrade.policies.SpotFundsBuilder.NAME,
        global_limit_mode=openpit.pretrade.policies.SpotFundsLimitMode.ENFORCE,
    )
    result = engine.execute_pre_trade(order=order)
    assert not result.ok
    assert result.rejects[0].reason == "spot funds insufficient"


@pytest.mark.integration
def test_example_wiki_spot_funds_per_account_limit_mode() -> None:
    # Source: https://wiki.openpit.dev/Dynamic-Policy-Reconfiguration/
    # Section: Spot Funds: Per-Account Limit Mode
    # This mirror is intentionally wider than the wiki snippet: it adds the test
    # harness (seed adjustment via helper) so the example runs. Keep the shared
    # user-code flow in sync with the wiki.
    import openpit
    import openpit.pretrade.policies

    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(openpit.pretrade.policies.build_spot_funds())
        .build()
    )

    account_id = openpit.param.AccountId.from_int(99224416)
    # Seed 1 000 USD - not enough for 10 AAPL @ 200 (= 2 000 notional).
    seed = openpit.AccountAdjustment(
        operation=openpit.AccountAdjustmentBalanceOperation(asset="USD"),
        amount=openpit.AccountAdjustmentAmount(
            balance=openpit.param.AdjustmentAmount.absolute(
                openpit.param.PositionSize(1000)
            )
        ),
    )
    engine.apply_account_adjustment(account_id=account_id, adjustments=[seed])

    order = openpit.Order(
        operation=openpit.OrderOperation(
            instrument=openpit.Instrument("AAPL", "USD"),
            account_id=account_id,
            side=openpit.param.Side.BUY,
            trade_amount=openpit.param.TradeAmount.quantity("10"),
            price=openpit.param.Price("200"),
        ),
    )

    # Global Enforce: under-funded buy is rejected.
    result = engine.execute_pre_trade(order=order)
    assert not result.ok
    assert result.rejects[0].reason == "spot funds insufficient"

    # Pin this account to TrackOnly: per-account override wins over global
    # Enforce.
    engine.configure().spot_funds(
        openpit.pretrade.policies.SpotFundsBuilder.NAME,
        account_limit_modes=[
            openpit.pretrade.policies.SpotFundsLimitModeAccountEntry(
                account_id=account_id,
                mode=openpit.pretrade.policies.SpotFundsLimitMode.TRACK_ONLY,
            )
        ],
    )
    result = engine.execute_pre_trade(order=order)
    assert result.ok
    result.reservation.commit()  # reservation recorded despite insufficient funds

    # Clear the per-account override: cascade falls back to global Enforce.
    engine.configure().spot_funds(
        openpit.pretrade.policies.SpotFundsBuilder.NAME,
        account_limit_modes=[
            openpit.pretrade.policies.SpotFundsLimitModeAccountEntry(
                account_id=account_id,
                mode=None,
            )
        ],
    )
    result = engine.execute_pre_trade(order=order)
    assert not result.ok
    assert result.rejects[0].reason == "spot funds insufficient"


@pytest.mark.integration
def test_example_wiki_dynamic_policy_reconfiguration_rate_limit() -> None:
    # Source: https://wiki.openpit.dev/Dynamic-Policy-Reconfiguration/
    # - Retune a Built-in Policy
    # This mirror is intentionally wider than the wiki snippet: it adds the test
    # harness (`order` built via `_aapl_usd_order`) so the example runs. Keep
    # the shared user-code flow in sync with the wiki.
    import datetime

    import openpit
    import openpit.pretrade.policies

    # Harness: the AAPL/USD order from Getting Started.
    order = _aapl_usd_order("1", "100")

    # Register the rate-limit policy through builtin so the engine keeps a
    # handle to its settings; built-in policies are configurable by name.
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            openpit.pretrade.policies.build_rate_limit().broker_barriers(
                openpit.pretrade.policies.RateLimitBrokerBarrier(
                    limit=openpit.pretrade.policies.RateLimit(
                        max_orders=5,
                        window=datetime.timedelta(seconds=60),
                    ),
                ),
            )
        )
        .build()
    )

    # The generous limit of 5 admits the first three orders.
    for _ in range(3):
        execute_result = engine.execute_pre_trade(order=order)
        assert execute_result.ok
        execute_result.reservation.commit()

    # Tighten the broker limit to 2 at runtime, without rebuilding the engine.
    # Built-in policies register under their type name (RateLimitBuilder.NAME).
    engine.configure().rate_limit(
        openpit.pretrade.policies.RateLimitBuilder.NAME,
        broker_barriers=[
            openpit.pretrade.policies.RateLimitBrokerBarrier(
                limit=openpit.pretrade.policies.RateLimit(
                    max_orders=2,
                    window=datetime.timedelta(seconds=60),
                ),
            ),
        ],
    )

    # The next order would have passed under the old limit of 5; the new limit
    # of 2 rejects it, proving the live policy reads the retuned value.
    execute_result = engine.execute_pre_trade(order=order)
    assert not execute_result.ok
    assert execute_result.rejects[0].reason == "rate limit exceeded: broker barrier"


@pytest.mark.integration
def test_example_wiki_dynamic_policy_reconfiguration_set_account_pnl() -> None:
    # Source: https://wiki.openpit.dev/Dynamic-Policy-Reconfiguration/
    # - Force-set Accumulated P&L
    # This mirror is intentionally wider than the wiki snippet: it adds the test
    # harness (`order` built via `_aapl_usd_order` and its `account`) so the
    # example runs. Keep the shared user-code flow in sync with the wiki.
    import openpit
    import openpit.pretrade.policies

    # Harness: the AAPL/USD order from Getting Started and its account.
    order = _aapl_usd_order("1", "100")
    account = openpit.param.AccountId.from_int(99224416)

    # Register the kill-switch policy through builtin so the engine keeps a
    # handle to its accumulator; built-in policies are configurable by name.
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            openpit.pretrade.policies.build_pnl_bounds_killswitch().broker_barriers(
                openpit.pretrade.policies.PnlBoundsBrokerBarrier(
                    settlement_asset=openpit.param.Asset("USD"),
                    lower_bound=openpit.param.Pnl(-100),
                ),
            )
        )
        .build()
    )

    # With no P&L history the order passes against the lower bound of -100.
    execute_result = engine.execute_pre_trade(order=order)
    assert execute_result.ok
    execute_result.reservation.commit()

    # Force-set the account's accumulated P&L to -150 USD, below the bound.
    # Built-in policies register under their type name
    # (PnlBoundsKillswitchBuilder.NAME).
    engine.configure().set_account_pnl(
        openpit.pretrade.policies.PnlBoundsKillswitchBuilder.NAME,
        account=account,
        settlement_asset=openpit.param.Asset("USD"),
        pnl=openpit.param.Pnl(-150),
    )

    # The next order for that account breaches the lower bound and is rejected;
    # the breach also latches an engine-level block on the account.
    execute_result = engine.execute_pre_trade(order=order)
    assert not execute_result.ok
    assert (
        execute_result.rejects[0].reason == "pnl kill switch triggered: broker barrier"
    )


@pytest.mark.integration
def test_example_wiki_dry_run_verdict() -> None:
    # Source: https://wiki.openpit.dev/Non-Mutating-Dry-Run/
    # - Read the Dry-Run Verdict
    # This mirror is intentionally wider than the wiki snippet: it adds the test
    # harness (`order` built via `_aapl_usd_order` and the engine setup) so the
    # example runs. Keep the shared user-code flow in sync with the wiki.
    import openpit
    import openpit.pretrade.policies

    order = _aapl_usd_order("100", "185")
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(openpit.pretrade.policies.build_order_validation())
        .build()
    )

    report = engine.execute_pre_trade_dry_run(order=order)
    if report.reviews:
        print("order would require a human decision before sending")
    elif report.is_pass:
        print("order had no rejects or review marks in the simulation")
    else:
        for reject in report.rejects:
            print(
                f"would reject by {reject.policy} "
                f"[{reject.code}]: {reject.reason}: {reject.details}"
            )
    assert report.is_pass


@pytest.mark.integration
def test_example_wiki_dry_run_before_real_call() -> None:
    # Source: https://wiki.openpit.dev/Non-Mutating-Dry-Run/
    # - Use the Dry-Run Before a Real Call
    # This mirror is intentionally wider than the wiki snippet: it adds the test
    # harness (`order` built via `_aapl_usd_order` and the engine setup) so the
    # example runs. Keep the shared user-code flow in sync with the wiki.
    import openpit
    import openpit.pretrade.policies

    order = _aapl_usd_order("100", "185")
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(openpit.pretrade.policies.build_order_validation())
        .build()
    )

    # Probe without spending any budget or creating any reservation.
    probe = engine.execute_pre_trade_dry_run(order=order)
    if not probe.is_pass:
        pass  # would have been rejected - skip the real call
    else:
        # The real call now runs with fresh state; the probe had no effect.
        result = engine.execute_pre_trade(order=order)
        if result:
            result.reservation.commit()
    assert probe.is_pass


@pytest.mark.integration
def test_example_wiki_dry_run_custom_policy_hook() -> None:
    # Source: https://wiki.openpit.dev/Non-Mutating-Dry-Run/
    # - Read-Only Custom Start-Stage Hook
    # This mirror is intentionally wider than the wiki snippet: it defines the
    # full MyCountingPolicy class (the snippet shows only the dry-run hooks) and
    # adds assertions proving the dry-run does not increment the counter.
    # Keep the shared user-code flow in sync with the wiki.
    import openpit
    import openpit.pretrade

    class MyCountingPolicy(openpit.pretrade.Policy):
        def __init__(self) -> None:
            self._count = 0

        @property
        def name(self) -> str:
            return "MyCountingPolicy"

        def check_pre_trade_start(
            self,
            ctx: openpit.pretrade.Context,
            order: openpit.Order,
        ) -> openpit.pretrade.Rejects:
            self._count += 1  # side effect: spends the real counter budget
            return ()  # pass

        def check_pre_trade_start_dry_run(
            self,
            ctx: openpit.pretrade.Context,
            order: openpit.Order,
        ) -> openpit.pretrade.Rejects:
            return ()  # read-only: no increment

    order = _aapl_usd_order("10", "100")
    policy = MyCountingPolicy()
    engine = openpit.Engine.builder().no_sync().pre_trade(policy=policy).build()

    # Dry-run must not increment the counter.
    probe = engine.execute_pre_trade_dry_run(order=order)
    assert probe.is_pass
    assert policy._count == 0  # noqa: SLF001 - intentional harness access

    # Real call increments.
    result = engine.execute_pre_trade(order=order)
    assert result.ok
    result.reservation.commit()
    assert policy._count == 1  # noqa: SLF001
