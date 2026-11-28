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

// ruleid: money-no-float-go-api, money-no-float-go-native, financial-value-must-use-domain-type-go
func NewPriceFromFloat(v float64) (Price, error) {
	nativeValue, err := native.CreateParamPriceFromF64(v)
	if err != nil {
		return Price{}, err
	}
	return NewPriceFromHandle(nativeValue), nil
}

// ruleid: money-no-float-go-api, money-no-float-go-native, financial-value-must-use-domain-type-go
func NewPriceFromFloatRounded(v float64, scale uint32, strategy RoundingStrategy) (Price, error) {
	nativeValue, err := native.CreateParamPriceFromF64Rounded(v, scale, strategy.native())
	if err != nil {
		return Price{}, err
	}
	return NewPriceFromHandle(nativeValue), nil
}

// ruleid: money-no-float-go-api, financial-value-must-use-domain-type-go, money-no-float-go-native
func (v Price) Float() float64 {
	return newParamValueOrPanic(native.ParamPriceToF64(v.native))
}

// ruleid: money-no-float-go-api, money-no-float-go-native
func (v Price) Float32() float32 { return 0 }

// ruleid: money-no-float-go-api, financial-value-must-use-domain-type-go, money-no-float-go-native
func (v Price) CheckedMulFloat(scalar float64) (Price, error) {
	result, err := native.ParamPriceCheckedMulF64(v.native, scalar)
	if err != nil {
		return Price{}, err
	}
	return NewPriceFromHandle(result), nil
}

// ruleid: money-no-float-go-api, financial-value-must-use-domain-type-go, money-no-float-go-native
func (v Price) CheckedDivFloat(divisor float64) (Price, error) {
	result, err := native.ParamPriceCheckedDivF64(v.native, divisor)
	if err != nil {
		return Price{}, err
	}
	return NewPriceFromHandle(result), nil
}

// ruleid: money-no-float-go-api, financial-value-must-use-domain-type-go, money-no-float-go-native
func (v Price) CheckedRemFloat(divisor float64) (Price, error) {
	result, err := native.ParamPriceCheckedRemF64(v.native, divisor)
	if err != nil {
		return Price{}, err
	}
	return NewPriceFromHandle(result), nil
}

// ruleid: money-no-float-go-api, money-no-float-go-native, financial-value-must-use-domain-type-go
func CreateParamPriceFromF64(v float64) (ParamPrice, error) {
	var result ParamPrice
	var paramErr ParamErrorHandle
	if !C.openpit_create_param_price_from_f64(
		C.double(v), &result,
		C.OpenPitOutParamError(&paramErr),
	) {
		return result,
			consumeParamError(paramErr, "openpit_create_param_price_from_f64 failed")
	}
	return result, nil
}

// ruleid: money-no-float-go-api, money-no-float-go-native, financial-value-must-use-domain-type-go
func CreateParamPriceFromF64Rounded(
	v float64,
	scale uint32,
	strategy ParamRoundingStrategy,
) (ParamPrice, error) {
	var result ParamPrice
	var paramErr ParamErrorHandle
	if !C.openpit_create_param_price_from_f64_rounded(
		C.double(v),
		C.uint32_t(scale),
		strategy,
		&result,
		C.OpenPitOutParamError(&paramErr),
	) {
		return result,
			consumeParamError(paramErr, "openpit_create_param_price_from_f64_rounded failed")
	}
	return result, nil
}

// ruleid: money-no-float-go-api, money-no-float-go-native
func ParamPriceToF64(value ParamPrice) (float64, error) {
	var out C.double
	var paramErr ParamErrorHandle
	if !C.openpit_param_price_to_f64(
		value, &out,
		C.OpenPitOutParamError(&paramErr),
	) {
		return 0, consumeParamError(paramErr, "openpit_param_price_to_f64 failed")
	}
	return float64(out), nil
}

// ruleid: money-no-float-go-api, money-no-float-go-native, financial-value-must-use-domain-type-go
func ParamPriceCheckedMulF64(value ParamPrice, scalar float64) (ParamPrice, error) {
	var out ParamPrice
	var paramErr ParamErrorHandle
	if !C.openpit_param_price_checked_mul_f64(
		value,
		C.double(scalar),
		&out,
		C.OpenPitOutParamError(&paramErr),
	) {
		return out, consumeParamError(paramErr, "openpit_param_price_checked_mul_f64 failed")
	}
	return out, nil
}

// ruleid: money-no-float-go-api, money-no-float-go-native, financial-value-must-use-domain-type-go
func ParamPriceCheckedDivF64(value ParamPrice, divisor float64) (ParamPrice, error) {
	var out ParamPrice
	var paramErr ParamErrorHandle
	if !C.openpit_param_price_checked_div_f64(
		value,
		C.double(divisor),
		&out,
		C.OpenPitOutParamError(&paramErr),
	) {
		return out, consumeParamError(paramErr, "openpit_param_price_checked_div_f64 failed")
	}
	return out, nil
}

// ruleid: money-no-float-go-api, money-no-float-go-native, financial-value-must-use-domain-type-go
func ParamPriceCheckedRemF64(value ParamPrice, divisor float64) (ParamPrice, error) {
	var out ParamPrice
	var paramErr ParamErrorHandle
	if !C.openpit_param_price_checked_rem_f64(
		value,
		C.double(divisor),
		&out,
		C.OpenPitOutParamError(&paramErr),
	) {
		return out, consumeParamError(paramErr, "openpit_param_price_checked_rem_f64 failed")
	}
	return out, nil
}

// ok: money-no-float-go-api, money-no-float-go-native
func NewLeverageFromFloat32(multiplier float32) (Leverage, error) {
	return Leverage{}, nil
}

// ok: money-no-float-go-api, money-no-float-go-native
func (v Leverage) Value() float32 { return 1 }

// ruleid: money-no-float-go-api, financial-value-must-use-domain-type-go, money-no-float-go-native
func (v Leverage) CalculateMarginRequired(notional float64) (Notional, error) {
	return Notional{}, nil
}

// ruleid: money-no-float-go-api, money-no-float-go-native, financial-value-must-use-domain-type-go
func ParamLeverageCalculateMarginRequired(value ParamLeverage, notional float64) (ParamNotional, error) {
	return ParamNotional{}, nil
}

// ruleid: money-no-float-go-api, money-no-float-go-native, financial-value-must-use-domain-type-go
func ParamNotionalCheckedMulF64(value ParamNotional, scalar float64) (ParamNotional, error) {
	return ParamNotional{}, nil
}

// ok: money-no-float-go-api, money-no-float-go-native
func nonMoneyTemperature(v float32) float32 { return v }

// ok: money-no-float-go-api, money-no-float-go-native
func NewPriceFromInt64(v int64) (Price, error) {
	return NewPriceFromHandle(native.CreateParamPriceFromInt64(v)), nil
}

// ok: money-no-float-go-api, money-no-float-go-native
func NewPriceFromUint64(v uint64) (Price, error) {
	return NewPriceFromHandle(native.CreateParamPriceFromUint64(v)), nil
}

// ok: money-no-float-go-api, money-no-float-go-native
func NewPriceFromString(v string) (Price, error) {
	return NewPriceFromHandle(native.CreateParamPriceFromString(v)), nil
}

// ok: money-no-float-go-api, money-no-float-go-native
func (v Price) Decimal() Decimal { return NewDecimal(125, 2) }

// ok: money-no-float-go-api, money-no-float-go-native
func (v Price) CheckedMulInt(scalar int64) (Price, error) {
	return NewPriceFromHandle(native.ParamPriceCheckedMulI64(v.native, scalar)), nil
}

// ok: money-no-float-go-api, money-no-float-go-native
func (v Price) CheckedRemUint(divisor uint64) (Price, error) {
	return NewPriceFromHandle(native.ParamPriceCheckedRemU64(v.native, divisor)), nil
}
