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
	"math"
	"strconv"

	"go.openpit.dev/openpit/internal/native"
	"go.openpit.dev/openpit/pkg/optional"
)

const (
	// LeverageScale is the fixed-point scale used by leverage payloads.
	//
	// Raw leverage is stored as:
	//   raw = multiplier * LeverageScale
	//
	// Examples:
	//   raw 10   -> 1.0x
	//   raw 11   -> 1.1x
	//   raw 1005 -> 100.5x
	LeverageScale native.ParamLeverage = native.ParamLeverageScale

	// LeverageMin is the minimum business leverage multiplier in whole units.
	LeverageMin uint16 = uint16(native.ParamLeverageMin)

	// LeverageMax is the maximum business leverage multiplier in whole units.
	LeverageMax uint16 = uint16(native.ParamLeverageMax)

	// LeverageStep is the fractional increment between adjacent leverage values.
	LeverageStep float32 = float32(native.ParamLeverageStep)
)

// Leverage is a fixed-point leverage multiplier payload.
//
// Storage format:
//   - underlying value is uint16 in fixed-point scale 10;
//   - one decimal place is encoded in the raw integer.
//
// Constructors validate the inclusive range and the step before encoding.
// A zero payload denotes an absent optional leverage.
type Leverage struct {
	native native.ParamLeverage
}

// NewLeverageZero returns the canonical zero value of Leverage (`not set`
// state).
func NewLeverageZero() Leverage { return Leverage{} }

// NewLeverageFromHandle validates a required fixed-point multiplier.
func NewLeverageFromHandle(v native.ParamLeverage) (Leverage, error) {
	if v < native.ParamLeverage(LeverageMin)*LeverageScale || v > native.ParamLeverage(LeverageMax)*LeverageScale {
		return Leverage{}, ErrInvalidLeverage
	}
	return Leverage{native: v}, nil
}

// NewLeverageOptionFromHandle treats only the native sentinel as missing.
func NewLeverageOptionFromHandle(v native.ParamLeverage) (optional.Option[Leverage], error) {
	if v == native.ParamLeverageNotSet {
		return optional.None[Leverage](), nil
	}
	result, err := NewLeverageFromHandle(v)
	if err != nil {
		return optional.None[Leverage](), err
	}
	return optional.Some(result), nil
}

// NewLeverageFromUint16 validates the range before fixed-point encoding.
func NewLeverageFromUint16(multiplier uint16) (Leverage, error) {
	if multiplier < LeverageMin || multiplier > LeverageMax {
		return Leverage{}, ErrInvalidLeverage
	}
	return Leverage{native: native.ParamLeverage(multiplier) * LeverageScale}, nil
}

// NewLeverageFromFloat32 accepts only valid tenths in range.
func NewLeverageFromFloat32(multiplier float32) (Leverage, error) {
	if !(multiplier >= float32(LeverageMin) && multiplier <= float32(LeverageMax)) {
		return Leverage{}, ErrInvalidLeverage
	}
	raw := native.ParamLeverage(math.Round(float64(multiplier) * float64(LeverageScale)))
	value := Leverage{native: raw}
	if value.Value() != multiplier {
		return Leverage{}, ErrInvalidLeverage
	}
	return value, nil
}

// Raw returns underlying fixed-point leverage payload.
func (v Leverage) Raw() native.ParamLeverage {
	return v.native
}

// IsSet reports whether leverage payload is explicitly set.
//
// False means payload is equal to `native.ParamLeverageNotSet`.
func (v Leverage) IsSet() bool {
	return v.native != native.ParamLeverageNotSet
}

// Value returns leverage multiplier as float32.
//
// Example:
//
//	raw 1005 -> 100.5
func (v Leverage) Value() float32 {
	return float32(v.native) / float32(LeverageScale)
}

// CalculateMarginRequired returns margin for the provided notional.
//
// Formula:
//
//	margin = notional / leverage
func (v Leverage) CalculateMarginRequired(notional Notional) (Notional, error) {
	result, err := native.ParamLeverageCalculateMarginRequired(v.Handle(), notional.Handle())
	if err != nil {
		return Notional{}, err
	}
	return NewNotionalFromHandle(result), nil
}

// String returns normalized decimal leverage string.
//
// Formatting rules:
//   - no trailing ".0" for integer multipliers;
//   - one decimal digit for fractional multipliers.
func (v Leverage) String() string {
	integer := uint16(v.native / LeverageScale)
	fractional := uint16(v.native % LeverageScale)
	if fractional == 0 {
		return strconv.FormatUint(uint64(integer), 10)
	}
	return strconv.FormatUint(uint64(integer), 10) + "." + strconv.FormatUint(uint64(fractional), 10)
}

// Handle returns underlying native leverage payload.
func (v Leverage) Handle() native.ParamLeverage {
	return v.native
}
