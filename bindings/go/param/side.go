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

// Side represents the side of a trade or order.
type Side native.ParamSide

const (
	// SideBuy means buy side.
	SideBuy Side = native.ParamSideBuy
	// SideSell means sell side.
	SideSell Side = native.ParamSideSell
)

// ErrInvalidSide identifies a Side value that is neither SideBuy nor SideSell.
var ErrInvalidSide = errors.New("param: invalid side")

// NewSideFromHandle creates an optional Side from a native handle. It returns
// an error wrapping ErrInvalidSide when v is neither a side nor the native
// not-set value.
func NewSideFromHandle(v native.ParamSide) (optional.Option[Side], error) {
	if v == native.ParamSideNotSet {
		return optional.None[Side](), nil
	}
	side, err := newSideFromHandle(v)
	if err != nil {
		return optional.None[Side](), err
	}
	return optional.Some(side), nil
}

// newSideFromHandle decodes a native side that must be set.
func newSideFromHandle(v native.ParamSide) (Side, error) {
	side := Side(v)
	if !side.Valid() {
		return 0, fmt.Errorf("%w: %d", ErrInvalidSide, v)
	}
	return side, nil
}

// Valid reports whether the value is SideBuy or SideSell.
func (v Side) Valid() bool {
	return v == SideBuy || v == SideSell
}

// IsBuy returns true when side is buy.
func (v Side) IsBuy() bool {
	return v == SideBuy
}

// IsSell returns true when side is sell.
func (v Side) IsSell() bool {
	return v == SideSell
}

// Opposite returns the opposite side. It returns the zero Side and an error
// wrapping ErrInvalidSide when the side is neither SideBuy nor SideSell.
func (v Side) Opposite() (Side, error) {
	switch v {
	case SideBuy:
		return SideSell, nil
	case SideSell:
		return SideBuy, nil
	default:
		return 0, fmt.Errorf("%w: %d", ErrInvalidSide, v)
	}
}

// Sign returns +1 for buy and -1 for sell. It returns 0 and an error wrapping
// ErrInvalidSide when the side is neither SideBuy nor SideSell.
func (v Side) Sign() (int8, error) {
	switch v {
	case SideBuy:
		return 1, nil
	case SideSell:
		return -1, nil
	default:
		return 0, fmt.Errorf("%w: %d", ErrInvalidSide, v)
	}
}

// String returns a human-readable representation of the side: "buy", "sell",
// or "Side(<n>)" for any other value.
func (v Side) String() string {
	switch v {
	case SideBuy:
		return "buy"
	case SideSell:
		return "sell"
	default:
		return fmt.Sprintf("Side(%d)", uint8(v))
	}
}

// Handle returns the underlying native handle.
func (v Side) Handle() native.ParamSide {
	return native.ParamSide(v)
}
