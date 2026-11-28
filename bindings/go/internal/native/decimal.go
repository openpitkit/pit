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

package native

/*
#include "openpit.h"
*/
import "C"

import (
	"math/big"

	"github.com/shopspring/decimal"
)

const decimalMantissaBits = 64 // width of each native mantissa half

// NewDecimalFromNative constructs a decimal from a native decimal.
func NewDecimalFromNative(source ParamDecimal) decimal.Decimal {
	mantissa := big.NewInt(int64(source.mantissa_hi))
	mantissa.Lsh(mantissa, decimalMantissaBits)
	mantissa.Add(mantissa, new(big.Int).SetUint64(uint64(source.mantissa_lo)))
	return decimal.NewFromBigInt(mantissa, -int32(source.scale))
}
