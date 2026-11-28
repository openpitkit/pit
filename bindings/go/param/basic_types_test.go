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
	"strings"
	"testing"

	"go.openpit.dev/openpit/internal/native"
)

func TestNewAccountIDFromStringStable(t *testing.T) {
	t.Parallel()

	a, err := NewAccountIDFromString("acc-1")
	if err != nil {
		t.Fatalf("NewAccountIDFromString(acc-1) error = %v", err)
	}
	b, err := NewAccountIDFromString("acc-1")
	if err != nil {
		t.Fatalf("NewAccountIDFromString(acc-1 repeat) error = %v", err)
	}
	c, err := NewAccountIDFromString("acc-2")
	if err != nil {
		t.Fatalf("NewAccountIDFromString(acc-2) error = %v", err)
	}

	if a.Handle() != b.Handle() {
		t.Fatalf("same source hash mismatch: %v vs %v", a.Handle(), b.Handle())
	}
	if a.Handle() == c.Handle() {
		t.Fatalf("different source hash collision for short inputs: %v", a.Handle())
	}
	if got := a.String(); got == "" {
		t.Fatal("String() should not be empty")
	}
}

func TestAssetStringAndNative(t *testing.T) {
	t.Parallel()

	asset, err := NewAsset("USD")
	if err != nil {
		t.Fatalf("NewAsset(USD) error = %v", err)
	}
	if got := asset.String(); got != "USD" {
		t.Fatalf("String() = %q, want %q", got, "USD")
	}
	if got := asset.Handle(); got != "USD" {
		t.Fatalf("Handle() = %q, want %q", got, "USD")
	}
}

func TestNewAccountIDFromStringRejectsEmpty(t *testing.T) {
	t.Parallel()

	_, err := NewAccountIDFromString(" \t ")
	if err == nil {
		t.Fatal("expected error for empty account id")
	}
	if !errors.Is(err, ErrAccountIDEmpty) {
		t.Fatalf("error = %v, want %v", err, ErrAccountIDEmpty)
	}
}

func TestNewAssetRejectsEmpty(t *testing.T) {
	t.Parallel()

	_, err := NewAsset("  ")
	if err == nil {
		t.Fatal("expected error for empty asset")
	}
	if !errors.Is(err, ErrAssetEmpty) {
		t.Fatalf("error = %v, want %v", err, ErrAssetEmpty)
	}
}

func TestSideHelpers(t *testing.T) {
	t.Parallel()

	if !SideBuy.IsBuy() || SideBuy.IsSell() {
		t.Fatal("SideBuy helpers returned invalid flags")
	}
	if got, err := SideBuy.Opposite(); err != nil || got != SideSell {
		t.Fatalf("SideBuy.Opposite() = %v, %v, want SideSell", got, err)
	}
	if got, err := SideBuy.Sign(); err != nil || got != 1 {
		t.Fatalf("SideBuy.Sign() = %v, %v, want 1", got, err)
	}
	if got := SideBuy.String(); got != "buy" {
		t.Fatalf("SideBuy.String() = %q, want %q", got, "buy")
	}
	if SideBuy.Handle() != native.ParamSideBuy {
		t.Fatalf("SideBuy.Handle() = %v, want %v", SideBuy.Handle(), native.ParamSideBuy)
	}

	if SideSell.IsBuy() || !SideSell.IsSell() {
		t.Fatal("SideSell helpers returned invalid flags")
	}
	if got, err := SideSell.Opposite(); err != nil || got != SideBuy {
		t.Fatalf("SideSell.Opposite() = %v, %v, want SideBuy", got, err)
	}
	if got, err := SideSell.Sign(); err != nil || got != -1 {
		t.Fatalf("SideSell.Sign() = %v, %v, want -1", got, err)
	}
	if got := SideSell.String(); got != "sell" {
		t.Fatalf("SideSell.String() = %q, want %q", got, "sell")
	}
	if SideSell.Handle() != native.ParamSideSell {
		t.Fatalf("SideSell.Handle() = %v, want %v", SideSell.Handle(), native.ParamSideSell)
	}
}

func TestNewSideFromHandle(t *testing.T) {
	t.Parallel()

	unset, err := NewSideFromHandle(native.ParamSideNotSet)
	if err != nil {
		t.Fatal(err)
	}
	if unset.IsSet() {
		t.Fatal("not-set native side should map to empty option")
	}

	side, err := NewSideFromHandle(native.ParamSideBuy)
	if err != nil {
		t.Fatal(err)
	}
	buy, ok := side.Get()
	if !ok {
		t.Fatal("buy side should be set")
	}
	if buy != SideBuy {
		t.Fatalf("buy side = %v, want %v", buy, SideBuy)
	}
}

func TestUnknownDirectionsKeepTheirValueInDiagnostics(t *testing.T) {
	t.Parallel()

	if got := Side(200).String(); got != "Side(200)" {
		t.Errorf("unknown side rendered as %q", got)
	}
	if got := PositionSide(200).String(); got != "PositionSide(200)" {
		t.Errorf("unknown position side rendered as %q", got)
	}
	if got := PositionEffect(200).String(); got != "PositionEffect(200)" {
		t.Errorf("unknown position effect rendered as %q", got)
	}
}

func TestInvalidSideReturnsError(t *testing.T) {
	if _, err := NewSideFromHandle(native.ParamSide(200)); !errors.Is(err, ErrInvalidSide) {
		t.Fatal(err)
	}
	if _, err := Side(200).Opposite(); !errors.Is(err, ErrInvalidSide) {
		t.Fatal(err)
	}
	if _, err := Side(200).Sign(); !errors.Is(err, ErrInvalidSide) {
		t.Fatal(err)
	}
}

func TestPositionSideHelpers(t *testing.T) {
	t.Parallel()

	if !PositionSideLong.IsLong() || PositionSideLong.IsShort() {
		t.Fatal("PositionSideLong helpers returned invalid flags")
	}
	if got, err := PositionSideLong.Opposite(); err != nil || got != PositionSideShort {
		t.Fatalf("PositionSideLong.Opposite() = %v, %v, want PositionSideShort", got, err)
	}
	if got := PositionSideLong.String(); got != "long" {
		t.Fatalf("PositionSideLong.String() = %q, want %q", got, "long")
	}

	if PositionSideShort.IsLong() || !PositionSideShort.IsShort() {
		t.Fatal("PositionSideShort helpers returned invalid flags")
	}
	if got, err := PositionSideShort.Opposite(); err != nil || got != PositionSideLong {
		t.Fatalf("PositionSideShort.Opposite() = %v, %v, want PositionSideLong", got, err)
	}
	if got := PositionSideShort.String(); got != "short" {
		t.Fatalf("PositionSideShort.String() = %q, want %q", got, "short")
	}
}

func TestInvalidPositionSideReturnsError(t *testing.T) {
	if _, err := NewPositionSideFromHandle(native.ParamPositionSide(200)); !errors.Is(err, ErrInvalidPositionSide) {
		t.Fatal(err)
	}
	if _, err := PositionSide(200).Opposite(); !errors.Is(err, ErrInvalidPositionSide) {
		t.Fatal(err)
	}
}

func TestPositionEffectString(t *testing.T) {
	t.Parallel()

	if got := PositionEffectOpen.String(); got != "open" {
		t.Fatalf("PositionEffectOpen.String() = %q, want %q", got, "open")
	}
	if got := PositionEffectClose.String(); got != "close" {
		t.Fatalf("PositionEffectClose.String() = %q, want %q", got, "close")
	}
}

func TestNewPositionEffectFromHandle(t *testing.T) {
	t.Parallel()

	for _, effect := range []PositionEffect{PositionEffectOpen, PositionEffectClose} {
		if !effect.Valid() {
			t.Fatalf("%v.Valid() = false, want true", effect)
		}
		option, err := NewPositionEffectFromHandle(native.ParamPositionEffect(effect))
		if got, ok := option.Get(); err != nil || !ok || got != effect {
			t.Fatalf("NewPositionEffectFromHandle(%v) = %v, %v", effect, option, err)
		}
	}
	if option, err := NewPositionEffectFromHandle(native.ParamPositionEffectNotSet); err != nil || option.IsSet() {
		t.Fatalf("NewPositionEffectFromHandle(not-set) = %v, %v, want None, nil", option, err)
	}
	if PositionEffect(native.ParamPositionEffectNotSet).Valid() {
		t.Fatal("PositionEffect(not-set).Valid() = true, want false")
	}
	for _, raw := range []native.ParamPositionEffect{7, 200, 255} {
		if PositionEffect(raw).Valid() {
			t.Fatalf("PositionEffect(%d).Valid() = true, want false", raw)
		}
		option, err := NewPositionEffectFromHandle(raw)
		if !errors.Is(err, ErrInvalidPositionEffect) || option.IsSet() {
			t.Fatalf("NewPositionEffectFromHandle(%d) = %v, %v, want None, ErrInvalidPositionEffect", raw, option, err)
		}
		if !strings.Contains(err.Error(), fmt.Sprint(raw)) {
			t.Fatalf("error = %q, want numeric value %d", err, raw)
		}
	}
}

func TestFillTypeStrings(t *testing.T) {
	t.Parallel()

	tests := map[FillType]string{
		FillTypeTrade:          "TRADE",
		FillTypeLiquidation:    "LIQUIDATION",
		FillTypeAutoDeleverage: "AUTO_DELEVERAGE",
		FillTypeSettlement:     "SETTLEMENT",
		FillTypeFunding:        "FUNDING",
		FillType(200):          "FillType(200)",
	}
	for fillType, want := range tests {
		if got := fillType.String(); got != want {
			t.Errorf("FillType(%d).String() = %q, want %q", fillType, got, want)
		}
	}
}

func TestParamKindStrings(t *testing.T) {
	t.Parallel()

	tests := map[Kind]string{
		KindQuantity:     "Quantity",
		KindVolume:       "Volume",
		KindNotional:     "Notional",
		KindPrice:        "Price",
		KindPnl:          "Pnl",
		KindCashFlow:     "CashFlow",
		KindPositionSize: "PositionSize",
		KindFee:          "Fee",
		KindLeverage:     "Leverage",
		Kind(200):        "Kind(200)",
	}
	for kind, want := range tests {
		if got := kind.String(); got != want {
			t.Errorf("Kind(%d).String() = %q, want %q", kind, got, want)
		}
	}
}

func TestRoundingStrategyStringAndNative(t *testing.T) {
	t.Parallel()

	if got := RoundingStrategyMidpointNearestEven.String(); got != "MidpointNearestEven" {
		t.Fatalf("midpoint-even String() = %q, want %q", got, "MidpointNearestEven")
	}
	if got := RoundingStrategyMidpointAwayFromZero.String(); got != "MidpointAwayFromZero" {
		t.Fatalf("midpoint-away String() = %q, want %q", got, "MidpointAwayFromZero")
	}
	if got := RoundingStrategyUp.String(); got != "Up" {
		t.Fatalf("up String() = %q, want %q", got, "Up")
	}
	if got := RoundingStrategyDown.String(); got != "Down" {
		t.Fatalf("down String() = %q, want %q", got, "Down")
	}
	if got := RoundingStrategy(255).String(); got != "RoundingStrategy(255)" {
		t.Fatalf("unknown String() = %q, want %q", got, "RoundingStrategy(255)")
	}
	if got := RoundingStrategyUp.native(); got != native.ParamRoundingStrategyUp {
		t.Fatalf("native() = %v, want %v", got, native.ParamRoundingStrategyUp)
	}
}

func TestTradeString(t *testing.T) {
	t.Parallel()

	price, err := NewPriceFromString("123.45")
	if err != nil {
		t.Fatalf("NewPriceFromString() error = %v", err)
	}
	quantity, err := NewQuantityFromString("2")
	if err != nil {
		t.Fatalf("NewQuantityFromString() error = %v", err)
	}

	trade := Trade{Price: price, Quantity: quantity}
	if got := trade.String(); got != "2 @ 123.45" {
		t.Fatalf("Trade.String() = %q, want %q", got, "2 @ 123.45")
	}
}

func TestNewAccountGroupIDFromUint32(t *testing.T) {
	t.Parallel()

	group, err := NewAccountGroupIDFromUint32(7)
	if err != nil {
		t.Fatalf("NewAccountGroupIDFromUint32(7) error = %v", err)
	}
	if got := group.String(); got != "7" {
		t.Fatalf("String() = %q, want %q", got, "7")
	}
}

func TestNewAccountGroupIDFromUint32RejectsDefault(t *testing.T) {
	t.Parallel()

	if _, err := NewAccountGroupIDFromUint32(0); err == nil {
		t.Fatal("NewAccountGroupIDFromUint32(0) error = nil, want non-nil")
	}
}

func TestDefaultAccountGroup(t *testing.T) {
	t.Parallel()

	if got := DefaultAccountGroup.String(); got != "0" {
		t.Fatalf("DefaultAccountGroup.String() = %q, want %q", got, "0")
	}
	if got := DefaultAccountGroup.Handle(); got != native.DefaultAccountGroup {
		t.Fatalf("DefaultAccountGroup.Handle() = %v, want %v", got, native.DefaultAccountGroup)
	}
}

func TestAccountGroupIDInitialization(t *testing.T) {
	t.Parallel()

	fromUint32, err := NewAccountGroupIDFromUint32(7)
	if err != nil {
		t.Fatalf("NewAccountGroupIDFromUint32(7) error = %v", err)
	}
	fromString, err := NewAccountGroupIDFromString("desk-a")
	if err != nil {
		t.Fatalf("NewAccountGroupIDFromString() error = %v", err)
	}
	fromZeroHandle := NewAccountGroupIDFromHandle(native.DefaultAccountGroup)

	tests := []struct {
		name string
		id   AccountGroupID
		want bool
	}{
		{name: "zero value", id: AccountGroupID{}, want: false},
		{name: "default group", id: DefaultAccountGroup, want: true},
		{name: "uint32 constructor", id: fromUint32, want: true},
		{name: "string constructor", id: fromString, want: true},
		{name: "zero handle constructor", id: fromZeroHandle, want: true},
	}
	for _, test := range tests {
		t.Run(test.name, func(t *testing.T) {
			if got := test.id.IsInitialized(); got != test.want {
				t.Errorf("IsInitialized() = %t, want %t", got, test.want)
			}
			copied := test.id
			if copied != test.id {
				t.Errorf("copied AccountGroupID = %v, want %v", copied, test.id)
			}
		})
	}
}
