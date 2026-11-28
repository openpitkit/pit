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

package model

import (
	"testing"

	"go.openpit.dev/openpit/internal/native"
	"go.openpit.dev/openpit/param"
	"go.openpit.dev/openpit/pkg/optional"
)

type orderFixture struct {
	tradeAmount  param.TradeAmount
	instrument   param.Instrument
	price        param.Price
	accountID    param.AccountID
	side         param.Side
	positionSide param.PositionSide
	asset        param.Asset
	leverage     param.Leverage
}

func TestOrderLifecycle(t *testing.T) {
	fixture := newOrderFixture(t)

	o := NewOrder()
	assertOrderEmpty(t, o)

	opView := o.EnsureOperationView()
	if !o.Operation().IsSet() {
		t.Fatalf("Operation().IsSet() = false, want true after EnsureOperationView")
	}
	assertOrderOperationViewUnset(t, opView)

	opView.SetTradeAmount(fixture.tradeAmount)
	assertTradeAmountOptionEqual(t, opView.TradeAmount(), fixture.tradeAmount)
	opView.UnsetTradeAmount()
	assertTradeAmountOptionUnset(t, opView.TradeAmount())

	opView.SetInstrument(fixture.instrument)
	assertInstrumentOptionEqual(t, opView.Instrument(), fixture.instrument)
	opView.UnsetInstrument()
	assertInstrumentOptionUnset(t, opView.Instrument())

	opView.SetPrice(fixture.price)
	assertPriceOptionEqual(t, opView.Price(), fixture.price)
	opView.UnsetPrice()
	assertPriceOptionUnset(t, opView.Price())

	opView.SetAccountID(fixture.accountID)
	assertAccountIDOptionEqual(t, opView.AccountID(), fixture.accountID)
	opView.UnsetAccountID()
	assertAccountIDOptionUnset(t, opView.AccountID())

	opView.SetSide(fixture.side)
	assertSideOptionEqual(t, checkedRead(t, opView.Side), fixture.side)
	opView.UnsetSide()
	assertSideOptionUnset(t, checkedRead(t, opView.Side))

	opView.Reset()
	assertOrderOperationViewUnset(t, opView)

	positionView := o.EnsurePositionView()
	if !o.Position().IsSet() {
		t.Fatalf("Position().IsSet() = false, want true after EnsurePositionView")
	}
	assertOrderPositionViewUnset(t, positionView)

	positionView.SetSide(fixture.positionSide)
	assertPositionSideOptionEqual(t, checkedRead(t, positionView.Side), fixture.positionSide)
	positionView.UnsetSide()
	assertPositionSideOptionUnset(t, checkedRead(t, positionView.Side))

	positionView.SetReduceOnly(true)
	assertOptionalBoolEqual(t, checkedRead(t, positionView.ReduceOnly), true)
	positionView.UnsetReduceOnly()
	assertOptionalBoolUnset(t, checkedRead(t, positionView.ReduceOnly))

	positionView.SetClosePosition(true)
	assertOptionalBoolEqual(t, checkedRead(t, positionView.ClosePosition), true)
	positionView.UnsetClosePosition()
	assertOptionalBoolUnset(t, checkedRead(t, positionView.ClosePosition))

	positionView.Reset()
	assertOrderPositionViewUnset(t, positionView)

	marginView := o.EnsureMarginView()
	if !o.Margin().IsSet() {
		t.Fatalf("Margin().IsSet() = false, want true after EnsureMarginView")
	}
	assertOrderMarginViewUnset(t, marginView)

	marginView.SetCollateralAsset(fixture.asset)
	assertAssetOptionEqual(t, marginView.CollateralAsset(), fixture.asset)
	marginView.UnsetCollateralAsset()
	assertAssetOptionUnset(t, marginView.CollateralAsset())

	marginView.SetAutoBorrow(true)
	assertOptionalBoolEqual(t, checkedRead(t, marginView.AutoBorrow), true)
	marginView.UnsetAutoBorrow()
	assertOptionalBoolUnset(t, checkedRead(t, marginView.AutoBorrow))

	marginView.SetLeverage(fixture.leverage)
	if got := checkedRead(t, marginView.Leverage); !got.IsSet() || got.MustGet() != fixture.leverage {
		t.Fatalf("OrderMarginView.Leverage() = %v, want %v", got, fixture.leverage)
	}
	marginView.UnsetLeverage()
	if got := checkedRead(t, marginView.Leverage); got.IsSet() {
		t.Fatalf("OrderMarginView.Leverage() = %v, want %v", got, native.ParamLeverageNotSet)
	}

	marginView.Reset()
	assertOrderMarginViewUnset(t, marginView)

	o.UnsetOperation()
	o.UnsetPosition()
	o.UnsetMargin()
	assertOrderEmpty(t, o)
}

func TestOrderFromValuesSetValuesAndReset(t *testing.T) {
	fixture := newOrderFixture(t)

	values := OrderValues{
		Operation: optional.Some(NewOrderOperationFromValues(OrderOperationValues{
			TradeAmount: optional.Some(fixture.tradeAmount),
			Instrument:  optional.Some(fixture.instrument),
			Price:       optional.Some(fixture.price),
			AccountID:   optional.Some(fixture.accountID),
			Side:        optional.Some(fixture.side),
		})),
		Position: optional.Some(NewOrderPositionFromValues(OrderPositionValues{
			Side:          optional.Some(fixture.positionSide),
			ReduceOnly:    optional.BoolSome(true),
			ClosePosition: optional.BoolSome(true),
		})),
		Margin: optional.Some(NewOrderMarginFromValues(OrderMarginValues{
			CollateralAsset: optional.Some(fixture.asset),
			AutoBorrow:      optional.BoolSome(true),
			Leverage:        optional.Some(fixture.leverage),
		})),
	}

	o := NewOrderFromValues(values)
	assertOrderMatchesFixture(t, o, fixture)
	assertOrderValuesMatchFixture(t, o.Values(), fixture)

	o.SetValues(OrderValues{})
	assertOrderEmpty(t, o)

	o.SetValues(values)
	assertOrderMatchesFixture(t, o, fixture)

	o.Reset()
	assertOrderEmpty(t, o)
}

func TestOrderFromHandleRoundTrip(t *testing.T) {
	fixture := newOrderFixture(t)

	source := NewOrderFromValues(OrderValues{
		Operation: optional.Some(NewOrderOperationFromValues(OrderOperationValues{
			TradeAmount: optional.Some(fixture.tradeAmount),
			Instrument:  optional.Some(fixture.instrument),
			Price:       optional.Some(fixture.price),
			AccountID:   optional.Some(fixture.accountID),
			Side:        optional.Some(fixture.side),
		})),
		Position: optional.Some(NewOrderPositionFromValues(OrderPositionValues{
			Side:          optional.Some(fixture.positionSide),
			ReduceOnly:    optional.BoolSome(true),
			ClosePosition: optional.BoolSome(true),
		})),
		Margin: optional.Some(NewOrderMarginFromValues(OrderMarginValues{
			CollateralAsset: optional.Some(fixture.asset),
			AutoBorrow:      optional.BoolSome(true),
			Leverage:        optional.Some(fixture.leverage),
		})),
	})

	roundTripped := NewOrderFromHandle(source.Handle())
	assertOrderEquivalent(t, source, roundTripped)

	engineOrder := source.EngineOrder()
	assertOrderEquivalent(t, source, engineOrder)
}

func TestOrderOperationFieldRoundTrip(t *testing.T) {
	fixture := newOrderFixture(t)
	op := NewOrderOperation()
	assertOrderOperationUnset(t, op)

	tests := []struct {
		name        string
		set         func(*OrderOperation)
		unset       func(*OrderOperation)
		assert      func(OrderOperation)
		assertUnset func(OrderOperation)
	}{
		{
			name: "TradeAmount",
			set: func(v *OrderOperation) {
				v.SetTradeAmount(fixture.tradeAmount)
			},
			unset: func(v *OrderOperation) {
				v.UnsetTradeAmount()
			},
			assert: func(v OrderOperation) {
				assertTradeAmountOptionEqual(t, v.TradeAmount(), fixture.tradeAmount)
			},
			assertUnset: func(v OrderOperation) {
				assertTradeAmountOptionUnset(t, v.TradeAmount())
			},
		},
		{
			name: "Instrument",
			set: func(v *OrderOperation) {
				v.SetInstrument(fixture.instrument)
			},
			unset: func(v *OrderOperation) {
				v.UnsetInstrument()
			},
			assert: func(v OrderOperation) {
				assertInstrumentOptionEqual(t, v.Instrument(), fixture.instrument)
			},
			assertUnset: func(v OrderOperation) {
				assertInstrumentOptionUnset(t, v.Instrument())
			},
		},
		{
			name: "Price",
			set: func(v *OrderOperation) {
				v.SetPrice(fixture.price)
			},
			unset: func(v *OrderOperation) {
				v.UnsetPrice()
			},
			assert: func(v OrderOperation) {
				assertPriceOptionEqual(t, v.Price(), fixture.price)
			},
			assertUnset: func(v OrderOperation) {
				assertPriceOptionUnset(t, v.Price())
			},
		},
		{
			name: "AccountID",
			set: func(v *OrderOperation) {
				v.SetAccountID(fixture.accountID)
			},
			unset: func(v *OrderOperation) {
				v.UnsetAccountID()
			},
			assert: func(v OrderOperation) {
				assertAccountIDOptionEqual(t, v.AccountID(), fixture.accountID)
			},
			assertUnset: func(v OrderOperation) {
				assertAccountIDOptionUnset(t, v.AccountID())
			},
		},
		{
			name: "Side",
			set: func(v *OrderOperation) {
				v.SetSide(fixture.side)
			},
			unset: func(v *OrderOperation) {
				v.UnsetSide()
			},
			assert: func(v OrderOperation) {
				assertSideOptionEqual(t, checkedRead(t, v.Side), fixture.side)
			},
			assertUnset: func(v OrderOperation) {
				assertSideOptionUnset(t, checkedRead(t, v.Side))
			},
		},
	}

	for _, tc := range tests {
		t.Run(tc.name, func(*testing.T) {
			tc.set(&op)
			tc.assert(op)
			tc.unset(&op)
			tc.assertUnset(op)
		})
	}

	op.SetValues(OrderOperationValues{
		TradeAmount: optional.Some(fixture.tradeAmount),
		Instrument:  optional.Some(fixture.instrument),
		Price:       optional.Some(fixture.price),
		AccountID:   optional.Some(fixture.accountID),
		Side:        optional.Some(fixture.side),
	})
	assertOrderOperationMatchesFixture(t, op, fixture)
	assertOrderOperationValuesMatchFixture(t, checkedRead(t, op.Values), fixture)

	op.Reset()
	assertOrderOperationUnset(t, op)
}

func TestOrderReviewFieldRoundTrip(t *testing.T) {
	for _, tc := range []struct {
		name        string
		groupSet    bool
		confirmed   optional.Bool
		alreadyHeld optional.Bool
	}{
		{name: "group absent", confirmed: optional.BoolNone, alreadyHeld: optional.BoolNone},
		{name: "flags absent", groupSet: true, confirmed: optional.BoolNone, alreadyHeld: optional.BoolNone},
		{name: "confirmed false", groupSet: true, confirmed: optional.False, alreadyHeld: optional.BoolNone},
		{name: "confirmed true", groupSet: true, confirmed: optional.True, alreadyHeld: optional.BoolNone},
		{name: "already held false", groupSet: true, confirmed: optional.BoolNone, alreadyHeld: optional.False},
		{name: "already held true", groupSet: true, confirmed: optional.BoolNone, alreadyHeld: optional.True},
		{name: "confirmed false already held true", groupSet: true, confirmed: optional.False, alreadyHeld: optional.True},
		{name: "confirmed true already held false", groupSet: true, confirmed: optional.True, alreadyHeld: optional.False},
	} {
		t.Run(tc.name, func(t *testing.T) {
			values := OrderValues{}
			if tc.groupSet {
				values.Review = optional.Some(NewOrderReviewFromValues(OrderReviewValues{
					Confirmed:   tc.confirmed,
					AlreadyHeld: tc.alreadyHeld,
				}))
			}
			source := NewOrderFromValues(values)
			roundTripped := NewOrderFromHandle(source.Handle())
			review, ok := roundTripped.Values().Review.Get()
			if ok != tc.groupSet {
				t.Fatalf("review group set = %v, want %v", ok, tc.groupSet)
			}
			if ok && checkedRead(t, review.Values).Confirmed != tc.confirmed {
				t.Fatalf("confirmed = %v, want %v", checkedRead(t, review.Confirmed), tc.confirmed)
			}
			if ok && checkedRead(t, review.Values).AlreadyHeld != tc.alreadyHeld {
				t.Fatalf("already held = %v, want %v", checkedRead(t, review.AlreadyHeld), tc.alreadyHeld)
			}
		})
	}

	order := NewOrder()
	view := order.EnsureReviewView()
	view.SetConfirmed(true)
	if got := checkedRead(t, order.Review().MustGet().Confirmed); got != optional.True {
		t.Fatalf("confirmed after SetConfirmed(true) = %v", got)
	}
	if got := checkedRead(t, view.Confirmed); got != optional.True {
		t.Fatalf("view confirmed after SetConfirmed(true) = %v, want true", got)
	}
	if got := checkedRead(t, view.AlreadyHeld); got.IsSet() {
		t.Fatalf("view already held after SetConfirmed(true) = %v, want unset", got)
	}
	view.SetAlreadyHeld(true)
	if got := checkedRead(t, order.Review().MustGet().AlreadyHeld); got != optional.True {
		t.Fatalf("already held after SetAlreadyHeld(true) = %v", got)
	}
	view.UnsetConfirmed()
	if got := checkedRead(t, view.Confirmed); got.IsSet() {
		t.Fatalf("confirmed after UnsetConfirmed() = %v, want unset", got)
	}
	if got := checkedRead(t, view.AlreadyHeld); got != optional.True {
		t.Fatalf("view already held after UnsetConfirmed() = %v, want true", got)
	}
	view.UnsetAlreadyHeld()
	if got := checkedRead(t, view.AlreadyHeld); got.IsSet() {
		t.Fatalf("already held after UnsetAlreadyHeld() = %v, want unset", got)
	}

	review := NewOrderReview()
	review.SetConfirmed(true)
	review.SetAlreadyHeld(true)
	review.UnsetAlreadyHeld()
	if got := checkedRead(t, review.AlreadyHeld); got.IsSet() {
		t.Fatalf("handle already held after UnsetAlreadyHeld() = %v, want unset", got)
	}
	if got := checkedRead(t, review.Confirmed); got != optional.True {
		t.Fatalf("handle confirmed after UnsetAlreadyHeld() = %v, want true", got)
	}
	review.SetAlreadyHeld(true)
	review.UnsetConfirmed()
	if got := checkedRead(t, review.Confirmed); got.IsSet() {
		t.Fatalf("handle confirmed after UnsetConfirmed() = %v, want unset", got)
	}
	if got := checkedRead(t, review.AlreadyHeld); got != optional.True {
		t.Fatalf("handle already held after UnsetConfirmed() = %v, want true", got)
	}

	order.UnsetReview()
	if order.Review().IsSet() {
		t.Fatal("review group still set after UnsetReview()")
	}
}

func TestOrderPositionFieldRoundTrip(t *testing.T) {
	fixture := newOrderFixture(t)
	position := NewOrderPosition()
	assertOrderPositionUnset(t, position)

	position.SetSide(fixture.positionSide)
	assertPositionSideOptionEqual(t, checkedRead(t, position.Side), fixture.positionSide)
	position.UnsetSide()
	assertPositionSideOptionUnset(t, checkedRead(t, position.Side))

	position.SetReduceOnly(true)
	assertOptionalBoolEqual(t, checkedRead(t, position.ReduceOnly), true)
	position.UnsetReduceOnly()
	assertOptionalBoolUnset(t, checkedRead(t, position.ReduceOnly))

	position.SetClosePosition(true)
	assertOptionalBoolEqual(t, checkedRead(t, position.ClosePosition), true)
	position.UnsetClosePosition()
	assertOptionalBoolUnset(t, checkedRead(t, position.ClosePosition))

	position.SetValues(OrderPositionValues{
		Side:          optional.Some(fixture.positionSide),
		ReduceOnly:    optional.BoolSome(true),
		ClosePosition: optional.BoolSome(true),
	})
	assertOrderPositionMatchesFixture(t, position, fixture)
	assertOrderPositionValuesMatchFixture(t, checkedRead(t, position.Values), fixture)

	position.Reset()
	assertOrderPositionUnset(t, position)
}

func TestOrderMarginFieldRoundTrip(t *testing.T) {
	fixture := newOrderFixture(t)
	margin := NewOrderMargin()
	assertOrderMarginUnset(t, margin)

	margin.SetCollateralAsset(fixture.asset)
	assertAssetOptionEqual(t, margin.CollateralAsset(), fixture.asset)
	margin.UnsetCollateralAsset()
	assertAssetOptionUnset(t, margin.CollateralAsset())

	margin.SetAutoBorrow(true)
	assertOptionalBoolEqual(t, checkedRead(t, margin.AutoBorrow), true)
	margin.UnsetAutoBorrow()
	assertOptionalBoolUnset(t, checkedRead(t, margin.AutoBorrow))

	margin.SetLeverage(fixture.leverage)
	if got := checkedRead(t, margin.Leverage); !got.IsSet() || got.MustGet() != fixture.leverage {
		t.Fatalf("OrderMargin.Leverage() = %v, want %v", got, fixture.leverage)
	}
	margin.UnsetLeverage()
	if got := checkedRead(t, margin.Leverage); got.IsSet() {
		t.Fatalf("OrderMargin.Leverage() = %v, want %v", got, native.ParamLeverageNotSet)
	}

	margin.SetValues(OrderMarginValues{
		CollateralAsset: optional.Some(fixture.asset),
		AutoBorrow:      optional.BoolSome(true),
		Leverage:        optional.Some(fixture.leverage),
	})
	assertOrderMarginMatchesFixture(t, margin, fixture)
	assertOrderMarginValuesMatchFixture(t, checkedRead(t, margin.Values), fixture)

	margin.Reset()
	assertOrderMarginUnset(t, margin)
}

func TestMissingOrderFlagsAndInvalidNativeFields(t *testing.T) {
	position := NewOrderPositionFromValues(OrderPositionValues{})
	if checkedRead(t, position.ReduceOnly).IsSet() || checkedRead(t, position.ClosePosition).IsSet() {
		t.Fatal("omitted flags must stay unset")
	}
	position.SetReduceOnly(false)
	if checkedRead(t, position.ReduceOnly) != optional.False {
		t.Fatal("explicit false lost")
	}
	native.OrderPositionSetReduceOnly(&position.value, native.TriBool(99))
	if _, err := position.ReduceOnly(); err == nil {
		t.Fatal("invalid flag read as false")
	}
	if _, err := position.Values(); err == nil {
		t.Fatal("invalid flag in snapshot")
	}
	operation := NewOrderOperation()
	operation.SetSide(param.Side(99))
	if _, err := operation.Side(); err == nil {
		t.Fatal("invalid side accepted")
	}
	if _, err := operation.Values(); err == nil {
		t.Fatal("invalid side in snapshot")
	}
	margin := NewOrderMargin()
	native.OrderMarginSetLeverage(&margin.value, 9)
	if _, err := margin.Leverage(); err == nil {
		t.Fatal("invalid leverage read as missing")
	}
	if _, err := margin.Values(); err == nil {
		t.Fatal("invalid leverage in snapshot")
	}
}
