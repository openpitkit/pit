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
	"math"
	"testing"

	"go.openpit.dev/openpit/internal/native"
)

func TestLeverageZeroValueUsesNotSetSentinel(t *testing.T) {
	t.Parallel()

	var leverage Leverage
	if leverage.Handle() != native.ParamLeverageNotSet {
		t.Fatalf("zero leverage native = %d, want %d", leverage.Handle(), native.ParamLeverageNotSet)
	}
	if leverage.IsSet() {
		t.Fatal("zero leverage should not be set")
	}
	if leverage.String() != "0" {
		t.Fatalf("zero leverage string = %q, want %q", leverage.String(), "0")
	}
}

func TestNewLeverageFromHandleRoundTrip(t *testing.T) {
	t.Parallel()

	leverage, err := NewLeverageFromHandle(1005)
	if err != nil {
		t.Fatal(err)
	}
	if leverage.Handle() != 1005 {
		t.Fatalf("Handle() = %d, want %d", leverage.Handle(), 1005)
	}
	if leverage.Raw() != 1005 {
		t.Fatalf("Raw() = %d, want %d", leverage.Raw(), 1005)
	}
	if got := leverage.Value(); got != 100.5 {
		t.Fatalf("Value() = %v, want %v", got, float32(100.5))
	}
}

func TestLeverageConstantsAreSourcedFromHandle(t *testing.T) {
	t.Parallel()

	if LeverageScale != native.ParamLeverageScale {
		t.Fatalf("LeverageScale = %d, want %d", LeverageScale, native.ParamLeverageScale)
	}
	if LeverageMin != uint16(native.ParamLeverageMin) {
		t.Fatalf("LeverageMin = %d, want %d", LeverageMin, uint16(native.ParamLeverageMin))
	}
	if LeverageMax != uint16(native.ParamLeverageMax) {
		t.Fatalf("LeverageMax = %d, want %d", LeverageMax, uint16(native.ParamLeverageMax))
	}
	if LeverageStep != float32(native.ParamLeverageStep) {
		t.Fatalf("LeverageStep = %v, want %v", LeverageStep, float32(native.ParamLeverageStep))
	}
}

func TestNewLeverageOptionFromHandle(t *testing.T) {
	t.Parallel()

	none, err := NewLeverageOptionFromHandle(native.ParamLeverageNotSet)
	if err != nil {
		t.Fatal(err)
	}
	if none.IsSet() {
		t.Fatal("not-set native leverage should map to empty option")
	}

	some, err := NewLeverageOptionFromHandle(11)
	if err != nil {
		t.Fatal(err)
	}
	value, ok := some.Get()
	if !ok {
		t.Fatal("set native leverage should map to present option")
	}
	if value.Handle() != 11 {
		t.Fatalf("option value native = %d, want %d", value.Handle(), 11)
	}
}

func TestNewLeverageFromUint16EncodesFixedPoint(t *testing.T) {
	t.Parallel()

	leverage, err := NewLeverageFromUint16(100)
	if err != nil {
		t.Fatal(err)
	}
	if leverage.Handle() != 1000 {
		t.Fatalf("Handle() = %d, want %d", leverage.Handle(), 1000)
	}
	if got := leverage.String(); got != "100" {
		t.Fatalf("String() = %q, want %q", got, "100")
	}
}

func TestNewLeverageFromFloat32EncodesFixedPoint(t *testing.T) {
	t.Parallel()

	leverage, err := NewLeverageFromFloat32(100.5)
	if err != nil {
		t.Fatal(err)
	}
	if leverage.Handle() != 1005 {
		t.Fatalf("Handle() = %d, want %d", leverage.Handle(), 1005)
	}
	if got := leverage.String(); got != "100.5" {
		t.Fatalf("String() = %q, want %q", got, "100.5")
	}
}

func TestLeverageCalculateMarginRequired(t *testing.T) {
	t.Parallel()

	leverage, err := NewLeverageFromFloat32(100)
	if err != nil {
		t.Fatal(err)
	}
	notional := newNotionalOrPanic(NewNotionalFromInt64(1000))
	margin, err := leverage.CalculateMarginRequired(notional)
	if err != nil {
		t.Fatalf("CalculateMarginRequired() error = %v", err)
	}
	if margin.String() != "10" {
		t.Fatalf("CalculateMarginRequired() = %v, want %v", margin.String(), "10")
	}
}

func TestLeverageRejectsInvalidMultipliers(t *testing.T) {
	for _, v := range []uint16{0, 3001, 6554, 65535} {
		if _, err := NewLeverageFromUint16(v); !errors.Is(err, ErrInvalidLeverage) {
			t.Fatalf("%d: %v", v, err)
		}
	}
	for _, v := range []float32{0, 1.26, 3000.1, float32(math.NaN()), float32(math.Inf(1)), math.Nextafter32(1.1, 2)} {
		if _, err := NewLeverageFromFloat32(v); !errors.Is(err, ErrInvalidLeverage) {
			t.Fatalf("%v: %v", v, err)
		}
	}
	for i := 10; i <= 30000; i++ {
		value, err := NewLeverageFromFloat32(float32(i) / 10)
		if err != nil || int(value.Raw()) != i {
			t.Fatalf("raw %d: %v %v", i, value, err)
		}
	}
}

func TestInvalidLeverageHandleIsNotMissing(t *testing.T) {
	for _, raw := range []native.ParamLeverage{1, 9, 30001, 65535} {
		if _, err := NewLeverageOptionFromHandle(raw); !errors.Is(err, ErrInvalidLeverage) {
			t.Fatalf("raw %d: %v", raw, err)
		}
	}
}
