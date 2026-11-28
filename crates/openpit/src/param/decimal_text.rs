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

//! Decimal text grammar shared by the exact and the rounded string
//! constructors of the decimal value types.
//!
//! Text is split once into borrowed digit slices and a power of ten, and the
//! value is built from those parts without allocating, in time linear in the
//! text length whatever its exponent.

use rust_decimal::Decimal;

use super::{Error, ParamKind, RoundingStrategy};

/// Largest mantissa magnitude a [`Decimal`] holds, `2^96 - 1`.
const MAX_MANTISSA: u128 = Decimal::MAX.mantissa().unsigned_abs();

fn excerpt(text: &str) -> String {
    let mut result: String = text.chars().take(64).collect();
    if result.len() < text.len() {
        result.push_str("...");
    }
    result
}

/// Parses decimal text into the exact value it denotes, never rounding it.
///
/// Returns [`Error::InvalidFormat`] for `param`, with a short excerpt, when the
/// text breaks the grammar or a decimal cannot hold its value exactly.
pub(super) fn parse_exact(text: &str, param: ParamKind) -> Result<Decimal, Error> {
    DecimalText::parse(text)
        .and_then(|parsed| parsed.exact())
        .ok_or_else(|| Error::InvalidFormat {
            param,
            input: excerpt(text).into(),
        })
}

/// Parses decimal text and rounds its exact value once to `scale`
/// fractional digits.
///
/// Text whose own scale (its fractional digits minus its exponent) does not
/// exceed `scale` is taken exactly, without padding. Returns
/// [`Error::InvalidFormat`] for `param`, when the text breaks
/// the grammar or a decimal cannot hold the result.
pub(super) fn parse_rounded(
    text: &str,
    scale: u32,
    strategy: RoundingStrategy,
    param: ParamKind,
) -> Result<Decimal, Error> {
    DecimalText::parse(text)
        .and_then(|parsed| parsed.rounded(scale, strategy))
        .ok_or_else(|| Error::InvalidFormat {
            param,
            input: excerpt(text).into(),
        })
}

/// Use the shortest round-trip digits instead of quantizing to Decimal first.
pub(super) fn round_float(
    value: f64,
    scale: u32,
    strategy: RoundingStrategy,
    param: ParamKind,
) -> Result<Decimal, Error> {
    if !value.is_finite() {
        return Err(Error::InvalidFloat);
    }
    parse_rounded(&format!("{value:e}"), scale, strategy, param).map_err(|_| Error::InvalidFloat)
}

/// Decimal text split into borrowed parts.
///
/// The value is `(-1)^negative * C * 10^exponent`, where `C` is the integer
/// that the integer digits followed by the fractional digits form.
#[derive(Clone, Copy)]
struct DecimalText<'a> {
    integer: &'a [u8],
    fraction: &'a [u8],
    exponent: i64,
    negative: bool,
}

impl<'a> DecimalText<'a> {
    /// Splits `sign? mantissa exponent?`, where
    /// `mantissa := digits ('.' digits?)? | '.' digits` and
    /// `exponent := ('e' | 'E') sign? digits`; nothing else is accepted.
    fn parse(text: &'a str) -> Option<Self> {
        let (negative, rest) = split_sign(text.as_bytes());
        let (integer, rest) = split_digits(rest);
        let (fraction, rest) = match rest {
            [b'.', rest @ ..] => split_digits(rest),
            _ => (&[][..], rest),
        };
        if (integer.is_empty() && fraction.is_empty())
            || integer.first() == Some(&b'_')
            || fraction.first() == Some(&b'_')
        {
            return None;
        }
        let exponent = match rest {
            [] => 0,
            // `i64`'s parser takes exactly `sign? digits` and fails on
            // overflow; the bytes follow ASCII ones, so they stay UTF-8.
            [b'e' | b'E', rest @ ..] => std::str::from_utf8(rest).ok()?.parse::<i64>().ok()?,
            _ => return None,
        };
        // Each fractional digit lowers the power of ten by one.
        let fraction_len = i64::try_from(fraction.iter().filter(|&&b| b != b'_').count()).ok()?;
        Some(Self {
            integer,
            fraction,
            exponent: exponent.checked_sub(fraction_len)?,
            negative,
        })
    }

    /// The exact value: scale `max(0, -exponent)` and magnitude
    /// `C * 10^max(0, exponent)`, trailing zeros kept in the scale.
    fn exact(self) -> Option<Decimal> {
        let coefficient = mantissa_of(self.digits())?;
        if self.exponent < 0 {
            let scale = u32::try_from(self.exponent.unsigned_abs()).ok()?;
            return decimal(coefficient, self.negative, scale);
        }
        if coefficient == 0 {
            return Some(Decimal::ZERO);
        }
        let shift = 10_u128.checked_pow(u32::try_from(self.exponent).ok()?)?;
        decimal(coefficient.checked_mul(shift)?, self.negative, 0)
    }

    /// The exact value rounded once to `scale` fractional digits.
    ///
    /// The digits of `C` below the target scale form the remainder; its
    /// first digit against 5, and whether any later one is nonzero, place it
    /// against half a unit, so the remainder is never built as a number.
    fn rounded(self, scale: u32, strategy: RoundingStrategy) -> Option<Decimal> {
        let target = -i64::from(scale);
        if self.exponent >= target {
            if self.exponent >= 0 {
                return self.exact();
            }
            return self.rounded_digits(
                self.digits(),
                u32::try_from(self.exponent.unsigned_abs()).ok()?,
                false,
            );
        }
        let dropped = self.exponent.abs_diff(target);
        let digit_count = self.digits().count();
        let mut digits = self.digits();
        let (kept_count, last, first_dropped) =
            match u64::try_from(digit_count).ok()?.checked_sub(dropped) {
                Some(count) => {
                    let count = usize::try_from(count).ok()?;
                    let last = if count == 0 {
                        0
                    } else {
                        digit_value(*digits.nth(count - 1)?)
                    };
                    (count, last, digit_value(*digits.next()?))
                }
                // Even the first discarded place is an implicit leading zero.
                None => (0, 0, 0),
            };
        let sticky = digits.any(|&byte| byte != b'0');
        // Matches the `rust_decimal::RoundingStrategy` each strategy maps to.
        let increment = match strategy {
            RoundingStrategy::MidpointNearestEven => {
                first_dropped > 5 || (first_dropped == 5 && (sticky || last % 2 == 1))
            }
            RoundingStrategy::MidpointAwayFromZero => first_dropped >= 5,
            RoundingStrategy::Up => !self.negative && (first_dropped > 0 || sticky),
            RoundingStrategy::Down => self.negative && (first_dropped > 0 || sticky),
        };
        self.rounded_digits(self.digits().take(kept_count), scale, increment)
    }

    /// Keep the requested scale when possible. A large value can still fit by
    /// dropping trailing zeroes, or trailing nines that turn to zero on carry.
    fn rounded_digits(
        self,
        digits: impl Iterator<Item = &'a u8>,
        mut scale: u32,
        increment: bool,
    ) -> Option<Decimal> {
        let mut magnitude = 0_u128;
        let mut trimming = false;
        for &byte in digits {
            let next = magnitude * 10 + u128::from(digit_value(byte));
            if !trimming && next <= MAX_MANTISSA {
                magnitude = next;
            } else if byte == if increment { b'9' } else { b'0' } {
                trimming = true;
                scale = scale.checked_sub(1)?;
            } else {
                return None;
            }
        }
        magnitude += u128::from(increment);
        if magnitude == 0 {
            return decimal(0, false, scale.min(28));
        }
        while scale > 28 || magnitude > MAX_MANTISSA {
            if !magnitude.is_multiple_of(10) {
                return None;
            }
            scale = scale.checked_sub(1)?;
            magnitude /= 10;
        }
        decimal(magnitude, self.negative, scale)
    }

    /// Digits of `C`, most significant first.
    fn digits(self) -> impl Iterator<Item = &'a u8> {
        self.integer
            .iter()
            .chain(self.fraction)
            .filter(|&&b| b != b'_')
    }
}

/// Splits an optional leading sign off; `true` when it is `-`.
fn split_sign(bytes: &[u8]) -> (bool, &[u8]) {
    match bytes {
        [b'-', rest @ ..] => (true, rest),
        [b'+', rest @ ..] => (false, rest),
        _ => (false, bytes),
    }
}

/// Splits the leading ASCII digits and separators off.
fn split_digits(bytes: &[u8]) -> (&[u8], &[u8]) {
    let count = bytes
        .iter()
        .take_while(|byte| byte.is_ascii_digit() || **byte == b'_')
        .count();
    bytes.split_at(count)
}

/// Reads digits as a magnitude, stopping with `None` as soon as it exceeds
/// [`MAX_MANTISSA`].
fn mantissa_of<'a>(mut digits: impl Iterator<Item = &'a u8>) -> Option<u128> {
    digits.try_fold(0_u128, |magnitude, &byte| {
        let magnitude = magnitude
            .checked_mul(10)?
            .checked_add(u128::from(digit_value(byte)))?;
        (magnitude <= MAX_MANTISSA).then_some(magnitude)
    })
}

/// Value of an ASCII digit; every digit here comes from [`split_digits`].
fn digit_value(byte: u8) -> u32 {
    u32::from(byte - b'0')
}

/// Builds a decimal; `None` when the magnitude or the scale is out of range.
/// A zero is never negative.
fn decimal(magnitude: u128, negative: bool, scale: u32) -> Option<Decimal> {
    let magnitude = i128::try_from(magnitude).ok()?;
    let mantissa = if negative {
        magnitude.checked_neg()?
    } else {
        magnitude
    };
    Decimal::try_from_i128_with_scale(mantissa, scale).ok()
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use rust_decimal::Decimal;

    use crate::param::{ParamKind, RoundingStrategy};

    /// `2^96 - 1`, written out apart from the production constant.
    const MAX: i128 = 79_228_162_514_264_337_593_543_950_335;

    const STRATEGIES: [RoundingStrategy; 4] = [
        RoundingStrategy::MidpointNearestEven,
        RoundingStrategy::MidpointAwayFromZero,
        RoundingStrategy::Up,
        RoundingStrategy::Down,
    ];

    /// The exact parser with its error dropped, so a failure compares as
    /// `None`.
    fn parse_exact(text: &str) -> Option<Decimal> {
        super::parse_exact(text, ParamKind::Price).ok()
    }

    /// The rounded parser with its error dropped, so a failure compares as
    /// `None`.
    fn parse_rounded(text: &str, scale: u32, strategy: RoundingStrategy) -> Option<Decimal> {
        super::parse_rounded(text, scale, strategy, ParamKind::Price).ok()
    }

    /// Equal pairs mean an equal value and an equal scale.
    fn parts(value: Decimal) -> (i128, u32) {
        (value.mantissa(), value.scale())
    }

    fn exact(text: &str) -> Option<(i128, u32)> {
        parse_exact(text).map(parts)
    }

    fn rounded(text: &str, scale: u32, strategy: RoundingStrategy) -> Option<(i128, u32)> {
        parse_rounded(text, scale, strategy).map(parts)
    }

    #[test]
    fn grammar_accepts_a_sign_a_mantissa_and_an_exponent_only() {
        for (text, expected) in [
            ("1_000.0_1", (100001, 2)),
            ("1e+5", (100_000, 0)),
            ("1E-5", (1, 5)),
            (".5", (5, 1)),
            ("5.", (5, 0)),
            ("+5", (5, 0)),
            ("-0", (0, 0)),
            ("-.5", (-5, 1)),
            ("5.e1", (50, 0)),
            ("+00.50", (50, 2)),
            ("1e0005", (100_000, 0)),
        ] {
            assert_eq!(exact(text), Some(expected), "{text}");
            assert_eq!(
                rounded(text, 28, RoundingStrategy::DEFAULT),
                Some(expected),
                "{text}"
            );
        }
        for text in [
            "_000", "", "+", "-", ".", "1e", "e5", "1.2.3", " 1", "1 ", "NaN", "inf", "-inf",
            "+-1", "--1", "1e+", "1e-", "1e1.5", "1e1e1", ".e1", "-.", "0x10", "1\0", "\u{661}",
        ] {
            assert_eq!(parse_exact(text), None, "{text:?}");
            assert_eq!(
                parse_rounded(text, 2, RoundingStrategy::DEFAULT),
                None,
                "{text:?}"
            );
        }
    }

    #[test]
    fn negative_zero_becomes_plain_zero() {
        for value in [
            parse_exact("-0"),
            parse_exact("-0.00"),
            parse_exact("-0e5"),
            parse_rounded("-0.001", 2, RoundingStrategy::Up),
            parse_rounded("-0.004", 2, RoundingStrategy::MidpointNearestEven),
        ] {
            let value = value.expect("zero must parse");
            assert!(value.is_zero() && value.is_sign_positive(), "{value:?}");
        }
    }

    #[test]
    fn exact_parse_holds_what_a_decimal_holds_and_rejects_the_rest() {
        for (text, expected) in [
            ("79228162514264337593543950335".into(), Some((MAX, 0))),
            ("-79228162514264337593543950335".into(), Some((-MAX, 0))),
            ("79228162514264337593543950336".into(), None),
            ("-79228162514264337593543950336".into(), None),
            ("7.9228162514264337593543950335e28".into(), Some((MAX, 0))),
            ("7.9228162514264337593543950336e28".into(), None),
            ("1e28".into(), Some((10_i128.pow(28), 0))),
            ("1e29".into(), None),
            (format!("0.{}1", "0".repeat(27)), Some((1, 28))),
            (format!("0.{}1", "0".repeat(28)), None),
            (format!("0.1{}", "0".repeat(28)), None),
            (format!("0.{}", "0".repeat(29)), None),
            ("1.50".into(), Some((150, 2))),
            ("1.5e-1".into(), Some((15, 2))),
            ("1.50e1".into(), Some((150, 1))),
            ("15e1".into(), Some((150, 0))),
            ("0E+999999999999999999".into(), Some((0, 0))),
            ("0E-28".into(), Some((0, 28))),
            ("0E-30".into(), None),
            (format!("0.{}", "0".repeat(30)), None),
            (format!("{}1", "0".repeat(40)), Some((1, 0))),
        ] {
            assert_eq!(exact(&text), expected, "{text}");
        }
    }

    #[test]
    fn exponent_overflow_is_rejected_without_panic() {
        for text in [
            "1e99999999999999999999",
            "1e-9223372036854775809",
            "1e9223372036854775807",
            // The power of ten, -9223372036854775807 - 2, overflows.
            "0.01e-9223372036854775807",
        ] {
            assert_eq!(parse_exact(text), None, "{text}");
            assert_eq!(parse_rounded(text, 2, RoundingStrategy::Up), None, "{text}");
        }
        // The power of ten reaches i64::MIN exactly, written out or through
        // a fractional digit.
        for text in ["1e-9223372036854775808", "0.1e-9223372036854775807"] {
            assert_eq!(exact(text), None, "{text}");
            assert_eq!(
                rounded(text, 2, RoundingStrategy::Up),
                Some((1, 2)),
                "{text}"
            );
            assert_eq!(
                rounded(text, 2, RoundingStrategy::Down),
                Some((0, 2)),
                "{text}"
            );
        }
    }

    #[test]
    fn rounded_parse_rounds_the_exact_value_once() {
        let wide = "0.002739726027397260273972602740";
        assert_eq!(
            rounded(
                "0.0099999999999999999999999999999",
                2,
                RoundingStrategy::Down
            ),
            Some((0, 2))
        );
        assert_eq!(
            rounded(
                "79228162514264337593543950335.00",
                2,
                RoundingStrategy::Down
            ),
            Some((MAX, 0))
        );
        assert_eq!(
            rounded("9999999999999999999999999999.9999", 2, RoundingStrategy::Up),
            Some((10_i128.pow(28), 0))
        );
        assert_eq!(
            rounded(
                "9999999999999999999999999999.9901",
                2,
                RoundingStrategy::Down
            ),
            None
        );
        for (text, scale, strategy, expected) in [
            // Rounding to 28 digits first would land on the midpoint 0.125.
            (
                "0.1250000000000000000000000000001",
                2,
                RoundingStrategy::MidpointNearestEven,
                Some((13, 2)),
            ),
            (
                "0.125",
                2,
                RoundingStrategy::MidpointNearestEven,
                Some((12, 2)),
            ),
            (
                "0.135",
                2,
                RoundingStrategy::MidpointNearestEven,
                Some((14, 2)),
            ),
            (
                wide,
                4,
                RoundingStrategy::MidpointNearestEven,
                Some((27, 4)),
            ),
            (
                wide,
                4,
                RoundingStrategy::MidpointAwayFromZero,
                Some((27, 4)),
            ),
            (wide, 4, RoundingStrategy::Up, Some((28, 4))),
            (wide, 4, RoundingStrategy::Down, Some((27, 4))),
            ("1e-1000000", 2, RoundingStrategy::Up, Some((1, 2))),
            ("1e-1000000", 2, RoundingStrategy::Down, Some((0, 2))),
            ("-1e-1000000", 2, RoundingStrategy::Down, Some((-1, 2))),
            (
                "79228162514264337593543950335.5",
                0,
                RoundingStrategy::MidpointAwayFromZero,
                None,
            ),
            (
                "79228162514264337593543950335.5",
                0,
                RoundingStrategy::MidpointNearestEven,
                None,
            ),
            (
                "79228162514264337593543950335.5",
                0,
                RoundingStrategy::Down,
                Some((MAX, 0)),
            ),
            (
                "1.5",
                30,
                RoundingStrategy::MidpointNearestEven,
                Some((15, 1)),
            ),
        ] {
            assert_eq!(
                rounded(text, scale, strategy),
                expected,
                "{text} to {scale} {strategy:?}"
            );
        }
    }

    /// Mantissas across the whole range, small ones and both limits.
    fn mantissa() -> impl Strategy<Value = i128> {
        prop_oneof![
            -MAX..=MAX,
            -1_000_000_i128..=1_000_000,
            Just(MAX),
            Just(-MAX),
        ]
    }

    /// Extra fractional digits, weighted towards the zero, half and
    /// just-off-half classes that random digits rarely hit.
    fn tail() -> impl Strategy<Value = String> {
        prop_oneof![
            "[0-9]{1,60}",
            "0{1,60}",
            "50{0,59}",
            "50{0,58}[1-9]",
            "49{0,59}",
        ]
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: 1024, failure_persistence: None, ..ProptestConfig::default() })]

        // P1: any representable decimal, printed plainly or in exponent
        // notation, parses back to the same mantissa and scale.
        #[test]
        fn representable_text_parses_back_exactly(
            mantissa in mantissa(),
            scale in 0_u32..=28,
        ) {
            let value = Decimal::from_i128_with_scale(mantissa, scale);
            prop_assert_eq!(exact(&value.to_string()), Some((mantissa, scale)));
            prop_assert_eq!(
                exact(&format!("{mantissa}e-{scale}")),
                Some((mantissa, scale))
            );
        }

        // P2: rounding the printed text matches rounding the decimal itself.
        #[test]
        fn rounding_printed_text_matches_rounding_the_decimal(
            mantissa in mantissa(),
            scale in 0_u32..=28,
        ) {
            let value = Decimal::from_i128_with_scale(mantissa, scale);
            let text = value.to_string();
            for target in 0..=28 {
                for strategy in STRATEGIES {
                    let expected = value.round_dp_with_strategy(target, strategy.into());
                    prop_assert_eq!(
                        rounded(&text, target, strategy),
                        Some(parts(expected)),
                        "{} to {} {:?}",
                        text,
                        target,
                        strategy
                    );
                }
            }
        }

        // P3: a representable result followed by extra fractional digits
        // rounds once, as the class of that tail against half a unit, the
        // sign and the strategy decide; the exponent spelling agrees.
        #[test]
        fn wide_text_rounds_once_by_its_tail(
            magnitude in prop_oneof![0..=MAX, 0_i128..=1_000_000, Just(MAX), Just(MAX - 1)],
            negative in any::<bool>(),
            scale in 0_u32..=28,
            tail in tail(),
        ) {
            let sign = if negative { "-" } else { "" };
            let base = Decimal::from_i128_with_scale(magnitude, scale).to_string();
            let point = if scale == 0 { "." } else { "" };
            let text = format!("{sign}{base}{point}{tail}");
            let digits: String = format!("{base}{tail}").chars().filter(|c| *c != '.').collect();
            let power = scale as usize + tail.len();
            let exponent_text = format!("{sign}{digits}e-{power}");

            let first = tail.as_bytes()[0];
            let rest_is_zero = tail.bytes().skip(1).all(|byte| byte == b'0');
            let nonzero = first != b'0' || !rest_is_zero;
            let half = first == b'5' && rest_is_zero;
            let above_half = first > b'5' || (first == b'5' && !rest_is_zero);
            for strategy in STRATEGIES {
                let increment = match strategy {
                    RoundingStrategy::MidpointNearestEven => {
                        above_half || (half && magnitude % 2 == 1)
                    }
                    RoundingStrategy::MidpointAwayFromZero => half || above_half,
                    RoundingStrategy::Up => !negative && nonzero,
                    RoundingStrategy::Down => negative && nonzero,
                };
                let result = magnitude + i128::from(increment);
                let signed = if negative { -result } else { result };
                let expected = (result <= MAX).then_some((signed, scale));
                prop_assert_eq!(
                    rounded(&text, scale, strategy),
                    expected,
                    "{} {:?}",
                    text,
                    strategy
                );
                prop_assert_eq!(
                    rounded(&exponent_text, scale, strategy),
                    expected,
                    "{} {:?}",
                    exponent_text,
                    strategy
                );
            }
        }

    }
}
