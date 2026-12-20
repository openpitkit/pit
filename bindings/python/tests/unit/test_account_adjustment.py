import openpit
import pytest


@pytest.mark.unit
def test_balance_operation_construction() -> None:
    operation = openpit.AccountAdjustmentBalanceOperation(
        asset="USD",
        average_entry_price=openpit.param.Price(1),
        realized_pnl=openpit.param.Pnl("12.5"),
    )
    halted = openpit.AccountAdjustmentBalanceOperation(
        asset="AAPL",
        realized_pnl=openpit.pretrade.PnlHaltReason.MISSING_COST_BASIS,
    )

    assert operation.asset == "USD"
    assert str(operation.average_entry_price) == "1"
    assert str(operation.realized_pnl) == "12.5"
    assert halted.realized_pnl == openpit.pretrade.PnlHaltReason.MISSING_COST_BASIS


@pytest.mark.unit
def test_balance_operation_carries_short_proceeds_correction() -> None:
    proceeds = openpit.account_adjustment.ShortProceeds(
        currency=openpit.param.Asset("USD"),
        amount=openpit.param.AdjustmentAmount.absolute(
            openpit.param.PositionSize("250")
        ),
    )
    operation = openpit.account_adjustment.BalanceOperation(
        asset=openpit.param.Asset("AAPL"),
        short_proceeds=proceeds,
    )
    plain = openpit.account_adjustment.BalanceOperation(
        asset=openpit.param.Asset("AAPL"),
    )

    assert plain.short_proceeds is None
    assert operation.short_proceeds is not None
    assert operation.short_proceeds.currency == "USD"
    assert operation.short_proceeds.amount.is_absolute
    assert str(operation.short_proceeds.amount.as_absolute) == "250"
    assert "short_proceeds=" in repr(operation)
    with pytest.raises(TypeError):
        openpit.account_adjustment.BalanceOperation(
            asset=openpit.param.Asset("AAPL"),
            short_proceeds="USD",  # type: ignore[arg-type]
        )


@pytest.mark.unit
def test_account_pnl_operation_round_trips_value_and_halt() -> None:
    value = openpit.AccountAdjustmentAccountPnlOperation(
        state=openpit.param.Pnl("12.5"),
    )
    halted = openpit.AccountAdjustmentAccountPnlOperation(
        state=openpit.pretrade.PnlHaltReason.MISSING_FX,
    )

    assert str(value.state) == "12.5"
    assert halted.state == openpit.pretrade.PnlHaltReason.MISSING_FX
    assert "state=" in repr(value)
    assert not hasattr(value, "pnl")


@pytest.mark.unit
def test_account_pnl_operation_rejects_obsolete_pnl_keyword() -> None:
    with pytest.raises(TypeError):
        openpit.AccountAdjustmentAccountPnlOperation(
            pnl=openpit.param.Pnl("12.5"),  # type: ignore[call-arg]
        )


@pytest.mark.unit
def test_position_operation_construction() -> None:
    operation = openpit.AccountAdjustmentPositionOperation(
        instrument=openpit.Instrument(
            "AAPL",
            "USD",
        ),
        collateral_asset="USD",
        average_entry_price=openpit.param.Price(100),
        mode=openpit.param.PositionMode.HEDGED,
        leverage=openpit.param.Leverage.from_int(10),
    )

    assert operation.instrument.underlying_asset == "AAPL"
    assert operation.collateral_asset == "USD"
    assert operation.mode is openpit.param.PositionMode.HEDGED
    assert operation.leverage.value == 10.0


@pytest.mark.unit
def test_position_operation_accepts_leverage_value_object() -> None:
    operation = openpit.AccountAdjustmentPositionOperation(
        instrument=openpit.Instrument(
            "AAPL",
            "USD",
        ),
        collateral_asset="USD",
        average_entry_price=openpit.param.Price(100),
        mode=openpit.param.PositionMode.HEDGED,
        leverage=openpit.param.Leverage(10.1),
    )

    assert operation.leverage is not None
    assert operation.leverage.value == pytest.approx(10.1)


@pytest.mark.unit
def test_position_operation_accepts_plain_multiplier_int_leverage() -> None:
    operation = openpit.AccountAdjustmentPositionOperation(
        instrument=openpit.Instrument(
            "AAPL",
            "USD",
        ),
        collateral_asset="USD",
        average_entry_price=openpit.param.Price(100),
        mode=openpit.param.PositionMode.HEDGED,
        leverage=10,
    )

    assert operation.leverage is not None
    assert operation.leverage.value == pytest.approx(10.0)


@pytest.mark.unit
def test_position_operation_accepts_plain_multiplier_float_leverage() -> None:
    operation = openpit.AccountAdjustmentPositionOperation(
        instrument=openpit.Instrument(
            "AAPL",
            "USD",
        ),
        collateral_asset="USD",
        average_entry_price=openpit.param.Price(100),
        mode=openpit.param.PositionMode.HEDGED,
        leverage=10.1,
    )

    assert operation.leverage is not None
    assert operation.leverage.value == pytest.approx(10.1)


@pytest.mark.unit
def test_position_operation_rejects_bool_leverage() -> None:
    with pytest.raises(
        TypeError, match="leverage must be openpit.param.Leverage, int, or float"
    ):
        openpit.AccountAdjustmentPositionOperation(
            instrument=openpit.Instrument(
                "AAPL",
                "USD",
            ),
            collateral_asset="USD",
            average_entry_price=openpit.param.Price(100),
            mode=openpit.param.PositionMode.HEDGED,
            leverage=True,  # type: ignore[arg-type]
        )


@pytest.mark.unit
def test_position_operation_rejects_non_wrapper_instrument() -> None:
    with pytest.raises(TypeError, match="instrument must be openpit.core.Instrument"):
        openpit.AccountAdjustmentPositionOperation(
            instrument=object(),  # type: ignore[arg-type]
            collateral_asset="USD",
            average_entry_price=openpit.param.Price(100),
            mode=openpit.param.PositionMode.HEDGED,
            leverage=10,
        )


@pytest.mark.unit
def test_account_adjustment_optional_defaults() -> None:
    adjustment = openpit.AccountAdjustment()

    assert adjustment.operation is None
    assert adjustment.amount is None
    assert adjustment.bounds is None


@pytest.mark.unit
def test_account_adjustment_amount_sparse_optional_fields() -> None:
    amount = openpit.AccountAdjustmentAmount(
        balance=openpit.param.AdjustmentAmount.absolute(openpit.param.PositionSize("5"))
    )

    assert amount.balance is not None
    assert amount.balance.is_absolute
    assert amount.balance.as_absolute is not None
    assert str(amount.balance.as_absolute) == "5"
    assert amount.held is None
    assert amount.incoming is None


@pytest.mark.unit
def test_account_adjustment_bounds_sparse_optional_fields() -> None:
    bounds = openpit.AccountAdjustmentBounds(
        incoming_lower=openpit.param.PositionSize("-2")
    )

    assert str(bounds.incoming_lower) == "-2"
    assert bounds.balance_upper is None
    assert bounds.held_upper is None


@pytest.mark.unit
def test_wrong_operation_type_rejected() -> None:
    with pytest.raises(TypeError):
        openpit.AccountAdjustment(operation=openpit.Order())  # type: ignore[arg-type]


@pytest.mark.unit
def test_wrong_amount_type_rejected() -> None:
    with pytest.raises(TypeError):
        openpit.AccountAdjustment(amount=openpit.OrderMargin())  # type: ignore[arg-type]


@pytest.mark.unit
def test_wrong_bounds_type_rejected() -> None:
    with pytest.raises(TypeError):
        openpit.AccountAdjustment(bounds=openpit.OrderPosition())  # type: ignore[arg-type]


@pytest.mark.unit
def test_position_mode_values() -> None:
    assert openpit.param.PositionMode.NETTING.value == "netting"
    assert openpit.param.PositionMode.HEDGED.value == "hedged"


@pytest.mark.unit
def test_adjustment_amount_delta() -> None:
    value = openpit.param.AdjustmentAmount.delta(openpit.param.PositionSize("-1"))

    assert value.is_delta
    assert value.as_delta is not None
    assert str(value.as_delta) == "-1"


@pytest.mark.unit
def test_adjustment_amount_absolute() -> None:
    value = openpit.param.AdjustmentAmount.absolute(openpit.param.PositionSize("8"))

    assert value.is_absolute
    assert value.as_absolute is not None
    assert str(value.as_absolute) == "8"


@pytest.mark.unit
def test_repr_and_basic_property_access() -> None:
    adjustment = openpit.AccountAdjustment(
        operation=openpit.AccountAdjustmentBalanceOperation(
            asset="USD",
        ),
        amount=openpit.AccountAdjustmentAmount(
            incoming=openpit.param.AdjustmentAmount.delta(
                openpit.param.PositionSize("1")
            )
        ),
    )

    assert "AccountAdjustment(" in repr(adjustment)
    assert adjustment.operation.asset == "USD"
    assert adjustment.amount.incoming.is_delta
    assert adjustment.amount.incoming.as_delta is not None
    assert str(adjustment.amount.incoming.as_delta) == "1"


@pytest.mark.unit
@pytest.mark.parametrize("cost", [None, "-332"])
def test_short_proceeds_preserve_cost_basis(cost: str | None) -> None:
    basis = None if cost is None else openpit.param.CashFlow(cost)
    proceeds = openpit.account_adjustment.ShortProceeds(
        currency=openpit.param.Asset("EUR"),
        amount=openpit.param.AdjustmentAmount.absolute(
            openpit.param.PositionSize("100")
        ),
        cost_basis=basis,
    )
    operation = openpit.account_adjustment.BalanceOperation(
        asset=openpit.param.Asset("AAPL"),
        short_proceeds=proceeds,
    )
    adjustment = openpit.AccountAdjustment(operation=operation)
    for value in (
        proceeds,
        operation.short_proceeds,
        adjustment.operation.short_proceeds,
    ):
        assert value is not None
        assert value.cost_basis == basis
        assert "cost_basis=" in repr(value)
        if cost is not None:
            assert cost in repr(value)
    implicit = openpit.account_adjustment.ShortProceeds(
        currency=openpit.param.Asset("EUR"),
        amount=proceeds.amount,
    )
    assert implicit.cost_basis is None
    outcome = openpit.pretrade.ShortProceedsOutcome(
        currency="EUR",
        amount=openpit.pretrade.OutcomeAmount(delta="100", absolute="100"),
        cost_basis=basis,
    )
    copied = openpit.pretrade.AccountOutcomeEntry(
        asset="AAPL", short_proceeds=outcome
    ).short_proceeds
    assert copied is not None
    assert copied.cost_basis == basis
    assert "cost_basis=" in repr(copied)
