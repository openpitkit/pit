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

// Regression fixtures for financial-types-rust.yml. Run by `just check-semgrep`
// through `semgrep --test`; deliberate violations sit outside the relevant
// rules' `paths.include`, which keeps them out of the repository scan. There is
// no scan-level exclusion: a new rule with no `paths` block will see this file.

use rust_decimal::Decimal;

struct Price;

enum PnlHaltReason {}

// Pins the source-helper exemption.
// ok: raw-decimal-in-public-api
fn trade_price_with_factor(price: Price, factor: Decimal) -> Result<Price, PnlHaltReason> {
    let _ = factor;
    Ok(price)
}

// The scanner drops the visibility modifier, so a private signature is
// reported too. Pinned as-is so a future fix to the rule shows up here.
// ruleid: raw-decimal-in-public-api
fn private_price_with_factor(_price: Price, factor: Decimal) -> Decimal {
    factor
}

// ruleid: raw-decimal-in-public-api
pub fn exported_trade_price_with_factor(_price: Price, factor: Decimal) -> Decimal {
    factor
}

// The signature shapes below are the ones a text regex loses: a generic clause
// containing `>`, and a parameter list containing `)`. The structural pattern
// keeps them in scope.

// ruleid: raw-decimal-in-public-api
pub fn exported_generic_factor<T: Into<Decimal>>(factor: Decimal) -> u64 {
    let _ = factor;
    0
}

// ruleid: raw-decimal-in-public-api
pub fn exported_callback_parameter(map: fn(u8) -> u8) -> Decimal {
    let _ = map;
    Decimal::ZERO
}

fn length_count(entries: &[u8]) -> u64 {
    // ruleid: numeric-cast-in-policy-calculation
    entries.len() as u64
}

// ruleid: raw-decimal-in-public-api
fn financial_value_cast(value: Decimal) -> u64 {
    // ruleid: numeric-cast-in-policy-calculation
    value.mantissa() as u64
}

// Signature shapes inside both value-type macros are checked as source text.
macro_rules! define_non_negative_value_type {
    ($name:ident) => {
        impl $name {
            // ruleid: money-no-binary-float-rust, money-no-float-js-route
            pub fn from_f64(value: f64) -> Result<Self, super::Error> {}
            // ruleid: money-no-float-js-route
            pub fn from_f64_rounded(
                // ruleid: money-no-binary-float-rust
                value: f64,
                scale: u32,
                rounding: super::RoundingStrategy,
            ) -> Result<Self, super::Error> {
            }
            // ruleid: money-no-binary-float-rust, money-no-float-js-route
            pub fn checked_mul_f64(self, factor: f64) -> Result<Self, super::Error> {}
            // ruleid: money-no-binary-float-rust, money-no-float-js-route
            pub fn checked_div_f64(self, divisor: f64) -> Result<Self, super::Error> {}
            // ruleid: money-no-binary-float-rust, money-no-float-js-route
            pub fn checked_rem_f64(self, divisor: f64) -> Result<Self, super::Error> {}
        }
    };
}

macro_rules! define_signed_value_type {
    ($name:ident) => {
        impl $name {
            // ruleid: money-no-binary-float-rust, money-no-float-js-route
            pub fn from_f64(value: f64) -> Result<Self, super::Error> {}
        }
    };
}

macro_rules! define_decimal_param_ffi_common {
    ($wrapper:ident, $domain:ty) => {
        pub unsafe extern "C" fn $from_f64_fn(
            // ruleid: money-no-binary-float-rust
            value: f64,
            out: *mut $wrapper,
            out_error: OpenPitOutParamError,
        ) -> bool {
        }
        pub unsafe extern "C" fn $to_f64_fn(
            value: $wrapper,
            // ruleid: money-no-binary-float-rust
            out: *mut f64,
            out_error: OpenPitOutParamError,
        ) -> bool {
        }
    };
}

macro_rules! define_decimal_value_type {
    ($js_type:ident, $core_type:ty) => {
        impl $js_type {
            // ruleid: money-no-float-js-route
            #[wasm_bindgen(js_name = fromFloat)]
            pub fn from_float(
                #[wasm_bindgen(unchecked_param_type = "number")] value: JsValue,
            ) -> Result<$js_type, JsValue> {
            }
            // ruleid: money-no-float-js-route
            #[wasm_bindgen(js_name = fromFloatRounded)]
            pub fn from_float_rounded(
                #[wasm_bindgen(unchecked_param_type = "number")] value: JsValue,
                scale: IntegerNumber,
                #[wasm_bindgen(unchecked_param_type = "string")] strategy: JsValue,
            ) -> Result<$js_type, JsValue> {
            }
        }
    };
}

fn removed_float_calls(value: Price) {
    // ruleid: money-no-float-js-route
    let _ = Price::from_f64(value);
    // ruleid: money-no-float-js-route
    let _ = Price::from_f64_rounded(value, 2, strategy);
    // ruleid: money-no-float-js-route
    let _ = value.checked_mul_f64(value);
    // ruleid: money-no-float-js-route
    let _ = value.checked_div_f64(value);
    // ruleid: money-no-float-js-route
    let _ = value.checked_rem_f64(value);
    // ok: money-no-binary-float-rust, money-no-float-js-route
    let decimal = super::decimal_from_f64(value);
    // ok: money-no-binary-float-rust, money-no-float-js-route
    let as_f64 = value.to_decimal().to_f64();
}

// ok: money-no-binary-float-rust
pub const OPENPIT_PARAM_LEVERAGE_STEP: f32 = Leverage::STEP;
// ok: money-no-binary-float-rust
const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

// The classifier's number input is exempt from the money-token rule.
// ruleid: financial-value-must-use-domain-type
pub(crate) fn parse_safe_integer(number: f64, exact_form: &str) -> Result<i64, JsValue> {}

forward_to_deserialize_any! {
    // ok: money-no-binary-float-rust
    bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
}

// ok: money-no-binary-float-rust, money-no-float-js-route
fn leverage_and_exact_routes(value: Price) {
    let _ = Leverage::from_f64(10.1);
    let _ = Price::from_int64(1);
    let _ = Price::from_uint64(1);
    let _ = Price::new(rust_decimal::Decimal::ONE);
    let _ = Price::from_str("1.25");
    let _ = value.checked_mul_i64(2);
    let _ = value.checked_mul_u64(2);
    let _ = value.checked_div_i64(2);
    let _ = value.checked_div_u64(2);
    let _ = value.checked_rem_i64(2);
    let _ = value.checked_rem_u64(2);
}

// ruleid: money-no-binary-float-rust, financial-value-must-use-domain-type
pub fn money_number(value: f64) -> f64 {}

fn raw_js_numbers(value: &JsValue) {
    // ruleid: money-no-float-js-route
    let _ = Some(value).and_then(JsValue::as_f64);
    // ruleid: money-no-float-js-route
    let as_f64 = JsValue::as_f64;
    // ruleid: money-no-float-js-route
    let _ = JsValue::as_f64(&value);
    // ruleid: money-no-float-js-route
    let _ = value.unchecked_into_f64();
    // ruleid: money-no-float-js-route
    if let Some(number) = value.as_f64() {
        let _ = number.to_string();
    }
    // ruleid: money-no-float-js-route
    let _ = crate::domain::require_number(value, "value");
    // ruleid: money-no-float-js-route
    let _ = js_sys::Number::from(value);
    // ruleid: money-no-float-js-route
    let _ = value.unchecked_into::<js_sys::Number>();
    // ruleid: money-no-float-js-route
    let _ = value.value_of();
}

fn scalar_js_number(value: &JsValue) -> Result<i64, JsValue> {
    // ok: money-no-float-js-route
    if let Some(number) = value.as_f64() {
        return parse_safe_integer(number, "use a safe-integer number or a bigint");
    }
    Err(error)
}

fn decimal_js_number(value: &JsValue) -> Result<DecimalInput, JsValue> {
    // ok: money-no-float-js-route
    if let Some(number) = value.as_f64() {
        return Ok(DecimalInput::Text(
            parse_safe_integer(number, "a decimal string is the exact form")?.to_string(),
        ));
    }
    Err(error)
}

// The same constructor read without the classifier must be reported.
fn unvalidated_decimal_js_number(value: &JsValue) -> Result<DecimalInput, JsValue> {
    // ruleid: money-no-float-js-route
    if let Some(number) = value.as_f64() {
        return Ok(DecimalInput::Text(number.to_string()));
    }
    Err(error)
}

/* The quoted name "f64" is documentation.
The block comment continues on this line. */
// ok: money-no-binary-float-rust, money-no-float-js-route
const RAW_MESSAGE: &str = r#"The primitive name \
f64 is documentation, not a money type."#;

// ok: money-no-binary-float-rust, money-no-float-js-route
const CONTINUED_MESSAGE: &str = "decimal text or an integer number that fits in 64 bits; \
                               pass any other number as a string";
macro_rules! continued_decimal_value_type {
    ($name:ident) => {
        impl $name {
            // ruleid: money-no-binary-float-rust, money-no-float-js-route
            pub fn from_f64(value: f64) -> Result<Self, super::Error> {}
        }
    };
}
// ok: money-no-binary-float-rust, money-no-float-js-route
const AFTER_CONTINUATION: &str = "exact text";

// ok: money-no-binary-float-rust
const PLAIN_MESSAGE: &str = "decimal cannot be represented as f64";

impl Leverage {
    // ruleid: money-no-binary-float-rust, financial-value-must-use-domain-type
    pub fn calculate_margin_required(&self, notional: f64) -> Result<Notional, Error> {}

    // ok: money-no-binary-float-rust
    pub const STEP: f32 = 0.1;

    // Fixture paths are ignored by --test, so the JS name rule also runs here.
    // ruleid: money-no-float-js-route, financial-value-must-use-domain-type
    pub fn from_f64(multiplier: f64) -> Result<Self, Error> {
        // ok: money-no-binary-float-rust
        let scaled = multiplier * f64::from(Self::SCALE);
        Self::from_raw(scaled as u16)
    }

    // ok: money-no-binary-float-rust
    pub fn value(&self) -> f32 {
        f32::from(self.0) / f32::from(Self::SCALE)
    }
}

#[cfg(test)]
mod tests {
    use super::Leverage;
    // ok: money-no-binary-float-rust
    const INVALID_MULTIPLIER: f64 = f64::NAN;
}

impl JsLeverage {
    // ruleid: money-no-binary-float-rust, financial-value-must-use-domain-type
    pub fn calculate_margin_required(&self, notional: f64) -> Result<JsNotional, JsValue> {}

    pub fn margin_from_value(&self, notional: &JsValue) {
        // ruleid: money-no-float-js-route
        let _ = notional.as_f64();
    }

    // ok: money-no-float-js-route
    #[wasm_bindgen(js_name = fromFloat)]
    pub fn from_float(
        #[wasm_bindgen(unchecked_param_type = "number")] value: JsValue,
    ) -> Result<JsLeverage, JsValue> {
        let value = crate::domain::require_number(&value, "value")?;
        Leverage::from_f64(value)
            .map(|inner| Self { inner })
            .map_err(param_error_to_js)
    }

    // ruleid: financial-value-must-use-domain-type
    pub fn value(&self) -> f64 {
        // ruleid: money-no-float-js-route
        let _ = JsValue::as_f64(&JsValue::NULL);
        // ok: money-no-binary-float-rust
        f64::from(self.inner.raw()) / f64::from(Leverage::SCALE)
    }

    // ruleid: financial-value-must-use-domain-type
    pub fn step() -> f64 {
        // ruleid: money-no-float-js-route
        let _ = crate::domain::require_number(&JsValue::NULL, "step");
        // ok: money-no-binary-float-rust
        1.0 / f64::from(Leverage::SCALE)
    }

    // ruleid: money-no-binary-float-rust, financial-value-must-use-domain-type
    pub fn margin_after_step(&self, notional: f64) -> Result<JsNotional, JsValue> {
        Err(JsValue::NULL)
    }
}
