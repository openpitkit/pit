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

// Source: https://wiki.openpit.dev/Account-Groups/

#include "openpit/accounts/accounts.hpp"
#include "openpit/engine.hpp"
#include "openpit/param/account_id.hpp"
#include "openpit/pretrade/policies.hpp"

#include <gtest/gtest.h>

#include <cassert>
#include <optional>
#include <stdexcept>
#include <vector>

namespace {

// Source: https://wiki.openpit.dev/Account-Groups/ - Examples
// Register two accounts into one group, read membership back by id,
// and unregister the group.
TEST(AccountGroupsWiki, RegisterReadUnregister) {
  openpit::EngineBuilder builder(openpit::SyncPolicy::Full);
  builder.Add(openpit::pretrade::policies::OrderValidationPolicy{});
  openpit::Engine engine = builder.Build();

  // Group two accounts under one compact identifier.
  openpit::accounts::Accounts accounts = engine.Accounts();
  const openpit::param::AccountGroupId hedgeBook =
      openpit::param::AccountGroupId::FromUint32(7);
  const std::vector<openpit::param::AccountId> members = {
      openpit::param::AccountId::FromUint64(10),
      openpit::param::AccountId::FromUint64(11),
  };
  if (auto err = accounts.RegisterGroup(members, hedgeBook)) {
    throw std::runtime_error(err->message);
  }

  // Membership is readable by id, without enumerating the accounts.
  std::optional<openpit::param::AccountGroupId> group =
      accounts.GroupOf(openpit::param::AccountId::FromUint64(10));
  ASSERT_TRUE(group.has_value() && *group == hedgeBook);  // true 7
  group = accounts.GroupOf(openpit::param::AccountId::FromUint64(99));
  ASSERT_TRUE(!group.has_value());  // false

  // Removing the group is atomic too: every listed account must be a member.
  if (auto err = accounts.UnregisterGroup(members, hedgeBook)) {
    throw std::runtime_error(err->message);
  }
  ASSERT_FALSE(
      accounts.GroupOf(openpit::param::AccountId::FromUint64(10)).has_value());
}

}  // namespace
