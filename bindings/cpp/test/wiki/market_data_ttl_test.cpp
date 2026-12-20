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

// Source: https://wiki.openpit.dev/Market-Data-TTL/
//
// Compiling mirror of the C++ snippets published on the Market-Data-TTL wiki
// page. Each TEST runs the same user code shown in the corresponding C++
// subsection, wrapped only in the minimal harness the snippet elides for
// readability. The published snippet body and the test body must stay in
// lock-step.

#include "openpit/marketdata.hpp"
#include "openpit/model/model.hpp"
#include "openpit/param/account_id.hpp"
#include "openpit/param/param.hpp"

#include <gtest/gtest.h>

#include <chrono>
#include <optional>
#include <stdexcept>

namespace {

namespace md = openpit::marketdata;

using openpit::param::AccountGroupId;
using openpit::param::AccountId;
using openpit::param::Price;

// AccountInfo for a reading account that belongs to no group.
struct NoGroupInfo {
  [[nodiscard]] std::optional<AccountGroupId> AccountGroup() const {
    return std::nullopt;
  }
};

//------------------------------------------------------------------------------
// Quote Freshness
// Mirrors the "Quote Freshness" C++ snippet on the Market-Data-TTL wiki page.

TEST(MarketDataTtlWiki, QuoteFreshnessFiniteTtlExpiresAndFreshPushRestores) {
  // A one-hour service-wide lifetime: quotes older than that read as absent.
  md::Service service = md::Builder(md::QuoteTtl::Within(std::chrono::hours(1)),
                                    md::SyncPolicy::None)
                            .Build();

  const md::RegisterResult registration =
      service.Register(openpit::model::Instrument(
          ::openpit::param::Asset("AAPL"), ::openpit::param::Asset("USD")));
  if (registration.status != md::RegisterStatus::Ok ||
      !registration.instrumentId.has_value()) {
    throw std::runtime_error("instrument registration failed");
  }
  const md::InstrumentId aaplId = registration.instrumentId.value();

  const AccountId accountId = AccountId::FromUint64(1);

  auto read = [&]() -> std::optional<md::Quote> {
    return service.Find(aaplId, accountId, NoGroupInfo{},
                        md::QuoteResolution::AccountThenGroupThenDefault);
  };

  if (service.Push(aaplId, md::Quote().WithMark(Price::FromString("200")),
                   std::chrono::nanoseconds::zero()) !=
      md::RegisterStatus::Ok) {
    throw std::runtime_error("quote publication failed");
  }
  if (!read().has_value()) {
    throw std::runtime_error("quote must be present right after push");
  }

  // A quote already two hours old at its source reads as absent.
  if (service.Push(aaplId, md::Quote().WithMark(Price::FromString("195")),
                   std::chrono::hours(2)) != md::RegisterStatus::Ok) {
    throw std::runtime_error("quote publication failed");
  }
  if (read().has_value()) {
    throw std::runtime_error(
        "quote must be absent once its age exceeds the TTL");
  }

  // A fresh push restores visibility.
  if (service.Push(aaplId, md::Quote().WithMark(Price::FromString("205")),
                   std::chrono::nanoseconds::zero()) !=
      md::RegisterStatus::Ok) {
    throw std::runtime_error("quote publication failed");
  }
  const std::optional<md::Quote> quote = read();
  if (!quote.has_value()) {
    throw std::runtime_error("quote must be present after fresh push");
  }
  if (quote->Mark()->ToString() != "205") {
    throw std::runtime_error("unexpected mark after fresh push");
  }
}

}  // namespace
