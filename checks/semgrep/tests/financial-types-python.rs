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

// Removed PyO3 methods retain their macro context.
macro_rules! impl_decimal_pymethods {
    ($domain:ty, $py_name:literal) => {
        impl $domain {
            // ruleid: money-no-float-python-binding
            fn from_float(value: &Bound<'_, PyAny>) -> PyResult<Self> {
                Ok(Self {
                    // ruleid: money-no-float-python-binding
                    inner: <$domain>::from_f64(python_float(value, $py_name)?)
                        .map_err(create_param_error)?,
                })
            }

            // ruleid: money-no-float-python-binding
            fn from_float_rounded(
                value: &Bound<'_, PyAny>,
                scale: u32,
                strategy: &str,
            ) -> PyResult<Self> {
                Ok(Self {
                    inner: <$domain>::from_f64_rounded(
                        // ruleid: money-no-float-python-binding
                        python_float(value, $py_name)?,
                        scale,
                        parse_rounding_strategy(strategy)?,
                    )
                    .map_err(create_param_error)?,
                })
            }

            // ruleid: money-no-float-python-binding
            fn __float__(&self) -> PyResult<f64> {
                self.inner.to_decimal().to_f64().ok_or_else(|| {
                    PyValueError::new_err(format!("{} cannot be represented as float", $py_name))
                })
            }
        }
    };
}

enum ScalarOperand {
    I64(i64),
    U64(u64),
    // ruleid: money-no-float-python-binding
    F64(f64),
}

fn extract_scalar_operand(value: &Bound<'_, PyAny>) -> PyResult<Option<ScalarOperand>> {
    if value.extract::<bool>().is_ok() {
        return Ok(None);
    }

    if is_decimal_param_type(value)? {
        return Ok(None);
    }

    if value.is_instance_of::<PyInt>() {
        if let Ok(number) = value.extract::<i64>() {
            return Ok(Some(ScalarOperand::I64(number)));
        }
        if let Ok(number) = value.extract::<u64>() {
            if let Ok(number_i64) = i64::try_from(number) {
                return Ok(Some(ScalarOperand::I64(number_i64)));
            }
            return Ok(Some(ScalarOperand::U64(number)));
        }
        return Err(create_param_error_with_code(
            "integer operand is out of range for i64/u64".to_owned(),
            ErrorCode::Overflow,
        ));
    }

    if is_python_decimal(value)? {
        return Ok(None);
    }

    // ruleid: money-no-float-python-binding
    if let Some(number) = extract_python_float(value)? {
        // ruleid: money-no-float-python-binding
        return Ok(Some(ScalarOperand::F64(number)));
    }

    Ok(None)
}

fn __mul__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    let py = other.py();
    if let Some(scalar) = extract_scalar_operand(other)? {
        let result = match scalar {
            ScalarOperand::I64(v) => self.inner.checked_mul_i64(v).map_err(create_param_error)?,
            ScalarOperand::U64(v) => self.inner.checked_mul_u64(v).map_err(create_param_error)?,
            // ruleid: money-no-float-python-binding
            ScalarOperand::F64(v) => self
                .inner
                // ruleid: money-no-float-python-binding
                .checked_mul_f64(v)
                .map_err(create_param_error)?,
        };
        return Ok(Py::new(py, Self { inner: result })?.into_any());
    }
    Ok(py.NotImplemented().into())
}

macro_rules! define_typed_decimal_input_parser {
    ($fn_name:ident, $parse_fn:ident) => {
        fn $fn_name(value: &Bound<'_, PyAny>) -> PyResult<Price> {
            // ruleid: money-no-float-python-binding
            if let Some(number) = extract_python_float(value)? {
                return $parse_fn(&format!("{number}"));
            }
            Err(PyTypeError::new_err("invalid price"))
        }
    };
}

// ok: money-no-float-python-binding
impl PyLeverage {
    #[new]
    fn new(value: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: parse_leverage_input(value)?,
        })
    }

    #[staticmethod]
    fn from_int(value: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: parse_leverage_integer(value)?
                .ok_or_else(|| PyTypeError::new_err("Leverage.from_int expects an integer"))?,
        })
    }

    #[staticmethod]
    // ok: money-no-float-python-binding
    fn from_float(value: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: Leverage::from_f64(python_float(value, "leverage")?)
                .map_err(create_param_error)?,
        })
    }

    #[getter]
    // ok: money-no-float-python-binding
    fn value(&self) -> f64 {
        f64::from(self.inner.raw()) / f64::from(Leverage::SCALE)
    }

    #[pyo3(signature = (notional))]
    fn calculate_margin_required(&self, notional: &Bound<'_, PyAny>) -> PyResult<PyNotional> {
        // ruleid: money-no-float-python-binding
        let notional = python_float(notional, "notional")?;
        Ok(PyNotional {
            inner: self
                .inner
                .calculate_margin_required(notional)
                .map_err(create_param_error)?,
        })
    }

    fn __repr__(&self) -> String {
        format!("Leverage(value={:?})", self.value())
    }
}

// ok: money-no-float-python-binding
fn python_float(value: &Bound<'_, PyAny>, type_name: &str) -> PyResult<f64> {
    if value.extract::<bool>().is_ok() {
        return Err(PyTypeError::new_err(format!(
            "{type_name} float must not be a bool"
        )));
    }

    value.extract::<f64>()
}

// ok: money-no-float-python-binding
fn extract_python_float(value: &Bound<'_, PyAny>) -> PyResult<Option<f64>> {
    if !value.is_instance_of::<PyFloat>() {
        return Ok(None);
    }
    value.extract::<f64>().map(Some)
}

// ok: money-no-float-python-binding
fn parse_leverage_input(value: &Bound<'_, PyAny>) -> PyResult<Leverage> {
    if value.extract::<bool>().is_ok() || is_python_decimal(value)? {
        return Err(PyTypeError::new_err(
            "leverage must be openpit.param.Leverage, int, or float",
        ));
    }

    if let Ok(value) = value.extract::<PyRef<'_, PyLeverage>>() {
        return Ok(value.inner);
    }

    if let Some(leverage) = parse_leverage_integer(value)? {
        return Ok(leverage);
    }

    if let Some(value) = extract_python_float(value)? {
        return Leverage::from_f64(value).map_err(create_param_error);
    }

    Err(PyTypeError::new_err(
        "leverage must be openpit.param.Leverage, int, or float",
    ))
}

fn exact_money(value: &Bound<'_, PyAny>, inner: Price) -> PyResult<()> {
    // ok: money-no-float-python-binding
    if value.is_instance_of::<PyFloat>() {
        return Err(PyTypeError::new_err("integer required"));
    }
    // ok: money-no-float-python-binding
    let _ = inner.checked_mul_i64(2);
    // ok: money-no-float-python-binding
    let _ = inner.checked_div_u64(2);
    // ok: money-no-float-python-binding
    let _ = inner.checked_rem_i64(2);
    // ok: money-no-float-python-binding
    let _ = Price::from_str("1.25");
    // ok: money-no-float-python-binding
    let _ = Price::new(rust_decimal::Decimal::ONE);
    Ok(())
}

fn module_constants(module: &Bound<'_, PyModule>) -> PyResult<()> {
    // ok: money-no-float-python-binding
    module.add("_LEVERAGE_STEP", 1.0 / f64::from(Leverage::SCALE))?;
    Ok(())
}

// ok: money-no-float-python-binding
const CONTINUED_MESSAGE: &str = "decimal text or an integer number that fits in 64 bits; \
                               pass any other number as a string";

impl PyPrice {
    // ruleid: money-no-float-python-binding
    fn __float__(&self) -> PyResult<f64> {
        self.inner.to_decimal().to_f64().ok_or_else(|| {
            PyValueError::new_err(format!("{} cannot be represented as float", $py_name))
        })
    }
}

// ok: money-no-float-python-binding
const AFTER_CONTINUATION: &str = "exact text";
