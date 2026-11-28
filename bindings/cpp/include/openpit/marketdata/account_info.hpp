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

namespace openpit::marketdata {

// `AccountInfo` supplies the reading account's group on demand.
//
// `Service::Get` accepts any object exposing
//   std::optional<param::AccountGroupId> AccountGroup() const;
// During an engine call it runs before every lookup. Outside an engine call
// it runs only when selection or TTL resolution needs a group.
// Do not re-enter the service while it holds its read guards.
// An empty optional means the account belongs to no group.
// In policy code the pre-trade context already satisfies this shape.

}  // namespace openpit::marketdata
