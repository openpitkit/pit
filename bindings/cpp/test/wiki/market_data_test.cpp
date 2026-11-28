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

// Source: https://wiki.openpit.dev/Market-Data/
//
// Compiling mirror of the C++ snippets published on the Market-Data wiki page.
// Each TEST runs the same user code shown in the corresponding C++ subsection,
// wrapped only in the minimal market-data harness (service build, register,
// asserts) the snippet elides for readability. The published snippet body and
// the test body must stay in lock-step.

#include "openpit/engine.hpp"
#include "openpit/marketdata.hpp"
#include "openpit/model/model.hpp"
#include "openpit/param/account_id.hpp"
#include "openpit/param/param.hpp"

#include <gtest/gtest.h>
#include <openpit/openpit.hpp>

#include <cassert>
#include <chrono>
#include <optional>
#include <stdexcept>
#include <vector>

namespace {

namespace md = openpit::marketdata;

using openpit::param::AccountGroupId;
using openpit::param::AccountId;
using openpit::param::Price;

// A reading account that belongs to no group: resolution falls through to the
// default bucket. `Service::Get` accepts any object exposing
// `std::optional<AccountGroupId> AccountGroup() const`; in policy code this is
// usually the pre-trade context. The mirror uses this no-group stub.
struct NoGroupInfo {
  [[nodiscard]] std::optional<AccountGroupId> AccountGroup() const {
    return std::nullopt;
  }
};

//------------------------------------------------------------------------------
// Pushing and Reading Quotes

TEST(MarketDataWiki, PushReadAndResolve) {
  // The engine builder fixes the sync mode; the market-data service derives it
  // via the engine-builder path. A no-sync engine yields a no-sync,
  // single-threaded service whose locks are a free no-op.
  md::Service service = md::Builder::FromEngineSyncPolicy(
                            md::QuoteTtl::Infinite(), openpit::SyncPolicy::None)
                            .Build();

  const openpit::model::Instrument aapl(::openpit::param::Asset("AAPL"),
                                        ::openpit::param::Asset("USD"));
  const md::RegisterResult registration = service.Register(aapl);
  ASSERT_TRUE(registration.status == md::RegisterStatus::Ok);
  ASSERT_TRUE(registration.instrumentId.has_value());
  const md::InstrumentId aaplId = registration.instrumentId.value();

  // Publish a full snapshot into the default ("everyone-else") bucket.
  const Price mark = Price::FromString("150");
  const Price bid = Price::FromString("149.5");
  const Price ask = Price::FromString("150.5");
  // Caller computes feed-observation-to-call age; the SDK cannot know it.
  const std::chrono::milliseconds quoteSourceAge(20);
  if (service.Push(aaplId, md::Quote().WithMark(mark).WithBid(bid).WithAsk(ask),
                   quoteSourceAge) != md::RegisterStatus::Ok) {
    throw std::runtime_error("quote publication failed");
  }

  // Read for an account with no group: the lookup falls through to the default
  // bucket. Pass any AccountInfo; in policy code this is usually the pre-trade
  // context. Here we use a no-group stub.
  const AccountId accountId = AccountId::FromUint64(1);
  const std::optional<md::Quote> quote =
      service.Find(aaplId, accountId, NoGroupInfo{},
                   md::QuoteResolution::AccountThenGroupThenDefault);
  ASSERT_TRUE(quote.has_value());
  ASSERT_TRUE(quote->Mark() == mark && quote->Bid() == bid);

  // Resolve recovers the id from the instrument name.
  ASSERT_TRUE(service.Resolve(aapl) == aaplId);
}

//------------------------------------------------------------------------------
// Targeted Fan-Out: push for

TEST(MarketDataWiki, PushForFansOutToAccountsAndGroup) {
  md::Service service = md::Builder::FromEngineSyncPolicy(
                            md::QuoteTtl::Infinite(), openpit::SyncPolicy::None)
                            .Build();
  const md::RegisterResult registration =
      service.Register(openpit::model::Instrument(
          ::openpit::param::Asset("AAPL"), ::openpit::param::Asset("USD")));
  ASSERT_TRUE(registration.status == md::RegisterStatus::Ok);
  ASSERT_TRUE(registration.instrumentId.has_value());
  const md::InstrumentId aaplId = registration.instrumentId.value();

  const Price mark = Price::FromString("150");
  const AccountGroupId groupId = AccountGroupId::FromUint32(7);

  // Fan out to two accounts and one group simultaneously.
  if (service.PushFor(aaplId, md::Quote().WithMark(mark),
                      std::chrono::nanoseconds::zero(),
                      {AccountId::FromUint64(10), AccountId::FromUint64(11)},
                      {groupId}) != md::RegisterStatus::Ok) {
    throw std::runtime_error("quote publication failed");
  }

  // Read back for account 10 under AccountOnly - hits the per-account bucket.
  const std::optional<md::Quote> quote =
      service.Find(aaplId, AccountId::FromUint64(10), NoGroupInfo{},
                   md::QuoteResolution::AccountOnly);
  ASSERT_TRUE(quote.has_value() && quote->Mark() == mark);

  ASSERT_TRUE(service
                  .Find(aaplId, AccountId::FromUint64(11), NoGroupInfo{},
                        md::QuoteResolution::AccountOnly)
                  .has_value());
}

//------------------------------------------------------------------------------
// Replace Quote Snapshots

TEST(MarketDataWiki, PushReplacesUnsetFields) {
  md::Service service = md::Builder::FromEngineSyncPolicy(
                            md::QuoteTtl::Infinite(), openpit::SyncPolicy::None)
                            .Build();
  const md::RegisterResult registration =
      service.Register(openpit::model::Instrument(
          ::openpit::param::Asset("AAPL"), ::openpit::param::Asset("USD")));
  ASSERT_TRUE(registration.status == md::RegisterStatus::Ok);
  ASSERT_TRUE(registration.instrumentId.has_value());
  const md::InstrumentId aaplId = registration.instrumentId.value();

  const Price bid = Price::FromString("99");
  const Price ask = Price::FromString("101");
  if (service.Push(aaplId,
                   md::Quote()
                       .WithMark(Price::FromString("100"))
                       .WithBid(bid)
                       .WithAsk(ask),
                   std::chrono::nanoseconds::zero()) !=
      md::RegisterStatus::Ok) {
    throw std::runtime_error("quote publication failed");
  }

  // A mark-only observation clears bid and ask.
  const Price newMark = Price::FromString("105");
  if (service.Push(aaplId, md::Quote().WithMark(newMark),
                   std::chrono::nanoseconds::zero()) !=
      md::RegisterStatus::Ok) {
    throw std::runtime_error("quote publication failed");
  }

  const AccountId accountId = AccountId::FromUint64(1);
  const std::optional<md::Quote> quote =
      service.Find(aaplId, accountId, NoGroupInfo{},
                   md::QuoteResolution::AccountThenGroupThenDefault);
  ASSERT_TRUE(quote.has_value());
  ASSERT_TRUE(quote->Mark() == newMark);
  ASSERT_TRUE(!quote->Bid().has_value());
  ASSERT_TRUE(!quote->Ask().has_value());
}

//------------------------------------------------------------------------------
// Clearing a Quote

TEST(MarketDataWiki, ClearHidesQuoteThenPushRestores) {
  md::Service service = md::Builder::FromEngineSyncPolicy(
                            md::QuoteTtl::Infinite(), openpit::SyncPolicy::None)
                            .Build();
  const md::RegisterResult registration =
      service.Register(openpit::model::Instrument(
          ::openpit::param::Asset("AAPL"), ::openpit::param::Asset("USD")));
  ASSERT_TRUE(registration.status == md::RegisterStatus::Ok);
  ASSERT_TRUE(registration.instrumentId.has_value());
  const md::InstrumentId aaplId = registration.instrumentId.value();

  const AccountId accountId = AccountId::FromUint64(1);
  if (service.Push(aaplId, md::Quote().WithMark(Price::FromString("200")),
                   std::chrono::nanoseconds::zero()) !=
      md::RegisterStatus::Ok) {
    throw std::runtime_error("quote publication failed");
  }

  // Clear hides the quote but keeps the instrument registered.
  service.Clear(aaplId);
  ASSERT_TRUE(!service
                   .Find(aaplId, accountId, NoGroupInfo{},
                         md::QuoteResolution::AccountThenGroupThenDefault)
                   .has_value());

  // Pushing again restores a quote for the same id.
  if (service.Push(aaplId, md::Quote().WithMark(Price::FromString("210")),
                   std::chrono::nanoseconds::zero()) !=
      md::RegisterStatus::Ok) {
    throw std::runtime_error("quote publication failed");
  }
  ASSERT_TRUE(service
                  .Find(aaplId, accountId, NoGroupInfo{},
                        md::QuoteResolution::AccountThenGroupThenDefault)
                  .has_value());
}

}  // namespace
