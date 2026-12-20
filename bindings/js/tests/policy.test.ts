// Copyright The Pit Project Owners. All rights reserved.
// SPDX-License-Identifier: Apache-2.0
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.
//
// Please see https://openpit.dev and the OWNERS file for details.

import { describe, expect, it } from "vitest";

// See engine.test.ts for the import-resolution scheme. Run `npm run build`
// first. This is the first RUNTIME coverage of the JS custom-policy adapter:
// policy.types.ts (a typecheck-only file) pins the compile-time surface, while
// the cases below build an engine from a TS `Policy` object and drive its hooks
// through real pre-trade calls.
import {
  Engine,
  AccountIdError,
  LifecycleError,
  OpenpitError,
  PolicyCallbackError,
} from "@openpit/engine";
import {
  AccountGroupId,
  AdjustmentAmount,
  CashFlow,
  Pnl,
  Price,
  TradeAmount,
} from "@openpit/engine/param";
import {
  AccountAdjustment,
  AccountAdjustmentAccountPnlOperation,
  type ExecutionReport,
  type Order,
  type OrderInit,
} from "@openpit/engine/model";
import {
  type Context,
  type DropCopyOperation,
  AccountAdjustmentBatchResult,
  type Policy,
  type PolicyAccountAdjustmentResult,
  type PolicyPreTradeResult,
  type PolicyReject,
  AccountPnlOutcome,
  PnlHaltReason,
  PnlOutcome,
  PostTradeResult,
} from "@openpit/engine/pretrade";
import {
  AccountAdjustmentOutcome,
  AccountOutcomeEntry,
  OutcomeAmount,
  PnlOutcomeAmount,
  ShortProceedsOutcome,
} from "@openpit/engine/accountadjustment";
import { AccountBlock, RuleMode } from "@openpit/engine/reject";
import type { AccountInfo } from "@openpit/engine/marketdata";
import { Mutation } from "@openpit/engine/tx";

const ACCOUNT = 99224416;
const OTHER_ACCOUNT = 99224417;
const THIRD_ACCOUNT = 99224418;
const REJECT_CODE = "InvalidFieldValue";

// Assembles a plain-object buy/sell order for the scenario instrument.
function order(side: "BUY" | "SELL") {
  return {
    operation: {
      underlyingAsset: "AAPL",
      settlementAsset: "USD",
      accountId: ACCOUNT,
      side,
      tradeAmount: TradeAmount.quantity("100"),
      price: "185.00",
    },
  };
}

// The same buy order for an account other than the scenario one.
function orderFor(account: number) {
  return { operation: { ...order("BUY").operation, accountId: account } };
}

// Applies drop copy and finalizes the operation the way a caller would. The
// operation's accessors must be read before it is committed.
function applyDropCopyAndCommit(
  engine: Engine,
  request: Order | OrderInit,
  inspect?: (operation: DropCopyOperation) => void,
) {
  const result = engine.applyDropCopy(request);
  if (result.operation && inspect) inspect(result.operation);
  result.operation?.commit();
  return result;
}

// A custom policy that accepts BUY orders and rejects SELL orders with an
// order-scoped reject. Implemented against the public `Policy` interface so the
// adapter is exercised exactly as a consumer would write it.
const sellGate: Policy = {
  name: "sell-gate",
  policyGroupId: 0,
  checkPreTradeStart(): Iterable<PolicyReject> {
    return [];
  },
  performPreTradeCheck(
    ctx: Context,
    order: Order,
  ): PolicyPreTradeResult | null {
    // `ctx` is unused on this path; touch it so the typed parameter is
    // exercised.
    void ctx;
    if (order.operation?.side === "SELL") {
      return {
        rejects: [
          {
            code: REJECT_CODE,
            reason: "sells are disabled for this desk",
            details: "sell-gate",
            scope: "order",
          },
        ],
      };
    }
    // Accept with no contribution.
    return null;
  },
};

describe("custom policy review modes", () => {
  class ReviewInstancePolicy implements Policy {
    name = "review-boundary";
    policyGroupId = 0;
    startReject = false;
    mainReject = true;
    price = "99";
    asset = "USD";
    code: PolicyReject["code"] = REJECT_CODE;
    scope: NonNullable<PolicyReject["scope"]> = "order";
    recordMode: RuleMode = RuleMode.Reject;
    rollbackFailure?: Error;
    previous?: ReviewInstancePolicy;
    observed?: number[];
    startCalls = 0;
    mainCalls = 0;
    commits = 0;
    rollbacks = 0;
    applied = 0;

    reject(): PolicyReject {
      return {
        code: this.code,
        reason: "review boundary",
        details: "instance contribution",
        scope: this.scope,
        mode: this.recordMode,
      };
    }

    checkPreTradeStart() {
      this.startCalls += 1;
      return this.startReject ? [this.reject()] : [];
    }

    performPreTradeCheck(): PolicyPreTradeResult {
      this.mainCalls += 1;
      if (this.previous) {
        this.observed = [this.previous.rollbacks, this.previous.applied];
      }
      this.applied += 1;
      return {
        rejects: this.mainReject ? [this.reject()] : [],
        mutations: [
          new Mutation(
            () => {
              this.commits += 1;
            },
            () => {
              this.rollbacks += 1;
              if (this.rollbackFailure) throw this.rollbackFailure;
              this.applied -= 1;
            },
          ),
        ],
        lockPrices: [this.price],
        accountAdjustments: [
          new AccountOutcomeEntry(
            this.asset,
            undefined,
            new OutcomeAmount("2", "2"),
          ),
        ],
      };
    }
  }

  it.each(
    [RuleMode.ReviewWithHold, RuleMode.ReviewWithoutHold].flatMap((mode) =>
      [false, true].map((confirmed) => ({ mode, confirmed })),
    ),
  )(
    "rolls back registered $mode segments before the next hook, confirmed=$confirmed",
    ({ mode, confirmed }) => {
      const review = new ReviewInstancePolicy();
      const keep = new ReviewInstancePolicy();
      keep.mainReject = false;
      keep.price = "101";
      keep.asset = "EUR";
      keep.previous = review;
      const ready = Engine.builder().preTrade(review, { name: "review", mode });
      ready.preTrade(keep, { name: "keep" });
      const engine = ready.build();
      const result = engine.executePreTrade({
        ...order("BUY"),
        review: { confirmed },
      });
      expect(result.ok).toBe(true);
      expect(result.rejects).toEqual([]);
      expect(
        result.reviews.map(({ policy, mode, scope, code }) => ({
          policy,
          mode,
          scope,
          code,
        })),
      ).toEqual(
        confirmed
          ? []
          : [{ policy: review.name, mode, scope: "order", code: REJECT_CODE }],
      );
      expect(keep.observed).toEqual([1, 0]);
      const reservation = result.reservation!;
      expect(reservation.reviews().map(({ mode }) => mode)).toEqual(
        confirmed ? [] : [mode],
      );
      const holds = confirmed || mode === RuleMode.ReviewWithHold;
      expect(reservation.lock().size()).toBe(holds ? 1 : 0);
      expect(reservation.lock().pricesOf(0).map(String)).toEqual(
        holds ? ["101"] : [],
      );
      expect(
        reservation.accountAdjustments().map(({ entry }) => entry.asset),
      ).toEqual(holds ? ["EUR"] : []);
      reservation.commit();
      expect([
        review.mainCalls,
        review.commits,
        review.rollbacks,
        review.applied,
      ]).toEqual([1, 0, 1, 0]);
      expect([
        keep.mainCalls,
        keep.commits,
        keep.rollbacks,
        keep.applied,
      ]).toEqual([1, Number(holds), Number(!holds), Number(holds)]);
    },
  );

  it.each([false, true])(
    "lets without-hold win with all marks, acrossStages=%s",
    (acrossStages) => {
      const withHold = new ReviewInstancePolicy();
      withHold.startReject = acrossStages;
      withHold.mainReject = !acrossStages;
      const withoutHold = new ReviewInstancePolicy();
      const keep = new ReviewInstancePolicy();
      keep.mainReject = false;
      const ready = Engine.builder().preTrade(withHold, {
        name: "with",
        mode: RuleMode.ReviewWithHold,
      });
      ready.preTrade(withoutHold, {
        name: "without",
        mode: RuleMode.ReviewWithoutHold,
      });
      ready.preTrade(keep, { name: "keep" });
      const engine = ready.build();
      const start = engine.startPreTrade(order("BUY"));
      expect(start.ok).toBe(true);
      expect(start.request!.reviews().map(({ mode }) => mode)).toEqual(
        acrossStages ? [RuleMode.ReviewWithHold] : [],
      );
      const result = start.request!.execute();
      expect(result.ok).toBe(true);
      expect(result.rejects).toEqual([]);
      expect(result.reviews.map(({ mode }) => mode).sort()).toEqual([
        RuleMode.ReviewWithHold,
        RuleMode.ReviewWithoutHold,
      ]);
      const reservation = result.reservation!;
      expect(
        reservation
          .reviews()
          .map(({ mode }) => mode)
          .sort(),
      ).toEqual([RuleMode.ReviewWithHold, RuleMode.ReviewWithoutHold]);
      expect(reservation.lock().size()).toBe(0);
      expect(reservation.accountAdjustments()).toEqual([]);
      reservation.commit();
      for (const policy of [withHold, withoutHold, keep]) {
        expect([
          policy.mainCalls,
          policy.commits,
          policy.rollbacks,
          policy.applied,
        ]).toEqual([1, 0, 1, 0]);
      }
    },
  );

  it.each(
    [RuleMode.ReviewWithHold, RuleMode.ReviewWithoutHold].flatMap((mode) =>
      [false, true].flatMap((confirmed) =>
        ([REJECT_CODE, "SystemUnavailable"] as const).map((code) => ({
          mode,
          confirmed,
          code,
        })),
      ),
    ),
  )(
    "discards marks and mutations on an effective $code reject, mode=$mode, confirmed=$confirmed",
    ({ mode, confirmed, code }) => {
      const review = new ReviewInstancePolicy();
      review.startReject = mode === RuleMode.ReviewWithHold;
      const deny = new ReviewInstancePolicy();
      deny.code = code;
      const keep = new ReviewInstancePolicy();
      keep.mainReject = false;
      const input = { ...order("BUY"), review: { confirmed } };
      const build = (
        review: ReviewInstancePolicy,
        deny: ReviewInstancePolicy,
        keep: ReviewInstancePolicy,
      ) => {
        const ready = Engine.builder().preTrade(review, {
          name: "review",
          mode,
        });
        ready.preTrade(deny, {
          name: "deny",
          mode: code === "SystemUnavailable" ? mode : RuleMode.Reject,
        });
        ready.preTrade(keep, { name: "keep" });
        return ready.build();
      };
      const result = build(review, deny, keep).executePreTrade(input);
      expect(result.ok).toBe(false);
      expect(result.reservation).toBeUndefined();
      expect(
        result.rejects.map(({ policy, code, scope, mode }) => ({
          policy,
          code,
          scope,
          mode,
        })),
      ).toEqual([
        { policy: deny.name, code, scope: "order", mode: RuleMode.Reject },
      ]);
      for (const policy of [review, deny, keep]) {
        expect([
          policy.startCalls,
          policy.mainCalls,
          policy.commits,
          policy.rollbacks,
          policy.applied,
        ]).toEqual([1, 1, 0, 1, 0]);
      }
      // Fresh instances keep dry-run fallback hooks out of the live counters.
      const dryReview = new ReviewInstancePolicy();
      dryReview.startReject = review.startReject;
      const dryDeny = new ReviewInstancePolicy();
      dryDeny.code = code;
      const dryKeep = new ReviewInstancePolicy();
      dryKeep.mainReject = false;
      const report = build(dryReview, dryDeny, dryKeep).executePreTradeDryRun(
        input,
      );
      expect(report.isPass).toBe(false);
      expect(report.reviews).toEqual([]);
      expect(
        report.rejects.map(({ policy, code, scope, mode }) => ({
          policy,
          code,
          scope,
          mode,
        })),
      ).toEqual([
        { policy: deny.name, code, scope: "order", mode: RuleMode.Reject },
      ]);
    },
  );

  function executeReviewOrder(engine: Engine, viaRequest: boolean) {
    if (!viaRequest) return engine.executePreTrade(order("BUY"));
    const start = engine.startPreTrade(order("BUY"));
    expect(start.ok).toBe(true);
    expect(start.request).toBeDefined();
    return start.request!.execute();
  }

  it.each(
    [false, true].flatMap((viaRequest) =>
      [false, true].map((rollbackAll) => ({ viaRequest, rollbackAll })),
    ),
  )(
    "runs later hooks and kills the engine after review rollback fails, request=$viaRequest rollbackAll=$rollbackAll",
    ({ viaRequest, rollbackAll }) => {
      const review = new ReviewInstancePolicy();
      review.recordMode = rollbackAll
        ? RuleMode.ReviewWithoutHold
        : RuleMode.Reject;
      const thrown = new Error("review mutation rollback failed");
      review.rollbackFailure = thrown;
      const later = new ReviewInstancePolicy();
      later.mainReject = false;
      later.previous = review;
      const ready = Engine.builder().preTrade(review, {
        name: "review",
        mode: rollbackAll ? RuleMode.Reject : RuleMode.ReviewWithHold,
      });
      ready.preTrade(later, { name: "later" });
      const engine = ready.build();
      const result = executeReviewOrder(engine, viaRequest);
      expect(result.ok).toBe(false);
      expect(result.reservation).toBeUndefined();
      expect(result.reviews).toEqual([]);
      expect(result.rejects).toHaveLength(1);
      expect(result.rejects[0]).toMatchObject({
        policy: "Engine",
        scope: "order",
        code: "SystemUnavailable",
        reason: "review rollback failed",
        mode: RuleMode.Reject,
      });
      const blocked = engine.startPreTrade(orderFor(OTHER_ACCOUNT));
      expect(blocked.ok).toBe(false);
      expect(blocked.request).toBeUndefined();
      expect(
        blocked.rejects.map(({ policy, code, reason, mode }) => ({
          policy,
          code,
          reason,
          mode,
        })),
      ).toEqual([
        {
          policy: "Engine",
          code: "SystemUnavailable",
          reason: "mutation finalizer failed",
          mode: RuleMode.Reject,
        },
      ]);
      expect([
        review.mainCalls,
        review.commits,
        review.rollbacks,
        review.applied,
      ]).toEqual([1, 0, 1, 1]);
      expect(later.observed).toEqual([Number(!rollbackAll), 1]);
      expect([
        later.mainCalls,
        later.commits,
        later.rollbacks,
        later.applied,
      ]).toEqual([1, 0, 1, 0]);
    },
  );

  it.each(
    [false, true].flatMap((viaRequest) =>
      [false, true].map((earlier) => ({ viaRequest, earlier })),
    ),
  )(
    "policy exception wins over review rollback, request=$viaRequest earlier=$earlier",
    ({ viaRequest, earlier }) => {
      const thrown = new TypeError("policy callback failed");
      const callback: Policy = {
        name: "throwing",
        policyGroupId: 0,
        checkPreTradeStart() {
          return [];
        },
        performPreTradeCheck() {
          throw thrown;
        },
      };
      const review = new ReviewInstancePolicy();
      review.rollbackFailure = new RangeError("review rollback failed");
      const ready = Engine.builder().preTrade(earlier ? callback : review, {
        name: earlier ? "throwing" : "review",
        mode: earlier ? RuleMode.Reject : RuleMode.ReviewWithHold,
      });
      ready.preTrade(earlier ? review : callback, {
        name: earlier ? "review" : "throwing",
        mode: earlier ? RuleMode.ReviewWithHold : RuleMode.Reject,
      });
      const engine = ready.build();
      let caught: unknown;
      try {
        executeReviewOrder(engine, viaRequest);
      } catch (error) {
        caught = error;
      }
      expect(caught).toBeInstanceOf(PolicyCallbackError);
      expect((caught as PolicyCallbackError).cause).toBe(thrown);
      expect(review.rollbacks).toBe(1);
    },
  );

  it.each([false, true])(
    "ordinary reject rollback keeps its cause, request=%s",
    (viaRequest) => {
      const policy = new ReviewInstancePolicy();
      const thrown = new RangeError("ordinary rollback failed");
      policy.rollbackFailure = thrown;
      const engine = Engine.builder().preTrade(policy).build();
      let caught: unknown;
      try {
        executeReviewOrder(engine, viaRequest);
      } catch (error) {
        caught = error;
      }
      expect(caught).toBeInstanceOf(PolicyCallbackError);
      expect((caught as PolicyCallbackError).cause).toBe(thrown);
      expect(policy.rollbacks).toBe(1);
      const blocked = engine.startPreTrade(orderFor(OTHER_ACCOUNT));
      expect(blocked.ok).toBe(false);
      expect(blocked.rejects).toHaveLength(1);
      expect(blocked.rejects[0]).toMatchObject({
        policy: "Engine",
        code: "SystemUnavailable",
        reason: "mutation finalizer failed",
      });
    },
  );

  it.each(["reason", "scope", "code"])(
    "near review-rollback reject keeps its cause, changed=%s",
    (changedField) => {
      const policy = new ReviewInstancePolicy();
      policy.name = "Engine";
      policy.reject = (): PolicyReject => ({
        details: "instance contribution",
        code: changedField === "code" ? REJECT_CODE : "SystemUnavailable",
        scope: changedField === "scope" ? "account" : "order",
        reason:
          changedField === "reason"
            ? "different rollback failure"
            : "review rollback failed",
      });
      const thrown = new RangeError("near-identity rollback failed");
      policy.rollbackFailure = thrown;
      const engine = Engine.builder().preTrade(policy).build();
      let caught: unknown;
      try {
        engine.executePreTrade(order("BUY"));
      } catch (error) {
        caught = error;
      }
      expect(caught).toBeInstanceOf(PolicyCallbackError);
      expect((caught as PolicyCallbackError).cause).toBeInstanceOf(RangeError);
      expect((caught as PolicyCallbackError).cause).toBe(thrown);
      expect(policy.rollbacks).toBe(1);
    },
  );

  it.each([false, true])(
    "returns all rejects after both rollbacks fail, request=%s",
    (viaRequest) => {
      const review = new ReviewInstancePolicy();
      review.rollbackFailure = new Error("review rollback failed");
      const later = new ReviewInstancePolicy();
      later.rollbackFailure = new RangeError("later rollback failed");
      const ready = Engine.builder().preTrade(review, {
        name: "review",
        mode: RuleMode.ReviewWithHold,
      });
      ready.preTrade(later, { name: "later" });
      const engine = ready.build();
      const result = executeReviewOrder(engine, viaRequest);
      expect(result.ok).toBe(false);
      expect(result.reservation).toBeUndefined();
      expect(
        result.rejects.map(({ policy, scope, code, reason, mode }) => ({
          policy,
          scope,
          code,
          reason,
          mode,
        })),
      ).toEqual([
        {
          policy: "Engine",
          scope: "order",
          code: "SystemUnavailable",
          reason: "review rollback failed",
          mode: RuleMode.Reject,
        },
        {
          policy: later.name,
          scope: "order",
          code: REJECT_CODE,
          reason: "review boundary",
          mode: RuleMode.Reject,
        },
      ]);
      expect([review.rollbacks, later.rollbacks]).toEqual([1, 1]);
    },
  );

  it.each(
    [
      RuleMode.Reject,
      RuleMode.ReviewWithHold,
      RuleMode.ReviewWithoutHold,
    ].flatMap((mode) => [false, true].map((fatal) => ({ mode, fatal }))),
  )(
    "keeps drop-copy review bookkeeping unless evaluation fails, mode=$mode, fatal=$fatal",
    ({ mode, fatal }) => {
      const policy = new ReviewInstancePolicy();
      policy.scope = "account";
      policy.recordMode =
        mode === RuleMode.Reject ? RuleMode.ReviewWithHold : RuleMode.Reject;
      policy.code = fatal ? "OrderValueCalculationFailed" : REJECT_CODE;
      const engine = Engine.builder()
        .preTrade(policy, { name: "review", mode })
        .build();
      const result = applyDropCopyAndCommit(
        engine,
        order("BUY"),
        (operation) => {
          expect(operation.accountBlock()).toBeUndefined();
          expect(operation.isAccountBlocked()).toBe(false);
          expect(operation.lock().size()).toBe(1);
          expect(operation.lock().pricesOf(0).map(String)).toEqual(["99"]);
          const adjustments = operation.accountAdjustments();
          expect(adjustments.map(({ entry }) => entry.asset)).toEqual(["USD"]);
          expect(adjustments[0]!.entry.held!.delta.toString()).toBe("2");
        },
      );
      expect(result.ok).toBe(!fatal);
      if (fatal) {
        expect(result.operation).toBeUndefined();
        expect(
          result.rejects.map(({ code, mode }) => ({ code, mode })),
        ).toEqual([
          { code: "OrderValueCalculationFailed", mode: RuleMode.Reject },
        ]);
      } else {
        expect(result.rejects).toEqual([]);
        const next = engine.startPreTrade(order("BUY"));
        expect(next.ok).toBe(true);
        const request = next.request!;
        (next as unknown as { free(): void }).free();
        (request as unknown as { free(): void }).free();
      }
      expect([
        policy.mainCalls,
        policy.commits,
        policy.rollbacks,
        policy.applied,
      ]).toEqual([1, Number(!fatal), Number(fatal), Number(!fatal)]);
    },
  );

  it("lets an account block between stages beat a start without-hold mark", () => {
    const policy = new ReviewInstancePolicy();
    policy.startReject = true;
    policy.mainReject = false;
    const engine = Engine.builder()
      .preTrade(policy, { name: "review", mode: RuleMode.ReviewWithoutHold })
      .build();
    const start = engine.startPreTrade(order("BUY"));
    expect(start.ok).toBe(true);
    expect(
      start.request!.reviews().map(({ policy, mode }) => ({ policy, mode })),
    ).toEqual([{ policy: policy.name, mode: RuleMode.ReviewWithoutHold }]);
    engine.accounts().block(ACCOUNT, "between stages");
    const result = start.request!.execute();
    expect(result.ok).toBe(false);
    expect(result.reservation).toBeUndefined();
    expect(result.rejects.map(({ code, mode }) => ({ code, mode }))).toEqual([
      { code: "AccountBlocked", mode: RuleMode.Reject },
    ]);
    expect([
      policy.startCalls,
      policy.mainCalls,
      policy.commits,
      policy.rollbacks,
    ]).toEqual([1, 0, 0, 0]);
  });

  it("runs main after a confirmed start without-hold mark and keeps the reservation live", () => {
    const policy = new ReviewInstancePolicy();
    policy.startReject = true;
    policy.mainReject = false;
    const engine = Engine.builder()
      .preTrade(policy, { name: "review", mode: RuleMode.ReviewWithoutHold })
      .build();
    const start = engine.startPreTrade({
      ...order("BUY"),
      review: { confirmed: true, alreadyHeld: true },
    });
    expect(start.ok).toBe(true);
    expect(start.request!.reviews()).toEqual([]);
    const result = start.request!.execute();
    expect(result.ok).toBe(true);
    expect(result.rejects).toEqual([]);
    expect(result.reviews).toEqual([]);
    const reservation = result.reservation!;
    expect(reservation.reviews()).toEqual([]);
    expect(reservation.lock().size()).toBe(1);
    expect(reservation.lock().pricesOf(0).map(String)).toEqual(["99"]);
    expect(
      reservation.accountAdjustments().map(({ entry }) => entry.asset),
    ).toEqual(["USD"]);
    reservation.commit();
    expect([
      policy.startCalls,
      policy.mainCalls,
      policy.commits,
      policy.rollbacks,
      policy.applied,
    ]).toEqual([1, 1, 1, 0, 1]);
  });

  it.each([
    { mode: RuleMode.Reject },
    { mode: RuleMode.ReviewWithHold },
    { mode: RuleMode.ReviewWithoutHold },
    {},
    { mode: undefined },
    { mode: null },
  ])("round-trips %o through both stages", (modeFields) => {
    const { mode } = modeFields;
    const entry: PolicyReject = {
      code: REJECT_CODE,
      reason: "order needs scrutiny",
      details: "review test",
      ...(modeFields as Pick<PolicyReject, "mode">),
    };
    const engine = Engine.builder()
      .preTrade({
        name: "rule-mode",
        checkPreTradeStart: (_ctx, order: Order) =>
          order.operation?.side === "SELL" ? [entry] : [],
        performPreTradeCheck: () => ({ rejects: [entry] }),
      })
      .build();

    const start = engine.startPreTrade(order("SELL"));
    const main = engine.executePreTrade(order("BUY"));
    if (mode === undefined || mode === null || mode === RuleMode.Reject) {
      expect(start.ok).toBe(false);
      expect(main.ok).toBe(false);
      expect(start.rejects.map((reject) => reject.mode)).toEqual([
        RuleMode.Reject,
      ]);
      expect(main.rejects.map((reject) => reject.mode)).toEqual([
        RuleMode.Reject,
      ]);
      expect(start.reviews).toEqual([]);
      expect(main.reviews).toEqual([]);
      return;
    }

    expect(start.ok).toBe(true);
    expect(main.ok).toBe(true);
    expect(start.reviews.map((review) => review.mode)).toEqual([mode]);
    expect(main.reviews.map((review) => review.mode)).toEqual([mode]);
    const request = start.request!;
    expect(request.reviews().map((review) => review.mode)).toEqual([mode]);
    const executed = request.execute();
    const expected = mode === RuleMode.ReviewWithHold ? [mode, mode] : [mode];
    expect(executed.reviews.map((review) => review.mode)).toEqual(expected);
    expect(() => request.reviews()).toThrow(LifecycleError);
    const reservation = executed.reservation!;
    expect(reservation.reviews().map((review) => review.mode)).toEqual(
      expected,
    );
    reservation.commit();
    expect(() => reservation.reviews()).toThrow(LifecycleError);
    expect(executed.reviews.map((review) => review.mode)).toEqual(expected);
    main.reservation!.commit();
  });

  it.each([
    ["reject", RangeError],
    ["Review", RangeError],
    [" Reject", RangeError],
    [1, TypeError],
  ] as const)("fails closed on invalid mode %s", (mode, causeType) => {
    const entry: PolicyReject = {
      code: REJECT_CODE,
      reason: "invalid mode",
      details: "",
      mode: mode as RuleMode,
    };
    const startHook = () => [entry];
    const mainHook = () => ({ rejects: [entry] });
    const startEngine = Engine.builder()
      .preTrade({
        name: "invalid-start-mode",
        checkPreTradeStart: startHook,
        checkPreTradeStartDryRun: startHook,
        performPreTradeCheck: () => null,
      })
      .build();
    const mainEngine = Engine.builder()
      .preTrade({
        name: "invalid-main-mode",
        checkPreTradeStart: () => [],
        performPreTradeCheck: mainHook,
        performPreTradeCheckDryRun: mainHook,
      })
      .build();
    const input = order("BUY");

    for (const run of [
      () => startEngine.startPreTrade(input),
      () => startEngine.executePreTrade(input),
      () => startEngine.startPreTradeDryRun(input),
      () => startEngine.executePreTradeDryRun(input),
      () => mainEngine.startPreTrade(input).request!.execute(),
      () => mainEngine.executePreTrade(input),
      () => mainEngine.executePreTradeDryRun(input),
    ]) {
      let failure: unknown;
      try {
        run();
      } catch (error) {
        failure = error;
      }
      expect(failure).toBeInstanceOf(PolicyCallbackError);
      const callbackError = failure as PolicyCallbackError;
      expect(callbackError.cause).toBeInstanceOf(causeType);
      expect((callbackError.cause as Error).message).toContain("reject.mode");
      expect((callbackError.cause as Error).message).toBe(
        typeof mode === "string"
          ? 'reject.mode must be "Reject", "ReviewWithHold", or "ReviewWithoutHold"'
          : "reject.mode must be a string",
      );
      expect(callbackError.result).toBeUndefined();
    }
  });

  it.each([RuleMode.ReviewWithHold, RuleMode.ReviewWithoutHold])(
    "applies %s to main-stage policy results live and in dry-run",
    (mode) => {
      const engine = Engine.builder()
        .preTrade({
          name: "review-result",
          checkPreTradeStart: () => [],
          performPreTradeCheck: () => ({
            rejects: [
              { code: REJECT_CODE, reason: "review", details: "", mode },
            ],
            lockPrices: ["11"],
            accountAdjustments: [new AccountOutcomeEntry("USD")],
          }),
        })
        .build();
      const report = engine.executePreTradeDryRun(order("BUY"));
      const execute = engine.executePreTrade(order("BUY"));
      expect(report.isPass).toBe(true);
      expect(execute.ok).toBe(true);
      const reservation = execute.reservation!;
      const keepsOutput = mode === RuleMode.ReviewWithHold;
      for (const result of [report, reservation]) {
        expect(result.lock().size()).toBe(keepsOutput ? 1 : 0);
        expect(
          result.accountAdjustments().map(({ entry }) => entry.asset),
        ).toEqual(keepsOutput ? ["USD"] : []);
      }
      expect(report.reviews.map((review) => review.mode)).toEqual([mode]);
      reservation.commit();
    },
  );

  it("reports evaluation failures and adjustment-batch entries as hard rejects", () => {
    const mark: PolicyReject = {
      code: REJECT_CODE,
      reason: "review",
      details: "",
      mode: RuleMode.ReviewWithHold,
    };
    const engine = Engine.builder()
      .preTrade({
        name: "effective-rejects",
        checkPreTradeStart: () => [mark],
        performPreTradeCheck: () => ({
          rejects: [{ ...mark, code: "SystemUnavailable" }],
        }),
        applyAccountAdjustment: () => ({ rejects: [mark] }),
      })
      .build();
    const execute = engine.executePreTrade(order("BUY"));
    const report = engine.executePreTradeDryRun(order("BUY"));
    expect(execute.ok).toBe(false);
    expect(report.isPass).toBe(false);
    for (const result of [execute, report]) {
      expect(result.reviews).toEqual([]);
      expect(result.rejects).toHaveLength(1);
      expect(result.rejects[0]!.code).toBe("SystemUnavailable");
      expect(result.rejects[0]!.mode).toBe(RuleMode.Reject);
    }
    const batch = engine.applyAccountAdjustment(ACCOUNT, [
      { operation: { asset: "USD" } },
    ]);
    expect(batch.ok).toBe(false);
    expect(batch.rejects.map((reject) => reject.mode)).toEqual([
      RuleMode.Reject,
    ]);
  });
});

describe("runtime custom policy", () => {
  it("reports an unreadable pre-trade operation account explicitly", () => {
    const policy: Policy = {
      name: "missing-operation-account",
      checkPreTradeStart(ctx) {
        expect(() => ctx.accountId).toThrow(AccountIdError);
        return [];
      },
      performPreTradeCheck: () => ({}),
    };
    expect(Engine.builder().preTrade(policy).build().startPreTrade({}).ok).toBe(
      true,
    );
  });

  it("retains a lazy group snapshot across owned contexts and execute", () => {
    let retained: Context | undefined;
    const seen: bigint[] = [];
    const policy: Policy = {
      name: "snapshot-reader",
      checkPreTradeStart(ctx) {
        retained = ctx;
        expect(ctx.accountId.value).toBe(BigInt(ACCOUNT));
        return [];
      },
      performPreTradeCheck(ctx) {
        expect(ctx.accountId.value).toBe(BigInt(ACCOUNT));
        const account: AccountInfo = ctx;
        seen.push(BigInt(account.accountGroup!.value));
        return {};
      },
      applyExecutionReport(ctx) {
        expect(() => ctx.accountId).toThrow();
        return null;
      },
    };
    const engine = Engine.builder().preTrade(policy).build();
    const before = AccountGroupId.fromInt(3);
    const after = AccountGroupId.fromInt(4);
    const accounts = engine.accounts();
    accounts.registerGroup([ACCOUNT], before);
    const started = engine.startPreTrade(order("BUY"));
    accounts.unregisterGroup([ACCOUNT], before);
    accounts.registerGroup([ACCOUNT], after);
    expect(retained!.accountGroup!.value).toBe(after.value);
    accounts.unregisterGroup([ACCOUNT], after);
    accounts.registerGroup([ACCOUNT], before);
    const executed = started.request!.execute();
    executed.reservation!.rollback();
    expect(seen).toEqual([BigInt(after.value)]);
    engine.applyExecutionReport({});
  });

  it("accepts an order its callback passes", () => {
    const engine = Engine.builder().preTrade(sellGate).build();

    const result = engine.executePreTrade(order("BUY"));
    expect(result.ok).toBe(true);
    expect(result.rejects).toHaveLength(0);
    // Finalize the reservation the accept produced.
    expect(() => result.reservation!.commit()).not.toThrow();
  });

  it("rejects an order its callback refuses, surfacing the code and scope", () => {
    const engine = Engine.builder().preTrade(sellGate).build();

    const result = engine.executePreTrade(order("SELL"));
    expect(result.ok).toBe(false);
    expect(result.reservation).toBeUndefined();
    expect(result.rejects).toHaveLength(1);

    const reject = result.rejects[0]!;
    expect(reject.code).toBe(REJECT_CODE);
    expect(reject.scope).toBe("order");
    expect(reject.policy).toBe("sell-gate");
    expect(reject.reason).toBe("sells are disabled for this desk");
  });

  it("drop copy discards custom rejects and preserves accepted output", () => {
    const policy: Policy = {
      name: "drop-copy-result",
      policyGroupId: 7,
      checkPreTradeStart: () => [],
      performPreTradeCheck: () => ({
        rejects: [
          {
            code: REJECT_CODE,
            reason: "test boundary exceeded",
            details: "drop copy must retain the accepted output",
            scope: "account",
          },
        ],
        accountAdjustments: [new AccountOutcomeEntry("USD")],
        lockPrices: [Price.fromString("13")],
      }),
    };
    const engine = Engine.builder().preTrade(policy).build();

    const result = engine.applyDropCopy(order("BUY"));

    expect(result.ok).toBe(true);
    expect(result.rejects).toHaveLength(0);
    const operation = result.operation!;
    expect(operation.lock().size()).toBe(1);
    expect(
      operation
        .lock()
        .pricesOf(7)
        .map((price) => price.toString()),
    ).toEqual(["13"]);
    const adjustments = operation.accountAdjustments();
    expect(adjustments).toHaveLength(1);
    expect(adjustments[0]?.policyGroupId).toBe(7);
    expect(adjustments[0]?.entry.asset).toBe("USD");
    expect(operation.accountBlock()?.code).toBe("AccountBlocked");
    expect(operation.accountBlock()?.reason).toBe("test boundary exceeded");
    operation.commit();

    const blocked = engine.startPreTrade(order("BUY"));
    expect(blocked.ok).toBe(false);
    expect(blocked.rejects[0]?.reason).toBe("test boundary exceeded");
  });

  it("applies a custom account block before returning the operation", () => {
    const policy: Policy = {
      name: "drop-copy-account-block",
      checkPreTradeStart: () => [],
      performPreTradeCheck: () => ({
        rejects: [
          {
            code: REJECT_CODE,
            reason: "account boundary exceeded",
            details: "the block is applied before return",
            scope: "account",
          },
        ],
      }),
    };
    const engine = Engine.builder().preTrade(policy).build();

    const result = engine.applyDropCopy(order("BUY"));

    expect(result.ok).toBe(true);
    const operation = result.operation!;
    expect(operation.accountBlock()?.reason).toBe("account boundary exceeded");
    expect(operation.isAccountBlocked()).toBe(true);
    operation.commit();

    const blocked = engine.startPreTrade(order("BUY"));
    expect(blocked.ok).toBe(false);
    expect(blocked.rejects[0]?.code).toBe("AccountBlocked");
  });

  it("runs on a pre-blocked account and reports the apply-time snapshot", () => {
    const engine = Engine.builder().preTrade(sellGate).build();
    engine.accounts().block(ACCOUNT, "existing account block");

    const result = engine.applyDropCopy(order("BUY"));

    expect(result.ok).toBe(true);
    const operation = result.operation!;
    expect(operation.accountBlock()).toBeUndefined();
    expect(operation.isAccountBlocked()).toBe(true);
    operation.commit();
  });

  it("runs on a pre-blocked account group", () => {
    const engine = Engine.builder().preTrade(sellGate).build();
    const group = AccountGroupId.fromInt(7);
    const accounts = engine.accounts();
    accounts.registerGroup([ACCOUNT], group);
    accounts.blockGroup(group, "existing group block");

    const result = engine.applyDropCopy(order("BUY"));

    expect(result.ok).toBe(true);
    const operation = result.operation!;
    expect(operation.accountBlock()).toBeUndefined();
    expect(operation.isAccountBlocked()).toBe(true);
    operation.commit();
  });

  it("drop copy runs price-independent policies for market orders", () => {
    let calls = 0;
    const engine = Engine.builder()
      .preTrade({
        name: "must-not-run",
        checkPreTradeStart: () => {
          calls += 1;
          return [];
        },
        performPreTradeCheck: () => ({}),
      })
      .build();
    const market = order("BUY");
    Reflect.deleteProperty(market.operation, "price");

    const result = applyDropCopyAndCommit(engine, market);

    expect(result.ok).toBe(true);
    expect(result.operation).toBeDefined();
    expect(calls).toBe(1);
  });

  it("rejects drop copy without an account before policies run", () => {
    let calls = 0;
    const engine = Engine.builder()
      .preTrade({
        name: "must-not-run",
        checkPreTradeStart: () => {
          calls += 1;
          return [];
        },
        performPreTradeCheck: () => ({}),
      })
      .build();
    const anonymous = order("BUY");
    Reflect.deleteProperty(anonymous.operation, "accountId");

    const result = applyDropCopyAndCommit(engine, anonymous);

    expect(result.ok).toBe(false);
    expect(result.operation).toBeUndefined();
    expect(result.rejects).toHaveLength(1);
    expect(result.rejects[0]?.code).toBe("MissingRequiredField");
    expect(calls).toBe(0);
  });

  it("drop copy exposes missing fields as business rejects", () => {
    const engine = Engine.builder()
      .preTrade({
        name: "missing-field",
        checkPreTradeStart: () => [],
        performPreTradeCheck: () => ({
          rejects: [
            {
              code: "MissingRequiredField",
              reason: "missing limit price",
              details: "policy needs a limit price",
            },
          ],
        }),
      })
      .build();

    const result = applyDropCopyAndCommit(engine, order("BUY"));

    expect(result.ok).toBe(false);
    expect(result.operation).toBeUndefined();
    expect(result.rejects).toHaveLength(1);
    expect(result.rejects[0]?.code).toBe("MissingRequiredField");
  });

  it("drop copy rethrows custom policy exceptions", () => {
    const thrown = new Error("drop-copy callback failed");
    const engine = Engine.builder()
      .preTrade({
        name: "throwing-drop-copy",
        checkPreTradeStart: () => [],
        performPreTradeCheck: () => {
          throw thrown;
        },
      })
      .build();

    let caught: unknown;
    try {
      engine.applyDropCopy(order("BUY"));
    } catch (error) {
      caught = error;
    }
    expect(caught).toBeInstanceOf(PolicyCallbackError);
    expect((caught as PolicyCallbackError).cause).toBe(thrown);
  });

  it("rejects synchronous engine re-entry without poisoning the engine", () => {
    let reenter = true;
    const engine = Engine.builder()
      .preTrade({
        name: "reentrant-drop-copy",
        checkPreTradeStart: () => [],
        performPreTradeCheck: () => {
          if (reenter) {
            engine.applyDropCopy(order("BUY"));
          }
          return {};
        },
      })
      .build();

    let caught: unknown;
    try {
      engine.applyDropCopy(order("BUY"));
    } catch (error) {
      caught = error;
    }

    expect(caught).toBeInstanceOf(PolicyCallbackError);
    expect((caught as PolicyCallbackError).cause).toBeInstanceOf(
      LifecycleError,
    );

    reenter = false;
    expect(applyDropCopyAndCommit(engine, order("BUY")).ok).toBe(true);
  });

  it("allows a distinct engine to run from a policy callback", () => {
    const nested = Engine.builder().preTrade(sellGate).build();
    let nestedAccepted = false;
    const engine = Engine.builder()
      .preTrade({
        name: "separate-engine",
        checkPreTradeStart: () => [],
        performPreTradeCheck: () => {
          const nestedResult = nested.executePreTrade(order("BUY"));
          nestedAccepted = nestedResult.ok;
          nestedResult.reservation?.commit();
          return {};
        },
      })
      .build();

    expect(applyDropCopyAndCommit(engine, order("BUY")).ok).toBe(true);
    expect(nestedAccepted).toBe(true);
  });

  it("rejects same-engine re-entry from every entry point running callbacks", () => {
    // `applyDropCopy` is covered above; the same rule holds for every other
    // entry point that can invoke a policy callback.
    let reenter: (() => void) | undefined;
    const probe: Policy = {
      name: "reentry-probe",
      checkPreTradeStart: (): Iterable<PolicyReject> => {
        reenter?.();
        return [];
      },
      performPreTradeCheck: () => {
        reenter?.();
        return null;
      },
      applyExecutionReport: () => {
        reenter?.();
        return null;
      },
      applyAccountAdjustment: () => {
        reenter?.();
        return null;
      },
    };
    const engine = Engine.builder().preTrade(probe).build();
    const accounts = engine.accounts();
    const configurator = engine.configure();
    const adjustment = {
      operation: { asset: "USD" },
      amount: { balance: AdjustmentAmount.absolute("1") },
    };
    const entryPoints: ReadonlyArray<readonly [string, () => void]> = [
      ["startPreTrade", () => void engine.startPreTrade(order("BUY"))],
      ["executePreTrade", () => void engine.executePreTrade(order("BUY"))],
      [
        "startPreTradeDryRun",
        () => void engine.startPreTradeDryRun(order("BUY")),
      ],
      [
        "executePreTradeDryRun",
        () => void engine.executePreTradeDryRun(order("BUY")),
      ],
      ["applyExecutionReport", () => void engine.applyExecutionReport({})],
      [
        "applyAccountAdjustment",
        () => void engine.applyAccountAdjustment(ACCOUNT, [adjustment]),
      ],
    ];

    for (const [name, call] of entryPoints) {
      reenter = call;
      let caught: unknown;
      try {
        call();
      } catch (error) {
        caught = error;
      } finally {
        reenter = undefined;
      }
      expect(caught, name).toBeInstanceOf(PolicyCallbackError);
      expect((caught as PolicyCallbackError).cause, name).toBeInstanceOf(
        LifecycleError,
      );
    }

    const facades: ReadonlyArray<readonly [string, () => void]> = [
      ["accounts facade", () => void accounts.groupOf(ACCOUNT)],
      [
        "configure facade",
        () => void configurator.rateLimit("missing-policy", {}),
      ],
    ];
    for (const [name, facadeCall] of facades) {
      reenter = facadeCall;
      let caught: unknown;
      try {
        engine.applyDropCopy(order("BUY"));
      } catch (error) {
        caught = error;
      } finally {
        reenter = undefined;
      }
      expect(caught, name).toBeInstanceOf(PolicyCallbackError);
      expect((caught as PolicyCallbackError).cause, name).toBeInstanceOf(
        LifecycleError,
      );
    }

    // The deferred request handle enforces the same rule.
    const start = engine.startPreTrade(order("BUY"));
    const request = start.request;
    expect(request).toBeDefined();
    let deferred: unknown;
    reenter = () => void request?.execute();
    try {
      request?.execute();
    } catch (error) {
      deferred = error;
    } finally {
      reenter = undefined;
    }
    expect(deferred).toBeInstanceOf(PolicyCallbackError);
    expect((deferred as PolicyCallbackError).cause).toBeInstanceOf(
      LifecycleError,
    );
  });

  it("rejects the drop-copy recorder during an ordinary callback", () => {
    const engine = Engine.builder()
      .preTrade({
        name: "ordinary-recorder",
        checkPreTradeStart: (ctx) => {
          ctx.recordDropCopyStartMutation(
            new Mutation(
              () => undefined,
              () => undefined,
            ),
          );
          return [];
        },
        performPreTradeCheck: () => ({}),
      })
      .build();

    let caught: unknown;
    try {
      engine.startPreTrade(order("BUY"));
    } catch (error) {
      caught = error;
    }

    expect(caught).toBeInstanceOf(PolicyCallbackError);
    expect((caught as PolicyCallbackError).cause).toBeInstanceOf(
      LifecycleError,
    );
  });

  it("rejects same-engine re-entry from an implicit rollback callback", () => {
    const other = Engine.builder().preTrade(sellGate).build();
    let sameEngine: unknown;
    let otherEngineAccepted = false;
    const engine = Engine.builder()
      .preTrade({
        name: "implicit-rollback-reentry",
        checkPreTradeStart: (): Iterable<PolicyReject> => [],
        performPreTradeCheck: () => ({
          mutations: [
            new Mutation(
              () => undefined,
              () => {
                try {
                  engine.applyDropCopy(order("BUY"));
                } catch (error) {
                  sameEngine = error;
                }
                otherEngineAccepted = applyDropCopyAndCommit(
                  other,
                  order("BUY"),
                ).ok;
              },
            ),
          ],
        }),
      })
      .build();

    const executed = engine.executePreTrade(order("BUY"));
    expect(executed.ok).toBe(true);
    // Releasing the only handle runs the implicit rollback, which drives the
    // mutation's rollback callback with no JS call left to receive an error.
    (executed as unknown as { free(): void }).free();

    expect(sameEngine).toBeInstanceOf(LifecycleError);
    expect(otherEngineAccepted).toBe(true);
  });

  it("exposes drop-copy mode in both stages and keeps gated bookkeeping under a business reject", () => {
    const startModes: boolean[] = [];
    const mainModes: boolean[] = [];
    let value = 0;
    let mainCommits = 0;
    let mainRollbacks = 0;
    const engine = Engine.builder()
      .preTrade({
        name: "drop-copy-start-mutation",
        checkPreTradeStart: (ctx) => {
          startModes.push(ctx.isDropCopy);
          if (ctx.isDropCopy) {
            const previous = value;
            value += 1;
            ctx.recordDropCopyStartMutation(
              new Mutation(
                () => undefined,
                () => {
                  value = previous;
                },
              ),
            );
          }
          return [];
        },
        // Registers the main-stage mutation and account adjustment only in
        // drop copy, and returns the same ordinary reject in both modes.
        performPreTradeCheck: (ctx) => {
          mainModes.push(ctx.isDropCopy);
          const rejects: PolicyReject[] = [
            {
              code: REJECT_CODE,
              reason: "ordinary reject",
              details: "returned in both modes",
              scope: "order",
            },
          ];
          if (!ctx.isDropCopy) {
            return { rejects };
          }
          return {
            rejects,
            mutations: [
              new Mutation(
                () => {
                  mainCommits += 1;
                },
                () => {
                  mainRollbacks += 1;
                },
              ),
            ],
            accountAdjustments: [new AccountOutcomeEntry("EUR")],
          };
        },
      })
      .build();

    const ordinary = engine.executePreTrade(order("BUY"));
    expect(ordinary.ok).toBe(false);
    expect(ordinary.rejects.map((reject) => reject.code)).toEqual([
      REJECT_CODE,
    ]);
    expect(startModes).toEqual([false]);
    expect(mainModes).toEqual([false]);
    expect([mainCommits, mainRollbacks]).toEqual([0, 0]);

    const result = engine.applyDropCopy(order("BUY"));
    expect(result.ok).toBe(true);
    const operation = result.operation!;
    expect(
      operation
        .accountAdjustments()
        .map((adjustment) => adjustment.entry.asset),
    ).toEqual(["EUR"]);
    operation.commit();

    expect(startModes).toEqual([false, true]);
    expect(mainModes).toEqual([false, true]);
    expect(value).toBe(1);
    expect([mainCommits, mainRollbacks]).toEqual([1, 0]);
  });

  it("finalizes drop-copy operations exactly once", () => {
    let value = 0;
    const engine = Engine.builder()
      .preTrade({
        name: "drop-copy-finalization",
        checkPreTradeStart: () => [],
        performPreTradeCheck: () => {
          const previous = value;
          value += 1;
          return {
            mutations: [
              new Mutation(
                () => undefined,
                () => {
                  value = previous;
                },
              ),
            ],
          };
        },
      })
      .build();

    const committed = engine.applyDropCopy(order("BUY")).operation!;
    expect(value).toBe(1);
    committed.commit();
    expect(value).toBe(1);
    expect(() => committed.commit()).toThrow(LifecycleError);
    expect(() => committed.rollback()).toThrow(LifecycleError);
    // Accessors follow the reservation: they are readable only while live.
    expect(() => committed.lock()).toThrow(LifecycleError);
    expect(() => committed.accountAdjustments()).toThrow(LifecycleError);
    expect(() => committed.accountBlock()).toThrow(LifecycleError);
    expect(() => committed.isAccountBlocked()).toThrow(LifecycleError);

    const rolledBack = engine.applyDropCopy(order("BUY")).operation!;
    expect(value).toBe(2);
    rolledBack.rollback();
    expect(value).toBe(1);
    expect(() => rolledBack.rollback()).toThrow(LifecycleError);
    expect(() => rolledBack.commit()).toThrow(LifecycleError);
  });

  it("keeps repeated operation property reads on one lifecycle", () => {
    const engine = Engine.builder().preTrade(sellGate).build();

    const result = engine.applyDropCopy(order("BUY"));
    const first = result.operation!;
    const second = result.operation!;
    first.commit();
    expect(() => second.rollback()).toThrow(LifecycleError);
  });

  it("rolls an active drop-copy operation back when freed", () => {
    let value = 0;
    const engine = Engine.builder()
      .preTrade({
        name: "drop-copy-free-rollback",
        checkPreTradeStart: () => [],
        performPreTradeCheck: () => {
          const previous = value;
          value += 1;
          return {
            mutations: [
              new Mutation(
                () => undefined,
                () => {
                  value = previous;
                },
              ),
            ],
          };
        },
      })
      .build();

    const result = engine.applyDropCopy(order("BUY"));
    expect(result.ok).toBe(true);
    const operation = result.operation!;
    expect(value).toBe(1);
    // Rollback runs once the last handle sharing the lifecycle is released.
    result.free();
    operation.free();

    expect(value).toBe(0);
  });

  it("reports an explicit rollback callback failure", () => {
    const thrown = new Error("explicit drop-copy rollback failed");
    const request = order("BUY");
    const engine = Engine.builder()
      .preTrade({
        name: "drop-copy-explicit-rollback-failure",
        checkPreTradeStart: () => [],
        performPreTradeCheck: () => ({
          mutations: [
            new Mutation(
              () => undefined,
              () => {
                throw thrown;
              },
            ),
          ],
        }),
      })
      .build();

    const operation = engine.applyDropCopy(request).operation!;
    let caught: unknown;
    try {
      operation.rollback();
    } catch (error) {
      caught = error;
    }
    expect(caught).toBeInstanceOf(PolicyCallbackError);
    expect((caught as PolicyCallbackError).cause).toBe(thrown);
    expect((caught as PolicyCallbackError).result).toBeUndefined();
    expect(() => operation.rollback()).toThrow(LifecycleError);

    // The throw reaches this caller, and independently arms the kill switch:
    // a finalizer has no right to fail. The mutation is a custom policy's, so
    // the block covers every account.
    const after = engine.startPreTrade(request);
    expect(after.ok).toBe(false);
    expect(after.rejects[0]?.code).toBe("SystemUnavailable");
  });

  it("reports a commit callback failure without rolling mutations back", () => {
    const thrown = new Error("mutation commit failed");
    const state = [false, false, false];
    const engine = Engine.builder()
      .preTrade({
        name: "drop-copy-failing-commit",
        checkPreTradeStart: () => [],
        performPreTradeCheck: () => ({
          mutations: [
            new Mutation(
              () => {
                state[0] = true;
              },
              () => {
                state[0] = false;
              },
            ),
            new Mutation(
              () => {
                state[1] = true;
                throw thrown;
              },
              () => {
                state[1] = false;
              },
            ),
            new Mutation(
              () => {
                state[2] = true;
              },
              () => {
                state[2] = false;
              },
            ),
          ],
        }),
      })
      .build();

    const operation = engine.applyDropCopy(order("BUY")).operation!;
    let caught: unknown;
    try {
      operation.commit();
    } catch (error) {
      caught = error;
    }

    expect(caught).toBeInstanceOf(PolicyCallbackError);
    expect((caught as PolicyCallbackError).cause).toBe(thrown);
    expect((caught as PolicyCallbackError).result).toBeUndefined();
    // A failing commit callback never stops the batch and nothing rolls back.
    expect(state).toEqual([true, true, true]);
    // It still arms the kill switch: a finalizer has no right to fail.
    const after = engine.startPreTrade(order("BUY"));
    expect(after.ok).toBe(false);
    expect(after.rejects[0]?.code).toBe("SystemUnavailable");
  });

  it("rolls a registered start mutation back on fatal evaluation", () => {
    let value = 0;
    const engine = Engine.builder()
      .preTrade({
        name: "drop-copy-start-rollback",
        checkPreTradeStart: (ctx) => {
          const previous = value;
          value += 1;
          ctx.recordDropCopyStartMutation(
            new Mutation(
              () => undefined,
              () => {
                value = previous;
              },
            ),
          );
          return [
            {
              code: "MissingRequiredField",
              reason: "missing field",
              details: "forced after start-stage mutation",
            },
          ];
        },
        performPreTradeCheck: () => ({}),
      })
      .build();

    const result = applyDropCopyAndCommit(engine, order("BUY"));

    expect(result.ok).toBe(false);
    expect(value).toBe(0);
  });

  it("safety-blocks when compensating a fatal drop-copy exit fails", () => {
    const thrown = new Error("drop-copy rollback failed");
    const engine = Engine.builder()
      .preTrade({
        name: "failing-drop-copy-rollback",
        checkPreTradeStart: () => [],
        performPreTradeCheck: () => ({
          rejects: [
            {
              code: "MissingRequiredField",
              reason: "fatal evaluation failure",
              details: "forced failure",
            },
          ],
          mutations: [
            new Mutation(
              () => undefined,
              () => {
                throw thrown;
              },
            ),
          ],
        }),
      })
      .build();

    let caught: unknown;
    try {
      engine.applyDropCopy(order("BUY"));
    } catch (error) {
      caught = error;
    }

    expect(caught).toBeInstanceOf(PolicyCallbackError);
    const failure = caught as PolicyCallbackError;
    expect(failure.cause).toBe(thrown);
    expect(failure.result).toBeUndefined();
    const blocked = engine.startPreTrade(order("BUY"));
    expect(blocked.ok).toBe(false);
    expect(blocked.rejects[0]?.code).toBe("SystemUnavailable");
  });

  it("rolls back a main-stage mutation on a fatal drop-copy reject", () => {
    let value = 0;
    const engine = Engine.builder()
      .preTrade({
        name: "main-stage-fatal-mutation",
        checkPreTradeStart: () => [],
        performPreTradeCheck: () => {
          value += 1;
          return {
            rejects: [
              {
                code: "MissingRequiredField",
                reason: "missing field",
                details: "forced fatal result",
              },
            ],
            mutations: [
              new Mutation(
                () => undefined,
                () => {
                  value -= 1;
                },
              ),
            ],
          };
        },
      })
      .build();

    const result = applyDropCopyAndCommit(engine, order("BUY"));

    expect(result.ok).toBe(false);
    expect(value).toBe(0);
  });

  it("commits a main-stage mutation with an ordinary drop-copy reject", () => {
    let committed = false;
    const engine = Engine.builder()
      .preTrade({
        name: "main-stage-ordinary-mutation",
        checkPreTradeStart: () => [],
        performPreTradeCheck: () => ({
          rejects: [
            {
              code: REJECT_CODE,
              reason: "ordinary reject",
              details: "drop copy keeps this result",
            },
          ],
          mutations: [
            new Mutation(
              () => {
                committed = true;
              },
              () => {
                committed = false;
              },
            ),
          ],
        }),
      })
      .build();

    const result = applyDropCopyAndCommit(engine, order("BUY"));

    expect(result.ok).toBe(true);
    expect(committed).toBe(true);
  });

  // Only a panic that abandons the operation bypasses the wrapper, and that is
  // decided structurally. A thrown value that merely looks like an engine
  // defect must still arrive wrapped.
  it("wraps a callback error that mimics the internal-error name", () => {
    const lookalike = new Error("thrown by the policy, not by the engine");
    lookalike.name = "InternalError";
    const engine = Engine.builder()
      .preTrade({
        name: "internal-error-lookalike",
        checkPreTradeStart: () => [],
        performPreTradeCheck: () => ({
          mutations: [
            new Mutation(
              () => {
                throw lookalike;
              },
              () => undefined,
            ),
          ],
        }),
      })
      .build();

    const operation = engine.applyDropCopy(order("BUY")).operation!;
    let caught: unknown;
    try {
      operation.commit();
    } catch (error) {
      caught = error;
    }

    expect(caught).toBeInstanceOf(PolicyCallbackError);
    const failure = caught as PolicyCallbackError;
    expect(failure.cause).toBe(lookalike);
    expect(failure.result).toBeUndefined();
  });

  it("binds mutation callbacks to their mutation object", () => {
    const mutation = {
      value: 0,
      commit() {
        this.value = 1;
      },
      rollback() {
        this.value = -1;
      },
    };
    const engine = Engine.builder()
      .preTrade({
        name: "bound-mutation",
        checkPreTradeStart: () => [],
        performPreTradeCheck: () => ({ mutations: [mutation] }),
      })
      .build();

    expect(applyDropCopyAndCommit(engine, order("BUY")).ok).toBe(true);
    expect(mutation.value).toBe(1);
  });

  it("validates policy reject userData before narrowing to wasm32", () => {
    const withUserData = (userData: number | bigint): Engine =>
      Engine.builder()
        .preTrade({
          name: "user-data",
          checkPreTradeStart: () => [
            {
              code: REJECT_CODE,
              reason: "token",
              details: "",
              userData,
            },
          ],
          performPreTradeCheck: () => ({}),
        })
        .build();

    const maximum = withUserData(0xffff_ffff).startPreTrade(order("BUY"));
    expect(maximum.rejects[0]?.userData).toBe(0xffff_ffffn);
    let caught: unknown;
    try {
      withUserData(0x1_0000_0000).startPreTrade(order("BUY"));
    } catch (error) {
      caught = error;
    }
    expect(caught).toBeInstanceOf(PolicyCallbackError);
    const cause = (caught as PolicyCallbackError).cause;
    expect(cause).toBeInstanceOf(RangeError);
    expect(cause).toBeInstanceOf(OpenpitError);
  });

  it("wraps a pre-trade callback failure with its original cause", () => {
    const thrown = new Error("policy callback blew up");
    const exploding: Policy = {
      name: "exploding",
      checkPreTradeStart(): Iterable<PolicyReject> {
        return [];
      },
      performPreTradeCheck(): PolicyPreTradeResult {
        throw thrown;
      },
    };

    const engine = Engine.builder().preTrade(exploding).build();

    let caught: unknown;
    try {
      engine.executePreTrade(order("BUY"));
    } catch (error) {
      caught = error;
    }
    expect(caught).toBeInstanceOf(PolicyCallbackError);
    expect((caught as PolicyCallbackError).cause).toBe(thrown);
    expect((caught as PolicyCallbackError).result).toBeUndefined();
    expect((caught as Error).message).toMatch(/policy callback blew up/);
  });

  it.each([
    ["Promise", () => Promise.resolve({})],
    ["thenable", () => ({ then: () => undefined })],
    ["malformed primitive", () => false],
    ["Date", () => new Date()],
    ["Map", () => new Map()],
  ])("rejects a %s main-stage return instead of passing", (_name, callback) => {
    const policy = {
      name: "invalid-main-return",
      checkPreTradeStart: () => [],
      performPreTradeCheck: callback,
    } as unknown as Policy;

    let caught: unknown;
    try {
      Engine.builder().preTrade(policy).build().executePreTrade(order("BUY"));
    } catch (error) {
      caught = error;
    }

    expect(caught).toBeInstanceOf(PolicyCallbackError);
    expect((caught as PolicyCallbackError).cause).toBeInstanceOf(TypeError);
  });

  it("observes a rejected native Promise after rejecting the async return", async () => {
    const unhandled: unknown[] = [];
    const onUnhandled = (reason: unknown): void => {
      unhandled.push(reason);
    };
    process.on("unhandledRejection", onUnhandled);

    try {
      const policy = {
        name: "rejected-promise-return",
        checkPreTradeStart: () => [],
        performPreTradeCheck: () => Promise.reject(new Error("async failure")),
      } as unknown as Policy;

      expect(() =>
        Engine.builder().preTrade(policy).build().executePreTrade(order("BUY")),
      ).toThrow(PolicyCallbackError);
      await new Promise((resolve) => setTimeout(resolve, 0));
      expect(unhandled).toEqual([]);
    } finally {
      process.off("unhandledRejection", onUnhandled);
    }
  });

  it("does not invoke a foreign thenable while rejecting it", () => {
    let thenCalls = 0;
    const policy = {
      name: "foreign-thenable-return",
      checkPreTradeStart: () => [],
      performPreTradeCheck: () => ({
        then: () => {
          thenCalls += 1;
        },
      }),
    } as unknown as Policy;

    expect(() =>
      Engine.builder().preTrade(policy).build().executePreTrade(order("BUY")),
    ).toThrow(PolicyCallbackError);
    expect(thenCalls).toBe(0);
  });

  it("rejects an async post-trade return instead of dropping it", () => {
    const policy = {
      name: "async-post-trade",
      checkPreTradeStart: () => [],
      performPreTradeCheck: () => ({}),
      applyExecutionReport: () =>
        Promise.resolve({
          accountBlocks: [],
          accountAdjustments: [],
        }),
    } as unknown as Policy;

    let caught: unknown;
    try {
      Engine.builder().preTrade(policy).build().applyExecutionReport({});
    } catch (error) {
      caught = error;
    }

    expect(caught).toBeInstanceOf(PolicyCallbackError);
    expect((caught as PolicyCallbackError).cause).toBeInstanceOf(TypeError);
    expect((caught as PolicyCallbackError).result).toBeInstanceOf(
      PostTradeResult,
    );
  });

  it("rejects a malformed post-trade object instead of dropping it", () => {
    const policy = {
      name: "malformed-post-trade",
      checkPreTradeStart: () => [],
      performPreTradeCheck: () => ({}),
      applyExecutionReport: () => ({ unexpected: true }),
    } as unknown as Policy;

    expect(() =>
      Engine.builder().preTrade(policy).build().applyExecutionReport({}),
    ).toThrow(PolicyCallbackError);
  });

  it("rejects a built-in object as a post-trade record", () => {
    const policy = {
      name: "built-in-post-trade",
      checkPreTradeStart: () => [],
      performPreTradeCheck: () => ({}),
      applyExecutionReport: () => new Map(),
    } as unknown as Policy;

    expect(() =>
      Engine.builder().preTrade(policy).build().applyExecutionReport({}),
    ).toThrow(PolicyCallbackError);
  });

  it("rejects an async account-adjustment return instead of passing", () => {
    const policy = {
      name: "async-account-adjustment",
      checkPreTradeStart: () => [],
      performPreTradeCheck: () => ({}),
      applyAccountAdjustment: () => Promise.resolve([]),
    } as unknown as Policy;

    let caught: unknown;
    try {
      Engine.builder()
        .preTrade(policy)
        .build()
        .applyAccountAdjustment(ACCOUNT, [
          {
            operation: { asset: "USD" },
            amount: { balance: AdjustmentAmount.absolute("1") },
          },
        ]);
    } catch (error) {
      caught = error;
    }

    expect(caught).toBeInstanceOf(PolicyCallbackError);
    expect((caught as PolicyCallbackError).cause).toBeInstanceOf(TypeError);
    expect((caught as PolicyCallbackError).result).toBeInstanceOf(
      AccountAdjustmentBatchResult,
    );
  });

  it.each([
    ["Promise", () => Promise.resolve(undefined)],
    ["thenable", () => ({ then: () => undefined })],
  ] as const)(
    "rejects a %s returned by mutation callbacks",
    (_kind, invalid) => {
      for (const action of ["commit", "rollback"] as const) {
        const policy = {
          name: `invalid-mutation-${action}`,
          checkPreTradeStart: () => [],
          performPreTradeCheck: () => ({
            mutations: [
              {
                commit: action === "commit" ? invalid : () => undefined,
                rollback: action === "rollback" ? invalid : () => undefined,
              },
            ],
          }),
        } as unknown as Policy;
        const reservation = Engine.builder()
          .preTrade(policy)
          .build()
          .executePreTrade(order("BUY")).reservation!;

        let caught: unknown;
        try {
          reservation[action]();
        } catch (error) {
          caught = error;
        }

        expect(caught).toBeInstanceOf(PolicyCallbackError);
        expect((caught as PolicyCallbackError).cause).toBeInstanceOf(TypeError);
      }
    },
  );

  it("attaches the reconciled post-trade result to callback failures", () => {
    const thrown = new Error("post-trade callback failed");
    const exploding: Policy = {
      name: "post-trade-exploding",
      checkPreTradeStart: () => [],
      performPreTradeCheck: () => ({}),
      applyExecutionReport: () => {
        throw thrown;
      },
    };
    const engine = Engine.builder().preTrade(exploding).build();

    let caught: unknown;
    try {
      engine.applyExecutionReport({
        operation: {
          underlyingAsset: "AAPL",
          settlementAsset: "USD",
          accountId: ACCOUNT,
          side: "BUY",
        },
      });
    } catch (error) {
      caught = error;
    }
    expect(caught).toBeInstanceOf(PolicyCallbackError);
    expect((caught as PolicyCallbackError).cause).toBe(thrown);
    expect((caught as PolicyCallbackError).result).toBeInstanceOf(
      PostTradeResult,
    );
  });

  it("attaches the reconciled account-adjustment result to callback failures", () => {
    const thrown = new Error("account-adjustment callback failed");
    const exploding: Policy = {
      name: "adjustment-exploding",
      checkPreTradeStart: () => [],
      performPreTradeCheck: () => ({}),
      applyAccountAdjustment: () => {
        throw thrown;
      },
    };
    const engine = Engine.builder().preTrade(exploding).build();

    let caught: unknown;
    try {
      engine.applyAccountAdjustment(ACCOUNT, [
        {
          operation: { asset: "USD" },
          amount: { balance: AdjustmentAmount.absolute("1") },
        },
      ]);
    } catch (error) {
      caught = error;
    }
    expect(caught).toBeInstanceOf(PolicyCallbackError);
    expect((caught as PolicyCallbackError).cause).toBe(thrown);
    expect((caught as PolicyCallbackError).result).toBeInstanceOf(
      AccountAdjustmentBatchResult,
    );
  });

  it("keeps PostTradeResult constructor inputs usable", () => {
    const block = new AccountBlock(
      "constructor-inputs",
      "Other",
      "blocked",
      "test block",
      undefined,
    );
    const outcome = new AccountAdjustmentOutcome(
      7,
      new AccountOutcomeEntry("USD"),
    );
    const pnl = new AccountPnlOutcome(
      7,
      ACCOUNT,
      new PnlOutcomeAmount("1.25", "7.5"),
      undefined,
    );

    const result = new PostTradeResult([block], [pnl], [outcome]);

    expect(block.clone().reason).toBe("blocked");
    expect(outcome.clone().entry.asset).toBe("USD");
    expect(pnl.clone().pnl?.delta.toString()).toBe("1.25");
    expect(result.accountBlocks[0]?.policy).toBe("constructor-inputs");
    expect(result.accountAdjustments[0]?.policyGroupId).toBe(7);
    expect(result.accountPnls[0]?.pnl?.delta.toString()).toBe("1.25");
  });

  describe.each([
    { argument: "accountBlocks", position: 0, expected: "AccountBlock" },
    { argument: "accountPnls", position: 1, expected: "AccountPnlOutcome" },
    {
      argument: "accountAdjustments",
      position: 2,
      expected: "AccountAdjustmentOutcome",
    },
  ])("PostTradeResult $argument", ({ position, expected }) => {
    it.each([
      { length: 2 ** 32 - 1, errorType: RangeError },
      { length: 1, errorType: TypeError },
    ])(
      "rejects sparse arrays of length $length safely",
      ({ length, errorType }) => {
        const engines = [
          Engine.builder().preTrade(sellGate).build(),
          Engine.builder().preTrade(sellGate).build(),
        ];
        const block = new AccountBlock(
          "constructor-inputs",
          "Other",
          "blocked",
          "test block",
          undefined,
        );
        const outcome = new AccountAdjustmentOutcome(
          7,
          new AccountOutcomeEntry("USD"),
        );
        const pnl = new AccountPnlOutcome(
          7,
          ACCOUNT,
          new PnlOutcomeAmount("1.25", "7.5"),
          undefined,
        );
        const inputs: [
          AccountBlock[],
          AccountPnlOutcome[],
          AccountAdjustmentOutcome[],
        ] = [[block], [pnl], [outcome]];
        inputs[position] = new Array<never>(length);

        let caught: unknown;
        try {
          new PostTradeResult(...inputs);
        } catch (error) {
          caught = error;
        }
        expect(caught).toBeInstanceOf(errorType);
        expect((caught as Error).message).toBe(
          errorType === RangeError
            ? `post-trade result array cannot reserve capacity for ${expected} values`
            : `post-trade result array must contain only ${expected} values`,
        );

        const result = new PostTradeResult([block], [pnl], [outcome]);
        expect(result.accountBlocks[0]?.policy).toBe("constructor-inputs");
        expect(result.accountPnls[0]?.pnl?.delta.toString()).toBe("1.25");
        expect(result.accountAdjustments[0]?.policyGroupId).toBe(7);
        expect(block.clone().reason).toBe("blocked");
        expect(pnl.clone().pnl?.delta.toString()).toBe("1.25");
        expect(outcome.clone().entry.asset).toBe("USD");

        for (const engine of engines) {
          const accepted = engine.executePreTrade(order("BUY"));
          expect(accepted.ok).toBe(true);
          expect(accepted.rejects).toHaveLength(0);
          expect(accepted.reservation).toBeDefined();
          expect(() => accepted.reservation!.commit()).not.toThrow();
        }
      },
    );
  });

  it("round-trips account PnLs from custom post-trade policies", () => {
    const computed = new AccountPnlOutcome(
      7,
      ACCOUNT,
      new PnlOutcomeAmount("1.25", "7.5"),
      undefined,
    );
    const missingAccountCurrency = new AccountPnlOutcome(
      7,
      ACCOUNT,
      undefined,
      PnlHaltReason.fromMissingAccountCurrency(),
    );
    const policy: Policy = {
      name: "account-pnl-post-trade",
      checkPreTradeStart: () => [],
      performPreTradeCheck: () => ({}),
      applyExecutionReport: () =>
        new PostTradeResult(
          undefined,
          [computed, missingAccountCurrency],
          undefined,
        ),
    };

    const result = Engine.builder()
      .preTrade(policy)
      .build()
      .applyExecutionReport({});

    expect(result.accountPnls).toHaveLength(2);
    expect(result.accountPnls[0]?.accountId.value).toBe(BigInt(ACCOUNT));
    expect(result.accountPnls[0]?.policyGroupId).toBe(7);
    expect(result.accountPnls[0]?.ok).toBe(true);
    expect(result.accountPnls[0]?.isHalted).toBe(false);
    expect(result.accountPnls[0]?.haltReason).toBeUndefined();
    expect(result.accountPnls[0]?.pnl?.absolute.toString()).toBe("7.5");
    expect(result.accountPnls[1]?.policyGroupId).toBe(7);
    expect(result.accountPnls[1]?.ok).toBe(false);
    expect(result.accountPnls[1]?.isHalted).toBe(true);
    expect(result.accountPnls[1]?.haltReason?.isMissingAccountCurrency).toBe(
      true,
    );
    expect(result.accountPnls[1]?.pnl).toBeUndefined();
  });

  it("validates PnL outcome state and exposes every halt reason", () => {
    const amount = new PnlOutcomeAmount("1", "2");
    expect(() => new PnlOutcome(undefined, undefined)).toThrow(TypeError);
    expect(() => new PnlOutcome(amount, PnlHaltReason.fromMissingFx())).toThrow(
      TypeError,
    );
    expect(
      () => new AccountPnlOutcome(7, ACCOUNT, undefined, undefined),
    ).toThrow(TypeError);
    expect(
      () =>
        new AccountPnlOutcome(
          7,
          ACCOUNT,
          amount,
          PnlHaltReason.fromMissingFx(),
        ),
    ).toThrow(TypeError);
    expect(
      () => new AccountAdjustmentAccountPnlOperation(null as never),
    ).toThrow(TypeError);

    const computed = new PnlOutcome(amount, undefined);
    expect(computed.ok).toBe(true);
    expect(computed.isHalted).toBe(false);

    const reasons = [
      PnlHaltReason.fromMissingFx(),
      PnlHaltReason.fromMissingAccountCurrency(),
      PnlHaltReason.fromMissingInitialPnl(),
      PnlHaltReason.fromMissingCostBasis(),
      PnlHaltReason.fromArithmeticOverflow(),
    ];
    expect(reasons.map((reason) => reason.kind)).toEqual([
      "missing-fx",
      "missing-account-currency",
      "missing-initial-pnl",
      "missing-cost-basis",
      "arithmetic-overflow",
    ]);
    expect([
      reasons[0]?.isMissingFx,
      reasons[1]?.isMissingAccountCurrency,
      reasons[2]?.isMissingInitialPnl,
      reasons[3]?.isMissingCostBasis,
      reasons[4]?.isArithmeticOverflow,
    ]).toEqual([true, true, true, true, true]);

    const halted = new PnlOutcome(
      undefined,
      PnlHaltReason.fromArithmeticOverflow(),
    );
    expect(halted.ok).toBe(false);
    expect(halted.isHalted).toBe(true);
  });

  it("surfaces position PnL outcomes and passes account PnL adjustments", () => {
    const seenPnl: string[] = [];
    const parity: Policy = {
      name: "parity",
      checkPreTradeStart(): Iterable<PolicyReject> {
        return [];
      },
      performPreTradeCheck(): PolicyPreTradeResult {
        return {
          accountAdjustments: [
            new AccountOutcomeEntry(
              "USD",
              undefined,
              undefined,
              undefined,
              new PnlOutcome(new PnlOutcomeAmount("1.25", "7.5"), undefined),
              Price.fromString("11"),
            ),
          ],
          lockPrices: [Price.fromString("11")],
        };
      },
      applyAccountAdjustment(_ctx, _accountId, adjustment) {
        const operation = adjustment.operation;
        if (operation !== undefined && "state" in operation) {
          const state = operation.state;
          if (state instanceof Pnl) {
            seenPnl.push(state.toString());
          }
        }
        return { accountBlocks: [] };
      },
    };

    const engine = Engine.builder().preTrade(parity).build();

    const execute = engine.executePreTrade(order("BUY"));
    expect(execute.ok).toBe(true);
    const outcome = execute.reservation!.accountAdjustments()[0]!;
    expect(outcome.entry.realizedPnl!.pnl?.delta.toString()).toBe("1.25");
    expect(
      outcome.entry.realizedPnl!.pnl?.absolute.equals(Pnl.fromString("7.5")),
    ).toBe(true);
    expect(
      outcome.entry.averageEntryPrice!.equals(Price.fromString("11")),
    ).toBe(true);

    const batch = engine.applyAccountAdjustment(ACCOUNT, [
      {
        operation: { state: "42.5" },
      },
    ]);
    expect(batch.ok).toBe(true);
    expect(seenPnl).toEqual(["42.5"]);

    expect(() =>
      engine.applyAccountAdjustment(ACCOUNT, [
        {
          // @ts-expect-error - `pnl` is an unknown operation key.
          operation: { pnl: "42.5" },
        },
      ]),
    ).toThrow(
      expect.objectContaining({
        name: "TypeError",
        message: 'AccountAdjustment operation has unknown key "pnl"',
      }),
    );

    expect(() => {
      // @ts-expect-error - `realizedPNL` is an unknown operation key.
      new AccountAdjustment().operation = { asset: "USD", realizedPNL: "1" };
    }).toThrow(
      expect.objectContaining({
        name: "TypeError",
        message: 'AccountAdjustment operation has unknown key "realizedPNL"',
      }),
    );

    expect(() =>
      engine.applyAccountAdjustment(ACCOUNT, [
        {
          operation: { state: "42.5", asset: "USD" },
        },
      ]),
    ).toThrow("cannot combine state with balance or position fields");

    expect(() => {
      new AccountAdjustment().operation = {
        underlyingAsset: "AAPL",
        settlementAsset: "USD",
        realizedPnl: "42",
      };
    }).toThrow(
      "cannot combine position fields with asset, realizedPnl or shortProceeds",
    );

    expect(() => {
      new AccountAdjustment().operation = { asset: "USD", leverage: 5 };
    }).toThrow(
      "cannot combine position fields with asset, realizedPnl or shortProceeds",
    );
  });

  it("accepts PolicyAccountAdjustmentResult from applyAccountAdjustment", () => {
    const adjustment = {
      operation: { asset: "USD" },
      amount: { balance: AdjustmentAmount.absolute("1") },
    };
    const run = (result: PolicyAccountAdjustmentResult) => {
      const policy: Policy = {
        name: "adjustment-decision",
        checkPreTradeStart: () => [],
        performPreTradeCheck: () => ({}),
        applyAccountAdjustment: () => result,
      };
      return Engine.builder()
        .preTrade(policy)
        .build()
        .applyAccountAdjustment(ACCOUNT, [adjustment]);
    };

    expect(run({ accountBlocks: [] }).ok).toBe(true);

    const blocked = run({
      accountBlocks: [
        new AccountBlock(
          "adjustment-decision",
          "AccountBlocked",
          "accepted adjustment blocked account",
          "block is returned with the accepted batch",
          undefined,
        ),
      ],
    });
    expect(blocked.ok).toBe(true);
    expect(blocked.accountBlocks).toHaveLength(1);
    expect(blocked.accountBlocks[0]?.code).toBe("AccountBlocked");

    const rejected = run({
      accountBlocks: [],
      rejects: [
        {
          code: REJECT_CODE,
          reason: "adjustment rejected",
          details: "",
        },
      ],
    });
    expect(rejected.ok).toBe(false);
    expect(rejected.rejects[0]?.code).toBe(REJECT_CODE);

    let commits = 0;
    const mutated = run({
      accountBlocks: [],
      mutations: [
        {
          commit: () => {
            commits += 1;
          },
          rollback: () => {
            throw new Error("accepted adjustment must not roll back");
          },
        },
      ],
    });
    expect(mutated.ok).toBe(true);
    expect(commits).toBe(1);
  });

  it("fails closed on unrecognized account-adjustment result fields", () => {
    const adjustment = {
      operation: { asset: "USD" },
      amount: { balance: AdjustmentAmount.absolute("1") },
    };
    const run = (result: unknown) => {
      const policy: Policy = {
        name: "adjustment-result-shape",
        checkPreTradeStart: () => [],
        performPreTradeCheck: () => ({}),
        applyAccountAdjustment: () => result as PolicyAccountAdjustmentResult,
      };
      return Engine.builder()
        .preTrade(policy)
        .build()
        .applyAccountAdjustment(ACCOUNT, [adjustment]);
    };

    expect(run({}).ok).toBe(true);
    expect(run({ accountBlocks: [], accountOutcomes: [] }).ok).toBe(true);

    let caught: unknown;
    try {
      run({ accountOutcomes: [] });
    } catch (error) {
      caught = error;
    }
    expect(caught).toBeInstanceOf(PolicyCallbackError);
    expect((caught as PolicyCallbackError).cause).toBeInstanceOf(TypeError);
    expect(((caught as PolicyCallbackError).cause as Error).message).toContain(
      "no recognized result fields",
    );
  });

  it("normalizes callback models while preserving isolated custom metadata", () => {
    const marker = Symbol("strategy-marker");
    const prototype = {
      strategyName(): string {
        return "mean-reversion";
      },
    };
    const backing = new Uint8Array([9, 8, 7, 6]);
    let closePositionReads = 0;
    let autoBorrowReads = 0;
    const position = {
      get closePosition(): boolean {
        closePositionReads += 1;
        if (closePositionReads > 1) {
          throw new Error("closePosition getter must be normalized once");
        }
        return true;
      },
    };
    const margin = {
      collateralAsset: "USD",
      get autoBorrow(): boolean {
        autoBorrowReads += 1;
        if (autoBorrowReads > 1) {
          throw new Error("autoBorrow getter must be normalized once");
        }
        return true;
      },
    };
    const submitted = Object.assign(Object.create(prototype), order("BUY"), {
      position,
      margin,
      metadata: { revision: 7 },
      view: new DataView(backing.buffer, 1, 2),
      [marker]: "symbol-value",
    }) as ReturnType<typeof order> & {
      metadata: { revision: number };
      view: DataView;
      self?: unknown;
      operationAlias?: unknown;
      position: { readonly closePosition: boolean };
      margin: { readonly autoBorrow: boolean };
      [marker]: string;
    };
    Object.assign(submitted.operation, { venueTag: "XNYS" });
    submitted.self = submitted;
    submitted.operationAlias = submitted.operation;

    type CustomOrder = Order & {
      metadata: { revision: number };
      view: DataView;
      self: CustomOrder;
      [marker]: string;
      operation: NonNullable<Order["operation"]> & { venueTag: string };
      operationAlias: NonNullable<Order["operation"]> & { venueTag: string };
      strategyName(): string;
    };

    const first: Policy<CustomOrder> = {
      name: "metadata-mutator",
      checkPreTradeStart: () => [],
      performPreTradeCheck(_ctx, payload) {
        expect(payload.operation.price).toBeInstanceOf(Price);
        expect(payload.position?.closePosition).toBe(true);
        expect(payload.margin?.autoBorrow).toBe(true);
        expect(payload.strategyName()).toBe("mean-reversion");
        expect(Object.getPrototypeOf(payload)).toBe(prototype);
        expect(payload.self).toBe(payload);
        expect(payload.operationAlias).toBe(payload.operation);
        expect(payload[marker]).toBe("symbol-value");
        expect(payload.view.byteLength).toBe(2);
        expect(payload.view.getUint8(0)).toBe(8);
        payload.metadata.revision = 99;
        payload.operation.venueTag = "MUTATED";
        payload.view.setUint8(0, 1);
        return {};
      },
    };
    const second: Policy<CustomOrder> = {
      name: "metadata-observer",
      checkPreTradeStart: () => [],
      performPreTradeCheck(_ctx, payload) {
        expect(payload.metadata.revision).toBe(7);
        expect(payload.position?.closePosition).toBe(true);
        expect(payload.margin?.autoBorrow).toBe(true);
        expect(payload.operation.venueTag).toBe("XNYS");
        expect(payload.operationAlias).toBe(payload.operation);
        expect(payload.self).toBe(payload);
        expect(payload.view.getUint8(0)).toBe(8);
        return {};
      },
    };

    const ready = Engine.builder().preTrade(first);
    ready.preTrade(second);
    const result = ready.build().executePreTrade(submitted);
    expect(result.ok).toBe(true);
    result.reservation!.rollback();
    expect(submitted.metadata.revision).toBe(7);
    expect(submitted.view.getUint8(0)).toBe(8);
    expect((submitted.operation as { venueTag?: string }).venueTag).toBe(
      "XNYS",
    );
    expect(submitted.operationAlias).toBe(submitted.operation);
    expect(closePositionReads).toBe(1);
    expect(autoBorrowReads).toBe(1);
  });

  it("normalizes execution reports while preserving custom report metadata", () => {
    const marker = Symbol("execution-marker");
    const prototype = {
      source(): string {
        return "venue-adapter";
      },
    };
    const submitted = Object.assign(
      Object.create(prototype),
      {
        operation: {
          underlyingAsset: "AAPL",
          settlementAsset: "USD",
          accountId: ACCOUNT,
          side: "BUY" as const,
        },
      },
      { executionId: "exec-7", [marker]: true },
    ) as {
      operation: {
        underlyingAsset: string;
        settlementAsset: string;
        accountId: number;
        side: "BUY";
      };
      executionId: string;
      self?: unknown;
      [marker]: boolean;
    };
    submitted.self = submitted;

    type CustomReport = ExecutionReport & {
      executionId: string;
      self: CustomReport;
      [marker]: boolean;
      source(): string;
    };
    const policy: Policy<Order, CustomReport> = {
      name: "custom-report",
      checkPreTradeStart: () => [],
      performPreTradeCheck: () => ({}),
      applyExecutionReport(ctx, report) {
        expect(ctx.accountId.value).toBe(BigInt(ACCOUNT));
        expect(report.operation?.accountId?.value).toBe(BigInt(ACCOUNT));
        expect(report.executionId).toBe("exec-7");
        expect(report.source()).toBe("venue-adapter");
        expect(report.self).toBe(report);
        expect(report[marker]).toBe(true);
        return null;
      },
    };

    expect(() =>
      Engine.builder().preTrade(policy).build().applyExecutionReport(submitted),
    ).not.toThrow();
  });

  it("keeps the first callback error while later policies still reconcile", () => {
    const firstError = new Error("first callback failure");
    const secondError = new Error("second callback failure");
    const makePolicy = (name: string, thrown: Error): Policy => ({
      name,
      checkPreTradeStart: () => [],
      performPreTradeCheck: () => ({}),
      applyExecutionReport: () => {
        throw thrown;
      },
    });
    const ready = Engine.builder().preTrade(makePolicy("first", firstError));
    ready.preTrade(makePolicy("second", secondError));
    const engine = ready.build();

    let caught: unknown;
    try {
      engine.applyExecutionReport({
        operation: {
          underlyingAsset: "AAPL",
          settlementAsset: "USD",
          accountId: ACCOUNT,
          side: "BUY",
        },
      });
    } catch (error) {
      caught = error;
    }
    expect(caught).toBeInstanceOf(PolicyCallbackError);
    expect((caught as PolicyCallbackError).cause).toBe(firstError);
    expect((caught as PolicyCallbackError).result).toBeInstanceOf(
      PostTradeResult,
    );
  });

  it("shares and invalidates retained account-control lifecycle handles", () => {
    let retained: Context["accountControl"];
    const policy: Policy = {
      name: "retained-control",
      checkPreTradeStart(ctx) {
        retained = ctx.accountControl;
        return [];
      },
      performPreTradeCheck: () => ({}),
    };
    const result = Engine.builder()
      .preTrade(policy)
      .build()
      .executePreTrade(order("BUY"));
    result.reservation!.rollback();

    expect(() =>
      retained!.block(
        new AccountBlock(
          "retained-control",
          "Other",
          "late block",
          "transaction is finalized",
          undefined,
        ),
      ),
    ).toThrow(LifecycleError);
  });

  it("round trips proceeds cost through custom policy outcomes", () => {
    for (const costBasis of [CashFlow.fromString("-332"), undefined]) {
      for (const wrapped of [false, true]) {
        const policy: Policy = {
          name: "proceeds-cost",
          checkPreTradeStart: () => [],
          performPreTradeCheck: () => ({}),
          applyAccountAdjustment(_ctx, _account, adjustment) {
            const operation = adjustment.operation;
            if (operation === undefined || !("shortProceeds" in operation)) {
              throw new Error("missing balance operation");
            }
            expect(operation.shortProceeds?.costBasis?.toString()).toBe(
              costBasis?.toString(),
            );
            const amount = new OutcomeAmount("100", "100");
            return {
              accountAdjustments: [
                {
                  asset: "AAPL",
                  shortProceeds: wrapped
                    ? new ShortProceedsOutcome("EUR", amount, costBasis)
                    : { currency: "EUR", amount, costBasis },
                },
              ],
            };
          },
        };
        const result = Engine.builder()
          .preTrade(policy)
          .build()
          .applyAccountAdjustment(ACCOUNT, [
            {
              operation: {
                asset: "AAPL",
                shortProceeds: {
                  currency: "EUR",
                  amount: AdjustmentAmount.absolute("100"),
                  costBasis,
                },
              },
            },
          ]);
        expect(result.ok).toBe(true);
        expect(
          result.outcomes[0]?.entry.shortProceeds?.costBasis?.toString(),
        ).toBe(costBasis?.toString());
      }
    }
  });

  it("passes a typed adjustment and accepts an outcome in its result", () => {
    let sawTypedAdjustment = false;
    const policy: Policy = {
      name: "plain-outcome",
      checkPreTradeStart: () => [],
      performPreTradeCheck: () => ({}),
      applyAccountAdjustment(_ctx, _accountId, adjustment) {
        sawTypedAdjustment = adjustment instanceof AccountAdjustment;
        return {
          accountAdjustments: [
            { asset: "USD", balance: { delta: "1", absolute: "1" } },
          ],
          accountBlocks: [],
        };
      },
    };
    const batch = Engine.builder()
      .preTrade(policy)
      .build()
      .applyAccountAdjustment(ACCOUNT, [
        {
          operation: { asset: "USD" },
          amount: { balance: AdjustmentAmount.absolute("1") },
        },
      ]);

    expect(sawTypedAdjustment).toBe(true);
    expect(batch.ok).toBe(true);
    expect(batch.outcomes[0]?.entry.balance?.delta.toString()).toBe("1");
  });

  it("preserves thrown getter and iterator errors as callback causes", () => {
    const getterError = new Error("accountAdjustments getter failed");
    const policy: Policy = {
      name: "throwing-getter",
      checkPreTradeStart: () => [],
      performPreTradeCheck: () => {
        const result = {};
        Object.defineProperty(result, "accountAdjustments", {
          get() {
            throw getterError;
          },
        });
        return result;
      },
    };

    let caught: unknown;
    try {
      Engine.builder().preTrade(policy).build().executePreTrade(order("BUY"));
    } catch (error) {
      caught = error;
    }
    expect(caught).toBeInstanceOf(PolicyCallbackError);
    expect((caught as PolicyCallbackError).cause).toBe(getterError);

    const iteratorError = new Error("iterator getter failed");
    const iteratorPolicy: Policy = {
      name: "throwing-iterator",
      checkPreTradeStart: () => {
        const rejects = {};
        Object.defineProperty(rejects, Symbol.iterator, {
          get() {
            throw iteratorError;
          },
        });
        return rejects as Iterable<PolicyReject>;
      },
      performPreTradeCheck: () => ({}),
    };
    caught = undefined;
    try {
      Engine.builder()
        .preTrade(iteratorPolicy)
        .build()
        .startPreTrade(order("BUY"));
    } catch (error) {
      caught = error;
    }
    expect(caught).toBeInstanceOf(PolicyCallbackError);
    expect((caught as PolicyCallbackError).cause).toBe(iteratorError);
  });

  it("does not leak destructor rollback errors into a later operation", () => {
    const policy: Policy = {
      name: "rollback-destructor",
      checkPreTradeStart: () => [],
      performPreTradeCheck: () => ({
        mutations: [
          {
            commit: () => undefined,
            rollback: () => {
              throw new Error("implicit rollback failure");
            },
          },
        ],
      }),
    };
    const engine = Engine.builder().preTrade(policy).build();
    const first = engine.executePreTrade(order("BUY"));
    const reservation = first.reservation!;
    (first as unknown as { free(): void }).free();
    (reservation as unknown as { free(): void }).free();

    // The implicit rollback had no caller to throw to, so the failure reaches
    // the kill switch only: the later call is rejected, never thrown at.
    const blocked = engine.startPreTrade(order("BUY"));
    expect(blocked.ok).toBe(false);
    expect(blocked.rejects[0]?.code).toBe("SystemUnavailable");
    engine.accounts().unblockAll();

    const next = engine.startPreTrade(order("BUY"));
    const request = next.request!;
    (next as unknown as { free(): void }).free();
    (request as unknown as { free(): void }).free();
  });
});

describe("engine-wide block", () => {
  // Arms the kill switch the only way a JS caller can: a custom policy whose
  // commit finalizer throws.
  function armKillSwitch(engine: Engine) {
    const reservation = engine.executePreTrade(order("BUY")).reservation!;
    expect(() => reservation.commit()).toThrow(PolicyCallbackError);
  }

  function engineWithFailingCommit() {
    return Engine.builder()
      .preTrade({
        name: "failing-commit-finalizer",
        checkPreTradeStart: (): Iterable<PolicyReject> => [],
        performPreTradeCheck: (): PolicyPreTradeResult => ({
          mutations: [
            new Mutation(
              () => {
                throw new Error("commit finalizer failed");
              },
              () => undefined,
            ),
          ],
        }),
      })
      .build();
  }

  it("blocks an account the failing pipeline never touched", () => {
    const engine = engineWithFailingCommit();
    armKillSwitch(engine);

    // The mutation belongs to a custom policy, so its reach is unknown and the
    // block is engine-wide, not scoped to the order's own account.
    const other = engine.startPreTrade(orderFor(OTHER_ACCOUNT));
    expect(other.ok).toBe(false);
    expect(other.rejects[0]?.code).toBe("SystemUnavailable");
  });

  it("unblockAll clears the engine-wide block", () => {
    const engine = engineWithFailingCommit();
    armKillSwitch(engine);
    expect(engine.startPreTrade(orderFor(OTHER_ACCOUNT)).ok).toBe(false);

    engine.accounts().unblockAll();

    const restored = engine.startPreTrade(orderFor(OTHER_ACCOUNT));
    expect(restored.ok).toBe(true);
    restored.request!.execute().reservation!.rollback();
  });

  it("unblockAll leaves an individually blocked account blocked", () => {
    const engine = engineWithFailingCommit();
    engine.accounts().block(OTHER_ACCOUNT, "compliance hold");
    armKillSwitch(engine);

    engine.accounts().unblockAll();

    const blocked = engine.startPreTrade(orderFor(OTHER_ACCOUNT));
    expect(blocked.ok).toBe(false);
    expect(blocked.rejects[0]?.code).toBe("AccountBlocked");
    expect(blocked.rejects[0]?.reason).toBe("compliance hold");
    expect(engine.startPreTrade(orderFor(THIRD_ACCOUNT)).ok).toBe(true);
  });

  it("unblockAll is a no-op when no engine-wide block is active", () => {
    const engine = Engine.builder().preTrade(sellGate).build();

    engine.accounts().unblockAll();

    const result = engine.startPreTrade(order("BUY"));
    expect(result.ok).toBe(true);
    result.request!.execute().reservation!.rollback();
  });
});

describe("durable account block restore", () => {
  it("replays the supplied typed cause", () => {
    const engine = Engine.builder().preTrade(sellGate).build();
    const cause = new AccountBlock(
      "PersistedPnlPolicy",
      "PnlKillSwitchTriggered",
      "persisted pnl floor breach",
      "account pnl -501 is below floor -500",
      0xfeedn,
    );

    engine.accounts().blockWithCause(OTHER_ACCOUNT, cause);
    const result = engine.startPreTrade(orderFor(OTHER_ACCOUNT));

    expect(result.ok).toBe(false);
    expect(result.rejects).toHaveLength(1);
    expect(result.rejects[0]?.policy).toBe(cause.policy);
    expect(result.rejects[0]?.code).toBe(cause.code);
    expect(result.rejects[0]?.reason).toBe(cause.reason);
    expect(result.rejects[0]?.details).toBe(cause.details);
    expect(result.rejects[0]?.userData).toBe(cause.userData);
  });
});
