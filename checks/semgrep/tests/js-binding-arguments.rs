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


// ruleid: js-binding-arguments
#[wasm_bindgen(js_name = fromString)]
pub fn from_string(value: &str) {}

// ruleid: js-binding-arguments
#[wasm_bindgen(setter)]
pub fn set_final(&mut self, value: Option<bool>) {}

// ruleid: js-binding-arguments
#[wasm_bindgen(constructor)]
pub fn new(
    n: BigIntLike,
    unit: JsSettlementUnit,
) {}

// ruleid: js-binding-arguments
#[wasm_bindgen]
pub fn decode(bytes: &[u8]) {}

// ok: js-binding-arguments
#[wasm_bindgen(js_name = fromFloat)]
pub fn checked(
    #[wasm_bindgen(unchecked_param_type = "number")] value: JsValue,
) -> f64 { 0.0 }

// ok: js-binding-arguments
pub fn internal(value: &str) {}
