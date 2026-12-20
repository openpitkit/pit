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

package accountadjustment_test

import (
	"runtime"
	"testing"

	"go.openpit.dev/openpit/accountadjustment"
	"go.openpit.dev/openpit/param"
	"go.openpit.dev/openpit/pkg/optional"
)

func TestShortProceedsCostBasisRoundTrip(t *testing.T) {
	currency, err := param.NewAsset("EUR")
	if err != nil {
		t.Fatal(err)
	}
	cost, err := param.NewCashFlowFromString("-332")
	if err != nil {
		t.Fatal(err)
	}
	for _, basis := range []optional.Option[param.CashFlow]{optional.Some(cost), optional.None[param.CashFlow]()} {
		source := accountadjustment.AccountOutcomeEntry{
			Asset: currency,
			ShortProceeds: optional.Some(accountadjustment.ShortProceedsOutcome{
				Currency: currency, CostBasis: basis,
			}),
		}
		got := accountadjustment.NewAccountOutcomeEntryFromHandle(source.NewHandle()).ShortProceeds.MustGet()
		runtime.KeepAlive(source)
		if got.CostBasis.IsSet() != basis.IsSet() {
			t.Fatalf("cost presence = %v, want %v", got.CostBasis, basis)
		}
		if value, ok := basis.Get(); ok && !got.CostBasis.MustGet().Equal(value) {
			t.Fatalf("cost = %v, want %v", got.CostBasis, basis)
		}
	}
}
