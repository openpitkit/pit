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

// Source: https://wiki.openpit.dev/Market-Data-Pricing/
//
// Compiling mirror of the C++ snippet published on the Market-Data-Pricing wiki
// page.  Each TEST runs the same user code shown in the corresponding C++
// subsection, wrapped only in the minimal engine / market-data harness (setup +
// asserts) the snippet elides for readability.  The published snippet body and
// the test body must stay in lock-step.

#include <gtest/gtest.h>
#include <openpit/openpit.hpp>

#include <cassert>
#include <chrono>
#include <stdexcept>
#include <utility>
#include <vector>

namespace {

//------------------------------------------------------------------------------
// Pricing Market Orders

// Mirrors the "Pricing Market Orders" C++ subsection of the
// Market-Data-Pricing wiki page: book-top pricing, per-instrument slippage
// override, and the BookTop no-fallback rejection when the ask is absent from
// the latest quote.
TEST(MarketDataPricingWiki, BookTopPricingAndMarkUnavailableReject) {
  // A shared market-data service feeds the policy's market-order pricing.
  openpit::EngineBuilder builder(openpit::SyncPolicy::None);
  openpit::marketdata::Service marketData =
      openpit::marketdata::Builder::FromEngineSyncPolicy(
          openpit::marketdata::QuoteTtl::Infinite(), openpit::SyncPolicy::None)
          .Build();
  const openpit::model::Instrument aapl(::openpit::param::Asset("AAPL"),
                                        ::openpit::param::Asset("USD"));
  const openpit::marketdata::RegisterResult registration =
      marketData.Register(aapl);
  ASSERT_TRUE(registration.status == openpit::marketdata::RegisterStatus::Ok);
  ASSERT_TRUE(registration.instrumentId.has_value());
  const openpit::marketdata::InstrumentId aaplId =
      registration.instrumentId.value();
  if (marketData.Push(aaplId,
                      openpit::marketdata::Quote()
                          .WithMark(openpit::param::Price::FromString("200"))
                          .WithBid(openpit::param::Price::FromString("199.5"))
                          .WithAsk(openpit::param::Price::FromString("200.5")),
                      std::chrono::nanoseconds::zero()) !=
      openpit::marketdata::RegisterStatus::Ok) {
    throw std::runtime_error("quote publication failed");
  }

  // Price from the top of book; AAPL overrides the global 100 bps slippage to
  // zero, so a buy is priced exactly at the ask.
  openpit::pretrade::policies::SpotFundsOverride aaplOverride(aaplId);
  aaplOverride.slippageBps = 0;
  openpit::pretrade::policies::SpotFundsPolicy{}
      .WithMarketOrders(marketData, 100)
      .PricingSource(
          openpit::pretrade::policies::SpotFundsPricingSource::BookTop)
      .Override(aaplOverride)
      .AddTo(builder);
  openpit::Engine engine = builder.Build();

  const openpit::param::AccountId accountId =
      openpit::param::AccountId::FromUint64(99224416);
  openpit::accountadjustment::AccountAdjustment seed;
  openpit::accountadjustment::BalanceOperation balanceOp;
  balanceOp.asset = ::openpit::param::Asset("USD");
  seed.operation =
      openpit::accountadjustment::Operation::OfBalance(std::move(balanceOp));
  openpit::accountadjustment::Amount seedAmount;
  seedAmount.balance = openpit::param::AdjustmentAmount::Absolute(
      openpit::param::PositionSize::FromString("1000"));
  seed.amount = std::move(seedAmount);
  const auto seedResult = engine.ApplyAccountAdjustment(
      accountId,
      std::vector<openpit::accountadjustment::AccountAdjustment>{seed});
  if (!seedResult.Passed()) {
    throw std::runtime_error("balance adjustment rejected");
  }

  auto marketBuy = [&]() {
    return openpit::model::Order::Market(
        aapl, accountId, openpit::model::Side::Buy,
        openpit::model::TradeAmount::OfQuantity(
            openpit::param::Quantity::FromString("1")));
  };

  // Market buy (no price): priced at the ask 200.5, which the balance covers.
  openpit::pretrade::ExecuteResult first = engine.ExecutePreTrade(marketBuy());
  if (!first.Passed()) {
    throw std::runtime_error("market order rejected");
  }
  first.reservation->Commit();

  // Replace with a mark-only quote: bid and ask are gone, so BookTop can no
  // longer price a buy and the next market order is rejected.
  if (marketData.Push(aaplId,
                      openpit::marketdata::Quote().WithMark(
                          openpit::param::Price::FromString("215")),
                      std::chrono::nanoseconds::zero()) !=
      openpit::marketdata::RegisterStatus::Ok) {
    throw std::runtime_error("quote publication failed");
  }
  openpit::pretrade::ExecuteResult second = engine.ExecutePreTrade(marketBuy());
  ASSERT_TRUE(!second.Passed());
  ASSERT_TRUE(second.rejects.at(0).code ==
              openpit::pretrade::RejectCode::MarkPriceUnavailable);

  // Harness: the first market buy locked the ask; the committed reservation
  // still answers its lock.
  const std::vector<openpit::param::Price> prices =
      first.reservation->Lock().Prices();
  ASSERT_EQ(prices.size(), 1u);
  EXPECT_EQ(prices[0].ToString(), "200.5");
}

}  // namespace
