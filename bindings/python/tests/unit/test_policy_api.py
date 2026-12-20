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

import dataclasses
import datetime
import gc
import sys
import typing

import conftest
import openpit
import pytest


def apply_drop_copy_and_commit(
    engine: openpit.Engine,
    order: openpit.Order,
) -> openpit.pretrade.DropCopyResult:
    """Apply drop copy and finalize the operation the way a caller would.

    The operation's accessors must be read before it is committed.
    """
    result = engine.apply_drop_copy(order=order)
    if result.operation is not None:
        result.operation.commit()
    return result


class BlockAllStartCheck(openpit.pretrade.Policy):
    # @typing.override
    @property
    def name(self) -> str:
        return "BlockAllStartCheck"

    # @typing.override
    def check_pre_trade_start(
        self,
        ctx: openpit.pretrade.Context,
        order: openpit.Order,
    ) -> tuple[openpit.pretrade.PolicyReject, ...]:
        del ctx, order
        return (
            openpit.pretrade.PolicyReject(
                code=openpit.pretrade.RejectCode.COMPLIANCE_RESTRICTION,
                reason="blocked by policy",
                details="test start check reject",
                scope=openpit.pretrade.RejectScope.ACCOUNT,
            ),
        )

    # @typing.override
    def apply_execution_report(
        self,
        ctx: openpit.pretrade.PostTradeContext,
        report: openpit.ExecutionReport,
    ) -> openpit.pretrade.PostTradeResult | None:
        _ = ctx, report
        return None


class ReportHookStartCheck(openpit.pretrade.Policy):
    # @typing.override
    @property
    def name(self) -> str:
        return "ReportHookStartCheck"

    # @typing.override
    def check_pre_trade_start(
        self,
        ctx: openpit.pretrade.Context,
        order: openpit.Order,
    ) -> tuple[openpit.pretrade.PolicyReject, ...]:
        del ctx, order
        return ()

    # @typing.override
    def apply_execution_report(
        self,
        ctx: openpit.pretrade.PostTradeContext,
        report: openpit.ExecutionReport,
    ) -> openpit.pretrade.PostTradeResult:
        _ = ctx, report
        return openpit.pretrade.PostTradeResult(
            account_blocks=[
                openpit.pretrade.AccountBlock(
                    policy=self.name,
                    code=openpit.pretrade.RejectCode.PNL_KILL_SWITCH_TRIGGERED,
                    reason="report block",
                    details="custom policy reported block",
                )
            ]
        )


class FullParityPolicy(openpit.pretrade.Policy):
    @property
    def name(self) -> str:
        return "FullParityPolicy"

    @property
    def policy_group_id(self) -> int:
        return 7

    def perform_pre_trade_check(
        self,
        ctx: openpit.pretrade.Context,
        order: openpit.Order,
    ) -> openpit.pretrade.PolicyPreTradeResult:
        _ = ctx, order
        return openpit.pretrade.PolicyPreTradeResult.accept(
            account_adjustments=[
                openpit.pretrade.AccountOutcomeEntry(
                    asset="USD",
                    held=openpit.pretrade.OutcomeAmount(
                        delta=openpit.param.PositionSize("2"),
                        absolute=openpit.param.PositionSize("5"),
                    ),
                    realized_pnl=openpit.pretrade.PnlOutcome(
                        pnl=openpit.pretrade.PnlOutcomeAmount(
                            delta=openpit.param.Pnl("1.25"),
                            absolute=openpit.param.Pnl("7.5"),
                        ),
                    ),
                )
            ],
            lock_prices=[openpit.param.Price("11")],
        )

    def apply_execution_report(
        self,
        ctx: openpit.pretrade.PostTradeContext,
        report: openpit.ExecutionReport,
    ) -> openpit.pretrade.PostTradeResult:
        _ = ctx, report
        return openpit.pretrade.PostTradeResult(
            account_blocks=[
                openpit.pretrade.AccountBlock(
                    policy=self.name,
                    code=openpit.pretrade.RejectCode.CUSTOM,
                    reason="custom block",
                    details="post-trade result is passed through",
                    user_data=42,
                )
            ],
            account_pnls=[
                openpit.pretrade.AccountPnlOutcome(
                    policy_group_id=self.policy_group_id,
                    account_id=openpit.param.AccountId.from_int(99224416),
                    pnl=openpit.pretrade.PnlOutcomeAmount(
                        delta=openpit.param.Pnl("1.25"),
                        absolute=openpit.param.Pnl("7.5"),
                    ),
                ),
                openpit.pretrade.AccountPnlOutcome(
                    policy_group_id=self.policy_group_id,
                    account_id=openpit.param.AccountId.from_int(99224416),
                    halt_reason=(
                        openpit.pretrade.PnlHaltReason.MISSING_ACCOUNT_CURRENCY
                    ),
                ),
            ],
            account_adjustments=[
                openpit.pretrade.AccountAdjustmentOutcome(
                    policy_group_id=self.policy_group_id,
                    entry=openpit.pretrade.AccountOutcomeEntry(
                        asset="USD",
                        balance=openpit.pretrade.OutcomeAmount(
                            delta=openpit.param.PositionSize("1"),
                            absolute=openpit.param.PositionSize("6"),
                        ),
                    ),
                )
            ],
        )

    def apply_account_adjustment(
        self,
        ctx: openpit.AccountAdjustmentContext,
        account_id: openpit.param.AccountId,
        adjustment: openpit.AccountAdjustment,
    ) -> openpit.pretrade.PolicyAccountAdjustmentResult:
        _ = ctx, account_id, adjustment
        return openpit.pretrade.PolicyAccountAdjustmentResult(
            account_adjustments=(
                openpit.pretrade.AccountOutcomeEntry(
                    asset="USD",
                    incoming=openpit.pretrade.OutcomeAmount(
                        delta=openpit.param.PositionSize("3"),
                        absolute=openpit.param.PositionSize("8"),
                    ),
                ),
            ),
        )


class ReviewInstancePolicy(FullParityPolicy):
    def __init__(
        self,
        *,
        main_reject: bool = True,
        start_reject: bool = False,
        price: str = "99",
        asset: str = "USD",
        record_mode: openpit.pretrade.RuleMode = openpit.pretrade.RuleMode.REJECT,
        scope: openpit.pretrade.RejectScope = openpit.pretrade.RejectScope.ORDER,
        code: openpit.pretrade.RejectCode = openpit.pretrade.RejectCode.CUSTOM,
        fail_rollback: bool = False,
    ) -> None:
        self.main_reject = main_reject
        self.start_reject = start_reject
        self.price = price
        self.asset = asset
        self.record_mode = record_mode
        self.scope = scope
        self.code = code
        self.fail_rollback = fail_rollback
        self.start_calls = self.main_calls = self.commits = self.rollbacks = 0
        self.applied = 0
        self.previous: ReviewInstancePolicy | None = None
        self.observed: tuple[int, int] | None = None

    @property
    def policy_group_id(self) -> int:
        return 0

    def _reject(self) -> openpit.pretrade.PolicyReject:
        return openpit.pretrade.PolicyReject(
            code=self.code,
            reason="review boundary",
            details="instance contribution",
            scope=self.scope,
            mode=self.record_mode,
        )

    def check_pre_trade_start(
        self, ctx: openpit.pretrade.Context, order: openpit.Order
    ) -> tuple[openpit.pretrade.PolicyReject, ...]:
        self.start_calls += 1
        return (self._reject(),) if self.start_reject else ()

    def perform_pre_trade_check(
        self, ctx: openpit.pretrade.Context, order: openpit.Order
    ) -> openpit.pretrade.PolicyPreTradeResult:
        self.main_calls += 1
        if self.previous is not None:
            self.observed = (self.previous.rollbacks, self.previous.applied)
        self.applied += 1

        def commit() -> None:
            self.commits += 1

        def rollback() -> None:
            self.rollbacks += 1
            if self.fail_rollback:
                raise RuntimeError("review mutation rollback failed")
            self.applied -= 1

        result = super().perform_pre_trade_check(ctx, order)
        return dataclasses.replace(
            result,
            rejects=(self._reject(),) if self.main_reject else (),
            mutations=(openpit.Mutation(commit=commit, rollback=rollback),),
            lock_prices=(openpit.param.Price(self.price),),
            account_adjustments=(
                openpit.pretrade.AccountOutcomeEntry(
                    asset=self.asset,
                    held=result.account_adjustments[0].held,
                    realized_pnl=result.account_adjustments[0].realized_pnl,
                ),
            ),
        )


class RejectingLockPolicy(openpit.pretrade.Policy):
    @property
    def name(self) -> str:
        return "RejectingLockPolicy"

    def perform_pre_trade_check(
        self,
        ctx: openpit.pretrade.Context,
        order: openpit.Order,
    ) -> openpit.pretrade.PolicyPreTradeResult:
        _ = ctx, order
        return openpit.pretrade.PolicyPreTradeResult.reject(
            rejects=[
                openpit.pretrade.PolicyReject(
                    code=openpit.pretrade.RejectCode.RISK_LIMIT_EXCEEDED,
                    reason="test boundary exceeded",
                    details="drop copy must retain the accepted output",
                    scope=openpit.pretrade.RejectScope.ACCOUNT,
                )
            ],
            lock_prices=[openpit.param.Price("13")],
        )


class RejectingAdjustmentPolicy(openpit.pretrade.Policy):
    @property
    def name(self) -> str:
        return "RejectingAdjustmentPolicy"

    @property
    def policy_group_id(self) -> int:
        return 7

    def perform_pre_trade_check(
        self,
        ctx: openpit.pretrade.Context,
        order: openpit.Order,
    ) -> openpit.pretrade.PolicyPreTradeResult:
        _ = ctx, order
        return openpit.pretrade.PolicyPreTradeResult.reject(
            rejects=[
                openpit.pretrade.PolicyReject(
                    code=openpit.pretrade.RejectCode.RISK_LIMIT_EXCEEDED,
                    reason="adjustment boundary exceeded",
                    details="drop copy must retain the account adjustments",
                    scope=openpit.pretrade.RejectScope.ACCOUNT,
                )
            ],
            account_adjustments=[
                openpit.pretrade.AccountOutcomeEntry(
                    asset="USD",
                    held=openpit.pretrade.OutcomeAmount(
                        delta=openpit.param.PositionSize("2"),
                        absolute=openpit.param.PositionSize("5"),
                    ),
                )
            ],
        )


class MissingFieldPolicy(openpit.pretrade.Policy):
    @property
    def name(self) -> str:
        return "MissingFieldPolicy"

    def perform_pre_trade_check(
        self,
        ctx: openpit.pretrade.Context,
        order: openpit.Order,
    ) -> openpit.pretrade.PolicyPreTradeResult:
        _ = ctx, order
        return openpit.pretrade.PolicyPreTradeResult.reject(
            rejects=[
                openpit.pretrade.PolicyReject(
                    code=openpit.pretrade.RejectCode.MISSING_REQUIRED_FIELD,
                    reason="missing limit price",
                    details="policy needs a limit price",
                )
            ]
        )


class RaisingDropCopyPolicy(openpit.pretrade.Policy):
    @property
    def name(self) -> str:
        return "RaisingDropCopyPolicy"

    def perform_pre_trade_check(
        self,
        ctx: openpit.pretrade.Context,
        order: openpit.Order,
    ) -> openpit.pretrade.PolicyPreTradeResult:
        _ = ctx, order
        raise RuntimeError("drop-copy callback failed")


class NestedEnginePolicy(openpit.pretrade.Policy):
    def __init__(self) -> None:
        self.engine = (
            openpit.Engine.builder()
            .no_sync()
            .pre_trade(policy=MissingFieldPolicy())
            .build()
        )

    @property
    def name(self) -> str:
        return "NestedEnginePolicy"

    def perform_pre_trade_check(
        self,
        ctx: openpit.pretrade.Context,
        order: openpit.Order,
    ) -> openpit.pretrade.PolicyPreTradeResult:
        del ctx
        self.engine.start_pre_trade_dry_run(order=order)
        return openpit.pretrade.PolicyPreTradeResult.accept()


class DropCopyStartMutationPolicy(openpit.pretrade.Policy):
    def __init__(self, fatal: bool = False) -> None:
        self.fatal = fatal
        self.saw_drop_copy = False
        self.value = 0

    @property
    def name(self) -> str:
        return "DropCopyStartMutationPolicy"

    def check_pre_trade_start(
        self,
        ctx: openpit.pretrade.Context,
        order: openpit.Order,
    ) -> tuple[openpit.pretrade.PolicyReject, ...]:
        del order
        self.saw_drop_copy = ctx.is_drop_copy
        previous = self.value
        self.value += 1
        ctx.record_drop_copy_start_mutation(
            openpit.Mutation(
                commit=lambda: None,
                rollback=lambda: setattr(self, "value", previous),
            )
        )
        if not self.fatal:
            return ()
        return (
            openpit.pretrade.PolicyReject(
                code=openpit.pretrade.RejectCode.MISSING_REQUIRED_FIELD,
                reason="missing field",
                details="forced after start-stage mutation",
            ),
        )


class DropCopyGatedRejectPolicy(openpit.pretrade.Policy):
    def __init__(self) -> None:
        self.start_modes: list[bool] = []
        self.main_modes: list[bool] = []
        self.commits = 0
        self.rollbacks = 0

    @property
    def name(self) -> str:
        return "DropCopyGatedRejectPolicy"

    def check_pre_trade_start(
        self,
        ctx: openpit.pretrade.Context,
        order: openpit.Order,
    ) -> tuple[openpit.pretrade.PolicyReject, ...]:
        del order
        self.start_modes.append(ctx.is_drop_copy)
        return ()

    def perform_pre_trade_check(
        self,
        ctx: openpit.pretrade.Context,
        order: openpit.Order,
    ) -> openpit.pretrade.PolicyPreTradeResult:
        del order
        self.main_modes.append(ctx.is_drop_copy)
        rejects = (
            openpit.pretrade.PolicyReject(
                code=openpit.pretrade.RejectCode.OTHER,
                reason="forced business reject",
                details="returned in both modes",
                scope=openpit.pretrade.RejectScope.ORDER,
            ),
        )
        if not ctx.is_drop_copy:
            return openpit.pretrade.PolicyPreTradeResult.reject(rejects=rejects)
        return openpit.pretrade.PolicyPreTradeResult.reject(
            rejects=rejects,
            mutations=(
                openpit.Mutation(
                    commit=lambda: setattr(self, "commits", self.commits + 1),
                    rollback=lambda: setattr(self, "rollbacks", self.rollbacks + 1),
                ),
            ),
            account_adjustments=(openpit.pretrade.AccountOutcomeEntry(asset="EUR"),),
        )


class FailingCommitMutationPolicy(openpit.pretrade.Policy):
    def __init__(self) -> None:
        self.first = False
        self.second = False

    @property
    def name(self) -> str:
        return "FailingCommitMutationPolicy"

    def perform_pre_trade_check(
        self,
        ctx: openpit.pretrade.Context,
        order: openpit.Order,
    ) -> openpit.pretrade.PolicyPreTradeResult:
        del ctx, order

        def fail_second_commit() -> None:
            self.second = True
            raise RuntimeError("mutation commit failed")

        return openpit.pretrade.PolicyPreTradeResult.accept(
            mutations=(
                openpit.Mutation(
                    commit=lambda: setattr(self, "first", True),
                    rollback=lambda: setattr(self, "first", False),
                ),
                openpit.Mutation(
                    commit=fail_second_commit,
                    rollback=lambda: setattr(self, "second", False),
                ),
            )
        )


class FailingRollbackMutationPolicy(openpit.pretrade.Policy):
    @property
    def name(self) -> str:
        return "FailingRollbackMutationPolicy"

    def perform_pre_trade_check(
        self,
        ctx: openpit.pretrade.Context,
        order: openpit.Order,
    ) -> openpit.pretrade.PolicyPreTradeResult:
        del ctx, order

        def fail_rollback() -> None:
            raise RuntimeError("mutation rollback failed")

        return openpit.pretrade.PolicyPreTradeResult.reject(
            rejects=(
                openpit.pretrade.PolicyReject(
                    code=openpit.pretrade.RejectCode.MISSING_REQUIRED_FIELD,
                    reason="forced evaluation failure",
                    details="force rollback callback",
                ),
            ),
            mutations=(openpit.Mutation(commit=lambda: None, rollback=fail_rollback),),
        )


class AppliedFailingRollbackMutationPolicy(openpit.pretrade.Policy):
    @property
    def name(self) -> str:
        return "AppliedFailingRollbackMutationPolicy"

    def perform_pre_trade_check(
        self,
        ctx: openpit.pretrade.Context,
        order: openpit.Order,
    ) -> openpit.pretrade.PolicyPreTradeResult:
        del ctx, order

        def fail_rollback() -> None:
            raise RuntimeError("explicit mutation rollback failed")

        return openpit.pretrade.PolicyPreTradeResult.accept(
            mutations=(openpit.Mutation(commit=lambda: None, rollback=fail_rollback),)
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
def test_review_instance_main_segment_is_rolled_back_before_next_hook(
    mode, confirmed
) -> None:
    review = ReviewInstancePolicy()
    keep = ReviewInstancePolicy(main_reject=False, price="101", asset="EUR")
    keep.previous = review
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(review, name="review", mode=mode)
        .pre_trade(keep, name="keep")
        .build()
    )
    order = openpit.Order(
        operation=conftest.make_order().operation,
        review=openpit.OrderReview(confirmed=confirmed),
    )
    result = engine.execute_pre_trade(order=order)
    assert result.ok
    assert result.rejects == []
    assert [(r.policy, r.mode, r.scope, r.code) for r in result.reviews] == (
        []
        if confirmed
        else [
            (
                "FullParityPolicy",
                mode,
                openpit.pretrade.RejectScope.ORDER,
                openpit.pretrade.RejectCode.CUSTOM,
            )
        ]
    )
    assert keep.observed == (1, 0)
    reservation = result.reservation
    assert reservation is not None
    assert [r.mode for r in reservation.reviews] == ([] if confirmed else [mode])
    holds = confirmed or mode == openpit.pretrade.RuleMode.REVIEW_WITH_HOLD
    assert reservation.lock.entries() == (
        [(0, openpit.param.Price("101"))] if holds else []
    )
    assert [a.entry.asset for a in reservation.account_adjustments] == (
        ["EUR"] if holds else []
    )
    reservation.commit()
    assert (review.main_calls, review.commits, review.rollbacks, review.applied) == (
        1,
        0,
        1,
        0,
    )
    assert (keep.main_calls, keep.commits, keep.rollbacks, keep.applied) == (
        1,
        int(holds),
        int(not holds),
        int(holds),
    )


@pytest.mark.unit
@pytest.mark.parametrize("across_stages", [False, True])
def test_review_instance_without_hold_wins_and_returns_all_marks(across_stages) -> None:
    with_hold = ReviewInstancePolicy(
        start_reject=across_stages, main_reject=not across_stages
    )
    without_hold = ReviewInstancePolicy()
    keep = ReviewInstancePolicy(main_reject=False)
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(with_hold, name="with", mode="ReviewWithHold")
        .pre_trade(without_hold, name="without", mode="ReviewWithoutHold")
        .pre_trade(keep, name="keep")
        .build()
    )
    start = engine.start_pre_trade(order=conftest.make_order())
    assert start.ok
    assert [r.mode for r in start.reviews] == (
        ["ReviewWithHold"] if across_stages else []
    )
    result = start.request.execute()
    assert result.ok
    assert result.rejects == []
    assert sorted(r.mode for r in result.reviews) == [
        "ReviewWithHold",
        "ReviewWithoutHold",
    ]
    reservation = result.reservation
    assert reservation is not None
    assert reservation.lock.entries() == []
    assert reservation.account_adjustments == []
    reservation.commit()
    for policy in (with_hold, without_hold, keep):
        assert (
            policy.main_calls,
            policy.commits,
            policy.rollbacks,
            policy.applied,
        ) == (1, 0, 1, 0)


@pytest.mark.unit
@pytest.mark.parametrize("confirmed", [False, True])
@pytest.mark.parametrize(
    "code",
    [
        openpit.pretrade.RejectCode.CUSTOM,
        openpit.pretrade.RejectCode.SYSTEM_UNAVAILABLE,
    ],
)
def test_review_instance_effective_reject_discards_marks_and_mutations(
    confirmed, code
) -> None:
    review = ReviewInstancePolicy(start_reject=True)
    deny = ReviewInstancePolicy(code=code)
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(review, name="review", mode="ReviewWithHold")
        .pre_trade(deny, name="deny")
        .build()
    )
    order = openpit.Order(
        operation=conftest.make_order().operation,
        review=openpit.OrderReview(confirmed=confirmed),
    )
    result = engine.execute_pre_trade(order=order)
    assert not result.ok
    assert result.reservation is None
    assert [(r.policy, r.code, r.scope, r.mode) for r in result.rejects] == [
        ("FullParityPolicy", code, openpit.pretrade.RejectScope.ORDER, "Reject")
    ]
    for policy in (review, deny):
        assert (
            policy.start_calls,
            policy.main_calls,
            policy.commits,
            policy.rollbacks,
            policy.applied,
        ) == (1, 1, 0, 1, 0)

    dry_engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(
            ReviewInstancePolicy(start_reject=True),
            name="review",
            mode="ReviewWithHold",
        )
        .pre_trade(ReviewInstancePolicy(code=code), name="deny")
        .build()
    )
    report = dry_engine.execute_pre_trade_dry_run(order=order)
    assert not report
    assert report.reviews == []
    assert [(r.policy, r.code, r.scope, r.mode) for r in report.rejects] == [
        ("FullParityPolicy", code, openpit.pretrade.RejectScope.ORDER, "Reject")
    ]


def execute_review_order(engine, via_request):
    if not via_request:
        return engine.execute_pre_trade(order=conftest.make_order())
    start = engine.start_pre_trade(order=conftest.make_order())
    assert start.ok
    assert start.request is not None
    return start.request.execute()


@pytest.mark.unit
@pytest.mark.parametrize("via_request", [False, True])
@pytest.mark.parametrize("rollback_all", [False, True])
def test_review_instance_rollback_failure_calls_later_hook_and_kills_engine(
    rollback_all, via_request
) -> None:
    review = ReviewInstancePolicy(
        record_mode=(
            openpit.pretrade.RuleMode.REVIEW_WITHOUT_HOLD
            if rollback_all
            else openpit.pretrade.RuleMode.REJECT
        ),
        fail_rollback=True,
    )
    later = ReviewInstancePolicy(main_reject=False)
    later.previous = review
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(
            review, name="review", mode="Reject" if rollback_all else "ReviewWithHold"
        )
        .pre_trade(later, name="later")
        .build()
    )
    result = execute_review_order(engine, via_request)
    assert not result.ok
    assert result.reservation is None
    assert [(r.policy, r.scope, r.code, r.reason, r.mode) for r in result.rejects] == [
        (
            "Engine",
            openpit.pretrade.RejectScope.ORDER,
            openpit.pretrade.RejectCode.SYSTEM_UNAVAILABLE,
            "review rollback failed",
            "Reject",
        )
    ]
    blocked = engine.start_pre_trade(
        order=conftest.make_order(account_id=openpit.param.AccountId.from_int(99224417))
    )
    assert not blocked.ok
    assert blocked.request is None
    assert [(r.policy, r.code, r.reason, r.mode) for r in blocked.rejects] == [
        (
            "Engine",
            openpit.pretrade.RejectCode.SYSTEM_UNAVAILABLE,
            "mutation finalizer failed",
            "Reject",
        )
    ]
    assert (review.main_calls, review.commits, review.rollbacks) == (1, 0, 1)
    assert later.observed == (int(not rollback_all), 1)
    assert (later.main_calls, later.commits, later.rollbacks, later.applied) == (
        1,
        0,
        1,
        0,
    )


class ReviewCallbackError(LookupError):
    pass


class ThrowingReviewPolicy(ReviewInstancePolicy):
    def __init__(self, error: Exception) -> None:
        super().__init__()
        self.error = error

    def perform_pre_trade_check(self, ctx, order):
        raise self.error


@pytest.mark.unit
@pytest.mark.parametrize("via_request", [False, True])
@pytest.mark.parametrize("earlier", [False, True])
def test_policy_exception_wins_over_review_rollback_failure(via_request, earlier):
    thrown = ReviewCallbackError("policy callback failed")
    callback = ThrowingReviewPolicy(thrown)
    review = ReviewInstancePolicy(fail_rollback=True)
    ready = openpit.Engine.builder().no_sync()
    if earlier:
        ready = ready.pre_trade(callback, name="throwing")
    ready = ready.pre_trade(review, name="review", mode="ReviewWithHold")
    if not earlier:
        ready = ready.pre_trade(callback, name="throwing")
    engine = ready.build()
    with pytest.raises(ReviewCallbackError) as caught:
        execute_review_order(engine, via_request)
    assert caught.value is thrown
    assert review.rollbacks == 1


@pytest.mark.unit
@pytest.mark.parametrize("via_request", [False, True])
def test_ordinary_reject_rollback_failure_keeps_exception(via_request):
    policy = ReviewInstancePolicy(fail_rollback=True)
    engine = openpit.Engine.builder().no_sync().pre_trade(policy).build()
    with pytest.raises(RuntimeError, match="^review mutation rollback failed$"):
        execute_review_order(engine, via_request)
    assert policy.rollbacks == 1
    blocked = engine.start_pre_trade(
        order=conftest.make_order(account_id=openpit.param.AccountId.from_int(99224417))
    )
    assert not blocked.ok
    assert [(r.policy, r.code, r.reason) for r in blocked.rejects] == [
        (
            "Engine",
            openpit.pretrade.RejectCode.SYSTEM_UNAVAILABLE,
            "mutation finalizer failed",
        )
    ]


@pytest.mark.unit
@pytest.mark.parametrize("changed_field", ["reason", "scope", "code"])
def test_near_review_rollback_reject_keeps_exception(changed_field):
    class NearReviewRollbackPolicy(ReviewInstancePolicy):
        @property
        def name(self) -> str:
            return "Engine"

        def _reject(self) -> openpit.pretrade.PolicyReject:
            return openpit.pretrade.PolicyReject(
                details="instance contribution",
                code=(
                    openpit.pretrade.RejectCode.CUSTOM
                    if changed_field == "code"
                    else openpit.pretrade.RejectCode.SYSTEM_UNAVAILABLE
                ),
                scope=(
                    openpit.pretrade.RejectScope.ACCOUNT
                    if changed_field == "scope"
                    else openpit.pretrade.RejectScope.ORDER
                ),
                reason=(
                    "different rollback failure"
                    if changed_field == "reason"
                    else "review rollback failed"
                ),
            )

    policy = NearReviewRollbackPolicy(fail_rollback=True)
    engine = openpit.Engine.builder().no_sync().pre_trade(policy).build()
    with pytest.raises(RuntimeError, match="^review mutation rollback failed$"):
        engine.execute_pre_trade(order=conftest.make_order())
    assert policy.rollbacks == 1


@pytest.mark.unit
@pytest.mark.parametrize("via_request", [False, True])
def test_review_and_reject_rollback_failures_return_full_reject_list(via_request):
    review = ReviewInstancePolicy(fail_rollback=True)
    later = ReviewInstancePolicy(fail_rollback=True)
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(review, name="review", mode="ReviewWithHold")
        .pre_trade(later, name="later")
        .build()
    )
    result = execute_review_order(engine, via_request)
    assert not result.ok
    assert result.reservation is None
    assert [(r.policy, r.scope, r.code, r.reason, r.mode) for r in result.rejects] == [
        (
            "Engine",
            openpit.pretrade.RejectScope.ORDER,
            openpit.pretrade.RejectCode.SYSTEM_UNAVAILABLE,
            "review rollback failed",
            "Reject",
        ),
        (
            "FullParityPolicy",
            openpit.pretrade.RejectScope.ORDER,
            openpit.pretrade.RejectCode.CUSTOM,
            "review boundary",
            "Reject",
        ),
    ]
    assert (review.rollbacks, later.rollbacks) == (1, 1)


class ReentrantFinalizerError(RuntimeError):
    def __init__(self, probe, outcomes: list) -> None:
        super().__init__("review mutation rollback failed")
        self.probe = probe
        self.outcomes = outcomes

    def __del__(self) -> None:
        try:
            if callable(self.probe):
                self.probe()
            else:
                self.probe.start_pre_trade(order=conftest.make_order())
        except BaseException as error:
            self.outcomes.append(error)
        else:
            self.outcomes.append(None)


class ReentrantFinalizerReviewPolicy(ReviewInstancePolicy):
    def __init__(self, probe, outcomes: list, *, fail_check=False, **kwargs) -> None:
        super().__init__(**kwargs)
        self.probe = probe
        self.outcomes = outcomes
        self.fail_check = fail_check

    def perform_pre_trade_check(self, ctx, order):
        if self.fail_check:
            raise ReentrantFinalizerError(self.probe, self.outcomes)
        result = super().perform_pre_trade_check(ctx, order)

        def rollback() -> None:
            self.rollbacks += 1
            raise ReentrantFinalizerError(self.probe, self.outcomes)

        return dataclasses.replace(
            result,
            mutations=(openpit.Mutation(commit=lambda: None, rollback=rollback),),
        )


@pytest.fixture
def finalizer_outcomes(monkeypatch):
    unraisable = []
    monkeypatch.setattr(sys, "unraisablehook", unraisable.append)
    outcomes: list = []
    yield outcomes
    gc.collect()
    assert outcomes == [None]
    assert unraisable == []


@pytest.mark.unit
@pytest.mark.parametrize("via_request", [False, True])
def test_displaced_rollback_exception_finalizer_may_reenter_sdk(
    via_request, finalizer_outcomes
):
    probe = openpit.Engine.builder().no_sync().pre_trade(FullParityPolicy()).build()
    thrown = ReviewCallbackError("policy callback failed")
    review = ReentrantFinalizerReviewPolicy(probe, finalizer_outcomes)
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(review, name="review", mode="ReviewWithHold")
        .pre_trade(ThrowingReviewPolicy(thrown), name="throwing")
        .build()
    )
    with pytest.raises(ReviewCallbackError) as caught:
        execute_review_order(engine, via_request)
    assert caught.value is thrown
    assert review.rollbacks == 1
    assert finalizer_outcomes == [None]


@pytest.mark.unit
@pytest.mark.parametrize("kind", ["rate", "pnl", "spot_pnl"])
def test_barrier_exception_finalizer_may_reenter_builder(kind, finalizer_outcomes):
    builder = openpit.Engine.builder().no_sync().pre_trade(FullParityPolicy())

    class FinalizerTypeError(ReentrantFinalizerError, TypeError):
        pass

    class Number:
        def __index__(self):
            raise FinalizerTypeError(builder.build, finalizer_outcomes)

        def __float__(self):
            return -1.0

    policies = openpit.pretrade.policies
    if kind == "rate":

        class Window(datetime.timedelta):
            @property
            def days(self):
                try:
                    return Number().__index__()
                except TypeError:
                    return 0

        policy = policies.build_rate_limit().broker_barriers(
            policies.RateLimitBrokerBarrier(policies.RateLimit(1, Window(seconds=1)))
        )
    elif kind == "pnl":
        policy = policies.build_pnl_bounds_killswitch().broker_barriers(
            policies.PnlBoundsBrokerBarrier("USD", lower_bound=Number())
        )
    else:
        policy = policies.build_spot_funds_pnl_bounds_killswitch().global_barriers(
            policies.SpotFundsPnlBoundsBarrier("USD", lower_bound=Number())
        )
    if kind == "rate":
        with pytest.raises(ValueError, match="engine builder is no longer available"):
            builder.builtin(policy)
    else:
        # The decoder propagates __index__ exceptions without retrying as float.
        with pytest.raises(FinalizerTypeError):
            builder.builtin(policy)
        gc.collect()
        assert finalizer_outcomes == [None]


@pytest.mark.unit
@pytest.mark.parametrize("drop_copy", [False, True])
def test_implicit_rollback_exception_finalizer_may_reenter_sdk(
    drop_copy, finalizer_outcomes
):
    probe = openpit.Engine.builder().no_sync().pre_trade(FullParityPolicy()).build()
    policy = ReentrantFinalizerReviewPolicy(
        probe, finalizer_outcomes, main_reject=False
    )
    engine = openpit.Engine.builder().no_sync().pre_trade(policy).build()
    result = (
        engine.apply_drop_copy(order=conftest.make_order())
        if drop_copy
        else engine.execute_pre_trade(order=conftest.make_order())
    )
    assert result.ok
    del result
    gc.collect()
    assert policy.rollbacks == 1


@pytest.mark.unit
@pytest.mark.parametrize("via_request", [False, True])
def test_discarded_rollback_exception_finalizer_may_reenter_sdk(
    via_request, finalizer_outcomes
):
    probe = openpit.Engine.builder().no_sync().pre_trade(FullParityPolicy()).build()
    policy = ReentrantFinalizerReviewPolicy(probe, finalizer_outcomes)
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(policy, mode="ReviewWithHold")
        .build()
    )
    result = execute_review_order(engine, via_request)
    assert not result.ok
    assert result.reservation is None
    assert [(r.policy, r.code, r.reason) for r in result.rejects] == [
        (
            "Engine",
            openpit.pretrade.RejectCode.SYSTEM_UNAVAILABLE,
            "review rollback failed",
        )
    ]
    assert policy.rollbacks == 1
    assert finalizer_outcomes == [None]


@pytest.mark.unit
def test_refused_callback_exception_finalizer_may_reenter_sdk(finalizer_outcomes):
    probe = openpit.Engine.builder().no_sync().pre_trade(FullParityPolicy()).build()
    thrown = ReviewCallbackError("first callback failed")
    refused = ReentrantFinalizerReviewPolicy(probe, finalizer_outcomes, fail_check=True)
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(ThrowingReviewPolicy(thrown), name="first")
        .pre_trade(refused, name="refused")
        .build()
    )
    with pytest.raises(ReviewCallbackError) as caught:
        engine.apply_drop_copy(order=conftest.make_order())
    assert caught.value is thrown
    assert finalizer_outcomes == [None]


@pytest.mark.unit
@pytest.mark.parametrize("mode", ["Reject", "ReviewWithHold", "ReviewWithoutHold"])
@pytest.mark.parametrize("fatal", [False, True])
def test_review_instance_drop_copy_keeps_bookkeeping_unless_evaluation_fails(
    mode, fatal
) -> None:
    policy = ReviewInstancePolicy(
        scope=openpit.pretrade.RejectScope.ACCOUNT,
        record_mode=(
            openpit.pretrade.RuleMode.REVIEW_WITH_HOLD
            if mode == "Reject"
            else openpit.pretrade.RuleMode.REJECT
        ),
        code=(
            openpit.pretrade.RejectCode.ORDER_VALUE_CALCULATION_FAILED
            if fatal
            else openpit.pretrade.RejectCode.CUSTOM
        ),
    )
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(policy, name="review", mode=mode)
        .build()
    )
    result = engine.apply_drop_copy(order=conftest.make_order())
    if fatal:
        assert not result.ok
        assert result.operation is None
        assert [(r.code, r.mode) for r in result.rejects] == [
            (openpit.pretrade.RejectCode.ORDER_VALUE_CALCULATION_FAILED, "Reject")
        ]
    else:
        assert result.ok
        assert result.rejects == []
        operation = result.operation
        assert operation is not None
        assert operation.account_block is None
        assert not operation.is_account_blocked
        assert operation.lock.entries() == [(0, openpit.param.Price("99"))]
        assert [a.entry.asset for a in operation.account_adjustments] == ["USD"]
        assert operation.account_adjustments[
            0
        ].entry.held.delta == openpit.param.PositionSize("2")
        operation.commit()
        next_order = engine.start_pre_trade(order=conftest.make_order())
        assert next_order.ok
        del next_order
    assert (policy.main_calls, policy.commits, policy.rollbacks, policy.applied) == (
        1,
        int(not fatal),
        int(fatal),
        int(not fatal),
    )


@pytest.mark.unit
def test_review_instance_account_block_between_stages_beats_without_hold() -> None:
    policy = ReviewInstancePolicy(start_reject=True, main_reject=False)
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(policy, name="review", mode="ReviewWithoutHold")
        .build()
    )
    order = conftest.make_order()
    start = engine.start_pre_trade(order=order)
    assert start.ok
    assert [(r.policy, r.mode) for r in start.request.reviews] == [
        ("FullParityPolicy", "ReviewWithoutHold")
    ]
    engine.accounts().block(order.operation.account_id, "between stages")
    result = start.request.execute()
    assert not result.ok
    assert result.reservation is None
    assert [(r.code, r.mode) for r in result.rejects] == [
        (openpit.pretrade.RejectCode.ACCOUNT_BLOCKED, "Reject")
    ]
    assert (
        policy.start_calls,
        policy.main_calls,
        policy.commits,
        policy.rollbacks,
    ) == (1, 0, 0, 0)

    dry = engine.execute_pre_trade_dry_run(order=order)
    assert [(r.code, r.mode) for r in dry.rejects] == [
        (openpit.pretrade.RejectCode.ACCOUNT_BLOCKED, "Reject")
    ]
    assert dry.reviews == []
    engine.accounts().unblock(order.operation.account_id)
    contrast = engine.execute_pre_trade_dry_run(order=order)
    assert contrast
    assert [(r.policy, r.mode) for r in contrast.reviews] == [
        ("FullParityPolicy", "ReviewWithoutHold")
    ]


@pytest.mark.unit
def test_review_instance_confirmed_start_without_hold_still_runs_main() -> None:
    policy = ReviewInstancePolicy(start_reject=True, main_reject=False)
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(policy, name="review", mode="ReviewWithoutHold")
        .build()
    )
    order = openpit.Order(
        operation=conftest.make_order().operation,
        review=openpit.OrderReview(confirmed=True, already_held=True),
    )
    start = engine.start_pre_trade(order=order)
    assert start.ok
    assert start.request.reviews == []
    result = start.request.execute()
    assert result.ok
    assert result.reviews == result.rejects == []
    reservation = result.reservation
    assert reservation is not None
    assert reservation.lock.entries() == [(0, openpit.param.Price("99"))]
    assert [a.entry.asset for a in reservation.account_adjustments] == ["USD"]
    reservation.commit()
    assert (
        policy.start_calls,
        policy.main_calls,
        policy.commits,
        policy.rollbacks,
        policy.applied,
    ) == (1, 1, 1, 0, 1)


@pytest.mark.unit
def test_policy_reject_scope_validation() -> None:
    with pytest.raises(TypeError, match="scope must be openpit.pretrade.RejectScope"):
        openpit.pretrade.PolicyReject(
            code=openpit.pretrade.RejectCode.OTHER,
            reason="invalid",
            details="invalid",
            scope="invalid",  # type: ignore[arg-type]
        )


@pytest.mark.unit
def test_policy_decision_and_mutation_factories() -> None:
    committed = []
    rolled_back = []
    mutation = openpit.Mutation(
        commit=lambda: committed.append("USD:10"),
        rollback=lambda: rolled_back.append("USD:0"),
    )
    decision = openpit.pretrade.PolicyPreTradeResult.accept(mutations=[mutation])

    assert len(decision.rejects) == 0
    assert len(decision.mutations) == 1
    assert callable(mutation.commit)
    assert callable(mutation.rollback)


@pytest.mark.unit
def test_custom_start_check_reject_is_returned_as_result() -> None:
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(policy=BlockAllStartCheck())
        .build()
    )

    result = engine.start_pre_trade(order=conftest.make_order())
    assert not result.ok
    assert len(result.rejects) == 1
    assert result.rejects[0].policy == "BlockAllStartCheck"
    assert result.rejects[0].scope == "account"


@pytest.mark.unit
def test_custom_start_check_post_trade_hook_is_supported() -> None:
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(policy=ReportHookStartCheck())
        .build()
    )

    result = engine.apply_execution_report(
        report=conftest.make_report(pnl=openpit.param.Pnl("1"))
    )
    assert result.account_blocks
    assert result.account_blocks[0].reason == "report block"


@pytest.mark.unit
def test_custom_policy_preserves_pre_trade_result_group_and_lock_prices() -> None:
    engine = (
        openpit.Engine.builder().no_sync().pre_trade(policy=FullParityPolicy()).build()
    )

    start = engine.start_pre_trade(order=conftest.make_order())
    assert start.ok
    assert start.request is not None
    executed = start.request.execute()

    assert executed.ok
    assert executed.reservation is not None
    assert executed.reservation.lock.entries() == [(7, openpit.param.Price("11"))]
    adjustments = executed.reservation.account_adjustments
    assert len(adjustments) == 1
    assert adjustments[0].policy_group_id == 7
    assert adjustments[0].entry.asset == "USD"
    assert adjustments[0].entry.held is not None
    assert adjustments[0].entry.held.delta == openpit.param.PositionSize("2")


@pytest.mark.unit
@pytest.mark.parametrize("mode", list(openpit.pretrade.RuleMode))
def test_main_policy_rule_mode_and_result_round_trip(
    mode: openpit.pretrade.RuleMode,
) -> None:
    class ReviewPolicy(FullParityPolicy):
        def perform_pre_trade_check(
            self, ctx: openpit.pretrade.Context, order: openpit.Order
        ) -> openpit.pretrade.PolicyPreTradeResult:
            result = super().perform_pre_trade_check(ctx, order)
            return dataclasses.replace(
                result,
                rejects=(
                    openpit.pretrade.PolicyReject(
                        code=openpit.pretrade.RejectCode.RISK_LIMIT_EXCEEDED,
                        reason="risk limit reached",
                        details="main-stage decision",
                        mode=mode,
                    ),
                ),
            )

    engine = openpit.Engine.builder().no_sync().pre_trade(policy=ReviewPolicy()).build()
    order = conftest.make_order()
    dry_run = engine.execute_pre_trade_dry_run(order=order)
    executed = engine.execute_pre_trade(order=order)
    if mode is openpit.pretrade.RuleMode.REJECT:
        assert not executed
        assert not dry_run
        assert [reject.mode for reject in executed.rejects] == [mode]
        assert [reject.mode for reject in dry_run.rejects] == [mode]
        assert executed.reviews == dry_run.reviews == []
        assert executed.reservation is None
        return

    assert executed and dry_run
    assert executed.rejects == []
    assert dry_run.rejects is None
    assert executed.reviews[0].mode == mode
    assert dry_run.reviews[0].mode == mode
    assert repr(executed) == "ExecuteResult(ok=True, reviews=1)"
    assert repr(dry_run) == "DryRunReport(pass, reviews=1)"
    reservation = executed.reservation
    assert reservation is not None
    assert reservation.reviews[0].mode == mode
    for output in (reservation, dry_run):
        if mode is openpit.pretrade.RuleMode.REVIEW_WITH_HOLD:
            assert output.lock.entries() == [(7, openpit.param.Price("11"))]
            assert [a.entry.held.delta for a in output.account_adjustments] == [
                openpit.param.PositionSize("2")
            ]
        else:
            assert (output.lock.entries(), output.account_adjustments) == ([], [])
    reservation.commit()


@pytest.mark.unit
def test_drop_copy_discards_custom_reject_and_preserves_lock() -> None:
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(policy=RejectingLockPolicy())
        .build()
    )

    result = engine.apply_drop_copy(order=conftest.make_order())

    assert result.ok
    assert result.rejects == []
    operation = result.operation
    assert operation is not None
    assert operation.lock.entries() == [(0, openpit.param.Price("13"))]
    block = operation.account_block
    assert block is not None
    assert block.code == openpit.pretrade.RejectCode.ACCOUNT_BLOCKED
    assert block.reason == "test boundary exceeded"
    assert operation.is_account_blocked
    operation.commit()

    blocked = engine.start_pre_trade(order=conftest.make_order())
    assert not blocked.ok
    assert blocked.rejects[0].reason == "test boundary exceeded"


@pytest.mark.unit
def test_drop_copy_runs_on_previously_blocked_account() -> None:
    engine = (
        openpit.Engine.builder().no_sync().pre_trade(policy=FullParityPolicy()).build()
    )
    account = openpit.param.AccountId.from_int(42)
    engine.accounts().block(account, "existing account block")

    result = engine.apply_drop_copy(order=conftest.make_order(account_id=account))

    assert result.ok
    operation = result.operation
    assert operation is not None
    assert operation.account_block is None
    assert operation.is_account_blocked
    operation.commit()


@pytest.mark.unit
def test_drop_copy_runs_on_previously_blocked_group() -> None:
    engine = (
        openpit.Engine.builder().no_sync().pre_trade(policy=FullParityPolicy()).build()
    )
    account = openpit.param.AccountId.from_int(42)
    group = openpit.param.AccountGroupId.from_int(7)
    accounts = engine.accounts()
    accounts.register_group([account], group)
    accounts.block_group(group, "existing group block")

    result = engine.apply_drop_copy(order=conftest.make_order(account_id=account))

    assert result.ok
    operation = result.operation
    assert operation is not None
    assert operation.account_block is None
    assert operation.is_account_blocked
    operation.commit()


@pytest.mark.unit
def test_drop_copy_preserves_group_tagged_account_adjustments() -> None:
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(policy=RejectingAdjustmentPolicy())
        .build()
    )

    result = engine.apply_drop_copy(order=conftest.make_order())

    assert result.ok
    operation = result.operation
    assert operation is not None
    adjustments = operation.account_adjustments
    assert len(adjustments) == 1
    assert adjustments[0].policy_group_id == 7
    assert adjustments[0].entry.asset == "USD"
    assert adjustments[0].entry.held is not None
    assert adjustments[0].entry.held.delta == openpit.param.PositionSize("2")
    operation.commit()


@pytest.mark.unit
def test_drop_copy_market_order_runs_price_independent_policy() -> None:
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(policy=RejectingLockPolicy())
        .build()
    )
    market_order = openpit.Order(
        operation=openpit.OrderOperation(
            instrument=openpit.Instrument("AAPL", "USD"),
            account_id=openpit.param.AccountId.from_int(99224416),
            side=openpit.param.Side.BUY,
            trade_amount=openpit.param.TradeAmount.quantity(1),
        )
    )

    result = apply_drop_copy_and_commit(engine, market_order)

    assert result.ok
    assert result.operation is not None


@pytest.mark.unit
def test_drop_copy_missing_account_rejects_before_policy() -> None:
    calls = 0

    class MustNotRun(openpit.pretrade.Policy):
        @property
        def name(self) -> str:
            return "MustNotRun"

        def check_pre_trade_start(
            self,
            ctx: openpit.pretrade.Context,
            order: openpit.Order,
        ) -> tuple[openpit.pretrade.PolicyReject, ...]:
            nonlocal calls
            del ctx, order
            calls += 1
            return ()

    engine = openpit.Engine.builder().no_sync().pre_trade(policy=MustNotRun()).build()
    anonymous_order = openpit.Order()

    result = apply_drop_copy_and_commit(engine, anonymous_order)

    assert not result.ok
    assert result.operation is None
    assert len(result.rejects) == 1
    assert result.rejects[0].code == openpit.pretrade.RejectCode.MISSING_REQUIRED_FIELD
    assert result.rejects[0].reason == "drop-copy requires a readable account ID"
    assert calls == 0


@pytest.mark.unit
def test_drop_copy_returns_missing_field_as_business_reject() -> None:
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(policy=MissingFieldPolicy())
        .build()
    )

    result = apply_drop_copy_and_commit(engine, conftest.make_order())

    assert not result.ok
    assert result.operation is None
    assert len(result.rejects) == 1
    assert result.rejects[0].code == openpit.pretrade.RejectCode.MISSING_REQUIRED_FIELD


class BareRejectMainStagePolicy(openpit.pretrade.Policy):
    @property
    def name(self) -> str:
        return "BareRejectMainStagePolicy"

    def perform_pre_trade_check(self, ctx, order):
        del ctx, order
        return openpit.pretrade.PolicyReject(
            code=openpit.pretrade.RejectCode.COMPLIANCE_RESTRICTION,
            reason="blocked by policy",
            details="bare reject instead of a result",
            scope=openpit.pretrade.RejectScope.ORDER,
        )


@pytest.mark.unit
@pytest.mark.parametrize("dry_run", [False, True])
def test_main_stage_rejects_a_bare_policy_reject_return(dry_run) -> None:
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(policy=BareRejectMainStagePolicy())
        .build()
    )
    execute = engine.execute_pre_trade_dry_run if dry_run else engine.execute_pre_trade
    with pytest.raises(
        TypeError,
        match=(
            "^perform_pre_trade_check must return PolicyPreTradeResult, "
            "got PolicyReject$"
        ),
    ):
        execute(order=conftest.make_order())


class ReturnValuePolicy(openpit.pretrade.Policy):
    """Returns a fixed value from the hook named by `stage`."""

    def __init__(self, stage: str, value: object) -> None:
        self._stage = stage
        self._value = value

    @property
    def name(self) -> str:
        return "ReturnValuePolicy"

    def check_pre_trade_start(self, ctx, order):
        del ctx, order
        return self._value if self._stage == "start" else ()

    def perform_pre_trade_check(self, ctx, order):
        del ctx, order
        if self._stage == "main":
            return self._value
        return openpit.pretrade.PolicyPreTradeResult.accept()


def run_pre_trade_operation(engine: openpit.Engine, operation: str) -> None:
    order = conftest.make_order()
    if operation == "execute":
        engine.execute_pre_trade(order=order)
    elif operation == "dry_run":
        engine.execute_pre_trade_dry_run(order=order)
    elif operation == "drop_copy":
        engine.apply_drop_copy(order=order)
    else:
        raise ValueError(f"unknown operation {operation!r}")


@pytest.mark.unit
@pytest.mark.parametrize("operation", ["execute", "dry_run", "drop_copy"])
@pytest.mark.parametrize(
    ("value", "type_name"),
    [(None, "NoneType"), (False, "bool"), ({}, "dict")],
)
def test_main_stage_requires_explicit_result(operation, value, type_name) -> None:
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(policy=ReturnValuePolicy("main", value))
        .build()
    )
    with pytest.raises(
        TypeError,
        match=(
            "^perform_pre_trade_check must return PolicyPreTradeResult, "
            f"got {type_name}$"
        ),
    ):
        run_pre_trade_operation(engine, operation)


@pytest.mark.unit
@pytest.mark.parametrize("operation", ["execute", "dry_run", "drop_copy"])
@pytest.mark.parametrize(
    ("value", "type_name"),
    [(None, "NoneType"), (False, "bool"), (0, "int")],
)
def test_start_stage_requires_reject_iterable(operation, value, type_name) -> None:
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(policy=ReturnValuePolicy("start", value))
        .build()
    )
    with pytest.raises(
        TypeError,
        match=(
            "^check_pre_trade_start must return an iterable of PolicyReject, "
            f"got {type_name}$"
        ),
    ):
        run_pre_trade_operation(engine, operation)


@pytest.mark.unit
def test_failed_stage_result_leaves_no_reservation() -> None:
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(policy=ReturnValuePolicy("main", None))
        .build()
    )
    start = engine.start_pre_trade(order=conftest.make_order())
    assert start.ok
    with pytest.raises(TypeError, match="must return PolicyPreTradeResult"):
        start.request.execute()

    accepted = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(
            policy=ReturnValuePolicy(
                "main", openpit.pretrade.PolicyPreTradeResult.accept()
            )
        )
        .build()
        .execute_pre_trade(order=conftest.make_order())
    )
    assert accepted.ok
    accepted.reservation.rollback()


class FailingLockPricesResult:
    """Result whose decision reads fine and whose lock_prices read fails."""

    def __init__(self, mutation: openpit.Mutation) -> None:
        self.rejects = ()
        self.mutations = (mutation,)

    @property
    def lock_prices(self):
        raise RuntimeError("lock_prices unavailable")


class FailingLockPricesPolicy(openpit.pretrade.Policy):
    def __init__(self) -> None:
        self.rollbacks = 0

    @property
    def name(self) -> str:
        return "FailingLockPricesPolicy"

    def perform_pre_trade_check(self, ctx, order):
        del ctx, order
        return FailingLockPricesResult(
            openpit.Mutation(
                commit=lambda: None,
                rollback=lambda: setattr(self, "rollbacks", self.rollbacks + 1),
            )
        )


@pytest.mark.unit
def test_main_stage_rolls_back_decision_when_a_later_result_field_fails() -> None:
    policy = FailingLockPricesPolicy()
    engine = openpit.Engine.builder().no_sync().pre_trade(policy=policy).build()
    with pytest.raises(RuntimeError, match="^lock_prices unavailable$"):
        engine.execute_pre_trade(order=conftest.make_order())
    assert policy.rollbacks == 1


@pytest.mark.unit
def test_drop_copy_rethrows_custom_policy_exception() -> None:
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(policy=RaisingDropCopyPolicy())
        .build()
    )

    with pytest.raises(RuntimeError, match="drop-copy callback failed"):
        engine.apply_drop_copy(order=conftest.make_order())


@pytest.mark.unit
def test_drop_copy_surfaces_market_data_account_group_error_before_apply() -> None:
    service = (
        openpit.Engine.builder()
        .no_sync()
        .market_data(openpit.marketdata.QuoteTtl.infinite())
        .build()
    )
    instrument_id = service.register(openpit.Instrument("AAPL", "USD"))

    class RaisingAccountInfo:
        @property
        def account_group(self) -> None:
            raise RuntimeError("account group callback failed")

    class LookupPolicy(openpit.pretrade.Policy):
        @property
        def name(self) -> str:
            return "LookupPolicy"

        def perform_pre_trade_check(
            self,
            ctx: openpit.pretrade.Context,
            order: openpit.Order,
        ) -> openpit.pretrade.PolicyPreTradeResult:
            del ctx, order
            service.get_optional(
                instrument_id,
                openpit.param.AccountId.from_int(99224416),
                RaisingAccountInfo(),
                openpit.marketdata.QuoteResolution.ACCOUNT_THEN_GROUP_THEN_DEFAULT,
            )
            return openpit.pretrade.PolicyPreTradeResult.accept()

    start_policy = DropCopyStartMutationPolicy()
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(policy=start_policy)
        .pre_trade(policy=LookupPolicy())
        .build()
    )

    with pytest.raises(RuntimeError, match="account group callback failed"):
        engine.apply_drop_copy(order=conftest.make_order())
    assert start_policy.value == 0


@pytest.mark.unit
def test_drop_copy_preserves_first_exception_across_later_policy_calls() -> None:
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(policy=RaisingDropCopyPolicy())
        .pre_trade(policy=NestedEnginePolicy())
        .build()
    )

    with pytest.raises(RuntimeError, match="drop-copy callback failed"):
        engine.apply_drop_copy(order=conftest.make_order())


@pytest.mark.unit
def test_drop_copy_preserves_first_exception_across_sibling_failures() -> None:
    calls: list[str] = []

    class RaisingPolicy(openpit.pretrade.Policy):
        def __init__(self, name: str, message: str) -> None:
            self._name = name
            self.message = message

        @property
        def name(self) -> str:
            return self._name

        def perform_pre_trade_check(
            self,
            ctx: openpit.pretrade.Context,
            order: openpit.Order,
        ) -> openpit.pretrade.PolicyPreTradeResult:
            del ctx, order
            calls.append(self._name)
            raise RuntimeError(self.message)

    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(policy=RaisingPolicy("first", "first callback failed"))
        .pre_trade(policy=RaisingPolicy("second", "second callback failed"))
        .build()
    )

    with pytest.raises(RuntimeError, match="first callback failed"):
        engine.apply_drop_copy(order=conftest.make_order())
    assert calls == ["first", "second"]


@pytest.mark.unit
def test_drop_copy_start_context_commits_registered_mutation() -> None:
    policy = DropCopyStartMutationPolicy()
    engine = openpit.Engine.builder().no_sync().pre_trade(policy=policy).build()

    result = apply_drop_copy_and_commit(engine, conftest.make_order())

    assert result.ok
    assert policy.saw_drop_copy
    assert policy.value == 1


@pytest.mark.unit
def test_drop_copy_operation_commit_and_rollback_are_single_use() -> None:
    policy = DropCopyStartMutationPolicy()
    engine = openpit.Engine.builder().no_sync().pre_trade(policy=policy).build()

    committed = engine.apply_drop_copy(order=conftest.make_order()).operation
    assert committed is not None
    assert policy.value == 1
    committed.commit()
    assert policy.value == 1
    with pytest.raises(RuntimeError, match="already been finalized"):
        committed.commit()
    with pytest.raises(RuntimeError, match="already been finalized"):
        committed.rollback()

    rolled_back = engine.apply_drop_copy(order=conftest.make_order()).operation
    assert rolled_back is not None
    assert policy.value == 2
    rolled_back.rollback()
    assert policy.value == 1
    with pytest.raises(RuntimeError, match="already been finalized"):
        rolled_back.rollback()
    with pytest.raises(RuntimeError, match="already been finalized"):
        rolled_back.commit()


@pytest.mark.unit
def test_drop_copy_operation_accessors_require_an_active_operation() -> None:
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(policy=RejectingLockPolicy())
        .build()
    )

    operation = engine.apply_drop_copy(order=conftest.make_order()).operation
    assert operation is not None
    operation.commit()

    for name in ("lock", "account_adjustments", "account_block", "is_account_blocked"):
        with pytest.raises(RuntimeError, match="already been finalized"):
            getattr(operation, name)


@pytest.mark.unit
def test_drop_copy_operation_garbage_collection_rolls_back_implicitly() -> None:
    policy = DropCopyStartMutationPolicy()
    engine = openpit.Engine.builder().no_sync().pre_trade(policy=policy).build()

    result = engine.apply_drop_copy(order=conftest.make_order())
    assert result.ok
    assert policy.value == 1
    del result
    gc.collect()

    assert policy.value == 0


@pytest.mark.unit
def test_drop_copy_explicit_rollback_rethrows_callback_error() -> None:
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(policy=AppliedFailingRollbackMutationPolicy())
        .build()
    )
    order = conftest.make_order()
    operation = engine.apply_drop_copy(order=order).operation
    assert operation is not None

    with pytest.raises(RuntimeError, match="explicit mutation rollback failed"):
        operation.rollback()
    with pytest.raises(RuntimeError, match="already been finalized"):
        operation.rollback()

    # The exception reaches this caller, and independently arms the kill
    # switch: a finalizer has no right to fail. The mutation is a custom
    # policy's, so the block covers every account.
    blocked = engine.start_pre_trade(order=order)
    assert not blocked.ok
    assert blocked.rejects[0].code == openpit.pretrade.RejectCode.SYSTEM_UNAVAILABLE


@pytest.mark.unit
def test_drop_copy_start_context_rolls_back_on_fatal_reject() -> None:
    policy = DropCopyStartMutationPolicy(fatal=True)
    engine = openpit.Engine.builder().no_sync().pre_trade(policy=policy).build()

    result = apply_drop_copy_and_commit(engine, conftest.make_order())

    assert not result.ok
    assert policy.saw_drop_copy
    assert policy.value == 0


@pytest.mark.unit
def test_drop_copy_keeps_gated_bookkeeping_under_business_reject() -> None:
    policy = DropCopyGatedRejectPolicy()
    engine = openpit.Engine.builder().no_sync().pre_trade(policy=policy).build()

    ordinary = engine.execute_pre_trade(order=conftest.make_order())

    assert not ordinary.ok
    assert len(ordinary.rejects) == 1
    assert ordinary.rejects[0].code == openpit.pretrade.RejectCode.OTHER
    assert policy.start_modes == [False]
    assert policy.main_modes == [False]
    assert policy.commits == 0
    assert policy.rollbacks == 0

    result = engine.apply_drop_copy(order=conftest.make_order())

    assert result.ok
    operation = result.operation
    assert operation is not None
    assert policy.start_modes == [False, True]
    assert policy.main_modes == [False, True]
    adjustments = operation.account_adjustments
    assert len(adjustments) == 1
    assert adjustments[0].entry.asset == "EUR"
    operation.commit()
    assert policy.commits == 1
    assert policy.rollbacks == 0


@pytest.mark.unit
def test_drop_copy_commit_failure_keeps_every_mutation_applied() -> None:
    policy = FailingCommitMutationPolicy()
    engine = openpit.Engine.builder().no_sync().pre_trade(policy=policy).build()
    order = conftest.make_order()

    operation = engine.apply_drop_copy(order=order).operation
    assert operation is not None
    with pytest.raises(RuntimeError, match="mutation commit failed"):
        operation.commit()

    # A failing commit callback never stops the batch and nothing rolls back.
    assert policy.first
    assert policy.second
    # It still arms the kill switch: a finalizer has no right to fail.
    blocked = engine.start_pre_trade(order=order)
    assert not blocked.ok
    assert blocked.rejects[0].code == openpit.pretrade.RejectCode.SYSTEM_UNAVAILABLE


def _arm_kill_switch(engine: openpit.Engine) -> None:
    """Arm the kill switch the only way a Python caller can.

    A custom policy registers a mutation whose commit callable raises.
    """
    operation = engine.apply_drop_copy(order=conftest.make_order()).operation
    assert operation is not None
    with pytest.raises(RuntimeError, match="mutation commit failed"):
        operation.commit()


def _engine_with_failing_commit() -> openpit.Engine:
    return (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(policy=FailingCommitMutationPolicy())
        .build()
    )


@pytest.mark.unit
def test_finalizer_failure_blocks_an_untouched_account() -> None:
    engine = _engine_with_failing_commit()
    other = openpit.param.AccountId.from_int(99224417)
    _arm_kill_switch(engine)

    # The mutation belongs to a custom policy, so its reach is unknown and the
    # block is engine-wide, not scoped to the order's own account.
    result = engine.start_pre_trade(order=conftest.make_order(account_id=other))

    assert not result.ok
    assert result.rejects[0].code == openpit.pretrade.RejectCode.SYSTEM_UNAVAILABLE


@pytest.mark.unit
def test_unblock_all_clears_the_engine_wide_block() -> None:
    engine = _engine_with_failing_commit()
    other = openpit.param.AccountId.from_int(99224417)
    _arm_kill_switch(engine)
    assert not engine.start_pre_trade(order=conftest.make_order(account_id=other)).ok

    engine.accounts().unblock_all()

    result = engine.start_pre_trade(order=conftest.make_order(account_id=other))
    assert result.ok
    result.request.execute().reservation.rollback()


@pytest.mark.unit
def test_unblock_all_keeps_an_individually_blocked_account_blocked() -> None:
    engine = _engine_with_failing_commit()
    other = openpit.param.AccountId.from_int(99224417)
    third = openpit.param.AccountId.from_int(99224418)
    engine.accounts().block(other, "compliance hold")
    _arm_kill_switch(engine)

    engine.accounts().unblock_all()

    blocked = engine.start_pre_trade(order=conftest.make_order(account_id=other))
    assert not blocked.ok
    assert blocked.rejects[0].code == openpit.pretrade.RejectCode.ACCOUNT_BLOCKED
    assert blocked.rejects[0].reason == "compliance hold"
    assert engine.start_pre_trade(order=conftest.make_order(account_id=third)).ok


@pytest.mark.unit
def test_drop_copy_rollback_failure_rethrows_original_exception() -> None:
    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(policy=FailingRollbackMutationPolicy())
        .build()
    )

    order = conftest.make_order()
    with pytest.raises(RuntimeError, match="mutation rollback failed"):
        engine.apply_drop_copy(order=order)

    assert not engine.start_pre_trade(order=order).ok


@pytest.mark.unit
def test_custom_policy_returns_full_post_trade_result() -> None:
    engine = (
        openpit.Engine.builder().no_sync().pre_trade(policy=FullParityPolicy()).build()
    )

    result = engine.apply_execution_report(
        report=conftest.make_report(pnl=openpit.param.Pnl("1"))
    )

    assert len(result.account_blocks) == 1
    assert result.account_blocks[0].code == openpit.pretrade.RejectCode.CUSTOM
    assert result.account_blocks[0].reason == "custom block"
    assert result.account_blocks[0].user_data == 42
    assert len(result.account_pnls) == 2
    assert result.account_pnls[0].account_id == openpit.param.AccountId.from_int(
        99224416
    )
    assert result.account_pnls[0].pnl is not None
    assert result.account_pnls[0].pnl.delta == openpit.param.Pnl("1.25")
    assert result.account_pnls[0].policy_group_id == 7
    assert (
        result.account_pnls[1].halt_reason
        == openpit.pretrade.PnlHaltReason.MISSING_ACCOUNT_CURRENCY
    )
    assert result.account_pnls[1].policy_group_id == 7
    assert result.account_pnls[1].pnl is None
    assert len(result.account_adjustments) == 1
    assert result.account_adjustments[0].policy_group_id == 7
    assert result.account_adjustments[0].entry.balance is not None
    assert result.account_adjustments[
        0
    ].entry.balance.absolute == openpit.param.PositionSize("6")


@pytest.mark.unit
def test_pnl_outcome_requires_exactly_one_value() -> None:
    amount = openpit.pretrade.PnlOutcomeAmount(
        delta=openpit.param.Pnl("1"),
        absolute=openpit.param.Pnl("2"),
    )

    with pytest.raises(ValueError, match="exactly one"):
        openpit.pretrade.PnlOutcome()
    with pytest.raises(ValueError, match="exactly one"):
        openpit.pretrade.PnlOutcome(
            pnl=amount,
            halt_reason=openpit.pretrade.PnlHaltReason.MISSING_FX,
        )
    with pytest.raises(ValueError, match="exactly one"):
        openpit.pretrade.AccountPnlOutcome(
            policy_group_id=7,
            account_id=openpit.param.AccountId.from_int(99224416),
        )
    with pytest.raises(ValueError, match="exactly one"):
        openpit.pretrade.AccountPnlOutcome(
            policy_group_id=7,
            account_id=openpit.param.AccountId.from_int(99224416),
            pnl=amount,
            halt_reason=openpit.pretrade.PnlHaltReason.MISSING_FX,
        )


@pytest.mark.unit
@pytest.mark.parametrize(
    ("reason", "public_name"),
    [
        (openpit.pretrade.PnlHaltReason.MISSING_FX, "MISSING_FX"),
        (
            openpit.pretrade.PnlHaltReason.MISSING_ACCOUNT_CURRENCY,
            "MISSING_ACCOUNT_CURRENCY",
        ),
        (
            openpit.pretrade.PnlHaltReason.MISSING_INITIAL_PNL,
            "MISSING_INITIAL_PNL",
        ),
        (
            openpit.pretrade.PnlHaltReason.MISSING_COST_BASIS,
            "MISSING_COST_BASIS",
        ),
        (
            openpit.pretrade.PnlHaltReason.ARITHMETIC_OVERFLOW,
            "ARITHMETIC_OVERFLOW",
        ),
    ],
)
def test_pnl_outcome_repr_uses_public_reason_name(
    reason: openpit.pretrade.PnlHaltReason,
    public_name: str,
) -> None:
    outcome = openpit.pretrade.PnlOutcome(halt_reason=reason)
    account_outcome = openpit.pretrade.AccountPnlOutcome(
        policy_group_id=7,
        account_id=openpit.param.AccountId.from_int(99224416),
        halt_reason=reason,
    )

    assert f"PnlHaltReason.{public_name}" in repr(outcome)
    assert f"PnlHaltReason.{public_name}" in repr(account_outcome)


@pytest.mark.unit
def test_account_pnl_outcome_repr_contains_state() -> None:
    computed = openpit.pretrade.AccountPnlOutcome(
        policy_group_id=7,
        account_id=openpit.param.AccountId.from_int(99224416),
        pnl=openpit.pretrade.PnlOutcomeAmount(
            delta=openpit.param.Pnl("1"),
            absolute=openpit.param.Pnl("2"),
        ),
    )
    halted = openpit.pretrade.AccountPnlOutcome(
        policy_group_id=7,
        account_id=openpit.param.AccountId.from_int(99224416),
        halt_reason=openpit.pretrade.PnlHaltReason.MISSING_ACCOUNT_CURRENCY,
    )

    assert "pnl=PnlOutcomeAmount" in repr(computed)
    assert "halt_reason=PnlHaltReason.MISSING_ACCOUNT_CURRENCY" in repr(halted)


@pytest.mark.unit
@pytest.mark.parametrize("value", [True, False])
def test_custom_policy_rejects_bool_report_hook(value: bool) -> None:
    class BoolReportHook(openpit.pretrade.Policy):
        @property
        def name(self) -> str:
            return "BoolReportHook"

        def apply_execution_report(
            self,
            ctx: openpit.pretrade.PostTradeContext,
            report: openpit.ExecutionReport,
        ) -> bool:
            _ = ctx, report
            return value

    engine = (
        openpit.Engine.builder().no_sync().pre_trade(policy=BoolReportHook()).build()
    )

    with pytest.raises(
        TypeError,
        match="^apply_execution_report must return PostTradeResult or None, got bool$",
    ):
        engine.apply_execution_report(
            report=conftest.make_report(pnl=openpit.param.Pnl("1"))
        )


@pytest.mark.unit
def test_custom_policy_blocks_account_from_account_adjustment_result() -> None:
    class BlockingAdjustmentPolicy(openpit.pretrade.Policy):
        def __init__(self) -> None:
            self.blocked: list[str] = []

        @property
        def name(self) -> str:
            return "BlockingAdjustmentPolicy"

        def apply_account_adjustment(
            self,
            ctx: openpit.AccountAdjustmentContext,
            account_id: openpit.param.AccountId,
            adjustment: openpit.AccountAdjustment,
        ) -> openpit.pretrade.PolicyAccountAdjustmentResult:
            _ = ctx, account_id, adjustment
            self.blocked.append("USD")
            return openpit.pretrade.PolicyAccountAdjustmentResult(
                account_blocks=(
                    openpit.pretrade.AccountBlock(
                        policy=self.name,
                        code=openpit.pretrade.RejectCode.ACCOUNT_BLOCKED,
                        reason="blocked from accepted adjustment",
                        details=(
                            "custom policy accepted the adjustment "
                            "and blocked the account"
                        ),
                    ),
                ),
            )

    policy = BlockingAdjustmentPolicy()
    engine = openpit.Engine.builder().no_sync().pre_trade(policy=policy).build()

    result = engine.apply_account_adjustment(
        account_id=openpit.param.AccountId.from_int(99224416),
        adjustments=[
            openpit.AccountAdjustment(
                operation=openpit.AccountAdjustmentBalanceOperation(asset="USD")
            )
        ],
    )

    assert policy.blocked == ["USD"]
    assert result.ok
    assert len(result.account_blocks) == 1
    assert result.account_blocks[0].code == openpit.pretrade.RejectCode.ACCOUNT_BLOCKED

    # The block takes effect in the engine: a later order on the same account
    # is rejected without any policy start-check involvement.
    blocked = engine.start_pre_trade(
        order=conftest.make_order(
            account_id=openpit.param.AccountId.from_int(99224416),
        )
    )
    assert not blocked.ok
    assert blocked.rejects[0].code == openpit.pretrade.RejectCode.ACCOUNT_BLOCKED


@pytest.mark.unit
def test_custom_policy_account_adjustment_returns_outcome_entries() -> None:
    engine = (
        openpit.Engine.builder().no_sync().pre_trade(policy=FullParityPolicy()).build()
    )

    result = engine.apply_account_adjustment(
        account_id=openpit.param.AccountId.from_int(99224416),
        adjustments=[
            openpit.AccountAdjustment(
                operation=openpit.AccountAdjustmentBalanceOperation(asset="USD")
            )
        ],
    )

    assert result.ok
    assert len(result.outcomes) == 1
    assert result.outcomes[0].policy_group_id == 7
    assert result.outcomes[0].entry.incoming is not None
    assert result.outcomes[0].entry.incoming.delta == openpit.param.PositionSize("3")


@pytest.mark.unit
def test_post_trade_context_group_is_none_when_account_not_registered() -> None:
    captured: list[openpit.param.AccountGroupId | None] = []

    class CaptureGroup(openpit.pretrade.Policy):
        @property
        def name(self) -> str:
            return "CaptureGroup"

        def apply_execution_report(
            self,
            ctx: openpit.pretrade.PostTradeContext,
            report: openpit.ExecutionReport,
        ) -> openpit.pretrade.PostTradeResult | None:
            captured.append(ctx.account_group)
            return None

    engine = openpit.Engine.builder().no_sync().pre_trade(policy=CaptureGroup()).build()
    engine.apply_execution_report(
        report=conftest.make_report(pnl=openpit.param.Pnl("1"))
    )
    assert captured[-1] is None


@pytest.mark.unit
@pytest.mark.parametrize("missing", [False, True])
def test_pre_and_post_contexts_expose_operation_account_or_explicit_error(
    missing: bool,
) -> None:
    account = openpit.param.AccountId.from_int(99224416)
    seen: list[str] = []

    def read(ctx: openpit.pretrade.Context | openpit.pretrade.PostTradeContext) -> None:
        if missing:
            with pytest.raises(ValueError):
                _ = ctx.account_id
        else:
            assert ctx.account_id == account
            assert ctx.account_id == account

    class CaptureAccount(openpit.pretrade.Policy):
        @property
        def name(self) -> str:
            return "CaptureAccount"

        def check_pre_trade_start(
            self, ctx: openpit.pretrade.Context, order: openpit.Order
        ) -> tuple[openpit.pretrade.PolicyReject, ...]:
            read(ctx)
            seen.append("pre")
            return ()

        def apply_execution_report(
            self,
            ctx: openpit.pretrade.PostTradeContext,
            report: openpit.ExecutionReport,
        ) -> openpit.pretrade.PostTradeResult | None:
            read(ctx)
            seen.append("post")
            return None

    engine = (
        openpit.Engine.builder().full_sync().pre_trade(policy=CaptureAccount()).build()
    )
    engine.start_pre_trade(order=openpit.Order() if missing else conftest.make_order())
    engine.apply_execution_report(
        report=(
            openpit.ExecutionReport()
            if missing
            else conftest.make_report(pnl=openpit.param.Pnl("0"))
        )
    )
    assert seen == ["pre", "post"]


@pytest.mark.unit
@pytest.mark.parametrize("mode", ["no_sync", "account_sync", "full_sync"])
@pytest.mark.parametrize("hook", ["post", "adjustment"])
@pytest.mark.parametrize("pin_in_callback", [False, True])
def test_post_and_adjustment_readers_share_lazy_first_group(
    mode: str, hook: str, pin_in_callback: bool
) -> None:
    account = openpit.param.AccountId.from_int(99224416)
    before = openpit.param.AccountGroupId.from_int(3)
    after = openpit.param.AccountGroupId.from_int(4)
    captured: list[
        openpit.pretrade.PostTradeContext | openpit.AccountAdjustmentContext
    ] = []

    class Capture(openpit.pretrade.Policy):
        @property
        def name(self) -> str:
            return "CaptureLazyGroup"

        def apply_execution_report(
            self,
            ctx: openpit.pretrade.PostTradeContext,
            report: openpit.ExecutionReport,
        ) -> None:
            captured.append(ctx)
            return None

        def apply_account_adjustment(
            self,
            ctx: openpit.AccountAdjustmentContext,
            account_id: openpit.param.AccountId,
            adjustment: openpit.AccountAdjustment,
        ) -> openpit.pretrade.PolicyAccountAdjustmentResult:
            captured.append(ctx)
            return openpit.pretrade.PolicyAccountAdjustmentResult()

    class Pin(openpit.pretrade.Policy):
        @property
        def name(self) -> str:
            return "PinLazyGroup"

        def apply_execution_report(
            self,
            ctx: openpit.pretrade.PostTradeContext,
            report: openpit.ExecutionReport,
        ) -> None:
            if pin_in_callback:
                assert ctx.account_group == before
            return None

        def apply_account_adjustment(
            self,
            ctx: openpit.AccountAdjustmentContext,
            account_id: openpit.param.AccountId,
            adjustment: openpit.AccountAdjustment,
        ) -> openpit.pretrade.PolicyAccountAdjustmentResult:
            if pin_in_callback:
                assert ctx.account_group == before
            return openpit.pretrade.PolicyAccountAdjustmentResult()

    builder = getattr(openpit.Engine.builder(), mode)()
    engine = builder.pre_trade(policy=Capture()).pre_trade(policy=Pin()).build()
    accounts = engine.accounts()
    accounts.register_group([account], before)
    if hook == "post":
        engine.apply_execution_report(
            report=conftest.make_report(pnl=openpit.param.Pnl("0"))
        )
    else:
        engine.apply_account_adjustment(
            account_id=account,
            adjustments=[
                openpit.AccountAdjustment(
                    operation=openpit.AccountAdjustmentBalanceOperation(asset="USD")
                )
            ],
        )
    assert len(captured) == 1
    accounts.unregister_group([account], before)
    accounts.register_group([account], after)
    expected = before if pin_in_callback else after
    message = "adapters must stay lazy and share first resolution"
    assert captured[0].account_group == expected, message
    assert captured[0].account_group == expected


@pytest.mark.unit
def test_post_trade_context_group_returns_registered_group() -> None:
    captured: list[openpit.param.AccountGroupId | None] = []

    class CaptureGroup(openpit.pretrade.Policy):
        @property
        def name(self) -> str:
            return "CaptureGroup"

        def apply_execution_report(
            self,
            ctx: openpit.pretrade.PostTradeContext,
            report: openpit.ExecutionReport,
        ) -> openpit.pretrade.PostTradeResult | None:
            captured.append(ctx.account_group)
            return None

    engine = openpit.Engine.builder().no_sync().pre_trade(policy=CaptureGroup()).build()
    account = openpit.param.AccountId.from_int(99224416)  # same as conftest default
    g = openpit.param.AccountGroupId.from_int(99224416)
    engine.accounts().register_group([account], g)
    engine.apply_execution_report(
        report=conftest.make_report(pnl=openpit.param.Pnl("1"))
    )
    assert captured[-1] == g


@pytest.mark.unit
def test_pre_trade_context_group_returns_registered_group() -> None:
    captured: list[openpit.param.AccountGroupId | None] = []

    class CaptureGroup(openpit.pretrade.Policy):
        @property
        def name(self) -> str:
            return "CaptureGroup"

        def check_pre_trade_start(
            self,
            ctx: openpit.pretrade.Context,
            order: openpit.Order,
        ) -> tuple[openpit.pretrade.PolicyReject, ...]:
            captured.append(ctx.account_group)
            return ()

    engine = openpit.Engine.builder().no_sync().pre_trade(policy=CaptureGroup()).build()
    account = openpit.param.AccountId.from_int(77)
    g = openpit.param.AccountGroupId.from_int(5)
    engine.accounts().register_group([account], g)
    engine.start_pre_trade(order=conftest.make_order(account_id=account))
    assert captured[-1] == g


def _raise_nested() -> None:
    raise RuntimeError("nested policy failed")


class HookProbePolicy(openpit.pretrade.Policy):
    """Runs ``action`` from one named hook and stays inert in every other."""

    def __init__(
        self,
        *,
        name: str,
        hook: str,
        action: typing.Callable[[], None],
    ) -> None:
        self._name = name
        self._hook = hook
        self._action = action

    @property
    def name(self) -> str:
        return self._name

    def _fire(self, hook: str) -> None:
        if hook == self._hook:
            self._action()

    def check_pre_trade_start(
        self,
        ctx: openpit.pretrade.Context,
        order: openpit.Order,
    ) -> tuple[openpit.pretrade.PolicyReject, ...]:
        del ctx, order
        self._fire("check_pre_trade_start")
        return ()

    def check_pre_trade_start_dry_run(
        self,
        ctx: openpit.pretrade.Context,
        order: openpit.Order,
    ) -> tuple[openpit.pretrade.PolicyReject, ...]:
        del ctx, order
        self._fire("check_pre_trade_start_dry_run")
        return ()

    def perform_pre_trade_check(
        self,
        ctx: openpit.pretrade.Context,
        order: openpit.Order,
    ) -> openpit.pretrade.PolicyPreTradeResult:
        del ctx, order
        self._fire("perform_pre_trade_check")
        return openpit.pretrade.PolicyPreTradeResult.accept()

    def perform_pre_trade_check_dry_run(
        self,
        ctx: openpit.pretrade.Context,
        order: openpit.Order,
    ) -> openpit.pretrade.PolicyPreTradeResult:
        del ctx, order
        self._fire("perform_pre_trade_check_dry_run")
        return openpit.pretrade.PolicyPreTradeResult.accept()

    def apply_execution_report(
        self,
        ctx: openpit.pretrade.PostTradeContext,
        report: openpit.ExecutionReport,
    ) -> openpit.pretrade.PostTradeResult | None:
        del ctx, report
        self._fire("apply_execution_report")
        return None

    def apply_account_adjustment(
        self,
        ctx: openpit.AccountAdjustmentContext,
        account_id: openpit.param.AccountId,
        adjustment: openpit.AccountAdjustment,
    ) -> openpit.pretrade.PolicyAccountAdjustmentResult:
        del ctx, account_id, adjustment
        self._fire("apply_account_adjustment")
        return openpit.pretrade.PolicyAccountAdjustmentResult()


# Hooks that keep running the rest of the pipeline after one policy raises,
# paired with an engine entry point that drives them.
# ``apply_account_adjustment``
# is absent on purpose: a raising policy aborts the batch, so no later Python
# callback of that operation can run - it is covered on its own below.
_CALLBACK_HOOKS: tuple[tuple[str, typing.Callable[[openpit.Engine], object]], ...] = (
    (
        "check_pre_trade_start",
        lambda engine: engine.apply_drop_copy(order=conftest.make_order()),
    ),
    (
        "perform_pre_trade_check",
        lambda engine: engine.apply_drop_copy(order=conftest.make_order()),
    ),
    (
        "check_pre_trade_start_dry_run",
        lambda engine: engine.start_pre_trade_dry_run(order=conftest.make_order()),
    ),
    (
        "perform_pre_trade_check_dry_run",
        lambda engine: engine.execute_pre_trade_dry_run(order=conftest.make_order()),
    ),
    (
        "apply_execution_report",
        lambda engine: engine.apply_execution_report(
            report=conftest.make_report(pnl=openpit.param.Pnl("1"))
        ),
    ),
)


@pytest.mark.unit
@pytest.mark.parametrize(
    ("hook", "run"), _CALLBACK_HOOKS, ids=[h for h, _ in _CALLBACK_HOOKS]
)
def test_nested_engine_call_leaves_the_enclosing_exception_alone(
    hook: str,
    run: typing.Callable[[openpit.Engine], object],
) -> None:
    """A nested call from a callback must not consume the owner's exception."""
    nested = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(
            policy=HookProbePolicy(name="nested-inert", hook="", action=lambda: None)
        )
        .build()
    )
    observed: list[object] = []

    def raise_own() -> None:
        raise RuntimeError(f"{hook} failed")

    def call_nested_engine() -> None:
        # A plausible caller guard around a nested lookup: it must not receive
        # - and therefore must not be able to swallow - the exception that the
        # enclosing operation already owns.
        try:
            nested.apply_drop_copy(order=conftest.make_order())
            observed.append("clean")
        except BaseException as error:  # noqa: BLE001 - the point of the test
            observed.append(error)

    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(policy=HookProbePolicy(name="raising", hook=hook, action=raise_own))
        .pre_trade(
            policy=HookProbePolicy(name="nesting", hook=hook, action=call_nested_engine)
        )
        .build()
    )

    with pytest.raises(RuntimeError, match=f"{hook} failed"):
        run(engine)

    assert observed == ["clean"]


@pytest.mark.unit
def test_nested_engine_call_from_account_adjustment_hook_owns_its_error() -> None:
    """The adjustment hook's own exception survives a nested engine call."""
    nested = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(
            policy=HookProbePolicy(
                name="nested-raising",
                hook="perform_pre_trade_check",
                action=_raise_nested,
            )
        )
        .build()
    )
    observed: list[BaseException] = []

    def call_nested_engine_then_raise() -> None:
        try:
            nested.apply_drop_copy(order=conftest.make_order())
        except RuntimeError as error:
            observed.append(error)
        raise RuntimeError("apply_account_adjustment failed")

    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(
            policy=HookProbePolicy(
                name="nesting-adjustment",
                hook="apply_account_adjustment",
                action=call_nested_engine_then_raise,
            )
        )
        .build()
    )

    with pytest.raises(RuntimeError, match="apply_account_adjustment failed"):
        engine.apply_account_adjustment(
            account_id=openpit.param.AccountId.from_int(99224416),
            adjustments=[
                openpit.AccountAdjustment(
                    operation=openpit.AccountAdjustmentBalanceOperation(asset="USD"),
                )
            ],
        )

    # The nested call raised its own failure and left the hook free to raise.
    assert len(observed) == 1
    assert "nested policy failed" in str(observed[0])


@pytest.mark.unit
@pytest.mark.parametrize("optional", [False, True])
@pytest.mark.parametrize("failure_first", [True, False])
def test_group_failure_does_not_read_or_fill_the_quote_cache(
    optional: bool, failure_first: bool
) -> None:
    builder = openpit.Engine.builder().no_sync()
    service = builder.market_data(openpit.marketdata.QuoteTtl.infinite()).build()
    instrument = service.register(openpit.Instrument("AAPL", "USD"))
    account = openpit.param.AccountId.from_int(99224416)
    group = openpit.param.AccountGroupId.from_int(7)
    resolution = openpit.marketdata.QuoteResolution.ACCOUNT_THEN_GROUP_THEN_DEFAULT
    service.push(instrument, openpit.marketdata.Quote(mark="100"), datetime.timedelta())
    grouped = openpit.marketdata.Quote(mark="150")
    service.push_for(instrument, grouped, datetime.timedelta(), [], [group])
    observed: list[openpit.marketdata.Quote] = []

    class Broken:
        @property
        def account_group(self) -> None:
            raise RuntimeError("group lookup failed")

    class Valid:
        account_group = group

    def fail() -> None:
        read = service.get_optional if optional else service.get
        read(instrument, account, Broken(), resolution)

    def succeed() -> None:
        observed.append(service.get(instrument, account, Valid(), resolution))

    hook = "perform_pre_trade_check"
    first, second = (fail, succeed) if failure_first else (succeed, fail)
    engine = (
        builder.pre_trade(policy=HookProbePolicy(name="first", hook=hook, action=first))
        .pre_trade(policy=HookProbePolicy(name="second", hook=hook, action=second))
        .build()
    )
    with pytest.raises(RuntimeError, match="group lookup failed"):
        engine.apply_drop_copy(order=conftest.make_order(account_id=account))
    assert observed == [grouped]


@pytest.mark.unit
def test_nested_market_data_lookup_keeps_the_enclosing_exception() -> None:
    """A caught nested failure must not hide the enclosing operation's own."""
    service = (
        openpit.Engine.builder()
        .no_sync()
        .market_data(openpit.marketdata.QuoteTtl.infinite())
        .build()
    )
    instrument_id = service.register(openpit.Instrument("AAPL", "USD"))

    class RaisingAccountInfo:
        @property
        def account_group(self) -> None:
            raise RuntimeError("account group callback failed")

    caught: list[BaseException] = []

    class SwallowingLookupPolicy(openpit.pretrade.Policy):
        @property
        def name(self) -> str:
            return "SwallowingLookupPolicy"

        def perform_pre_trade_check(
            self,
            ctx: openpit.pretrade.Context,
            order: openpit.Order,
        ) -> openpit.pretrade.PolicyPreTradeResult:
            del ctx, order
            try:
                service.get_optional(
                    instrument_id,
                    openpit.param.AccountId.from_int(99224416),
                    RaisingAccountInfo(),
                    openpit.marketdata.QuoteResolution.ACCOUNT_THEN_GROUP_THEN_DEFAULT,
                )
            except RuntimeError as error:
                caught.append(error)
            return openpit.pretrade.PolicyPreTradeResult.accept()

    engine = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(policy=RaisingDropCopyPolicy())
        .pre_trade(policy=SwallowingLookupPolicy())
        .build()
    )

    with pytest.raises(RuntimeError, match="drop-copy callback failed"):
        engine.apply_drop_copy(order=conftest.make_order())

    # The lookup raised its own group-resolution failure, not the drop copy's.
    assert len(caught) == 1
    assert "account group callback failed" in str(caught[0])


@pytest.mark.unit
@pytest.mark.parametrize("cost", [None, "-332"])
def test_custom_policy_round_trips_proceeds_cost(cost: str | None) -> None:
    basis = None if cost is None else openpit.param.CashFlow(cost)

    class ProceedsPolicy(FullParityPolicy):
        def apply_account_adjustment(
            self,
            ctx: openpit.AccountAdjustmentContext,
            account_id: openpit.param.AccountId,
            adjustment: openpit.AccountAdjustment,
        ) -> openpit.pretrade.PolicyAccountAdjustmentResult:
            _ = ctx, account_id
            assert adjustment.operation.short_proceeds.cost_basis == basis
            return openpit.pretrade.PolicyAccountAdjustmentResult(
                account_adjustments=[
                    openpit.pretrade.AccountOutcomeEntry(
                        asset="AAPL",
                        short_proceeds=openpit.pretrade.ShortProceedsOutcome(
                            currency="EUR",
                            amount=openpit.pretrade.OutcomeAmount(
                                delta="100", absolute="100"
                            ),
                            cost_basis=basis,
                        ),
                    )
                ],
            )

    result = (
        openpit.Engine.builder()
        .no_sync()
        .pre_trade(ProceedsPolicy())
        .build()
        .apply_account_adjustment(
            account_id=openpit.param.AccountId.from_int(99224416),
            adjustments=[
                openpit.AccountAdjustment(
                    operation=openpit.account_adjustment.BalanceOperation(
                        asset=openpit.param.Asset("AAPL"),
                        short_proceeds=openpit.account_adjustment.ShortProceeds(
                            currency=openpit.param.Asset("EUR"),
                            amount=openpit.param.AdjustmentAmount.absolute(
                                openpit.param.PositionSize("100")
                            ),
                            cost_basis=basis,
                        ),
                    ),
                )
            ],
        )
    )
    assert result.ok
    proceeds = result.outcomes[0].entry.short_proceeds
    assert proceeds is not None
    assert proceeds.cost_basis == basis
