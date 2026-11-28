/*
 * Copyright The Pit Project Owners. All rights reserved.
 * SPDX-License-Identifier: Apache-2.0
 *
 * Licensed under the Apache License, Version 2.0 (the "License");
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 *     http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing,
 * software distributed under the License is distributed on an
 * "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND,
 * either express or implied. See the License for the specific
 * language governing permissions and limitations under the
 * License.
 *
 * Please see https://openpit.dev and the OWNERS file for details.
 *
 * Generated file. Do not edit manually.
 */

#ifndef OPENPIT_H
#define OPENPIT_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct OpenPitAccountAdjustment OpenPitAccountAdjustment;
typedef struct OpenPitAccountAdjustmentAccountPnlOperation
    OpenPitAccountAdjustmentAccountPnlOperation;
typedef struct OpenPitAccountAdjustmentAmount OpenPitAccountAdjustmentAmount;
typedef struct OpenPitAccountAdjustmentAmountOptional
    OpenPitAccountAdjustmentAmountOptional;
typedef struct OpenPitAccountAdjustmentBalanceOperation
    OpenPitAccountAdjustmentBalanceOperation;
typedef struct OpenPitAccountAdjustmentBatchError
    OpenPitAccountAdjustmentBatchError;
typedef struct OpenPitAccountAdjustmentBounds OpenPitAccountAdjustmentBounds;
typedef struct OpenPitAccountAdjustmentBoundsOptional
    OpenPitAccountAdjustmentBoundsOptional;
typedef struct OpenPitAccountAdjustmentContext OpenPitAccountAdjustmentContext;
typedef struct OpenPitAccountAdjustmentOperation
    OpenPitAccountAdjustmentOperation;
typedef struct OpenPitAccountAdjustmentOutcome OpenPitAccountAdjustmentOutcome;
typedef struct OpenPitAccountAdjustmentOutcomeList
    OpenPitAccountAdjustmentOutcomeList;
typedef struct OpenPitAccountAdjustmentPositionOperation
    OpenPitAccountAdjustmentPositionOperation;
typedef struct OpenPitAccountAdjustmentShortProceeds
    OpenPitAccountAdjustmentShortProceeds;
typedef struct OpenPitAccountBlockError OpenPitAccountBlockError;
typedef struct OpenPitAccountControl OpenPitAccountControl;
typedef struct OpenPitAccountGroupError OpenPitAccountGroupError;
typedef struct OpenPitAccountOutcomeEntry OpenPitAccountOutcomeEntry;
typedef struct OpenPitAccountPnlOutcome OpenPitAccountPnlOutcome;
typedef struct OpenPitAccountPnlOutcomeList OpenPitAccountPnlOutcomeList;
typedef struct OpenPitAccountRetirementError OpenPitAccountRetirementError;
typedef struct OpenPitBytesView OpenPitBytesView;
typedef struct OpenPitConfigureError OpenPitConfigureError;
typedef struct OpenPitEngine OpenPitEngine;
typedef struct OpenPitEngineBuildError OpenPitEngineBuildError;
typedef struct OpenPitEngineBuilder OpenPitEngineBuilder;
typedef struct OpenPitExecutionReport OpenPitExecutionReport;
typedef struct OpenPitExecutionReportFill OpenPitExecutionReportFill;
typedef struct OpenPitExecutionReportFillOptional
    OpenPitExecutionReportFillOptional;
typedef struct OpenPitExecutionReportIsFinalOptional
    OpenPitExecutionReportIsFinalOptional;
typedef struct OpenPitExecutionReportOperation OpenPitExecutionReportOperation;
typedef struct OpenPitExecutionReportOperationOptional
    OpenPitExecutionReportOperationOptional;
typedef struct OpenPitExecutionReportPositionImpact
    OpenPitExecutionReportPositionImpact;
typedef struct OpenPitExecutionReportPositionImpactOptional
    OpenPitExecutionReportPositionImpactOptional;
typedef struct OpenPitExecutionReportTrade OpenPitExecutionReportTrade;
typedef struct OpenPitExecutionReportTradeOptional
    OpenPitExecutionReportTradeOptional;
typedef struct OpenPitFinancialImpact OpenPitFinancialImpact;
typedef struct OpenPitFinancialImpactOptional OpenPitFinancialImpactOptional;
typedef struct OpenPitInstrument OpenPitInstrument;
typedef struct OpenPitMarketDataQuote OpenPitMarketDataQuote;
typedef struct OpenPitMarketDataQuoteTtl OpenPitMarketDataQuoteTtl;
typedef struct OpenPitMarketDataService OpenPitMarketDataService;
typedef struct OpenPitMutations OpenPitMutations;
typedef struct OpenPitOrder OpenPitOrder;
typedef struct OpenPitOrderMargin OpenPitOrderMargin;
typedef struct OpenPitOrderMarginOptional OpenPitOrderMarginOptional;
typedef struct OpenPitOrderOperation OpenPitOrderOperation;
typedef struct OpenPitOrderOperationOptional OpenPitOrderOperationOptional;
typedef struct OpenPitOrderPosition OpenPitOrderPosition;
typedef struct OpenPitOrderPositionOptional OpenPitOrderPositionOptional;
typedef struct OpenPitOrderReview OpenPitOrderReview;
typedef struct OpenPitOrderReviewOptional OpenPitOrderReviewOptional;
typedef struct OpenPitOutcomeAmount OpenPitOutcomeAmount;
typedef struct OpenPitOutcomeAmountOptional OpenPitOutcomeAmountOptional;
typedef struct OpenPitParamAccountGroupIdOptional
    OpenPitParamAccountGroupIdOptional;
typedef struct OpenPitParamAccountIdOptional OpenPitParamAccountIdOptional;
typedef struct OpenPitParamAdjustmentAmount OpenPitParamAdjustmentAmount;
typedef struct OpenPitParamCashFlow OpenPitParamCashFlow;
typedef struct OpenPitParamCashFlowOptional OpenPitParamCashFlowOptional;
typedef struct OpenPitParamDecimal OpenPitParamDecimal;
typedef struct OpenPitParamError OpenPitParamError;
typedef struct OpenPitParamFee OpenPitParamFee;
typedef struct OpenPitParamFeeOptional OpenPitParamFeeOptional;
typedef struct OpenPitParamMonetaryAmount OpenPitParamMonetaryAmount;
typedef struct OpenPitParamMonetaryAmountOptional
    OpenPitParamMonetaryAmountOptional;
typedef struct OpenPitParamNotional OpenPitParamNotional;
typedef struct OpenPitParamNotionalOptional OpenPitParamNotionalOptional;
typedef struct OpenPitParamPnl OpenPitParamPnl;
typedef struct OpenPitParamPnlOptional OpenPitParamPnlOptional;
typedef struct OpenPitParamPositionSize OpenPitParamPositionSize;
typedef struct OpenPitParamPositionSizeOptional
    OpenPitParamPositionSizeOptional;
typedef struct OpenPitParamPrice OpenPitParamPrice;
typedef struct OpenPitParamPriceOptional OpenPitParamPriceOptional;
typedef struct OpenPitParamQuantity OpenPitParamQuantity;
typedef struct OpenPitParamQuantityOptional OpenPitParamQuantityOptional;
typedef struct OpenPitParamTradeAmount OpenPitParamTradeAmount;
typedef struct OpenPitParamVolume OpenPitParamVolume;
typedef struct OpenPitParamVolumeOptional OpenPitParamVolumeOptional;
typedef struct OpenPitPnlOutcome OpenPitPnlOutcome;
typedef struct OpenPitPnlOutcomeAmount OpenPitPnlOutcomeAmount;
typedef struct OpenPitPnlOutcomeAmountOptional OpenPitPnlOutcomeAmountOptional;
typedef struct OpenPitPnlOutcomeOptional OpenPitPnlOutcomeOptional;
typedef struct OpenPitPnlState OpenPitPnlState;
typedef struct OpenPitPnlStateOptional OpenPitPnlStateOptional;
typedef struct OpenPitPolicyInstance OpenPitPolicyInstance;
typedef struct OpenPitPostTradeAccountPnlList OpenPitPostTradeAccountPnlList;
typedef struct OpenPitPostTradeAdjustmentList OpenPitPostTradeAdjustmentList;
typedef struct OpenPitPostTradeContext OpenPitPostTradeContext;
typedef struct OpenPitPostTradeResult OpenPitPostTradeResult;
typedef struct OpenPitPretradeAccountAdjustmentResult
    OpenPitPretradeAccountAdjustmentResult;
typedef struct OpenPitPretradeAccountBlock OpenPitPretradeAccountBlock;
typedef struct OpenPitPretradeAccountBlockList OpenPitPretradeAccountBlockList;
typedef struct OpenPitPretradeAccountBlockOutcome
    OpenPitPretradeAccountBlockOutcome;
typedef struct OpenPitPretradeAccountBlockOutcomeList
    OpenPitPretradeAccountBlockOutcomeList;
typedef struct OpenPitPretradeContext OpenPitPretradeContext;
typedef struct OpenPitPretradeDropCopyOperation
    OpenPitPretradeDropCopyOperation;
typedef struct OpenPitPretradePoliciesOrderSizeAccountAssetBarrier
    OpenPitPretradePoliciesOrderSizeAccountAssetBarrier;
typedef struct OpenPitPretradePoliciesOrderSizeAssetBarrier
    OpenPitPretradePoliciesOrderSizeAssetBarrier;
typedef struct OpenPitPretradePoliciesOrderSizeBrokerBarrier
    OpenPitPretradePoliciesOrderSizeBrokerBarrier;
typedef struct OpenPitPretradePoliciesOrderSizeLimit
    OpenPitPretradePoliciesOrderSizeLimit;
typedef struct OpenPitPretradePoliciesPnlBoundsAccountBarrier
    OpenPitPretradePoliciesPnlBoundsAccountBarrier;
typedef struct OpenPitPretradePoliciesPnlBoundsAccountBarrierUpdate
    OpenPitPretradePoliciesPnlBoundsAccountBarrierUpdate;
typedef struct OpenPitPretradePoliciesPnlBoundsBarrier
    OpenPitPretradePoliciesPnlBoundsBarrier;
typedef struct OpenPitPretradePoliciesRateLimitAccountAssetBarrier
    OpenPitPretradePoliciesRateLimitAccountAssetBarrier;
typedef struct OpenPitPretradePoliciesRateLimitAccountBarrier
    OpenPitPretradePoliciesRateLimitAccountBarrier;
typedef struct OpenPitPretradePoliciesRateLimitAssetBarrier
    OpenPitPretradePoliciesRateLimitAssetBarrier;
typedef struct OpenPitPretradePoliciesRateLimitBrokerBarrier
    OpenPitPretradePoliciesRateLimitBrokerBarrier;
typedef struct OpenPitPretradePoliciesReviewRuleAccountGroupRule
    OpenPitPretradePoliciesReviewRuleAccountGroupRule;
typedef struct OpenPitPretradePoliciesReviewRuleAccountRule
    OpenPitPretradePoliciesReviewRuleAccountRule;
typedef struct OpenPitPretradePoliciesReviewRuleGlobalRule
    OpenPitPretradePoliciesReviewRuleGlobalRule;
typedef struct OpenPitPretradePoliciesSpotFundsOverride
    OpenPitPretradePoliciesSpotFundsOverride;
typedef struct OpenPitPretradePoliciesSpotFundsOverrideTarget
    OpenPitPretradePoliciesSpotFundsOverrideTarget;
typedef struct OpenPitPretradePoliciesSpotFundsOverrideTargetInstrument
    OpenPitPretradePoliciesSpotFundsOverrideTargetInstrument;
typedef struct OpenPitPretradePoliciesSpotFundsOverrideTargetInstrumentAccount
    OpenPitPretradePoliciesSpotFundsOverrideTargetInstrumentAccount;
typedef struct
    OpenPitPretradePoliciesSpotFundsOverrideTargetInstrumentAccountGroup
    OpenPitPretradePoliciesSpotFundsOverrideTargetInstrumentAccountGroup;
typedef union OpenPitPretradePoliciesSpotFundsOverrideTargetPayload
    OpenPitPretradePoliciesSpotFundsOverrideTargetPayload;
typedef struct OpenPitPretradePoliciesSpotFundsPnlBoundsAccountBarrier
    OpenPitPretradePoliciesSpotFundsPnlBoundsAccountBarrier;
typedef struct OpenPitPretradePoliciesSpotFundsPnlBoundsAccountGroupBarrier
    OpenPitPretradePoliciesSpotFundsPnlBoundsAccountGroupBarrier;
typedef struct OpenPitPretradePoliciesSpotFundsPnlBoundsBarrier
    OpenPitPretradePoliciesSpotFundsPnlBoundsBarrier;
typedef struct OpenPitPretradePreTradeDryRunReport
    OpenPitPretradePreTradeDryRunReport;
typedef struct OpenPitPretradePreTradeLock OpenPitPretradePreTradeLock;
typedef struct OpenPitPretradePreTradeLockEntries
    OpenPitPretradePreTradeLockEntries;
typedef struct OpenPitPretradePreTradeLockEntriesView
    OpenPitPretradePreTradeLockEntriesView;
typedef struct OpenPitPretradePreTradeLockEntry
    OpenPitPretradePreTradeLockEntry;
typedef struct OpenPitPretradePreTradeLockPrices
    OpenPitPretradePreTradeLockPrices;
typedef struct OpenPitPretradePreTradeLockPricesView
    OpenPitPretradePreTradeLockPricesView;
typedef struct OpenPitPretradePreTradePolicy OpenPitPretradePreTradePolicy;
typedef struct OpenPitPretradePreTradeRequest OpenPitPretradePreTradeRequest;
typedef struct OpenPitPretradePreTradeReservation
    OpenPitPretradePreTradeReservation;
typedef struct OpenPitPretradePreTradeResult OpenPitPretradePreTradeResult;
typedef struct OpenPitPretradeReject OpenPitPretradeReject;
typedef struct OpenPitPretradeRejectList OpenPitPretradeRejectList;
typedef struct OpenPitReferenceBook OpenPitReferenceBook;
typedef struct OpenPitSettlementLag OpenPitSettlementLag;
typedef struct OpenPitSettlementScheme OpenPitSettlementScheme;
typedef struct OpenPitSharedBytes OpenPitSharedBytes;
typedef struct OpenPitSharedString OpenPitSharedString;
typedef struct OpenPitShortProceedsOutcome OpenPitShortProceedsOutcome;
typedef struct OpenPitShortProceedsOutcomeOptional
    OpenPitShortProceedsOutcomeOptional;
typedef struct OpenPitStringView OpenPitStringView;

/**
 * Leverage multiplier for FFI payloads.
 *
 * Uses fixed-point scale `10` in integer units:
 * - `10` means `1.0x`
 * - `11` means `1.1x`
 * - `1005` means `100.5x`
 *
 * Valid range: `10..=30000`.
 *
 * A value of `OPENPIT_PARAM_LEVERAGE_NOT_SET` (`0`) means leverage is not
 * specified.
 */
typedef uint16_t OpenPitParamLeverage;

/**
 * Stable account identifier type for FFI payloads.
 *
 * WARNING: Use exactly one account-id source model per runtime:
 * - either purely numeric IDs
 *   (`openpit_create_param_account_id_from_uint64`),
 * - or purely string-derived IDs
 *   (`openpit_create_param_account_id_from_string`).
 *
 * Do not mix both models in the same runtime state. A hashed string value can
 * coincide with a direct numeric ID, and then two distinct accounts become one
 * logical key in maps and engine state.
 */
typedef uint64_t OpenPitParamAccountId;

/**
 * Raw order-side code accepted from C callers.
 */
typedef uint8_t OpenPitParamSide;

/**
 * Raw position-side code accepted from C callers.
 */
typedef uint8_t OpenPitParamPositionSide;

/**
 * Raw position-accounting-mode code accepted from C callers.
 */
typedef uint8_t OpenPitParamPositionMode;

/**
 * Raw position-effect code accepted from C callers.
 */
typedef uint8_t OpenPitParamPositionEffect;

/**
 * Raw fill-event vocabulary code exposed to C callers.
 */
typedef uint8_t OpenPitParamFillType;

/**
 * Raw parameter-category vocabulary code exposed to C callers.
 */
typedef uint8_t OpenPitParamKind;

/**
 * Raw trade-amount selector accepted from C callers.
 */
typedef uint8_t OpenPitParamTradeAmountKind;

/**
 * Raw rounding-strategy code accepted from C callers.
 */
typedef uint8_t OpenPitParamRoundingStrategy;

/**
 * Raw tri-state boolean code accepted from C callers.
 */
typedef uint8_t OpenPitTriBool;

/**
 * Raw account-adjustment amount selector accepted from C callers.
 */
typedef uint8_t OpenPitParamAdjustmentAmountKind;

/**
 * Raw selector for the meaningful account-adjustment operation payload.
 *
 * Use the `OPENPIT_ACCOUNT_ADJUSTMENT_OPERATION_KIND_*` constants. Unknown
 * values are rejected before any operation payload is imported.
 */
typedef uint8_t OpenPitAccountAdjustmentOperationKind;

/**
 * Raw reject-scope code accepted from C callers.
 *
 * Zero is not valid; callers must set this field explicitly.
 */
typedef uint8_t OpenPitPretradeRejectScope;

/**
 * Raw rule-mode code accepted from C callers.
 *
 * Zero means not set and is imported as `Reject`. Outputs always use 1-3.
 */
typedef uint8_t OpenPitPretradeRuleMode;

/**
 * Raw stable classification code for a reject.
 *
 * Read this first when you need machine-readable handling. The textual fields
 * in [`OpenPitPretradeReject`] provide operator-facing explanation and extra
 * context.
 *
 * Valid codes are `1..=42`, `254` (`Custom`), and `255` (`Other`). Unknown
 * incoming codes are mapped to `Other` (`255`).
 */
typedef uint16_t OpenPitPretradeRejectCode;

/**
 * Error out-pointer used by fallible FFI calls.
 */
typedef OpenPitSharedString ** OpenPitOutError;

/**
 * Parameter error out-pointer used by fallible param FFI calls.
 */
typedef OpenPitParamError ** OpenPitOutParamError;

/**
 * Raw selector for the spot-funds insufficient-funds behavior.
 */
typedef uint8_t OpenPitPretradePoliciesSpotFundsLimitMode;

/**
 * Raw selector for a runtime spot-funds P&L measure, with values 0 through 3.
 *
 * - 0 (`AccountUnrealized`): sum of unrealized P&L in account currency.
 * - 1 (`AccountTotal`): realized account P&L plus account unrealized P&L.
 * - 2 (`PositionUnrealized`): unrealized P&L of each position, compared
 *   alone.
 * - 3 (`PositionTotal`): realized plus unrealized P&L of each position.
 *
 * Unrealized P&L is the amount a full close of owned quantity at the current
 * price would add to realized P&L. Every position uses the same bounds.
 */
typedef uint8_t OpenPitPretradePoliciesSpotFundsPnlBoundsAxis;

/**
 * Tagged target variants for a spot-funds slippage override.
 *
 * Spot funds overrides use an explicit tagged hierarchy with the variants
 * `Instrument`, `InstrumentAccount`, and `InstrumentAccountGroup`.
 */
typedef uint8_t OpenPitPretradePoliciesSpotFundsOverrideTargetTag;

/**
 * Stable account-group identifier type for FFI payloads.
 *
 * WARNING: Use exactly one account-group-id source model per runtime:
 * - either purely numeric IDs
 *   (`openpit_create_param_account_group_id_from_uint32`),
 * - or purely string-derived IDs
 *   (`openpit_create_param_account_group_id_from_string`).
 *
 * Do not mix both models in the same runtime state. A hashed string value can
 * coincide with a direct numeric ID, collapsing two distinct groups into one
 * key.
 */
typedef uint32_t OpenPitParamAccountGroupId;

/**
 * Raw reason code for a realized-PnL calculation halt.
 *
 * This is a primitive rather than an enum so callers can pass arbitrary bytes
 * without creating an invalid discriminant at the FFI boundary. Inbound values
 * are validated before conversion to `OpenPitPnlHaltReason` values.
 *
 * When failures coincide, SpotFunds uses this priority from highest to lowest:
 * `OPENPIT_PNL_HALT_REASON_ARITHMETIC_OVERFLOW`,
 * `OPENPIT_PNL_HALT_REASON_MISSING_ACCOUNT_CURRENCY`,
 * `OPENPIT_PNL_HALT_REASON_MISSING_FX`,
 * `OPENPIT_PNL_HALT_REASON_MISSING_COST_BASIS`, then
 * `OPENPIT_PNL_HALT_REASON_MISSING_INITIAL_PNL`.
 */
typedef uint8_t OpenPitPnlHaltReason;

/**
 * Raw discriminator for [`OpenPitPnlState`].
 */
typedef uint8_t OpenPitPnlStateKind;

/**
 * Stable instrument identifier for all FFI payloads.
 */
typedef uint64_t OpenPitInstrumentId;

/**
 * Backwards-compatible market-data spelling of [`OpenPitInstrumentId`].
 */
typedef OpenPitInstrumentId OpenPitMarketDataInstrumentId;

/**
 * Selects which quote buckets a read will consult, in order.
 *
 * When the more-specific bucket has no quote, the read falls through to the
 * next bucket permitted by this value.
 */
typedef uint8_t OpenPitMarketDataQuoteResolution;

/**
 * Raw settlement-unit code for FFI payloads.
 *
 * The value is validated before conversion to a settlement-unit value.
 */
typedef uint8_t OpenPitSettlementUnit;

/**
 * Sentinel value indicating leverage is not set.
 */
#define OPENPIT_PARAM_LEVERAGE_NOT_SET ((OpenPitParamLeverage) 0)

/**
 * Fixed-point scale used by leverage payloads.
 */
#define OPENPIT_PARAM_LEVERAGE_SCALE ((OpenPitParamLeverage) 10)

/**
 * Minimum leverage in whole units.
 */
#define OPENPIT_PARAM_LEVERAGE_MIN ((OpenPitParamLeverage) 1)

/**
 * Maximum leverage in whole units.
 */
#define OPENPIT_PARAM_LEVERAGE_MAX ((OpenPitParamLeverage) 3000)

/**
 * Supported leverage increment step.
 */
#define OPENPIT_PARAM_LEVERAGE_STEP ((float) 0.1)

/**
 * The order side is absent.
 */
#define OPENPIT_PARAM_SIDE_NOT_SET ((OpenPitParamSide) 0)

/**
 * Buy side.
 */
#define OPENPIT_PARAM_SIDE_BUY ((OpenPitParamSide) 1)

/**
 * Sell side.
 */
#define OPENPIT_PARAM_SIDE_SELL ((OpenPitParamSide) 2)

/**
 * The position side is absent.
 */
#define OPENPIT_PARAM_POSITION_SIDE_NOT_SET ((OpenPitParamPositionSide) 0)

/**
 * Long exposure.
 */
#define OPENPIT_PARAM_POSITION_SIDE_LONG ((OpenPitParamPositionSide) 1)

/**
 * Short exposure.
 */
#define OPENPIT_PARAM_POSITION_SIDE_SHORT ((OpenPitParamPositionSide) 2)

/**
 * The position mode is absent.
 */
#define OPENPIT_PARAM_POSITION_MODE_NOT_SET ((OpenPitParamPositionMode) 0)

/**
 * Opposite trades net into one position.
 */
#define OPENPIT_PARAM_POSITION_MODE_NETTING ((OpenPitParamPositionMode) 1)

/**
 * Long and short positions are tracked separately.
 */
#define OPENPIT_PARAM_POSITION_MODE_HEDGED ((OpenPitParamPositionMode) 2)

/**
 * The position effect is absent.
 */
#define OPENPIT_PARAM_POSITION_EFFECT_NOT_SET ((OpenPitParamPositionEffect) 0)

/**
 * The trade opens or increases exposure.
 */
#define OPENPIT_PARAM_POSITION_EFFECT_OPEN ((OpenPitParamPositionEffect) 1)

/**
 * The trade closes or reduces exposure.
 */
#define OPENPIT_PARAM_POSITION_EFFECT_CLOSE ((OpenPitParamPositionEffect) 2)

/**
 * No fill-event type is supplied.
 */
#define OPENPIT_PARAM_FILL_TYPE_NOT_SET ((OpenPitParamFillType) 0)

/**
 * Normal trade execution.
 */
#define OPENPIT_PARAM_FILL_TYPE_TRADE ((OpenPitParamFillType) 1)

/**
 * Forced liquidation by the venue.
 */
#define OPENPIT_PARAM_FILL_TYPE_LIQUIDATION ((OpenPitParamFillType) 2)

/**
 * Auto-deleveraging event.
 */
#define OPENPIT_PARAM_FILL_TYPE_AUTO_DELEVERAGE ((OpenPitParamFillType) 3)

/**
 * Settlement at expiry or delivery.
 */
#define OPENPIT_PARAM_FILL_TYPE_SETTLEMENT ((OpenPitParamFillType) 4)

/**
 * Funding payment.
 */
#define OPENPIT_PARAM_FILL_TYPE_FUNDING ((OpenPitParamFillType) 5)

/**
 * No parameter category is available.
 */
#define OPENPIT_PARAM_KIND_UNSPECIFIED ((OpenPitParamKind) 0)

/**
 * Quantity.
 */
#define OPENPIT_PARAM_KIND_QUANTITY ((OpenPitParamKind) 1)

/**
 * Volume.
 */
#define OPENPIT_PARAM_KIND_VOLUME ((OpenPitParamKind) 2)

/**
 * Notional value.
 */
#define OPENPIT_PARAM_KIND_NOTIONAL ((OpenPitParamKind) 3)

/**
 * Price.
 */
#define OPENPIT_PARAM_KIND_PRICE ((OpenPitParamKind) 4)

/**
 * Profit and loss.
 */
#define OPENPIT_PARAM_KIND_PNL ((OpenPitParamKind) 5)

/**
 * Cash flow.
 */
#define OPENPIT_PARAM_KIND_CASH_FLOW ((OpenPitParamKind) 6)

/**
 * Signed position size.
 */
#define OPENPIT_PARAM_KIND_POSITION_SIZE ((OpenPitParamKind) 7)

/**
 * Fee.
 */
#define OPENPIT_PARAM_KIND_FEE ((OpenPitParamKind) 8)

/**
 * Leverage.
 */
#define OPENPIT_PARAM_KIND_LEVERAGE ((OpenPitParamKind) 9)

/**
 * No trade-amount field is selected.
 */
#define OPENPIT_PARAM_TRADE_AMOUNT_KIND_NOT_SET \
    ((OpenPitParamTradeAmountKind) 0)

/**
 * The trade amount is an instrument quantity.
 */
#define OPENPIT_PARAM_TRADE_AMOUNT_KIND_QUANTITY \
    ((OpenPitParamTradeAmountKind) 1)

/**
 * The trade amount is a settlement volume.
 */
#define OPENPIT_PARAM_TRADE_AMOUNT_KIND_VOLUME ((OpenPitParamTradeAmountKind) 2)

/**
 * Round half to the nearest even number.
 */
#define OPENPIT_PARAM_ROUNDING_STRATEGY_MIDPOINT_NEAREST_EVEN \
    ((OpenPitParamRoundingStrategy) 0)

/**
 * Round half away from zero.
 */
#define OPENPIT_PARAM_ROUNDING_STRATEGY_MIDPOINT_AWAY_FROM_ZERO \
    ((OpenPitParamRoundingStrategy) 1)

/**
 * Round towards positive infinity.
 */
#define OPENPIT_PARAM_ROUNDING_STRATEGY_UP ((OpenPitParamRoundingStrategy) 2)

/**
 * Round towards negative infinity.
 */
#define OPENPIT_PARAM_ROUNDING_STRATEGY_DOWN ((OpenPitParamRoundingStrategy) 3)

/**
 * Default rounding strategy alias.
 */
#define OPENPIT_PARAM_ROUNDING_STRATEGY_DEFAULT \
    ((OpenPitParamRoundingStrategy) OPENPIT_PARAM_ROUNDING_STRATEGY_MIDPOINT_NEAREST_EVEN)

/**
 * Banker's rounding alias.
 */
#define OPENPIT_PARAM_ROUNDING_STRATEGY_BANKER \
    ((OpenPitParamRoundingStrategy) OPENPIT_PARAM_ROUNDING_STRATEGY_MIDPOINT_NEAREST_EVEN)

/**
 * Conservative profit rounding alias.
 */
#define OPENPIT_PARAM_ROUNDING_STRATEGY_CONSERVATIVE_PROFIT \
    ((OpenPitParamRoundingStrategy) OPENPIT_PARAM_ROUNDING_STRATEGY_DOWN)

/**
 * Conservative loss rounding alias.
 */
#define OPENPIT_PARAM_ROUNDING_STRATEGY_CONSERVATIVE_LOSS \
    ((OpenPitParamRoundingStrategy) OPENPIT_PARAM_ROUNDING_STRATEGY_DOWN)

/**
 * The boolean value is absent.
 */
#define OPENPIT_TRI_BOOL_NOT_SET ((OpenPitTriBool) 0)

/**
 * Boolean false.
 */
#define OPENPIT_TRI_BOOL_FALSE ((OpenPitTriBool) 1)

/**
 * Boolean true.
 */
#define OPENPIT_TRI_BOOL_TRUE ((OpenPitTriBool) 2)

/**
 * No adjustment amount is specified.
 */
#define OPENPIT_PARAM_ADJUSTMENT_AMOUNT_KIND_NOT_SET \
    ((OpenPitParamAdjustmentAmountKind) 0)

/**
 * Change current state by the supplied signed amount.
 */
#define OPENPIT_PARAM_ADJUSTMENT_AMOUNT_KIND_DELTA \
    ((OpenPitParamAdjustmentAmountKind) 1)

/**
 * Set current state to the supplied signed amount.
 */
#define OPENPIT_PARAM_ADJUSTMENT_AMOUNT_KIND_ABSOLUTE \
    ((OpenPitParamAdjustmentAmountKind) 2)

/**
 * No operation is supplied.
 */
#define OPENPIT_ACCOUNT_ADJUSTMENT_OPERATION_KIND_ABSENT \
    ((OpenPitAccountAdjustmentOperationKind) 0)

/**
 * The balance-operation payload is selected.
 */
#define OPENPIT_ACCOUNT_ADJUSTMENT_OPERATION_KIND_BALANCE \
    ((OpenPitAccountAdjustmentOperationKind) 1)

/**
 * The position-operation payload is selected.
 */
#define OPENPIT_ACCOUNT_ADJUSTMENT_OPERATION_KIND_POSITION \
    ((OpenPitAccountAdjustmentOperationKind) 2)

/**
 * The account-wide PnL payload is selected.
 */
#define OPENPIT_ACCOUNT_ADJUSTMENT_OPERATION_KIND_ACCOUNT_PNL \
    ((OpenPitAccountAdjustmentOperationKind) 3)

/**
 * The reject applies to one order or order-like request.
 */
#define OPENPIT_PRETRADE_REJECT_SCOPE_ORDER ((OpenPitPretradeRejectScope) 1)

/**
 * The reject applies to account state rather than to one order only.
 */
#define OPENPIT_PRETRADE_REJECT_SCOPE_ACCOUNT ((OpenPitPretradeRejectScope) 2)

/**
 * Reject the order when the rule is breached.
 */
#define OPENPIT_PRETRADE_RULE_MODE_REJECT ((OpenPitPretradeRuleMode) 1)

/**
 * Require human review. The reservation retains holds and policy results only
 * if every review mark in the run is with-hold. A policy instance registered
 * in a review mode that marked the order in its main-stage check retains none
 * of its own. Commit immediately and keep the order unsent.
 *
 * On approval, rerun with `OpenPitOrderReview.confirmed` set to
 * `OPENPIT_TRI_BOOL_TRUE`. Set `already_held` to `OPENPIT_TRI_BOOL_TRUE` only
 * if Spot Funds kept its own hold in the committed review. A Spot Funds
 * instance registered in a review mode that marked the order holds nothing.
 * After such a first review, set `confirmed` only. A review of an already-held
 * rerun changes no Spot Funds hold. See
 * `openpit_pretrade_pre_trade_reservation_get_reviews` for the lifecycle.
 */
#define OPENPIT_PRETRADE_RULE_MODE_REVIEW_WITH_HOLD \
    ((OpenPitPretradeRuleMode) 2)

/**
 * Require human review and discard the reservation's holds and policy results.
 */
#define OPENPIT_PRETRADE_RULE_MODE_REVIEW_WITHOUT_HOLD \
    ((OpenPitPretradeRuleMode) 3)

/**
 * A required field is absent.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_MISSING_REQUIRED_FIELD \
    ((OpenPitPretradeRejectCode) 1)

/**
 * A field cannot be parsed from the supplied wire value.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_INVALID_FIELD_FORMAT \
    ((OpenPitPretradeRejectCode) 2)

/**
 * A field is syntactically valid but semantically unacceptable.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_INVALID_FIELD_VALUE \
    ((OpenPitPretradeRejectCode) 3)

/**
 * The requested order type is not supported.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_UNSUPPORTED_ORDER_TYPE \
    ((OpenPitPretradeRejectCode) 4)

/**
 * The requested time-in-force is not supported.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_UNSUPPORTED_TIME_IN_FORCE \
    ((OpenPitPretradeRejectCode) 5)

/**
 * Another order attribute is unsupported.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_UNSUPPORTED_ORDER_ATTRIBUTE \
    ((OpenPitPretradeRejectCode) 6)

/**
 * The client order identifier duplicates an active order.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_DUPLICATE_CLIENT_ORDER_ID \
    ((OpenPitPretradeRejectCode) 7)

/**
 * The order arrived after the allowed entry deadline.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_TOO_LATE_TO_ENTER \
    ((OpenPitPretradeRejectCode) 8)

/**
 * Trading is closed for the relevant venue or session.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_EXCHANGE_CLOSED \
    ((OpenPitPretradeRejectCode) 9)

/**
 * The instrument cannot be resolved.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_UNKNOWN_INSTRUMENT \
    ((OpenPitPretradeRejectCode) 10)

/**
 * The account cannot be resolved.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_UNKNOWN_ACCOUNT \
    ((OpenPitPretradeRejectCode) 11)

/**
 * The venue cannot be resolved.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_UNKNOWN_VENUE \
    ((OpenPitPretradeRejectCode) 12)

/**
 * The clearing account cannot be resolved.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_UNKNOWN_CLEARING_ACCOUNT \
    ((OpenPitPretradeRejectCode) 13)

/**
 * The collateral asset cannot be resolved.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_UNKNOWN_COLLATERAL_ASSET \
    ((OpenPitPretradeRejectCode) 14)

/**
 * Available balance is insufficient.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_INSUFFICIENT_FUNDS \
    ((OpenPitPretradeRejectCode) 15)

/**
 * Available margin is insufficient.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_INSUFFICIENT_MARGIN \
    ((OpenPitPretradeRejectCode) 16)

/**
 * Available position is insufficient.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_INSUFFICIENT_POSITION \
    ((OpenPitPretradeRejectCode) 17)

/**
 * A credit limit was exceeded.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_CREDIT_LIMIT_EXCEEDED \
    ((OpenPitPretradeRejectCode) 18)

/**
 * A risk limit was exceeded.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_RISK_LIMIT_EXCEEDED \
    ((OpenPitPretradeRejectCode) 19)

/**
 * The order exceeds a generic configured limit.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_ORDER_EXCEEDS_LIMIT \
    ((OpenPitPretradeRejectCode) 20)

/**
 * The order quantity exceeds a configured limit.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_ORDER_QTY_EXCEEDS_LIMIT \
    ((OpenPitPretradeRejectCode) 21)

/**
 * The order notional exceeds a configured limit.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_ORDER_NOTIONAL_EXCEEDS_LIMIT \
    ((OpenPitPretradeRejectCode) 22)

/**
 * The resulting position exceeds a configured limit.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_POSITION_LIMIT_EXCEEDED \
    ((OpenPitPretradeRejectCode) 23)

/**
 * Concentration constraints were violated.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_CONCENTRATION_LIMIT_EXCEEDED \
    ((OpenPitPretradeRejectCode) 24)

/**
 * Leverage constraints were violated.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_LEVERAGE_LIMIT_EXCEEDED \
    ((OpenPitPretradeRejectCode) 25)

/**
 * The request rate exceeded a configured limit.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_RATE_LIMIT_EXCEEDED \
    ((OpenPitPretradeRejectCode) 26)

/**
 * A loss barrier has blocked further risk-taking.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_PNL_KILL_SWITCH_TRIGGERED \
    ((OpenPitPretradeRejectCode) 27)

/**
 * The account is blocked.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_ACCOUNT_BLOCKED \
    ((OpenPitPretradeRejectCode) 28)

/**
 * The account is not authorized for this action.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_ACCOUNT_NOT_AUTHORIZED \
    ((OpenPitPretradeRejectCode) 29)

/**
 * A compliance restriction blocked the action.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_COMPLIANCE_RESTRICTION \
    ((OpenPitPretradeRejectCode) 30)

/**
 * The instrument is restricted.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_INSTRUMENT_RESTRICTED \
    ((OpenPitPretradeRejectCode) 31)

/**
 * A jurisdiction restriction blocked the action.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_JURISDICTION_RESTRICTION \
    ((OpenPitPretradeRejectCode) 32)

/**
 * The action would violate wash-trade prevention.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_WASH_TRADE_PREVENTION \
    ((OpenPitPretradeRejectCode) 33)

/**
 * The action would violate self-match prevention.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_SELF_MATCH_PREVENTION \
    ((OpenPitPretradeRejectCode) 34)

/**
 * Short-sale restriction blocked the action.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_SHORT_SALE_RESTRICTION \
    ((OpenPitPretradeRejectCode) 35)

/**
 * Required risk configuration is missing.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_RISK_CONFIGURATION_MISSING \
    ((OpenPitPretradeRejectCode) 36)

/**
 * Required reference data is unavailable.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_REFERENCE_DATA_UNAVAILABLE \
    ((OpenPitPretradeRejectCode) 37)

/**
 * The system could not compute an order value needed for validation.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_ORDER_VALUE_CALCULATION_FAILED \
    ((OpenPitPretradeRejectCode) 38)

/**
 * A required service or subsystem is unavailable.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_SYSTEM_UNAVAILABLE \
    ((OpenPitPretradeRejectCode) 39)

/**
 * Required mark price is unavailable.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_MARK_PRICE_UNAVAILABLE \
    ((OpenPitPretradeRejectCode) 40)

/**
 * Account adjustment would violate configured bounds.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_ACCOUNT_ADJUSTMENT_BOUNDS_EXCEEDED \
    ((OpenPitPretradeRejectCode) 41)

/**
 * Underlying decimal arithmetic overflowed during evaluation.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_ARITHMETIC_OVERFLOW \
    ((OpenPitPretradeRejectCode) 42)

/**
 * Reserved code for caller-defined reject classes.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_CUSTOM ((OpenPitPretradeRejectCode) 254)

/**
 * A catch-all code for rejects that do not fit a more specific class.
 */
#define OPENPIT_PRETRADE_REJECT_CODE_OTHER ((OpenPitPretradeRejectCode) 255)

/**
 * Reject a reservation when available funds are insufficient; the reservation
 * is not recorded. This is the default mode.
 */
#define OPENPIT_PRETRADE_POLICIES_SPOT_FUNDS_LIMIT_MODE_ENFORCE \
    ((OpenPitPretradePoliciesSpotFundsLimitMode) 0)

/**
 * Always record the reservation; `available` may go negative and a shortfall
 * never rejects. Arithmetic overflow is still surfaced.
 */
#define OPENPIT_PRETRADE_POLICIES_SPOT_FUNDS_LIMIT_MODE_TRACK_ONLY \
    ((OpenPitPretradePoliciesSpotFundsLimitMode) 1)

/**
 * Request review on insufficient funds while recording the full hold. A
 * shortfall drives `available` negative and emits an `InsufficientFunds` mark
 * with `ReviewWithHold`. Sufficient funds produce no mark. Confirmed orders
 * behave as `TrackOnly`, without a mark; drop-copy always uses that mode.
 * Arithmetic overflow remains a reject. A final cancel report releases the
 * hold through the normal execution path.
 */
#define OPENPIT_PRETRADE_POLICIES_SPOT_FUNDS_LIMIT_MODE_REVIEW_WITH_HOLD \
    ((OpenPitPretradePoliciesSpotFundsLimitMode) 2)

/**
 * Request review on insufficient funds without writing that leg or later
 * reservation legs. A shortfall emits an `InsufficientFunds` mark with
 * `ReviewWithoutHold`. Remaining checks use temporary holdings as in
 * `TrackOnly`; earlier order mutations are rolled back and the reservation has
 * empty lock and outcomes. Sufficient funds produce a normal hold without a
 * mark. Confirmed orders and drop-copy behave as `TrackOnly`, without a mark.
 * Overflow remains a reject.
 */
#define OPENPIT_PRETRADE_POLICIES_SPOT_FUNDS_LIMIT_MODE_REVIEW_WITHOUT_HOLD \
    ((OpenPitPretradePoliciesSpotFundsLimitMode) 3)

/**
 * Bound the sum of unrealized position P&L in the account currency.
 */
#define OPENPIT_PRETRADE_POLICIES_SPOT_FUNDS_PNL_BOUNDS_AXIS_ACCOUNT_UNREALIZED \
    ((OpenPitPretradePoliciesSpotFundsPnlBoundsAxis) 0)

/**
 * Bound realized account P&L plus account unrealized P&L.
 */
#define OPENPIT_PRETRADE_POLICIES_SPOT_FUNDS_PNL_BOUNDS_AXIS_ACCOUNT_TOTAL \
    ((OpenPitPretradePoliciesSpotFundsPnlBoundsAxis) 1)

/**
 * Bound the unrealized P&L of each position against the same bounds.
 */
#define OPENPIT_PRETRADE_POLICIES_SPOT_FUNDS_PNL_BOUNDS_AXIS_POSITION_UNREALIZED \
    ((OpenPitPretradePoliciesSpotFundsPnlBoundsAxis) 2)

/**
 * Bound realized plus unrealized P&L of each position against the same bounds.
 */
#define OPENPIT_PRETRADE_POLICIES_SPOT_FUNDS_PNL_BOUNDS_AXIS_POSITION_TOTAL \
    ((OpenPitPretradePoliciesSpotFundsPnlBoundsAxis) 3)

/**
 * Instrument-level override.
 */
#define OPENPIT_PRETRADE_POLICIES_SPOT_FUNDS_OVERRIDE_TARGET_TAG_INSTRUMENT \
    ((OpenPitPretradePoliciesSpotFundsOverrideTargetTag) 0)

/**
 * Override for one instrument and account.
 */
#define OPENPIT_PRETRADE_POLICIES_SPOT_FUNDS_OVERRIDE_TARGET_TAG_INSTRUMENT_ACCOUNT \
    ((OpenPitPretradePoliciesSpotFundsOverrideTargetTag) 1)

/**
 * Override for one instrument and account group.
 */
#define OPENPIT_PRETRADE_POLICIES_SPOT_FUNDS_OVERRIDE_TARGET_TAG_INSTRUMENT_ACCOUNT_GROUP \
    ((OpenPitPretradePoliciesSpotFundsOverrideTargetTag) 2)

/**
 * The reserved default account-group identifier. Every account belongs to this
 * group until it is registered into another one, so no constructor may produce
 * it.
 */
#define OPENPIT_DEFAULT_ACCOUNT_GROUP ((OpenPitParamAccountGroupId) 0)

/**
 * The realized-PnL amount is available.
 */
#define OPENPIT_PNL_HALT_REASON_NONE ((OpenPitPnlHaltReason) 0)

/**
 * A required FX quote was unavailable.
 */
#define OPENPIT_PNL_HALT_REASON_MISSING_FX ((OpenPitPnlHaltReason) 1)

/**
 * The current account currency was unavailable.
 */
#define OPENPIT_PNL_HALT_REASON_MISSING_ACCOUNT_CURRENCY \
    ((OpenPitPnlHaltReason) 2)

/**
 * The initial realized PnL needed to continue the ledger was unavailable.
 */
#define OPENPIT_PNL_HALT_REASON_MISSING_INITIAL_PNL ((OpenPitPnlHaltReason) 3)

/**
 * The position cost basis needed to calculate realized PnL was unavailable.
 */
#define OPENPIT_PNL_HALT_REASON_MISSING_COST_BASIS ((OpenPitPnlHaltReason) 4)

/**
 * Exact realized-PnL arithmetic overflowed.
 */
#define OPENPIT_PNL_HALT_REASON_ARITHMETIC_OVERFLOW ((OpenPitPnlHaltReason) 5)

/**
 * `OpenPitPnlState::value` contains the authoritative accumulated PnL.
 */
#define OPENPIT_PNL_STATE_VALUE ((OpenPitPnlStateKind) 0)

/**
 * `OpenPitPnlState::halt_reason` contains the reason calculation stopped.
 */
#define OPENPIT_PNL_STATE_HALTED ((OpenPitPnlStateKind) 1)

/**
 * The default policy-group identifier used when a caller does not assign a
 * policy to a specific group.
 */
#define OPENPIT_DEFAULT_POLICY_GROUP_ID ((uint16_t) 0)

/**
 * Consult only the per-account bucket for the reading account.
 */
#define OPENPIT_MARKET_DATA_QUOTE_RESOLUTION_ACCOUNT_ONLY \
    ((OpenPitMarketDataQuoteResolution) 0)

/**
 * Consult the per-account bucket, then fall back to the account's group bucket
 * when the account bucket has no quote.
 */
#define OPENPIT_MARKET_DATA_QUOTE_RESOLUTION_ACCOUNT_THEN_GROUP \
    ((OpenPitMarketDataQuoteResolution) 1)

/**
 * Consult the per-account bucket, then the account's group bucket, then the
 * default-group ("everyone-else") bucket, in that order.
 */
#define OPENPIT_MARKET_DATA_QUOTE_RESOLUTION_ACCOUNT_THEN_GROUP_THEN_DEFAULT \
    ((OpenPitMarketDataQuoteResolution) 2)

/**
 * Business-day settlement delay.
 */
#define OPENPIT_SETTLEMENT_UNIT_BUSINESS_DAYS ((OpenPitSettlementUnit) 0)

/**
 * Calendar-day settlement delay.
 */
#define OPENPIT_SETTLEMENT_UNIT_CALENDAR_DAYS ((OpenPitSettlementUnit) 1)

/**
 * Result of `openpit_engine_apply_account_adjustment`.
 */
typedef uint8_t OpenPitAccountAdjustmentApplyStatus;
/**
 * The call failed before the batch could be evaluated.
 */
#define OpenPitAccountAdjustmentApplyStatus_Error \
    ((OpenPitAccountAdjustmentApplyStatus) 0)
/**
 * The batch was accepted and applied.
 */
#define OpenPitAccountAdjustmentApplyStatus_Applied \
    ((OpenPitAccountAdjustmentApplyStatus) 1)
/**
 * The batch was evaluated and rejected by policy or validation logic.
 */
#define OpenPitAccountAdjustmentApplyStatus_Rejected \
    ((OpenPitAccountAdjustmentApplyStatus) 2)

/**
 * Parameter error code transported through FFI.
 */
typedef uint32_t OpenPitParamErrorCode;
/**
 * Error code is not specified.
 */
#define OpenPitParamErrorCode_Unspecified ((OpenPitParamErrorCode) 0)
/**
 * Value must be non-negative.
 */
#define OpenPitParamErrorCode_Negative ((OpenPitParamErrorCode) 1)
/**
 * Division by zero.
 */
#define OpenPitParamErrorCode_DivisionByZero ((OpenPitParamErrorCode) 2)
/**
 * Arithmetic overflow.
 */
#define OpenPitParamErrorCode_Overflow ((OpenPitParamErrorCode) 3)
/**
 * Arithmetic underflow.
 */
#define OpenPitParamErrorCode_Underflow ((OpenPitParamErrorCode) 4)
/**
 * Invalid float value.
 */
#define OpenPitParamErrorCode_InvalidFloat ((OpenPitParamErrorCode) 5)
/**
 * Invalid textual format.
 */
#define OpenPitParamErrorCode_InvalidFormat ((OpenPitParamErrorCode) 6)
/**
 * Invalid price value.
 */
#define OpenPitParamErrorCode_InvalidPrice ((OpenPitParamErrorCode) 7)
/**
 * Invalid leverage value.
 */
#define OpenPitParamErrorCode_InvalidLeverage ((OpenPitParamErrorCode) 8)
/**
 * Asset identifier is empty.
 */
#define OpenPitParamErrorCode_AssetEmpty ((OpenPitParamErrorCode) 9)
/**
 * Account identifier string is empty.
 */
#define OpenPitParamErrorCode_AccountIdEmpty ((OpenPitParamErrorCode) 10)
/**
 * Catch-all code for unknown cases.
 */
#define OpenPitParamErrorCode_Other ((OpenPitParamErrorCode) 4294967295)

/**
 * Runtime selector for the engine's storage synchronization policy.
 *
 * In every mode, including Full, account-group membership, all account/group
 * currency setters and clearers (including default/global currency), Spot
 * Funds retunes and account retirement are caller-exclusive. The caller
 * ensures no other engine call is in flight for the entire operation; the
 * engine adds no synchronization for these transitions.
 */
typedef uint8_t OpenPitSyncPolicy;
/**
 * The handle stays on the OS thread that created it. Use this for
 * single-threaded embeddings where synchronization overhead must be zero.
 */
#define OpenPitSyncPolicy_None ((OpenPitSyncPolicy) 0)
/**
 * Concurrent invocation of ordinary public methods on the same handle is safe.
 * Sequential cross-thread access is also safe. Use this when the engine is
 * shared across threads.
 */
#define OpenPitSyncPolicy_Full ((OpenPitSyncPolicy) 1)
/**
 * Ordinary calls for distinct accounts may run concurrently on the same
 * handle; the caller pins each account to a single processing chain (one queue
 * or one worker at a time), so calls for one account never overlap. The
 * all-mode caller-exclusive preconditions above still apply.
 */
#define OpenPitSyncPolicy_Account ((OpenPitSyncPolicy) 2)

/**
 * Result status for pre-trade operations.
 */
typedef uint8_t OpenPitPretradeStatus;
/**
 * Order/request passed this stage; read the success out-pointer.
 */
#define OpenPitPretradeStatus_Passed ((OpenPitPretradeStatus) 0)
/**
 * Order/request was rejected; read the reject out-pointer.
 */
#define OpenPitPretradeStatus_Rejected ((OpenPitPretradeStatus) 1)
/**
 * Call failed due to invalid input; read the error out-pointer.
 */
#define OpenPitPretradeStatus_Error ((OpenPitPretradeStatus) 2)

/**
 * Machine-readable discriminant describing why building an engine failed.
 *
 * Each value identifies a distinct failure category. There is no success
 * value: a build-error object exists only when a build did not produce an
 * engine.
 */
typedef uint8_t OpenPitEngineBuildErrorCode;
/**
 * Two or more registered policies declare the same name.
 */
#define OpenPitEngineBuildErrorCode_DuplicatePolicyName \
    ((OpenPitEngineBuildErrorCode) 0)
/**
 * Two or more registered policies declare the same non-default group id.
 */
#define OpenPitEngineBuildErrorCode_DuplicatePolicyGroupId \
    ((OpenPitEngineBuildErrorCode) 1)
/**
 * A failure category not covered by the above. Forward-compatible catch-all;
 * no structured payload is available.
 */
#define OpenPitEngineBuildErrorCode_Other ((OpenPitEngineBuildErrorCode) 2)

/**
 * Discriminant for the variant carried by an account-retirement error.
 */
typedef uint32_t OpenPitAccountRetirementErrorKind;
/**
 * One or more policies refused retirement; nothing was removed.
 */
#define OpenPitAccountRetirementErrorKind_Refused \
    ((OpenPitAccountRetirementErrorKind) 0)
/**
 * A commit finalizer failed and policy state may be partly removed. The
 * account id must never be reused, even if a later retirement succeeds.
 */
#define OpenPitAccountRetirementErrorKind_FinalizerFailed \
    ((OpenPitAccountRetirementErrorKind) 1)

/**
 * Machine-readable reason one policy refused account retirement.
 */
typedef uint32_t OpenPitAccountRetirementRefusalKind;
/**
 * The policy's configuration still names the account.
 */
#define OpenPitAccountRetirementRefusalKind_ConfigurationReferencesAccount \
    ((OpenPitAccountRetirementRefusalKind) 1)
/**
 * The policy holds non-zero state for the account.
 */
#define OpenPitAccountRetirementRefusalKind_NonZeroState \
    ((OpenPitAccountRetirementRefusalKind) 2)
/**
 * The policy holds state of an operation that is still in flight.
 */
#define OpenPitAccountRetirementRefusalKind_OperationInProgress \
    ((OpenPitAccountRetirementRefusalKind) 3)
/**
 * The policy could not determine whether its state may be retired.
 */
#define OpenPitAccountRetirementRefusalKind_EvaluationFailed \
    ((OpenPitAccountRetirementRefusalKind) 4)

/**
 * Discriminant for the variant carried by an [`OpenPitAccountBlockError`].
 */
typedef uint32_t OpenPitAccountBlockErrorKind;
/**
 * The target group is the reserved default account group.
 */
#define OpenPitAccountBlockErrorKind_ReservedGroup \
    ((OpenPitAccountBlockErrorKind) 0)
/**
 * The target account is not currently blocked.
 */
#define OpenPitAccountBlockErrorKind_AccountNotBlocked \
    ((OpenPitAccountBlockErrorKind) 1)
/**
 * The target account group is not currently blocked.
 */
#define OpenPitAccountBlockErrorKind_GroupNotBlocked \
    ((OpenPitAccountBlockErrorKind) 2)

/**
 * Discriminant for the variant carried by an [`OpenPitConfigureError`].
 */
typedef uint32_t OpenPitConfigureErrorKind;
/**
 * No configurable policy carries the requested name.
 */
#define OpenPitConfigureErrorKind_Unknown ((OpenPitConfigureErrorKind) 0)
/**
 * A policy is registered under the name, but its settings type differs from
 * the one the called configure function targets.
 */
#define OpenPitConfigureErrorKind_TypeMismatch ((OpenPitConfigureErrorKind) 1)
/**
 * The applied update was rejected by the policy's settings validation; the
 * prior configuration still applies.
 */
#define OpenPitConfigureErrorKind_Validation ((OpenPitConfigureErrorKind) 2)

/**
 * Decision returned by a custom policy's account-retirement callback.
 */
typedef uint8_t OpenPitPretradePreTradePolicyRetireAccountDecision;
/**
 * The policy accepts retirement.
 */
#define OpenPitPretradePreTradePolicyRetireAccountDecision_Accept \
    ((OpenPitPretradePreTradePolicyRetireAccountDecision) 0)
/**
 * The policy's configuration still names the account.
 */
#define OpenPitPretradePreTradePolicyRetireAccountDecision_ConfigurationReferencesAccount \
    ((OpenPitPretradePreTradePolicyRetireAccountDecision) 1)
/**
 * The policy holds non-zero state for the account.
 */
#define OpenPitPretradePreTradePolicyRetireAccountDecision_NonZeroState \
    ((OpenPitPretradePreTradePolicyRetireAccountDecision) 2)
/**
 * The policy holds state of an operation that is still in flight.
 */
#define OpenPitPretradePreTradePolicyRetireAccountDecision_OperationInProgress \
    ((OpenPitPretradePreTradePolicyRetireAccountDecision) 3)
/**
 * The policy could not determine whether its state may be retired.
 */
#define OpenPitPretradePreTradePolicyRetireAccountDecision_EvaluationFailed \
    ((OpenPitPretradePreTradePolicyRetireAccountDecision) 4)

/**
 * Result of a market-data read.
 */
typedef uint8_t OpenPitMarketDataGetStatus;
/**
 * A usable quote was found; `out_quote` was written.
 */
#define OpenPitMarketDataGetStatus_Found ((OpenPitMarketDataGetStatus) 0)
/**
 * The instrument is registered but no usable quote is available (never pushed
 * or cleared).
 */
#define OpenPitMarketDataGetStatus_Unavailable ((OpenPitMarketDataGetStatus) 1)
/**
 * The instrument id is not registered with the service.
 */
#define OpenPitMarketDataGetStatus_UnknownInstrument \
    ((OpenPitMarketDataGetStatus) 2)
/**
 * The selected quote exists but aged past its effective TTL; the stale quote
 * was written to `out_quote`.
 */
#define OpenPitMarketDataGetStatus_QuoteExpired ((OpenPitMarketDataGetStatus) 3)
/**
 * The account-group resolver reported `Failed`, so the reading account's group
 * is unknown and no bucket may be selected on its behalf.
 */
#define OpenPitMarketDataGetStatus_AccountGroupResolutionFailed \
    ((OpenPitMarketDataGetStatus) 4)
/**
 * The supplied quote-resolution selector is invalid, or `service`,
 * `resolve_account_group`, or `out_quote` is null, or the core reported a
 * market-data error this ABI does not map.
 */
#define OpenPitMarketDataGetStatus_Error ((OpenPitMarketDataGetStatus) 255)

/**
 * Result of a market-data registration or update.
 *
 * Each operation returns only the subset of variants it can produce; see the
 * per-function contract for the variants it may report.
 */
typedef uint8_t OpenPitMarketDataRegisterStatus;
/**
 * The operation succeeded; any associated output was written.
 */
#define OpenPitMarketDataRegisterStatus_Ok ((OpenPitMarketDataRegisterStatus) 0)
/**
 * The instrument is already registered with the service.
 */
#define OpenPitMarketDataRegisterStatus_AlreadyRegistered \
    ((OpenPitMarketDataRegisterStatus) 1)
/**
 * The supplied id is already registered with the service.
 */
#define OpenPitMarketDataRegisterStatus_DuplicateId \
    ((OpenPitMarketDataRegisterStatus) 2)
/**
 * The supplied instrument is already registered under a different id.
 */
#define OpenPitMarketDataRegisterStatus_DuplicateInstrument \
    ((OpenPitMarketDataRegisterStatus) 3)
/**
 * The supplied instrument id is not registered with the service.
 */
#define OpenPitMarketDataRegisterStatus_UnknownInstrument \
    ((OpenPitMarketDataRegisterStatus) 4)
/**
 * A boundary failure occurred (null pointer or an invalid payload). For
 * functions that take `out_error`, a caller-owned error string was written
 * when `out_error` is not null.
 */
#define OpenPitMarketDataRegisterStatus_Error \
    ((OpenPitMarketDataRegisterStatus) 5)
/**
 * A targeted push (`push_for`) was called with both the account list and the
 * group list empty.
 */
#define OpenPitMarketDataRegisterStatus_NoTarget \
    ((OpenPitMarketDataRegisterStatus) 6)

/**
 * Outcome of one account-group resolver invocation.
 *
 * The caller must distinguish "this account has no group" from "the group
 * could not be determined". Reporting a failure as `None` would silently move
 * the read onto the default-group bucket and bypass every group-scoped rule.
 */
typedef uint8_t OpenPitMarketDataAccountGroupResolution;
/**
 * The account belongs to no group; `out_account_group_id` is untouched.
 *
 * Zero preserves the previous callback's `false` meaning.
 */
#define OpenPitMarketDataAccountGroupResolution_NoGroup \
    ((OpenPitMarketDataAccountGroupResolution) 0)
/**
 * The account belongs to a group; `out_account_group_id` was written.
 *
 * One preserves the previous callback's `true` meaning.
 */
#define OpenPitMarketDataAccountGroupResolution_Found \
    ((OpenPitMarketDataAccountGroupResolution) 1)
/**
 * The group could not be determined. The enclosing read fails as a whole with
 * `AccountGroupResolutionFailed` and no quote is produced.
 */
#define OpenPitMarketDataAccountGroupResolution_Failed \
    ((OpenPitMarketDataAccountGroupResolution) 2)

typedef uint8_t OpenPitPretradePreTradeLockPricesStatus;
#define OpenPitPretradePreTradeLockPricesStatus_Error \
    ((OpenPitPretradePreTradeLockPricesStatus) 0)
#define OpenPitPretradePreTradeLockPricesStatus_Empty \
    ((OpenPitPretradePreTradeLockPricesStatus) 1)
#define OpenPitPretradePreTradeLockPricesStatus_One \
    ((OpenPitPretradePreTradeLockPricesStatus) 2)
#define OpenPitPretradePreTradeLockPricesStatus_List \
    ((OpenPitPretradePreTradeLockPricesStatus) 3)

/**
 * Registration result for a reference book.
 */
typedef uint8_t OpenPitReferenceBookRegisterStatus;
/**
 * The instrument was registered and `out_id` was populated.
 */
#define OpenPitReferenceBookRegisterStatus_Ok \
    ((OpenPitReferenceBookRegisterStatus) 0)
/**
 * The supplied ID is already registered.
 */
#define OpenPitReferenceBookRegisterStatus_DuplicateId \
    ((OpenPitReferenceBookRegisterStatus) 1)
/**
 * The supplied instrument is already registered.
 */
#define OpenPitReferenceBookRegisterStatus_DuplicateInstrument \
    ((OpenPitReferenceBookRegisterStatus) 2)
/**
 * The input payload or handle was invalid.
 */
#define OpenPitReferenceBookRegisterStatus_Error \
    ((OpenPitReferenceBookRegisterStatus) 255)

/**
 * Result for reference-book attribute updates.
 */
typedef uint8_t OpenPitReferenceBookStatus;
/**
 * The operation completed successfully.
 */
#define OpenPitReferenceBookStatus_Ok ((OpenPitReferenceBookStatus) 0)
/**
 * The requested instrument ID is not registered.
 */
#define OpenPitReferenceBookStatus_UnknownInstrument \
    ((OpenPitReferenceBookStatus) 1)
/**
 * The input payload or handle was invalid.
 */
#define OpenPitReferenceBookStatus_Error ((OpenPitReferenceBookStatus) 255)

/**
 * Decimal value represented as `mantissa * 10^-scale`.
 */
struct OpenPitParamDecimal {
    /**
     * Lower 64 bits of the i128 mantissa.
     */
    int64_t mantissa_lo;
    /**
     * Upper 64 bits of the i128 mantissa (sign-extended).
     */
    int64_t mantissa_hi;
    /**
     * Decimal scale.
     */
    int32_t scale;
};

/**
 * Validated `Pnl` value wrapper.
 */
struct OpenPitParamPnl {
    OpenPitParamDecimal _0;
};

/**
 * Validated `Price` value wrapper.
 */
struct OpenPitParamPrice {
    OpenPitParamDecimal _0;
};

/**
 * Validated `Quantity` value wrapper.
 */
struct OpenPitParamQuantity {
    OpenPitParamDecimal _0;
};

/**
 * Validated `Volume` value wrapper.
 */
struct OpenPitParamVolume {
    OpenPitParamDecimal _0;
};

/**
 * Validated `CashFlow` value wrapper.
 */
struct OpenPitParamCashFlow {
    OpenPitParamDecimal _0;
};

/**
 * Validated `PositionSize` value wrapper.
 */
struct OpenPitParamPositionSize {
    OpenPitParamDecimal _0;
};

/**
 * Validated `Fee` value wrapper.
 */
struct OpenPitParamFee {
    OpenPitParamDecimal _0;
};

/**
 * Validated `Notional` value wrapper.
 */
struct OpenPitParamNotional {
    OpenPitParamDecimal _0;
};

struct OpenPitParamNotionalOptional {
    OpenPitParamNotional value;
    bool is_set;
};

struct OpenPitParamPnlOptional {
    OpenPitParamPnl value;
    bool is_set;
};

struct OpenPitParamPriceOptional {
    OpenPitParamPrice value;
    bool is_set;
};

struct OpenPitParamQuantityOptional {
    OpenPitParamQuantity value;
    bool is_set;
};

struct OpenPitParamVolumeOptional {
    OpenPitParamVolume value;
    bool is_set;
};

struct OpenPitParamCashFlowOptional {
    OpenPitParamCashFlow value;
    bool is_set;
};

struct OpenPitParamPositionSizeOptional {
    OpenPitParamPositionSize value;
    bool is_set;
};

struct OpenPitParamFeeOptional {
    OpenPitParamFee value;
    bool is_set;
};

struct OpenPitParamAccountIdOptional {
    OpenPitParamAccountId value;
    bool is_set;
};

/**
 * Optional position-management group for an order.
 *
 * The group is absent when every field is `NotSet`.
 */
struct OpenPitOrderPosition {
    /**
     * Optional long/short side.
     */
    OpenPitParamPositionSide position_side;
    /**
     * Reduce-only flag.
     */
    OpenPitTriBool reduce_only;
    /**
     * Close-position flag.
     */
    OpenPitTriBool close_position;
};

/**
 * Optional pre-trade review group for an order.
 */
struct OpenPitOrderReview {
    /**
     * Whether the caller confirmed the order. `NOT_SET` means not confirmed.
     */
    OpenPitTriBool confirmed;
    /**
     * Whether the caller asserts that Spot Funds already holds this order's
     * funds from an earlier committed review. `NOT_SET` means not held.
     */
    OpenPitTriBool already_held;
};

struct OpenPitOrderPositionOptional {
    OpenPitOrderPosition value;
    bool is_set;
};

struct OpenPitOrderReviewOptional {
    OpenPitOrderReview value;
    bool is_set;
};

/**
 * Populated financial-impact group for an execution report.
 */
struct OpenPitFinancialImpact {
    /**
     * Profit-and-loss contribution carried by this report.
     */
    OpenPitParamPnlOptional pnl;
    /**
     * Fee or rebate contribution carried by this report.
     */
    OpenPitParamFeeOptional fee;
};

/**
 * Fill trade payload (`price + quantity`) for execution reports.
 */
struct OpenPitExecutionReportTrade {
    /**
     * Trade price.
     */
    OpenPitParamPrice price;
    /**
     * Trade quantity.
     */
    OpenPitParamQuantity quantity;
};

/**
 * Populated position-impact group for an execution report.
 */
struct OpenPitExecutionReportPositionImpact {
    /**
     * Whether exposure is opened or closed.
     */
    OpenPitParamPositionEffect position_effect;
    /**
     * Impacted side (long or short).
     */
    OpenPitParamPositionSide position_side;
};

struct OpenPitFinancialImpactOptional {
    OpenPitFinancialImpact value;
    bool is_set;
};

struct OpenPitExecutionReportTradeOptional {
    OpenPitExecutionReportTrade value;
    bool is_set;
};

struct OpenPitExecutionReportIsFinalOptional {
    bool value;
    bool is_set;
};

struct OpenPitExecutionReportPositionImpactOptional {
    OpenPitExecutionReportPositionImpact value;
    bool is_set;
};

/**
 * One amount component inside an account adjustment.
 *
 * The numeric value is interpreted according to `kind`:
 * - `Delta` means "change current state by this signed amount";
 * - `Absolute` means "set current state to this signed amount".
 */
struct OpenPitParamAdjustmentAmount {
    /**
     * Signed numeric value of the adjustment.
     */
    OpenPitParamPositionSize value;
    /**
     * Interpretation mode for `value`.
     */
    OpenPitParamAdjustmentAmountKind kind;
};

/**
 * Optional amount-change group for account adjustment.
 *
 * The group is absent when every field is absent.
 */
struct OpenPitAccountAdjustmentAmount {
    /**
     * Requested balance change.
     */
    OpenPitParamAdjustmentAmount balance;
    /**
     * Requested held-balance change.
     */
    OpenPitParamAdjustmentAmount held;
    /**
     * Requested incoming-balance change.
     */
    OpenPitParamAdjustmentAmount incoming;
};

/**
 * Optional bounds group for account adjustment.
 *
 * The group is absent when every bound is absent.
 */
struct OpenPitAccountAdjustmentBounds {
    /**
     * Optional upper bound for balance.
     */
    OpenPitParamPositionSizeOptional balance_upper;
    /**
     * Optional lower bound for balance.
     */
    OpenPitParamPositionSizeOptional balance_lower;
    /**
     * Optional upper bound for held balance.
     */
    OpenPitParamPositionSizeOptional held_upper;
    /**
     * Optional lower bound for held balance.
     */
    OpenPitParamPositionSizeOptional held_lower;
    /**
     * Optional upper bound for incoming balance.
     */
    OpenPitParamPositionSizeOptional incoming_upper;
    /**
     * Optional lower bound for incoming balance.
     */
    OpenPitParamPositionSizeOptional incoming_lower;
};

struct OpenPitAccountAdjustmentAmountOptional {
    OpenPitAccountAdjustmentAmount value;
    bool is_set;
};

struct OpenPitAccountAdjustmentBoundsOptional {
    OpenPitAccountAdjustmentBounds value;
    bool is_set;
};

/**
 * Caller-owned parameter error container.
 */
struct OpenPitParamError {
    /**
     * Stable machine-readable error code.
     */
    OpenPitParamErrorCode code;
    /**
     * Human-readable message allocated as shared string.
     */
    OpenPitSharedString * message;
};

/**
 * Shared optional order-size limits for
 * `openpit_engine_builder_add_builtin_order_size_limit_policy`.
 *
 * Each cap is present when its wrapper's `is_set` field is `true`. When
 * `is_set` is `false`, the wrapper's `value` field is ignored. An unset cap
 * does not constrain that metric, and lookup continues down that metric's
 * barrier chain. A cap rejects an order whose value on that metric is above
 * it; a cap of zero rejects positive metric values and admits a value of
 * exactly zero. At least one cap must be present in every limit.
 */
struct OpenPitPretradePoliciesOrderSizeLimit {
    /**
     * Optional maximum allowed quantity for one order.
     */
    OpenPitParamQuantityOptional max_quantity;
    /**
     * Optional maximum allowed notional for one order.
     */
    OpenPitParamVolumeOptional max_notional;
};

/**
 * Broker-wide order-size barrier for
 * `openpit_engine_builder_add_builtin_order_size_limit_policy`.
 */
struct OpenPitPretradePoliciesOrderSizeBrokerBarrier {
    /**
     * Size limits for this broker barrier.
     */
    OpenPitPretradePoliciesOrderSizeLimit limit;
};

/**
 * Broker-wide rate-limit barrier for
 * `openpit_engine_builder_add_builtin_rate_limit_policy`.
 */
struct OpenPitPretradePoliciesRateLimitBrokerBarrier {
    /**
     * Rule mode: 0 or 1 Reject, 2 ReviewWithHold, 3 ReviewWithoutHold. Values
     * greater than 3 are an error.
     */
    OpenPitPretradeRuleMode mode;
    /**
     * Maximum number of orders accepted within the window.
     */
    size_t max_orders;
    /**
     * Window duration in nanoseconds.
     */
    int64_t window_nanoseconds;
};

/**
 * Per-account rate-limit barrier for
 * `openpit_engine_builder_add_builtin_rate_limit_policy`.
 */
struct OpenPitPretradePoliciesRateLimitAccountBarrier {
    /**
     * Account this barrier applies to.
     */
    OpenPitParamAccountId account_id;
    /**
     * Rule mode: 0 or 1 Reject, 2 ReviewWithHold, 3 ReviewWithoutHold. Values
     * greater than 3 are an error.
     */
    OpenPitPretradeRuleMode mode;
    /**
     * Maximum number of orders accepted within the window.
     */
    size_t max_orders;
    /**
     * Window duration in nanoseconds.
     */
    int64_t window_nanoseconds;
};

/**
 * Global review rule. The verdict comes from the registered policy instance.
 */
struct OpenPitPretradePoliciesReviewRuleGlobalRule {
    /**
     * Exact instrument pairs, borrowed for the call; ignored for all
     * instruments.
     */
    const OpenPitInstrument * instruments;
    /**
     * Number of exact instruments; must be nonzero when `has_instruments` is
     * true.
     */
    size_t instruments_len;
    /**
     * False covers all instruments; true selects a nonempty, distinct exact
     * list.
     */
    bool has_instruments;
};

/**
 * Review rule for one account group. Group keys must be distinct in a level.
 */
struct OpenPitPretradePoliciesReviewRuleAccountGroupRule {
    /**
     * Account group covered by this rule.
     */
    OpenPitParamAccountGroupId account_group_id;
    /**
     * Exact instrument pairs, borrowed for the call; ignored for all
     * instruments.
     */
    const OpenPitInstrument * instruments;
    /**
     * Number of exact instruments; must be nonzero when `has_instruments` is
     * true.
     */
    size_t instruments_len;
    /**
     * False covers all instruments; true selects a nonempty, distinct exact
     * list.
     */
    bool has_instruments;
};

/**
 * Review rule for one account. Account keys must be distinct in a level.
 */
struct OpenPitPretradePoliciesReviewRuleAccountRule {
    /**
     * Account covered by this rule.
     */
    OpenPitParamAccountId account_id;
    /**
     * Exact instrument pairs, borrowed for the call; ignored for all
     * instruments.
     */
    const OpenPitInstrument * instruments;
    /**
     * Number of exact instruments; must be nonzero when `has_instruments` is
     * true.
     */
    size_t instruments_len;
    /**
     * False covers all instruments; true selects a nonempty, distinct exact
     * list.
     */
    bool has_instruments;
};

/**
 * Payload for an instrument-level spot-funds override target.
 */
struct OpenPitPretradePoliciesSpotFundsOverrideTargetInstrument {
    /**
     * Registered market-data instrument id.
     */
    OpenPitMarketDataInstrumentId instrument_id;
};

/**
 * Payload for an instrument-and-account spot-funds override target.
 */
struct OpenPitPretradePoliciesSpotFundsOverrideTargetInstrumentAccount {
    /**
     * Registered market-data instrument id.
     */
    OpenPitMarketDataInstrumentId instrument_id;
    /**
     * Account the override applies to.
     */
    OpenPitParamAccountId account_id;
};

/**
 * Payload for an instrument-and-account-group spot-funds override target.
 */
struct OpenPitPretradePoliciesSpotFundsOverrideTargetInstrumentAccountGroup {
    /**
     * Registered market-data instrument id.
     */
    OpenPitMarketDataInstrumentId instrument_id;
    /**
     * Account group the override applies to.
     */
    OpenPitParamAccountGroupId account_group_id;
};

/**
 * Variant payload for a tagged spot-funds override target.
 */
union OpenPitPretradePoliciesSpotFundsOverrideTargetPayload {
    /**
     * Payload used with the `Instrument` tag.
     */
    OpenPitPretradePoliciesSpotFundsOverrideTargetInstrument instrument;
    /**
     * Payload used with the `InstrumentAccount` tag.
     */
    OpenPitPretradePoliciesSpotFundsOverrideTargetInstrumentAccount
        instrument_account;
    /**
     * Payload used with the `InstrumentAccountGroup` tag.
     */
    OpenPitPretradePoliciesSpotFundsOverrideTargetInstrumentAccountGroup
        instrument_account_group;
};

/**
 * Explicit tagged target for a spot-funds slippage override.
 *
 * The `tag` selects exactly one union payload. Unknown tags are rejected
 * through the function's existing error channel before the payload is read.
 */
struct OpenPitPretradePoliciesSpotFundsOverrideTarget {
    /**
     * One of the `OPENPIT_PRETRADE_POLICIES_SPOT_FUNDS_OVERRIDE_TARGET_TAG_*`
     * constants. Unknown values are rejected before the payload is read.
     */
    OpenPitPretradePoliciesSpotFundsOverrideTargetTag tag;
    /**
     * Payload selected by `tag`.
     */
    OpenPitPretradePoliciesSpotFundsOverrideTargetPayload payload;
};

/**
 * Slippage override entry for the spot funds policy.
 *
 * `target` selects one of three tagged variants: `Instrument`,
 * `InstrumentAccount`, or `InstrumentAccountGroup`. When `has_slippage_bps` is
 * `true`, `slippage_bps` is used for the selected target. When it is `false`,
 * construction ignores the entry and runtime configuration clears the selected
 * override. Slippage resolves account -> account group -> instrument -> global
 * for each order.
 */
struct OpenPitPretradePoliciesSpotFundsOverride {
    /**
     * Explicit tagged override target.
     */
    OpenPitPretradePoliciesSpotFundsOverrideTarget target;
    /**
     * Slippage in basis points, used only when `has_slippage_bps` is `true`.
     */
    uint16_t slippage_bps;
    /**
     * Whether `slippage_bps` carries a value.
     */
    bool has_slippage_bps;
};

struct OpenPitParamAccountGroupIdOptional {
    OpenPitParamAccountGroupId value;
    bool is_set;
};

/**
 * A delta/absolute pair for one position field.
 */
struct OpenPitOutcomeAmount {
    /**
     * Signed change applied by this operation relative to the field value at
     * operation start. Authoritative for position bookkeeping.
     */
    OpenPitParamPositionSize delta;
    /**
     * Field value at the moment the policy returned, before deferred commit.
     * Treat as a convenience hint only; prefer `delta`.
     */
    OpenPitParamPositionSize absolute;
};

struct OpenPitOutcomeAmountOptional {
    OpenPitOutcomeAmount value;
    bool is_set;
};

/**
 * An account-currency delta/absolute pair for realized PnL.
 */
struct OpenPitPnlOutcomeAmount {
    /**
     * Signed account-currency PnL change applied by this operation.
     */
    OpenPitParamPnl delta;
    /**
     * Cumulative account-currency realized PnL after this operation.
     */
    OpenPitParamPnl absolute;
};

struct OpenPitPnlOutcomeAmountOptional {
    OpenPitPnlOutcomeAmount value;
    bool is_set;
};

/**
 * Realized-PnL result: either the amount or a halt reason.
 */
struct OpenPitPnlOutcome {
    /**
     * Reason why the PnL amount is unavailable.
     */
    OpenPitPnlHaltReason halt_reason;
    /**
     * Optional computed PnL change and resulting absolute value. It is set only
     * when `halt_reason` is `OPENPIT_PNL_HALT_REASON_NONE`.
     */
    OpenPitPnlOutcomeAmountOptional amount;
};

/**
 * Explicit realized-PnL accumulator state.
 */
struct OpenPitPnlState {
    /**
     * Selects the meaningful payload.
     */
    OpenPitPnlStateKind kind;
    /**
     * Authoritative value when `kind` is `OPENPIT_PNL_STATE_VALUE`.
     */
    OpenPitParamPnl value;
    /**
     * Halt reason when `kind` is `OPENPIT_PNL_STATE_HALTED`.
     */
    OpenPitPnlHaltReason halt_reason;
};

struct OpenPitPnlOutcomeOptional {
    OpenPitPnlOutcome value;
    bool is_set;
};

/**
 * Account-level realized-PnL result for one account.
 *
 * When `halt_reason` is `OPENPIT_PNL_HALT_REASON_NONE`, `amount` is
 * authoritative. Otherwise `halt_reason` explains why `amount` is not
 * authoritative; do not interpret it as zero or read any stored PnL value as
 * current. Position accumulators are independent. SpotFunds engages the
 * account line only for a realizing fill or a nonzero fee. Opening,
 * same-direction, and zero-quantity fills without a nonzero fee, plus zero
 * fees alone, emit no outcome and require no account currency or FX for this
 * line. A nonzero fee engages both position and account rows regardless of
 * fill quantity. SpotFunds emits a halted account outcome only for the
 * operation that transitions the accumulator to halted; later operations omit
 * the unchanged halt.
 */
struct OpenPitAccountPnlOutcome {
    /**
     * Account whose PnL was considered.
     */
    OpenPitParamAccountId account_id;
    /**
     * Policy-group tag of the policy that produced this outcome.
     */
    uint16_t policy_group_id;
    /**
     * Reason why the account-level PnL amount is unavailable.
     */
    OpenPitPnlHaltReason halt_reason;
    /**
     * Optional computed PnL change and resulting absolute value. It is set only
     * when `halt_reason` is `OPENPIT_PNL_HALT_REASON_NONE`.
     */
    OpenPitPnlOutcomeAmountOptional amount;
};

/**
 * Non-owning byte slice view.
 *
 * Lifetime contract:
 * - `ptr` points to `len` readable bytes;
 * - the memory is valid while the original object is alive;
 * - the caller must not free or mutate memory behind `ptr`;
 * - if the caller needs to retain the bytes beyond that announced lifetime,
 *   the caller must copy them.
 */
struct OpenPitBytesView {
    const uint8_t * ptr;
    size_t len;
};

/**
 * Market snapshot value passed across the FFI boundary.
 *
 * Every field is optional (`is_set == false` means the producer did not
 * publish that field). Mirrors [`Quote`].
 */
struct OpenPitMarketDataQuote {
    /**
     * Mark price.
     */
    OpenPitParamPriceOptional mark;
    /**
     * Best-bid price.
     */
    OpenPitParamPriceOptional bid;
    /**
     * Best-ask price.
     */
    OpenPitParamPriceOptional ask;
};

/**
 * Service-wide / per-instrument quote lifetime for FFI payloads.
 *
 * `is_infinite == true` means quotes never expire on their own. Otherwise the
 * quote expires `secs` + `nanos` after the push that wrote it. Mirrors
 * [`QuoteTtl`].
 */
struct OpenPitMarketDataQuoteTtl {
    /**
     * Whole-seconds part of the finite lifetime (ignored when infinite).
     */
    uint64_t secs;
    /**
     * Sub-second nanoseconds part of the finite lifetime (ignored when
     * infinite).
     */
    uint32_t nanos;
    /**
     * When `true`, quotes never expire on their own.
     */
    bool is_infinite;
};

struct OpenPitPretradePreTradeLockPricesView {
    const OpenPitParamPrice * ptr;
    size_t len;
};

/**
 * A single `(policy_group_id, price)` record exchanged across the C boundary.
 */
struct OpenPitPretradePreTradeLockEntry {
    uint16_t policy_group_id;
    OpenPitParamPrice price;
};

/**
 * Read-only view over a caller-owned lock entry snapshot.
 */
struct OpenPitPretradePreTradeLockEntriesView {
    const OpenPitPretradePreTradeLockEntry * ptr;
    size_t len;
};

/**
 * Flat settlement delay payload.
 */
struct OpenPitSettlementLag {
    /**
     * Number of elapsed settlement units.
     */
    uint64_t n;
    /**
     * One of the `OPENPIT_SETTLEMENT_UNIT_*` codes.
     */
    OpenPitSettlementUnit unit;
};

/**
 * Flat settlement payload with independent delivery and payment legs.
 */
struct OpenPitSettlementScheme {
    /**
     * Settlement delay for delivery of the traded asset.
     */
    OpenPitSettlementLag delivery;
    /**
     * Settlement delay for payment in the settlement asset.
     */
    OpenPitSettlementLag payment;
};

/**
 * Non-owning UTF-8 string view.
 *
 * This type never owns memory. It borrows bytes from another object.
 *
 * Lifetime contract:
 * - `ptr` points to `len` readable bytes;
 * - the memory is valid while the original object is alive and the source
 *   string has not been modified;
 * - the caller must not free or mutate memory behind `ptr`.
 * - if the caller needs to retain the string beyond that announced lifetime,
 *   the caller must copy the bytes.
 */
struct OpenPitStringView {
    /**
     * Pointer to the first UTF-8 byte.
     */
    const uint8_t * ptr;
    /**
     * Number of bytes at `ptr`.
     */
    size_t len;
};

/**
 * One trade-amount value plus its interpretation mode.
 *
 * The numeric value is interpreted according to `kind`:
 * - `Quantity` means instrument quantity;
 * - `Volume` means settlement notional volume.
 */
struct OpenPitParamTradeAmount {
    /**
     * Non-negative numeric payload.
     */
    OpenPitParamDecimal value;
    /**
     * Interpretation mode for `value`.
     */
    OpenPitParamTradeAmountKind kind;
};

/**
 * Signed fee-style amount plus an explicit currency.
 */
struct OpenPitParamMonetaryAmount {
    /**
     * Signed amount.
     */
    OpenPitParamFee amount;
    /**
     * Currency the amount is denominated in.
     */
    OpenPitStringView currency;
};

struct OpenPitParamMonetaryAmountOptional {
    OpenPitParamMonetaryAmount value;
    bool is_set;
};

/**
 * Optional margin group for an order.
 *
 * The group is absent when every field is `NotSet`.
 */
struct OpenPitOrderMargin {
    /**
     * Optional collateral asset.
     */
    OpenPitStringView collateral_asset;
    /**
     * Auto-borrow flag.
     */
    OpenPitTriBool auto_borrow;
    /**
     * Optional leverage value.
     */
    OpenPitParamLeverage leverage;
};

struct OpenPitOrderMarginOptional {
    OpenPitOrderMargin value;
    bool is_set;
};

/**
 * Populated fill-details group for an execution report.
 */
struct OpenPitExecutionReportFill {
    /**
     * Optional latest trade payload.
     */
    OpenPitExecutionReportTradeOptional last_trade;
    /**
     * Optional fill fee amount and currency.
     */
    OpenPitParamMonetaryAmountOptional fee;
    /**
     * Caller-calculated remainder of the order's pre-trade reservation.
     *
     * The engine releases this remainder when the order's final execution
     * report arrives. It is not the venue-reported remaining order quantity
     * (FIX `LeavesQty`): never copy venue leaves into it, since a money-sized
     * order's venue leaves may be a money amount.
     *
     * It is always a quantity of the instrument's underlying (base) asset, even
     * for an order sized by volume (money), never a settlement or money amount.
     *
     * For an order sized by volume (money), the reserved quantity is what the
     * engine sized during pre-trade: volume divided by the absolute lock price,
     * using the engine's decimal division (zero for a drop-copy order recorded
     * at a zero price). Do not re-derive it from unspent volume at fill prices.
     *
     * On every execution report, pass max(0, reserved quantity - sum of all
     * fill quantities recorded for the order so far, including this report's
     * fill).
     *
     * - On a non-final report, such as a partial fill, pass the remainder after
     *   this fill. The engine releases nothing.
     * - On a final report cancelling a partially filled order, pass the same
     *   remainder. The engine releases exactly that part of the reservation,
     *   valued at the lock price, using the same side and price-sign rules as
     *   when reserving.
     * - On a final report of an order the venue reports fully filled, pass the
     *   remainder too. It is zero only once the recorded fills reach or exceed
     *   the reserved quantity; an order sized by volume can be fully filled
     *   while its recorded fills stay below the reserved quantity, and the
     *   final report must carry that remainder for the engine to release it.
     *
     * For example, a buy sized at 1000 USD by volume with lock price 100
     * reserves 10 units. A partial fill of 6 passes 4 and releases nothing; a
     * later cancel passes 4 and releases the rest of the reservation (400 USD
     * at the lock price).
     */
    OpenPitParamQuantityOptional remaining_reserved_quantity;
    /**
     * Pre-trade lock attached to the order.
     *
     * Optional field: null means the lock is absent (maps to `None`), not an
     * empty lock. No lock record is fabricated on import for a null pointer,
     * and an absent lock is exported as null.
     *
     * Ownership contract:
     * - the caller owns the pointer when present (build it through
     *   `openpit_pretrade_lock_*` functions) and remains responsible for
     *   releasing it with `openpit_destroy_pretrade_pre_trade_lock`.
     */
    const OpenPitPretradePreTradeLock * lock;
    /**
     * Whether this report closes the order's report stream. The order is
     * filled, cancelled, or rejected.
     */
    OpenPitExecutionReportIsFinalOptional is_final;
};

struct OpenPitExecutionReportFillOptional {
    OpenPitExecutionReportFill value;
    bool is_set;
};

/**
 * Short-sale proceeds correction for one currency of a balance slot's open
 * short.
 *
 * The correction is absent when `amount.kind` is not set; `currency` must then
 * be empty. The resulting amount must not be negative, and only a slot with an
 * open short may hold proceeds.
 */
struct OpenPitAccountAdjustmentShortProceeds {
    /**
     * Currency the proceeds are held in.
     */
    OpenPitStringView currency;
    /**
     * Absolute amount or delta to apply to the held proceeds.
     */
    OpenPitParamAdjustmentAmount amount;
};

/**
 * Account-wide PnL adjustment payload.
 */
struct OpenPitAccountAdjustmentAccountPnlOperation {
    /**
     * Replacement account-PnL state.
     */
    OpenPitPnlState state;
};

struct OpenPitPnlStateOptional {
    OpenPitPnlState value;
    bool is_set;
};

/**
 * Single rejection record returned by checks.
 */
struct OpenPitPretradeReject {
    /**
     * Policy name that produced the reject.
     */
    OpenPitStringView policy;
    /**
     * Human-readable reject reason.
     */
    OpenPitStringView reason;
    /**
     * Case-specific reject details.
     */
    OpenPitStringView details;
    /**
     * Opaque caller-defined integer token.
     *
     * The SDK never inspects, dereferences, or frees this value. Its meaning,
     * lifetime, and thread-safety are the caller's responsibility. `0` means
     * "not set". See the project Threading Contract for the full lifetime
     * model.
     *
     * The token flows through every reject path the SDK exposes (start-stage,
     * main-stage, account-adjustment, batch results) and is preserved on
     * `Clone`.
     */
    size_t user_data;
    /**
     * Stable machine-readable reject code.
     */
    OpenPitPretradeRejectCode code;
    /**
     * Reject scope.
     */
    OpenPitPretradeRejectScope scope;
    /**
     * Rule mode. Zero imports as `Reject`; values above 3 are invalid. Outputs
     * always use 1-3.
     */
    OpenPitPretradeRuleMode mode;
};

/**
 * Single account-block record returned by kill-switch checks.
 */
struct OpenPitPretradeAccountBlock {
    /**
     * Policy name that produced the block.
     */
    OpenPitStringView policy;
    /**
     * Human-readable reject reason.
     */
    OpenPitStringView reason;
    /**
     * Case-specific reject details.
     */
    OpenPitStringView details;
    /**
     * Opaque caller-defined integer token.
     *
     * The SDK never inspects, dereferences, or frees this value. Its meaning,
     * lifetime, and thread-safety are the caller's responsibility. `0` means
     * "not set". See the project Threading Contract for the full lifetime
     * model.
     */
    size_t user_data;
    /**
     * Stable machine-readable reject code.
     */
    OpenPitPretradeRejectCode code;
};

/**
 * Account block recorded for an account selected by the engine.
 */
struct OpenPitPretradeAccountBlockOutcome {
    /**
     * Account for which the engine inserted the block.
     */
    OpenPitParamAccountId account_id;
    /**
     * Account block inserted into engine state.
     */
    OpenPitPretradeAccountBlock block;
};

/**
 * Registration identity and mode of one pre-trade policy instance.
 *
 * A null instance uses the policy's name and `Reject`. A null or empty name
 * uses the policy's name; otherwise the UTF-8 name is copied during the add
 * call. Mode 0 means `Reject`; modes above 3 fail through `out_error` and
 * register nothing. A non-null instance and its name bytes must remain
 * readable for the duration of the add call.
 */
struct OpenPitPolicyInstance {
    OpenPitStringView name;
    /**
     * A policy that keeps its own state - Spot Funds, the rate limit, the P&L
     * bounds kill switch, or a custom policy that holds funds or counts - is
     * registered in `OPENPIT_PRETRADE_RULE_MODE_REJECT` mode; a custom one that
     * needs review sets a review mode in \ref OpenPitPretradeReject::mode on
     * the reject records it returns. Registered in a review mode, the changes
     * it records as main-stage mutations for an order it marks in pre-trade are
     * rolled back, also after the reviewer confirms that order; changes it
     * makes at once, such as rate-limit counters, stay. For Spot Funds this
     * means nothing is held, no lock price is recorded, balances and positions
     * are not updated, and a later fill or cancel of that order can block the
     * account for a missing lock price. The rejects and account blocks it
     * returns become marks or are dropped unless their code is an evaluation
     * failure, so a P&L kill switch registered this way does not block the
     * account on a fill; a block it writes directly through \ref
     * OpenPitAccountControl and a block from an accepted account adjustment
     * latch in any mode.
     */
    OpenPitPretradeRuleMode mode;
};

/**
 * Per-asset order-size barrier for
 * `openpit_engine_builder_add_builtin_order_size_limit_policy`.
 *
 * An asset key may appear at most once within one asset-barrier array.
 */
struct OpenPitPretradePoliciesOrderSizeAssetBarrier {
    /**
     * Size limits for this asset barrier.
     */
    OpenPitPretradePoliciesOrderSizeLimit limit;
    /**
     * Asset key: `max_quantity` matches the instrument's underlying asset,
     * while `max_notional` matches its settlement asset.
     */
    OpenPitStringView asset;
};

/**
 * Per-(account, asset) order-size barrier for
 * `openpit_engine_builder_add_builtin_order_size_limit_policy`.
 *
 * An `(account_id, asset)` key may appear at most once within one
 * account+asset-barrier array.
 */
struct OpenPitPretradePoliciesOrderSizeAccountAssetBarrier {
    /**
     * Size limits for this account+asset barrier.
     */
    OpenPitPretradePoliciesOrderSizeLimit limit;
    /**
     * Account this barrier applies to.
     */
    OpenPitParamAccountId account_id;
    /**
     * Asset key: `max_quantity` matches the instrument's underlying asset,
     * while `max_notional` matches its settlement asset.
     */
    OpenPitStringView asset;
};

/**
 * One broker barrier definition for
 * `openpit_engine_builder_add_builtin_pnl_bounds_killswitch_policy`.
 *
 * What it describes:
 * - A settlement asset and its lower/upper P&L bounds applied as a broker
 *   barrier across all accounts.
 *
 * Contract:
 * - `settlement_asset` must point to a valid string for the duration of the
 *   call.
 * - The array passed to the add function may contain multiple entries.
 * - Each (settlement asset, mode) key may appear once per call; reject and
 *   review barriers for the same settlement asset may coexist.
 */
struct OpenPitPretradePoliciesPnlBoundsBarrier {
    /**
     * Settlement asset whose accumulated P&L is being monitored.
     */
    OpenPitStringView settlement_asset;
    /**
     * Rule mode of this barrier, part of its key. Both 0 and 1 mean Reject, 2
     * means ReviewWithHold, and 3 means ReviewWithoutHold. Values above 3 fail
     * the call.
     */
    OpenPitPretradeRuleMode mode;
    /**
     * Optional lower bound for accumulated P&L.
     */
    OpenPitParamPnlOptional lower_bound;
    /**
     * Optional upper bound for accumulated P&L.
     */
    OpenPitParamPnlOptional upper_bound;
};

/**
 * Per-(account, settlement-asset) P&L bounds barrier with an initial P&L seed.
 *
 * What it describes:
 * - Refines P&L bounds for a specific account and settlement asset.
 * - `initial_pnl` is pre-loaded into storage at construction; accumulation
 *   starts from this value.
 * - Both the broker barrier (if any) and this account+asset barrier are
 *   evaluated on every check.
 *
 * Contract:
 * - Each (account, settlement asset, mode) key may appear once per call;
 *   reject and review barriers for the same account and asset may coexist.
 * - Barriers of different modes for one (account, settlement asset) must
 *   carry equal `initial_pnl` seeds.
 *
 * Passed to `openpit_engine_builder_add_builtin_pnl_bounds_killswitch_policy`
 * in the `account` array.
 */
struct OpenPitPretradePoliciesPnlBoundsAccountBarrier {
    /**
     * Account this barrier applies to.
     */
    OpenPitParamAccountId account_id;
    /**
     * Settlement asset whose accumulated P&L is being monitored.
     */
    OpenPitStringView settlement_asset;
    /**
     * Rule mode of this barrier, part of its key. Both 0 and 1 mean Reject, 2
     * means ReviewWithHold, and 3 means ReviewWithoutHold. Values above 3 fail
     * the call.
     */
    OpenPitPretradeRuleMode mode;
    /**
     * Optional lower bound for accumulated P&L for this account+asset pair.
     */
    OpenPitParamPnlOptional lower_bound;
    /**
     * Optional upper bound for accumulated P&L for this account+asset pair.
     */
    OpenPitParamPnlOptional upper_bound;
    /**
     * Starting accumulated P&L pre-loaded into storage at construction.
     */
    OpenPitParamPnl initial_pnl;
};

/**
 * Runtime replacement for a per-(account, settlement-asset) P&L barrier.
 *
 * Passed to `openpit_engine_configure_pnl_bounds_killswitch`. It intentionally
 * has no `initial_pnl`: runtime replacement preserves and evaluates the live
 * accumulated P&L.
 *
 * Contract:
 * - Each (account, settlement asset, mode) key may appear once per call;
 *   reject and review barriers for the same account and asset may coexist.
 */
struct OpenPitPretradePoliciesPnlBoundsAccountBarrierUpdate {
    /**
     * Account this replacement barrier applies to.
     */
    OpenPitParamAccountId account_id;
    /**
     * Settlement asset whose live accumulated P&L is monitored.
     */
    OpenPitStringView settlement_asset;
    /**
     * Rule mode of this barrier, part of its key. Both 0 and 1 mean Reject, 2
     * means ReviewWithHold, and 3 means ReviewWithoutHold. Values above 3 fail
     * the call.
     */
    OpenPitPretradeRuleMode mode;
    /**
     * Optional replacement lower bound.
     */
    OpenPitParamPnlOptional lower_bound;
    /**
     * Optional replacement upper bound.
     */
    OpenPitParamPnlOptional upper_bound;
};

/**
 * Per-settlement-asset rate-limit barrier for
 * `openpit_engine_builder_add_builtin_rate_limit_policy`.
 */
struct OpenPitPretradePoliciesRateLimitAssetBarrier {
    /**
     * Settlement asset this barrier applies to.
     */
    OpenPitStringView settlement_asset;
    /**
     * Rule mode: 0 or 1 Reject, 2 ReviewWithHold, 3 ReviewWithoutHold. Values
     * greater than 3 are an error.
     */
    OpenPitPretradeRuleMode mode;
    /**
     * Maximum number of orders accepted within the window.
     */
    size_t max_orders;
    /**
     * Window duration in nanoseconds.
     */
    int64_t window_nanoseconds;
};

/**
 * Per-(account, settlement-asset) rate-limit barrier for
 * `openpit_engine_builder_add_builtin_rate_limit_policy`.
 */
struct OpenPitPretradePoliciesRateLimitAccountAssetBarrier {
    /**
     * Account this barrier applies to.
     */
    OpenPitParamAccountId account_id;
    /**
     * Settlement asset this barrier applies to.
     */
    OpenPitStringView settlement_asset;
    /**
     * Rule mode: 0 or 1 Reject, 2 ReviewWithHold, 3 ReviewWithoutHold. Values
     * greater than 3 are an error.
     */
    OpenPitPretradeRuleMode mode;
    /**
     * Maximum number of orders accepted within the window.
     */
    size_t max_orders;
    /**
     * Window duration in nanoseconds.
     */
    int64_t window_nanoseconds;
};

/**
 * Spot-funds account P&L bounds. With a known effective account currency, an
 * account-tier mismatch fails closed and blocks the account; account-group and
 * global mismatches are skipped. A known-currency account with no account
 * barrier and no matching fallback has no effective barrier, but its P&L keeps
 * accumulating and publishing. Without an effective currency, the first
 * in-scope barrier applies. Bounds are compared as stored and are never
 * FX-converted.
 */
struct OpenPitPretradePoliciesSpotFundsPnlBoundsBarrier {
    /**
     * Rule mode: 0 or 1 Reject, 2 ReviewWithHold, 3 ReviewWithoutHold. Unknown
     * values are invalid.
     */
    OpenPitPretradeRuleMode mode;
    /**
     * Currency matched when the account has an effective currency.
     */
    OpenPitStringView currency;
    /**
     * Optional lower bound for accumulated P&L.
     */
    OpenPitParamPnlOptional lower_bound;
    /**
     * Optional upper bound for accumulated P&L.
     */
    OpenPitParamPnlOptional upper_bound;
};

/**
 * Account-group spot-funds P&L bounds refinement.
 */
struct OpenPitPretradePoliciesSpotFundsPnlBoundsAccountGroupBarrier {
    /**
     * Account group the barrier applies to.
     */
    OpenPitParamAccountGroupId account_group_id;
    /**
     * Bounds and rule mode for this group. A repeated (group, mode) is invalid.
     */
    OpenPitPretradePoliciesSpotFundsPnlBoundsBarrier barrier;
};

/**
 * Account spot-funds P&L bounds refinement.
 */
struct OpenPitPretradePoliciesSpotFundsPnlBoundsAccountBarrier {
    /**
     * Account the barrier applies to.
     */
    OpenPitParamAccountId account_id;
    /**
     * Bounds and rule mode for this account. A repeated (account, mode) is
     * invalid.
     */
    OpenPitPretradePoliciesSpotFundsPnlBoundsBarrier barrier;
};

/**
 * Short-sale proceeds of one asset's open short in one currency.
 */
struct OpenPitShortProceedsOutcome {
    /**
     * Currency the proceeds are held in: the settlement asset of the sales that
     * produced them.
     */
    OpenPitStringView currency;
    /**
     * Change of the held proceeds and their amount after the operation.
     */
    OpenPitOutcomeAmount amount;
};

struct OpenPitShortProceedsOutcomeOptional {
    OpenPitShortProceedsOutcome value;
    bool is_set;
};

/**
 * Raw outcome data produced by a policy for one asset.
 */
struct OpenPitAccountOutcomeEntry {
    /**
     * Asset this outcome refers to.
     */
    OpenPitStringView asset;
    /**
     * Settled balance/position outcome.
     */
    OpenPitOutcomeAmountOptional balance;
    /**
     * Held (reserved) amount outcome.
     */
    OpenPitOutcomeAmountOptional held;
    /**
     * Incoming (pending inflow) amount outcome.
     */
    OpenPitOutcomeAmountOptional incoming;
    /**
     * Optional position realized-PnL result in the account currency. It is
     * absent for reservations, cancels, settlement legs, opening,
     * same-direction, and zero-quantity fills without a non-zero fee, and for
     * non-PnL adjustments. A realizing fill reports an authoritative amount
     * even when its exact contribution is zero. A non-zero fee reports the
     * underlying asset even when the account never held it. The operation that
     * first fails reports its halt reason; later operations omit the field
     * until an asset-scoped balance adjustment force-sets a new realized PnL.
     * Position and account PnL halt independently; this field never drives the
     * account kill switch.
     */
    OpenPitPnlOutcomeOptional realized_pnl;
    /**
     * Current account-currency average entry price (absolute) for the
     * `(account, asset)` holdings slot. The underlying asset identifies one
     * slot even when it is traded against multiple quote currencies. Unset
     * means the average was not tracked or not emitted.
     */
    OpenPitParamPriceOptional average_entry_price;
    /**
     * Change of the short-sale proceeds held for this asset's open short in one
     * currency; unset when the operation left them unchanged.
     *
     * Proceeds of the part of a sale that takes the position below zero are
     * held apart from free funds and released to them, in proportion to the
     * covered quantity, when a buy covers the short. When one operation changes
     * the proceeds in several currencies, the first currency is reported on
     * this entry and each further currency on an additional entry for the same
     * asset that carries only this field.
     */
    OpenPitShortProceedsOutcomeOptional short_proceeds;
};

/**
 * Account position outcome with the group tag of the business entity that
 * produced it.
 */
struct OpenPitAccountAdjustmentOutcome {
    /**
     * Policy-group tag of the policy that produced this outcome.
     */
    uint16_t policy_group_id;
    /**
     * Account adjustment outcome entry.
     */
    OpenPitAccountOutcomeEntry entry;
};

/**
 * Trading instrument view.
 *
 * The caller owns the memory referenced by both string views.
 *
 * Semantics:
 * - both string views set: instrument is present;
 * - both string views not set: instrument is absent;
 * - only one string view set: invalid payload.
 */
struct OpenPitInstrument {
    /**
     * Traded asset, for example `AAPL` or `BTC`.
     */
    OpenPitStringView underlying_asset;
    /**
     * Settlement asset, for example `USD`.
     */
    OpenPitStringView settlement_asset;
};

/**
 * Optional operation group for an order.
 *
 * The group is absent when all fields are absent.
 */
struct OpenPitOrderOperation {
    /**
     * Optional trade amount payload.
     */
    OpenPitParamTradeAmount trade_amount;
    /**
     * Trading instrument.
     */
    OpenPitInstrument instrument;
    /**
     * Optional limit price.
     */
    OpenPitParamPriceOptional price;
    /**
     * Optional account identifier.
     */
    OpenPitParamAccountIdOptional account_id;
    /**
     * Optional buy/sell direction.
     */
    OpenPitParamSide side;
};

struct OpenPitOrderOperationOptional {
    OpenPitOrderOperation value;
    bool is_set;
};

/**
 * Populated operation-identification group for an execution report.
 */
struct OpenPitExecutionReportOperation {
    /**
     * Trading instrument (`underlying + settlement` asset pair).
     */
    OpenPitInstrument instrument;
    /**
     * Account identifier associated with the report.
     */
    OpenPitParamAccountIdOptional account_id;
    /**
     * Buy or sell direction of the affected order or trade.
     */
    OpenPitParamSide side;
};

struct OpenPitExecutionReportOperationOptional {
    OpenPitExecutionReportOperation value;
    bool is_set;
};

/**
 * Full caller-owned execution-report payload.
 */
struct OpenPitExecutionReport {
    /**
     * Optional operation-identification group.
     */
    OpenPitExecutionReportOperationOptional operation;
    /**
     * Optional financial-impact group.
     */
    OpenPitFinancialImpactOptional financial_impact;
    /**
     * Optional fill-details group.
     */
    OpenPitExecutionReportFillOptional fill;
    /**
     * Optional position-impact group.
     */
    OpenPitExecutionReportPositionImpactOptional position_impact;
    /**
     * Opaque caller-defined token.
     *
     * The SDK never inspects, dereferences, or frees this value. Its meaning,
     * lifetime, and thread-safety are the caller's responsibility. `0` / null
     * means "not set". See the project Threading Contract for the full lifetime
     * model.
     *
     * The token is preserved unchanged across every engine callback that
     * receives the carrying value, including policy callbacks and adjustment
     * callbacks.
     */
    void * user_data;
};

/**
 * Balance-operation payload for account adjustment.
 */
struct OpenPitAccountAdjustmentBalanceOperation {
    /**
     * Balance asset code.
     */
    OpenPitStringView asset;
    /**
     * Optional force-set of the average entry price in account currency. No FX
     * is applied by this adjustment.
     */
    OpenPitParamPriceOptional average_entry_price;
    /**
     * Optional force-set of this asset slot's realized PnL state in account
     * currency.
     */
    OpenPitPnlStateOptional realized_pnl;
    /**
     * Optional correction of the short-sale proceeds held for this asset slot's
     * open short, in one currency.
     */
    OpenPitAccountAdjustmentShortProceeds short_proceeds;
};

/**
 * Position-operation payload for account adjustment.
 */
struct OpenPitAccountAdjustmentPositionOperation {
    /**
     * Position instrument.
     */
    OpenPitInstrument instrument;
    /**
     * Position collateral asset.
     */
    OpenPitStringView collateral_asset;
    /**
     * Optional force-set of the average entry price in account currency. No FX
     * is applied by this adjustment.
     */
    OpenPitParamPriceOptional average_entry_price;
    /**
     * Optional leverage.
     */
    OpenPitParamLeverage leverage;
    /**
     * Position mode.
     */
    OpenPitParamPositionMode mode;
};

/**
 * Account-adjustment operation as a single discriminated value.
 *
 * `kind` selects which payload is meaningful; the payload not selected by
 * `kind` is ignored. Because a single discriminant chooses the payload,
 * supplying both a balance and a position operation at once is not
 * representable.
 */
struct OpenPitAccountAdjustmentOperation {
    /**
     * Raw selector for the meaningful payload below. Unknown values are
     * rejected during import.
     */
    OpenPitAccountAdjustmentOperationKind kind;
    /**
     * Balance-operation payload, meaningful only when `kind` is `Balance`.
     */
    OpenPitAccountAdjustmentBalanceOperation balance;
    /**
     * Position-operation payload, meaningful only when `kind` is `Position`.
     */
    OpenPitAccountAdjustmentPositionOperation position;
    /**
     * Account-PnL payload, meaningful only when `kind` is `AccountPnl`.
     */
    OpenPitAccountAdjustmentAccountPnlOperation account_pnl;
};

/**
 * Full caller-owned account-adjustment payload.
 */
struct OpenPitAccountAdjustment {
    /**
     * Discriminated operation: at most one payload, selected by its kind.
     */
    OpenPitAccountAdjustmentOperation operation;
    /**
     * Optional amount-change group.
     */
    OpenPitAccountAdjustmentAmountOptional amount;
    /**
     * Optional bounds group.
     */
    OpenPitAccountAdjustmentBoundsOptional bounds;
    /**
     * Opaque caller-defined token.
     *
     * The SDK never inspects, dereferences, or frees this value. Its meaning,
     * lifetime, and thread-safety are the caller's responsibility. `0` / null
     * means "not set". See the project Threading Contract for the full lifetime
     * model.
     *
     * The token is preserved unchanged across every engine callback that
     * receives the carrying value, including policy callbacks and adjustment
     * callbacks.
     */
    void * user_data;
};

/**
 * Full caller-owned order payload.
 */
struct OpenPitOrder {
    /**
     * Optional main operation group.
     */
    OpenPitOrderOperationOptional operation;
    /**
     * Optional margin group.
     */
    OpenPitOrderMarginOptional margin;
    /**
     * Optional position-management group.
     */
    OpenPitOrderPositionOptional position;
    /**
     * Opaque caller-defined token.
     *
     * The SDK never inspects, dereferences, or frees this value. Its meaning,
     * lifetime, and thread-safety are the caller's responsibility. `0` / null
     * means "not set". See the project Threading Contract for the full lifetime
     * model.
     *
     * The token is preserved unchanged across every engine callback that
     * receives the carrying value, including policy callbacks and adjustment
     * callbacks.
     */
    void * user_data;
    /**
     * Optional review group. An absent group means not confirmed and not held.
     */
    OpenPitOrderReviewOptional review;
};

/**
 * Callback used by a custom pre-trade policy to validate one order before a
 * deferred pre-trade request is created.
 *
 * Contract:
 * - `ctx` is a read-only context valid only for the duration of the
 *   callback.
 * - `order` points to a read-only order view valid only for the duration of
 *   the callback.
 * - `order` is passed as a borrowed view and is not copied before the
 *   callback runs.
 * - If the callback wants to keep any data from `order`, it must copy that
 *   data before returning.
 * - Return a non-null empty list to accept the order.
 * - Return a non-empty list of rejects or review marks. Review modes request
 *   human review; effective rejects stop the order.
 * - Return null only when the callback could not evaluate the order. The
 *   engine converts it to a fatal `SystemUnavailable` reject.
 * - If `openpit_pretrade_reject_list_push` refuses an item, do not return
 *   the list as-is; release it and return null for a fatal
 *   `SystemUnavailable` reject.
 * - Set explicit `code` and `scope` values in every list item. The record
 *   `mode` is optional; zero means `Reject`.
 * - Return `openpit_pretrade_reject_list_get_accept_sentinel()` for an
 *   allocation-free accepted result. Other returned lists transfer ownership
 *   to the engine and must be created with
 *   `openpit_create_pretrade_reject_list`.
 * - Every reject payload is copied into internal storage before the callback
 *   returns.
 * - `user_data` is passed through unchanged from policy creation.
 */
typedef OpenPitPretradeRejectList *
(*OpenPitPretradePreTradePolicyCheckPreTradeStartFn)(
    const OpenPitPretradeContext * ctx,
    const OpenPitOrder * order,
    void * user_data
);

/**
 * Callback used by a custom pre-trade policy to perform a main-stage check.
 *
 * Contract:
 * - `ctx` is a read-only context valid only for the duration of the
 *   callback.
 * - `order` points to a read-only order view valid only for the duration of
 *   the callback.
 * - `order` is passed as a borrowed view and is not copied before the
 *   callback runs.
 * - If the callback wants to keep any data from `order`, it must copy that
 *   data before returning.
 * - `mutations` is a callback-scoped non-owning pointer that allows the
 *   callback to register commit/rollback mutations.
 * - The callback must not store or use `mutations` after return.
 * - `out_result` is a callback-scoped non-owning collector the callback may
 *   fill with lock prices and account adjustments via
 *   `openpit_pretrade_pre_trade_result_push_lock_price` and
 *   `openpit_pretrade_pre_trade_result_push_account_adjustment`. Neither
 *   push carries a `policy_group_id`; the engine assigns the policy group.
 *   The callback must not store or use `out_result` after return.
 * - An effective reject discards every review mark in live pre-trade and
 *   dry-run. Live pre-trade discards all holds and policy results on an
 *   effective reject. It keeps them on acceptance and when the only reported
 *   marks are with-hold. A reported without-hold mark in either stage clears
 *   all live holds and results and empties the dry-run lock and adjustments.
 *   A confirmed rerun reports no marks, so its marks do not trigger this
 *   clearing step. If this callback returns only review marks and the
 *   instance is registered in a review mode, live pre-trade and dry-run
 *   discard that instance's contributions, even on a confirmed rerun. Live
 *   pre-trade rolls back its discarded mutations. Dry-run never applies or
 *   rolls back mutations. It reports the lock prices and account adjustments
 *   live pre-trade would keep on a successful run and still reports the
 *   results it collected on an effective main-stage reject. Drop-copy keeps
 *   results with review marks of either mode and with ordinary,
 *   non-enforcing rejects. An evaluation failure aborts drop-copy and
 *   discards the results.
 * - Return a non-null empty list to accept the order.
 * - Return a non-empty list of rejects or review marks. Review modes request
 *   human review; effective rejects stop the order.
 * - Return null only when the callback could not evaluate the order. The
 *   engine converts it to a fatal `SystemUnavailable` reject.
 * - If `openpit_pretrade_reject_list_push` refuses an item, do not return
 *   the list as-is; release it and return null for a fatal
 *   `SystemUnavailable` reject.
 * - Every returned item must contain explicit `code` and `scope`. The record
 *   `mode` is optional; zero means `Reject`.
 * - Return `openpit_pretrade_reject_list_get_accept_sentinel()` for an
 *   allocation-free accepted result. Other returned lists transfer ownership
 *   to the engine and must be created with
 *   `openpit_create_pretrade_reject_list`.
 * - Every reject payload is copied into internal storage before this
 *   callback returns.
 * - `user_data` is passed through unchanged from policy creation.
 *
 * Parameter ordering convention: read-only inputs first (`ctx`, `order`), then
 * callback-scoped collectors in the order (`mutations`, `out_result`), then
 * the trailing opaque `user_data`.
 */
typedef OpenPitPretradeRejectList *
(*OpenPitPretradePreTradePolicyPerformPreTradeCheckFn)(
    const OpenPitPretradeContext * ctx,
    const OpenPitOrder * order,
    OpenPitMutations * mutations,
    OpenPitPretradePreTradeResult * out_result,
    void * user_data
);

/**
 * Callback used by a custom pre-trade policy to observe an execution report.
 *
 * Contract:
 * - `ctx` is a read-only post-trade context valid only for the duration of
 *   the callback. Use `openpit_post_trade_context_get_account_group` to
 *   query the report account's group.
 * - `report` points to a read-only report view valid only for the duration
 *   of the callback.
 * - `report` is passed as a borrowed view and is not copied before the
 *   callback runs.
 * - If the callback wants to keep any data from `report`, it must copy that
 *   data before returning.
 * - `out_adjustments` is a callback-scoped non-owning collector the callback
 *   may fill with group-tagged account-adjustment outcomes via
 *   `openpit_pretrade_post_trade_adjustment_list_push`.
 * - `out_account_pnls` is a callback-scoped non-owning collector the
 *   callback may fill with group-tagged account-level PnL outcomes via
 *   `openpit_pretrade_post_trade_account_pnl_list_push`.
 * - The callback must not retain or use either collector after return.
 * - The account-block return and both collector channels are independent: a
 *   callback may populate any combination of them.
 * - Return a non-null account-block list when this policy reports a
 *   kill-switch trigger. The returned list ownership is transferred to the
 *   engine; create it with `openpit_create_pretrade_account_block_list`.
 * - Return null to indicate no kill-switch condition.
 * - A null `apply_execution_report_fn` means that hook returns no blocks,
 *   adjustments, or account-level PnL outcomes.
 * - `user_data` is passed through unchanged from policy creation.
 *
 * Parameter ordering convention: read-only context first (`ctx`), then
 * read-only input (`report`), then callback-scoped collectors
 * (`out_adjustments`, `out_account_pnls`), then the trailing opaque
 * `user_data`.
 */
typedef OpenPitPretradeAccountBlockList *
(*OpenPitPretradePreTradePolicyApplyExecutionReportFn)(
    const OpenPitPostTradeContext * ctx,
    const OpenPitExecutionReport * report,
    OpenPitPostTradeAdjustmentList * out_adjustments,
    OpenPitPostTradeAccountPnlList * out_account_pnls,
    void * user_data
);

/**
 * Callback used by a custom pre-trade policy to validate one account
 * adjustment.
 *
 * Contract:
 * - `ctx` is a read-only context valid only for the duration of the
 *   callback.
 * - `adjustment` points to a read-only adjustment view valid only for the
 *   duration of the callback.
 * - `adjustment` is passed as a borrowed view and is not copied before the
 *   callback runs.
 * - If the callback wants to keep any data from `adjustment`, it must copy
 *   that data before returning.
 * - `account_id` must follow the same source model as the rest of the
 *   runtime state (numeric-only or string-derived-only).
 * - `mutations` is a callback-scoped non-owning pointer that allows the
 *   callback to register commit/rollback mutations.
 * - The callback must not store or use `mutations` after return.
 * - `out_result` is a callback-scoped non-owning collector the callback may
 *   fill with account-outcome entries via
 *   `openpit_pretrade_account_adjustment_result_push_account_outcome` and
 *   account blocks via
 *   `openpit_pretrade_account_adjustment_result_push_account_block`. No
 *   `policy_group_id` is carried for outcome entries; the engine assigns the
 *   policy group. The callback must not store or use `out_result` after
 *   return.
 * - The reject and `out_result` channels are independent: the engine keeps
 *   the collector payload only when the callback accepts (returns a non-null
 *   empty list).
 * - Return a non-null empty list to accept the adjustment.
 * - Return a non-empty reject list to reject the adjustment.
 * - Return null only when the callback could not evaluate the adjustment.
 *   The engine converts it to a fatal `SystemUnavailable` reject.
 * - Return `openpit_pretrade_reject_list_get_accept_sentinel()` for an
 *   allocation-free accepted result. Other returned lists transfer ownership
 *   to the engine and must be created with
 *   `openpit_create_pretrade_reject_list`.
 * - `user_data` is passed through unchanged from policy creation.
 *
 * Parameter ordering convention: read-only inputs first (`ctx`, `account_id`,
 * `adjustment`), then callback-scoped collectors in the order (`mutations`,
 * `out_result`), then the trailing opaque `user_data`.
 */
typedef OpenPitPretradeRejectList *
(*OpenPitPretradePreTradePolicyApplyAccountAdjustmentFn)(
    const OpenPitAccountAdjustmentContext * ctx,
    OpenPitParamAccountId account_id,
    const OpenPitAccountAdjustment * adjustment,
    OpenPitMutations * mutations,
    OpenPitPretradeAccountAdjustmentResult * out_result,
    void * user_data
);

/**
 * Callback used by a custom pre-trade policy to retire one account.
 *
 * Contract:
 * - `account_id` identifies the account being retired.
 * - `mutations` is a callback-scoped non-owning pointer that allows the
 *   callback to register commit/rollback mutations. The callback must not
 *   store or use it after return.
 * - Return one of the values from
 *   `OpenPitPretradePreTradePolicyRetireAccountDecision`.
 * - An invalid return byte is handled as `EvaluationFailed`: retirement is
 *   refused and nothing is removed.
 * - The callback only verifies that its policy's account state is zero and
 *   not in use. On `Accept`, it registers every removal as a commit callback
 *   through `openpit_mutations_push` and removes nothing itself.
 * - The engine commits every registered removal only if every policy
 *   accepts. If any policy refuses, it runs every rollback and removes
 *   nothing. A callback that removes state directly breaks the guarantee
 *   that a refusal changes nothing.
 * - `user_data` is passed through unchanged from policy creation.
 * - The callback and the mutations it registers run under the engine's
 *   exclusive account-state lease and must not call back into state-changing
 *   engine operations.
 */
typedef uint8_t (*OpenPitPretradePreTradePolicyRetireAccountFn)(
    OpenPitParamAccountId account_id,
    OpenPitMutations * mutations,
    void * user_data
);

/**
 * Callback invoked when the last reference to a custom pre-trade policy is
 * released and the policy object is about to be destroyed.
 *
 * Contract:
 * - Called exactly once, on the thread that drops the last policy reference.
 * - After this callback returns, no further callbacks will be invoked for
 *   this policy instance.
 * - `user_data` is the same value that was passed at policy creation.
 * - The callback must release any resources associated with `user_data`.
 */
typedef void (*OpenPitPretradePreTradePolicyFreeUserDataFn)(
    void * user_data
);

/**
 * Callback invoked for either commit or rollback of a registered mutation.
 *
 * A finalizer has no right to fail: by the time it runs the decision is
 * already made and the state it finalizes was applied eagerly, so there is
 * nothing left to compensate and no caller left to answer.
 *
 * Returns `true` on success. On `false`, the callback may write a caller-owned
 * `OpenPitSharedString` to `out_error`; the engine consumes and destroys it
 * before returning across the ABI. A null error handle still means failure and
 * receives generic diagnostics.
 *
 * A reported failure never fails the void commit or rollback call that ran the
 * callback. It arms the engine kill switch instead, and a mutation registered
 * through this ABI is a custom-policy mutation whose state reach the engine
 * cannot bound, so EVERY account is blocked: policy `"Engine"`, code
 * `OPENPIT_PRETRADE_REJECT_CODE_SYSTEM_UNAVAILABLE`, reason `"mutation
 * finalizer failed"`. The owner of the reservation or the drop-copy operation
 * is not told directly; the next pre-trade call is rejected. An operator
 * clears the block with `openpit_engine_unblock_all_accounts`. A failure
 * reported while drop copy compensates a fatal evaluation reject additionally
 * surfaces `SystemUnavailable` rejects to that caller.
 */
typedef bool (*OpenPitMutationFn)(
    void * user_data,
    OpenPitOutError out_error
);

/**
 * Optional callback to release mutation user_data after execution.
 *
 * Called exactly once per `openpit_mutations_push`:
 * - after `commit_fn` when commit runs;
 * - after `rollback_fn` when rollback runs;
 * - or on drop if neither action ran.
 */
typedef void (*OpenPitMutationFreeFn)(
    void * user_data
);

/**
 * Resolves the reading account's group on demand.
 *
 * Writes the group id to `out_account_group_id` and returns `Found` when the
 * account belongs to a group, `NoGroup` when it has none, and `Failed` when
 * the group could not be determined. Invoked lazily by
 * `openpit_marketdata_service_get` - only when the resolution mode would
 * consult the group or default-group bucket and the per-account bucket has no
 * quote.
 *
 * Only `NoGroup` (0), `Found` (1), and `Failed` (2) are valid return values.
 * Returning any other byte is an error and is handled as `Failed`: the
 * enclosing read fails rather than falling through to a group bucket the
 * callback never named.
 *
 * The function pointer must not be null; see the contract on
 * `openpit_marketdata_service_get`.
 */
typedef uint8_t (*OpenPitMarketDataAccountGroupResolver)(
    void * user_data,
    OpenPitParamAccountGroupId * out_account_group_id
);

/**
 * Validates a decimal and returns a `Pnl` wrapper.
 *
 * Meaning: Profit and loss value; positive means profit, negative means loss.
 *
 * Success:
 * - returns `true` and writes a validated wrapper to `out`.
 *
 * Error:
 * - returns `false` when `out` is null or when the decimal does not satisfy
 *   the rules of this type;
 * - on error read `out_error` for the message.
 */
bool openpit_create_param_pnl(
    OpenPitParamDecimal value,
    OpenPitParamPnl * out,
    OpenPitOutParamError out_error
);

/**
 * Returns the decimal stored in `Pnl`.
 */
OpenPitParamDecimal openpit_param_pnl_get_decimal(
    OpenPitParamPnl value
);

/**
 * Validates a decimal and returns a `Price` wrapper.
 *
 * Meaning: Price per one instrument unit; may be negative in some derivative
 * markets.
 *
 * Success:
 * - returns `true` and writes a validated wrapper to `out`.
 *
 * Error:
 * - returns `false` when `out` is null or when the decimal does not satisfy
 *   the rules of this type;
 * - on error read `out_error` for the message.
 */
bool openpit_create_param_price(
    OpenPitParamDecimal value,
    OpenPitParamPrice * out,
    OpenPitOutParamError out_error
);

/**
 * Returns the decimal stored in `Price`.
 */
OpenPitParamDecimal openpit_param_price_get_decimal(
    OpenPitParamPrice value
);

/**
 * Validates a decimal and returns a `Quantity` wrapper.
 *
 * Meaning: Instrument quantity; non-negative amount in instrument units.
 *
 * Success:
 * - returns `true` and writes a validated wrapper to `out`.
 *
 * Error:
 * - returns `false` when `out` is null or when the decimal does not satisfy
 *   the rules of this type;
 * - on error read `out_error` for the message.
 */
bool openpit_create_param_quantity(
    OpenPitParamDecimal value,
    OpenPitParamQuantity * out,
    OpenPitOutParamError out_error
);

/**
 * Returns the decimal stored in `Quantity`.
 */
OpenPitParamDecimal openpit_param_quantity_get_decimal(
    OpenPitParamQuantity value
);

/**
 * Validates a decimal and returns a `Volume` wrapper.
 *
 * Meaning: Settlement notional volume; non-negative amount in settlement
 * units.
 *
 * Success:
 * - returns `true` and writes a validated wrapper to `out`.
 *
 * Error:
 * - returns `false` when `out` is null or when the decimal does not satisfy
 *   the rules of this type;
 * - on error read `out_error` for the message.
 */
bool openpit_create_param_volume(
    OpenPitParamDecimal value,
    OpenPitParamVolume * out,
    OpenPitOutParamError out_error
);

/**
 * Returns the decimal stored in `Volume`.
 */
OpenPitParamDecimal openpit_param_volume_get_decimal(
    OpenPitParamVolume value
);

/**
 * Validates a decimal and returns a `CashFlow` wrapper.
 *
 * Meaning: Cash flow contribution; positive is inflow, negative is outflow.
 *
 * Success:
 * - returns `true` and writes a validated wrapper to `out`.
 *
 * Error:
 * - returns `false` when `out` is null or when the decimal does not satisfy
 *   the rules of this type;
 * - on error read `out_error` for the message.
 */
bool openpit_create_param_cash_flow(
    OpenPitParamDecimal value,
    OpenPitParamCashFlow * out,
    OpenPitOutParamError out_error
);

/**
 * Returns the decimal stored in `CashFlow`.
 */
OpenPitParamDecimal openpit_param_cash_flow_get_decimal(
    OpenPitParamCashFlow value
);

/**
 * Validates a decimal and returns a `PositionSize` wrapper.
 *
 * Meaning: Signed position size; long is positive, short is negative.
 *
 * Success:
 * - returns `true` and writes a validated wrapper to `out`.
 *
 * Error:
 * - returns `false` when `out` is null or when the decimal does not satisfy
 *   the rules of this type;
 * - on error read `out_error` for the message.
 */
bool openpit_create_param_position_size(
    OpenPitParamDecimal value,
    OpenPitParamPositionSize * out,
    OpenPitOutParamError out_error
);

/**
 * Returns the decimal stored in `PositionSize`.
 */
OpenPitParamDecimal openpit_param_position_size_get_decimal(
    OpenPitParamPositionSize value
);

/**
 * Validates a decimal and returns a `Fee` wrapper.
 *
 * Meaning: Fee amount; can be negative for rebates or reconciliation
 * adjustments.
 *
 * Success:
 * - returns `true` and writes a validated wrapper to `out`.
 *
 * Error:
 * - returns `false` when `out` is null or when the decimal does not satisfy
 *   the rules of this type;
 * - on error read `out_error` for the message.
 */
bool openpit_create_param_fee(
    OpenPitParamDecimal value,
    OpenPitParamFee * out,
    OpenPitOutParamError out_error
);

/**
 * Returns the decimal stored in `Fee`.
 */
OpenPitParamDecimal openpit_param_fee_get_decimal(
    OpenPitParamFee value
);

/**
 * Validates a decimal and returns a `Notional` wrapper.
 *
 * Meaning: Monetary position exposure for margin and risk calculation; always
 * non-negative.
 *
 * Success:
 * - returns `true` and writes a validated wrapper to `out`.
 *
 * Error:
 * - returns `false` when `out` is null or when the decimal does not satisfy
 *   the rules of this type;
 * - on error read `out_error` for the message.
 */
bool openpit_create_param_notional(
    OpenPitParamDecimal value,
    OpenPitParamNotional * out,
    OpenPitOutParamError out_error
);

/**
 * Returns the decimal stored in `Notional`.
 */
OpenPitParamDecimal openpit_param_notional_get_decimal(
    OpenPitParamNotional value
);

bool openpit_create_param_pnl_from_string(
    OpenPitStringView value,
    OpenPitParamPnl * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_pnl_from_f64(
    double value,
    OpenPitParamPnl * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_pnl_from_int64(
    int64_t value,
    OpenPitParamPnl * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_pnl_from_uint64(
    uint64_t value,
    OpenPitParamPnl * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_pnl_from_string_rounded(
    OpenPitStringView value,
    uint32_t scale,
    OpenPitParamRoundingStrategy rounding,
    OpenPitParamPnl * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_pnl_from_f64_rounded(
    double value,
    uint32_t scale,
    OpenPitParamRoundingStrategy rounding,
    OpenPitParamPnl * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_pnl_from_decimal_rounded(
    OpenPitParamDecimal value,
    uint32_t scale,
    OpenPitParamRoundingStrategy rounding,
    OpenPitParamPnl * out,
    OpenPitOutParamError out_error
);

bool openpit_param_pnl_to_f64(
    OpenPitParamPnl value,
    double * out,
    OpenPitOutParamError out_error
);

bool openpit_param_pnl_is_zero(
    OpenPitParamPnl value,
    bool * out,
    OpenPitOutParamError out_error
);

bool openpit_param_pnl_compare(
    OpenPitParamPnl lhs,
    OpenPitParamPnl rhs,
    int8_t * out,
    OpenPitOutParamError out_error
);

OpenPitSharedString * openpit_param_pnl_to_string(
    OpenPitParamPnl value,
    OpenPitOutParamError out_error
);

bool openpit_param_pnl_checked_add(
    OpenPitParamPnl lhs,
    OpenPitParamPnl rhs,
    OpenPitParamPnl * out,
    OpenPitOutParamError out_error
);

bool openpit_param_pnl_checked_sub(
    OpenPitParamPnl lhs,
    OpenPitParamPnl rhs,
    OpenPitParamPnl * out,
    OpenPitOutParamError out_error
);

bool openpit_param_pnl_checked_mul_i64(
    OpenPitParamPnl value,
    int64_t multiplier,
    OpenPitParamPnl * out,
    OpenPitOutParamError out_error
);

bool openpit_param_pnl_checked_mul_u64(
    OpenPitParamPnl value,
    uint64_t multiplier,
    OpenPitParamPnl * out,
    OpenPitOutParamError out_error
);

bool openpit_param_pnl_checked_mul_f64(
    OpenPitParamPnl value,
    double multiplier,
    OpenPitParamPnl * out,
    OpenPitOutParamError out_error
);

bool openpit_param_pnl_checked_div_i64(
    OpenPitParamPnl value,
    int64_t divisor,
    OpenPitParamPnl * out,
    OpenPitOutParamError out_error
);

bool openpit_param_pnl_checked_div_u64(
    OpenPitParamPnl value,
    uint64_t divisor,
    OpenPitParamPnl * out,
    OpenPitOutParamError out_error
);

bool openpit_param_pnl_checked_div_f64(
    OpenPitParamPnl value,
    double divisor,
    OpenPitParamPnl * out,
    OpenPitOutParamError out_error
);

bool openpit_param_pnl_checked_rem_i64(
    OpenPitParamPnl value,
    int64_t divisor,
    OpenPitParamPnl * out,
    OpenPitOutParamError out_error
);

bool openpit_param_pnl_checked_rem_u64(
    OpenPitParamPnl value,
    uint64_t divisor,
    OpenPitParamPnl * out,
    OpenPitOutParamError out_error
);

bool openpit_param_pnl_checked_rem_f64(
    OpenPitParamPnl value,
    double divisor,
    OpenPitParamPnl * out,
    OpenPitOutParamError out_error
);

bool openpit_param_pnl_checked_neg(
    OpenPitParamPnl value,
    OpenPitParamPnl * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_price_from_string(
    OpenPitStringView value,
    OpenPitParamPrice * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_price_from_f64(
    double value,
    OpenPitParamPrice * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_price_from_int64(
    int64_t value,
    OpenPitParamPrice * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_price_from_uint64(
    uint64_t value,
    OpenPitParamPrice * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_price_from_string_rounded(
    OpenPitStringView value,
    uint32_t scale,
    OpenPitParamRoundingStrategy rounding,
    OpenPitParamPrice * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_price_from_f64_rounded(
    double value,
    uint32_t scale,
    OpenPitParamRoundingStrategy rounding,
    OpenPitParamPrice * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_price_from_decimal_rounded(
    OpenPitParamDecimal value,
    uint32_t scale,
    OpenPitParamRoundingStrategy rounding,
    OpenPitParamPrice * out,
    OpenPitOutParamError out_error
);

bool openpit_param_price_to_f64(
    OpenPitParamPrice value,
    double * out,
    OpenPitOutParamError out_error
);

bool openpit_param_price_is_zero(
    OpenPitParamPrice value,
    bool * out,
    OpenPitOutParamError out_error
);

bool openpit_param_price_compare(
    OpenPitParamPrice lhs,
    OpenPitParamPrice rhs,
    int8_t * out,
    OpenPitOutParamError out_error
);

OpenPitSharedString * openpit_param_price_to_string(
    OpenPitParamPrice value,
    OpenPitOutParamError out_error
);

bool openpit_param_price_checked_add(
    OpenPitParamPrice lhs,
    OpenPitParamPrice rhs,
    OpenPitParamPrice * out,
    OpenPitOutParamError out_error
);

bool openpit_param_price_checked_sub(
    OpenPitParamPrice lhs,
    OpenPitParamPrice rhs,
    OpenPitParamPrice * out,
    OpenPitOutParamError out_error
);

bool openpit_param_price_checked_mul_i64(
    OpenPitParamPrice value,
    int64_t multiplier,
    OpenPitParamPrice * out,
    OpenPitOutParamError out_error
);

bool openpit_param_price_checked_mul_u64(
    OpenPitParamPrice value,
    uint64_t multiplier,
    OpenPitParamPrice * out,
    OpenPitOutParamError out_error
);

bool openpit_param_price_checked_mul_f64(
    OpenPitParamPrice value,
    double multiplier,
    OpenPitParamPrice * out,
    OpenPitOutParamError out_error
);

bool openpit_param_price_checked_div_i64(
    OpenPitParamPrice value,
    int64_t divisor,
    OpenPitParamPrice * out,
    OpenPitOutParamError out_error
);

bool openpit_param_price_checked_div_u64(
    OpenPitParamPrice value,
    uint64_t divisor,
    OpenPitParamPrice * out,
    OpenPitOutParamError out_error
);

bool openpit_param_price_checked_div_f64(
    OpenPitParamPrice value,
    double divisor,
    OpenPitParamPrice * out,
    OpenPitOutParamError out_error
);

bool openpit_param_price_checked_rem_i64(
    OpenPitParamPrice value,
    int64_t divisor,
    OpenPitParamPrice * out,
    OpenPitOutParamError out_error
);

bool openpit_param_price_checked_rem_u64(
    OpenPitParamPrice value,
    uint64_t divisor,
    OpenPitParamPrice * out,
    OpenPitOutParamError out_error
);

bool openpit_param_price_checked_rem_f64(
    OpenPitParamPrice value,
    double divisor,
    OpenPitParamPrice * out,
    OpenPitOutParamError out_error
);

bool openpit_param_price_checked_neg(
    OpenPitParamPrice value,
    OpenPitParamPrice * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_quantity_from_string(
    OpenPitStringView value,
    OpenPitParamQuantity * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_quantity_from_f64(
    double value,
    OpenPitParamQuantity * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_quantity_from_int64(
    int64_t value,
    OpenPitParamQuantity * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_quantity_from_uint64(
    uint64_t value,
    OpenPitParamQuantity * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_quantity_from_string_rounded(
    OpenPitStringView value,
    uint32_t scale,
    OpenPitParamRoundingStrategy rounding,
    OpenPitParamQuantity * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_quantity_from_f64_rounded(
    double value,
    uint32_t scale,
    OpenPitParamRoundingStrategy rounding,
    OpenPitParamQuantity * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_quantity_from_decimal_rounded(
    OpenPitParamDecimal value,
    uint32_t scale,
    OpenPitParamRoundingStrategy rounding,
    OpenPitParamQuantity * out,
    OpenPitOutParamError out_error
);

bool openpit_param_quantity_to_f64(
    OpenPitParamQuantity value,
    double * out,
    OpenPitOutParamError out_error
);

bool openpit_param_quantity_is_zero(
    OpenPitParamQuantity value,
    bool * out,
    OpenPitOutParamError out_error
);

bool openpit_param_quantity_compare(
    OpenPitParamQuantity lhs,
    OpenPitParamQuantity rhs,
    int8_t * out,
    OpenPitOutParamError out_error
);

OpenPitSharedString * openpit_param_quantity_to_string(
    OpenPitParamQuantity value,
    OpenPitOutParamError out_error
);

bool openpit_param_quantity_checked_add(
    OpenPitParamQuantity lhs,
    OpenPitParamQuantity rhs,
    OpenPitParamQuantity * out,
    OpenPitOutParamError out_error
);

bool openpit_param_quantity_checked_sub(
    OpenPitParamQuantity lhs,
    OpenPitParamQuantity rhs,
    OpenPitParamQuantity * out,
    OpenPitOutParamError out_error
);

bool openpit_param_quantity_checked_mul_i64(
    OpenPitParamQuantity value,
    int64_t multiplier,
    OpenPitParamQuantity * out,
    OpenPitOutParamError out_error
);

bool openpit_param_quantity_checked_mul_u64(
    OpenPitParamQuantity value,
    uint64_t multiplier,
    OpenPitParamQuantity * out,
    OpenPitOutParamError out_error
);

bool openpit_param_quantity_checked_mul_f64(
    OpenPitParamQuantity value,
    double multiplier,
    OpenPitParamQuantity * out,
    OpenPitOutParamError out_error
);

bool openpit_param_quantity_checked_div_i64(
    OpenPitParamQuantity value,
    int64_t divisor,
    OpenPitParamQuantity * out,
    OpenPitOutParamError out_error
);

bool openpit_param_quantity_checked_div_u64(
    OpenPitParamQuantity value,
    uint64_t divisor,
    OpenPitParamQuantity * out,
    OpenPitOutParamError out_error
);

bool openpit_param_quantity_checked_div_f64(
    OpenPitParamQuantity value,
    double divisor,
    OpenPitParamQuantity * out,
    OpenPitOutParamError out_error
);

bool openpit_param_quantity_checked_rem_i64(
    OpenPitParamQuantity value,
    int64_t divisor,
    OpenPitParamQuantity * out,
    OpenPitOutParamError out_error
);

bool openpit_param_quantity_checked_rem_u64(
    OpenPitParamQuantity value,
    uint64_t divisor,
    OpenPitParamQuantity * out,
    OpenPitOutParamError out_error
);

bool openpit_param_quantity_checked_rem_f64(
    OpenPitParamQuantity value,
    double divisor,
    OpenPitParamQuantity * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_volume_from_string(
    OpenPitStringView value,
    OpenPitParamVolume * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_volume_from_f64(
    double value,
    OpenPitParamVolume * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_volume_from_int64(
    int64_t value,
    OpenPitParamVolume * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_volume_from_uint64(
    uint64_t value,
    OpenPitParamVolume * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_volume_from_string_rounded(
    OpenPitStringView value,
    uint32_t scale,
    OpenPitParamRoundingStrategy rounding,
    OpenPitParamVolume * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_volume_from_f64_rounded(
    double value,
    uint32_t scale,
    OpenPitParamRoundingStrategy rounding,
    OpenPitParamVolume * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_volume_from_decimal_rounded(
    OpenPitParamDecimal value,
    uint32_t scale,
    OpenPitParamRoundingStrategy rounding,
    OpenPitParamVolume * out,
    OpenPitOutParamError out_error
);

bool openpit_param_volume_to_f64(
    OpenPitParamVolume value,
    double * out,
    OpenPitOutParamError out_error
);

bool openpit_param_volume_is_zero(
    OpenPitParamVolume value,
    bool * out,
    OpenPitOutParamError out_error
);

bool openpit_param_volume_compare(
    OpenPitParamVolume lhs,
    OpenPitParamVolume rhs,
    int8_t * out,
    OpenPitOutParamError out_error
);

OpenPitSharedString * openpit_param_volume_to_string(
    OpenPitParamVolume value,
    OpenPitOutParamError out_error
);

bool openpit_param_volume_checked_add(
    OpenPitParamVolume lhs,
    OpenPitParamVolume rhs,
    OpenPitParamVolume * out,
    OpenPitOutParamError out_error
);

bool openpit_param_volume_checked_sub(
    OpenPitParamVolume lhs,
    OpenPitParamVolume rhs,
    OpenPitParamVolume * out,
    OpenPitOutParamError out_error
);

bool openpit_param_volume_checked_mul_i64(
    OpenPitParamVolume value,
    int64_t multiplier,
    OpenPitParamVolume * out,
    OpenPitOutParamError out_error
);

bool openpit_param_volume_checked_mul_u64(
    OpenPitParamVolume value,
    uint64_t multiplier,
    OpenPitParamVolume * out,
    OpenPitOutParamError out_error
);

bool openpit_param_volume_checked_mul_f64(
    OpenPitParamVolume value,
    double multiplier,
    OpenPitParamVolume * out,
    OpenPitOutParamError out_error
);

bool openpit_param_volume_checked_div_i64(
    OpenPitParamVolume value,
    int64_t divisor,
    OpenPitParamVolume * out,
    OpenPitOutParamError out_error
);

bool openpit_param_volume_checked_div_u64(
    OpenPitParamVolume value,
    uint64_t divisor,
    OpenPitParamVolume * out,
    OpenPitOutParamError out_error
);

bool openpit_param_volume_checked_div_f64(
    OpenPitParamVolume value,
    double divisor,
    OpenPitParamVolume * out,
    OpenPitOutParamError out_error
);

bool openpit_param_volume_checked_rem_i64(
    OpenPitParamVolume value,
    int64_t divisor,
    OpenPitParamVolume * out,
    OpenPitOutParamError out_error
);

bool openpit_param_volume_checked_rem_u64(
    OpenPitParamVolume value,
    uint64_t divisor,
    OpenPitParamVolume * out,
    OpenPitOutParamError out_error
);

bool openpit_param_volume_checked_rem_f64(
    OpenPitParamVolume value,
    double divisor,
    OpenPitParamVolume * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_cash_flow_from_string(
    OpenPitStringView value,
    OpenPitParamCashFlow * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_cash_flow_from_f64(
    double value,
    OpenPitParamCashFlow * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_cash_flow_from_int64(
    int64_t value,
    OpenPitParamCashFlow * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_cash_flow_from_uint64(
    uint64_t value,
    OpenPitParamCashFlow * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_cash_flow_from_string_rounded(
    OpenPitStringView value,
    uint32_t scale,
    OpenPitParamRoundingStrategy rounding,
    OpenPitParamCashFlow * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_cash_flow_from_f64_rounded(
    double value,
    uint32_t scale,
    OpenPitParamRoundingStrategy rounding,
    OpenPitParamCashFlow * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_cash_flow_from_decimal_rounded(
    OpenPitParamDecimal value,
    uint32_t scale,
    OpenPitParamRoundingStrategy rounding,
    OpenPitParamCashFlow * out,
    OpenPitOutParamError out_error
);

bool openpit_param_cash_flow_to_f64(
    OpenPitParamCashFlow value,
    double * out,
    OpenPitOutParamError out_error
);

bool openpit_param_cash_flow_is_zero(
    OpenPitParamCashFlow value,
    bool * out,
    OpenPitOutParamError out_error
);

bool openpit_param_cash_flow_compare(
    OpenPitParamCashFlow lhs,
    OpenPitParamCashFlow rhs,
    int8_t * out,
    OpenPitOutParamError out_error
);

OpenPitSharedString * openpit_param_cash_flow_to_string(
    OpenPitParamCashFlow value,
    OpenPitOutParamError out_error
);

bool openpit_param_cash_flow_checked_add(
    OpenPitParamCashFlow lhs,
    OpenPitParamCashFlow rhs,
    OpenPitParamCashFlow * out,
    OpenPitOutParamError out_error
);

bool openpit_param_cash_flow_checked_sub(
    OpenPitParamCashFlow lhs,
    OpenPitParamCashFlow rhs,
    OpenPitParamCashFlow * out,
    OpenPitOutParamError out_error
);

bool openpit_param_cash_flow_checked_mul_i64(
    OpenPitParamCashFlow value,
    int64_t multiplier,
    OpenPitParamCashFlow * out,
    OpenPitOutParamError out_error
);

bool openpit_param_cash_flow_checked_mul_u64(
    OpenPitParamCashFlow value,
    uint64_t multiplier,
    OpenPitParamCashFlow * out,
    OpenPitOutParamError out_error
);

bool openpit_param_cash_flow_checked_mul_f64(
    OpenPitParamCashFlow value,
    double multiplier,
    OpenPitParamCashFlow * out,
    OpenPitOutParamError out_error
);

bool openpit_param_cash_flow_checked_div_i64(
    OpenPitParamCashFlow value,
    int64_t divisor,
    OpenPitParamCashFlow * out,
    OpenPitOutParamError out_error
);

bool openpit_param_cash_flow_checked_div_u64(
    OpenPitParamCashFlow value,
    uint64_t divisor,
    OpenPitParamCashFlow * out,
    OpenPitOutParamError out_error
);

bool openpit_param_cash_flow_checked_div_f64(
    OpenPitParamCashFlow value,
    double divisor,
    OpenPitParamCashFlow * out,
    OpenPitOutParamError out_error
);

bool openpit_param_cash_flow_checked_rem_i64(
    OpenPitParamCashFlow value,
    int64_t divisor,
    OpenPitParamCashFlow * out,
    OpenPitOutParamError out_error
);

bool openpit_param_cash_flow_checked_rem_u64(
    OpenPitParamCashFlow value,
    uint64_t divisor,
    OpenPitParamCashFlow * out,
    OpenPitOutParamError out_error
);

bool openpit_param_cash_flow_checked_rem_f64(
    OpenPitParamCashFlow value,
    double divisor,
    OpenPitParamCashFlow * out,
    OpenPitOutParamError out_error
);

bool openpit_param_cash_flow_checked_neg(
    OpenPitParamCashFlow value,
    OpenPitParamCashFlow * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_position_size_from_string(
    OpenPitStringView value,
    OpenPitParamPositionSize * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_position_size_from_f64(
    double value,
    OpenPitParamPositionSize * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_position_size_from_int64(
    int64_t value,
    OpenPitParamPositionSize * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_position_size_from_uint64(
    uint64_t value,
    OpenPitParamPositionSize * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_position_size_from_string_rounded(
    OpenPitStringView value,
    uint32_t scale,
    OpenPitParamRoundingStrategy rounding,
    OpenPitParamPositionSize * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_position_size_from_f64_rounded(
    double value,
    uint32_t scale,
    OpenPitParamRoundingStrategy rounding,
    OpenPitParamPositionSize * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_position_size_from_decimal_rounded(
    OpenPitParamDecimal value,
    uint32_t scale,
    OpenPitParamRoundingStrategy rounding,
    OpenPitParamPositionSize * out,
    OpenPitOutParamError out_error
);

bool openpit_param_position_size_to_f64(
    OpenPitParamPositionSize value,
    double * out,
    OpenPitOutParamError out_error
);

bool openpit_param_position_size_is_zero(
    OpenPitParamPositionSize value,
    bool * out,
    OpenPitOutParamError out_error
);

bool openpit_param_position_size_compare(
    OpenPitParamPositionSize lhs,
    OpenPitParamPositionSize rhs,
    int8_t * out,
    OpenPitOutParamError out_error
);

OpenPitSharedString * openpit_param_position_size_to_string(
    OpenPitParamPositionSize value,
    OpenPitOutParamError out_error
);

bool openpit_param_position_size_checked_add(
    OpenPitParamPositionSize lhs,
    OpenPitParamPositionSize rhs,
    OpenPitParamPositionSize * out,
    OpenPitOutParamError out_error
);

bool openpit_param_position_size_checked_sub(
    OpenPitParamPositionSize lhs,
    OpenPitParamPositionSize rhs,
    OpenPitParamPositionSize * out,
    OpenPitOutParamError out_error
);

bool openpit_param_position_size_checked_mul_i64(
    OpenPitParamPositionSize value,
    int64_t multiplier,
    OpenPitParamPositionSize * out,
    OpenPitOutParamError out_error
);

bool openpit_param_position_size_checked_mul_u64(
    OpenPitParamPositionSize value,
    uint64_t multiplier,
    OpenPitParamPositionSize * out,
    OpenPitOutParamError out_error
);

bool openpit_param_position_size_checked_mul_f64(
    OpenPitParamPositionSize value,
    double multiplier,
    OpenPitParamPositionSize * out,
    OpenPitOutParamError out_error
);

bool openpit_param_position_size_checked_div_i64(
    OpenPitParamPositionSize value,
    int64_t divisor,
    OpenPitParamPositionSize * out,
    OpenPitOutParamError out_error
);

bool openpit_param_position_size_checked_div_u64(
    OpenPitParamPositionSize value,
    uint64_t divisor,
    OpenPitParamPositionSize * out,
    OpenPitOutParamError out_error
);

bool openpit_param_position_size_checked_div_f64(
    OpenPitParamPositionSize value,
    double divisor,
    OpenPitParamPositionSize * out,
    OpenPitOutParamError out_error
);

bool openpit_param_position_size_checked_rem_i64(
    OpenPitParamPositionSize value,
    int64_t divisor,
    OpenPitParamPositionSize * out,
    OpenPitOutParamError out_error
);

bool openpit_param_position_size_checked_rem_u64(
    OpenPitParamPositionSize value,
    uint64_t divisor,
    OpenPitParamPositionSize * out,
    OpenPitOutParamError out_error
);

bool openpit_param_position_size_checked_rem_f64(
    OpenPitParamPositionSize value,
    double divisor,
    OpenPitParamPositionSize * out,
    OpenPitOutParamError out_error
);

bool openpit_param_position_size_checked_neg(
    OpenPitParamPositionSize value,
    OpenPitParamPositionSize * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_fee_from_string(
    OpenPitStringView value,
    OpenPitParamFee * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_fee_from_f64(
    double value,
    OpenPitParamFee * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_fee_from_int64(
    int64_t value,
    OpenPitParamFee * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_fee_from_uint64(
    uint64_t value,
    OpenPitParamFee * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_fee_from_string_rounded(
    OpenPitStringView value,
    uint32_t scale,
    OpenPitParamRoundingStrategy rounding,
    OpenPitParamFee * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_fee_from_f64_rounded(
    double value,
    uint32_t scale,
    OpenPitParamRoundingStrategy rounding,
    OpenPitParamFee * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_fee_from_decimal_rounded(
    OpenPitParamDecimal value,
    uint32_t scale,
    OpenPitParamRoundingStrategy rounding,
    OpenPitParamFee * out,
    OpenPitOutParamError out_error
);

bool openpit_param_fee_to_f64(
    OpenPitParamFee value,
    double * out,
    OpenPitOutParamError out_error
);

bool openpit_param_fee_is_zero(
    OpenPitParamFee value,
    bool * out,
    OpenPitOutParamError out_error
);

bool openpit_param_fee_compare(
    OpenPitParamFee lhs,
    OpenPitParamFee rhs,
    int8_t * out,
    OpenPitOutParamError out_error
);

OpenPitSharedString * openpit_param_fee_to_string(
    OpenPitParamFee value,
    OpenPitOutParamError out_error
);

bool openpit_param_fee_checked_add(
    OpenPitParamFee lhs,
    OpenPitParamFee rhs,
    OpenPitParamFee * out,
    OpenPitOutParamError out_error
);

bool openpit_param_fee_checked_sub(
    OpenPitParamFee lhs,
    OpenPitParamFee rhs,
    OpenPitParamFee * out,
    OpenPitOutParamError out_error
);

bool openpit_param_fee_checked_mul_i64(
    OpenPitParamFee value,
    int64_t multiplier,
    OpenPitParamFee * out,
    OpenPitOutParamError out_error
);

bool openpit_param_fee_checked_mul_u64(
    OpenPitParamFee value,
    uint64_t multiplier,
    OpenPitParamFee * out,
    OpenPitOutParamError out_error
);

bool openpit_param_fee_checked_mul_f64(
    OpenPitParamFee value,
    double multiplier,
    OpenPitParamFee * out,
    OpenPitOutParamError out_error
);

bool openpit_param_fee_checked_div_i64(
    OpenPitParamFee value,
    int64_t divisor,
    OpenPitParamFee * out,
    OpenPitOutParamError out_error
);

bool openpit_param_fee_checked_div_u64(
    OpenPitParamFee value,
    uint64_t divisor,
    OpenPitParamFee * out,
    OpenPitOutParamError out_error
);

bool openpit_param_fee_checked_div_f64(
    OpenPitParamFee value,
    double divisor,
    OpenPitParamFee * out,
    OpenPitOutParamError out_error
);

bool openpit_param_fee_checked_rem_i64(
    OpenPitParamFee value,
    int64_t divisor,
    OpenPitParamFee * out,
    OpenPitOutParamError out_error
);

bool openpit_param_fee_checked_rem_u64(
    OpenPitParamFee value,
    uint64_t divisor,
    OpenPitParamFee * out,
    OpenPitOutParamError out_error
);

bool openpit_param_fee_checked_rem_f64(
    OpenPitParamFee value,
    double divisor,
    OpenPitParamFee * out,
    OpenPitOutParamError out_error
);

bool openpit_param_fee_checked_neg(
    OpenPitParamFee value,
    OpenPitParamFee * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_notional_from_string(
    OpenPitStringView value,
    OpenPitParamNotional * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_notional_from_f64(
    double value,
    OpenPitParamNotional * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_notional_from_int64(
    int64_t value,
    OpenPitParamNotional * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_notional_from_uint64(
    uint64_t value,
    OpenPitParamNotional * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_notional_from_string_rounded(
    OpenPitStringView value,
    uint32_t scale,
    OpenPitParamRoundingStrategy rounding,
    OpenPitParamNotional * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_notional_from_f64_rounded(
    double value,
    uint32_t scale,
    OpenPitParamRoundingStrategy rounding,
    OpenPitParamNotional * out,
    OpenPitOutParamError out_error
);

bool openpit_create_param_notional_from_decimal_rounded(
    OpenPitParamDecimal value,
    uint32_t scale,
    OpenPitParamRoundingStrategy rounding,
    OpenPitParamNotional * out,
    OpenPitOutParamError out_error
);

bool openpit_param_notional_to_f64(
    OpenPitParamNotional value,
    double * out,
    OpenPitOutParamError out_error
);

bool openpit_param_notional_is_zero(
    OpenPitParamNotional value,
    bool * out,
    OpenPitOutParamError out_error
);

bool openpit_param_notional_compare(
    OpenPitParamNotional lhs,
    OpenPitParamNotional rhs,
    int8_t * out,
    OpenPitOutParamError out_error
);

OpenPitSharedString * openpit_param_notional_to_string(
    OpenPitParamNotional value,
    OpenPitOutParamError out_error
);

bool openpit_param_notional_checked_add(
    OpenPitParamNotional lhs,
    OpenPitParamNotional rhs,
    OpenPitParamNotional * out,
    OpenPitOutParamError out_error
);

bool openpit_param_notional_checked_sub(
    OpenPitParamNotional lhs,
    OpenPitParamNotional rhs,
    OpenPitParamNotional * out,
    OpenPitOutParamError out_error
);

bool openpit_param_notional_checked_mul_i64(
    OpenPitParamNotional value,
    int64_t multiplier,
    OpenPitParamNotional * out,
    OpenPitOutParamError out_error
);

bool openpit_param_notional_checked_mul_u64(
    OpenPitParamNotional value,
    uint64_t multiplier,
    OpenPitParamNotional * out,
    OpenPitOutParamError out_error
);

bool openpit_param_notional_checked_mul_f64(
    OpenPitParamNotional value,
    double multiplier,
    OpenPitParamNotional * out,
    OpenPitOutParamError out_error
);

bool openpit_param_notional_checked_div_i64(
    OpenPitParamNotional value,
    int64_t divisor,
    OpenPitParamNotional * out,
    OpenPitOutParamError out_error
);

bool openpit_param_notional_checked_div_u64(
    OpenPitParamNotional value,
    uint64_t divisor,
    OpenPitParamNotional * out,
    OpenPitOutParamError out_error
);

bool openpit_param_notional_checked_div_f64(
    OpenPitParamNotional value,
    double divisor,
    OpenPitParamNotional * out,
    OpenPitOutParamError out_error
);

bool openpit_param_notional_checked_rem_i64(
    OpenPitParamNotional value,
    int64_t divisor,
    OpenPitParamNotional * out,
    OpenPitOutParamError out_error
);

bool openpit_param_notional_checked_rem_u64(
    OpenPitParamNotional value,
    uint64_t divisor,
    OpenPitParamNotional * out,
    OpenPitOutParamError out_error
);

bool openpit_param_notional_checked_rem_f64(
    OpenPitParamNotional value,
    double divisor,
    OpenPitParamNotional * out,
    OpenPitOutParamError out_error
);

bool openpit_param_leverage_calculate_margin_required(
    OpenPitParamLeverage leverage,
    OpenPitParamNotional notional,
    OpenPitParamNotional * out,
    OpenPitOutParamError out_error
);

bool openpit_param_price_calculate_volume(
    OpenPitParamPrice price,
    OpenPitParamQuantity quantity,
    OpenPitParamVolume * out,
    OpenPitOutParamError out_error
);

bool openpit_param_price_calculate_position_size(
    OpenPitParamPrice price,
    OpenPitParamQuantity quantity,
    OpenPitParamPositionSize * out,
    OpenPitOutParamError out_error
);

bool openpit_param_quantity_calculate_volume(
    OpenPitParamQuantity quantity,
    OpenPitParamPrice price,
    OpenPitParamVolume * out,
    OpenPitOutParamError out_error
);

/**
 * Calculates quantity from volume and an explicit price.
 *
 * A zero price produces zero quantity. Any other price, including a negative
 * one, produces `volume / abs(price)`.
 */
bool openpit_param_volume_calculate_quantity(
    OpenPitParamVolume volume,
    OpenPitParamPrice price,
    OpenPitParamQuantity * out,
    OpenPitOutParamError out_error
);

bool openpit_param_pnl_to_cash_flow(
    OpenPitParamPnl value,
    OpenPitParamCashFlow * out,
    OpenPitOutParamError out_error
);

bool openpit_param_pnl_to_position_size(
    OpenPitParamPnl value,
    OpenPitParamPositionSize * out,
    OpenPitOutParamError out_error
);

bool openpit_param_quantity_to_position_size(
    OpenPitParamQuantity value,
    OpenPitParamPositionSize * out,
    OpenPitOutParamError out_error
);

bool openpit_param_volume_to_position_size(
    OpenPitParamVolume value,
    OpenPitParamPositionSize * out,
    OpenPitOutParamError out_error
);

bool openpit_param_pnl_from_fee(
    OpenPitParamFee fee,
    OpenPitParamPnl * out,
    OpenPitOutParamError out_error
);

bool openpit_param_cash_flow_from_pnl(
    OpenPitParamPnl pnl,
    OpenPitParamCashFlow * out,
    OpenPitOutParamError out_error
);

bool openpit_param_cash_flow_from_fee(
    OpenPitParamFee fee,
    OpenPitParamCashFlow * out,
    OpenPitOutParamError out_error
);

bool openpit_param_cash_flow_from_volume_inflow(
    OpenPitParamVolume volume,
    OpenPitParamCashFlow * out,
    OpenPitOutParamError out_error
);

bool openpit_param_cash_flow_from_volume_outflow(
    OpenPitParamVolume volume,
    OpenPitParamCashFlow * out,
    OpenPitOutParamError out_error
);

bool openpit_param_fee_to_pnl(
    OpenPitParamFee fee,
    OpenPitParamPnl * out,
    OpenPitOutParamError out_error
);

bool openpit_param_fee_to_position_size(
    OpenPitParamFee fee,
    OpenPitParamPositionSize * out,
    OpenPitOutParamError out_error
);

bool openpit_param_fee_to_cash_flow(
    OpenPitParamFee fee,
    OpenPitParamCashFlow * out,
    OpenPitOutParamError out_error
);

bool openpit_param_volume_to_cash_flow_inflow(
    OpenPitParamVolume volume,
    OpenPitParamCashFlow * out,
    OpenPitOutParamError out_error
);

bool openpit_param_volume_to_cash_flow_outflow(
    OpenPitParamVolume volume,
    OpenPitParamCashFlow * out,
    OpenPitOutParamError out_error
);

bool openpit_param_position_size_from_pnl(
    OpenPitParamPnl pnl,
    OpenPitParamPositionSize * out,
    OpenPitOutParamError out_error
);

bool openpit_param_position_size_from_fee(
    OpenPitParamFee fee,
    OpenPitParamPositionSize * out,
    OpenPitOutParamError out_error
);

bool openpit_param_position_size_from_quantity_and_side(
    OpenPitParamQuantity quantity,
    OpenPitParamSide side,
    OpenPitParamPositionSize * out,
    OpenPitOutParamError out_error
);

bool openpit_param_position_size_to_open_quantity(
    OpenPitParamPositionSize value,
    OpenPitParamQuantity * out_quantity,
    OpenPitParamSide * out_side,
    OpenPitOutParamError out_error
);

bool openpit_param_position_size_to_close_quantity(
    OpenPitParamPositionSize value,
    OpenPitParamQuantity * out_quantity,
    OpenPitParamSide * out_side,
    OpenPitOutParamError out_error
);

bool openpit_param_position_size_checked_add_quantity(
    OpenPitParamPositionSize value,
    OpenPitParamQuantity quantity,
    OpenPitParamSide side,
    OpenPitParamPositionSize * out,
    OpenPitOutParamError out_error
);

bool openpit_param_price_calculate_notional(
    OpenPitParamPrice price,
    OpenPitParamQuantity quantity,
    OpenPitParamNotional * out,
    OpenPitOutParamError out_error
);

bool openpit_param_quantity_calculate_notional(
    OpenPitParamQuantity quantity,
    OpenPitParamPrice price,
    OpenPitParamNotional * out,
    OpenPitOutParamError out_error
);

bool openpit_param_notional_from_volume(
    OpenPitParamVolume volume,
    OpenPitParamNotional * out,
    OpenPitOutParamError out_error
);

bool openpit_param_notional_to_volume(
    OpenPitParamNotional notional,
    OpenPitParamVolume * out,
    OpenPitOutParamError out_error
);

bool openpit_param_notional_calculate_margin_required(
    OpenPitParamNotional notional,
    OpenPitParamLeverage leverage,
    OpenPitParamNotional * out,
    OpenPitOutParamError out_error
);

bool openpit_param_volume_from_notional(
    OpenPitParamNotional notional,
    OpenPitParamVolume * out,
    OpenPitOutParamError out_error
);

/**
 * Constructs an account identifier from a 64-bit integer.
 *
 * This is a direct numeric mapping with no collision risk.
 *
 * WARNING: Do not mix IDs produced by this function with IDs produced by
 * `openpit_create_param_account_id_from_string` in the same runtime state.
 *
 * Contract:
 * - returns a stable account identifier value;
 * - this function always succeeds.
 */
OpenPitParamAccountId openpit_create_param_account_id_from_uint64(
    uint64_t value
);

/**
 * Constructs an account identifier from a UTF-8 byte sequence.
 *
 * The bytes are read only for the duration of the call. No trailing zero byte
 * is required.
 *
 * Collision note:
 * - different account strings can map to the same identifier;
 * - for `n` distinct account strings the probability of at least one
 *   collision is approximately `n^2 / 2^65`.
 * - if collision risk is unacceptable, keep your own collision-free
 *   string-to-integer mapping and use
 *   `openpit_create_param_account_id_from_uint64`.
 *
 * The previous sentence is why this helper is suitable for stable adapter-side
 * mapping, but not for workflows that require guaranteed uniqueness.
 *
 * WARNING: Do not mix IDs produced by this function with IDs produced by
 * `openpit_create_param_account_id_from_uint64` in the same runtime state.
 *
 * Contract:
 * - returns `true` and writes a stable account identifier to `out` on
 *   success;
 * - returns `false` on invalid input and optionally writes
 *   `OpenPitParamError`.
 *
 * # Safety
 *
 * `value.ptr` must be non-null and point to at least `value.len` readable
 * UTF-8 bytes.
 */
bool openpit_create_param_account_id_from_string(
    OpenPitStringView value,
    OpenPitParamAccountId * out,
    OpenPitOutParamError out_error
);

/**
 * Validates and copies an asset identifier into a caller-owned shared-string
 * handle.
 *
 * The asset handle is an `OpenPitSharedString`. Release it exactly once with
 * either `openpit_destroy_param_asset` or `openpit_destroy_shared_string`;
 * both functions deallocate the same handle.
 */
OpenPitSharedString * openpit_create_param_asset_from_string(
    OpenPitStringView value,
    OpenPitOutParamError out_error
);

/**
 * Destroys a caller-owned asset handle created by
 * `openpit_create_param_asset_from_string`.
 *
 * This is the same deallocation as `openpit_destroy_shared_string` because
 * asset handles are `OpenPitSharedString` handles.
 */
void openpit_destroy_param_asset(
    OpenPitSharedString * handle
);

/**
 * Renders an order side into a caller-owned shared string.
 *
 * Returns null and writes `out_error` when the side is not set.
 */
OpenPitSharedString * openpit_param_side_to_string(
    OpenPitParamSide value,
    OpenPitOutParamError out_error
);

/**
 * Renders a position side into a caller-owned shared string.
 *
 * Returns null and writes `out_error` when the position side is not set.
 */
OpenPitSharedString * openpit_param_position_side_to_string(
    OpenPitParamPositionSide value,
    OpenPitOutParamError out_error
);

/**
 * Renders a position effect into a caller-owned shared string.
 *
 * Returns null and writes `out_error` when the position effect is not set.
 */
OpenPitSharedString * openpit_param_position_effect_to_string(
    OpenPitParamPositionEffect value,
    OpenPitOutParamError out_error
);

/**
 * Renders a position mode into a caller-owned shared string.
 *
 * Returns null and writes `out_error` when the position mode is not set.
 */
OpenPitSharedString * openpit_param_position_mode_to_string(
    OpenPitParamPositionMode value,
    OpenPitOutParamError out_error
);

/**
 * Renders a trade amount into a caller-owned shared string.
 *
 * Returns null and writes `out_error` when the trade amount is not set or its
 * numeric value cannot be decoded.
 */
OpenPitSharedString * openpit_param_trade_amount_to_string(
    OpenPitParamTradeAmount value,
    OpenPitOutParamError out_error
);

/**
 * Renders an adjustment amount into a caller-owned shared string.
 *
 * Returns null and writes `out_error` when the amount is not set or its
 * numeric value cannot be decoded.
 */
OpenPitSharedString * openpit_param_adjustment_amount_to_string(
    OpenPitParamAdjustmentAmount value,
    OpenPitOutParamError out_error
);

/**
 * Reports whether a reject code means the policy could not evaluate the
 * historical order.
 *
 * An evaluation failure aborts drop copy before it produces an operation and
 * rolls back the prepared mutations. Unknown incoming codes map to `Other` and
 * return `false`.
 */
bool openpit_pretrade_reject_code_is_evaluation_failure(
    OpenPitPretradeRejectCode code
);

/**
 * Creates a caller-owned reject list with preallocated capacity.
 *
 * `reserve` is the requested number of elements to preallocate.
 *
 * Contract:
 * - returns a new caller-owned list;
 * - release it with `openpit_destroy_pretrade_reject_list`;
 * - this function always succeeds.
 */
OpenPitPretradeRejectList * openpit_create_pretrade_reject_list(
    size_t reserve
);

/**
 * Returns a borrowed immutable empty reject list that accepts a policy call.
 *
 * Contract:
 * - the returned pointer is non-null and may be returned only as a custom
 *   policy callback result;
 * - the caller must not append to, retain, or free it: appending is refused
 *   by `openpit_pretrade_reject_list_push` and
 *   `openpit_destroy_pretrade_reject_list` is a no-op for it;
 * - the engine recognizes it as an accepted callback result without an
 *   allocation;
 * - this function always succeeds.
 */
OpenPitPretradeRejectList *
openpit_pretrade_reject_list_get_accept_sentinel(
    void
);

/**
 * Reports whether `list` is the borrowed immutable accept list returned by
 * `openpit_pretrade_reject_list_get_accept_sentinel`.
 *
 * Use it to tell the two `false` outcomes of
 * `openpit_pretrade_reject_list_push` apart: an unknown reject scope or mode
 * is a bad reject payload, while the accept list is a bad target pointer.
 *
 * Contract:
 * - passing null is allowed and returns `false`;
 * - `true` means the list can be neither appended to nor released;
 * - this function always succeeds.
 */
bool openpit_pretrade_reject_list_is_accept_sentinel(
    const OpenPitPretradeRejectList * list
);

/**
 * Releases a caller-owned reject list.
 *
 * Contract:
 * - passing null is allowed;
 * - passing the borrowed accept list returned by
 *   `openpit_pretrade_reject_list_get_accept_sentinel` is allowed and does
 *   nothing, since that instance is shared and not caller-owned;
 * - this function always succeeds.
 */
void openpit_destroy_pretrade_reject_list(
    OpenPitPretradeRejectList * rejects
);

/**
 * Appends one reject to the list by copying its payload.
 *
 * Contract:
 * - `list` must be a valid non-null pointer;
 * - string views in `reject` are copied before this function returns;
 * - returns `true` after appending a reject with a valid scope and mode;
 * - returns `false` and leaves the list unchanged when `reject` carries an
 *   unknown scope or mode, or when `list` is the immutable accept list
 *   returned by `openpit_pretrade_reject_list_get_accept_sentinel`;
 * - call `openpit_pretrade_reject_list_is_accept_sentinel` to separate those
 *   two outcomes: the first is a bad reject payload, the second is a bad
 *   target pointer, and reporting one as the other hides the real defect;
 * - violating the pointer contract aborts the call.
 */
bool openpit_pretrade_reject_list_push(
    OpenPitPretradeRejectList * list,
    OpenPitPretradeReject reject
);

/**
 * Returns the number of rejects in the list.
 *
 * Contract:
 * - `list` must be a valid non-null pointer;
 * - this function never fails;
 * - violating the pointer contract aborts the call.
 */
size_t openpit_pretrade_reject_list_len(
    const OpenPitPretradeRejectList * list
);

/**
 * Copies a non-owning reject view at `index` into `out_reject`.
 *
 * The copied view borrows string memory from `list`.
 *
 * Contract:
 * - `list` must be a valid non-null pointer;
 * - `out_reject` must be a valid non-null pointer;
 * - returns `true` when a value exists and was copied;
 * - returns `false` when `index` is out of bounds and does not write
 *   `out_reject`;
 * - the copied view remains valid while `list` is alive and unchanged;
 * - this function never fails;
 * - violating the pointer contract aborts the call.
 */
bool openpit_pretrade_reject_list_get(
    const OpenPitPretradeRejectList * list,
    size_t index,
    OpenPitPretradeReject * out_reject
);

/**
 * Creates a caller-owned account-block list with preallocated capacity.
 *
 * `reserve` is the requested number of elements to preallocate.
 *
 * Contract:
 * - returns a new caller-owned list;
 * - release it with `openpit_destroy_pretrade_account_block_list`;
 * - this function always succeeds.
 */
OpenPitPretradeAccountBlockList * openpit_create_pretrade_account_block_list(
    size_t reserve
);

/**
 * Releases a caller-owned account-block list.
 *
 * Contract:
 * - passing null is allowed;
 * - this function always succeeds.
 */
void openpit_destroy_pretrade_account_block_list(
    OpenPitPretradeAccountBlockList * blocks
);

/**
 * Appends one account block to the list by copying its payload.
 *
 * Contract:
 * - `list` must be a valid non-null pointer;
 * - string views in `block` are copied before this function returns;
 * - this function never fails;
 * - violating the pointer contract aborts the call.
 */
void openpit_pretrade_account_block_list_push(
    OpenPitPretradeAccountBlockList * list,
    OpenPitPretradeAccountBlock block
);

/**
 * Returns the number of account blocks in the list.
 *
 * Contract:
 * - `list` must be a valid non-null pointer;
 * - this function never fails;
 * - violating the pointer contract aborts the call.
 */
size_t openpit_pretrade_account_block_list_len(
    const OpenPitPretradeAccountBlockList * list
);

/**
 * Copies a non-owning account-block view at `index` into `out_block`.
 *
 * The copied view borrows string memory from `list`.
 *
 * Contract:
 * - `list` must be a valid non-null pointer;
 * - `out_block` must be a valid non-null pointer;
 * - returns `true` when a value exists and was copied;
 * - returns `false` when `index` is out of bounds and does not write
 *   `out_block`;
 * - the copied view remains valid while `list` is alive and unchanged;
 * - this function never fails;
 * - violating the pointer contract aborts the call.
 */
bool openpit_pretrade_account_block_list_get(
    const OpenPitPretradeAccountBlockList * list,
    size_t index,
    OpenPitPretradeAccountBlock * out_block
);

/**
 * Releases a caller-owned account-block-outcome list.
 *
 * Contract:
 * - passing null is allowed;
 * - this function always succeeds.
 */
void openpit_destroy_pretrade_account_block_outcome_list(
    OpenPitPretradeAccountBlockOutcomeList * outcomes
);

/**
 * Returns the number of account-block outcomes in the list.
 *
 * Contract:
 * - `list` must be a valid non-null pointer;
 * - this function never fails;
 * - violating the pointer contract aborts the call.
 */
size_t openpit_pretrade_account_block_outcome_list_len(
    const OpenPitPretradeAccountBlockOutcomeList * list
);

/**
 * Copies a non-owning account-block outcome at `index` into `out_outcome`.
 *
 * The copied block view borrows string memory from `list`.
 *
 * Contract:
 * - `list` must be a valid non-null pointer;
 * - `out_outcome` must be a valid non-null pointer;
 * - returns `true` when a value exists and was copied;
 * - returns `false` when `index` is out of bounds and does not write
 *   `out_outcome`;
 * - the copied block view remains valid while `list` is alive and unchanged;
 * - this function never fails;
 * - violating the pointer contract aborts the call.
 */
bool openpit_pretrade_account_block_outcome_list_get(
    const OpenPitPretradeAccountBlockOutcomeList * list,
    size_t index,
    OpenPitPretradeAccountBlockOutcome * out_outcome
);

/**
 * Releases a caller-owned parameter error container.
 *
 * # Safety
 *
 * `handle` must be either null or a pointer returned by this library through
 * `OpenPitOutParamError`. The handle must be destroyed at most once.
 */
void openpit_destroy_param_error(
    OpenPitParamError * handle
);

/**
 * Creates a new engine builder with the chosen synchronization policy.
 *
 * Success:
 * - returns a non-null caller-owned builder object.
 *
 * Error:
 * - returns null when `sync_policy` is not one of `OpenPitSyncPolicy_None`
 *   (0), `OpenPitSyncPolicy_Full` (1), or `OpenPitSyncPolicy_Account` (2);
 * - if `out_error` is not null, writes a caller-owned `OpenPitSharedString`
 *   error handle that MUST be released with `openpit_destroy_shared_string`.
 *
 * Cleanup:
 * - release the pointer with `openpit_destroy_engine_builder` if you stop
 *   before building;
 * - after a successful build the builder is consumed and must still be
 *   released with `openpit_destroy_engine_builder`.
 */
OpenPitEngineBuilder * openpit_create_engine_builder(
    uint8_t sync_policy,
    OpenPitOutError out_error
);

/**
 * Releases a builder pointer owned by the caller.
 *
 * Contract:
 * - passing null is allowed;
 * - after this call the pointer is invalid;
 * - this function always succeeds.
 */
void openpit_destroy_engine_builder(
    OpenPitEngineBuilder * builder
);

/**
 * Finalizes a builder and creates an engine.
 *
 * Success:
 * - returns a non-null engine pointer.
 *
 * Error:
 * - returns null when `builder` is null, the builder was already consumed,
 *   or no policies were registered;
 * - for those non-domain failures, if `out_error` is not null, writes a
 *   caller-owned `OpenPitSharedString` error handle that MUST be released
 *   with `openpit_destroy_shared_string`; `out_build_error` is left
 *   untouched;
 * - returns null when the configuration is rejected during building (for
 *   example, duplicate policy names or duplicate group ids); in that case,
 *   if `out_build_error` is not null, writes a caller-owned
 *   `OpenPitEngineBuildError` pointer that carries the machine-readable
 *   failure code and the offending value, and MUST be released with
 *   `openpit_destroy_engine_build_error`; `out_error` is left untouched for
 *   this domain failure.
 *
 * Ownership:
 * - on success the returned engine pointer is owned by the caller and must
 *   be released with `openpit_destroy_engine`; `out_build_error` is left
 *   untouched;
 * - the builder becomes consumed regardless of success and must not be
 *   reused.
 */
OpenPitEngine * openpit_engine_builder_build(
    OpenPitEngineBuilder * builder,
    OpenPitEngineBuildError ** out_build_error,
    OpenPitOutError out_error
);

/**
 * Releases a build-error object returned by engine construction.
 *
 * Contract:
 * - passing null is allowed;
 * - this function always succeeds.
 */
void openpit_destroy_engine_build_error(
    OpenPitEngineBuildError * build_error
);

/**
 * Returns the machine-readable failure category of a build error.
 *
 * Contract:
 * - `build_error` must be a valid non-null pointer;
 * - this function never fails;
 * - violating the pointer contract aborts the call.
 */
OpenPitEngineBuildErrorCode openpit_engine_build_error_get_code(
    const OpenPitEngineBuildError * build_error
);

/**
 * Returns a non-owning view of the offending policy name from a build error.
 *
 * Contract:
 * - `build_error` must be a valid non-null pointer;
 * - the returned view points into memory owned by `build_error` and is valid
 *   while `build_error` is alive; it must not be used after the build error
 *   is destroyed;
 * - the view is empty unless the failure category is the
 *   duplicate-policy-name category;
 * - this function never fails;
 * - violating the pointer contract aborts the call.
 */
OpenPitStringView openpit_engine_build_error_get_policy_name(
    const OpenPitEngineBuildError * build_error
);

/**
 * Returns the offending policy group id from a build error.
 *
 * Contract:
 * - `build_error` must be a valid non-null pointer;
 * - the value is zero unless the failure category is the
 *   duplicate-policy-group-id category;
 * - this function never fails;
 * - violating the pointer contract aborts the call.
 */
uint16_t openpit_engine_build_error_get_policy_group_id(
    const OpenPitEngineBuildError * build_error
);

/**
 * Releases an engine pointer owned by the caller.
 *
 * Contract:
 * - passing null is allowed;
 * - destroying the engine also releases any state and policies retained by
 *   that engine instance;
 * - this function always succeeds.
 */
void openpit_destroy_engine(
    OpenPitEngine * engine
);

/**
 * Starts pre-trade processing and returns a deferred request pointer.
 *
 * This stage validates whether the order can enter the full pre-trade flow.
 *
 * Success:
 * - returns `Passed` when the order passed this stage; read `out_request`;
 * - `Passed` with non-empty `openpit_pretrade_pre_trade_request_get_reviews`
 *   is not permission to send the order;
 * - returns `Rejected` when the order was rejected; read `out_rejects` if
 *   not null.
 *
 * Error:
 * - returns `Error` when input pointers are invalid or the order payload
 *   cannot be decoded;
 * - on `Error`, if `out_error` is not null, it is filled with a caller-owned
 *   `OpenPitSharedString` that MUST be destroyed by the caller.
 *
 * Cleanup:
 * - release a successful request with
 *   `openpit_pretrade_pre_trade_request_execute` or
 *   `openpit_destroy_pretrade_pre_trade_request`.
 *
 * Output ownership contract:
 * - on `Passed`, a non-null request pointer is written to `out_request` if
 *   it is not null;
 * - on `Rejected`, a non-null `OpenPitPretradeRejectList` pointer is written
 *   to `out_rejects` if it is not null;
 * - the caller owns either returned object and MUST release it with the
 *   corresponding destroy function;
 * - no thread-local state is involved, and returned pointers are safe to
 *   read on any thread;
 * - on `Passed` and `Error`, `out_rejects` is left untouched;
 * - on `Rejected` and `Error`, `out_request` is left untouched.
 *
 * Order lifetime contract:
 * - `order` is read as a borrowed view during this call;
 * - the operation snapshots that payload before returning, because the
 *   deferred request may outlive the source buffers.
 */
OpenPitPretradeStatus openpit_engine_start_pre_trade(
    OpenPitEngine * engine,
    const OpenPitOrder * order,
    OpenPitPretradePreTradeRequest ** out_request,
    OpenPitPretradeRejectList ** out_rejects,
    OpenPitOutError out_error
);

/**
 * Runs the complete pre-trade check in one call.
 *
 * Success:
 * - returns `Passed` when the order passed this stage; read
 *   `out_reservation`;
 * - `Passed` with non-empty
 *   `openpit_pretrade_pre_trade_reservation_get_reviews` is not permission
 *   to send the order;
 * - returns `Rejected` when the order was rejected is not null; read
 *   `out_rejects`.
 *
 * Error:
 * - returns `Error` when input pointers are invalid or the order payload
 *   cannot be decoded;
 * - on `Error`, if `out_error` is not null, it is filled with a caller-owned
 *   `OpenPitSharedString` that MUST be destroyed by the caller.
 *
 * Cleanup:
 * - release a successful reservation with
 *   `openpit_pretrade_pre_trade_reservation_commit`,
 *   `openpit_pretrade_pre_trade_reservation_rollback`, or
 *   `openpit_destroy_pretrade_pre_trade_reservation`.
 *
 * Output ownership contract:
 * - on `Passed`, a non-null reservation pointer is written to
 *   `out_reservation` if it is not null;
 * - on `Rejected`, a non-null `OpenPitPretradeRejectList` pointer is written
 *   to `out_rejects` if it is not null;
 * - the caller owns either returned object and MUST release it with the
 *   corresponding destroy function;
 * - no thread-local state is involved, and returned pointers are safe to
 *   read on any thread;
 * - on `Passed` and `Error`, `out_rejects` is left untouched;
 * - on `Rejected` and `Error`, `out_reservation` is left untouched.
 *
 * Order lifetime contract:
 * - `order` is read as a borrowed view during this call only;
 * - the operation does not retain any pointer into source memory after this
 *   function returns.
 */
OpenPitPretradeStatus openpit_engine_execute_pre_trade(
    OpenPitEngine * engine,
    const OpenPitOrder * order,
    OpenPitPretradePreTradeReservation ** out_reservation,
    OpenPitPretradeRejectList ** out_rejects,
    OpenPitOutError out_error
);

/**
 * Applies a drop-copy operation without enforcing ordinary policy rejects.
 *
 * Existing account and account-group blocks are ignored. Policies run in
 * registration order and keep their normal mutations, locks, account
 * adjustments, and account blocks. Ordinary rejects are discarded. Any reject
 * code classified by `openpit_pretrade_reject_code_is_evaluation_failure`
 * aborts the operation and rolls back all collected mutations; when that
 * compensation fails, a `SystemUnavailable` reject is appended after the
 * policy rejects and the engine kill switch is armed. On success the returned
 * operation retains the prepared mutations exactly like a pre-trade
 * reservation. Account-control operations and rate-limit attempts are applied
 * before this call returns and stay outside that finalization boundary.
 *
 * A mutation registered through `openpit_mutations_push` is a custom-policy
 * mutation, so a finalizer of that mutation that fails - while compensating a
 * fatal exit here or later, when the owner finalizes the returned operation -
 * blocks EVERY account with reason `"mutation finalizer failed"` until an
 * operator calls `openpit_engine_unblock_all_accounts`. See
 * `OpenPitMutationFn`.
 *
 * Success:
 * - returns `Passed` when the request was applied; read `out_operation`;
 * - returns `Rejected` when the request was not applied; read `out_rejects`.
 *
 * Error:
 * - returns `Error` when input pointers are invalid or the order payload
 *   cannot be decoded;
 * - on `Error`, if `out_error` is not null, it is filled with a caller-owned
 *   `OpenPitSharedString` that MUST be destroyed by the caller.
 *
 * Cleanup:
 * - release a successful operation with
 *   `openpit_pretrade_drop_copy_operation_commit`,
 *   `openpit_pretrade_drop_copy_operation_rollback`, or
 *   `openpit_destroy_pretrade_drop_copy_operation`.
 *
 * Output ownership contract:
 * - on `Passed`, a non-null operation pointer is written to `out_operation`
 *   if it is not null; when it is null, the operation is rolled back
 *   immediately;
 * - on `Rejected`, a non-null `OpenPitPretradeRejectList` pointer is written
 *   to `out_rejects` if it is not null;
 * - the caller owns either returned object and MUST release it with the
 *   corresponding destroy function;
 * - no thread-local state is involved, and returned pointers are safe to
 *   read on any thread;
 * - on `Passed` and `Error`, `out_rejects` is left untouched;
 * - on `Rejected` and `Error`, `out_operation` is left untouched.
 *
 * Order lifetime contract:
 * - `order` is read as a borrowed view during this call only;
 * - the operation does not retain any pointer into source memory after this
 *   function returns.
 */
OpenPitPretradeStatus openpit_engine_apply_drop_copy(
    OpenPitEngine * engine,
    const OpenPitOrder * order,
    OpenPitPretradeDropCopyOperation ** out_operation,
    OpenPitPretradeRejectList ** out_rejects,
    OpenPitOutError out_error
);

/**
 * Runs the start stage as a non-mutating pre-trade dry-run.
 *
 * A dry-run reports the verdict the start stage *would* return for `order`
 * with zero effect on engine state: no policy side effect is applied and no
 * account block is recorded, even when an account-scope reject *would* latch
 * one. The reported lock and account adjustments are always empty, because
 * they are produced by the main stage, which this call does not run; see
 * `openpit_engine_execute_pre_trade_dry_run` for a full-pipeline dry-run.
 *
 * Success:
 * - returns `true` on valid input and writes a non-null caller-owned report
 *   to `out_report` if it is not null; the pass/reject verdict lives inside
 *   the report (a dry-run never rejects the *call*).
 *
 * Error:
 * - returns `false` when input pointers are invalid or the order payload
 *   cannot be decoded;
 * - on `false`, if `out_error` is not null, it is filled with a caller-owned
 *   `OpenPitSharedString` that MUST be destroyed by the caller.
 *
 * Cleanup:
 * - release a produced report with
 *   `openpit_destroy_pretrade_pre_trade_dry_run_report`.
 *
 * Output ownership contract:
 * - on success, a non-null report pointer is written to `out_report` if it
 *   is not null;
 * - the caller owns the report and MUST release it with the corresponding
 *   destroy function;
 * - no thread-local state is involved, and the returned pointer is safe to
 *   read on any thread;
 * - on `false`, `out_report` is left untouched.
 *
 * Order lifetime contract:
 * - `order` is read as a borrowed view during this call only;
 * - the operation does not retain any pointer into source memory after this
 *   function returns.
 */
bool openpit_engine_start_pre_trade_dry_run(
    OpenPitEngine * engine,
    const OpenPitOrder * order,
    OpenPitPretradePreTradeDryRunReport ** out_report,
    OpenPitOutError out_error
);

/**
 * Runs the full pre-trade pipeline as a non-mutating dry-run.
 *
 * A dry-run reports the verdict, the lock, and the account adjustments both
 * stages *would* produce for `order` with zero effect on engine state: no
 * rate-limit budget is spent, no reservation or hold is applied, and no
 * account block is recorded. Any mutations a main-stage policy registers on
 * the dry-run path are dropped - neither committed nor rolled back - so a
 * repeated dry-run never moves engine state.
 *
 * Success:
 * - returns `true` on valid input and writes a non-null caller-owned report
 *   to `out_report` if it is not null; the pass/reject verdict lives inside
 *   the report (a dry-run never rejects the *call*).
 *
 * Error:
 * - returns `false` when input pointers are invalid or the order payload
 *   cannot be decoded;
 * - on `false`, if `out_error` is not null, it is filled with a caller-owned
 *   `OpenPitSharedString` that MUST be destroyed by the caller.
 *
 * Cleanup:
 * - release a produced report with
 *   `openpit_destroy_pretrade_pre_trade_dry_run_report`.
 *
 * Output ownership contract:
 * - on success, a non-null report pointer is written to `out_report` if it
 *   is not null;
 * - the caller owns the report and MUST release it with the corresponding
 *   destroy function;
 * - no thread-local state is involved, and the returned pointer is safe to
 *   read on any thread;
 * - on `false`, `out_report` is left untouched.
 *
 * Order lifetime contract:
 * - `order` is read as a borrowed view during this call only;
 * - the operation does not retain any pointer into source memory after this
 *   function returns.
 */
bool openpit_engine_execute_pre_trade_dry_run(
    OpenPitEngine * engine,
    const OpenPitOrder * order,
    OpenPitPretradePreTradeDryRunReport ** out_report,
    OpenPitOutError out_error
);

/**
 * Returns the review marks collected by the start stage.
 *
 * Success:
 * - returns a non-null `OpenPitPretradeRejectList`, empty when there are no
 *   marks.
 *
 * Error:
 * - returns null when `request` is null or its content has been consumed by
 *   `openpit_pretrade_pre_trade_request_execute`;
 * - on error, if `out_error` is not null, it is filled with a caller-owned
 *   `OpenPitSharedString` that MUST be destroyed by the caller.
 *
 * Ownership:
 * - the caller owns the returned list and MUST release it with
 *   `openpit_destroy_pretrade_reject_list`;
 * - the returned list is detached from the request state.
 *
 * After execute, read marks with
 * `openpit_pretrade_pre_trade_reservation_get_reviews`: the main stage may add
 * marks that require a human decision before submitting the order.
 */
OpenPitPretradeRejectList * openpit_pretrade_pre_trade_request_get_reviews(
    const OpenPitPretradePreTradeRequest * request,
    OpenPitOutError out_error
);

/**
 * Executes a deferred request returned by `openpit_engine_start_pre_trade`.
 *
 * Success:
 * - returns `Passed` when the order passed this stage; read
 *   `out_reservation`;
 * - `Passed` with non-empty
 *   `openpit_pretrade_pre_trade_reservation_get_reviews` is not permission
 *   to send the order;
 * - returns `Rejected` when the order was rejected and `out_rejects` is not
 *   null; read `out_rejects`.
 *
 * Error:
 * - returns `Error` when input pointers are invalid or the order payload
 *   cannot be decoded;
 * - on `Error`, if `out_error` is not null, it is filled with a caller-owned
 *   `OpenPitSharedString` that MUST be destroyed by the caller.
 *
 * Ownership:
 * - this call consumes the request object's content exactly once;
 * - after a successful or failed execute, the object itself may still be
 *   released with `openpit_destroy_pretrade_pre_trade_request`, but it
 *   cannot be executed again.
 *
 * Output ownership contract:
 * - on `Passed`, a non-null reservation pointer is written to
 *   `out_reservation` if it is not null;
 * - on `Rejected`, a non-null `OpenPitPretradeRejectList` pointer is written
 *   to `out_rejects` if it is not null;
 * - the caller owns either returned object and MUST release it with the
 *   corresponding destroy function;
 * - no thread-local state is involved, and returned pointers are safe to
 *   read on any thread;
 * - on `Passed` and `Error`, `out_rejects` is left untouched;
 * - on `Rejected` and `Error`, `out_reservation` is left untouched.
 */
OpenPitPretradeStatus openpit_pretrade_pre_trade_request_execute(
    OpenPitPretradePreTradeRequest * request,
    OpenPitPretradePreTradeReservation ** out_reservation,
    OpenPitPretradeRejectList ** out_rejects,
    OpenPitOutError out_error
);

/**
 * Releases a deferred request pointer owned by the caller.
 *
 * Contract:
 * - passing null is allowed;
 * - destroying an unexecuted request abandons it without creating a
 *   reservation;
 * - this function always succeeds.
 */
void openpit_destroy_pretrade_pre_trade_request(
    OpenPitPretradePreTradeRequest * request
);

/**
 * Finalizes a reservation and applies the reserved state permanently.
 *
 * This call is idempotent at the pointer level: the first commit or rollback
 * finalizes the reservation and every later commit or rollback on the same
 * pointer does nothing. Passing null is allowed.
 *
 * Contract:
 * - passing null is allowed;
 * - the reserved state is applied at most once, on the first call;
 * - this function always succeeds;
 * - a mutation `commit_fn` that reports failure never fails this call and is
 *   never ignored either: it arms the engine kill switch, which blocks EVERY
 *   account for a mutation registered through `openpit_mutations_push`. The
 *   next pre-trade call is rejected until an operator calls
 *   `openpit_engine_unblock_all_accounts`. See `OpenPitMutationFn`.
 */
void openpit_pretrade_pre_trade_reservation_commit(
    OpenPitPretradePreTradeReservation * reservation
);

/**
 * Cancels a reservation and releases the reserved state.
 *
 * This call is idempotent at the pointer level: the first commit or rollback
 * finalizes the reservation and every later commit or rollback on the same
 * pointer does nothing. In particular, a rollback after a commit never reverts
 * the committed state. Passing null is allowed.
 *
 * Contract:
 * - passing null is allowed;
 * - the reserved state is released at most once, on the first call;
 * - this function always succeeds;
 * - a mutation `rollback_fn` that reports failure never fails this call and
 *   is never ignored either: it arms the engine kill switch, which blocks
 *   EVERY account for a mutation registered through
 *   `openpit_mutations_push`. The next pre-trade call is rejected until an
 *   operator calls `openpit_engine_unblock_all_accounts`. See
 *   `OpenPitMutationFn`.
 */
void openpit_pretrade_pre_trade_reservation_rollback(
    OpenPitPretradePreTradeReservation * reservation
);

/**
 * Returns the reservation's review marks in stage and policy order.
 *
 * Contract:
 * - `reservation` must be a valid non-null pointer;
 * - violating the pointer contract aborts the call;
 * - always returns a caller-owned `OpenPitPretradeRejectList`, empty when
 *   there are no marks; release it with
 *   `openpit_destroy_pretrade_reject_list`;
 * - marks require a human decision before submission. With-hold marks retain
 *   policy results, except that a policy instance registered in a review
 *   mode that marked the order in its main-stage check retains none of its
 *   own. Any without-hold mark leaves the reservation without policy
 *   results.
 *
 * Lifecycle for review with hold:
 * - Keep the order unsent and commit immediately with
 *   `openpit_pretrade_pre_trade_reservation_commit`. Save the first run's
 *   lock from `openpit_pretrade_pre_trade_reservation_get_lock` before
 *   destroying the reservation.
 * - On approval, rerun with `OpenPitOrderReview.confirmed` set to
 *   `OPENPIT_TRI_BOOL_TRUE`. Set `already_held` to `OPENPIT_TRI_BOOL_TRUE`
 *   only if Spot Funds kept its own hold. It did so only when every mark of
 *   that first run was with-hold and no Spot Funds instance registered in a
 *   review mode marked the order. Send the order only if the rerun has no
 *   rejects.
 * - A review of an already-held rerun changes no Spot Funds hold: whatever
 *   its marks, the hold the first review kept stays. On approval, rerun with
 *   `confirmed` set to `OPENPIT_TRI_BOOL_TRUE` and `already_held` set to
 *   `OPENPIT_TRI_BOOL_TRUE` again; if the order ends without a committed
 *   approval rerun, release that hold with a final cancel report via
 *   `openpit_engine_apply_execution_report`, carrying the remaining reserved
 *   quantity and the first run's Spot Funds lock prices, as described below.
 * - After committing an already-held rerun, use its lock for execution
 *   reports and append only the first run's Spot Funds group prices. Read
 *   each group's prices with `openpit_pretrade_pre_trade_lock_prices_of` and
 *   `openpit_pretrade_pre_trade_lock_prices_view`, then append each price
 *   under its group ID with `openpit_pretrade_pre_trade_lock_push`. If Spot
 *   Funds is the only policy that locks prices, use the first lock directly.
 * - Until the rerun is committed, use the first run's lock. If an order with
 *   a committed Spot Funds hold ends without a committed rerun, send a final
 *   cancel report with the first run's lock and the remaining reserved
 *   quantity via `openpit_engine_apply_execution_report` to release that
 *   hold.
 *
 * Lifetime contract:
 * - the returned list is detached from the reservation state.
 */
OpenPitPretradeRejectList * openpit_pretrade_pre_trade_reservation_get_reviews(
    const OpenPitPretradePreTradeReservation * reservation
);

/**
 * Returns a snapshot of the lock attached to a reservation.
 *
 * Contract:
 * - `reservation` must be a valid non-null pointer;
 * - violating the pointer contract aborts the call;
 * - this function never fails.
 *
 * Lifetime contract:
 * - the returned snapshot is detached from the reservation state.
 */
OpenPitPretradePreTradeLock * openpit_pretrade_pre_trade_reservation_get_lock(
    const OpenPitPretradePreTradeReservation * reservation
);

/**
 * Returns the account-adjustment outcomes collected by the reservation.
 *
 * Contract:
 * - `reservation` must be a valid non-null pointer;
 * - violating the pointer contract aborts the call;
 * - this function never fails;
 * - always returns a caller-owned `OpenPitAccountAdjustmentOutcomeList`
 *   (possibly empty); release it with
 *   `openpit_destroy_account_adjustment_outcome_list`.
 *
 * Lifetime contract:
 * - the returned list is detached from the reservation state.
 */
OpenPitAccountAdjustmentOutcomeList *
openpit_pretrade_pre_trade_reservation_get_account_adjustments(
    const OpenPitPretradePreTradeReservation * reservation
);

/**
 * Releases a reservation pointer owned by the caller.
 *
 * Contract:
 * - passing null is allowed;
 * - destroying an unresolved reservation triggers rollback of any pending
 *   mutations;
 * - callers that need explicit resolution should call commit or rollback
 *   first;
 * - this function always succeeds;
 * - a mutation `rollback_fn` that reports failure during that rollback arms
 *   the engine kill switch, exactly as in
 *   `openpit_pretrade_pre_trade_reservation_rollback`.
 */
void openpit_destroy_pretrade_pre_trade_reservation(
    OpenPitPretradePreTradeReservation * reservation
);

/**
 * Finalizes a drop-copy operation and applies the prepared state permanently.
 *
 * This call is idempotent at the pointer level: the first commit or rollback
 * finalizes the operation and every later commit or rollback on the same
 * pointer does nothing. Passing null is allowed.
 *
 * Contract:
 * - passing null is allowed;
 * - the prepared state is applied at most once, on the first call;
 * - this function always succeeds;
 * - a mutation `commit_fn` that reports failure never fails this call and is
 *   never ignored either: it arms the engine kill switch, which blocks EVERY
 *   account for a mutation registered through `openpit_mutations_push` or
 *   `openpit_pretrade_context_record_drop_copy_start_mutation`. The next
 *   pre-trade call is rejected until an operator calls
 *   `openpit_engine_unblock_all_accounts`. See `OpenPitMutationFn`.
 */
void openpit_pretrade_drop_copy_operation_commit(
    OpenPitPretradeDropCopyOperation * operation
);

/**
 * Cancels a drop-copy operation and compensates the prepared state.
 *
 * This call is idempotent at the pointer level: the first commit or rollback
 * finalizes the operation and every later commit or rollback on the same
 * pointer does nothing. In particular, a rollback after a commit never reverts
 * the committed state. Account-control operations and rate-limit attempts
 * applied by `openpit_engine_apply_drop_copy` are outside this boundary and
 * stay applied. Passing null is allowed.
 *
 * Contract:
 * - passing null is allowed;
 * - the prepared state is compensated at most once, on the first call;
 * - this function always succeeds;
 * - a mutation `rollback_fn` that reports failure never fails this call and
 *   is never ignored either: it arms the engine kill switch, which blocks
 *   EVERY account for a mutation registered through `openpit_mutations_push`
 *   or `openpit_pretrade_context_record_drop_copy_start_mutation`. The next
 *   pre-trade call is rejected until an operator calls
 *   `openpit_engine_unblock_all_accounts`. See `OpenPitMutationFn`.
 */
void openpit_pretrade_drop_copy_operation_rollback(
    OpenPitPretradeDropCopyOperation * operation
);

/**
 * Returns a snapshot of the lock attached to a drop-copy operation.
 *
 * Contract:
 * - `operation` must be a valid non-null pointer;
 * - violating the pointer contract aborts the call;
 * - this function never fails;
 * - always returns a caller-owned `OpenPitPretradePreTradeLock`; release it
 *   with `openpit_destroy_pretrade_pre_trade_lock`.
 *
 * Lifetime contract:
 * - the returned snapshot is detached from the operation state.
 */
OpenPitPretradePreTradeLock * openpit_pretrade_drop_copy_operation_get_lock(
    const OpenPitPretradeDropCopyOperation * operation
);

/**
 * Returns the account-adjustment outcomes collected by drop copy.
 *
 * Contract:
 * - `operation` must be a valid non-null pointer;
 * - violating the pointer contract aborts the call;
 * - this function never fails;
 * - always returns a caller-owned `OpenPitAccountAdjustmentOutcomeList`
 *   (possibly empty); release it with
 *   `openpit_destroy_account_adjustment_outcome_list`.
 *
 * Lifetime contract:
 * - the returned list is detached from the operation state.
 */
OpenPitAccountAdjustmentOutcomeList *
openpit_pretrade_drop_copy_operation_get_account_adjustments(
    const OpenPitPretradeDropCopyOperation * operation
);

/**
 * Returns the first account block requested by the applied pipeline.
 *
 * Contract:
 * - `operation` must be a valid non-null pointer;
 * - violating the pointer contract aborts the call;
 * - this function never fails;
 * - always returns a caller-owned `OpenPitPretradeAccountBlockList` carrying
 *   the request's first block, or empty when no policy requested one;
 *   release it with `openpit_destroy_pretrade_account_block_list`. This
 *   request-local value can differ from the apply-time registry snapshot: an
 *   earlier block may remain the stored cause, or a deferred unblock may
 *   remove this block. Use
 *   `openpit_pretrade_drop_copy_operation_is_account_blocked` for the
 *   snapshot captured before `openpit_engine_apply_drop_copy` returned.
 *
 * Lifetime contract:
 * - the returned list is detached from the operation state.
 */
OpenPitPretradeAccountBlockList *
openpit_pretrade_drop_copy_operation_get_account_block(
    const OpenPitPretradeDropCopyOperation * operation
);

/**
 * Returns the apply-time blocked-state snapshot for the order account.
 *
 * Contract:
 * - `operation` must be a valid non-null pointer;
 * - violating the pointer contract aborts the call;
 * - this function never fails;
 * - the snapshot was captured before `openpit_engine_apply_drop_copy`
 *   returned and does not track later registry changes.
 */
bool openpit_pretrade_drop_copy_operation_is_account_blocked(
    const OpenPitPretradeDropCopyOperation * operation
);

/**
 * Releases a drop-copy operation pointer owned by the caller.
 *
 * Contract:
 * - passing null is allowed;
 * - destroying an unresolved operation triggers rollback of any pending
 *   mutations;
 * - callers that need explicit resolution should call commit or rollback
 *   first;
 * - this function always succeeds;
 * - a mutation `rollback_fn` that reports failure during that rollback arms
 *   the engine kill switch, exactly as in
 *   `openpit_pretrade_drop_copy_operation_rollback`.
 */
void openpit_destroy_pretrade_drop_copy_operation(
    OpenPitPretradeDropCopyOperation * operation
);

/**
 * Returns whether the order would have passed every pre-trade stage.
 *
 * Contract:
 * - `report` must be a valid non-null pointer;
 * - violating the pointer contract aborts the call;
 * - this function never fails;
 * - equivalent to "the rejects list returned by
 *   `openpit_pretrade_pre_trade_dry_run_report_get_rejects` is empty".
 * - `true` with non-empty
 *   `openpit_pretrade_pre_trade_dry_run_report_get_reviews` is not
 *   permission to send the order.
 */
bool openpit_pretrade_pre_trade_dry_run_report_is_pass(
    const OpenPitPretradePreTradeDryRunReport * report
);

/**
 * Returns the review marks the order would have collected.
 *
 * `is_pass == true` with a non-empty list returned by
 * `openpit_pretrade_pre_trade_dry_run_report_get_reviews` is not permission to
 * send. Any without-hold mark leaves the lock and account adjustments empty.
 *
 * Contract:
 * - `report` must be a valid non-null pointer;
 * - violating the pointer contract aborts the call;
 * - always returns a caller-owned `OpenPitPretradeRejectList`, empty when
 *   there are no marks; release it with
 *   `openpit_destroy_pretrade_reject_list`.
 *
 * Lifetime contract:
 * - the returned list is detached from the report state.
 */
OpenPitPretradeRejectList *
openpit_pretrade_pre_trade_dry_run_report_get_reviews(
    const OpenPitPretradePreTradeDryRunReport * report
);

/**
 * Returns the rejects the order would have collected.
 *
 * Contract:
 * - `report` must be a valid non-null pointer;
 * - violating the pointer contract aborts the call;
 * - this function never fails;
 * - always returns a caller-owned `OpenPitPretradeRejectList` (empty when
 *   the order would have passed); release it with
 *   `openpit_destroy_pretrade_reject_list`.
 *
 * Lifetime contract:
 * - the returned list is detached from the report state.
 */
OpenPitPretradeRejectList *
openpit_pretrade_pre_trade_dry_run_report_get_rejects(
    const OpenPitPretradePreTradeDryRunReport * report
);

/**
 * Returns a snapshot of the lock the main stage would have produced.
 *
 * Contract:
 * - `report` must be a valid non-null pointer;
 * - violating the pointer contract aborts the call;
 * - this function never fails;
 * - the lock is empty when the start stage would have rejected (the main
 *   stage never runs in that case) or when no policy locks a price; release
 *   the returned handle with `openpit_destroy_pretrade_pre_trade_lock`.
 *
 * Lifetime contract:
 * - the returned snapshot is detached from the report state.
 */
OpenPitPretradePreTradeLock *
openpit_pretrade_pre_trade_dry_run_report_get_lock(
    const OpenPitPretradePreTradeDryRunReport * report
);

/**
 * Returns the account-adjustment outcomes the main stage would have produced.
 *
 * Contract:
 * - `report` must be a valid non-null pointer;
 * - violating the pointer contract aborts the call;
 * - this function never fails;
 * - always returns a caller-owned `OpenPitAccountAdjustmentOutcomeList`
 *   (possibly empty); release it with
 *   `openpit_destroy_account_adjustment_outcome_list`. The numbers match
 *   what a real reservation reports for the same order and engine state.
 *
 * Lifetime contract:
 * - the returned list is detached from the report state.
 */
OpenPitAccountAdjustmentOutcomeList *
openpit_pretrade_pre_trade_dry_run_report_get_account_adjustments(
    const OpenPitPretradePreTradeDryRunReport * report
);

/**
 * Returns the account block an account-scope reject would have latched.
 *
 * Contract:
 * - `report` must be a valid non-null pointer;
 * - violating the pointer contract aborts the call;
 * - this function never fails;
 * - always returns a caller-owned `OpenPitPretradeAccountBlockList` carrying
 *   the single would-be block, or empty when no account-scope reject would
 *   have latched one; release it with
 *   `openpit_destroy_pretrade_account_block_list`. A real call records this
 *   block in the engine's blocked-accounts registry; a dry-run reports it
 *   here without recording it.
 *
 * Lifetime contract:
 * - the returned list is detached from the report state.
 */
OpenPitPretradeAccountBlockList *
openpit_pretrade_pre_trade_dry_run_report_get_account_block(
    const OpenPitPretradePreTradeDryRunReport * report
);

/**
 * Releases a dry-run report pointer owned by the caller.
 *
 * Contract:
 * - passing null is allowed;
 * - after this call the pointer is invalid;
 * - this function always succeeds.
 */
void openpit_destroy_pretrade_pre_trade_dry_run_report(
    OpenPitPretradePreTradeDryRunReport * report
);

/**
 * Applies an execution report to engine state.
 *
 * Returns `true` on success, `false` on error.
 *
 * Success:
 * - returns `true`;
 * - if `out_result` is not null, writes one caller-owned
 *   `OpenPitPostTradeResult` pointer; release it with
 *   `openpit_destroy_post_trade_result`;
 * - if `out_result` is null, applies the report without allocating a result.
 *
 * Error:
 * - returns `false` when input pointers are invalid or the report payload
 *   cannot be decoded;
 * - `out_result` is left untouched;
 * - if `out_error` is not null, writes a caller-owned `OpenPitSharedString`
 *   error handle that MUST be released with `openpit_destroy_shared_string`.
 *
 * Lifetime contract:
 * - `report` is read as a borrowed view during this call only;
 * - the operation does not retain any pointer into source memory after this
 *   function returns.
 */
bool openpit_engine_apply_execution_report(
    OpenPitEngine * engine,
    const OpenPitExecutionReport * report,
    OpenPitPostTradeResult ** out_result,
    OpenPitOutError out_error
);

/**
 * Releases a caller-owned post-trade result.
 */
void openpit_destroy_post_trade_result(
    OpenPitPostTradeResult * result
);

/**
 * Returns the borrowed account-block list from a post-trade result.
 *
 * A valid result always returns a non-null list, including when it is empty.
 * The list and every view copied from it remain valid only while `result` is
 * alive.
 *
 * Contract:
 * - `result` must be a valid non-null pointer;
 * - violating the pointer contract aborts the call.
 */
const OpenPitPretradeAccountBlockList *
openpit_post_trade_result_get_account_blocks(
    const OpenPitPostTradeResult * result
);

/**
 * Returns the borrowed account-adjustment outcome list from a post-trade
 * result.
 *
 * A valid result always returns a non-null list, including when it is empty.
 * The list and every view copied from it remain valid only while `result` is
 * alive.
 *
 * Contract:
 * - `result` must be a valid non-null pointer;
 * - violating the pointer contract aborts the call.
 */
const OpenPitAccountAdjustmentOutcomeList *
openpit_post_trade_result_get_account_adjustments(
    const OpenPitPostTradeResult * result
);

/**
 * Returns the borrowed account-level PnL outcome list from a post-trade
 * result.
 *
 * A valid result always returns a non-null list, including when it is empty.
 * The list and every view copied from it remain valid only while `result` is
 * alive.
 *
 * Contract:
 * - `result` must be a valid non-null pointer;
 * - violating the pointer contract aborts the call.
 */
const OpenPitAccountPnlOutcomeList * openpit_post_trade_result_get_account_pnls(
    const OpenPitPostTradeResult * result
);

/**
 * Releases a batch-error object returned by account-adjustment apply.
 *
 * Contract:
 * - passing null is allowed;
 * - this function always succeeds.
 */
void openpit_destroy_account_adjustment_batch_error(
    OpenPitAccountAdjustmentBatchError * batch_error
);

/**
 * Returns the failing adjustment index from a batch error.
 *
 * Contract:
 * - `batch_error` must be a valid non-null pointer;
 * - this function never fails;
 * - violating the pointer contract aborts the call.
 */
size_t openpit_account_adjustment_batch_error_get_failed_adjustment_index(
    const OpenPitAccountAdjustmentBatchError * batch_error
);

/**
 * Returns a non-owning reject-list view from a batch error.
 *
 * Contract:
 * - `batch_error` must be a valid non-null pointer;
 * - the returned pointer is valid while `batch_error` is alive;
 * - this function never fails;
 * - violating the pointer contract aborts the call.
 */
const OpenPitPretradeRejectList *
openpit_account_adjustment_batch_error_get_rejects(
    const OpenPitAccountAdjustmentBatchError * batch_error
);

/**
 * Applies a batch of account adjustments to one account.
 *
 * Success:
 * - returns `OpenPitAccountAdjustmentApplyStatus::Applied` when the batch
 *   was accepted and applied;
 * - returns `OpenPitAccountAdjustmentApplyStatus::Rejected` when the call
 *   itself completed normally but a policy rejected the batch; read
 *   `out_reject`.
 *
 * Error:
 * - returns `OpenPitAccountAdjustmentApplyStatus::Error` when input pointers
 *   are invalid or some adjustment payload cannot be decoded;
 * - on `Error`, if `out_error` is not null, it is filled with a caller-owned
 *   `OpenPitSharedString` that MUST be destroyed by the caller.
 *
 * Result handling:
 * - `Applied` means there is no reject object to clean up;
 * - on `Applied`, if `out_outcomes` is not null and at least one policy
 *   produced an account-adjustment outcome, writes a caller-owned
 *   `OpenPitAccountAdjustmentOutcomeList` pointer; release it with
 *   `openpit_destroy_account_adjustment_outcome_list`; if no outcome was
 *   produced, `out_outcomes` is left untouched;
 * - on `Applied`, if `out_blocks` is not null and a policy reported one or
 *   more account blocks, writes a caller-owned
 *   `OpenPitPretradeAccountBlockList` pointer; release it with
 *   `openpit_destroy_pretrade_account_block_list`; if no block was produced,
 *   `out_blocks` is left untouched. The engine has already recorded every
 *   returned block;
 * - `Rejected` stores batch error details in `out_reject`, the caller must
 *   release a returned object with
 *   `openpit_destroy_account_adjustment_batch_error`;
 * - rejects returned by `openpit_account_adjustment_batch_error_get_rejects`
 *   contain string views borrowed from the batch error and must not be used
 *   after the batch error is destroyed;
 * - when `Error` is returned, do not use any pointer from a previous
 *   unrelated call as if it belonged to this failure.
 *
 * Lifetime contract:
 * - every `adjustment` entry from the contiguous input array is read as a
 *   borrowed view during this call only;
 * - release a returned batch error with
 *   `openpit_destroy_account_adjustment_batch_error`;
 * - release a returned account-block list with
 *   `openpit_destroy_pretrade_account_block_list`.
 */
OpenPitAccountAdjustmentApplyStatus openpit_engine_apply_account_adjustment(
    OpenPitEngine * engine,
    OpenPitParamAccountId account_id,
    const OpenPitAccountAdjustment * adjustments,
    size_t adjustments_len,
    OpenPitAccountAdjustmentBatchError ** out_reject,
    OpenPitAccountAdjustmentOutcomeList ** out_outcomes,
    OpenPitPretradeAccountBlockList ** out_blocks,
    OpenPitOutError out_error
);

/**
 * Releases a caller-owned account-retirement error.
 *
 * Contract:
 * - call exactly once per pointer returned by
 *   `openpit_engine_retire_account`;
 * - passing null is allowed and has no effect.
 */
void openpit_destroy_account_retirement_error(
    OpenPitAccountRetirementError * err
);

/**
 * Returns the variant kind of an account-retirement error.
 *
 * Contract:
 * - `err` must be a valid non-null pointer;
 * - this function never fails;
 * - violating the pointer contract aborts the call.
 */
OpenPitAccountRetirementErrorKind openpit_account_retirement_error_get_kind(
    const OpenPitAccountRetirementError * err
);

/**
 * Returns the human-readable message from an account-retirement error.
 *
 * Contract:
 * - `err` must be a valid non-null pointer;
 * - the returned view borrows from the error and remains valid while the
 *   error is alive;
 * - violating the pointer contract aborts the call.
 */
OpenPitStringView openpit_account_retirement_error_get_message(
    const OpenPitAccountRetirementError * err
);

/**
 * Returns the number of policy refusals in an account-retirement error.
 *
 * The count is zero for `FinalizerFailed`.
 *
 * Contract:
 * - `err` must be a valid non-null pointer;
 * - this function never fails;
 * - violating the pointer contract aborts the call.
 */
size_t openpit_account_retirement_error_get_refusal_count(
    const OpenPitAccountRetirementError * err
);

/**
 * Copies a borrowed policy-name view for the refusal at `index`.
 *
 * Contract:
 * - `err` and `out_policy_name` must be valid non-null pointers;
 * - returns `true` and writes the view when a refusal exists;
 * - returns `false` when `index` is out of bounds and leaves
 *   `out_policy_name` untouched;
 * - the view remains valid while the error is alive;
 * - violating the pointer contract aborts the call.
 */
bool openpit_account_retirement_error_get_refusal_policy_name(
    const OpenPitAccountRetirementError * err,
    size_t index,
    OpenPitStringView * out_policy_name
);

/**
 * Copies the refusal kind at `index` into `out_refusal_kind`.
 *
 * Contract:
 * - `err` and `out_refusal_kind` must be valid non-null pointers;
 * - returns `true` and writes the kind when a refusal exists;
 * - returns `false` when `index` is out of bounds and leaves
 *   `out_refusal_kind` untouched;
 * - violating the pointer contract aborts the call.
 */
bool openpit_account_retirement_error_get_refusal_kind(
    const OpenPitAccountRetirementError * err,
    size_t index,
    OpenPitAccountRetirementRefusalKind * out_refusal_kind
);

/**
 * Atomically forgets all runtime state held for one account when it is zero
 * and not in use.
 *
 * On success, every policy's account-scoped state is removed together with the
 * account's explicit currency, group membership, and account block. Retirement
 * is refused without removing anything when policy configuration still names
 * the account, policy state is non-zero, an account operation is in progress,
 * or a policy cannot evaluate retirement. A finalizer failure can leave policy
 * state partly removed; the engine arms its kill switch and retains the
 * account's currency, membership, and block.
 *
 * Caller contract:
 * - `engine` must be a valid non-null engine pointer;
 * - before this call, finalize or destroy every pre-trade request,
 *   reservation, and drop-copy handle for `account_id`;
 * - this is caller-guaranteed exclusive in every mode, including
 *   `OpenPitSyncPolicy_Full`: no other call on `engine` may be in flight on
 *   any thread for the entire operation;
 * - a pending request that has not been executed and holds no policy state
 *   is invisible to retirement. Executing it later acts on the account as
 *   new and, after id reuse, may act on someone else's account;
 * - do not reuse `account_id` before this function returns `true`;
 * - after `FinalizerFailed`, never reuse `account_id`, even if a later
 *   retirement attempt succeeds.
 *
 * Success:
 * - returns `true`; every policy removal committed;
 * - both output pointers are left untouched.
 *
 * Error:
 * - returns `false` for both transport and domain failures;
 * - if `engine` is null and `out_error` is not null, writes a caller-owned
 *   `OpenPitSharedString` that MUST be released with
 *   `openpit_destroy_shared_string`; `out_retirement_error` is untouched;
 * - if the core returns a future variant the C model cannot represent,
 *   returns `false`, writes no domain error, and writes a transport error
 *   naming the unsupported variant through non-null `out_error`;
 * - for a domain failure, if `out_retirement_error` is not null, writes a
 *   caller-owned `OpenPitAccountRetirementError` that MUST be released with
 *   `openpit_destroy_account_retirement_error`; `out_error` is untouched;
 * - either output pointer may be null.
 */
bool openpit_engine_retire_account(
    OpenPitEngine * engine,
    OpenPitParamAccountId account_id,
    OpenPitAccountRetirementError ** out_retirement_error,
    OpenPitOutError out_error
);

/**
 * Releases a caller-owned account-group error.
 *
 * Contract:
 * - call exactly once per pointer returned by a registry function;
 * - passing null is allowed and has no effect.
 */
void openpit_destroy_account_group_error(
    OpenPitAccountGroupError * err
);

/**
 * Returns the human-readable error message from an account-group error.
 *
 * Contract:
 * - `err` must be a valid non-null pointer;
 * - the returned view borrows from the error object and is valid while the
 *   error is alive;
 * - violating the pointer contract aborts the call.
 */
OpenPitStringView openpit_account_group_error_get_message(
    const OpenPitAccountGroupError * err
);

/**
 * Returns the offending account identifier from an account-group error.
 *
 * Contract:
 * - `err` must be a valid non-null pointer;
 * - this function never fails;
 * - violating the pointer contract aborts the call.
 */
OpenPitParamAccountId openpit_account_group_error_get_account(
    const OpenPitAccountGroupError * err
);

/**
 * Returns the current group of the offending account from an account-group
 * error, or returns `false` and leaves `out_group` untouched when no group is
 * set.
 *
 * Contract:
 * - `err` must be a valid non-null pointer;
 * - `out_group` must be a valid non-null pointer;
 * - returns `true` when the account belongs to a group and writes that group
 *   to `out_group`;
 * - returns `false` when the account belongs to no group; `out_group` is
 *   written to only when the return value is `true`;
 * - violating the pointer contract aborts the call.
 */
bool openpit_account_group_error_get_current_group(
    const OpenPitAccountGroupError * err,
    OpenPitParamAccountGroupId * out_group
);

/**
 * Atomically registers every account in `accounts` into `group`.
 *
 * The operation is all-or-nothing: if any listed account is already a member
 * of any group (including `group`), no account is registered.
 *
 * If joining `group` changes effective currency, stored PnL and cost basis
 * accumulated under the previous one lose their meaning; the SDK guarantees
 * nothing about them.
 *
 * If membership changes the effective P&L barrier, the same call checks the
 * current account P&L, treating an unset ledger as zero and `Halted` as a
 * breach, and latches any resulting account block before returning. An
 * unchanged effective barrier is not checked again.
 *
 * Concurrency: caller-guaranteed exclusive in every mode, including
 * `OpenPitSyncPolicy_Full`. No other engine call may be in flight, including
 * custom callbacks. Debug builds detect overlap; release builds do not wait.
 *
 * Contract:
 * - `engine` must be a valid non-null engine pointer;
 * - `accounts` must point to an array of at least `accounts_len` account
 *   identifiers, or may be null when `accounts_len` is zero;
 * - `group` is the target group and must not be the reserved
 *   `OPENPIT_DEFAULT_ACCOUNT_GROUP`.
 *
 * Success:
 * - returns `true`; all listed accounts are now members of `group`.
 *
 * Error:
 * - returns `false` when `engine` is null, `accounts` is null with non-zero
 *   length, `group` is the reserved default group, or any listed account is
 *   already registered;
 * - for pointer/argument errors, if `out_error` is not null, writes a
 *   caller-owned `OpenPitSharedString` error handle that MUST be released
 *   with `openpit_destroy_shared_string`;
 * - for domain errors (reserved target group, or account already
 *   registered), if `out_group_error` is not null, writes a caller-owned
 *   `OpenPitAccountGroupError` pointer that MUST be released with
 *   `openpit_destroy_account_group_error`; `out_error` is left untouched for
 *   domain failures.
 */
bool openpit_engine_register_account_group(
    OpenPitEngine * engine,
    const OpenPitParamAccountId * accounts,
    size_t accounts_len,
    OpenPitParamAccountGroupId group,
    OpenPitAccountGroupError ** out_group_error,
    OpenPitOutError out_error
);

/**
 * Atomically removes every account in `accounts` from `group`.
 *
 * The operation is all-or-nothing: if any listed account is not currently a
 * member of `group`, no account is removed.
 *
 * If leaving `group` changes effective currency, stored PnL and cost basis
 * accumulated under the previous one lose their meaning; the SDK guarantees
 * nothing about them.
 *
 * If membership changes the effective P&L barrier, the same call checks the
 * current account P&L, treating an unset ledger as zero and `Halted` as a
 * breach, and latches any resulting account block before returning. An
 * unchanged effective barrier is not checked again.
 *
 * Concurrency: caller-guaranteed exclusive in every mode, including
 * `OpenPitSyncPolicy_Full`. No other engine call may be in flight, including
 * custom callbacks. Debug builds detect overlap; release builds do not wait.
 *
 * Contract:
 * - `engine` must be a valid non-null engine pointer;
 * - `accounts` must point to an array of at least `accounts_len` account
 *   identifiers, or may be null when `accounts_len` is zero;
 * - `group` is the group to remove accounts from and must not be the
 *   reserved `OPENPIT_DEFAULT_ACCOUNT_GROUP`.
 *
 * Success:
 * - returns `true`; all listed accounts are now removed from `group`.
 *
 * Error:
 * - returns `false` when `engine` is null, `accounts` is null with non-zero
 *   length, `group` is the reserved default group, or any listed account is
 *   not in `group`;
 * - for pointer/argument errors, if `out_error` is not null, writes a
 *   caller-owned `OpenPitSharedString` error handle that MUST be released
 *   with `openpit_destroy_shared_string`;
 * - for domain errors (reserved target group, or account not in group), if
 *   `out_group_error` is not null, writes a caller-owned
 *   `OpenPitAccountGroupError` pointer that MUST be released with
 *   `openpit_destroy_account_group_error`; `out_error` is left untouched for
 *   domain failures.
 */
bool openpit_engine_unregister_account_group(
    OpenPitEngine * engine,
    const OpenPitParamAccountId * accounts,
    size_t accounts_len,
    OpenPitParamAccountGroupId group,
    OpenPitAccountGroupError ** out_group_error,
    OpenPitOutError out_error
);

/**
 * Returns the account-group membership of a single account.
 *
 * Contract:
 * - `engine` must be a valid non-null engine pointer;
 * - `account` is the account identifier to look up;
 * - `out_group` must be a valid non-null pointer.
 *
 * Success:
 * - returns `true` when the account belongs to a group and writes that group
 *   identifier to `out_group`;
 * - returns `false` when the account belongs to no group; `out_group` is not
 *   written to when the return value is `false`.
 *
 * Error:
 * - aborts the call when `engine` or `out_group` is null.
 */
bool openpit_engine_account_group(
    const OpenPitEngine * engine,
    OpenPitParamAccountId account,
    OpenPitParamAccountGroupId * out_group
);

/**
 * Sets the explicit currency of `account`.
 *
 * Effective currency resolves from the account, then its group, then
 * `OPENPIT_DEFAULT_ACCOUNT_GROUP`.
 *
 * Caller-guaranteed exclusive in every mode, including
 * `OpenPitSyncPolicy_Full`. Before changing an active account's effective
 * currency, explicitly clear and zero the account. This includes group moves,
 * group currency, global/default currency and retirement clearing an explicit
 * account override. The SDK does not validate activity, reset, convert or
 * recalculate stored state. In-flight operations retain resolved values; new
 * operations resolve the new currency.
 *
 * For an example of good practice in building a control plane on this SDK, see
 * Pit Officer at <http://officer.openpit.dev/>.
 *
 * Contract:
 * - passing null for `engine` returns `false` and writes `out_error`;
 * - `asset` is parsed as an asset code and must be present;
 * - on parse failure, if `out_error` is not null, writes a caller-owned
 *   `OpenPitSharedString` error handle that MUST be released with
 *   `openpit_destroy_shared_string`.
 */
bool openpit_engine_set_account_currency(
    OpenPitEngine * engine,
    OpenPitParamAccountId account_id,
    OpenPitStringView asset,
    OpenPitOutError out_error
);

/**
 * Clears the explicit currency of `account`.
 *
 * Effective currency resolves from the account, then its group, then
 * `OPENPIT_DEFAULT_ACCOUNT_GROUP`.
 *
 * Caller-guaranteed exclusive in every mode, including
 * `OpenPitSyncPolicy_Full`. Before changing an active account's effective
 * currency, explicitly clear and zero the account. This includes group moves,
 * group currency, global/default currency and retirement clearing an explicit
 * account override. The SDK does not validate activity, reset, convert or
 * recalculate stored state. In-flight operations retain resolved values; new
 * operations resolve the new currency.
 *
 * Contract:
 * - `engine` must be a valid non-null engine pointer.
 */
void openpit_engine_clear_account_currency(
    OpenPitEngine * engine,
    OpenPitParamAccountId account_id
);

/**
 * Sets the currency inherited by accounts in `group`.
 *
 * `OPENPIT_DEFAULT_ACCOUNT_GROUP` (value `0`) is allowed and represents the
 * global default tier.
 *
 * Effective currency resolves from the account, then its group, then
 * `OPENPIT_DEFAULT_ACCOUNT_GROUP`.
 *
 * Caller-guaranteed exclusive in every mode, including
 * `OpenPitSyncPolicy_Full`. Before changing an active account's effective
 * currency, explicitly clear and zero the account. This includes group moves,
 * group currency, global/default currency and retirement clearing an explicit
 * account override. The SDK does not validate activity, reset, convert or
 * recalculate stored state. In-flight operations retain resolved values; new
 * operations resolve the new currency.
 *
 * Concurrency: caller-guaranteed exclusive in every mode, including
 * `OpenPitSyncPolicy_Full`. No other engine call may be in flight, including
 * custom callbacks. Debug builds detect overlap; release builds do not wait.
 *
 * Contract:
 * - passing null for `engine` returns `false` and writes `out_error`;
 * - `group` must be `OPENPIT_DEFAULT_ACCOUNT_GROUP` or a valid non-reserved
 *   group id; an invalid (reserved) id returns `false` and writes
 *   `out_error`;
 * - `asset` is parsed as an asset code and must be present;
 * - on any failure, if `out_error` is not null, writes a caller-owned
 *   `OpenPitSharedString` error handle that MUST be released with
 *   `openpit_destroy_shared_string`.
 */
bool openpit_engine_set_account_group_currency(
    OpenPitEngine * engine,
    OpenPitParamAccountGroupId group,
    OpenPitStringView asset,
    OpenPitOutError out_error
);

/**
 * Clears the currency inherited by accounts in `group`.
 *
 * `OPENPIT_DEFAULT_ACCOUNT_GROUP` (value `0`) is allowed and represents the
 * global default tier.
 *
 * Effective currency resolves from the account, then its group, then
 * `OPENPIT_DEFAULT_ACCOUNT_GROUP`.
 *
 * Caller-guaranteed exclusive in every mode, including
 * `OpenPitSyncPolicy_Full`. Before changing an active account's effective
 * currency, explicitly clear and zero the account. This includes group moves,
 * group currency, global/default currency and retirement clearing an explicit
 * account override. The SDK does not validate activity, reset, convert or
 * recalculate stored state. In-flight operations retain resolved values; new
 * operations resolve the new currency.
 *
 * Concurrency: caller-guaranteed exclusive in every mode, including
 * `OpenPitSyncPolicy_Full`. No other engine call may be in flight, including
 * custom callbacks. Debug builds detect overlap; release builds do not wait.
 *
 * Contract:
 * - `engine` must be a valid non-null engine pointer;
 * - `group` must be `OPENPIT_DEFAULT_ACCOUNT_GROUP` or a valid non-reserved
 *   group id; an invalid (reserved) id is silently ignored (no-op) because
 *   this function has no error-output channel; prefer
 *   `openpit_engine_set_account_group_currency` when error reporting is
 *   needed.
 */
void openpit_engine_clear_account_group_currency(
    OpenPitEngine * engine,
    OpenPitParamAccountGroupId group
);

/**
 * Releases a caller-owned account-block error.
 *
 * Contract:
 * - call exactly once per pointer returned by a block function;
 * - passing null is allowed and has no effect.
 */
void openpit_destroy_account_block_error(
    OpenPitAccountBlockError * err
);

/**
 * Returns the human-readable error message from an account-block error.
 *
 * Contract:
 * - `err` must be a valid non-null pointer;
 * - the returned view borrows from the error object and is valid while the
 *   error is alive;
 * - violating the pointer contract aborts the call.
 */
OpenPitStringView openpit_account_block_error_get_message(
    const OpenPitAccountBlockError * err
);

/**
 * Returns the variant kind of an account-block error.
 *
 * Contract:
 * - `err` must be a valid non-null pointer;
 * - this function never fails;
 * - violating the pointer contract aborts the call.
 */
OpenPitAccountBlockErrorKind openpit_account_block_error_get_kind(
    const OpenPitAccountBlockError * err
);

/**
 * Returns the offending account identifier from an account-block error.
 *
 * Contract:
 * - `err` must be a valid non-null pointer;
 * - `out_account` must be a valid non-null pointer;
 * - returns `true` when the error variant carries an account and writes it
 *   to `out_account`;
 * - returns `false` when no account is present; `out_account` is left
 *   untouched when the return value is `false`;
 * - violating the pointer contract aborts the call.
 */
bool openpit_account_block_error_get_account(
    const OpenPitAccountBlockError * err,
    OpenPitParamAccountId * out_account
);

/**
 * Returns the offending account-group identifier from an account-block error.
 *
 * Contract:
 * - `err` must be a valid non-null pointer;
 * - `out_group` must be a valid non-null pointer;
 * - returns `true` when the error variant carries a group and writes it to
 *   `out_group`;
 * - returns `false` when no group is present; `out_group` is left untouched
 *   when the return value is `false`;
 * - violating the pointer contract aborts the call.
 */
bool openpit_account_block_error_get_group(
    const OpenPitAccountBlockError * err,
    OpenPitParamAccountGroupId * out_group
);

/**
 * Releases a caller-owned configure error.
 *
 * Contract:
 * - call exactly once per pointer returned by an
 *   `openpit_engine_configure_*` function;
 * - passing null is allowed and has no effect.
 */
void openpit_destroy_configure_error(
    OpenPitConfigureError * err
);

/**
 * Returns the human-readable error message from a configure error.
 *
 * Contract:
 * - `err` must be a valid non-null pointer;
 * - the returned view borrows from the error object and is valid while the
 *   error is alive;
 * - violating the pointer contract aborts the call.
 */
OpenPitStringView openpit_configure_error_get_message(
    const OpenPitConfigureError * err
);

/**
 * Returns the variant kind of a configure error.
 *
 * Contract:
 * - `err` must be a valid non-null pointer;
 * - this function never fails;
 * - violating the pointer contract aborts the call.
 */
OpenPitConfigureErrorKind openpit_configure_error_get_kind(
    const OpenPitConfigureError * err
);

/**
 * Blocks `account` with `reason`.
 *
 * The first cause for an account wins: if the account is already blocked (by
 * an admin call or a prior kill-switch), this call is a no-op and does not
 * overwrite the stored reason. Use
 * `openpit_engine_replace_account_block_reason` to change the stored reason.
 *
 * Contract:
 * - `engine` must be a valid non-null engine pointer;
 * - `reason` is interpreted as UTF-8; an empty string is used when
 *   `reason.ptr` is null OR `reason.len` is zero; passing a null `ptr` with
 *   a non-zero `len` is caller misuse and is treated as empty (not read); an
 *   empty reason is explicitly allowed.
 */
void openpit_engine_block_account(
    OpenPitEngine * engine,
    OpenPitParamAccountId account_id,
    OpenPitStringView reason
);

/**
 * Restores a persisted account block with its original cause.
 *
 * Later pre-trade requests are rejected with that cause before any policy
 * runs. Transaction provenance is not restored, so rollback cannot remove the
 * restored cause; only `openpit_engine_unblock_account` can. User data is an
 * opaque bit pattern and refers to nothing the engine knows after restart.
 *
 * The first cause in the account's own slot wins. An occupied slot makes this
 * a successful no-op. Group and engine-wide blocks do not occupy that slot:
 * this call still inserts the account cause, which checks report before the
 * group cause and then the engine-wide cause.
 *
 * Restore on a newly built engine before pre-trade, account adjustment,
 * execution-report, drop-copy, policy-reconfiguration, or account-group work
 * can record a cause for this account, and wait for this call to return. If an
 * in-flight operation already holds a provisional cause, this succeeds without
 * replacing it; rollback may then remove it and leave the account unblocked.
 *
 * Contract:
 * - `engine` must be a valid non-null engine pointer;
 * - every non-null string pointer in `cause` must address `len` readable
 *   bytes for the duration of the call;
 * - a null string pointer is valid only when its length is zero;
 * - every string in `cause` must be valid UTF-8;
 * - `cause.code` must be a recognized reject code;
 * - on failure, if `out_error` is not null, writes a caller-owned
 *   `OpenPitParamError` pointer that MUST be released with
 *   `openpit_destroy_param_error`.
 *
 * Returns `true` when the cause was accepted, including a no-op. Returns
 * `false` and writes an `OpenPitParamError` through `out_error` for a null
 * engine, an unrecognized code, or an invalid string view or UTF-8 string.
 */
bool openpit_engine_block_account_with_cause(
    OpenPitEngine * engine,
    OpenPitParamAccountId account_id,
    OpenPitPretradeAccountBlock cause,
    OpenPitOutParamError out_error
);

/**
 * Unblocks `account`, clearing any block on it.
 *
 * Idempotent: a no-op when `account` is not blocked. Both admin blocks and
 * kill-switch blocks are cleared.
 *
 * Contract:
 * - `engine` must be a valid non-null engine pointer.
 */
void openpit_engine_unblock_account(
    OpenPitEngine * engine,
    OpenPitParamAccountId account_id
);

/**
 * Clears the engine-wide block, letting every account through again.
 *
 * A global block is raised by the engine itself, never by an admin call: a
 * kill switch reported by an execution report with no readable account, or a
 * mutation finalizer registered by a custom policy that failed, including
 * every mutation registered through `openpit_mutations_push`. This is the
 * operator's counterpart, so the engine can be returned to service once the
 * inconsistency has been investigated.
 *
 * Idempotent: a no-op when no global block is active. Accounts and account
 * groups blocked individually stay blocked; clear those with
 * `openpit_engine_unblock_account` and `openpit_engine_unblock_account_group`.
 *
 * Contract:
 * - `engine` must be a valid non-null engine pointer.
 */
void openpit_engine_unblock_all_accounts(
    OpenPitEngine * engine
);

/**
 * Replaces the stored reason of an already-blocked account.
 *
 * Unlike `openpit_engine_block_account`, which preserves the first cause, this
 * overwrites the stored cause with `reason`, leaving the account blocked.
 *
 * Contract:
 * - `engine` must be a valid non-null engine pointer;
 * - `reason` is interpreted as UTF-8; an empty string is used when
 *   `reason.ptr` is null OR `reason.len` is zero; passing a null `ptr` with
 *   a non-zero `len` is caller misuse and is treated as empty (not read); an
 *   empty reason is explicitly allowed;
 * - on failure, if `out_error` is not null, writes a caller-owned
 *   `OpenPitAccountBlockError` pointer that MUST be released with
 *   `openpit_destroy_account_block_error`;
 * - returns `false` and writes `out_error` when `engine` is null.
 *
 * Success:
 * - returns `true`; the stored reason has been replaced.
 *
 * Error:
 * - returns `false` with `OpenPitAccountBlockErrorKind_AccountNotBlocked`
 *   when `account` is not currently blocked.
 */
bool openpit_engine_replace_account_block_reason(
    OpenPitEngine * engine,
    OpenPitParamAccountId account_id,
    OpenPitStringView reason,
    OpenPitAccountBlockError ** out_error
);

/**
 * Blocks the account group `group` with `reason`.
 *
 * The first cause for a group wins: re-blocking an already-blocked group is a
 * no-op. Use `openpit_engine_replace_account_group_block_reason` to change the
 * stored reason.
 *
 * Contract:
 * - `engine` must be a valid non-null engine pointer;
 * - `group` must not be `OPENPIT_DEFAULT_ACCOUNT_GROUP`;
 * - `reason` is interpreted as UTF-8; an empty string is used when
 *   `reason.ptr` is null OR `reason.len` is zero; passing a null `ptr` with
 *   a non-zero `len` is caller misuse and is treated as empty (not read); an
 *   empty reason is explicitly allowed;
 * - on failure, if `out_error` is not null, writes a caller-owned
 *   `OpenPitAccountBlockError` pointer that MUST be released with
 *   `openpit_destroy_account_block_error`;
 * - returns `false` and writes `out_error` when `engine` is null.
 *
 * Success:
 * - returns `true`; the group is now blocked.
 *
 * Error:
 * - returns `false` with `OpenPitAccountBlockErrorKind_ReservedGroup` when
 *   `group` is the reserved default group.
 */
bool openpit_engine_block_account_group(
    OpenPitEngine * engine,
    OpenPitParamAccountGroupId group,
    OpenPitStringView reason,
    OpenPitAccountBlockError ** out_error
);

/**
 * Unblocks the account group `group`, clearing the group block.
 *
 * Idempotent: a no-op when `group` is not blocked. Accounts blocked
 * individually remain blocked.
 *
 * Contract:
 * - `engine` must be a valid non-null engine pointer;
 * - `group` must not be `OPENPIT_DEFAULT_ACCOUNT_GROUP`;
 * - on failure, if `out_error` is not null, writes a caller-owned
 *   `OpenPitAccountBlockError` pointer that MUST be released with
 *   `openpit_destroy_account_block_error`;
 * - returns `false` and writes `out_error` when `engine` is null.
 *
 * Success:
 * - returns `true`; the group is now unblocked.
 *
 * Error:
 * - returns `false` with `OpenPitAccountBlockErrorKind_ReservedGroup` when
 *   `group` is the reserved default group.
 */
bool openpit_engine_unblock_account_group(
    OpenPitEngine * engine,
    OpenPitParamAccountGroupId group,
    OpenPitAccountBlockError ** out_error
);

/**
 * Replaces the stored reason of an already-blocked account group.
 *
 * Unlike `openpit_engine_block_account_group`, which preserves the first
 * cause, this overwrites the stored cause with `reason`, leaving the group
 * blocked.
 *
 * Contract:
 * - `engine` must be a valid non-null engine pointer;
 * - `group` must not be `OPENPIT_DEFAULT_ACCOUNT_GROUP`;
 * - `reason` is interpreted as UTF-8; an empty string is used when
 *   `reason.ptr` is null OR `reason.len` is zero; passing a null `ptr` with
 *   a non-zero `len` is caller misuse and is treated as empty (not read); an
 *   empty reason is explicitly allowed;
 * - on failure, if `out_error` is not null, writes a caller-owned
 *   `OpenPitAccountBlockError` pointer that MUST be released with
 *   `openpit_destroy_account_block_error`;
 * - returns `false` and writes `out_error` when `engine` is null.
 *
 * Success:
 * - returns `true`; the stored group-block reason has been replaced.
 *
 * Error:
 * - returns `false` with `OpenPitAccountBlockErrorKind_ReservedGroup` when
 *   `group` is the reserved default group;
 * - returns `false` with `OpenPitAccountBlockErrorKind_GroupNotBlocked` when
 *   `group` is not currently blocked.
 */
bool openpit_engine_replace_account_group_block_reason(
    OpenPitEngine * engine,
    OpenPitParamAccountGroupId group,
    OpenPitStringView reason,
    OpenPitAccountBlockError ** out_error
);

/**
 * Creates a custom pre-trade policy from caller-provided callbacks.
 *
 * Contract:
 * - `name` must point to a valid, null-terminated string for the duration of
 *   the call.
 * - `policy_group_id` is the policy-group tag the engine embeds in every
 *   account adjustment outcome this policy produces. Use `0` for the default
 *   group.
 * - `check_pre_trade_start_fn`, `perform_pre_trade_check_fn`,
 *   `apply_execution_report_fn`, `apply_account_adjustment_fn`, and
 *   `retire_account_fn` may be null.
 * - A null `check_pre_trade_start_fn`, `perform_pre_trade_check_fn`, or
 *   `apply_account_adjustment_fn` means that hook accepts by default.
 * - A null `apply_execution_report_fn` means that hook returns no post-trade
 *   result.
 * - A null `retire_account_fn` means this custom policy holds no
 *   account-scoped state. A custom policy that keeps account-scoped state
 *   MUST provide it; otherwise that state silently survives retirement and a
 *   reused account id inherits it.
 * - Non-null callbacks and `free_user_data_fn` must remain callable for as
 *   long as the policy may still be used by either the caller pointer or the
 *   engine.
 * - Custom main-stage and account-adjustment callbacks can register
 *   commit/rollback mutations through their `mutations` pointer.
 * - The retirement callback and the mutations it registers run under the
 *   engine's exclusive account-state lease and must not call back into the
 *   engine.
 * - The retirement callback only verifies that its policy's account state is
 *   zero and not in use. On `Accept`, it registers every removal as a commit
 *   callback through `openpit_mutations_push` and removes nothing itself.
 *   The engine commits all registered removals only if every policy accepts;
 *   otherwise it runs every rollback and removes nothing. Deleting state
 *   directly breaks the guarantee that a refusal changes nothing.
 * - `free_user_data_fn` will be called exactly once, when the last reference
 *   to the policy is released.
 * - `user_data` is opaque to the SDK: the engine never inspects,
 *   dereferences, or frees it; it is forwarded verbatim to the registered
 *   callbacks. Lifetime, thread-safety, and meaning of the pointed-at state
 *   are entirely the caller's responsibility. Under `OpenPitSyncPolicy_None`
 *   or `OpenPitSyncPolicy_Account`, the caller serialises per-handle
 *   invocation per the SDK threading contract; under
 *   `OpenPitSyncPolicy_Full`, the caller is responsible for making any state
 *   reachable through `user_data` safe under concurrent invocation.
 *
 * Success:
 * - returns a new caller-owned policy object.
 *
 * Error:
 * - returns null when `name` is invalid;
 * - if `out_error` is not null, writes a caller-owned `OpenPitSharedString`
 *   error handle that MUST be released with `openpit_destroy_shared_string`.
 *
 * Lifetime contract:
 * - The policy stores its own copy of `name`; the caller may release the
 *   input string after this function returns.
 * - The returned pointer is owned by the caller and must be released with
 *   `openpit_destroy_pretrade_pre_trade_policy` when no longer needed.
 * - If the policy is added to the engine builder, the engine keeps its own
 *   reference, but the caller must still release the caller-owned pointer.
 * - `free_user_data_fn` runs once the last reference to the policy is
 *   released; when the engine is the final holder, it runs as part of engine
 *   destruction.
 */
OpenPitPretradePreTradePolicy * openpit_create_pretrade_custom_pre_trade_policy(
    OpenPitStringView name,
    uint16_t policy_group_id,
    OpenPitPretradePreTradePolicyCheckPreTradeStartFn check_pre_trade_start_fn,
    OpenPitPretradePreTradePolicyPerformPreTradeCheckFn perform_pre_trade_check_fn,
    OpenPitPretradePreTradePolicyApplyExecutionReportFn apply_execution_report_fn,
    OpenPitPretradePreTradePolicyApplyAccountAdjustmentFn apply_account_adjustment_fn,
    OpenPitPretradePreTradePolicyRetireAccountFn retire_account_fn,
    OpenPitPretradePreTradePolicyFreeUserDataFn free_user_data_fn,
    void * user_data,
    OpenPitOutError out_error
);

/**
 * Creates a custom pre-trade policy with explicit dry-run hooks.
 *
 * This is an additive companion to
 * `openpit_create_pretrade_custom_pre_trade_policy`: it takes the same
 * callbacks plus a dry-run variant for each pre-trade stage, placed right
 * after its normal counterpart. The dry-run callbacks reuse the SAME
 * function-pointer types as their normal counterparts -
 * `check_pre_trade_start_dry_run_fn` has the same shape as
 * `check_pre_trade_start_fn`, and `perform_pre_trade_check_dry_run_fn` the
 * same shape as `perform_pre_trade_check_fn`.
 *
 * Contract:
 * - `name` must point to a valid, null-terminated string for the duration of
 *   the call.
 * - `policy_group_id` is the policy-group tag the engine embeds in every
 *   account adjustment outcome this policy produces. Use `0` for the default
 *   group.
 * - Every callback except `free_user_data_fn` may be null; the null behavior
 *   of the normal callbacks matches
 *   `openpit_create_pretrade_custom_pre_trade_policy`.
 * - A null `retire_account_fn` means this custom policy holds no
 *   account-scoped state. A custom policy that keeps account-scoped state
 *   MUST provide it; otherwise that state silently survives retirement and a
 *   reused account id inherits it.
 * - A null `check_pre_trade_start_dry_run_fn` or
 *   `perform_pre_trade_check_dry_run_fn` leaves that dry-run hook delegating
 *   to its normal counterpart (`check_pre_trade_start_fn` /
 *   `perform_pre_trade_check_fn` respectively); pass non-null to install an
 *   explicit read-only dry-run variant.
 * - Non-null callbacks and `free_user_data_fn` must remain callable for as
 *   long as the policy may still be used by either the caller pointer or the
 *   engine.
 * - Custom main-stage and account-adjustment callbacks can register
 *   commit/rollback mutations through their `mutations` pointer.
 * - The retirement callback and the mutations it registers run under the
 *   engine's exclusive account-state lease and must not call back into the
 *   engine.
 * - The retirement callback only verifies that its policy's account state is
 *   zero and not in use. On `Accept`, it registers every removal as a commit
 *   callback through `openpit_mutations_push` and removes nothing itself.
 *   The engine commits all registered removals only if every policy accepts;
 *   otherwise it runs every rollback and removes nothing. Deleting state
 *   directly breaks the guarantee that a refusal changes nothing.
 * - `free_user_data_fn` will be called exactly once, when the last reference
 *   to the policy is released.
 * - `user_data` is opaque to the SDK: the engine never inspects,
 *   dereferences, or frees it; it is forwarded verbatim to the registered
 *   callbacks. Lifetime, thread-safety, and meaning of the pointed-at state
 *   are entirely the caller's responsibility. Under `OpenPitSyncPolicy_None`
 *   or `OpenPitSyncPolicy_Account`, the caller serialises per-handle
 *   invocation per the SDK threading contract; under
 *   `OpenPitSyncPolicy_Full`, the caller is responsible for making any state
 *   reachable through `user_data` safe under concurrent invocation.
 *
 * A dry-run reports the verdict, lock, and account adjustments the order
 * *would* produce without moving engine state. A policy whose normal hooks
 * mutate immediately (for example, a rate limiter that spends budget) MUST
 * install read-only dry-run hooks here so a dry-run leaves engine state
 * untouched.
 *
 * Success:
 * - returns a new caller-owned policy object.
 *
 * Error:
 * - returns null when `name` is invalid;
 * - if `out_error` is not null, writes a caller-owned `OpenPitSharedString`
 *   error handle that MUST be released with `openpit_destroy_shared_string`.
 *
 * Lifetime contract:
 * - The policy stores its own copy of `name`; the caller may release the
 *   input string after this function returns.
 * - The returned pointer is owned by the caller and must be released with
 *   `openpit_destroy_pretrade_pre_trade_policy` when no longer needed.
 * - If the policy is added to the engine builder, the engine keeps its own
 *   reference, but the caller must still release the caller-owned pointer.
 * - `free_user_data_fn` runs once the last reference to the policy is
 *   released; when the engine is the final holder, it runs as part of engine
 *   destruction.
 */
OpenPitPretradePreTradePolicy *
openpit_create_pretrade_custom_pre_trade_policy_with_dry_run(
    OpenPitStringView name,
    uint16_t policy_group_id,
    OpenPitPretradePreTradePolicyCheckPreTradeStartFn check_pre_trade_start_fn,
    OpenPitPretradePreTradePolicyCheckPreTradeStartFn check_pre_trade_start_dry_run_fn,
    OpenPitPretradePreTradePolicyPerformPreTradeCheckFn perform_pre_trade_check_fn,
    OpenPitPretradePreTradePolicyPerformPreTradeCheckFn perform_pre_trade_check_dry_run_fn,
    OpenPitPretradePreTradePolicyApplyExecutionReportFn apply_execution_report_fn,
    OpenPitPretradePreTradePolicyApplyAccountAdjustmentFn apply_account_adjustment_fn,
    OpenPitPretradePreTradePolicyRetireAccountFn retire_account_fn,
    OpenPitPretradePreTradePolicyFreeUserDataFn free_user_data_fn,
    void * user_data,
    OpenPitOutError out_error
);

/**
 * Destroys the caller-owned pointer for a pre-trade policy.
 *
 * Lifetime contract:
 * - Call this exactly once for each pointer that was returned to the caller
 *   by a custom policy create function.
 * - After this call the pointer is no longer valid.
 * - Passing a null pointer is allowed and has no effect.
 * - This function always succeeds.
 * - If the policy was previously added to the engine builder, the engine
 *   keeps its own reference and may continue using the policy.
 * - Destroying this caller-owned pointer does not remove the policy from the
 *   engine.
 */
void openpit_destroy_pretrade_pre_trade_policy(
    OpenPitPretradePreTradePolicy * policy
);

/**
 * Returns the stable policy name for a pre-trade policy pointer.
 *
 * Contract:
 * - This function never fails.
 * - `policy` must be a valid non-null pointer.
 * - The returned view does not own memory.
 * - The view remains valid while the policy object is alive and its name is
 *   not changed.
 * - Passing an invalid pointer aborts the call.
 */
OpenPitStringView openpit_pretrade_pre_trade_policy_get_name(
    const OpenPitPretradePreTradePolicy * policy
);

/**
 * Adds a pre-trade policy to the engine builder.
 *
 * Contract:
 * - `builder` must be a valid engine builder pointer.
 * - `policy` must be a valid non-null pre-trade policy pointer.
 * - `instance` supplies the registration name and mode. Register a policy
 *   that keeps its own state (Spot Funds, the rate limit, the P&L bounds
 *   kill switch, a custom policy that holds funds or counts) in
 *   `OPENPIT_PRETRADE_RULE_MODE_REJECT` mode; \ref
 *   OpenPitPolicyInstance::mode says what a review mode discards.
 *
 * Success:
 * - returns `true` and the builder retains its own reference to the policy.
 *
 * Error:
 * - returns `false` when the builder or policy cannot be used;
 * - if `out_error` is not null, writes a caller-owned `OpenPitSharedString`
 *   error handle that MUST be released with `openpit_destroy_shared_string`.
 *
 * Lifetime contract:
 * - The engine builder retains its own reference to the policy object.
 * - The caller still owns the passed pointer and must release that local
 *   pointer separately with `openpit_destroy_pretrade_pre_trade_policy` when
 *   it is no longer needed.
 */
bool openpit_engine_builder_add_pre_trade_policy(
    OpenPitEngineBuilder * builder,
    OpenPitPretradePreTradePolicy * policy,
    const OpenPitPolicyInstance * instance,
    OpenPitOutError out_error
);

/**
 * Registers one commit/rollback mutation in the provided collector.
 *
 * Contract:
 * - `mutations` must be a valid non-null callback-scoped pointer.
 * - `commit_fn` and `rollback_fn` must remain callable until one of them is
 *   executed.
 * - `user_data` is passed to both callbacks.
 * - Except during account retirement, apply tentative state before
 *   registration. Pre-trade and drop-copy finalization each run exactly one
 *   callback per mutation, when the caller commits or rolls back the
 *   returned handle. A fatal drop-copy evaluation reject runs every
 *   collected `rollback_fn` instead, including mutations whose `commit_fn`
 *   was not reached.
 * - For account retirement, do not remove state before registration. Inside
 *   `openpit_engine_retire_account`, `commit_fn` applies the removal for the
 *   first time and `rollback_fn` has nothing to undo. That call finalizes
 *   the mutations itself and returns no handle.
 * - Neither callback may fail. A failure reported by either one never fails
 *   the void commit or rollback call; it arms the engine kill switch. A
 *   mutation registered here is a custom-policy mutation, so that kill
 *   switch blocks EVERY account until an operator calls
 *   `openpit_engine_unblock_all_accounts`. See `OpenPitMutationFn`.
 * - After the executed callback returns, `free_fn` is called exactly once
 *   when provided.
 * - If neither callback runs (for example collector drop), only `free_fn`
 *   runs exactly once when provided.
 *
 * Error:
 * - returns `false` when `mutations` is null or invalid;
 * - if `out_error` is not null, writes a caller-owned `OpenPitSharedString`
 *   error handle that MUST be released with `openpit_destroy_shared_string`.
 */
bool openpit_mutations_push(
    OpenPitMutations * mutations,
    OpenPitMutationFn commit_fn,
    OpenPitMutationFn rollback_fn,
    void * user_data,
    OpenPitMutationFreeFn free_fn,
    OpenPitOutError out_error
);

/**
 * Adds the built-in order-size limit policy to the engine builder.
 *
 * Contract:
 * - A null or already-consumed `builder` is a handled error.
 * - `policy_group_id` assigns the policy to a policy group (pass `0` for the
 *   default group).
 * - `instance` supplies the registration name and mode. Register a policy
 *   that keeps its own state (Spot Funds, the rate limit, the P&L bounds
 *   kill switch, a custom policy that holds funds or counts) in
 *   `OPENPIT_PRETRADE_RULE_MODE_REJECT` mode; \ref
 *   OpenPitPolicyInstance::mode says what a review mode discards.
 * - Every axis may be empty (null `broker`, zero array lengths). The policy
 *   then admits every order and can be configured later through
 *   `openpit_engine_configure_order_size_limit`.
 * - A pointer may be null when its array length is zero.
 * - Each non-null `asset` string view must contain UTF-8 and a valid asset
 *   for the call to succeed.
 * - Each optional cap with `is_set == true` must contain a valid value. When
 *   `is_set == false`, its `value` field is ignored. Every limit must set at
 *   least one cap.
 *
 * # Safety
 *
 * - A non-null `builder` must be properly aligned and point to a live,
 *   initialized engine builder for the duration of the call.
 * - A non-null `broker` must be properly aligned and point to one
 *   initialized, readable barrier for the duration of the call.
 * - When an array length is greater than zero, its pointer must be non-null,
 *   properly aligned, and point to that many initialized, readable entries
 *   for the duration of the call.
 * - Every optional wrapper's `is_set` field in each supplied barrier must
 *   hold a valid `bool` value.
 * - Each non-null `asset` string-view pointer must point to `len`
 *   initialized, readable bytes for the duration of the call.
 * - `out_error` may be null; otherwise it must be properly aligned and point
 *   to writable storage for an `OpenPitSharedString` handle.
 *
 * Success:
 * - returns `true`; the builder retains the policy.
 *
 * Error:
 * - returns `false` when the builder is null or already consumed, when any
 *   limit has no cap, when an asset or `(account_id, asset)` key is
 *   duplicated within its axis, or when argument parsing fails;
 * - if `out_error` is not null, writes a caller-owned `OpenPitSharedString`
 *   error handle that MUST be released with `openpit_destroy_shared_string`.
 */
bool openpit_engine_builder_add_builtin_order_size_limit_policy(
    OpenPitEngineBuilder * builder,
    uint16_t policy_group_id,
    const OpenPitPretradePoliciesOrderSizeBrokerBarrier * broker,
    const OpenPitPretradePoliciesOrderSizeAssetBarrier * asset,
    size_t asset_len,
    const OpenPitPretradePoliciesOrderSizeAccountAssetBarrier * account_asset,
    size_t account_asset_len,
    const OpenPitPolicyInstance * instance,
    OpenPitOutError out_error
);

/**
 * Retunes the built-in order-size limit policy registered under `name`.
 *
 * This is a partial update (PATCH) at the axis level: each axis is replaced
 * wholesale only when its `has_*` flag is `true`, mirroring the replace-shaped
 * settings setters. Every axis may be empty (null `broker`, zero array
 * lengths). Clearing every axis is valid; the policy then admits every order
 * and can be configured again through this function.
 *
 * Contract:
 * - A null `engine` is a handled error.
 * - `name` selects the policy and is interpreted as UTF-8. A built-in policy
 *   added via `openpit_engine_builder_add_builtin_order_size_limit_policy`
 *   registers under its fixed name `"OrderSizeLimitPolicy"`, so pass that
 *   string here.
 * - When `has_broker` is `true`, the broker barrier is set to `*broker` when
 *   `broker` is non-null, or cleared when `broker` is null.
 * - When `has_asset` is `true`, the per-asset axis is replaced by the
 *   `asset_len` entries at `asset`.
 * - When `has_account_asset` is `true`, the per-(account, asset) axis is
 *   replaced by the `account_asset_len` entries at `account_asset`.
 * - A `has_*` flag set to `false` leaves that axis untouched and ignores the
 *   corresponding pointer and length. A zero array length clears a touched
 *   axis; its pointer may be null.
 * - Each non-null `asset` view must contain UTF-8 and a valid asset for the
 *   call to succeed.
 * - Each optional cap with `is_set == true` must contain a valid value. When
 *   `is_set == false`, its `value` field is ignored. Every supplied limit
 *   must set at least one cap.
 *
 * # Safety
 *
 * - A non-null `engine` must be properly aligned and point to a live,
 *   initialized engine for the duration of the call.
 * - Every `has_*` argument must hold a valid `bool` value.
 * - When `name.ptr` is non-null, it must point to `name.len` initialized,
 *   readable bytes for the duration of the call.
 * - When `has_broker` is `true`, a non-null `broker` must be properly
 *   aligned and point to one initialized, readable barrier for the duration
 *   of the call.
 * - When `has_asset` is `true` and `asset_len` is greater than zero, `asset`
 *   must be non-null, properly aligned, and point to that many initialized,
 *   readable entries for the duration of the call.
 * - When `has_account_asset` is `true` and `account_asset_len` is greater
 *   than zero, `account_asset` must be non-null, properly aligned, and point
 *   to that many initialized, readable entries for the duration of the call.
 * - Every optional wrapper's `is_set` field in each supplied barrier must
 *   hold a valid `bool` value.
 * - Each non-null `asset` string-view pointer must point to `len`
 *   initialized, readable bytes for the duration of the call.
 * - `out_error` may be null; otherwise it must be properly aligned and point
 *   to writable storage for an `OpenPitConfigureError` pointer.
 *
 * Success:
 * - returns `true`; the new limits apply from the next order onward.
 *
 * Error:
 * - returns `false`; if `out_error` is non-null, writes a caller-owned
 *   `OpenPitConfigureError` (release with
 *   `openpit_destroy_configure_error`).
 * - A supplied limit with neither cap set, a duplicate asset key, or a
 *   duplicate `(account_id, asset)` key is rejected.
 * - a null `engine` returns `false` and, when `out_error` is non-null,
 *   writes a caller-owned `OpenPitConfigureError` (`Validation`) that must
 *   be released with `openpit_destroy_configure_error`.
 */
bool openpit_engine_configure_order_size_limit(
    OpenPitEngine * engine,
    OpenPitStringView name,
    const OpenPitPretradePoliciesOrderSizeBrokerBarrier * broker,
    bool has_broker,
    const OpenPitPretradePoliciesOrderSizeAssetBarrier * asset,
    size_t asset_len,
    bool has_asset,
    const OpenPitPretradePoliciesOrderSizeAccountAssetBarrier * account_asset,
    size_t account_asset_len,
    bool has_account_asset,
    OpenPitConfigureError ** out_error
);

/**
 * Adds the built-in order-validation policy to the engine builder.
 *
 * Contract:
 * - `builder` must be a valid engine builder pointer.
 * - `policy_group_id` assigns the policy to a policy group (pass `0` for
 *   default).
 * - `instance` supplies the registration name and mode. Register a policy
 *   that keeps its own state (Spot Funds, the rate limit, the P&L bounds
 *   kill switch, a custom policy that holds funds or counts) in
 *   `OPENPIT_PRETRADE_RULE_MODE_REJECT` mode; \ref
 *   OpenPitPolicyInstance::mode says what a review mode discards.
 *
 * Success:
 * - returns `true`; the builder retains the policy.
 *
 * Error:
 * - returns `false` when the builder is null or already consumed;
 * - if `out_error` is not null, writes a caller-owned `OpenPitSharedString`
 *   error handle that MUST be released with `openpit_destroy_shared_string`.
 */
bool openpit_engine_builder_add_builtin_order_validation_policy(
    OpenPitEngineBuilder * builder,
    uint16_t policy_group_id,
    const OpenPitPolicyInstance * instance,
    OpenPitOutError out_error
);

/**
 * Adds the built-in P&L bounds kill-switch policy to the engine builder.
 *
 * Barrier keys include the mode: (settlement asset, mode) for broker barriers
 * and (account, settlement asset, mode) for account barriers.
 *
 * When the policy is registered in Reject mode (the default), a Reject barrier
 * breach rejects the order and blocks the account in pre-trade, and blocks the
 * account on an execution report. In a review-mode registration, the same
 * breach yields a pre-trade mark of the instance's mode for an unconfirmed
 * order without blocking on either path. Review barrier breaches yield
 * pre-trade marks for unconfirmed orders without blocking the account.
 *
 * A missing required order field rejects the order; a missing required
 * execution-report field or P&L that cannot be computed blocks the account.
 * Both apply in every mode, review modes included.
 *
 * Contract:
 * - `builder` must be a valid engine builder pointer.
 * - `policy_group_id` assigns the policy to a policy group (pass `0` for
 *   default).
 * - `instance` supplies the registration name and mode. Register a policy
 *   that keeps its own state (Spot Funds, the rate limit, the P&L bounds
 *   kill switch, a custom policy that holds funds or counts) in
 *   `OPENPIT_PRETRADE_RULE_MODE_REJECT` mode; \ref
 *   OpenPitPolicyInstance::mode says what a review mode discards.
 * - At least one barrier must be provided: `broker_len > 0` or `account_len
 *   > 0`.
 * - When a length is greater than zero the corresponding pointer must point
 *   to that many readable entries.
 * - Each `settlement_asset` string view inside an array entry must be valid
 *   for the duration of the call.
 *
 * Success:
 * - returns `true`; the builder retains the policy.
 *
 * Error:
 * - returns `false` when the builder is null or already consumed, when no
 *   barrier is configured, or when argument parsing fails;
 * - an invalid mode, a duplicate (key, mode), or conflicting `initial_pnl`
 *   seeds for one (account, settlement asset) also fail the call;
 * - if `out_error` is not null, writes a caller-owned `OpenPitSharedString`
 *   error handle that MUST be released with `openpit_destroy_shared_string`.
 */
bool openpit_engine_builder_add_builtin_pnl_bounds_killswitch_policy(
    OpenPitEngineBuilder * builder,
    uint16_t policy_group_id,
    const OpenPitPretradePoliciesPnlBoundsBarrier * broker,
    size_t broker_len,
    const OpenPitPretradePoliciesPnlBoundsAccountBarrier * account,
    size_t account_len,
    const OpenPitPolicyInstance * instance,
    OpenPitOutError out_error
);

/**
 * Retunes the built-in P&L bounds kill-switch policy registered under `name`.
 *
 * This is a partial update (PATCH) at the axis level: each axis is replaced
 * wholesale only when its `has_*` flag is `true`, mirroring the replace-shaped
 * settings setters. Runtime account barriers use a dedicated update DTO with
 * no `initial_pnl`; accumulated P&L is preserved.
 *
 * See `openpit_engine_builder_add_builtin_pnl_bounds_killswitch_policy` for
 * how barrier breaches are handled.
 *
 * Contract:
 * - `engine` must be a valid non-null engine pointer.
 * - `name` selects the policy; it is interpreted as UTF-8. A built-in policy
 *   added via
 *   `openpit_engine_builder_add_builtin_pnl_bounds_killswitch_policy`
 *   registers under its fixed name `"PnlBoundsKillSwitchPolicy"`, so pass
 *   that string here.
 * - When `has_broker` is `true`, the broker axis is replaced by the
 *   `broker_len` entries at `broker` (a length of zero clears it, subject to
 *   the policy's "at least one barrier" rule).
 * - When `has_account` is `true`, the account+asset axis is replaced by the
 *   `account_len` entries at `account`.
 * - Each `settlement_asset` view must be valid for the duration of the call.
 * - A `has_*` flag set to `false` leaves that axis untouched.
 * - Both 0 and 1 mean Reject. A mode above 3 or a duplicate (key, mode)
 *   fails the whole call with `Validation` and leaves the previous barriers
 *   in place.
 *
 * Success:
 * - returns `true`; the new barriers apply from the next check onward.
 *
 * Error:
 * - returns `false`; if `out_error` is non-null, writes a caller-owned
 *   `OpenPitConfigureError` (release with
 *   `openpit_destroy_configure_error`).
 * - a null `engine` returns `false` and, when `out_error` is non-null,
 *   writes a caller-owned `OpenPitConfigureError` (`Validation`) that must
 *   be released with `openpit_destroy_configure_error`.
 */
bool openpit_engine_configure_pnl_bounds_killswitch(
    OpenPitEngine * engine,
    OpenPitStringView name,
    const OpenPitPretradePoliciesPnlBoundsBarrier * broker,
    size_t broker_len,
    bool has_broker,
    const OpenPitPretradePoliciesPnlBoundsAccountBarrierUpdate * account,
    size_t account_len,
    bool has_account,
    OpenPitConfigureError ** out_error
);

/**
 * Force-sets the live accumulated P&L for a `(account_id, settlement_asset)`
 * entry of the P&L bounds kill-switch policy registered under `name`.
 *
 * This is an absolute assignment, deliberately distinct from
 * `openpit_engine_configure_pnl_bounds_killswitch`: that function retunes the
 * bounds and never touches accumulated P&L, whereas this overwrites the live
 * accumulator. The entry is created if it does not exist yet. The new value is
 * evaluated against the live bounds from the next check onward.
 *
 * Contract:
 * - `engine` must be a valid non-null engine pointer.
 * - `name` selects the policy; it is interpreted as UTF-8. A built-in policy
 *   added via
 *   `openpit_engine_builder_add_builtin_pnl_bounds_killswitch_policy`
 *   registers under its fixed name `"PnlBoundsKillSwitchPolicy"`, so pass
 *   that string here.
 * - `settlement_asset` must be valid for the duration of the call.
 * - `pnl` is the absolute value the entry is set to.
 *
 * Success:
 * - returns `true`; the new accumulated P&L applies from the next check
 *   onward.
 *
 * Error:
 * - returns `false`; if `out_error` is non-null, writes a caller-owned
 *   `OpenPitConfigureError` (release with
 *   `openpit_destroy_configure_error`).
 * - a null `engine` returns `false` and, when `out_error` is non-null,
 *   writes a caller-owned `OpenPitConfigureError` (`Validation`) that must
 *   be released with `openpit_destroy_configure_error`.
 */
bool openpit_engine_configure_pnl_bounds_killswitch_set_account_pnl(
    OpenPitEngine * engine,
    OpenPitStringView name,
    OpenPitParamAccountId account_id,
    OpenPitStringView settlement_asset,
    OpenPitParamPnl pnl,
    OpenPitConfigureError ** out_error
);

/**
 * Adds the built-in rate-limit policy to the engine builder.
 *
 * Contract:
 * - `builder` must be a valid engine builder pointer.
 * - `policy_group_id` assigns the policy to a policy group (pass `0` for
 *   default).
 * - `instance` supplies the registration name and mode. Register a policy
 *   that keeps its own state (Spot Funds, the rate limit, the P&L bounds
 *   kill switch, a custom policy that holds funds or counts) in
 *   `OPENPIT_PRETRADE_RULE_MODE_REJECT` mode; \ref
 *   OpenPitPolicyInstance::mode says what a review mode discards.
 * - Every axis may be empty (zero lengths, pointers may be null). The policy
 *   then admits every order and can be configured later through
 *   `openpit_engine_configure_rate_limit`.
 * - When a length is greater than zero the corresponding pointer must point
 *   to that many readable entries.
 * - Each `settlement_asset` string view inside an array entry must be valid
 *   for the duration of the call.
 * - Each barrier's `mode` is 0 or 1 for Reject, 2 for ReviewWithHold, or 3
 *   for ReviewWithoutHold; values greater than 3 are an error.
 * - Broker barriers are an array keyed by mode. Other axes are keyed by
 *   their target and mode. A repeated (key, mode) within one call fails the
 *   whole call and leaves the settings unchanged.
 *
 * Success:
 * - returns `true`; the builder retains the policy.
 *
 * Error:
 * - returns `false` when the builder is null or already consumed, or when
 *   argument parsing fails;
 * - if `out_error` is not null, writes a caller-owned `OpenPitSharedString`
 *   error handle that MUST be released with `openpit_destroy_shared_string`.
 */
bool openpit_engine_builder_add_builtin_rate_limit_policy(
    OpenPitEngineBuilder * builder,
    uint16_t policy_group_id,
    const OpenPitPretradePoliciesRateLimitBrokerBarrier * broker,
    size_t broker_len,
    const OpenPitPretradePoliciesRateLimitAssetBarrier * asset,
    size_t asset_len,
    const OpenPitPretradePoliciesRateLimitAccountBarrier * account,
    size_t account_len,
    const OpenPitPretradePoliciesRateLimitAccountAssetBarrier * account_asset,
    size_t account_asset_len,
    const OpenPitPolicyInstance * instance,
    OpenPitOutError out_error
);

/**
 * Retunes the built-in rate-limit policy registered under `name`.
 *
 * This is a partial update (PATCH): each axis is touched only when its `has_*`
 * flag is `true`. A touched axis is replaced wholesale - barriers can be added
 * and removed at runtime. A (key, mode) that survives the replacement keeps
 * its live counter (no reset). An empty axis (`len` 0 with `has_*` true)
 * clears every mode on that axis. Clearing every axis is valid; the policy
 * then admits every order and can be configured again through this function.
 *
 * Clearing an account or account+asset key retains its stored sliding log,
 * even when every axis becomes empty; re-adding that key counts orders still
 * within its window. Re-added broker and asset barriers start fresh windows.
 *
 * Contract:
 * - `engine` must be a valid non-null engine pointer.
 * - `name` selects the policy; it is interpreted as UTF-8. A built-in policy
 *   added via `openpit_engine_builder_add_builtin_rate_limit_policy`
 *   registers under its fixed name `"RateLimitPolicy"`, so pass that string
 *   here.
 * - When `has_broker`/`has_asset`/`has_account`/`has_account_asset` is
 *   `true`, the matching pointer must point to `*_len` readable entries (a
 *   length of zero clears that axis and allows a null pointer). Each
 *   `settlement_asset` view must be valid for the duration of the call.
 * - A `has_*` flag set to `false` leaves that axis untouched regardless of
 *   the pointer/length arguments.
 * - Each barrier's `mode` is 0 or 1 for Reject, 2 for ReviewWithHold, or 3
 *   for ReviewWithoutHold; values greater than 3 are a Validation error.
 * - Broker barriers are an array keyed by mode. Other axes are keyed by
 *   their target and mode. A repeated (key, mode) within one call fails the
 *   whole call with Validation and leaves the settings unchanged.
 *
 * Success:
 * - returns `true`; the new limits apply from the next order onward,
 *   retaining counters for surviving keys.
 *
 * Error:
 * - returns `false`; if `out_error` is non-null, writes a caller-owned
 *   `OpenPitConfigureError` (release with `openpit_destroy_configure_error`)
 *   describing the unknown policy, settings-type mismatch, or rejected
 *   update.
 * - a null `engine` returns `false` and, when `out_error` is non-null,
 *   writes a caller-owned `OpenPitConfigureError` (`Validation`) that must
 *   be released with `openpit_destroy_configure_error`.
 */
bool openpit_engine_configure_rate_limit(
    OpenPitEngine * engine,
    OpenPitStringView name,
    const OpenPitPretradePoliciesRateLimitBrokerBarrier * broker,
    size_t broker_len,
    bool has_broker,
    const OpenPitPretradePoliciesRateLimitAssetBarrier * asset,
    size_t asset_len,
    bool has_asset,
    const OpenPitPretradePoliciesRateLimitAccountBarrier * account,
    size_t account_len,
    bool has_account,
    const OpenPitPretradePoliciesRateLimitAccountAssetBarrier * account_asset,
    size_t account_asset_len,
    bool has_account_asset,
    OpenPitConfigureError ** out_error
);

/**
 * Adds the built-in review-rule policy to the engine builder.
 *
 * Contract:
 * - A null or already-consumed `builder` is a handled error.
 * - `policy_group_id` assigns the policy group; pass 0 for the default
 *   group.
 * - `instance` supplies the registration name and mode. Register a policy
 *   that keeps its own state (Spot Funds, the rate limit, the P&L bounds
 *   kill switch, a custom policy that holds funds or counts) in
 *   `OPENPIT_PRETRADE_RULE_MODE_REJECT` mode; \ref
 *   OpenPitPolicyInstance::mode says what a review mode discards.
 * - Null `global` means no global rule. Empty array levels contain no rules.
 *   An empty policy admits orders and may be configured later.
 * - `has_instruments == false` covers all instruments, ignoring pointer and
 *   length. Otherwise the list must be nonempty, contain complete instrument
 *   pairs, and have no duplicates. Group and account keys must be distinct.
 *
 * # Safety
 *
 * - A non-null `builder` must point to a live, aligned, initialized builder.
 * - Non-null `global` and `instance` must point to aligned, initialized,
 *   readable values for the call; instance name bytes must be readable.
 * - Arrays with nonzero lengths must be non-null, aligned, initialized and
 *   readable for their lengths. This includes each exact instrument array.
 * - All supplied bool fields must contain valid bool values. Each non-null
 *   instrument string view must point to its length of readable bytes.
 * - `out_error` may be null; otherwise it must point to aligned, writable
 *   storage for an `OpenPitSharedString` handle.
 *
 * Success:
 * - Returns true; the builder retains the policy with owned rules.
 *
 * Error:
 * - Returns false on invalid rules, parsing, instance or builder errors;
 *   nothing is registered. If `out_error` is non-null, writes a caller-owned
 *   error handle; release it with `openpit_destroy_shared_string`.
 */
bool openpit_engine_builder_add_builtin_review_rule_policy(
    OpenPitEngineBuilder * builder,
    uint16_t policy_group_id,
    const OpenPitPretradePoliciesReviewRuleGlobalRule * global,
    const OpenPitPretradePoliciesReviewRuleAccountGroupRule * account_group_rules,
    size_t account_group_rules_len,
    const OpenPitPretradePoliciesReviewRuleAccountRule * account_rules,
    size_t account_rules_len,
    const OpenPitPolicyInstance * instance,
    OpenPitOutError out_error
);

/**
 * Updates the named review-rule policy, replacing each supplied level.
 *
 * Contract:
 * - A null `engine` is a handled error. `name` must be UTF-8 and selects the
 *   registration name (the default is "ReviewRulePolicy").
 * - False `has_*` keeps that level, ignoring its pointer and length.
 * - True `has_global` with null `global` clears the global rule. A supplied
 *   array level replaces that whole level; length zero clears it.
 * - Instrument filters and distinct keys follow the registration contract.
 *   Parsing and validation are atomic across all supplied levels.
 *
 * # Safety
 *
 * - A non-null `engine` must point to a live, aligned, initialized engine.
 * - All bool arguments and supplied bool fields must hold valid bool values.
 * - Non-null `name.ptr` must point to `name.len` readable bytes for the
 *   call.
 * - When its `has_*` is true, non-null `global` must point to one readable,
 *   aligned, initialized rule. Array levels of nonzero length must point to
 *   that many readable, aligned, initialized rules. Each exact instrument
 *   array and its string views must remain readable for the call.
 * - `out_error` may be null; otherwise it must point to aligned, writable
 *   storage for an `OpenPitConfigureError` pointer.
 *
 * Success:
 * - Returns true; the new rules apply to subsequent orders.
 *
 * Error:
 * - Returns false without changing settings. Parsing or rule errors return
 *   Validation; unknown names and settings type mismatches retain their
 *   kind.
 * - If `out_error` is non-null, writes a caller-owned error; release it with
 *   `openpit_destroy_configure_error`.
 */
bool openpit_engine_configure_review_rule(
    OpenPitEngine * engine,
    OpenPitStringView name,
    const OpenPitPretradePoliciesReviewRuleGlobalRule * global,
    bool has_global,
    const OpenPitPretradePoliciesReviewRuleAccountGroupRule * account_group_rules,
    size_t account_group_rules_len,
    bool has_account_group_rules,
    const OpenPitPretradePoliciesReviewRuleAccountRule * account_rules,
    size_t account_rules_len,
    bool has_account_rules,
    OpenPitConfigureError ** out_error
);

/**
 * Adds the built-in spot funds policy to the engine builder.
 *
 * Contract:
 * - `builder` must be a valid engine builder pointer.
 * - `market_data` is a borrowed market-data service handle or null. Null
 *   disables market orders entirely (limit-only mode): they are rejected
 *   with `UnsupportedOrderType`. A non-null handle enables market orders;
 *   the policy reads live quotes from the supplied market-data service.
 * - `market_slippage_bps` is a pointer to a `u16` or null. When
 *   `market_data` is non-null it MUST be non-null too (otherwise this is a
 *   configuration error and the call fails). The value is the worst-case
 *   global slippage in basis points (1 bps = 0.01%). Range validation is
 *   performed by the core engine.
 * - `pricing_source` selects the base price: `0` = Mark, `1` = BookTop.
 * - `instrument_overrides` / `overrides_len` describe a contiguous array of
 *   slippage overrides; pass null + 0 for none. Each entry uses an explicit
 *   tagged target matching `Instrument`, `InstrumentAccount`, or
 *   `InstrumentAccountGroup`. An unknown tag fails the call. An entry with
 *   `has_slippage_bps == false` is ignored. Slippage resolves account ->
 *   account group -> instrument -> global per order.
 * - `policy_group_id` tags the policy instance.
 * - `instance` supplies the registration name and mode. Register a policy
 *   that keeps its own state (Spot Funds, the rate limit, the P&L bounds
 *   kill switch, a custom policy that holds funds or counts) in
 *   `OPENPIT_PRETRADE_RULE_MODE_REJECT` mode; \ref
 *   OpenPitPolicyInstance::mode says what a review mode discards.
 *
 * Mismatch guard: when `market_data` is non-null and the engine is
 * multi-threaded (`Full` or `Account` sync mode) but the market-data service
 * was built in no-sync (`None`, no-op locks) mode, this call fails with a
 * descriptive error. A no-sync engine accepts both no-sync and full-sync MD
 * services.
 *
 * Success: returns `true`; the builder retains the policy.
 *
 * Error: returns `false`. If `out_error` is non-null, writes a caller-owned
 * `OpenPitSharedString` error handle (release with
 * `openpit_destroy_shared_string`).
 */
bool openpit_engine_builder_add_builtin_spot_funds_policy(
    OpenPitEngineBuilder * builder,
    const OpenPitMarketDataService * market_data,
    const uint16_t * market_slippage_bps,
    uint8_t pricing_source,
    const OpenPitPretradePoliciesSpotFundsOverride * instrument_overrides,
    size_t overrides_len,
    uint16_t policy_group_id,
    const OpenPitPolicyInstance * instance,
    OpenPitOutError out_error
);

/**
 * Adds the built-in spot-funds policy with account P&L bounds.
 *
 * This entry point builds the regular `SpotFundsPolicy` and configures only
 * its realized P&L bounds. The policy keeps its stable built-in name
 * `"SpotFundsPolicy"`; no separate policy namespace is created. It seeds the
 * funds-limit axis as `TrackOnly` and market pricing as `Mark` / 0 bps / no
 * overrides; tune those regular spot-funds knobs after build with
 * `openpit_engine_configure_spot_funds`.
 *
 * Contract:
 * - `builder` must be a valid engine builder pointer.
 * - `market_data` is a borrowed market-data service handle or null. A null
 *   handle is accepted, but any controlled account that later needs FX to
 *   compute P&L will be blocked by the core policy fail-safe.
 * - At least one barrier must be provided across `global`, `account_group`,
 *   or `account`.
 * - `global` points to `global_len` barriers; zero length means none. Every
 *   non-empty array must be non-null.
 * - Each barrier accepts mode 0 or 1 (Reject), 2 (ReviewWithHold), or 3
 *   (ReviewWithoutHold); unknown values are errors.
 * - Repeated global modes, (group, mode), or (account, mode) fail the call
 *   through `out_error`; the duplicate message names the mode.
 * - Each `currency` string view inside a barrier must be valid for the
 *   duration of the call.
 * - Barrier configuration never seeds or resets live account P&L.
 * - `instance` supplies the registration name and mode. Register a policy
 *   that keeps its own state (Spot Funds, the rate limit, the P&L bounds
 *   kill switch, a custom policy that holds funds or counts) in
 *   `OPENPIT_PRETRADE_RULE_MODE_REJECT` mode; \ref
 *   OpenPitPolicyInstance::mode says what a review mode discards.
 *
 * Success / error: mirrors
 * `openpit_engine_builder_add_builtin_spot_funds_policy`.
 */
bool openpit_engine_builder_add_builtin_spot_funds_pnl_bounds_killswitch_policy(
    OpenPitEngineBuilder * builder,
    const OpenPitMarketDataService * market_data,
    uint16_t policy_group_id,
    const OpenPitPretradePoliciesSpotFundsPnlBoundsBarrier * global,
    size_t global_len,
    const OpenPitPretradePoliciesSpotFundsPnlBoundsAccountGroupBarrier * account_group,
    size_t account_group_len,
    const OpenPitPretradePoliciesSpotFundsPnlBoundsAccountBarrier * account,
    size_t account_len,
    const OpenPitPolicyInstance * instance,
    OpenPitOutError out_error
);

/**
 * Retunes the built-in spot-funds policy registered under `name`.
 *
 * This is a partial update (PATCH): the global slippage, pricing source, and
 * each supplied override are applied only when their corresponding `has_*`
 * flag is `true`. The market-data service handle is fixed at build time and
 * cannot be changed here; this function only tunes the slippage / pricing
 * cascade that lives in the settings cell.
 *
 * Concurrency: caller-guaranteed exclusive in every mode, including
 * `OpenPitSyncPolicy_Full`. No other engine call may be in flight, including
 * custom callbacks. Debug builds detect overlap; release builds do not wait.
 *
 * Contract:
 * - `engine` must be a valid non-null engine pointer.
 * - `name` selects the policy; it is interpreted as UTF-8. A built-in policy
 *   added via `openpit_engine_builder_add_builtin_spot_funds_policy`
 *   registers under its fixed name `"SpotFundsPolicy"`, so pass that string
 *   here.
 * - When `has_global_slippage_bps` is `true`, the global slippage is set to
 *   `global_slippage_bps`.
 * - When `has_pricing_source` is `true`, the pricing source is set from
 *   `pricing_source` (`0` = Mark, `1` = BookTop).
 * - When `has_overrides` is `true`, each of the `overrides_len` entries at
 *   `instrument_overrides` is applied via insert-or-clear: an entry with
 *   `has_slippage_bps == false` clears any override at its explicit tagged
 *   target. Unknown target tags fail the call.
 * - A `has_*` flag set to `false` leaves that dimension untouched.
 *
 * Success:
 * - returns `true`; the new cascade applies from the next market order
 *   onward.
 *
 * Error:
 * - returns `false`; if `out_error` is non-null, writes a caller-owned
 *   `OpenPitConfigureError` (release with
 *   `openpit_destroy_configure_error`).
 * - a null `engine` returns `false` and, when `out_error` is non-null,
 *   writes a caller-owned `OpenPitConfigureError` (`Validation`) that must
 *   be released with `openpit_destroy_configure_error`.
 */
bool openpit_engine_configure_spot_funds(
    OpenPitEngine * engine,
    OpenPitStringView name,
    uint16_t global_slippage_bps,
    bool has_global_slippage_bps,
    uint8_t pricing_source,
    bool has_pricing_source,
    const OpenPitPretradePoliciesSpotFundsOverride * instrument_overrides,
    size_t overrides_len,
    bool has_overrides,
    OpenPitConfigureError ** out_error
);

/**
 * Retunes the realized P&L bounds of the built-in spot-funds policy registered
 * under `name`.
 *
 * Concurrency: caller-guaranteed exclusive in every mode, including
 * `OpenPitSyncPolicy_Full`. No other engine call may be in flight, including
 * custom callbacks. Debug builds detect overlap; release builds do not wait.
 *
 * Contract:
 * - `engine` must be a valid non-null engine pointer.
 * - `name` selects the policy; it is interpreted as UTF-8. A built-in policy
 *   added via
 *   openpit_engine_builder_add_builtin_spot_funds_pnl_bounds_killswitch_policy
 *   registers under its fixed name `"SpotFundsPolicy"`, so pass that string
 *   here.
 * - This is a partial update (PATCH): each of the three tiers (global,
 *   `account_group`, `account`) is replaced only when its `has_*` flag is
 *   `true`; a `has_*` flag set to `false` leaves that tier unchanged.
 * - `has_global == false` ignores `global` and `global_len`. When true,
 *   `global_len == 0` clears all global modes; otherwise the array replaces
 *   all global modes and must be non-null.
 * - Modes are 0 or 1 Reject, 2 ReviewWithHold, 3 ReviewWithoutHold. Unknown
 *   modes return Validation. Repeated global modes, (group, mode), or
 *   (account, mode) return Validation naming the mode, without changes.
 * - A Reject-mode breach blocks the account. A review-mode breach adds a
 *   review mark on evaluation without blocking; evaluation failures block in
 *   every mode.
 * - When `has_account_group` is `true`, the `account_group_len` entries at
 *   `account_group` replace the whole per-account-group tier; an engaged
 *   empty list (`has_account_group == true`, `account_group_len == 0`)
 *   clears it.
 * - When `has_account` is `true`, the `account_len` entries at `account`
 *   replace the whole per-account tier; an engaged empty list (`has_account
 *   == true`, `account_len == 0`) clears it.
 * - Each `currency` string view inside a barrier must be valid for the
 *   duration of the call.
 * - Barrier retuning never resets a live accumulated P&L value.
 *
 * Success:
 * - returns a caller-owned account-block-outcome list, possibly empty;
 *   release it with `openpit_destroy_pretrade_account_block_outcome_list`.
 *   Each outcome pairs the engine-selected account with the block inserted
 *   for it. Subsequent P&L-bound evaluations use the new bounds, including
 *   pre-trade checks, execution reports, account-P&L adjustments and
 *   account-P&L force-sets. An account whose effective barrier changed is
 *   evaluated against its stored account P&L here: an already halted
 *   account, or one beyond a new Reject-mode barrier, is blocked before this
 *   call returns and appears in the list, which reports the blocks the
 *   engine has already recorded. Removing the last effective barrier reports
 *   no block and does not release an existing block. Clearing an override
 *   can expose a fallback barrier; the fallback is evaluated normally and
 *   may record and report a block.
 *
 * Error:
 * - returns null; if `out_error` is non-null, writes a caller-owned
 *   `OpenPitConfigureError` (release with
 *   `openpit_destroy_configure_error`).
 * - a null `engine` returns null and, when `out_error` is non-null, writes a
 *   caller-owned `OpenPitConfigureError` (`Validation`) that must be
 *   released with `openpit_destroy_configure_error`.
 */
OpenPitPretradeAccountBlockOutcomeList *
openpit_engine_configure_spot_funds_pnl_bounds_killswitch(
    OpenPitEngine * engine,
    OpenPitStringView name,
    const OpenPitPretradePoliciesSpotFundsPnlBoundsBarrier * global,
    size_t global_len,
    bool has_global,
    const OpenPitPretradePoliciesSpotFundsPnlBoundsAccountGroupBarrier * account_group,
    size_t account_group_len,
    bool has_account_group,
    const OpenPitPretradePoliciesSpotFundsPnlBoundsAccountBarrier * account,
    size_t account_len,
    bool has_account,
    OpenPitConfigureError ** out_error
);

/**
 * Retunes one P&L-bounds axis of the built-in spot-funds policy under `name`.
 *
 * Concurrency: caller-guaranteed exclusive in every mode, including
 * `OpenPitSyncPolicy_Full`. No other engine call may be in flight, including
 * custom callbacks. Debug builds detect overlap; release builds do not wait.
 *
 * Contract:
 * - `engine` must be a valid non-null engine pointer.
 * - `name` selects the policy and is interpreted as UTF-8. The built-in
 *   spot-funds builder functions register under `"SpotFundsPolicy"`.
 * - `axis` selects `AccountUnrealized` (0), `AccountTotal` (1),
 *   `PositionUnrealized` (2), or `PositionTotal` (3), as defined by
 *   `OpenPitPretradePoliciesSpotFundsPnlBoundsAxis`.
 * - Unrealized P&L is what a full close of owned quantity at the current
 *   price would add to realized P&L. Every position uses the same bounds.
 * - This is a partial update (PATCH): the global, account-group and account
 *   tiers are each replaced only when their `has_*` flag is `true`. A false
 *   flag leaves that tier unchanged and its arguments are ignored.
 * - `has_global == false` ignores `global` and `global_len`. When true,
 *   `global_len == 0` clears all global modes; otherwise the array replaces
 *   all global modes and must be non-null.
 * - Modes are 0 or 1 Reject, 2 ReviewWithHold, 3 ReviewWithoutHold. Unknown
 *   modes return Validation. Repeated global modes, (group, mode), or
 *   (account, mode) return Validation naming the mode, without changes.
 * - When `has_account_group` is `true`, the `account_group_len` entries at
 *   `account_group` replace that whole tier; an engaged empty list clears
 *   it.
 * - When `has_account` is `true`, the `account_len` entries at `account`
 *   replace that whole tier; an engaged empty list clears it.
 * - Engaged slices with non-zero lengths must be non-null. Each barrier's
 *   `currency` string view must be valid for the duration of the call.
 * - Only the selected axis changes; realized bounds and P&L stay unchanged.
 * - With an effective barrier, a Reject-mode breach or a halt in any mode
 *   blocks with `PnlKillSwitchTriggered` at pre-trade, dry run, a fill, the
 *   account P&L force-set, and a retune that changes the effective barrier.
 *   A fill checks axes for a trade or non-zero fee when the report gave no
 *   block of its own. Moving an account to another account group does not
 *   check the axes; the next order catches the breach. A review-mode breach
 *   yields a review mark without blocking.
 *
 * Success:
 * - Returns a caller-owned account-block-outcome list, possibly empty;
 *   release it with `openpit_destroy_pretrade_account_block_outcome_list`.
 *   Each outcome pairs the engine-selected account with its recorded block.
 *   Accounts whose effective barrier changes are evaluated before return.
 *   Removing the last effective barrier reports no block and does not
 *   release an existing block. Clearing an override can expose a lower-tier
 *   barrier that is evaluated and may record and report a block.
 *
 * Error:
 * - Returns null; if `out_error` is non-null, writes a caller-owned
 *   `OpenPitConfigureError` (release with
 *   `openpit_destroy_configure_error`).
 * - A null `engine`, null / invalid-UTF-8 `name`, invalid `axis`, or invalid
 *   barrier argument returns `Validation`.
 * - An unregistered `name` returns `Unknown`; a name registered to a policy
 *   other than spot-funds returns `TypeMismatch`.
 * - In every error case, the settings stay unchanged.
 */
OpenPitPretradeAccountBlockOutcomeList *
openpit_engine_configure_spot_funds_pnl_bounds_axis(
    OpenPitEngine * engine,
    OpenPitStringView name,
    OpenPitPretradePoliciesSpotFundsPnlBoundsAxis axis,
    const OpenPitPretradePoliciesSpotFundsPnlBoundsBarrier * global,
    size_t global_len,
    bool has_global,
    const OpenPitPretradePoliciesSpotFundsPnlBoundsAccountGroupBarrier * account_group,
    size_t account_group_len,
    bool has_account_group,
    const OpenPitPretradePoliciesSpotFundsPnlBoundsAccountBarrier * account,
    size_t account_len,
    bool has_account,
    OpenPitConfigureError ** out_error
);

/**
 * Force-sets the live accumulated account P&L state for the spot-funds policy
 * registered under `name`.
 *
 * This is an absolute assignment and is separate from barrier retuning, which
 * never resets the accumulator. A numeric state re-arms this account
 * accumulator after a calculation halt. A halted state sets or keeps it halted
 * and replaces the stored halt reason. Neither form affects a position-level
 * accumulator. A numeric state beyond an effective Reject-mode bound returns
 * the policy-reported `PnlKillSwitchTriggered` block. A breach of a
 * review-mode bound returns no block and no review mark: configuration does
 * not issue review marks. A halted state with an effective barrier of any mode
 * returns the block. The engine processes that block request before returning.
 * An existing first-cause block remains unchanged but does not suppress the
 * returned block.
 *
 * Contract:
 * - on success, returns a caller-owned account-block list, possibly empty;
 *   release it with `openpit_destroy_pretrade_account_block_list`;
 * - on failure, returns null and, when `out_error` is non-null, writes a
 *   caller-owned `OpenPitConfigureError` that must be released with
 *   `openpit_destroy_configure_error`.
 */
OpenPitPretradeAccountBlockList *
openpit_engine_configure_spot_funds_set_account_pnl(
    OpenPitEngine * engine,
    OpenPitStringView name,
    OpenPitParamAccountId account_id,
    OpenPitPnlState state,
    OpenPitConfigureError ** out_error
);

/**
 * Sets the global spot-funds limit mode for the policy registered under
 * `name`.
 *
 * The global mode applies to every order that resolves to neither a
 * per-account nor a per-account-group override.
 *
 * Concurrency: caller-guaranteed exclusive in every mode, including
 * `OpenPitSyncPolicy_Full`. No other engine call may be in flight, including
 * custom callbacks. Debug builds detect overlap; release builds do not wait.
 *
 * Contract:
 * - `engine` must be a valid non-null engine pointer.
 * - `name` selects the policy; it is interpreted as UTF-8. A built-in policy
 *   added via `openpit_engine_builder_add_builtin_spot_funds_policy`
 *   registers under its fixed name `"SpotFundsPolicy"`.
 * - `mode` selects `Enforce` (0; reject on insufficient funds), `TrackOnly`
 *   (1; always record, allow negative available), `ReviewWithHold` (2;
 *   review a shortfall and record the hold), or `ReviewWithoutHold` (3;
 *   review a shortfall without a hold).
 *
 * Success:
 * - returns `true`; the new global mode applies from the next order onward.
 *
 * Error:
 * - returns `false`; if `out_error` is non-null, writes a caller-owned
 *   `OpenPitConfigureError` (release with
 *   `openpit_destroy_configure_error`).
 * - a null `engine` or null / invalid-UTF-8 `name` returns `false` and, when
 *   `out_error` is non-null, writes a caller-owned `OpenPitConfigureError`
 *   (`Validation`) that must be released with
 *   `openpit_destroy_configure_error`.
 * - an invalid `mode` returns `false` and writes `Validation`.
 */
bool openpit_engine_configure_spot_funds_global_limit_mode(
    OpenPitEngine * engine,
    OpenPitStringView name,
    OpenPitPretradePoliciesSpotFundsLimitMode mode,
    OpenPitConfigureError ** out_error
);

/**
 * Pins or clears the spot-funds limit mode for one account on the policy
 * registered under `name`.
 *
 * The per-account override wins over the account-group and global tiers.
 *
 * Concurrency: caller-guaranteed exclusive in every mode, including
 * `OpenPitSyncPolicy_Full`. No other engine call may be in flight, including
 * custom callbacks. Debug builds detect overlap; release builds do not wait.
 *
 * Contract:
 * - `engine` must be a valid non-null engine pointer.
 * - `name` selects the policy; see
 *   `openpit_engine_configure_spot_funds_global_limit_mode`.
 * - `account_id` is the account the override applies to.
 * - When `has_mode` is `true`, the account is pinned to `mode`. When
 *   `has_mode` is `false`, any existing per-account override is cleared and
 *   the cascade falls through to the account-group and global tiers; `mode`
 *   is ignored. When `has_mode` is `true`, `mode` must select `Enforce` (0),
 *   `TrackOnly` (1), `ReviewWithHold` (2), or `ReviewWithoutHold` (3).
 *
 * Success / error: as `openpit_engine_configure_spot_funds_global_limit_mode`.
 */
bool openpit_engine_configure_spot_funds_account_limit_mode(
    OpenPitEngine * engine,
    OpenPitStringView name,
    OpenPitParamAccountId account_id,
    OpenPitPretradePoliciesSpotFundsLimitMode mode,
    bool has_mode,
    OpenPitConfigureError ** out_error
);

/**
 * Pins or clears the spot-funds position limit for one account, asset and rule
 * mode on the policy registered under `name`.
 *
 * Concurrency: caller-guaranteed exclusive in every mode, including
 * `OpenPitSyncPolicy_Full`. No other engine call may be in flight, including
 * custom callbacks. Debug builds detect overlap; release builds do not wait.
 *
 * Contract:
 * - `engine` must be a valid non-null engine pointer.
 * - `name` selects the policy; see
 *   `openpit_engine_configure_spot_funds_global_limit_mode`.
 * - `(account_id, asset, mode)` selects one limit; `asset` must be valid
 *   UTF-8 and a valid asset. `mode` is 0 or 1 (Reject), 2 (ReviewWithHold),
 *   or 3 (ReviewWithoutHold). Unknown values are invalid.
 * - When `has_limit` is `true`, `limit` pins or replaces the inclusive
 *   non-negative long and short magnitude for this position. The checked
 *   position starts with recorded `available + held`. A long projection adds
 *   open `incoming`; a short projection subtracts open `held`. Fills and
 *   releases never take either below zero; when an account adjustment leaves
 *   the order side's one negative, that projection is undefined and every
 *   configured limit reports `PositionLimitExceeded` in its own mode. Only
 *   the side the order moves toward is checked, so a position-reducing order
 *   passes while that projection stays within the limit. `limit` must be a
 *   valid non-negative quantity. When `has_limit` is `false`, only this
 *   mode's limit is cleared and `limit` is ignored. Other modes' limits are
 *   unchanged by either call.
 * - A Reject breach rejects with `PositionLimitExceeded` at Order scope. A
 *   review breach adds a `PositionLimitExceeded` review mark with the
 *   limit's mode. A projection that cannot be computed exactly rejects with
 *   `ArithmeticOverflow` at Order scope in every mode. A change applies from
 *   the next order and does not re-evaluate open reservations.
 *
 * Success / error: as `openpit_engine_configure_spot_funds_global_limit_mode`.
 * An invalid `asset`, `mode` or supplied `limit` returns `false` with a
 * `Validation` error naming the invalid input.
 */
bool openpit_engine_configure_spot_funds_position_limit(
    OpenPitEngine * engine,
    OpenPitStringView name,
    OpenPitParamAccountId account_id,
    OpenPitStringView asset,
    OpenPitPretradeRuleMode mode,
    OpenPitParamQuantity limit,
    bool has_limit,
    OpenPitConfigureError ** out_error
);

/**
 * Pins or clears the inclusive short depth for a spot sale of this asset.
 * Setting a depth permits selling beyond available inventory, subject to both
 * the short and position bounds. Clearing the last depth restores the ordinary
 * funds gate. A purchase never gets this credit.
 *
 * The engine lifetime, exclusive access, arguments, modes and error ownership
 * follow `openpit_engine_configure_spot_funds_position_limit`.
 */
bool openpit_engine_configure_spot_funds_short_limit(
    OpenPitEngine * engine,
    OpenPitStringView name,
    OpenPitParamAccountId account_id,
    OpenPitStringView asset,
    OpenPitPretradeRuleMode mode,
    OpenPitParamQuantity limit,
    bool has_limit,
    OpenPitConfigureError ** out_error
);

/**
 * Pins or clears the spot-funds limit mode for one account group on the policy
 * registered under `name`.
 *
 * The override applies to every account in the group that has no per-account
 * override.
 *
 * Concurrency: caller-guaranteed exclusive in every mode, including
 * `OpenPitSyncPolicy_Full`. No other engine call may be in flight, including
 * custom callbacks. Debug builds detect overlap; release builds do not wait.
 *
 * Contract:
 * - `engine` must be a valid non-null engine pointer.
 * - `name` selects the policy; see
 *   `openpit_engine_configure_spot_funds_global_limit_mode`.
 * - `account_group_id` is the account group the override applies to; an
 *   invalid id fails the call with `Validation`.
 * - When `has_mode` is `true`, the group is pinned to `mode`. When
 *   `has_mode` is `false`, any existing per-account-group override is
 *   cleared and the cascade falls through to the global tier; `mode` is
 *   ignored. When `has_mode` is `true`, `mode` must select `Enforce` (0),
 *   `TrackOnly` (1), `ReviewWithHold` (2), or `ReviewWithoutHold` (3).
 *
 * Success / error: as `openpit_engine_configure_spot_funds_global_limit_mode`.
 */
bool openpit_engine_configure_spot_funds_account_group_limit_mode(
    OpenPitEngine * engine,
    OpenPitStringView name,
    OpenPitParamAccountGroupId account_group_id,
    OpenPitPretradePoliciesSpotFundsLimitMode mode,
    bool has_mode,
    OpenPitConfigureError ** out_error
);

/**
 * Returns the OpenPit runtime version string.
 *
 * This function never fails.
 *
 * The returned view is read-only, never null, and remains valid for the entire
 * process lifetime. The caller must not release it.
 */
OpenPitStringView openpit_get_runtime_version(void);

/**
 * Returns the build profile of the linked OpenPit runtime.
 *
 * This function never fails.
 *
 * The value is a stable, machine-parseable `key=value;`-delimited string (keys
 * `version`, `profile`, `opt_level`, `debug_assertions`, `target`,
 * `target_cpu`, `lto`). It lets a consumer reliably distinguish a debug core
 * from a release core, for example to refuse latency-sensitive work on a debug
 * build. The `target_cpu` and `lto` fields report the literal `unknown` when
 * they cannot be determined at build time.
 *
 * The returned view is read-only, never null, and remains valid for the entire
 * process lifetime. The caller must not release it.
 */
OpenPitStringView openpit_get_runtime_build_profile(void);

/**
 * Returns the operation account read exactly once when pre-trade starts. The
 * same value is retained through execute. An unreadable account is an explicit
 * error, never an absent optional field. Group and effective currency are
 * shared operation values, resolved lazily on first use. Already resolved
 * values survive start through execute; unrequested values resolve when first
 * requested. Quotes are shared per pair and resolution for one engine call,
 * with a fresh cache at execute. Block checks remain live and use current
 * group membership.
 *
 * # Safety `ctx` is callback-scoped. `out_account` must be valid and non-null.
 */
bool openpit_pretrade_context_get_account_id(
    const OpenPitPretradeContext * ctx,
    OpenPitParamAccountId * out_account,
    OpenPitOutError out_error
);

/**
 * Returns the operation account read exactly once from the execution report.
 * An unreadable account returns false and an explicit caller-owned error.
 *
 * # Safety `ctx` is callback-scoped. `out_account` must be valid and non-null.
 */
bool openpit_post_trade_context_get_account_id(
    const OpenPitPostTradeContext * ctx,
    OpenPitParamAccountId * out_account,
    OpenPitOutError out_error
);

/**
 * Records a block against the account bound to an account-control handle.
 *
 * Records `block` against the bound account on the engine's shared
 * blocked-accounts facility. The first cause recorded for an account wins;
 * later calls for the same account are no-ops.
 *
 * Contract:
 * - `control` must be a valid non-null account-control handle, or null.
 * - `block` payload fields are copied into internal storage before this call
 *   returns.
 * - Passing a null `control` records nothing and has no effect.
 *
 * # Safety
 *
 * `control` must be either null or a valid account-control handle provided by
 * this library.
 */
void openpit_account_control_block(
    const OpenPitAccountControl * control,
    OpenPitPretradeAccountBlock block
);

/**
 * Returns a new handle referring to the same account-control facility.
 *
 * Use this to retain the ability to block the bound account from a later
 * callback within the same pre-trade transaction. The returned handle records
 * blocks against the same account as the source handle and shares its validity
 * window: it is valid to use only within that pre-trade transaction, and is
 * undefined afterwards.
 *
 * Success:
 * - returns a non-null caller-owned handle to the same facility.
 *
 * Error:
 * - returns null when `control` is null.
 *
 * Cleanup:
 * - the returned handle MUST be released with
 *   `openpit_destroy_account_control` exactly once.
 *
 * # Safety
 *
 * `control` must be either null or a valid account-control handle provided by
 * this library.
 */
OpenPitAccountControl * openpit_account_control_clone(
    const OpenPitAccountControl * control
);

/**
 * Releases a caller-owned account-control handle.
 *
 * Lifetime contract:
 * - Call this exactly once for each handle that was returned to the caller.
 * - After this call the handle is no longer valid.
 * - Passing a null pointer is allowed and has no effect.
 * - This function always succeeds.
 */
void openpit_destroy_account_control(
    OpenPitAccountControl * control
);

/**
 * Returns an account-control handle for a main-stage pre-trade context.
 *
 * A main-stage pre-trade context carries account control only when an account
 * could be bound to the request.
 *
 * Contract:
 * - `ctx` must be the callback-scoped context pointer passed to a custom
 *   main-stage pre-trade callback; it is valid only for the duration of that
 *   callback.
 *
 * Success:
 * - returns a non-null caller-owned handle when the context carries account
 *   control.
 *
 * Error:
 * - returns null when `ctx` is null or the context carries no account
 *   control (no account could be bound).
 *
 * Cleanup:
 * - the returned handle MUST be released with
 *   `openpit_destroy_account_control` exactly once. It may be retained for
 *   deferred blocking, but it is valid to use only within the pre-trade
 *   transaction of this request - through the commit or rollback of its
 *   reservation; recording a block through it afterwards is undefined.
 *
 * # Safety
 *
 * `ctx` must be either null or a valid callback-scoped pre-trade context
 * pointer provided to this library.
 */
OpenPitAccountControl * openpit_pretrade_context_get_account_control(
    const OpenPitPretradeContext * ctx
);

/**
 * Returns whether the current pre-trade callback belongs to drop copy.
 *
 * Returns `false` for a null context and for ordinary pre-trade operations.
 */
bool openpit_pretrade_context_is_drop_copy(
    const OpenPitPretradeContext * ctx
);

/**
 * Records a start-stage mutation for the current drop-copy operation.
 *
 * The callback pair follows the same ownership and success contract as
 * `openpit_mutations_push`. Apply tentative state before registration. The
 * mutation joins the operation returned by `openpit_engine_apply_drop_copy`:
 * commit finalizes it when the caller commits that operation, and rollback
 * reverses it when the caller rolls the operation back or destroys it without
 * finalizing, and when a fatal evaluation reject aborts the pipeline before an
 * operation exists. Ownership of `user_data` transfers to the engine only when
 * this function returns `true`; on `false`, the caller remains responsible for
 * cleanup.
 *
 * Returns `false` when `ctx` is null, does not belong to drop copy, or has
 * already been finalized. When provided, `out_error` receives a caller-owned
 * error string on failure.
 */
bool openpit_pretrade_context_record_drop_copy_start_mutation(
    const OpenPitPretradeContext * ctx,
    OpenPitMutationFn commit_fn,
    OpenPitMutationFn rollback_fn,
    void * user_data,
    OpenPitMutationFreeFn free_fn,
    OpenPitOutError out_error
);

/**
 * Returns an account-control handle for an account-adjustment context.
 *
 * An account-adjustment context always carries account control, so this call
 * returns a non-null handle for any valid context.
 *
 * Contract:
 * - `ctx` must be the callback-scoped context pointer passed to a custom
 *   account-adjustment callback; it is valid only for the duration of that
 *   callback.
 *
 * Success:
 * - returns a non-null caller-owned handle.
 *
 * Error:
 * - returns null when `ctx` is null.
 *
 * Cleanup:
 * - the returned handle MUST be released with
 *   `openpit_destroy_account_control` exactly once. It may be retained for
 *   deferred blocking, but it is valid to use only within the account
 *   adjustment processing of this request - through the commit or rollback
 *   of that request; recording a block through it afterwards is undefined.
 *
 * # Safety
 *
 * `ctx` must be either null or a valid callback-scoped account-adjustment
 * context pointer provided to this library.
 */
OpenPitAccountControl * openpit_account_adjustment_context_get_account_control(
    const OpenPitAccountAdjustmentContext * ctx
);

/**
 * Returns the account-group for a main-stage pre-trade context.
 *
 * Looks up the group registered for the bound order account. The result is
 * pinned on first use and retained from pre-trade start through execute,
 * including across administrative changes between calls.
 *
 * Contract:
 * - `ctx` must be the callback-scoped context pointer passed to a custom
 *   main-stage pre-trade callback; it is valid only for the duration of that
 *   callback.
 * - `out_group` must be a valid non-null pointer.
 *
 * Success:
 * - returns `true` and writes the group to `out_group` when the account is
 *   registered in a group;
 * - returns `false` when `ctx` is null, no account was bound to the request,
 *   or the account belongs to no group; `out_group` is not written to.
 *
 * # Safety
 *
 * `ctx` must be either null or a valid callback-scoped pre-trade context
 * pointer provided to this library.
 */
bool openpit_pretrade_context_get_account_group(
    const OpenPitPretradeContext * ctx,
    OpenPitParamAccountGroupId * out_group
);

/**
 * Returns the account-group for an account-adjustment context.
 *
 * Looks up the group registered for the adjusted account. The result is pinned
 * on first use and shared by every policy of this operation.
 *
 * Contract:
 * - `ctx` must be the callback-scoped context pointer passed to a custom
 *   account-adjustment callback; it is valid only for the duration of that
 *   callback.
 * - `out_group` must be a valid non-null pointer.
 *
 * Success:
 * - returns `true` and writes the group to `out_group` when the account is
 *   registered in a group;
 * - returns `false` when `ctx` is null or the account belongs to no group;
 *   `out_group` is not written to.
 *
 * # Safety
 *
 * `ctx` must be either null or a valid callback-scoped account-adjustment
 * context pointer provided to this library.
 */
bool openpit_account_adjustment_context_get_account_group(
    const OpenPitAccountAdjustmentContext * ctx,
    OpenPitParamAccountGroupId * out_group
);

/**
 * Returns the account-group for a post-trade context.
 *
 * Looks up the group registered for the report's account. The result is pinned
 * on first use and shared by every policy of this operation.
 *
 * Contract:
 * - `ctx` must be the callback-scoped context pointer passed to a custom
 *   `apply_execution_report` callback; it is valid only for the duration of
 *   that callback.
 * - `out_group` must be a valid non-null pointer.
 *
 * Success:
 * - returns `true` and writes the group to `out_group` when the account is
 *   registered in a group;
 * - returns `false` when `ctx` is null or the account belongs to no group;
 *   `out_group` is not written to.
 *
 * # Safety
 *
 * `ctx` must be either null or a valid callback-scoped post-trade context
 * pointer provided to this library.
 */
bool openpit_post_trade_context_get_account_group(
    const OpenPitPostTradeContext * ctx,
    OpenPitParamAccountGroupId * out_group
);

/**
 * Constructs an account-group identifier from a 32-bit integer.
 *
 * This is a direct numeric mapping with no collision risk.
 *
 * The value `0` is reserved for the default account group
 * (`OPENPIT_DEFAULT_ACCOUNT_GROUP`) and is rejected: every account already
 * belongs to that group implicitly, so no external input may name it.
 *
 * WARNING: Do not mix IDs produced by this function with IDs produced by
 * `openpit_create_param_account_group_id_from_string` in the same runtime
 * state.
 *
 * Contract:
 * - returns `true` and writes a stable account-group identifier to `out` on
 *   success;
 * - returns `false` on the reserved value (`0`) and optionally writes an
 *   error message to `out_error`.
 *
 * # Safety
 *
 * `out` must be either null or a valid writable pointer.
 */
bool openpit_create_param_account_group_id_from_uint32(
    uint32_t value,
    OpenPitParamAccountGroupId * out,
    OpenPitOutError out_error
);

/**
 * Constructs an account-group identifier from a UTF-8 byte sequence using
 * FNV-1a 32-bit hashing.
 *
 * The bytes are read only for the duration of the call. No trailing zero byte
 * is required.
 *
 * Collision note:
 * - different group strings can map to the same identifier;
 * - for `n` distinct group strings the probability of at least one collision
 *   is approximately `n^2 / (2 * 2^32)`.
 * - if collision risk is unacceptable, keep your own collision-free
 *   string-to-integer mapping and use
 *   `openpit_create_param_account_group_id_from_uint32`.
 *
 * WARNING: Do not mix IDs produced by this function with IDs produced by
 * `openpit_create_param_account_group_id_from_uint32` in the same runtime
 * state.
 *
 * Contract:
 * - returns `true` and writes a stable account-group identifier to `out` on
 *   success;
 * - returns `false` on invalid input (empty string) and optionally writes an
 *   error message to `out_error`.
 *
 * # Safety
 *
 * `value.ptr` must be non-null and point to at least `value.len` readable
 * UTF-8 bytes when `value.len > 0`.
 */
bool openpit_create_param_account_group_id_from_string(
    OpenPitStringView value,
    OpenPitParamAccountGroupId * out,
    OpenPitOutError out_error
);

/**
 * Releases a caller-owned account-adjustment outcome list.
 *
 * Contract:
 * - passing null is allowed;
 * - this function always succeeds.
 *
 * # Safety
 *
 * `outcomes` must be either null or a pointer returned by this library. The
 * list must be destroyed at most once.
 */
void openpit_destroy_account_adjustment_outcome_list(
    OpenPitAccountAdjustmentOutcomeList * outcomes
);

/**
 * Returns the number of outcomes in the list.
 *
 * Contract:
 * - `list` must be a valid non-null pointer;
 * - this function never fails;
 * - violating the pointer contract aborts the call.
 *
 * # Safety
 *
 * `list` must be a valid non-null pointer returned by this library and must
 * remain alive for the duration of this call.
 */
size_t openpit_account_adjustment_outcome_list_len(
    const OpenPitAccountAdjustmentOutcomeList * list
);

/**
 * Copies a non-owning outcome view at `index` into `out_outcome`.
 *
 * The copied view borrows string memory from `list`.
 *
 * Contract:
 * - `list` must be a valid non-null pointer;
 * - `out_outcome` must be a valid non-null pointer;
 * - returns `true` when a value exists and was copied;
 * - returns `false` when `index` is out of bounds and does not write
 *   `out_outcome`;
 * - the copied view remains valid while `list` is alive and unchanged;
 * - this function never fails;
 * - violating the pointer contract aborts the call.
 *
 * # Safety
 *
 * `list` must be returned by this library. `out_outcome` must be valid and
 * writable for the duration of this call.
 */
bool openpit_account_adjustment_outcome_list_get(
    const OpenPitAccountAdjustmentOutcomeList * list,
    size_t index,
    OpenPitAccountAdjustmentOutcome * out_outcome
);

/**
 * Returns the number of account-level PnL outcomes in the list.
 *
 * Contract:
 * - `list` must be a valid non-null pointer;
 * - this function never fails;
 * - violating the pointer contract aborts the call.
 *
 * # Safety
 *
 * `list` must be borrowed from a live `OpenPitPostTradeResult` and remain
 * alive for the duration of this call.
 */
size_t openpit_account_pnl_outcome_list_len(
    const OpenPitAccountPnlOutcomeList * list
);

/**
 * Copies the self-contained account-level PnL outcome at `index` into
 * `out_outcome`.
 *
 * Contract:
 * - `list` must be a valid non-null pointer;
 * - `out_outcome` must be a valid non-null pointer;
 * - returns `true` when a value exists and was copied;
 * - returns `false` when `index` is out of bounds and does not write
 *   `out_outcome`;
 * - the copied value remains valid independently of the owning result;
 * - this function never fails;
 * - violating the pointer contract aborts the call.
 *
 * # Safety
 *
 * `list` must be borrowed from a live `OpenPitPostTradeResult`. `out_outcome`
 * must be valid and writable for the duration of this call.
 */
bool openpit_account_pnl_outcome_list_get(
    const OpenPitAccountPnlOutcomeList * list,
    size_t index,
    OpenPitAccountPnlOutcome * out_outcome
);

/**
 * Appends one lock price to the main-stage pre-trade result.
 *
 * # Safety
 *
 * If `result` is non-null it must be a valid, properly aligned pointer to an
 * `OpenPitPretradePreTradeResult` that is exclusively accessible for the
 * duration of this call.
 *
 * Contract:
 * - `result` must be a valid non-null callback-scoped pointer;
 * - `price` is validated with the same domain rules as
 *   `openpit_create_param_price`;
 * - no `policy_group_id` is accepted: the engine assigns the policy's group.
 *
 * Success:
 * - returns `true`; the result now carries one extra lock price.
 *
 * Error:
 * - returns `false` when `result` is null or `price` fails domain
 *   validation;
 * - if `out_error` is not null, writes a caller-owned `OpenPitSharedString`
 *   error handle that MUST be released with `openpit_destroy_shared_string`.
 */
bool openpit_pretrade_pre_trade_result_push_lock_price(
    OpenPitPretradePreTradeResult * result,
    OpenPitParamPrice price,
    OpenPitOutError out_error
);

/**
 * Appends one account-adjustment outcome to the main-stage pre-trade result.
 *
 * # Safety
 *
 * If `result` is non-null it must be a valid, properly aligned pointer to an
 * `OpenPitPretradePreTradeResult` that is exclusively accessible for the
 * duration of this call.
 *
 * Contract:
 * - `result` must be a valid non-null callback-scoped pointer;
 * - `entry` is validated with `OpenPitAccountOutcomeEntry::to_entry`;
 * - no `policy_group_id` is accepted: the engine assigns the policy's group.
 *
 * Success:
 * - returns `true`; the result now carries one extra account-adjustment
 *   entry.
 *
 * Error:
 * - returns `false` when `result` is null or `entry` fails validation;
 * - if `out_error` is not null, writes a caller-owned `OpenPitSharedString`
 *   error handle that MUST be released with `openpit_destroy_shared_string`.
 */
bool openpit_pretrade_pre_trade_result_push_account_adjustment(
    OpenPitPretradePreTradeResult * result,
    OpenPitAccountOutcomeEntry entry,
    OpenPitOutError out_error
);

/**
 * Appends one group-tagged account-adjustment outcome to the post-trade list.
 *
 * # Safety
 *
 * If `list` is non-null it must be a valid, properly aligned pointer to an
 * `OpenPitPostTradeAdjustmentList` that is exclusively accessible for the
 * duration of this call.
 *
 * Contract:
 * - `list` must be a valid non-null callback-scoped pointer;
 * - `policy_group_id` tags the produced outcome;
 * - `entry` is validated with `OpenPitAccountOutcomeEntry::to_entry`.
 *
 * Success:
 * - returns `true`; the list now carries one extra outcome.
 *
 * Error:
 * - returns `false` when `list` is null or `entry` fails validation;
 * - if `out_error` is not null, writes a caller-owned `OpenPitSharedString`
 *   error handle that MUST be released with `openpit_destroy_shared_string`.
 */
bool openpit_pretrade_post_trade_adjustment_list_push(
    OpenPitPostTradeAdjustmentList * list,
    uint16_t policy_group_id,
    OpenPitAccountOutcomeEntry entry,
    OpenPitOutError out_error
);

/**
 * Appends one group-tagged account-level PnL outcome to the post-trade list.
 *
 * # Safety
 *
 * If `list` is non-null it must be a valid, properly aligned pointer to an
 * `OpenPitPostTradeAccountPnlList` that is exclusively accessible for the
 * duration of this call.
 *
 * Contract:
 * - `list` must be a valid non-null callback-scoped pointer;
 * - `outcome` carries the producing policy's `policy_group_id` and is fully
 *   validated before it is appended.
 *
 * Success:
 * - returns `true`; the list now carries one extra outcome.
 *
 * Error:
 * - returns `false` when `list` is null or `outcome` fails validation;
 * - if `out_error` is not null, writes a caller-owned `OpenPitSharedString`
 *   error handle that MUST be released with `openpit_destroy_shared_string`.
 */
bool openpit_pretrade_post_trade_account_pnl_list_push(
    OpenPitPostTradeAccountPnlList * list,
    OpenPitAccountPnlOutcome outcome,
    OpenPitOutError out_error
);

/**
 * Appends one account-outcome entry to an account-adjustment policy result.
 *
 * # Safety
 *
 * If `result` is non-null it must be a valid, properly aligned pointer to an
 * `OpenPitPretradeAccountAdjustmentResult` that is exclusively accessible for
 * the duration of this call.
 *
 * Contract:
 * - `result` must be a valid non-null callback-scoped pointer;
 * - `entry` is validated with `OpenPitAccountOutcomeEntry::to_entry`;
 * - no `policy_group_id` is accepted: the engine assigns the policy's group.
 *
 * Success:
 * - returns `true`; the result now carries one extra outcome entry.
 *
 * Error:
 * - returns `false` when `result` is null or `entry` fails validation;
 * - if `out_error` is not null, writes a caller-owned `OpenPitSharedString`
 *   error handle that MUST be released with `openpit_destroy_shared_string`.
 */
bool openpit_pretrade_account_adjustment_result_push_account_outcome(
    OpenPitPretradeAccountAdjustmentResult * result,
    OpenPitAccountOutcomeEntry entry,
    OpenPitOutError out_error
);

/**
 * Appends one account block to an account-adjustment policy result.
 *
 * # Safety
 *
 * If `result` is non-null it must be a valid, properly aligned pointer to an
 * `OpenPitPretradeAccountAdjustmentResult` that is exclusively accessible for
 * the duration of this call.
 *
 * Contract:
 * - `result` must be a valid non-null callback-scoped pointer;
 * - string views in `block` are copied before this function returns;
 * - this function never fails;
 * - violating the pointer contract aborts the call.
 */
void openpit_pretrade_account_adjustment_result_push_account_block(
    OpenPitPretradeAccountAdjustmentResult * result,
    OpenPitPretradeAccountBlock block
);

/**
 * Releases a `OpenPitSharedBytes` handle.
 *
 * Null input is a no-op.
 */
void openpit_destroy_shared_bytes(
    OpenPitSharedBytes * handle
);

/**
 * Borrows a read-only view of the bytes stored in the handle.
 *
 * Returns an unset view (`ptr == null`, `len == 0`) when `handle` is null.
 */
OpenPitBytesView openpit_shared_bytes_view(
    const OpenPitSharedBytes * handle
);

/**
 * Returns an empty quote with every field unset.
 *
 * This function never fails.
 */
OpenPitMarketDataQuote openpit_create_marketdata_quote(void);

/**
 * Builds an infinite quote lifetime.
 *
 * This function never fails.
 */
OpenPitMarketDataQuoteTtl openpit_create_marketdata_quote_ttl_infinite(void);

/**
 * Builds a finite quote lifetime of `secs` seconds plus `nanos` nanoseconds.
 *
 * This function never fails.
 */
OpenPitMarketDataQuoteTtl openpit_create_marketdata_quote_ttl_within(
    uint64_t secs,
    uint32_t nanos
);

/**
 * Creates a market-data service with the chosen synchronization mode.
 *
 * `mode` uses the same byte convention as `openpit_create_engine_builder`:
 * - `0` = `None` (no internal synchronization: no-op locks, zero overhead,
 *   single-threaded use only);
 * - `1` = `Full` (full synchronization: real `RwLock`, safe for a concurrent
 *   quote feed).
 *
 * Only `None` (0) and `Full` (1) are valid for a market-data service. Passing
 * `2` (`Account`) or any other byte is an error.
 *
 * Success:
 * - returns a non-null caller-owned `OpenPitMarketDataService` handle.
 *
 * Error:
 * - returns null when `mode` is not `0` or `1`; if `out_error` is not null,
 *   writes a caller-owned `OpenPitSharedString` error handle that MUST be
 *   released with `openpit_destroy_shared_string`.
 *
 * Cleanup:
 * - the returned service handle MUST be released with
 *   `openpit_destroy_marketdata_service` exactly once.
 */
OpenPitMarketDataService * openpit_create_marketdata_service(
    uint8_t mode,
    OpenPitMarketDataQuoteTtl default_ttl,
    OpenPitOutError out_error
);

/**
 * Releases a market-data service handle.
 *
 * Contract:
 * - passing null is allowed;
 * - releases this handle; the underlying service stays alive while other
 *   handles to it exist;
 * - after this call the pointer is invalid;
 * - this function always succeeds.
 */
void openpit_destroy_marketdata_service(
    OpenPitMarketDataService * service
);

/**
 * Returns a new handle referring to the same market-data service.
 *
 * Use this to hand the same service to a policy and a feed.
 *
 * Success:
 * - returns a non-null caller-owned handle to the same service.
 *
 * Error:
 * - returns null when `service` is null.
 *
 * Cleanup:
 * - the returned handle MUST be released with
 *   `openpit_destroy_marketdata_service` exactly once.
 */
OpenPitMarketDataService * openpit_marketdata_service_clone(
    const OpenPitMarketDataService * service
);

/**
 * Registers `instrument` with the service-wide default TTL.
 *
 * Status:
 * - `Ok`: registered; the auto-assigned id was written to `out_id`;
 * - `AlreadyRegistered`: the instrument is already registered;
 * - `Error`: `service`/`out_id` is null or the instrument payload is
 *   invalid; if `out_error` is not null, a caller-owned
 *   `OpenPitSharedString` error handle was written that MUST be released
 *   with `openpit_destroy_shared_string`.
 */
OpenPitMarketDataRegisterStatus openpit_marketdata_service_register(
    const OpenPitMarketDataService * service,
    const OpenPitInstrument * instrument,
    OpenPitMarketDataInstrumentId * out_id,
    OpenPitOutError out_error
);

/**
 * Registers `instrument` with a per-instrument TTL override.
 *
 * Behaves like `openpit_marketdata_service_register` otherwise.
 */
OpenPitMarketDataRegisterStatus openpit_marketdata_service_register_with_ttl(
    const OpenPitMarketDataService * service,
    const OpenPitInstrument * instrument,
    OpenPitMarketDataQuoteTtl ttl,
    OpenPitMarketDataInstrumentId * out_id,
    OpenPitOutError out_error
);

/**
 * Registers `instrument` under the caller-supplied `instrument_id` with the
 * service-wide default TTL.
 *
 * Status:
 * - `Ok`: registered; `instrument_id` was written to `out_id`;
 * - `DuplicateInstrument`: the instrument name is already registered under a
 *   different id;
 * - `DuplicateId`: `instrument_id` is already registered;
 * - `Error`: `service`/`out_id` is null or the instrument payload is
 *   invalid; if `out_error` is not null, a caller-owned
 *   `OpenPitSharedString` error handle was written.
 */
OpenPitMarketDataRegisterStatus openpit_marketdata_service_register_with_id(
    const OpenPitMarketDataService * service,
    const OpenPitInstrument * instrument,
    OpenPitMarketDataInstrumentId instrument_id,
    OpenPitMarketDataInstrumentId * out_id,
    OpenPitOutError out_error
);

/**
 * Registers `instrument` under the caller-supplied `instrument_id` with a
 * per-instrument TTL override.
 *
 * Behaves like `openpit_marketdata_service_register_with_id` otherwise.
 */
OpenPitMarketDataRegisterStatus
openpit_marketdata_service_register_with_id_and_ttl(
    const OpenPitMarketDataService * service,
    const OpenPitInstrument * instrument,
    OpenPitMarketDataInstrumentId instrument_id,
    OpenPitMarketDataQuoteTtl ttl,
    OpenPitMarketDataInstrumentId * out_id,
    OpenPitOutError out_error
);

/**
 * Pins the service-level TTL for `account_id`.
 *
 * Applies to every instrument for `account_id` that does not have a more
 * specific instrument × account TTL cell.
 *
 * Contract:
 * - `service` must be a valid non-null handle; passing null aborts the call;
 * - this function never fails.
 */
void openpit_marketdata_service_set_account_ttl(
    const OpenPitMarketDataService * service,
    OpenPitParamAccountId account_id,
    OpenPitMarketDataQuoteTtl ttl
);

/**
 * Reverts the service-level TTL for `account_id` back to "inherit".
 *
 * Contract:
 * - `service` must be a valid non-null handle; passing null aborts the call;
 * - this function never fails.
 */
void openpit_marketdata_service_clear_account_ttl(
    const OpenPitMarketDataService * service,
    OpenPitParamAccountId account_id
);

/**
 * Pins the service-level TTL for `account_group_id`.
 *
 * Pass `OPENPIT_DEFAULT_ACCOUNT_GROUP` (`0`) to set the service-level
 * default-group TTL.
 *
 * Contract:
 * - `service` must be a valid non-null handle; passing null aborts the call;
 * - this function never fails.
 */
void openpit_marketdata_service_set_account_group_ttl(
    const OpenPitMarketDataService * service,
    OpenPitParamAccountGroupId account_group_id,
    OpenPitMarketDataQuoteTtl ttl
);

/**
 * Reverts the service-level TTL for `account_group_id` back to "inherit".
 *
 * Pass `OPENPIT_DEFAULT_ACCOUNT_GROUP` (`0`) to clear the default-group TTL.
 *
 * Contract:
 * - `service` must be a valid non-null handle; passing null aborts the call;
 * - this function never fails.
 */
void openpit_marketdata_service_clear_account_group_ttl(
    const OpenPitMarketDataService * service,
    OpenPitParamAccountGroupId account_group_id
);

/**
 * Updates the instrument-level TTL for an already-registered instrument.
 *
 * This replaces the removed `openpit_marketdata_service_set_ttl`.
 *
 * Status:
 * - `Ok`: updated; the new TTL takes effect on the next read;
 * - `UnknownInstrument`: `instrument_id` is not registered;
 * - `Error`: `service` is null.
 *
 * Contract:
 * - A non-null `service` must be a valid handle; passing null returns
 *   `Error`.
 */
OpenPitMarketDataRegisterStatus openpit_marketdata_service_set_instrument_ttl(
    const OpenPitMarketDataService * service,
    OpenPitMarketDataInstrumentId instrument_id,
    OpenPitMarketDataQuoteTtl ttl
);

/**
 * Reverts the instrument-level TTL for `instrument_id` back to "inherit".
 *
 * Status:
 * - `Ok`: cleared;
 * - `UnknownInstrument`: `instrument_id` is not registered;
 * - `Error`: `service` is null.
 *
 * Contract:
 * - A non-null `service` must be a valid handle; passing null returns
 *   `Error`.
 */
OpenPitMarketDataRegisterStatus openpit_marketdata_service_clear_instrument_ttl(
    const OpenPitMarketDataService * service,
    OpenPitMarketDataInstrumentId instrument_id
);

/**
 * Pins the instrument × account TTL cell for `(instrument_id, account_id)`.
 *
 * This is the highest-priority TTL tier (overrides all group and
 * instrument-level cells for this account).
 *
 * Status:
 * - `Ok`: pinned;
 * - `UnknownInstrument`: `instrument_id` is not registered;
 * - `Error`: `service` is null.
 *
 * Contract:
 * - A non-null `service` must be a valid handle; passing null returns
 *   `Error`.
 */
OpenPitMarketDataRegisterStatus
openpit_marketdata_service_set_instrument_account_ttl(
    const OpenPitMarketDataService * service,
    OpenPitMarketDataInstrumentId instrument_id,
    OpenPitParamAccountId account_id,
    OpenPitMarketDataQuoteTtl ttl
);

/**
 * Reverts the instrument × account TTL cell for `(instrument_id, account_id)`
 * back to "inherit".
 *
 * Status:
 * - `Ok`: cleared;
 * - `UnknownInstrument`: `instrument_id` is not registered;
 * - `Error`: `service` is null.
 *
 * Contract:
 * - A non-null `service` must be a valid handle; passing null returns
 *   `Error`.
 */
OpenPitMarketDataRegisterStatus
openpit_marketdata_service_clear_instrument_account_ttl(
    const OpenPitMarketDataService * service,
    OpenPitMarketDataInstrumentId instrument_id,
    OpenPitParamAccountId account_id
);

/**
 * Pins the instrument × group TTL cell for `(instrument_id,
 * account_group_id)`.
 *
 * Pass `OPENPIT_DEFAULT_ACCOUNT_GROUP` (`0`) for `account_group_id` to target
 * the instrument's default-group TTL cell.
 *
 * Status:
 * - `Ok`: pinned;
 * - `UnknownInstrument`: `instrument_id` is not registered;
 * - `Error`: `service` is null.
 *
 * Contract:
 * - A non-null `service` must be a valid handle; passing null returns
 *   `Error`.
 */
OpenPitMarketDataRegisterStatus
openpit_marketdata_service_set_instrument_account_group_ttl(
    const OpenPitMarketDataService * service,
    OpenPitMarketDataInstrumentId instrument_id,
    OpenPitParamAccountGroupId account_group_id,
    OpenPitMarketDataQuoteTtl ttl
);

/**
 * Reverts the instrument × group TTL cell for `(instrument_id,
 * account_group_id)` back to "inherit".
 *
 * Pass `OPENPIT_DEFAULT_ACCOUNT_GROUP` (`0`) for `account_group_id` to clear
 * the instrument's default-group TTL cell.
 *
 * Status:
 * - `Ok`: cleared;
 * - `UnknownInstrument`: `instrument_id` is not registered;
 * - `Error`: `service` is null.
 *
 * Contract:
 * - A non-null `service` must be a valid handle; passing null returns
 *   `Error`.
 */
OpenPitMarketDataRegisterStatus
openpit_marketdata_service_clear_instrument_account_group_ttl(
    const OpenPitMarketDataService * service,
    OpenPitMarketDataInstrumentId instrument_id,
    OpenPitParamAccountGroupId account_group_id
);

/**
 * Clears the stored quote for `instrument_id`.
 *
 * Contract:
 * - `service` must be a valid non-null handle; passing null aborts the call;
 * - a no-op if `instrument_id` is not registered;
 * - this function never fails.
 */
void openpit_marketdata_service_clear(
    const OpenPitMarketDataService * service,
    OpenPitMarketDataInstrumentId instrument_id
);

/**
 * Publishes a quote for `instrument_id`, replacing the entire stored snapshot.
 *
 * `source_age_secs` plus `source_age_nanos` is the time elapsed since the
 * source observed the quote. The parts are normalized with saturating
 * arithmetic.
 *
 * Status:
 * - `Ok`: the snapshot was replaced;
 * - `UnknownInstrument`: `instrument_id` is not registered;
 * - `Error`: `service` is null or `quote` carries an invalid price; if
 *   `out_error` is not null, a caller-owned `OpenPitSharedString` error
 *   handle was written.
 */
OpenPitMarketDataRegisterStatus openpit_marketdata_service_push(
    const OpenPitMarketDataService * service,
    OpenPitMarketDataInstrumentId instrument_id,
    OpenPitMarketDataQuote quote,
    uint64_t source_age_secs,
    uint32_t source_age_nanos,
    OpenPitOutError out_error
);

/**
 * Publishes a quote for `instrument_id` into the per-account bucket of every
 * account in `account_ids` and the per-group bucket of every group in
 * `account_group_ids`, replacing each target's snapshot.
 *
 * `source_age_secs` plus `source_age_nanos` is the time elapsed since the
 * source observed the quote. The parts are normalized with saturating
 * arithmetic.
 *
 * A null pointer with a matching length of `0` is a valid empty list.
 *
 * Status:
 * - `Ok`: all targets were written;
 * - `UnknownInstrument`: `instrument_id` is not registered;
 * - `NoTarget`: both `account_ids` and `account_group_ids` are empty; use
 *   `openpit_marketdata_service_push` to write the default bucket;
 * - `Error`: `service` is null or `quote` carries an invalid price; if
 *   `out_error` is not null, a caller-owned `OpenPitSharedString` error
 *   handle was written.
 */
OpenPitMarketDataRegisterStatus openpit_marketdata_service_push_for(
    const OpenPitMarketDataService * service,
    OpenPitMarketDataInstrumentId instrument_id,
    OpenPitMarketDataQuote quote,
    uint64_t source_age_secs,
    uint32_t source_age_nanos,
    const OpenPitParamAccountId * account_ids,
    size_t account_ids_len,
    const OpenPitParamAccountGroupId * account_group_ids,
    size_t account_group_ids_len,
    OpenPitOutError out_error
);

/**
 * Publishes a quote for `instrument`, replacing the stored snapshot.
 *
 * If `instrument` is unregistered, a named slot is created with the
 * service-default TTL.
 *
 * `source_age_secs` plus `source_age_nanos` is the time elapsed since the
 * source observed the quote. The parts are normalized with saturating
 * arithmetic.
 *
 * Success:
 * - returns `true` and writes the instrument's id to `out_id`.
 *
 * Error:
 * - returns `false` when `service`/`out_id` is null, the instrument payload
 *   is invalid, or `quote` carries an invalid price;
 * - if `out_error` is not null, writes a caller-owned `OpenPitSharedString`
 *   error handle.
 */
bool openpit_marketdata_service_push_by_instrument(
    const OpenPitMarketDataService * service,
    const OpenPitInstrument * instrument,
    OpenPitMarketDataQuote quote,
    uint64_t source_age_secs,
    uint32_t source_age_nanos,
    OpenPitMarketDataInstrumentId * out_id,
    OpenPitOutError out_error
);

/**
 * Reads the latest quote for `(instrument_id, account_id)` under the given
 * resolution. Policy callbacks supply their context's snapshotted
 * account/group instead of reading public registries again; repeated
 * pair/resolution queries share one result for this engine call.
 *
 * `resolve_account_group` is a **required** callback that supplies the reading
 * account's group **lazily** - it is invoked only when the resolution mode
 * would consult a group or default-group bucket and the per-account bucket has
 * no quote. The callback receives the caller-supplied `user_data` context
 * pointer and, when the account belongs to a group, writes the group id to
 * `out_account_group_id` and returns `Found`; when the account has no group it
 * returns `NoGroup`; when the group cannot be determined it returns `Failed`.
 * Pass `OPENPIT_DEFAULT_ACCOUNT_GROUP` (`0`) to target the default group
 * bucket.
 *
 * `resolution` controls which buckets are consulted, in order, when the
 * more-specific bucket has no quote.
 *
 * Status:
 * - `Found`: a usable quote was written to `out_quote`;
 * - `Unavailable`: registered but no usable quote (never pushed or cleared);
 * - `UnknownInstrument`: `instrument_id` is not registered;
 * - `QuoteExpired`: selected quote aged past TTL; the stale quote was
 *   written to `out_quote`;
 * - `AccountGroupResolutionFailed`: `resolve_account_group` returned
 *   `Failed`; `out_quote` is left untouched. A failed resolution is never
 *   degraded into "the account has no group", because that would silently
 *   move the read onto the default-group bucket;
 * - `Error`: `resolution` is not one of the documented selector constants,
 *   or `service`, `resolve_account_group`, or `out_quote` is null, or the
 *   core reported a market-data error this ABI does not map; `out_quote` is
 *   left untouched.
 *
 * Contract:
 * - `service`, `resolve_account_group`, and `out_quote` must be valid
 *   non-null pointers. Passing null for any of them returns `Error` with
 *   `out_quote` left untouched.
 */
OpenPitMarketDataGetStatus openpit_marketdata_service_get(
    const OpenPitMarketDataService * service,
    OpenPitMarketDataInstrumentId instrument_id,
    OpenPitParamAccountId account_id,
    OpenPitMarketDataAccountGroupResolver resolve_account_group,
    void * user_data,
    OpenPitMarketDataQuoteResolution resolution,
    OpenPitMarketDataQuote * out_quote
);

/**
 * Resolves `instrument` to its registered id.
 *
 * Success:
 * - returns `true` and writes the id to `out_id` when `instrument` is
 *   registered by name;
 * - returns `false` (without writing `out_id`) when the instrument is not
 *   registered, the instrument payload is invalid, or `service`/`out_id` is
 *   null.
 *
 * This call does not use `out_error`: a `false` result simply means "not
 * resolved".
 */
bool openpit_marketdata_service_resolve(
    const OpenPitMarketDataService * service,
    const OpenPitInstrument * instrument,
    OpenPitMarketDataInstrumentId * out_id
);

/**
 * Allocates an empty lock.
 *
 * Success:
 * - always returns a non-null caller-owned handle.
 *
 * Cleanup:
 * - the caller MUST release the returned handle with
 *   `openpit_destroy_pretrade_pre_trade_lock` exactly once.
 */
OpenPitPretradePreTradeLock * openpit_create_pretrade_pre_trade_lock(void);

/**
 * Releases a lock handle.
 *
 * Contract:
 * - passing null is allowed;
 * - after this call the pointer is invalid;
 * - this function always succeeds.
 */
void openpit_destroy_pretrade_pre_trade_lock(
    OpenPitPretradePreTradeLock * handle
);

/**
 * Returns a deep copy of `lock`.
 *
 * Success:
 * - returns a non-null caller-owned handle independent of `lock`.
 *
 * Error:
 * - returns null when `lock` is null.
 *
 * Cleanup:
 * - the caller MUST release the returned handle with
 *   `openpit_destroy_pretrade_pre_trade_lock` exactly once.
 */
OpenPitPretradePreTradeLock * openpit_pretrade_pre_trade_lock_clone(
    const OpenPitPretradePreTradeLock * lock
);

/**
 * Total number of stored prices across all groups.
 *
 * `lock` must be a valid non-null handle. Passing null aborts the process.
 */
size_t openpit_pretrade_pre_trade_lock_len(
    const OpenPitPretradePreTradeLock * lock
);

/**
 * Returns `true` when the lock carries no price records.
 *
 * `lock` must be a valid non-null handle. Passing null aborts the process.
 */
bool openpit_pretrade_pre_trade_lock_is_empty(
    const OpenPitPretradePreTradeLock * lock
);

/**
 * Appends `price` under `policy_group_id`.
 *
 * Success:
 * - returns `true`; the lock now carries one extra record for
 *   `policy_group_id`.
 *
 * Error:
 * - returns `false` when `lock` is null or when `price` fails domain
 *   validation;
 * - if `out_error` is not null, writes a caller-owned `OpenPitSharedString`
 *   error handle that MUST be released with `openpit_destroy_shared_string`.
 */
bool openpit_pretrade_pre_trade_lock_push(
    OpenPitPretradePreTradeLock * lock,
    uint16_t policy_group_id,
    OpenPitParamPrice price,
    OpenPitOutError out_error
);

/**
 * Appends every `(policy_group_id, price)` record from `entries` into `lock`.
 *
 * `entries_ptr`/`entries_len` describe an array of
 * `OpenPitPretradePreTradeLockEntry`. A zero length is allowed and leaves the
 * lock unchanged regardless of `entries_ptr`.
 *
 * Success:
 * - returns `true`; every record has been appended in input order.
 *
 * Error:
 * - returns `false` when `lock` is null, when `entries_ptr` is null while
 *   `entries_len` is non-zero, or when any price fails domain validation; on
 *   the first invalid price no record is appended;
 * - if `out_error` is not null, writes a caller-owned `OpenPitSharedString`
 *   error handle that MUST be released with `openpit_destroy_shared_string`.
 */
bool openpit_pretrade_pre_trade_lock_push_many(
    OpenPitPretradePreTradeLock * lock,
    const OpenPitPretradePreTradeLockEntry * entries_ptr,
    size_t entries_len,
    OpenPitOutError out_error
);

/**
 * Builds a new lock populated from the given `(policy_group_id, price)`
 * records.
 *
 * `entries_ptr`/`entries_len` describe an array of
 * `OpenPitPretradePreTradeLockEntry`. A zero length is allowed and yields an
 * empty lock regardless of `entries_ptr`.
 *
 * Success:
 * - returns a non-null caller-owned lock handle.
 *
 * Error:
 * - returns null when `entries_ptr` is null while `entries_len` is non-zero
 *   or when any price fails domain validation;
 * - if `out_error` is not null, writes a caller-owned `OpenPitSharedString`
 *   error handle that MUST be released with `openpit_destroy_shared_string`.
 *
 * Cleanup:
 * - on success the caller MUST release the returned handle with
 *   `openpit_destroy_pretrade_pre_trade_lock` exactly once.
 */
OpenPitPretradePreTradeLock *
openpit_create_pretrade_pre_trade_lock_from_entries(
    const OpenPitPretradePreTradeLockEntry * entries_ptr,
    size_t entries_len,
    OpenPitOutError out_error
);

/**
 * Appends every record from `src` into `dst`, leaving `src` unchanged.
 *
 * Success:
 * - returns `true`; `dst` now also carries every record from `src`.
 *
 * Error:
 * - returns `false` when `dst` or `src` is null;
 * - if `out_error` is not null, writes a caller-owned `OpenPitSharedString`
 *   error handle that MUST be released with `openpit_destroy_shared_string`.
 */
bool openpit_pretrade_pre_trade_lock_merge(
    OpenPitPretradePreTradeLock * dst,
    const OpenPitPretradePreTradeLock * src,
    OpenPitOutError out_error
);

/**
 * Releases a caller-owned lock price list.
 *
 * Contract:
 * - `handle` must be a valid non-null pointer;
 * - this function always succeeds.
 */
void openpit_destroy_pretrade_pre_trade_lock_prices(
    OpenPitPretradePreTradeLockPrices * handle
);

/**
 * Borrows a read-only view of a lock price list.
 *
 * `handle` must be a valid non-null pointer; violating this triggers a panic.
 *
 * Returns an unset view (`ptr == null`, `len == 0`) when the list is empty.
 * The view remains valid only while `handle` is alive.
 */
OpenPitPretradePreTradeLockPricesView
openpit_pretrade_pre_trade_lock_prices_view(
    const OpenPitPretradePreTradeLockPrices * handle
);

/**
 * Returns the prices stored under `policy_group_id`.
 *
 * Single-price case:
 * - when the group holds exactly one price, it is written directly to
 *   `out_price`.
 *
 * Status:
 * - `Error`: `lock`, `out_price`, or `out_prices` is null; `out_error`
 *   receives an error handle when provided.
 * - `Empty`: the call succeeded and the group has no prices; `out_price` and
 *   `out_prices` are left untouched.
 * - `One`: the call succeeded and `out_price` contains the only stored
 *   price; `out_prices` is left untouched.
 * - `List`: the call succeeded and `out_prices` contains a caller-owned
 *   list. `out_price` is left untouched.
 *
 * Cleanup:
 * - when status is `List`, the caller MUST release `*out_prices` with
 *   `openpit_destroy_pretrade_pre_trade_lock_prices` exactly once.
 */
OpenPitPretradePreTradeLockPricesStatus
openpit_pretrade_pre_trade_lock_prices_of(
    const OpenPitPretradePreTradeLock * lock,
    uint16_t policy_group_id,
    OpenPitParamPrice * out_price,
    OpenPitPretradePreTradeLockPrices ** out_prices,
    OpenPitOutError out_error
);

/**
 * Returns a caller-owned snapshot of every `(policy_group_id, price)` record
 * stored in `lock`, in iteration order (default-group records first, then each
 * non-default group in insertion order).
 *
 * `lock` must be a valid non-null handle. Passing null aborts the process.
 *
 * Cleanup:
 * - the caller MUST release the returned handle with
 *   `openpit_destroy_pretrade_pre_trade_lock_entries` exactly once.
 */
OpenPitPretradePreTradeLockEntries * openpit_pretrade_pre_trade_lock_entries(
    const OpenPitPretradePreTradeLock * lock
);

/**
 * Releases a caller-owned lock entry snapshot.
 *
 * Contract:
 * - `handle` must be a valid non-null pointer;
 * - this function always succeeds.
 */
void openpit_destroy_pretrade_pre_trade_lock_entries(
    OpenPitPretradePreTradeLockEntries * handle
);

/**
 * Borrows a read-only view of a lock entry snapshot.
 *
 * `handle` must be a valid non-null pointer; violating this triggers a panic.
 *
 * Returns an unset view (`ptr == null`, `len == 0`) when the snapshot is
 * empty. The view remains valid only while `handle` is alive.
 */
OpenPitPretradePreTradeLockEntriesView
openpit_pretrade_pre_trade_lock_entries_view(
    const OpenPitPretradePreTradeLockEntries * handle
);

/**
 * Serializes the lock as MessagePack.
 *
 * Success:
 * - returns a non-null caller-owned `OpenPitSharedBytes` carrying the
 *   MessagePack payload.
 *
 * Error:
 * - returns null when `lock` is null or when the encoder fails;
 * - if `out_error` is not null, writes a caller-owned `OpenPitSharedString`
 *   error handle that MUST be released with `openpit_destroy_shared_string`.
 *
 * Cleanup:
 * - on success the caller MUST release the returned handle with
 *   `openpit_destroy_shared_bytes` exactly once.
 */
OpenPitSharedBytes * openpit_pretrade_pre_trade_lock_to_msgpack(
    const OpenPitPretradePreTradeLock * lock,
    OpenPitOutError out_error
);

/**
 * Builds a new lock from a MessagePack payload.
 *
 * Success:
 * - returns a non-null caller-owned lock handle.
 *
 * Error:
 * - returns null when `data_ptr` is null or when the payload cannot be
 *   decoded;
 * - if `out_error` is not null, writes a caller-owned `OpenPitSharedString`
 *   error handle that MUST be released with `openpit_destroy_shared_string`.
 *
 * Cleanup:
 * - on success the caller MUST release the returned handle with
 *   `openpit_destroy_pretrade_pre_trade_lock` exactly once.
 */
OpenPitPretradePreTradeLock *
openpit_create_pretrade_pre_trade_lock_from_msgpack(
    const uint8_t * data_ptr,
    size_t data_len,
    OpenPitOutError out_error
);

/**
 * Serializes the lock as compact JSON.
 *
 * Success:
 * - returns a non-null caller-owned `OpenPitSharedString` carrying the JSON
 *   payload.
 *
 * Error:
 * - returns null when `lock` is null or when the encoder fails;
 * - if `out_error` is not null, writes a caller-owned `OpenPitSharedString`
 *   error handle that MUST be released with `openpit_destroy_shared_string`.
 *
 * Cleanup:
 * - on success the caller MUST release the returned handle with
 *   `openpit_destroy_shared_string` exactly once.
 */
OpenPitSharedString * openpit_pretrade_pre_trade_lock_to_json(
    const OpenPitPretradePreTradeLock * lock,
    OpenPitOutError out_error
);

/**
 * Builds a new lock from a JSON payload produced by
 * `openpit_pretrade_pre_trade_lock_to_json` (or any compatible serializer).
 *
 * `text_ptr`/`text_len` describe a UTF-8 byte sequence.
 *
 * Success:
 * - returns a non-null caller-owned lock handle.
 *
 * Error:
 * - returns null when `text_ptr` is null or when the payload cannot be
 *   decoded (invalid UTF-8 or invalid lock JSON);
 * - if `out_error` is not null, writes a caller-owned `OpenPitSharedString`
 *   error handle that MUST be released with `openpit_destroy_shared_string`.
 *
 * Cleanup:
 * - on success the caller MUST release the returned handle with
 *   `openpit_destroy_pretrade_pre_trade_lock` exactly once.
 */
OpenPitPretradePreTradeLock * openpit_create_pretrade_pre_trade_lock_from_json(
    const uint8_t * text_ptr,
    size_t text_len,
    OpenPitOutError out_error
);

/**
 * Serializes the lock as CBOR.
 *
 * Success:
 * - returns a non-null caller-owned `OpenPitSharedBytes` carrying the CBOR
 *   payload.
 *
 * Error:
 * - returns null when `lock` is null or when the encoder fails;
 * - if `out_error` is not null, writes a caller-owned `OpenPitSharedString`
 *   error handle that MUST be released with `openpit_destroy_shared_string`.
 *
 * Cleanup:
 * - on success the caller MUST release the returned handle with
 *   `openpit_destroy_shared_bytes` exactly once.
 */
OpenPitSharedBytes * openpit_pretrade_pre_trade_lock_to_cbor(
    const OpenPitPretradePreTradeLock * lock,
    OpenPitOutError out_error
);

/**
 * Builds a new lock from a CBOR payload.
 *
 * Success:
 * - returns a non-null caller-owned lock handle.
 *
 * Error:
 * - returns null when `data_ptr` is null or when the payload cannot be
 *   decoded;
 * - if `out_error` is not null, writes a caller-owned `OpenPitSharedString`
 *   error handle that MUST be released with `openpit_destroy_shared_string`.
 *
 * Cleanup:
 * - on success the caller MUST release the returned handle with
 *   `openpit_destroy_pretrade_pre_trade_lock` exactly once.
 */
OpenPitPretradePreTradeLock * openpit_create_pretrade_pre_trade_lock_from_cbor(
    const uint8_t * data_ptr,
    size_t data_len,
    OpenPitOutError out_error
);

/**
 * Serializes the lock using the in-process binary-stable raw layout.
 *
 * `lock` must be a valid non-null handle; violating this triggers a panic.
 *
 * Success:
 * - always returns a non-null caller-owned `OpenPitSharedBytes` carrying the
 *   raw payload.
 *
 * Cleanup:
 * - the caller MUST release the returned handle with
 *   `openpit_destroy_shared_bytes` exactly once.
 */
OpenPitSharedBytes * openpit_pretrade_pre_trade_lock_to_raw(
    const OpenPitPretradePreTradeLock * lock
);

/**
 * Builds a new lock from a raw payload produced by
 * `openpit_pretrade_pre_trade_lock_to_raw`.
 *
 * Success:
 * - returns a non-null caller-owned lock handle.
 *
 * Error:
 * - returns null when `data_ptr` is null or when the payload cannot be
 *   decoded;
 * - if `out_error` is not null, writes a caller-owned `OpenPitSharedString`
 *   error handle that MUST be released with `openpit_destroy_shared_string`.
 *
 * Cleanup:
 * - on success the caller MUST release the returned handle with
 *   `openpit_destroy_pretrade_pre_trade_lock` exactly once.
 */
OpenPitPretradePreTradeLock * openpit_create_pretrade_pre_trade_lock_from_raw(
    const uint8_t * data_ptr,
    size_t data_len,
    OpenPitOutError out_error
);

/**
 * Creates an empty core instrument reference book.
 *
 * The returned handle is caller-owned and must be released with
 * [`openpit_destroy_reference_book`].
 */
OpenPitReferenceBook * openpit_create_reference_book(void);

/**
 * Releases a caller-owned reference-book handle.
 *
 * Passing null is allowed and has no effect.
 */
void openpit_destroy_reference_book(
    OpenPitReferenceBook * book
);

/**
 * Registers `instrument` under the next available reference-book ID.
 *
 * `out_id` receives the assigned ID on success. The function reports duplicate
 * registrations through its return status; malformed inputs use `out_error`.
 */
OpenPitReferenceBookRegisterStatus openpit_reference_book_register(
    OpenPitReferenceBook * book,
    const OpenPitInstrument * instrument,
    OpenPitInstrumentId * out_id,
    OpenPitOutError out_error
);

/**
 * Registers `instrument` under a caller-assigned `instrument_id`.
 *
 * `out_id` receives the same ID on success. The supplied ID can be reused in
 * an independent market-data registration.
 */
OpenPitReferenceBookRegisterStatus openpit_reference_book_register_with_id(
    OpenPitReferenceBook * book,
    const OpenPitInstrument * instrument,
    OpenPitInstrumentId instrument_id,
    OpenPitInstrumentId * out_id,
    OpenPitOutError out_error
);

/**
 * Resolves an instrument to its reference-book ID.
 *
 * Returns `true` and populates `out_id` when the instrument is registered.
 * Returns `false` when it is absent or an input pointer is null.
 */
bool openpit_reference_book_resolve(
    const OpenPitReferenceBook * book,
    const OpenPitInstrument * instrument,
    OpenPitInstrumentId * out_id
);

/**
 * Sets the settlement scheme for a registered instrument.
 *
 * Invalid raw settlement-unit codes are rejected before a core enum is
 * constructed. `UnknownInstrument` means the book has no matching ID.
 */
OpenPitReferenceBookStatus openpit_reference_book_set_settlement_scheme(
    OpenPitReferenceBook * book,
    OpenPitInstrumentId instrument_id,
    OpenPitSettlementScheme settlement_scheme,
    OpenPitOutError out_error
);

/**
 * Clears the settlement scheme for a registered instrument.
 */
OpenPitReferenceBookStatus openpit_reference_book_clear_settlement_scheme(
    OpenPitReferenceBook * book,
    OpenPitInstrumentId instrument_id,
    OpenPitOutError out_error
);

/**
 * Retrieves the settlement scheme for a registered instrument.
 *
 * `Ok` with `out_is_set == false` means that the instrument is registered but
 * has no settlement scheme. `UnknownInstrument` means that `instrument_id` is
 * not registered. On `Ok` with `out_is_set == true`, `out_scheme` receives the
 * configured value.
 */
OpenPitReferenceBookStatus openpit_reference_book_get_settlement_scheme(
    const OpenPitReferenceBook * book,
    OpenPitInstrumentId instrument_id,
    OpenPitSettlementScheme * out_scheme,
    bool * out_is_set,
    OpenPitOutError out_error
);

/**
 * Copies a UTF-8 view into a new caller-owned shared-string handle.
 *
 * Returns null only when `value.ptr` is null. Invalid UTF-8 bytes are replaced
 * with the Unicode replacement character, so callback error details remain
 * distinguishable from a missing payload. The returned handle MUST be released
 * with `openpit_destroy_shared_string`. This constructor is intended for
 * callback error channels whose payload must remain valid after the callback
 * returns.
 *
 * # Safety
 *
 * A non-null `value.ptr` must point to `value.len` readable bytes for the
 * duration of this call.
 */
OpenPitSharedString * openpit_create_shared_string(
    OpenPitStringView value
);

/**
 * Releases a `OpenPitSharedString` handle.
 *
 * Null input is a no-op.
 *
 * After this call, the handle and any `OpenPitStringView` previously obtained
 * from it are invalid and must not be used.
 */
void openpit_destroy_shared_string(
    OpenPitSharedString * handle
);

/**
 * Borrows a read-only view of the bytes stored in the handle.
 *
 * Returns an unset view (`ptr == null`, `len == 0`) when `handle` is null.
 *
 * The returned view is valid only while `handle` remains alive. The caller
 * must copy the bytes if they must outlive the handle.
 */
OpenPitStringView openpit_shared_string_view(
    const OpenPitSharedString * handle
);

#ifdef __cplusplus
}
#endif

#endif
