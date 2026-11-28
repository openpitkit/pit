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

package param

import (
	"errors"
	"fmt"
	"math"
	"math/big"
	"testing"

	"github.com/shopspring/decimal"
)

func TestDecimalConversionCoefficientBoundaries(t *testing.T) {
	t.Parallel()

	constructors := []struct {
		name    string
		signed  bool
		rounded bool
		call    func(decimal.Decimal) (decimal.Decimal, error)
	}{
		{
			name: "NewQuantityFromDecimal",
			call: func(source decimal.Decimal) (decimal.Decimal, error) {
				value, err := NewQuantityFromDecimal(source)
				if err != nil {
					return decimal.Decimal{}, err
				}
				return value.Decimal(), nil
			},
		},
		{
			name:    "NewQuantityFromDecimalRounded",
			rounded: true,
			call: func(source decimal.Decimal) (decimal.Decimal, error) {
				value, err := NewQuantityFromDecimalRounded(source, 28, RoundingStrategyMidpointNearestEven)
				if err != nil {
					return decimal.Decimal{}, err
				}
				return value.Decimal(), nil
			},
		},
		{
			name:   "NewPositionSizeFromDecimal",
			signed: true,
			call: func(source decimal.Decimal) (decimal.Decimal, error) {
				value, err := NewPositionSizeFromDecimal(source)
				if err != nil {
					return decimal.Decimal{}, err
				}
				return value.Decimal(), nil
			},
		},
		{
			name:    "NewPositionSizeFromDecimalRounded",
			rounded: true,
			signed:  true,
			call: func(source decimal.Decimal) (decimal.Decimal, error) {
				value, err := NewPositionSizeFromDecimalRounded(source, 28, RoundingStrategyMidpointNearestEven)
				if err != nil {
					return decimal.Decimal{}, err
				}
				return value.Decimal(), nil
			},
		},
		{
			name:   "NewCashFlowFromDecimal",
			signed: true,
			call: func(source decimal.Decimal) (decimal.Decimal, error) {
				value, err := NewCashFlowFromDecimal(source)
				if err != nil {
					return decimal.Decimal{}, err
				}
				return value.Decimal(), nil
			},
		},
		{
			name:    "NewCashFlowFromDecimalRounded",
			rounded: true,
			signed:  true,
			call: func(source decimal.Decimal) (decimal.Decimal, error) {
				value, err := NewCashFlowFromDecimalRounded(source, 28, RoundingStrategyMidpointNearestEven)
				if err != nil {
					return decimal.Decimal{}, err
				}
				return value.Decimal(), nil
			},
		},
		{
			name:   "NewPriceFromDecimal",
			signed: true,
			call: func(source decimal.Decimal) (decimal.Decimal, error) {
				value, err := NewPriceFromDecimal(source)
				if err != nil {
					return decimal.Decimal{}, err
				}
				return value.Decimal(), nil
			},
		},
		{
			name:    "NewPriceFromDecimalRounded",
			rounded: true,
			signed:  true,
			call: func(source decimal.Decimal) (decimal.Decimal, error) {
				value, err := NewPriceFromDecimalRounded(source, 28, RoundingStrategyMidpointNearestEven)
				if err != nil {
					return decimal.Decimal{}, err
				}
				return value.Decimal(), nil
			},
		},
		{
			name:   "NewFeeFromDecimal",
			signed: true,
			call: func(source decimal.Decimal) (decimal.Decimal, error) {
				value, err := NewFeeFromDecimal(source)
				if err != nil {
					return decimal.Decimal{}, err
				}
				return value.Decimal(), nil
			},
		},
		{
			name:    "NewFeeFromDecimalRounded",
			rounded: true,
			signed:  true,
			call: func(source decimal.Decimal) (decimal.Decimal, error) {
				value, err := NewFeeFromDecimalRounded(source, 28, RoundingStrategyMidpointNearestEven)
				if err != nil {
					return decimal.Decimal{}, err
				}
				return value.Decimal(), nil
			},
		},
		{
			name:   "NewPnlFromDecimal",
			signed: true,
			call: func(source decimal.Decimal) (decimal.Decimal, error) {
				value, err := NewPnlFromDecimal(source)
				if err != nil {
					return decimal.Decimal{}, err
				}
				return value.Decimal(), nil
			},
		},
		{
			name:    "NewPnlFromDecimalRounded",
			rounded: true,
			signed:  true,
			call: func(source decimal.Decimal) (decimal.Decimal, error) {
				value, err := NewPnlFromDecimalRounded(source, 28, RoundingStrategyMidpointNearestEven)
				if err != nil {
					return decimal.Decimal{}, err
				}
				return value.Decimal(), nil
			},
		},
		{
			name: "NewNotionalFromDecimal",
			call: func(source decimal.Decimal) (decimal.Decimal, error) {
				value, err := NewNotionalFromDecimal(source)
				if err != nil {
					return decimal.Decimal{}, err
				}
				return value.Decimal(), nil
			},
		},
		{
			name:    "NewNotionalFromDecimalRounded",
			rounded: true,
			call: func(source decimal.Decimal) (decimal.Decimal, error) {
				value, err := NewNotionalFromDecimalRounded(source, 28, RoundingStrategyMidpointNearestEven)
				if err != nil {
					return decimal.Decimal{}, err
				}
				return value.Decimal(), nil
			},
		},
		{
			name: "NewVolumeFromDecimal",
			call: func(source decimal.Decimal) (decimal.Decimal, error) {
				value, err := NewVolumeFromDecimal(source)
				if err != nil {
					return decimal.Decimal{}, err
				}
				return value.Decimal(), nil
			},
		},
		{
			name:    "NewVolumeFromDecimalRounded",
			rounded: true,
			call: func(source decimal.Decimal) (decimal.Decimal, error) {
				value, err := NewVolumeFromDecimalRounded(source, 28, RoundingStrategyMidpointNearestEven)
				if err != nil {
					return decimal.Decimal{}, err
				}
				return value.Decimal(), nil
			},
		},
	}

	tests := []struct {
		name        string
		coefficient string
		exponent    int32
		wantError   bool
		exactOnly   bool
	}{
		{name: "two_to_127", coefficient: "170141183460469231731687303715884105728", wantError: true},
		{name: "two_to_127_scaled", coefficient: "170141183460469231731687303715884105728", exponent: -4, wantError: true},
		{name: "two_to_96", coefficient: "79228162514264337593543950336", wantError: true},
		{name: "two_to_96_scaled", coefficient: "79228162514264337593543950336", exponent: -4, wantError: true},
		{name: "negative_two_to_96", coefficient: "-79228162514264337593543950336", wantError: true},
		{name: "core_mantissa_limit", coefficient: "1", exponent: 30, wantError: true},
		{name: "exponent_38", coefficient: "1", exponent: 38, wantError: true},
		{name: "exponent_39", coefficient: "1", exponent: 39, wantError: true},
		{name: "max_exponent", coefficient: "1", exponent: math.MaxInt32, wantError: true},
		{name: "below_max_int128", coefficient: "17014118346046923173168730371588410572", exponent: 1, wantError: true},
		{name: "above_max_int128", coefficient: "17014118346046923173168730371588410573", exponent: 1, wantError: true},
		{name: "above_min_int128", coefficient: "-17014118346046923173168730371588410572", exponent: 1, wantError: true},
		{name: "below_min_int128", coefficient: "-17014118346046923173168730371588410573", exponent: 1, wantError: true},
		{name: "max_int128", coefficient: "170141183460469231731687303715884105727", wantError: true},
		{name: "min_int128", coefficient: "-170141183460469231731687303715884105728", wantError: true},
		{name: "below_min_int128_unscaled", coefficient: "-170141183460469231731687303715884105729", wantError: true},
		{name: "scale_29", coefficient: "1", exponent: -29, wantError: true, exactOnly: true},
		{name: "min_exponent", coefficient: "1", exponent: math.MinInt32, wantError: true, exactOnly: true},
		{name: "zero_min_exponent", coefficient: "0", exponent: math.MinInt32, wantError: true, exactOnly: true},
		{name: "max_scale", coefficient: "1", exponent: math.MinInt32 + 1, wantError: true, exactOnly: true},
		{name: "zero", coefficient: "0"},
		{name: "zero_scaled", coefficient: "0", exponent: -4},
		{name: "one", coefficient: "1"},
		{name: "negative_one", coefficient: "-1"},
		{name: "zero_positive_exponent", coefficient: "0", exponent: 5},
		{name: "zero_max_exponent", coefficient: "0", exponent: math.MaxInt32},
		{name: "zero_negative_exponent", coefficient: "0", exponent: -5},
		{name: "trailing_zeros", coefficient: "1000", exponent: -4},
		{name: "max_scale_valid", coefficient: "1", exponent: -28},
		{name: "max_int64", coefficient: "9223372036854775807", exponent: 0},
		{name: "max_int64", coefficient: "9223372036854775807", exponent: -4},
		{name: "min_int64", coefficient: "-9223372036854775808", exponent: 0},
		{name: "min_int64", coefficient: "-9223372036854775808", exponent: -4},
		{name: "max_int64_plus_one", coefficient: "9223372036854775808", exponent: 0},
		{name: "max_int64_plus_one", coefficient: "9223372036854775808", exponent: -4},
		{name: "min_int64_minus_one", coefficient: "-9223372036854775809", exponent: 0},
		{name: "min_int64_minus_one", coefficient: "-9223372036854775809", exponent: -4},
		{name: "max_96_bit", coefficient: "79228162514264337593543950335", exponent: 0},
		{name: "max_96_bit", coefficient: "79228162514264337593543950335", exponent: -4},
		{name: "negative_max_96_bit", coefficient: "-79228162514264337593543950335", exponent: 0},
		{name: "negative_max_96_bit", coefficient: "-79228162514264337593543950335", exponent: -4},
		{name: "positive_exponent", coefficient: "7", exponent: 3},
		{name: "positive_exponent_one", coefficient: "1", exponent: 3},
		{name: "negative_positive_exponent_two", coefficient: "-7", exponent: 2},
		{name: "negative_positive_exponent", coefficient: "-7", exponent: 3},
		{name: "two_to_64_plus_five", coefficient: "18446744073709551621"},
		{name: "two_to_64_plus_five", coefficient: "18446744073709551621", exponent: -4},
		{name: "negative_two_to_64_plus_five", coefficient: "-18446744073709551621"},
		{name: "negative_two_to_64_plus_five", coefficient: "-18446744073709551621", exponent: -4},
	}

	for _, constructor := range constructors {
		t.Run(constructor.name, func(t *testing.T) {
			for _, tt := range tests {
				// Rounding can make an otherwise unrepresentable scale fit.
				if tt.exactOnly && constructor.rounded {
					continue
				}
				coefficient, ok := new(big.Int).SetString(tt.coefficient, 10)
				if !ok {
					t.Fatalf("invalid test coefficient %q", tt.coefficient)
				}
				if coefficient.Sign() < 0 && !constructor.signed && !tt.wantError {
					continue
				}
				t.Run(fmt.Sprintf("%s/exponent_%d", tt.name, tt.exponent), func(t *testing.T) {
					source := decimal.NewFromBigInt(coefficient, tt.exponent)
					got, err := constructor.call(source)
					if tt.wantError {
						if !errors.Is(err, ErrInvalidFormat) {
							t.Fatalf("error = %v, want ErrInvalidFormat", err)
						}
						return
					}
					if err != nil {
						t.Fatalf("%s(coefficient %s exponent %d) error = %v", constructor.name, tt.coefficient, tt.exponent, err)
					}
					equal := got.IsZero()
					if !source.IsZero() {
						equal = got.Equal(source)
					}
					if !equal {
						t.Fatalf("Decimal() coefficient %s exponent %d, want coefficient %s exponent %d", got.Coefficient(), got.Exponent(), tt.coefficient, tt.exponent)
					}
					wantExponent := source.Exponent()
					if wantExponent > 0 {
						wantExponent = 0
					}
					if got.Exponent() != wantExponent {
						t.Fatalf("Exponent() = %d, want %d", got.Exponent(), wantExponent)
					}
				})
			}
		})
	}
}

func TestRoundOriginalCoefficient(t *testing.T) {
	for _, text := range []string{"0.0099999999999999999999999999999", "0.00999999999999999999999999999999999999999999999999999999"} {
		input, err := decimal.NewFromString(text)
		if err != nil {
			t.Fatal(err)
		}
		if _, err := NewQuantityFromDecimal(input); err == nil {
			t.Fatal("strict import lost precision")
		}
		value, err := NewQuantityFromDecimalRounded(input, 2, RoundingStrategyDown)
		if err != nil || !value.Decimal().IsZero() {
			t.Fatalf("%s: got %v, %v", text, value, err)
		}
	}
	tiny, err := NewQuantityFromDecimalRounded(decimal.New(1, -2147483648), 2, RoundingStrategyUp)
	if err != nil || tiny.String() != "0.01" {
		t.Fatalf("tiny = %v, %v", tiny, err)
	}
}
