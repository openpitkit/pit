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

	"go.openpit.dev/openpit/internal/native"
	"go.openpit.dev/openpit/pkg/optional"
)

// PositionSide is open position direction.
type PositionSide native.ParamPositionSide

const (
	// PositionSideLong is long direction.
	PositionSideLong PositionSide = native.ParamPositionSideLong
	// PositionSideShort is short direction.
	PositionSideShort PositionSide = native.ParamPositionSideShort
)

// ErrInvalidPositionSide identifies a PositionSide value that is neither
// PositionSideLong nor PositionSideShort.
var ErrInvalidPositionSide = errors.New("param: invalid position side")

// NewPositionSideFromHandle creates an optional PositionSide from a native
// handle. It returns an error wrapping ErrInvalidPositionSide when v is neither
// a position side nor the native not-set value.
func NewPositionSideFromHandle(
	v native.ParamPositionSide,
) (optional.Option[PositionSide], error) {
	if v == native.ParamPositionSideNotSet {
		return optional.None[PositionSide](), nil
	}
	side := PositionSide(v)
	if !side.Valid() {
		return optional.None[PositionSide](), fmt.Errorf("%w: %d", ErrInvalidPositionSide, v)
	}
	return optional.Some(side), nil
}

// Valid reports whether the value is PositionSideLong or PositionSideShort.
func (v PositionSide) Valid() bool {
	return v == PositionSideLong || v == PositionSideShort
}

// IsLong returns true when side is long.
func (v PositionSide) IsLong() bool {
	return v == PositionSideLong
}

// IsShort returns true when side is short.
func (v PositionSide) IsShort() bool {
	return v == PositionSideShort
}

// Opposite returns the opposite position side. It returns the zero
// PositionSide and an error wrapping ErrInvalidPositionSide when the side is
// neither PositionSideLong nor PositionSideShort.
func (v PositionSide) Opposite() (PositionSide, error) {
	switch v {
	case PositionSideLong:
		return PositionSideShort, nil
	case PositionSideShort:
		return PositionSideLong, nil
	default:
		return 0, fmt.Errorf("%w: %d", ErrInvalidPositionSide, v)
	}
}

// String returns a human-readable representation of the position side:
// "long", "short", or "PositionSide(<n>)" for any other value.
func (v PositionSide) String() string {
	switch v {
	case PositionSideLong:
		return "long"
	case PositionSideShort:
		return "short"
	default:
		return fmt.Sprintf("PositionSide(%d)", uint8(v))
	}
}
