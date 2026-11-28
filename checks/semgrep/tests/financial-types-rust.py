# Copyright The Pit Project Owners. All rights reserved.
# SPDX-License-Identifier: Apache-2.0
#
# Licensed under the Apache License, Version 2.0 (the "License");
# you may not use this file except in compliance with the License.
# You may obtain a copy of the License at
#
#     http://www.apache.org/licenses/LICENSE-2.0
#
# Unless required by applicable law or agreed to in writing, software
# distributed under the License is distributed on an "AS IS" BASIS,
# WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
# See the License for the specific language governing permissions and
# limitations under the License.
#
# Please see https://openpit.dev and the OWNERS file for details.


# Literal signature tables copied from main, with unrelated entries trimmed.
# ruleid: money-no-float-c-generator
DECIMAL_PARAM_FFI_COMMON_SIGNATURES: dict[
    str, tuple[list[tuple[str, str]], str | None]
] = {
    "from_f64_fn": (
        [
            ("value", "f64"),
            ("out", "*mut $wrapper"),
            ("out_error", "OpenPitOutParamError"),
        ],
        "bool",
    ),
}

# ruleid: money-no-float-c-generator
DECIMAL_PARAM_FFI_COMMON_SIGNATURES: dict[
    str, tuple[list[tuple[str, str]], str | None]
] = {
    "to_f64_fn": (
        [
            ("value", "$wrapper"),
            ("out", "*mut f64"),
            ("out_error", "OpenPitOutParamError"),
        ],
        "bool",
    ),
}

# ok: money-no-float-c-generator
RUST_TO_C = {"f32": "float", "f64": "double"}

# ok: money-no-float-c-generator
DECIMAL_PARAM_FFI_COMMON_SIGNATURES = {
    "from_int64_fn": ([("value", "i64"), ("out", "*mut $wrapper")], "bool"),
    "from_uint64_fn": ([("value", "u64"), ("out", "*mut $wrapper")], "bool"),
    "from_string_fn": ([("value", "OpenPitStringView")], "bool"),
    "from_decimal_fn": ([("value", "OpenPitParamDecimal")], "bool"),
}

# ok: money-no-float-c-generator
LEVERAGE_SIGNATURES = {"from_float": ([("value", "f64")], "float")}
