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
# ruff: noqa: UP037

import decimal
import typing

class Price:
    # ruleid: money-no-float-python-class
    def __init__(self, value: decimal.Decimal | str | int | float) -> None: ...
    # ruleid: money-no-float-python-class
    def from_float(value: float) -> Price: ...
    # ruleid: money-no-float-python-class
    def from_float_rounded(value: float, scale: int, strategy: str) -> Price: ...
    # ruleid: money-no-float-python-class
    def __mul__(self, other: int | float) -> Price: ...
    # ok: money-no-float-python-class, money-no-float-python-union
    def from_int(value: int) -> Price: ...
    # ok: money-no-float-python-class, money-no-float-python-union
    def from_decimal(value: decimal.Decimal) -> Price: ...
    # ok: money-no-float-python-class, money-no-float-python-union
    def from_string(value: str) -> Price: ...

class Quantity:
    # ruleid: money-no-float-python-class
    def __init__(self, value: decimal.Decimal | str | int | float) -> None: ...

class Volume:
    # ruleid: money-no-float-python-class
    def __init__(self, value: decimal.Decimal | str | int | float) -> None: ...

class PositionSize:
    # ruleid: money-no-float-python-class
    def __init__(self, value: decimal.Decimal | str | int | float) -> None: ...

class Pnl:
    # ruleid: money-no-float-python-class
    def __init__(self, value: decimal.Decimal | str | int | float) -> None: ...

class Fee:
    # ruleid: money-no-float-python-class
    def __init__(self, value: decimal.Decimal | str | int | float) -> None: ...

class CashFlow:
    # ruleid: money-no-float-python-class
    def __init__(self, value: decimal.Decimal | str | int | float) -> None: ...

class Notional:
    # ruleid: money-no-float-python-class
    def __init__(self, value: decimal.Decimal | str | int | float) -> None: ...
    def calculate_margin_required(
        self,
        # ok: money-no-float-python-class, money-no-float-python-union
        leverage: Leverage | int | float,
    ) -> Notional: ...

class Quote:
    def __init__(
        self,
        # ruleid: money-no-float-python-union
        mark: Price | decimal.Decimal | str | int | float | None = None,
    ) -> None: ...

class Leverage:
    # ok: money-no-float-python-class, money-no-float-python-union
    STEP: typing.ClassVar[float]
    # ok: money-no-float-python-class, money-no-float-python-union
    def __init__(self, value: "Leverage | int | float") -> None: ...
    # ok: money-no-float-python-class, money-no-float-python-union
    def from_float(value: float) -> Leverage: ...
    # ok: money-no-float-python-class, money-no-float-python-union
    def value(self) -> float: ...
    def calculate_margin_required(
        self,
        # ruleid: money-no-float-python-union
        notional: Notional | decimal.Decimal | str | int | float,
    ) -> Notional: ...

class Order:
    # ok: money-no-float-python-class, money-no-float-python-union
    def configure(
        self, mark: Price | str, leverage: Leverage | int | float
    ) -> None: ...
    # ok: money-no-float-python-class, money-no-float-python-union
    leverage: Leverage | int | float
    # ok: money-no-float-python-class, money-no-float-python-union
    mark: Price | decimal.Decimal | str | int | None

# ok: money-no-float-python-class, money-no-float-python-union
_LEVERAGE_STEP: float

# ok: money-no-float-python-class, money-no-float-python-union
def temperature() -> float: ...

class TradeAmount:
    # ruleid: money-no-float-python-union
    def quantity(value: "Quantity | str | int | float") -> "TradeAmount": ...
    # ok: money-no-float-python-class, money-no-float-python-union
    def exact(value: "Quantity | str | int") -> "TradeAmount": ...
