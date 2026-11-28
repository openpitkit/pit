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
	"bytes"
	"runtime"
	"testing"

	"go.openpit.dev/openpit/internal/native"
	"go.openpit.dev/openpit/param"
	"go.openpit.dev/openpit/pkg/optional"
)

type executionReportFixture struct {
	instrument                param.Instrument
	accountID                 param.AccountID
	side                      param.Side
	pnl                       param.Pnl
	fee                       param.Fee
	feeCurrency               param.Asset
	tradePrice                param.Price
	tradeQuantity             param.Quantity
	secondQuantity            param.Quantity
	remainingReservedQuantity param.Quantity
	lockPrice                 param.Price
	positionEffect            param.PositionEffect
	positionSide              param.PositionSide
}

func TestExecutionReportLifecycle(t *testing.T) {
	fixture := newExecutionReportFixture(t)
	report := NewExecutionReport()
	assertExecutionReportUnset(t, report)

	values := executionReportValuesFromFixture(t, fixture)
	report.SetValues(values)
	assertExecutionReportValuesEqual(t, report.Values(), values)

	report.UnsetOperation()
	report.UnsetFinancialImpact()
	report.UnsetFill()
	report.UnsetPositionImpact()
	assertExecutionReportUnset(t, report)

	report = NewExecutionReportFromValues(values)
	assertExecutionReportValuesEqual(t, report.Values(), values)
	assertExecutionReportValuesEqual(t, report.EngineExecutionReport().Values(), values)
	assertExecutionReportValuesEqual(
		t,
		NewExecutionReportFromHandle(report.Handle()).Values(),
		values,
	)

	report.Reset()
	assertExecutionReportUnset(t, report)
}

func TestExecutionReportOperationFieldRoundTrip(t *testing.T) {
	fixture := newExecutionReportFixture(t)
	operation := NewExecutionReportOperation()
	assertExecutionReportOperationUnset(t, operation)

	operation.SetInstrument(fixture.instrument)
	assertInstrumentOptionEqual(t, operation.Instrument(), fixture.instrument)
	operation.UnsetInstrument()
	assertInstrumentOptionUnset(t, operation.Instrument())

	operation.SetAccountID(fixture.accountID)
	assertAccountIDOptionEqual(t, operation.AccountID(), fixture.accountID)
	operation.UnsetAccountID()
	assertAccountIDOptionUnset(t, operation.AccountID())

	operation.SetSide(fixture.side)
	assertSideOptionEqual(t, checkedRead(t, operation.Side), fixture.side)
	operation.UnsetSide()
	assertSideOptionUnset(t, checkedRead(t, operation.Side))

	values := ExecutionReportOperationValues{
		Instrument: optional.Some(fixture.instrument),
		AccountID:  optional.Some(fixture.accountID),
		Side:       optional.Some(fixture.side),
	}
	operation.SetValues(values)
	assertExecutionReportOperationValuesEqual(t, checkedRead(t, operation.Values), values)

	operation.Reset()
	assertExecutionReportOperationUnset(t, operation)
}

func TestExecutionReportOperationFromHandleRetainsInstrument(t *testing.T) {
	fixture := newExecutionReportFixture(t)
	operation := NewExecutionReportOperationFromValues(
		ExecutionReportOperationValues{
			Instrument: optional.Some(fixture.instrument),
		},
	)

	fromHandle := newExecutionReportOperation(operation.value)
	if !fromHandle.retainInstrument.UnderlyingAsset.Equal(fixture.instrument.UnderlyingAsset) {
		t.Fatalf(
			"retained underlying asset = %q, want %q",
			fromHandle.retainInstrument.UnderlyingAsset,
			fixture.instrument.UnderlyingAsset,
		)
	}
	if !fromHandle.retainInstrument.SettlementAsset.Equal(fixture.instrument.SettlementAsset) {
		t.Fatalf(
			"retained settlement asset = %q, want %q",
			fromHandle.retainInstrument.SettlementAsset,
			fixture.instrument.SettlementAsset,
		)
	}

	copied := NewExecutionReport()
	copied.SetOperation(fromHandle)
	got, ok := copied.Operation().Get()
	if !ok {
		t.Fatal("copied.Operation().IsSet() = false, want true")
	}
	assertInstrumentOptionEqual(t, got.Instrument(), fixture.instrument)
}

func TestExecutionReportFinancialImpactFieldRoundTrip(t *testing.T) {
	fixture := newExecutionReportFixture(t)
	impact := NewExecutionReportFinancialImpact()
	assertExecutionReportFinancialImpactUnset(t, impact)

	impact.SetPnl(fixture.pnl)
	assertPnlOptionEqual(t, impact.Pnl(), fixture.pnl)
	impact.UnsetPnl()
	assertPnlOptionUnset(t, impact.Pnl())

	impact.SetFee(fixture.fee)
	assertFeeOptionEqual(t, impact.Fee(), fixture.fee)
	impact.UnsetFee()
	assertFeeOptionUnset(t, impact.Fee())

	values := ExecutionReportFinancialImpactValues{
		Pnl: optional.Some(fixture.pnl),
		Fee: optional.Some(fixture.fee),
	}
	impact.SetValues(values)
	assertExecutionReportFinancialImpactValuesEqual(t, impact.Values(), values)

	impact.Reset()
	assertExecutionReportFinancialImpactUnset(t, impact)
}

func TestExecutionReportTradeFieldRoundTrip(t *testing.T) {
	fixture := newExecutionReportFixture(t)
	trade := NewExecutionReportTrade(fixture.tradePrice, fixture.tradeQuantity)
	assertPriceEqual(t, trade.Price(), fixture.tradePrice)
	assertQuantityEqual(t, trade.Quantity(), fixture.tradeQuantity)

	trade.Reset()
	trade.SetPrice(fixture.lockPrice)
	trade.SetQuantity(fixture.secondQuantity)

	assertPriceEqual(t, trade.Price(), fixture.lockPrice)
	assertQuantityEqual(t, trade.Quantity(), fixture.secondQuantity)

	assertPriceEqual(
		t,
		NewExecutionReportTradeFromHandle(trade.value).Price(),
		fixture.lockPrice,
	)
}

func TestExecutionReportFillFieldRoundTrip(t *testing.T) {
	fixture := newExecutionReportFixture(t)
	fill := NewExecutionReportFill()
	assertExecutionReportFillUnset(t, fill)

	lastTrade := NewExecutionReportTrade(fixture.tradePrice, fixture.tradeQuantity)
	fill.SetLastTrade(lastTrade)
	assertExecutionReportTradeOptionEqual(t, fill.LastTrade(), lastTrade)
	fill.UnsetLastTrade()
	assertExecutionReportTradeOptionUnset(t, fill.LastTrade())

	fillFee := param.NewMonetaryAmount(fixture.fee, fixture.feeCurrency)
	fill.SetFee(fillFee)
	assertMonetaryAmountOptionEqual(t, fill.Fee(), fillFee)
	fill.UnsetFee()
	assertMonetaryAmountOptionUnset(t, fill.Fee())

	fill.SetRemainingReservedQuantity(fixture.remainingReservedQuantity)
	assertQuantityOptionEqual(t, fill.RemainingReservedQuantity(), fixture.remainingReservedQuantity)
	fill.UnsetRemainingReservedQuantity()
	assertQuantityOptionUnset(t, fill.RemainingReservedQuantity())

	lock := newFixtureLock(t, fixture.lockPrice)
	if err := fill.SetLock(lock); err != nil {
		t.Fatalf("SetLock() error = %v", err)
	}
	gotLock := fill.Lock()
	if gotLock == nil {
		t.Fatal("Lock() after SetLock = nil, want non-nil bytes")
	}
	if got := lockBytesLen(t, gotLock); got != 1 {
		t.Fatalf("Lock().Len = %d, want 1", got)
	}
	fill.UnsetLock()
	if fill.Lock() != nil {
		t.Fatal("Lock() after UnsetLock = non-nil, want nil")
	}

	fill.SetIsFinal(true)
	assertOptionalBoolEqual(t, fill.IsFinal(), true)
	fill.SetIsFinal(false)
	assertOptionalBoolEqual(t, fill.IsFinal(), false)
	fill.UnsetIsFinal()
	assertOptionalBoolUnset(t, fill.IsFinal())

	values := ExecutionReportFillValues{
		LastTrade:                 optional.Some(lastTrade),
		Fee:                       optional.Some(fillFee),
		RemainingReservedQuantity: optional.Some(fixture.remainingReservedQuantity),
		Lock:                      newFixtureLock(t, fixture.lockPrice),
		IsFinal:                   optional.BoolSome(true),
	}
	if err := fill.SetValues(values); err != nil {
		t.Fatalf("SetValues() error = %v", err)
	}
	got := fill.Values()
	assertExecutionReportFillValuesEqual(t, got, values)

	fill.Reset()
	assertExecutionReportFillUnset(t, fill)
}

func TestExecutionReportLockOwnerCopyUnsetKeepsReportLock(t *testing.T) {
	fixture := newExecutionReportFixture(t)
	want := newFixtureLock(t, fixture.lockPrice)
	report := func() ExecutionReport {
		fill := NewExecutionReportFill()
		if err := fill.SetLock(want); err != nil {
			t.Fatalf("SetLock() error = %v", err)
		}
		value := NewExecutionReport()
		value.SetFill(fill)
		return value
	}()

	fill, ok := report.Fill().Get()
	if !ok {
		t.Fatal("Fill().IsSet() = false, want true")
	}
	fill.UnsetLock()

	reportFill, ok := report.Fill().Get()
	if !ok {
		t.Fatal("Fill().IsSet() = false after copy UnsetLock, want true")
	}
	if got := reportFill.Lock(); !bytes.Equal(got, want) {
		t.Fatalf("report Fill().Lock() = %v, want %v", got, want)
	}
}

func TestExecutionReportLockOwnerSetFillIsNotAliased(t *testing.T) {
	fixture := newExecutionReportFixture(t)
	want := newFixtureLock(t, fixture.lockPrice)
	other := newFixtureLock(t, fixture.tradePrice)
	fill := NewExecutionReportFill()
	if err := fill.SetLock(want); err != nil {
		t.Fatalf("SetLock() error = %v", err)
	}
	report := NewExecutionReport()
	report.SetFill(fill)

	fill.UnsetLock()
	if err := fill.SetLock(other); err != nil {
		t.Fatalf("SetLock() error = %v", err)
	}
	runtime.GC()

	reportFill, ok := report.Fill().Get()
	if !ok {
		t.Fatal("Fill().IsSet() = false, want true")
	}
	if got := reportFill.Lock(); !bytes.Equal(got, want) {
		t.Fatalf("report Fill().Lock() = %v, want %v", got, want)
	}
}

func TestExecutionReportLockOwnerValueCopyOwnsHandle(t *testing.T) {
	fixture := newExecutionReportFixture(t)
	want := newFixtureLock(t, fixture.lockPrice)
	a := NewExecutionReportFill()
	if err := a.SetLock(want); err != nil {
		t.Fatalf("SetLock() error = %v", err)
	}
	b := a

	a.UnsetLock()
	runtime.GC()
	if got := b.Lock(); !bytes.Equal(got, want) {
		t.Fatalf("copied Fill.Lock() = %v, want %v", got, want)
	}
	b.UnsetLock()
	runtime.GC()
}

func TestExecutionReportLockOwnerFillSharesReportOwner(t *testing.T) {
	fixture := newExecutionReportFixture(t)
	fill := NewExecutionReportFill()
	if err := fill.SetLock(newFixtureLock(t, fixture.lockPrice)); err != nil {
		t.Fatalf("SetLock() error = %v", err)
	}
	report := NewExecutionReport()
	report.SetFill(fill)

	reportFill, ok := report.Fill().Get()
	if !ok {
		t.Fatal("Fill().IsSet() = false, want true")
	}
	if report.retainFillLock == nil {
		t.Fatal("report lock owner = nil, want non-nil")
	}
	if reportFill.retainLock != report.retainFillLock {
		t.Fatal("Fill() lock owner differs from report lock owner")
	}
}

func TestExecutionReportLockOwnerSetFillClonesBorrowedLock(t *testing.T) {
	fixture := newExecutionReportFixture(t)
	fill := NewExecutionReportFill()
	if err := fill.SetLock(newFixtureLock(t, fixture.lockPrice)); err != nil {
		t.Fatalf("SetLock() error = %v", err)
	}
	src := NewExecutionReport()
	src.SetFill(fill)
	if src.retainFillLock == nil || src.retainFillLock != fill.retainLock {
		t.Fatal("SetFill() did not share the fill's lock owner")
	}
	srcFill, ok := src.Fill().Get()
	if !ok {
		t.Fatal("source Fill().IsSet() = false, want true")
	}
	if native.ExecutionReportFillGetLock(srcFill.value) != native.ExecutionReportFillGetLock(fill.value) {
		t.Fatal("SetFill() cloned a lock that already has an owner")
	}

	rebuilt := NewExecutionReportFromHandle(src.Handle())
	clone := NewExecutionReportFromValues(rebuilt.Values())
	if clone.retainFillLock == nil {
		t.Fatal("clone lock owner = nil, want non-nil")
	}
	if clone.retainFillLock == src.retainFillLock {
		t.Fatal("clone shares the source report's lock owner")
	}
	cloneFill, ok := clone.Fill().Get()
	if !ok {
		t.Fatal("clone Fill().IsSet() = false, want true")
	}
	if native.ExecutionReportFillGetLock(cloneFill.value) == native.ExecutionReportFillGetLock(srcFill.value) {
		t.Fatal("clone shares the source report's native lock")
	}
	if native.ExecutionReportFillGetLock(cloneFill.value) != clone.retainFillLock.handle {
		t.Fatal("clone stores a lock its owner does not own")
	}
	if got, want := cloneFill.Lock(), srcFill.Lock(); !bytes.Equal(got, want) {
		t.Fatalf("clone Fill().Lock() = %v, want %v", got, want)
	}
	runtime.KeepAlive(src)
}

func TestExecutionReportLockOwnerViewUpdatesReportOwner(t *testing.T) {
	fixture := newExecutionReportFixture(t)
	want := newFixtureLock(t, fixture.lockPrice)
	report := NewExecutionReport()
	view := report.EnsureFillView()

	if err := view.SetLock(want); err != nil {
		t.Fatalf("SetLock() error = %v", err)
	}
	if report.retainFillLock == nil {
		t.Fatal("report lock owner = nil after view SetLock, want non-nil")
	}
	fill, ok := report.Fill().Get()
	if !ok {
		t.Fatal("Fill().IsSet() = false after view SetLock, want true")
	}
	if fill.retainLock != report.retainFillLock {
		t.Fatal("Fill() lock owner differs from report owner after view SetLock")
	}

	view.UnsetLock()
	if report.retainFillLock != nil {
		t.Fatal("report lock owner != nil after view UnsetLock")
	}
	if err := view.SetLock(want); err != nil {
		t.Fatalf("SetLock() error = %v", err)
	}
	view.Reset()
	if report.retainFillLock != nil {
		t.Fatal("report lock owner != nil after view Reset")
	}
}

func TestExecutionReportLockOwnerEngineOwnedLockIsNotDestroyed(t *testing.T) {
	fixture := newExecutionReportFixture(t)
	handle := native.CreatePretradePreTradeLock()
	defer native.DestroyPretradePreTradeLock(handle)
	if err := native.PretradePreTradeLockPush(
		handle,
		native.DefaultPolicyGroupID,
		fixture.lockPrice.Handle(),
	); err != nil {
		t.Fatalf("PretradePreTradeLockPush error = %v", err)
	}
	want := executionReportFillLockBytes(handle)

	nativeFill := native.NewExecutionReportFill()
	native.ExecutionReportFillSetLock(&nativeFill, handle)
	unsetFill := newExecutionReportFill(nativeFill)
	unsetFill.UnsetLock()
	setFill := newExecutionReportFill(nativeFill)
	if err := setFill.SetLock(newFixtureLock(t, fixture.tradePrice)); err != nil {
		t.Fatalf("SetLock() error = %v", err)
	}

	nativeReport := native.NewExecutionReport()
	native.ExecutionReportSetFill(&nativeReport, nativeFill)
	report := NewExecutionReportFromHandle(nativeReport)
	if report.retainFillLock != nil {
		t.Fatal("report from native handle has a Go lock owner")
	}
	fill, ok := report.Fill().Get()
	if !ok {
		t.Fatal("Fill().IsSet() = false for native report, want true")
	}
	if fill.retainLock != nil {
		t.Fatal("fill from native report has a Go lock owner")
	}
	view := report.EnsureFillView()
	view.UnsetLock()
	report = NewExecutionReportFromHandle(nativeReport)
	view = report.EnsureFillView()
	if err := view.SetLock(newFixtureLock(t, fixture.tradePrice)); err != nil {
		t.Fatalf("SetLock() error = %v", err)
	}

	// A lock Go wrongly destroyed is freed memory that the allocations above
	// reuse, so its bytes no longer match.
	if got := executionReportFillLockBytes(handle); !bytes.Equal(got, want) {
		t.Fatalf("engine-owned lock = %v, want %v", got, want)
	}
	runtime.KeepAlive(setFill)
	runtime.KeepAlive(report)
}

func TestExecutionReportFillSetLockInvalidBytesKeepsFill(t *testing.T) {
	fixture := newExecutionReportFixture(t)
	fill, ok := executionReportValuesFromFixture(t, fixture).Fill.Get()
	if !ok {
		t.Fatal("fixture Fill.IsSet() = false, want true")
	}
	want := fill.Values()
	handle := native.ExecutionReportFillGetLock(fill.value)
	owner := fill.retainLock
	if owner == nil || owner.handle != handle {
		t.Fatal("fixture fill lock is not held by its Go owner")
	}

	if err := fill.SetLock(invalidFixtureLock()); err == nil {
		t.Fatal("SetLock(invalid) error = nil, want non-nil")
	}
	if native.ExecutionReportFillGetLock(fill.value) != handle {
		t.Fatal("fill native lock changed after failed SetLock")
	}
	if fill.retainLock != owner {
		t.Fatal("fill lock owner changed after failed SetLock")
	}
	if got := fill.Lock(); !bytes.Equal(got, want.Lock) {
		t.Fatalf("Lock() after failed SetLock = %v, want %v", got, want.Lock)
	}
	assertExecutionReportFillValuesEqual(t, fill.Values(), want)
}

func TestExecutionReportFillViewSetLockInvalidBytesKeepsReport(t *testing.T) {
	fixture := newExecutionReportFixture(t)
	report := NewExecutionReportFromValues(executionReportValuesFromFixture(t, fixture))
	fill, ok := report.Fill().Get()
	if !ok {
		t.Fatal("Fill().IsSet() = false, want true")
	}
	want := fill.Values()
	handle := native.ExecutionReportFillGetLock(fill.value)
	owner := report.retainFillLock
	if owner == nil || owner.handle != handle {
		t.Fatal("fixture report lock is not held by its Go owner")
	}

	view := report.EnsureFillView()
	if err := view.SetLock(invalidFixtureLock()); err == nil {
		t.Fatal("view SetLock(invalid) error = nil, want non-nil")
	}
	if native.ExecutionReportFillGetLock(*view.ref) != handle {
		t.Fatal("report native lock changed after failed view SetLock")
	}
	if report.retainFillLock != owner {
		t.Fatal("report lock owner changed after failed view SetLock")
	}
	if got := view.Lock(); !bytes.Equal(got, want.Lock) {
		t.Fatalf("view Lock() after failed SetLock = %v, want %v", got, want.Lock)
	}
	assertExecutionReportFillValuesEqual(
		t,
		ExecutionReportFillValues{
			LastTrade:                 view.LastTrade(),
			Fee:                       view.Fee(),
			RemainingReservedQuantity: view.RemainingReservedQuantity(),
			Lock:                      view.Lock(),
			IsFinal:                   view.IsFinal(),
		},
		want,
	)
	fill, ok = report.Fill().Get()
	if !ok {
		t.Fatal("Fill().IsSet() = false after failed view SetLock, want true")
	}
	if got := fill.Lock(); !bytes.Equal(got, want.Lock) {
		t.Fatalf("report Fill().Lock() after failed view SetLock = %v, want %v", got, want.Lock)
	}
	assertExecutionReportFillValuesEqual(t, fill.Values(), want)
}

func TestExecutionReportFillSetValuesInvalidLockKeepsFill(t *testing.T) {
	fixture := newExecutionReportFixture(t)
	fill, ok := executionReportValuesFromFixture(t, fixture).Fill.Get()
	if !ok {
		t.Fatal("fixture Fill.IsSet() = false, want true")
	}
	want := fill.Values()
	handle := native.ExecutionReportFillGetLock(fill.value)
	owner := fill.retainLock
	if owner == nil || owner.handle != handle {
		t.Fatal("fixture fill lock is not held by its Go owner")
	}

	// These values differ from the fixture's, so a reset or a field applied
	// before the lock fails to decode shows up below.
	err := fill.SetValues(ExecutionReportFillValues{
		LastTrade: optional.Some(
			NewExecutionReportTrade(fixture.lockPrice, fixture.secondQuantity),
		),
		Lock:    invalidFixtureLock(),
		IsFinal: optional.BoolSome(false),
	})
	if err == nil {
		t.Fatal("SetValues(invalid lock) error = nil, want non-nil")
	}
	if native.ExecutionReportFillGetLock(fill.value) != handle {
		t.Fatal("fill native lock changed after failed SetValues")
	}
	if fill.retainLock != owner {
		t.Fatal("fill lock owner changed after failed SetValues")
	}
	if got := fill.Lock(); !bytes.Equal(got, want.Lock) {
		t.Fatalf("Lock() after failed SetValues = %v, want %v", got, want.Lock)
	}
	assertExecutionReportFillValuesEqual(t, fill.Values(), want)
}

func TestNewExecutionReportFillFromValuesInvalidLockFails(t *testing.T) {
	fixture := newExecutionReportFixture(t)
	fill, err := NewExecutionReportFillFromValues(ExecutionReportFillValues{
		LastTrade: optional.Some(
			NewExecutionReportTrade(fixture.tradePrice, fixture.tradeQuantity),
		),
		RemainingReservedQuantity: optional.Some(fixture.remainingReservedQuantity),
		Lock:                      invalidFixtureLock(),
		IsFinal:                   optional.BoolSome(true),
	})
	if err == nil {
		t.Fatal("NewExecutionReportFillFromValues(invalid lock) error = nil, want non-nil")
	}
	assertExecutionReportFillUnset(t, fill)
}

func TestExecutionReportFillEmptyLockClearsLock(t *testing.T) {
	fromValues, err := NewExecutionReportFillFromValues(ExecutionReportFillValues{Lock: []byte{}})
	if err != nil {
		t.Fatalf("NewExecutionReportFillFromValues(empty lock) error = %v, want nil", err)
	}
	if got := fromValues.Lock(); got != nil {
		t.Fatalf("NewExecutionReportFillFromValues(empty lock).Lock() = %v, want nil", got)
	}

	fixture := newExecutionReportFixture(t)
	for _, lock := range [][]byte{nil, {}} {
		fill, ok := executionReportValuesFromFixture(t, fixture).Fill.Get()
		if !ok {
			t.Fatal("fixture Fill.IsSet() = false, want true")
		}
		handle := native.ExecutionReportFillGetLock(fill.value)
		if fill.retainLock == nil || fill.retainLock.handle != handle {
			t.Fatal("fixture fill lock is not held by its Go owner")
		}
		if err := fill.SetLock(lock); err != nil {
			t.Fatalf("SetLock(%#v) error = %v, want nil", lock, err)
		}
		if got := fill.Lock(); got != nil {
			t.Fatalf("Lock() after SetLock(%#v) = %v, want nil", lock, got)
		}
		if fill.retainLock != nil {
			t.Fatalf("fill lock owner = non-nil after SetLock(%#v), want nil", lock)
		}

		report := NewExecutionReportFromValues(executionReportValuesFromFixture(t, fixture))
		reportFill, ok := report.Fill().Get()
		if !ok {
			t.Fatal("Fill().IsSet() = false, want true")
		}
		handle = native.ExecutionReportFillGetLock(reportFill.value)
		if report.retainFillLock == nil || report.retainFillLock.handle != handle {
			t.Fatal("fixture report lock is not held by its Go owner")
		}
		view := report.EnsureFillView()
		if err := view.SetLock(lock); err != nil {
			t.Fatalf("view SetLock(%#v) error = %v, want nil", lock, err)
		}
		reportFill, ok = report.Fill().Get()
		if !ok {
			t.Fatalf("Fill().IsSet() = false after view SetLock(%#v), want true", lock)
		}
		if got := reportFill.Lock(); got != nil {
			t.Fatalf("report Fill().Lock() after view SetLock(%#v) = %v, want nil", lock, got)
		}
		if report.retainFillLock != nil {
			t.Fatalf("report lock owner = non-nil after view SetLock(%#v), want nil", lock)
		}
	}
}

func TestExecutionReportPositionImpactFieldRoundTrip(t *testing.T) {
	fixture := newExecutionReportFixture(t)
	impact := NewExecutionReportPositionImpact()
	assertExecutionReportPositionImpactUnset(t, impact)

	impact.SetPositionEffect(fixture.positionEffect)
	assertPositionEffectOptionEqual(t, checkedRead(t, impact.PositionEffect), fixture.positionEffect)
	impact.UnsetPositionEffect()
	assertPositionEffectOptionUnset(t, checkedRead(t, impact.PositionEffect))

	impact.SetPositionSide(fixture.positionSide)
	assertPositionSideOptionEqual(t, checkedRead(t, impact.PositionSide), fixture.positionSide)
	impact.UnsetPositionSide()
	assertPositionSideOptionUnset(t, checkedRead(t, impact.PositionSide))

	values := ExecutionReportPositionImpactValues{
		PositionEffect: optional.Some(fixture.positionEffect),
		PositionSide:   optional.Some(fixture.positionSide),
	}
	impact.SetValues(values)
	assertExecutionReportPositionImpactValuesEqual(t, checkedRead(t, impact.Values), values)

	impact.Reset()
	assertExecutionReportPositionImpactUnset(t, impact)
}

func TestExecutionReportEnsureViews(t *testing.T) {
	report := NewExecutionReport()

	operation := report.EnsureOperationView()
	if !report.Operation().IsSet() {
		t.Fatal("Operation().IsSet() = false, want true after EnsureOperationView")
	}
	operation.SetSide(param.SideBuy)

	financialImpact := report.EnsureFinancialImpactView()
	if !report.FinancialImpact().IsSet() {
		t.Fatal("FinancialImpact().IsSet() = false, want true after EnsureFinancialImpactView")
	}
	fee, err := param.NewFeeFromString("0.1")
	if err != nil {
		t.Fatalf("NewFeeFromString() error = %v", err)
	}
	financialImpact.SetFee(fee)

	fill := report.EnsureFillView()
	if !report.Fill().IsSet() {
		t.Fatal("Fill().IsSet() = false, want true after EnsureFillView")
	}
	fillFee := param.NewMonetaryAmount(fee, mustModelAsset(t, "USD"))
	fill.SetFee(fillFee)
	assertMonetaryAmountOptionEqual(t, fill.Fee(), fillFee)
	fill.SetIsFinal(true)

	positionImpact := report.EnsurePositionImpactView()
	if !report.PositionImpact().IsSet() {
		t.Fatal("PositionImpact().IsSet() = false, want true after EnsurePositionImpactView")
	}
	positionImpact.SetPositionSide(param.PositionSideLong)
}

func TestNewPositionEffectFromHandle(t *testing.T) {
	if got, ok := checkedRead(t, func() (optional.Option[param.PositionEffect], error) {
		return newPositionEffectFromHandle(native.ParamPositionEffectOpen)
	}).Get(); !ok || got != param.PositionEffectOpen {
		t.Fatalf("newPositionEffectFromHandle(open) = (%v, %v), want (%v, true)", got, ok, param.PositionEffectOpen)
	}
	if got, ok := checkedRead(t, func() (optional.Option[param.PositionEffect], error) {
		return newPositionEffectFromHandle(native.ParamPositionEffectClose)
	}).Get(); !ok || got != param.PositionEffectClose {
		t.Fatalf("newPositionEffectFromHandle(close) = (%v, %v), want (%v, true)", got, ok, param.PositionEffectClose)
	}
	if checkedRead(t, func() (optional.Option[param.PositionEffect], error) {
		return newPositionEffectFromHandle(native.ParamPositionEffectNotSet)
	}).IsSet() {
		t.Fatal("newPositionEffectFromHandle(not-set).IsSet() = true, want false")
	}
}

func TestNewPositionEffectFromHandleRejectsUnknownValue(t *testing.T) {
	if _, err := newPositionEffectFromHandle(native.ParamPositionEffect(255)); err == nil {
		t.Fatal("unknown position effect accepted")
	}
}

func newExecutionReportFixture(t *testing.T) executionReportFixture {
	t.Helper()

	pnl, err := param.NewPnlFromString("12.5")
	if err != nil {
		t.Fatalf("NewPnlFromString() error = %v", err)
	}

	fee, err := param.NewFeeFromString("0.15")
	if err != nil {
		t.Fatalf("NewFeeFromString() error = %v", err)
	}

	tradePrice, err := param.NewPriceFromString("123.45")
	if err != nil {
		t.Fatalf("NewPriceFromString() error = %v", err)
	}

	tradeQuantity, err := param.NewQuantityFromString("7")
	if err != nil {
		t.Fatalf("NewQuantityFromString() error = %v", err)
	}

	secondQuantity, err := param.NewQuantityFromString("3")
	if err != nil {
		t.Fatalf("NewQuantityFromString() error = %v", err)
	}

	remainingReservedQuantity, err := param.NewQuantityFromString("3")
	if err != nil {
		t.Fatalf("NewQuantityFromString() error = %v", err)
	}

	lockPrice, err := param.NewPriceFromString("124")
	if err != nil {
		t.Fatalf("NewPriceFromString() error = %v", err)
	}

	return executionReportFixture{
		// Keep same asset on both legs to avoid depending on current
		// NewInstrumentFromHandle settlement-leg mapping behavior.
		instrument:                param.NewInstrument(mustModelAsset(t, "USD"), mustModelAsset(t, "USD")),
		accountID:                 param.NewAccountIDFromUint64(42),
		side:                      param.SideBuy,
		pnl:                       pnl,
		fee:                       fee,
		feeCurrency:               mustModelAsset(t, "USD"),
		tradePrice:                tradePrice,
		tradeQuantity:             tradeQuantity,
		secondQuantity:            secondQuantity,
		remainingReservedQuantity: remainingReservedQuantity,
		lockPrice:                 lockPrice,
		positionEffect:            param.PositionEffectOpen,
		positionSide:              param.PositionSideLong,
	}
}

func executionReportValuesFromFixture(t *testing.T, fixture executionReportFixture) ExecutionReportValues {
	t.Helper()
	operation := NewExecutionReportOperationFromValues(
		ExecutionReportOperationValues{
			Instrument: optional.Some(fixture.instrument),
			AccountID:  optional.Some(fixture.accountID),
			Side:       optional.Some(fixture.side),
		},
	)

	financialImpact := NewExecutionReportFinancialImpactFromValues(
		ExecutionReportFinancialImpactValues{
			Pnl: optional.Some(fixture.pnl),
			Fee: optional.Some(fixture.fee),
		},
	)

	fill, err := NewExecutionReportFillFromValues(
		ExecutionReportFillValues{
			LastTrade: optional.Some(
				NewExecutionReportTrade(fixture.tradePrice, fixture.tradeQuantity),
			),
			Fee:                       optional.Some(param.NewMonetaryAmount(fixture.fee, fixture.feeCurrency)),
			RemainingReservedQuantity: optional.Some(fixture.remainingReservedQuantity),
			Lock:                      newFixtureLock(t, fixture.lockPrice),
			IsFinal:                   optional.BoolSome(true),
		},
	)
	if err != nil {
		t.Fatalf("NewExecutionReportFillFromValues() error = %v", err)
	}

	positionImpact := NewExecutionReportPositionImpactFromValues(
		ExecutionReportPositionImpactValues{
			PositionEffect: optional.Some(fixture.positionEffect),
			PositionSide:   optional.Some(fixture.positionSide),
		},
	)

	return ExecutionReportValues{
		Operation:       optional.Some(operation),
		FinancialImpact: optional.Some(financialImpact),
		Fill:            optional.Some(fill),
		PositionImpact:  optional.Some(positionImpact),
	}
}

func assertExecutionReportUnset(t *testing.T, report ExecutionReport) {
	t.Helper()
	if report.Operation().IsSet() {
		t.Fatal("ExecutionReport.Operation().IsSet() = true, want false")
	}
	if report.FinancialImpact().IsSet() {
		t.Fatal("ExecutionReport.FinancialImpact().IsSet() = true, want false")
	}
	if report.Fill().IsSet() {
		t.Fatal("ExecutionReport.Fill().IsSet() = true, want false")
	}
	if report.PositionImpact().IsSet() {
		t.Fatal("ExecutionReport.PositionImpact().IsSet() = true, want false")
	}
}

func assertExecutionReportValuesEqual(
	t *testing.T,
	got ExecutionReportValues,
	want ExecutionReportValues,
) {
	t.Helper()
	assertOptionBy(t, "ExecutionReport.Operation", got.Operation, want.Operation, func(gotValue ExecutionReportOperation, wantValue ExecutionReportOperation) {
		assertExecutionReportOperationValuesEqual(t, checkedRead(t, gotValue.Values), checkedRead(t, wantValue.Values))
	})
	assertOptionBy(t, "ExecutionReport.FinancialImpact", got.FinancialImpact, want.FinancialImpact, func(gotValue ExecutionReportFinancialImpact, wantValue ExecutionReportFinancialImpact) {
		assertExecutionReportFinancialImpactValuesEqual(t, gotValue.Values(), wantValue.Values())
	})
	assertOptionBy(t, "ExecutionReport.Fill", got.Fill, want.Fill, func(gotValue ExecutionReportFill, wantValue ExecutionReportFill) {
		assertExecutionReportFillValuesEqual(t, gotValue.Values(), wantValue.Values())
	})
	assertOptionBy(t, "ExecutionReport.PositionImpact", got.PositionImpact, want.PositionImpact, func(gotValue ExecutionReportPositionImpact, wantValue ExecutionReportPositionImpact) {
		assertExecutionReportPositionImpactValuesEqual(t, checkedRead(t, gotValue.Values), checkedRead(t, wantValue.Values))
	})
}

func assertExecutionReportOperationUnset(t *testing.T, operation ExecutionReportOperation) {
	t.Helper()
	assertInstrumentOptionUnset(t, operation.Instrument())
	assertAccountIDOptionUnset(t, operation.AccountID())
	assertSideOptionUnset(t, checkedRead(t, operation.Side))
}

func assertExecutionReportOperationValuesEqual(
	t *testing.T,
	got ExecutionReportOperationValues,
	want ExecutionReportOperationValues,
) {
	t.Helper()
	assertInstrumentOptionValuesEqual(t, got.Instrument, want.Instrument)
	assertAccountIDOptionValuesEqual(t, got.AccountID, want.AccountID)
	assertSideOptionValuesEqual(t, got.Side, want.Side)
}

func assertExecutionReportFinancialImpactUnset(
	t *testing.T,
	impact ExecutionReportFinancialImpact,
) {
	t.Helper()
	assertPnlOptionUnset(t, impact.Pnl())
	assertFeeOptionUnset(t, impact.Fee())
}

func assertExecutionReportFinancialImpactValuesEqual(
	t *testing.T,
	got ExecutionReportFinancialImpactValues,
	want ExecutionReportFinancialImpactValues,
) {
	t.Helper()
	assertPnlOptionValuesEqual(t, got.Pnl, want.Pnl)
	assertFeeOptionValuesEqual(t, got.Fee, want.Fee)
}

func assertExecutionReportFillUnset(t *testing.T, fill ExecutionReportFill) {
	t.Helper()
	assertExecutionReportTradeOptionUnset(t, fill.LastTrade())
	assertMonetaryAmountOptionUnset(t, fill.Fee())
	assertQuantityOptionUnset(t, fill.RemainingReservedQuantity())
	if fill.Lock() != nil {
		t.Fatal("fill.Lock() = non-nil, want nil")
	}
	assertOptionalBoolUnset(t, fill.IsFinal())
}

func assertExecutionReportFillValuesEqual(
	t *testing.T,
	got ExecutionReportFillValues,
	want ExecutionReportFillValues,
) {
	t.Helper()
	assertExecutionReportTradeOptionValuesEqual(t, got.LastTrade, want.LastTrade)
	assertMonetaryAmountOptionValuesEqual(t, got.Fee, want.Fee)
	assertQuantityOptionValuesEqual(t, got.RemainingReservedQuantity, want.RemainingReservedQuantity)
	if (got.Lock == nil) != (want.Lock == nil) {
		t.Fatalf("Lock presence mismatch: got nil=%v, want nil=%v", got.Lock == nil, want.Lock == nil)
	}
	if got.Lock != nil && want.Lock != nil {
		if gotLen, wantLen := lockBytesLen(t, got.Lock), lockBytesLen(t, want.Lock); gotLen != wantLen {
			t.Fatalf("Lock len mismatch: got %d, want %d", gotLen, wantLen)
		}
	}
	assertOptionalBoolValuesEqual(t, got.IsFinal, want.IsFinal)
}

func newFixtureLock(t *testing.T, price param.Price) []byte {
	t.Helper()
	handle := native.CreatePretradePreTradeLock()
	defer native.DestroyPretradePreTradeLock(handle)
	if err := native.PretradePreTradeLockPush(handle, native.DefaultPolicyGroupID, price.Handle()); err != nil {
		t.Fatalf("PretradePreTradeLockPush error = %v", err)
	}
	raw := native.PretradePreTradeLockToRaw(handle)
	value := native.CloneBytes(native.SharedBytesView(raw))
	native.DestroySharedBytes(raw)
	return value
}

// invalidFixtureLock returns bytes that cannot be decoded as a raw pre-trade
// lock: they are too short to hold even the lock's leading record count.
func invalidFixtureLock() []byte {
	return []byte{0xff, 0x00, 0x01}
}

func lockBytesLen(t *testing.T, value []byte) int {
	t.Helper()
	handle, err := native.CreatePretradePreTradeLockFromRaw(value)
	if err != nil {
		t.Fatalf("CreatePretradePreTradeLockFromRaw error = %v", err)
	}
	defer native.DestroyPretradePreTradeLock(handle)
	return native.PretradePreTradeLockLen(handle)
}

func assertExecutionReportPositionImpactUnset(
	t *testing.T,
	impact ExecutionReportPositionImpact,
) {
	t.Helper()
	assertPositionEffectOptionUnset(t, checkedRead(t, impact.PositionEffect))
	assertPositionSideOptionUnset(t, checkedRead(t, impact.PositionSide))
}

func assertExecutionReportPositionImpactValuesEqual(
	t *testing.T,
	got ExecutionReportPositionImpactValues,
	want ExecutionReportPositionImpactValues,
) {
	t.Helper()
	assertPositionEffectOptionValuesEqual(t, got.PositionEffect, want.PositionEffect)
	assertPositionSideOptionValuesEqual(t, got.PositionSide, want.PositionSide)
}

func assertExecutionReportTradeOptionEqual(
	t *testing.T,
	got optional.Option[ExecutionReportTrade],
	want ExecutionReportTrade,
) {
	t.Helper()
	assertExecutionReportTradeOptionValuesEqual(t, got, optional.Some(want))
}

func assertExecutionReportTradeOptionUnset(t *testing.T, got optional.Option[ExecutionReportTrade]) {
	t.Helper()
	assertExecutionReportTradeOptionValuesEqual(t, got, optional.None[ExecutionReportTrade]())
}

func assertExecutionReportTradeOptionValuesEqual(
	t *testing.T,
	got optional.Option[ExecutionReportTrade],
	want optional.Option[ExecutionReportTrade],
) {
	t.Helper()
	assertOptionBy(t, "ExecutionReportTrade", got, want, func(gotValue ExecutionReportTrade, wantValue ExecutionReportTrade) {
		assertPriceEqual(t, gotValue.Price(), wantValue.Price())
		assertQuantityEqual(t, gotValue.Quantity(), wantValue.Quantity())
	})
}

func assertPnlOptionEqual(t *testing.T, got optional.Option[param.Pnl], want param.Pnl) {
	t.Helper()
	assertPnlOptionValuesEqual(t, got, optional.Some(want))
}

func assertPnlOptionUnset(t *testing.T, got optional.Option[param.Pnl]) {
	t.Helper()
	assertPnlOptionValuesEqual(t, got, optional.None[param.Pnl]())
}

func assertPnlOptionValuesEqual(
	t *testing.T,
	got optional.Option[param.Pnl],
	want optional.Option[param.Pnl],
) {
	t.Helper()
	assertOptionBy(t, "Pnl", got, want, func(gotValue param.Pnl, wantValue param.Pnl) {
		if !gotValue.Equal(wantValue) {
			t.Fatalf("Pnl = %s, want %s", gotValue.String(), wantValue.String())
		}
	})
}

func assertFeeOptionEqual(t *testing.T, got optional.Option[param.Fee], want param.Fee) {
	t.Helper()
	assertFeeOptionValuesEqual(t, got, optional.Some(want))
}

func assertFeeOptionUnset(t *testing.T, got optional.Option[param.Fee]) {
	t.Helper()
	assertFeeOptionValuesEqual(t, got, optional.None[param.Fee]())
}

func assertFeeOptionValuesEqual(
	t *testing.T,
	got optional.Option[param.Fee],
	want optional.Option[param.Fee],
) {
	t.Helper()
	assertOptionBy(t, "Fee", got, want, func(gotValue param.Fee, wantValue param.Fee) {
		if !gotValue.Equal(wantValue) {
			t.Fatalf("Fee = %s, want %s", gotValue.String(), wantValue.String())
		}
	})
}

func assertMonetaryAmountOptionEqual(
	t *testing.T,
	got optional.Option[param.MonetaryAmount],
	want param.MonetaryAmount,
) {
	t.Helper()
	assertMonetaryAmountOptionValuesEqual(t, got, optional.Some(want))
}

func assertMonetaryAmountOptionUnset(t *testing.T, got optional.Option[param.MonetaryAmount]) {
	t.Helper()
	assertMonetaryAmountOptionValuesEqual(t, got, optional.None[param.MonetaryAmount]())
}

func assertMonetaryAmountOptionValuesEqual(
	t *testing.T,
	got optional.Option[param.MonetaryAmount],
	want optional.Option[param.MonetaryAmount],
) {
	t.Helper()
	assertOptionBy(
		t,
		"MonetaryAmount",
		got,
		want,
		func(gotValue param.MonetaryAmount, wantValue param.MonetaryAmount) {
			if !gotValue.Equal(wantValue) {
				t.Fatalf(
					"MonetaryAmount = {%s %s}, want {%s %s}",
					gotValue.Amount.String(),
					gotValue.Currency.String(),
					wantValue.Amount.String(),
					wantValue.Currency.String(),
				)
			}
		},
	)
}

func assertQuantityOptionEqual(
	t *testing.T,
	got optional.Option[param.Quantity],
	want param.Quantity,
) {
	t.Helper()
	assertQuantityOptionValuesEqual(t, got, optional.Some(want))
}

func assertQuantityOptionUnset(t *testing.T, got optional.Option[param.Quantity]) {
	t.Helper()
	assertQuantityOptionValuesEqual(t, got, optional.None[param.Quantity]())
}

func assertQuantityOptionValuesEqual(
	t *testing.T,
	got optional.Option[param.Quantity],
	want optional.Option[param.Quantity],
) {
	t.Helper()
	assertOptionBy(t, "Quantity", got, want, func(gotValue param.Quantity, wantValue param.Quantity) {
		if !gotValue.Equal(wantValue) {
			t.Fatalf("Quantity = %s, want %s", gotValue.String(), wantValue.String())
		}
	})
}

func assertPositionEffectOptionEqual(
	t *testing.T,
	got optional.Option[param.PositionEffect],
	want param.PositionEffect,
) {
	t.Helper()
	assertPositionEffectOptionValuesEqual(t, got, optional.Some(want))
}

func assertPositionEffectOptionUnset(t *testing.T, got optional.Option[param.PositionEffect]) {
	t.Helper()
	assertPositionEffectOptionValuesEqual(t, got, optional.None[param.PositionEffect]())
}

func assertPositionEffectOptionValuesEqual(
	t *testing.T,
	got optional.Option[param.PositionEffect],
	want optional.Option[param.PositionEffect],
) {
	t.Helper()
	assertOptionBy(t, "PositionEffect", got, want, func(gotValue param.PositionEffect, wantValue param.PositionEffect) {
		if gotValue != wantValue {
			t.Fatalf("PositionEffect = %v, want %v", gotValue, wantValue)
		}
	})
}

func assertPriceEqual(t *testing.T, got param.Price, want param.Price) {
	t.Helper()
	if !got.Equal(want) {
		t.Fatalf("Price = %s, want %s", got.String(), want.String())
	}
}

func assertQuantityEqual(t *testing.T, got param.Quantity, want param.Quantity) {
	t.Helper()
	if !got.Equal(want) {
		t.Fatalf("Quantity = %s, want %s", got.String(), want.String())
	}
}
