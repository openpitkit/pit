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

use super::{exact_add, exact_sub, ExactArithmeticError, PositionSize};
use crate::pretrade::policies::proptest_config::config;
use proptest::prelude::*;
use rust_decimal::Decimal;

type Operand = (i128, u32);
const MAX: i128 = (1_i128 << 96) - 1;

fn outcome(
    result: Result<PositionSize, ExactArithmeticError>,
) -> Result<PositionSize, &'static str> {
    result.map_err(|error| match error {
        ExactArithmeticError::Overflow => "overflow",
        ExactArithmeticError::Inexact => "inexact",
    })
}

fn position((mantissa, scale): Operand) -> PositionSize {
    PositionSize::new(Decimal::from_i128_with_scale(mantissa, scale))
}

/// What exact arithmetic must give for `left + right`, worked out
/// without a decimal operation. The sum is kept as an integer part plus
/// a fraction of `10^-scale` sharing its sign, so no step leaves i128
/// however far apart the operand scales are.
fn expected_sum(left: Operand, right: Operand) -> Result<PositionSize, &'static str> {
    let aligned = left.1.max(right.1);
    let unit = 10_i128.pow(aligned);
    let split = |(mantissa, scale): Operand| {
        let own = 10_i128.pow(scale);
        (
            mantissa / own,
            mantissa % own * 10_i128.pow(aligned - scale),
        )
    };
    let (left_integer, left_fraction) = split(left);
    let (right_integer, right_fraction) = split(right);
    let fraction = left_fraction + right_fraction;
    let mut integer = left_integer + right_integer + fraction / unit;
    let mut fraction = fraction % unit;
    if integer > 0 && fraction < 0 {
        integer -= 1;
        fraction += unit;
    } else if integer < 0 && fraction > 0 {
        integer += 1;
        fraction -= unit;
    }
    // A decimal holds the value iff the mantissa at the smallest scale
    // keeping every digit fits 96 bits.
    let mut scale = aligned;
    while scale > 0 && fraction % 10 == 0 {
        fraction /= 10;
        scale -= 1;
    }
    let mantissa = integer
        .checked_mul(10_i128.pow(scale))
        .and_then(|scaled| scaled.checked_add(fraction))
        .filter(|mantissa| mantissa.unsigned_abs() <= MAX.unsigned_abs());
    // Overflow is judged on the result rounded to an integer, ties to
    // even; 2^96 - 1 is odd, so it starts half a unit beyond it.
    let overflow =
        integer.abs() > MAX || (integer.abs() == MAX && 2 * fraction.abs() >= 10_i128.pow(scale));
    match mantissa {
        Some(mantissa) => Ok(position((mantissa, scale))),
        None if overflow => Err("overflow"),
        None => Err("inexact"),
    }
}

fn expected_difference(
    left: Operand,
    (mantissa, scale): Operand,
) -> Result<PositionSize, &'static str> {
    expected_sum(left, (-mantissa, scale))
}

#[test]
fn exact_operations_keep_a_result_at_the_edge() {
    // 7.922816251426433759354395033 + 0.0000000000000000000000000005
    // is 2^96 - 1 at scale 28: the last value a decimal holds there.
    let coarse = position((7_922_816_251_426_433_759_354_395_033, 27));
    let fine = position((5, 28));
    let edge = position((MAX, 28));

    assert_eq!(outcome(exact_add(coarse, fine)), Ok(edge));
    assert_eq!(outcome(exact_add(fine, coarse)), Ok(edge));
    assert_eq!(outcome(exact_sub(edge, fine)), Ok(coarse));
    assert_eq!(outcome(exact_sub(edge, coarse)), Ok(fine));
}

#[test]
fn exact_operations_reject_a_result_one_digit_too_wide() {
    // 2^96 at scale 28 needs one digit more than a decimal holds.
    let edge = position((MAX, 28));
    let step = position((1, 28));

    assert_eq!(outcome(exact_add(edge, step)), Err("inexact"));
    assert_eq!(outcome(exact_sub(-edge, step)), Err("inexact"));
}

#[test]
fn exact_operations_overflow_from_half_a_unit_beyond_the_range() {
    let maximum = position((MAX, 0));

    for (beyond, expected) in [
        ((1, 0), "overflow"),
        ((5, 1), "overflow"),
        ((4_999_999_999_999_999_999_999_999_999, 28), "inexact"),
    ] {
        assert_eq!(
            outcome(exact_add(maximum, position(beyond))),
            Err(expected),
            "{beyond:?}"
        );
        assert_eq!(
            outcome(exact_sub(-maximum, position(beyond))),
            Err(expected),
            "{beyond:?}"
        );
    }
}

#[test]
fn exact_operations_reject_rounding_in_either_operand_order() {
    // 10^28 absorbs 0.4 in both orders; each order fools one of the two
    // round trips and is caught by the other.
    let coarse = position((10_000_000_000_000_000_000_000_000_000, 0));
    let fine = position((4, 1));

    assert_eq!(outcome(exact_add(coarse, fine)), Err("inexact"));
    assert_eq!(outcome(exact_add(fine, coarse)), Err("inexact"));
    assert_eq!(outcome(exact_sub(coarse, fine)), Err("inexact"));
    assert_eq!(outcome(exact_sub(fine, coarse)), Err("inexact"));
}

/// Mantissas over the whole range, weighted towards both 2^96 edges,
/// towards half of it, where two of them sum to the edge, and towards
/// small values that a coarse operand cannot absorb exactly.
fn mantissa() -> impl Strategy<Value = i128> {
    const HALF: i128 = MAX / 2;
    prop_oneof![
        1 => -MAX..=MAX,
        1 => -1_000_000_i128..=1_000_000,
        1 => Just(MAX),
        1 => Just(-MAX),
        1 => MAX - 1_000_000..=MAX,
        1 => -MAX..=1_000_000 - MAX,
        1 => HALF - 1_000_000..=HALF + 1_000_000,
        1 => -HALF - 1_000_000..=1_000_000 - HALF,
    ]
}

/// Scales over the whole range, weighted towards both ends so that the
/// widest gap comes up often.
fn scale() -> impl Strategy<Value = u32> {
    prop_oneof![0_u32..=28, Just(0), Just(28)]
}

fn operand() -> impl Strategy<Value = Operand> {
    (mantissa(), scale())
}

/// Independent pairs, and pairs that cancel exactly: an operand with
/// itself, with its negation, and with its own value one scale finer.
fn operands() -> impl Strategy<Value = (Operand, Operand)> {
    prop_oneof![
        4 => (operand(), operand()),
        1 => operand().prop_map(|operand| (operand, operand)),
        1 => operand().prop_map(|(mantissa, scale)| ((mantissa, scale), (-mantissa, scale))),
        1 => (-MAX / 10..=MAX / 10, 0_u32..=27)
            .prop_map(|(mantissa, scale)| ((mantissa, scale), (mantissa * 10, scale + 1))),
    ]
}

/// Pairs whose difference has to borrow out of the low 96 bits of the
/// coarse operand rescaled to the fine scale, into the words above them.
/// The coarse mantissa is the least one whose rescaled value reaches
/// `2^128` or `2^128 + 2^96`, so the low 96 bits hold less than one
/// coarse unit and the borrow lands either on a word holding 0, which
/// passes it on to the 1 above, or on a word holding 1, which absorbs it.
/// The fine operand is a whole number of coarse units written at the fine
/// scale: more than those low bits, and always leaving a difference that
/// a decimal holds exactly.
fn borrowing_operands() -> impl Strategy<Value = (Operand, Operand)> {
    // Gaps from 10 up keep the coarse mantissa within 96 bits.
    (prop_oneof![Just(0_u128), Just(1_u128 << 96)], 10_u32..=28)
        .prop_flat_map(|(low, gap)| {
            let unit = 10_u128.pow(gap);
            // ceil((2^128 + low) / unit), taking 2^128 as u128::MAX + 1.
            let coarse = u128::MAX / unit + (u128::MAX % unit + 1 + low).div_ceil(unit);
            let coarse = i128::try_from(coarse).expect("a coarse mantissa fits 96 bits");
            let unit = i128::try_from(unit).expect("10^28 fits i128");
            (
                Just(coarse),
                0_u32..=28 - gap,
                1..=MAX / unit,
                Just(gap),
                prop_oneof![Just(1_i128), Just(-1_i128)],
            )
        })
        .prop_map(|(coarse, scale, units, gap, sign)| {
            (
                (sign * coarse, scale),
                (sign * units * 10_i128.pow(gap), scale + gap),
            )
        })
}

proptest! {
    #![proptest_config(config(1024))]

    // P1: in either operand order, exact addition and subtraction give
    // the exact result when a decimal holds it, Overflow when it is at
    // least half a unit beyond the decimal range, and Inexact otherwise.
    #[test]
    fn exact_operations_agree_with_the_integer_oracle((left, right) in operands()) {
        for (first, second) in [(left, right), (right, left)] {
            prop_assert_eq!(
                outcome(exact_add(position(first), position(second))),
                expected_sum(first, second),
                "{:?} + {:?}",
                first,
                second
            );
            prop_assert_eq!(
                outcome(exact_sub(position(first), position(second))),
                expected_difference(first, second),
                "{:?} - {:?}",
                first,
                second
            );
        }
    }

    // P2: in either operand order, checked subtraction and checked
    // addition of the negation give the exact difference when it has to
    // borrow across the rescaled words of the coarse operand.
    #[test]
    fn checked_operations_borrow_across_the_rescaled_words(
        (left, right) in borrowing_operands()
    ) {
        for (first, second) in [(left, right), (right, left)] {
            let expected = expected_difference(first, second)
                .expect("a borrowing pair has an exact difference");
            prop_assert_eq!(
                position(first).checked_sub(position(second)),
                Ok(expected),
                "{:?} - {:?}",
                first,
                second
            );
            prop_assert_eq!(
                position(first).checked_add(-position(second)),
                Ok(expected),
                "{:?} + -{:?}",
                first,
                second
            );
        }
    }
}
