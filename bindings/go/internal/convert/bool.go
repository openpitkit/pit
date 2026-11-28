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

package convert

import (
	"errors"
	"fmt"

	"go.openpit.dev/openpit/internal/native"
	"go.openpit.dev/openpit/pkg/optional"
)

// ErrInvalidTriBool identifies a native tri-state bool that is neither
// not-set, false nor true.
var ErrInvalidTriBool = errors.New("convert: invalid tri-state bool")

func NewNativeTriBool(v bool) native.TriBool {
	if v {
		return native.TriBoolTrue
	}
	return native.TriBoolFalse
}

// NewBoolOptionFromNative converts a native tri-state bool into an optional
// bool: not-set maps to an empty option, false and true to a set one. Any other
// value returns an error wrapping ErrInvalidTriBool.
func NewBoolOptionFromNative(v native.TriBool) (optional.Bool, error) {
	switch v {
	case native.TriBoolNotSet:
		return optional.BoolNone, nil
	case native.TriBoolFalse:
		return optional.False, nil
	case native.TriBoolTrue:
		return optional.True, nil
	default:
		return optional.BoolNone, fmt.Errorf("%w: %d", ErrInvalidTriBool, v)
	}
}
