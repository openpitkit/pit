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
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"log"
	"sync"
	"testing"
	"time"

	"go.openpit.dev/openpit/accountadjustment"
	"go.openpit.dev/openpit/asyncengine"
	"go.openpit.dev/openpit/marketdata"
	"go.openpit.dev/openpit/model"
	"go.openpit.dev/openpit/param"
	"go.openpit.dev/openpit/pkg/optional"
	"go.openpit.dev/openpit/pretrade"
	"go.openpit.dev/openpit/pretrade/policies"
	"go.openpit.dev/openpit/reject"
	"go.openpit.dev/openpit/tx"
)

// Mirrors public Go examples from:
// - https://wiki.openpit.dev/Account-Adjustments/
// - https://wiki.openpit.dev/Account-Blocking/
// - https://wiki.openpit.dev/Account-Groups/
// - https://wiki.openpit.dev/Async-Engine/
// - https://wiki.openpit.dev/Balance-Reconciliation/
// - https://wiki.openpit.dev/Domain-Types/
// - https://wiki.openpit.dev/Dynamic-Policy-Reconfiguration/
// - https://wiki.openpit.dev/Getting-Started/
// - https://wiki.openpit.dev/Non-Mutating-Dry-Run/
// - https://wiki.openpit.dev/Policies/
// - https://wiki.openpit.dev/Policy-API/
// - https://wiki.openpit.dev/Pre-trade-Pipeline/
// - https://wiki.openpit.dev/Pre-Trade-Lock/
// - https://wiki.openpit.dev/Review-Mode/
// - https://wiki.openpit.dev/Review-Rules/
// - https://wiki.openpit.dev/Spot-Funds/
// If this file changes, update every linked documentation snippet.

// Source: https://wiki.openpit.dev/Review-Mode/#go
// Keep this example in sync with the matching wiki example.
type ApprovalPolicy struct{}

func (*ApprovalPolicy) Close() {}

func (*ApprovalPolicy) Name() string { return "ApprovalPolicy" }

func (*ApprovalPolicy) PolicyGroupID() model.PolicyGroupID {
	return model.DefaultPolicyGroupID
}

func (*ApprovalPolicy) CheckPreTradeStart(pretrade.Context, model.Order) []reject.Reject {
	return nil
}

func (p *ApprovalPolicy) PerformPreTradeCheck(
	_ pretrade.Context,
	_ model.Order,
	_ tx.Mutations,
	_ pretrade.Result,
) []reject.Reject {
	return reject.NewSingleItemList(
		reject.CodeComplianceRestriction,
		p.Name(),
		"approval required",
		"obtain a human decision before sending",
		reject.ScopeOrder,
	)
}

func (*ApprovalPolicy) ApplyExecutionReport(
	pretrade.PostTradeContext,
	model.ExecutionReport,
	pretrade.PostTradeAdjustments,
	pretrade.PostTradePnls,
) []reject.AccountBlock {
	return nil
}

func (*ApprovalPolicy) ApplyAccountAdjustment(
	accountadjustment.Context,
	param.AccountID,
	model.AccountAdjustment,
	tx.Mutations,
	pretrade.AccountOutcomes,
) (pretrade.PolicyAccountAdjustmentResult, []reject.Reject) {
	return pretrade.PolicyAccountAdjustmentResult{}, nil
}

func runReviewExample() error {
	policy := &ApprovalPolicy{}
	engine, err := NewEngineBuilder().FullSync().
		PreTrade(
			policy,
			InstanceName("approval"),
			InstanceMode(reject.RuleModeReviewWithoutHold),
		).
		Build()
	if err != nil {
		return err
	}
	defer engine.Stop()

	aapl, err := param.NewAsset("AAPL")
	if err != nil {
		return err
	}
	usd, err := param.NewAsset("USD")
	if err != nil {
		return err
	}
	quantity, err := param.NewQuantityFromString("10")
	if err != nil {
		return err
	}
	price, err := param.NewPriceFromString("25")
	if err != nil {
		return err
	}
	order := model.NewOrder()
	operation := order.EnsureOperationView()
	operation.SetInstrument(param.NewInstrument(aapl, usd))
	operation.SetAccountID(param.NewAccountIDFromUint64(99224416))
	operation.SetSide(param.SideBuy)
	operation.SetTradeAmount(param.NewQuantityTradeAmount(quantity))
	operation.SetPrice(price)

	sent := 0
	run := func(order model.Order) ([]reject.Reject, error) {
		reservation, rejects, err := engine.ExecutePreTrade(order)
		if err != nil {
			return nil, err
		}
		if len(rejects) != 0 {
			return nil, fmt.Errorf("order rejected: %v", rejects)
		}
		defer reservation.Close()
		reviews, err := reservation.Reviews()
		if err != nil {
			return nil, err
		}
		if len(reviews) != 0 {
			reservation.CommitAndClose()
			return reviews, nil
		}

		// Stand-in for a successful venue send.
		sent++
		reservation.CommitAndClose()
		return nil, nil
	}

	reviews, err := run(order)
	if err != nil {
		return err
	}
	if len(reviews) != 1 || reviews[0].Mode != reject.RuleModeReviewWithoutHold {
		return fmt.Errorf("expected one review mark without hold, got %v", reviews)
	}
	if sent != 0 {
		return fmt.Errorf("expected an unsent order")
	}

	// A human approved the same order.
	review := order.EnsureReviewView()
	review.SetConfirmed(true)
	reviews, err = run(order)
	if err != nil {
		return err
	}
	if len(reviews) != 0 || sent != 1 {
		return fmt.Errorf("expected the confirmed order to pass and be sent once")
	}
	return nil
}

func TestExampleWikiReviewMode(t *testing.T) {
	if err := runReviewExample(); err != nil {
		t.Fatal(err)
	}
}

// Source: https://wiki.openpit.dev/Review-Rules/#go
// Keep this example in sync with the matching wiki example.
func TestExampleWikiReviewRules(t *testing.T) {
	group, err := param.NewAccountGroupIDFromUint32(7)
	if err != nil {
		t.Fatal(err)
	}
	newClient := param.NewAccountIDFromUint64(1001)
	restricted := param.NewAccountIDFromUint64(1002)
	usd, err := param.NewAsset("USD")
	if err != nil {
		t.Fatal(err)
	}
	newInstrument := func(base string) param.Instrument {
		t.Helper()
		asset, err := param.NewAsset(base)
		if err != nil {
			t.Fatal(err)
		}
		return param.NewInstrument(asset, usd)
	}
	aapl := newInstrument("AAPL")
	msft := newInstrument("MSFT")
	tsla := newInstrument("TSLA")

	engine, err := NewEngineBuilder().NoSync().
		Builtin(
			policies.BuildReviewRule().AccountGroupRules(policies.ReviewRuleAccountGroupRule{
				AccountGroupID: group,
				Instruments:    policies.ReviewRuleAllInstruments(),
			}),
			InstanceName("new-clients-review"),
			InstanceMode(reject.RuleModeReviewWithHold),
		).
		Builtin(
			policies.BuildReviewRule().AccountRules(policies.ReviewRuleAccountRule{
				AccountID:   restricted,
				Instruments: policies.ReviewRuleExactInstruments(msft),
			}),
			InstanceName("restricted-instruments"),
			InstanceMode(reject.RuleModeReject),
		).
		Build()
	if err != nil {
		t.Fatal(err)
	}
	defer engine.Stop()
	if err := engine.Accounts().RegisterGroup([]param.AccountID{newClient}, group); err != nil {
		t.Fatal(err)
	}

	run := func(account param.AccountID, instrument param.Instrument) ([]reject.Reject, []reject.Reject) {
		t.Helper()
		order := model.NewOrder()
		op := order.EnsureOperationView()
		op.SetAccountID(account)
		op.SetInstrument(instrument)
		op.SetSide(param.SideBuy)
		quantity, err := param.NewQuantityFromString("10")
		if err != nil {
			t.Fatal(err)
		}
		op.SetTradeAmount(param.NewQuantityTradeAmount(quantity))
		price, err := param.NewPriceFromString("25")
		if err != nil {
			t.Fatal(err)
		}
		op.SetPrice(price)
		report, err := engine.ExecutePreTradeDryRun(order)
		if err != nil {
			t.Fatal(err)
		}
		defer report.Close()
		rejects, err := report.Rejects()
		if err != nil {
			t.Fatal(err)
		}
		reviews, err := report.Reviews()
		if err != nil {
			t.Fatal(err)
		}
		return rejects, reviews
	}
	rejects, reviews := run(newClient, aapl)
	if len(rejects) != 0 || len(reviews) != 1 || reviews[0].Mode != reject.RuleModeReviewWithHold {
		t.Fatalf("new client: rejects = %v, reviews = %v", rejects, reviews)
	}
	checkRejected := func(account param.AccountID, instrument param.Instrument) {
		t.Helper()
		rejects, reviews := run(account, instrument)
		if len(rejects) != 1 || rejects[0].Code != reject.CodeComplianceRestriction || len(reviews) != 0 {
			t.Fatalf("restricted order: rejects = %v, reviews = %v", rejects, reviews)
		}
	}
	checkRejected(restricted, msft)
	if rejects, reviews := run(restricted, aapl); len(rejects) != 0 || len(reviews) != 0 {
		t.Fatalf("unrestricted order: rejects = %v, reviews = %v", rejects, reviews)
	}

	if err := engine.Configure().ReviewRule("restricted-instruments",
		optional.Some(&policies.ReviewRuleGlobalRule{Instruments: policies.ReviewRuleExactInstruments(tsla)}),
		nil, nil); err != nil {
		t.Fatal(err)
	}
	checkRejected(param.NewAccountIDFromUint64(1003), tsla)
	checkRejected(restricted, msft)
}

// --- Policy-API: Custom Order and Execution Report Models ---

type StrategyOrder struct {
	model.Order
	StrategyTag string
}

type StrategyReport struct {
	model.ExecutionReport
	VenueExecID string
}

type StrategyTagPolicy struct{}

func (*StrategyTagPolicy) Close() {}

func (*StrategyTagPolicy) Name() string { return "StrategyTagPolicy" }

func (*StrategyTagPolicy) PolicyGroupID() model.PolicyGroupID {
	return model.DefaultPolicyGroupID
}

func (p *StrategyTagPolicy) CheckPreTradeStart(
	_ pretrade.Context,
	order StrategyOrder,
) []reject.Reject {
	if order.StrategyTag == "blocked" {
		return reject.NewSingleItemList(
			reject.CodeComplianceRestriction,
			p.Name(),
			"strategy blocked",
			fmt.Sprintf("strategy tag %q is not allowed", order.StrategyTag),
			reject.ScopeOrder,
		)
	}
	return nil
}

func (*StrategyTagPolicy) PerformPreTradeCheck(
	pretrade.Context,
	StrategyOrder,
	tx.Mutations,
	pretrade.Result,
) []reject.Reject {
	return nil
}

func (*StrategyTagPolicy) ApplyExecutionReport(
	pretrade.PostTradeContext,
	StrategyReport,
	pretrade.PostTradeAdjustments,
	pretrade.PostTradePnls,
) []reject.AccountBlock {
	return nil
}

func (*StrategyTagPolicy) ApplyAccountAdjustment(
	accountadjustment.Context,
	param.AccountID,
	model.AccountAdjustment,
	tx.Mutations,
	pretrade.AccountOutcomes,
) (pretrade.PolicyAccountAdjustmentResult, []reject.Reject) {
	return pretrade.PolicyAccountAdjustmentResult{}, nil
}

// Source: https://wiki.openpit.dev/Policy-API/
// - Block an Account from an Adjustment Callback.
type BlockOnAdjustmentPolicy struct{}

func (*BlockOnAdjustmentPolicy) Close() {}

func (*BlockOnAdjustmentPolicy) Name() string {
	return "BlockOnAdjustmentPolicy"
}

func (*BlockOnAdjustmentPolicy) PolicyGroupID() model.PolicyGroupID {
	return model.DefaultPolicyGroupID
}

func (*BlockOnAdjustmentPolicy) CheckPreTradeStart(
	pretrade.Context,
	model.Order,
) []reject.Reject {
	return nil
}

func (*BlockOnAdjustmentPolicy) PerformPreTradeCheck(
	pretrade.Context,
	model.Order,
	tx.Mutations,
	pretrade.Result,
) []reject.Reject {
	return nil
}

func (*BlockOnAdjustmentPolicy) ApplyExecutionReport(
	pretrade.PostTradeContext,
	model.ExecutionReport,
	pretrade.PostTradeAdjustments,
	pretrade.PostTradePnls,
) []reject.AccountBlock {
	return nil
}

func (p *BlockOnAdjustmentPolicy) ApplyAccountAdjustment(
	_ accountadjustment.Context,
	_ param.AccountID,
	_ model.AccountAdjustment,
	_ tx.Mutations,
	_ pretrade.AccountOutcomes,
) (pretrade.PolicyAccountAdjustmentResult, []reject.Reject) {
	return pretrade.PolicyAccountAdjustmentResult{
		AccountBlocks: []reject.AccountBlock{reject.NewAccountBlock(
			reject.CodeAccountBlocked,
			p.Name(),
			"blocked by account-adjustment policy",
			"custom policy reported an account block from a callback",
		)},
	}, nil
}

// --- Shared helpers ---

// Source: https://wiki.openpit.dev/Domain-Types/ - Create Validated Values.
// Keep this example synced with the wiki snippet when constructor behavior
// changes.
func TestExampleWikiDomainTypesCreateValidatedValues(t *testing.T) {
	asset, err := param.NewAsset("AAPL")
	if err != nil {
		t.Fatalf("NewAsset(AAPL) error = %v", err)
	}
	quantity, err := param.NewQuantityFromString("10.5")
	if err != nil {
		t.Fatalf("NewQuantityFromString(10.5) error = %v", err)
	}
	price, err := param.NewPriceFromString("185")
	if err != nil {
		t.Fatalf("NewPriceFromString(185) error = %v", err)
	}
	pnl, err := param.NewPnlFromString("-12.5")
	if err != nil {
		t.Fatalf("NewPnlFromString(-12.5) error = %v", err)
	}

	if got := asset.String(); got != "AAPL" {
		t.Fatalf("asset.String() = %q, want %q", got, "AAPL")
	}
	if got := quantity.String(); got != "10.5" {
		t.Fatalf("quantity.String() = %q, want %q", got, "10.5")
	}
	if got := price.String(); got != "185" {
		t.Fatalf("price.String() = %q, want %q", got, "185")
	}
	if got := pnl.String(); got != "-12.5" {
		t.Fatalf("pnl.String() = %q, want %q", got, "-12.5")
	}
}

// Source: https://wiki.openpit.dev/Domain-Types/ - Create Validated Values.
// Keep this example synced with wiki snippets when constructor behavior
// changes.
func TestExampleWikiDomainTypesAssetValidationError(t *testing.T) {
	_, err := param.NewAsset("  ")
	if err == nil {
		t.Fatal("NewAsset(empty) error = nil, want ErrAssetEmpty")
	}
	if !errors.Is(err, param.ErrAssetEmpty) {
		t.Fatalf("NewAsset(empty) error = %v, want %v", err, param.ErrAssetEmpty)
	}
}

// Source: https://wiki.openpit.dev/Domain-Types/ - Account Identifiers.
// Keep this example synced with wiki snippets when constructor behavior
// changes.
func TestExampleWikiDomainTypesAccountIDValidationError(t *testing.T) {
	_, err := param.NewAccountIDFromString("  ")
	if err == nil {
		t.Fatal("NewAccountIDFromString(empty) error = nil, want ErrAccountIDEmpty")
	}
	if !errors.Is(err, param.ErrAccountIDEmpty) {
		t.Fatalf("NewAccountIDFromString(empty) error = %v, want %v", err, param.ErrAccountIDEmpty)
	}
}

func wikiExampleOrder(t *testing.T, quantity, price string) model.Order {
	t.Helper()

	order := model.NewOrder()
	op := order.EnsureOperationView()
	aapl, err := param.NewAsset("AAPL")
	if err != nil {
		t.Fatalf("NewAsset(AAPL) error = %v", err)
	}
	usd, err := param.NewAsset("USD")
	if err != nil {
		t.Fatalf("NewAsset(USD) error = %v", err)
	}
	op.SetInstrument(param.NewInstrument(aapl, usd))
	op.SetAccountID(param.NewAccountIDFromUint64(99224416))
	op.SetSide(param.SideBuy)

	qty, err := param.NewQuantityFromString(quantity)
	if err != nil {
		t.Fatalf("NewQuantityFromString(%q) error = %v", quantity, err)
	}
	p, err := param.NewPriceFromString(price)
	if err != nil {
		t.Fatalf("NewPriceFromString(%q) error = %v", price, err)
	}
	op.SetTradeAmount(param.NewQuantityTradeAmount(qty))
	op.SetPrice(p)
	return order
}

func wikiExampleReport(t *testing.T, pnlStr, feeStr string) model.ExecutionReport {
	t.Helper()

	report := model.NewExecutionReport()
	op := model.NewExecutionReportOperation()
	aapl, err := param.NewAsset("AAPL")
	if err != nil {
		t.Fatalf("NewAsset(AAPL) error = %v", err)
	}
	usd, err := param.NewAsset("USD")
	if err != nil {
		t.Fatalf("NewAsset(USD) error = %v", err)
	}
	op.SetInstrument(param.NewInstrument(aapl, usd))
	op.SetAccountID(param.NewAccountIDFromUint64(99224416))
	op.SetSide(param.SideBuy)
	report.SetOperation(op)

	pnl, err := param.NewPnlFromString(pnlStr)
	if err != nil {
		t.Fatalf("NewPnlFromString(%q) error = %v", pnlStr, err)
	}
	fee, err := param.NewFeeFromString(feeStr)
	if err != nil {
		t.Fatalf("NewFeeFromString(%q) error = %v", feeStr, err)
	}
	impact := model.NewExecutionReportFinancialImpact()
	impact.SetPnl(pnl)
	impact.SetFee(fee)
	report.SetFinancialImpact(impact)
	return report
}

func wikiExampleEngine(t *testing.T) *Engine {
	t.Helper()

	engine, err := NewEngineBuilder().
		FullSync().
		Builtin(policies.BuildOrderValidation()).
		Build()
	if err != nil {
		t.Fatalf("Build() error = %v", err)
	}
	t.Cleanup(engine.Stop)
	return engine
}

func persistHistoricalOrderMetadata(_ model.Order) error {
	return nil
}

// --- Policy-API: Custom Main-Stage Policy ---

type NotionalCapPolicy struct {
	MaxAbsNotional param.Volume
}

func (*NotionalCapPolicy) Close() {}

func (*NotionalCapPolicy) Name() string { return "NotionalCapPolicy" }

func (*NotionalCapPolicy) PolicyGroupID() model.PolicyGroupID { return model.DefaultPolicyGroupID }

func (*NotionalCapPolicy) CheckPreTradeStart(pretrade.Context, model.Order) []reject.Reject {
	return nil
}

func (p *NotionalCapPolicy) PerformPreTradeCheck(
	_ pretrade.Context,
	order model.Order,
	_ tx.Mutations,
	_ pretrade.Result,
) []reject.Reject {
	operation, ok := order.Operation().Get()
	if !ok {
		return reject.NewSingleItemList(
			reject.CodeMissingRequiredField,
			p.Name(),
			"required order field missing",
			"operation is not set",
			reject.ScopeOrder,
		)
	}

	tradeAmount, ok := operation.TradeAmount().Get()
	if !ok {
		return reject.NewSingleItemList(
			reject.CodeMissingRequiredField,
			p.Name(),
			"required order field missing",
			"trade_amount is not set",
			reject.ScopeOrder,
		)
	}

	var requestedNotional param.Volume
	if tradeAmount.IsVolume() {
		requestedNotional = tradeAmount.MustVolume()
	} else {
		price, ok := operation.Price().Get()
		if !ok {
			return reject.NewSingleItemList(
				reject.CodeOrderValueCalculationFailed,
				p.Name(),
				"order value calculation failed",
				"price not provided for evaluating notional",
				reject.ScopeOrder,
			)
		}
		notional, err := price.CalculateVolume(tradeAmount.MustQuantity())
		if err != nil {
			return reject.NewSingleItemList(
				reject.CodeOrderValueCalculationFailed,
				p.Name(),
				"order value calculation failed",
				"price and quantity could not be used to evaluate notional",
				reject.ScopeOrder,
			)
		}
		requestedNotional = notional
	}

	if requestedNotional.Compare(p.MaxAbsNotional) > 0 {
		return reject.NewSingleItemList(
			reject.CodeRiskLimitExceeded,
			p.Name(),
			"strategy cap exceeded",
			fmt.Sprintf(
				"requested notional %v, max allowed: %v",
				requestedNotional, p.MaxAbsNotional,
			),
			reject.ScopeOrder,
		)
	}

	return nil
}

func (*NotionalCapPolicy) ApplyExecutionReport(
	pretrade.PostTradeContext,
	model.ExecutionReport,
	pretrade.PostTradeAdjustments,
	pretrade.PostTradePnls,
) []reject.AccountBlock {
	return nil
}

func (*NotionalCapPolicy) ApplyAccountAdjustment(
	accountadjustment.Context,
	param.AccountID,
	model.AccountAdjustment,
	tx.Mutations,
	pretrade.AccountOutcomes,
) (pretrade.PolicyAccountAdjustmentResult, []reject.Reject) {
	return pretrade.PolicyAccountAdjustmentResult{}, nil
}

// --- Policy-API: Rollback Safety Pattern ---

type ReserveThenValidatePolicy struct {
	reserved param.Volume
	limit    param.Volume
}

func (*ReserveThenValidatePolicy) Close() {}

func (*ReserveThenValidatePolicy) Name() string { return "ReserveThenValidatePolicy" }

func (*ReserveThenValidatePolicy) PolicyGroupID() model.PolicyGroupID {
	return model.DefaultPolicyGroupID
}

func (*ReserveThenValidatePolicy) CheckPreTradeStart(pretrade.Context, model.Order) []reject.Reject {
	return nil
}

func (p *ReserveThenValidatePolicy) PerformPreTradeCheck(
	_ pretrade.Context,
	_ model.Order,
	mutations tx.Mutations,
	_ pretrade.Result,
) []reject.Reject {
	prevReserved := p.reserved
	nextReserved, _ := param.NewVolumeFromString("100")
	p.reserved = nextReserved

	_ = mutations.Push(
		func() {
			// Commit is empty: state was applied eagerly.
		},
		func() {
			p.reserved = prevReserved
		},
	)

	if p.reserved.Compare(p.limit) > 0 {
		return reject.NewSingleItemList(
			reject.CodeRiskLimitExceeded,
			p.Name(),
			"temporary reservation exceeds limit",
			fmt.Sprintf("reserved %v, limit: %v", nextReserved, p.limit),
			reject.ScopeOrder,
		)
	}

	return nil
}

func (*ReserveThenValidatePolicy) ApplyExecutionReport(
	pretrade.PostTradeContext,
	model.ExecutionReport,
	pretrade.PostTradeAdjustments,
	pretrade.PostTradePnls,
) []reject.AccountBlock {
	return nil
}

func (*ReserveThenValidatePolicy) ApplyAccountAdjustment(
	accountadjustment.Context,
	param.AccountID,
	model.AccountAdjustment,
	tx.Mutations,
	pretrade.AccountOutcomes,
) (pretrade.PolicyAccountAdjustmentResult, []reject.Reject) {
	return pretrade.PolicyAccountAdjustmentResult{}, nil
}

// --- Tests ---

// Source: https://wiki.openpit.dev/Pre-trade-Pipeline/
// - Handle a Start-Stage Reject
func TestExampleWikiPipelineStartStageReject(t *testing.T) {
	engine := wikiExampleEngine(t)
	order := wikiExampleOrder(t, "100", "185")

	request, rejects, err := engine.StartPreTrade(order)
	if err != nil {
		t.Fatalf("StartPreTrade() error = %v", err)
	}
	if rejects != nil {
		for _, r := range rejects {
			t.Logf(
				"rejected by %s [%d]: %s (%s)",
				r.Policy, r.Code, r.Reason, r.Details,
			)
		}
	} else {
		defer request.Close()
	}
}

// Source: https://wiki.openpit.dev/Pre-trade-Pipeline/
// - Execute the Main Stage and Finalize the Reservation
func TestExampleWikiPipelineMainStageFinalize(t *testing.T) {
	engine := wikiExampleEngine(t)
	order := wikiExampleOrder(t, "100", "185")

	request, rejects, err := engine.StartPreTrade(order)
	if err != nil {
		t.Fatalf("StartPreTrade() error = %v", err)
	}
	if rejects != nil {
		t.Fatalf("StartPreTrade() unexpected rejects: %v", rejects)
	}
	defer request.Close()

	reservation, rejects, err := request.Execute()
	if err != nil {
		t.Fatalf("Execute() error = %v", err)
	}
	if rejects != nil {
		for _, r := range rejects {
			t.Logf(
				"rejected by %s [%d]: %s (%s)",
				r.Policy, r.Code, r.Reason, r.Details,
			)
		}
		return
	}
	defer reservation.Close()
	reservation.Commit()
}

// Source: https://wiki.openpit.dev/Pre-trade-Pipeline/
// - Shortcut for Start + Main Stages
// Source: https://wiki.openpit.dev/Getting-Started/
// - Shortcut for Start + Main Stages
func TestExampleWikiPipelineShortcutStartAndMain(t *testing.T) {
	engine := wikiExampleEngine(t)
	order := wikiExampleOrder(t, "100", "185")

	reservation, rejects, err := engine.ExecutePreTrade(order)
	if err != nil {
		t.Fatalf("ExecutePreTrade() error = %v", err)
	}
	if rejects != nil {
		for _, r := range rejects {
			t.Logf(
				"rejected by %s [%d]: %s (%s)",
				r.Policy, r.Code, r.Reason, r.Details,
			)
		}
		return
	}
	defer reservation.Close()
	reservation.Commit()
}

// Source: https://wiki.openpit.dev/Pre-trade-Pipeline/
// - Apply a Historical Order with Drop Copy
func TestExampleWikiPipelineApplyDropCopy(t *testing.T) {
	applied := false
	defer func() {
		if !applied {
			t.Fatal("drop copy example did not apply the order")
		}
	}()

	engine := wikiExampleEngine(t)
	order := wikiExampleOrder(t, "100", "185")

	operation, rejects, err := engine.ApplyDropCopy(order)
	if err != nil {
		panic(err)
	}
	if rejects != nil {
		for _, r := range rejects {
			fmt.Printf(
				"could not apply historical order: %s [%d]: %s\n",
				r.Policy,
				r.Code,
				r.Reason,
			)
		}
		return
	}
	defer operation.Close()

	blocked, err := operation.IsAccountBlocked()
	if err != nil {
		panic(err)
	}
	fmt.Printf("applied; account blocked: %t\n", blocked)

	if err := persistHistoricalOrderMetadata(order); err != nil {
		operation.Rollback()
		panic(err)
	}
	operation.Commit()
	applied = true
}

// Source: https://wiki.openpit.dev/Pre-trade-Pipeline/
// - Apply Post-Trade Feedback
func TestExampleWikiPipelineApplyPostTrade(t *testing.T) {
	engine := wikiExampleEngine(t)
	report := wikiExampleReport(t, "-50", "3.4")

	result, err := engine.ApplyExecutionReport(report)
	if err != nil {
		t.Fatalf("ApplyExecutionReport() error = %v", err)
	}
	for _, outcome := range result.AccountPnls {
		fmt.Printf("account P&L outcome for %v\n", outcome.AccountID)
	}
	for _, outcome := range result.AccountAdjustments {
		fmt.Printf("account adjustment from group %d\n", outcome.PolicyGroupID)
	}
	if len(result.AccountBlocks) > 0 {
		t.Fatalf("AccountBlocks = %v, want none", result.AccountBlocks)
	}
}

// Source: https://wiki.openpit.dev/Policy-API/
// - Example: Custom Main-Stage Policy
func TestExampleWikiPolicyNotionalCap(t *testing.T) {
	maxNotional, err := param.NewVolumeFromString("1000")
	if err != nil {
		t.Fatalf("NewVolumeFromString() error = %v", err)
	}

	policy := &NotionalCapPolicy{MaxAbsNotional: maxNotional}

	engine, err := NewEngineBuilder().FullSync().PreTrade(policy).Build()
	if err != nil {
		t.Fatalf("Build() error = %v", err)
	}
	defer engine.Stop()

	// Order below limit: price=25, qty=10 → notional=250 < 1000.
	order := wikiExampleOrder(t, "10", "25")
	startResult, rejects, err := engine.StartPreTrade(order)
	if err != nil {
		t.Fatalf("StartPreTrade() error = %v", err)
	}
	if rejects != nil {
		t.Fatalf("StartPreTrade() unexpected rejects: %v", rejects)
	}
	defer startResult.Close()

	reservation, rejects, err := startResult.Execute()
	if err != nil {
		t.Fatalf("Execute() error = %v", err)
	}
	if rejects != nil {
		t.Fatalf("Execute() unexpected rejects: %v", rejects)
	}
	reservation.CommitAndClose()

	// Order above limit: price=25, qty=100 → notional=2500 > 1000.
	bigOrder := wikiExampleOrder(t, "100", "25")
	bigStart, bigRejects, err := engine.StartPreTrade(bigOrder)
	if err != nil {
		t.Fatalf("StartPreTrade(big) error = %v", err)
	}
	if bigRejects != nil {
		t.Fatalf("StartPreTrade(big) unexpected rejects: %v", bigRejects)
	}
	defer bigStart.Close()

	_, executeRejects, err := bigStart.Execute()
	if err != nil {
		t.Fatalf("Execute(big) error = %v", err)
	}
	if executeRejects == nil {
		t.Fatal("Execute(big) rejects = nil, want non-nil")
	}
	if executeRejects[0].Code != reject.CodeRiskLimitExceeded {
		t.Fatalf(
			"reject code = %v, want %v",
			executeRejects[0].Code, reject.CodeRiskLimitExceeded,
		)
	}
}

// Source: https://wiki.openpit.dev/Policy-API/
// - Example: Rollback Safety Pattern
func TestExampleWikiPolicyRollbackSafety(t *testing.T) {
	limit, err := param.NewVolumeFromString("50")
	if err != nil {
		t.Fatalf("NewVolumeFromString() error = %v", err)
	}

	policy := &ReserveThenValidatePolicy{
		reserved: param.NewVolumeZero(),
		limit:    limit,
	}

	engine, err := NewEngineBuilder().FullSync().PreTrade(policy).Build()
	if err != nil {
		t.Fatalf("Build() error = %v", err)
	}
	defer engine.Stop()

	order := wikiExampleOrder(t, "10", "25")
	startResult, rejects, err := engine.StartPreTrade(order)
	if err != nil {
		t.Fatalf("StartPreTrade() error = %v", err)
	}
	if rejects != nil {
		t.Fatalf("StartPreTrade() unexpected rejects: %v", rejects)
	}
	defer startResult.Close()

	_, executeRejects, err := startResult.Execute()
	if err != nil {
		t.Fatalf("Execute() error = %v", err)
	}
	if executeRejects == nil {
		t.Fatal("Execute() rejects = nil, want non-nil (reservation > limit)")
	}
	if executeRejects[0].Code != reject.CodeRiskLimitExceeded {
		t.Fatalf(
			"reject code = %v, want %v",
			executeRejects[0].Code, reject.CodeRiskLimitExceeded,
		)
	}

	// The rollback mutation must have restored reserved to zero.
	if !policy.reserved.Equal(param.NewVolumeZero()) {
		t.Fatalf("reserved after rollback = %v, want zero", policy.reserved)
	}
}

// Source: https://wiki.openpit.dev/Getting-Started/ - Build an Engine
func TestExampleWikiGettingStartedBuildEngine(t *testing.T) {
	aapl, err := param.NewAsset("AAPL")
	if err != nil {
		t.Fatalf("NewAsset(AAPL) error = %v", err)
	}
	usd, err := param.NewAsset("USD")
	if err != nil {
		t.Fatalf("NewAsset(USD) error = %v", err)
	}

	lowerBound, err := param.NewPnlFromString("-1000")
	if err != nil {
		t.Fatalf("NewPnlFromString(-1000) error = %v", err)
	}
	brokerMaxQty, err := param.NewQuantityFromString("500")
	if err != nil {
		t.Fatalf("NewQuantityFromString() error = %v", err)
	}
	brokerMaxNotional, err := param.NewVolumeFromString("100000")
	if err != nil {
		t.Fatalf("NewVolumeFromString() error = %v", err)
	}
	assetMaxQty, err := param.NewQuantityFromString("200")
	if err != nil {
		t.Fatalf("NewQuantityFromString() error = %v", err)
	}
	assetMaxNotional, err := param.NewVolumeFromString("50000")
	if err != nil {
		t.Fatalf("NewVolumeFromString() error = %v", err)
	}

	engine, err := NewEngineBuilder().
		FullSync().
		Builtin(policies.BuildOrderValidation()).
		Builtin(
			policies.BuildPnlBoundsKillSwitch().BrokerBarriers(
				policies.PnlBoundsBrokerBarrier{
					SettlementAsset: usd,
					LowerBound:      optional.Some(lowerBound),
				},
			),
		).
		Builtin(
			policies.BuildRateLimit().BrokerBarriers(
				policies.RateLimitBrokerBarrier{
					Mode:  reject.RuleModeReject,
					Limit: policies.RateLimit{MaxOrders: 100, Window: time.Second},
				},
			),
		).
		Builtin(
			// Quantity is keyed by the underlying asset, notional by the
			// settlement asset; broker caps apply on top.
			policies.BuildOrderSizeLimit().
				AssetBarriers(
					policies.OrderSizeAssetBarrier{
						Asset: aapl,
						Limit: policies.OrderSizeLimit{
							MaxQuantity: optional.Some(assetMaxQty),
							MaxNotional: optional.None[param.Volume](),
						},
					},
					policies.OrderSizeAssetBarrier{
						Asset: usd,
						Limit: policies.OrderSizeLimit{
							MaxQuantity: optional.None[param.Quantity](),
							MaxNotional: optional.Some(assetMaxNotional),
						},
					},
				).
				BrokerBarrier(
					policies.OrderSizeBrokerBarrier{
						Limit: policies.OrderSizeLimit{
							MaxQuantity: optional.Some(brokerMaxQty),
							MaxNotional: optional.Some(brokerMaxNotional),
						},
					},
				),
		).
		Build()
	if err != nil {
		t.Fatalf("Build() error = %v", err)
	}
	defer engine.Stop()

	order := model.NewOrder()
	op := order.EnsureOperationView()
	op.SetInstrument(param.NewInstrument(aapl, usd))
	op.SetAccountID(param.NewAccountIDFromUint64(99224416))
	op.SetSide(param.SideBuy)
	price, _ := param.NewPriceFromString("185")
	qty, _ := param.NewQuantityFromString("100")
	op.SetTradeAmount(param.NewQuantityTradeAmount(qty))
	op.SetPrice(price)

	request, rejects, err := engine.StartPreTrade(order)
	if err != nil {
		t.Fatalf("StartPreTrade() error = %v", err)
	}
	if rejects != nil {
		t.Fatalf("StartPreTrade() unexpected rejects: %v", rejects)
	}
	defer request.Close()

	reservation, rejects, err := request.Execute()
	if err != nil {
		t.Fatalf("Execute() error = %v", err)
	}
	if rejects != nil {
		t.Fatalf("Execute() unexpected rejects: %v", rejects)
	}
	defer reservation.Close()

	reviews, err := reservation.Reviews()
	if err != nil {
		t.Fatalf("Reviews() error = %v", err)
	}
	if len(reviews) > 0 {
		// Leave unsent. On approval, rerun with Confirmed set.
		// Add AlreadyHeld only if Spot Funds kept its own hold in the committed
		// review.
		reservation.Commit()
		return
	}

	// 5. If the request is successfully sent to the venue, it must be committed.
	// The rollback must be called otherwise to revert all performed reservations.
	reservation.Commit()

	report := model.NewExecutionReport()
	reportOp := model.NewExecutionReportOperation()
	reportOp.SetInstrument(param.NewInstrument(aapl, usd))
	reportOp.SetAccountID(param.NewAccountIDFromUint64(99224416))
	reportOp.SetSide(param.SideBuy)
	report.SetOperation(reportOp)

	pnl, _ := param.NewPnlFromString("-50")
	fee, _ := param.NewFeeFromString("3.4")
	impact := model.NewExecutionReportFinancialImpact()
	impact.SetPnl(pnl)
	impact.SetFee(fee)
	report.SetFinancialImpact(impact)

	result, err := engine.ApplyExecutionReport(report)
	if err != nil {
		t.Fatalf("ApplyExecutionReport() error = %v", err)
	}
	for _, outcome := range result.AccountPnls {
		fmt.Printf("account P&L outcome for %v\n", outcome.AccountID)
	}
	for _, outcome := range result.AccountAdjustments {
		fmt.Printf("account adjustment from group %d\n", outcome.PolicyGroupID)
	}
	if len(result.AccountBlocks) > 0 {
		t.Fatalf("AccountBlocks = %v, want none", result.AccountBlocks)
	}
}

// Source: https://wiki.openpit.dev/Getting-Started/
// - Run an Order Through the Engine
func TestExampleWikiGettingStartedRunOrder(t *testing.T) {
	engine := wikiExampleEngine(t)
	order := wikiExampleOrder(t, "100", "185")

	request, rejects, err := engine.StartPreTrade(order)
	if err != nil {
		t.Fatalf("StartPreTrade() error = %v", err)
	}
	if rejects != nil {
		for _, r := range rejects {
			t.Logf(
				"rejected by %s [%d]: %s (%s)",
				r.Policy, r.Code, r.Reason, r.Details,
			)
		}
		return
	}
	defer request.Close()

	reservation, rejects, err := request.Execute()
	if err != nil {
		t.Fatalf("Execute() error = %v", err)
	}
	if rejects != nil {
		for _, r := range rejects {
			t.Logf(
				"rejected by %s [%d]: %s (%s)",
				r.Policy, r.Code, r.Reason, r.Details,
			)
		}
		return
	}
	defer reservation.Close()
	reservation.Commit()
}

// Source: https://wiki.openpit.dev/Getting-Started/
// - Apply Post-Trade Feedback
func TestExampleWikiGettingStartedApplyPostTrade(t *testing.T) {
	engine := wikiExampleEngine(t)
	report := wikiExampleReport(t, "-50", "3.4")

	result, err := engine.ApplyExecutionReport(report)
	if err != nil {
		t.Fatalf("ApplyExecutionReport() error = %v", err)
	}
	for _, outcome := range result.AccountPnls {
		log.Printf("account P&L outcome for %v", outcome.AccountID)
	}
	for _, outcome := range result.AccountAdjustments {
		log.Printf("account adjustment from group %d", outcome.PolicyGroupID)
	}
	if len(result.AccountBlocks) > 0 {
		t.Fatalf("AccountBlocks = %v, want none", result.AccountBlocks)
	}
}

// Source: https://wiki.openpit.dev/Policy-API/ - Go Custom Models
func TestExampleWikiCustomGoModels(t *testing.T) {
	engine, err := NewClientPreTradeEngineBuilder[StrategyOrder, StrategyReport]().
		FullSync().
		PreTrade(&StrategyTagPolicy{}).
		Build()
	if err != nil {
		t.Fatalf("Build() error = %v", err)
	}
	defer engine.Stop()

	// Allowed order must pass.
	allowed := StrategyOrder{Order: model.NewOrder(), StrategyTag: "alpha"}
	request, rejects, err := engine.StartPreTrade(allowed)
	if err != nil {
		t.Fatalf("StartPreTrade(allowed) error = %v", err)
	}
	if rejects != nil {
		t.Fatalf("StartPreTrade(allowed) unexpected rejects: %v", rejects)
	}
	reservation, rejects, err := request.Execute()
	if err != nil {
		t.Fatalf("Execute(allowed) error = %v", err)
	}
	request.Close()
	if rejects != nil {
		t.Fatalf("Execute(allowed) unexpected rejects: %v", rejects)
	}
	reservation.CommitAndClose()

	// Blocked order must be rejected by the start stage.
	blocked := StrategyOrder{Order: model.NewOrder(), StrategyTag: "blocked"}
	blockedRequest, blockedRejects, err := engine.StartPreTrade(blocked)
	if err != nil {
		t.Fatalf("StartPreTrade(blocked) error = %v", err)
	}
	if blockedRequest != nil {
		blockedRequest.Close()
	}
	if blockedRejects == nil {
		t.Fatal("StartPreTrade(blocked) rejects = nil, want non-nil")
	}
	if blockedRejects[0].Code != reject.CodeComplianceRestriction {
		t.Fatalf(
			"reject code = %v, want %v",
			blockedRejects[0].Code, reject.CodeComplianceRestriction,
		)
	}
}

func TestExampleWikiPolicyBlocksAccountFromAdjustment(t *testing.T) {
	engine, err := NewEngineBuilder().
		NoSync().
		PreTrade(&BlockOnAdjustmentPolicy{}).
		Build()
	if err != nil {
		t.Fatalf("Build() error = %v", err)
	}
	defer engine.Stop()

	accountID := param.NewAccountIDFromUint64(99224416)
	adjustmentResult, err := engine.ApplyAccountAdjustment(
		accountID,
		[]model.AccountAdjustment{model.NewAccountAdjustment()},
	)
	if err != nil {
		t.Fatalf("ApplyAccountAdjustment() error = %v", err)
	}
	if adjustmentResult.BatchError.IsSet() {
		t.Fatalf("ApplyAccountAdjustment() unexpected rejects: %v", adjustmentResult.BatchError)
	}
	if len(adjustmentResult.AccountBlocks) != 1 {
		t.Fatalf("ApplyAccountAdjustment() blocks = %v, want one", adjustmentResult.AccountBlocks)
	}

	request, blocked, err := engine.StartPreTrade(wikiExampleOrder(t, "10", "25"))
	if err != nil {
		t.Fatalf("StartPreTrade() error = %v", err)
	}
	if request != nil {
		request.Close()
		t.Fatal("StartPreTrade() passed for a blocked account")
	}
	if len(blocked) == 0 || blocked[0].Code != reject.CodeAccountBlocked {
		t.Fatalf("StartPreTrade() rejects = %v, want AccountBlocked", blocked)
	}
}

// Source: https://wiki.openpit.dev/Policies/ - SpotFundsPolicy
func TestExampleWikiPoliciesSpotFunds(t *testing.T) {
	engine, err := NewEngineBuilder().
		NoSync().
		Builtin(policies.BuildSpotFunds()).
		Build()
	if err != nil {
		t.Fatalf("Build() error = %v", err)
	}
	defer engine.Stop()
}

// Source: https://wiki.openpit.dev/Policies/ - OrderValidationPolicy
func TestExampleWikiPoliciesOrderValidation(t *testing.T) {
	engine, err := NewEngineBuilder().
		NoSync().
		Builtin(
			policies.BuildOrderValidation(),
		).
		Build()
	if err != nil {
		t.Fatalf("Build() error = %v", err)
	}
	defer engine.Stop()

	order := wikiExampleOrder(t, "100", "185")
	request, rejects, err := engine.StartPreTrade(order)
	if err != nil {
		t.Fatalf("StartPreTrade() error = %v", err)
	}
	if rejects != nil {
		t.Fatalf("StartPreTrade() unexpected rejects: %v", rejects)
	}
	reservation, rejects, err := request.Execute()
	if err != nil {
		t.Fatalf("Execute() error = %v", err)
	}
	if rejects != nil {
		t.Fatalf("Execute() unexpected rejects: %v", rejects)
	}
	reservation.CommitAndClose()
}

// Source: https://wiki.openpit.dev/Policies/ - RateLimitPolicy review modes
// Keep this example synchronized with the wiki snippet.
func TestExampleWikiRateLimitReviewMode(t *testing.T) {
	engine, err := NewEngineBuilder().NoSync().Builtin(
		policies.BuildRateLimit().BrokerBarriers(
			policies.RateLimitBrokerBarrier{
				Mode:  reject.RuleModeReject,
				Limit: policies.RateLimit{MaxOrders: 3, Window: time.Hour},
			},
			policies.RateLimitBrokerBarrier{
				Mode:  reject.RuleModeReviewWithoutHold,
				Limit: policies.RateLimit{MaxOrders: 1, Window: time.Hour},
			},
		),
	).Build()
	if err != nil {
		t.Fatalf("Build() error = %v", err)
	}
	defer engine.Stop()
	order := model.NewOrder()

	// First order: accepted, no review marks.
	request, rejects, err := engine.StartPreTrade(order)
	if err != nil {
		t.Fatalf("StartPreTrade() error = %v", err)
	}
	if request == nil || len(rejects) != 0 {
		t.Fatalf("first order rejects = %v, want accepted", rejects)
	}
	reviews, err := request.Reviews()
	request.Close()
	if err != nil || len(reviews) != 0 {
		t.Fatalf("first order Reviews() = %v, %v, want no marks", reviews, err)
	}

	// Second order: accepted, one review mark.
	request, rejects, err = engine.StartPreTrade(order)
	if err != nil {
		t.Fatalf("StartPreTrade() error = %v", err)
	}
	if request == nil || len(rejects) != 0 {
		t.Fatalf("second order rejects = %v, want accepted", rejects)
	}
	reviews, err = request.Reviews()
	request.Close()
	if err != nil || len(reviews) != 1 {
		t.Fatalf("second order Reviews() = %v, %v, want one mark", reviews, err)
	}
	if reviews[0].Code != reject.CodeRateLimitExceeded || reviews[0].Mode != reject.RuleModeReviewWithoutHold {
		t.Fatalf("second order reviews = %v, want RateLimitExceeded ReviewWithoutHold", reviews)
	}

	// Confirm the second order: no mark, but the attempt still counts.
	review := order.EnsureReviewView()
	review.SetConfirmed(true)
	request, rejects, err = engine.StartPreTrade(order)
	if err != nil {
		t.Fatalf("StartPreTrade() error = %v", err)
	}
	if request == nil || len(rejects) != 0 {
		t.Fatalf("confirmed order rejects = %v, want accepted", rejects)
	}
	reviews, err = request.Reviews()
	request.Close()
	if err != nil || len(reviews) != 0 {
		t.Fatalf("confirmed order Reviews() = %v, %v, want no marks", reviews, err)
	}

	// Third order: rejected after the confirmed attempt spent the third unit.
	review.SetConfirmed(false)
	request, rejects, err = engine.StartPreTrade(order)
	if err != nil {
		t.Fatalf("StartPreTrade() error = %v", err)
	}
	if request != nil {
		request.Close()
	}
	if request != nil || len(rejects) != 1 || rejects[0].Code != reject.CodeRateLimitExceeded || rejects[0].Mode != reject.RuleModeReject {
		t.Fatalf("third order rejects = %v, want RateLimitExceeded Reject", rejects)
	}
}

// Source: https://wiki.openpit.dev/Policies/ - RateLimitPolicy
func TestExampleWikiPoliciesRateLimit(t *testing.T) {
	engine, err := NewEngineBuilder().
		NoSync().
		Builtin(
			policies.BuildRateLimit().
				BrokerBarriers(
					policies.RateLimitBrokerBarrier{
						Mode: reject.RuleModeReject,
						Limit: policies.RateLimit{
							MaxOrders: 100,
							Window:    time.Second,
						},
					},
				),
		).
		Build()
	if err != nil {
		t.Fatalf("Build() error = %v", err)
	}
	defer engine.Stop()

	order := wikiExampleOrder(t, "1", "100")
	request, rejects, err := engine.StartPreTrade(order)
	if err != nil {
		t.Fatalf("StartPreTrade() error = %v", err)
	}
	if rejects != nil {
		t.Fatalf("StartPreTrade() unexpected rejects: %v", rejects)
	}
	reservation, rejects, err := request.Execute()
	if err != nil {
		t.Fatalf("Execute() error = %v", err)
	}
	if rejects != nil {
		t.Fatalf("Execute() unexpected rejects: %v", rejects)
	}
	reservation.CommitAndClose()
}

// Source: https://wiki.openpit.dev/Policies/ - OrderSizeLimitPolicy
func TestExampleWikiPoliciesOrderSizeLimit(t *testing.T) {
	aapl, err := param.NewAsset("AAPL")
	if err != nil {
		t.Fatalf("NewAsset() error = %v", err)
	}
	usd, err := param.NewAsset("USD")
	if err != nil {
		t.Fatalf("NewAsset() error = %v", err)
	}
	assetMaxQty, err := param.NewQuantityFromString("100")
	if err != nil {
		t.Fatalf("NewQuantityFromString() error = %v", err)
	}
	assetMaxNotional, err := param.NewVolumeFromString("50000")
	if err != nil {
		t.Fatalf("NewVolumeFromString() error = %v", err)
	}
	brokerMaxQty, err := param.NewQuantityFromString("500")
	if err != nil {
		t.Fatalf("NewQuantityFromString() error = %v", err)
	}
	brokerMaxNotional, err := param.NewVolumeFromString("100000")
	if err != nil {
		t.Fatalf("NewVolumeFromString() error = %v", err)
	}

	// Quantity is keyed by the underlying asset, notional by the
	// settlement asset; broker caps apply on top.
	engine, err := NewEngineBuilder().
		NoSync().
		Builtin(
			policies.BuildOrderSizeLimit().
				AssetBarriers(
					policies.OrderSizeAssetBarrier{
						Asset: aapl,
						Limit: policies.OrderSizeLimit{
							MaxQuantity: optional.Some(assetMaxQty),
							MaxNotional: optional.None[param.Volume](),
						},
					},
					policies.OrderSizeAssetBarrier{
						Asset: usd,
						Limit: policies.OrderSizeLimit{
							MaxQuantity: optional.None[param.Quantity](),
							MaxNotional: optional.Some(assetMaxNotional),
						},
					},
				).
				BrokerBarrier(
					policies.OrderSizeBrokerBarrier{
						Limit: policies.OrderSizeLimit{
							MaxQuantity: optional.Some(brokerMaxQty),
							MaxNotional: optional.Some(brokerMaxNotional),
						},
					},
				),
		).
		Build()
	if err != nil {
		t.Fatalf("Build() error = %v", err)
	}
	defer engine.Stop()

	order := wikiExampleOrder(t, "10", "100")
	request, rejects, err := engine.StartPreTrade(order)
	if err != nil {
		t.Fatalf("StartPreTrade() error = %v", err)
	}
	if rejects != nil {
		t.Fatalf("StartPreTrade() unexpected rejects: %v", rejects)
	}
	reservation, rejects, err := request.Execute()
	if err != nil {
		t.Fatalf("Execute() error = %v", err)
	}
	if rejects != nil {
		t.Fatalf("Execute() unexpected rejects: %v", rejects)
	}
	reservation.CommitAndClose()
}

// Source: https://wiki.openpit.dev/Policies/ - PnlBoundsKillSwitchPolicy
func TestExampleWikiPoliciesPnlBoundsKillSwitch(t *testing.T) {
	usd, err := param.NewAsset("USD")
	if err != nil {
		t.Fatalf("NewAsset() error = %v", err)
	}
	lowerBound, err := param.NewPnlFromString("-1000")
	if err != nil {
		t.Fatalf("NewPnlFromString() error = %v", err)
	}
	upperBound, err := param.NewPnlFromString("500")
	if err != nil {
		t.Fatalf("NewPnlFromString() error = %v", err)
	}

	engine, err := NewEngineBuilder().
		NoSync().
		Builtin(
			policies.BuildPnlBoundsKillSwitch().
				BrokerBarriers(
					policies.PnlBoundsBrokerBarrier{
						SettlementAsset: usd,
						LowerBound:      optional.Some(lowerBound),
						UpperBound:      optional.Some(upperBound),
					},
				),
		).
		Build()
	if err != nil {
		t.Fatalf("Build() error = %v", err)
	}
	defer engine.Stop()

	order := wikiExampleOrder(t, "1", "100")
	request, rejects, err := engine.StartPreTrade(order)
	if err != nil {
		t.Fatalf("StartPreTrade() error = %v", err)
	}
	if rejects != nil {
		t.Fatalf("StartPreTrade() unexpected rejects: %v", rejects)
	}
	reservation, rejects, err := request.Execute()
	if err != nil {
		t.Fatalf("Execute() error = %v", err)
	}
	if rejects != nil {
		t.Fatalf("Execute() unexpected rejects: %v", rejects)
	}
	reservation.CommitAndClose()
}

// Source: https://wiki.openpit.dev/Policies/ - Synchronization
//
// The const/type/worker-pool/dispatch user code mirrors the wiki snippet
// verbatim. The rest is test harness: the AccountSync engine, the fnv32
// helper the reader supplies, the distinct per-account tasks, a WaitGroup
// to drain the workers before stopping the engine, and assertions. The only
// lines woven into the worker loop are the WaitGroup Add/Done bookkeeping
// that lets the test join the workers deterministically.
func TestExampleWikiPoliciesAccountSyncShardedDispatch(t *testing.T) {
	engine, err := NewEngineBuilder().
		AccountSync().
		Builtin(policies.BuildOrderValidation()).
		Build()
	if err != nil {
		t.Fatalf("Build() error = %v", err)
	}

	// fnv32 is a given the reader supplies; the standard FNV-1a hash routes
	// each account ID to a shard.
	fnv32 := func(s string) uint32 {
		const (
			offset = 2166136261
			prime  = 16777619
		)
		hash := uint32(offset)
		for i := 0; i < len(s); i++ {
			hash ^= uint32(s[i])
			hash *= prime
		}
		return hash
	}

	// --- Begin wiki snippet (https://wiki.openpit.dev/Policies/
	// - Synchronization). ---
	const shards = 256

	type task struct {
		accountID string
		order     model.Order
	}

	// One channel per shard, one goroutine draining each channel: the same
	// account always lands on the same worker, so AccountSync holds.
	var workersWG sync.WaitGroup
	workers := make([]chan task, shards)
	for i := range workers {
		ch := make(chan task, 1024)
		workers[i] = ch
		workersWG.Add(1)
		go func(ch <-chan task) {
			defer workersWG.Done()
			for t := range ch {
				req, _, _ := engine.ExecutePreTrade(t.order)
				if req != nil {
					req.Close()
				}
			}
		}(ch)
	}

	// fnv32 hashes the account ID; the modulo pins each account to one shard.
	dispatch := func(t task) {
		workers[fnv32(t.accountID)%shards] <- t
	}
	// --- End wiki snippet. ---

	// Harness: dispatch tasks for several distinct accounts. Each routing key
	// is bound to its own engine account, so no engine account is ever touched
	// by more than one shard - the AccountSync invariant.
	const accounts = 16
	seen := make(map[uint32]string, accounts)
	for i := 0; i < accounts; i++ {
		accountID := fmt.Sprintf("acct-%d", i)
		// Every distinct account must resolve to a stable single shard, and no
		// two distinct accounts used here may collide onto the same shard, or
		// the test would touch one engine account from two routing keys.
		shard := fnv32(accountID) % shards
		if prev, ok := seen[shard]; ok {
			t.Fatalf("accounts %q and %q collide on shard %d", prev, accountID, shard)
		}
		seen[shard] = accountID
		dispatch(task{
			accountID: accountID,
			order:     wikiAccountSyncOrder(t, uint64(i+1)),
		})
	}

	// Drain: closing every channel lets each worker finish its range loop; the
	// WaitGroup join guarantees no ExecutePreTrade is in flight before Stop.
	for _, ch := range workers {
		close(ch)
	}
	workersWG.Wait()
	engine.Stop()
}

// wikiAccountSyncOrder builds a minimal valid AAPL/USD buy order bound to a
// distinct account, used to feed the sharded-dispatch example harness.
func wikiAccountSyncOrder(t *testing.T, accountID uint64) model.Order {
	t.Helper()

	order := model.NewOrder()
	op := order.EnsureOperationView()
	aapl, err := param.NewAsset("AAPL")
	if err != nil {
		t.Fatalf("NewAsset(AAPL) error = %v", err)
	}
	usd, err := param.NewAsset("USD")
	if err != nil {
		t.Fatalf("NewAsset(USD) error = %v", err)
	}
	op.SetInstrument(param.NewInstrument(aapl, usd))
	op.SetAccountID(param.NewAccountIDFromUint64(accountID))
	op.SetSide(param.SideBuy)
	qty, err := param.NewQuantityFromString("1")
	if err != nil {
		t.Fatalf("NewQuantityFromString() error = %v", err)
	}
	price, err := param.NewPriceFromString("185")
	if err != nil {
		t.Fatalf("NewPriceFromString() error = %v", err)
	}
	op.SetTradeAmount(param.NewQuantityTradeAmount(qty))
	op.SetPrice(price)
	return order
}

// Source: https://wiki.openpit.dev/Domain-Types/ - Work With Directional Types
func TestExampleWikiDomainTypesDirectionalTypes(t *testing.T) {
	//nolint:staticcheck // explicit types mirror the published snippet verbatim
	var side param.Side = param.SideBuy
	//nolint:staticcheck // explicit types mirror the published snippet verbatim
	var positionSide param.PositionSide = param.PositionSideLong

	if side != param.SideBuy {
		t.Fatalf("side = %v, want %v", side, param.SideBuy)
	}
	if positionSide != param.PositionSideLong {
		t.Fatalf("positionSide = %v, want %v", positionSide, param.PositionSideLong)
	}
}

// Source: https://wiki.openpit.dev/Domain-Types/ - Create Leverage
func TestExampleWikiDomainTypesLeverage(t *testing.T) {
	fromMultiplier, err := param.NewLeverageFromUint16(100)
	if err != nil {
		t.Fatal(err)
	}
	fromFloat, err := param.NewLeverageFromFloat32(100.5)
	if err != nil {
		t.Fatal(err)
	}

	if got := fromMultiplier.Value(); got != 100.0 {
		t.Fatalf("fromMultiplier.Value() = %v, want %v", got, 100.0)
	}
	if got := fromFloat.Value(); got != 100.5 {
		t.Fatalf("fromFloat.Value() = %v, want %v", got, 100.5)
	}
}

// Source: https://wiki.openpit.dev/Account-Adjustments/ - Examples → Go
func TestExampleWikiAccountAdjustments(t *testing.T) {
	maxCumulative, err := param.NewPositionSizeFromString("1000000")
	if err != nil {
		t.Fatalf("NewPositionSizeFromString() error = %v", err)
	}
	acceptAll := &CumulativeLimitPolicy{
		maxCumulative: maxCumulative,
		totals:        make(map[string]param.PositionSize),
	}
	engine, err := NewEngineBuilder().FullSync().PreTrade(acceptAll).Build()
	if err != nil {
		t.Fatalf("Build() error = %v", err)
	}
	defer engine.Stop()

	accountID := param.NewAccountIDFromUint64(99224416)

	usd, err := param.NewAsset("USD")
	if err != nil {
		t.Fatalf("NewAsset(USD) error = %v", err)
	}
	spx, err := param.NewAsset("SPX")
	if err != nil {
		t.Fatalf("NewAsset(SPX) error = %v", err)
	}
	entryPrice, err := param.NewPriceFromString("95000")
	if err != nil {
		t.Fatalf("NewPriceFromString() error = %v", err)
	}
	totalCash, err := param.NewPositionSizeFromString("10000")
	if err != nil {
		t.Fatalf("NewPositionSizeFromString(10000) error = %v", err)
	}
	totalPosition, err := param.NewPositionSizeFromString("-3")
	if err != nil {
		t.Fatalf("NewPositionSizeFromString(-3) error = %v", err)
	}

	cashAdj, err := model.NewAccountAdjustmentFromValues(model.AccountAdjustmentValues{
		BalanceOperation: optional.Some(
			model.NewAccountAdjustmentBalanceOperationFromValues(
				model.AccountAdjustmentBalanceOperationValues{
					Asset: optional.Some(usd),
				},
			),
		),
		Amount: optional.Some(
			model.NewAccountAdjustmentAmountFromValues(model.AccountAdjustmentAmountValues{
				Balance: optional.Some(param.NewAbsoluteAdjustmentAmount(totalCash)),
			}),
		),
	})
	if err != nil {
		t.Fatalf("NewAccountAdjustmentFromValues(cash) error = %v", err)
	}

	posAdj, err := model.NewAccountAdjustmentFromValues(model.AccountAdjustmentValues{
		PositionOperation: optional.Some(
			model.NewAccountAdjustmentPositionOperationFromValues(
				model.AccountAdjustmentPositionOperationValues{
					Instrument:        optional.Some(param.NewInstrument(spx, usd)),
					CollateralAsset:   optional.Some(usd),
					AverageEntryPrice: optional.Some(entryPrice),
					Mode:              optional.Some(param.PositionModeHedged),
				},
			),
		),
		Amount: optional.Some(
			model.NewAccountAdjustmentAmountFromValues(model.AccountAdjustmentAmountValues{
				Balance: optional.Some(param.NewAbsoluteAdjustmentAmount(totalPosition)),
			}),
		),
	})
	if err != nil {
		t.Fatalf("NewAccountAdjustmentFromValues(position) error = %v", err)
	}

	result, err := engine.ApplyAccountAdjustment(
		accountID,
		[]model.AccountAdjustment{cashAdj, posAdj},
	)
	if err != nil {
		t.Fatalf("ApplyAccountAdjustment() error = %v", err)
	}
	if result.BatchError.IsSet() {
		t.Fatalf("ApplyAccountAdjustment() rejects = %v, want none", result.BatchError)
	}
	if len(result.AccountBlocks) != 0 {
		t.Fatalf("ApplyAccountAdjustment() account blocks = %v, want none", result.AccountBlocks)
	}
}

// Source: https://wiki.openpit.dev/Account-Adjustments/
// - Example: Balance Limit Policy → Go
func TestExampleWikiAccountAdjustmentsBalanceLimitPolicy(t *testing.T) {
	maxCumulative, err := param.NewPositionSizeFromString("100")
	if err != nil {
		t.Fatalf("NewPositionSizeFromString() error = %v", err)
	}
	policy := &CumulativeLimitPolicy{
		maxCumulative: maxCumulative,
		totals:        make(map[string]param.PositionSize),
	}

	engine, err := NewEngineBuilder().FullSync().PreTrade(policy).Build()
	if err != nil {
		t.Fatalf("Build() error = %v", err)
	}
	defer engine.Stop()

	usd, err := param.NewAsset("USD")
	if err != nil {
		t.Fatalf("NewAsset(USD) error = %v", err)
	}
	totalCash, err := param.NewPositionSizeFromString("100")
	if err != nil {
		t.Fatalf("NewPositionSizeFromString() error = %v", err)
	}
	adjustment, err := model.NewAccountAdjustmentFromValues(model.AccountAdjustmentValues{
		BalanceOperation: optional.Some(
			model.NewAccountAdjustmentBalanceOperationFromValues(
				model.AccountAdjustmentBalanceOperationValues{
					Asset: optional.Some(usd),
				},
			),
		),
		Amount: optional.Some(
			model.NewAccountAdjustmentAmountFromValues(model.AccountAdjustmentAmountValues{
				Balance: optional.Some(param.NewAbsoluteAdjustmentAmount(totalCash)),
			}),
		),
	})
	if err != nil {
		t.Fatalf("NewAccountAdjustmentFromValues() error = %v", err)
	}

	result, err := engine.ApplyAccountAdjustment(
		param.NewAccountIDFromUint64(99224416),
		[]model.AccountAdjustment{adjustment},
	)
	if err != nil {
		t.Fatalf("ApplyAccountAdjustment() error = %v", err)
	}
	if result.BatchError.IsSet() {
		t.Fatalf("ApplyAccountAdjustment() rejects = %v, want none", result.BatchError)
	}
	if len(result.AccountBlocks) != 0 {
		t.Fatalf("ApplyAccountAdjustment() account blocks = %v, want none", result.AccountBlocks)
	}
}

type CumulativeLimitPolicy struct {
	maxCumulative param.PositionSize
	totals        map[string]param.PositionSize
}

func (*CumulativeLimitPolicy) Close() {}

func (*CumulativeLimitPolicy) Name() string { return "CumulativeLimitPolicy" }

func (*CumulativeLimitPolicy) PolicyGroupID() model.PolicyGroupID {
	return model.DefaultPolicyGroupID
}

func (*CumulativeLimitPolicy) CheckPreTradeStart(
	pretrade.Context,
	model.Order,
) []reject.Reject {
	return nil
}

func (*CumulativeLimitPolicy) PerformPreTradeCheck(
	pretrade.Context,
	model.Order,
	tx.Mutations,
	pretrade.Result,
) []reject.Reject {
	return nil
}

func (*CumulativeLimitPolicy) ApplyExecutionReport(
	pretrade.PostTradeContext,
	model.ExecutionReport,
	pretrade.PostTradeAdjustments,
	pretrade.PostTradePnls,
) []reject.AccountBlock {
	return nil
}

func (v *CumulativeLimitPolicy) ApplyAccountAdjustment(
	_ accountadjustment.Context,
	_ param.AccountID,
	adjustment model.AccountAdjustment,
	mutations tx.Mutations,
	_ pretrade.AccountOutcomes,
) (pretrade.PolicyAccountAdjustmentResult, []reject.Reject) {
	operation, ok := adjustment.BalanceOperation().Get()
	if !ok {
		return pretrade.PolicyAccountAdjustmentResult{}, nil
	}
	asset, ok := operation.Asset().Get()
	if !ok {
		return pretrade.PolicyAccountAdjustmentResult{}, nil
	}
	amounts, ok := adjustment.Amount().Get()
	if !ok {
		return pretrade.PolicyAccountAdjustmentResult{}, nil
	}
	balance, ok := amounts.Balance().Get()
	if !ok {
		return pretrade.PolicyAccountAdjustmentResult{}, nil
	}

	if v.totals == nil {
		v.totals = make(map[string]param.PositionSize)
	}

	assetID := asset.String()
	previous, existed := v.totals[assetID]
	current := previous
	if !existed {
		current = param.NewPositionSizeZero()
	}

	var next param.PositionSize
	if balance.IsAbsolute() {
		next = balance.MustAbsolute()
	} else {
		var err error
		next, err = current.CheckedAdd(balance.MustDelta())
		if err != nil {
			return pretrade.PolicyAccountAdjustmentResult{}, reject.NewSingleItemList(
				reject.CodeArithmeticOverflow,
				v.Name(),
				"invalid adjustment total",
				err.Error(),
				reject.ScopeAccount,
			)
		}
	}

	if next.Compare(v.maxCumulative) > 0 {
		return pretrade.PolicyAccountAdjustmentResult{}, reject.NewSingleItemList(
			reject.CodeRiskLimitExceeded,
			v.Name(),
			"cumulative limit exceeded",
			fmt.Sprintf("%s: %s > %s", assetID, next, v.maxCumulative),
			reject.ScopeAccount,
		)
	}

	v.totals[assetID] = next
	rollback := func() {
		if existed {
			v.totals[assetID] = previous
		} else {
			delete(v.totals, assetID)
		}
	}
	if err := mutations.Push(func() {}, rollback); err != nil {
		rollback()
		return pretrade.PolicyAccountAdjustmentResult{}, reject.NewSingleItemList(
			reject.CodeSystemUnavailable,
			v.Name(),
			"failed to register adjustment rollback",
			err.Error(),
			reject.ScopeAccount,
		)
	}
	return pretrade.PolicyAccountAdjustmentResult{}, nil
}

// wikiSeedBalanceAdjustment builds an absolute USD balance adjustment used to
// seed spot-funds available funds through the account-adjustment pipeline.
func wikiSeedBalanceAdjustment(t *testing.T, amount string) model.AccountAdjustment {
	t.Helper()

	usd, err := param.NewAsset("USD")
	if err != nil {
		t.Fatalf("NewAsset(USD) error = %v", err)
	}
	total, err := param.NewPositionSizeFromString(amount)
	if err != nil {
		t.Fatalf("NewPositionSizeFromString(%q) error = %v", amount, err)
	}

	adj, err := model.NewAccountAdjustmentFromValues(model.AccountAdjustmentValues{
		BalanceOperation: optional.Some(
			model.NewAccountAdjustmentBalanceOperationFromValues(
				model.AccountAdjustmentBalanceOperationValues{
					Asset: optional.Some(usd),
				},
			),
		),
		Amount: optional.Some(
			model.NewAccountAdjustmentAmountFromValues(model.AccountAdjustmentAmountValues{
				Balance: optional.Some(param.NewAbsoluteAdjustmentAmount(total)),
			}),
		),
	})
	if err != nil {
		t.Fatalf("NewAccountAdjustmentFromValues() error = %v", err)
	}
	return adj
}

// Source: https://wiki.openpit.dev/Spot-Funds/ - Limit-Only Mode (Default)
func TestExampleWikiSpotFundsLimitOnly(t *testing.T) {
	// Limit-only spot funds: register first in the policy list.
	engine, err := NewEngineBuilder().
		FullSync().
		Builtin(policies.BuildSpotFunds()).
		Build()
	if err != nil {
		t.Fatalf("Build() error = %v", err)
	}
	defer engine.Stop()

	accountID := param.NewAccountIDFromUint64(99224416)

	// Seed 10000 USD of available funds through the account-adjustment pipeline.
	seed := wikiSeedBalanceAdjustment(t, "10000")
	seedResult, err := engine.ApplyAccountAdjustment(
		accountID,
		[]model.AccountAdjustment{seed},
	)
	if err != nil {
		t.Fatalf("ApplyAccountAdjustment() error = %v", err)
	}
	if seedResult.BatchError.IsSet() {
		t.Fatalf("ApplyAccountAdjustment() rejects = %v, want none", seedResult.BatchError)
	}

	// Buy 10 AAPL @ 200 holds 2000 USD; available drops to 8000.
	order := wikiExampleOrder(t, "10", "200")
	reservation, execRejects, err := engine.ExecutePreTrade(order)
	if err != nil {
		t.Fatalf("ExecutePreTrade() error = %v", err)
	}
	if execRejects != nil {
		t.Fatalf("ExecutePreTrade() unexpected rejects: %v", execRejects)
	}
	reservation.CommitAndClose()
}

// Source: https://wiki.openpit.dev/Spot-Funds/ - Market Orders
func TestExampleWikiSpotFundsMarketOrders(t *testing.T) {
	// Obtain the market-data builder from the engine builder so the sync mode
	// is derived automatically.
	eb := NewEngineBuilder().FullSync()
	// A shared market-data service feeds the policy's market-order pricing.
	marketData, err := eb.MarketData(marketdata.InfiniteTTL()).Build()
	if err != nil {
		t.Fatalf("marketdata Build() error = %v", err)
	}
	defer marketData.Close()

	aapl, err := param.NewAsset("AAPL")
	if err != nil {
		t.Fatalf("NewAsset(AAPL) error = %v", err)
	}
	usd, err := param.NewAsset("USD")
	if err != nil {
		t.Fatalf("NewAsset(USD) error = %v", err)
	}
	instrument := param.NewInstrument(aapl, usd)

	aaplID, err := marketData.Register(instrument)
	if err != nil {
		t.Fatalf("Register() error = %v", err)
	}
	mark, _ := param.NewPriceFromString("200")
	if err := marketData.Push(aaplID, marketdata.NewQuote().WithMark(mark), 0); err != nil {
		t.Fatalf("Push() error = %v", err)
	}

	// Spot funds with market orders enabled at 1500 bps worst-case slippage,
	// priced from the quote mark.
	engine, err := eb.
		Builtin(
			policies.BuildSpotFunds().
				WithMarketOrders(marketData, 1500).
				PricingSource(policies.SpotFundsPricingSourceMark),
		).
		Build()
	if err != nil {
		t.Fatalf("Build() error = %v", err)
	}
	defer engine.Stop()

	accountID := param.NewAccountIDFromUint64(99224416)
	seed := wikiSeedBalanceAdjustment(t, "10000")
	seedResult, err := engine.ApplyAccountAdjustment(
		accountID,
		[]model.AccountAdjustment{seed},
	)
	if err != nil {
		t.Fatalf("ApplyAccountAdjustment() error = %v", err)
	}
	if seedResult.BatchError.IsSet() {
		t.Fatalf("ApplyAccountAdjustment() rejects = %v, want none", seedResult.BatchError)
	}

	// Market buy (no price): priced at mark 200 + 15% = 230 per unit worst case.
	order := model.NewOrder()
	op := order.EnsureOperationView()
	op.SetInstrument(instrument)
	op.SetAccountID(accountID)
	op.SetSide(param.SideBuy)
	qty, err := param.NewQuantityFromString("5")
	if err != nil {
		t.Fatalf("NewQuantityFromString() error = %v", err)
	}
	op.SetTradeAmount(param.NewQuantityTradeAmount(qty))

	reservation, execRejects, err := engine.ExecutePreTrade(order)
	if err != nil {
		t.Fatalf("ExecutePreTrade() error = %v", err)
	}
	if execRejects != nil {
		t.Fatalf("ExecutePreTrade() unexpected rejects: %v", execRejects)
	}
	reservation.CommitAndClose()
}

// Source: https://wiki.openpit.dev/Spot-Funds/
// - Self-Computed PnL Kill Switch / Configuring Barriers
func TestExampleWikiSpotFundsPnlKillSwitchBuilder(t *testing.T) {
	account := param.NewAccountIDFromUint64(99224416)
	currency, _ := param.NewAsset("USD")
	lower, _ := param.NewPnlFromString("-1000")
	accountLower, _ := param.NewPnlFromString("-250")

	// The PnL kill switch is a distinct spot-funds builder entry point; it
	// produces the same SpotFundsPolicy, registered under the same name.
	engine, err := NewEngineBuilder().
		NoSync().
		Builtin(
			policies.BuildSpotFundsPnlBoundsKillSwitch().
				GlobalBarriers(policies.SpotFundsPnlBoundsBarrier{
					Mode:       reject.RuleModeReject,
					Currency:   currency,
					LowerBound: optional.Some(lower),
				}).
				AccountBarriers(policies.SpotFundsPnlBoundsAccountBarrier{
					AccountID: account,
					Barrier: policies.SpotFundsPnlBoundsBarrier{
						Mode:       reject.RuleModeReject,
						Currency:   currency,
						LowerBound: optional.Some(accountLower),
					},
				}),
		).
		Build()
	if err != nil {
		t.Fatalf("Build() error = %v", err)
	}
	defer engine.Stop()
}

// Source: https://wiki.openpit.dev/Spot-Funds/
// - Self-Computed PnL Kill Switch / Runtime Reconfiguration
func TestExampleWikiSpotFundsPnlKillSwitchReconfigure(t *testing.T) {
	// Harness scaffolding: the wiki snippet starts with a global -1000 barrier.
	currency, _ := param.NewAsset("USD")
	initialLower, _ := param.NewPnlFromString("-1000")
	engine, err := NewEngineBuilder().
		NoSync().
		Builtin(
			policies.BuildSpotFundsPnlBoundsKillSwitch().
				GlobalBarriers(policies.SpotFundsPnlBoundsBarrier{
					Mode:       reject.RuleModeReject,
					Currency:   currency,
					LowerBound: optional.Some(initialLower),
				}),
		).
		Build()
	if err != nil {
		t.Fatalf("Build() error = %v", err)
	}
	defer engine.Stop()

	retunedAccount := param.NewAccountIDFromUint64(99224416)
	forcedAccount := param.NewAccountIDFromUint64(99224417)
	newLower, _ := param.NewPnlFromString("-500")
	outside, _ := param.NewPnlFromString("-600")
	globalBarrier := policies.SpotFundsPnlBoundsBarrier{
		Mode:       reject.RuleModeReject,
		Currency:   currency,
		LowerBound: optional.Some(newLower),
	}

	// Seed live PnL inside the current -1000 barrier.
	seed, err := engine.Configure().SetSpotFundsAccountPnl(
		policies.SpotFundsPolicyName,
		retunedAccount,
		model.NewPnlState(outside),
	)
	if err != nil {
		t.Fatalf("SetSpotFundsAccountPnl() error = %v", err)
	}
	if len(seed.AccountBlocks) != 0 {
		t.Fatalf("AccountBlocks = %v, want none", seed.AccountBlocks)
	}

	// Tightening the barrier checks the known account and records the block now.
	retune, err := engine.Configure().SpotFundsPnlBoundsKillSwitch(
		policies.SpotFundsPolicyName,
		[]policies.SpotFundsPnlBoundsBarrier{globalBarrier},
		nil,
		nil,
	)
	if err != nil {
		t.Fatalf("SpotFundsPnlBoundsKillSwitch() error = %v", err)
	}
	if len(retune.AccountBlocks) != 1 {
		t.Fatalf("AccountBlocks = %v, want one retune block", retune.AccountBlocks)
	}
	if retune.AccountBlocks[0].AccountID != retunedAccount {
		t.Fatalf(
			"AccountID = %v, want %v",
			retune.AccountBlocks[0].AccountID,
			retunedAccount,
		)
	}

	// A force-set beyond the current barrier also returns its recorded block.
	forced, err := engine.Configure().SetSpotFundsAccountPnl(
		policies.SpotFundsPolicyName,
		forcedAccount,
		model.NewPnlState(outside),
	)
	if err != nil {
		t.Fatalf("SetSpotFundsAccountPnl() error = %v", err)
	}
	if len(forced.AccountBlocks) != 1 {
		t.Fatalf("AccountBlocks = %v, want one force-set block", forced.AccountBlocks)
	}
}

// Source: https://wiki.openpit.dev/Spot-Funds/
// - Self-Computed PnL Kill Switch / Unrealized and Total PnL Bounds
// Keep this example in sync with the matching wiki example.
func TestExampleWikiSpotFundsPnlAxisReconfigure(t *testing.T) {
	// Harness scaffolding: the account buys one AAPL at 100 USD.
	eb := NewEngineBuilder().FullSync()
	marketData, err := eb.MarketData(marketdata.InfiniteTTL()).Build()
	if err != nil {
		t.Fatal(err)
	}
	defer marketData.Close()
	usd, _ := param.NewAsset("USD")
	aapl, _ := param.NewAsset("AAPL")
	instrument := param.NewInstrument(aapl, usd)
	aaplID, err := marketData.Register(instrument)
	if err != nil {
		t.Fatal(err)
	}
	initialMark, _ := param.NewPriceFromString("100")
	if err := marketData.Push(
		aaplID, marketdata.NewQuote().WithMark(initialMark), 0,
	); err != nil {
		t.Fatal(err)
	}
	engine, err := eb.Builtin(
		policies.BuildSpotFunds().WithMarketOrders(marketData, 0),
	).Build()
	if err != nil {
		t.Fatal(err)
	}
	defer engine.Stop()
	account := param.NewAccountIDFromUint64(99224416)
	if err := engine.Accounts().SetCurrency(account, usd); err != nil {
		t.Fatal(err)
	}
	seed, err := engine.ApplyAccountAdjustment(
		account, []model.AccountAdjustment{wikiSeedBalanceAdjustment(t, "1000")},
	)
	if err != nil {
		t.Fatal(err)
	}
	if seed.BatchError.IsSet() {
		t.Fatalf("seed rejected: %v", seed.BatchError)
	}
	reservation, rejects, err := engine.ExecutePreTrade(wikiExampleOrder(t, "1", "100"))
	if err != nil {
		t.Fatal(err)
	}
	if len(rejects) != 0 {
		t.Fatalf("buy rejected: %v", rejects)
	}
	lock, err := reservation.Lock()
	if err != nil {
		t.Fatal(err)
	}
	reservation.CommitAndClose()
	report := model.NewExecutionReport()
	op := model.NewExecutionReportOperation()
	op.SetInstrument(instrument)
	op.SetAccountID(account)
	op.SetSide(param.SideBuy)
	report.SetOperation(op)
	fill := report.EnsureFillView()
	quantity, _ := param.NewQuantityFromString("1")
	zero, _ := param.NewQuantityFromString("0")
	fill.SetLastTrade(model.NewExecutionReportTrade(initialMark, quantity))
	fill.SetRemainingReservedQuantity(zero)
	if err := fill.SetLock(lock.Bytes()); err != nil {
		t.Fatal(err)
	}
	fill.SetIsFinal(true)
	bought, err := engine.ApplyExecutionReport(report)
	if err != nil {
		t.Fatal(err)
	}
	if len(bought.AccountBlocks) != 0 {
		t.Fatalf("buy blocked: %v", bought.AccountBlocks)
	}

	mark, _ := param.NewPriceFromString("90")
	if err := marketData.Push(
		aaplID,
		marketdata.NewQuote().WithMark(mark),
		0,
	); err != nil {
		panic(err)
	}
	lower, _ := param.NewPnlFromString("-5")
	barrier := policies.SpotFundsPnlBoundsBarrier{
		Mode:       reject.RuleModeReject,
		Currency:   usd,
		LowerBound: optional.Some(lower),
	}
	retune, err := engine.Configure().SpotFundsPnlBoundsAxis(
		policies.SpotFundsPolicyName,
		policies.SpotFundsPnlBoundsAxisAccountUnrealized,
		[]policies.SpotFundsPnlBoundsBarrier{barrier}, nil, nil,
	)
	if err != nil {
		panic(err)
	}
	if len(retune.AccountBlocks) != 1 {
		panic("expected one unrealized PnL block")
	}
	outcome := retune.AccountBlocks[0]
	if outcome.AccountID != account ||
		outcome.Block.Code != reject.CodePnlKillSwitchTriggered {
		panic("expected the account's PnL kill-switch block")
	}
	if outcome.Block.Reason != "pnl kill switch triggered" {
		panic("expected a PnL breach, not a calculation halt")
	}
}

// Source: https://wiki.openpit.dev/Pre-Trade-Lock/
// - Persisting and Restoring a Lock
func TestExampleWikiPreTradeLockPersistence(t *testing.T) {
	engine, err := NewEngineBuilder().
		FullSync().
		Builtin(policies.BuildSpotFunds()).
		Build()
	if err != nil {
		t.Fatalf("Build() error = %v", err)
	}
	defer engine.Stop()

	accountID := param.NewAccountIDFromUint64(99224416)
	usd, _ := param.NewAsset("USD")
	aapl, _ := param.NewAsset("AAPL")

	// Seed 10000 USD so the buy can be reserved.
	total, _ := param.NewPositionSizeFromString("10000")
	seed, _ := model.NewAccountAdjustmentFromValues(model.AccountAdjustmentValues{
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
	if _, err := engine.ApplyAccountAdjustment(
		accountID,
		[]model.AccountAdjustment{seed},
	); err != nil {
		t.Fatalf("ApplyAccountAdjustment() error = %v", err)
	}

	// Buy 10 AAPL @ 200 holds 2000 USD and records the lock price (200).
	order := model.NewOrder()
	op := order.EnsureOperationView()
	op.SetInstrument(param.NewInstrument(aapl, usd))
	op.SetAccountID(accountID)
	op.SetSide(param.SideBuy)
	qty, _ := param.NewQuantityFromString("10")
	price, _ := param.NewPriceFromString("200")
	op.SetTradeAmount(param.NewQuantityTradeAmount(qty))
	op.SetPrice(price)

	reservation, execRejects, err := engine.ExecutePreTrade(order)
	if err != nil {
		t.Fatalf("ExecutePreTrade() error = %v", err)
	}
	if execRejects != nil {
		t.Fatalf("ExecutePreTrade() unexpected rejects: %v", execRejects)
	}

	// Persist the lock with its built-in JSON serialization before committing.
	lock, err := reservation.Lock()
	if err != nil {
		t.Fatalf("Reservation.Lock() error = %v", err)
	}
	payload, err := json.Marshal(lock)
	if err != nil {
		t.Fatalf("json.Marshal(lock) error = %v", err)
	}
	reservation.CommitAndClose()

	// --- After a process restart, rebuild the lock from your store. ---
	var restored pretrade.Lock
	if err := json.Unmarshal(payload, &restored); err != nil {
		t.Fatalf("json.Unmarshal(lock) error = %v", err)
	}

	// The final fill must carry the restored lock so the policy reconciles the
	// 2000 USD it held against the real fill instead of blocking the account.
	report := model.NewExecutionReport()
	reportOp := model.NewExecutionReportOperation()
	reportOp.SetInstrument(param.NewInstrument(aapl, usd))
	reportOp.SetAccountID(accountID)
	reportOp.SetSide(param.SideBuy)
	report.SetOperation(reportOp)

	filledQty, _ := param.NewQuantityFromString("10")
	remainingReservedQty, _ := param.NewQuantityFromString("0")
	fill := report.EnsureFillView()
	fill.SetLastTrade(model.NewExecutionReportTrade(price, filledQty))
	fill.SetRemainingReservedQuantity(remainingReservedQty)
	if err := fill.SetLock(restored.Bytes()); err != nil {
		t.Fatalf("SetLock() error = %v", err)
	}
	fill.SetIsFinal(true)

	result, err := engine.ApplyExecutionReport(report)
	if err != nil {
		t.Fatalf("ApplyExecutionReport() error = %v", err)
	}
	if len(result.AccountBlocks) > 0 {
		t.Fatalf("AccountBlocks = %v, want none", result.AccountBlocks)
	}
}

// Source: https://wiki.openpit.dev/Balance-Reconciliation/
// - Delta Versus Absolute
func TestExampleWikiBalanceReconciliationDeltaVersusAbsolute(t *testing.T) {
	engine, err := NewEngineBuilder().
		FullSync().
		Builtin(policies.BuildSpotFunds()).
		Build()
	if err != nil {
		t.Fatalf("Build() error = %v", err)
	}
	defer engine.Stop()

	accountID := param.NewAccountIDFromUint64(99224416)
	usd, _ := param.NewAsset("USD")

	seed := func(amount string) model.AccountAdjustment {
		total, _ := param.NewPositionSizeFromString(amount)
		adj, _ := model.NewAccountAdjustmentFromValues(model.AccountAdjustmentValues{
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
		return adj
	}

	// First seed: available USD goes from 0 to 10000.
	firstResult, err := engine.ApplyAccountAdjustment(
		accountID,
		[]model.AccountAdjustment{seed("10000")},
	)
	if err != nil {
		t.Fatalf("ApplyAccountAdjustment(first) error = %v", err)
	}
	if firstResult.BatchError.IsSet() {
		t.Fatalf("ApplyAccountAdjustment(first) rejects = %v, want none", firstResult.BatchError)
	}
	firstUSD, ok := firstResult.Outcomes[0].Entry.Balance.Get()
	if !ok {
		t.Fatal("first balance outcome unset, want set")
	}
	want10000, _ := param.NewPositionSizeFromString("10000")
	if !firstUSD.Delta.Equal(want10000) {
		t.Fatalf("first delta = %v, want %v", firstUSD.Delta, want10000)
	}
	if !firstUSD.Absolute.Equal(want10000) {
		t.Fatalf("first absolute = %v, want %v", firstUSD.Absolute, want10000)
	}

	// Second seed: available USD goes from 10000 to 15000.
	secondResult, err := engine.ApplyAccountAdjustment(
		accountID,
		[]model.AccountAdjustment{seed("15000")},
	)
	if err != nil {
		t.Fatalf("ApplyAccountAdjustment(second) error = %v", err)
	}
	if secondResult.BatchError.IsSet() {
		t.Fatalf("ApplyAccountAdjustment(second) rejects = %v, want none", secondResult.BatchError)
	}
	secondUSD, ok := secondResult.Outcomes[0].Entry.Balance.Get()
	if !ok {
		t.Fatal("second balance outcome unset, want set")
	}
	// Delta is the change to add to your own ledger; absolute is just a snapshot.
	want5000, _ := param.NewPositionSizeFromString("5000")
	want15000, _ := param.NewPositionSizeFromString("15000")
	if !secondUSD.Delta.Equal(want5000) {
		t.Fatalf("second delta = %v, want %v", secondUSD.Delta, want5000)
	}
	if !secondUSD.Absolute.Equal(want15000) {
		t.Fatalf("second absolute = %v, want %v", secondUSD.Absolute, want15000)
	}
}

// Source: https://wiki.openpit.dev/Async-Engine/ - Example
func TestExampleWikiAsyncEngine(t *testing.T) {
	// Build an AccountSync engine and wrap it into an async facade in one
	// chain. BuildAsync is only available on the AccountSync builder; for
	// FullSync or NoSync engines the bundled async helper is not used.
	asyncBuilder, err := NewEngineBuilder().
		AccountSync().
		Builtin(policies.BuildOrderValidation()).
		Builtin(
			policies.BuildRateLimit().BrokerBarriers(
				policies.RateLimitBrokerBarrier{
					Mode: reject.RuleModeReject,
					Limit: policies.RateLimit{
						MaxOrders: 100,
						Window:    time.Second,
					},
				},
			),
		).
		BuildAsync()
	if err != nil {
		t.Fatalf("BuildAsync() error = %v", err)
	}

	// Pick a dispatch strategy. Use Sharded for cheap routing across a
	// balanced routing-key population; use Dynamic for routing-key isolation
	// and routing-queue metrics.
	async, err := asyncBuilder.Dynamic().
		MaxQueues(0).
		IdleCleanupAfter(5 * time.Minute).
		Build()
	if err != nil {
		t.Fatalf("Dynamic Build() error = %v", err)
	}
	defer func() {
		if err := async.StopGraceful(context.Background()); err != nil {
			t.Fatalf("StopGraceful() error = %v", err)
		}
	}()

	// Submit a start-stage call. The future resolves once the worker has
	// executed the call. AsyncRequest.Execute and Close are queued in the
	// same per-account chain so AccountSync is never violated.
	usd, err := param.NewAsset("USD")
	if err != nil {
		t.Fatalf("NewAsset(USD) error = %v", err)
	}
	aapl, err := param.NewAsset("AAPL")
	if err != nil {
		t.Fatalf("NewAsset(AAPL) error = %v", err)
	}
	order := model.NewOrder()
	op := order.EnsureOperationView()
	op.SetInstrument(param.NewInstrument(aapl, usd))
	op.SetAccountID(param.NewAccountIDFromUint64(99224416))
	op.SetSide(param.SideBuy)
	price, err := param.NewPriceFromString("185")
	if err != nil {
		t.Fatalf("NewPriceFromString(185) error = %v", err)
	}
	qty, err := param.NewQuantityFromString("100")
	if err != nil {
		t.Fatalf("NewQuantityFromString(100) error = %v", err)
	}
	op.SetTradeAmount(param.NewQuantityTradeAmount(qty))
	op.SetPrice(price)

	request, rejects, err := async.StartPreTrade(
		context.Background(), order,
	).Await(context.Background())
	if err != nil {
		t.Fatalf("StartPreTrade Await error = %v", err)
	}
	if request == nil {
		t.Fatalf("StartPreTrade rejected: %v", rejects)
	}

	// The async request preserves AccountSync across the Start - Execute
	// boundary by routing Execute through the same per-account queue. The
	// future yields the same (reservation, rejects, error) tuple the
	// synchronous main stage returns.
	reservation, rejects, err := request.Execute(
		context.Background(),
	).Await(context.Background())
	if err != nil {
		t.Fatalf("Execute Await error = %v", err)
	}
	if reservation == nil {
		t.Fatalf("Execute rejected: %v", rejects)
	}

	if _, err := reservation.CommitAndClose(
		context.Background(),
	).Await(context.Background()); err != nil {
		t.Fatalf("CommitAndClose Await error = %v", err)
	}
}

// Source: https://wiki.openpit.dev/Async-Engine/ - Exclusive Operations
// Keep the shared user-code flow in sync with the wiki. The engine, the group
// set-up, and the membership check are test harness.
func TestExampleWikiAsyncEngineExclusive(t *testing.T) {
	asyncBuilder, err := NewEngineBuilder().
		AccountSync().
		Builtin(policies.BuildOrderValidation()).
		BuildAsync()
	if err != nil {
		t.Fatalf("BuildAsync() error = %v", err)
	}
	async, err := asyncBuilder.Dynamic().Build()
	if err != nil {
		t.Fatalf("Dynamic Build() error = %v", err)
	}
	defer func() {
		if err := async.StopGraceful(context.Background()); err != nil {
			t.Fatalf("StopGraceful() error = %v", err)
		}
	}()
	hedgeBook, err := param.NewAccountGroupIDFromUint32(7)
	if err != nil {
		t.Fatalf("NewAccountGroupIDFromUint32(7) error = %v", err)
	}
	riskBook, err := param.NewAccountGroupIDFromUint32(8)
	if err != nil {
		t.Fatalf("NewAccountGroupIDFromUint32(8) error = %v", err)
	}
	members := []param.AccountID{
		param.NewAccountIDFromUint64(10),
		param.NewAccountIDFromUint64(11),
	}
	setupCtx, setupCancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer setupCancel()
	if err := async.Exclusive(
		setupCtx,
		func(_ context.Context, driver asyncengine.Driver) error {
			return driver.Accounts().RegisterGroup(members, hedgeBook)
		},
	); err != nil {
		t.Fatalf("set-up Exclusive() error = %v", err)
	}

	// Move two accounts from one group to another in one section, so no other
	// call sees them in the default group in between.
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	err = async.Exclusive(
		ctx,
		func(_ context.Context, driver asyncengine.Driver) error {
			accounts := driver.Accounts()
			if err := accounts.UnregisterGroup(members, hedgeBook); err != nil {
				return err
			}
			return accounts.RegisterGroup(members, riskBook)
		},
	)
	if err != nil {
		t.Fatalf("Exclusive() error = %v", err)
	}

	for _, member := range members {
		group, err := async.Accounts().GroupOf(context.Background(), member).
			Await(context.Background())
		if err != nil {
			t.Fatalf("GroupOf(%v) error = %v", member, err)
		}
		got, ok := group.Get()
		if !ok || got.String() != riskBook.String() {
			t.Fatalf("GroupOf(%v) = (%v, %v), want (%v, true)", member, got, ok, riskBook)
		}
	}
}

// Source: https://wiki.openpit.dev/Async-Engine/ - Chains
// Keep the shared user-code flow in sync with the wiki.
func TestExampleWikiAsyncEngineChains(t *testing.T) {
	asyncBuilder, err := NewEngineBuilder().
		AccountSync().
		Builtin(policies.BuildOrderValidation()).
		BuildAsync()
	if err != nil {
		t.Fatalf("BuildAsync() error = %v", err)
	}
	async, err := asyncBuilder.Dynamic().Build()
	if err != nil {
		t.Fatalf("Dynamic Build() error = %v", err)
	}
	t.Cleanup(func() {
		if err := async.StopGraceful(context.Background()); err != nil {
			t.Errorf("StopGraceful() error = %v", err)
		}
	})

	aapl, err := param.NewAsset("AAPL")
	if err != nil {
		t.Fatalf("NewAsset(AAPL) error = %v", err)
	}
	usd, err := param.NewAsset("USD")
	if err != nil {
		t.Fatalf("NewAsset(USD) error = %v", err)
	}
	accountID := param.NewAccountIDFromUint64(99224416)
	instrument := param.NewInstrument(aapl, usd)
	order := model.NewOrder()
	orderOperation := order.EnsureOperationView()
	orderOperation.SetAccountID(accountID)
	orderOperation.SetInstrument(instrument)
	orderOperation.SetSide(param.SideBuy)
	quantity, err := param.NewQuantityFromString("100")
	if err != nil {
		t.Fatalf("NewQuantityFromString(100) error = %v", err)
	}
	orderOperation.SetTradeAmount(param.NewQuantityTradeAmount(quantity))
	price, err := param.NewPriceFromString("185")
	if err != nil {
		t.Fatalf("NewPriceFromString(185) error = %v", err)
	}
	orderOperation.SetPrice(price)

	type state struct {
		report          model.ExecutionReport
		reservationLock pretrade.Lock
		instrument      param.Instrument
		accountID       param.AccountID
		adjustmentCount int
		settled         bool
		persisted       bool
	}
	var chainState *state

	runner := asyncengine.Chain(order, func(context.Context) (*state, error) {
		chainState = &state{
			accountID:  accountID,
			instrument: instrument,
		}
		return chainState, nil
	}).
		ExecutePreTrade(asyncengine.PreTradeHooks[*state]{
			OnRejected: func(
				context.Context,
				*state,
				[]reject.Reject,
			) error {
				return fmt.Errorf("pre-trade order was rejected")
			},
			OnReserved: func(
				_ context.Context,
				got *state,
				result asyncengine.OperationResult,
			) (asyncengine.Decision, error) {
				lock, err := result.Lock()
				if err != nil {
					return asyncengine.DecisionRollback, err
				}
				adjustments, err := result.AccountAdjustments()
				if err != nil {
					return asyncengine.DecisionRollback, err
				}
				got.reservationLock = lock
				got.adjustmentCount = len(adjustments)
				return asyncengine.DecisionCommit, nil
			},
		}).
		ApplyExecutionReport(asyncengine.ExecutionReportHooks[*state]{
			Report: func(
				_ context.Context,
				got *state,
			) (model.ExecutionReport, error) {
				report := model.NewExecutionReport()
				reportOperation := report.EnsureOperationView()
				reportOperation.SetAccountID(got.accountID)
				reportOperation.SetInstrument(got.instrument)
				reportOperation.SetSide(param.SideBuy)
				got.report = report
				return report, nil
			},
			OnSettled: func(
				_ context.Context,
				got *state,
				_ pretrade.PostTradeResult,
			) error {
				got.settled = true
				return nil
			},
		}).
		Then(func(_ context.Context, got *state) error {
			// Persist caller-owned metadata after the execution report settles.
			got.persisted = true
			return nil
		}).
		Finally(func(
			_ context.Context,
			got *state,
			outcome asyncengine.ChainOutcome,
		) error {
			if outcome.Status != asyncengine.ChainOutcomeCompleted {
				return fmt.Errorf("chain finished with %v", outcome.Status)
			}
			log.Printf("settled=%t persisted=%t", got.settled, got.persisted)
			return nil
		})

	chainFuture := runner.Run(context.Background(), async)
	// context.Background cannot be cancelled, so Await always yields a verdict
	// and ChainOutcomeUnknown is unreachable here. With a bounded context,
	// Unknown means only that the wait ended: the chain may still be running or
	// may already have finished. Re-await with another caller-controlled context
	// or use TryGet before interpreting the outcome.
	outcome, err := chainFuture.Await(context.Background())
	if outcome.Status == asyncengine.ChainOutcomeUnknown {
		t.Fatal("chain Await() returned no outcome with a non-cancellable context")
	}
	if err != nil {
		if outcome.RetryUnsafe {
			t.Fatalf("chain failed and must not be retried: %v", err)
		} else {
			t.Fatalf("chain failed before retry became unsafe: %v", err)
		}
	}
	log.Printf(
		"chain status=%v retryUnsafe=%t",
		outcome.Status,
		outcome.RetryUnsafe,
	)
	if chainState == nil {
		t.Fatal("chain State was not created")
	}
	if !chainState.settled || !chainState.persisted {
		t.Fatalf(
			"settled=%t persisted=%t, want true true",
			chainState.settled,
			chainState.persisted,
		)
	}
}

// Source: https://wiki.openpit.dev/Account-Blocking/ - Examples → Go
func TestExampleWikiAccountBlockUnblock(t *testing.T) {
	engine, err := NewEngineBuilder().
		FullSync().
		Builtin(policies.BuildOrderValidation()).
		Build()
	if err != nil {
		t.Fatalf("Build() error = %v", err)
	}
	defer engine.Stop()

	accounts := engine.Accounts()

	// Block account 99224416 - all subsequent pre-trade orders are rejected.
	accounts.Block(param.NewAccountIDFromUint64(99224416), "compliance hold")

	// Unblock account 99224416 - pre-trade orders are allowed again.
	accounts.Unblock(param.NewAccountIDFromUint64(99224416))

	// Block every current and future member of a group in one call.
	desk, err := param.NewAccountGroupIDFromUint32(7)
	if err != nil {
		t.Fatalf("NewAccountGroupIDFromUint32() error = %v", err)
	}
	if err := accounts.BlockGroup(desk, "desk suspended"); err != nil {
		t.Fatalf("BlockGroup() error = %v", err)
	}
	if err := accounts.UnblockGroup(desk); err != nil {
		t.Fatalf("UnblockGroup() error = %v", err)
	}
}

// Source: https://wiki.openpit.dev/Account-Groups/ - Examples → Go
func TestExampleWikiAccountGroupsRegisterAndRead(t *testing.T) {
	engine, err := NewEngineBuilder().
		FullSync().
		Builtin(policies.BuildOrderValidation()).
		Build()
	if err != nil {
		t.Fatalf("Build() error = %v", err)
	}
	defer engine.Stop()

	// Group two accounts under one compact identifier.
	accounts := engine.Accounts()
	hedgeBook, err := param.NewAccountGroupIDFromUint32(7)
	if err != nil {
		t.Fatalf("NewAccountGroupIDFromUint32() error = %v", err)
	}
	members := []param.AccountID{
		param.NewAccountIDFromUint64(10),
		param.NewAccountIDFromUint64(11),
	}
	if err := accounts.RegisterGroup(members, hedgeBook); err != nil {
		t.Fatalf("RegisterGroup() error = %v", err)
	}

	// Membership is readable by id, without enumerating the accounts.
	group, ok := accounts.GroupOf(param.NewAccountIDFromUint64(10)).Get()
	if !ok || group.String() != hedgeBook.String() {
		t.Fatalf("GroupOf(10) = (%v, %v), want (%v, true)", group, ok, hedgeBook)
	}
	if _, ok := accounts.GroupOf(param.NewAccountIDFromUint64(99)).Get(); ok {
		t.Fatalf("GroupOf(99) ok = true, want false")
	}

	// Removing the group is atomic too: every listed account must be a member.
	if err := accounts.UnregisterGroup(members, hedgeBook); err != nil {
		t.Fatalf("UnregisterGroup() error = %v", err)
	}
}

// Source: https://wiki.openpit.dev/Dynamic-Policy-Reconfiguration/
// - Retune a Built-in Policy
// This mirror is intentionally wider than the wiki snippet: it adds the test
// harness (t.Fatalf assertions, wikiExampleOrder) so the example runs. The
// snippet shows idiomatic return-error style; the mirror uses t.Fatalf for the
// same error paths. Keep the shared user-code flow in sync with the wiki.
func TestExampleWikiDynamicPolicyReconfigurationRateLimit(t *testing.T) {
	order := wikiExampleOrder(t, "1", "100")

	// Register the rate-limit policy through Builtin so the engine keeps a
	// handle to its settings; built-in policies are configurable by name.
	engine, err := NewEngineBuilder().
		NoSync().
		Builtin(
			policies.BuildRateLimit().BrokerBarriers(
				policies.RateLimitBrokerBarrier{
					Mode: reject.RuleModeReject,
					Limit: policies.RateLimit{
						MaxOrders: 5,
						Window:    60 * time.Second,
					},
				},
			),
		).
		Build()
	if err != nil {
		t.Fatalf("Build() error = %v", err)
	}
	defer engine.Stop()

	// The generous limit of 5 admits the first three orders.
	for i := 0; i < 3; i++ {
		reservation, rejects, err := engine.ExecutePreTrade(order)
		if err != nil {
			t.Fatalf("ExecutePreTrade() error = %v", err)
		}
		if rejects != nil {
			t.Fatalf("ExecutePreTrade() unexpected rejects: %v", rejects)
		}
		reservation.CommitAndClose()
	}

	// Tighten the broker limit to 2 at runtime, without rebuilding the engine.
	// Built-in policies register under their type name
	// (policies.RateLimitPolicyName).
	err = engine.Configure().RateLimit(
		policies.RateLimitPolicyName,
		[]policies.RateLimitBrokerBarrier{{
			Mode:  reject.RuleModeReject,
			Limit: policies.RateLimit{MaxOrders: 2, Window: 60 * time.Second},
		}},
		nil,
		nil,
		nil,
	)
	if err != nil {
		t.Fatalf("Configure().RateLimit() error = %v", err)
	}

	// The next order would have passed under the old limit of 5; the new limit
	// of 2 rejects it, proving the live policy reads the retuned value.
	_, rejects, err := engine.ExecutePreTrade(order)
	if err != nil {
		t.Fatalf("ExecutePreTrade() error = %v", err)
	}
	if len(rejects) != 1 {
		t.Fatalf("reject len = %d, want 1", len(rejects))
	}
	if rejects[0].Reason != "rate limit exceeded: broker barrier" {
		t.Fatalf("reject reason = %q, want %q",
			rejects[0].Reason, "rate limit exceeded: broker barrier")
	}
}

// --- Non-Mutating-Dry-Run: Custom Policy with Dry-Run Hooks ---

// MyCountingPolicy is a start-stage policy that counts real calls but
// provides a read-only dry-run variant that does not increment the counter.
type MyCountingPolicy struct {
	count int
}

func (*MyCountingPolicy) Close()                             {}
func (*MyCountingPolicy) Name() string                       { return "MyCountingPolicy" }
func (*MyCountingPolicy) PolicyGroupID() model.PolicyGroupID { return model.DefaultPolicyGroupID }

func (p *MyCountingPolicy) CheckPreTradeStart(
	_ pretrade.Context,
	_ model.Order,
) []reject.Reject {
	p.count++ // side effect: spends the real counter budget
	return nil
}

func (*MyCountingPolicy) PerformPreTradeCheck(
	_ pretrade.Context,
	_ model.Order,
	_ tx.Mutations,
	_ pretrade.Result,
) []reject.Reject {
	return nil
}

func (*MyCountingPolicy) ApplyExecutionReport(
	_ pretrade.PostTradeContext,
	_ model.ExecutionReport,
	_ pretrade.PostTradeAdjustments,
	_ pretrade.PostTradePnls,
) []reject.AccountBlock {
	return nil
}

func (*MyCountingPolicy) ApplyAccountAdjustment(
	_ accountadjustment.Context,
	_ param.AccountID,
	_ model.AccountAdjustment,
	_ tx.Mutations,
	_ pretrade.AccountOutcomes,
) (pretrade.PolicyAccountAdjustmentResult, []reject.Reject) {
	return pretrade.PolicyAccountAdjustmentResult{}, nil
}

// CheckPreTradeStartDryRun is the read-only variant: no counter increment.
func (*MyCountingPolicy) CheckPreTradeStartDryRun(
	_ pretrade.Context,
	_ model.Order,
) []reject.Reject {
	return nil // read current state without spending the budget
}

// PerformPreTradeCheckDryRun is the read-only variant.
func (*MyCountingPolicy) PerformPreTradeCheckDryRun(
	_ pretrade.Context,
	_ model.Order,
	_ tx.Mutations,
	_ pretrade.Result,
) []reject.Reject {
	return nil
}

// Source: https://wiki.openpit.dev/Non-Mutating-Dry-Run/
// - Read the Dry-Run Verdict
// This mirror is intentionally wider than the wiki snippet: it adds the test
// harness (t.Fatalf assertions, wikiExampleOrder) so the example runs. The
// snippet shows idiomatic return-error style; the mirror uses t.Fatalf for the
// same error paths. Keep the shared user-code flow in sync with the wiki.
func TestExampleWikiDryRunVerdict(t *testing.T) {
	order := wikiExampleOrder(t, "100", "185")

	engine, err := NewEngineBuilder().
		NoSync().
		Builtin(policies.BuildOrderValidation()).
		Build()
	if err != nil {
		t.Fatalf("Build() error = %v", err)
	}
	defer engine.Stop()

	report, err := engine.ExecutePreTradeDryRun(order)
	if err != nil {
		t.Fatalf("ExecutePreTradeDryRun() error = %v", err)
	}
	defer report.Close()

	reviews, err := report.Reviews()
	if err != nil {
		t.Fatalf("Reviews() error = %v", err)
	}
	pass, err := report.IsPass()
	if err != nil {
		t.Fatalf("IsPass() error = %v", err)
	}
	switch {
	case len(reviews) > 0:
		fmt.Println("order would require a human decision before sending")
	case pass:
		fmt.Println("order had no rejects or review marks in the simulation")
	default:
		rejects, err := report.Rejects()
		if err != nil {
			t.Fatalf("Rejects() error = %v", err)
		}
		for _, r := range rejects {
			t.Logf(
				"would reject by %s [%d]: %s (%s)",
				r.Policy,
				r.Code,
				r.Reason,
				r.Details,
			)
		}
		t.Fatal("expected dry-run to pass")
	}
}

// Source: https://wiki.openpit.dev/Non-Mutating-Dry-Run/
// - Use the Dry-Run Before a Real Call
// This mirror is intentionally wider than the wiki snippet: it adds the test
// harness (t.Fatalf assertions, wikiExampleOrder) so the example runs. The
// snippet shows idiomatic return-error style; the mirror uses t.Fatalf for the
// same error paths. Keep the shared user-code flow in sync with the wiki.
func TestExampleWikiDryRunBeforeRealCall(t *testing.T) {
	order := wikiExampleOrder(t, "100", "185")

	engine, err := NewEngineBuilder().
		NoSync().
		Builtin(policies.BuildOrderValidation()).
		Build()
	if err != nil {
		t.Fatalf("Build() error = %v", err)
	}
	defer engine.Stop()

	// Probe without spending any budget or creating any reservation.
	probe, err := engine.ExecutePreTradeDryRun(order)
	if err != nil {
		t.Fatalf("ExecutePreTradeDryRun() error = %v", err)
	}
	defer probe.Close()

	pass, err := probe.IsPass()
	if err != nil {
		t.Fatalf("IsPass() error = %v", err)
	}
	if !pass {
		return // would have been rejected - skip the real call
	}

	// The real call now runs with fresh state; the probe had no effect.
	reservation, rejects, err := engine.ExecutePreTrade(order)
	if err != nil {
		t.Fatalf("ExecutePreTrade() error = %v", err)
	}
	if rejects != nil {
		t.Fatalf("ExecutePreTrade() unexpected rejects: %v", rejects)
	}
	defer reservation.Close()
	reservation.Commit()
}

// Source: https://wiki.openpit.dev/Non-Mutating-Dry-Run/
// - Read-Only Custom Start-Stage Hook
// This mirror is intentionally wider than the wiki snippet: it defines the
// full MyCountingPolicy type above (the snippet shows only the hook methods)
// and adds assertions proving the dry-run does not increment the counter.
// Keep the shared user-code flow in sync with the wiki.
func TestExampleWikiDryRunCustomPolicyHook(t *testing.T) {
	order := wikiExampleOrder(t, "10", "100")

	policy := &MyCountingPolicy{}
	engine, err := NewEngineBuilder().
		NoSync().
		PreTrade(policy).
		Build()
	if err != nil {
		t.Fatalf("Build() error = %v", err)
	}
	defer engine.Stop()

	// Dry-run must not increment the counter.
	probe, err := engine.ExecutePreTradeDryRun(order)
	if err != nil {
		t.Fatalf("ExecutePreTradeDryRun() error = %v", err)
	}
	defer probe.Close()

	pass, err := probe.IsPass()
	if err != nil {
		t.Fatalf("IsPass() error = %v", err)
	}
	if !pass {
		t.Fatalf("dry-run unexpected reject")
	}
	if policy.count != 0 {
		t.Fatalf("dry-run incremented counter: want 0, got %d", policy.count)
	}

	// Real call increments.
	reservation, rejects, err := engine.ExecutePreTrade(order)
	if err != nil {
		t.Fatalf("ExecutePreTrade() error = %v", err)
	}
	if rejects != nil {
		t.Fatalf("ExecutePreTrade() unexpected rejects: %v", rejects)
	}
	reservation.CommitAndClose()
	if policy.count != 1 {
		t.Fatalf("real call counter: want 1, got %d", policy.count)
	}
}

// Source: https://wiki.openpit.dev/Dynamic-Policy-Reconfiguration/
// - Spot Funds: Global Limit Mode
// This mirror is intentionally wider than the wiki snippet: it adds the test
// harness (t.Fatalf assertions, wikiExampleOrder and wikiSeedBalanceAdjustment)
// so the example runs. Keep the shared user-code flow in sync with the wiki.
func TestExampleWikiSpotFundsGlobalLimitMode(t *testing.T) {
	engine, err := NewEngineBuilder().
		NoSync().
		Builtin(policies.BuildSpotFunds()).
		Build()
	if err != nil {
		t.Fatalf("Build() error = %v", err)
	}
	defer engine.Stop()

	accountID := param.NewAccountIDFromUint64(99224416)
	// Seed 1 000 USD - not enough for 10 AAPL @ 200 (= 2 000 notional).
	seed := wikiSeedBalanceAdjustment(t, "1000")
	if result, err := engine.ApplyAccountAdjustment(
		accountID, []model.AccountAdjustment{seed},
	); err != nil {
		t.Fatalf("ApplyAccountAdjustment() error = %v", err)
	} else if result.BatchError.IsSet() {
		t.Fatalf("ApplyAccountAdjustment() unexpected rejects: %v", result.BatchError)
	}

	order := wikiExampleOrder(t, "10", "200")

	// Default Enforce: 2 000 notional exceeds 1 000 available - rejected.
	_, rejects, err := engine.ExecutePreTrade(order)
	if err != nil {
		t.Fatalf("ExecutePreTrade() error = %v", err)
	}
	if len(rejects) == 0 {
		t.Fatalf("ExecutePreTrade(): expected InsufficientFunds rejection")
	}
	if rejects[0].Reason != "spot funds insufficient" {
		t.Fatalf("Reason = %q, want %q", rejects[0].Reason, "spot funds insufficient")
	}

	// Switch to TrackOnly: the same order now passes and reserves against deficit.
	if err := engine.Configure().SpotFundsGlobalLimitMode(
		policies.SpotFundsPolicyName,
		policies.SpotFundsLimitModeTrackOnly,
	); err != nil {
		t.Fatalf("SpotFundsGlobalLimitMode(TrackOnly) error = %v", err)
	}
	reservation, rejects, err := engine.ExecutePreTrade(order)
	if err != nil {
		t.Fatalf("ExecutePreTrade() error = %v", err)
	}
	if rejects != nil {
		t.Fatalf("ExecutePreTrade() unexpected rejects after TrackOnly: %v", rejects)
	}
	reservation.CommitAndClose() // available: 1 000 - 2 000 = -1 000

	// Restore Enforce: available is negative - still rejected.
	if err := engine.Configure().SpotFundsGlobalLimitMode(
		policies.SpotFundsPolicyName,
		policies.SpotFundsLimitModeEnforce,
	); err != nil {
		t.Fatalf("SpotFundsGlobalLimitMode(Enforce) error = %v", err)
	}
	_, rejects, err = engine.ExecutePreTrade(order)
	if err != nil {
		t.Fatalf("ExecutePreTrade() error = %v", err)
	}
	if len(rejects) == 0 {
		t.Fatalf("ExecutePreTrade(): expected InsufficientFunds rejection after Enforce restore")
	}
	if rejects[0].Reason != "spot funds insufficient" {
		t.Fatalf("Reason = %q, want %q", rejects[0].Reason, "spot funds insufficient")
	}
}

// Source: https://wiki.openpit.dev/Dynamic-Policy-Reconfiguration/
// - Spot Funds: Per-Account Limit Mode
// This mirror is intentionally wider than the wiki snippet: it adds the test
// harness (t.Fatalf assertions, wikiExampleOrder and wikiSeedBalanceAdjustment)
// so the example runs. Keep the shared user-code flow in sync with the wiki.
func TestExampleWikiSpotFundsPerAccountLimitMode(t *testing.T) {
	engine, err := NewEngineBuilder().
		NoSync().
		Builtin(policies.BuildSpotFunds()).
		Build()
	if err != nil {
		t.Fatalf("Build() error = %v", err)
	}
	defer engine.Stop()

	accountID := param.NewAccountIDFromUint64(99224416)
	// Seed 1 000 USD - not enough for 10 AAPL @ 200 (= 2 000 notional).
	seed := wikiSeedBalanceAdjustment(t, "1000")
	if result, err := engine.ApplyAccountAdjustment(
		accountID, []model.AccountAdjustment{seed},
	); err != nil {
		t.Fatalf("ApplyAccountAdjustment() error = %v", err)
	} else if result.BatchError.IsSet() {
		t.Fatalf("ApplyAccountAdjustment() unexpected rejects: %v", result.BatchError)
	}

	order := wikiExampleOrder(t, "10", "200")

	// Global Enforce: under-funded buy is rejected.
	_, rejects, err := engine.ExecutePreTrade(order)
	if err != nil {
		t.Fatalf("ExecutePreTrade() error = %v", err)
	}
	if len(rejects) == 0 {
		t.Fatalf("ExecutePreTrade(): expected InsufficientFunds rejection")
	}
	if rejects[0].Reason != "spot funds insufficient" {
		t.Fatalf("Reason = %q, want %q", rejects[0].Reason, "spot funds insufficient")
	}

	// Pin this account to TrackOnly: per-account override wins over global
	// Enforce.
	if err := engine.Configure().SpotFundsAccountLimitMode(
		policies.SpotFundsPolicyName,
		accountID,
		optional.Some(policies.SpotFundsLimitModeTrackOnly),
	); err != nil {
		t.Fatalf("SpotFundsAccountLimitMode(Some(TrackOnly)) error = %v", err)
	}
	reservation, rejects, err := engine.ExecutePreTrade(order)
	if err != nil {
		t.Fatalf("ExecutePreTrade() error = %v", err)
	}
	if rejects != nil {
		t.Fatalf("ExecutePreTrade() unexpected rejects after per-account TrackOnly: %v", rejects)
	}
	reservation.CommitAndClose() // reservation recorded despite insufficient funds

	// Clear the per-account override: cascade falls back to global Enforce.
	if err := engine.Configure().SpotFundsAccountLimitMode(
		policies.SpotFundsPolicyName,
		accountID,
		optional.None[policies.SpotFundsLimitMode](),
	); err != nil {
		t.Fatalf("SpotFundsAccountLimitMode(None) error = %v", err)
	}
	_, rejects, err = engine.ExecutePreTrade(order)
	if err != nil {
		t.Fatalf("ExecutePreTrade() error = %v", err)
	}
	if len(rejects) == 0 {
		t.Fatalf("ExecutePreTrade(): expected InsufficientFunds rejection after pin cleared")
	}
	if rejects[0].Reason != "spot funds insufficient" {
		t.Fatalf("Reason = %q, want %q", rejects[0].Reason, "spot funds insufficient")
	}
}

// Source: https://wiki.openpit.dev/Dynamic-Policy-Reconfiguration/
// - Force-set Accumulated P&L
// This mirror is intentionally wider than the wiki snippet: it adds the test
// harness (t.Fatalf assertions, wikiExampleOrder and the account it carries) so
// the example runs. The snippet shows idiomatic return-error style; the mirror
// uses t.Fatalf for the same error paths. Keep the shared user-code flow in
// sync with the wiki.
func TestExampleWikiDynamicPolicyReconfigurationSetAccountPnl(t *testing.T) {
	order := wikiExampleOrder(t, "1", "100")
	account := param.NewAccountIDFromUint64(99224416)

	usd, err := param.NewAsset("USD")
	if err != nil {
		t.Fatalf("NewAsset(USD) error = %v", err)
	}
	lowerBound, err := param.NewPnlFromString("-100")
	if err != nil {
		t.Fatalf("NewPnlFromString(-100) error = %v", err)
	}

	// Register the kill-switch policy through Builtin so the engine keeps a
	// handle to its accumulator; built-in policies are configurable by name.
	engine, err := NewEngineBuilder().
		NoSync().
		Builtin(
			policies.BuildPnlBoundsKillSwitch().BrokerBarriers(
				policies.PnlBoundsBrokerBarrier{
					SettlementAsset: usd,
					LowerBound:      optional.Some(lowerBound),
				},
			),
		).
		Build()
	if err != nil {
		t.Fatalf("Build() error = %v", err)
	}
	defer engine.Stop()

	// With no P&L history the order passes against the lower bound of -100.
	reservation, rejects, err := engine.ExecutePreTrade(order)
	if err != nil {
		t.Fatalf("ExecutePreTrade() error = %v", err)
	}
	if rejects != nil {
		t.Fatalf("ExecutePreTrade() unexpected rejects: %v", rejects)
	}
	reservation.CommitAndClose()

	// Force-set the account's accumulated P&L to -150 USD, below the bound.
	// Built-in policies register under their type name
	// (policies.PnlBoundsKillSwitchPolicyName).
	forced, err := param.NewPnlFromString("-150")
	if err != nil {
		t.Fatalf("NewPnlFromString(-150) error = %v", err)
	}
	err = engine.Configure().SetAccountPnl(
		policies.PnlBoundsKillSwitchPolicyName,
		account,
		usd,
		forced,
	)
	if err != nil {
		t.Fatalf("Configure().SetAccountPnl() error = %v", err)
	}

	// The next order for that account breaches the lower bound and is rejected;
	// the breach also latches an engine-level block on the account.
	_, rejects, err = engine.ExecutePreTrade(order)
	if err != nil {
		t.Fatalf("ExecutePreTrade() error = %v", err)
	}
	if len(rejects) != 1 {
		t.Fatalf("reject len = %d, want 1", len(rejects))
	}
	if rejects[0].Reason != "pnl kill switch triggered: broker barrier" {
		t.Fatalf("reject reason = %q, want %q",
			rejects[0].Reason, "pnl kill switch triggered: broker barrier")
	}
}
