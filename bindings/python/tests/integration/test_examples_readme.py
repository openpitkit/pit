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

import datetime
import re
from pathlib import Path

import openpit
import openpit.pretrade.policies
import pytest
from openpit.param import AccountId, Price, Quantity, Side, TradeAmount, Volume
from openpit.pretrade.policies import (
    OrderSizeBrokerBarrier,
    OrderSizeLimit,
    build_order_size_limit,
)

# Mirrors public examples from:
# - bindings/python/README.md
# - https://wiki.openpit.dev/Getting-Started/
# If this test changes, update every linked documentation snippet.


def send_order_to_venue(order: openpit.Order) -> None:
    _ = order


def _aapl_usd_order(
    *,
    quantity: str = "100",
    price: str = "185",
    account_id: openpit.param.AccountId | None = None,
) -> openpit.Order:
    if account_id is None:
        account_id = openpit.param.AccountId.from_int(99224416)
    return openpit.Order(
        operation=openpit.OrderOperation(
            instrument=openpit.Instrument("AAPL", "USD"),
            account_id=account_id,
            side=openpit.param.Side.BUY,
            trade_amount=openpit.param.TradeAmount.quantity(quantity),
            price=openpit.param.Price(price),
        ),
    )


def _aapl_usd_report() -> openpit.ExecutionReport:
    return openpit.ExecutionReport(
        operation=openpit.ExecutionReportOperation(
            instrument=openpit.Instrument("AAPL", "USD"),
            account_id=openpit.param.AccountId.from_int(99224416),
            side=openpit.param.Side.BUY,
        ),
        financial_impact=openpit.FinancialImpact(
            pnl=openpit.param.Pnl("-50"),
            fee=openpit.param.Fee("3.4"),
        ),
    )


@pytest.mark.integration
def test_readme_hello_world() -> None:
    # Source: bindings/python/README.md - Quick Start
    # The example's import block is hoisted to module scope; the rest below
    # mirrors the README snippet as published.

    # Build the engine once, at start-up: one broker-wide fat-finger cap.
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            build_order_size_limit().broker_barrier(
                OrderSizeBrokerBarrier(
                    limit=OrderSizeLimit(
                        max_quantity=Quantity("500"),
                        max_notional=Volume("1000000"),
                    ),
                ),
            ),
        )
        .build()
    )

    order = openpit.Order(
        operation=openpit.OrderOperation(
            instrument=openpit.Instrument("AAPL", "USD"),
            account_id=AccountId.from_int(99224416),
            side=Side.BUY,
            trade_amount=TradeAmount.quantity("1000"),
            price=Price("185"),
        ),
    )

    result = engine.execute_pre_trade(order=order)
    if result.reviews:
        # Leave unsent. On approval, rerun with OrderReview(confirmed=True).
        # Add already_held=True only if Spot Funds kept its own hold in the
        # committed review.
        result.reservation.commit()
    elif result.ok:
        # Send the order to the venue, then commit or roll the reservation back.
        result.reservation.commit()
    else:
        for reject in result.rejects:
            # OrderSizeLimitPolicy [OrderQtyExceedsLimit]: order quantity
            # exceeded
            print(f"{reject.policy} [{reject.code}]: {reject.reason}")

    assert not result.ok
    first = result.rejects[0]
    assert first.code == openpit.pretrade.RejectCode.ORDER_QTY_EXCEEDS_LIMIT
    assert (
        f"{first.policy} [{first.code}]: {first.reason}"
        == "OrderSizeLimitPolicy [OrderQtyExceedsLimit]: order quantity exceeded"
    )


@pytest.mark.integration
def test_readme_quickstart() -> None:
    # Source: https://wiki.openpit.dev/Getting-Started/
    # - Example: Build an Engine

    # 1. Build the engine (one time at the platform initialization).
    broker_max_qty = openpit.param.Quantity("500")
    broker_max_notional = openpit.param.Volume("100000")
    asset_max_qty = openpit.param.Quantity("200")
    asset_max_notional = openpit.param.Volume("50000")
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(openpit.pretrade.policies.build_order_validation())
        .builtin(
            openpit.pretrade.policies.build_pnl_bounds_killswitch().broker_barriers(
                openpit.pretrade.policies.PnlBoundsBrokerBarrier(
                    settlement_asset="USD",
                    lower_bound=openpit.param.Pnl("-1000"),
                )
            )
        )
        .builtin(
            openpit.pretrade.policies.build_rate_limit().broker_barriers(
                openpit.pretrade.policies.RateLimitBrokerBarrier(
                    limit=openpit.pretrade.policies.RateLimit(
                        max_orders=100,
                        window=datetime.timedelta(seconds=1),
                    )
                )
            )
        )
        .builtin(
            # Quantity is keyed by the underlying asset, notional by the
            # settlement asset; broker caps apply on top.
            openpit.pretrade.policies.build_order_size_limit()
            .broker_barrier(
                openpit.pretrade.policies.OrderSizeBrokerBarrier(
                    limit=openpit.pretrade.policies.OrderSizeLimit(
                        max_quantity=broker_max_qty,
                        max_notional=broker_max_notional,
                    )
                )
            )
            .asset_barriers(
                openpit.pretrade.policies.OrderSizeAssetBarrier(
                    limit=openpit.pretrade.policies.OrderSizeLimit(
                        max_quantity=asset_max_qty,
                        max_notional=None,
                    ),
                    asset="AAPL",
                ),
                openpit.pretrade.policies.OrderSizeAssetBarrier(
                    limit=openpit.pretrade.policies.OrderSizeLimit(
                        max_quantity=None,
                        max_notional=asset_max_notional,
                    ),
                    asset="USD",
                ),
            )
        )
        .build()
    )

    # 2. Check an order.
    order = openpit.Order(
        operation=openpit.OrderOperation(
            instrument=openpit.Instrument(
                "AAPL",
                "USD",
            ),
            account_id=openpit.param.AccountId.from_int(99224416),
            side=openpit.param.Side.BUY,
            trade_amount=openpit.param.TradeAmount.quantity("100"),
            price=openpit.param.Price("185"),
        ),
    )

    start_result = engine.start_pre_trade(order=order)

    if not start_result:
        messages = ", ".join(
            f"{r.policy} [{r.code}]: {r.reason}: {r.details}"
            for r in start_result.rejects
        )
        raise RuntimeError(messages)

    request = start_result.request

    # 3. Quick, lightweight checks, such as fat-finger scope or enabled
    #    kill switch, were performed during pre-trade request creation. The
    #    system state has not yet changed, except in cases where each
    #    request, even rejected ones, must be considered. Before the
    #    heavy-duty checks, other work on the request can be performed
    #    simply by holding the request object.

    # 4. Real pre-trade and risk control.
    execute_result = request.execute()

    # Optional shortcut for the same two-stage flow:
    # execute_result = engine.execute_pre_trade(order=order)

    if not execute_result:
        messages = ", ".join(
            f"{reject.policy} [{reject.code}]: {reject.reason}: {reject.details}"
            for reject in execute_result.rejects
        )
        raise RuntimeError(messages)

    reservation = execute_result.reservation

    # 5. Commit on successful submission and roll back on failure.
    if execute_result.reviews:
        # Leave unsent. On approval, rerun with OrderReview(confirmed=True).
        # Add already_held=True only if Spot Funds kept its own hold in the
        # committed review.
        reservation.commit()
    else:
        try:
            send_order_to_venue(order)
        except Exception:
            reservation.rollback()
            raise

        reservation.commit()

        # 6. The order goes to the venue and returns with an execution report.
        report = openpit.ExecutionReport(
            operation=openpit.ExecutionReportOperation(
                instrument=openpit.Instrument("AAPL", "USD"),
                account_id=openpit.param.AccountId.from_int(99224416),
                side=openpit.param.Side.BUY,
            ),
            financial_impact=openpit.FinancialImpact(
                pnl=openpit.param.Pnl("-50"),
                fee=openpit.param.Fee("3.4"),
            ),
        )

        result = engine.apply_execution_report(report=report)
        for outcome in result.account_pnls:
            print(f"account P&L outcome for {outcome.account_id}")
        for outcome in result.account_adjustments:
            print(f"account adjustment from group {outcome.policy_group_id}")

        # 7. An execution report can block new orders.
        assert not result.account_blocks


class BlockedAccountPolicy(openpit.pretrade.Policy):
    @property
    def name(self) -> str:
        return "BlockedAccountPolicy"

    def check_pre_trade_start(
        self,
        ctx: openpit.pretrade.Context,
        order: openpit.Order,
    ) -> tuple[openpit.pretrade.PolicyReject, ...]:
        del ctx
        assert order.operation is not None
        if order.operation.account_id == openpit.param.AccountId.from_int(1):
            return (
                openpit.pretrade.PolicyReject(
                    code=openpit.pretrade.RejectCode.ACCOUNT_BLOCKED,
                    reason="account is blocked",
                    details="account 1 cannot send new orders",
                    scope=openpit.pretrade.RejectScope.ACCOUNT,
                ),
            )
        return ()


class DocsNotionalCapPolicy(openpit.pretrade.Policy):
    def __init__(self, max_notional: openpit.param.Volume) -> None:
        self._max_notional = max_notional

    @property
    def name(self) -> str:
        return "NotionalCapPolicy"

    def perform_pre_trade_check(
        self,
        ctx: openpit.pretrade.Context,
        order: openpit.Order,
    ) -> openpit.pretrade.PolicyPreTradeResult:
        del ctx
        assert order.operation is not None
        amount = order.operation.trade_amount
        if amount.is_volume:
            requested = amount.as_volume
        else:
            assert order.operation.price is not None
            requested = order.operation.price.calculate_volume(amount.as_quantity)

        if requested > self._max_notional:
            return openpit.pretrade.PolicyPreTradeResult.reject(
                rejects=[
                    openpit.pretrade.PolicyReject(
                        code=openpit.pretrade.RejectCode.RISK_LIMIT_EXCEEDED,
                        reason="notional cap exceeded",
                        details=f"requested {requested}, max {self._max_notional}",
                        scope=openpit.pretrade.RejectScope.ORDER,
                    )
                ]
            )
        return openpit.pretrade.PolicyPreTradeResult.accept()


class MyMainStagePolicy(openpit.pretrade.Policy):
    @property
    def name(self) -> str:
        return "MyMainStagePolicy"

    def perform_pre_trade_check(
        self,
        ctx: openpit.pretrade.Context,
        order: openpit.Order,
    ) -> openpit.pretrade.PolicyPreTradeResult:
        del ctx, order
        return openpit.pretrade.PolicyPreTradeResult.accept()


class MyAdjustmentCheck(openpit.pretrade.Policy):
    @property
    def name(self) -> str:
        return "MyAdjustmentCheck"

    def apply_account_adjustment(
        self,
        ctx: openpit.AccountAdjustmentContext,
        account_id: openpit.param.AccountId,
        adjustment: openpit.AccountAdjustment,
    ) -> None:
        del ctx, account_id, adjustment


@pytest.mark.integration
def test_docs_guides_policies_start_stage_policy() -> None:
    # Source: bindings/python/docs/guides/policies.md - start-stage checks
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(policy=BlockedAccountPolicy())
        .build()
    )

    allowed = engine.start_pre_trade(order=_aapl_usd_order())
    assert allowed.ok

    blocked = engine.start_pre_trade(
        order=_aapl_usd_order(
            account_id=openpit.param.AccountId.from_int(1),
        )
    )
    assert not blocked.ok
    assert blocked.rejects[0].code == openpit.pretrade.RejectCode.ACCOUNT_BLOCKED


@pytest.mark.integration
def test_docs_guides_policies_main_stage_policy() -> None:
    # Source: bindings/python/docs/guides/policies.md - main-stage checks
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(
            policy=DocsNotionalCapPolicy(
                max_notional=openpit.param.Volume("1000"),
            )
        )
        .build()
    )

    accepted = engine.execute_pre_trade(
        order=_aapl_usd_order(quantity="10", price="25")
    )
    assert accepted.ok
    accepted.reservation.commit()

    rejected = engine.execute_pre_trade(
        order=_aapl_usd_order(quantity="100", price="25")
    )
    assert not rejected.ok
    assert rejected.rejects[0].code == openpit.pretrade.RejectCode.RISK_LIMIT_EXCEEDED


@pytest.mark.integration
def test_docs_guides_engine_build_engine() -> None:
    # Source: bindings/python/docs/guides/engine.md - Build an engine
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(openpit.pretrade.policies.build_order_validation())
        .pre_trade(policy=MyMainStagePolicy())
        .pre_trade(policy=MyAdjustmentCheck())
        .build()
    )

    assert engine is not None


@pytest.mark.integration
def test_docs_guides_engine_explicit_two_stage_flow() -> None:
    # Source: bindings/python/docs/guides/engine.md - Run the explicit two-stage
    # flow
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(openpit.pretrade.policies.build_order_validation())
        .build()
    )
    order = _aapl_usd_order()

    start_result = engine.start_pre_trade(order=order)
    if not start_result:
        messages = ", ".join(
            f"{reject.policy} [{reject.code}]: {reject.reason}"
            for reject in start_result.rejects
        )
        raise RuntimeError(messages)
    else:
        execute_result = start_result.request.execute()

    assert execute_result.ok
    execute_result.reservation.commit()


@pytest.mark.integration
def test_docs_guides_engine_shortcut_flow() -> None:
    # Source: bindings/python/docs/guides/engine.md - Run the shortcut flow
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(openpit.pretrade.policies.build_order_validation())
        .build()
    )
    order = _aapl_usd_order()

    execute_result = engine.execute_pre_trade(order=order)

    assert execute_result.ok
    execute_result.reservation.commit()


@pytest.mark.integration
def test_docs_guides_engine_finalize_reservations() -> None:
    # Source: bindings/python/docs/guides/engine.md - Finalize reservations
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(openpit.pretrade.policies.build_order_validation())
        .build()
    )
    order = _aapl_usd_order()
    execute_result = engine.execute_pre_trade(order=order)

    def send_order(order: openpit.Order) -> None:
        _ = order

    if execute_result.reviews:
        # Leave unsent. On approval, rerun with OrderReview(confirmed=True).
        # Add already_held=True only if Spot Funds kept its own hold in the
        # committed review.
        execute_result.reservation.commit()
    elif execute_result.ok:
        reservation = execute_result.reservation
        try:
            send_order(order)
        except Exception:
            reservation.rollback()
            raise
        else:
            reservation.commit()

    assert execute_result.ok


@pytest.mark.integration
def test_docs_guides_engine_apply_post_trade_reports() -> None:
    # Source: bindings/python/docs/guides/engine.md - Apply post-trade reports
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(openpit.pretrade.policies.build_order_validation())
        .build()
    )
    report = _aapl_usd_report()

    post_trade = engine.apply_execution_report(report=report)
    if post_trade.account_blocks:
        print("halt new orders until the blocked state is cleared")

    assert not post_trade.account_blocks


@pytest.mark.integration
@pytest.mark.parametrize(
    "page",
    [
        "index.md",
        "quickstart.md",
        "examples/index.md",
        "guides/account-adjustments.md",
        "guides/domain-types.md",
        "guides/errors.md",
        "guides/policies.md",
    ],
)
def test_standalone_python_documentation(page: str) -> None:
    """Run each self-contained source example in a fresh namespace."""
    source = Path(__file__).resolve().parents[2] / "docs" / page
    text = source.read_text(encoding="utf-8")
    blocks = list(re.finditer(r"^`{3}python\n(.*?)^`{3}", text, re.M | re.S))
    assert blocks, page
    for block in blocks:
        line = text.count("\n", 0, block.start(1))
        code = compile("\n" * line + block[1], str(source), "exec")
        exec(code, {})
