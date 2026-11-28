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

package openpit

import (
	"testing"
	"time"

	"go.openpit.dev/openpit/marketdata"
	"go.openpit.dev/openpit/model"
	"go.openpit.dev/openpit/param"
	"go.openpit.dev/openpit/pkg/optional"
	"go.openpit.dev/openpit/pretrade/policies"
	"go.openpit.dev/openpit/reject"
)

// noGroupInfo is a minimal AccountInfo whose reading account has no group.
type noGroupInfo struct{}

func (noGroupInfo) AccountGroup() optional.Option[param.AccountGroupID] {
	return optional.None[param.AccountGroupID]()
}

// Mirrors public Go examples from:
// - https://wiki.openpit.dev/Market-Data/
// - https://wiki.openpit.dev/Market-Data-TTL/
// - https://wiki.openpit.dev/Market-Data-Pricing/
// If this file changes, update every linked documentation snippet.

// Source: https://wiki.openpit.dev/Market-Data/ - Pushing and Reading Quotes
func TestExampleWikiMarketDataPushAndRead(_ *testing.T) {
	service, err := NewEngineBuilder().
		FullSync().
		MarketData(marketdata.InfiniteTTL()).
		Build()
	if err != nil {
		panic(err)
	}
	defer service.Close()

	aapl, _ := param.NewAsset("AAPL")
	usd, _ := param.NewAsset("USD")
	instrument := param.NewInstrument(aapl, usd)

	aaplID, err := service.Register(instrument)
	if err != nil {
		panic(err)
	}

	// Publish a full snapshot into the default ("everyone-else") bucket.
	mark, _ := param.NewPriceFromString("150")
	bid, _ := param.NewPriceFromString("149.5")
	ask, _ := param.NewPriceFromString("150.5")
	// Caller computes feed-observation-to-call age; the SDK cannot know it.
	quoteSourceAge := 20 * time.Millisecond
	if err := service.Push(
		aaplID,
		marketdata.NewQuote().WithMark(mark).WithBid(bid).WithAsk(ask),
		quoteSourceAge,
	); err != nil {
		panic(err)
	}

	// Read for an account with no group: the lookup falls through to the
	// default bucket. Pass any marketdata.AccountInfo; in policy code this is
	// usually the pretrade.Context. The test mirror uses a no-group stub.
	accountID := param.NewAccountIDFromUint64(1)
	result, err := service.GetOptional(
		aaplID,
		accountID,
		noGroupInfo{},
		marketdata.QuoteResolutionAccountThenGroupThenDefault,
	)
	if err != nil {
		panic(err)
	}
	quote, ok := result.Get()
	if !ok {
		panic("quote must be present")
	}
	gotMark, _ := quote.Mark().Get()
	if !gotMark.Equal(mark) {
		panic("unexpected mark")
	}
	gotBid, _ := quote.Bid().Get()
	if !gotBid.Equal(bid) {
		panic("unexpected bid")
	}

	// Resolve recovers the id from the instrument name.
	resolved, ok := service.Resolve(instrument)
	if !ok || resolved.String() != aaplID.String() {
		panic("unexpected resolve result")
	}
}

// Source: https://wiki.openpit.dev/Market-Data/ - Replace Quote Snapshots
func TestExampleWikiMarketDataReplacesObservations(_ *testing.T) {
	service, err := NewEngineBuilder().
		FullSync().
		MarketData(marketdata.InfiniteTTL()).
		Build()
	if err != nil {
		panic(err)
	}
	defer service.Close()

	aapl, _ := param.NewAsset("AAPL")
	usd, _ := param.NewAsset("USD")
	aaplID, err := service.Register(param.NewInstrument(aapl, usd))
	if err != nil {
		panic(err)
	}

	mark, _ := param.NewPriceFromString("100")
	bid, _ := param.NewPriceFromString("99")
	ask, _ := param.NewPriceFromString("101")
	if err := service.Push(
		aaplID,
		marketdata.NewQuote().WithMark(mark).WithBid(bid).WithAsk(ask),
		0,
	); err != nil {
		panic(err)
	}

	// A mark-only observation clears bid and ask.
	newMark, _ := param.NewPriceFromString("105")
	if err := service.Push(
		aaplID,
		marketdata.NewQuote().WithMark(newMark),
		0,
	); err != nil {
		panic(err)
	}

	accountID := param.NewAccountIDFromUint64(1)
	result, err := service.GetOptional(
		aaplID,
		accountID,
		noGroupInfo{},
		marketdata.QuoteResolutionAccountThenGroupThenDefault,
	)
	if err != nil {
		panic(err)
	}
	quote, ok := result.Get()
	if !ok {
		panic("quote must be present")
	}
	gotMark, _ := quote.Mark().Get()
	if !gotMark.Equal(newMark) {
		panic("unexpected mark after replacement")
	}
	if quote.Bid().IsSet() {
		panic("bid must be unset after replacement")
	}
	if quote.Ask().IsSet() {
		panic("ask must be unset after replacement")
	}
}

// Source: https://wiki.openpit.dev/Market-Data-TTL/ - Quote Freshness
func TestExampleWikiMarketDataFiniteTTLHidesStaleQuote(_ *testing.T) {
	service, err := NewEngineBuilder().
		FullSync().
		MarketData(marketdata.WithinTTL(50 * time.Millisecond)).
		Build()
	if err != nil {
		panic(err)
	}
	defer service.Close()

	aapl, _ := param.NewAsset("AAPL")
	usd, _ := param.NewAsset("USD")
	aaplID, err := service.Register(param.NewInstrument(aapl, usd))
	if err != nil {
		panic(err)
	}

	mark, _ := param.NewPriceFromString("200")
	if err := service.Push(
		aaplID,
		marketdata.NewQuote().WithMark(mark),
		0,
	); err != nil {
		panic(err)
	}

	accountID := param.NewAccountIDFromUint64(1)
	result, err := service.GetOptional(
		aaplID, accountID, noGroupInfo{},
		marketdata.QuoteResolutionAccountThenGroupThenDefault,
	)
	if err != nil {
		panic(err)
	}
	if !result.IsSet() {
		panic("quote must be present right after push")
	}

	// After the lifetime elapses the quote reads as absent.
	time.Sleep(80 * time.Millisecond)
	result, err = service.GetOptional(
		aaplID, accountID, noGroupInfo{},
		marketdata.QuoteResolutionAccountThenGroupThenDefault,
	)
	if err != nil {
		panic(err)
	}
	if result.IsSet() {
		panic("quote must be absent after TTL expires")
	}

	// A fresh push restores visibility.
	fresh, _ := param.NewPriceFromString("205")
	if err := service.Push(
		aaplID,
		marketdata.NewQuote().WithMark(fresh),
		0,
	); err != nil {
		panic(err)
	}
	result, err = service.GetOptional(
		aaplID, accountID, noGroupInfo{},
		marketdata.QuoteResolutionAccountThenGroupThenDefault,
	)
	if err != nil {
		panic(err)
	}
	quote, ok := result.Get()
	if !ok {
		panic("quote must be present after fresh push")
	}
	if got, _ := quote.Mark().Get(); !got.Equal(fresh) {
		panic("unexpected mark after fresh push")
	}
}

// Source: https://wiki.openpit.dev/Market-Data/ - Clearing a Quote
func TestExampleWikiMarketDataClearThenRecover(_ *testing.T) {
	service, err := NewEngineBuilder().
		FullSync().
		MarketData(marketdata.InfiniteTTL()).
		Build()
	if err != nil {
		panic(err)
	}
	defer service.Close()

	aapl, _ := param.NewAsset("AAPL")
	usd, _ := param.NewAsset("USD")
	aaplID, err := service.Register(param.NewInstrument(aapl, usd))
	if err != nil {
		panic(err)
	}

	mark, _ := param.NewPriceFromString("200")
	if err := service.Push(
		aaplID,
		marketdata.NewQuote().WithMark(mark),
		0,
	); err != nil {
		panic(err)
	}

	// Clear hides the quote but keeps the instrument registered.
	service.Clear(aaplID)
	accountID := param.NewAccountIDFromUint64(1)
	result, err := service.GetOptional(
		aaplID, accountID, noGroupInfo{},
		marketdata.QuoteResolutionAccountThenGroupThenDefault,
	)
	if err != nil {
		panic(err)
	}
	if result.IsSet() {
		panic("quote must be absent after clear")
	}

	// Pushing again restores a quote for the same id.
	recovered, _ := param.NewPriceFromString("210")
	if err := service.Push(
		aaplID,
		marketdata.NewQuote().WithMark(recovered),
		0,
	); err != nil {
		panic(err)
	}
	result, err = service.GetOptional(
		aaplID, accountID, noGroupInfo{},
		marketdata.QuoteResolutionAccountThenGroupThenDefault,
	)
	if err != nil {
		panic(err)
	}
	quote, ok := result.Get()
	if !ok {
		panic("quote must be present after recovery push")
	}
	if got, _ := quote.Mark().Get(); !got.Equal(recovered) {
		panic("unexpected mark after recovery push")
	}
}

// Source: https://wiki.openpit.dev/Market-Data-Pricing/
// - Pricing Market Orders
func TestExampleWikiMarketDataMarketOrdersBookTopOverride(t *testing.T) {
	eb := NewEngineBuilder().FullSync()

	// A shared market-data service feeds the policy's market-order pricing.
	marketData, err := eb.MarketData(marketdata.InfiniteTTL()).Build()
	if err != nil {
		panic(err)
	}
	defer marketData.Close()

	aapl, _ := param.NewAsset("AAPL")
	usd, _ := param.NewAsset("USD")
	instrument := param.NewInstrument(aapl, usd)

	aaplID, err := marketData.Register(instrument)
	if err != nil {
		panic(err)
	}
	mark, _ := param.NewPriceFromString("200")
	bid, _ := param.NewPriceFromString("199.5")
	ask, _ := param.NewPriceFromString("200.5")
	if err := marketData.Push(
		aaplID,
		marketdata.NewQuote().WithMark(mark).WithBid(bid).WithAsk(ask),
		0,
	); err != nil {
		panic(err)
	}

	// Price from the top of book; AAPL overrides the global 100 bps slippage to
	// zero, so a buy is priced exactly at the ask. An instrument-level override
	// leaves the account and group ids unset.
	engine, err := eb.
		Builtin(
			policies.BuildSpotFunds().
				WithMarketOrders(marketData, 100).
				PricingSource(policies.SpotFundsPricingSourceBookTop).
				Overrides(
					policies.SpotFundsOverrideEntry{
						Target: policies.SpotFundsOverrideTargetInstrument{
							Instrument: aaplID,
						},
						Override: policies.SpotFundsOverride{
							SlippageBps: optional.Some(uint16(0)),
						},
					},
				),
		).
		Build()
	if err != nil {
		panic(err)
	}
	defer engine.Stop()

	accountID := param.NewAccountIDFromUint64(99224416)
	total, _ := param.NewPositionSizeFromString("1000")
	seed, err := model.NewAccountAdjustmentFromValues(model.AccountAdjustmentValues{
		BalanceOperation: optional.Some(
			model.NewAccountAdjustmentBalanceOperationFromValues(
				model.AccountAdjustmentBalanceOperationValues{Asset: optional.Some(usd)},
			),
		),
		Amount: optional.Some(
			model.NewAccountAdjustmentAmountFromValues(model.AccountAdjustmentAmountValues{
				Balance: optional.Some(param.NewAbsoluteAdjustmentAmount(total)),
			}),
		),
	})
	if err != nil {
		panic(err)
	}
	seedResult, err := engine.ApplyAccountAdjustment(
		accountID, []model.AccountAdjustment{seed},
	)
	if err != nil {
		panic(err)
	}
	if seedResult.BatchError.IsSet() {
		panic("unexpected adjustment reject")
	}

	buy := func() model.Order {
		order := model.NewOrder()
		op := order.EnsureOperationView()
		op.SetInstrument(instrument)
		op.SetAccountID(accountID)
		op.SetSide(param.SideBuy)
		qty, _ := param.NewQuantityFromString("1")
		op.SetTradeAmount(param.NewQuantityTradeAmount(qty))
		return order
	}

	// Market buy (no price): priced at the ask 200.5, which the balance covers.
	reservation, execRejects, err := engine.ExecutePreTrade(buy())
	if err != nil {
		panic(err)
	}
	if execRejects != nil {
		panic("unexpected rejects on first market buy")
	}
	reservation.CommitAndClose()

	// Replace with a mark-only quote: bid and ask are gone, so BookTop can no
	// longer price a buy and the next market order is rejected.
	replaced, _ := param.NewPriceFromString("215")
	if err := marketData.Push(
		aaplID,
		marketdata.NewQuote().WithMark(replaced),
		0,
	); err != nil {
		panic(err)
	}
	unexpected, execRejects, err := engine.ExecutePreTrade(buy())
	if err != nil {
		panic(err)
	}
	if unexpected != nil {
		unexpected.Close()
	}
	if len(execRejects) == 0 ||
		execRejects[0].Code != reject.CodeMarkPriceUnavailable {
		panic("expected MarkPriceUnavailable reject")
	}

	// Harness: with the book top restored, the market buy must lock the ask.
	if err := marketData.Push(
		aaplID,
		marketdata.NewQuote().WithMark(mark).WithBid(bid).WithAsk(ask),
		0,
	); err != nil {
		t.Fatal(err)
	}
	priced, execRejects, err := engine.ExecutePreTrade(buy())
	if err != nil {
		t.Fatal(err)
	}
	if execRejects != nil {
		t.Fatalf("unexpected rejects on the repriced market buy: %v", execRejects)
	}
	defer priced.Close()
	lock, err := priced.Lock()
	if err != nil {
		t.Fatal(err)
	}
	prices, err := lock.Prices()
	if err != nil {
		t.Fatal(err)
	}
	if len(prices) != 1 || !prices[0].Equal(ask) {
		t.Fatalf("lock prices = %v, want [%v]", prices, ask)
	}
	priced.Rollback()
}

// Source: https://wiki.openpit.dev/Market-Data/ - Targeted Fan-Out: push for
func TestExampleWikiMarketDataPushForFanOut(t *testing.T) {
	service, err := NewEngineBuilder().
		FullSync().
		MarketData(marketdata.InfiniteTTL()).
		Build()
	if err != nil {
		t.Fatalf("marketdata Build() error = %v", err)
	}
	defer service.Close()

	aapl, _ := param.NewAsset("AAPL")
	usd, _ := param.NewAsset("USD")
	aaplID, err := service.Register(param.NewInstrument(aapl, usd))
	if err != nil {
		t.Fatalf("Register() error = %v", err)
	}
	mark, _ := param.NewPriceFromString("150")

	groupID, _ := param.NewAccountGroupIDFromUint32(7)

	// Fan out to two accounts and one group simultaneously.
	if err := service.PushFor(
		aaplID,
		marketdata.NewQuote().WithMark(mark),
		0,
		[]param.AccountID{
			param.NewAccountIDFromUint64(10),
			param.NewAccountIDFromUint64(11),
		},
		[]param.AccountGroupID{groupID},
	); err != nil {
		panic(err)
	}

	// Read back for account 10 under AccountOnly - hits the per-account bucket.
	result, err := service.GetOptional(
		aaplID,
		param.NewAccountIDFromUint64(10),
		noGroupInfo{},
		marketdata.QuoteResolutionAccountOnly,
	)
	if err != nil {
		panic(err)
	}
	quote, ok := result.Get()
	if !ok {
		panic("quote must be present for account 10")
	}
	gotMark, _ := quote.Mark().Get()
	if !gotMark.Equal(mark) {
		panic("unexpected mark for account 10")
	}
}
