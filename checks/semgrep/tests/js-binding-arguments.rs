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

// Preserve deliberate source layouts used by the text-based rule.
#![rustfmt::skip]


// Compliant macro-indented exports must not exhaust the regex match limit
// before the violations below are reached.
            // ok: js-binding-arguments
            #[wasm_bindgen(js_name = safeIndentedA)]
            #[allow(clippy::needless_pass_by_value)]
            // Preserve a comment and an attribute in the export gap.
            pub fn safe_indented_a(
                #[wasm_bindgen(unchecked_param_type = "string")] value: JsValue,
            ) {}

            // ok: js-binding-arguments
            #[wasm_bindgen(js_name = safeIndentedB)]
            #[allow(clippy::needless_pass_by_value)]
            // Preserve a comment and an attribute in the export gap.
            pub fn safe_indented_b(
                #[wasm_bindgen(unchecked_param_type = "string")] value: JsValue,
            ) {}

            // ok: js-binding-arguments
            #[wasm_bindgen(js_name = safeIndentedC)]
            #[allow(clippy::needless_pass_by_value)]
            // Preserve a comment and an attribute in the export gap.
            pub fn safe_indented_c(
                #[wasm_bindgen(unchecked_param_type = "string")] value: JsValue,
            ) {}

            // ok: js-binding-arguments
            #[wasm_bindgen(js_name = safeIndentedD)]
            #[allow(clippy::needless_pass_by_value)]
            // Preserve a comment and an attribute in the export gap.
            pub fn safe_indented_d(
                #[wasm_bindgen(unchecked_param_type = "string")] value: JsValue,
            ) {}

            // ok: js-binding-arguments
            #[wasm_bindgen(js_name = safeIndentedE)]
            #[allow(clippy::needless_pass_by_value)]
            // Preserve a comment and an attribute in the export gap.
            pub fn safe_indented_e(
                #[wasm_bindgen(unchecked_param_type = "string")] value: JsValue,
            ) {}

            // ruleid: js-binding-arguments
            #[wasm_bindgen(js_name = indentedViolation)]
            #[allow(clippy::needless_pass_by_value)]
            // Preserve a comment and an attribute in the export gap.
            pub fn indented_violation(
                #[wasm_bindgen(unchecked_param_type = "string")] value: String,
            ) {}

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

// ruleid: js-binding-arguments
#[wasm_bindgen(js_name = fromString)]
#[allow(clippy::needless_pass_by_value)]
pub fn intervening_attribute(value: String) {}

// ruleid: js-binding-arguments
#[wasm_bindgen(unchecked_return_type = "string[]")]
pub fn export_attribute_string(value: &str) {}

// ruleid: js-binding-arguments
#[wasm_bindgen]
pub fn parameter_attribute_string(
    #[wasm_bindgen(unchecked_param_type = "string[]")] value: String,
) {
}

// ruleid: js-binding-arguments
#[wasm_bindgen]
#[allow(clippy::needless_pass_by_value)]
pub fn combined_attributes(#[wasm_bindgen(unchecked_param_type = "string[]")] value: String) {}

// ok: js-binding-arguments
#[wasm_bindgen(js_name = safeIntervening)]
#[allow(clippy::needless_pass_by_value)]
pub fn safe_intervening_attribute(value: JsValue) {}

// ok: js-binding-arguments
#[wasm_bindgen(unchecked_return_type = "string[]")]
pub fn safe_export_attribute_string(value: JsValue) {}

// ok: js-binding-arguments
#[wasm_bindgen]
pub fn safe_parameter_attribute_string(
    #[wasm_bindgen(unchecked_param_type = "string[]")] value: JsValue,
) {
}

// ok: js-binding-arguments
#[wasm_bindgen]
#[allow(clippy::needless_pass_by_value)]
pub fn safe_combined_attributes(#[wasm_bindgen(unchecked_param_type = "string[]")] value: JsValue) {
}

// ruleid: js-binding-arguments
#[wasm_bindgen(unchecked_return_type = "string\"[]")]
pub fn escaped_attribute_string(value: bool) {}

// ok: js-binding-arguments
#[wasm_bindgen(unchecked_return_type = "string\"[]")]
#[allow(clippy::needless_pass_by_value)]
pub fn safe_export_before_another_function(
    #[wasm_bindgen(unchecked_param_type = "string\"[]")] value: JsValue,
) -> JsValue {
    value
}

// ok: js-binding-arguments
pub fn following_internal(value: String) {}

// ruleid: js-binding-arguments
#[wasm_bindgen]
// A line comment between the export and the function.
pub fn line_comment(value: String) {}

// ok: js-binding-arguments
#[wasm_bindgen]
// A line comment between the export and the function.
pub fn safe_line_comment(value: JsValue) {}

// ruleid: js-binding-arguments
#[wasm_bindgen]
/// A doc comment between the export and the function.
pub fn doc_comment(value: String) {}

// ok: js-binding-arguments
#[wasm_bindgen]
/// A doc comment between the export and the function.
pub fn safe_doc_comment(value: JsValue) {}

// Inner doc comments after outer attributes are text fixtures, not Rust items.
const _: &str = r"
// ruleid: js-binding-arguments
#[wasm_bindgen]
//! An inner doc comment between the export and the function.
pub fn inner_doc_comment(value: String) {}

// ok: js-binding-arguments
#[wasm_bindgen]
//! An inner doc comment between the export and the function.
pub fn safe_inner_doc_comment(value: JsValue) {}
";

// ruleid: js-binding-arguments
#[wasm_bindgen]
// A line comment between attributes.
#[allow(clippy::needless_pass_by_value)]
pub fn line_comment_between_attributes(value: String) {}

// ok: js-binding-arguments
#[wasm_bindgen]
// A line comment between attributes.
#[allow(clippy::needless_pass_by_value)]
pub fn safe_line_comment_between_attributes(value: JsValue) {}

// ruleid: js-binding-arguments
#[wasm_bindgen]
/// A doc comment between attributes.
#[allow(clippy::needless_pass_by_value)]
pub fn doc_comment_between_attributes(value: String) {}

// ok: js-binding-arguments
#[wasm_bindgen]
/// A doc comment between attributes.
#[allow(clippy::needless_pass_by_value)]
pub fn safe_doc_comment_between_attributes(value: JsValue) {}

const _: &str = r"
// ruleid: js-binding-arguments
#[wasm_bindgen]
//! An inner doc comment between attributes.
#[allow(clippy::needless_pass_by_value)]
pub fn inner_doc_comment_between_attributes(value: String) {}

// ok: js-binding-arguments
#[wasm_bindgen]
//! An inner doc comment between attributes.
#[allow(clippy::needless_pass_by_value)]
pub fn safe_inner_doc_comment_between_attributes(value: JsValue) {}
";

// ruleid: js-binding-arguments
#[wasm_bindgen(unchecked_return_type = r"string[]")]
pub fn raw_export_attribute(value: String) {}

// ok: js-binding-arguments
#[wasm_bindgen(unchecked_return_type = r"string[]")]
pub fn safe_raw_export_attribute(value: JsValue) {}

// ruleid: js-binding-arguments
#[wasm_bindgen]
#[doc = r"Use T[] here"]
pub fn raw_attribute_no_hashes(value: String) {}

// ok: js-binding-arguments
#[wasm_bindgen]
#[doc = r"Use T[] here"]
pub fn safe_raw_attribute_no_hashes(value: JsValue) {}

// ruleid: js-binding-arguments
#[wasm_bindgen]
#[doc = r#"Use "T[]" here"#]
pub fn raw_attribute_one_hash(value: String) {}

// ok: js-binding-arguments
#[wasm_bindgen]
#[doc = r#"Use "T[]" here"#]
pub fn safe_raw_attribute_one_hash(value: JsValue) {}

// ruleid: js-binding-arguments
#[wasm_bindgen]
#[doc = r###"Use "T[]"# or "U[]"## here"###]
#[doc = r#"Then "V[]" here"#]
pub fn raw_attribute_many_hashes(value: String) {}

// ok: js-binding-arguments
#[wasm_bindgen]
#[doc = r###"Use "T[]"# or "U[]"## here"###]
#[doc = r#"Then "V[]" here"#]
pub fn safe_raw_attribute_many_hashes(value: JsValue) {}

// ruleid: js-binding-arguments
#[wasm_bindgen]
pub fn raw_parameter_attribute(
    #[wasm_bindgen(unchecked_param_type = r#""T[]""#)] value: String,
) {}

// ok: js-binding-arguments
#[wasm_bindgen]
pub fn safe_raw_parameter_attribute(
    #[wasm_bindgen(unchecked_param_type = r#""T[]""#)] value: JsValue,
) {}

// ruleid: js-binding-arguments
#[wasm_bindgen]
pub async fn async_export(value: String) {}

// ok: js-binding-arguments
#[wasm_bindgen]
pub async fn safe_async_export(value: JsValue) {}

// ruleid: js-binding-arguments
#[wasm_bindgen]
pub unsafe fn unsafe_export(value: String) {}

// ok: js-binding-arguments
#[wasm_bindgen]
pub unsafe fn safe_unsafe_export(value: JsValue) {}

// ruleid: js-binding-arguments
#[wasm_bindgen]
pub const fn const_export(value: String) {}

// ok: js-binding-arguments
#[wasm_bindgen]
pub const fn safe_const_export(value: JsValue) {}

// ruleid: js-binding-arguments
#[wasm_bindgen]
pub async unsafe fn async_unsafe_export(value: String) {}

// ok: js-binding-arguments
#[wasm_bindgen]
pub async unsafe fn safe_async_unsafe_export(value: JsValue) {}

// ruleid: js-binding-arguments
#[wasm_bindgen]
pub const unsafe fn const_unsafe_export(value: String) {}

// ok: js-binding-arguments
#[wasm_bindgen]
pub const unsafe fn safe_const_unsafe_export(value: JsValue) {}

// ok: js-binding-arguments
#[wasm_bindgen(unchecked_return_type = r#""T[]""#)]
// A comment between two attributes containing raw strings.
#[doc = r###"Use "U[]"# here"###]
/// A comment before a function with qualifiers.
pub async unsafe fn safe_combined_before_internal(
    #[wasm_bindgen(unchecked_param_type = r"string[]")] value: JsValue,
) -> JsValue { value }

// ok: js-binding-arguments
pub fn internal_after_combined(value: String) {}

// ok: js-binding-arguments
#[wasm_bindgen(unchecked_return_type = r#"string[]"#)]
pub fn safe_raw_before_internal(value: JsValue) {}

// ok: js-binding-arguments
#[doc = r#"Use "T[]" here"#]
pub fn internal_after_raw(value: String) {}

// ruleid: js-binding-arguments
#[wasm_bindgen]
pub fn r#type(value: String) {}

// ok: js-binding-arguments
#[wasm_bindgen]
pub fn r#match(value: JsValue) {}

// ruleid: js-binding-arguments
#[wasm_bindgen]
pub fn raw_parameter_name(r#type: String) {}

// ok: js-binding-arguments
#[wasm_bindgen]
pub fn safe_raw_parameter_name(r#type: JsValue) {}
