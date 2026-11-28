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

// Source: https://wiki.openpit.dev/Policies/
//
// Compiling mirror of the C++ snippets published on the Policies wiki page.
// Each TEST runs the exact user code shown in a
// `<details><summary>C++</summary>` block (modulo the minimal harness: the
// engine builder is named, and a build assertion stands in for the prose). When
// a snippet here changes, update the matching block in
// https://wiki.openpit.dev/Policies/ and vice versa.

#include "openpit/openpit.hpp"
#include "openpit/pretrade/pretrade.hpp"

#include <gtest/gtest.h>

#include <iostream>
#include <stdexcept>
#include <utility>

namespace {

namespace policies = openpit::pretrade::policies;

// SpotFundsPolicy: limit-only spot funds, registered first in the policy list.
TEST(Policies, SpotFundsLimitOnly) {
  openpit::EngineBuilder builder(openpit::SyncPolicy::None);
  // Limit-only mode: no market-data service handle.
  builder.Add(policies::SpotFundsPolicy{});
  const openpit::Engine engine = builder.Build();

  EXPECT_TRUE(static_cast<bool>(engine));
}

// OrderValidationPolicy: validates basic order structure, needs no barriers.
TEST(Policies, OrderValidation) {
  openpit::EngineBuilder builder(openpit::SyncPolicy::None);
  builder.Add(policies::OrderValidationPolicy{});
  const openpit::Engine engine = builder.Build();

  EXPECT_TRUE(static_cast<bool>(engine));
}

// RateLimitPolicy: 100 orders per second on the broker axis.
TEST(Policies, RateLimitBrokerBarrier) {
  openpit::EngineBuilder builder(openpit::SyncPolicy::None);
  builder.Add(policies::RateLimitPolicy{}.BrokerBarrier(
      policies::RateLimitBrokerBarrier(policies::RateLimit(
          /*maxOrders=*/100, /*windowNanoseconds=*/1'000'000'000))));
  const openpit::Engine engine = builder.Build();

  EXPECT_TRUE(static_cast<bool>(engine));
}

// Source: https://wiki.openpit.dev/Policies/ - RateLimitPolicy review modes
TEST(Policies, RateLimitBrokerReview) {
  using openpit::reject::RuleMode;
  openpit::EngineBuilder builder(openpit::SyncPolicy::None);
  builder.Add(
      policies::RateLimitPolicy{}
          .BrokerBarrier(policies::RateLimitBrokerBarrier(
              policies::RateLimit(3, 3'600'000'000'000), RuleMode::Reject))
          .BrokerBarrier(policies::RateLimitBrokerBarrier(
              policies::RateLimit(1, 3'600'000'000'000),
              RuleMode::ReviewWithoutHold)));
  const openpit::Engine engine = builder.Build();
  openpit::model::Order order;

  const auto first = engine.StartPreTrade(order);
  std::cout << std::boolalpha << first.Passed() << "\n";  // true
  if (!first.Passed()) {
    throw std::runtime_error("unexpected first-order rejects");
  }
  std::cout << first.request->Reviews().empty() << "\n";  // true
  const auto second = engine.StartPreTrade(order);
  std::cout << std::boolalpha << second.Passed() << "\n";  // true
  if (!second.Passed()) {
    throw std::runtime_error("unexpected second-order rejects");
  }
  const auto reviews = second.request->Reviews();
  std::cout << reviews.size() << "\n";  // 1
  if (reviews.size() != 1) {
    throw std::logic_error("expected one review mark");
  }
  std::cout << (reviews.front().code ==
                openpit::pretrade::RejectCode::RateLimitExceeded)
            << "\n";  // true
  std::cout << (reviews.front().mode == RuleMode::ReviewWithoutHold)
            << "\n";  // true

  // Confirm the second order: no mark, but the attempt still counts.
  order.review.emplace().confirmed = true;
  const auto confirmed = engine.StartPreTrade(order);
  std::cout << std::boolalpha << confirmed.Passed() << "\n";  // true
  if (!confirmed.Passed()) {
    throw std::runtime_error("unexpected confirmed-order rejects");
  }
  std::cout << confirmed.request->Reviews().empty() << "\n";  // true

  // The third order is rejected after the confirmed attempt spent a unit.
  order.review->confirmed = false;
  const auto third = engine.StartPreTrade(order);
  std::cout << third.Passed() << "\n";  // false
  if (third.Passed()) {
    throw std::logic_error("expected a rate-limit reject");
  }
  std::cout << third.rejects.size() << "\n";  // 1
  if (third.rejects.size() != 1) {
    throw std::logic_error("expected one rate-limit reject");
  }
  std::cout << (third.rejects.front().code ==
                openpit::pretrade::RejectCode::RateLimitExceeded)
            << "\n";  // true
  std::cout << (third.rejects.front().mode == RuleMode::Reject)
            << "\n";  // true
  EXPECT_TRUE(first.request->Reviews().empty());
  EXPECT_EQ(reviews.front().code,
            openpit::pretrade::RejectCode::RateLimitExceeded);
  EXPECT_EQ(reviews.front().mode, RuleMode::ReviewWithoutHold);
  EXPECT_TRUE(confirmed.request->Reviews().empty());
  EXPECT_EQ(third.rejects.front().code,
            openpit::pretrade::RejectCode::RateLimitExceeded);
  EXPECT_EQ(third.rejects.front().mode, RuleMode::Reject);
}

// OrderSizeLimitPolicy: quantity follows the underlying asset and notional
// follows the settlement asset, with an additive broker hard cap.
TEST(Policies, OrderSizeLimitAssetAndBroker) {
  const openpit::param::Quantity assetMaxQty =
      openpit::param::Quantity::FromString("100");
  const openpit::param::Volume assetMaxNotional =
      openpit::param::Volume::FromString("50000");
  const openpit::param::Quantity brokerMaxQty =
      openpit::param::Quantity::FromString("500");
  const openpit::param::Volume brokerMaxNotional =
      openpit::param::Volume::FromString("100000");

  openpit::EngineBuilder builder(openpit::SyncPolicy::None);
  // Quantity is keyed by the underlying asset, notional by the
  // settlement asset; broker caps apply on top.
  builder.Add(policies::OrderSizeLimitPolicy{}
                  .AssetBarrier(policies::OrderSizeAssetBarrier(
                      policies::OrderSizeLimit::Quantity(assetMaxQty),
                      openpit::param::Asset("AAPL")))
                  .AssetBarrier(policies::OrderSizeAssetBarrier(
                      policies::OrderSizeLimit::Notional(assetMaxNotional),
                      openpit::param::Asset("USD")))
                  .BrokerBarrier(policies::OrderSizeBrokerBarrier(
                      policies::OrderSizeLimit::Both(brokerMaxQty,
                                                     brokerMaxNotional))));
  const openpit::Engine engine = builder.Build();

  EXPECT_TRUE(static_cast<bool>(engine));
}

// PnlBoundsKillSwitchPolicy: broker-level P&L bounds for one settlement asset.
TEST(Policies, PnlBoundsKillSwitchBrokerBarrier) {
  policies::PnlBoundsBrokerBarrier barrier(openpit::param::Asset("USD"));
  barrier.lowerBound = openpit::param::Pnl::FromString("-1000");
  barrier.upperBound = openpit::param::Pnl::FromString("500");

  openpit::EngineBuilder builder(openpit::SyncPolicy::None);
  builder.Add(
      policies::PnlBoundsKillSwitchPolicy{}.BrokerBarrier(std::move(barrier)));
  const openpit::Engine engine = builder.Build();

  EXPECT_TRUE(static_cast<bool>(engine));
}

}  // namespace
