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

# The readers below follow one contract for an integer argument: an `int` or
# an object implementing `__index__` is read, `bool` and any other type raise
# `TypeError`, and an exception raised by `__index__` reaches the caller
# unchanged. A value out of range raises `OverflowError` from
# `AccountId.from_int`, `AccountGroupId.from_int` and the `AccountBlock`
# constructor, `ParamError` from the `from_int` factories, and `ValueError`
# from the other readers. Parameters declared with a PyO3 integer type, such
# as the `InstrumentId` and `SettlementLag` values, the `scale` of the rounded
# factories and `slippage_bps`, are not covered by this contract.

import inspect
import types
import typing

import conftest
import openpit
import pytest


class _Index:
    def __init__(self, value: int) -> None:
        self._value = value

    def __index__(self) -> int:
        return self._value


class _RejectWithUserDataPolicy(openpit.pretrade.Policy):
    def __init__(self, user_data: object) -> None:
        self._user_data = user_data

    # @typing.override
    @property
    def name(self) -> str:
        return "RejectWithUserDataPolicy"

    # @typing.override
    def perform_pre_trade_check(
        self,
        ctx: openpit.pretrade.Context,
        order: openpit.Order,
    ) -> openpit.pretrade.PolicyDecision:
        del ctx, order
        return openpit.pretrade.PolicyDecision.reject(
            rejects=[
                openpit.pretrade.PolicyReject(
                    code=openpit.pretrade.RejectCode.RISK_LIMIT_EXCEEDED,
                    reason="main stage rejected",
                    details="user data under test",
                    user_data=self._user_data,  # type: ignore[arg-type]
                )
            ]
        )


def _accounts() -> openpit.Accounts:
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .builtin(openpit.pretrade.policies.build_order_validation())
        .build()
    )
    return engine.accounts()


def _reject_user_data(value: object) -> None:
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(policy=_RejectWithUserDataPolicy(value))
        .build()
    )
    engine.start_pre_trade(order=conftest.make_order()).request.execute()


def _account_block_user_data(value: object) -> None:
    block = types.SimpleNamespace(
        code=openpit.pretrade.RejectCode.CUSTOM,
        policy="Policy",
        reason="blocked",
        details="user data under test",
        user_data=value,
    )
    openpit.pretrade.PostTradeResult(account_blocks=[block])


def _account_block(**user_data: object) -> openpit.pretrade.AccountBlock:
    return openpit.pretrade.AccountBlock(
        policy="Policy",
        code=openpit.pretrade.RejectCode.CUSTOM,
        reason="blocked",
        details="user data under test",
        **user_data,  # type: ignore[arg-type]
    )


_PRICE = openpit.param.Price("10")


def _lock_push(value: object) -> openpit.pretrade.Lock:
    lock = openpit.pretrade.Lock()
    lock.push(value, _PRICE)  # type: ignore[arg-type]
    return lock


def _lock_entries(value: object) -> openpit.pretrade.Lock:
    return openpit.pretrade.Lock([(value, _PRICE)])  # type: ignore[list-item]


_Read = typing.Callable[[object], object]

# Readers of a policy-group argument.
_POLICY_GROUP_READERS: dict[str, typing.Callable[[object], openpit.pretrade.Lock]] = {
    "Lock.push": _lock_push,
    "Lock entries": _lock_entries,
}

# Readers that take only an integer.
_INTEGER_READERS: dict[str, _Read] = {
    "Leverage.from_int": openpit.Leverage.from_int,
    "Quantity.from_int": openpit.param.Quantity.from_int,
    "AccountId.from_int": openpit.param.AccountId.from_int,
    "AccountGroupId.from_int": openpit.param.AccountGroupId.from_int,
    "group argument": lambda value: _accounts().unblock_group(value),
    "group argument with the default group": lambda value: (
        _accounts().clear_group_currency(value)
    ),
    **_POLICY_GROUP_READERS,
    "reject user_data": _reject_user_data,
    "account block user_data": _account_block_user_data,
    "AccountBlock user_data": lambda value: _account_block(user_data=value),
}

# Readers that go on to other forms when the value is not an integer.
_READERS: dict[str, _Read] = {
    "Leverage": openpit.Leverage,
    "Quantity": openpit.param.Quantity,
    **_INTEGER_READERS,
}


@pytest.mark.unit
@pytest.mark.parametrize("read", _READERS.values(), ids=_READERS.keys())
@pytest.mark.parametrize("error_type", [TypeError, ValueError])
def test_exception_raised_by_index_reaches_the_caller_unchanged(
    read: _Read, error_type: type[Exception]
) -> None:
    error = error_type("raised by __index__")
    with pytest.raises(error_type) as raised:
        read(conftest.RaisingIndex(error))
    assert raised.value is error
    # Nothing is added to it either, such as a note naming the argument.
    assert getattr(error, "__notes__", []) == []


@pytest.mark.unit
@pytest.mark.parametrize("read", _INTEGER_READERS.values(), ids=_INTEGER_READERS.keys())
@pytest.mark.parametrize("value", ["1", 1.5, object(), True, False])
def test_integer_argument_of_another_type_raises_type_error(
    read: _Read, value: object
) -> None:
    with pytest.raises(TypeError):
        read(value)


@pytest.mark.unit
@pytest.mark.parametrize("value", [5, _Index(5)])
def test_identifiers_read_an_integer_or_an_index_object(value: object) -> None:
    assert openpit.param.AccountId.from_int(value).value == 5  # type: ignore[arg-type]
    group = openpit.param.AccountGroupId.from_int(value)  # type: ignore[arg-type]
    assert group.value == 5
    _accounts().clear_group_currency(value)


@pytest.mark.unit
@pytest.mark.parametrize("value", [-1, 2**64, _Index(-1)])
def test_account_id_outside_range_raises_overflow_error(value: object) -> None:
    with pytest.raises(OverflowError):
        openpit.param.AccountId.from_int(value)  # type: ignore[arg-type]


@pytest.mark.unit
@pytest.mark.parametrize(
    "read",
    [
        lambda value: _accounts().unblock_group(value),
        lambda value: _accounts().clear_group_currency(value),
    ],
    ids=["group argument", "group argument with the default group"],
)
@pytest.mark.parametrize("value", [-1, 2**32, _Index(2**32)])
def test_group_argument_outside_range_raises_value_error(
    read: _Read, value: object
) -> None:
    with pytest.raises(ValueError, match="must be an AccountGroupId or integer"):
        read(value)


@pytest.mark.unit
def test_group_argument_names_the_default_group_only_where_allowed() -> None:
    with pytest.raises(ValueError):
        _accounts().unblock_group(0)
    _accounts().clear_group_currency(0)


@pytest.mark.unit
@pytest.mark.parametrize(
    "read",
    [_reject_user_data, _account_block_user_data],
    ids=["reject user_data", "account block user_data"],
)
@pytest.mark.parametrize("value", [-1, 2**64])
def test_user_data_outside_range_raises_value_error(read: _Read, value: int) -> None:
    with pytest.raises(ValueError, match="user_data must be an integer token"):
        read(value)


@pytest.mark.unit
@pytest.mark.parametrize(
    "read", _POLICY_GROUP_READERS.values(), ids=_POLICY_GROUP_READERS.keys()
)
@pytest.mark.parametrize(
    ("value", "expected"), [(0, 0), (7, 7), (_Index(7), 7), (65535, 65535)]
)
def test_policy_group_argument_reads_an_integer_or_an_index_object(
    read: typing.Callable[[object], openpit.pretrade.Lock],
    value: object,
    expected: int,
) -> None:
    assert read(value).entries() == [(expected, _PRICE)]


@pytest.mark.unit
@pytest.mark.parametrize(
    "read", _POLICY_GROUP_READERS.values(), ids=_POLICY_GROUP_READERS.keys()
)
@pytest.mark.parametrize("value", [-1, 2**16, _Index(2**16)])
def test_policy_group_argument_outside_range_raises_value_error(
    read: _Read, value: object
) -> None:
    with pytest.raises(
        ValueError, match=r"^policy_group_id must be an integer in range 0\.\.=65535$"
    ):
        read(value)


@pytest.mark.unit
def test_account_block_user_data_is_keyword_only_and_defaults_to_zero() -> None:
    assert _account_block().user_data == 0
    signature = inspect.signature(openpit.pretrade.AccountBlock)
    parameter = signature.parameters["user_data"]
    assert parameter.kind is inspect.Parameter.KEYWORD_ONLY
    assert parameter.default == 0


@pytest.mark.unit
@pytest.mark.parametrize(
    ("value", "expected"), [(5, 5), (_Index(5), 5), (2**64 - 1, 2**64 - 1)]
)
def test_account_block_user_data_reads_an_integer_or_an_index_object(
    value: object, expected: int
) -> None:
    assert _account_block(user_data=value).user_data == expected


@pytest.mark.unit
@pytest.mark.parametrize("value", [-1, 2**64, _Index(2**64)])
def test_account_block_user_data_outside_range_raises_overflow_error(
    value: object,
) -> None:
    with pytest.raises(OverflowError, match="user_data must be an integer token"):
        _account_block(user_data=value)
