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

use openpit::pretrade::{RejectCode, RejectScope, Rejects};

/// Checks for the engine's reserved review-rollback reject.
///
/// The reject identity must match `new_review_rollback_reject` in the core.
pub fn has_review_rollback_reject(rejects: &Rejects) -> bool {
    rejects.iter().any(|reject| {
        reject.policy == "Engine"
            && reject.scope == RejectScope::Order
            && reject.code == RejectCode::SystemUnavailable
            && reject.reason == "review rollback failed"
    })
}
