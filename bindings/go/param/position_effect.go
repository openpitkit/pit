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
)

// PositionEffect is fill effect on position.
type PositionEffect native.ParamPositionEffect

const (
	// PositionEffectOpen opens or increases a position.
	PositionEffectOpen PositionEffect = native.ParamPositionEffectOpen
	// PositionEffectClose reduces or closes a position.
	PositionEffectClose PositionEffect = native.ParamPositionEffectClose
)

func (v PositionEffect) String() string {
	switch v {
	case PositionEffectOpen:
		return "open"
	case PositionEffectClose:
		return "close"
	default:
		return fmt.Sprintf("PositionEffect(%d)", uint8(v))
	}
}
