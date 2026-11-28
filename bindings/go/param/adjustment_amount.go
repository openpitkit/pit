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
	"fmt"

	"go.openpit.dev/openpit/internal/native"
	"go.openpit.dev/openpit/pkg/optional"
)

// AdjustmentAmount is a signed balance/position adjustment payload.
type AdjustmentAmount struct {
	native native.ParamAdjustmentAmount
}

// NewDeltaAdjustmentAmount creates a delta (relative) adjustment amount.
func NewDeltaAdjustmentAmount(v PositionSize) AdjustmentAmount {
	return newAdjustmentAmount(
		native.CreateParamAdjustmentAmount(
			native.ParamAdjustmentAmountKindDelta,
			v.native,
		),
	)
}

// NewAbsoluteAdjustmentAmount creates an absolute adjustment amount.
func NewAbsoluteAdjustmentAmount(v PositionSize) AdjustmentAmount {
	return newAdjustmentAmount(
		native.CreateParamAdjustmentAmount(
			native.ParamAdjustmentAmountKindAbsolute,
			v.native,
		),
	)
}

// NewAdjustmentAmountFromHandle creates an optional AdjustmentAmount from a
// native handle.
func NewAdjustmentAmountFromHandle(
	amount native.ParamAdjustmentAmount,
) optional.Option[AdjustmentAmount] {
	if native.ParamAdjustmentAmountGetKind(amount) == native.ParamAdjustmentAmountKindNotSet {
		return optional.None[AdjustmentAmount]()
	}
	return optional.Some(newAdjustmentAmount(amount))
}

func newAdjustmentAmount(amount native.ParamAdjustmentAmount) AdjustmentAmount {
	return AdjustmentAmount{native: amount}
}

// IsDelta reports whether the adjustment is a relative delta.
func (a AdjustmentAmount) IsDelta() bool {
	return native.ParamAdjustmentAmountGetKind(a.native) == native.ParamAdjustmentAmountKindDelta
}

// IsAbsolute reports whether the adjustment is an absolute value.
func (a AdjustmentAmount) IsAbsolute() bool {
	return native.ParamAdjustmentAmountGetKind(a.native) == native.ParamAdjustmentAmountKindAbsolute
}

// MustDelta returns the delta value or panics if not a delta adjustment.
//
// The panic is deliberate fail-fast behavior: callers must check IsDelta
// before reading the delta variant.
func (a AdjustmentAmount) MustDelta() PositionSize {
	if !a.IsDelta() {
		panic("requested adjustment amount as delta, but it is not")
	}
	return NewPositionSizeFromHandle(native.ParamAdjustmentAmountGetValue(a.native))
}

// MustAbsolute returns the absolute value or panics if not an absolute
// adjustment.
//
// The panic is deliberate fail-fast behavior: callers must check IsAbsolute
// before reading the absolute variant.
func (a AdjustmentAmount) MustAbsolute() PositionSize {
	if !a.IsAbsolute() {
		panic("requested adjustment amount as absolute, but it is not")
	}
	return NewPositionSizeFromHandle(native.ParamAdjustmentAmountGetValue(a.native))
}

// Handle returns the underlying native handle.
func (a AdjustmentAmount) Handle() native.ParamAdjustmentAmount {
	return a.native
}

// Choose calls the matching callback. It returns an error for an unset
// or invalid amount or a missing callback for the active variant.
func (a AdjustmentAmount) Choose(getDelta func(PositionSize), getAbsolute func(PositionSize)) error {
	switch native.ParamAdjustmentAmountGetKind(a.native) {
	case native.ParamAdjustmentAmountKindDelta:
		if getDelta == nil {
			return fmt.Errorf("missing delta callback")
		}
		getDelta(NewPositionSizeFromHandle(native.ParamAdjustmentAmountGetValue(a.native)))
	case native.ParamAdjustmentAmountKindAbsolute:
		if getAbsolute == nil {
			return fmt.Errorf("missing absolute callback")
		}
		getAbsolute(NewPositionSizeFromHandle(native.ParamAdjustmentAmountGetValue(a.native)))
	default:
		return fmt.Errorf("invalid adjustment amount kind: %d", native.ParamAdjustmentAmountGetKind(a.native))
	}
	return nil
}

// String returns a human-readable representation of the adjustment amount.
func (a AdjustmentAmount) String() string {
	switch native.ParamAdjustmentAmountGetKind(a.native) {
	case native.ParamAdjustmentAmountKindDelta:
		return "delta: " + a.MustDelta().String()
	case native.ParamAdjustmentAmountKindAbsolute:
		return "absolute: " + a.MustAbsolute().String()
	case native.ParamAdjustmentAmountKindNotSet:
		return "not set"
	default:
		return fmt.Sprintf("AdjustmentAmount(%d)", native.ParamAdjustmentAmountGetKind(a.native))
	}
}
