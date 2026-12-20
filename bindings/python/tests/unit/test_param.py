import operator
from decimal import Decimal, localcontext
from time import thread_time

import openpit
import pytest

_MONEY_TYPES = (
    "Price",
    "Quantity",
    "Volume",
    "PositionSize",
    "Pnl",
    "Fee",
    "CashFlow",
    "Notional",
)


class _IndexedFloat(float):
    def __index__(self) -> int:
        return 1


@pytest.mark.unit
@pytest.mark.parametrize("type_name", _MONEY_TYPES)
@pytest.mark.parametrize("value", [1.5, 2.0, float("nan"), _IndexedFloat(2.0)])
def test_money_constructor_rejects_float(type_name: str, value: float) -> None:
    constructor = getattr(openpit.param, type_name)
    message = f"{type_name} must be a {type_name}, Decimal, str, or int"
    with pytest.raises(TypeError, match=message):
        constructor(value)


@pytest.mark.unit
@pytest.mark.parametrize("type_name", _MONEY_TYPES)
@pytest.mark.parametrize("value", [2.0, _IndexedFloat(2.0)])
def test_money_from_int_rejects_float(type_name: str, value: float) -> None:
    constructor = getattr(openpit.param, type_name)
    with pytest.raises(TypeError, match=f"{type_name}.from_int expects an integer"):
        constructor.from_int(value)


@pytest.mark.unit
@pytest.mark.parametrize("value", [1.5, _IndexedFloat(2.0)])
def test_money_order_field_rejects_float(value: float) -> None:
    arguments = dict(
        instrument=openpit.Instrument("AAPL", "USD"),
        side=openpit.param.Side.BUY,
        trade_amount=openpit.param.TradeAmount.quantity("1"),
        account_id=openpit.param.AccountId.from_int(1),
    )
    with pytest.raises(TypeError, match="Price must be a Price, Decimal, str, or int"):
        openpit.OrderOperation(**arguments, price=value)


@pytest.mark.unit
def test_money_margin_notional_rejects_float() -> None:
    with pytest.raises(
        TypeError, match="Notional must be a Notional, Decimal, str, or int"
    ):
        openpit.param.Leverage(10).calculate_margin_required(1.5)


@pytest.mark.unit
@pytest.mark.parametrize("type_name", _MONEY_TYPES)
@pytest.mark.parametrize("value", [1.5, _IndexedFloat(2.0)])
@pytest.mark.parametrize("operation", ["mul", "rmul", "div", "mod"])
def test_money_arithmetic_rejects_float(
    type_name: str, value: float, operation: str
) -> None:
    money = getattr(openpit.param, type_name)("6")
    with pytest.raises(TypeError, match="unsupported operand"):
        if operation == "mul":
            operator.mul(money, value)
        elif operation == "rmul":
            operator.mul(value, money)
        elif operation == "div":
            operator.truediv(money, value)
        else:
            operator.mod(money, value)


@pytest.mark.unit
@pytest.mark.parametrize("type_name", _MONEY_TYPES)
def test_money_float_conversion_is_absent(type_name: str) -> None:
    money = getattr(openpit.param, type_name)("1.5")
    with pytest.raises(TypeError):
        float(money)


@pytest.mark.unit
@pytest.mark.parametrize("type_name", _MONEY_TYPES)
@pytest.mark.parametrize("factory", ["from_float", "from_float_rounded"])
def test_money_float_factory_is_absent(type_name: str, factory: str) -> None:
    assert not hasattr(getattr(openpit.param, type_name), factory)


@pytest.mark.unit
@pytest.mark.parametrize("type_name", _MONEY_TYPES)
def test_money_constructor_accepts_same_type(type_name: str) -> None:
    constructor = getattr(openpit.param, type_name)
    assert str(constructor(constructor("1.5"))) == "1.5"


@pytest.mark.unit
@pytest.mark.parametrize("value", [1.5, "1.5", Decimal("1.5"), 1])
def test_trade_requires_price_and_quantity_instances(value: object) -> None:
    price = openpit.param.Price("1")
    quantity = openpit.param.Quantity("1")
    with pytest.raises(TypeError, match="is not an instance of 'Price'"):
        openpit.param.Trade(price=value, quantity=quantity)  # type: ignore[arg-type]
    with pytest.raises(TypeError, match="is not an instance of 'Quantity'"):
        openpit.param.Trade(price=price, quantity=value)  # type: ignore[arg-type]


@pytest.mark.unit
def test_param_types_are_exported_from_openpit_and_param_module() -> None:
    names = [
        "AccountId",
        "AccountIdError",
        "Asset",
        "Side",
        "PositionSide",
        "PositionEffect",
        "FillType",
        "Quantity",
        "Price",
        "Pnl",
        "Fee",
        "MonetaryAmount",
        "Volume",
        "CashFlow",
        "PositionSize",
        "Leverage",
        "Kind",
        "RoundingStrategy",
    ]

    for name in names:
        assert hasattr(openpit.param, name)

    root_only_param = [
        "AccountId",
        "Asset",
        "Side",
        "PositionSide",
        "PositionEffect",
        "FillType",
        "Quantity",
        "Price",
        "Pnl",
        "Fee",
        "Volume",
        "CashFlow",
        "PositionSize",
        "Kind",
        "RoundingStrategy",
    ]
    for name in root_only_param:
        assert not hasattr(openpit, name)

    assert hasattr(openpit, "Leverage")
    assert hasattr(openpit, "MonetaryAmount")


@pytest.mark.unit
def test_account_id_constructors() -> None:
    from_int = openpit.param.AccountId.from_int(12345)
    from_string = openpit.param.AccountId.from_string("my-account")

    assert from_int.value == 12345
    assert openpit.param.AccountId.from_int(12345).value == from_int.value
    assert openpit.param.AccountId.from_string("my-account").value == from_string.value
    assert from_int.value != from_string.value

    with pytest.raises(
        openpit.param.AccountIdError, match="account id string must not be empty"
    ):
        openpit.param.AccountId.from_string("")
    with pytest.raises(
        openpit.param.AccountIdError, match="account id string must not be empty"
    ):
        openpit.param.AccountId.from_string("   ")

    # from_int and from_string of the same numeric string are NOT equal.
    assert (
        openpit.param.AccountId.from_int(99224416).value
        != openpit.param.AccountId.from_string("99224416").value
    )


@pytest.mark.unit
def test_account_id_equality_uses_domain_value() -> None:
    account = openpit.param.AccountId.from_int(12345)
    same_account = openpit.param.AccountId.from_int(12345)
    other_account = openpit.param.AccountId.from_int(54321)

    assert account == same_account
    assert account != other_account
    assert account != 12345
    assert len({account, same_account, other_account}) == 2


@pytest.mark.unit
def test_param_types_have_rust_like_module_paths() -> None:
    assert openpit.param.AccountId.__module__ == "openpit.param"
    assert openpit.param.Side.__module__ == "openpit.param"
    assert openpit.param.PositionSide.__module__ == "openpit.param"
    assert openpit.param.PositionEffect.__module__ == "openpit.param"
    assert openpit.param.FillType.__module__ == "openpit.param"
    assert openpit.param.Quantity.__module__ == "openpit.param"
    assert openpit.param.Price.__module__ == "openpit.param"
    assert openpit.param.Pnl.__module__ == "openpit.param"
    assert openpit.param.Fee.__module__ == "openpit.param"
    assert openpit.param.MonetaryAmount.__module__ == "openpit.param"
    assert openpit.param.Volume.__module__ == "openpit.param"
    assert openpit.param.CashFlow.__module__ == "openpit.param"
    assert openpit.param.PositionSize.__module__ == "openpit.param"
    assert openpit.Leverage.__module__ == "openpit.param"
    assert openpit.param.Kind.__module__ == "openpit.param"
    assert openpit.param.RoundingStrategy.__module__ == "openpit.param"


@pytest.mark.unit
def test_param_numeric_wrappers_accept_and_validate_values() -> None:
    assert str(openpit.param.Quantity("10.5")) == "10.5"
    assert str(openpit.param.Price(123)) == "123"
    assert str(openpit.param.Pnl("-1.25")) == "-1.25"
    assert str(openpit.param.Fee("0.01")) == "0.01"
    assert str(openpit.param.Volume(42)) == "42"
    assert str(openpit.param.CashFlow("-99.9")) == "-99.9"
    assert str(openpit.param.PositionSize("-7")) == "-7"

    with pytest.raises(ValueError, match="value must be non-negative for Quantity"):
        openpit.param.Quantity("-1")
    with pytest.raises(ValueError, match="value must be non-negative for Volume"):
        openpit.param.Volume("-1")


@pytest.mark.unit
@pytest.mark.parametrize(
    "value",
    [
        "999999999999999999999.000000000000000001",
        "0.00000000000000000000000000001",
    ],
)
def test_param_exact_constructors_reject_precision_loss(value: str) -> None:
    for constructor in (openpit.param.PositionSize, openpit.param.Quantity):
        with pytest.raises(ValueError, match="invalid format"):
            constructor(value)
        with pytest.raises(ValueError, match="invalid format"):
            constructor(Decimal(value))


@pytest.mark.unit
@pytest.mark.parametrize(
    "entry_point", ["constructor", "from_decimal", "from_decimal_rounded"]
)
@pytest.mark.parametrize(
    "type_name,value,expected",
    [
        ("Quantity", "1E+3", "1000"),
        ("Quantity", "1.5E+3", "1500"),
        ("Quantity", "0.0000001", "0.0000001"),
        ("Quantity", "0E+5", "0"),
        ("Quantity", "0E+1000000000", "0"),
        ("Quantity", "0E+999999999999999999", "0"),
        ("Pnl", "-7E+2", "-700"),
    ],
)
def test_param_decimal_exponents_are_exact(
    entry_point: str, type_name: str, value: str, expected: str
) -> None:
    constructor = getattr(openpit.param, type_name)
    decimal = Decimal(value)
    started = thread_time()
    if entry_point == "constructor":
        result = constructor(decimal)
    elif entry_point == "from_decimal":
        result = constructor.from_decimal(decimal)
    else:
        result = constructor.from_decimal_rounded(decimal, 7, "down")
    assert str(result) == expected
    if value in ("0E+1000000000", "0E+999999999999999999"):
        assert thread_time() - started < 1


@pytest.mark.unit
def test_param_decimal_lowercase_exponent_is_exact() -> None:
    with localcontext() as context:
        context.capitals = 0
        assert str(openpit.param.Quantity(Decimal("1.5E+3"))) == "1500"


@pytest.mark.unit
@pytest.mark.parametrize(
    "entry_point", ["constructor", "from_decimal", "from_decimal_rounded"]
)
def test_param_decimal_subclass_preserves_stored_value(entry_point: str) -> None:
    class Money(Decimal):
        def __str__(self) -> str:
            return f"{self:.2f}"

    class WrongFiniteness(Decimal):
        def is_finite(self) -> bool:
            return False

    for decimal_type in (Money, WrongFiniteness):
        decimal = decimal_type("1.005")
        if entry_point == "constructor":
            result = openpit.param.Quantity(decimal)
        elif entry_point == "from_decimal":
            result = openpit.param.Quantity.from_decimal(decimal)
        else:
            result = openpit.param.Quantity.from_decimal_rounded(
                decimal, 3, "MidpointNearestEven"
            )
        assert str(result) == "1.005"


@pytest.mark.unit
@pytest.mark.parametrize("entry_point", ["constructor", "from_decimal"])
def test_param_decimal_subclass_cannot_hide_wider_scale(entry_point: str) -> None:
    class NormalizedDecimal(Decimal):
        def __str__(self) -> str:
            return str(self.normalize())

    decimal = NormalizedDecimal("1." + "0" * 29)
    quantity = openpit.param.Quantity
    with pytest.raises(openpit.param.ParamError, match="invalid format"):
        if entry_point == "constructor":
            quantity(decimal)
        else:
            quantity.from_decimal(decimal)
    assert str(quantity.from_decimal_rounded(decimal, 3, "down")) == "1.000"


@pytest.mark.unit
@pytest.mark.parametrize(
    "value",
    [
        "79228162514264337593543950336",
        "1E+29",
        "1E+1000000000",
        "1" + "0" * 39,
        "NaN",
        "sNaN",
        "Infinity",
    ],
)
def test_param_decimal_inputs_reject_invalid_representation(value: str) -> None:
    decimal = Decimal(value)
    quantity = openpit.param.Quantity
    started = thread_time()
    for construct in (
        quantity,
        quantity.from_decimal,
        lambda x: quantity.from_decimal_rounded(x, 2, "down"),
    ):
        with pytest.raises(openpit.param.ParamError) as error:
            construct(decimal)
        assert error.value.code == openpit.param.ParamErrorCode.INVALID_FORMAT
        assert str(decimal) in str(error.value)
    if value == "1E+1000000000":
        assert thread_time() - started < 1


@pytest.mark.unit
@pytest.mark.parametrize(
    ("text", "expected"),
    [
        ("0.0099999999999999999999999999999", "0.00"),
        ("1E-29", "0.00"),
        ("1E-4294967296", "0.00"),
        ("1." + "0" * 29, "1.00"),
    ],
)
def test_param_decimal_rounds_once(text: str, expected: str) -> None:
    quantity = openpit.param.Quantity
    value = Decimal(text)
    with pytest.raises(openpit.param.ParamError):
        quantity.from_decimal(value)
    assert str(quantity.from_decimal_rounded(value, 2, "down")) == expected
    assert str(quantity.from_string_rounded(text, 2, "down")) == expected


@pytest.mark.unit
def test_param_decimal_rounds_division_without_preparation() -> None:
    with localcontext() as context:
        context.prec = 40
        value = Decimal(1) / Decimal(365)
    result = openpit.param.Fee.from_decimal_rounded(value, 4, "MidpointNearestEven")
    assert str(result) == "0.0027"


@pytest.mark.unit
def test_implicit_numeric_input_never_uses_an_arbitrary_float_hook() -> None:
    from fractions import Fraction

    class Approximate:
        def __float__(self):
            raise AssertionError("implicit conversion invoked __float__")

    for value in (Fraction(1, 3), Approximate()):
        with pytest.raises(TypeError):
            openpit.param.Quantity(value)
        with pytest.raises(TypeError):
            openpit.param.Leverage(value)
        with pytest.raises(TypeError):
            openpit.param.Quantity(1) * value
    assert openpit.param.Leverage(value=1.1).value == 1.1
    assert openpit.param.Leverage.from_float(value=1.1).value == 1.1
    with pytest.raises(openpit.param.ParamError) as invalid:
        openpit.param.Leverage.from_int(value=6554)
    assert invalid.value.code == openpit.param.ParamErrorCode.INVALID_LEVERAGE


@pytest.mark.unit
@pytest.mark.parametrize(
    "value",
    ["1." + "0" * 5_000_000, "9" * 5_000_000],
    ids=["wide-scale", "wide-mantissa"],
)
def test_param_huge_decimal_rejection_is_bounded(value: str) -> None:
    decimal = Decimal(value)
    started = thread_time()
    with pytest.raises(openpit.param.ParamError, match="invalid format") as error:
        openpit.param.Quantity(decimal)
    assert len(str(error.value)) < 200
    assert value[:64] + "..." in str(error.value)
    assert thread_time() - started < 1


@pytest.mark.unit
@pytest.mark.parametrize(
    "type_name,value",
    [
        ("Quantity", 2**64),
        ("Quantity", 2**70 + 1),
        ("Pnl", -(2**70 + 1)),
        ("Quantity", 2**96 - 1),
    ],
)
def test_param_integer_constructors_are_exact(type_name: str, value: int) -> None:
    constructor = getattr(openpit.param, type_name)
    assert str(constructor(value)) == str(value)


@pytest.mark.unit
@pytest.mark.parametrize("entry_point", ["constructor", "from_int"])
@pytest.mark.parametrize("type_name", ["Quantity", "Pnl"])
@pytest.mark.parametrize(
    "value,message",
    [
        (2**96, "invalid format"),
        (2**127, "{type_name} integer is outside the core decimal range"),
        (2**200, "{type_name} integer is outside the core decimal range"),
    ],
)
def test_param_integer_constructors_reject_out_of_range(
    entry_point: str, type_name: str, value: int, message: str
) -> None:
    constructor = getattr(openpit.param, type_name)
    if entry_point == "from_int":
        constructor = constructor.from_int
    with pytest.raises(
        openpit.param.ParamError, match=message.format(type_name=type_name)
    ):
        constructor(value)


@pytest.mark.unit
@pytest.mark.parametrize("entry_point", ["constructor", "from_int"])
@pytest.mark.parametrize("type_name", ["Quantity", "Pnl"])
def test_param_int_subclass_preserves_stored_value(
    entry_point: str, type_name: str
) -> None:
    class ShiftedInt(int):
        def __rshift__(self, other: int) -> int:
            return 1

        def __index__(self) -> int:
            return 99

    constructor = getattr(openpit.param, type_name)
    if entry_point == "from_int":
        constructor = constructor.from_int
    assert str(constructor(ShiftedInt(1))) == "1"


@pytest.mark.unit
@pytest.mark.parametrize("entry_point", ["constructor", "from_int"])
def test_param_index_integer_is_exact(entry_point: str) -> None:
    class IndexInteger:
        def __index__(self) -> int:
            return 2**70 + 1

        def __float__(self) -> float:
            raise AssertionError("integer input must not be converted through float")

    constructor = openpit.param.Quantity
    if entry_point == "from_int":
        constructor = constructor.from_int
    assert str(constructor(IndexInteger())) == str(2**70 + 1)


@pytest.mark.unit
def test_param_index_error_propagates() -> None:
    class InvalidIndex:
        def __index__(self) -> int:
            raise RuntimeError("index conversion failed")

    with pytest.raises(RuntimeError, match="index conversion failed"):
        openpit.param.Quantity(InvalidIndex())


@pytest.mark.unit
@pytest.mark.parametrize("operation", ["mul", "rmul", "div", "mod"])
def test_param_arithmetic_rejects_decimal_operands(operation: str) -> None:
    quantity = openpit.param.Quantity("1")
    with pytest.raises(TypeError, match="unsupported operand"):
        if operation == "mul":
            quantity * Decimal("1.5")
        elif operation == "rmul":
            Decimal("1.5") * quantity
        elif operation == "div":
            quantity / Decimal("2")
        else:
            quantity % Decimal("2")


@pytest.mark.unit
def test_param_leverage_rejects_decimal() -> None:
    with pytest.raises(TypeError, match="leverage must be .*Leverage, int, or float"):
        openpit.param.Leverage(Decimal("2"))


@pytest.mark.unit
@pytest.mark.parametrize(
    "value",
    [
        "79228162514264337593543950335",
        "0.0000000000000000000000000001",
    ],
)
def test_param_exact_constructors_preserve_boundaries(value: str) -> None:
    for constructor in (openpit.param.PositionSize, openpit.param.Quantity):
        assert str(constructor(value)) == value


@pytest.mark.unit
@pytest.mark.parametrize(
    "entry_point", ["constructor", "from_decimal", "from_decimal_rounded"]
)
@pytest.mark.parametrize(
    "type_name,value,scale",
    [
        ("Quantity", "79228162514264337593543950335", 0),
        ("Pnl", "-79228162514264337593543950335", 0),
        ("Quantity", "0.0000000000000000000000000001", 28),
        ("Quantity", "7.9228162514264337593543950335", 28),
    ],
)
def test_param_decimal_constructors_preserve_boundaries(
    entry_point: str, type_name: str, value: str, scale: int
) -> None:
    constructor = getattr(openpit.param, type_name)
    decimal = Decimal(value)
    if entry_point == "constructor":
        result = constructor(decimal)
    elif entry_point == "from_decimal":
        result = constructor.from_decimal(decimal)
    else:
        result = constructor.from_decimal_rounded(decimal, scale, "MidpointNearestEven")
    assert str(result) == value


@pytest.mark.unit
def test_trade_amount_quantity_factory_accepts_all_supported_inputs() -> None:
    from_quantity = openpit.param.TradeAmount.quantity(openpit.param.Quantity("10.5"))
    from_str = openpit.param.TradeAmount.quantity("11.5")
    from_int = openpit.param.TradeAmount.quantity(12)
    from_decimal = openpit.param.TradeAmount.quantity(Decimal("13.25"))

    assert from_quantity.is_quantity
    assert from_quantity.as_quantity is not None
    assert str(from_quantity.as_quantity) == "10.5"

    assert from_str.is_quantity
    assert from_str.as_quantity is not None
    assert str(from_str.as_quantity) == "11.5"

    assert from_int.is_quantity
    assert from_int.as_quantity is not None
    assert str(from_int.as_quantity) == "12"

    assert from_decimal.is_quantity
    assert from_decimal.as_quantity is not None
    assert str(from_decimal.as_quantity) == "13.25"

    with pytest.raises(
        TypeError, match="Quantity must be a Quantity, Decimal, str, or int"
    ):
        openpit.param.TradeAmount.quantity(True)  # type: ignore[arg-type]


@pytest.mark.unit
def test_trade_amount_volume_factory_accepts_all_supported_inputs() -> None:
    from_volume = openpit.param.TradeAmount.volume(openpit.param.Volume("100.5"))
    from_str = openpit.param.TradeAmount.volume("101.5")
    from_int = openpit.param.TradeAmount.volume(102)
    from_decimal = openpit.param.TradeAmount.volume(Decimal("103.25"))

    assert from_volume.is_volume
    assert from_volume.as_volume is not None
    assert str(from_volume.as_volume) == "100.5"

    assert from_str.is_volume
    assert from_str.as_volume is not None
    assert str(from_str.as_volume) == "101.5"

    assert from_int.is_volume
    assert from_int.as_volume is not None
    assert str(from_int.as_volume) == "102"

    assert from_decimal.is_volume
    assert from_decimal.as_volume is not None
    assert str(from_decimal.as_volume) == "103.25"

    with pytest.raises(
        TypeError, match="Volume must be a Volume, Decimal, str, or int"
    ):
        openpit.param.TradeAmount.volume(True)  # type: ignore[arg-type]


@pytest.mark.unit
def test_param_directional_and_identifier_wrappers() -> None:
    asset = openpit.param.Asset("AAPL")
    side = openpit.param.Side.BUY
    position_side = openpit.param.PositionSide.LONG
    position_effect = openpit.param.PositionEffect.OPEN
    fill_type = openpit.param.FillType.TRADE

    assert asset == "AAPL"
    assert isinstance(asset, openpit.param.Asset)
    assert side.value == "BUY"
    assert isinstance(side, str)
    assert side.is_buy()
    assert side.opposite().value == "SELL"
    assert side.sign() == 1
    assert position_side.value == "LONG"
    assert position_side.opposite().value == "SHORT"
    assert position_effect.value == "OPEN"
    assert fill_type.value == "TRADE"

    with pytest.raises(ValueError, match="expected 'BUY' or 'SELL'"):
        openpit.param.Side("hold")
    with pytest.raises(ValueError, match="expected 'LONG' or 'SHORT'"):
        openpit.param.PositionSide("flat")
    with pytest.raises(ValueError, match="expected 'OPEN' or 'CLOSE'"):
        openpit.param.PositionEffect("flip")
    with pytest.raises(
        ValueError,
        match=(
            "expected 'TRADE', 'LIQUIDATION', 'AUTO_DELEVERAGE', 'SETTLEMENT'"
            ", or 'FUNDING'"
        ),
    ):
        openpit.param.FillType("manual")


@pytest.mark.unit
def test_asset_rejects_empty_or_whitespace() -> None:
    with pytest.raises(openpit.param.AssetError, match="asset must not be empty"):
        openpit.param.Asset("")
    with pytest.raises(openpit.param.AssetError, match="asset must not be empty"):
        openpit.param.Asset("  ")


@pytest.mark.unit
def test_param_notional_helpers_are_exposed() -> None:
    quantity = openpit.param.Quantity("8")
    price = openpit.param.Price("-100")
    requested_notional = price.calculate_volume(quantity)

    assert str(requested_notional) == "800"
    assert str(quantity.calculate_volume(price)) == "800"
    assert str(requested_notional.to_cash_flow_inflow()) == "800"
    assert str(requested_notional.to_cash_flow_outflow()) == "-800"
    assert requested_notional > openpit.param.Volume("700")
    assert requested_notional <= openpit.param.Volume("800")


@pytest.mark.unit
def test_param_numeric_wrappers_accept_decimal() -> None:
    assert str(openpit.param.Quantity(Decimal("10.5"))) == "10.5"
    assert str(openpit.param.Price(Decimal("185"))) == "185"
    assert str(openpit.param.Pnl(Decimal("-1.25"))) == "-1.25"
    assert str(openpit.param.Fee(Decimal("0.01"))) == "0.01"
    assert str(openpit.param.Volume(Decimal("42"))) == "42"
    assert str(openpit.param.CashFlow(Decimal("-99.9"))) == "-99.9"
    assert str(openpit.param.PositionSize(Decimal("-7"))) == "-7"


@pytest.mark.unit
def test_param_decimal_property_returns_decimal() -> None:
    quantity = openpit.param.Quantity("10.5")
    assert quantity.decimal == Decimal("10.5")
    assert isinstance(quantity.decimal, Decimal)


@pytest.mark.unit
def test_param_same_type_arithmetic() -> None:
    price_1 = openpit.param.Price("100")
    price_2 = openpit.param.Price("50")

    result = price_1 + price_2
    assert isinstance(result, openpit.param.Price)
    assert str(result) == "150"

    result = price_1 - price_2
    assert isinstance(result, openpit.param.Price)
    assert str(result) == "50"

    result = price_1 * 3
    assert isinstance(result, openpit.param.Price)
    assert str(result) == "300"

    result = 3 * price_1
    assert isinstance(result, openpit.param.Price)
    assert str(result) == "300"


@pytest.mark.unit
def test_param_cross_type_arithmetic_rejected() -> None:
    price = openpit.param.Price("100")
    quantity = openpit.param.Quantity("10")
    with pytest.raises(TypeError):
        price + quantity  # type: ignore[operator]
    with pytest.raises(TypeError):
        price - quantity  # type: ignore[operator]


@pytest.mark.unit
def test_param_division_rules() -> None:
    price_1 = openpit.param.Price("100")
    price_2 = openpit.param.Price("25")

    with pytest.raises(TypeError):
        _ = price_1 / price_2  # type: ignore[operator]

    result = price_1 / 4
    assert isinstance(result, openpit.param.Price)
    assert str(result) == "25"


@pytest.mark.unit
def test_param_comparison_operators() -> None:
    price_1 = openpit.param.Price("100")
    price_2 = openpit.param.Price("200")
    price_3 = openpit.param.Price("100")

    assert price_1 < price_2
    assert price_2 > price_1
    assert price_1 <= price_3
    assert price_1 >= price_3
    assert price_1 == price_3
    assert price_1 != price_2


@pytest.mark.unit
def test_param_hash() -> None:
    price_1 = openpit.param.Price("100")
    price_2 = openpit.param.Price("100")
    assert hash(price_1) == hash(price_2)

    values = {price_1, price_2}
    assert len(values) == 1


@pytest.mark.unit
def test_param_signed_neg() -> None:
    pnl = openpit.param.Pnl("-50")
    assert str(-pnl) == "50"


@pytest.mark.unit
def test_param_unsigned_no_neg() -> None:
    quantity = openpit.param.Quantity("10")
    with pytest.raises(TypeError):
        _ = -quantity  # type: ignore[operator]


@pytest.mark.unit
def test_param_bool() -> None:
    assert bool(openpit.param.Price("100"))
    assert not bool(openpit.param.Price.ZERO)


@pytest.mark.unit
def test_param_zero_constant() -> None:
    assert str(openpit.param.Price.ZERO) == "0"
    assert str(openpit.param.Quantity.ZERO) == "0"
    assert str(openpit.param.Volume.ZERO) == "0"
    assert str(openpit.param.Pnl.ZERO) == "0"
    assert str(openpit.param.Fee.ZERO) == "0"
    assert str(openpit.param.CashFlow.ZERO) == "0"
    assert str(openpit.param.PositionSize.ZERO) == "0"


@pytest.mark.unit
def test_param_repr_format() -> None:
    price = openpit.param.Price("185.5")
    assert repr(price) == "Price(Decimal('185.5'))"


@pytest.mark.unit
def test_param_to_json_value() -> None:
    price = openpit.param.Price("185.500")
    assert price.to_json_value() == "185.500"
    assert isinstance(price.to_json_value(), str)


@pytest.mark.unit
def test_param_domain_conversion_methods() -> None:
    quantity = openpit.param.Quantity("8")
    price = openpit.param.Price("-100")
    volume = price.calculate_volume(quantity)
    assert str(volume) == "800"

    assert str(volume.to_cash_flow_inflow()) == "800"
    assert str(volume.to_cash_flow_outflow()) == "-800"

    pnl = openpit.param.Pnl("-50")
    cash_flow = pnl.to_cash_flow()
    assert isinstance(cash_flow, openpit.param.CashFlow)
    assert str(cash_flow) == "-50"

    position_size = pnl.to_position_size()
    assert isinstance(position_size, openpit.param.PositionSize)
    assert str(position_size) == "-50"

    fee = openpit.param.Fee("3.18")
    pnl_from_fee = fee.to_pnl()
    assert isinstance(pnl_from_fee, openpit.param.Pnl)
    assert str(pnl_from_fee) == "-3.18"

    position_size_from_fee = fee.to_position_size()
    assert isinstance(position_size_from_fee, openpit.param.PositionSize)
    assert str(position_size_from_fee) == "-3.18"

    cash_flow_from_pnl = openpit.param.CashFlow.from_pnl(openpit.param.Pnl("1.25"))
    assert str(cash_flow_from_pnl) == "1.25"

    cash_flow_from_fee = openpit.param.CashFlow.from_fee(openpit.param.Fee("1.25"))
    assert str(cash_flow_from_fee) == "-1.25"

    volume_2 = openpit.param.Volume("6352.6125")
    price_2 = openpit.param.Price("42350.75")
    quantity_2 = volume_2.calculate_quantity(price_2)
    assert isinstance(quantity_2, openpit.param.Quantity)
    assert str(quantity_2) == "0.15"


@pytest.mark.unit
def test_param_position_size_domain_methods() -> None:
    position_size = openpit.param.PositionSize.from_quantity_and_side(
        openpit.param.Quantity("2"), "BUY"
    )
    assert str(position_size) == "2"

    position_size_sell = openpit.param.PositionSize.from_quantity_and_side(
        openpit.param.Quantity("2"), "SELL"
    )
    assert str(position_size_sell) == "-2"

    quantity, side = position_size.to_open_quantity()
    assert str(quantity) == "2"
    assert side == "BUY"

    quantity, side = position_size_sell.to_close_quantity()
    assert str(quantity) == "2"
    assert side == "BUY"

    result = position_size.checked_add_quantity(openpit.param.Quantity("1"), "SELL")
    assert str(result) == "1"


@pytest.mark.unit
def test_param_constant_classes_expose_stable_names() -> None:
    assert openpit.param.Kind.QUANTITY == "Quantity"
    assert openpit.param.Kind.CASH_FLOW == "CashFlow"
    assert openpit.param.Kind.POSITION_SIZE == "PositionSize"
    assert openpit.param.RoundingStrategy.DEFAULT == "MidpointNearestEven"
    assert openpit.param.RoundingStrategy.BANKER == "MidpointNearestEven"
    assert openpit.param.RoundingStrategy.CONSERVATIVE_PROFIT == "Down"
    assert openpit.param.RoundingStrategy.CONSERVATIVE_LOSS == "Down"


@pytest.mark.unit
def test_account_group_id_from_int() -> None:
    g = openpit.param.AccountGroupId.from_int(99224416)
    assert g.value == 99224416
    assert repr(g) == "AccountGroupId(value=99224416)"


@pytest.mark.unit
def test_account_group_id_from_int_rejects_reserved_default() -> None:
    with pytest.raises(ValueError):
        openpit.param.AccountGroupId.from_int(0)


@pytest.mark.unit
def test_account_group_id_from_int_rejects_out_of_range() -> None:
    with pytest.raises(OverflowError):
        openpit.param.AccountGroupId.from_int(-1)
    with pytest.raises(OverflowError):
        openpit.param.AccountGroupId.from_int(2**32)  # 4294967296


@pytest.mark.unit
def test_account_group_id_default_is_reserved_group() -> None:
    assert openpit.param.DEFAULT_ACCOUNT_GROUP.value == 0
    assert openpit.param.DEFAULT_ACCOUNT_GROUP == openpit.param.AccountGroupId.DEFAULT


@pytest.mark.unit
def test_account_group_id_from_string() -> None:
    g = openpit.param.AccountGroupId.from_string("desk-1")
    assert isinstance(g.value, int)
    assert g.value > 0

    with pytest.raises(ValueError):
        openpit.param.AccountGroupId.from_string("")


@pytest.mark.unit
def test_account_group_id_equality_and_hash() -> None:
    g1 = openpit.param.AccountGroupId.from_int(10)
    g2 = openpit.param.AccountGroupId.from_int(10)
    g3 = openpit.param.AccountGroupId.from_int(99)

    assert g1 == g2
    assert g1 != g3
    assert hash(g1) == hash(g2)
    assert hash(g1) != hash(g3)


@pytest.mark.unit
def test_monetary_amount_wraps_fee_and_currency() -> None:
    fee = openpit.param.Fee("0.25")
    amount = openpit.param.MonetaryAmount(amount=fee, currency="USD")

    assert amount.amount == fee
    assert amount.currency == openpit.param.Asset("USD")
    assert isinstance(amount.currency, openpit.param.Asset)
    assert openpit.MonetaryAmount is openpit.param.MonetaryAmount

    with pytest.raises(TypeError, match="amount must be openpit.param.Fee"):
        openpit.param.MonetaryAmount(
            amount=openpit.param.Pnl("0.25"),  # type: ignore[arg-type]
            currency="USD",
        )
    with pytest.raises(openpit.param.AssetError):
        openpit.param.MonetaryAmount(amount=fee, currency="")


@pytest.mark.unit
def test_monetary_amount_is_all_or_nothing() -> None:
    fee = openpit.param.Fee("0.25")

    with pytest.raises(TypeError):
        openpit.param.MonetaryAmount(amount=fee)  # type: ignore[call-arg]
    with pytest.raises(TypeError):
        openpit.param.MonetaryAmount(currency="USD")  # type: ignore[call-arg]

    amount = openpit.param.MonetaryAmount(amount=fee, currency="USD")
    assert amount.amount == fee
    assert amount.currency == openpit.param.Asset("USD")
