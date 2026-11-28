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

// PositionMode is position accounting mode.
type PositionMode native.ParamPositionMode

const (
	// PositionModeNetting tracks one net position per instrument.
	PositionModeNetting PositionMode = native.ParamPositionModeNetting
	// PositionModeHedged tracks independent long and short legs.
	PositionModeHedged PositionMode = native.ParamPositionModeHedged
)

// ErrInvalidPositionMode identifies a PositionMode value that is neither
// PositionModeNetting nor PositionModeHedged.
var ErrInvalidPositionMode = errors.New("param: invalid position mode")

// NewPositionModeFromHandle creates an optional PositionMode from a native
// handle. It returns an error wrapping ErrInvalidPositionMode when v is neither
// a position mode nor the native not-set value.
func NewPositionModeFromHandle(
	v native.ParamPositionMode,
) (optional.Option[PositionMode], error) {
	if v == native.ParamPositionModeNotSet {
		return optional.None[PositionMode](), nil
	}
	mode := PositionMode(v)
	if !mode.Valid() {
		return optional.None[PositionMode](), fmt.Errorf("%w: %d", ErrInvalidPositionMode, v)
	}
	return optional.Some(mode), nil
}

// Valid reports whether the value is PositionModeNetting or PositionModeHedged.
func (v PositionMode) Valid() bool {
	return v == PositionModeNetting || v == PositionModeHedged
}

// String returns a human-readable representation of the position mode:
// "netting", "hedged", or "PositionMode(<n>)" for any other value.
func (v PositionMode) String() string {
	switch v {
	case PositionModeNetting:
		return "netting"
	case PositionModeHedged:
		return "hedged"
	default:
		return fmt.Sprintf("PositionMode(%d)", uint8(v))
	}
}

// Handle returns the underlying native handle.
func (v PositionMode) Handle() native.ParamPositionMode {
	return native.ParamPositionMode(v)
}
