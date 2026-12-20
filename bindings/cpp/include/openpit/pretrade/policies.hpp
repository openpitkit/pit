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

#pragma once

#include "openpit/engine.hpp"
#include "openpit/error.hpp"
#include "openpit/marketdata/instrument_id.hpp"
#include "openpit/marketdata/service.hpp"
#include "openpit/model/model.hpp"
#include "openpit/param/param.hpp"
#include "openpit/pretrade/detail/lists.hpp"
#include "openpit/reject/reject.hpp"
#include "openpit/string.hpp"

#include <openpit.h>

#include <cstddef>
#include <cstdint>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

// Built-in pre-trade policy configurations.
//
// Each policy is configured by a small value object carrying its barriers, then
// registered on an `openpit::EngineBuilder` via `AddTo(builder)`. Failures such
// as missing barriers, a consumed builder, or invalid arguments surface as a
// thrown `openpit::Error`.
//
// Financial limits use `openpit::param` value types and assets own their
// storage.

namespace openpit::pretrade::policies {

// Base price the spot-funds policy uses to size market-order reservations.
// A market buy sized by quantity reserves at no less than the same quote's ask,
// when present. The configured base must still exist and be positive.
// Buys by volume and sells use the slippage-adjusted base price as-is.
enum class SpotFundsPricingSource : std::uint8_t {
  Mark = 0,
  BookTop = 1,
};

// Runtime limit mode for spot-funds reservations.
enum class SpotFundsLimitMode : std::uint8_t {
  Enforce = 0,
  TrackOnly = 1,
  /// Request review on insufficient funds while recording the full hold.
  /// Available goes negative; the InsufficientFunds mark has ReviewWithHold
  /// mode. Sufficient funds produce no mark. Confirmed orders and drop-copy
  /// use TrackOnly without a mark. Overflow remains a reject; a final cancel
  /// report releases the hold.
  ReviewWithHold = 2,
  /// Request review on insufficient funds without writing that leg or later
  /// reservation legs. The InsufficientFunds mark has ReviewWithoutHold mode.
  /// Remaining checks use temporary holdings; earlier order mutations are
  /// rolled back and the reservation has empty lock and outcomes. Sufficient
  /// funds produce a normal hold without a mark. Confirmed orders and drop-copy
  /// use TrackOnly without a mark. Overflow remains a reject.
  ReviewWithoutHold = 3,
};

inline constexpr std::string_view RateLimitPolicyName = "RateLimitPolicy";
inline constexpr std::string_view OrderSizeLimitPolicyName =
    "OrderSizeLimitPolicy";
inline constexpr std::string_view ReviewRulePolicyName = "ReviewRulePolicy";
inline constexpr std::string_view PnlBoundsKillSwitchPolicyName =
    "PnlBoundsKillSwitchPolicy";
inline constexpr std::string_view SpotFundsPolicyName = "SpotFundsPolicy";

namespace detail {

class OrderSizeOptionalAccess final {
 private:
  [[nodiscard]] static ::openpit::param::detail::RawQuantityOptional Native(
      const std::optional<::openpit::param::Quantity>& value) noexcept {
    ::openpit::param::detail::RawQuantityOptional raw{};
    if (value) {
      raw.value = ::openpit::detail::Native(*value);
      raw.is_set = true;
    }
    return raw;
  }

  [[nodiscard]] static ::openpit::param::detail::RawVolumeOptional Native(
      const std::optional<::openpit::param::Volume>& value) noexcept {
    ::openpit::param::detail::RawVolumeOptional raw{};
    if (value) {
      raw.value = ::openpit::detail::Native(*value);
      raw.is_set = true;
    }
    return raw;
  }

  friend class ::openpit::Configurator;
  friend class ::openpit::pretrade::policies::OrderSizeLimitPolicy;
};

class PnlOptionalAccess final {
 private:
  [[nodiscard]] static ::openpit::param::detail::RawPnlOptional Native(
      const std::optional<::openpit::param::Pnl>& value) noexcept {
    ::openpit::param::detail::RawPnlOptional raw{};
    if (value) {
      raw.value = ::openpit::detail::Native(*value);
      raw.is_set = true;
    }
    return raw;
  }

  friend class ::openpit::pretrade::policies::PnlBoundsKillSwitchPolicy;
  friend class ::openpit::pretrade::policies::
      SpotFundsPnlBoundsKillSwitchPolicy;
  friend class ::openpit::pretrade::policies::SpotFundsPolicy;
  friend class ::openpit::Configurator;
  friend struct ::openpit::pretrade::policies::PnlBoundsAccountBarrier;
  friend struct ::openpit::pretrade::policies::PnlBoundsAccountBarrierUpdate;
  friend struct ::openpit::pretrade::policies::PnlBoundsBrokerBarrier;
  friend struct ::openpit::pretrade::policies::SpotFundsPnlBoundsAccountBarrier;
  friend struct ::openpit::pretrade::policies::
      SpotFundsPnlBoundsAccountGroupBarrier;
  friend struct ::openpit::pretrade::policies::SpotFundsPnlBoundsBarrier;
};

}  // namespace detail

//------------------------------------------------------------------------------
// OrderSizeLimit

// Independent order-size caps. On asset-keyed barriers, `maxQuantity` resolves
// by the instrument's underlying asset and `maxNotional` by its settlement
// asset. An absent cap constrains nothing, and its resolution chain skips a
// matching barrier that does not carry it. A cap rejects an order whose metric
// value is above it; a zero cap rejects positive metric values and admits a
// value of exactly zero. The core is the sole validator of the "at least one
// cap" rule; a limit mutated into a capless state after construction is
// rejected at registration.
struct OrderSizeLimit {
  std::optional<::openpit::param::Quantity> maxQuantity;
  std::optional<::openpit::param::Volume> maxNotional;

  [[nodiscard]] static OrderSizeLimit Quantity(
      ::openpit::param::Quantity quantity) {
    return OrderSizeLimit(quantity, std::nullopt);
  }

  [[nodiscard]] static OrderSizeLimit Notional(
      ::openpit::param::Volume notional) {
    return OrderSizeLimit(std::nullopt, notional);
  }

  [[nodiscard]] static OrderSizeLimit Both(::openpit::param::Quantity quantity,
                                           ::openpit::param::Volume notional) {
    return OrderSizeLimit(quantity, notional);
  }

 private:
  OrderSizeLimit(std::optional<::openpit::param::Quantity> quantity,
                 std::optional<::openpit::param::Volume> notional)
      : maxQuantity(quantity), maxNotional(notional) {}
};

// Broker-wide order-size barrier. Each present cap applies to every order; an
// absent cap constrains nothing. A zero cap rejects positive metric values and
// admits a value of exactly zero.
struct OrderSizeBrokerBarrier {
  OrderSizeLimit limit;

  explicit OrderSizeBrokerBarrier(OrderSizeLimit barrierLimit)
      : limit(barrierLimit) {}
};

/// Tri-state runtime update for the singular order-size broker barrier.
class OrderSizeBrokerBarrierUpdate {
 public:
  [[nodiscard]] static OrderSizeBrokerBarrierUpdate Unchanged() noexcept {
    return OrderSizeBrokerBarrierUpdate(false, std::nullopt);
  }

  [[nodiscard]] static OrderSizeBrokerBarrierUpdate Clear() noexcept {
    return OrderSizeBrokerBarrierUpdate(true, std::nullopt);
  }

  [[nodiscard]] static OrderSizeBrokerBarrierUpdate Set(
      OrderSizeBrokerBarrier barrier) {
    return OrderSizeBrokerBarrierUpdate(true, barrier);
  }

  [[nodiscard]] bool HasUpdate() const noexcept { return m_hasUpdate; }

  [[nodiscard]] const std::optional<OrderSizeBrokerBarrier>& Barrier()
      const noexcept {
    return m_barrier;
  }

 private:
  OrderSizeBrokerBarrierUpdate(
      bool hasUpdate, std::optional<OrderSizeBrokerBarrier> barrier) noexcept
      : m_hasUpdate(hasUpdate), m_barrier(barrier) {}

  bool m_hasUpdate = false;
  std::optional<OrderSizeBrokerBarrier> m_barrier;
};

// Per-asset order-size barrier. `asset` keys quantity by underlying asset and
// notional by settlement asset. Each metric skips this barrier and continues
// its own chain when the matching limit does not carry that cap. An absent cap
// constrains nothing. A zero cap rejects positive metric values and admits a
// value of exactly zero.
struct OrderSizeAssetBarrier {
  OrderSizeLimit limit;
  ::openpit::param::Asset asset;

  OrderSizeAssetBarrier(OrderSizeLimit barrierLimit,
                        ::openpit::param::Asset asset)
      : limit(barrierLimit), asset(std::move(asset)) {}
};

// Per-(account, asset) order-size barrier. `asset` keys quantity by underlying
// asset and notional by settlement asset for this account. Each metric skips a
// matching barrier without that cap and continues to the asset-level barrier.
// An absent cap constrains nothing; a zero cap rejects positive metric values
// and admits a value of exactly zero.
struct OrderSizeAccountAssetBarrier {
  OrderSizeLimit limit;
  ::openpit::param::AccountId accountId;
  ::openpit::param::Asset asset;

  OrderSizeAccountAssetBarrier(OrderSizeLimit barrierLimit,
                               ::openpit::param::AccountId account,
                               ::openpit::param::Asset asset)
      : limit(barrierLimit), accountId(account), asset(std::move(asset)) {}
};

// Built-in order-size-limit policy. Every axis is optional. A policy registered
// with no barrier admits every order and can be configured later through
// Engine::Configure().
class OrderSizeLimitPolicy {
 public:
  OrderSizeLimitPolicy& PolicyGroupId(std::uint16_t policyGroupId) {
    m_policyGroupId = policyGroupId;
    return *this;
  }

  OrderSizeLimitPolicy& BrokerBarrier(OrderSizeBrokerBarrier barrier) {
    m_broker = barrier;
    return *this;
  }

  OrderSizeLimitPolicy& AssetBarrier(OrderSizeAssetBarrier barrier) {
    m_assetBarriers.push_back(std::move(barrier));
    return *this;
  }

  OrderSizeLimitPolicy& AccountAssetBarrier(
      OrderSizeAccountAssetBarrier barrier) {
    m_accountAssetBarriers.push_back(std::move(barrier));
    return *this;
  }

  // Registers the policy on `builder`. Throws `openpit::Error` on failure.
  /// Register a policy that keeps its own state (Spot Funds, the rate limit,
  /// the P&L bounds kill switch, a custom policy that holds funds or counts) in
  /// `reject::RuleMode::Reject` mode; \ref openpit::PolicyInstance::mode says
  /// what a review mode discards.
  void AddTo(::openpit::EngineBuilder& builder,
             const ::openpit::PolicyInstance& instance = {}) const {
    const auto rawInstance =
        ::openpit::detail::PolicyInstanceToNative(instance);
    OpenPitPretradePoliciesOrderSizeBrokerBarrier brokerRaw{};
    const OpenPitPretradePoliciesOrderSizeBrokerBarrier* brokerPtr = nullptr;
    if (m_broker) {
      brokerRaw.limit.max_quantity =
          detail::OrderSizeOptionalAccess::Native(m_broker->limit.maxQuantity);
      brokerRaw.limit.max_notional =
          detail::OrderSizeOptionalAccess::Native(m_broker->limit.maxNotional);
      brokerPtr = &brokerRaw;
    }

    std::vector<OpenPitPretradePoliciesOrderSizeAssetBarrier> assetRaw;
    assetRaw.reserve(m_assetBarriers.size());
    for (const OrderSizeAssetBarrier& barrier : m_assetBarriers) {
      OpenPitPretradePoliciesOrderSizeAssetBarrier raw{};
      raw.limit.max_quantity =
          detail::OrderSizeOptionalAccess::Native(barrier.limit.maxQuantity);
      raw.limit.max_notional =
          detail::OrderSizeOptionalAccess::Native(barrier.limit.maxNotional);
      raw.asset = ::openpit::detail::Native(barrier.asset);
      assetRaw.push_back(raw);
    }

    std::vector<OpenPitPretradePoliciesOrderSizeAccountAssetBarrier>
        accountAssetRaw;
    accountAssetRaw.reserve(m_accountAssetBarriers.size());
    for (const OrderSizeAccountAssetBarrier& barrier : m_accountAssetBarriers) {
      OpenPitPretradePoliciesOrderSizeAccountAssetBarrier raw{};
      raw.limit.max_quantity =
          detail::OrderSizeOptionalAccess::Native(barrier.limit.maxQuantity);
      raw.limit.max_notional =
          detail::OrderSizeOptionalAccess::Native(barrier.limit.maxNotional);
      raw.account_id = ::openpit::detail::Native(barrier.accountId);
      raw.asset = ::openpit::detail::Native(barrier.asset);
      accountAssetRaw.push_back(raw);
    }

    OpenPitSharedString* error = nullptr;
    if (!openpit_engine_builder_add_builtin_order_size_limit_policy(
            ::openpit::detail::Native(builder), m_policyGroupId, brokerPtr,
            assetRaw.data(), assetRaw.size(), accountAssetRaw.data(),
            accountAssetRaw.size(), &rawInstance, &error)) {
      ::openpit::detail::ThrowFromSharedString(
          error,
          "openpit_engine_builder_add_builtin_order_size_limit_policy failed");
    }
  }

 private:
  std::optional<OrderSizeBrokerBarrier> m_broker;
  std::vector<OrderSizeAssetBarrier> m_assetBarriers;
  std::vector<OrderSizeAccountAssetBarrier> m_accountAssetBarriers;
  std::uint16_t m_policyGroupId = ::openpit::param::DefaultPolicyGroupId;
};

//------------------------------------------------------------------------------
// ReviewRule

/// Instruments covered by one rule. Exact lists must be nonempty and distinct;
/// the core validates them when registering or configuring the policy.
class ReviewRuleInstruments {
 public:
  [[nodiscard]] static ReviewRuleInstruments All() {
    return ReviewRuleInstruments(std::nullopt);
  }

  [[nodiscard]] static ReviewRuleInstruments Exact(
      std::vector<::openpit::model::Instrument> instruments) {
    return ReviewRuleInstruments(std::move(instruments));
  }

  [[nodiscard]] const std::optional<std::vector<::openpit::model::Instrument>>&
  Instruments() const noexcept {
    return m_instruments;
  }

 private:
  explicit ReviewRuleInstruments(
      std::optional<std::vector<::openpit::model::Instrument>> instruments)
      : m_instruments(std::move(instruments)) {}

  std::optional<std::vector<::openpit::model::Instrument>> m_instruments;
};

/// One account-group rule. Group keys must be distinct within a policy.
struct ReviewRuleAccountGroupRule {
  ::openpit::param::AccountGroupId accountGroupId;
  ReviewRuleInstruments instruments;
};

/// One account rule. Account keys must be distinct within a policy.
struct ReviewRuleAccountRule {
  ::openpit::param::AccountId accountId;
  ReviewRuleInstruments instruments;
};

/// Tri-state runtime update for the global review rule.
class ReviewRuleGlobalRuleUpdate {
 public:
  [[nodiscard]] static ReviewRuleGlobalRuleUpdate Unchanged() {
    return ReviewRuleGlobalRuleUpdate(false, std::nullopt);
  }

  [[nodiscard]] static ReviewRuleGlobalRuleUpdate Clear() {
    return ReviewRuleGlobalRuleUpdate(true, std::nullopt);
  }

  [[nodiscard]] static ReviewRuleGlobalRuleUpdate Set(
      ReviewRuleInstruments instruments) {
    return ReviewRuleGlobalRuleUpdate(true, std::move(instruments));
  }

  [[nodiscard]] bool HasUpdate() const noexcept { return m_hasUpdate; }

  [[nodiscard]] const std::optional<ReviewRuleInstruments>& Rule()
      const noexcept {
    return m_rule;
  }

 private:
  ReviewRuleGlobalRuleUpdate(bool hasUpdate,
                             std::optional<ReviewRuleInstruments> rule)
      : m_hasUpdate(hasUpdate), m_rule(std::move(rule)) {}

  bool m_hasUpdate;
  std::optional<ReviewRuleInstruments> m_rule;
};

namespace detail {

// Owns the raw instrument arrays shared by registration and configuration.
// Asset bytes are borrowed from the input rules until the ABI call returns.
class ReviewRuleArguments {
 private:
  ReviewRuleArguments(const std::optional<ReviewRuleInstruments>& global,
                      const std::vector<ReviewRuleAccountGroupRule>* groups,
                      const std::vector<ReviewRuleAccountRule>* accounts) {
    m_instruments.reserve(1 + (groups ? groups->size() : 0) +
                          (accounts ? accounts->size() : 0));
    if (global) m_global = Instruments(*global);
    if (groups) {
      m_groups.reserve(groups->size());
      for (const auto& rule : *groups) {
        const auto filter = Instruments(rule.instruments);
        m_groups.push_back({::openpit::detail::Native(rule.accountGroupId),
                            filter.instruments, filter.instruments_len,
                            filter.has_instruments});
      }
    }
    if (accounts) {
      m_accounts.reserve(accounts->size());
      for (const auto& rule : *accounts) {
        const auto filter = Instruments(rule.instruments);
        m_accounts.push_back({::openpit::detail::Native(rule.accountId),
                              filter.instruments, filter.instruments_len,
                              filter.has_instruments});
      }
    }
  }

  [[nodiscard]] OpenPitPretradePoliciesReviewRuleGlobalRule Instruments(
      const ReviewRuleInstruments& rule) {
    if (!rule.Instruments()) return {nullptr, 0, false};
    auto& raw = m_instruments.emplace_back();
    raw.reserve(rule.Instruments()->size());
    for (const auto& instrument : *rule.Instruments()) {
      raw.push_back(::openpit::detail::Native(instrument));
    }
    return {raw.data(), raw.size(), true};
  }

  std::vector<std::vector<OpenPitInstrument>> m_instruments;
  std::optional<OpenPitPretradePoliciesReviewRuleGlobalRule> m_global;
  std::vector<OpenPitPretradePoliciesReviewRuleAccountGroupRule> m_groups;
  std::vector<OpenPitPretradePoliciesReviewRuleAccountRule> m_accounts;

  friend class ::openpit::Configurator;
  friend class ::openpit::pretrade::policies::ReviewRulePolicy;
};

}  // namespace detail

/// Matches the union of global, account-group and account rules. Matching
/// orders get ComplianceRestriction with the registered instance's mode.
/// An empty policy admits every order and can be configured at runtime.
class ReviewRulePolicy {
 public:
  ReviewRulePolicy& PolicyGroupId(std::uint16_t policyGroupId) {
    m_policyGroupId = policyGroupId;
    return *this;
  }

  ReviewRulePolicy& GlobalRule(ReviewRuleInstruments instruments) {
    m_global = std::move(instruments);
    return *this;
  }

  ReviewRulePolicy& AccountGroupRule(ReviewRuleAccountGroupRule rule) {
    m_groups.push_back(std::move(rule));
    return *this;
  }

  ReviewRulePolicy& AccountRule(ReviewRuleAccountRule rule) {
    m_accounts.push_back(std::move(rule));
    return *this;
  }

  /// Registers this policy; throws openpit::Error on invalid rules or builder.
  /// Register a policy that keeps its own state (Spot Funds, the rate limit,
  /// the P&L bounds kill switch, a custom policy that holds funds or counts) in
  /// `reject::RuleMode::Reject` mode; \ref openpit::PolicyInstance::mode says
  /// what a review mode discards.
  void AddTo(::openpit::EngineBuilder& builder,
             const ::openpit::PolicyInstance& instance = {}) const {
    const auto rawInstance =
        ::openpit::detail::PolicyInstanceToNative(instance);
    const detail::ReviewRuleArguments raw(m_global, &m_groups, &m_accounts);
    OpenPitSharedString* error = nullptr;
    if (!openpit_engine_builder_add_builtin_review_rule_policy(
            ::openpit::detail::Native(builder), m_policyGroupId,
            raw.m_global ? &*raw.m_global : nullptr, raw.m_groups.data(),
            raw.m_groups.size(), raw.m_accounts.data(), raw.m_accounts.size(),
            &rawInstance, &error)) {
      ::openpit::detail::ThrowFromSharedString(
          error,
          "openpit_engine_builder_add_builtin_review_rule_policy failed");
    }
  }

 private:
  std::optional<ReviewRuleInstruments> m_global;
  std::vector<ReviewRuleAccountGroupRule> m_groups;
  std::vector<ReviewRuleAccountRule> m_accounts;
  std::uint16_t m_policyGroupId = ::openpit::param::DefaultPolicyGroupId;
};

//------------------------------------------------------------------------------
// OrderValidation

// Built-in order-validation policy. Requires no barriers.
class OrderValidationPolicy {
 public:
  OrderValidationPolicy& PolicyGroupId(std::uint16_t policyGroupId) {
    m_policyGroupId = policyGroupId;
    return *this;
  }

  /// Register a policy that keeps its own state (Spot Funds, the rate limit,
  /// the P&L bounds kill switch, a custom policy that holds funds or counts) in
  /// `reject::RuleMode::Reject` mode; \ref openpit::PolicyInstance::mode says
  /// what a review mode discards.
  void AddTo(::openpit::EngineBuilder& builder,
             const ::openpit::PolicyInstance& instance = {}) const {
    const auto rawInstance =
        ::openpit::detail::PolicyInstanceToNative(instance);
    OpenPitSharedString* error = nullptr;
    if (!openpit_engine_builder_add_builtin_order_validation_policy(
            ::openpit::detail::Native(builder), m_policyGroupId, &rawInstance,
            &error)) {
      ::openpit::detail::ThrowFromSharedString(
          error,
          "openpit_engine_builder_add_builtin_order_validation_policy failed");
    }
  }

 private:
  std::uint16_t m_policyGroupId = ::openpit::param::DefaultPolicyGroupId;
};

//------------------------------------------------------------------------------
// PnlBoundsKillSwitch

// Broker-level P&L bounds for one settlement asset, applied across all
// accounts. Lower bound is typically the negative loss limit; upper bound the
// positive profit-take limit. Either may be absent.
// The key is (settlement asset, mode), unique within the broker list.
// Reject and review barriers for the same asset may coexist.
struct PnlBoundsBrokerBarrier {
  ::openpit::param::Asset settlementAsset;
  ::openpit::reject::RuleMode mode = ::openpit::reject::RuleMode::Reject;
  std::optional<::openpit::param::Pnl> lowerBound;
  std::optional<::openpit::param::Pnl> upperBound;

  explicit PnlBoundsBrokerBarrier(::openpit::param::Asset asset)
      : settlementAsset(std::move(asset)) {}
};

// Per-(account, settlement-asset) P&L bounds with an initial accumulated-P&L
// seed. The key is (account, settlement asset, mode), unique within the account
// list. Reject and review barriers for one (account, asset) may coexist, but
// must have equal initialPnl: they share the same accumulator.
struct PnlBoundsAccountBarrier {
  ::openpit::param::AccountId accountId;
  ::openpit::param::Asset settlementAsset;
  ::openpit::reject::RuleMode mode = ::openpit::reject::RuleMode::Reject;
  std::optional<::openpit::param::Pnl> lowerBound;
  std::optional<::openpit::param::Pnl> upperBound;
  ::openpit::param::Pnl initialPnl;

  PnlBoundsAccountBarrier(::openpit::param::AccountId account,
                          ::openpit::param::Asset asset,
                          ::openpit::param::Pnl initial)
      : accountId(account),
        settlementAsset(std::move(asset)),
        initialPnl(initial) {}
};

// Runtime replacement for a per-(account, settlement-asset) P&L barrier.
// Unlike `PnlBoundsAccountBarrier`, it intentionally carries no initial P&L:
// runtime replacement preserves the live accumulator.
// The key is (account, settlement asset, mode), unique within the account
// list. Reject and review barriers for the same (account, asset) may coexist.
struct PnlBoundsAccountBarrierUpdate {
  ::openpit::param::AccountId accountId;
  ::openpit::param::Asset settlementAsset;
  ::openpit::reject::RuleMode mode = ::openpit::reject::RuleMode::Reject;
  std::optional<::openpit::param::Pnl> lowerBound;
  std::optional<::openpit::param::Pnl> upperBound;

  PnlBoundsAccountBarrierUpdate(::openpit::param::AccountId account,
                                ::openpit::param::Asset asset)
      : accountId(account), settlementAsset(std::move(asset)) {}
};

// Built-in P&L bounds kill-switch policy. At least one barrier (broker or
// account) must be configured.
// Mode defaults to Reject. An underlying mode value of 0 also means Reject.
// Broker barrier keys are (settlement asset, mode). Account barrier keys are
// (account, settlement asset, mode).
// With a Reject-mode registration (the default), a Reject barrier breach
// rejects the order and blocks the account in pre-trade, and blocks the
// account on an execution report. A review-mode registration turns that
// breach into a pre-trade mark of its mode for an unconfirmed order without
// blocking on either path. Review barrier breaches yield pre-trade marks
// for unconfirmed orders without blocking.
// A missing required order field rejects the order; a missing required
// execution-report field or P&L that cannot be computed blocks the account.
// Both apply in every mode, review modes included.
// AddTo throws Error for mode values above 3, duplicate barrier keys,
// conflicting initialPnl seeds, or invalid bounds.
class PnlBoundsKillSwitchPolicy {
 public:
  PnlBoundsKillSwitchPolicy& PolicyGroupId(std::uint16_t policyGroupId) {
    m_policyGroupId = policyGroupId;
    return *this;
  }

  PnlBoundsKillSwitchPolicy& BrokerBarrier(PnlBoundsBrokerBarrier barrier) {
    m_brokerBarriers.push_back(std::move(barrier));
    return *this;
  }

  PnlBoundsKillSwitchPolicy& AccountBarrier(PnlBoundsAccountBarrier barrier) {
    m_accountBarriers.push_back(std::move(barrier));
    return *this;
  }

  /// Register a policy that keeps its own state (Spot Funds, the rate limit,
  /// the P&L bounds kill switch, a custom policy that holds funds or counts) in
  /// `reject::RuleMode::Reject` mode; \ref openpit::PolicyInstance::mode says
  /// what a review mode discards.
  void AddTo(::openpit::EngineBuilder& builder,
             const ::openpit::PolicyInstance& instance = {}) const {
    const auto rawInstance =
        ::openpit::detail::PolicyInstanceToNative(instance);
    std::vector<OpenPitPretradePoliciesPnlBoundsBarrier> brokerRaw;
    brokerRaw.reserve(m_brokerBarriers.size());
    for (const PnlBoundsBrokerBarrier& barrier : m_brokerBarriers) {
      OpenPitPretradePoliciesPnlBoundsBarrier raw{};
      raw.settlement_asset = ::openpit::detail::Native(barrier.settlementAsset);
      raw.mode = static_cast<OpenPitPretradeRuleMode>(barrier.mode);
      raw.lower_bound =
          ::openpit::pretrade::policies::detail::PnlOptionalAccess::Native(
              barrier.lowerBound);
      raw.upper_bound =
          ::openpit::pretrade::policies::detail::PnlOptionalAccess::Native(
              barrier.upperBound);
      brokerRaw.push_back(raw);
    }

    std::vector<OpenPitPretradePoliciesPnlBoundsAccountBarrier> accountRaw;
    accountRaw.reserve(m_accountBarriers.size());
    for (const PnlBoundsAccountBarrier& barrier : m_accountBarriers) {
      OpenPitPretradePoliciesPnlBoundsAccountBarrier raw{};
      raw.account_id = ::openpit::detail::Native(barrier.accountId);
      raw.settlement_asset = ::openpit::detail::Native(barrier.settlementAsset);
      raw.mode = static_cast<OpenPitPretradeRuleMode>(barrier.mode);
      raw.lower_bound =
          ::openpit::pretrade::policies::detail::PnlOptionalAccess::Native(
              barrier.lowerBound);
      raw.upper_bound =
          ::openpit::pretrade::policies::detail::PnlOptionalAccess::Native(
              barrier.upperBound);
      raw.initial_pnl = ::openpit::detail::Native(barrier.initialPnl);
      accountRaw.push_back(raw);
    }

    OpenPitSharedString* error = nullptr;
    if (!openpit_engine_builder_add_builtin_pnl_bounds_killswitch_policy(
            ::openpit::detail::Native(builder), m_policyGroupId,
            brokerRaw.data(), brokerRaw.size(), accountRaw.data(),
            accountRaw.size(), &rawInstance, &error)) {
      ::openpit::detail::ThrowFromSharedString(
          error,
          "openpit_engine_builder_add_builtin_pnl_bounds_killswitch_policy "
          "failed");
    }
  }

 private:
  std::vector<PnlBoundsBrokerBarrier> m_brokerBarriers;
  std::vector<PnlBoundsAccountBarrier> m_accountBarriers;
  std::uint16_t m_policyGroupId = ::openpit::param::DefaultPolicyGroupId;
};

//------------------------------------------------------------------------------
// RateLimit

// Maximum number of orders accepted within a time window expressed in
// nanoseconds.
//
// Broker and asset barriers count orders with an approximate fixed-window
// counter: at a window boundary the observed burst can briefly reach up to
// 2 * maxOrders. Account and account+asset barriers count them with a precise
// sliding-window log.
struct RateLimit {
  std::size_t maxOrders = 0;
  std::int64_t windowNanoseconds = 0;

  RateLimit(std::size_t orders, std::int64_t windowNanos)
      : maxOrders(orders), windowNanoseconds(windowNanos) {}
};

// Broker-wide rate-limit barrier.
struct RateLimitBrokerBarrier {
  RateLimit limit;
  /// The rule's mode, part of the barrier's key. Defaults to Reject.
  ::openpit::reject::RuleMode mode = ::openpit::reject::RuleMode::Reject;

  explicit RateLimitBrokerBarrier(RateLimit barrierLimit,
                                  ::openpit::reject::RuleMode barrierMode =
                                      ::openpit::reject::RuleMode::Reject)
      : limit(barrierLimit), mode(barrierMode) {}
};

// Per-settlement-asset rate-limit barrier.
struct RateLimitAssetBarrier {
  RateLimit limit;
  ::openpit::param::Asset settlementAsset;
  /// The rule's mode, part of the barrier's key. Defaults to Reject.
  ::openpit::reject::RuleMode mode = ::openpit::reject::RuleMode::Reject;

  RateLimitAssetBarrier(RateLimit barrierLimit, ::openpit::param::Asset asset,
                        ::openpit::reject::RuleMode barrierMode =
                            ::openpit::reject::RuleMode::Reject)
      : limit(barrierLimit),
        settlementAsset(std::move(asset)),
        mode(barrierMode) {}
};

// Per-account rate-limit barrier.
struct RateLimitAccountBarrier {
  RateLimit limit;
  ::openpit::param::AccountId accountId;
  /// The rule's mode, part of the barrier's key. Defaults to Reject.
  ::openpit::reject::RuleMode mode = ::openpit::reject::RuleMode::Reject;

  RateLimitAccountBarrier(RateLimit barrierLimit,
                          ::openpit::param::AccountId account,
                          ::openpit::reject::RuleMode barrierMode =
                              ::openpit::reject::RuleMode::Reject)
      : limit(barrierLimit), accountId(account), mode(barrierMode) {}
};

// Per-(account, settlement-asset) rate-limit barrier.
struct RateLimitAccountAssetBarrier {
  RateLimit limit;
  ::openpit::param::AccountId accountId;
  ::openpit::param::Asset settlementAsset;
  /// The rule's mode, part of the barrier's key. Defaults to Reject.
  ::openpit::reject::RuleMode mode = ::openpit::reject::RuleMode::Reject;

  RateLimitAccountAssetBarrier(RateLimit barrierLimit,
                               ::openpit::param::AccountId account,
                               ::openpit::param::Asset asset,
                               ::openpit::reject::RuleMode barrierMode =
                                   ::openpit::reject::RuleMode::Reject)
      : limit(barrierLimit),
        accountId(account),
        settlementAsset(std::move(asset)),
        mode(barrierMode) {}
};

// Built-in rate-limit policy. Every axis is optional. A policy registered with
// no barrier admits every order and can be configured later through
// Engine::Configure().
// A repeated (key, mode) on any axis makes AddTo throw openpit::Error.
class RateLimitPolicy {
 public:
  RateLimitPolicy& PolicyGroupId(std::uint16_t policyGroupId) {
    m_policyGroupId = policyGroupId;
    return *this;
  }

  /// Appends one broker barrier per mode; duplicates make AddTo throw.
  RateLimitPolicy& BrokerBarrier(RateLimitBrokerBarrier barrier) {
    m_brokerBarriers.push_back(barrier);
    return *this;
  }

  RateLimitPolicy& AssetBarrier(RateLimitAssetBarrier barrier) {
    m_assetBarriers.push_back(std::move(barrier));
    return *this;
  }

  RateLimitPolicy& AccountBarrier(RateLimitAccountBarrier barrier) {
    m_accountBarriers.push_back(barrier);
    return *this;
  }

  RateLimitPolicy& AccountAssetBarrier(RateLimitAccountAssetBarrier barrier) {
    m_accountAssetBarriers.push_back(std::move(barrier));
    return *this;
  }

  /// Register a policy that keeps its own state (Spot Funds, the rate limit,
  /// the P&L bounds kill switch, a custom policy that holds funds or counts) in
  /// `reject::RuleMode::Reject` mode; \ref openpit::PolicyInstance::mode says
  /// what a review mode discards.
  void AddTo(::openpit::EngineBuilder& builder,
             const ::openpit::PolicyInstance& instance = {}) const {
    const auto rawInstance =
        ::openpit::detail::PolicyInstanceToNative(instance);
    std::vector<OpenPitPretradePoliciesRateLimitBrokerBarrier> brokerRaw;
    brokerRaw.reserve(m_brokerBarriers.size());
    for (const RateLimitBrokerBarrier& barrier : m_brokerBarriers) {
      OpenPitPretradePoliciesRateLimitBrokerBarrier raw{};
      raw.max_orders = barrier.limit.maxOrders;
      raw.window_nanoseconds = barrier.limit.windowNanoseconds;
      raw.mode = static_cast<OpenPitPretradeRuleMode>(barrier.mode);
      brokerRaw.push_back(raw);
    }

    std::vector<OpenPitPretradePoliciesRateLimitAssetBarrier> assetRaw;
    assetRaw.reserve(m_assetBarriers.size());
    for (const RateLimitAssetBarrier& barrier : m_assetBarriers) {
      OpenPitPretradePoliciesRateLimitAssetBarrier raw{};
      raw.settlement_asset = ::openpit::detail::Native(barrier.settlementAsset);
      raw.max_orders = barrier.limit.maxOrders;
      raw.window_nanoseconds = barrier.limit.windowNanoseconds;
      raw.mode = static_cast<OpenPitPretradeRuleMode>(barrier.mode);
      assetRaw.push_back(raw);
    }

    std::vector<OpenPitPretradePoliciesRateLimitAccountBarrier> accountRaw;
    accountRaw.reserve(m_accountBarriers.size());
    for (const RateLimitAccountBarrier& barrier : m_accountBarriers) {
      OpenPitPretradePoliciesRateLimitAccountBarrier raw{};
      raw.account_id = ::openpit::detail::Native(barrier.accountId);
      raw.max_orders = barrier.limit.maxOrders;
      raw.window_nanoseconds = barrier.limit.windowNanoseconds;
      raw.mode = static_cast<OpenPitPretradeRuleMode>(barrier.mode);
      accountRaw.push_back(raw);
    }

    std::vector<OpenPitPretradePoliciesRateLimitAccountAssetBarrier>
        accountAssetRaw;
    accountAssetRaw.reserve(m_accountAssetBarriers.size());
    for (const RateLimitAccountAssetBarrier& barrier : m_accountAssetBarriers) {
      OpenPitPretradePoliciesRateLimitAccountAssetBarrier raw{};
      raw.account_id = ::openpit::detail::Native(barrier.accountId);
      raw.settlement_asset = ::openpit::detail::Native(barrier.settlementAsset);
      raw.max_orders = barrier.limit.maxOrders;
      raw.window_nanoseconds = barrier.limit.windowNanoseconds;
      raw.mode = static_cast<OpenPitPretradeRuleMode>(barrier.mode);
      accountAssetRaw.push_back(raw);
    }

    OpenPitSharedString* error = nullptr;
    if (!openpit_engine_builder_add_builtin_rate_limit_policy(
            ::openpit::detail::Native(builder), m_policyGroupId,
            brokerRaw.data(), brokerRaw.size(), assetRaw.data(),
            assetRaw.size(), accountRaw.data(), accountRaw.size(),
            accountAssetRaw.data(), accountAssetRaw.size(), &rawInstance,
            &error)) {
      ::openpit::detail::ThrowFromSharedString(
          error, "openpit_engine_builder_add_builtin_rate_limit_policy failed");
    }
  }

 private:
  std::vector<RateLimitBrokerBarrier> m_brokerBarriers;
  std::vector<RateLimitAssetBarrier> m_assetBarriers;
  std::vector<RateLimitAccountBarrier> m_accountBarriers;
  std::vector<RateLimitAccountAssetBarrier> m_accountAssetBarriers;
  std::uint16_t m_policyGroupId = ::openpit::param::DefaultPolicyGroupId;
};

//------------------------------------------------------------------------------
// SpotFunds

// Per-instrument slippage override for the spot-funds policy. The target is a
// tagged union: instrument default, instrument+account, or
// instrument+account-group. When `slippageBps` is absent the entry is ignored
// during construction and clears the selected override during
// reconfiguration.
struct SpotFundsOverride {
  std::optional<std::uint16_t> slippageBps;

  /// Creates an instrument-level slippage override.
  explicit SpotFundsOverride(::openpit::marketdata::InstrumentId instrument)
      : m_target(InstrumentTarget(instrument)) {}

  /// Creates an instrument+account slippage override.
  SpotFundsOverride(::openpit::marketdata::InstrumentId instrument,
                    ::openpit::param::AccountId accountId)
      : m_target(InstrumentAccountTarget(instrument, accountId)) {}

  /// Creates an instrument+account-group slippage override.
  SpotFundsOverride(::openpit::marketdata::InstrumentId instrument,
                    ::openpit::param::AccountGroupId accountGroupId)
      : m_target(InstrumentAccountGroupTarget(instrument, accountGroupId)) {}

 private:
  friend class ::openpit::detail::NativeAccess;

  [[nodiscard]] OpenPitPretradePoliciesSpotFundsOverride Native()
      const noexcept {
    OpenPitPretradePoliciesSpotFundsOverride raw{};
    raw.target = m_target;
    if (slippageBps) {
      raw.slippage_bps = *slippageBps;
      raw.has_slippage_bps = true;
    }
    return raw;
  }

  [[nodiscard]] static OpenPitPretradePoliciesSpotFundsOverrideTarget
  InstrumentTarget(::openpit::marketdata::InstrumentId instrument) noexcept {
    OpenPitPretradePoliciesSpotFundsOverrideTarget result{};
    result.tag =
        OPENPIT_PRETRADE_POLICIES_SPOT_FUNDS_OVERRIDE_TARGET_TAG_INSTRUMENT;
    result.payload.instrument.instrument_id =
        ::openpit::detail::Native(instrument);
    return result;
  }

  [[nodiscard]] static OpenPitPretradePoliciesSpotFundsOverrideTarget
  InstrumentAccountTarget(::openpit::marketdata::InstrumentId instrument,
                          ::openpit::param::AccountId accountId) noexcept {
    OpenPitPretradePoliciesSpotFundsOverrideTarget result{};
    result.tag =
        OPENPIT_PRETRADE_POLICIES_SPOT_FUNDS_OVERRIDE_TARGET_TAG_INSTRUMENT_ACCOUNT;
    result.payload.instrument_account.instrument_id =
        ::openpit::detail::Native(instrument);
    result.payload.instrument_account.account_id =
        ::openpit::detail::Native(accountId);
    return result;
  }

  [[nodiscard]] static OpenPitPretradePoliciesSpotFundsOverrideTarget
  InstrumentAccountGroupTarget(
      ::openpit::marketdata::InstrumentId instrument,
      ::openpit::param::AccountGroupId accountGroupId) noexcept {
    OpenPitPretradePoliciesSpotFundsOverrideTarget result{};
    result.tag =
        OPENPIT_PRETRADE_POLICIES_SPOT_FUNDS_OVERRIDE_TARGET_TAG_INSTRUMENT_ACCOUNT_GROUP;
    result.payload.instrument_account_group.instrument_id =
        ::openpit::detail::Native(instrument);
    result.payload.instrument_account_group.account_group_id =
        ::openpit::detail::Native(accountGroupId);
    return result;
  }

  OpenPitPretradePoliciesSpotFundsOverrideTarget m_target{};
};

/// Currency-specific account P&L bounds computed by the spot-funds ledger.
///
/// With a known effective account currency, an account-tier mismatch fails
/// closed and blocks the account; account-group and global mismatches are
/// skipped. A known-currency account with no account barrier and no matching
/// fallback has no effective barrier, but its P&L keeps accumulating and
/// publishing. Without an effective currency, the first in-scope barrier
/// applies. Bounds are compared as stored and are never FX-converted. Lower
/// and upper bounds are optional; lower is typically a negative loss limit and
/// upper is typically a positive profit-taking limit. At least one bound must
/// be set whenever a barrier is installed.
struct SpotFundsPnlBoundsBarrier {
  /// Currency matched when the account has an effective currency.
  ::openpit::param::Asset currency;
  std::optional<::openpit::param::Pnl> lowerBound;
  std::optional<::openpit::param::Pnl> upperBound;
  /// Rejects by default; review modes mark a breach without blocking.
  ::openpit::reject::RuleMode mode = ::openpit::reject::RuleMode::Reject;

  explicit SpotFundsPnlBoundsBarrier(::openpit::param::Asset value)
      : currency(std::move(value)) {}

 private:
  friend class ::openpit::detail::NativeAccess;

  [[nodiscard]] OpenPitPretradePoliciesSpotFundsPnlBoundsBarrier Native()
      const noexcept {
    OpenPitPretradePoliciesSpotFundsPnlBoundsBarrier raw{};
    raw.mode = static_cast<OpenPitPretradeRuleMode>(mode);
    raw.currency = ::openpit::detail::Native(currency);
    raw.lower_bound =
        ::openpit::pretrade::policies::detail::PnlOptionalAccess::Native(
            lowerBound);
    raw.upper_bound =
        ::openpit::pretrade::policies::detail::PnlOptionalAccess::Native(
            upperBound);
    return raw;
  }
};

/// Per-account-group spot-funds P&L bounds refinement.
struct SpotFundsPnlBoundsAccountGroupBarrier {
  SpotFundsPnlBoundsBarrier barrier;
  ::openpit::param::AccountGroupId accountGroupId;

  /// Creates an account-group P&L barrier.
  SpotFundsPnlBoundsAccountGroupBarrier(
      ::openpit::param::AccountGroupId groupId,
      SpotFundsPnlBoundsBarrier groupBarrier)
      : barrier(std::move(groupBarrier)), accountGroupId(groupId) {}

 private:
  friend class ::openpit::detail::NativeAccess;

  [[nodiscard]] OpenPitPretradePoliciesSpotFundsPnlBoundsAccountGroupBarrier
  Native() const noexcept {
    OpenPitPretradePoliciesSpotFundsPnlBoundsAccountGroupBarrier raw{};
    raw.account_group_id = ::openpit::detail::Native(accountGroupId);
    raw.barrier = ::openpit::detail::Native(barrier);
    return raw;
  }
};

/// Per-account spot-funds P&L bounds refinement.
struct SpotFundsPnlBoundsAccountBarrier {
  SpotFundsPnlBoundsBarrier barrier;
  ::openpit::param::AccountId accountId;

  /// Creates an account P&L barrier.
  SpotFundsPnlBoundsAccountBarrier(::openpit::param::AccountId account,
                                   SpotFundsPnlBoundsBarrier accountBarrier)
      : barrier(std::move(accountBarrier)), accountId(account) {}

 private:
  friend class ::openpit::detail::NativeAccess;

  [[nodiscard]] OpenPitPretradePoliciesSpotFundsPnlBoundsAccountBarrier Native()
      const noexcept {
    OpenPitPretradePoliciesSpotFundsPnlBoundsAccountBarrier raw{};
    raw.account_id = ::openpit::detail::Native(accountId);
    raw.barrier = ::openpit::detail::Native(barrier);
    return raw;
  }
};

/// Built-in spot-funds self-computed P&L bounds kill switch.
///
/// This registers the regular `SpotFundsPolicy` name and configures its
/// account P&L-bounds axis. The policy computes realized P&L from
/// reconciled fills instead of trusting an externally supplied P&L figure.
/// Its SpotFunds limit mode is `TrackOnly`: holdings and P&L are updated, but
/// insufficient-funds gating is disabled. Mark pricing is used for market
/// orders with zero slippage; a buy sized by quantity still reserves at no
/// less than the quote's ask, when present.
class SpotFundsPnlBoundsKillSwitchPolicy {
 public:
  /// Assigns the policy to a pricing group.
  SpotFundsPnlBoundsKillSwitchPolicy& PolicyGroupId(
      std::uint16_t policyGroupId) {
    m_policyGroupId = policyGroupId;
    return *this;
  }

  /// Sets the market-data service used for FX conversion.
  SpotFundsPnlBoundsKillSwitchPolicy& WithMarketData(
      const ::openpit::marketdata::Service& marketData) noexcept {
    m_marketData = ::openpit::detail::Native(marketData);
    return *this;
  }

  /// Adds a global account P&L barrier. Repeated modes fail registration.
  SpotFundsPnlBoundsKillSwitchPolicy& GlobalBarrier(
      SpotFundsPnlBoundsBarrier barrier) {
    m_globalBarriers.push_back(std::move(barrier));
    return *this;
  }

  /// Adds an account-group account P&L barrier.
  SpotFundsPnlBoundsKillSwitchPolicy& AccountGroupBarrier(
      SpotFundsPnlBoundsAccountGroupBarrier barrier) {
    m_accountGroupBarriers.push_back(barrier);
    return *this;
  }

  /// Adds an account P&L barrier.
  SpotFundsPnlBoundsKillSwitchPolicy& AccountBarrier(
      SpotFundsPnlBoundsAccountBarrier barrier) {
    m_accountBarriers.push_back(barrier);
    return *this;
  }

  /// Registers the policy on `builder`.
  /// Register a policy that keeps its own state (Spot Funds, the rate limit,
  /// the P&L bounds kill switch, a custom policy that holds funds or counts) in
  /// `reject::RuleMode::Reject` mode; \ref openpit::PolicyInstance::mode says
  /// what a review mode discards.
  void AddTo(::openpit::EngineBuilder& builder,
             const ::openpit::PolicyInstance& instance = {}) const {
    const auto rawInstance =
        ::openpit::detail::PolicyInstanceToNative(instance);
    std::vector<OpenPitPretradePoliciesSpotFundsPnlBoundsBarrier> globalRaw;
    globalRaw.reserve(m_globalBarriers.size());
    for (const auto& barrier : m_globalBarriers) {
      globalRaw.push_back(::openpit::detail::Native(barrier));
    }

    std::vector<OpenPitPretradePoliciesSpotFundsPnlBoundsAccountGroupBarrier>
        accountGroupRaw;
    accountGroupRaw.reserve(m_accountGroupBarriers.size());
    for (const SpotFundsPnlBoundsAccountGroupBarrier& barrier :
         m_accountGroupBarriers) {
      accountGroupRaw.push_back(::openpit::detail::Native(barrier));
    }

    std::vector<OpenPitPretradePoliciesSpotFundsPnlBoundsAccountBarrier>
        accountRaw;
    accountRaw.reserve(m_accountBarriers.size());
    for (const SpotFundsPnlBoundsAccountBarrier& barrier : m_accountBarriers) {
      accountRaw.push_back(::openpit::detail::Native(barrier));
    }

    OpenPitSharedString* error = nullptr;
    if (!openpit_engine_builder_add_builtin_spot_funds_pnl_bounds_killswitch_policy(
            ::openpit::detail::Native(builder), m_marketData, m_policyGroupId,
            globalRaw.data(), globalRaw.size(), accountGroupRaw.data(),
            accountGroupRaw.size(), accountRaw.data(), accountRaw.size(),
            &rawInstance, &error)) {
      ::openpit::detail::ThrowFromSharedString(
          error,
          "openpit_engine_builder_add_builtin_spot_funds_pnl_bounds_"
          "killswitch_policy failed");
    }
  }

 private:
  const OpenPitMarketDataService* m_marketData = nullptr;
  std::vector<SpotFundsPnlBoundsBarrier> m_globalBarriers;
  std::vector<SpotFundsPnlBoundsAccountGroupBarrier> m_accountGroupBarriers;
  std::vector<SpotFundsPnlBoundsAccountBarrier> m_accountBarriers;
  std::uint16_t m_policyGroupId = ::openpit::param::DefaultPolicyGroupId;
};

// Built-in spot-funds policy, configured inline (no separate accessors).
//
// By default market orders are rejected (limit-only mode). Call
// `WithMarketOrders` to enable them, supplying the borrowed market-data service
// handle and the worst-case global slippage in basis points. The market-data
// handle is owned by the caller and must outlive registration.
class SpotFundsPolicy {
 public:
  SpotFundsPolicy& PolicyGroupId(std::uint16_t policyGroupId) {
    m_policyGroupId = policyGroupId;
    return *this;
  }

  /// Enables market orders from a C++ market-data service.
  ///
  /// `marketData` must outlive registration; `slippageBps` is the worst-case
  /// global slippage (1 bps = 0.01%).
  /// A buy sized by quantity reserves at no less than the same quote's ask,
  /// when present, even at zero slippage. Buys by volume and sells use the
  /// slippage-adjusted base price as-is.
  SpotFundsPolicy& WithMarketOrders(
      const ::openpit::marketdata::Service& marketData,
      std::uint16_t slippageBps) {
    m_marketData = ::openpit::detail::Native(marketData);
    m_marketSlippageBps = slippageBps;
    return *this;
  }

  SpotFundsPolicy& PricingSource(SpotFundsPricingSource source) {
    m_pricingSource = source;
    return *this;
  }

  SpotFundsPolicy& Override(SpotFundsOverride override) {
    m_overrides.push_back(override);
    return *this;
  }

  /// Register a policy that keeps its own state (Spot Funds, the rate limit,
  /// the P&L bounds kill switch, a custom policy that holds funds or counts) in
  /// `reject::RuleMode::Reject` mode; \ref openpit::PolicyInstance::mode says
  /// what a review mode discards.
  void AddTo(::openpit::EngineBuilder& builder,
             const ::openpit::PolicyInstance& instance = {}) const {
    const auto rawInstance =
        ::openpit::detail::PolicyInstanceToNative(instance);
    std::vector<OpenPitPretradePoliciesSpotFundsOverride> overridesRaw;
    overridesRaw.reserve(m_overrides.size());
    for (const SpotFundsOverride& override : m_overrides) {
      overridesRaw.push_back(::openpit::detail::Native(override));
    }

    const std::uint16_t slippage = m_marketSlippageBps.value_or(0);
    const std::uint16_t* slippagePtr =
        m_marketSlippageBps ? &slippage : nullptr;

    OpenPitSharedString* error = nullptr;
    if (!openpit_engine_builder_add_builtin_spot_funds_policy(
            ::openpit::detail::Native(builder), m_marketData, slippagePtr,
            static_cast<std::uint8_t>(m_pricingSource), overridesRaw.data(),
            overridesRaw.size(), m_policyGroupId, &rawInstance, &error)) {
      ::openpit::detail::ThrowFromSharedString(
          error, "openpit_engine_builder_add_builtin_spot_funds_policy failed");
    }
  }

 private:
  const OpenPitMarketDataService* m_marketData = nullptr;
  std::optional<std::uint16_t> m_marketSlippageBps;
  SpotFundsPricingSource m_pricingSource = SpotFundsPricingSource::Mark;
  std::vector<SpotFundsOverride> m_overrides;
  std::uint16_t m_policyGroupId = ::openpit::param::DefaultPolicyGroupId;
};

}  // namespace openpit::pretrade::policies

#include "openpit/pretrade/configurator.hpp"
