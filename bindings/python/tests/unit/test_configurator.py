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
from unittest.mock import ANY

import conftest
import openpit
import pytest


def _rate_limit(max_orders: int) -> openpit.pretrade.policies.RateLimit:
    return openpit.pretrade.policies.RateLimit(
        max_orders=max_orders,
        window=datetime.timedelta(minutes=1),
    )


def _order_size_limit(
    max_quantity: str,
) -> openpit.pretrade.policies.OrderSizeLimit:
    return openpit.pretrade.policies.OrderSizeLimit(
        max_quantity=openpit.param.Quantity(max_quantity),
        max_notional=openpit.param.Volume("1000000"),
    )


def _market_data() -> tuple[
    openpit.marketdata.MarketDataService,
    openpit.marketdata.InstrumentId,
]:
    service = (
        openpit.Engine.builder()
        .full_sync()
        .market_data(openpit.marketdata.QuoteTtl.infinite())
        .build()
    )
    instrument_id = service.register(openpit.Instrument("AAPL", "USD"))
    service.push(
        instrument_id,
        openpit.marketdata.Quote(mark="100"),
        datetime.timedelta(),
    )
    return service, instrument_id


def _spot_funds_fee_fill_report(
    account_id: openpit.param.AccountId,
    fee: str,
) -> openpit.ExecutionReport:
    price = openpit.param.Price("100")
    return openpit.ExecutionReport(
        operation=openpit.ExecutionReportOperation(
            instrument=openpit.Instrument("AAPL", "USD"),
            side=openpit.param.Side.BUY,
            account_id=account_id,
        ),
        fill=openpit.ExecutionReportFillDetails(
            last_trade=openpit.param.Trade(
                price=price,
                quantity=openpit.param.Quantity("1"),
            ),
            fee=openpit.param.MonetaryAmount(
                amount=openpit.param.Fee(fee),
                currency="USD",
            ),
            reserved_amount_before=openpit.param.TradeAmount.quantity(1),
            lock=openpit.pretrade.Lock(
                entries=[(openpit.pretrade.DEFAULT_POLICY_GROUP_ID, price)],
            ),
            is_final=True,
        ),
    )


def _force_spot_funds_position_pnl(
    engine: openpit.Engine,
    account_id: openpit.param.AccountId,
) -> None:
    adjustment = openpit.AccountAdjustment(
        operation=openpit.AccountAdjustmentBalanceOperation(
            asset=openpit.param.Asset("AAPL"),
            average_entry_price=openpit.param.Price("100"),
            realized_pnl=openpit.param.Pnl("0"),
        ),
    )
    result = engine.apply_account_adjustment(
        account_id=account_id,
        adjustments=[adjustment],
    )
    assert result.ok


@pytest.mark.unit
def test_rate_limit_configuration_uses_named_entities() -> None:
    policies = openpit.pretrade.policies
    account_id = openpit.param.AccountId.from_int(99224416)
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_rate_limit().broker_barriers(
                policies.RateLimitBrokerBarrier(limit=_rate_limit(1))
            )
        )
        .build()
    )

    first = engine.start_pre_trade(order=conftest.make_order())
    assert first.ok

    engine.configure().rate_limit(
        policies.RateLimitBuilder.NAME,
        broker_barriers=[policies.RateLimitBrokerBarrier(limit=_rate_limit(2))],
        asset_barriers=[
            policies.RateLimitAssetBarrier(
                limit=_rate_limit(10),
                settlement_asset=openpit.param.Asset("USD"),
            )
        ],
        account_barriers=[
            policies.RateLimitAccountBarrier(
                limit=_rate_limit(10),
                account_id=account_id,
            )
        ],
        account_asset_barriers=[
            policies.RateLimitAccountAssetBarrier(
                limit=_rate_limit(10),
                account_id=account_id,
                settlement_asset=openpit.param.Asset("USD"),
            )
        ],
    )

    second = engine.start_pre_trade(order=conftest.make_order())
    assert second.ok
    third = engine.start_pre_trade(order=conftest.make_order())
    assert not third.ok
    assert third.rejects[0].code == openpit.pretrade.RejectCode.RATE_LIMIT_EXCEEDED


@pytest.mark.unit
def test_order_size_configuration_uses_named_entities() -> None:
    policies = openpit.pretrade.policies
    account_id = openpit.param.AccountId.from_int(99224416)
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_order_size_limit().broker_barrier(
                policies.OrderSizeBrokerBarrier(
                    limit=_order_size_limit("100"),
                )
            )
        )
        .build()
    )

    engine.configure().order_size_limit(
        policies.OrderSizeLimitBuilder.NAME,
        broker=policies.OrderSizeBrokerBarrier(
            limit=_order_size_limit("1"),
        ),
        asset_barriers=[
            policies.OrderSizeAssetBarrier(
                limit=_order_size_limit("10"),
                asset=openpit.param.Asset("AAPL"),
            )
        ],
        account_asset_barriers=[
            policies.OrderSizeAccountAssetBarrier(
                limit=_order_size_limit("10"),
                account_id=account_id,
                asset=openpit.param.Asset("AAPL"),
            )
        ],
    )

    result = engine.start_pre_trade(
        order=conftest.make_order(
            trade_amount=openpit.param.TradeAmount.quantity("2"),
        )
    )
    assert not result.ok
    assert result.rejects[0].code == openpit.pretrade.RejectCode.ORDER_QTY_EXCEEDS_LIMIT


@pytest.mark.unit
def test_order_size_configuration_preserves_optional_notional_cap() -> None:
    policies = openpit.pretrade.policies
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_order_size_limit().broker_barrier(
                policies.OrderSizeBrokerBarrier(
                    limit=policies.OrderSizeLimit(
                        max_quantity=openpit.param.Quantity("100")
                    )
                )
            )
        )
        .build()
    )

    engine.configure().order_size_limit(
        policies.OrderSizeLimitBuilder.NAME,
        broker=policies.OrderSizeBrokerBarrier(
            limit=policies.OrderSizeLimit(max_notional=openpit.param.Volume("1000"))
        ),
    )

    boundary = engine.start_pre_trade(
        order=conftest.make_order(
            trade_amount=openpit.param.TradeAmount.quantity("10"),
            price=openpit.param.Price("100"),
        )
    )
    assert boundary.ok
    boundary.request.execute().reservation.rollback()

    above = engine.start_pre_trade(
        order=conftest.make_order(
            trade_amount=openpit.param.TradeAmount.quantity("11"),
            price=openpit.param.Price("100"),
        )
    )
    assert not above.ok
    assert len(above.rejects) == 1
    assert (
        above.rejects[0].code
        == openpit.pretrade.RejectCode.ORDER_NOTIONAL_EXCEEDS_LIMIT
    )

    engine.configure().order_size_limit(
        policies.OrderSizeLimitBuilder.NAME,
        broker=policies.OrderSizeBrokerBarrier(
            limit=policies.OrderSizeLimit(max_notional=openpit.param.Volume("0"))
        ),
    )
    zero = engine.start_pre_trade(order=conftest.make_order())
    assert not zero.ok
    assert len(zero.rejects) == 1
    assert (
        zero.rejects[0].code == openpit.pretrade.RejectCode.ORDER_NOTIONAL_EXCEEDS_LIMIT
    )


@pytest.mark.unit
def test_order_size_configuration_reports_core_validation_errors() -> None:
    policies = openpit.pretrade.policies
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_order_size_limit().broker_barrier(
                policies.OrderSizeBrokerBarrier(
                    limit=policies.OrderSizeLimit(
                        max_quantity=openpit.param.Quantity("100")
                    )
                )
            )
        )
        .build()
    )

    capless = policies.OrderSizeLimit()
    with pytest.raises(
        openpit.PolicyConfigureError,
        match=(
            "^policy OrderSizeLimitPolicy rejected the update: at least one "
            "of max_quantity or max_notional must be configured$"
        ),
    ) as caught:
        engine.configure().order_size_limit(
            policies.OrderSizeLimitBuilder.NAME,
            broker=policies.OrderSizeBrokerBarrier(limit=capless),
        )
    assert caught.value.kind == openpit.ConfigureErrorKind.VALIDATION

    aapl = openpit.param.Asset("AAPL")
    limit = policies.OrderSizeLimit(max_quantity=openpit.param.Quantity("10"))
    with pytest.raises(
        openpit.PolicyConfigureError,
        match=(
            "^policy OrderSizeLimitPolicy rejected the update: duplicate "
            "asset barrier for asset AAPL$"
        ),
    ) as caught:
        engine.configure().order_size_limit(
            policies.OrderSizeLimitBuilder.NAME,
            asset_barriers=[
                policies.OrderSizeAssetBarrier(limit=limit, asset=aapl),
                policies.OrderSizeAssetBarrier(limit=limit, asset=aapl),
            ],
        )
    assert caught.value.kind == openpit.ConfigureErrorKind.VALIDATION


@pytest.mark.unit
def test_empty_policy_lifecycle_rate_limit() -> None:
    policies = openpit.pretrade.policies
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(policies.build_rate_limit().asset_barriers())
        .build()
    )
    configure = engine.configure()
    name = policies.RateLimitBuilder.NAME
    assert engine.start_pre_trade(order=conftest.make_order()).ok

    account_id = openpit.param.AccountId.from_int(99224418)
    account_asset_id = openpit.param.AccountId.from_int(99224419)
    axes = [
        (
            lambda count: {
                "broker_barriers": [
                    policies.RateLimitBrokerBarrier(limit=_rate_limit(count))
                ]
            },
            {"broker_barriers": []},
            conftest.make_order(),
            False,
        ),
        (
            lambda count: {
                "asset_barriers": [
                    policies.RateLimitAssetBarrier(
                        limit=_rate_limit(count),
                        settlement_asset=openpit.param.Asset("EUR"),
                    )
                ]
            },
            {"asset_barriers": []},
            conftest.make_order(instrument=openpit.Instrument("AAPL", "EUR")),
            False,
        ),
        (
            lambda count: {
                "account_barriers": [
                    policies.RateLimitAccountBarrier(
                        limit=_rate_limit(count), account_id=account_id
                    )
                ]
            },
            {"account_barriers": []},
            conftest.make_order(account_id=account_id),
            True,
        ),
        (
            lambda count: {
                "account_asset_barriers": [
                    policies.RateLimitAccountAssetBarrier(
                        limit=_rate_limit(count),
                        account_id=account_asset_id,
                        settlement_asset=openpit.param.Asset("JPY"),
                    )
                ]
            },
            {"account_asset_barriers": []},
            conftest.make_order(
                account_id=account_asset_id,
                instrument=openpit.Instrument("AAPL", "JPY"),
            ),
            True,
        ),
    ]
    for update, clear, order, resumes in axes:
        configure.rate_limit(name, **update(1))
        assert engine.start_pre_trade(order=order).ok
        rejected = engine.start_pre_trade(order=order)
        assert not rejected.ok
        assert (
            rejected.rejects[0].code == openpit.pretrade.RejectCode.RATE_LIMIT_EXCEEDED
        )

        configure.rate_limit(
            name,
            broker_barriers=None,
            asset_barriers=None,
            account_barriers=None,
            account_asset_barriers=None,
        )
        unchanged = engine.start_pre_trade(order=order)
        assert not unchanged.ok
        assert (
            unchanged.rejects[0].code == openpit.pretrade.RejectCode.RATE_LIMIT_EXCEEDED
        )

        configure.rate_limit(name, **clear)
        for _ in range(2):
            assert engine.start_pre_trade(order=order).ok

        # Account logs retain the accepted order and both rejected orders.
        configure.rate_limit(name, **update(4 if resumes else 1))
        assert engine.start_pre_trade(order=order).ok
        reactivated = engine.start_pre_trade(order=order)
        assert not reactivated.ok
        assert (
            reactivated.rejects[0].code
            == openpit.pretrade.RejectCode.RATE_LIMIT_EXCEEDED
        )
        configure.rate_limit(name, **clear)
        assert engine.start_pre_trade(order=order).ok

    configure.rate_limit(
        name, broker_barriers=[policies.RateLimitBrokerBarrier(limit=_rate_limit(1))]
    )
    assert engine.start_pre_trade(order=conftest.make_order()).ok
    reactivated = engine.start_pre_trade(order=conftest.make_order())
    assert not reactivated.ok
    assert (
        reactivated.rejects[0].code == openpit.pretrade.RejectCode.RATE_LIMIT_EXCEEDED
    )
    configure.rate_limit(name, broker_barriers=[])
    assert engine.start_pre_trade(order=conftest.make_order()).ok


@pytest.mark.unit
def test_review_rule_configure_lifecycle() -> None:
    policies = openpit.pretrade.policies
    account = openpit.param.AccountId.from_int(1001)
    outside = openpit.param.AccountId.from_int(1002)
    group = openpit.param.AccountGroupId.from_int(7)
    aapl = openpit.Instrument("AAPL", "USD")
    msft = openpit.Instrument("MSFT", "USD")
    group_rule = policies.ReviewRule(account_group_id=group)
    account_rule = policies.ReviewRule(account_id=account, instruments=[aapl])
    global_rule = policies.ReviewRule(instruments=[aapl])
    name = policies.ReviewRuleBuilder.NAME
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(policies.build_rate_limit().account_barriers())
        .builtin(policies.build_review_rule().account_rules())
        .build()
    )
    engine.accounts().register_group([account], group)
    configure = engine.configure()

    def check(
        account_id: openpit.param.AccountId,
        instrument: openpit.Instrument,
        rejected: bool,
    ) -> None:
        report = engine.execute_pre_trade_dry_run(
            conftest.make_order(account_id=account_id, instrument=instrument)
        )
        expected = (
            [openpit.pretrade.RejectCode.COMPLIANCE_RESTRICTION] if rejected else []
        )
        assert [reject.code for reject in report.rejects or []] == expected
        assert not report.reviews

    check(account, aapl, False)
    configure.review_rule(name, account_group_rules=[group_rule])
    check(account, msft, True)
    check(outside, msft, False)
    configure.review_rule(name, global_rule=global_rule, account_group_rules=None)
    configure.review_rule(name, account_rules=[account_rule])
    check(account, msft, True)
    check(outside, aapl, True)
    check(outside, msft, False)

    for options, message in [
        (
            {"global_rule": policies.ReviewRule(instruments=[])},
            "an exact instrument list must not be empty",
        ),
        (
            {"global_rule": policies.ReviewRule(instruments=[aapl, aapl])},
            "duplicate review rule instrument AAPL/USD",
        ),
        (
            {
                "clear_global_rule": True,
                "account_group_rules": [group_rule, group_rule],
            },
            "duplicate account group review rule",
        ),
        (
            {
                "clear_global_rule": True,
                "account_group_rules": [],
                "account_rules": [account_rule, account_rule],
            },
            "duplicate account review rule",
        ),
    ]:
        with pytest.raises(openpit.PolicyConfigureError, match=message) as caught:
            configure.review_rule(name, **options)
        assert caught.value.kind == openpit.ConfigureErrorKind.VALIDATION
        check(account, msft, True)
        check(outside, aapl, True)
        check(outside, msft, False)

    for options, message in [
        (
            {"global_rule": global_rule, "clear_global_rule": True},
            "global_rule and clear_global_rule cannot both be provided",
        ),
        ({"global_rule": account_rule}, "global level"),
        (
            {"clear_global_rule": True, "account_group_rules": [account_rule]},
            "account group level",
        ),
        (
            {
                "clear_global_rule": True,
                "account_group_rules": [],
                "account_rules": [group_rule],
            },
            "account level",
        ),
        (
            {
                "clear_global_rule": True,
                "account_rules": [
                    policies.ReviewRule(account_id=account, account_group_id=group)
                ],
            },
            "account level",
        ),
    ]:
        with pytest.raises(ValueError, match=message):
            configure.review_rule(name, **options)
        check(account, msft, True)
        check(outside, aapl, True)

    configure.review_rule(name, clear_global_rule=True, account_group_rules=[])
    check(account, aapl, True)
    check(account, msft, False)
    check(outside, aapl, False)
    configure.review_rule(name, global_rule=None, account_rules=None)
    check(account, aapl, True)
    configure.review_rule(name, account_rules=[])
    check(account, aapl, False)

    for other, kind in [
        ("missing", openpit.ConfigureErrorKind.UNKNOWN),
        (policies.RateLimitBuilder.NAME, openpit.ConfigureErrorKind.TYPE_MISMATCH),
    ]:
        with pytest.raises(openpit.PolicyConfigureError) as caught:
            configure.review_rule(other, global_rule=global_rule)
        assert caught.value.kind == kind
    check(outside, aapl, False)


@pytest.mark.unit
def test_empty_policy_lifecycle_order_size_limit() -> None:
    policies = openpit.pretrade.policies
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(policies.build_order_size_limit().asset_barriers())
        .build()
    )
    configure = engine.configure()
    name = policies.OrderSizeLimitBuilder.NAME
    assert engine.start_pre_trade(order=conftest.make_order()).ok

    account_id = openpit.param.AccountId.from_int(99224420)
    axes = [
        (
            {"broker": policies.OrderSizeBrokerBarrier(limit=_order_size_limit("1"))},
            {"clear_broker": True},
            conftest.make_order(trade_amount=openpit.param.TradeAmount.quantity("2")),
        ),
        (
            {
                "asset_barriers": [
                    policies.OrderSizeAssetBarrier(
                        limit=_order_size_limit("1"), asset=openpit.param.Asset("MSFT")
                    )
                ]
            },
            {"asset_barriers": []},
            conftest.make_order(
                instrument=openpit.Instrument("MSFT", "EUR"),
                trade_amount=openpit.param.TradeAmount.quantity("2"),
            ),
        ),
        (
            {
                "account_asset_barriers": [
                    policies.OrderSizeAccountAssetBarrier(
                        limit=_order_size_limit("1"),
                        account_id=account_id,
                        asset=openpit.param.Asset("NVDA"),
                    )
                ]
            },
            {"account_asset_barriers": []},
            conftest.make_order(
                account_id=account_id,
                instrument=openpit.Instrument("NVDA", "JPY"),
                trade_amount=openpit.param.TradeAmount.quantity("2"),
            ),
        ),
    ]
    for update, clear, order in axes:
        configure.order_size_limit(name, **update)
        rejected = engine.start_pre_trade(order=order)
        assert not rejected.ok
        assert (
            rejected.rejects[0].code
            == openpit.pretrade.RejectCode.ORDER_QTY_EXCEEDS_LIMIT
        )

        configure.order_size_limit(
            name, broker=None, asset_barriers=None, account_asset_barriers=None
        )
        unchanged = engine.start_pre_trade(order=order)
        assert not unchanged.ok
        assert (
            unchanged.rejects[0].code
            == openpit.pretrade.RejectCode.ORDER_QTY_EXCEEDS_LIMIT
        )

        configure.order_size_limit(name, **clear)
        for _ in range(2):
            assert engine.start_pre_trade(order=order).ok

    order = conftest.make_order(trade_amount=openpit.param.TradeAmount.quantity("2"))
    configure.order_size_limit(
        name, broker=policies.OrderSizeBrokerBarrier(limit=_order_size_limit("1"))
    )
    reactivated = engine.start_pre_trade(order=order)
    assert not reactivated.ok
    assert (
        reactivated.rejects[0].code
        == openpit.pretrade.RejectCode.ORDER_QTY_EXCEEDS_LIMIT
    )
    configure.order_size_limit(name, clear_broker=True)
    assert engine.start_pre_trade(order=order).ok


@pytest.mark.unit
def test_rate_limit_configuration_can_clear_broker_barrier() -> None:
    policies = openpit.pretrade.policies
    account_id = openpit.param.AccountId.from_int(99224416)
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_rate_limit()
            .broker_barriers(policies.RateLimitBrokerBarrier(limit=_rate_limit(1)))
            .account_barriers(
                policies.RateLimitAccountBarrier(
                    limit=_rate_limit(10),
                    account_id=account_id,
                )
            )
        )
        .build()
    )

    assert engine.start_pre_trade(order=conftest.make_order()).ok
    blocked = engine.start_pre_trade(order=conftest.make_order())
    assert not blocked.ok
    assert blocked.rejects[0].reason == "rate limit exceeded: broker barrier"

    engine.configure().rate_limit(
        policies.RateLimitBuilder.NAME,
        broker_barriers=[],
    )

    assert engine.start_pre_trade(order=conftest.make_order()).ok


@pytest.mark.unit
@pytest.mark.parametrize(
    "mode",
    [
        openpit.pretrade.RuleMode.REVIEW_WITH_HOLD,
        openpit.pretrade.RuleMode.REVIEW_WITHOUT_HOLD,
    ],
)
def test_rate_limit_broker_patch_preserves_review_counter(
    mode: openpit.pretrade.RuleMode,
) -> None:
    policies = openpit.pretrade.policies
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_rate_limit().broker_barriers(
                policies.RateLimitBrokerBarrier(limit=_rate_limit(3), mode=mode)
            )
        )
        .build()
    )
    order = conftest.make_order()
    for _ in range(2):
        before = engine.start_pre_trade(order=order)
        assert before.ok
        assert before.reviews == []
    engine.configure().rate_limit(
        policies.RateLimitBuilder.NAME,
        broker_barriers=[
            policies.RateLimitBrokerBarrier(limit=_rate_limit(4), mode=mode)
        ],
    )
    for _ in range(2):
        within_limit = engine.start_pre_trade(order=order)
        assert within_limit.ok
        assert within_limit.reviews == []
    exceeded = engine.start_pre_trade(order=order)
    assert exceeded.ok
    assert len(exceeded.reviews) == 1
    assert exceeded.reviews[0].mode == mode
    assert exceeded.reviews[0].code == openpit.pretrade.RejectCode.RATE_LIMIT_EXCEEDED


@pytest.mark.unit
def test_rate_limit_broker_patch_preserves_or_clears_every_mode() -> None:
    policies = openpit.pretrade.policies
    barriers = [
        policies.RateLimitBrokerBarrier(limit=_rate_limit(2)),
        policies.RateLimitBrokerBarrier(
            limit=_rate_limit(0),
            mode=openpit.pretrade.RuleMode.REVIEW_WITHOUT_HOLD,
        ),
    ]
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(policies.build_rate_limit().broker_barriers(*barriers))
        .build()
    )
    configure = engine.configure()
    name = policies.RateLimitBuilder.NAME
    configure.rate_limit(name)
    first = engine.start_pre_trade(order=conftest.make_order())
    assert first.ok
    assert len(first.reviews) == 1
    configure.rate_limit(name, broker_barriers=None)
    second = engine.start_pre_trade(order=conftest.make_order())
    assert second.ok
    assert len(second.reviews) == 1
    assert not engine.start_pre_trade(order=conftest.make_order()).ok
    configure.rate_limit(name, broker_barriers=[barriers[1]])
    replaced = engine.start_pre_trade(order=conftest.make_order())
    assert replaced.ok
    assert len(replaced.reviews) == 1
    configure.rate_limit(name, broker_barriers=barriers)
    assert engine.start_pre_trade(order=conftest.make_order()).ok
    assert engine.start_pre_trade(order=conftest.make_order()).ok
    assert not engine.start_pre_trade(order=conftest.make_order()).ok
    configure.rate_limit(name, broker_barriers=[])
    cleared = engine.start_pre_trade(order=conftest.make_order())
    assert cleared.ok
    assert cleared.reviews == []


@pytest.mark.unit
def test_rate_limit_negative_window_at_configure_raises_value_error() -> None:
    policies = openpit.pretrade.policies
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_rate_limit().broker_barriers(
                policies.RateLimitBrokerBarrier(limit=_rate_limit(1))
            )
        )
        .build()
    )
    barrier = policies.RateLimitBrokerBarrier(
        limit=policies.RateLimit(1, datetime.timedelta(seconds=-1))
    )
    with pytest.raises(ValueError, match="^RateLimit.window must not be negative$"):
        engine.configure().rate_limit(
            policies.RateLimitBuilder.NAME, broker_barriers=[barrier]
        )


@pytest.mark.unit
def test_order_size_configuration_can_clear_broker_barrier() -> None:
    policies = openpit.pretrade.policies
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_order_size_limit()
            .broker_barrier(
                policies.OrderSizeBrokerBarrier(limit=_order_size_limit("1"))
            )
            .asset_barriers(
                policies.OrderSizeAssetBarrier(
                    limit=_order_size_limit("10"),
                    asset=openpit.param.Asset("AAPL"),
                )
            )
        )
        .build()
    )

    oversized = engine.start_pre_trade(
        order=conftest.make_order(
            trade_amount=openpit.param.TradeAmount.quantity("2"),
        )
    )
    assert not oversized.ok
    assert (
        oversized.rejects[0].code == openpit.pretrade.RejectCode.ORDER_QTY_EXCEEDS_LIMIT
    )

    engine.configure().order_size_limit(
        policies.OrderSizeLimitBuilder.NAME,
        clear_broker=True,
    )

    allowed = engine.start_pre_trade(
        order=conftest.make_order(
            trade_amount=openpit.param.TradeAmount.quantity("2"),
        )
    )
    assert allowed.ok


@pytest.mark.unit
def test_spot_funds_pnl_bounds_builder_and_configurator_use_named_entities() -> None:
    policies = openpit.pretrade.policies
    account_id = openpit.param.AccountId.from_int(99224416)
    account_group_id = openpit.param.AccountGroupId.from_int(7)
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_spot_funds_pnl_bounds_killswitch().account_barriers(
                policies.SpotFundsPnlBoundsAccountBarrier(
                    barrier=policies.SpotFundsPnlBoundsBarrier(
                        currency=openpit.param.Asset("USD"),
                        lower_bound=openpit.param.Pnl("-10"),
                        upper_bound=openpit.param.Pnl("10"),
                    ),
                    account_id=account_id,
                )
            )
        )
        .build()
    )

    engine.configure().spot_funds_pnl_bounds_killswitch(
        policies.SpotFundsPnlBoundsKillswitchBuilder.NAME,
        global_barriers=[
            policies.SpotFundsPnlBoundsBarrier(
                currency=openpit.param.Asset("USD"),
                lower_bound=openpit.param.Pnl("-100"),
            )
        ],
        account_group_barriers=[
            policies.SpotFundsPnlBoundsAccountGroupBarrier(
                barrier=policies.SpotFundsPnlBoundsBarrier(
                    currency=openpit.param.Asset("USD"),
                    upper_bound=openpit.param.Pnl("100"),
                ),
                account_group_id=account_group_id,
            )
        ],
        account_barriers=[
            policies.SpotFundsPnlBoundsAccountBarrier(
                barrier=policies.SpotFundsPnlBoundsBarrier(
                    currency=openpit.param.Asset("USD"),
                    lower_bound=openpit.param.Pnl("-20"),
                    upper_bound=openpit.param.Pnl("20"),
                ),
                account_id=account_id,
            )
        ],
    )
    engine.configure().set_spot_funds_account_pnl(
        policies.SpotFundsPnlBoundsKillswitchBuilder.NAME,
        account=account_id,
        state=openpit.param.Pnl("2.5"),
    )


@pytest.mark.unit
def test_spot_funds_pnl_barrier_ignores_non_matching_currency() -> None:
    policies = openpit.pretrade.policies
    account_id = openpit.param.AccountId.from_int(83019)
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_spot_funds_pnl_bounds_killswitch().global_barriers(
                policies.SpotFundsPnlBoundsBarrier(
                    currency=openpit.param.Asset("EUR"),
                    lower_bound=openpit.param.Pnl("-100"),
                )
            )
        )
        .build()
    )
    engine.accounts().set_currency(account_id, openpit.param.Asset("USD"))

    result = engine.configure().set_spot_funds_account_pnl(
        policies.SpotFundsPnlBoundsKillswitchBuilder.NAME,
        account=account_id,
        state=openpit.param.Pnl("-150"),
    )

    assert not result.account_blocks


@pytest.mark.unit
def test_spot_funds_account_pnl_barrier_rejects_non_matching_currency() -> None:
    policies = openpit.pretrade.policies
    account_id = openpit.param.AccountId.from_int(83022)
    usd = openpit.param.Asset("USD")
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_spot_funds_pnl_bounds_killswitch().account_barriers(
                policies.SpotFundsPnlBoundsAccountBarrier(
                    barrier=policies.SpotFundsPnlBoundsBarrier(
                        currency=openpit.param.Asset("EUR"),
                        lower_bound=openpit.param.Pnl("-100"),
                    ),
                    account_id=account_id,
                )
            )
        )
        .build()
    )
    engine.accounts().set_currency(account_id, usd)

    result = engine.configure().set_spot_funds_account_pnl(
        policies.SpotFundsPnlBoundsKillswitchBuilder.NAME,
        account=account_id,
        state=openpit.param.Pnl("0"),
    )

    assert len(result.account_blocks) == 1
    block = result.account_blocks[0]
    assert block.code == openpit.pretrade.RejectCode.PNL_KILL_SWITCH_TRIGGERED
    assert block.reason == "pnl barrier currency mismatch"

    blocked = engine.start_pre_trade(order=conftest.make_order(account_id=account_id))
    assert not blocked.ok
    assert len(blocked.rejects) == 1
    assert (
        blocked.rejects[0].code == openpit.pretrade.RejectCode.PNL_KILL_SWITCH_TRIGGERED
    )
    assert blocked.rejects[0].reason == "pnl barrier currency mismatch"


@pytest.mark.unit
def test_spot_funds_pnl_barrier_applies_matching_currency() -> None:
    policies = openpit.pretrade.policies
    account_id = openpit.param.AccountId.from_int(83020)
    usd = openpit.param.Asset("USD")
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_spot_funds_pnl_bounds_killswitch().global_barriers(
                policies.SpotFundsPnlBoundsBarrier(
                    currency=usd,
                    lower_bound=openpit.param.Pnl("-100"),
                )
            )
        )
        .build()
    )
    engine.accounts().set_currency(account_id, usd)

    result = engine.configure().set_spot_funds_account_pnl(
        policies.SpotFundsPnlBoundsKillswitchBuilder.NAME,
        account=account_id,
        state=openpit.param.Pnl("-150"),
    )

    assert len(result.account_blocks) == 1
    assert (
        result.account_blocks[0].code
        == openpit.pretrade.RejectCode.PNL_KILL_SWITCH_TRIGGERED
    )


@pytest.mark.unit
def test_spot_funds_runtime_pnl_barrier_rechecks_changed_currency() -> None:
    policies = openpit.pretrade.policies
    account_id = openpit.param.AccountId.from_int(83021)
    usd = openpit.param.Asset("USD")
    eur = openpit.param.Asset("EUR")
    engine = (
        openpit.Engine.builder().no_sync().builtin(policies.build_spot_funds()).build()
    )
    engine.accounts().set_currency(account_id, usd)
    engine.configure().set_spot_funds_account_pnl(
        policies.SpotFundsBuilder.NAME,
        account=account_id,
        state=openpit.param.Pnl("-150"),
    )

    mismatched = engine.configure().spot_funds_pnl_bounds_killswitch(
        policies.SpotFundsBuilder.NAME,
        global_barriers=[
            policies.SpotFundsPnlBoundsBarrier(
                currency=eur,
                lower_bound=openpit.param.Pnl("-100"),
            )
        ],
    )
    assert not mismatched.account_blocks

    matching = engine.configure().spot_funds_pnl_bounds_killswitch(
        policies.SpotFundsBuilder.NAME,
        global_barriers=[
            policies.SpotFundsPnlBoundsBarrier(
                currency=usd,
                lower_bound=openpit.param.Pnl("-100"),
            )
        ],
    )
    assert len(matching.account_blocks) == 1
    assert (
        matching.account_blocks[0].block.code
        == openpit.pretrade.RejectCode.PNL_KILL_SWITCH_TRIGGERED
    )


@pytest.mark.unit
def test_group_membership_arms_effective_spot_funds_pnl_barrier() -> None:
    policies = openpit.pretrade.policies
    account_id = openpit.param.AccountId.from_int(83010)
    group_id = openpit.param.AccountGroupId.from_int(84)
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_spot_funds_pnl_bounds_killswitch().account_group_barriers(
                policies.SpotFundsPnlBoundsAccountGroupBarrier(
                    barrier=policies.SpotFundsPnlBoundsBarrier(
                        currency=openpit.param.Asset("USD"),
                        lower_bound=openpit.param.Pnl("1"),
                    ),
                    account_group_id=group_id,
                )
            )
        )
        .build()
    )

    engine.accounts().register_group([account_id], group_id)
    blocked = engine.start_pre_trade(order=conftest.make_order(account_id=account_id))
    assert not blocked.ok
    assert (
        blocked.rejects[0].code == openpit.pretrade.RejectCode.PNL_KILL_SWITCH_TRIGGERED
    )


def test_spot_funds_pnl_axes_can_be_enabled_replaced_and_cleared() -> None:
    policies = openpit.pretrade.policies
    survivor = openpit.param.AccountId.from_int(99224416)
    account_override = openpit.param.AccountId.from_int(99224417)
    cleared = openpit.param.AccountId.from_int(99224418)
    usd = openpit.param.Asset("USD")
    engine = (
        openpit.Engine.builder().no_sync().builtin(policies.build_spot_funds()).build()
    )

    for account_id in (survivor, account_override, cleared):
        engine.accounts().set_currency(account_id, usd)
    engine.apply_account_adjustment(
        account_id=cleared,
        adjustments=[
            openpit.AccountAdjustment(
                operation=openpit.AccountAdjustmentBalanceOperation(asset="USD"),
                amount=openpit.AccountAdjustmentAmount(
                    balance=openpit.param.AdjustmentAmount.absolute(
                        openpit.param.PositionSize("1000")
                    )
                ),
            )
        ],
    )

    # Ordinary Spot Funds has no P&L axis, but a funded order still runs.
    ordinary = engine.execute_pre_trade(order=conftest.make_order(account_id=cleared))
    assert ordinary.ok
    ordinary.reservation.rollback()

    engine.configure().spot_funds_pnl_bounds_killswitch(
        policies.SpotFundsBuilder.NAME,
        global_barriers=[
            policies.SpotFundsPnlBoundsBarrier(
                currency=usd,
                lower_bound=openpit.param.Pnl("-10"),
            )
        ],
    )

    first_survivor_fill = engine.apply_execution_report(
        report=_spot_funds_fee_fill_report(survivor, "9")
    )
    assert not first_survivor_fill.account_blocks

    # Adding an account barrier leaves the global axis and its live P&L intact.
    engine.configure().spot_funds_pnl_bounds_killswitch(
        policies.SpotFundsBuilder.NAME,
        account_barriers=[
            policies.SpotFundsPnlBoundsAccountBarrier(
                barrier=policies.SpotFundsPnlBoundsBarrier(
                    currency=usd,
                    lower_bound=openpit.param.Pnl("-20"),
                ),
                account_id=account_override,
            )
        ],
    )

    survivor_breach = engine.apply_execution_report(
        report=_spot_funds_fee_fill_report(survivor, "2")
    )
    assert survivor_breach.account_blocks
    assert (
        survivor_breach.account_blocks[0].code
        == openpit.pretrade.RejectCode.PNL_KILL_SWITCH_TRIGGERED
    )

    override_fill = engine.apply_execution_report(
        report=_spot_funds_fee_fill_report(account_override, "15")
    )
    assert not override_fill.account_blocks

    # Omitted global barriers remain in place while the account axis is cleared.
    global_rearm = engine.configure().spot_funds_pnl_bounds_killswitch(
        policies.SpotFundsBuilder.NAME,
        account_barriers=[],
    )
    assert global_rearm.account_blocks
    assert (
        global_rearm.account_blocks[0].block.code
        == openpit.pretrade.RejectCode.PNL_KILL_SWITCH_TRIGGERED
    )
    engine.accounts().unblock(account_override)
    override_recheck = engine.apply_execution_report(
        report=_spot_funds_fee_fill_report(account_override, "0.1")
    )
    assert override_recheck.account_blocks
    assert (
        override_recheck.account_blocks[0].code
        == openpit.pretrade.RejectCode.PNL_KILL_SWITCH_TRIGGERED
    )

    engine.configure().spot_funds_pnl_bounds_killswitch(
        policies.SpotFundsBuilder.NAME,
        global_barriers=[],
        account_group_barriers=[],
        account_barriers=[],
    )
    cleared_fill = engine.apply_execution_report(
        report=_spot_funds_fee_fill_report(cleared, "15")
    )
    assert not cleared_fill.account_blocks

    after_clear = engine.execute_pre_trade(
        order=conftest.make_order(account_id=cleared)
    )
    assert after_clear.ok
    after_clear.reservation.rollback()


@pytest.mark.unit
def test_spot_funds_pnl_runtime_global_barriers_rejects_scalar() -> None:
    policies = openpit.pretrade.policies
    engine = (
        openpit.Engine.builder().no_sync().builtin(policies.build_spot_funds()).build()
    )

    with pytest.raises(TypeError, match="Sequence"):
        engine.configure().spot_funds_pnl_bounds_killswitch(
            policies.SpotFundsBuilder.NAME,
            global_barriers=policies.SpotFundsPnlBoundsBarrier(
                currency=openpit.param.Asset("USD"),
                lower_bound=openpit.param.Pnl("-10"),
            ),
        )


@pytest.mark.unit
@pytest.mark.parametrize("target", ["global", "group", "account"])
@pytest.mark.parametrize("mode", list(openpit.pretrade.RuleMode))
def test_spot_pnl_modes_reach_engine(
    target: str, mode: openpit.pretrade.RuleMode
) -> None:
    policies = openpit.pretrade.policies
    account = openpit.param.AccountId.from_int(83030)
    group = openpit.param.AccountGroupId.from_int(83030)
    barrier = policies.SpotFundsPnlBoundsBarrier(
        currency=openpit.param.Asset("USD"),
        lower_bound=openpit.param.Pnl("-10"),
        mode=mode,
    )
    builder = policies.build_spot_funds_pnl_bounds_killswitch()
    if target == "global":
        ready = builder.global_barriers(barrier)
    elif target == "group":
        ready = builder.account_group_barriers(
            policies.SpotFundsPnlBoundsAccountGroupBarrier(barrier, group)
        )
    else:
        ready = builder.account_barriers(
            policies.SpotFundsPnlBoundsAccountBarrier(barrier, account)
        )
    if mode is not openpit.pretrade.RuleMode.REJECT:
        # A second call must append, keeping both modes on the same account.
        ready.global_barriers(
            policies.SpotFundsPnlBoundsBarrier(
                currency=openpit.param.Asset("USD"),
                lower_bound=openpit.param.Pnl("-100"),
            )
        )
    engine = openpit.Engine.builder().no_sync().builtin(ready).build()
    engine.accounts().set_currency(account, openpit.param.Asset("USD"))
    engine.accounts().register_group([account], group)
    configured = engine.configure().set_spot_funds_account_pnl(
        policies.SpotFundsPnlBoundsKillswitchBuilder.NAME,
        account=account,
        state=openpit.param.Pnl("-20"),
    )
    order = conftest.make_order(account_id=account)
    dry_run = engine.execute_pre_trade_dry_run(order=order)
    start = engine.start_pre_trade(order=order)
    result = engine.execute_pre_trade(order=order)
    if mode is openpit.pretrade.RuleMode.REJECT:
        assert len(configured.account_blocks) == 1
        for output in (start, dry_run, result):
            assert not output
            assert output.rejects[0].mode == mode
            assert output.reviews == []
        return

    assert not configured.account_blocks
    for output in (dry_run, result):
        assert output
        assert [mark.mode for mark in output.reviews] == [mode]
        assert (
            output.reviews[0].code
            == openpit.pretrade.RejectCode.PNL_KILL_SWITCH_TRIGGERED
        )
    assert start.ok and start.reviews == []
    assert result.reservation is not None
    assert [mark.mode for mark in result.reservation.reviews] == [mode]
    result.reservation.rollback()
    confirmed = openpit.Order(
        operation=order.operation, review=openpit.OrderReview(confirmed=True)
    )
    confirmed_dry = engine.execute_pre_trade_dry_run(order=confirmed)
    assert confirmed_dry and confirmed_dry.reviews == []
    confirmed_live = engine.execute_pre_trade(order=confirmed)
    assert confirmed_live.ok and confirmed_live.reviews == []
    assert confirmed_live.reservation is not None
    assert confirmed_live.reservation.reviews == []
    confirmed_live.reservation.rollback()
    breached = engine.configure().set_spot_funds_account_pnl(
        policies.SpotFundsPnlBoundsKillswitchBuilder.NAME,
        account=account,
        state=openpit.param.Pnl("-150"),
    )
    assert len(breached.account_blocks) == 1
    assert not engine.start_pre_trade(order=order).ok
    for rejected_order in (order, confirmed):
        engine.accounts().unblock(account)
        dry = engine.execute_pre_trade_dry_run(order=rejected_order)
        assert not dry
        assert [(r.code, r.mode) for r in dry.rejects] == [
            (
                openpit.pretrade.RejectCode.PNL_KILL_SWITCH_TRIGGERED,
                openpit.pretrade.RuleMode.REJECT,
            )
        ]
        assert dry.reviews == []
        live = engine.execute_pre_trade(order=rejected_order)
        assert live.reservation is None
        assert [(r.code, r.mode) for r in live.rejects] == [
            (
                openpit.pretrade.RejectCode.PNL_KILL_SWITCH_TRIGGERED,
                openpit.pretrade.RuleMode.REJECT,
            )
        ]
        rearmed = engine.configure().set_spot_funds_account_pnl(
            policies.SpotFundsPnlBoundsKillswitchBuilder.NAME,
            account=account,
            state=openpit.param.Pnl(0),
        )
        assert rearmed.account_blocks == []
        blocked = engine.execute_pre_trade(order=rejected_order)
        assert [r.code for r in blocked.rejects] == [
            openpit.pretrade.RejectCode.ACCOUNT_BLOCKED
        ]
        if rejected_order is order:
            engine.configure().set_spot_funds_account_pnl(
                policies.SpotFundsPnlBoundsKillswitchBuilder.NAME,
                account=account,
                state=openpit.param.Pnl(-150),
            )


@pytest.mark.unit
@pytest.mark.parametrize(
    "mode",
    [
        openpit.pretrade.RuleMode.REVIEW_WITH_HOLD,
        openpit.pretrade.RuleMode.REVIEW_WITHOUT_HOLD,
    ],
)
@pytest.mark.parametrize("confirmed", [False, True])
def test_spot_funds_review_currency_mismatch_rejects_live(
    mode: openpit.pretrade.RuleMode, confirmed: bool
) -> None:
    policies = openpit.pretrade.policies
    account = openpit.param.AccountId.from_int(83022)
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_spot_funds_pnl_bounds_killswitch().account_barriers(
                policies.SpotFundsPnlBoundsAccountBarrier(
                    policies.SpotFundsPnlBoundsBarrier(
                        currency=openpit.param.Asset("EUR"),
                        lower_bound=openpit.param.Pnl(-100),
                        mode=mode,
                    ),
                    account,
                )
            )
        )
        .build()
    )
    engine.accounts().set_currency(account, openpit.param.Asset("USD"))
    configured = engine.configure().set_spot_funds_account_pnl(
        policies.SpotFundsPnlBoundsKillswitchBuilder.NAME,
        account=account,
        state=openpit.param.Pnl(0),
    )
    assert [b.code for b in configured.account_blocks] == [
        openpit.pretrade.RejectCode.PNL_KILL_SWITCH_TRIGGERED
    ]
    engine.accounts().unblock(account)
    original = conftest.make_order(account_id=account)
    order = openpit.Order(
        operation=original.operation,
        review=openpit.OrderReview(confirmed=confirmed),
    )
    live = engine.execute_pre_trade(order=order)
    assert live.reservation is None
    assert [(r.code, r.mode) for r in live.rejects] == [
        (
            openpit.pretrade.RejectCode.PNL_KILL_SWITCH_TRIGGERED,
            openpit.pretrade.RuleMode.REJECT,
        )
    ]
    retuned = engine.configure().spot_funds_pnl_bounds_killswitch(
        policies.SpotFundsPnlBoundsKillswitchBuilder.NAME,
        account_barriers=[
            policies.SpotFundsPnlBoundsAccountBarrier(
                policies.SpotFundsPnlBoundsBarrier(
                    currency=openpit.param.Asset("USD"),
                    lower_bound=openpit.param.Pnl(-100),
                    mode=mode,
                ),
                account,
            )
        ],
    )
    assert retuned.account_blocks == []
    blocked = engine.execute_pre_trade(order=order)
    assert blocked.reservation is None
    assert [r.code for r in blocked.rejects] == [
        openpit.pretrade.RejectCode.ACCOUNT_BLOCKED
    ]


@pytest.mark.parametrize("runtime", [False, True])
@pytest.mark.unit
def test_spot_pnl_omitted_mode_is_reject(runtime: bool) -> None:
    policies = openpit.pretrade.policies
    barrier = policies.SpotFundsPnlBoundsBarrier(
        currency=openpit.param.Asset("USD"),
        lower_bound=openpit.param.Pnl("-10"),
    )
    assert barrier.mode is openpit.pretrade.RuleMode.REJECT
    initial = policies.SpotFundsPnlBoundsBarrier(
        currency=openpit.param.Asset("USD"), lower_bound=openpit.param.Pnl("-100")
    )
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_spot_funds_pnl_bounds_killswitch().global_barriers(
                initial if runtime else barrier
            )
        )
        .build()
    )
    account = openpit.param.AccountId.from_int(83031)
    engine.accounts().set_currency(account, openpit.param.Asset("USD"))
    if runtime:
        engine.configure().spot_funds_pnl_bounds_killswitch(
            policies.SpotFundsPnlBoundsKillswitchBuilder.NAME,
            global_barriers=[barrier],
        )
    result = engine.configure().set_spot_funds_account_pnl(
        policies.SpotFundsPnlBoundsKillswitchBuilder.NAME,
        account=account,
        state=openpit.param.Pnl("-20"),
    )
    assert len(result.account_blocks) == 1
    rejected = engine.execute_pre_trade(order=conftest.make_order(account_id=account))
    assert not rejected.ok
    assert rejected.rejects[0].mode == openpit.pretrade.RuleMode.REJECT


@pytest.mark.parametrize(
    ("mode", "suffix"),
    [
        ("reject", ", got 'reject'"),
        ("reviewwithhold", ", got 'reviewwithhold'"),
        ("Unknown", ", got 'Unknown'"),
        (1, ""),
        ({}, ""),
        pytest.param(
            conftest.ModeWithRaisingRepr("Review"),
            ", got 'Review'",
            id="repr-override",
        ),
        pytest.param(ANY, "", id="equal-to-member"),
    ],
)
@pytest.mark.unit
def test_spot_pnl_invalid_mode_is_value_error(mode: object, suffix: str) -> None:
    policies = openpit.pretrade.policies
    with pytest.raises(ValueError) as caught:
        policies.SpotFundsPnlBoundsBarrier(
            currency=openpit.param.Asset("USD"),
            lower_bound=openpit.param.Pnl("-10"),
            mode=mode,  # type: ignore[arg-type]
        )
    message = (
        "SpotFundsPnlBoundsBarrier.mode must be 'Reject', 'ReviewWithHold', "
        f"or 'ReviewWithoutHold'{suffix}"
    )
    assert str(caught.value) == message


@pytest.mark.parametrize("mode", list(openpit.pretrade.RuleMode))
@pytest.mark.unit
def test_spot_funds_rule_mode_strings_are_normalized(
    mode: openpit.pretrade.RuleMode,
) -> None:
    policies = openpit.pretrade.policies
    barrier = policies.SpotFundsPnlBoundsBarrier(
        currency=openpit.param.Asset("USD"),
        lower_bound=openpit.param.Pnl("-10"),
        mode=mode.value,
    )
    position = policies.SpotFundsPositionLimitEntry(
        openpit.param.AccountId.from_int(42),
        openpit.param.Asset("AAPL"),
        openpit.param.Quantity("1"),
        mode=mode.value,
    )
    assert barrier.mode is mode
    assert position.mode is mode


@pytest.mark.parametrize("target", ["global", "group", "account"])
@pytest.mark.unit
def test_spot_pnl_duplicate_build_is_value_error(target: str) -> None:
    policies = openpit.pretrade.policies
    barrier = policies.SpotFundsPnlBoundsBarrier(
        currency=openpit.param.Asset("USD"),
        lower_bound=openpit.param.Pnl("-10"),
        mode=openpit.pretrade.RuleMode.REVIEW_WITH_HOLD,
    )
    builder = policies.build_spot_funds_pnl_bounds_killswitch()
    if target == "global":
        ready = builder.global_barriers(barrier).global_barriers(barrier)
    elif target == "group":
        entry = policies.SpotFundsPnlBoundsAccountGroupBarrier(
            barrier, openpit.param.AccountGroupId.from_int(83032)
        )
        ready = builder.account_group_barriers(entry).account_group_barriers(entry)
    else:
        entry = policies.SpotFundsPnlBoundsAccountBarrier(
            barrier, openpit.param.AccountId.from_int(83032)
        )
        ready = builder.account_barriers(entry).account_barriers(entry)
    with pytest.raises(ValueError, match="duplicate"):
        openpit.Engine.builder().no_sync().builtin(ready).build()


@pytest.mark.parametrize("patch", ["omitted", "none", "empty", "replace", "review"])
@pytest.mark.unit
def test_spot_pnl_global_patch_modes(patch: str) -> None:
    policies = openpit.pretrade.policies
    usd = openpit.param.Asset("USD")
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_spot_funds_pnl_bounds_killswitch().global_barriers(
                policies.SpotFundsPnlBoundsBarrier(
                    currency=usd, lower_bound=openpit.param.Pnl("-100")
                ),
                policies.SpotFundsPnlBoundsBarrier(
                    currency=usd,
                    lower_bound=openpit.param.Pnl("-10"),
                    mode=openpit.pretrade.RuleMode.REVIEW_WITHOUT_HOLD,
                ),
            )
        )
        .build()
    )
    account = openpit.param.AccountId.from_int(83033)
    engine.accounts().set_currency(account, usd)
    configured = engine.configure().set_spot_funds_account_pnl(
        policies.SpotFundsPnlBoundsKillswitchBuilder.NAME,
        account=account,
        state=openpit.param.Pnl("-20"),
    )
    assert not configured.account_blocks
    kwargs = {}
    if patch == "none":
        kwargs["global_barriers"] = None
    elif patch == "empty":
        kwargs["global_barriers"] = []
    elif patch in ("replace", "review"):
        kwargs["global_barriers"] = [
            policies.SpotFundsPnlBoundsBarrier(
                currency=usd,
                lower_bound=openpit.param.Pnl("-30" if patch == "replace" else "-10"),
                mode=(
                    openpit.pretrade.RuleMode.REJECT
                    if patch == "replace"
                    else openpit.pretrade.RuleMode.REVIEW_WITH_HOLD
                ),
            )
        ]
    retuned = engine.configure().spot_funds_pnl_bounds_killswitch(
        policies.SpotFundsPnlBoundsKillswitchBuilder.NAME, **kwargs
    )
    assert not retuned.account_blocks
    report = engine.execute_pre_trade_dry_run(
        order=conftest.make_order(account_id=account)
    )
    assert report.is_pass
    expected = (
        [openpit.pretrade.RuleMode.REVIEW_WITHOUT_HOLD]
        if patch in ("omitted", "none")
        else [openpit.pretrade.RuleMode.REVIEW_WITH_HOLD] if patch == "review" else []
    )
    assert [mark.mode for mark in report.reviews] == expected
    forced = engine.configure().set_spot_funds_account_pnl(
        policies.SpotFundsPnlBoundsKillswitchBuilder.NAME,
        account=account,
        state=openpit.param.Pnl("-40"),
    )
    assert bool(forced.account_blocks) == (patch == "replace")
    if patch in ("omitted", "none", "empty", "review"):
        forced = engine.configure().set_spot_funds_account_pnl(
            policies.SpotFundsPnlBoundsKillswitchBuilder.NAME,
            account=account,
            state=openpit.param.Pnl("-150"),
        )
        assert bool(forced.account_blocks) == (patch in ("omitted", "none"))


@pytest.mark.parametrize("target", ["global", "group", "account"])
@pytest.mark.unit
def test_spot_pnl_duplicate_runtime_is_atomic(target: str) -> None:
    policies = openpit.pretrade.policies
    usd = openpit.param.Asset("USD")
    account = openpit.param.AccountId.from_int(83034)
    group = openpit.param.AccountGroupId.from_int(83034)
    old = policies.SpotFundsPnlBoundsBarrier(
        currency=usd,
        lower_bound=openpit.param.Pnl("-10"),
        mode=openpit.pretrade.RuleMode.REVIEW_WITH_HOLD,
    )
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(policies.build_spot_funds_pnl_bounds_killswitch().global_barriers(old))
        .build()
    )
    engine.accounts().set_currency(account, usd)
    engine.accounts().register_group([account], group)
    engine.configure().set_spot_funds_account_pnl(
        policies.SpotFundsPnlBoundsKillswitchBuilder.NAME,
        account=account,
        state=openpit.param.Pnl("-20"),
    )
    new = policies.SpotFundsPnlBoundsBarrier(
        currency=usd, lower_bound=openpit.param.Pnl("-100")
    )
    kwargs = {"global_barriers": [new]}
    if target == "global":
        kwargs["global_barriers"] = [new, new]
    elif target == "group":
        entry = policies.SpotFundsPnlBoundsAccountGroupBarrier(new, group)
        kwargs["account_group_barriers"] = [entry, entry]
    else:
        entry = policies.SpotFundsPnlBoundsAccountBarrier(new, account)
        kwargs["account_barriers"] = [entry, entry]
    with pytest.raises(openpit.PolicyConfigureError, match="duplicate"):
        engine.configure().spot_funds_pnl_bounds_killswitch(
            policies.SpotFundsPnlBoundsKillswitchBuilder.NAME, **kwargs
        )
    report = engine.execute_pre_trade_dry_run(
        order=conftest.make_order(account_id=account)
    )
    assert report.is_pass
    assert [mark.mode for mark in report.reviews] == [
        openpit.pretrade.RuleMode.REVIEW_WITH_HOLD
    ]
    forced = engine.configure().set_spot_funds_account_pnl(
        policies.SpotFundsPnlBoundsKillswitchBuilder.NAME,
        account=account,
        state=openpit.param.Pnl("-150"),
    )
    assert not forced.account_blocks
    assert engine.start_pre_trade(order=conftest.make_order(account_id=account)).ok


@pytest.mark.unit
def test_rate_limit_broker_duplicate_update_is_atomic() -> None:
    policies = openpit.pretrade.policies
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_rate_limit().broker_barriers(
                policies.RateLimitBrokerBarrier(limit=_rate_limit(1))
            )
        )
        .build()
    )

    with pytest.raises(openpit.PolicyConfigureError, match="Reject") as caught:
        engine.configure().rate_limit(
            policies.RateLimitBuilder.NAME,
            broker_barriers=[
                policies.RateLimitBrokerBarrier(limit=_rate_limit(2)),
                policies.RateLimitBrokerBarrier(limit=_rate_limit(3)),
            ],
        )
    assert caught.value.kind == openpit.ConfigureErrorKind.VALIDATION
    assert engine.start_pre_trade(order=conftest.make_order()).ok
    assert not engine.start_pre_trade(order=conftest.make_order()).ok


@pytest.mark.unit
def test_order_size_broker_clear_and_replacement_are_mutually_exclusive() -> None:
    policies = openpit.pretrade.policies
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_order_size_limit().broker_barrier(
                policies.OrderSizeBrokerBarrier(
                    limit=_order_size_limit("100"),
                )
            )
        )
        .build()
    )

    with pytest.raises(ValueError, match="clear_broker"):
        engine.configure().order_size_limit(
            policies.OrderSizeLimitBuilder.NAME,
            broker=policies.OrderSizeBrokerBarrier(
                limit=_order_size_limit("10"),
            ),
            clear_broker=True,
        )


@pytest.mark.unit
def test_pnl_bounds_configuration_uses_named_entities() -> None:
    policies = openpit.pretrade.policies
    account_id = openpit.param.AccountId.from_int(99224416)
    # Use loose broker bounds so only the account barrier is under test;
    # the broker barrier must not mask the account+asset barrier behavior.
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_pnl_bounds_killswitch().broker_barriers(
                policies.PnlBoundsBrokerBarrier(
                    settlement_asset=openpit.param.Asset("USD"),
                    lower_bound=openpit.param.Pnl("-1000"),
                )
            )
        )
        .build()
    )

    engine.configure().pnl_bounds_killswitch(
        policies.PnlBoundsKillswitchBuilder.NAME,
        broker_barriers=[
            policies.PnlBoundsBrokerBarrier(
                settlement_asset=openpit.param.Asset("USD"),
                lower_bound=openpit.param.Pnl("-1000"),
            )
        ],
        account_barriers=[
            policies.PnlBoundsAccountAssetBarrierUpdate(
                barrier=policies.PnlBoundsBrokerBarrier(
                    settlement_asset=openpit.param.Asset("USD"),
                    lower_bound=openpit.param.Pnl("-10"),
                ),
                account_id=account_id,
            )
        ],
    )

    result = engine.apply_execution_report(
        report=conftest.make_report(pnl=openpit.param.Pnl("-20"))
    )
    assert result.account_blocks


@pytest.mark.unit
@pytest.mark.parametrize("axis", ["broker", "account"])
@pytest.mark.parametrize(
    "mode",
    [
        openpit.pretrade.RuleMode.REVIEW_WITH_HOLD,
        openpit.pretrade.RuleMode.REVIEW_WITHOUT_HOLD,
    ],
)
def test_pnl_bounds_configuration_applies_review_mode(
    mode: openpit.pretrade.RuleMode, axis: str
) -> None:
    policies = openpit.pretrade.policies
    usd = openpit.param.Asset("USD")
    account_id = openpit.param.AccountId.from_int(99224416)
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_pnl_bounds_killswitch().broker_barriers(
                policies.PnlBoundsBrokerBarrier(usd, openpit.param.Pnl("-100"))
            )
        )
        .build()
    )
    barrier = policies.PnlBoundsBrokerBarrier(usd, openpit.param.Pnl("1"), mode=mode)
    if axis == "broker":
        engine.configure().pnl_bounds_killswitch(
            policies.PnlBoundsKillswitchBuilder.NAME, broker_barriers=[barrier]
        )
    else:
        engine.configure().pnl_bounds_killswitch(
            policies.PnlBoundsKillswitchBuilder.NAME,
            account_barriers=[
                policies.PnlBoundsAccountAssetBarrierUpdate(barrier, account_id)
            ],
        )

    result = engine.start_pre_trade(order=conftest.make_order(account_id=account_id))
    assert result.rejects == []
    assert [review.mode for review in result.reviews] == [mode]
    assert (
        result.reviews[0].code == openpit.pretrade.RejectCode.PNL_KILL_SWITCH_TRIGGERED
    )


@pytest.mark.unit
@pytest.mark.parametrize("axis", ["broker", "account"])
def test_pnl_bounds_configuration_rejects_duplicate_barriers_atomically(
    axis: str,
) -> None:
    policies = openpit.pretrade.policies
    usd = openpit.param.Asset("USD")
    account_id = openpit.param.AccountId.from_int(99224417)
    original_broker = policies.PnlBoundsBrokerBarrier(usd, openpit.param.Pnl("1"))
    loose_broker = policies.PnlBoundsBrokerBarrier(usd, openpit.param.Pnl("-100"))
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_pnl_bounds_killswitch()
            .broker_barriers(original_broker)
            .account_barriers(
                policies.PnlBoundsAccountAssetBarrier(
                    original_broker, account_id, openpit.param.Pnl("0")
                )
            )
        )
        .build()
    )

    if axis == "broker":
        broker_barriers = [loose_broker, loose_broker]
        account_barriers = None
    else:
        broker_barriers = [loose_broker]
        account = policies.PnlBoundsAccountAssetBarrierUpdate(loose_broker, account_id)
        account_barriers = [account, account]

    with pytest.raises(
        openpit.PolicyConfigureError, match=f"duplicate {axis} barrier.*USD.*Reject"
    ) as caught:
        engine.configure().pnl_bounds_killswitch(
            policies.PnlBoundsKillswitchBuilder.NAME,
            broker_barriers=broker_barriers,
            account_barriers=account_barriers,
        )
    assert caught.value.kind == openpit.ConfigureErrorKind.VALIDATION

    if axis == "account":
        # Publishing the broker update before validation would let this pass.
        broker_result = engine.start_pre_trade(order=conftest.make_order())
        assert not broker_result.ok
        assert [reject.code for reject in broker_result.rejects] == [
            openpit.pretrade.RejectCode.PNL_KILL_SWITCH_TRIGGERED
        ]
        assert (
            broker_result.rejects[0].reason
            == "pnl kill switch triggered: broker barrier"
        )

        engine.configure().pnl_bounds_killswitch(
            policies.PnlBoundsKillswitchBuilder.NAME, broker_barriers=[loose_broker]
        )
        order = conftest.make_order(account_id=account_id)
        reason = "pnl kill switch triggered: account + asset barrier"
    else:
        order = conftest.make_order()
        reason = "pnl kill switch triggered: broker barrier"

    result = engine.start_pre_trade(order=order)
    assert not result.ok
    assert [reject.code for reject in result.rejects] == [
        openpit.pretrade.RejectCode.PNL_KILL_SWITCH_TRIGGERED
    ]
    assert result.rejects[0].reason == reason


@pytest.mark.unit
def test_set_account_pnl_force_sets_live_accumulator() -> None:
    policies = openpit.pretrade.policies
    account_id = openpit.param.AccountId.from_int(99224416)
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_pnl_bounds_killswitch().broker_barriers(
                policies.PnlBoundsBrokerBarrier(
                    settlement_asset=openpit.param.Asset("USD"),
                    lower_bound=openpit.param.Pnl("-100"),
                )
            )
        )
        .build()
    )

    # With no P&L history the order passes against the lower bound of -100.
    first = engine.start_pre_trade(order=conftest.make_order(account_id=account_id))
    assert first.ok

    # Force the accumulator below the lower bound; the next order is rejected.
    engine.configure().set_account_pnl(
        policies.PnlBoundsKillswitchBuilder.NAME,
        account=account_id,
        settlement_asset=openpit.param.Asset("USD"),
        pnl=openpit.param.Pnl("-150"),
    )

    second = engine.start_pre_trade(order=conftest.make_order(account_id=account_id))
    assert not second.ok
    assert (
        second.rejects[0].code == openpit.pretrade.RejectCode.PNL_KILL_SWITCH_TRIGGERED
    )


@pytest.mark.unit
def test_set_account_pnl_unknown_policy() -> None:
    policies = openpit.pretrade.policies
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_pnl_bounds_killswitch().broker_barriers(
                policies.PnlBoundsBrokerBarrier(
                    settlement_asset=openpit.param.Asset("USD"),
                    lower_bound=openpit.param.Pnl("-100"),
                )
            )
        )
        .build()
    )

    with pytest.raises(openpit.PolicyConfigureError) as caught:
        engine.configure().set_account_pnl(
            "NoSuchPolicy",
            account=openpit.param.AccountId.from_int(99224416),
            settlement_asset=openpit.param.Asset("USD"),
            pnl=openpit.param.Pnl("-150"),
        )
    assert caught.value.kind == openpit.ConfigureErrorKind.UNKNOWN


@pytest.mark.unit
def test_set_account_pnl_type_mismatch() -> None:
    policies = openpit.pretrade.policies
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_rate_limit().broker_barriers(
                policies.RateLimitBrokerBarrier(limit=_rate_limit(1))
            )
        )
        .build()
    )

    # The name resolves to a rate-limit policy, not a P&L kill-switch policy.
    with pytest.raises(openpit.PolicyConfigureError) as caught:
        engine.configure().set_account_pnl(
            policies.RateLimitBuilder.NAME,
            account=openpit.param.AccountId.from_int(99224416),
            settlement_asset=openpit.param.Asset("USD"),
            pnl=openpit.param.Pnl("-150"),
        )
    assert caught.value.kind == openpit.ConfigureErrorKind.TYPE_MISMATCH


@pytest.mark.unit
def test_pnl_account_barrier_update_rejects_initial_pnl() -> None:
    policies = openpit.pretrade.policies
    with pytest.raises(TypeError, match="initial_pnl"):
        policies.PnlBoundsAccountAssetBarrierUpdate(
            barrier=policies.PnlBoundsBrokerBarrier(
                settlement_asset=openpit.param.Asset("USD"),
                lower_bound=openpit.param.Pnl("-10"),
            ),
            account_id=openpit.param.AccountId.from_int(99224416),
            initial_pnl=openpit.param.Pnl("0"),  # type: ignore[call-arg]
        )


@pytest.mark.unit
def test_set_spot_funds_account_pnl_force_sets_live_accumulator() -> None:
    policies = openpit.pretrade.policies
    account_id = openpit.param.AccountId.from_int(99224416)
    usd = openpit.param.Asset("USD")
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_spot_funds_pnl_bounds_killswitch().global_barriers(
                policies.SpotFundsPnlBoundsBarrier(
                    currency=usd,
                    lower_bound=openpit.param.Pnl("-100"),
                )
            )
        )
        .build()
    )
    engine.accounts().set_currency(account_id, usd)

    # A 10 USD fee accrues P&L -10, inside the -100 bound: no block.
    first = engine.apply_execution_report(
        report=_spot_funds_fee_fill_report(account_id, "10")
    )
    assert not first.account_blocks

    # Force the accumulator near the bound. The next identical fee fill takes
    # it to -105 and breaches; without the force-set it would sit at -20.
    configuration = engine.configure().set_spot_funds_account_pnl(
        policies.SpotFundsPnlBoundsKillswitchBuilder.NAME,
        account=account_id,
        state=openpit.param.Pnl("-95"),
    )
    assert not configuration.account_blocks

    second = engine.apply_execution_report(
        report=_spot_funds_fee_fill_report(account_id, "10")
    )
    assert second.account_blocks
    assert (
        second.account_blocks[0].code
        == openpit.pretrade.RejectCode.PNL_KILL_SWITCH_TRIGGERED
    )

    # The engine has latched the account block: the next order rejects.
    blocked = engine.start_pre_trade(order=conftest.make_order(account_id=account_id))
    assert not blocked.ok
    assert (
        blocked.rejects[0].code == openpit.pretrade.RejectCode.PNL_KILL_SWITCH_TRIGGERED
    )


@pytest.mark.unit
def test_spot_funds_barrier_sweep_pairs_blocks_with_accounts() -> None:
    policies = openpit.pretrade.policies
    blocked_numeric = openpit.param.AccountId.from_int(99224416)
    safe = openpit.param.AccountId.from_int(99224417)
    blocked_halted = openpit.param.AccountId.from_int(99224418)
    engine = (
        openpit.Engine.builder().no_sync().builtin(policies.build_spot_funds()).build()
    )

    for account_id, state in (
        (blocked_numeric, openpit.param.Pnl("-20")),
        (safe, openpit.param.Pnl("-5")),
        (blocked_halted, openpit.pretrade.PnlHaltReason.MISSING_FX),
    ):
        result = engine.configure().set_spot_funds_account_pnl(
            policies.SpotFundsBuilder.NAME,
            account=account_id,
            state=state,
        )
        assert not result.account_blocks

    swept = engine.configure().spot_funds_pnl_bounds_killswitch(
        policies.SpotFundsBuilder.NAME,
        global_barriers=[
            policies.SpotFundsPnlBoundsBarrier(
                currency=openpit.param.Asset("USD"),
                lower_bound=openpit.param.Pnl("-10"),
            )
        ],
    )

    assert len(swept.account_blocks) == 2
    assert swept.account_blocks[0].account_id == blocked_numeric
    assert swept.account_blocks[0].block.reason == "pnl kill switch triggered"
    assert swept.account_blocks[1].account_id == blocked_halted
    assert swept.account_blocks[1].block.reason == "account pnl calculation halted"
    for account_id in (blocked_numeric, blocked_halted):
        assert not engine.start_pre_trade(
            order=conftest.make_order(account_id=account_id)
        ).ok
    safe_result = engine.start_pre_trade(order=conftest.make_order(account_id=safe))
    assert safe_result.ok


@pytest.mark.unit
def test_set_spot_funds_account_pnl_accepts_explicit_halt() -> None:
    policies = openpit.pretrade.policies
    account_id = openpit.param.AccountId.from_int(99224416)
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_spot_funds_pnl_bounds_killswitch().global_barriers(
                policies.SpotFundsPnlBoundsBarrier(
                    currency=openpit.param.Asset("USD"),
                    lower_bound=openpit.param.Pnl("-100"),
                )
            )
        )
        .build()
    )

    configuration = engine.configure().set_spot_funds_account_pnl(
        policies.SpotFundsPnlBoundsKillswitchBuilder.NAME,
        account=account_id,
        state=openpit.pretrade.PnlHaltReason.MISSING_FX,
    )
    assert len(configuration.account_blocks) == 1
    assert (
        configuration.account_blocks[0].code
        == openpit.pretrade.RejectCode.PNL_KILL_SWITCH_TRIGGERED
    )

    blocked = engine.start_pre_trade(order=conftest.make_order(account_id=account_id))
    assert not blocked.ok
    assert (
        blocked.rejects[0].code == openpit.pretrade.RejectCode.PNL_KILL_SWITCH_TRIGGERED
    )


@pytest.mark.unit
def test_account_pnl_halt_is_sticky_until_exact_force_set() -> None:
    policies = openpit.pretrade.policies
    account_id = openpit.param.AccountId.from_int(99224417)
    service, _ = _market_data()
    fx_id = service.register(openpit.Instrument("USD", "EUR"))
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_spot_funds().market_data(
                service,
                global_slippage_bps=0,
            )
        )
        .build()
    )
    engine.accounts().set_currency(account_id, openpit.param.Asset("EUR"))

    # The fee is denominated in USD while the account is in EUR, so it is what
    # makes this fill's account line uncomputable until the FX quote arrives.
    # A fee-less opening fill would omit the account line instead.
    first = engine.apply_execution_report(
        report=_spot_funds_fee_fill_report(account_id, "1")
    )
    assert len(first.account_pnls) == 1
    assert (
        first.account_pnls[0].halt_reason == openpit.pretrade.PnlHaltReason.MISSING_FX
    )

    service.push(fx_id, openpit.marketdata.Quote(mark="0.9"), datetime.timedelta())
    second = engine.apply_execution_report(
        report=_spot_funds_fee_fill_report(account_id, "1")
    )
    assert not second.account_pnls

    configuration = engine.configure().set_spot_funds_account_pnl(
        policies.SpotFundsBuilder.NAME,
        account=account_id,
        state=openpit.param.Pnl("10"),
    )
    assert not configuration.account_blocks

    rearmed = engine.apply_execution_report(
        report=_spot_funds_fee_fill_report(account_id, "1")
    )
    assert len(rearmed.account_pnls) == 1
    assert rearmed.account_pnls[0].pnl is not None
    assert rearmed.account_pnls[0].pnl.absolute == openpit.param.Pnl("9.1")


@pytest.mark.unit
def test_position_and_account_pnl_rearm_independently() -> None:
    policies = openpit.pretrade.policies
    account_id = openpit.param.AccountId.from_int(99224418)
    engine = (
        openpit.Engine.builder().no_sync().builtin(policies.build_spot_funds()).build()
    )
    eur = openpit.param.Asset("EUR")
    engine.accounts().set_currency(account_id, eur)

    def position_pnl(
        result: openpit.pretrade.PostTradeResult,
    ) -> openpit.pretrade.PnlOutcome | None:
        return next(
            (
                outcome.entry.realized_pnl
                for outcome in result.account_adjustments
                if outcome.entry.asset == "AAPL"
            ),
            None,
        )

    first = engine.apply_execution_report(
        report=_spot_funds_fee_fill_report(account_id, "1")
    )
    first_position_pnl = position_pnl(first)
    assert first_position_pnl is not None
    assert first_position_pnl.halt_reason == openpit.pretrade.PnlHaltReason.MISSING_FX
    assert len(first.account_pnls) == 1
    assert (
        first.account_pnls[0].halt_reason == openpit.pretrade.PnlHaltReason.MISSING_FX
    )

    second = engine.apply_execution_report(
        report=_spot_funds_fee_fill_report(account_id, "1")
    )
    assert position_pnl(second) is None

    engine.configure().set_spot_funds_account_pnl(
        policies.SpotFundsBuilder.NAME,
        account=account_id,
        state=openpit.param.Pnl("10"),
    )
    third = engine.apply_execution_report(
        report=_spot_funds_fee_fill_report(account_id, "1")
    )
    assert position_pnl(third) is None
    assert len(third.account_pnls) == 1
    assert (
        third.account_pnls[0].halt_reason == openpit.pretrade.PnlHaltReason.MISSING_FX
    )

    _force_spot_funds_position_pnl(engine, account_id)

    rearmed = engine.apply_execution_report(
        report=_spot_funds_fee_fill_report(account_id, "1")
    )
    rearmed_position_pnl = position_pnl(rearmed)
    assert rearmed_position_pnl is not None
    assert rearmed_position_pnl.halt_reason == openpit.pretrade.PnlHaltReason.MISSING_FX
    assert not rearmed.account_pnls


@pytest.mark.unit
def test_set_spot_funds_account_pnl_unknown_policy() -> None:
    policies = openpit.pretrade.policies
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_spot_funds_pnl_bounds_killswitch().global_barriers(
                policies.SpotFundsPnlBoundsBarrier(
                    currency=openpit.param.Asset("USD"),
                    lower_bound=openpit.param.Pnl("-100"),
                )
            )
        )
        .build()
    )

    with pytest.raises(openpit.PolicyConfigureError) as caught:
        engine.configure().set_spot_funds_account_pnl(
            "NoSuchPolicy",
            account=openpit.param.AccountId.from_int(99224416),
            state=openpit.param.Pnl("-150"),
        )
    assert caught.value.kind == openpit.ConfigureErrorKind.UNKNOWN


@pytest.mark.unit
def test_set_spot_funds_account_pnl_type_mismatch() -> None:
    policies = openpit.pretrade.policies
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_rate_limit().broker_barriers(
                policies.RateLimitBrokerBarrier(limit=_rate_limit(1))
            )
        )
        .build()
    )

    # The name resolves to a rate-limit policy, not a spot-funds policy.
    with pytest.raises(openpit.PolicyConfigureError) as caught:
        engine.configure().set_spot_funds_account_pnl(
            policies.RateLimitBuilder.NAME,
            account=openpit.param.AccountId.from_int(99224416),
            state=openpit.param.Pnl("-150"),
        )
    assert caught.value.kind == openpit.ConfigureErrorKind.TYPE_MISMATCH


@pytest.mark.unit
def test_set_spot_funds_account_pnl_rejects_obsolete_pnl_keyword() -> None:
    policies = openpit.pretrade.policies
    engine = (
        openpit.Engine.builder().no_sync().builtin(policies.build_spot_funds()).build()
    )

    with pytest.raises(TypeError):
        engine.configure().set_spot_funds_account_pnl(
            policies.SpotFundsBuilder.NAME,
            account=openpit.param.AccountId.from_int(99224416),
            pnl=openpit.param.Pnl("0"),  # type: ignore[call-arg]
        )


@pytest.mark.unit
def test_spot_funds_configuration_uses_named_entities() -> None:
    policies = openpit.pretrade.policies
    account_id = openpit.param.AccountId.from_int(99224416)
    group_id = openpit.param.AccountGroupId.from_int(7)
    service, instrument_id = _market_data()
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_spot_funds().market_data(
                service,
                global_slippage_bps=100,
            )
        )
        .build()
    )

    # Seed a balance so the pre-trade check can succeed.
    engine.apply_account_adjustment(
        account_id=account_id,
        adjustments=[
            openpit.AccountAdjustment(
                operation=openpit.AccountAdjustmentBalanceOperation(asset="USD"),
                amount=openpit.AccountAdjustmentAmount(
                    balance=openpit.param.AdjustmentAmount.absolute(
                        openpit.param.PositionSize("10000")
                    )
                ),
            )
        ],
    )
    engine.accounts().register_group([account_id], group_id)

    engine.configure().spot_funds(
        policies.SpotFundsBuilder.NAME,
        global_slippage_bps=200,
        pricing_source=policies.SpotFundsPricingSource.MARK,
        overrides=[
            policies.SpotFundsOverrideEntry(
                target=(
                    policies.SpotFundsOverrideTargetInstrument(instrument=instrument_id)
                ),
                override=policies.SpotFundsOverride(slippage_bps=50),
            ),
            policies.SpotFundsOverrideEntry(
                target=(
                    policies.SpotFundsOverrideTargetInstrumentAccountGroup(
                        instrument=instrument_id,
                        account_group_id=group_id,
                    )
                ),
                override=policies.SpotFundsOverride(slippage_bps=25),
            ),
            policies.SpotFundsOverrideEntry(
                target=(
                    policies.SpotFundsOverrideTargetInstrumentAccount(
                        instrument=instrument_id,
                        account_id=account_id,
                    )
                ),
                override=policies.SpotFundsOverride(slippage_bps=0),
            ),
        ],
    )

    # The account override has precedence over the group, instrument, and
    # global values, so a BUY market order locks exactly at mark=100.
    result = engine.execute_pre_trade(
        order=openpit.Order(
            operation=openpit.OrderOperation(
                instrument=openpit.Instrument("AAPL", "USD"),
                side=openpit.param.Side.BUY,
                trade_amount=openpit.param.TradeAmount.quantity("1"),
                account_id=account_id,
            )
        )
    )
    assert result.ok
    assert result.reservation is not None
    locked_prices = result.reservation.lock.entries()
    assert locked_prices, "expected at least one locked price"
    _, locked_price = locked_prices[0]
    assert locked_price == openpit.param.Price("100")
    result.reservation.rollback()


@pytest.mark.unit
def test_spot_funds_short_limit_reconfigures_sales() -> None:
    policies = openpit.pretrade.policies
    account_id = openpit.param.AccountId.from_int(99224416)
    engine = (
        openpit.Engine.builder().no_sync().builtin(policies.build_spot_funds()).build()
    )

    def configure(limit: str | None) -> None:
        engine.configure().spot_funds(
            policies.SpotFundsBuilder.NAME,
            short_limits=[
                policies.SpotFundsPositionLimitEntry(
                    account_id,
                    openpit.param.Asset("AAPL"),
                    None if limit is None else openpit.param.Quantity(limit),
                )
            ],
        )

    sale = conftest.make_order(side=openpit.param.Side.SELL, account_id=account_id)
    configure("1")
    within = engine.execute_pre_trade(order=sale)
    assert within.ok and within.reservation is not None
    within.reservation.rollback()
    configure("0")
    rejected = engine.execute_pre_trade(order=sale)
    assert (
        rejected.rejects[0].code == openpit.pretrade.RejectCode.POSITION_LIMIT_EXCEEDED
    )
    configure(None)
    cleared = engine.execute_pre_trade(order=sale)
    assert cleared.rejects[0].code == openpit.pretrade.RejectCode.INSUFFICIENT_FUNDS


@pytest.mark.unit
def test_spot_funds_short_sale_holds_proceeds_until_covered() -> None:
    policies = openpit.pretrade.policies
    account_id = openpit.param.AccountId.from_int(99224417)
    engine = (
        openpit.Engine.builder().no_sync().builtin(policies.build_spot_funds()).build()
    )
    engine.configure().spot_funds(
        policies.SpotFundsBuilder.NAME,
        short_limits=[
            policies.SpotFundsPositionLimitEntry(
                account_id,
                openpit.param.Asset("AAPL"),
                openpit.param.Quantity("1"),
            )
        ],
    )
    sale = conftest.make_order(
        side=openpit.param.Side.SELL,
        account_id=account_id,
        price=openpit.param.Price("100"),
    )
    admitted = engine.execute_pre_trade(order=sale)
    assert admitted.ok and admitted.reservation is not None
    lock = admitted.reservation.lock
    admitted.reservation.commit()
    filled = engine.apply_execution_report(
        report=openpit.ExecutionReport(
            operation=openpit.ExecutionReportOperation(
                instrument=openpit.Instrument("AAPL", "USD"),
                side=openpit.param.Side.SELL,
                account_id=account_id,
            ),
            fill=openpit.ExecutionReportFillDetails(
                last_trade=openpit.param.Trade(
                    price=openpit.param.Price("100"),
                    quantity=openpit.param.Quantity("1"),
                ),
                reserved_amount_before=openpit.param.TradeAmount.quantity(1),
                lock=lock,
                is_final=True,
            ),
        )
    )
    held = [
        outcome.entry
        for outcome in filled.account_adjustments
        if outcome.entry.short_proceeds is not None
    ]
    assert len(held) == 1
    assert held[0].asset == "AAPL"
    assert held[0].short_proceeds is not None
    assert held[0].short_proceeds.currency == "USD"
    assert str(held[0].short_proceeds.amount.delta) == "100"
    assert str(held[0].short_proceeds.amount.absolute) == "100"
    usd = [
        outcome.entry
        for outcome in filled.account_adjustments
        if outcome.entry.asset == "USD" and outcome.entry.balance is not None
    ]
    assert not usd, "the proceeds of a short sale are not free funds"

    def correct(asset: str, amount: openpit.param.AdjustmentAmount) -> object:
        return engine.apply_account_adjustment(
            account_id=account_id,
            adjustments=[
                openpit.AccountAdjustment(
                    operation=openpit.account_adjustment.BalanceOperation(
                        asset=openpit.param.Asset(asset),
                        short_proceeds=openpit.account_adjustment.ShortProceeds(
                            currency=openpit.param.Asset("USD"),
                            amount=amount,
                        ),
                    ),
                )
            ],
        )

    corrected = correct(
        "AAPL",
        openpit.param.AdjustmentAmount.delta(openpit.param.PositionSize("5")),
    )
    assert corrected.ok
    proceeds = corrected.outcomes[0].entry.short_proceeds
    assert proceeds is not None
    assert str(proceeds.amount.absolute) == "105"
    flat = correct(
        "MSFT",
        openpit.param.AdjustmentAmount.absolute(openpit.param.PositionSize("1")),
    )
    assert not flat.ok
    assert flat.rejects[0].code == openpit.pretrade.RejectCode.INVALID_FIELD_VALUE


@pytest.mark.unit
def test_spot_funds_short_limit_duplicate_is_atomic() -> None:
    policies = openpit.pretrade.policies
    account_id = openpit.param.AccountId.from_int(99224416)
    aapl = openpit.param.Asset("AAPL")
    engine = (
        openpit.Engine.builder().no_sync().builtin(policies.build_spot_funds()).build()
    )
    engine.configure().spot_funds(
        policies.SpotFundsBuilder.NAME,
        short_limits=[
            policies.SpotFundsPositionLimitEntry(
                account_id, aapl, openpit.param.Quantity("1")
            )
        ],
    )
    with pytest.raises(
        openpit.PolicyConfigureError,
        match=(
            "^policy SpotFundsPolicy rejected the update: duplicate short "
            "limit for asset AAPL, mode Reject$"
        ),
    ) as caught:
        engine.configure().spot_funds(
            policies.SpotFundsBuilder.NAME,
            short_limits=[
                policies.SpotFundsPositionLimitEntry(
                    account_id, aapl, openpit.param.Quantity("100")
                ),
                policies.SpotFundsPositionLimitEntry(account_id, aapl, None),
            ],
        )
    assert caught.value.kind == openpit.ConfigureErrorKind.VALIDATION

    def sale(quantity: str) -> openpit.Order:
        return conftest.make_order(
            side=openpit.param.Side.SELL,
            account_id=account_id,
            trade_amount=openpit.param.TradeAmount.quantity(quantity),
        )

    assert engine.execute_pre_trade_dry_run(
        order=sale("1")
    ).is_pass, "the duplicate batch must preserve the short limit"
    rejected = engine.execute_pre_trade(order=sale("2"))
    assert (
        rejected.rejects[0].code == openpit.pretrade.RejectCode.POSITION_LIMIT_EXCEEDED
    )


@pytest.mark.unit
def test_spot_funds_position_limit_reconfigures_next_order() -> None:
    policies = openpit.pretrade.policies
    account_id = openpit.param.AccountId.from_int(99224416)
    engine = (
        openpit.Engine.builder().no_sync().builtin(policies.build_spot_funds()).build()
    )
    adjustment = openpit.AccountAdjustment(
        operation=openpit.AccountAdjustmentBalanceOperation(asset="USD"),
        amount=openpit.AccountAdjustmentAmount(
            balance=openpit.param.AdjustmentAmount.absolute(
                openpit.param.PositionSize("1000")
            )
        ),
    )
    assert engine.apply_account_adjustment(account_id, [adjustment]).ok

    def order(quantity: str) -> openpit.Order:
        return conftest.make_order(
            account_id=account_id,
            trade_amount=openpit.param.TradeAmount.quantity(quantity),
        )

    engine.configure().spot_funds(
        policies.SpotFundsBuilder.NAME,
        position_limits=[
            policies.SpotFundsPositionLimitEntry(
                account_id, openpit.param.Asset("AAPL"), openpit.param.Quantity("1")
            )
        ],
    )
    rejected = engine.execute_pre_trade(order=order("2"))
    assert not rejected.ok
    assert (
        rejected.rejects[0].code == openpit.pretrade.RejectCode.POSITION_LIMIT_EXCEEDED
    )
    assert rejected.rejects[0].scope == openpit.pretrade.RejectScope.ORDER

    within = engine.execute_pre_trade(order=order("1"))
    assert within.ok
    assert within.reservation is not None
    within.reservation.rollback()

    engine.configure().spot_funds(
        policies.SpotFundsBuilder.NAME,
        position_limits=[
            policies.SpotFundsPositionLimitEntry(
                account_id, openpit.param.Asset("AAPL"), openpit.param.Quantity("3")
            )
        ],
    )
    within_replacement = engine.execute_pre_trade(order=order("2"))
    assert within_replacement.ok
    assert within_replacement.reservation is not None
    within_replacement.reservation.rollback()
    beyond = engine.execute_pre_trade(order=order("4"))
    assert not beyond.ok
    assert beyond.rejects[0].code == openpit.pretrade.RejectCode.POSITION_LIMIT_EXCEEDED
    assert beyond.rejects[0].scope == openpit.pretrade.RejectScope.ORDER

    engine.configure().spot_funds(
        policies.SpotFundsBuilder.NAME,
        position_limits=[
            policies.SpotFundsPositionLimitEntry(
                account_id, openpit.param.Asset("AAPL"), None
            )
        ],
    )
    cleared = engine.execute_pre_trade(order=order("4"))
    assert cleared.ok
    assert cleared.reservation is not None
    cleared.reservation.rollback()


@pytest.mark.unit
def test_spot_funds_position_limit_requires_explicit_limit() -> None:
    with pytest.raises(TypeError, match="limit"):
        openpit.pretrade.policies.SpotFundsPositionLimitEntry(
            openpit.param.AccountId.from_int(99224416),
            openpit.param.Asset("AAPL"),
        )


@pytest.mark.unit
@pytest.mark.parametrize(
    ("mode", "review_mode", "remaining_reviews"),
    [
        (
            openpit.pretrade.policies.SpotFundsLimitMode.REVIEW_WITH_HOLD,
            openpit.pretrade.RuleMode.REVIEW_WITH_HOLD,
            1,
        ),
        (
            openpit.pretrade.policies.SpotFundsLimitMode.REVIEW_WITHOUT_HOLD,
            openpit.pretrade.RuleMode.REVIEW_WITHOUT_HOLD,
            0,
        ),
    ],
)
def test_spot_funds_limit_mode_review_holds(
    mode: openpit.pretrade.policies.SpotFundsLimitMode,
    review_mode: openpit.pretrade.RuleMode,
    remaining_reviews: int,
) -> None:
    policies = openpit.pretrade.policies
    assert policies.SpotFundsLimitMode.REVIEW_WITH_HOLD.value == "ReviewWithHold"
    assert policies.SpotFundsLimitMode.REVIEW_WITHOUT_HOLD.value == "ReviewWithoutHold"
    engine = (
        openpit.Engine.builder().no_sync().builtin(policies.build_spot_funds()).build()
    )
    account = openpit.param.AccountId.from_int(42)
    engine.accounts().set_currency(account, openpit.param.Asset("USD"))
    adjustment = openpit.AccountAdjustment(
        operation=openpit.AccountAdjustmentBalanceOperation(asset="USD"),
        amount=openpit.AccountAdjustmentAmount(
            balance=openpit.param.AdjustmentAmount.absolute(
                openpit.param.PositionSize("1000")
            )
        ),
    )
    assert engine.apply_account_adjustment(account, [adjustment]).ok
    engine.configure().spot_funds(
        policies.SpotFundsBuilder.NAME, global_limit_mode=mode
    )

    def check_order(quantity: str, review_count: int, *, commit: bool = False) -> None:
        result = engine.execute_pre_trade(
            order=conftest.make_order(
                account_id=account,
                price=openpit.param.Price("100"),
                trade_amount=openpit.param.TradeAmount.quantity(quantity),
            )
        )
        assert result.ok, "funds review must pass"
        assert result.rejects == []
        assert result.reservation is not None
        committed = False
        try:
            assert (
                len(result.reviews) == review_count
            ), "funds review count reflects the hold"
            if review_count:
                assert (
                    result.reviews[0].code
                    == openpit.pretrade.RejectCode.INSUFFICIENT_FUNDS
                )
                assert result.reviews[0].mode == review_mode
            if commit:
                result.reservation.commit()
                committed = True
        finally:
            if not committed:
                result.reservation.rollback()

    check_order("1", 0)
    check_order("11", 1, commit=True)
    check_order("1", remaining_reviews)


@pytest.mark.unit
@pytest.mark.parametrize("mode", ["Unknown", "reviewwithhold"])
def test_spot_funds_limit_mode_rejects_invalid_enum_entity(mode: str) -> None:
    policies = openpit.pretrade.policies
    engine = (
        openpit.Engine.builder().no_sync().builtin(policies.build_spot_funds()).build()
    )
    with pytest.raises(TypeError):
        engine.configure().spot_funds(
            policies.SpotFundsBuilder.NAME,
            global_limit_mode=mode,  # type: ignore[arg-type]
        )
    engine.configure().spot_funds(
        policies.SpotFundsBuilder.NAME,
        global_limit_mode=policies.SpotFundsLimitMode.REVIEW_WITH_HOLD,
    )


def _spot_funds_position_limit_engine() -> (
    tuple[openpit.Engine, openpit.param.AccountId, openpit.param.Asset]
):
    policies = openpit.pretrade.policies
    account = openpit.param.AccountId.from_int(99224416)
    asset = openpit.param.Asset("AAPL")
    engine = (
        openpit.Engine.builder().no_sync().builtin(policies.build_spot_funds()).build()
    )
    engine.accounts().set_currency(account, openpit.param.Asset("USD"))
    engine.configure().spot_funds(
        policies.SpotFundsBuilder.NAME,
        global_limit_mode=policies.SpotFundsLimitMode.TRACK_ONLY,
    )
    return engine, account, asset


@pytest.mark.unit
@pytest.mark.parametrize("mode", list(openpit.pretrade.RuleMode))
@pytest.mark.parametrize(
    "holding,quantity",
    [
        ("79228162514264337593543950335", "1"),
        ("100000000000", "0.000000000000000001"),
    ],
)
def test_spot_funds_position_limit_arithmetic_rejects_every_mode(
    mode: openpit.pretrade.RuleMode,
    holding: str,
    quantity: str,
) -> None:
    policies = openpit.pretrade.policies
    engine, account, asset = _spot_funds_position_limit_engine()
    seeded = engine.apply_account_adjustment(
        account,
        [
            openpit.AccountAdjustment(
                operation=openpit.AccountAdjustmentBalanceOperation(asset="AAPL"),
                amount=openpit.AccountAdjustmentAmount(
                    balance=openpit.param.AdjustmentAmount.absolute(
                        openpit.param.PositionSize(holding)
                    )
                ),
            )
        ],
    )
    assert seeded.ok
    order = conftest.make_order(
        account_id=account,
        price=openpit.param.Price(0),
        trade_amount=openpit.param.TradeAmount.quantity(quantity),
    )
    without_limit = engine.execute_pre_trade_dry_run(order=order)
    assert without_limit
    engine.configure().spot_funds(
        policies.SpotFundsBuilder.NAME,
        position_limits=[
            policies.SpotFundsPositionLimitEntry(
                account,
                asset,
                openpit.param.Quantity(holding),
                mode=mode,
            )
        ],
    )
    dry = engine.execute_pre_trade_dry_run(order=order)
    assert not dry
    assert dry.reviews == []
    assert [(r.code, r.mode) for r in dry.rejects] == [
        (
            openpit.pretrade.RejectCode.ARITHMETIC_OVERFLOW,
            openpit.pretrade.RuleMode.REJECT,
        )
    ]
    assert [r.scope for r in dry.rejects] == [openpit.pretrade.RejectScope.ORDER]
    live = engine.execute_pre_trade(order=order)
    assert live.reservation is None
    assert [(r.code, r.mode) for r in live.rejects] == [
        (
            openpit.pretrade.RejectCode.ARITHMETIC_OVERFLOW,
            openpit.pretrade.RuleMode.REJECT,
        )
    ]
    assert [r.scope for r in live.rejects] == [openpit.pretrade.RejectScope.ORDER]


@pytest.mark.unit
@pytest.mark.parametrize(
    "mode",
    [
        openpit.pretrade.RuleMode.REVIEW_WITH_HOLD,
        openpit.pretrade.RuleMode.REVIEW_WITHOUT_HOLD,
    ],
)
def test_spot_funds_position_limit_modes_coexist_and_clear(
    mode: openpit.pretrade.RuleMode,
) -> None:
    policies = openpit.pretrade.policies
    engine, account, asset = _spot_funds_position_limit_engine()
    rejecting = policies.SpotFundsPositionLimitEntry(
        account,
        asset,
        openpit.param.Quantity("2"),
    )
    assert rejecting.mode is openpit.pretrade.RuleMode.REJECT
    reviewing = policies.SpotFundsPositionLimitEntry(
        account, asset, openpit.param.Quantity("0"), mode=mode
    )
    engine.configure().spot_funds(
        policies.SpotFundsBuilder.NAME, position_limits=[rejecting, reviewing]
    )

    def check_order(
        quantity: str, passed: bool, review_count: int, *, confirmed: bool = False
    ) -> None:
        order = conftest.make_order(
            account_id=account,
            trade_amount=openpit.param.TradeAmount.quantity(quantity),
        )
        order = openpit.Order(
            operation=order.operation, review=openpit.OrderReview(confirmed=confirmed)
        )
        dry = engine.execute_pre_trade_dry_run(order=order)
        assert bool(dry) is passed
        assert len(dry.reviews) == review_count
        result = engine.execute_pre_trade(order=order)
        try:
            assert result.ok is passed, "review passes and Reject rejects"
            if passed:
                assert result.reservation is not None
                assert [(m.code, m.mode) for m in result.reservation.reviews] == [
                    (m.code, m.mode) for m in result.reviews
                ]
                assert result.rejects == []
                assert len(result.reviews) == review_count
                if review_count:
                    assert result.reviews[0].mode == mode
                    assert result.reviews[0].code == (
                        openpit.pretrade.RejectCode.POSITION_LIMIT_EXCEEDED
                    )
                    assert result.reviews[0].scope == openpit.pretrade.RejectScope.ORDER
            else:
                assert len(result.rejects) == 1
                assert result.rejects[0].mode == openpit.pretrade.RuleMode.REJECT
                assert result.rejects[0].code == (
                    openpit.pretrade.RejectCode.POSITION_LIMIT_EXCEEDED
                )
        finally:
            if result.reservation is not None:
                result.reservation.rollback()

    check_order("1", True, 1)
    check_order("3", False, 0)
    check_order("1", True, 0, confirmed=True)
    check_order("3", False, 0, confirmed=True)
    explicit_none = policies.SpotFundsPositionLimitEntry(
        account, asset, openpit.param.Quantity("1"), mode=None
    )
    assert explicit_none.mode is openpit.pretrade.RuleMode.REJECT
    engine.configure().spot_funds(
        policies.SpotFundsBuilder.NAME,
        position_limits=[explicit_none],
    )
    check_order("1", True, 1)
    check_order("2", False, 0)
    engine.configure().spot_funds(
        policies.SpotFundsBuilder.NAME, position_limits=[rejecting]
    )
    engine.configure().spot_funds(
        policies.SpotFundsBuilder.NAME,
        position_limits=[
            policies.SpotFundsPositionLimitEntry(account, asset, None, mode=mode)
        ],
    )
    check_order("1", True, 0)
    check_order("3", False, 0)
    engine.configure().spot_funds(
        policies.SpotFundsBuilder.NAME,
        position_limits=[
            reviewing,
            policies.SpotFundsPositionLimitEntry(account, asset, None),
        ],
    )
    check_order("3", True, 1)


@pytest.mark.unit
@pytest.mark.parametrize("mode", list(openpit.pretrade.RuleMode))
def test_spot_funds_position_limit_duplicate_is_atomic(
    mode: openpit.pretrade.RuleMode,
) -> None:
    policies = openpit.pretrade.policies
    engine, account, asset = _spot_funds_position_limit_engine()
    reviewing_mode = openpit.pretrade.RuleMode.REVIEW_WITH_HOLD
    engine.configure().spot_funds(
        policies.SpotFundsBuilder.NAME,
        position_limits=[
            policies.SpotFundsPositionLimitEntry(
                account, asset, openpit.param.Quantity("2")
            ),
            policies.SpotFundsPositionLimitEntry(
                account, asset, openpit.param.Quantity("0"), mode=reviewing_mode
            ),
        ],
    )
    with pytest.raises(openpit.PolicyConfigureError, match="duplicate"):
        engine.configure().spot_funds(
            policies.SpotFundsBuilder.NAME,
            position_limits=[
                policies.SpotFundsPositionLimitEntry(
                    account, asset, openpit.param.Quantity("100")
                ),
                policies.SpotFundsPositionLimitEntry(
                    account, asset, openpit.param.Quantity("100"), mode=mode
                ),
                policies.SpotFundsPositionLimitEntry(account, asset, None, mode=mode),
            ],
        )
    for quantity, passed in [("1", True), ("3", False)]:
        report = engine.execute_pre_trade_dry_run(
            order=conftest.make_order(
                account_id=account,
                trade_amount=openpit.param.TradeAmount.quantity(quantity),
            )
        )
        assert (
            report.is_pass is passed
        ), "duplicate batch must preserve the Reject bound"
        if passed:
            assert [mark.mode for mark in report.reviews] == [reviewing_mode]
            assert (
                report.reviews[0].code
                == openpit.pretrade.RejectCode.POSITION_LIMIT_EXCEEDED
            )
        else:
            assert (
                report.rejects[0].code
                == openpit.pretrade.RejectCode.POSITION_LIMIT_EXCEEDED
            )


@pytest.mark.unit
@pytest.mark.parametrize(
    ("mode", "suffix"),
    [
        ("Unknown", ", got 'Unknown'"),
        ("reject", ", got 'reject'"),
        ("reviewwithhold", ", got 'reviewwithhold'"),
        (1, ""),
        ({}, ""),
        pytest.param(
            conftest.ModeWithRaisingRepr("Review"),
            ", got 'Review'",
            id="repr-override",
        ),
        pytest.param(ANY, "", id="equal-to-member"),
    ],
)
def test_spot_funds_position_limit_invalid_mode_is_value_error(
    mode: object, suffix: str
) -> None:
    policies = openpit.pretrade.policies
    with pytest.raises(ValueError) as caught:
        policies.SpotFundsPositionLimitEntry(
            openpit.param.AccountId.from_int(42),
            openpit.param.Asset("AAPL"),
            None,
            mode=mode,  # type: ignore[arg-type]
        )
    message = (
        "SpotFundsPositionLimitEntry.mode must be 'Reject', 'ReviewWithHold', "
        f"or 'ReviewWithoutHold'{suffix}"
    )
    assert str(caught.value) == message


@pytest.mark.unit
def test_spot_funds_position_limit_rejects_invalid_entries_atomically() -> None:
    policies = openpit.pretrade.policies
    account_id = openpit.param.AccountId.from_int(99224416)
    engine = (
        openpit.Engine.builder().no_sync().builtin(policies.build_spot_funds()).build()
    )
    valid = policies.SpotFundsPositionLimitEntry(
        account_id, openpit.param.Asset("AAPL"), openpit.param.Quantity("1")
    )
    with pytest.raises(TypeError, match="SpotFundsPositionLimitEntry"):
        engine.configure().spot_funds(
            policies.SpotFundsBuilder.NAME,
            position_limits=[valid, object()],  # type: ignore[list-item]
        )
    with pytest.raises(ValueError):
        engine.configure().spot_funds(
            policies.SpotFundsBuilder.NAME,
            position_limits=[
                policies.SpotFundsPositionLimitEntry(account_id, "", None)  # type: ignore[arg-type]
            ],
        )
    with pytest.raises(TypeError, match="SpotFundsPositionLimitEntry.limit"):
        engine.configure().spot_funds(
            policies.SpotFundsBuilder.NAME,
            position_limits=[
                policies.SpotFundsPositionLimitEntry(account_id, "AAPL", "bad")  # type: ignore[arg-type]
            ],
        )

    adjustment = openpit.AccountAdjustment(
        operation=openpit.AccountAdjustmentBalanceOperation(asset="USD"),
        amount=openpit.AccountAdjustmentAmount(
            balance=openpit.param.AdjustmentAmount.absolute(
                openpit.param.PositionSize("1000")
            )
        ),
    )
    assert engine.apply_account_adjustment(account_id, [adjustment]).ok
    result = engine.execute_pre_trade(
        order=conftest.make_order(
            account_id=account_id,
            trade_amount=openpit.param.TradeAmount.quantity("4"),
        )
    )
    assert result.ok
    assert result.reservation is not None
    result.reservation.rollback()


@pytest.mark.unit
def test_configurator_rejects_obsolete_tuple_and_string_inputs() -> None:
    policies = openpit.pretrade.policies
    _, instrument_id = _market_data()
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_rate_limit().broker_barriers(
                policies.RateLimitBrokerBarrier(limit=_rate_limit(1))
            )
        )
        .builtin(
            policies.build_order_size_limit().broker_barrier(
                policies.OrderSizeBrokerBarrier(
                    limit=_order_size_limit("100"),
                )
            )
        )
        .builtin(
            policies.build_pnl_bounds_killswitch().broker_barriers(
                policies.PnlBoundsBrokerBarrier(
                    settlement_asset=openpit.param.Asset("USD"),
                    lower_bound=openpit.param.Pnl("-100"),
                )
            )
        )
        .builtin(policies.build_spot_funds())
        .build()
    )
    configurator = engine.configure()

    with pytest.raises(TypeError, match="RateLimitBrokerBarrier"):
        configurator.rate_limit(
            policies.RateLimitBuilder.NAME, broker_barriers=[(1, 60_000_000_000)]
        )
    with pytest.raises(TypeError, match="OrderSizeBrokerBarrier"):
        configurator.order_size_limit(
            policies.OrderSizeLimitBuilder.NAME,
            broker=_order_size_limit("1"),
        )
    with pytest.raises(TypeError, match="PnlBoundsBrokerBarrier"):
        configurator.pnl_bounds_killswitch(
            policies.PnlBoundsKillswitchBuilder.NAME,
            broker_barriers=[object()],
        )
    with pytest.raises(TypeError, match="PnlBoundsAccountAssetBarrierUpdate"):
        configurator.pnl_bounds_killswitch(
            policies.PnlBoundsKillswitchBuilder.NAME,
            account_barriers=[
                policies.PnlBoundsAccountAssetBarrier(
                    barrier=policies.PnlBoundsBrokerBarrier(
                        settlement_asset=openpit.param.Asset("USD"),
                        lower_bound=openpit.param.Pnl("-10"),
                    ),
                    account_id=openpit.param.AccountId.from_int(99224416),
                    initial_pnl=openpit.param.Pnl("0"),
                )
            ],
        )
    with pytest.raises(TypeError, match="SpotFundsPnlBoundsBarrier"):
        configurator.spot_funds_pnl_bounds_killswitch(
            policies.SpotFundsBuilder.NAME,
            global_barriers=[object()],
        )
    with pytest.raises(TypeError, match="SpotFundsPnlBoundsAccountBarrier"):
        configurator.spot_funds_pnl_bounds_killswitch(
            policies.SpotFundsBuilder.NAME,
            account_barriers=[object()],
        )
    with pytest.raises(TypeError, match="SpotFundsPricingSource"):
        configurator.spot_funds(policies.SpotFundsBuilder.NAME, pricing_source="Mark")
    with pytest.raises(TypeError, match="SpotFundsOverrideEntry"):
        configurator.spot_funds(
            policies.SpotFundsBuilder.NAME,
            overrides=[(object(), None, None, 10)],
        )
    with pytest.raises(
        TypeError,
        match=r"expected openpit\.pretrade\.policies\.SpotFundsOverride",
    ):
        configurator.spot_funds(
            policies.SpotFundsBuilder.NAME,
            overrides=[
                policies.SpotFundsOverrideEntry(
                    target=policies.SpotFundsOverrideTargetInstrument(
                        instrument=instrument_id,
                    ),
                    override=object(),  # type: ignore[arg-type]
                )
            ],
        )


@pytest.mark.unit
def test_configurator_reports_domain_validation_errors() -> None:
    policies = openpit.pretrade.policies
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_rate_limit().broker_barriers(
                policies.RateLimitBrokerBarrier(limit=_rate_limit(1))
            )
        )
        .build()
    )

    with pytest.raises(openpit.PolicyConfigureError) as caught:
        engine.configure().rate_limit(
            policies.RateLimitBuilder.NAME,
            broker_barriers=[
                policies.RateLimitBrokerBarrier(
                    limit=policies.RateLimit(
                        max_orders=1,
                        window=datetime.timedelta(0),
                    )
                ),
            ],
        )
    assert caught.value.kind == openpit.ConfigureErrorKind.VALIDATION


@pytest.mark.unit
def test_pnl_bounds_builder_rejects_wrong_broker_barrier_type() -> None:
    policies = openpit.pretrade.policies
    with pytest.raises(TypeError, match="PnlBoundsBrokerBarrier"):
        (
            openpit.Engine.builder()
            .no_sync()
            .builtin(policies.build_pnl_bounds_killswitch().broker_barriers(object()))
            .build()
        )


@pytest.mark.unit
def test_spot_funds_pnl_bounds_builder_rejects_wrong_barrier_types() -> None:
    policies = openpit.pretrade.policies
    with pytest.raises(TypeError, match="SpotFundsPnlBoundsBarrier"):
        (
            openpit.Engine.builder()
            .no_sync()
            .builtin(
                policies.build_spot_funds_pnl_bounds_killswitch().global_barriers(
                    object()
                )
            )
            .build()
        )
    with pytest.raises(TypeError, match="SpotFundsPnlBoundsAccountGroupBarrier"):
        (
            openpit.Engine.builder()
            .no_sync()
            .builtin(
                policies.build_spot_funds_pnl_bounds_killswitch().account_group_barriers(
                    object()
                )
            )
            .build()
        )
    with pytest.raises(TypeError, match="SpotFundsPnlBoundsAccountBarrier"):
        (
            openpit.Engine.builder()
            .no_sync()
            .builtin(
                policies.build_spot_funds_pnl_bounds_killswitch().account_barriers(
                    object()
                )
            )
            .build()
        )


@pytest.mark.unit
def test_spot_funds_pnl_bounds_builder_requires_a_barrier() -> None:
    policies = openpit.pretrade.policies
    with pytest.raises(
        ValueError, match="^spot funds P&L bounds require at least one barrier$"
    ):
        (
            openpit.Engine.builder()
            .no_sync()
            .builtin(policies.build_spot_funds_pnl_bounds_killswitch())
            .build()
        )


@pytest.mark.unit
def test_spot_funds_override_rejects_unknown_target_entity() -> None:
    policies = openpit.pretrade.policies
    service, _ = _market_data()
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(
            policies.build_spot_funds().market_data(
                service,
                global_slippage_bps=100,
            )
        )
        .build()
    )

    with pytest.raises(
        TypeError,
        match=r"SpotFundsOverrideEntry\.target must be one of",
    ):
        engine.configure().spot_funds(
            policies.SpotFundsBuilder.NAME,
            overrides=[
                policies.SpotFundsOverrideEntry(
                    target=object(),  # type: ignore[arg-type]
                    override=policies.SpotFundsOverride(slippage_bps=10),
                )
            ],
        )


@pytest.mark.unit
@pytest.mark.parametrize("keep_cost", [True, False])
def test_short_proceeds_cost_survives_restart(keep_cost: bool) -> None:
    policies = openpit.pretrade.policies
    account = openpit.param.AccountId.from_int(99224430)
    service, _ = _market_data()
    fx = service.register(openpit.Instrument("EUR", "USD"))

    def quote(rate: str) -> None:
        service.push(fx, openpit.marketdata.Quote(mark=rate), datetime.timedelta())

    def engine() -> openpit.Engine:
        result = (
            openpit.Engine.builder()
            .no_sync()
            .builtin(
                policies.build_spot_funds().market_data(service, global_slippage_bps=0),
            )
            .build()
        )
        result.accounts().set_currency(account, openpit.param.Asset("USD"))
        return result

    def fill(
        target: openpit.Engine, side: openpit.param.Side
    ) -> openpit.pretrade.PostTradeResult:
        return target.apply_execution_report(
            report=openpit.ExecutionReport(
                operation=openpit.ExecutionReportOperation(
                    instrument=openpit.Instrument("AAPL", "EUR"),
                    side=side,
                    account_id=account,
                ),
                fill=openpit.ExecutionReportFillDetails(
                    lock=openpit.pretrade.Lock(
                        entries=[
                            (
                                openpit.pretrade.DEFAULT_POLICY_GROUP_ID,
                                openpit.param.Price("100"),
                            )
                        ]
                    ),
                    last_trade=openpit.param.Trade(
                        price=openpit.param.Price("100"),
                        quantity=openpit.param.Quantity("1"),
                    ),
                    reserved_amount_before=openpit.param.TradeAmount.quantity(0),
                    is_final=True,
                ),
            )
        )

    quote("1.10")
    first = fill(engine(), openpit.param.Side.SELL)
    entry = next(
        outcome.entry
        for outcome in first.account_adjustments
        if outcome.entry.asset == "AAPL" and outcome.entry.short_proceeds is not None
    )
    proceeds = entry.short_proceeds
    assert proceeds is not None
    assert proceeds.cost_basis == openpit.param.CashFlow("110")
    assert proceeds.amount.absolute == openpit.param.PositionSize("100")
    assert entry.average_entry_price == openpit.param.Price("110")

    assert entry.balance is not None
    restarted = engine()
    seeded = restarted.apply_account_adjustment(
        account_id=account,
        adjustments=[
            openpit.AccountAdjustment(
                operation=openpit.account_adjustment.BalanceOperation(
                    asset=openpit.param.Asset(entry.asset),
                    average_entry_price=entry.average_entry_price,
                    short_proceeds=openpit.account_adjustment.ShortProceeds(
                        currency=openpit.param.Asset(proceeds.currency),
                        amount=openpit.param.AdjustmentAmount.absolute(
                            proceeds.amount.absolute
                        ),
                        cost_basis=proceeds.cost_basis if keep_cost else None,
                    ),
                ),
                amount=openpit.account_adjustment.Amount(
                    balance=openpit.param.AdjustmentAmount.absolute(
                        entry.balance.absolute
                    )
                ),
            )
        ],
    )
    assert seeded.ok
    quote("1.20")
    covered = fill(restarted, openpit.param.Side.BUY)
    assert len(covered.account_pnls) == 1
    pnl = covered.account_pnls[0]
    if keep_cost:
        assert pnl.halt_reason is None
        assert pnl.pnl is not None
        # Short: 110 - 120 = -10; proceeds: 120 - 110 = +10.
        assert pnl.pnl.delta == openpit.param.Pnl("0")
        assert pnl.pnl.absolute == openpit.param.Pnl("0")
    else:
        assert pnl.pnl is None
        assert pnl.halt_reason == openpit.pretrade.PnlHaltReason.MISSING_COST_BASIS
    released = next(
        outcome.entry.short_proceeds
        for outcome in covered.account_adjustments
        if outcome.entry.short_proceeds is not None
    )
    assert released.amount.absolute == openpit.param.PositionSize("0")
    assert released.cost_basis is None
