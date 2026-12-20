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

//! Runtime built-in policy configuration for the JS binding.

use openpit::pretrade::policies::{
    OrderSizeLimitPolicyError, PnlBoundsKillSwitchPolicyError, RateLimitPolicyError,
    ReviewRulePolicyError, SpotFundsConfigError,
};
use wasm_bindgen::convert::TryFromJsValue;
use wasm_bindgen::prelude::*;

use crate::domain::{
    clone_wrapper_value, has_own_field, is_plain_object, parse_asset, parse_bounded_number,
    read_field, reject_unknown_keys, resolve_account_group_id, resolve_account_id,
    resolve_optional_quantity, resolve_pnl,
};
use crate::engine::EngineTrait;
use crate::error::{configure_error_to_js, make_error, ErrorKind};
use crate::outcome::resolve_pnl_state;
use crate::policy::order_size_limit::{
    JsOrderSizeAccountAssetBarrier, JsOrderSizeAssetBarrier, JsOrderSizeBrokerBarrier,
};
use crate::policy::pnl_killswitch::{
    JsPnlBoundsAccountAssetBarrierUpdate, JsPnlBoundsBrokerBarrier,
};
use crate::policy::rate_limit::{
    JsRateLimitAccountAssetBarrier, JsRateLimitAccountBarrier, JsRateLimitAssetBarrier,
    JsRateLimitBrokerBarrier,
};
use crate::policy::review_rule::JsReviewRule;
use crate::policy::spot_funds::{
    parse_limit_mode, parse_pricing_source, JsSpotFundsOverride,
    JsSpotFundsPnlBoundsAccountBarrier, JsSpotFundsPnlBoundsAccountGroupBarrier,
    JsSpotFundsPnlBoundsBarrier,
};
use crate::policy::{parse_rule_mode, CallbackErrorScope};
use crate::result::{JsAccountBlockOutcomes, JsPolicyConfigurationResult};

#[wasm_bindgen(typescript_custom_section)]
const CONFIGURE_TS: &'static str = r#"
/**
 * Runtime rate-limit configuration options.
 * Unknown keys throw `TypeError`.
 * Omitted, `undefined` or `null` fields leave their axis unchanged. A
 * supplied iterable replaces every mode on the axis, and an empty one clears
 * it. Clearing every axis is valid; the policy then admits every order.
 * Repeated (key, mode) pairs throw `PolicyConfigureError` and leave the
 * previous settings unchanged.
 * Clearing an account or account-and-asset barrier keeps that key's
 * sliding-window log; re-adding the key resumes counting orders still inside
 * its window, rejected orders included. Re-added broker and asset barriers
 * start fresh windows.
 */
export interface RateLimitConfigureOptions {
  brokerBarriers?: Iterable<RateLimitBrokerBarrier> | null;
  assetBarriers?: Iterable<RateLimitAssetBarrier> | null;
  accountBarriers?: Iterable<RateLimitAccountBarrier> | null;
  accountAssetBarriers?: Iterable<RateLimitAccountAssetBarrier> | null;
}

/**
 * Runtime generic P&L-bounds kill-switch configuration options.
 * Unknown keys throw `TypeError`.
 */
export interface PnlBoundsKillswitchConfigureOptions {
  brokerBarriers?: Iterable<PnlBoundsBrokerBarrier> | null;
  accountBarriers?: Iterable<PnlBoundsAccountAssetBarrierUpdate> | null;
}

/**
 * Runtime generic P&L accumulator assignment options.
 * Unknown keys throw `TypeError`.
 */
export interface SetAccountPnlOptions {
  account: AccountId | number | bigint | string;
  settlementAsset: string;
  pnl: Pnl | string | number | bigint;
}

/**
 * Runtime order-size-limit configuration options.
 * Unknown keys throw `TypeError`.
 * Omitted, `undefined` or `null` fields leave their axis unchanged. A
 * supplied iterable replaces the whole axis, and an empty one clears it.
 * `clearBroker: true` removes the broker barrier. Clearing every axis is
 * valid; the policy then admits every order.
 */
export interface OrderSizeLimitConfigureOptions {
  broker?: OrderSizeBrokerBarrier | null;
  clearBroker?: boolean;
  assetBarriers?: Iterable<OrderSizeAssetBarrier> | null;
  accountAssetBarriers?: Iterable<OrderSizeAccountAssetBarrier> | null;
}

/**
 * Runtime review-rule configuration. Omitted or null rules keep their level.
 * Unknown keys throw `TypeError`.
 * A supplied iterable replaces its entire level, and an empty one clears it.
 * Set `clearGlobalRule` to remove the global rule.
 */
export interface ReviewRuleConfigureOptions {
  globalRule?: ReviewRule | null;
  clearGlobalRule?: boolean;
  accountGroupRules?: Iterable<ReviewRule> | null;
  accountRules?: Iterable<ReviewRule> | null;
}

/**
 * Spot-funds per-account limit-mode runtime entry.
 * Unknown keys throw `TypeError`.
 */
export interface SpotFundsLimitModeAccountEntry {
  accountId: AccountId | number | bigint | string;
  mode?: import("../types.js").SpotFundsLimitMode | null;
}

/**
 * Spot-funds per-account-group limit-mode runtime entry.
 * Unknown keys throw `TypeError`.
 */
export interface SpotFundsLimitModeAccountGroupEntry {
  accountGroupId: AccountGroupId | number | bigint | string;
  mode?: import("../types.js").SpotFundsLimitMode | null;
}

/**
 * Position bound keyed by spot-funds account, asset and rule mode.
 * Unknown keys throw `TypeError`.
 */
export interface SpotFundsPositionLimitEntry {
  accountId: AccountId | number | bigint | string;
  asset: string;
  /**
   * Rule mode; omitted, undefined or null means Reject. Non-strings throw
   * TypeError; unknown strings throw RangeError.
   */
  mode?: import("../types.js").RuleMode | null;
  /** Inclusive magnitude; null clears only this mode's bound. */
  limit: Quantity | string | number | bigint | null;
}

/**
 * Runtime spot-funds slippage, pricing, limit-mode, and position options.
 * Unknown keys throw `TypeError`.
 */
export interface SpotFundsConfigureOptions {
  globalSlippageBps?: number;
  pricingSource?: import("../types.js").SpotFundsPricingSource | null;
  overrides?: Iterable<SpotFundsOverride> | null;
  /**
   * Enforce, TrackOnly, ReviewWithHold or ReviewWithoutHold. Review modes
   * request review on insufficient funds with or without a hold respectively;
   * sufficient funds produce a normal hold without a mark. Omit or pass null
   * to leave the global mode unchanged.
   */
  globalLimitMode?: import("../types.js").SpotFundsLimitMode | null;
  accountLimitModes?: Iterable<SpotFundsLimitModeAccountEntry> | null;
  accountGroupLimitModes?: Iterable<SpotFundsLimitModeAccountGroupEntry> | null;
  /**
   * Pin, replace, or clear an inclusive long and short position magnitude per
   * (account, asset, mode). Each entry requires a limit; null clears only that
   * mode's bound. Other modes are unchanged by upsert or clear. Repeated keys
   * throw PolicyConfigureError without applying any changes. Omit
   * this option or pass null to leave existing bounds unchanged.
   * The checked position starts with recorded available plus held. A long
   * projection adds open incoming; a short projection subtracts open held.
   * Fills and releases never take either below zero; when an account
   * adjustment leaves the order side's one negative, that projection is
   * undefined and every configured limit reports PositionLimitExceeded in its
   * own mode. Only the side the order moves toward is checked, so a
   * position-reducing order passes while that projection stays within the
   * bound. A Reject breach is PositionLimitExceeded at Order scope; a review
   * breach adds a PositionLimitExceeded review mark with the limit's mode.
   * An inexact projection rejects with ArithmeticOverflow at Order scope in
   * every mode. Changes apply from the next order without re-evaluating open
   * reservations.
   */
  positionLimits?: Iterable<SpotFundsPositionLimitEntry> | null;
  /**
   * Pin, replace, or clear an inclusive short depth per (account, asset,
   * mode). A sale of that asset may then go beyond inventory while its
   * projected position stays at or above minus the depth; the depth also
   * applies in TrackOnly mode, and a position limit on the same asset still
   * bounds both directions. Each entry requires a limit; null clears only
   * that mode's depth, and clearing every mode restores the ordinary funds
   * check on sales. Repeated keys throw PolicyConfigureError without applying
   * any changes. Omit this option or pass null to leave existing depths
   * unchanged. A Reject breach is PositionLimitExceeded at Order scope; a
   * review breach adds a PositionLimitExceeded review mark with the depth's
   * mode. A short depth never authorizes spending the quote asset: the
   * proceeds of the part of a sale beyond inventory are held apart from free
   * funds until the short is covered or closed. A buy needs no free funds for
   * the part of the open short that the asset's incoming amount does not
   * already cover; its fill releases the held proceeds in proportion to the
   * covered quantity and settles the rest of its cost in free funds, even
   * below zero. While free funds in the settlement currency are negative, a
   * new short sale fails with ShortSaleRestriction in the order's limit mode.
   * The depth also bounds an instrument settling in its own underlying asset,
   * but its sale adds no held proceeds and never fails with
   * ShortSaleRestriction, its buy goes through the ordinary funds check, and
   * its trades release proceeds already held only by closing the short.
   * AccountOutcomeEntry.shortProceeds reports each change of the held
   * proceeds, and AccountAdjustmentBalanceOperation.shortProceeds corrects
   * them. Store costBasis in account currency with the proceeds and seed both
   * after restart, or a cover with unknown cost halts account P&L.
   * Changes apply from the next order without re-evaluating open
   * reservations.
   */
  shortLimits?: Iterable<SpotFundsPositionLimitEntry> | null;
}

/**
 * Runtime spot-funds P&L-bounds axis configuration options.
 * Unknown keys throw `TypeError`.
 * Omitted or null options stay unchanged. A supplied iterable replaces every
 * mode of its global slot or group/account axis; an empty iterable clears it.
 * A repeated (tier, id, mode) key throws PolicyConfigureError before any
 * settings apply, leaving every previous setting unchanged.
 * With a known effective account currency, an account-tier mismatch fails
 * closed and blocks the account; account-group and global mismatches are
 * skipped. A known-currency account with no account barrier and no matching
 * fallback has no effective barrier, but its P&L keeps accumulating and
 * publishing. Without an effective currency, the first in-scope barrier
 * applies. Bounds are compared as stored and are never FX-converted.
 */
export interface SpotFundsPnlBoundsKillswitchConfigureOptions {
  globalBarriers?: Iterable<SpotFundsPnlBoundsBarrier> | null;
  accountGroupBarriers?: Iterable<SpotFundsPnlBoundsAccountGroupBarrier> | null;
  accountBarriers?: Iterable<SpotFundsPnlBoundsAccountBarrier> | null;
}

/**
 * Runtime spot-funds P&L accumulator assignment options.
 * Unknown keys throw `TypeError`.
 */
export interface SetSpotFundsAccountPnlOptions {
  account: AccountId | number | bigint | string;
  state: Pnl | string | number | bigint | PnlHaltReason;
}
"#;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(typescript_type = "RateLimitConfigureOptions")]
    pub type RateLimitConfigureOptionsLike;

    #[wasm_bindgen(typescript_type = "PnlBoundsKillswitchConfigureOptions")]
    pub type PnlBoundsKillswitchConfigureOptionsLike;

    #[wasm_bindgen(typescript_type = "SetAccountPnlOptions")]
    pub type SetAccountPnlOptionsLike;

    #[wasm_bindgen(typescript_type = "OrderSizeLimitConfigureOptions")]
    pub type OrderSizeLimitConfigureOptionsLike;

    #[wasm_bindgen(typescript_type = "ReviewRuleConfigureOptions")]
    pub type ReviewRuleConfigureOptionsLike;

    #[wasm_bindgen(typescript_type = "SpotFundsConfigureOptions")]
    pub type SpotFundsConfigureOptionsLike;

    #[wasm_bindgen(typescript_type = "SpotFundsPnlBoundsKillswitchConfigureOptions")]
    pub type SpotFundsPnlBoundsKillswitchConfigureOptionsLike;

    #[wasm_bindgen(typescript_type = "SetSpotFundsAccountPnlOptions")]
    pub type SetSpotFundsAccountPnlOptionsLike;
}

/// Runtime built-in policy configurator.
///
/// Obtained from `Engine.configure()`. It reconfigures the policies of that one
/// engine, so changes made through it are visible to every later call on it.
/// Calling it from a callback of the same engine throws `LifecycleError`.
#[wasm_bindgen(js_name = Configurator)]
#[derive(Clone)]
pub struct JsConfigurator {
    inner: openpit::Configurator<EngineTrait>,
    callback_scope_id: u64,
}

type SpotFundsLimitModeEntry<Identifier> =
    (Identifier, Option<openpit::pretrade::SpotFundsLimitMode>);

#[wasm_bindgen(js_class = Configurator)]
impl JsConfigurator {
    /// Retunes a registered rate-limit policy at runtime.
    /// Omitted or null axes stay unchanged. An iterable replaces every mode
    /// on that axis; an empty iterable clears it. Duplicate (key, mode)
    /// pairs fail without changing the settings.
    ///
    /// # Errors
    ///
    /// Throws `PolicyConfigureError` on unknown policy, type mismatch, or
    /// validation failure. Throws `TypeError` for malformed options. Throws
    /// `LifecycleError` when the owning engine is re-entered synchronously from
    /// one of its policy callbacks.
    /// Unknown option keys throw `TypeError`.
    #[wasm_bindgen(js_name = rateLimit)]
    pub fn rate_limit(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] name: JsValue,
        options: RateLimitConfigureOptionsLike,
    ) -> Result<(), JsValue> {
        let name = crate::domain::require_string(&name, "name")?;
        let name = name.as_str();
        self.ensure_callable()?;
        let options = options.into();
        require_object(
            &options,
            "rateLimit options",
            &[
                "brokerBarriers",
                "assetBarriers",
                "accountBarriers",
                "accountAssetBarriers",
            ],
        )?;
        let broker =
            optional_wrapper_iter_field::<JsRateLimitBrokerBarrier>(&options, "brokerBarriers")?;
        let assets =
            optional_wrapper_iter_field::<JsRateLimitAssetBarrier>(&options, "assetBarriers")?;
        let accounts =
            optional_wrapper_iter_field::<JsRateLimitAccountBarrier>(&options, "accountBarriers")?;
        let account_assets = optional_wrapper_iter_field::<JsRateLimitAccountAssetBarrier>(
            &options,
            "accountAssetBarriers",
        )?;

        self.inner
            .rate_limit(name, |settings| {
                if let Some(barriers) = broker {
                    settings.set_broker_barriers(
                        barriers.into_iter().map(JsRateLimitBrokerBarrier::to_core),
                    )?;
                }
                if let Some(barriers) = assets {
                    settings.set_asset_barriers(
                        barriers.iter().map(JsRateLimitAssetBarrier::to_core),
                    )?;
                }
                if let Some(barriers) = accounts {
                    settings.set_account_barriers(
                        barriers
                            .iter()
                            .copied()
                            .map(JsRateLimitAccountBarrier::to_core),
                    )?;
                }
                if let Some(barriers) = account_assets {
                    settings.set_account_asset_barriers(
                        barriers.iter().map(JsRateLimitAccountAssetBarrier::to_core),
                    )?;
                }
                Ok::<(), RateLimitPolicyError>(())
            })
            .map_err(configure_error_to_js)
    }

    /// Retunes a registered P&L-bounds kill-switch policy at runtime.
    ///
    /// Each supplied list replaces its axis. Broker keys are `(settlementAsset,
    /// mode)` and account keys are `(accountId, settlementAsset, mode)`.
    /// Validation failure preserves both current lists. Runtime updates
    /// preserve accumulated P&L.
    ///
    /// See {@link PnlBoundsKillswitchBuilder} for how barrier breaches are
    /// handled.
    ///
    /// # Errors
    ///
    /// Throws `PolicyConfigureError` on unknown policy, type mismatch, or
    /// validation failure, including a duplicate barrier key. Throws
    /// `TypeError` for malformed options and `LifecycleError` when the owning
    /// engine is re-entered synchronously from one of its policy callbacks.
    /// Unknown option keys throw `TypeError`.
    #[wasm_bindgen(js_name = pnlBoundsKillswitch)]
    pub fn pnl_bounds_killswitch(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] name: JsValue,
        options: PnlBoundsKillswitchConfigureOptionsLike,
    ) -> Result<(), JsValue> {
        let name = crate::domain::require_string(&name, "name")?;
        let name = name.as_str();
        self.ensure_callable()?;
        let options = options.into();
        require_object(
            &options,
            "pnlBoundsKillswitch options",
            &["brokerBarriers", "accountBarriers"],
        )?;
        let brokers =
            optional_wrapper_iter_field::<JsPnlBoundsBrokerBarrier>(&options, "brokerBarriers")?;
        let accounts = optional_wrapper_iter_field::<JsPnlBoundsAccountAssetBarrierUpdate>(
            &options,
            "accountBarriers",
        )?;
        self.inner
            .pnl_bounds_killswitch(name, |settings| {
                if let Some(barriers) = brokers {
                    settings.set_broker_barriers(
                        barriers.iter().map(JsPnlBoundsBrokerBarrier::to_core),
                    )?;
                }
                if let Some(barriers) = accounts {
                    settings.set_account_barriers(
                        barriers
                            .iter()
                            .map(JsPnlBoundsAccountAssetBarrierUpdate::to_core),
                    )?;
                }
                Ok::<(), PnlBoundsKillSwitchPolicyError>(())
            })
            .map_err(configure_error_to_js)
    }

    /// Force-sets live accumulated P&L for one generic P&L kill-switch entry.
    ///
    /// # Errors
    ///
    /// Throws `PolicyConfigureError` on unknown policy, type mismatch, or
    /// validation failure. Throws `TypeError` for malformed options and
    /// `ParamError`, `RangeError`, `AssetError`, or `AccountIdError` for
    /// invalid values. Throws `LifecycleError` when the owning engine is
    /// re-entered synchronously from one of its policy callbacks.
    /// Unknown option keys throw `TypeError`.
    #[wasm_bindgen(js_name = setAccountPnl)]
    pub fn set_account_pnl(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] name: JsValue,
        options: SetAccountPnlOptionsLike,
    ) -> Result<(), JsValue> {
        let name = crate::domain::require_string(&name, "name")?;
        let name = name.as_str();
        self.ensure_callable()?;
        let options = options.into();
        require_object(
            &options,
            "setAccountPnl options",
            &["account", "settlementAsset", "pnl"],
        )?;
        let account = resolve_account_id(required_field(&options, "account")?)?;
        let settlement_asset = parse_asset(&required_string_field(&options, "settlementAsset")?)?;
        let pnl = resolve_pnl(required_field(&options, "pnl")?)?;
        self.inner
            .set_account_pnl(name, account, settlement_asset, pnl)
            .map_err(configure_error_to_js)
    }

    /// Retunes a registered order-size-limit policy at runtime.
    ///
    /// # Errors
    ///
    /// Throws `PolicyConfigureError` on unknown policy, type mismatch, or
    /// validation failure. Throws `TypeError` for malformed options and
    /// `ParamError` when `broker` is supplied with `clearBroker: true`. Throws
    /// `LifecycleError` when the owning engine is re-entered synchronously from
    /// one of its policy callbacks.
    /// Unknown option keys throw `TypeError`.
    #[wasm_bindgen(js_name = orderSizeLimit)]
    pub fn order_size_limit(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] name: JsValue,
        options: OrderSizeLimitConfigureOptionsLike,
    ) -> Result<(), JsValue> {
        let name = crate::domain::require_string(&name, "name")?;
        let name = name.as_str();
        self.ensure_callable()?;
        let options = options.into();
        require_object(
            &options,
            "orderSizeLimit options",
            &[
                "broker",
                "clearBroker",
                "assetBarriers",
                "accountAssetBarriers",
            ],
        )?;
        let broker = optional_wrapper_field::<JsOrderSizeBrokerBarrier>(&options, "broker")?
            .map(|barrier| barrier.to_core());
        let clear_broker = optional_bool_field(&options, "clearBroker")?;
        if broker.is_some() && clear_broker.unwrap_or(false) {
            return Err(make_error(
                ErrorKind::Param,
                "broker and clearBroker cannot be used together",
                Some("Other"),
            ));
        }
        let assets =
            optional_wrapper_iter_field::<JsOrderSizeAssetBarrier>(&options, "assetBarriers")?;
        let account_assets = optional_wrapper_iter_field::<JsOrderSizeAccountAssetBarrier>(
            &options,
            "accountAssetBarriers",
        )?;

        self.inner
            .order_size_limit(name, |settings| {
                if let Some(broker) = broker {
                    settings.set_broker(Some(broker))?;
                } else if clear_broker.unwrap_or(false) {
                    settings.set_broker(None)?;
                }
                if let Some(barriers) = assets {
                    settings.set_asset_barriers(
                        barriers.iter().map(JsOrderSizeAssetBarrier::to_core),
                    )?;
                }
                if let Some(barriers) = account_assets {
                    settings.set_account_asset_barriers(
                        barriers.iter().map(JsOrderSizeAccountAssetBarrier::to_core),
                    )?;
                }
                Ok::<(), OrderSizeLimitPolicyError>(())
            })
            .map_err(configure_error_to_js)
    }

    /// Updates the rules of a named review-rule policy.
    ///
    /// # Errors
    ///
    /// Throws `ParamError` for conflicting global options or a rule placed
    /// at the wrong level. Throws `PolicyConfigureError` for invalid rules,
    /// an unknown name, or a different policy type. Throws `TypeError` for
    /// malformed options. Throws `LifecycleError` when the owning engine is
    /// re-entered synchronously from one of its policy callbacks.
    /// An error leaves every level unchanged.
    /// Unknown option keys throw `TypeError`.
    #[wasm_bindgen(js_name = reviewRule)]
    pub fn review_rule(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] name: JsValue,
        options: ReviewRuleConfigureOptionsLike,
    ) -> Result<(), JsValue> {
        let name = crate::domain::require_string(&name, "name")?;
        let name = name.as_str();
        self.ensure_callable()?;
        let options = options.into();
        require_object(
            &options,
            "reviewRule options",
            &[
                "globalRule",
                "clearGlobalRule",
                "accountGroupRules",
                "accountRules",
            ],
        )?;
        let global = optional_wrapper_field::<JsReviewRule>(&options, "globalRule")?;
        let clear_global = optional_bool_field(&options, "clearGlobalRule")? == Some(true);
        if global.is_some() && clear_global {
            return Err(review_rule_shape_error(
                "globalRule and clearGlobalRule cannot be used together".to_owned(),
            ));
        }
        let global = global
            .map(JsReviewRule::into_global)
            .transpose()
            .map_err(review_rule_shape_error)?;
        let groups = optional_wrapper_iter_field::<JsReviewRule>(&options, "accountGroupRules")?
            .map(|rules| {
                rules
                    .into_iter()
                    .map(JsReviewRule::into_account_group)
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()
            .map_err(review_rule_shape_error)?;
        let accounts = optional_wrapper_iter_field::<JsReviewRule>(&options, "accountRules")?
            .map(|rules| {
                rules
                    .into_iter()
                    .map(JsReviewRule::into_account)
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()
            .map_err(review_rule_shape_error)?;
        self.inner
            .review_rule(name, |settings| {
                if clear_global || global.is_some() {
                    settings.set_global(global)?;
                }
                if let Some(groups) = groups {
                    settings.set_account_group_rules(groups)?;
                }
                if let Some(accounts) = accounts {
                    settings.set_account_rules(accounts)?;
                }
                Ok::<(), ReviewRulePolicyError>(())
            })
            .map_err(configure_error_to_js)
    }

    /// Retunes a registered spot-funds policy at runtime.
    ///
    /// # Errors
    ///
    /// Throws `PolicyConfigureError` on unknown policy, type mismatch, or
    /// validation failure, including a repeated key in `positionLimits` or
    /// `shortLimits`. Throws `TypeError` for malformed options, including
    /// a non-string mode in a `positionLimits` or `shortLimits` entry. Throws
    /// `ParamError`/`AssetError`/`AccountIdError` for invalid values. Throws
    /// `RangeError` for an unknown limit mode, `positionLimits` or
    /// `shortLimits` rule mode, or `pricingSource`. It also throws
    /// `RangeError` when a numeric `globalSlippageBps` is not an integer in
    /// `0..=65535`. A numeric `positionLimits` or `shortLimits` entry's
    /// `limit` throws `TypeError` for a fractional or non-finite number, or
    /// `RangeError` for an integer beyond the safe range.
    /// Throws `LifecycleError` when the owning engine is re-entered
    /// synchronously from one of its policy callbacks. Unknown option or entry
    /// keys throw `TypeError`.
    #[wasm_bindgen(js_name = spotFunds)]
    pub fn spot_funds(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] name: JsValue,
        options: SpotFundsConfigureOptionsLike,
    ) -> Result<(), JsValue> {
        let name = crate::domain::require_string(&name, "name")?;
        let name = name.as_str();
        self.ensure_callable()?;
        let options = options.into();
        require_object(
            &options,
            "spotFunds options",
            &[
                "globalSlippageBps",
                "pricingSource",
                "overrides",
                "globalLimitMode",
                "accountLimitModes",
                "accountGroupLimitModes",
                "positionLimits",
                "shortLimits",
            ],
        )?;
        let global_slippage_bps = optional_u16_field(&options, "globalSlippageBps")?;
        let pricing_source = match read_field(&options, "pricingSource")? {
            value if value.is_undefined() || value.is_null() => None,
            value => Some(parse_pricing_source(&value)?),
        };
        let overrides = optional_wrapper_iter_field::<JsSpotFundsOverride>(&options, "overrides")?;
        let global_limit_mode = parse_limit_mode(&read_field(&options, "globalLimitMode")?)?;
        let account_limit_modes = optional_limit_mode_entries(
            &options,
            "accountLimitModes",
            "accountId",
            resolve_account_id,
        )?;
        let account_group_limit_modes = optional_limit_mode_entries(
            &options,
            "accountGroupLimitModes",
            "accountGroupId",
            resolve_account_group_id,
        )?;
        let position_limits = optional_position_limit_entries(
            read_field(&options, "positionLimits")?,
            "positionLimits",
        )?;
        let short_limits =
            optional_position_limit_entries(read_field(&options, "shortLimits")?, "shortLimits")?;

        self.inner
            .spot_funds(name, |settings| {
                if let Some(bps) = global_slippage_bps {
                    settings.set_global_slippage_bps(bps)?;
                }
                if let Some(source) = pricing_source {
                    settings.set_pricing_source(source);
                }
                if let Some(entries) = overrides {
                    for entry in entries {
                        let (target, override_value) = entry.to_core_entry();
                        settings.set_override(target, override_value)?;
                    }
                }
                if let Some(mode) = global_limit_mode {
                    settings.set_global_limit_mode(mode);
                }
                if let Some(entries) = account_limit_modes {
                    for (account, mode) in entries {
                        settings.set_account_limit_mode(account, mode);
                    }
                }
                if let Some(entries) = account_group_limit_modes {
                    for (group, mode) in entries {
                        settings.set_account_group_limit_mode(group, mode);
                    }
                }
                if let Some(entries) = position_limits {
                    settings.set_position_limits(entries)?;
                }
                if let Some(entries) = short_limits {
                    settings.set_short_limits(entries)?;
                }
                Ok::<(), SpotFundsConfigError>(())
            })
            // None of these axes can change a P&L barrier, so no account block
            // is ever reported here.
            .map(|_| ())
            .map_err(configure_error_to_js)
    }

    /// Retunes the spot-funds account-wide P&L-bounds axis.
    ///
    /// With a known effective account currency, an account-tier mismatch fails
    /// closed and blocks the account; account-group and global mismatches are
    /// skipped. A known-currency account with no account barrier and no
    /// matching fallback has no effective barrier, but its P&L keeps
    /// accumulating and publishing. Without an effective currency, the first
    /// in-scope barrier applies. Bounds are compared as stored and are never
    /// FX-converted.
    ///
    /// An account whose effective barrier changed is evaluated against its
    /// stored account P&L in the same call: an already halted account, or one
    /// already beyond a new reject barrier, is blocked before this call returns
    /// and appears in the returned result, which reports the blocks the engine
    /// has already recorded. Each returned `AccountBlockOutcome` identifies the
    /// affected account together with its newly inserted block. Removing the
    /// last effective barrier reports no block and does not release an existing
    /// block. Clearing an override can expose a fallback barrier; the fallback
    /// is evaluated normally and may record and report a block.
    /// A review breach yields a review mark on the next order without an
    /// account block. Halted P&L and an account-tier currency mismatch reject
    /// and block in any mode.
    ///
    /// # Errors
    ///
    /// Throws `PolicyConfigureError` on unknown policy, type mismatch, or
    /// validation failure. Throws `TypeError` for malformed options. Throws
    /// `LifecycleError` when the owning engine is re-entered synchronously from
    /// one of its policy callbacks.
    /// Unknown option keys throw `TypeError`.
    #[wasm_bindgen(js_name = spotFundsPnlBoundsKillswitch)]
    pub fn spot_funds_pnl_bounds_killswitch(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] name: JsValue,
        options: SpotFundsPnlBoundsKillswitchConfigureOptionsLike,
    ) -> Result<JsAccountBlockOutcomes, JsValue> {
        let name = crate::domain::require_string(&name, "name")?;
        let name = name.as_str();
        self.ensure_callable()?;
        let options = options.into();
        require_object(
            &options,
            "spotFundsPnlBoundsKillswitch options",
            &["globalBarriers", "accountGroupBarriers", "accountBarriers"],
        )?;
        let global =
            optional_wrapper_iter_field::<JsSpotFundsPnlBoundsBarrier>(&options, "globalBarriers")?;
        let account_group = optional_wrapper_iter_field::<JsSpotFundsPnlBoundsAccountGroupBarrier>(
            &options,
            "accountGroupBarriers",
        )?;
        let account = optional_wrapper_iter_field::<JsSpotFundsPnlBoundsAccountBarrier>(
            &options,
            "accountBarriers",
        )?;

        self.inner
            .spot_funds(name, |settings| {
                if let Some(barriers) = global {
                    settings.set_pnl_global_barriers(
                        barriers.iter().map(JsSpotFundsPnlBoundsBarrier::to_core),
                    )?;
                }
                if let Some(barriers) = account_group {
                    settings.set_pnl_account_group_barriers(
                        barriers
                            .iter()
                            .map(JsSpotFundsPnlBoundsAccountGroupBarrier::to_core),
                    )?;
                }
                if let Some(barriers) = account {
                    settings.set_pnl_account_barriers(
                        barriers
                            .iter()
                            .map(JsSpotFundsPnlBoundsAccountBarrier::to_core),
                    )?;
                }
                Ok::<(), SpotFundsConfigError>(())
            })
            .map(|result| JsAccountBlockOutcomes::from_core(&result))
            .map_err(configure_error_to_js)
    }

    /// Force-sets live accumulated spot-funds account-wide P&L state.
    ///
    /// The new state is checked against the effective account P&L barrier in
    /// the same call. A reject-barrier breach or halted state under any barrier
    /// returns the policy-reported block even when the account already has a
    /// block. The engine processes the block request before returning and
    /// preserves the existing first cause.
    ///
    /// # Errors
    ///
    /// Throws `TypeError`, `RangeError`, or `ParamError` for an invalid state,
    /// `AccountIdError` for an invalid account, or `PolicyConfigureError` when
    /// the target policy cannot apply the configuration. Throws
    /// `LifecycleError` when the owning engine is re-entered synchronously from
    /// one of its policy callbacks.
    /// Unknown option keys throw `TypeError`.
    #[wasm_bindgen(js_name = setSpotFundsAccountPnl)]
    pub fn set_spot_funds_account_pnl(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] name: JsValue,
        options: SetSpotFundsAccountPnlOptionsLike,
    ) -> Result<JsPolicyConfigurationResult, JsValue> {
        let name = crate::domain::require_string(&name, "name")?;
        let name = name.as_str();
        self.ensure_callable()?;
        let options = options.into();
        require_object(
            &options,
            "setSpotFundsAccountPnl options",
            &["account", "state"],
        )?;
        let account = resolve_account_id(required_field(&options, "account")?)?;
        let state = resolve_pnl_state(required_field(&options, "state")?)?;
        self.inner
            .set_spot_funds_account_pnl(name, account, state)
            .map(|result| JsPolicyConfigurationResult::from_core(&result))
            .map_err(configure_error_to_js)
    }
}

impl JsConfigurator {
    fn ensure_callable(&self) -> Result<(), JsValue> {
        CallbackErrorScope::ensure_callable(self.callback_scope_id)
    }

    pub(crate) fn from_inner(
        inner: openpit::Configurator<EngineTrait>,
        callback_scope_id: u64,
    ) -> Self {
        Self {
            inner,
            callback_scope_id,
        }
    }
}

fn require_object(value: &JsValue, label: &str, known_keys: &[&str]) -> Result<(), JsValue> {
    require_object_shape(value, label)?;
    reject_unknown_keys(value, label, known_keys)
}

fn require_object_shape(value: &JsValue, label: &str) -> Result<(), JsValue> {
    if is_plain_object(value) {
        Ok(())
    } else {
        Err(make_error(
            ErrorKind::Type,
            &format!("{label} must be a plain object"),
            None,
        ))
    }
}

fn required_field(value: &JsValue, field: &str) -> Result<JsValue, JsValue> {
    let field_value = read_field(value, field)?;
    if field_value.is_undefined() || field_value.is_null() {
        return Err(make_error(
            ErrorKind::Type,
            &format!("{field} is required"),
            None,
        ));
    }
    Ok(field_value)
}

fn required_string_field(value: &JsValue, field: &str) -> Result<String, JsValue> {
    required_field(value, field)?
        .as_string()
        .ok_or_else(|| make_error(ErrorKind::Type, &format!("{field} must be a string"), None))
}

fn optional_bool_field(value: &JsValue, field: &str) -> Result<Option<bool>, JsValue> {
    let field_value = read_field(value, field)?;
    if field_value.is_undefined() || field_value.is_null() {
        return Ok(None);
    }
    field_value
        .as_bool()
        .map(Some)
        .ok_or_else(|| make_error(ErrorKind::Type, &format!("{field} must be a boolean"), None))
}

fn optional_u16_field(value: &JsValue, field: &str) -> Result<Option<u16>, JsValue> {
    let field_value = read_field(value, field)?;
    if field_value.is_undefined() || field_value.is_null() {
        return Ok(None);
    }
    Ok(Some(
        parse_bounded_number(field_value, u64::from(u16::MAX), field)? as u16,
    ))
}

fn optional_wrapper_field<Wrapper>(value: &JsValue, field: &str) -> Result<Option<Wrapper>, JsValue>
where
    Wrapper: TryFromJsValue,
{
    let field_value = read_field(value, field)?;
    if field_value.is_undefined() || field_value.is_null() {
        return Ok(None);
    }
    extract_wrapper(field_value, field).map(Some)
}

fn optional_wrapper_iter_field<Wrapper>(
    value: &JsValue,
    field: &str,
) -> Result<Option<Vec<Wrapper>>, JsValue>
where
    Wrapper: TryFromJsValue,
{
    let field_value = read_field(value, field)?;
    if field_value.is_undefined() || field_value.is_null() {
        return Ok(None);
    }
    collect_wrappers(field_value, field).map(Some)
}

fn collect_wrappers<Wrapper>(value: JsValue, field: &str) -> Result<Vec<Wrapper>, JsValue>
where
    Wrapper: TryFromJsValue,
{
    let iterator = js_sys::try_iter(&value)?.ok_or_else(|| iterable_error(field))?;
    let mut result = Vec::new();
    for item in iterator {
        result.push(extract_wrapper(item?, field)?);
    }
    Ok(result)
}

fn extract_wrapper<Wrapper>(value: JsValue, field: &str) -> Result<Wrapper, JsValue>
where
    Wrapper: TryFromJsValue,
{
    let value = clone_wrapper_value(&value)?.unwrap_or(value);
    Wrapper::try_from_js_value(value).map_err(|_| {
        make_error(
            ErrorKind::Type,
            &format!("{field} contains an invalid entry"),
            None,
        )
    })
}

fn review_rule_shape_error(message: String) -> JsValue {
    make_error(ErrorKind::Param, &message, Some("Other"))
}

fn iterable_error(field: &str) -> JsValue {
    make_error(ErrorKind::Type, &format!("{field} must be iterable"), None)
}

fn optional_limit_mode_entries<Identifier>(
    options: &JsValue,
    field: &str,
    id_field: &str,
    parse_id: impl Fn(JsValue) -> Result<Identifier, JsValue>,
) -> Result<Option<Vec<SpotFundsLimitModeEntry<Identifier>>>, JsValue> {
    let value = read_field(options, field)?;
    if value.is_undefined() || value.is_null() {
        return Ok(None);
    }
    let iterator = js_sys::try_iter(&value)?.ok_or_else(|| iterable_error(field))?;
    let mut entries = Vec::new();
    for item in iterator {
        let item = item?;
        require_object_shape(&item, field)?;
        reject_unknown_keys(&item, &format!("{field} entry"), &[id_field, "mode"])?;
        if !has_own_field(&item, "mode")? {
            continue;
        }
        let id = parse_id(required_field(&item, id_field)?)?;
        let mode = parse_limit_mode(&read_field(&item, "mode")?)?;
        entries.push((id, mode));
    }
    Ok(Some(entries))
}

/// One parsed `positionLimits` entry: account, asset, mode, and the limit to
/// pin or `None` to clear.
type PositionLimitEntry = (
    openpit::param::AccountId,
    openpit::param::Asset,
    openpit::pretrade::RuleMode,
    Option<openpit::param::Quantity>,
);

fn optional_position_limit_entries(
    value: JsValue,
    field: &str,
) -> Result<Option<Vec<PositionLimitEntry>>, JsValue> {
    if value.is_undefined() || value.is_null() {
        return Ok(None);
    }
    let iterator = js_sys::try_iter(&value)?.ok_or_else(|| iterable_error(field))?;
    let mut entries = Vec::new();
    for item in iterator {
        let item = item?;
        require_object(
            &item,
            &format!("{field} entry"),
            &["accountId", "asset", "mode", "limit"],
        )?;
        let mode = parse_rule_mode(&read_field(&item, "mode")?, "mode")?;
        let account_id = resolve_account_id(required_field(&item, "accountId")?)?;
        let asset = parse_asset(&required_string_field(&item, "asset")?)?;
        if !has_own_field(&item, "limit")? {
            return Err(make_error(
                ErrorKind::Type,
                "limit is required; pass null to clear",
                None,
            ));
        }
        let limit_value = read_field(&item, "limit")?;
        if limit_value.is_undefined() {
            return Err(make_error(
                ErrorKind::Type,
                "limit is required; pass null to clear",
                None,
            ));
        }
        let limit = resolve_optional_quantity(limit_value)?;
        entries.push((account_id, asset, mode, limit));
    }
    Ok(Some(entries))
}
