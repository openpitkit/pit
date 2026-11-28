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
import { SettlementLag, SettlementUnit } from "@openpit/engine/core";
import {
  OrderOperation,
  OrderPosition,
  OrderMargin,
} from "@openpit/engine/model";
import { ParamError } from "@openpit/engine";

// See engine.test.ts for the import-resolution scheme. Run `npm run build`
// first.
import {
  AccountId,
  AccountGroupId,
  FillType,
  Leverage,
  ParamKind,
  CashFlow,
  Fee,
  Notional,
  Pnl,
  Volume,
  PositionSize,
  Price,
  Quantity,
  RoundingStrategies,
  type RoundingStrategy,
} from "@openpit/engine/param";
import {
  isEvaluationFailure,
  RejectCode,
  RejectScope,
  type RejectCode as RejectCodeValue,
} from "@openpit/engine/reject";
import { SpotFundsPricingSource } from "@openpit/engine/pretrade/policies";

describe("decimal string round-trips", () => {
  it("round-trips a decimal string losslessly via fromString/toString", () => {
    expect(Price.fromString("100.50").toString()).toBe("100.50");
    expect(Quantity.fromString("0.00847000").toString()).toBe("0.00847000");
  });

  it("serializes via toJSON to the canonical decimal string", () => {
    expect(Price.fromString("1.23").toJSON()).toBe("1.23");
    // toJSON and toString agree on the canonical form.
    const price = Price.fromString("42.000");
    expect(price.toJSON()).toBe(price.toString());
  });

  it("is the lossless bridge for JSON.stringify", () => {
    // toJSON is honored by JSON.stringify, so a price serializes as a string.
    expect(JSON.stringify({ price: Price.fromString("185.25") })).toBe(
      '{"price":"185.25"}',
    );
  });
});

describe("reject code evaluation failures", () => {
  it("classifies every reject code", () => {
    const evaluationFailures = new Set<RejectCodeValue>([
      RejectCode.MissingRequiredField,
      RejectCode.UnknownInstrument,
      RejectCode.UnknownAccount,
      RejectCode.UnknownVenue,
      RejectCode.UnknownClearingAccount,
      RejectCode.UnknownCollateralAsset,
      RejectCode.RiskConfigurationMissing,
      RejectCode.ReferenceDataUnavailable,
      RejectCode.OrderValueCalculationFailed,
      RejectCode.SystemUnavailable,
      RejectCode.MarkPriceUnavailable,
      RejectCode.ArithmeticOverflow,
    ]);

    for (const code of Object.values(RejectCode)) {
      expect(isEvaluationFailure(code)).toBe(evaluationFailures.has(code));
    }
  });
});

describe("exact factories and leverage", () => {
  it("constructs from an exact integer via fromInt", () => {
    expect(Price.fromInt(42n).toString()).toBe("42");
    expect(Quantity.fromInt(1000n).toString()).toBe("1000");
    expect(Price.fromInt(9_223_372_036_854_775_808n).toString()).toBe(
      "9223372036854775808",
    );
    expect(() => Price.fromInt(1n << 127n)).toThrow();
  });

  it("reconstructs fractional leverage directly from fixed-point storage", () => {
    expect(Leverage.fromFloat(1.1).value).toBe(1.1);
    expect(Leverage.fromFloat(123.4).value).toBe(123.4);
    expect(Leverage.STEP()).toBe(0.1);
  });
});

describe("DecimalInput constructor", () => {
  it("accepts a string", () => {
    expect(new Price("185.25").toString()).toBe("185.25");
  });

  it("accepts a bigint (exact integer)", () => {
    expect(new Price(42n).toString()).toBe("42");
  });

  it("accepts a number (small exact integer)", () => {
    expect(new Price(7).toString()).toBe("7");
  });

  it("keeps a large safe-integer number exact", () => {
    expect(new Price(Number.MAX_SAFE_INTEGER).toString()).toBe(
      "9007199254740991",
    );
    expect(new Quantity(Number.MAX_SAFE_INTEGER).toString()).toBe(
      "9007199254740991",
    );
  });

  it.each([1.5, 0.5, Number.NaN, Infinity, -Infinity])(
    "rejects fractional or non-finite money number %s",
    (value) => {
      for (const constructor of [
        Price,
        Quantity,
        Volume,
        PositionSize,
        Pnl,
        Fee,
        CashFlow,
        Notional,
      ]) {
        expect(() => new constructor(value)).toThrow(TypeError);
      }
    },
  );

  it.each([Number.MAX_SAFE_INTEGER + 1, -Number.MAX_SAFE_INTEGER - 1])(
    "rejects unsafe integer money number %s",
    (value) => {
      expect(() => new Price(value)).toThrow(RangeError);
    },
  );

  it.each(["fromFloat", "fromFloatRounded"])(
    "does not expose %s for money",
    (factory) => {
      for (const constructor of [
        Price,
        Quantity,
        Volume,
        PositionSize,
        Pnl,
        Fee,
        CashFlow,
        Notional,
      ]) {
        expect(constructor).not.toHaveProperty(factory);
      }
    },
  );

  it("treats zero and small integers as exact", () => {
    // The integral boundary includes 0 and negative integers.
    expect(new Price(0).toString()).toBe("0");
    expect(new Quantity(1000000).toString()).toBe("1000000");
  });
});

describe("rounding via fromStringRounded", () => {
  it("supports all four canonical core strategies", () => {
    expect(
      Price.fromStringRounded("1.005", 2, "midpointNearestEven").toString(),
    ).toBe("1.00");
    expect(
      Price.fromStringRounded("1.005", 2, "midpointAwayFromZero").toString(),
    ).toBe("1.01");
    expect(Price.fromStringRounded("1.001", 2, "up").toString()).toBe("1.01");
    expect(Price.fromStringRounded("1.999", 2, "down").toString()).toBe("1.99");
    expect(Price.fromStringRounded("-1.001", 2, "up").toString()).toBe("-1.00");
    expect(Price.fromStringRounded("-1.001", 2, "down").toString()).toBe(
      "-1.01",
    );
  });

  it("rounds half-to-even with the default strategy", () => {
    // 1.005 at scale 2 with banker's rounding lands on the even digit (1.00).
    expect(Price.fromStringRounded("1.005", 2, "default").toString()).toBe(
      "1.00",
    );
    expect(Price.fromStringRounded("1.015", 2, "banker").toString()).toBe(
      "1.02",
    );
  });

  it("rounds down with the conservative strategies", () => {
    expect(
      Price.fromStringRounded("1.999", 2, "conservativeLoss").toString(),
    ).toBe("1.99");
    expect(
      Price.fromStringRounded("1.999", 2, "conservativeProfit").toString(),
    ).toBe("1.99");
    expect(
      Price.fromStringRounded("-1.001", 2, "conservativeLoss").toString(),
    ).toBe("-1.01");
  });
});

describe("invalid input handling", () => {
  it.each([
    "999999999999999999999.000000000000000001",
    "0.00000000000000000000000000001",
  ])("rejects precision loss for %s", (input) => {
    for (const constructor of [PositionSize, Quantity]) {
      let error: unknown;
      try {
        constructor.fromString(input);
      } catch (caught) {
        error = caught;
      }
      expect(error).toBeInstanceOf(ParamError);
      expect(error).toMatchObject({ code: "InvalidFormat", input });
    }
  });

  it.each(["79228162514264337593543950335", "0.0000000000000000000000000001"])(
    "preserves the exact boundary %s",
    (input) => {
      expect(PositionSize.fromString(input).toString()).toBe(input);
      expect(Quantity.fromString(input).toString()).toBe(input);
    },
  );

  it("throws ParamError on a malformed decimal string", () => {
    expect(() => Price.fromString("not-a-number")).toThrowError(
      /invalid format/,
    );
  });
});

describe("runtime value sets", () => {
  it("exposes reject codes as their wire strings", () => {
    expect(RejectCode.InsufficientFunds).toBe("InsufficientFunds");
    expect(RejectCode.PnlKillSwitchTriggered).toBe("PnlKillSwitchTriggered");
  });

  it("exposes reject scope, rounding, and pricing-source constants", () => {
    expect(RejectScope.Order).toBe("order");
    expect(RejectScope.Account).toBe("account");
    expect(RoundingStrategies.Default).toBe("default");
    expect(RoundingStrategies.MidpointNearestEven).toBe("midpointNearestEven");
    expect(RoundingStrategies.MidpointAwayFromZero).toBe(
      "midpointAwayFromZero",
    );
    expect(RoundingStrategies.Up).toBe("up");
    expect(RoundingStrategies.Down).toBe("down");
    expect(RoundingStrategies.ConservativeLoss).toBe("conservativeLoss");
    expect(SpotFundsPricingSource.Mark).toBe("Mark");
    expect(SpotFundsPricingSource.BookTop).toBe("BookTop");
  });

  it("exposes FillType and ParamKind with the core wire values", () => {
    expect(FillType.Trade).toBe("TRADE");
    expect(FillType.Liquidation).toBe("LIQUIDATION");
    expect(FillType.AutoDeleverage).toBe("AUTO_DELEVERAGE");
    expect(FillType.Settlement).toBe("SETTLEMENT");
    expect(FillType.Funding).toBe("FUNDING");
    expect(Object.values(ParamKind)).toEqual([
      "Quantity",
      "Volume",
      "Notional",
      "Price",
      "Pnl",
      "CashFlow",
      "PositionSize",
      "Fee",
      "Leverage",
    ]);
  });

  it("keeps the plain string literals assignable to the union types", () => {
    // The const value and a hand-written literal are interchangeable, so the
    // additive constants never force callers off the string form.
    const fromConst: RoundingStrategy = RoundingStrategies.Banker;
    const fromLiteral: RoundingStrategy = "banker";
    expect(fromConst).toBe(fromLiteral);
    expect(
      Price.fromStringRounded("1.015", 2, RoundingStrategies.Banker).toString(),
    ).toBe("1.02");
  });
});

describe("primitive arguments across the wasm boundary", () => {
  it("checks types before any coercion", () => {
    for (const wrong of [null, true, {}, 2, 1n, new String("USD")]) {
      for (const factory of [AccountId, AccountGroupId, Price, Quantity]) {
        expect(() => factory.fromString(wrong as string)).toThrow(TypeError);
      }
    }
    for (const wrong of [null, true, "1.1", {}, 1n, new Number(1)]) {
      for (const factory of [Leverage]) {
        expect(() => factory.fromFloat(wrong as number)).toThrow(TypeError);
      }
    }
    expect(() =>
      Price.fromStringRounded("1", 2, 0 as unknown as RoundingStrategy),
    ).toThrow(TypeError);
    expect(() => Leverage.fromFloat(1.11)).toThrow(ParamError);
    expect(Price.fromString("1.20").toString()).toBe("1.20");
  });

  it("rounds the original decimal before crossing the carry boundary", () => {
    expect(
      Quantity.fromStringRounded(
        "0.0099999999999999999999999999999",
        2,
        RoundingStrategies.Down,
      ).toString(),
    ).toBe("0.00");
  });
});

describe("typed setters and enum arguments", () => {
  it("rejects foreign values before mutating an existing order", () => {
    const operation = new OrderOperation();
    operation.accountId = 42n;
    operation.underlyingAsset = "EUR";
    expect(() => {
      operation.accountId = true as unknown as bigint;
    }).toThrow(TypeError);
    expect(() => {
      operation.underlyingAsset = 42 as unknown as string;
    }).toThrow(TypeError);
    expect(operation.accountId?.value).toBe(42n);
    expect(operation.underlyingAsset).toBe("EUR");
    const position = new OrderPosition();
    position.reduceOnly = true;
    expect(() => {
      position.reduceOnly = 0 as unknown as boolean;
    }).toThrow(TypeError);
    expect(position.reduceOnly).toBe(true);
    const margin = new OrderMargin();
    margin.leverage = "1.1";
    expect(() => {
      margin.leverage = "1.10000000000000000001";
    }).toThrow(ParamError);
    expect(() => {
      margin.leverage = 65536n;
    }).toThrow(expect.objectContaining({ code: "InvalidLeverage" }));
    expect(margin.leverage?.value).toBe(1.1);
  });
  it("validates the settlement unit without integer coercion", () => {
    for (const unit of [
      SettlementUnit.CalendarDays,
      SettlementUnit.BusinessDays,
    ]) {
      expect(new SettlementLag(2n, unit).unit).toBe(unit);
    }
    expect(
      () => new SettlementLag(2n, true as unknown as SettlementUnit),
    ).toThrow(TypeError);
    expect(() => new SettlementLag(2n, 1.5 as SettlementUnit)).toThrow(
      RangeError,
    );
  });
});

describe("exact integer money scalars", () => {
  it.each(["mul", "div", "mod"] as const)(
    "rejects fractional or non-finite %s operands",
    (operation) => {
      const price = new Price("6");
      for (const scalar of [1.5, NaN, Infinity, -Infinity]) {
        expect(() => price[operation](scalar)).toThrow(TypeError);
      }
    },
  );

  it.each(["mul", "div", "mod"] as const)(
    "rejects unsafe integer %s operands",
    (operation) => {
      const price = new Price("6");
      for (const scalar of [
        Number.MAX_SAFE_INTEGER + 1,
        -Number.MAX_SAFE_INTEGER - 1,
      ]) {
        expect(() => price[operation](scalar)).toThrow(RangeError);
      }
    },
  );

  it("uses the same exact route for number and bigint scalars", () => {
    const price = new Price("6.5");
    for (const operation of ["mul", "div", "mod"] as const) {
      expect(price[operation](2).toString()).toBe(
        price[operation](2n).toString(),
      );
    }
    expect(new Price("1").mul(Number.MAX_SAFE_INTEGER).toString()).toBe(
      "9007199254740991",
    );
    expect(new Price("1").mul(-Number.MAX_SAFE_INTEGER).toString()).toBe(
      "-9007199254740991",
    );
    expect(() => price.mul(1n << 63n)).toThrow(RangeError);
    expect(() => price.mul(-(1n << 63n) - 1n)).toThrow(RangeError);
  });
});
