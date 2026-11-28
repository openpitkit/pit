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

#![allow(unexpected_cfgs)]
#![allow(clippy::useless_conversion)]

use std::cell::{Cell, RefCell};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::thread_local;
use std::time::Duration;

use openpit::marketdata::QuoteResolution;
use openpit::param::{AccountGroupId, AccountGroupIdError, DEFAULT_ACCOUNT_GROUP};
use openpit::param::{
    AccountId, AdjustmentAmount, Asset, CashFlow, Fee, Leverage, MonetaryAmount, Notional, Pnl,
    PositionEffect, PositionMode, PositionSide, PositionSize, Price, Quantity, RoundingStrategy,
    Side, Trade, TradeAmount, Volume,
};
use openpit::pretrade::policies::OrderValidationPolicy;
use openpit::pretrade::policies::PnlBoundsAccountAssetBarrier;
use openpit::pretrade::policies::PnlBoundsAccountAssetBarrierUpdate;
use openpit::pretrade::policies::PnlBoundsBrokerBarrier;
use openpit::pretrade::policies::PnlBoundsKillSwitchPolicy;
use openpit::pretrade::policies::PnlBoundsKillSwitchSettings;
use openpit::pretrade::policies::SpotFundsPnlBoundsAccountBarrier;
use openpit::pretrade::policies::SpotFundsPnlBoundsAccountGroupBarrier;
use openpit::pretrade::policies::SpotFundsPnlBoundsBarrier;
use openpit::pretrade::policies::SpotFundsPolicy;
use openpit::pretrade::policies::SpotFundsSettings;
use openpit::pretrade::policies::{
    OrderSizeAccountAssetBarrier, OrderSizeAssetBarrier, OrderSizeLimit, OrderSizeLimitPolicy,
    OrderSizeLimitSettings,
};
use openpit::pretrade::policies::{
    RateLimit, RateLimitAccountAssetBarrier, RateLimitAccountBarrier, RateLimitAssetBarrier,
    RateLimitBrokerBarrier, RateLimitPolicy, RateLimitSettings,
};
use openpit::pretrade::policies::{
    ReviewRuleAccountGroupRule, ReviewRuleAccountRule, ReviewRuleInstruments, ReviewRulePolicy,
    ReviewRulePolicyError, ReviewRuleSettings,
};
use openpit::pretrade::PostTradeContext;
use openpit::pretrade::{
    DropCopyOperation, DropCopyStartMutationRecorder, PolicyAccountAdjustmentResult,
    PolicyPreTradeResult, PreTradeContext, PreTradeDryRunReport, PreTradeLock, PreTradePolicy,
    PreTradeRequest, PreTradeReservation, Reject, RejectCode, RejectScope, Rejects, RuleMode,
};
use openpit::storage::StorageBuilder;
use openpit::AccountAdjustmentContext;
use openpit::{
    AccountAdjustmentOutcome, AccountAdjustmentShortProceeds, AccountOutcomeEntry,
    AccountPnlOutcome, Engine, EngineBuildError, EngineBuilder, Instrument, Mutation, Mutations,
    OutcomeAmount, PnlHaltReason, PnlOutcome, PnlOutcomeAmount, PnlState, PostTradeResult,
    ShortProceedsOutcome,
};
use openpit::{AccountGroupError, Accounts, Configurator, PolicyGroupId, DEFAULT_POLICY_GROUP_ID};
use openpit::{
    ConfigureError, InstrumentId, MarketDataBuilder, MarketDataService, Quote, QuoteTtl,
    ReferenceBook, ReferenceBookRegistrationError as CoreReferenceBookRegistrationError,
    SettlementLag, SettlementScheme, SettlementUnit, SpotFundsLimitMode, SpotFundsMarketData,
    SpotFundsOverride, SpotFundsOverrideTarget, SpotFundsPricingSource,
    UnknownReferenceBookInstrumentId as CoreUnknownReferenceBookInstrumentId,
};
use openpit_interop::{
    AccountAdjustmentAmountAccess, AccountAdjustmentBoundsAccess, AccountAdjustmentOperationAccess,
    EngineHandle, EngineLocking, ExecutionReportFillAccess, ExecutionReportOperationAccess,
    ExecutionReportPositionImpactAccess, FinancialImpactAccess, OrderMarginAccess,
    OrderOperationAccess, OrderPositionAccess, OrderReviewAccess,
    PopulatedAccountAdjustmentOperation, PopulatedAccountPnlOperation, PopulatedBalanceOperation,
    PopulatedExecutionReportFill, PopulatedExecutionReportOperation,
    PopulatedExecutionReportPositionImpact, PopulatedFinancialImpact, PopulatedOrderMargin,
    PopulatedOrderOperation, PopulatedOrderPosition, PopulatedOrderReview,
    PopulatedPositionOperation, SyncMode,
};
use pyo3::basic::CompareOp;
use pyo3::create_exception;
use pyo3::exceptions::{PyAttributeError, PyException, PyRuntimeError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyInt, PyModule, PyString};
use rust_decimal::prelude::ToPrimitive;

create_exception!(openpit, RejectError, PyException);
create_exception!(openpit, ParamError, PyValueError);
create_exception!(openpit, MarketDataError, PyException);
create_exception!(openpit, UnknownInstrument, MarketDataError);
create_exception!(openpit, QuoteUnavailable, MarketDataError);
create_exception!(openpit, QuoteExpired, MarketDataError);
create_exception!(openpit, AlreadyRegistered, PyException);
create_exception!(openpit, RegistrationError, PyException);
create_exception!(openpit, UnknownInstrumentId, PyException);
create_exception!(openpit, ReferenceBookRegistrationError, PyException);
create_exception!(openpit, UnknownReferenceBookInstrumentId, PyException);
create_exception!(openpit, AccountGroupRegistrationError, PyException);
create_exception!(openpit, AccountBlockError, PyException);
create_exception!(openpit, PolicyConfigureError, PyException);

thread_local! {
    /// The innermost operation's Python callback failure and mutation-origin
    /// tag.
    ///
    /// The core traits report a policy failure as a sentinel reject and cannot
    /// carry a `PyErr`, so the exception is parked here until the operation
    /// that invoked the callback can re-raise it. Each scope saves the
    /// enclosing state and restores it before releasing any exception to
    /// Python.
    /// Outer None means no operation; Some(None) means no failure yet.
    static PY_CALLBACK_ERRORS: Cell<Option<Option<(PyErr, bool)>>> = const { Cell::new(None) };
}

/// Records the first non-mutation callback exception of this operation.
/// It takes precedence over an earlier mutation callback exception.
///
/// Without an active operation the exception is dropped on purpose: no caller
/// is left to receive it, and carrying it into a later unrelated call would
/// report the failure against the wrong operation.
fn set_python_callback_error(error: PyErr) {
    set_python_callback_failure(error, false);
}

fn set_python_callback_failure(error: PyErr, mutation_origin: bool) {
    PY_CALLBACK_ERRORS.with(|slot| {
        let mut state = slot.take();
        let unkept = match state.as_mut() {
            Some(frame)
                if frame.is_none() || matches!(frame, Some((_, true))) && !mutation_origin =>
            {
                frame.replace((error, mutation_origin))
            }
            _ => Some((error, mutation_origin)),
        };
        // A finalizer may re-enter, so publish the kept state before dropping.
        slot.set(state);
        drop(unkept);
    });
}

/// RAII boundary around one binding operation that may invoke Python callbacks.
struct PythonCallbackScope {
    enclosing: Option<Option<(PyErr, bool)>>,
    active: bool,
}

impl PythonCallbackScope {
    fn enter() -> Self {
        let enclosing = PY_CALLBACK_ERRORS.with(|slot| slot.replace(Some(None)));
        Self {
            enclosing,
            active: true,
        }
    }

    /// Ends the operation and returns the exception it owns, if any.
    fn finish(mut self) -> Option<PyErr> {
        self.active = false;
        PY_CALLBACK_ERRORS
            .with(|slot| slot.replace(self.enclosing.take()).flatten())
            .map(|(error, _)| error)
    }

    /// Ends a rejected execute and returns the exception it must raise, if any.
    ///
    /// A parked mutation callback exception is not raised when the rejects
    /// carry the engine's reserved review-rollback report.
    fn finish_execute(mut self, rejects: &Rejects) -> Option<PyErr> {
        self.active = false;
        match PY_CALLBACK_ERRORS.with(|slot| slot.replace(self.enclosing.take()).flatten()) {
            Some((_, true)) if openpit_interop::has_review_rollback_reject(rejects) => None,
            failure => failure.map(|(error, _)| error),
        }
    }
}

impl Drop for PythonCallbackScope {
    fn drop(&mut self) {
        if self.active {
            // Restore the enclosing operation before a finalizer can re-enter.
            let _failure = PY_CALLBACK_ERRORS.with(|slot| slot.replace(self.enclosing.take()));
        }
    }
}

struct DetachedFromGil<DetachedValue>(DetachedValue);

// SAFETY: `Python::detach` runs the closure synchronously on the current
// OS thread and returns before Python-visible objects are constructed. This
// wrapper is used only for native SDK result handles that do not borrow the
// Python token but are intentionally `!Send` as public SDK values.
unsafe impl<DetachedValue> Send for DetachedFromGil<DetachedValue> {}

fn allow_threads_detached<Output, Callback>(py: Python<'_>, f: Callback) -> Output
where
    Callback: FnOnce() -> Output + Send,
{
    py.detach(|| DetachedFromGil(f())).0
}

fn create_param_error(message: impl Into<String>) -> PyErr {
    ParamError::new_err(message.into())
}

fn create_already_registered_error(error: openpit::AlreadyRegistered) -> PyErr {
    let message = error.to_string();
    let err = AlreadyRegistered::new_err(message);
    Python::attach(|py| {
        let _ = err.value(py).setattr(
            "instrument",
            PyInstrument {
                inner: error.instrument,
            },
        );
    });
    err
}

fn create_registration_error(error: openpit::RegistrationError) -> PyErr {
    let message = error.to_string();
    let err = RegistrationError::new_err(message);
    Python::attach(|py| {
        let value = err.value(py);
        let _ = value.setattr("instrument", py.None());
        let _ = value.setattr("instrument_id", py.None());
        match error {
            openpit::RegistrationError::DuplicateId { instrument_id } => {
                let _ = value.setattr(
                    "instrument_id",
                    PyInstrumentId {
                        inner: instrument_id,
                    },
                );
            }
            openpit::RegistrationError::DuplicateInstrument { instrument } => {
                let _ = value.setattr("instrument", PyInstrument { inner: instrument });
            }
            _ => {}
        }
    });
    err
}

fn create_unknown_instrument_id_error(error: openpit::UnknownInstrumentId) -> PyErr {
    let message = error.to_string();
    let err = UnknownInstrumentId::new_err(message);
    Python::attach(|py| {
        let _ = err.value(py).setattr(
            "instrument_id",
            PyInstrumentId {
                inner: error.instrument_id,
            },
        );
    });
    err
}

fn create_reference_book_registration_error(error: CoreReferenceBookRegistrationError) -> PyErr {
    let message = error.to_string();
    let err = ReferenceBookRegistrationError::new_err(message);
    Python::attach(|py| {
        let value = err.value(py);
        let _ = value.setattr("instrument", py.None());
        let _ = value.setattr("instrument_id", py.None());
        match error {
            CoreReferenceBookRegistrationError::DuplicateId { instrument_id } => {
                let _ = value.setattr(
                    "instrument_id",
                    PyInstrumentId {
                        inner: instrument_id,
                    },
                );
            }
            CoreReferenceBookRegistrationError::DuplicateInstrument { instrument } => {
                let _ = value.setattr("instrument", PyInstrument { inner: instrument });
            }
            _ => {}
        }
    });
    err
}

fn create_unknown_reference_book_instrument_id_error(
    error: CoreUnknownReferenceBookInstrumentId,
) -> PyErr {
    let message = error.to_string();
    let err = UnknownReferenceBookInstrumentId::new_err(message);
    Python::attach(|py| {
        let _ = err.value(py).setattr(
            "instrument_id",
            PyInstrumentId {
                inner: error.instrument_id,
            },
        );
    });
    err
}

fn create_market_data_error(error: openpit::MarketDataError) -> PyErr {
    let message = error.to_string();
    match error {
        openpit::MarketDataError::UnknownInstrument => UnknownInstrument::new_err(message),
        openpit::MarketDataError::QuoteUnavailable => QuoteUnavailable::new_err(message),
        openpit::MarketDataError::QuoteExpired(quote) => {
            let err = QuoteExpired::new_err(message);
            Python::attach(|py| {
                if let Err(set_err) = err.value(py).setattr("quote", PyQuote { inner: quote }) {
                    set_err.restore(py);
                }
            });
            err
        }
        _ => MarketDataError::new_err(message),
    }
}

fn create_push_for_error(error: openpit::marketdata::PushForError) -> PyErr {
    match error {
        openpit::marketdata::PushForError::UnknownInstrument { instrument_id } => {
            create_unknown_instrument_id_error(openpit::UnknownInstrumentId { instrument_id })
        }
        openpit::marketdata::PushForError::NoTarget => {
            PyValueError::new_err("push_for requires at least one account or group target")
        }
        _ => PyRuntimeError::new_err(error.to_string()),
    }
}

fn convert_account_group_error(error: AccountGroupError) -> PyErr {
    AccountGroupRegistrationError::new_err(error.to_string())
}

fn convert_account_block_error(error: openpit::AccountBlockError) -> PyErr {
    AccountBlockError::new_err(error.to_string())
}

#[pyclass(
    name = "ConfigureErrorKind",
    module = "openpit",
    frozen,
    eq,
    eq_int,
    from_py_object
)]
#[derive(Clone, Copy, PartialEq, Eq)]
// Integer values are stable and match the C `OpenPitConfigureErrorKind`
// discriminants.
enum PyConfigureErrorKind {
    /// No registered policy carries the requested name.
    #[pyo3(name = "UNKNOWN")]
    Unknown = 0,
    /// The named policy exists but its settings type differs from the target.
    #[pyo3(name = "TYPE_MISMATCH")]
    TypeMismatch = 1,
    /// The update was rejected; the prior value still applies.
    #[pyo3(name = "VALIDATION")]
    Validation = 2,
}

impl PyConfigureErrorKind {
    fn of(error: &ConfigureError) -> Self {
        match error {
            ConfigureError::UnknownPolicy { .. } => Self::Unknown,
            ConfigureError::PolicyTypeMismatch { .. } => Self::TypeMismatch,
            ConfigureError::Validation { .. } => Self::Validation,
        }
    }
}

fn convert_configure_error(error: ConfigureError) -> PyErr {
    let kind = PyConfigureErrorKind::of(&error);
    let err = PolicyConfigureError::new_err(error.to_string());
    Python::attach(|py| {
        // Return the primary configure error even if attaching metadata fails.
        let _ = err.value(py).setattr("kind", kind);
    });
    err
}

fn convert_account_group_id_error(error: AccountGroupIdError) -> PyErr {
    PyValueError::new_err(error.to_string())
}

type Order = openpit_interop::RequestWithPayload<openpit_interop::Order, Py<PyAny>>;
type ExecutionReport =
    openpit_interop::RequestWithPayload<openpit_interop::ExecutionReport, Py<PyAny>>;
type AccountAdjustment =
    openpit_interop::RequestWithPayload<openpit_interop::AccountAdjustment, Py<PyAny>>;

type PyEngineTrait = openpit_interop::InteropEngineTrait<Order, ExecutionReport, AccountAdjustment>;

#[pyclass(name = "InstrumentId", module = "openpit.core", frozen, from_py_object)]
#[derive(Clone, Copy)]
struct PyInstrumentId {
    inner: InstrumentId,
}

#[pymethods]
impl PyInstrumentId {
    #[new]
    fn new(value: u64) -> Self {
        Self {
            inner: InstrumentId::new(value),
        }
    }

    #[getter]
    fn value(&self) -> u64 {
        self.inner.as_u64()
    }

    fn __richcmp__(&self, other: &Self, op: CompareOp) -> PyResult<bool> {
        match op {
            CompareOp::Eq => Ok(self.inner == other.inner),
            CompareOp::Ne => Ok(self.inner != other.inner),
            _ => Err(PyTypeError::new_err("InstrumentId supports only == and !=")),
        }
    }

    fn __hash__(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.inner.hash(&mut hasher);
        hasher.finish()
    }

    fn __repr__(&self) -> String {
        format!("InstrumentId({})", self.inner.as_u64())
    }
}

#[pyclass(
    name = "SettlementUnit",
    module = "openpit.core",
    frozen,
    eq,
    eq_int,
    from_py_object
)]
#[derive(Clone, Copy, PartialEq, Eq)]
enum PySettlementUnit {
    #[pyo3(name = "BUSINESS_DAYS")]
    BusinessDays = 0,
    #[pyo3(name = "CALENDAR_DAYS")]
    CalendarDays = 1,
}

impl From<PySettlementUnit> for SettlementUnit {
    fn from(value: PySettlementUnit) -> Self {
        match value {
            PySettlementUnit::BusinessDays => SettlementUnit::BusinessDays,
            PySettlementUnit::CalendarDays => SettlementUnit::CalendarDays,
        }
    }
}

impl From<SettlementUnit> for PySettlementUnit {
    fn from(value: SettlementUnit) -> Self {
        match value {
            SettlementUnit::BusinessDays => Self::BusinessDays,
            SettlementUnit::CalendarDays => Self::CalendarDays,
        }
    }
}

#[pyclass(
    name = "SettlementLag",
    module = "openpit.core",
    frozen,
    from_py_object
)]
#[derive(Clone, Copy)]
struct PySettlementLag {
    inner: SettlementLag,
}

#[pymethods]
impl PySettlementLag {
    #[new]
    fn new(n: u64, unit: PySettlementUnit) -> Self {
        Self {
            inner: SettlementLag::new(n, unit.into()),
        }
    }

    #[getter]
    fn n(&self) -> u64 {
        self.inner.n()
    }

    #[getter]
    fn unit(&self) -> PySettlementUnit {
        self.inner.unit().into()
    }

    fn __richcmp__(&self, other: &Self, op: CompareOp) -> PyResult<bool> {
        match op {
            CompareOp::Eq => Ok(self.inner == other.inner),
            CompareOp::Ne => Ok(self.inner != other.inner),
            _ => Err(PyTypeError::new_err(
                "SettlementLag supports only == and !=",
            )),
        }
    }
}

#[pyclass(
    name = "SettlementScheme",
    module = "openpit.core",
    frozen,
    from_py_object
)]
#[derive(Clone, Copy)]
struct PySettlementScheme {
    inner: SettlementScheme,
}

#[pymethods]
impl PySettlementScheme {
    #[new]
    fn new(delivery: &PySettlementLag, payment: &PySettlementLag) -> Self {
        Self {
            inner: SettlementScheme::new(delivery.inner, payment.inner),
        }
    }

    #[staticmethod]
    fn uniform(n: u64) -> Self {
        Self {
            inner: SettlementScheme::uniform(n),
        }
    }

    #[getter]
    fn delivery(&self) -> PySettlementLag {
        PySettlementLag {
            inner: self.inner.delivery(),
        }
    }

    #[getter]
    fn payment(&self) -> PySettlementLag {
        PySettlementLag {
            inner: self.inner.payment(),
        }
    }

    fn __richcmp__(&self, other: &Self, op: CompareOp) -> PyResult<bool> {
        match op {
            CompareOp::Eq => Ok(self.inner == other.inner),
            CompareOp::Ne => Ok(self.inner != other.inner),
            _ => Err(PyTypeError::new_err(
                "SettlementScheme supports only == and !=",
            )),
        }
    }
}

#[pyclass(name = "ReferenceBook", module = "openpit.core")]
struct PyReferenceBook {
    inner: ReferenceBook,
}

#[pymethods]
impl PyReferenceBook {
    #[new]
    fn new() -> Self {
        Self {
            inner: ReferenceBook::new(),
        }
    }

    fn register(&mut self, instrument: &Bound<'_, PyAny>) -> PyResult<PyInstrumentId> {
        self.inner
            .register(parse_instrument_input(instrument)?)
            .map(|inner| PyInstrumentId { inner })
            .map_err(create_reference_book_registration_error)
    }

    fn register_with_id(
        &mut self,
        instrument: &Bound<'_, PyAny>,
        instrument_id: &PyInstrumentId,
    ) -> PyResult<PyInstrumentId> {
        self.inner
            .register_with_id(parse_instrument_input(instrument)?, instrument_id.inner)
            .map(|inner| PyInstrumentId { inner })
            .map_err(create_reference_book_registration_error)
    }

    fn resolve(&self, instrument: &Bound<'_, PyAny>) -> PyResult<Option<PyInstrumentId>> {
        Ok(self
            .inner
            .resolve(&parse_instrument_input(instrument)?)
            .map(|inner| PyInstrumentId { inner }))
    }

    fn set_settlement_scheme(
        &mut self,
        instrument_id: &PyInstrumentId,
        settlement_scheme: &PySettlementScheme,
    ) -> PyResult<()> {
        self.inner
            .set_settlement_scheme(instrument_id.inner, settlement_scheme.inner)
            .map_err(create_unknown_reference_book_instrument_id_error)
    }

    fn clear_settlement_scheme(&mut self, instrument_id: &PyInstrumentId) -> PyResult<()> {
        self.inner
            .clear_settlement_scheme(instrument_id.inner)
            .map_err(create_unknown_reference_book_instrument_id_error)
    }

    fn settlement_scheme(
        &self,
        instrument_id: &PyInstrumentId,
    ) -> PyResult<Option<PySettlementScheme>> {
        self.inner
            .settlement_scheme(instrument_id.inner)
            .map(|scheme| scheme.map(|inner| PySettlementScheme { inner }))
            .map_err(create_unknown_reference_book_instrument_id_error)
    }
}

#[pyclass(
    name = "QuoteTtl",
    module = "openpit.marketdata",
    frozen,
    from_py_object
)]
#[derive(Clone, Copy)]
struct PyQuoteTtl {
    inner: QuoteTtl,
}

#[pymethods]
impl PyQuoteTtl {
    #[staticmethod]
    fn infinite() -> Self {
        Self {
            inner: QuoteTtl::Infinite,
        }
    }

    #[staticmethod]
    fn within(duration: Duration) -> Self {
        Self {
            inner: QuoteTtl::Within(duration),
        }
    }

    fn __repr__(&self) -> String {
        match self.inner {
            QuoteTtl::Infinite => "QuoteTtl.infinite()".to_owned(),
            QuoteTtl::Within(duration) => {
                format!("QuoteTtl.within({:?})", duration)
            }
        }
    }
}

/// Resolution mode that controls which quote buckets a read may fall through
/// to.
#[pyclass(
    name = "QuoteResolution",
    module = "openpit.marketdata",
    frozen,
    eq,
    eq_int,
    from_py_object
)]
#[derive(Clone, Copy, PartialEq, Eq)]
// Variant names mirror `openpit::marketdata::QuoteResolution` so the generated
// Python enum members match the core API; the shared `Account` prefix is
// intentional and cannot be dropped without diverging from the canonical names.
#[allow(clippy::enum_variant_names)]
enum PyQuoteResolution {
    /// Consult only the per-account bucket.
    #[pyo3(name = "ACCOUNT_ONLY")]
    AccountOnly = 0,
    /// Consult the per-account bucket, then the account's group bucket.
    #[pyo3(name = "ACCOUNT_THEN_GROUP")]
    AccountThenGroup = 1,
    /// Consult the per-account bucket, then the group bucket, then the
    /// default ("everyone-else") bucket.
    #[pyo3(name = "ACCOUNT_THEN_GROUP_THEN_DEFAULT")]
    AccountThenGroupThenDefault = 2,
}

impl From<PyQuoteResolution> for QuoteResolution {
    fn from(v: PyQuoteResolution) -> Self {
        match v {
            PyQuoteResolution::AccountOnly => QuoteResolution::AccountOnly,
            PyQuoteResolution::AccountThenGroup => QuoteResolution::AccountThenGroup,
            PyQuoteResolution::AccountThenGroupThenDefault => {
                QuoteResolution::AccountThenGroupThenDefault
            }
        }
    }
}

#[pyclass(name = "Quote", module = "openpit.marketdata", frozen, from_py_object)]
#[derive(Clone, Copy)]
struct PyQuote {
    inner: Quote,
}

#[pymethods]
impl PyQuote {
    #[new]
    #[pyo3(signature = (*, mark = None, bid = None, ask = None))]
    fn new(
        mark: Option<&Bound<'_, PyAny>>,
        bid: Option<&Bound<'_, PyAny>>,
        ask: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let mut quote = Quote::new();
        if let Some(mark) = mark.map(parse_price_input).transpose()? {
            quote = quote.with_mark(mark);
        }
        if let Some(bid) = bid.map(parse_price_input).transpose()? {
            quote = quote.with_bid(bid);
        }
        if let Some(ask) = ask.map(parse_price_input).transpose()? {
            quote = quote.with_ask(ask);
        }
        Ok(Self { inner: quote })
    }

    #[getter]
    fn mark(&self) -> Option<PyPrice> {
        self.inner.mark.map(|inner| PyPrice { inner })
    }

    #[getter]
    fn bid(&self) -> Option<PyPrice> {
        self.inner.bid.map(|inner| PyPrice { inner })
    }

    #[getter]
    fn ask(&self) -> Option<PyPrice> {
        self.inner.ask.map(|inner| PyPrice { inner })
    }

    fn __richcmp__(&self, other: &Self, op: CompareOp) -> PyResult<bool> {
        match op {
            CompareOp::Eq => Ok(self.inner == other.inner),
            CompareOp::Ne => Ok(self.inner != other.inner),
            _ => Err(PyTypeError::new_err("Quote supports only == and !=")),
        }
    }

    fn __repr__(&self) -> String {
        format!(
            "Quote(mark={:?}, bid={:?}, ask={:?})",
            self.inner.mark, self.inner.bid, self.inner.ask
        )
    }
}

/// Adapter that satisfies `openpit::marketdata::AccountInfo` for an arbitrary
/// Python object that exposes an `account_group` attribute.
///
/// `group()` is called lazily by the core service only when the per-account
/// bucket misses and the resolution/TTL-cascade needs the group.  Because the
/// call reads back into Python, the GIL must be held for the entire duration of
/// `MarketDataService::get` / `get_optional` - callers must NOT use
/// `py.detach` around those calls.
///
/// The core trait answers with `Option<AccountGroupId>` and has no failure
/// channel, so the resolution is really tri-state here: a group, no group, or a
/// failed read. A failure (attribute missing, wrong type, throwing property) is
/// parked in the caller's [`PythonCallbackScope`] frame and `group()` returns
/// `None` only so the core call can unwind; `get`/`get_optional` then drain
/// that frame and raise before interpreting the lookup, so a failed read never
/// reaches the caller as a legitimate "this account has no group" answer.
struct PyAccountInfo<'py> {
    obj: &'py Bound<'py, PyAny>,
}

impl openpit::marketdata::AccountInfo for PyAccountInfo<'_> {
    fn group(&self) -> Option<openpit::param::AccountGroupId> {
        let attr = match self.obj.getattr("account_group") {
            Ok(v) => v,
            Err(err) => {
                set_python_callback_error(err);
                return None;
            }
        };
        if attr.is_none() {
            return None;
        }
        match attr.extract::<PyRef<'_, PyAccountGroupId>>() {
            Ok(g) => Some(g.inner),
            Err(err) => {
                // identifier(approved): naming the accepted type is the point
                set_python_callback_error(PyTypeError::new_err(format!(
                    "account_info.account_group must be AccountGroupId or None, got: {err}"
                )));
                None
            }
        }
    }
}

#[pyclass(
    name = "MarketDataService",
    module = "openpit.marketdata",
    from_py_object
)]
#[derive(Clone)]
struct PyMarketDataService {
    inner: EngineHandle<MarketDataService<EngineLocking>>,
    mode: SyncMode,
}

#[pymethods]
impl PyMarketDataService {
    fn register(&self, py: Python<'_>, instrument: &Bound<'_, PyAny>) -> PyResult<PyInstrumentId> {
        let instrument = parse_instrument_input(instrument)?;
        py.detach(|| self.inner.register(instrument))
            .map(|inner| PyInstrumentId { inner })
            .map_err(create_already_registered_error)
    }

    fn register_with_ttl(
        &self,
        py: Python<'_>,
        instrument: &Bound<'_, PyAny>,
        ttl: &PyQuoteTtl,
    ) -> PyResult<PyInstrumentId> {
        let instrument = parse_instrument_input(instrument)?;
        py.detach(|| self.inner.register_with_ttl(instrument, ttl.inner))
            .map(|inner| PyInstrumentId { inner })
            .map_err(create_already_registered_error)
    }

    fn register_with_id(
        &self,
        py: Python<'_>,
        instrument: &Bound<'_, PyAny>,
        id: &PyInstrumentId,
    ) -> PyResult<PyInstrumentId> {
        let instrument = parse_instrument_input(instrument)?;
        py.detach(|| self.inner.register_with_id(instrument, id.inner))
            .map(|inner| PyInstrumentId { inner })
            .map_err(create_registration_error)
    }

    fn register_with_id_and_ttl(
        &self,
        py: Python<'_>,
        instrument: &Bound<'_, PyAny>,
        id: &PyInstrumentId,
        ttl: &PyQuoteTtl,
    ) -> PyResult<PyInstrumentId> {
        let instrument = parse_instrument_input(instrument)?;
        py.detach(|| {
            self.inner
                .register_with_id_and_ttl(instrument, id.inner, ttl.inner)
        })
        .map(|inner| PyInstrumentId { inner })
        .map_err(create_registration_error)
    }

    // ── TTL setters / clearers ───────────────────────────────────────────────

    fn set_account_ttl(
        &self,
        py: Python<'_>,
        account_id: &Bound<'_, PyAny>,
        ttl: &PyQuoteTtl,
    ) -> PyResult<()> {
        let account_id = parse_account_id_input(account_id)?;
        py.detach(|| self.inner.set_account_ttl(account_id, ttl.inner));
        Ok(())
    }

    fn clear_account_ttl(&self, py: Python<'_>, account_id: &Bound<'_, PyAny>) -> PyResult<()> {
        let account_id = parse_account_id_input(account_id)?;
        py.detach(|| self.inner.clear_account_ttl(account_id));
        Ok(())
    }

    /// Sets the TTL override for the given account group.
    ///
    /// Passing `AccountGroupId.DEFAULT` targets the service-level default-group
    /// TTL (the "everyone-else" bucket that accounts without an explicit group
    /// assignment fall into).
    fn set_account_group_ttl(
        &self,
        py: Python<'_>,
        account_group_id: &Bound<'_, PyAny>,
        ttl: &PyQuoteTtl,
    ) -> PyResult<()> {
        let account_group_id = parse_account_group_id_input(account_group_id)?;
        py.detach(|| {
            self.inner
                .set_account_group_ttl(account_group_id, ttl.inner)
        });
        Ok(())
    }

    /// Clears the TTL override for the given account group.
    ///
    /// Passing `AccountGroupId.DEFAULT` targets the service-level default-group
    /// TTL (the "everyone-else" bucket that accounts without an explicit group
    /// assignment fall into).
    fn clear_account_group_ttl(
        &self,
        py: Python<'_>,
        account_group_id: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        let account_group_id = parse_account_group_id_input(account_group_id)?;
        py.detach(|| self.inner.clear_account_group_ttl(account_group_id));
        Ok(())
    }

    fn set_instrument_ttl(
        &self,
        py: Python<'_>,
        instrument_id: &PyInstrumentId,
        ttl: &PyQuoteTtl,
    ) -> PyResult<()> {
        py.detach(|| {
            self.inner
                .set_instrument_ttl(instrument_id.inner, ttl.inner)
        })
        .map_err(create_unknown_instrument_id_error)
    }

    fn clear_instrument_ttl(&self, py: Python<'_>, instrument_id: &PyInstrumentId) -> PyResult<()> {
        py.detach(|| self.inner.clear_instrument_ttl(instrument_id.inner))
            .map_err(create_unknown_instrument_id_error)
    }

    fn set_instrument_account_ttl(
        &self,
        py: Python<'_>,
        instrument_id: &PyInstrumentId,
        account_id: &Bound<'_, PyAny>,
        ttl: &PyQuoteTtl,
    ) -> PyResult<()> {
        let account_id = parse_account_id_input(account_id)?;
        py.detach(|| {
            self.inner
                .set_instrument_account_ttl(instrument_id.inner, account_id, ttl.inner)
        })
        .map_err(create_unknown_instrument_id_error)
    }

    fn clear_instrument_account_ttl(
        &self,
        py: Python<'_>,
        instrument_id: &PyInstrumentId,
        account_id: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        let account_id = parse_account_id_input(account_id)?;
        py.detach(|| {
            self.inner
                .clear_instrument_account_ttl(instrument_id.inner, account_id)
        })
        .map_err(create_unknown_instrument_id_error)
    }

    /// Sets the per-instrument TTL override for the given account group.
    ///
    /// Passing `AccountGroupId.DEFAULT` targets the instrument-level
    /// default-group TTL (the "everyone-else" bucket for this instrument).
    fn set_instrument_account_group_ttl(
        &self,
        py: Python<'_>,
        instrument_id: &PyInstrumentId,
        account_group_id: &Bound<'_, PyAny>,
        ttl: &PyQuoteTtl,
    ) -> PyResult<()> {
        let account_group_id = parse_account_group_id_input(account_group_id)?;
        py.detach(|| {
            self.inner.set_instrument_account_group_ttl(
                instrument_id.inner,
                account_group_id,
                ttl.inner,
            )
        })
        .map_err(create_unknown_instrument_id_error)
    }

    /// Clears the per-instrument TTL override for the given account group.
    ///
    /// Passing `AccountGroupId.DEFAULT` targets the instrument-level
    /// default-group TTL (the "everyone-else" bucket for this instrument).
    fn clear_instrument_account_group_ttl(
        &self,
        py: Python<'_>,
        instrument_id: &PyInstrumentId,
        account_group_id: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        let account_group_id = parse_account_group_id_input(account_group_id)?;
        py.detach(|| {
            self.inner
                .clear_instrument_account_group_ttl(instrument_id.inner, account_group_id)
        })
        .map_err(create_unknown_instrument_id_error)
    }

    // ── Clear ────────────────────────────────────────────────────────────────

    fn clear(&self, py: Python<'_>, instrument_id: &PyInstrumentId) {
        py.detach(|| self.inner.clear(instrument_id.inner));
    }

    // ── Push (default bucket) ────────────────────────────────────────────────

    /// Publish one quote observation into the default bucket.
    ///
    /// An absent quote field is absent from that observation, not retained from
    /// an older quote. ``source_age`` is a ``datetime.timedelta`` between
    /// observation and publication; negative values are clamped to zero.
    fn push(
        &self,
        py: Python<'_>,
        instrument_id: &PyInstrumentId,
        quote: &PyQuote,
        source_age: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        let source_age = parse_source_age(source_age)?;
        py.detach(|| {
            self.inner
                .push(instrument_id.inner, quote.inner, source_age)
        })
        .map_err(create_unknown_instrument_id_error)
    }

    /// Publish one quote observation into an instrument's default bucket.
    ///
    /// An absent quote field is absent from that observation, not retained from
    /// an older quote. ``source_age`` is a ``datetime.timedelta`` between
    /// observation and publication; negative values are clamped to zero.
    fn push_by_instrument(
        &self,
        py: Python<'_>,
        instrument: &Bound<'_, PyAny>,
        quote: &PyQuote,
        source_age: &Bound<'_, PyAny>,
    ) -> PyResult<PyInstrumentId> {
        let instrument = parse_instrument_input(instrument)?;
        let source_age = parse_source_age(source_age)?;
        let inner = py.detach(|| {
            self.inner
                .push_by_instrument(&instrument, quote.inner, source_age)
        });
        Ok(PyInstrumentId { inner })
    }

    // ── Targeted fan-out push ────────────────────────────────────────────────

    /// Push one quote observation to specific accounts and/or groups.
    ///
    /// To target the default ("everyone-else") bucket, include
    /// ``AccountGroupId.DEFAULT`` in ``account_group_ids``. An absent quote
    /// field is absent from the observation, not retained from an older quote.
    /// ``source_age`` is a ``datetime.timedelta`` between observation and
    /// publication; negative values are clamped to zero.
    fn push_for(
        &self,
        py: Python<'_>,
        instrument_id: &PyInstrumentId,
        quote: &PyQuote,
        source_age: &Bound<'_, PyAny>,
        account_ids: &Bound<'_, PyAny>,
        account_group_ids: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        let source_age = parse_source_age(source_age)?;
        let account_ids = account_ids
            .try_iter()?
            .map(|item| parse_account_id_input(&item?))
            .collect::<PyResult<Vec<_>>>()?;
        let group_ids = account_group_ids
            .try_iter()?
            .map(|item| parse_account_group_id_input(&item?))
            .collect::<PyResult<Vec<_>>>()?;
        py.detach(|| {
            self.inner.push_for(
                instrument_id.inner,
                quote.inner,
                source_age,
                &account_ids,
                &group_ids,
            )
        })
        .map_err(create_push_for_error)
    }

    // ── Get ──────────────────────────────────────────────────────────────────

    #[pyo3(signature = (instrument_id, account_id, account_info, resolution))]
    fn get_optional(
        &self,
        _py: Python<'_>,
        instrument_id: &PyInstrumentId,
        account_id: &Bound<'_, PyAny>,
        account_info: &Bound<'_, PyAny>,
        resolution: PyQuoteResolution,
    ) -> PyResult<Option<PyQuote>> {
        let account_id = parse_account_id_input(account_id)?;
        // GIL is held throughout so the adapter can read Python attributes
        // lazily.
        let scope = PythonCallbackScope::enter();
        let adapter = PyAccountInfo { obj: account_info };
        let result = self
            .inner
            .get(instrument_id.inner, account_id, &adapter, resolution.into());
        // A failed group answer is not a "no group" answer, so the bucket it
        // selected is not trustworthy either: fail the read instead of
        // reporting its quote.
        if let Some(err) = scope.finish() {
            return Err(err);
        }
        match result {
            Ok(inner) => Ok(Some(PyQuote { inner })),
            Err(openpit::MarketDataError::UnknownInstrument)
            | Err(openpit::MarketDataError::QuoteUnavailable)
            | Err(openpit::MarketDataError::QuoteExpired(_)) => Ok(None),
            Err(err) => Err(create_market_data_error(err)),
        }
    }

    #[pyo3(signature = (instrument_id, account_id, account_info, resolution))]
    fn get(
        &self,
        _py: Python<'_>,
        instrument_id: &PyInstrumentId,
        account_id: &Bound<'_, PyAny>,
        account_info: &Bound<'_, PyAny>,
        resolution: PyQuoteResolution,
    ) -> PyResult<PyQuote> {
        let account_id = parse_account_id_input(account_id)?;
        // GIL is held throughout so the adapter can read Python attributes
        // lazily.
        let scope = PythonCallbackScope::enter();
        let adapter = PyAccountInfo { obj: account_info };
        let result = self
            .inner
            .get(instrument_id.inner, account_id, &adapter, resolution.into());
        // A failed group answer is not a "no group" answer, so the bucket it
        // selected is not trustworthy either: fail the read instead of
        // reporting its quote.
        if let Some(err) = scope.finish() {
            return Err(err);
        }
        result
            .map(|inner| PyQuote { inner })
            .map_err(create_market_data_error)
    }

    // ── Resolve ──────────────────────────────────────────────────────────────

    fn resolve(
        &self,
        py: Python<'_>,
        instrument: &Bound<'_, PyAny>,
    ) -> PyResult<Option<PyInstrumentId>> {
        let instrument = parse_instrument_input(instrument)?;
        Ok(py
            .detach(|| self.inner.resolve(&instrument))
            .map(|inner| PyInstrumentId { inner }))
    }
}

#[pyclass(
    name = "MarketDataBuilder",
    module = "openpit.marketdata",
    from_py_object
)]
#[derive(Clone, Copy)]
struct PyMarketDataBuilder {
    default_ttl: QuoteTtl,
    mode: SyncMode,
}

#[pymethods]
impl PyMarketDataBuilder {
    /// Downgrades the builder to no-sync mode (no-op locks, zero overhead).
    ///
    /// Use only when the market-data service is written from a single thread
    /// and never read concurrently. No-op when the builder is already None.
    fn no_sync(mut slf: PyRefMut<'_, Self>) -> PyRefMut<'_, Self> {
        slf.mode = SyncMode::None;
        slf
    }

    /// Upgrades the builder to use full synchronization.
    ///
    /// If the builder was derived from a `no_sync()` engine (no-sync mode),
    /// this switches it to Full so the resulting service is safe for a
    /// concurrent quote feed. No-op when the builder is already Full.
    fn full_sync(mut slf: PyRefMut<'_, Self>) -> PyRefMut<'_, Self> {
        if slf.mode == SyncMode::None {
            slf.mode = SyncMode::Full;
        }
        slf
    }

    fn build(&self) -> PyMarketDataService {
        let handle =
            MarketDataBuilder::with_sync(EngineLocking::new(self.mode), self.default_ttl).build();
        PyMarketDataService {
            inner: handle,
            mode: self.mode,
        }
    }
}

#[pyclass(name = "Engine", module = "openpit")]
struct PyEngine {
    inner: Engine<PyEngineTrait>,
}

#[pymethods]
impl PyEngine {
    #[staticmethod]
    fn builder() -> PyEngineBuilder {
        PyEngineBuilder
    }

    #[pyo3(signature = (order))]
    fn start_pre_trade(
        &self,
        py: Python<'_>,
        order: Bound<'_, PyAny>,
    ) -> PyResult<PyStartPreTradeResult> {
        let order = extract_python_order(&order)?;
        let scope = PythonCallbackScope::enter();
        match allow_threads_detached(py, || self.inner.start_pre_trade(order)) {
            Ok(request) => {
                if let Some(error) = scope.finish() {
                    return Err(error);
                }

                Ok(PyStartPreTradeResult {
                    reviews: request.reviews().iter().map(convert_reject).collect(),
                    request: Some(Py::new(
                        py,
                        PyRequest {
                            inner: RefCell::new(Some(request)),
                        },
                    )?),
                    rejects: Vec::new(),
                })
            }
            Err(rejects) => {
                if let Some(error) = scope.finish() {
                    return Err(error);
                }

                Ok(PyStartPreTradeResult {
                    request: None,
                    rejects: rejects.iter().map(convert_reject).collect(),
                    reviews: Vec::new(),
                })
            }
        }
    }

    /// Run start- and main-stage pre-trade checks.
    ///
    /// If discarding a review instance's tentative state fails, returns a
    /// rejected ExecuteResult with policy "Engine", scope RejectScope.ORDER,
    /// code RejectCode.SYSTEM_UNAVAILABLE, and reason "review rollback failed",
    /// instead of raising the rollback callback's exception. The kill switch is
    /// armed and later policies still ran. A policy callback exception raised
    /// in the same call still propagates with its original type and wins.
    /// Other mutation rollback failures, including ordinary reject
    /// compensation, still propagate with their original type, unless a review
    /// rollback in the same call also failed: then the full reject list is
    /// returned and nothing is raised.
    ///
    /// This identity is the engine's reserved report. A custom policy emitting
    /// it is treated as the engine: a mutation rollback exception parked in
    /// the same call is then not raised.
    #[pyo3(signature = (order))]
    fn execute_pre_trade(
        &self,
        py: Python<'_>,
        order: Bound<'_, PyAny>,
    ) -> PyResult<PyExecuteResult> {
        let order = extract_python_order(&order)?;
        let scope = PythonCallbackScope::enter();
        match allow_threads_detached(py, || self.inner.execute_pre_trade(order)) {
            Ok(reservation) => {
                if let Some(error) = scope.finish() {
                    return Err(error);
                }
                PyExecuteResult::from_reservation(py, reservation)
            }
            Err(rejects) => {
                if let Some(error) = scope.finish_execute(&rejects) {
                    return Err(error);
                }
                Ok(PyExecuteResult {
                    reservation: None,
                    rejects: rejects.iter().map(convert_reject).collect(),
                    reviews: Vec::new(),
                })
            }
        }
    }

    /// Apply a drop-copy operation without enforcing ordinary rejects.
    ///
    /// ``order`` must carry a readable account id. An order whose account id
    /// cannot be read is reported as a ``MISSING_REQUIRED_FIELD`` reject
    /// before any policy runs.
    ///
    /// On success the result carries a single-use ``DropCopyOperation`` to
    /// commit or roll back; fatal evaluation failures are returned in
    /// ``rejects``. Exceptions raised by custom policy or mutation callbacks
    /// are re-raised with their original Python type and message.
    ///
    /// Account-control operations published by the pipeline and consumed
    /// rate-limit attempts are applied before this method returns and stay
    /// outside the operation's finalization boundary.
    ///
    /// A fully synchronized engine accepts concurrent calls for the same
    /// account, but individual storage accesses may interleave. Callers that
    /// require whole-pipeline isolation must serialize those calls externally.
    #[pyo3(signature = (order))]
    fn apply_drop_copy(
        &self,
        py: Python<'_>,
        order: Bound<'_, PyAny>,
    ) -> PyResult<PyDropCopyResult> {
        let order = extract_python_order(&order)?;
        let scope = PythonCallbackScope::enter();
        match allow_threads_detached(py, || self.inner.apply_drop_copy(order)) {
            Ok(operation) => {
                if let Some(error) = scope.finish() {
                    return Err(error);
                }
                Ok(PyDropCopyResult {
                    operation: Some(Py::new(
                        py,
                        PyDropCopyOperation {
                            inner: RefCell::new(Some(operation)),
                        },
                    )?),
                    rejects: Vec::new(),
                })
            }
            Err(rejects) => {
                if let Some(error) = scope.finish() {
                    return Err(error);
                }
                Ok(PyDropCopyResult {
                    operation: None,
                    rejects: rejects.iter().map(convert_reject).collect(),
                })
            }
        }
    }

    /// Run a non-mutating simulation of the pre-trade start stage.
    ///
    /// Raises:
    ///     TypeError: If `order` is not an order object or a policy returns
    ///         a non-iterable value other than `None`.
    ///     ValueError: If a policy return value has an invalid reject field.
    ///     AttributeError: If a policy return value lacks a required reject
    ///         field.
    ///     OverflowError: If a policy return value has a `user_data` token
    ///         that fits in 64 bits but exceeds the platform's word size.
    ///     Exception: Exceptions from policy callbacks or from Python code
    ///         invoked while reading their return values keep their original
    ///         type.
    #[pyo3(signature = (order))]
    fn start_pre_trade_dry_run(
        &self,
        py: Python<'_>,
        order: Bound<'_, PyAny>,
    ) -> PyResult<PyPreTradeDryRunReport> {
        let order = extract_python_order(&order)?;
        let scope = PythonCallbackScope::enter();
        let report = allow_threads_detached(py, || self.inner.start_pre_trade_dry_run(order));
        if let Some(error) = scope.finish() {
            return Err(error);
        }
        Ok(PyPreTradeDryRunReport { inner: report })
    }

    /// Run a non-mutating simulation of the pre-trade start and main stages.
    ///
    /// Raises:
    ///     TypeError: If `order` is not an order object, a start-stage policy
    ///         returns a non-iterable value other than `None`, or a main-stage
    ///         policy return value has a non-iterable collection or an
    ///         incompatible field type.
    ///     ValueError: If a policy return value has an invalid field.
    ///     openpit.param.ParamError: If a numeric field in a policy return
    ///         value fails domain parsing or exceeds the supported decimal
    ///         range.
    ///     AttributeError: If a policy return value lacks a required attribute.
    ///     OverflowError: If a policy return value has a `user_data` token
    ///         that fits in 64 bits but exceeds the platform's word size.
    ///     Exception: Exceptions from policy callbacks or from Python code
    ///         invoked while reading their return values keep their original
    ///         type.
    #[pyo3(signature = (order))]
    fn execute_pre_trade_dry_run(
        &self,
        py: Python<'_>,
        order: Bound<'_, PyAny>,
    ) -> PyResult<PyPreTradeDryRunReport> {
        let order = extract_python_order(&order)?;
        let scope = PythonCallbackScope::enter();
        let report = allow_threads_detached(py, || self.inner.execute_pre_trade_dry_run(order));
        if let Some(error) = scope.finish() {
            return Err(error);
        }
        Ok(PyPreTradeDryRunReport { inner: report })
    }

    #[pyo3(signature = (report))]
    fn apply_execution_report(
        &self,
        py: Python<'_>,
        report: &Bound<'_, PyAny>,
    ) -> PyResult<PyPostTradeResult> {
        let report = extract_python_execution_report(report)?;
        let scope = PythonCallbackScope::enter();
        let result = PyPostTradeResult {
            inner: py.detach(|| self.inner.apply_execution_report(&report)),
        };
        if let Some(error) = scope.finish() {
            return Err(error);
        }
        Ok(result)
    }

    #[pyo3(signature = (account_id, adjustments))]
    /// Applies an atomic account-adjustment batch.
    ///
    /// Business rejects are returned as an ``AccountAdjustmentBatchResult``
    /// with ``ok == False``, the rejected item index, and its reject list.
    /// Invalid Python input raises ``TypeError``; exceptions raised by custom
    /// policy callbacks are propagated.
    fn apply_account_adjustment(
        &self,
        py: Python<'_>,
        account_id: &Bound<'_, PyAny>,
        adjustments: &Bound<'_, PyAny>,
    ) -> PyResult<PyAccountAdjustmentBatchResult> {
        let account_id = parse_account_id_input(account_id)?;
        let batch = adjustments
            .try_iter()?
            .map(|item| extract_python_account_adjustment(&item?))
            .collect::<PyResult<Vec<_>>>()?;

        let scope = PythonCallbackScope::enter();
        match py.detach(|| self.inner.apply_account_adjustment(account_id, &batch)) {
            Ok(result) => {
                if let Some(error) = scope.finish() {
                    return Err(error);
                }
                Ok(PyAccountAdjustmentBatchResult {
                    failed_index: None,
                    rejects: Vec::new(),
                    outcomes: result
                        .outcomes
                        .iter()
                        .map(convert_adjustment_outcome)
                        .collect(),
                    account_blocks: result
                        .account_blocks
                        .iter()
                        .map(convert_account_block)
                        .collect(),
                })
            }
            Err(error) => {
                if let Some(py_error) = scope.finish() {
                    return Err(py_error);
                }
                let mut rejects = Vec::with_capacity(error.rejects.len());
                rejects.extend(error.rejects.iter().map(convert_reject));
                Ok(PyAccountAdjustmentBatchResult {
                    failed_index: Some(error.failed_adjustment_index),
                    rejects,
                    outcomes: Vec::new(),
                    account_blocks: Vec::new(),
                })
            }
        }
    }

    fn accounts(&self) -> PyAccounts {
        PyAccounts {
            inner: self.inner.accounts(),
        }
    }

    fn configure(&self) -> PyConfigurator {
        PyConfigurator {
            inner: self.inner.configure(),
        }
    }
}

/// Handle to the engine's runtime policy settings registry.
///
/// Obtained from ``Engine.configure()``. The handle shares the engine's single
/// settings registry, so changes made through it are visible to running
/// policies immediately. It inherits the engine's synchronization mode.
#[pyclass(name = "Configurator", module = "openpit")]
struct PyConfigurator {
    inner: Configurator<PyEngineTrait>,
}

#[pymethods]
impl PyConfigurator {
    /// Retune a registered rate-limit policy at runtime.
    ///
    /// ``name`` must match the name given to the policy at registration time.
    /// Policy settings use the named entities from
    /// ``openpit.pretrade.policies``.
    ///
    /// Axes passed as ``None`` are left unchanged. A supplied list REPLACES
    /// that axis wholesale: an empty list clears it. Clearing every axis is
    /// valid; the policy then admits every order without reading order fields.
    /// Barriers may be added and removed at runtime; a (key, mode) pair that
    /// survives a replacement keeps its live counter (no reset).
    /// ``broker_barriers`` replaces every mode on the broker axis; an empty
    /// list clears all broker modes. Repeated (key, mode) pairs and invalid
    /// modes raise ``PolicyConfigureError`` without changing any settings.
    /// Clearing an account or account-and-asset barrier keeps its
    /// sliding-window log; re-adding the key resumes counting orders still in
    /// its window, including rejected orders. Re-added broker and asset
    /// barriers start fresh windows.
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (name, *, broker_barriers = None, asset_barriers = None, account_barriers = None, account_asset_barriers = None))]
    fn rate_limit(
        &self,
        py: Python<'_>,
        name: &str,
        broker_barriers: Option<Vec<Bound<'_, PyAny>>>,
        asset_barriers: Option<Vec<Bound<'_, PyAny>>>,
        account_barriers: Option<Vec<Bound<'_, PyAny>>>,
        account_asset_barriers: Option<Vec<Bound<'_, PyAny>>>,
    ) -> PyResult<()> {
        let validation_error = |error: RateLimitBarrierParseError| match error {
            RateLimitBarrierParseError::Mode(error) => {
                convert_configure_error(ConfigureError::Validation {
                    name: name.to_owned(),
                    message: error.value(py).to_string(),
                })
            }
            RateLimitBarrierParseError::Python(error) => error,
        };
        let brokers = broker_barriers
            .map(|v| {
                v.iter()
                    .map(parse_rate_limit_broker_barrier)
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()
            .map_err(validation_error)?;
        let assets: Option<Vec<RateLimitAssetBarrier>> = asset_barriers
            .map(|v| {
                v.iter()
                    .map(parse_rate_limit_asset_barrier)
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()
            .map_err(validation_error)?;
        let accounts: Option<Vec<RateLimitAccountBarrier>> = account_barriers
            .map(|v| {
                v.iter()
                    .map(parse_rate_limit_account_barrier)
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()
            .map_err(validation_error)?;
        let account_assets: Option<Vec<RateLimitAccountAssetBarrier>> = account_asset_barriers
            .map(|v| {
                v.iter()
                    .map(parse_rate_limit_account_asset_barrier)
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()
            .map_err(validation_error)?;

        py.detach(|| {
            self.inner.rate_limit(name, |s| {
                if let Some(b) = &brokers {
                    s.set_broker_barriers(b.iter().cloned())?;
                }
                if let Some(v) = &assets {
                    s.set_asset_barriers(v.iter().cloned())?;
                }
                if let Some(v) = &accounts {
                    s.set_account_barriers(v.iter().cloned())?;
                }
                if let Some(v) = &account_assets {
                    s.set_account_asset_barriers(v.iter().cloned())?;
                }
                Ok::<_, openpit::pretrade::policies::RateLimitPolicyError>(())
            })
        })
        .map_err(convert_configure_error)
    }

    /// Retune a registered P&L bounds kill-switch policy at runtime.
    ///
    /// ``name`` must match the name given to the policy at registration time.
    /// ``account_barriers`` accepts only
    /// ``PnlBoundsAccountAssetBarrierUpdate`` entities. Runtime updates
    /// preserve live accumulated P&L and cannot provide construction-only
    /// ``initial_pnl``.
    ///
    /// An axis passed as ``None`` is left unchanged; an empty list replaces the
    /// axis with an empty set (subject to the policy's at-least-one-barrier
    /// rule).
    ///
    /// Broker keys are (settlement asset, mode). Account keys are (account,
    /// settlement asset, mode), with the mode taken from ``barrier.mode``.
    ///
    /// See :class:`openpit.pretrade.policies.PnlBoundsKillswitchBuilder`
    /// for how barrier breaches are handled.
    ///
    /// Duplicate keys raise ``PolicyConfigureError`` with kind ``Validation``
    /// and leave both axes unchanged.
    #[pyo3(signature = (name, *, broker_barriers = None, account_barriers = None))]
    fn pnl_bounds_killswitch(
        &self,
        py: Python<'_>,
        name: &str,
        broker_barriers: Option<Vec<Bound<'_, PyAny>>>,
        account_barriers: Option<Vec<Bound<'_, PyAny>>>,
    ) -> PyResult<()> {
        let brokers: Option<Vec<PnlBoundsBrokerBarrier>> = broker_barriers
            .map(|v| {
                v.iter()
                    .map(parse_pnl_broker_barrier)
                    .collect::<PyResult<_>>()
            })
            .transpose()?;
        let accounts: Option<Vec<PnlBoundsAccountAssetBarrierUpdate>> = account_barriers
            .map(|v| {
                v.iter()
                    .map(parse_pnl_account_barrier_update)
                    .collect::<PyResult<_>>()
            })
            .transpose()?;
        py.detach(|| {
            self.inner.pnl_bounds_killswitch(name, |s| {
                if let Some(b) = &brokers {
                    s.set_broker_barriers(b.iter().cloned())?;
                }
                if let Some(a) = &accounts {
                    s.set_account_barriers(a.iter().cloned())?;
                }
                Ok::<_, openpit::pretrade::policies::PnlBoundsKillSwitchPolicyError>(())
            })
        })
        .map_err(convert_configure_error)
    }

    /// Force-set the live accumulated P&L for one account entry.
    ///
    /// ``name`` must match the name given to the P&L bounds kill-switch policy
    /// at registration time.
    ///
    /// Unlike :meth:`pnl_bounds_killswitch`, which retunes bounds and never
    /// touches accumulated P&L, this is an absolute assignment (upsert) of the
    /// live accumulator for ``(account, settlement_asset)``. The new value is
    /// evaluated against the live bounds on the next order. This call never
    /// clears an existing account block.
    ///
    /// Raises:
    ///     PolicyConfigureError: If the policy is not found or has a different
    ///         type than a P&L bounds kill-switch policy.
    #[pyo3(signature = (name, *, account, settlement_asset, pnl))]
    fn set_account_pnl(
        &self,
        py: Python<'_>,
        name: &str,
        account: &Bound<'_, PyAny>,
        settlement_asset: &Bound<'_, PyAny>,
        pnl: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        let account = parse_account_id_input(account)?;
        let settlement_asset = parse_asset_input(settlement_asset)?;
        let pnl = parse_pnl_input(pnl)?;
        py.detach(|| {
            self.inner
                .set_account_pnl(name, account, settlement_asset, pnl)
        })
        .map_err(convert_configure_error)
    }

    /// Retune the rules of a named review-rule policy.
    ///
    /// None keeps a level. A list replaces all rules at that level, and an
    /// empty list clears it. Set clear_global_rule=True to remove the global
    /// rule. Invalid settings leave every level unchanged.
    ///
    /// Raises:
    ///     ValueError: Rule IDs do not match the level, or global_rule and
    ///         clear_global_rule are given together.
    ///     PolicyConfigureError: The policy name, type, or rules are invalid.
    #[pyo3(signature = (name, *, global_rule = None, clear_global_rule = false, account_group_rules = None, account_rules = None))]
    fn review_rule<'py>(
        &self,
        py: Python<'py>,
        name: &str,
        global_rule: Option<Bound<'py, PyAny>>,
        clear_global_rule: bool,
        account_group_rules: Option<Vec<Bound<'py, PyAny>>>,
        account_rules: Option<Vec<Bound<'py, PyAny>>>,
    ) -> PyResult<()> {
        if clear_global_rule && global_rule.is_some() {
            return Err(PyValueError::new_err(
                "global_rule and clear_global_rule cannot both be provided",
            ));
        }
        let global = global_rule
            .as_ref()
            .map(|rule| parse_review_rule_instruments(rule, "global"))
            .transpose()?;
        let groups = account_group_rules
            .map(|rules| {
                rules
                    .iter()
                    .map(parse_review_rule_group)
                    .collect::<PyResult<Vec<_>>>()
            })
            .transpose()?;
        let accounts = account_rules
            .map(|rules| {
                rules
                    .iter()
                    .map(parse_review_rule_account)
                    .collect::<PyResult<Vec<_>>>()
            })
            .transpose()?;

        py.detach(|| {
            self.inner.review_rule(name, |settings| {
                if clear_global_rule || global.is_some() {
                    settings.set_global(global)?;
                }
                if let Some(groups) = groups {
                    settings.set_account_group_rules(groups)?;
                }
                if let Some(accounts) = accounts {
                    settings.set_account_rules(accounts)?;
                }
                Ok::<(), ReviewRulePolicyError>(())
            })
        })
        .map_err(convert_configure_error)
    }

    /// Retune a registered order-size-limit policy at runtime.
    ///
    /// ``name`` must match the name given to the policy at registration time.
    /// The barrier arguments mirror those of
    /// :meth:`~ReadyEngineBuilder._add_builtin_order_size_limit`.
    ///
    /// ``broker=None`` and axis arguments passed as ``None`` are left
    /// unchanged; ``clear_broker=True`` removes the broker barrier. An empty
    /// list replaces that axis with an empty set. Clearing every axis is valid;
    /// the policy then admits every order without reading order fields.
    /// Quantity caps resolve by underlying asset and
    /// notional caps by settlement asset. An absent cap constrains nothing and
    /// a matching barrier without that metric is skipped during lookup; a cap
    /// explicitly set to zero rejects positive metric values and admits a value
    /// of exactly zero.
    #[pyo3(signature = (name, *, broker = None, clear_broker = false, asset_barriers = None, account_asset_barriers = None))]
    fn order_size_limit<'py>(
        &self,
        py: Python<'py>,
        name: &str,
        broker: Option<Bound<'py, PyAny>>,
        clear_broker: bool,
        asset_barriers: Option<Vec<Bound<'py, PyAny>>>,
        account_asset_barriers: Option<Vec<Bound<'py, PyAny>>>,
    ) -> PyResult<()> {
        if clear_broker && broker.is_some() {
            return Err(PyValueError::new_err(
                "broker and clear_broker cannot both be provided",
            ));
        }
        let broker_barrier = broker
            .as_ref()
            .map(parse_order_size_broker_barrier)
            .transpose()?;
        let asset: Option<Vec<OrderSizeAssetBarrier>> = asset_barriers
            .map(|v| {
                v.iter()
                    .map(parse_order_size_asset_barrier)
                    .collect::<PyResult<Vec<_>>>()
            })
            .transpose()?;
        let account_asset: Option<Vec<OrderSizeAccountAssetBarrier>> = account_asset_barriers
            .map(|v| {
                v.iter()
                    .map(parse_order_size_account_asset_barrier)
                    .collect::<PyResult<Vec<_>>>()
            })
            .transpose()?;

        py.detach(|| {
            self.inner.order_size_limit(name, |s| {
                if clear_broker {
                    s.set_broker(None)?;
                } else if let Some(b) = &broker_barrier {
                    s.set_broker(Some(b.clone()))?;
                }
                if let Some(a) = &asset {
                    s.set_asset_barriers(a.clone())?;
                }
                if let Some(aa) = &account_asset {
                    s.set_account_asset_barriers(aa.clone())?;
                }
                Ok::<_, openpit::pretrade::policies::OrderSizeLimitPolicyError>(())
            })
        })
        .map_err(convert_configure_error)
    }

    /// Retune a registered spot-funds policy at runtime.
    ///
    /// ``name`` must match the name given to the policy at registration time.
    /// ``global_slippage_bps`` replaces the global slippage when provided.
    /// ``pricing_source`` and ``overrides`` use the named entities from
    /// ``openpit.pretrade.policies``.
    /// ``global_limit_mode`` replaces the global insufficient-funds limit mode
    /// when provided. ``account_limit_modes`` and ``account_group_limit_modes``
    /// pin or clear per-account and per-account-group limit-mode overrides via
    /// the named entities from ``openpit.pretrade.policies``.
    /// ``short_limits`` takes the same entry type as ``position_limits`` and
    /// bounds only short sales. Setting it allows sales beyond inventory
    /// while the projected position stays at or above minus the depth; the
    /// depth also applies in track-only mode and never authorizes spending
    /// the quote asset. The proceeds of the part of a sale beyond inventory
    /// are held apart from free funds until a buy covers the short; a cover
    /// within the open short is never refused for funds, releases the held
    /// proceeds in proportion to the covered quantity and settles the rest of
    /// its cost in free funds, even below zero. While free funds in the
    /// settlement currency are negative, a new short sale fails with
    /// ``ShortSaleRestriction`` in the order's limit mode. Each change of the
    /// held proceeds is reported in ``AccountOutcomeEntry.short_proceeds``,
    /// and ``AccountAdjustmentBalanceOperation.short_proceeds`` corrects them.
    /// The mode defaults to ``RuleMode.REJECT``; explicit
    /// ``None`` as the limit clears only that mode. A repeated key raises
    /// ``PolicyConfigureError`` without applying any changes. A Reject breach
    /// rejects with ``PositionLimitExceeded`` at Order scope; a review breach
    /// adds a ``PositionLimitExceeded`` review mark with the depth's mode.
    /// Clearing the last entry restores ordinary funds checks for the asset.
    /// A change applies from the next order.
    ///
    /// ``position_limits`` pins, replaces, or clears a bound keyed by account,
    /// asset and rule mode. The mode defaults to ``RuleMode.REJECT``. Each
    /// entry requires a limit; explicit ``None`` clears only that mode.
    /// An invalid mode raises ``ValueError`` before core configuration is
    /// attempted.
    /// A repeated key raises ``PolicyConfigureError`` without applying any
    /// changes. The checked position starts with recorded available plus held.
    /// Long projections add open incoming; short projections subtract open
    /// held. Fills and releases never take either below zero; when an account
    /// adjustment leaves the order side's one negative, that projection is
    /// undefined and every configured limit reports ``PositionLimitExceeded``
    /// in its own mode. Only the side the order moves toward is checked, so a
    /// reducing order passes while its projection stays within the inclusive
    /// bound. A breach rejects the order with
    /// ``PositionLimitExceeded`` at Order scope in Reject mode. A review
    /// breach adds a ``PositionLimitExceeded`` review mark with the limit's
    /// mode. An inexact projection rejects with ``ArithmeticOverflow`` at
    /// Order scope in every mode. Changes apply from the next order without
    /// re-evaluating open reservations.
    #[pyo3(signature = (name, *, global_slippage_bps = None, pricing_source = None, overrides = vec![], global_limit_mode = None, account_limit_modes = vec![], account_group_limit_modes = vec![], position_limits = vec![], short_limits = vec![]))]
    #[allow(clippy::too_many_arguments)]
    fn spot_funds(
        &self,
        py: Python<'_>,
        name: &str,
        global_slippage_bps: Option<u16>,
        pricing_source: Option<Bound<'_, PyAny>>,
        overrides: Vec<Bound<'_, PyAny>>,
        global_limit_mode: Option<Bound<'_, PyAny>>,
        account_limit_modes: Vec<Bound<'_, PyAny>>,
        account_group_limit_modes: Vec<Bound<'_, PyAny>>,
        position_limits: Vec<Bound<'_, PyAny>>,
        short_limits: Vec<Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        let parsed_pricing_source = pricing_source
            .as_ref()
            .map(parse_spot_funds_pricing_source_entity)
            .transpose()?;
        let parsed_overrides: Vec<(SpotFundsOverrideTarget, SpotFundsOverride)> = overrides
            .iter()
            .map(parse_spot_funds_override_entity)
            .collect::<PyResult<_>>()?;
        let parsed_global_limit_mode = global_limit_mode
            .as_ref()
            .map(parse_spot_funds_limit_mode_entity)
            .transpose()?;
        let parsed_account_limit_modes: Vec<(AccountId, Option<SpotFundsLimitMode>)> =
            account_limit_modes
                .iter()
                .map(parse_spot_funds_account_limit_mode_entity)
                .collect::<PyResult<_>>()?;
        let parsed_account_group_limit_modes: Vec<(AccountGroupId, Option<SpotFundsLimitMode>)> =
            account_group_limit_modes
                .iter()
                .map(parse_spot_funds_account_group_limit_mode_entity)
                .collect::<PyResult<_>>()?;
        let parsed_position_limits: Vec<(AccountId, Asset, RuleMode, Option<Quantity>)> =
            position_limits
                .iter()
                .map(parse_spot_funds_position_limit_entity)
                .collect::<PyResult<_>>()?;

        let parsed_short_limits: Vec<(AccountId, Asset, RuleMode, Option<Quantity>)> = short_limits
            .iter()
            .map(parse_spot_funds_position_limit_entity)
            .collect::<PyResult<_>>()?;

        py.detach(|| {
            self.inner.spot_funds(name, |s| {
                if let Some(bps) = global_slippage_bps {
                    s.set_global_slippage_bps(bps)?;
                }
                if let Some(src) = parsed_pricing_source {
                    s.set_pricing_source(src);
                }
                for (target, ovr) in &parsed_overrides {
                    s.set_override(*target, *ovr)?;
                }
                if let Some(mode) = parsed_global_limit_mode {
                    s.set_global_limit_mode(mode);
                }
                for (account_id, mode) in &parsed_account_limit_modes {
                    s.set_account_limit_mode(*account_id, *mode);
                }
                for (account_group_id, mode) in &parsed_account_group_limit_modes {
                    s.set_account_group_limit_mode(*account_group_id, *mode);
                }
                s.set_position_limits(parsed_position_limits)?;
                s.set_short_limits(parsed_short_limits)?;
                Ok::<_, openpit::pretrade::policies::SpotFundsConfigError>(())
            })
        })
        .map_err(convert_configure_error)?;
        // None of these axes can change a P&L barrier, so no account block is
        // ever reported here.
        Ok(())
    }

    /// Retune the account P&L bounds axis of a spot-funds policy.
    ///
    /// ``name`` must match the name given to the policy at registration time.
    /// Omitted lists or ``None`` stay unchanged. A supplied global list
    /// replaces every mode of the global slot. A supplied group or account list
    /// replaces that tier wholesale: every group or account, every mode. An
    /// empty list clears the corresponding tier or global slot. Repeated modes
    /// for the same target raise ``PolicyConfigureError`` and leave all
    /// settings unchanged. Each barrier needs at least one bound. With a known
    /// effective account currency, an account-tier mismatch fails closed and
    /// blocks the account; account-group and global mismatches are skipped. A
    /// known-currency account with no account barrier and no matching fallback
    /// has no effective barrier, but its PnL keeps accumulating and publishing.
    /// Without an effective currency, the first in-scope barrier applies.
    /// Bounds are compared as stored and are never FX-converted.
    ///
    /// An account whose effective barrier changed is evaluated against its
    /// stored account P&L before this call returns: an already halted account,
    /// or one already beyond the new Reject-mode barrier, is blocked here
    /// before its next fill, and the returned result carries the block the
    /// engine has already recorded. Each ``AccountBlockOutcome`` identifies the
    /// affected account together with its newly inserted block. Removing the
    /// last effective barrier reports no block and does not release an existing
    /// block. Clearing an override can expose a fallback barrier; the fallback
    /// is evaluated normally and may record and report a block.
    ///
    /// Raises:
    ///     ValueError: If a mode or barrier value is invalid. Validation
    ///     happens
    ///         during this call, before core configuration is attempted.
    ///     PolicyConfigureError: If the policy is not found, has the wrong
    ///     type,
    ///         or the new settings fail core validation.
    #[pyo3(signature = (name, *, global_barriers = None, account_group_barriers = None, account_barriers = None))]
    fn spot_funds_pnl_bounds_killswitch(
        &self,
        py: Python<'_>,
        name: &str,
        global_barriers: Option<Vec<Bound<'_, PyAny>>>,
        account_group_barriers: Option<Vec<Bound<'_, PyAny>>>,
        account_barriers: Option<Vec<Bound<'_, PyAny>>>,
    ) -> PyResult<PyAccountBlockOutcomes> {
        let global = global_barriers
            .map(|v| {
                v.iter()
                    .map(parse_spot_funds_pnl_bounds_barrier)
                    .collect::<PyResult<Vec<_>>>()
            })
            .transpose()?;
        let account_group: Option<Vec<SpotFundsPnlBoundsAccountGroupBarrier>> =
            account_group_barriers
                .map(|v| {
                    v.iter()
                        .map(parse_spot_funds_pnl_account_group_barrier)
                        .collect::<PyResult<_>>()
                })
                .transpose()?;
        let account: Option<Vec<SpotFundsPnlBoundsAccountBarrier>> = account_barriers
            .map(|v| {
                v.iter()
                    .map(parse_spot_funds_pnl_account_barrier)
                    .collect::<PyResult<_>>()
            })
            .transpose()?;

        let inner = py
            .detach(|| {
                self.inner.spot_funds(name, |s| {
                    if let Some(v) = &global {
                        s.set_pnl_global_barriers(v.iter().cloned())?;
                    }
                    if let Some(v) = &account_group {
                        s.set_pnl_account_group_barriers(v.iter().cloned())?;
                    }
                    if let Some(v) = &account {
                        s.set_pnl_account_barriers(v.iter().cloned())?;
                    }
                    Ok::<_, openpit::pretrade::policies::SpotFundsConfigError>(())
                })
            })
            .map_err(convert_configure_error)?;
        Ok(PyAccountBlockOutcomes { inner })
    }

    /// Force-set the live accumulated account P&L state for a spot-funds
    /// policy.
    ///
    /// ``name`` must match the name given to the policy at registration time.
    /// Unlike :meth:`spot_funds_pnl_bounds_killswitch`, which retunes bounds
    /// and never touches accumulated P&L, this is an absolute assignment
    /// (upsert) of the live accumulator for ``account``. A numeric value
    /// beyond an effective Reject-mode bound returns the policy-reported block.
    /// A review-mode breach returns no block and no review mark: configuration
    /// emits no marks. A halted value with an effective barrier of any mode
    /// returns the block, even when the account is already blocked. The engine
    /// processes the block before returning and preserves the existing first
    /// cause.
    #[pyo3(signature = (name, *, account, state))]
    fn set_spot_funds_account_pnl(
        &self,
        py: Python<'_>,
        name: &str,
        account: &Bound<'_, PyAny>,
        state: &Bound<'_, PyAny>,
    ) -> PyResult<PyPolicyConfigurationResult> {
        let account = parse_account_id_input(account)?;
        let state = parse_pnl_state_input(state)?;
        let inner = py
            .detach(|| self.inner.set_spot_funds_account_pnl(name, account, state))
            .map_err(convert_configure_error)?;
        Ok(PyPolicyConfigurationResult { inner })
    }
}

/// Handle to the engine's account-group registry and pre-trade block controls.
///
/// Obtained from ``Engine.accounts()``. The handle shares the engine's single
/// account control state, so changes made through it are visible to every other
/// handle and to new operations. It inherits the engine's synchronization
/// mode.
/// Membership, retirement, Spot Funds retunes and all currency setters/clearers
/// are caller-guaranteed exclusive in every mode, including ``full_sync``.
/// Before effective currency changes, explicitly clear and zero the account,
/// including group moves, group currency, global/default currency and
/// retirement clearing an account override. The SDK does not validate activity,
/// reset, convert or recalculate state. In-flight operations keep resolved
/// values.
///
/// For an example of good practice in building a control plane on this SDK,
/// see `Pit Officer <http://officer.openpit.dev/>`_.
#[pyclass(name = "Accounts", module = "openpit")]
struct PyAccounts {
    inner: Accounts<PyStorageFactory>,
}

#[pymethods]
impl PyAccounts {
    /// Register accounts in a group atomically.
    ///
    /// If joining changes effective currency, stored PnL and cost basis
    /// accumulated under the previous one lose their meaning; the SDK
    /// guarantees nothing about them.
    /// If membership changes the effective PnL barrier, this call checks
    /// current account PnL, treating an unset ledger as zero and halted state
    /// as a breach, and latches any resulting account block before returning.
    /// An unchanged effective barrier is not checked again.
    #[pyo3(signature = (accounts, group))]
    fn register_group(
        &self,
        py: Python<'_>,
        accounts: &Bound<'_, PyAny>,
        group: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        let group = parse_account_group_id_input(group)?;
        let account_ids = accounts
            .try_iter()?
            .map(|item| parse_account_id_input(&item?))
            .collect::<PyResult<Vec<_>>>()?;
        py.detach(|| self.inner.register_group(&account_ids, group))
            .map_err(convert_account_group_error)
    }

    /// Remove accounts from a group atomically.
    ///
    /// If leaving changes effective currency, stored PnL and cost basis
    /// accumulated under the previous one lose their meaning; the SDK
    /// guarantees nothing about them.
    /// If membership changes the effective PnL barrier, this call checks
    /// current account PnL, treating an unset ledger as zero and halted state
    /// as a breach, and latches any resulting account block before returning.
    /// An unchanged effective barrier is not checked again.
    #[pyo3(signature = (accounts, group))]
    fn unregister_group(
        &self,
        py: Python<'_>,
        accounts: &Bound<'_, PyAny>,
        group: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        let group = parse_account_group_id_input(group)?;
        let account_ids = accounts
            .try_iter()?
            .map(|item| parse_account_id_input(&item?))
            .collect::<PyResult<Vec<_>>>()?;
        py.detach(|| self.inner.unregister_group(&account_ids, group))
            .map_err(convert_account_group_error)
    }

    /// Policy callbacks use ``ctx.account_group`` for the cheaper operation
    /// snapshot.
    #[pyo3(signature = (account))]
    fn group_of(
        &self,
        py: Python<'_>,
        account: &Bound<'_, PyAny>,
    ) -> PyResult<Option<Py<PyAccountGroupId>>> {
        let account_id = parse_account_id_input(account)?;
        let group = py.detach(|| self.inner.group_of(account_id));
        match group {
            Some(g) => Py::new(py, PyAccountGroupId { inner: g }).map(Some),
            None => Ok(None),
        }
    }

    /// Set an explicit currency for an account.
    ///
    /// Effective currency resolves from the account, then its group, then
    /// ``AccountGroupId.DEFAULT``.
    ///
    /// This write is unchecked and re-evaluates nothing. Stored PnL and cost
    /// basis accumulated under a different effective currency lose their
    /// meaning; the SDK guarantees nothing about them and does not convert,
    /// detect, or report the change. Barrier selection itself stays
    /// deterministic: new operations resolve the new effective currency;
    /// in-flight operations keep values already resolved in their snapshot.
    #[pyo3(signature = (account, asset))]
    fn set_currency(
        &self,
        py: Python<'_>,
        account: &Bound<'_, PyAny>,
        asset: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        let account_id = parse_account_id_input(account)?;
        let asset = parse_asset_input(asset)?;
        py.detach(|| self.inner.set_currency(account_id, asset));
        Ok(())
    }

    /// Clear an account's explicit currency.
    ///
    /// Effective currency resolves from the account, then its group, then
    /// ``AccountGroupId.DEFAULT``.
    ///
    /// This write is unchecked and re-evaluates nothing. Stored PnL and cost
    /// basis accumulated under a different effective currency lose their
    /// meaning; the SDK guarantees nothing about them and does not convert,
    /// detect, or report the change. Barrier selection itself stays
    /// deterministic: new operations resolve the new effective currency;
    /// in-flight operations keep values already resolved in their snapshot.
    #[pyo3(signature = (account))]
    fn clear_currency(&self, py: Python<'_>, account: &Bound<'_, PyAny>) -> PyResult<()> {
        let account_id = parse_account_id_input(account)?;
        py.detach(|| self.inner.clear_currency(account_id));
        Ok(())
    }

    /// Set the currency inherited by accounts in a group.
    ///
    /// ``AccountGroupId.DEFAULT`` is allowed and represents the global default
    /// tier. Effective currency resolves from the account, then its group, then
    /// ``AccountGroupId.DEFAULT``. This write is unchecked and re-evaluates
    /// nothing. Stored PnL and cost basis accumulated under a different
    /// effective currency lose their meaning; the SDK guarantees nothing about
    /// them and does not convert, detect, or report the change. Barrier
    /// selection remains deterministic: new operations resolve the new
    /// currency; in-flight operations retain their already resolved snapshot
    /// values.
    #[pyo3(signature = (group, asset))]
    fn set_group_currency(
        &self,
        py: Python<'_>,
        group: &Bound<'_, PyAny>,
        asset: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        let group_id = parse_account_group_id_input_allow_default(group)?;
        let asset = parse_asset_input(asset)?;
        py.detach(|| self.inner.set_group_currency(group_id, asset));
        Ok(())
    }

    /// Clear the currency inherited by accounts in a group.
    ///
    /// ``AccountGroupId.DEFAULT`` is allowed and represents the global default
    /// tier. Effective currency resolves from the account, then its group, then
    /// ``AccountGroupId.DEFAULT``. This write is unchecked and re-evaluates
    /// nothing. Stored PnL and cost basis accumulated under a different
    /// effective currency lose their meaning; the SDK guarantees nothing about
    /// them and does not convert, detect, or report the change. Barrier
    /// selection remains deterministic: new operations resolve the new
    /// currency; in-flight operations retain their already resolved snapshot
    /// values.
    #[pyo3(signature = (group))]
    fn clear_group_currency(&self, py: Python<'_>, group: &Bound<'_, PyAny>) -> PyResult<()> {
        let group_id = parse_account_group_id_input_allow_default(group)?;
        py.detach(|| self.inner.clear_group_currency(group_id));
        Ok(())
    }

    #[pyo3(signature = (account, reason))]
    fn block(&self, py: Python<'_>, account: &Bound<'_, PyAny>, reason: String) -> PyResult<()> {
        let account_id = parse_account_id_input(account)?;
        py.detach(|| self.inner.block(account_id, reason));
        Ok(())
    }

    /// Restore a persisted account block with its original cause.
    ///
    /// Later pre-trade requests reject with it before policies run. Provenance
    /// is not restored, so rollback cannot remove it; only `unblock` can. User
    /// data remains opaque bits with no engine-known referent after restart.
    ///
    /// The first cause in the account's own slot wins. Group and engine-wide
    /// blocks leave that slot free; checks prefer account, group, then
    /// engine-wide causes.
    ///
    /// Call on a newly built engine before pre-trade, adjustments, reports,
    /// drop copy, policy reconfiguration, or group changes can record a cause
    /// for this account. Do not race those operations with this call: a
    /// provisional cause can win, then roll back and leave no block.
    ///
    /// Constructing `AccountBlock` raises `ValueError` for an unrecognized code
    /// and `OverflowError` for a token outside `0..2**64-1`. This method raises
    /// `OverflowError` only where the platform word is narrower than 64 bits.
    #[pyo3(signature = (account, cause))]
    fn block_with_cause(
        &self,
        py: Python<'_>,
        account: &Bound<'_, PyAny>,
        cause: PyRef<'_, PyAccountBlock>,
    ) -> PyResult<()> {
        let account_id = parse_account_id_input(account)?;
        let cause = account_block_to_core(&cause)?;
        py.detach(|| self.inner.block_with_cause(account_id, cause));
        Ok(())
    }

    #[pyo3(signature = (account))]
    fn unblock(&self, py: Python<'_>, account: &Bound<'_, PyAny>) -> PyResult<()> {
        let account_id = parse_account_id_input(account)?;
        py.detach(|| self.inner.unblock(account_id));
        Ok(())
    }

    fn unblock_all(&self, py: Python<'_>) {
        py.detach(|| self.inner.unblock_all());
    }

    #[pyo3(signature = (account, reason))]
    fn replace_block_reason(
        &self,
        py: Python<'_>,
        account: &Bound<'_, PyAny>,
        reason: String,
    ) -> PyResult<()> {
        let account_id = parse_account_id_input(account)?;
        py.detach(|| self.inner.replace_block_reason(account_id, reason))
            .map_err(convert_account_block_error)
    }

    #[pyo3(signature = (group, reason))]
    fn block_group(
        &self,
        py: Python<'_>,
        group: &Bound<'_, PyAny>,
        reason: String,
    ) -> PyResult<()> {
        let group_id = parse_account_group_id_input(group)?;
        py.detach(|| self.inner.block_group(group_id, reason))
            .map_err(convert_account_block_error)
    }

    #[pyo3(signature = (group))]
    fn unblock_group(&self, py: Python<'_>, group: &Bound<'_, PyAny>) -> PyResult<()> {
        let group_id = parse_account_group_id_input(group)?;
        py.detach(|| self.inner.unblock_group(group_id))
            .map_err(convert_account_block_error)
    }

    #[pyo3(signature = (group, reason))]
    fn replace_group_block_reason(
        &self,
        py: Python<'_>,
        group: &Bound<'_, PyAny>,
        reason: String,
    ) -> PyResult<()> {
        let group_id = parse_account_group_id_input(group)?;
        py.detach(|| self.inner.replace_group_block_reason(group_id, reason))
            .map_err(convert_account_block_error)
    }
}

#[pyclass(name = "Reject", module = "openpit.pretrade", from_py_object)]
#[derive(Clone, Debug)]
struct PyReject {
    code: String,
    reason: String,
    details: String,
    policy: String,
    scope: String,
    user_data: u64,
    mode: RuleMode,
}

#[pymethods]
impl PyReject {
    #[getter]
    fn code(&self) -> String {
        self.code.clone()
    }

    #[getter]
    fn reason(&self) -> String {
        self.reason.clone()
    }

    #[getter]
    fn details(&self) -> String {
        self.details.clone()
    }

    #[getter]
    fn policy(&self) -> String {
        self.policy.clone()
    }

    #[getter]
    fn scope(&self) -> String {
        self.scope.clone()
    }

    /// Enforcement mode for the pre-trade start and main stages.
    ///
    /// Returns `Reject`, `ReviewWithHold`, or `ReviewWithoutHold`.
    /// Both stages report evaluation failures as `Reject`.
    /// Any account-adjustment entry rejects the batch and is reported as
    /// `Reject`. Drop copy applies bookkeeping in every mode,
    /// aborts on evaluation failures, and omits review marks and their
    /// account blocks.
    #[getter]
    fn mode(&self) -> &'static str {
        self.mode.as_str()
    }

    #[getter]
    fn user_data(&self) -> u64 {
        self.user_data
    }

    fn __repr__(&self) -> String {
        format!(
            "Reject(code={:?}, reason={:?}, details={:?}, policy={:?}, scope={:?}, mode={:?}, user_data={})",
            self.code,
            self.reason,
            self.details,
            self.policy,
            self.scope,
            self.mode.as_str(),
            self.user_data
        )
    }
}

#[pyclass(name = "StartResult", module = "openpit.pretrade")]
struct PyStartPreTradeResult {
    request: Option<Py<PyRequest>>,
    rejects: Vec<PyReject>,
    reviews: Vec<PyReject>,
}

#[pymethods]
impl PyStartPreTradeResult {
    /// Whether the start stage found no rejects. Check `reviews` for marks
    /// that require a human decision before submission.
    #[getter]
    fn ok(&self) -> bool {
        self.rejects.is_empty()
    }

    #[getter]
    fn request(&self, py: Python<'_>) -> Option<Py<PyRequest>> {
        self.request.as_ref().map(|request| request.clone_ref(py))
    }

    #[getter]
    fn rejects(&self) -> Vec<PyReject> {
        self.rejects.clone()
    }

    /// Review marks from the start stage. Execute the request to get the final
    /// verdict and check the execution result's review marks before submission.
    #[getter]
    fn reviews(&self) -> Vec<PyReject> {
        self.reviews.clone()
    }

    /// Same as `ok`. Check `reviews` before submission.
    fn __bool__(&self) -> bool {
        self.ok()
    }

    fn __repr__(&self) -> String {
        if self.rejects.is_empty() {
            if self.reviews.is_empty() {
                "StartResult(ok=True)".to_owned()
            } else {
                format!("StartResult(ok=True, reviews={})", self.reviews.len())
            }
        } else {
            format!("StartResult(ok=False, rejects={})", self.rejects.len())
        }
    }
}

#[pyclass(name = "ExecuteResult", module = "openpit.pretrade")]
struct PyExecuteResult {
    reservation: Option<Py<PyReservation>>,
    rejects: Vec<PyReject>,
    reviews: Vec<PyReject>,
}

impl PyExecuteResult {
    fn from_reservation(py: Python<'_>, reservation: PreTradeReservation) -> PyResult<Self> {
        let reviews = reservation.reviews().iter().map(convert_reject).collect();
        Ok(Self {
            reservation: Some(Py::new(
                py,
                PyReservation {
                    inner: RefCell::new(Some(reservation)),
                },
            )?),
            rejects: Vec::new(),
            reviews,
        })
    }
}

#[pyclass(name = "DropCopyResult", module = "openpit.pretrade")]
struct PyDropCopyResult {
    operation: Option<Py<PyDropCopyOperation>>,
    rejects: Vec<PyReject>,
}

#[pymethods]
impl PyDropCopyResult {
    #[getter]
    fn ok(&self) -> bool {
        self.rejects.is_empty()
    }

    #[getter]
    fn operation(&self, py: Python<'_>) -> Option<Py<PyDropCopyOperation>> {
        self.operation
            .as_ref()
            .map(|operation| operation.clone_ref(py))
    }

    #[getter]
    fn rejects(&self) -> Vec<PyReject> {
        self.rejects.clone()
    }

    fn __bool__(&self) -> bool {
        self.ok()
    }

    fn __repr__(&self) -> String {
        if self.ok() {
            "DropCopyResult(ok=True)".to_owned()
        } else {
            format!("DropCopyResult(ok=False, rejects={})", self.rejects.len())
        }
    }
}

#[pymethods]
impl PyExecuteResult {
    /// Whether the evaluated stages found no rejects. Check `reviews` for
    /// marks that require a human decision before submission.
    #[getter]
    fn ok(&self) -> bool {
        self.rejects.is_empty()
    }

    #[getter]
    fn reservation(&self, py: Python<'_>) -> Option<Py<PyReservation>> {
        self.reservation
            .as_ref()
            .map(|reservation| reservation.clone_ref(py))
    }

    #[getter]
    fn rejects(&self) -> Vec<PyReject> {
        self.rejects.clone()
    }

    /// Review marks from the stages that ran. A non-empty list requires a
    /// human decision before submission. Commit the reservation immediately
    /// and keep the order unsent. The reservation keeps holds and policy
    /// results only if every review mark is with-hold.
    /// On approval, rerun with `confirmed=True` and add `already_held=True`
    /// only if Spot Funds kept its own hold in the committed review.
    /// See `Reservation` for the lifecycle.
    #[getter]
    fn reviews(&self) -> Vec<PyReject> {
        self.reviews.clone()
    }

    /// Same as `ok`. Check `reviews` before submission.
    fn __bool__(&self) -> bool {
        self.ok()
    }

    fn __repr__(&self) -> String {
        if self.ok() {
            if self.reviews.is_empty() {
                "ExecuteResult(ok=True)".to_owned()
            } else {
                format!("ExecuteResult(ok=True, reviews={})", self.reviews.len())
            }
        } else {
            format!("ExecuteResult(ok=False, rejects={})", self.rejects.len())
        }
    }
}

#[pyclass(name = "AccountAdjustmentBatchResult", module = "openpit.pretrade")]
struct PyAccountAdjustmentBatchResult {
    failed_index: Option<usize>,
    rejects: Vec<PyReject>,
    outcomes: Vec<PyAccountAdjustmentOutcome>,
    account_blocks: Vec<PyAccountBlock>,
}

#[pymethods]
impl PyAccountAdjustmentBatchResult {
    #[getter]
    fn ok(&self) -> bool {
        self.rejects.is_empty()
    }

    #[getter]
    fn failed_index(&self) -> Option<usize> {
        self.failed_index
    }

    #[getter]
    fn rejects(&self) -> Vec<PyReject> {
        self.rejects.clone()
    }

    #[getter]
    fn outcomes(&self) -> Vec<PyAccountAdjustmentOutcome> {
        self.outcomes.clone()
    }

    #[getter]
    fn account_blocks(&self) -> Vec<PyAccountBlock> {
        self.account_blocks.clone()
    }

    fn __bool__(&self) -> bool {
        self.ok()
    }

    fn __repr__(&self) -> String {
        match self.failed_index {
            Some(index) => format!(
                "AccountAdjustmentBatchResult(ok=False, failed_index={index}, rejects={})",
                self.rejects.len()
            ),
            _ => "AccountAdjustmentBatchResult(ok=True)".to_owned(),
        }
    }
}

#[pyclass(
    name = "OutcomeAmount",
    module = "openpit.pretrade",
    from_py_object,
    frozen
)]
#[derive(Clone)]
struct PyOutcomeAmount {
    delta: PositionSize,
    absolute: PositionSize,
}

#[pymethods]
impl PyOutcomeAmount {
    #[new]
    #[pyo3(signature = (*, delta, absolute))]
    fn new(delta: &Bound<'_, PyAny>, absolute: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            delta: parse_position_size_input(delta)?,
            absolute: parse_position_size_input(absolute)?,
        })
    }

    #[getter]
    fn delta(&self) -> PyPositionSize {
        PyPositionSize { inner: self.delta }
    }

    #[getter]
    fn absolute(&self) -> PyPositionSize {
        PyPositionSize {
            inner: self.absolute,
        }
    }

    fn __repr__(&self) -> String {
        format!(
            "OutcomeAmount(delta={}, absolute={})",
            self.delta, self.absolute
        )
    }
}

#[pyclass(
    name = "PnlOutcomeAmount",
    module = "openpit.pretrade",
    from_py_object,
    frozen
)]
#[derive(Clone)]
struct PyPnlOutcomeAmount {
    delta: Pnl,
    absolute: Pnl,
}

#[pymethods]
impl PyPnlOutcomeAmount {
    #[new]
    #[pyo3(signature = (*, delta, absolute))]
    fn new(delta: &Bound<'_, PyAny>, absolute: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            delta: parse_pnl_input(delta)?,
            absolute: parse_pnl_input(absolute)?,
        })
    }

    #[getter]
    fn delta(&self) -> PyPnl {
        PyPnl { inner: self.delta }
    }

    #[getter]
    fn absolute(&self) -> PyPnl {
        PyPnl {
            inner: self.absolute,
        }
    }

    fn __repr__(&self) -> String {
        format!(
            "PnlOutcomeAmount(delta={}, absolute={})",
            self.delta, self.absolute
        )
    }
}

/// Reason why a realized-PnL value could not be calculated.
///
/// When failures coincide, SpotFunds uses this priority from highest to lowest:
/// `ARITHMETIC_OVERFLOW`, `MISSING_ACCOUNT_CURRENCY`, `MISSING_FX`,
/// `MISSING_COST_BASIS`, then `MISSING_INITIAL_PNL`.
#[pyclass(
    name = "PnlHaltReason",
    module = "openpit.pretrade",
    frozen,
    eq,
    eq_int,
    from_py_object
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PyPnlHaltReason {
    /// A required FX quote was unavailable.
    #[pyo3(name = "MISSING_FX")]
    MissingFx = 1,
    /// The account currency required for the PnL ledger was unavailable.
    #[pyo3(name = "MISSING_ACCOUNT_CURRENCY")]
    MissingAccountCurrency = 2,
    /// No authoritative initial PnL was available for this accumulator.
    #[pyo3(name = "MISSING_INITIAL_PNL")]
    MissingInitialPnl = 3,
    /// The position cost basis required for realized PnL was unavailable.
    #[pyo3(name = "MISSING_COST_BASIS")]
    MissingCostBasis = 4,
    /// PnL arithmetic exceeded the supported numeric range.
    #[pyo3(name = "ARITHMETIC_OVERFLOW")]
    ArithmeticOverflow = 5,
}

impl PyPnlHaltReason {
    fn python_name(self) -> &'static str {
        match self {
            Self::MissingFx => "PnlHaltReason.MISSING_FX",
            Self::MissingAccountCurrency => "PnlHaltReason.MISSING_ACCOUNT_CURRENCY",
            Self::MissingInitialPnl => "PnlHaltReason.MISSING_INITIAL_PNL",
            Self::MissingCostBasis => "PnlHaltReason.MISSING_COST_BASIS",
            Self::ArithmeticOverflow => "PnlHaltReason.ARITHMETIC_OVERFLOW",
        }
    }
}

/// Realized-PnL result: either the amount or a halt reason.
#[pyclass(
    name = "PnlOutcome",
    module = "openpit.pretrade",
    from_py_object,
    frozen
)]
#[derive(Clone)]
struct PyPnlOutcome {
    pnl: Option<PyPnlOutcomeAmount>,
    halt_reason: Option<PyPnlHaltReason>,
}

#[pymethods]
impl PyPnlOutcome {
    /// Constructs a realized-PnL outcome.
    #[new]
    #[pyo3(signature = (*, pnl = None, halt_reason = None))]
    fn new(
        pnl: Option<PyPnlOutcomeAmount>,
        halt_reason: Option<PyPnlHaltReason>,
    ) -> PyResult<Self> {
        if pnl.is_some() == halt_reason.is_some() {
            return Err(PyValueError::new_err(
                "PnL outcome requires exactly one of pnl or halt_reason",
            ));
        }
        Ok(Self { pnl, halt_reason })
    }

    /// Computed PnL, or `None` when a halt reason is present.
    #[getter]
    fn pnl(&self) -> Option<PyPnlOutcomeAmount> {
        self.pnl.clone()
    }

    /// Reason why PnL could not be calculated, or `None` when it is available.
    #[getter]
    fn halt_reason(&self) -> Option<PyPnlHaltReason> {
        self.halt_reason
    }

    fn __repr__(&self) -> String {
        let pnl = self
            .pnl
            .as_ref()
            .map_or_else(|| "None".to_owned(), PyPnlOutcomeAmount::__repr__);
        let halt_reason = self
            .halt_reason
            .map_or("None", |reason| reason.python_name());
        format!("PnlOutcome(pnl={pnl}, halt_reason={halt_reason})")
    }
}

/// Account-level realized-PnL outcome.
///
/// Exactly one of `pnl` and `halt_reason` is present. SpotFunds engages the
/// account line only for a realizing fill or a nonzero fee. Opening,
/// same-direction, and zero-quantity fills without a nonzero fee, plus zero
/// fees alone, emit no account outcome and require no account currency or FX
/// for this line. A nonzero fee engages both position and account rows
/// regardless of fill quantity.
///
/// SpotFunds emits a halted outcome only for the report that transitions the
/// account accumulator to halted; later reports omit the unchanged halt.
#[pyclass(
    name = "AccountPnlOutcome",
    module = "openpit.pretrade",
    from_py_object,
    frozen
)]
#[derive(Clone)]
struct PyAccountPnlOutcome {
    policy_group_id: PolicyGroupId,
    account_id: AccountId,
    pnl: Option<PyPnlOutcomeAmount>,
    halt_reason: Option<PyPnlHaltReason>,
}

#[pymethods]
impl PyAccountPnlOutcome {
    /// Constructs an account-level PnL outcome.
    #[new]
    #[pyo3(signature = (*, policy_group_id, account_id, pnl = None, halt_reason = None))]
    fn new(
        policy_group_id: &Bound<'_, PyAny>,
        account_id: &Bound<'_, PyAny>,
        pnl: Option<PyPnlOutcomeAmount>,
        halt_reason: Option<PyPnlHaltReason>,
    ) -> PyResult<Self> {
        if pnl.is_some() == halt_reason.is_some() {
            return Err(PyValueError::new_err(
                "account PnL outcome requires exactly one of pnl or halt_reason",
            ));
        }
        Ok(Self {
            policy_group_id: parse_policy_group_id_input(policy_group_id)?,
            account_id: parse_account_id_input(account_id)?,
            pnl,
            halt_reason,
        })
    }

    /// Policy-group tag of the policy that produced this outcome.
    #[getter]
    fn policy_group_id(&self) -> u16 {
        self.policy_group_id.value()
    }

    /// Account that owns the realized-PnL ledger.
    #[getter]
    fn account_id(&self) -> PyAccountId {
        PyAccountId {
            inner: self.account_id,
        }
    }

    /// Computed PnL, or `None` when a halt reason is present.
    #[getter]
    fn pnl(&self) -> Option<PyPnlOutcomeAmount> {
        self.pnl.clone()
    }

    /// Reason why PnL could not be calculated, or `None` when it is available.
    #[getter]
    fn halt_reason(&self) -> Option<PyPnlHaltReason> {
        self.halt_reason
    }

    fn __repr__(&self) -> String {
        let pnl = self
            .pnl
            .as_ref()
            .map_or_else(|| "None".to_owned(), PyPnlOutcomeAmount::__repr__);
        let halt_reason = self
            .halt_reason
            .map_or("None", |reason| reason.python_name());
        // identifier(approved): repr is the identifier rendering surface
        format!(
            "AccountPnlOutcome(policy_group_id={}, account_id={}, pnl={}, halt_reason={})",
            self.policy_group_id.value(),
            self.account_id,
            pnl,
            halt_reason,
        )
    }
}

#[pyclass(
    name = "ShortProceedsOutcome",
    module = "openpit.pretrade",
    from_py_object,
    frozen
)]
#[derive(Clone)]
struct PyShortProceedsOutcome {
    currency: Asset,
    amount: PyOutcomeAmount,
}

#[pymethods]
impl PyShortProceedsOutcome {
    #[new]
    #[pyo3(signature = (*, currency, amount))]
    fn new(currency: &Bound<'_, PyAny>, amount: PyRef<'_, PyOutcomeAmount>) -> PyResult<Self> {
        Ok(Self {
            currency: parse_asset_input(currency)?,
            amount: amount.clone(),
        })
    }

    #[getter]
    fn currency(&self) -> String {
        self.currency.to_string()
    }

    #[getter]
    fn amount(&self) -> PyOutcomeAmount {
        self.amount.clone()
    }

    fn __repr__(&self) -> String {
        format!(
            "ShortProceedsOutcome(currency={:?}, amount={})",
            self.currency.to_string(),
            self.amount.__repr__(),
        )
    }
}

#[pyclass(
    name = "AccountOutcomeEntry",
    module = "openpit.pretrade",
    from_py_object,
    frozen
)]
#[derive(Clone)]
struct PyAccountOutcomeEntry {
    asset: Asset,
    balance: Option<PyOutcomeAmount>,
    held: Option<PyOutcomeAmount>,
    incoming: Option<PyOutcomeAmount>,
    realized_pnl: Option<PyPnlOutcome>,
    average_entry_price: Option<Price>,
    short_proceeds: Option<PyShortProceedsOutcome>,
}

#[pymethods]
impl PyAccountOutcomeEntry {
    #[new]
    #[pyo3(signature = (*, asset, balance = None, held = None, incoming = None, realized_pnl = None, average_entry_price = None, short_proceeds = None))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        asset: &Bound<'_, PyAny>,
        balance: Option<PyRef<'_, PyOutcomeAmount>>,
        held: Option<PyRef<'_, PyOutcomeAmount>>,
        incoming: Option<PyRef<'_, PyOutcomeAmount>>,
        realized_pnl: Option<PyRef<'_, PyPnlOutcome>>,
        average_entry_price: Option<&Bound<'_, PyAny>>,
        short_proceeds: Option<PyRef<'_, PyShortProceedsOutcome>>,
    ) -> PyResult<Self> {
        Ok(Self {
            asset: parse_asset_input(asset)?,
            balance: balance.map(|value| value.clone()),
            held: held.map(|value| value.clone()),
            incoming: incoming.map(|value| value.clone()),
            realized_pnl: realized_pnl.map(|value| value.clone()),
            average_entry_price: average_entry_price.map(parse_price_input).transpose()?,
            short_proceeds: short_proceeds.map(|value| value.clone()),
        })
    }

    #[getter]
    fn asset(&self) -> String {
        self.asset.to_string()
    }

    #[getter]
    fn balance(&self) -> Option<PyOutcomeAmount> {
        self.balance.clone()
    }

    #[getter]
    fn held(&self) -> Option<PyOutcomeAmount> {
        self.held.clone()
    }

    #[getter]
    fn incoming(&self) -> Option<PyOutcomeAmount> {
        self.incoming.clone()
    }

    #[getter]
    fn realized_pnl(&self) -> Option<PyPnlOutcome> {
        self.realized_pnl.clone()
    }

    #[getter]
    fn average_entry_price(&self) -> Option<PyPrice> {
        self.average_entry_price.map(|inner| PyPrice { inner })
    }

    #[getter]
    fn short_proceeds(&self) -> Option<PyShortProceedsOutcome> {
        self.short_proceeds.clone()
    }

    fn __repr__(&self) -> String {
        format!(
            "AccountOutcomeEntry(asset={:?}, balance={:?}, held={:?}, incoming={:?}, realized_pnl={:?}, average_entry_price={:?}, short_proceeds={:?})",
            self.asset.to_string(),
            self.balance.as_ref().map(|v| v.__repr__()),
            self.held.as_ref().map(|v| v.__repr__()),
            self.incoming.as_ref().map(|v| v.__repr__()),
            self.realized_pnl.as_ref().map(|v| v.__repr__()),
            self.average_entry_price().map(|v| v.inner.to_string()),
            self.short_proceeds.as_ref().map(|v| v.__repr__()),
        )
    }
}

#[pyclass(
    name = "AccountAdjustmentOutcome",
    module = "openpit.pretrade",
    from_py_object,
    frozen
)]
#[derive(Clone)]
struct PyAccountAdjustmentOutcome {
    policy_group_id: PolicyGroupId,
    entry: PyAccountOutcomeEntry,
}

#[pymethods]
impl PyAccountAdjustmentOutcome {
    #[new]
    #[pyo3(signature = (*, policy_group_id, entry))]
    fn new(
        policy_group_id: &Bound<'_, PyAny>,
        entry: PyRef<'_, PyAccountOutcomeEntry>,
    ) -> PyResult<Self> {
        Ok(Self {
            policy_group_id: parse_policy_group_id_input(policy_group_id)?,
            entry: entry.clone(),
        })
    }

    #[getter]
    fn policy_group_id(&self) -> u16 {
        self.policy_group_id.value()
    }

    #[getter]
    fn entry(&self) -> PyAccountOutcomeEntry {
        self.entry.clone()
    }

    fn __repr__(&self) -> String {
        format!(
            "AccountAdjustmentOutcome(policy_group_id={}, entry={})",
            self.policy_group_id.value(),
            self.entry.__repr__()
        )
    }
}

/// Handle that records a kill-switch block against the account bound to a
/// callback context.
///
/// It is valid to use only within the pre-trade processing of the request it
/// belongs to - from the callback that produced it through the commit or
/// rollback of that request's reservation (so it may be retained and used from
/// a deferred mutation commit/rollback callback). Recording a block through it
/// after that pre-trade transaction has completed is unspecified and must not
/// be relied upon.
#[pyclass(name = "AccountControl", module = "openpit", frozen)]
struct PyAccountControl {
    inner: openpit::AccountControl<PyStorageFactory>,
}

#[pymethods]
impl PyAccountControl {
    /// Record this callback's block against its bound account.
    ///
    /// Constructing `AccountBlock` raises `ValueError` for an unrecognized code
    /// and `OverflowError` for a token outside `0..2**64-1`. This method raises
    /// `OverflowError` only where the platform word is narrower than 64 bits.
    fn block(&self, block: PyRef<'_, PyAccountBlock>) -> PyResult<()> {
        self.inner.block(account_block_to_core(&block)?);
        Ok(())
    }
}

#[pyclass(name = "Context", module = "openpit.pretrade", frozen, unsendable)]
struct PyPreTradeContext {
    account_control: Option<openpit::AccountControl<PyStorageFactory>>,
    drop_copy_start_mutations: Option<DropCopyStartMutationRecorder>,
    snapshot: openpit::OperationSnapshot<PyStorageFactory>,
    is_drop_copy: bool,
}

#[pyclass(name = "AccountAdjustmentContext", module = "openpit", frozen)]
struct PyAccountAdjustmentContext {
    account_control: openpit::AccountControl<PyStorageFactory>,
    snapshot: openpit::SharedOperationSnapshot<PyStorageFactory>,
}

#[pyclass(name = "PostTradeContext", module = "openpit.pretrade", frozen)]
struct PyPostTradeContext {
    snapshot: openpit::SharedOperationSnapshot<PyStorageFactory>,
}

#[pymethods]
impl PyPreTradeContext {
    /// The operation account read exactly once from the order.
    #[getter]
    fn account_id(&self) -> PyResult<PyAccountId> {
        self.snapshot
            .account_id()
            .map(|inner| PyAccountId { inner })
            .map_err(|error| PyValueError::new_err(error.to_string()))
    }

    #[getter]
    fn is_drop_copy(&self) -> bool {
        self.is_drop_copy
    }

    fn record_drop_copy_start_mutation(&self, mutation: &Bound<'_, PyAny>) -> PyResult<()> {
        let recorder = self.drop_copy_start_mutations.as_ref().ok_or_else(|| {
            PyRuntimeError::new_err("context is not an active drop-copy operation")
        })?;
        if !recorder.is_active() {
            return Err(PyRuntimeError::new_err(
                "context is not an active drop-copy operation",
            ));
        }
        let mutation = parse_policy_mutation(mutation)?;
        if recorder.record(mutation).is_ok() {
            Ok(())
        } else {
            Err(PyRuntimeError::new_err(
                "context is not an active drop-copy operation",
            ))
        }
    }

    #[getter]
    fn account_control(&self, py: Python<'_>) -> PyResult<Option<Py<PyAccountControl>>> {
        self.account_control
            .as_ref()
            .map(|inner| {
                Py::new(
                    py,
                    PyAccountControl {
                        inner: inner.clone(),
                    },
                )
            })
            .transpose()
    }

    #[getter]
    fn account_group(&self, py: Python<'_>) -> PyResult<Option<Py<PyAccountGroupId>>> {
        match self.snapshot.account_group() {
            Some(g) => Py::new(py, PyAccountGroupId { inner: g }).map(Some),
            None => Ok(None),
        }
    }
}

#[pymethods]
impl PyAccountAdjustmentContext {
    #[getter]
    fn account_control(&self, py: Python<'_>) -> PyResult<Py<PyAccountControl>> {
        Py::new(
            py,
            PyAccountControl {
                inner: self.account_control.clone(),
            },
        )
    }

    #[getter]
    fn account_group(&self, py: Python<'_>) -> PyResult<Option<Py<PyAccountGroupId>>> {
        match self.snapshot.account_group() {
            Some(g) => Py::new(py, PyAccountGroupId { inner: g }).map(Some),
            None => Ok(None),
        }
    }
}

#[pymethods]
impl PyPostTradeContext {
    /// The operation account read exactly once from the execution report.
    #[getter]
    fn account_id(&self) -> PyResult<PyAccountId> {
        self.snapshot
            .account_id()
            .map(|inner| PyAccountId { inner })
            .map_err(|error| PyValueError::new_err(error.to_string()))
    }

    #[getter]
    fn account_group(&self, py: Python<'_>) -> PyResult<Option<Py<PyAccountGroupId>>> {
        match self.snapshot.account_group() {
            Some(g) => Py::new(py, PyAccountGroupId { inner: g }).map(Some),
            None => Ok(None),
        }
    }
}

type PyStorageFactory = openpit_interop::StorageLockingPolicyFactory;
type PyEngineSync = openpit_interop::EngineLocking;

impl From<&PreTradeContext<PyStorageFactory>> for PyPreTradeContext {
    fn from(context: &PreTradeContext<PyStorageFactory>) -> Self {
        Self {
            account_control: context.account_control.clone(),
            drop_copy_start_mutations: context.drop_copy_start_mutation_recorder(),
            snapshot: context.operation_snapshot(),
            is_drop_copy: context.is_drop_copy(),
        }
    }
}

impl From<&AccountAdjustmentContext<PyStorageFactory>> for PyAccountAdjustmentContext {
    fn from(context: &AccountAdjustmentContext<PyStorageFactory>) -> Self {
        Self {
            account_control: context.account_control.clone(),
            snapshot: context.operation_snapshot().shared_reader(),
        }
    }
}

impl From<&PostTradeContext<PyStorageFactory>> for PyPostTradeContext {
    fn from(context: &PostTradeContext<PyStorageFactory>) -> Self {
        Self {
            snapshot: context.operation_snapshot().shared_reader(),
        }
    }
}

struct BoxedPreTradePolicy {
    inner: Box<dyn PreTradePolicy<Order, ExecutionReport, AccountAdjustment, PyEngineSync> + Send>,
}

impl PreTradePolicy<Order, ExecutionReport, AccountAdjustment, PyEngineSync>
    for BoxedPreTradePolicy
{
    fn name(&self) -> &str {
        self.inner.name()
    }

    fn policy_group_id(&self) -> PolicyGroupId {
        self.inner.policy_group_id()
    }

    fn check_pre_trade_start(
        &self,
        ctx: &PreTradeContext<PyStorageFactory>,
        order: &Order,
    ) -> Result<(), Rejects> {
        self.inner.check_pre_trade_start(ctx, order)
    }

    fn perform_pre_trade_check(
        &self,
        ctx: &PreTradeContext<PyStorageFactory>,
        order: &Order,
        mutations: &mut Mutations,
    ) -> Result<Option<PolicyPreTradeResult>, Rejects> {
        self.inner.perform_pre_trade_check(ctx, order, mutations)
    }

    fn check_pre_trade_start_dry_run(
        &self,
        ctx: &PreTradeContext<PyStorageFactory>,
        order: &Order,
    ) -> Result<(), Rejects> {
        self.inner.check_pre_trade_start_dry_run(ctx, order)
    }

    fn perform_pre_trade_check_dry_run(
        &self,
        ctx: &PreTradeContext<PyStorageFactory>,
        order: &Order,
        mutations: &mut Mutations,
    ) -> Result<Option<PolicyPreTradeResult>, Rejects> {
        self.inner
            .perform_pre_trade_check_dry_run(ctx, order, mutations)
    }

    fn apply_execution_report(
        &self,
        ctx: &PostTradeContext<PyStorageFactory>,
        report: &ExecutionReport,
    ) -> Option<PostTradeResult> {
        self.inner.apply_execution_report(ctx, report)
    }

    fn apply_account_adjustment(
        &self,
        ctx: &AccountAdjustmentContext<PyStorageFactory>,
        account_id: AccountId,
        adjustment: &AccountAdjustment,
        mutations: &mut Mutations,
    ) -> Result<PolicyAccountAdjustmentResult, Rejects> {
        self.inner
            .apply_account_adjustment(ctx, account_id, adjustment, mutations)
    }
}

struct PythonPreTradePolicyAdapter {
    name: String,
    policy_group_id: PolicyGroupId,
    policy: Py<PyAny>,
}

impl PreTradePolicy<Order, ExecutionReport, AccountAdjustment, PyEngineSync>
    for PythonPreTradePolicyAdapter
{
    fn name(&self) -> &str {
        &self.name
    }

    fn policy_group_id(&self) -> PolicyGroupId {
        self.policy_group_id
    }

    fn check_pre_trade_start(
        &self,
        ctx: &PreTradeContext<PyStorageFactory>,
        order: &Order,
    ) -> Result<(), Rejects> {
        Python::attach(|py| {
            let policy_ctx = Py::new(py, PyPreTradeContext::from(ctx)).map_err(|error| {
                set_python_callback_error(error);
                python_callback_rejects(&self.name)
            })?;
            let result = self
                .policy
                .bind(py)
                .call_method1(
                    "check_pre_trade_start",
                    (policy_ctx, order.payload.clone_ref(py)),
                )
                .map_err(|error| {
                    set_python_callback_error(error);
                    python_callback_rejects(&self.name)
                })?;

            let rejects = parse_policy_rejects(&result, &self.name).map_err(|error| {
                set_python_callback_error(error);
                python_callback_rejects(&self.name)
            })?;
            if rejects.is_empty() {
                Ok(())
            } else {
                Err(Rejects::from(rejects))
            }
        })
    }

    fn perform_pre_trade_check(
        &self,
        ctx: &PreTradeContext<PyStorageFactory>,
        order: &Order,
        mutations: &mut Mutations,
    ) -> Result<Option<PolicyPreTradeResult>, Rejects> {
        Python::attach(|py| {
            let policy_ctx = Py::new(py, PyPreTradeContext::from(ctx)).map_err(|error| {
                set_python_callback_error(error);
                python_callback_rejects(&self.name)
            })?;

            let decision = self
                .policy
                .bind(py)
                .call_method1(
                    "perform_pre_trade_check",
                    (policy_ctx, order.payload.clone_ref(py)),
                )
                .map_err(|error| {
                    set_python_callback_error(error);
                    python_callback_rejects(&self.name)
                })?;

            python_pre_trade_result(&self.name, decision, mutations)
        })
    }

    fn check_pre_trade_start_dry_run(
        &self,
        ctx: &PreTradeContext<PyStorageFactory>,
        order: &Order,
    ) -> Result<(), Rejects> {
        Python::attach(|py| {
            // Optional: if the Python policy defines
            // check_pre_trade_start_dry_run,
            // call it; otherwise fall back to the normal start check, which
            // matches the native default behavior.
            let policy_bound = self.policy.bind(py);
            let has_dry_run = policy_bound
                .hasattr("check_pre_trade_start_dry_run")
                .unwrap_or(false);
            let method = if has_dry_run {
                "check_pre_trade_start_dry_run"
            } else {
                "check_pre_trade_start"
            };
            let policy_ctx = Py::new(py, PyPreTradeContext::from(ctx)).map_err(|error| {
                set_python_callback_error(error);
                python_callback_rejects(&self.name)
            })?;
            let result = policy_bound
                .call_method1(method, (policy_ctx, order.payload.clone_ref(py)))
                .map_err(|error| {
                    set_python_callback_error(error);
                    python_callback_rejects(&self.name)
                })?;
            let rejects = parse_policy_rejects(&result, &self.name).map_err(|error| {
                set_python_callback_error(error);
                python_callback_rejects(&self.name)
            })?;
            if rejects.is_empty() {
                Ok(())
            } else {
                Err(Rejects::from(rejects))
            }
        })
    }

    fn perform_pre_trade_check_dry_run(
        &self,
        ctx: &PreTradeContext<PyStorageFactory>,
        order: &Order,
        mutations: &mut Mutations,
    ) -> Result<Option<PolicyPreTradeResult>, Rejects> {
        Python::attach(|py| {
            // Optional: if the Python policy defines
            // perform_pre_trade_check_dry_run,
            // call it; otherwise fall back to the normal check, which matches
            // the native default behavior.
            let policy_bound = self.policy.bind(py);
            let has_dry_run = policy_bound
                .hasattr("perform_pre_trade_check_dry_run")
                .unwrap_or(false);
            let method = if has_dry_run {
                "perform_pre_trade_check_dry_run"
            } else {
                "perform_pre_trade_check"
            };
            let policy_ctx = Py::new(py, PyPreTradeContext::from(ctx)).map_err(|error| {
                set_python_callback_error(error);
                python_callback_rejects(&self.name)
            })?;
            let decision = policy_bound
                .call_method1(method, (policy_ctx, order.payload.clone_ref(py)))
                .map_err(|error| {
                    set_python_callback_error(error);
                    python_callback_rejects(&self.name)
                })?;
            python_pre_trade_result(&self.name, decision, mutations)
        })
    }

    fn apply_execution_report(
        &self,
        ctx: &PostTradeContext<PyStorageFactory>,
        report: &ExecutionReport,
    ) -> Option<PostTradeResult> {
        Python::attach(|py| {
            let post_trade_ctx = match Py::new(py, PyPostTradeContext::from(ctx)) {
                Ok(v) => v,
                Err(error) => {
                    set_python_callback_error(error);
                    return None;
                }
            };
            let kwargs = PyDict::new(py);
            if let Err(error) = kwargs.set_item("ctx", post_trade_ctx) {
                set_python_callback_error(error);
                return None;
            }
            if let Err(error) = kwargs.set_item("report", report.payload.clone_ref(py)) {
                set_python_callback_error(error);
                return None;
            }

            let result =
                match self
                    .policy
                    .bind(py)
                    .call_method("apply_execution_report", (), Some(&kwargs))
                {
                    Ok(result) => result,
                    Err(error) => {
                        set_python_callback_error(error);
                        return None;
                    }
                };

            if result.is_none() {
                return None;
            }
            if matches!(result.extract::<bool>(), Ok(false)) {
                return None;
            }
            if matches!(result.extract::<bool>(), Ok(true)) {
                set_python_callback_error(PyTypeError::new_err(
                    "apply_execution_report must return PostTradeResult or None; bool True no longer maps to a synthetic account block",
                ));
                return None;
            }

            match parse_post_trade_result(&result) {
                Ok(result) => {
                    if result.is_empty() {
                        None
                    } else {
                        Some(result)
                    }
                }
                Err(error) => {
                    set_python_callback_error(error);
                    None
                }
            }
        })
    }

    fn apply_account_adjustment(
        &self,
        ctx: &AccountAdjustmentContext<PyStorageFactory>,
        account_id: AccountId,
        adjustment: &AccountAdjustment,
        mutations: &mut Mutations,
    ) -> Result<PolicyAccountAdjustmentResult, Rejects> {
        Python::attach(|py| {
            let adjustment_ctx =
                Py::new(py, PyAccountAdjustmentContext::from(ctx)).map_err(|error| {
                    set_python_callback_error(error);
                    python_callback_rejects(&self.name)
                })?;
            let py_account_id =
                Py::new(py, PyAccountId { inner: account_id }).map_err(|error| {
                    set_python_callback_error(error);
                    python_callback_rejects(&self.name)
                })?;
            let result = self
                .policy
                .bind(py)
                .call_method1(
                    "apply_account_adjustment",
                    (
                        adjustment_ctx,
                        py_account_id,
                        adjustment.payload.clone_ref(py),
                    ),
                )
                .map_err(|error| {
                    set_python_callback_error(error);
                    python_callback_rejects(&self.name)
                })?;

            let mut rejects = Vec::new();
            if let Err(error) =
                apply_policy_decision(&self.name, result.clone(), mutations, &mut rejects)
            {
                set_python_callback_error(error);
                return Err(python_callback_rejects(&self.name));
            }
            if !rejects.is_empty() {
                return Err(Rejects::from(rejects));
            }

            let account_adjustments = result
                .getattr("account_adjustments")
                .and_then(|items| {
                    items
                        .try_iter()?
                        .map(|item| parse_account_outcome_entry(&item?))
                        .collect()
                })
                .map_err(|error| {
                    set_python_callback_error(error);
                    python_callback_rejects(&self.name)
                })?;
            let account_blocks = result
                .getattr("account_blocks")
                .and_then(|items| parse_account_block_list(&items))
                .map_err(|error| {
                    set_python_callback_error(error);
                    python_callback_rejects(&self.name)
                })?;
            Ok(PolicyAccountAdjustmentResult {
                account_adjustments,
                account_blocks,
            })
        })
    }
}

fn ensure_callable_method(policy: &Bound<'_, PyAny>, method: &str) -> PyResult<()> {
    let callable = policy.getattr(method)?;
    if !callable.is_callable() {
        return Err(PyTypeError::new_err(format!(
            "policy.{method} must be callable"
        )));
    }
    Ok(())
}

fn python_callback_reject(policy_name: &str) -> Reject {
    Reject::new(
        policy_name,
        RejectScope::Order,
        RejectCode::SystemUnavailable,
        "python policy callback failed",
        "python policy callback raised an exception",
    )
}

fn python_callback_rejects(policy_name: &str) -> Rejects {
    Rejects::from(python_callback_reject(policy_name))
}

fn extract_python_order(obj: &Bound<'_, PyAny>) -> PyResult<Order> {
    let py = obj.py();
    // Aggregate wrapper/type contract is enforced on Python constructors.
    // The native layer still validates the entry-point object kind because
    // engine APIs can receive arbitrary Python objects.
    let order = obj
        .extract::<PyRef<'_, PyOrder>>()
        .map_err(|_| PyTypeError::new_err("order must inherit from openpit.Order"))?;

    let operation = match order.operation.as_ref() {
        None => OrderOperationAccess::Absent,
        Some(py_operation) => {
            let op = py_operation.bind(py).borrow();
            let instrument = match (&op.underlying_asset, &op.settlement_asset) {
                (Some(underlying_asset), Some(settlement_asset)) => Some(Instrument::new(
                    underlying_asset.clone(),
                    settlement_asset.clone(),
                )),
                _ => None,
            };
            OrderOperationAccess::Populated(PopulatedOrderOperation {
                instrument,
                account_id: op.account_id,
                side: op.side,
                trade_amount: op.trade_amount,
                price: op.price,
            })
        }
    };

    let position = match order.position.as_ref() {
        None => OrderPositionAccess::Absent,
        Some(py_position) => {
            let pos = py_position.bind(py).borrow();
            OrderPositionAccess::Populated(PopulatedOrderPosition {
                position_side: pos.position_side,
                reduce_only: pos.reduce_only,
                close_position: pos.close_position,
            })
        }
    };

    let margin = match order.margin.as_ref() {
        None => OrderMarginAccess::Absent,
        Some(py_margin) => {
            let m = py_margin.bind(py).borrow();
            OrderMarginAccess::Populated(PopulatedOrderMargin {
                leverage: m.leverage,
                collateral_asset: m.collateral_asset.clone(),
                auto_borrow: m.auto_borrow,
            })
        }
    };

    let review = match order.review.as_ref() {
        None => OrderReviewAccess::Absent,
        Some(py_review) => {
            let review = py_review.bind(py).borrow();
            OrderReviewAccess::Populated(PopulatedOrderReview {
                confirmed: review.confirmed,
                already_held: review.already_held,
            })
        }
    };

    Ok(openpit_interop::RequestWithPayload::new(
        openpit_interop::Order {
            operation,
            position,
            margin,
            review,
        },
        obj.clone().unbind(),
    ))
}

fn extract_python_execution_report(obj: &Bound<'_, PyAny>) -> PyResult<ExecutionReport> {
    let py = obj.py();
    // Aggregate wrapper/type contract is enforced on Python constructors.
    // The native layer still validates the entry-point object kind because
    // engine APIs can receive arbitrary Python objects.
    let report = obj
        .extract::<PyRef<'_, PyExecutionReport>>()
        .map_err(|_| PyTypeError::new_err("report must inherit from openpit.ExecutionReport"))?;

    let operation = match report.operation.as_ref() {
        None => ExecutionReportOperationAccess::Absent,
        Some(py_operation) => {
            let op = py_operation.bind(py).borrow();
            let instrument = match (&op.underlying_asset, &op.settlement_asset) {
                (Some(underlying_asset), Some(settlement_asset)) => Some(Instrument::new(
                    underlying_asset.clone(),
                    settlement_asset.clone(),
                )),
                _ => None,
            };
            ExecutionReportOperationAccess::Populated(PopulatedExecutionReportOperation {
                instrument,
                account_id: op.account_id,
                side: op.side,
            })
        }
    };

    let financial_impact = match report.financial_impact.as_ref() {
        None => FinancialImpactAccess::Absent,
        Some(py_fi) => {
            let fi = py_fi.bind(py).borrow();
            FinancialImpactAccess::Populated(PopulatedFinancialImpact {
                pnl: Some(fi.pnl),
                fee: Some(fi.fee),
            })
        }
    };

    let fill = match report.fill.as_ref() {
        None => ExecutionReportFillAccess::Absent,
        Some(py_fill) => {
            let f = py_fill.bind(py).borrow();
            ExecutionReportFillAccess::Populated(Box::new(PopulatedExecutionReportFill {
                last_trade: f.last_trade,
                fee: f.fee.clone(),
                remaining_reserved_quantity: f.remaining_reserved_quantity,
                lock: Some(f.lock.clone()),
                is_final: f.is_final,
            }))
        }
    };

    let position_impact = match report.position_impact.as_ref() {
        None => ExecutionReportPositionImpactAccess::Absent,
        Some(py_pi) => {
            let pi = py_pi.bind(py).borrow();
            ExecutionReportPositionImpactAccess::Populated(PopulatedExecutionReportPositionImpact {
                position_effect: pi.position_effect,
                position_side: pi.position_side,
            })
        }
    };

    Ok(openpit_interop::RequestWithPayload::new(
        openpit_interop::ExecutionReport {
            operation,
            financial_impact,
            fill,
            position_impact,
        },
        obj.clone().unbind(),
    ))
}

fn extract_python_account_adjustment(obj: &Bound<'_, PyAny>) -> PyResult<AccountAdjustment> {
    let py = obj.py();
    // Aggregate wrapper/type contract is enforced on Python constructors.
    // The native layer still validates the entry-point object kind because
    // engine APIs can receive arbitrary Python objects.
    let adjustment = obj
        .extract::<PyRef<'_, PyAccountAdjustment>>()
        .map_err(|_| {
            PyTypeError::new_err("adjustment must inherit from openpit.AccountAdjustment")
        })?;

    let operation = match adjustment.operation.as_ref() {
        None => AccountAdjustmentOperationAccess::Absent,
        Some(py_operation) => {
            let populated = match py_operation {
                PyAccountAdjustmentOperation::Balance(py_balance_operation) => {
                    let operation = py_balance_operation.bind(py).borrow();
                    PopulatedAccountAdjustmentOperation::Balance(PopulatedBalanceOperation {
                        asset: operation.asset.clone(),
                        average_entry_price: operation.average_entry_price,
                        realized_pnl: operation.realized_pnl,
                        short_proceeds: operation.short_proceeds.clone(),
                    })
                }
                PyAccountAdjustmentOperation::Position(py_position_operation) => {
                    let operation = py_position_operation.bind(py).borrow();
                    let instrument =
                        match (&operation.underlying_asset, &operation.settlement_asset) {
                            (Some(underlying_asset), Some(settlement_asset)) => Some(
                                Instrument::new(underlying_asset.clone(), settlement_asset.clone()),
                            ),
                            _ => None,
                        };
                    PopulatedAccountAdjustmentOperation::Position(PopulatedPositionOperation {
                        instrument,
                        collateral_asset: operation.collateral_asset.clone(),
                        average_entry_price: operation.average_entry_price,
                        mode: operation.mode,
                        leverage: operation.leverage,
                    })
                }
                PyAccountAdjustmentOperation::AccountPnl(py_operation) => {
                    let operation = py_operation.bind(py).borrow();
                    PopulatedAccountAdjustmentOperation::AccountPnl(PopulatedAccountPnlOperation {
                        state: operation.state,
                    })
                }
            };
            AccountAdjustmentOperationAccess::Populated(populated)
        }
    };

    let amount = match adjustment.amount.as_ref() {
        None => AccountAdjustmentAmountAccess::Absent,
        Some(py_amount) => {
            let value = py_amount.bind(py).borrow();
            AccountAdjustmentAmountAccess::Populated(openpit::AccountAdjustmentAmount {
                balance: value.balance,
                held: value.held,
                incoming: value.incoming,
            })
        }
    };

    let bounds = match adjustment.bounds.as_ref() {
        None => AccountAdjustmentBoundsAccess::Absent,
        Some(py_bounds) => {
            let value = py_bounds.bind(py).borrow();
            AccountAdjustmentBoundsAccess::Populated(openpit::AccountAdjustmentBounds {
                balance_upper: value.balance_upper,
                balance_lower: value.balance_lower,
                held_upper: value.held_upper,
                held_lower: value.held_lower,
                incoming_upper: value.incoming_upper,
                incoming_lower: value.incoming_lower,
            })
        }
    };

    Ok(openpit_interop::RequestWithPayload::new(
        openpit_interop::AccountAdjustment {
            operation,
            amount,
            bounds,
        },
        obj.clone().unbind(),
    ))
}

fn apply_policy_decision(
    policy_name: &str,
    decision: Bound<'_, PyAny>,
    mutations: &mut Mutations,
    rejects: &mut Vec<Reject>,
) -> PyResult<()> {
    let reject_items = decision.getattr("rejects")?;
    for item in reject_items.try_iter()? {
        rejects.push(parse_policy_reject(&item?, policy_name)?);
    }

    let mutation_items = decision.getattr("mutations")?;
    for item in mutation_items.try_iter()? {
        mutations.push(parse_policy_mutation(&item?)?);
    }
    Ok(())
}

fn python_pre_trade_result(
    policy_name: &str,
    decision: Bound<'_, PyAny>,
    mutations: &mut Mutations,
) -> Result<Option<PolicyPreTradeResult>, Rejects> {
    let mut rejects = Vec::new();
    let result = apply_policy_pre_trade_result(policy_name, decision, mutations, &mut rejects)
        .map_err(|error| {
            set_python_callback_error(error);
            python_callback_rejects(policy_name)
        })?;
    if rejects.is_empty() {
        Ok(result)
    } else {
        let rejects = Rejects::from(rejects);
        Err(match result {
            Some(result) => rejects.with_policy_result(result),
            None => rejects,
        })
    }
}

fn apply_policy_pre_trade_result(
    policy_name: &str,
    value: Bound<'_, PyAny>,
    mutations: &mut Mutations,
    rejects: &mut Vec<Reject>,
) -> PyResult<Option<PolicyPreTradeResult>> {
    if value.is_none() {
        return Ok(None);
    }

    if value.hasattr("rejects")? || value.hasattr("mutations")? {
        apply_policy_decision(policy_name, value.clone(), mutations, rejects)?;
    }

    let has_account_adjustments = value.hasattr("account_adjustments")?;
    let has_lock_prices = value.hasattr("lock_prices")?;
    if !has_account_adjustments && !has_lock_prices {
        return Ok(None);
    }

    let mut result = PolicyPreTradeResult::empty();
    if has_account_adjustments {
        let items = value.getattr("account_adjustments")?;
        for item in items.try_iter()? {
            result
                .account_adjustments
                .push(parse_account_outcome_entry(&item?)?);
        }
    }
    if has_lock_prices {
        let items = value.getattr("lock_prices")?;
        for item in items.try_iter()? {
            result.lock_prices.push(parse_price_input(&item?)?);
        }
    }
    if result.account_adjustments.is_empty() && result.lock_prices.is_empty() {
        Ok(None)
    } else {
        Ok(Some(result))
    }
}

fn parse_policy_rejects(value: &Bound<'_, PyAny>, policy_name: &str) -> PyResult<Vec<Reject>> {
    if value.is_none() {
        return Ok(Vec::new());
    }

    let mut rejects = Vec::new();
    for item in value.try_iter()? {
        rejects.push(parse_policy_reject(&item?, policy_name)?);
    }
    Ok(rejects)
}

fn user_data_to_usize(user_data: u64) -> PyResult<usize> {
    usize::try_from(user_data).map_err(|_| {
        pyo3::exceptions::PyOverflowError::new_err("user_data token exceeds the supported range")
    })
}

fn parse_policy_reject(value: &Bound<'_, PyAny>, policy_name: &str) -> PyResult<Reject> {
    let code = parse_reject_code(
        value
            .getattr("code")?
            .extract::<String>()
            .map_err(|_| PyValueError::new_err("reject.code must be a string"))?
            .as_str(),
    )?;
    let reason = value
        .getattr("reason")?
        .extract::<String>()
        .map_err(|_| PyValueError::new_err("reject.reason must be a string"))?;
    let details = value
        .getattr("details")?
        .extract::<String>()
        .map_err(|_| PyValueError::new_err("reject.details must be a string"))?;
    let scope = parse_reject_scope(
        value
            .getattr("scope")?
            .extract::<String>()
            .map_err(|_| PyValueError::new_err("reject.scope must be a string"))?
            .as_str(),
    )?;
    let mode = match value.getattr("mode") {
        Ok(mode) => parse_rule_mode(&mode, "reject.mode")?,
        Err(error) if error.is_instance_of::<PyAttributeError>(value.py()) => RuleMode::Reject,
        Err(error) => return Err(error),
    };
    let user_data = if value.hasattr("user_data")? {
        value.getattr("user_data")?.extract::<u64>().map_err(|_| {
            PyValueError::new_err("reject.user_data must be an integer token (default 0)")
        })?
    } else {
        0
    };
    Ok(Reject::new(policy_name, scope, code, reason, details)
        .with_mode(mode)
        .with_user_data(user_data_to_usize(user_data)?))
}

fn parse_policy_mutation(value: &Bound<'_, PyAny>) -> PyResult<Mutation> {
    let commit_callable = value.getattr("commit")?.unbind();
    let rollback_callable = value.getattr("rollback")?.unbind();

    Ok(Mutation::new_fallible_with_error(
        move || {
            Python::attach(|py| {
                if let Err(error) = commit_callable.bind(py).call0() {
                    let details = error.to_string();
                    set_python_callback_failure(error, true);
                    Err(details)
                } else {
                    Ok(())
                }
            })
        },
        move || {
            Python::attach(|py| {
                if let Err(error) = rollback_callable.bind(py).call0() {
                    let details = error.to_string();
                    set_python_callback_failure(error, true);
                    Err(details)
                } else {
                    Ok(())
                }
            })
        },
    ))
}

fn parse_outcome_amount(value: &Bound<'_, PyAny>) -> PyResult<OutcomeAmount> {
    if let Ok(value) = value.extract::<PyRef<'_, PyOutcomeAmount>>() {
        return Ok(OutcomeAmount {
            delta: value.delta,
            absolute: value.absolute,
        });
    }

    let delta = value.getattr("delta")?;
    let absolute = value.getattr("absolute")?;
    Ok(OutcomeAmount {
        delta: parse_position_size_input(&delta)?,
        absolute: parse_position_size_input(&absolute)?,
    })
}

fn parse_optional_outcome_amount(value: &Bound<'_, PyAny>) -> PyResult<Option<OutcomeAmount>> {
    if value.is_none() {
        return Ok(None);
    }
    Ok(Some(parse_outcome_amount(value)?))
}

fn parse_pnl_outcome_amount(value: &Bound<'_, PyAny>) -> PyResult<PnlOutcomeAmount> {
    if let Ok(value) = value.extract::<PyRef<'_, PyPnlOutcomeAmount>>() {
        return Ok(PnlOutcomeAmount {
            delta: value.delta,
            absolute: value.absolute,
        });
    }

    let delta = value.getattr("delta")?;
    let absolute = value.getattr("absolute")?;
    Ok(PnlOutcomeAmount {
        delta: parse_pnl_input(&delta)?,
        absolute: parse_pnl_input(&absolute)?,
    })
}

fn short_proceeds_outcome_from_python(value: &PyShortProceedsOutcome) -> ShortProceedsOutcome {
    ShortProceedsOutcome {
        currency: value.currency.clone(),
        amount: OutcomeAmount {
            delta: value.amount.delta,
            absolute: value.amount.absolute,
        },
    }
}

fn parse_optional_short_proceeds_outcome(
    value: &Bound<'_, PyAny>,
) -> PyResult<Option<ShortProceedsOutcome>> {
    if value.is_none() {
        return Ok(None);
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyShortProceedsOutcome>>() {
        return Ok(Some(short_proceeds_outcome_from_python(&value)));
    }
    Ok(Some(ShortProceedsOutcome {
        currency: parse_asset_input(&value.getattr("currency")?)?,
        amount: parse_outcome_amount(&value.getattr("amount")?)?,
    }))
}

fn parse_account_outcome_entry(value: &Bound<'_, PyAny>) -> PyResult<AccountOutcomeEntry> {
    if let Ok(value) = value.extract::<PyRef<'_, PyAccountOutcomeEntry>>() {
        return Ok(AccountOutcomeEntry {
            asset: value.asset.clone(),
            balance: value.balance.as_ref().map(|amount| OutcomeAmount {
                delta: amount.delta,
                absolute: amount.absolute,
            }),
            held: value.held.as_ref().map(|amount| OutcomeAmount {
                delta: amount.delta,
                absolute: amount.absolute,
            }),
            incoming: value.incoming.as_ref().map(|amount| OutcomeAmount {
                delta: amount.delta,
                absolute: amount.absolute,
            }),
            realized_pnl: value
                .realized_pnl
                .as_ref()
                .map(|outcome| {
                    build_pnl_result(
                        outcome.pnl.as_ref().map(|amount| PnlOutcomeAmount {
                            delta: amount.delta,
                            absolute: amount.absolute,
                        }),
                        outcome.halt_reason,
                    )
                })
                .transpose()?,
            average_entry_price: value.average_entry_price,
            short_proceeds: value
                .short_proceeds
                .as_ref()
                .map(short_proceeds_outcome_from_python),
        });
    }

    let avg = value.getattr("average_entry_price")?;
    Ok(AccountOutcomeEntry {
        asset: parse_asset_input(&value.getattr("asset")?)?,
        balance: parse_optional_outcome_amount(&value.getattr("balance")?)?,
        held: parse_optional_outcome_amount(&value.getattr("held")?)?,
        incoming: parse_optional_outcome_amount(&value.getattr("incoming")?)?,
        realized_pnl: parse_optional_pnl_outcome(&value.getattr("realized_pnl")?)?,
        average_entry_price: if avg.is_none() {
            None
        } else {
            Some(parse_price_input(&avg)?)
        },
        short_proceeds: parse_optional_short_proceeds_outcome(&value.getattr("short_proceeds")?)?,
    })
}

fn parse_account_block(value: &Bound<'_, PyAny>) -> PyResult<openpit::pretrade::AccountBlock> {
    if let Ok(value) = value.extract::<PyRef<'_, PyAccountBlock>>() {
        return account_block_to_core(&value);
    }

    let code = value
        .getattr("code")?
        .extract::<String>()
        .map_err(|_| PyValueError::new_err("account_block.code must be a string"))?;
    let policy = value
        .getattr("policy")?
        .extract::<String>()
        .map_err(|_| PyValueError::new_err("account_block.policy must be a string"))?;
    let reason = value
        .getattr("reason")?
        .extract::<String>()
        .map_err(|_| PyValueError::new_err("account_block.reason must be a string"))?;
    let details = value
        .getattr("details")?
        .extract::<String>()
        .map_err(|_| PyValueError::new_err("account_block.details must be a string"))?;
    let user_data = if value.hasattr("user_data")? {
        value.getattr("user_data")?.extract::<u64>().map_err(|_| {
            PyValueError::new_err("account_block.user_data must be an integer token")
        })?
    } else {
        0
    };
    Ok(
        openpit::pretrade::AccountBlock::new(policy, parse_reject_code(&code)?, reason, details)
            .with_user_data(user_data_to_usize(user_data)?),
    )
}

fn parse_account_adjustment_outcome(
    value: &Bound<'_, PyAny>,
) -> PyResult<AccountAdjustmentOutcome> {
    if let Ok(value) = value.extract::<PyRef<'_, PyAccountAdjustmentOutcome>>() {
        return Ok(AccountAdjustmentOutcome {
            policy_group_id: value.policy_group_id,
            entry: AccountOutcomeEntry {
                asset: value.entry.asset.clone(),
                balance: value.entry.balance.as_ref().map(|amount| OutcomeAmount {
                    delta: amount.delta,
                    absolute: amount.absolute,
                }),
                held: value.entry.held.as_ref().map(|amount| OutcomeAmount {
                    delta: amount.delta,
                    absolute: amount.absolute,
                }),
                incoming: value.entry.incoming.as_ref().map(|amount| OutcomeAmount {
                    delta: amount.delta,
                    absolute: amount.absolute,
                }),
                realized_pnl: value
                    .entry
                    .realized_pnl
                    .as_ref()
                    .map(|outcome| {
                        build_pnl_result(
                            outcome.pnl.as_ref().map(|amount| PnlOutcomeAmount {
                                delta: amount.delta,
                                absolute: amount.absolute,
                            }),
                            outcome.halt_reason,
                        )
                    })
                    .transpose()?,
                average_entry_price: value.entry.average_entry_price,
                short_proceeds: value
                    .entry
                    .short_proceeds
                    .as_ref()
                    .map(short_proceeds_outcome_from_python),
            },
        });
    }

    Ok(AccountAdjustmentOutcome {
        policy_group_id: parse_policy_group_id_input(&value.getattr("policy_group_id")?)?,
        entry: parse_account_outcome_entry(&value.getattr("entry")?)?,
    })
}

/// Reads a halt reason; `field` names the attribute path in the caller's
/// object so the error points at the value the user actually supplied.
fn parse_pnl_halt_reason(value: &Bound<'_, PyAny>, field: &str) -> PyResult<PyPnlHaltReason> {
    value
        .extract::<PyRef<'_, PyPnlHaltReason>>()
        .map(|value| *value)
        .map_err(|_| {
            PyTypeError::new_err(format!("{field} must be openpit.pretrade.PnlHaltReason"))
        })
}

fn pnl_halt_reason_to_core(value: PyPnlHaltReason) -> PnlHaltReason {
    match value {
        PyPnlHaltReason::MissingFx => PnlHaltReason::MissingFx,
        PyPnlHaltReason::MissingAccountCurrency => PnlHaltReason::MissingAccountCurrency,
        PyPnlHaltReason::MissingInitialPnl => PnlHaltReason::MissingInitialPnl,
        PyPnlHaltReason::MissingCostBasis => PnlHaltReason::MissingCostBasis,
        PyPnlHaltReason::ArithmeticOverflow => PnlHaltReason::ArithmeticOverflow,
    }
}

fn parse_pnl_state_input(value: &Bound<'_, PyAny>) -> PyResult<PnlState> {
    if let Ok(reason) = value.extract::<PyRef<'_, PyPnlHaltReason>>() {
        return Ok(PnlState::Halted(pnl_halt_reason_to_core(*reason)));
    }
    parse_pnl_input(value).map(PnlState::Value)
}

fn pnl_state_to_python(py: Python<'_>, value: PnlState) -> PyResult<Py<PyAny>> {
    match value {
        PnlState::Value(value) => Ok(Py::new(py, PyPnl { inner: value })?.into_any()),
        PnlState::Halted(reason) => Ok(Py::new(py, convert_pnl_halt_reason(reason))?.into_any()),
    }
}

fn pnl_state_python_repr(value: PnlState) -> String {
    match value {
        PnlState::Value(value) => format!("Pnl(Decimal('{value}'))"),
        PnlState::Halted(reason) => convert_pnl_halt_reason(reason).python_name().to_owned(),
    }
}

fn build_pnl_result(
    pnl: Option<PnlOutcomeAmount>,
    halt_reason: Option<PyPnlHaltReason>,
) -> PyResult<PnlOutcome> {
    match (pnl, halt_reason) {
        (Some(amount), None) => Ok(Ok(amount)),
        (None, Some(reason)) => Ok(Err(pnl_halt_reason_to_core(reason))),
        _ => Err(PyValueError::new_err(
            "PnL outcome requires exactly one of pnl or halt_reason",
        )),
    }
}

fn parse_pnl_outcome(value: &Bound<'_, PyAny>) -> PyResult<PnlOutcome> {
    if let Ok(value) = value.extract::<PyRef<'_, PyPnlOutcome>>() {
        return build_pnl_result(
            value.pnl.as_ref().map(|amount| PnlOutcomeAmount {
                delta: amount.delta,
                absolute: amount.absolute,
            }),
            value.halt_reason,
        );
    }

    let pnl_value = value.getattr("pnl")?;
    let pnl = if pnl_value.is_none() {
        None
    } else {
        Some(parse_pnl_outcome_amount(&pnl_value)?)
    };
    let halt_reason_value = value.getattr("halt_reason")?;
    let halt_reason = if halt_reason_value.is_none() {
        None
    } else {
        Some(parse_pnl_halt_reason(
            &halt_reason_value,
            "PnlOutcome.halt_reason",
        )?)
    };
    build_pnl_result(pnl, halt_reason)
}

fn parse_optional_pnl_outcome(value: &Bound<'_, PyAny>) -> PyResult<Option<PnlOutcome>> {
    if value.is_none() {
        return Ok(None);
    }
    Ok(Some(parse_pnl_outcome(value)?))
}

fn parse_account_pnl_outcome(value: &Bound<'_, PyAny>) -> PyResult<AccountPnlOutcome> {
    if let Ok(value) = value.extract::<PyRef<'_, PyAccountPnlOutcome>>() {
        let pnl = value.pnl.as_ref().map(|amount| PnlOutcomeAmount {
            delta: amount.delta,
            absolute: amount.absolute,
        });
        return Ok(AccountPnlOutcome {
            result: build_pnl_result(pnl, value.halt_reason)?,
            account_id: value.account_id,
            policy_group_id: value.policy_group_id,
        });
    }

    let pnl_value = value.getattr("pnl")?;
    let pnl = if pnl_value.is_none() {
        None
    } else {
        Some(parse_pnl_outcome_amount(&pnl_value)?)
    };
    let halt_reason_value = value.getattr("halt_reason")?;
    let halt_reason = if halt_reason_value.is_none() {
        None
    } else {
        Some(parse_pnl_halt_reason(
            &halt_reason_value,
            "AccountPnlOutcome.halt_reason",
        )?)
    };
    Ok(AccountPnlOutcome {
        result: build_pnl_result(pnl, halt_reason)?,
        account_id: parse_account_id_input(&value.getattr("account_id")?)?,
        policy_group_id: parse_policy_group_id_input(&value.getattr("policy_group_id")?)?,
    })
}

fn parse_account_block_list(
    value: &Bound<'_, PyAny>,
) -> PyResult<Vec<openpit::pretrade::AccountBlock>> {
    let mut blocks = Vec::new();
    for item in value.try_iter()? {
        blocks.push(parse_account_block(&item?)?);
    }
    Ok(blocks)
}

fn parse_account_adjustment_outcome_list(
    value: &Bound<'_, PyAny>,
) -> PyResult<Vec<AccountAdjustmentOutcome>> {
    let mut outcomes = Vec::new();
    for item in value.try_iter()? {
        outcomes.push(parse_account_adjustment_outcome(&item?)?);
    }
    Ok(outcomes)
}

fn parse_account_pnl_outcome_list(value: &Bound<'_, PyAny>) -> PyResult<Vec<AccountPnlOutcome>> {
    let mut outcomes = Vec::new();
    for item in value.try_iter()? {
        outcomes.push(parse_account_pnl_outcome(&item?)?);
    }
    Ok(outcomes)
}

fn parse_post_trade_result(value: &Bound<'_, PyAny>) -> PyResult<PostTradeResult> {
    if let Ok(value) = value.extract::<PyRef<'_, PyPostTradeResult>>() {
        return Ok(value.inner.clone());
    }

    Ok(PostTradeResult {
        account_blocks: parse_account_block_list(&value.getattr("account_blocks")?)?,
        account_pnls: parse_account_pnl_outcome_list(&value.getattr("account_pnls")?)?,
        account_adjustments: parse_account_adjustment_outcome_list(
            &value.getattr("account_adjustments")?,
        )?,
    })
}

fn parse_reject_scope(value: &str) -> PyResult<RejectScope> {
    match value.trim().to_ascii_lowercase().as_str() {
        "order" => Ok(RejectScope::Order),
        "account" => Ok(RejectScope::Account),
        _ => Err(PyValueError::new_err(
            "reject.scope must be either 'order' or 'account'",
        )),
    }
}

fn parse_policy_instance(
    name: Option<String>,
    mode: Option<&str>,
) -> PyResult<openpit::PolicyInstance> {
    Ok(openpit::PolicyInstance {
        name: name.filter(|name| !name.is_empty()),
        mode: match mode {
            Some(mode) => parse_rule_mode_str(mode, "mode")?,
            None => RuleMode::Reject,
        },
    })
}

const RULE_MODE_EXPECTED: &str = "'Reject', 'ReviewWithHold', or 'ReviewWithoutHold'";

fn rule_mode_from_str(value: &str) -> Option<RuleMode> {
    match value {
        mode if mode == RuleMode::Reject.as_str() => Some(RuleMode::Reject),
        mode if mode == RuleMode::ReviewWithHold.as_str() => Some(RuleMode::ReviewWithHold),
        mode if mode == RuleMode::ReviewWithoutHold.as_str() => Some(RuleMode::ReviewWithoutHold),
        _ => None,
    }
}

fn parse_rule_mode(value: &Bound<'_, PyAny>, field: &str) -> PyResult<RuleMode> {
    let value = value
        .cast::<PyString>()
        .map_err(|_| PyValueError::new_err(format!("{field} must be {RULE_MODE_EXPECTED}")))?;
    if let Some(mode) = value.to_str().ok().and_then(rule_mode_from_str) {
        return Ok(mode);
    }
    Err(invalid_rule_mode(value, field)?)
}

fn parse_rule_mode_str(value: &str, field: &str) -> PyResult<RuleMode> {
    match rule_mode_from_str(value) {
        Some(mode) => Ok(mode),
        None => Python::attach(|py| Err(invalid_rule_mode(&PyString::new(py, value), field)?)),
    }
}

fn invalid_rule_mode(value: &Bound<'_, PyString>, field: &str) -> PyResult<PyErr> {
    let repr = value
        .py()
        .get_type::<PyString>()
        .call_method1("__repr__", (value,))?;
    Ok(PyValueError::new_err(format!(
        "{field} must be {RULE_MODE_EXPECTED}, got {}",
        repr.cast::<PyString>()?.to_str()?
    )))
}

fn parse_reject_code(value: &str) -> PyResult<RejectCode> {
    match value {
        code if code == RejectCode::MissingRequiredField.as_str() => {
            Ok(RejectCode::MissingRequiredField)
        }
        code if code == RejectCode::InvalidFieldFormat.as_str() => {
            Ok(RejectCode::InvalidFieldFormat)
        }
        code if code == RejectCode::InvalidFieldValue.as_str() => Ok(RejectCode::InvalidFieldValue),
        code if code == RejectCode::UnsupportedOrderType.as_str() => {
            Ok(RejectCode::UnsupportedOrderType)
        }
        code if code == RejectCode::UnsupportedTimeInForce.as_str() => {
            Ok(RejectCode::UnsupportedTimeInForce)
        }
        code if code == RejectCode::UnsupportedOrderAttribute.as_str() => {
            Ok(RejectCode::UnsupportedOrderAttribute)
        }
        code if code == RejectCode::DuplicateClientOrderId.as_str() => {
            Ok(RejectCode::DuplicateClientOrderId)
        }
        code if code == RejectCode::TooLateToEnter.as_str() => Ok(RejectCode::TooLateToEnter),
        code if code == RejectCode::ExchangeClosed.as_str() => Ok(RejectCode::ExchangeClosed),
        code if code == RejectCode::UnknownInstrument.as_str() => Ok(RejectCode::UnknownInstrument),
        code if code == RejectCode::UnknownAccount.as_str() => Ok(RejectCode::UnknownAccount),
        code if code == RejectCode::UnknownVenue.as_str() => Ok(RejectCode::UnknownVenue),
        code if code == RejectCode::UnknownClearingAccount.as_str() => {
            Ok(RejectCode::UnknownClearingAccount)
        }
        code if code == RejectCode::UnknownCollateralAsset.as_str() => {
            Ok(RejectCode::UnknownCollateralAsset)
        }
        code if code == RejectCode::InsufficientFunds.as_str() => Ok(RejectCode::InsufficientFunds),
        code if code == RejectCode::InsufficientMargin.as_str() => {
            Ok(RejectCode::InsufficientMargin)
        }
        code if code == RejectCode::InsufficientPosition.as_str() => {
            Ok(RejectCode::InsufficientPosition)
        }
        code if code == RejectCode::CreditLimitExceeded.as_str() => {
            Ok(RejectCode::CreditLimitExceeded)
        }
        code if code == RejectCode::RiskLimitExceeded.as_str() => Ok(RejectCode::RiskLimitExceeded),
        code if code == RejectCode::OrderExceedsLimit.as_str() => Ok(RejectCode::OrderExceedsLimit),
        code if code == RejectCode::OrderQtyExceedsLimit.as_str() => {
            Ok(RejectCode::OrderQtyExceedsLimit)
        }
        code if code == RejectCode::OrderNotionalExceedsLimit.as_str() => {
            Ok(RejectCode::OrderNotionalExceedsLimit)
        }
        code if code == RejectCode::PositionLimitExceeded.as_str() => {
            Ok(RejectCode::PositionLimitExceeded)
        }
        code if code == RejectCode::ConcentrationLimitExceeded.as_str() => {
            Ok(RejectCode::ConcentrationLimitExceeded)
        }
        code if code == RejectCode::LeverageLimitExceeded.as_str() => {
            Ok(RejectCode::LeverageLimitExceeded)
        }
        code if code == RejectCode::RateLimitExceeded.as_str() => Ok(RejectCode::RateLimitExceeded),
        code if code == RejectCode::PnlKillSwitchTriggered.as_str() => {
            Ok(RejectCode::PnlKillSwitchTriggered)
        }
        code if code == RejectCode::AccountBlocked.as_str() => Ok(RejectCode::AccountBlocked),
        code if code == RejectCode::AccountNotAuthorized.as_str() => {
            Ok(RejectCode::AccountNotAuthorized)
        }
        code if code == RejectCode::ComplianceRestriction.as_str() => {
            Ok(RejectCode::ComplianceRestriction)
        }
        code if code == RejectCode::InstrumentRestricted.as_str() => {
            Ok(RejectCode::InstrumentRestricted)
        }
        code if code == RejectCode::JurisdictionRestriction.as_str() => {
            Ok(RejectCode::JurisdictionRestriction)
        }
        code if code == RejectCode::WashTradePrevention.as_str() => {
            Ok(RejectCode::WashTradePrevention)
        }
        code if code == RejectCode::SelfMatchPrevention.as_str() => {
            Ok(RejectCode::SelfMatchPrevention)
        }
        code if code == RejectCode::ShortSaleRestriction.as_str() => {
            Ok(RejectCode::ShortSaleRestriction)
        }
        code if code == RejectCode::RiskConfigurationMissing.as_str() => {
            Ok(RejectCode::RiskConfigurationMissing)
        }
        code if code == RejectCode::ReferenceDataUnavailable.as_str() => {
            Ok(RejectCode::ReferenceDataUnavailable)
        }
        code if code == RejectCode::OrderValueCalculationFailed.as_str() => {
            Ok(RejectCode::OrderValueCalculationFailed)
        }
        code if code == RejectCode::SystemUnavailable.as_str() => Ok(RejectCode::SystemUnavailable),
        code if code == RejectCode::MarkPriceUnavailable.as_str() => {
            Ok(RejectCode::MarkPriceUnavailable)
        }
        code if code == RejectCode::AccountAdjustmentBoundsExceeded.as_str() => {
            Ok(RejectCode::AccountAdjustmentBoundsExceeded)
        }
        code if code == RejectCode::ArithmeticOverflow.as_str() => {
            Ok(RejectCode::ArithmeticOverflow)
        }
        code if code == RejectCode::Custom.as_str() => Ok(RejectCode::Custom),
        code if code == RejectCode::Other.as_str() => Ok(RejectCode::Other),
        _ => Err(PyValueError::new_err(format!(
            "unsupported reject code {value:?}"
        ))),
    }
}

#[pyfunction]
fn _reject_code_is_evaluation_failure(value: &str) -> PyResult<bool> {
    Ok(parse_reject_code(value)?.is_evaluation_failure())
}

use openpit_interop::SyncMode as PySyncPolicy;

enum PyBuilderState {
    Synced(
        openpit::SyncedEngineBuilder<
            Order,
            ExecutionReport,
            AccountAdjustment,
            openpit_interop::EngineLocking,
        >,
    ),
    Ready(
        openpit::ReadyEngineBuilder<
            Order,
            ExecutionReport,
            AccountAdjustment,
            openpit_interop::EngineLocking,
        >,
    ),
}

impl PyBuilderState {
    fn storage_builder(&self) -> &StorageBuilder<openpit_interop::StorageLockingPolicyFactory> {
        match self {
            Self::Synced(builder) => builder.storage_builder(),
            Self::Ready(builder) => builder.storage_builder(),
        }
    }

    fn add_configurable_rate_limit(
        self,
        policy: RateLimitPolicy<openpit_interop::StorageLockingPolicyFactory>,
        instance: openpit::PolicyInstance,
    ) -> Self {
        PyBuilderState::Ready(match self {
            Self::Synced(builder) => builder.pre_trade_instance(policy, instance),
            Self::Ready(builder) => builder.pre_trade_instance(policy, instance),
        })
    }

    fn add_configurable_pnl_killswitch(
        self,
        policy: PnlBoundsKillSwitchPolicy<openpit_interop::StorageLockingPolicyFactory>,
        instance: openpit::PolicyInstance,
    ) -> Self {
        PyBuilderState::Ready(match self {
            Self::Synced(builder) => builder.pre_trade_instance(policy, instance),
            Self::Ready(builder) => builder.pre_trade_instance(policy, instance),
        })
    }

    fn add_configurable_order_size_limit(
        self,
        policy: OrderSizeLimitPolicy<openpit_interop::StorageLockingPolicyFactory>,
        instance: openpit::PolicyInstance,
    ) -> Self {
        PyBuilderState::Ready(match self {
            Self::Synced(builder) => builder.pre_trade_instance(policy, instance),
            Self::Ready(builder) => builder.pre_trade_instance(policy, instance),
        })
    }

    fn add_configurable_review_rule(
        self,
        policy: ReviewRulePolicy<openpit_interop::StorageLockingPolicyFactory>,
        instance: openpit::PolicyInstance,
    ) -> Self {
        PyBuilderState::Ready(match self {
            Self::Synced(builder) => builder.pre_trade_instance(policy, instance),
            Self::Ready(builder) => builder.pre_trade_instance(policy, instance),
        })
    }

    fn add_configurable_spot_funds(
        self,
        policy: SpotFundsPolicy<openpit_interop::EngineLocking, openpit_interop::EngineLocking>,
        instance: openpit::PolicyInstance,
    ) -> Self {
        PyBuilderState::Ready(match self {
            Self::Synced(builder) => builder.pre_trade_instance(policy, instance),
            Self::Ready(builder) => builder.pre_trade_instance(policy, instance),
        })
    }
}

#[pyclass(name = "EngineBuilder", module = "openpit")]
struct PyEngineBuilder;

#[pymethods]
impl PyEngineBuilder {
    fn full_sync(&self) -> PySyncedEngineBuilder {
        PySyncedEngineBuilder::synced(PySyncPolicy::Full)
    }

    fn no_sync(&self) -> PySyncedEngineBuilder {
        PySyncedEngineBuilder::synced(PySyncPolicy::None)
    }

    fn account_sync(&self) -> PySyncedEngineBuilder {
        PySyncedEngineBuilder::synced(PySyncPolicy::Account)
    }
}

#[pyclass(name = "SyncedEngineBuilder", module = "openpit")]
struct PySyncedEngineBuilder {
    sync_policy: PySyncPolicy,
}

impl PySyncedEngineBuilder {
    fn synced(sync_policy: PySyncPolicy) -> Self {
        PySyncedEngineBuilder { sync_policy }
    }
}

#[pymethods]
impl PySyncedEngineBuilder {
    /// Register a policy; None or empty name uses the policy name.
    ///
    /// None mode means Reject.
    /// Mode strings use exact PascalCase; invalid modes raise ValueError.
    ///
    /// A policy that keeps its own state - Spot Funds, the rate limit, the
    /// P&L bounds kill switch, or a custom policy that holds funds or counts -
    /// is registered in "Reject" mode; a custom one that needs review sets a
    /// review mode in :attr:`openpit.pretrade.policy.PolicyReject.mode` on the
    /// reject records it returns. Registered in a review mode, the changes it
    /// records as main-stage
    /// :attr:`openpit.pretrade.policy.PolicyPreTradeResult.mutations` for an
    /// order it marks in pre-trade are rolled back, also after the reviewer
    /// confirms that order; changes it makes at once, such as rate-limit
    /// counters, stay.
    /// For Spot Funds this means nothing is held, no lock price is recorded,
    /// balances and positions are not updated, and a later fill or cancel of
    /// that order can block the account for a missing lock price. The rejects
    /// and account blocks it returns become marks or are dropped unless their
    /// code is an evaluation failure, so a P&L kill switch registered this way
    /// does not block the account on a fill; a block it writes directly through
    /// :class:`openpit.pretrade.AccountControl` and a block from an accepted
    /// account adjustment latch in any mode.
    #[pyo3(signature = (policy, *, name=None, mode=None))]
    fn pre_trade(
        &self,
        policy: &Bound<'_, PyAny>,
        name: Option<String>,
        mode: Option<&str>,
    ) -> PyResult<PyReadyEngineBuilder> {
        let rb = PyReadyEngineBuilder::new(self.sync_policy);
        rb.push_policy(policy, parse_policy_instance(name, mode)?)?;
        Ok(rb)
    }

    /// Register a built-in policy; None or empty name uses the policy name.
    ///
    /// None mode means Reject.
    /// Mode strings use exact PascalCase; invalid modes raise ValueError.
    ///
    /// A policy that keeps its own state - Spot Funds, the rate limit, the
    /// P&L bounds kill switch, or a custom policy that holds funds or counts -
    /// is registered in "Reject" mode; a custom one that needs review sets a
    /// review mode in :attr:`openpit.pretrade.policy.PolicyReject.mode` on the
    /// reject records it returns. Registered in a review mode, the changes it
    /// records as main-stage
    /// :attr:`openpit.pretrade.policy.PolicyPreTradeResult.mutations` for an
    /// order it marks in pre-trade are rolled back, also after the reviewer
    /// confirms that order; changes it makes at once, such as rate-limit
    /// counters, stay.
    /// For Spot Funds this means nothing is held, no lock price is recorded,
    /// balances and positions are not updated, and a later fill or cancel of
    /// that order can block the account for a missing lock price. The rejects
    /// and account blocks it returns become marks or are dropped unless their
    /// code is an evaluation failure, so a P&L kill switch registered this way
    /// does not block the account on a fill; a block it writes directly through
    /// :class:`openpit.pretrade.AccountControl` and a block from an accepted
    /// account adjustment latch in any mode.
    #[pyo3(signature = (builtin_ready_builder, *, name=None, mode=None))]
    fn builtin(
        &self,
        py: Python<'_>,
        builtin_ready_builder: &Bound<'_, PyAny>,
        name: Option<String>,
        mode: Option<&str>,
    ) -> PyResult<Py<PyReadyEngineBuilder>> {
        let rb = Py::new(py, PyReadyEngineBuilder::new(self.sync_policy))?;
        let kwargs = PyDict::new(py);
        kwargs.set_item("name", name)?;
        kwargs.set_item("mode", mode)?;
        builtin_ready_builder.call_method("_build", (rb.bind(py),), Some(&kwargs))?;
        Ok(rb)
    }

    fn market_data(&self, default_ttl: &PyQuoteTtl) -> PyMarketDataBuilder {
        // Map engine sync policy to MD mode: no-sync stays no-sync (no-op
        // locks); Full and Account both get real locks so a concurrent feed
        // is safe.
        let md_mode = match self.sync_policy {
            SyncMode::None => SyncMode::None,
            SyncMode::Full | SyncMode::Account => SyncMode::Full,
        };
        PyMarketDataBuilder {
            default_ttl: default_ttl.inner,
            mode: md_mode,
        }
    }
}

#[pyclass(name = "ReadyEngineBuilder", module = "openpit", unsendable)]
struct PyReadyEngineBuilder {
    state: Cell<Option<PyBuilderState>>,
    sync_policy: PySyncPolicy,
}

impl PyReadyEngineBuilder {
    /// Runs `build` against the storage builder and restores its state.
    ///
    /// Taking rather than borrowing lets re-entry fail without a borrow panic.
    fn with_storage_builder<Output>(
        &self,
        build: impl FnOnce(
            &StorageBuilder<openpit_interop::StorageLockingPolicyFactory>,
        ) -> PyResult<Output>,
    ) -> PyResult<Output> {
        let state = self
            .state
            .take()
            .ok_or_else(|| PyValueError::new_err("engine builder is no longer available"))?;
        let result = build(state.storage_builder());
        self.state.set(Some(state));
        result
    }

    fn new(sync_policy: PySyncPolicy) -> Self {
        PyReadyEngineBuilder {
            state: Cell::new(Some(PyBuilderState::Synced(
                EngineBuilder::<Order, ExecutionReport, AccountAdjustment>::new()
                    .with_order_review()
                    .sync(openpit_interop::EngineLocking::new(sync_policy)),
            ))),
            sync_policy,
        }
    }

    fn with_state(&self, f: impl FnOnce(PyBuilderState) -> PyBuilderState) -> PyResult<()> {
        let state = self
            .state
            .take()
            .ok_or_else(|| PyValueError::new_err("engine builder is no longer available"))?;
        self.state.set(Some(f(state)));
        Ok(())
    }

    fn add_policy(
        &self,
        policy: BoxedPreTradePolicy,
        instance: openpit::PolicyInstance,
    ) -> PyResult<()> {
        self.with_state(|state| {
            PyBuilderState::Ready(match state {
                PyBuilderState::Synced(builder) => builder.pre_trade_instance(policy, instance),
                PyBuilderState::Ready(builder) => builder.pre_trade_instance(policy, instance),
            })
        })
    }

    fn add_configurable_rate_limit(
        &self,
        policy: RateLimitPolicy<openpit_interop::StorageLockingPolicyFactory>,
        instance: openpit::PolicyInstance,
    ) -> PyResult<()> {
        self.with_state(|state| state.add_configurable_rate_limit(policy, instance))
    }

    fn add_configurable_pnl_killswitch(
        &self,
        policy: PnlBoundsKillSwitchPolicy<openpit_interop::StorageLockingPolicyFactory>,
        instance: openpit::PolicyInstance,
    ) -> PyResult<()> {
        self.with_state(|state| state.add_configurable_pnl_killswitch(policy, instance))
    }

    fn add_configurable_order_size_limit(
        &self,
        policy: OrderSizeLimitPolicy<openpit_interop::StorageLockingPolicyFactory>,
        instance: openpit::PolicyInstance,
    ) -> PyResult<()> {
        self.with_state(|state| state.add_configurable_order_size_limit(policy, instance))
    }

    fn add_configurable_review_rule(
        &self,
        policy: ReviewRulePolicy<openpit_interop::StorageLockingPolicyFactory>,
        instance: openpit::PolicyInstance,
    ) -> PyResult<()> {
        self.with_state(|state| state.add_configurable_review_rule(policy, instance))
    }

    fn add_configurable_spot_funds(
        &self,
        policy: SpotFundsPolicy<openpit_interop::EngineLocking, openpit_interop::EngineLocking>,
        instance: openpit::PolicyInstance,
    ) -> PyResult<()> {
        self.with_state(|state| state.add_configurable_spot_funds(policy, instance))
    }

    fn push_policy(
        &self,
        policy: &Bound<'_, PyAny>,
        instance: openpit::PolicyInstance,
    ) -> PyResult<()> {
        let name = policy
            .getattr("name")?
            .extract::<String>()
            .map_err(|_| PyValueError::new_err("policy.name must be a string"))?;
        let policy_group_id = if policy.hasattr("policy_group_id")? {
            parse_policy_group_id_input(&policy.getattr("policy_group_id")?)?
        } else {
            DEFAULT_POLICY_GROUP_ID
        };
        ensure_callable_method(policy, "check_pre_trade_start")?;
        ensure_callable_method(policy, "perform_pre_trade_check")?;
        ensure_callable_method(policy, "apply_execution_report")?;
        ensure_callable_method(policy, "apply_account_adjustment")?;
        self.add_policy(
            BoxedPreTradePolicy {
                inner: Box::new(PythonPreTradePolicyAdapter {
                    name,
                    policy_group_id,
                    policy: policy.clone().unbind(),
                }),
            },
            instance,
        )
    }
}

#[pymethods]
impl PyReadyEngineBuilder {
    /// Register a policy; None or empty name uses the policy name.
    ///
    /// None mode means Reject.
    /// Mode strings use exact PascalCase; invalid modes raise ValueError.
    ///
    /// A policy that keeps its own state - Spot Funds, the rate limit, the
    /// P&L bounds kill switch, or a custom policy that holds funds or counts -
    /// is registered in "Reject" mode; a custom one that needs review sets a
    /// review mode in :attr:`openpit.pretrade.policy.PolicyReject.mode` on the
    /// reject records it returns. Registered in a review mode, the changes it
    /// records as main-stage
    /// :attr:`openpit.pretrade.policy.PolicyPreTradeResult.mutations` for an
    /// order it marks in pre-trade are rolled back, also after the reviewer
    /// confirms that order; changes it makes at once, such as rate-limit
    /// counters, stay.
    /// For Spot Funds this means nothing is held, no lock price is recorded,
    /// balances and positions are not updated, and a later fill or cancel of
    /// that order can block the account for a missing lock price. The rejects
    /// and account blocks it returns become marks or are dropped unless their
    /// code is an evaluation failure, so a P&L kill switch registered this way
    /// does not block the account on a fill; a block it writes directly through
    /// :class:`openpit.pretrade.AccountControl` and a block from an accepted
    /// account adjustment latch in any mode.
    #[pyo3(signature = (policy, *, name=None, mode=None))]
    fn pre_trade<'py>(
        slf: PyRef<'py, Self>,
        policy: &Bound<'_, PyAny>,
        name: Option<String>,
        mode: Option<&str>,
    ) -> PyResult<PyRef<'py, Self>> {
        slf.push_policy(policy, parse_policy_instance(name, mode)?)?;
        Ok(slf)
    }

    fn market_data(&self, default_ttl: &PyQuoteTtl) -> PyMarketDataBuilder {
        let md_mode = match self.sync_policy {
            SyncMode::None => SyncMode::None,
            SyncMode::Full | SyncMode::Account => SyncMode::Full,
        };
        PyMarketDataBuilder {
            default_ttl: default_ttl.inner,
            mode: md_mode,
        }
    }

    // Underscore-prefixed Python name: called only by policy builders' _build
    // hooks.
    #[allow(clippy::too_many_arguments)]
    #[pyo3(name = "_add_builtin_rate_limit", signature = (*, policy_group_id = 0, broker_barriers = vec![], asset_barriers = vec![], account_barriers = vec![], account_asset_barriers = vec![], name=None, mode=None))]
    fn add_builtin_rate_limit<'py>(
        slf: PyRef<'py, Self>,
        policy_group_id: u16,
        broker_barriers: Vec<Bound<'_, PyAny>>,
        asset_barriers: Vec<Bound<'_, PyAny>>,
        account_barriers: Vec<Bound<'_, PyAny>>,
        account_asset_barriers: Vec<Bound<'_, PyAny>>,
        name: Option<String>,
        mode: Option<&str>,
    ) -> PyResult<PyRef<'py, Self>> {
        let barriers = parse_rate_limit_barriers(
            broker_barriers,
            asset_barriers,
            account_barriers,
            account_asset_barriers,
        )?;
        let policy = slf.with_storage_builder(|storage_builder| {
            make_rate_limit_policy(
                storage_builder,
                PolicyGroupId::new(policy_group_id),
                barriers,
            )
        })?;
        slf.add_configurable_rate_limit(policy, parse_policy_instance(name, mode)?)?;
        Ok(slf)
    }

    #[pyo3(name = "_add_builtin_order_size_limit", signature = (*, policy_group_id = 0, broker = None, asset_barriers = vec![], account_asset_barriers = vec![], name=None, mode=None))]
    fn add_builtin_order_size_limit<'py>(
        slf: PyRef<'py, Self>,
        policy_group_id: u16,
        broker: Option<PyRef<'_, PyOrderSizeLimit>>,
        asset_barriers: Vec<(PyRef<'_, PyOrderSizeLimit>, String)>,
        account_asset_barriers: Vec<(PyRef<'_, PyOrderSizeLimit>, u64, String)>,
        name: Option<String>,
        mode: Option<&str>,
    ) -> PyResult<PyRef<'py, Self>> {
        let policy = make_order_size_limit_policy(
            PolicyGroupId::new(policy_group_id),
            broker,
            asset_barriers,
            account_asset_barriers,
        )?;
        slf.add_configurable_order_size_limit(policy, parse_policy_instance(name, mode)?)?;
        Ok(slf)
    }

    #[pyo3(name = "_add_builtin_review_rule", signature = (*, policy_group_id = 0, global_rule = None, account_group_rules = vec![], account_rules = vec![], name = None, mode = None))]
    fn add_builtin_review_rule<'py>(
        slf: PyRef<'py, Self>,
        policy_group_id: u16,
        global_rule: Option<Bound<'_, PyAny>>,
        account_group_rules: Vec<Bound<'_, PyAny>>,
        account_rules: Vec<Bound<'_, PyAny>>,
        name: Option<String>,
        mode: Option<&str>,
    ) -> PyResult<PyRef<'py, Self>> {
        let global = global_rule
            .as_ref()
            .map(|rule| parse_review_rule_instruments(rule, "global"))
            .transpose()?;
        let groups = account_group_rules
            .iter()
            .map(parse_review_rule_group)
            .collect::<PyResult<Vec<_>>>()?;
        let accounts = account_rules
            .iter()
            .map(parse_review_rule_account)
            .collect::<PyResult<Vec<_>>>()?;
        let settings = ReviewRuleSettings::new(global, groups, accounts)
            .map_err(|error| PyValueError::new_err(error.to_string()))?;
        let policy = ReviewRulePolicy::new(settings)
            .with_policy_group_id(PolicyGroupId::new(policy_group_id));
        slf.add_configurable_review_rule(policy, parse_policy_instance(name, mode)?)?;
        Ok(slf)
    }

    #[pyo3(name = "_add_builtin_pnl_bounds_killswitch", signature = (*, policy_group_id = 0, broker_barriers = vec![], account_barriers = vec![], name=None, mode=None))]
    fn add_builtin_pnl_bounds_killswitch<'py>(
        slf: PyRef<'py, Self>,
        policy_group_id: u16,
        broker_barriers: Vec<Bound<'_, PyAny>>,
        account_barriers: Vec<Bound<'_, PyAny>>,
        name: Option<String>,
        mode: Option<&str>,
    ) -> PyResult<PyRef<'py, Self>> {
        let (brokers, accounts) =
            parse_pnl_killswitch_barriers(&broker_barriers, &account_barriers)?;
        let policy = slf.with_storage_builder(|storage_builder| {
            make_pnl_killswitch_policy(
                storage_builder,
                PolicyGroupId::new(policy_group_id),
                brokers,
                accounts,
            )
        })?;
        slf.add_configurable_pnl_killswitch(policy, parse_policy_instance(name, mode)?)?;
        Ok(slf)
    }

    #[pyo3(name = "_add_builtin_order_validation", signature = (*, policy_group_id = 0, name=None, mode=None))]
    fn add_builtin_order_validation<'py>(
        slf: PyRef<'py, Self>,
        policy_group_id: u16,
        name: Option<String>,
        mode: Option<&str>,
    ) -> PyResult<PyRef<'py, Self>> {
        slf.add_policy(
            make_order_validation_start_check(PolicyGroupId::new(policy_group_id)),
            parse_policy_instance(name, mode)?,
        )?;
        Ok(slf)
    }

    #[allow(clippy::too_many_arguments)]
    #[pyo3(name = "_add_builtin_spot_funds", signature = (*, policy_group_id = 0, market_data = None, global_slippage_bps = None, pricing_source = None, overrides = vec![], name=None, mode=None))]
    fn add_builtin_spot_funds<'py>(
        slf: PyRef<'py, Self>,
        policy_group_id: u16,
        market_data: Option<PyRef<'_, PyMarketDataService>>,
        global_slippage_bps: Option<u16>,
        pricing_source: Option<&str>,
        overrides: Vec<Bound<'_, PyAny>>,
        name: Option<String>,
        mode: Option<&str>,
    ) -> PyResult<PyRef<'py, Self>> {
        let engine_sync = slf.sync_policy;
        let md_handle = market_data.map(|svc| (svc.inner.clone(), svc.mode));
        let overrides = overrides
            .iter()
            .map(parse_spot_funds_override_entity)
            .collect::<PyResult<Vec<_>>>()?;
        let policy = slf.with_storage_builder(|storage_builder| {
            make_spot_funds_policy(
                storage_builder,
                PolicyGroupId::new(policy_group_id),
                engine_sync,
                md_handle,
                global_slippage_bps,
                pricing_source,
                overrides,
            )
        })?;
        slf.add_configurable_spot_funds(policy, parse_policy_instance(name, mode)?)?;
        Ok(slf)
    }

    #[allow(clippy::too_many_arguments)]
    #[pyo3(name = "_add_builtin_spot_funds_pnl_bounds_killswitch", signature = (*, policy_group_id = 0, market_data = None, global_barriers = vec![], account_group_barriers = vec![], account_barriers = vec![], name=None, mode=None))]
    fn add_builtin_spot_funds_pnl_bounds_killswitch<'py>(
        slf: PyRef<'py, Self>,
        policy_group_id: u16,
        market_data: Option<PyRef<'_, PyMarketDataService>>,
        global_barriers: Vec<Bound<'_, PyAny>>,
        account_group_barriers: Vec<Bound<'_, PyAny>>,
        account_barriers: Vec<Bound<'_, PyAny>>,
        name: Option<String>,
        mode: Option<&str>,
    ) -> PyResult<PyRef<'py, Self>> {
        let engine_sync = slf.sync_policy;
        let md_handle = market_data.map(|svc| (svc.inner.clone(), svc.mode));
        let global = global_barriers
            .iter()
            .map(parse_spot_funds_pnl_bounds_barrier)
            .collect::<PyResult<Vec<_>>>()?;
        let account_group = account_group_barriers
            .iter()
            .map(parse_spot_funds_pnl_account_group_barrier)
            .collect::<PyResult<Vec<_>>>()?;
        let account = account_barriers
            .iter()
            .map(parse_spot_funds_pnl_account_barrier)
            .collect::<PyResult<Vec<_>>>()?;
        let policy = slf.with_storage_builder(|storage_builder| {
            make_spot_funds_pnl_bounds_killswitch_policy(
                storage_builder,
                PolicyGroupId::new(policy_group_id),
                engine_sync,
                md_handle,
                global,
                account_group,
                account,
            )
        })?;
        slf.add_configurable_spot_funds(policy, parse_policy_instance(name, mode)?)?;
        Ok(slf)
    }

    /// Register a built-in policy; None or empty name uses the policy name.
    ///
    /// None mode means Reject.
    /// Mode strings use exact PascalCase; invalid modes raise ValueError.
    ///
    /// A policy that keeps its own state - Spot Funds, the rate limit, the
    /// P&L bounds kill switch, or a custom policy that holds funds or counts -
    /// is registered in "Reject" mode; a custom one that needs review sets a
    /// review mode in :attr:`openpit.pretrade.policy.PolicyReject.mode` on the
    /// reject records it returns. Registered in a review mode, the changes it
    /// records as main-stage
    /// :attr:`openpit.pretrade.policy.PolicyPreTradeResult.mutations` for an
    /// order it marks in pre-trade are rolled back, also after the reviewer
    /// confirms that order; changes it makes at once, such as rate-limit
    /// counters, stay.
    /// For Spot Funds this means nothing is held, no lock price is recorded,
    /// balances and positions are not updated, and a later fill or cancel of
    /// that order can block the account for a missing lock price. The rejects
    /// and account blocks it returns become marks or are dropped unless their
    /// code is an evaluation failure, so a P&L kill switch registered this way
    /// does not block the account on a fill; a block it writes directly through
    /// :class:`openpit.pretrade.AccountControl` and a block from an accepted
    /// account adjustment latch in any mode.
    #[pyo3(signature = (builtin_ready_builder, *, name=None, mode=None))]
    fn builtin<'py>(
        slf: &Bound<'py, Self>,
        builtin_ready_builder: &Bound<'_, PyAny>,
        name: Option<String>,
        mode: Option<&str>,
    ) -> PyResult<Bound<'py, Self>> {
        let kwargs = PyDict::new(slf.py());
        kwargs.set_item("name", name)?;
        kwargs.set_item("mode", mode)?;
        builtin_ready_builder.call_method("_build", (slf,), Some(&kwargs))?;
        Ok(slf.clone())
    }

    fn build(&self) -> PyResult<PyEngine> {
        let state = self
            .state
            .take()
            .ok_or_else(|| PyValueError::new_err("engine builder is no longer available"))?;
        match state {
            PyBuilderState::Ready(builder) => builder
                .build()
                .map(|engine| PyEngine { inner: engine })
                .map_err(|e| PyValueError::new_err(format_engine_build_error(e))),
            PyBuilderState::Synced(_) => Err(PyValueError::new_err("no policies registered")),
        }
    }
}

#[pyclass(
    name = "OrderSizeLimit",
    module = "openpit.pretrade.policies",
    from_py_object
)]
#[derive(Clone)]
struct PyOrderSizeLimit {
    max_quantity: Option<String>,
    max_notional: Option<String>,
}

#[pymethods]
impl PyOrderSizeLimit {
    #[new]
    #[pyo3(signature = (*, max_quantity = None, max_notional = None))]
    fn new(
        max_quantity: Option<&Bound<'_, PyAny>>,
        max_notional: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            max_quantity: max_quantity
                .map(parse_quantity_input)
                .transpose()?
                .map(|value| value.to_string()),
            max_notional: max_notional
                .map(parse_volume_input)
                .transpose()?
                .map(|value| value.to_string()),
        })
    }
}

fn ensure_policy_entity(obj: &Bound<'_, PyAny>, class_name: &str) -> PyResult<()> {
    let policies = obj.py().import("openpit.pretrade.policies")?;
    let expected = policies.getattr(class_name)?;
    if obj.is_instance(&expected)? {
        return Ok(());
    }
    Err(PyTypeError::new_err(format!(
        "expected openpit.pretrade.policies.{class_name}"
    )))
}

fn parse_rate_limit_window(value: &Bound<'_, PyAny>) -> PyResult<Duration> {
    let datetime = value.py().import("datetime")?;
    let timedelta = datetime.getattr("timedelta")?;
    if !value.is_instance(&timedelta)? {
        return Err(PyTypeError::new_err(
            "RateLimit.window must be datetime.timedelta",
        ));
    }

    let days = value.getattr("days")?.extract::<i64>()?;
    if days < 0 {
        return Err(PyValueError::new_err(
            "RateLimit.window must not be negative",
        ));
    }
    let days = u64::try_from(days)
        .map_err(|_| PyValueError::new_err("RateLimit.window must not be negative"))?;
    let seconds = value.getattr("seconds")?.extract::<u64>()?;
    let microseconds = value.getattr("microseconds")?.extract::<u32>()?;
    // `datetime.timedelta` normalises to 0 <= seconds < 86_400 and
    // 0 <= microseconds < 1_000_000, bounded by `timedelta.max` (~10^9 days),
    // so neither the day-to-second scaling nor the micro-to-nano scaling can
    // overflow their target types.
    Ok(Duration::new(days * 86_400 + seconds, microseconds * 1_000))
}

fn parse_source_age(value: &Bound<'_, PyAny>) -> PyResult<Duration> {
    let datetime = value.py().import("datetime")?;
    let timedelta = datetime.getattr("timedelta")?;
    if !value.is_instance(&timedelta)? {
        return Err(PyTypeError::new_err(
            "source_age must be datetime.timedelta",
        ));
    }

    let days = value.getattr("days")?.extract::<i64>()?;
    if days < 0 {
        return Ok(Duration::ZERO);
    }
    let seconds = value.getattr("seconds")?.extract::<u64>()?;
    let microseconds = value.getattr("microseconds")?.extract::<u32>()?;
    Ok(Duration::new(
        days as u64 * 86_400 + seconds,
        microseconds * 1_000,
    ))
}

fn parse_rate_limit_entity(obj: &Bound<'_, PyAny>) -> PyResult<RateLimit> {
    ensure_policy_entity(obj, "RateLimit")?;
    Ok(RateLimit {
        max_orders: obj.getattr("max_orders")?.extract()?,
        window: parse_rate_limit_window(&obj.getattr("window")?)?,
    })
}

enum RateLimitBarrierParseError {
    Mode(PyErr),
    Python(PyErr),
}

impl From<PyErr> for RateLimitBarrierParseError {
    fn from(error: PyErr) -> Self {
        Self::Python(error)
    }
}

impl From<RateLimitBarrierParseError> for PyErr {
    fn from(error: RateLimitBarrierParseError) -> Self {
        match error {
            RateLimitBarrierParseError::Mode(error) | RateLimitBarrierParseError::Python(error) => {
                error
            }
        }
    }
}

fn parse_rate_limit_barrier_mode(
    obj: &Bound<'_, PyAny>,
) -> Result<RuleMode, RateLimitBarrierParseError> {
    let mode = obj.getattr("mode")?;
    if mode.is_none() {
        Ok(RuleMode::Reject)
    } else {
        parse_rule_mode(&mode, "barrier.mode").map_err(RateLimitBarrierParseError::Mode)
    }
}

fn parse_rate_limit_broker_barrier(
    obj: &Bound<'_, PyAny>,
) -> Result<RateLimitBrokerBarrier, RateLimitBarrierParseError> {
    ensure_policy_entity(obj, "RateLimitBrokerBarrier")?;
    Ok(RateLimitBrokerBarrier {
        mode: parse_rate_limit_barrier_mode(obj)?,
        limit: parse_rate_limit_entity(&obj.getattr("limit")?)?,
    })
}

fn parse_rate_limit_asset_barrier(
    obj: &Bound<'_, PyAny>,
) -> Result<RateLimitAssetBarrier, RateLimitBarrierParseError> {
    ensure_policy_entity(obj, "RateLimitAssetBarrier")?;
    Ok(RateLimitAssetBarrier {
        mode: parse_rate_limit_barrier_mode(obj)?,
        limit: parse_rate_limit_entity(&obj.getattr("limit")?)?,
        settlement_asset: parse_asset_input(&obj.getattr("settlement_asset")?)?,
    })
}

fn parse_rate_limit_account_barrier(
    obj: &Bound<'_, PyAny>,
) -> Result<RateLimitAccountBarrier, RateLimitBarrierParseError> {
    ensure_policy_entity(obj, "RateLimitAccountBarrier")?;
    Ok(RateLimitAccountBarrier {
        mode: parse_rate_limit_barrier_mode(obj)?,
        limit: parse_rate_limit_entity(&obj.getattr("limit")?)?,
        account_id: parse_account_id_input(&obj.getattr("account_id")?)?,
    })
}

fn parse_rate_limit_account_asset_barrier(
    obj: &Bound<'_, PyAny>,
) -> Result<RateLimitAccountAssetBarrier, RateLimitBarrierParseError> {
    ensure_policy_entity(obj, "RateLimitAccountAssetBarrier")?;
    Ok(RateLimitAccountAssetBarrier {
        mode: parse_rate_limit_barrier_mode(obj)?,
        limit: parse_rate_limit_entity(&obj.getattr("limit")?)?,
        account_id: parse_account_id_input(&obj.getattr("account_id")?)?,
        settlement_asset: parse_asset_input(&obj.getattr("settlement_asset")?)?,
    })
}

fn parse_order_size_limit_entity(obj: &Bound<'_, PyAny>) -> PyResult<OrderSizeLimit> {
    let limit = obj
        .extract::<PyRef<'_, PyOrderSizeLimit>>()
        .map_err(|_| PyTypeError::new_err("limit must be OrderSizeLimit"))?;
    parse_order_size_limit(&limit)
}

fn parse_order_size_limit(limit: &PyOrderSizeLimit) -> PyResult<OrderSizeLimit> {
    Ok(OrderSizeLimit {
        max_quantity: limit
            .max_quantity
            .as_deref()
            .map(parse_quantity)
            .transpose()?,
        max_notional: limit
            .max_notional
            .as_deref()
            .map(parse_volume)
            .transpose()?,
    })
}

#[pyfunction]
fn _check_review_rule_level(rule: &Bound<'_, PyAny>, level: &str) -> PyResult<()> {
    ensure_policy_entity(rule, "ReviewRule")?;
    let has_account = !rule.getattr("account_id")?.is_none();
    let has_group = !rule.getattr("account_group_id")?.is_none();
    if !matches!(
        (level, has_account, has_group),
        ("global", false, false) | ("account group", false, true) | ("account", true, false)
    ) {
        return Err(PyValueError::new_err(format!(
            "ReviewRule has incompatible IDs for the {level} level"
        )));
    }
    Ok(())
}

fn parse_review_rule_instruments(
    value: &Bound<'_, PyAny>,
    level: &str,
) -> PyResult<ReviewRuleInstruments> {
    _check_review_rule_level(value, level)?;
    let instruments = value.getattr("instruments")?;
    if instruments.is_none() {
        return Ok(ReviewRuleInstruments::All);
    }
    instruments
        .try_iter()?
        .map(|instrument| parse_instrument_input(&instrument?))
        .collect::<PyResult<Vec<_>>>()
        .map(ReviewRuleInstruments::Exact)
}

fn parse_review_rule_group(value: &Bound<'_, PyAny>) -> PyResult<ReviewRuleAccountGroupRule> {
    let instruments = parse_review_rule_instruments(value, "account group")?;
    Ok(ReviewRuleAccountGroupRule {
        instruments,
        account_group_id: parse_account_group_id_input(&value.getattr("account_group_id")?)?,
    })
}

fn parse_review_rule_account(value: &Bound<'_, PyAny>) -> PyResult<ReviewRuleAccountRule> {
    let instruments = parse_review_rule_instruments(value, "account")?;
    Ok(ReviewRuleAccountRule {
        instruments,
        account_id: parse_account_id_input(&value.getattr("account_id")?)?,
    })
}

fn parse_order_size_broker_barrier(
    obj: &Bound<'_, PyAny>,
) -> PyResult<openpit::pretrade::policies::OrderSizeBrokerBarrier> {
    ensure_policy_entity(obj, "OrderSizeBrokerBarrier")?;
    Ok(openpit::pretrade::policies::OrderSizeBrokerBarrier {
        limit: parse_order_size_limit_entity(&obj.getattr("limit")?)?,
    })
}

fn parse_order_size_asset_barrier(obj: &Bound<'_, PyAny>) -> PyResult<OrderSizeAssetBarrier> {
    ensure_policy_entity(obj, "OrderSizeAssetBarrier")?;
    Ok(OrderSizeAssetBarrier {
        limit: parse_order_size_limit_entity(&obj.getattr("limit")?)?,
        asset: parse_asset_input(&obj.getattr("asset")?)?,
    })
}

fn parse_order_size_account_asset_barrier(
    obj: &Bound<'_, PyAny>,
) -> PyResult<OrderSizeAccountAssetBarrier> {
    ensure_policy_entity(obj, "OrderSizeAccountAssetBarrier")?;
    Ok(OrderSizeAccountAssetBarrier {
        limit: parse_order_size_limit_entity(&obj.getattr("limit")?)?,
        account_id: parse_account_id_input(&obj.getattr("account_id")?)?,
        asset: parse_asset_input(&obj.getattr("asset")?)?,
    })
}

type ParsedRateLimitBarriers = (
    Vec<RateLimitBrokerBarrier>,
    Vec<RateLimitAssetBarrier>,
    Vec<RateLimitAccountBarrier>,
    Vec<RateLimitAccountAssetBarrier>,
);

fn parse_rate_limit_barriers(
    broker_barriers: Vec<Bound<'_, PyAny>>,
    asset_barriers: Vec<Bound<'_, PyAny>>,
    account_barriers: Vec<Bound<'_, PyAny>>,
    account_asset_barriers: Vec<Bound<'_, PyAny>>,
) -> PyResult<ParsedRateLimitBarriers> {
    let broker = broker_barriers
        .iter()
        .map(parse_rate_limit_broker_barrier)
        .collect::<Result<Vec<_>, _>>()?;
    let asset = asset_barriers
        .iter()
        .map(parse_rate_limit_asset_barrier)
        .collect::<Result<Vec<_>, _>>()?;
    let account = account_barriers
        .iter()
        .map(parse_rate_limit_account_barrier)
        .collect::<Result<Vec<_>, _>>()?;
    let account_asset = account_asset_barriers
        .iter()
        .map(parse_rate_limit_account_asset_barrier)
        .collect::<Result<Vec<_>, _>>()?;
    Ok((broker, asset, account, account_asset))
}

fn make_rate_limit_policy(
    storage_builder: &StorageBuilder<openpit_interop::StorageLockingPolicyFactory>,
    policy_group_id: PolicyGroupId,
    barriers: ParsedRateLimitBarriers,
) -> PyResult<RateLimitPolicy<openpit_interop::StorageLockingPolicyFactory>> {
    let (broker_barrier, asset, account, account_asset) = barriers;
    let settings = RateLimitSettings::new(broker_barrier, asset, account, account_asset)
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    Ok(RateLimitPolicy::new(settings, storage_builder).with_policy_group_id(policy_group_id))
}

fn make_order_size_limit_policy(
    policy_group_id: PolicyGroupId,
    broker: Option<PyRef<'_, PyOrderSizeLimit>>,
    asset_barriers: Vec<(PyRef<'_, PyOrderSizeLimit>, String)>,
    account_asset_barriers: Vec<(PyRef<'_, PyOrderSizeLimit>, u64, String)>,
) -> PyResult<OrderSizeLimitPolicy<openpit_interop::StorageLockingPolicyFactory>> {
    use openpit::param::AccountId;

    let broker_barrier = broker
        .map(|l| {
            Ok::<_, pyo3::PyErr>(openpit::pretrade::policies::OrderSizeBrokerBarrier {
                limit: parse_order_size_limit(&l)?,
            })
        })
        .transpose()?;

    let asset: Vec<OrderSizeAssetBarrier> = asset_barriers
        .into_iter()
        .map(|(l, asset)| {
            Ok(OrderSizeAssetBarrier {
                limit: parse_order_size_limit(&l)?,
                asset: parse_asset(&asset)?,
            })
        })
        .collect::<PyResult<Vec<_>>>()?;

    let account_asset: Vec<OrderSizeAccountAssetBarrier> = account_asset_barriers
        .into_iter()
        .map(|(l, account_id, asset)| {
            Ok(OrderSizeAccountAssetBarrier {
                limit: parse_order_size_limit(&l)?,
                account_id: AccountId::from_u64(account_id),
                asset: parse_asset(&asset)?,
            })
        })
        .collect::<PyResult<Vec<_>>>()?;

    let settings = OrderSizeLimitSettings::new(broker_barrier, asset, account_asset)
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    Ok(OrderSizeLimitPolicy::new(settings).with_policy_group_id(policy_group_id))
}

fn parse_pnl_bounds_barrier(obj: &Bound<'_, PyAny>) -> PyResult<PnlBoundsBrokerBarrier> {
    let settlement_asset = obj.getattr("settlement_asset")?;
    let lower_bound_value = obj.getattr("lower_bound")?;
    let lower_bound = if lower_bound_value.is_none() {
        None
    } else {
        Some(parse_pnl_input(&lower_bound_value)?)
    };
    let upper_bound_value = obj.getattr("upper_bound")?;
    let upper_bound = if upper_bound_value.is_none() {
        None
    } else {
        Some(parse_pnl_input(&upper_bound_value)?)
    };
    Ok(PnlBoundsBrokerBarrier {
        settlement_asset: parse_asset_input(&settlement_asset)?,
        lower_bound,
        upper_bound,
        mode: parse_rule_mode(&obj.getattr("mode")?, "PnlBoundsBrokerBarrier.mode")?,
    })
}

fn parse_pnl_broker_barrier(obj: &Bound<'_, PyAny>) -> PyResult<PnlBoundsBrokerBarrier> {
    ensure_policy_entity(obj, "PnlBoundsBrokerBarrier")?;
    parse_pnl_bounds_barrier(obj)
}

fn parse_pnl_account_barrier(obj: &Bound<'_, PyAny>) -> PyResult<PnlBoundsAccountAssetBarrier> {
    ensure_policy_entity(obj, "PnlBoundsAccountAssetBarrier")?;
    let barrier_obj = obj.getattr("barrier")?;
    let account_id_obj = obj.getattr("account_id")?;
    let initial_pnl_obj = obj.getattr("initial_pnl")?;
    Ok(PnlBoundsAccountAssetBarrier {
        barrier: parse_pnl_broker_barrier(&barrier_obj)?,
        account_id: parse_account_id_input(&account_id_obj)?,
        initial_pnl: parse_pnl_input(&initial_pnl_obj)?,
    })
}

fn parse_pnl_account_barrier_update(
    obj: &Bound<'_, PyAny>,
) -> PyResult<PnlBoundsAccountAssetBarrierUpdate> {
    ensure_policy_entity(obj, "PnlBoundsAccountAssetBarrierUpdate")?;
    let barrier_obj = obj.getattr("barrier")?;
    let account_id_obj = obj.getattr("account_id")?;
    Ok(PnlBoundsAccountAssetBarrierUpdate {
        barrier: parse_pnl_broker_barrier(&barrier_obj)?,
        account_id: parse_account_id_input(&account_id_obj)?,
    })
}

fn parse_pnl_killswitch_barriers<'py>(
    broker_barriers: &[Bound<'py, PyAny>],
    account_barriers: &[Bound<'py, PyAny>],
) -> PyResult<(
    Vec<PnlBoundsBrokerBarrier>,
    Vec<PnlBoundsAccountAssetBarrier>,
)> {
    let brokers: Vec<PnlBoundsBrokerBarrier> = broker_barriers
        .iter()
        .map(parse_pnl_broker_barrier)
        .collect::<PyResult<Vec<_>>>()?;
    let accounts: Vec<PnlBoundsAccountAssetBarrier> = account_barriers
        .iter()
        .map(parse_pnl_account_barrier)
        .collect::<PyResult<Vec<_>>>()?;
    Ok((brokers, accounts))
}

fn make_pnl_killswitch_policy(
    storage_builder: &StorageBuilder<openpit_interop::StorageLockingPolicyFactory>,
    policy_group_id: PolicyGroupId,
    brokers: Vec<PnlBoundsBrokerBarrier>,
    accounts: Vec<PnlBoundsAccountAssetBarrier>,
) -> PyResult<PnlBoundsKillSwitchPolicy<openpit_interop::StorageLockingPolicyFactory>> {
    let settings = PnlBoundsKillSwitchSettings::new(brokers, accounts)
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    Ok(PnlBoundsKillSwitchPolicy::new(settings, storage_builder)
        .with_policy_group_id(policy_group_id))
}

fn parse_spot_funds_pnl_bounds_barrier(
    obj: &Bound<'_, PyAny>,
) -> PyResult<SpotFundsPnlBoundsBarrier> {
    ensure_policy_entity(obj, "SpotFundsPnlBoundsBarrier")?;
    let mode = parse_rule_mode(&obj.getattr("mode")?, "SpotFundsPnlBoundsBarrier.mode")?;
    let currency = parse_asset_input(&obj.getattr("currency")?)?;
    let lower_bound_value = obj.getattr("lower_bound")?;
    let lower_bound = if lower_bound_value.is_none() {
        None
    } else {
        Some(parse_pnl_input(&lower_bound_value)?)
    };
    let upper_bound_value = obj.getattr("upper_bound")?;
    let upper_bound = if upper_bound_value.is_none() {
        None
    } else {
        Some(parse_pnl_input(&upper_bound_value)?)
    };
    Ok(SpotFundsPnlBoundsBarrier {
        currency,
        lower_bound,
        upper_bound,
        mode,
    })
}

fn parse_spot_funds_pnl_account_group_barrier(
    obj: &Bound<'_, PyAny>,
) -> PyResult<SpotFundsPnlBoundsAccountGroupBarrier> {
    ensure_policy_entity(obj, "SpotFundsPnlBoundsAccountGroupBarrier")?;
    let barrier_obj = obj.getattr("barrier")?;
    let account_group_id_obj = obj.getattr("account_group_id")?;
    let barrier = parse_spot_funds_pnl_bounds_barrier(&barrier_obj)?;
    Ok(SpotFundsPnlBoundsAccountGroupBarrier {
        barrier,
        account_group_id: parse_account_group_id_input(&account_group_id_obj)?,
    })
}

fn parse_spot_funds_pnl_account_barrier(
    obj: &Bound<'_, PyAny>,
) -> PyResult<SpotFundsPnlBoundsAccountBarrier> {
    ensure_policy_entity(obj, "SpotFundsPnlBoundsAccountBarrier")?;
    let barrier_obj = obj.getattr("barrier")?;
    let account_id_obj = obj.getattr("account_id")?;
    let barrier = parse_spot_funds_pnl_bounds_barrier(&barrier_obj)?;
    Ok(SpotFundsPnlBoundsAccountBarrier {
        barrier,
        account_id: parse_account_id_input(&account_id_obj)?,
    })
}

fn make_order_validation_start_check(policy_group_id: PolicyGroupId) -> BoxedPreTradePolicy {
    BoxedPreTradePolicy {
        inner: Box::new(OrderValidationPolicy::new().with_policy_group_id(policy_group_id)),
    }
}

fn parse_spot_funds_pricing_source_str(value: &str) -> PyResult<SpotFundsPricingSource> {
    match value {
        "Mark" => Ok(SpotFundsPricingSource::Mark),
        "BookTop" => Ok(SpotFundsPricingSource::BookTop),
        other => Err(PyValueError::new_err(format!(
            "pricing_source must be 'Mark' or 'BookTop', got {other:?}"
        ))),
    }
}

fn parse_spot_funds_pricing_source_entity(
    value: &Bound<'_, PyAny>,
) -> PyResult<SpotFundsPricingSource> {
    ensure_policy_entity(value, "SpotFundsPricingSource")?;
    parse_spot_funds_pricing_source_str(&value.getattr("value")?.extract::<String>()?)
}

fn parse_spot_funds_limit_mode_str(value: &str) -> PyResult<SpotFundsLimitMode> {
    match value {
        "Enforce" => Ok(SpotFundsLimitMode::Enforce),
        "TrackOnly" => Ok(SpotFundsLimitMode::TrackOnly),
        "ReviewWithHold" => Ok(SpotFundsLimitMode::ReviewWithHold),
        "ReviewWithoutHold" => Ok(SpotFundsLimitMode::ReviewWithoutHold),
        other => Err(PyValueError::new_err(format!(
            "limit_mode must be 'Enforce', 'TrackOnly', 'ReviewWithHold' or 'ReviewWithoutHold', got {other:?}"
        ))),
    }
}

fn parse_spot_funds_limit_mode_entity(value: &Bound<'_, PyAny>) -> PyResult<SpotFundsLimitMode> {
    ensure_policy_entity(value, "SpotFundsLimitMode")?;
    parse_spot_funds_limit_mode_str(&value.getattr("value")?.extract::<String>()?)
}

fn parse_optional_spot_funds_limit_mode(
    value: &Bound<'_, PyAny>,
) -> PyResult<Option<SpotFundsLimitMode>> {
    if value.is_none() {
        return Ok(None);
    }
    parse_spot_funds_limit_mode_entity(value).map(Some)
}

fn parse_spot_funds_account_limit_mode_entity(
    value: &Bound<'_, PyAny>,
) -> PyResult<(AccountId, Option<SpotFundsLimitMode>)> {
    ensure_policy_entity(value, "SpotFundsLimitModeAccountEntry")?;
    let account_id = value
        .getattr("account_id")?
        .extract::<PyRef<'_, PyAccountId>>()
        .map_err(|_| {
            PyTypeError::new_err(
                "SpotFundsLimitModeAccountEntry.account_id must be \
                 openpit.param.AccountId",
            )
        })?
        .inner;
    let mode = parse_optional_spot_funds_limit_mode(&value.getattr("mode")?)?;
    Ok((account_id, mode))
}

fn parse_spot_funds_position_limit_entity(
    value: &Bound<'_, PyAny>,
) -> PyResult<(AccountId, Asset, RuleMode, Option<Quantity>)> {
    ensure_policy_entity(value, "SpotFundsPositionLimitEntry")?;
    let mode = parse_rule_mode(&value.getattr("mode")?, "SpotFundsPositionLimitEntry.mode")?;
    let account_id = value
        .getattr("account_id")?
        .extract::<PyRef<'_, PyAccountId>>()
        .map_err(|_| {
            PyTypeError::new_err(
                "SpotFundsPositionLimitEntry.account_id must be \
                 openpit.param.AccountId",
            )
        })?
        .inner;
    let asset = parse_asset_input(&value.getattr("asset")?)?;
    let limit = value
        .getattr("limit")?
        .extract::<Option<PyRef<'_, PyQuantity>>>()
        .map_err(|_| {
            PyTypeError::new_err(
                "SpotFundsPositionLimitEntry.limit must be \
                 openpit.param.Quantity or None",
            )
        })?
        .map(|quantity| quantity.inner);
    Ok((account_id, asset, mode, limit))
}

fn parse_spot_funds_account_group_limit_mode_entity(
    value: &Bound<'_, PyAny>,
) -> PyResult<(AccountGroupId, Option<SpotFundsLimitMode>)> {
    ensure_policy_entity(value, "SpotFundsLimitModeAccountGroupEntry")?;
    let account_group_id = value
        .getattr("account_group_id")?
        .extract::<PyRef<'_, PyAccountGroupId>>()
        .map_err(|_| {
            PyTypeError::new_err(
                "SpotFundsLimitModeAccountGroupEntry.account_group_id must be \
                 openpit.param.AccountGroupId",
            )
        })?
        .inner;
    let mode = parse_optional_spot_funds_limit_mode(&value.getattr("mode")?)?;
    Ok((account_group_id, mode))
}

fn parse_spot_funds_override_entity(
    value: &Bound<'_, PyAny>,
) -> PyResult<(SpotFundsOverrideTarget, SpotFundsOverride)> {
    ensure_policy_entity(value, "SpotFundsOverrideEntry")?;
    let target_value = value.getattr("target")?;
    let target = parse_spot_funds_override_target_entity(&target_value)?;

    let override_value = value.getattr("override")?;
    ensure_policy_entity(&override_value, "SpotFundsOverride")?;
    let slippage_bps_value = override_value.getattr("slippage_bps")?;
    let slippage_bps = if slippage_bps_value.is_none() {
        None
    } else {
        Some(slippage_bps_value.extract::<u16>()?)
    };

    Ok((target, SpotFundsOverride { slippage_bps }))
}

fn parse_spot_funds_override_target_entity(
    value: &Bound<'_, PyAny>,
) -> PyResult<SpotFundsOverrideTarget> {
    let policies = value.py().import("openpit.pretrade.policies")?;
    let instrument_target = policies.getattr("SpotFundsOverrideTargetInstrument")?;
    let account_target = policies.getattr("SpotFundsOverrideTargetInstrumentAccount")?;
    let account_group_target = policies.getattr("SpotFundsOverrideTargetInstrumentAccountGroup")?;

    let instrument = || {
        value
            .getattr("instrument")?
            .extract::<PyRef<'_, PyInstrumentId>>()
            .map(|instrument| instrument.inner)
            .map_err(|_| {
                PyTypeError::new_err(
                    "spot funds override target instrument must be \
                     openpit.core.InstrumentId",
                )
            })
    };

    if value.is_instance(&instrument_target)? {
        return Ok(SpotFundsOverrideTarget::Instrument(instrument()?));
    }
    if value.is_instance(&account_target)? {
        let account_id = value
            .getattr("account_id")?
            .extract::<PyRef<'_, PyAccountId>>()
            .map_err(|_| {
                PyTypeError::new_err(
                    "SpotFundsOverrideTargetInstrumentAccount.account_id must be \
                     openpit.param.AccountId",
                )
            })?
            .inner;
        return Ok(SpotFundsOverrideTarget::InstrumentAccount(
            instrument()?,
            account_id,
        ));
    }
    if value.is_instance(&account_group_target)? {
        let account_group_id = value
            .getattr("account_group_id")?
            .extract::<PyRef<'_, PyAccountGroupId>>()
            .map_err(|_| {
                PyTypeError::new_err(
                    "SpotFundsOverrideTargetInstrumentAccountGroup.account_group_id \
                     must be openpit.param.AccountGroupId",
                )
            })?
            .inner;
        return Ok(SpotFundsOverrideTarget::InstrumentAccountGroup(
            instrument()?,
            account_group_id,
        ));
    }

    Err(PyTypeError::new_err(
        "SpotFundsOverrideEntry.target must be one of \
         openpit.pretrade.policies.SpotFundsOverrideTargetInstrument, \
         openpit.pretrade.policies.SpotFundsOverrideTargetInstrumentAccount, or \
         openpit.pretrade.policies.SpotFundsOverrideTargetInstrumentAccountGroup",
    ))
}

fn parse_spot_funds_pricing_source(value: Option<&str>) -> PyResult<SpotFundsPricingSource> {
    parse_spot_funds_pricing_source_str(value.unwrap_or("Mark"))
}

fn make_spot_funds_policy(
    storage_builder: &StorageBuilder<openpit_interop::StorageLockingPolicyFactory>,
    policy_group_id: PolicyGroupId,
    engine_sync: SyncMode,
    market_data: Option<(EngineHandle<MarketDataService<EngineLocking>>, SyncMode)>,
    global_slippage_bps: Option<u16>,
    pricing_source: Option<&str>,
    instrument_overrides: Vec<(SpotFundsOverrideTarget, SpotFundsOverride)>,
) -> PyResult<SpotFundsPolicy<EngineLocking, EngineLocking>> {
    let market_orders: Option<SpotFundsMarketData<EngineLocking>> = match market_data {
        Some((handle, md_mode)) => {
            // Mismatch guard: a multi-threaded engine requires a fully-locked
            // MD service. A no-sync MD service has no-op internal locks and is
            // unsafe under concurrent access from a Full/Account engine.
            if matches!(engine_sync, SyncMode::Full | SyncMode::Account)
                && md_mode == SyncMode::None
            {
                return Err(PyValueError::new_err(
                    "market data service is in no-sync mode but the engine is multi-threaded; \
                     call .full_sync() on the market-data builder before .build()",
                ));
            }
            if global_slippage_bps.is_none() {
                return Err(PyValueError::new_err(
                    "global_slippage_bps is required when market_data is provided",
                ));
            }
            Some(SpotFundsMarketData::<EngineLocking>::new(handle))
        }
        None => None,
    };
    // Build the settings for the slippage cascade.
    let slippage_bps = global_slippage_bps.unwrap_or(0);
    let settings = SpotFundsSettings::new(
        slippage_bps,
        parse_spot_funds_pricing_source(pricing_source)?,
        instrument_overrides,
    )
    .map_err(|e| PyValueError::new_err(e.to_string()))?;
    Ok(SpotFundsPolicy::<EngineLocking, EngineLocking>::new(
        settings,
        market_orders,
        storage_builder,
    )
    .with_policy_group_id(policy_group_id))
}

fn make_spot_funds_pnl_bounds_killswitch_policy(
    storage_builder: &StorageBuilder<openpit_interop::StorageLockingPolicyFactory>,
    policy_group_id: PolicyGroupId,
    engine_sync: SyncMode,
    market_data: Option<(EngineHandle<MarketDataService<EngineLocking>>, SyncMode)>,
    global: Vec<SpotFundsPnlBoundsBarrier>,
    account_group: Vec<SpotFundsPnlBoundsAccountGroupBarrier>,
    account: Vec<SpotFundsPnlBoundsAccountBarrier>,
) -> PyResult<SpotFundsPolicy<EngineLocking, EngineLocking>> {
    let market_orders: Option<SpotFundsMarketData<EngineLocking>> = match market_data {
        Some((handle, md_mode)) => {
            if matches!(engine_sync, SyncMode::Full | SyncMode::Account)
                && md_mode == SyncMode::None
            {
                return Err(PyValueError::new_err(
                    "market data service is in no-sync mode but the engine is multi-threaded; \
                     call .full_sync() on the market-data builder before .build()",
                ));
            }
            Some(SpotFundsMarketData::<EngineLocking>::new(handle))
        }
        None => None,
    };

    Ok(
        SpotFundsPolicy::<EngineLocking, EngineLocking>::pnl_bounds_kill_switch(
            global,
            account_group,
            account,
            market_orders,
            storage_builder,
        )
        .map_err(|e| PyValueError::new_err(e.to_string()))?
        .with_policy_group_id(policy_group_id),
    )
}

#[pyclass(
    name = "OrderOperation",
    module = "openpit.core",
    subclass,
    from_py_object
)]
#[derive(Clone)]
struct PyOrderOperation {
    underlying_asset: Option<Asset>,
    settlement_asset: Option<Asset>,
    account_id: Option<AccountId>,
    side: Option<Side>,
    trade_amount: Option<TradeAmount>,
    price: Option<Price>,
}

#[pymethods]
impl PyOrderOperation {
    #[new]
    #[pyo3(signature = (*, underlying_asset = None, settlement_asset = None, account_id = None, side = None, trade_amount = None, price = None))]
    fn new(
        underlying_asset: Option<&Bound<'_, PyAny>>,
        settlement_asset: Option<&Bound<'_, PyAny>>,
        account_id: Option<&Bound<'_, PyAny>>,
        side: Option<&Bound<'_, PyAny>>,
        trade_amount: Option<&Bound<'_, PyAny>>,
        price: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            underlying_asset: underlying_asset.map(parse_asset_input).transpose()?,
            settlement_asset: settlement_asset.map(parse_asset_input).transpose()?,
            account_id: account_id.map(parse_account_id_input).transpose()?,
            side: side.map(parse_side_input).transpose()?,
            trade_amount: trade_amount.map(parse_trade_amount_input).transpose()?,
            price: price.map(parse_price_input).transpose()?,
        })
    }

    #[getter]
    fn underlying_asset(&self) -> Option<String> {
        self.underlying_asset.clone().map(|inner| inner.to_string())
    }

    #[setter]
    fn set_underlying_asset(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.underlying_asset = value.map(parse_asset_input).transpose()?;
        Ok(())
    }

    #[getter]
    fn settlement_asset(&self) -> Option<String> {
        self.settlement_asset.clone().map(|inner| inner.to_string())
    }

    #[setter]
    fn set_settlement_asset(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.settlement_asset = value.map(parse_asset_input).transpose()?;
        Ok(())
    }

    #[getter]
    fn account_id(&self) -> Option<PyAccountId> {
        self.account_id.map(|inner| PyAccountId { inner })
    }

    #[setter]
    fn set_account_id(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.account_id = value.map(parse_account_id_input).transpose()?;
        Ok(())
    }

    #[getter]
    fn side(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        self.side
            .map(|side| {
                PyModule::import(py, "openpit.param")?
                    .getattr("Side")?
                    .call1((side_name(side),))
                    .map(|obj| obj.unbind())
            })
            .transpose()
    }

    #[setter]
    fn set_side(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.side = value.map(parse_side_input).transpose()?;
        Ok(())
    }

    #[getter]
    fn trade_amount(&self) -> Option<PyTradeAmount> {
        self.trade_amount.map(trade_amount_to_python)
    }

    #[setter]
    fn set_trade_amount(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.trade_amount = value.map(parse_trade_amount_input).transpose()?;
        Ok(())
    }

    #[getter]
    fn price(&self) -> Option<PyPrice> {
        self.price.map(|inner| PyPrice { inner })
    }

    #[setter]
    fn set_price(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.price = value.map(parse_price_input).transpose()?;
        Ok(())
    }

    fn __repr__(&self, py: Python<'_>) -> String {
        let trade_amount = self.trade_amount().map(|v| v.__repr__());
        format!(
            "OrderOperation(underlying_asset={:?}, settlement_asset={:?}, side={:?}, trade_amount={:?}, price={:?})",
            self.underlying_asset(),
            self.settlement_asset(),
            self.side(py),
            trade_amount,
            self.price().map(|v| v.inner.to_string()),
        )
    }
}

#[pyclass(
    name = "OrderPosition",
    module = "openpit.core",
    subclass,
    from_py_object
)]
#[derive(Clone)]
struct PyOrderPosition {
    position_side: Option<PositionSide>,
    reduce_only: bool,
    close_position: bool,
}

#[pymethods]
impl PyOrderPosition {
    #[new]
    #[pyo3(signature = (*, position_side = None, reduce_only = false, close_position = false))]
    fn new(
        position_side: Option<&Bound<'_, PyAny>>,
        reduce_only: bool,
        close_position: bool,
    ) -> PyResult<Self> {
        Ok(Self {
            position_side: position_side.map(parse_position_side_input).transpose()?,
            reduce_only,
            close_position,
        })
    }

    #[getter]
    fn position_side(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        self.position_side
            .map(|side| {
                PyModule::import(py, "openpit.param")?
                    .getattr("PositionSide")?
                    .call1((position_side_name(side),))
                    .map(|obj| obj.unbind())
            })
            .transpose()
    }

    #[setter]
    fn set_position_side(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.position_side = value.map(parse_position_side_input).transpose()?;
        Ok(())
    }

    #[getter]
    fn reduce_only(&self) -> bool {
        self.reduce_only
    }

    #[setter]
    fn set_reduce_only(&mut self, value: bool) {
        self.reduce_only = value;
    }

    #[getter]
    fn close_position(&self) -> bool {
        self.close_position
    }

    #[setter]
    fn set_close_position(&mut self, value: bool) {
        self.close_position = value;
    }

    fn __repr__(&self, py: Python<'_>) -> String {
        format!(
            "OrderPosition(position_side={:?}, reduce_only={:?}, close_position={:?})",
            self.position_side(py),
            self.reduce_only(),
            self.close_position(),
        )
    }
}

#[pyclass(
    name = "OrderMargin",
    module = "openpit.core",
    subclass,
    from_py_object
)]
#[derive(Clone)]
struct PyOrderMargin {
    leverage: Option<Leverage>,
    collateral_asset: Option<Asset>,
    auto_borrow: bool,
}

#[pymethods]
impl PyOrderMargin {
    #[new]
    #[pyo3(signature = (*, leverage = None, collateral_asset = None, auto_borrow = false))]
    fn new(
        leverage: Option<&Bound<'_, PyAny>>,
        collateral_asset: Option<&Bound<'_, PyAny>>,
        auto_borrow: bool,
    ) -> PyResult<Self> {
        Ok(Self {
            leverage: leverage.map(parse_leverage_input).transpose()?,
            collateral_asset: collateral_asset.map(parse_asset_input).transpose()?,
            auto_borrow,
        })
    }

    #[getter]
    fn leverage(&self) -> Option<PyLeverage> {
        self.leverage.map(|inner| PyLeverage { inner })
    }

    #[setter]
    fn set_leverage(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.leverage = value.map(parse_leverage_input).transpose()?;
        Ok(())
    }

    #[getter]
    fn collateral_asset(&self) -> Option<String> {
        self.collateral_asset.clone().map(|inner| inner.to_string())
    }

    #[setter]
    fn set_collateral_asset(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.collateral_asset = value.map(parse_asset_input).transpose()?;
        Ok(())
    }

    #[getter]
    fn auto_borrow(&self) -> bool {
        self.auto_borrow
    }

    #[setter]
    fn set_auto_borrow(&mut self, value: bool) {
        self.auto_borrow = value;
    }

    fn __repr__(&self) -> String {
        format!(
            "OrderMargin(leverage={:?}, collateral_asset={:?}, auto_borrow={:?})",
            self.leverage().map(|v| v.value()),
            self.collateral_asset(),
            self.auto_borrow(),
        )
    }
}

#[pyclass(
    name = "OrderReview",
    module = "openpit.core",
    subclass,
    from_py_object
)]
#[derive(Clone)]
struct PyOrderReview {
    confirmed: bool,
    already_held: bool,
}

#[pymethods]
impl PyOrderReview {
    #[new]
    #[pyo3(signature = (*, confirmed = false, already_held = false))]
    fn new(confirmed: bool, already_held: bool) -> Self {
        Self {
            confirmed,
            already_held,
        }
    }

    #[getter]
    fn confirmed(&self) -> bool {
        self.confirmed
    }

    #[setter]
    fn set_confirmed(&mut self, value: bool) {
        self.confirmed = value;
    }

    #[getter]
    fn already_held(&self) -> bool {
        self.already_held
    }

    #[setter]
    fn set_already_held(&mut self, value: bool) {
        self.already_held = value;
    }

    fn __repr__(&self) -> String {
        format!(
            "OrderReview(confirmed={}, already_held={})",
            if self.confirmed { "True" } else { "False" },
            if self.already_held { "True" } else { "False" }
        )
    }
}

#[pyclass(name = "Order", module = "openpit.core", subclass)]
struct PyOrder {
    operation: Option<Py<PyOrderOperation>>,
    position: Option<Py<PyOrderPosition>>,
    margin: Option<Py<PyOrderMargin>>,
    review: Option<Py<PyOrderReview>>,
}

#[pyclass(name = "Instrument", module = "openpit.core", from_py_object)]
#[derive(Clone)]
struct PyInstrument {
    inner: Instrument,
}

#[pyclass(name = "Leverage", module = "openpit.param", from_py_object)]
#[derive(Clone, Copy)]
struct PyLeverage {
    inner: Leverage,
}

#[pyclass(name = "AccountId", module = "openpit.param", from_py_object)]
#[derive(Clone, Copy)]
struct PyAccountId {
    inner: AccountId,
}

#[pyclass(name = "Quantity", module = "openpit.param", from_py_object)]
#[derive(Clone)]
struct PyQuantity {
    inner: Quantity,
}

#[pyclass(name = "Price", module = "openpit.param", from_py_object)]
#[derive(Clone)]
struct PyPrice {
    inner: Price,
}

#[pyclass(name = "Trade", module = "openpit.param", subclass, from_py_object)]
#[derive(Clone)]
struct PyTrade {
    inner: Trade,
}

#[pyclass(name = "Pnl", module = "openpit.param", from_py_object)]
#[derive(Clone)]
struct PyPnl {
    inner: Pnl,
}

#[pyclass(name = "Fee", module = "openpit.param", from_py_object)]
#[derive(Clone)]
struct PyFee {
    inner: Fee,
}

#[pyclass(name = "Volume", module = "openpit.param", from_py_object)]
#[derive(Clone)]
struct PyVolume {
    inner: Volume,
}

#[pyclass(name = "Notional", module = "openpit.param", from_py_object)]
#[derive(Clone)]
struct PyNotional {
    inner: Notional,
}

#[pyclass(name = "CashFlow", module = "openpit.param", from_py_object)]
#[derive(Clone)]
struct PyCashFlow {
    inner: CashFlow,
}

#[pyclass(name = "PositionSize", module = "openpit.param", from_py_object)]
#[derive(Clone)]
struct PyPositionSize {
    inner: PositionSize,
}

#[pyclass(
    name = "AdjustmentAmount",
    module = "openpit.param",
    subclass,
    from_py_object
)]
#[derive(Clone, Copy)]
struct PyAdjustmentAmount {
    inner: AdjustmentAmount,
}

#[pyclass(
    name = "TradeAmount",
    module = "openpit.param",
    subclass,
    from_py_object
)]
#[derive(Clone, Copy)]
struct PyTradeAmount {
    inner: TradeAmount,
}

#[pyclass(
    name = "AccountAdjustmentAmount",
    module = "openpit.core",
    subclass,
    from_py_object
)]
#[derive(Clone)]
struct PyAccountAdjustmentAmount {
    balance: Option<AdjustmentAmount>,
    held: Option<AdjustmentAmount>,
    incoming: Option<AdjustmentAmount>,
}

#[pyclass(
    name = "AccountAdjustmentBalanceOperation",
    module = "openpit.core",
    subclass,
    from_py_object
)]
#[derive(Clone)]
struct PyAccountAdjustmentBalanceOperation {
    asset: Option<Asset>,
    average_entry_price: Option<Price>,
    realized_pnl: Option<PnlState>,
    short_proceeds: Option<AccountAdjustmentShortProceeds>,
}

#[pyclass(
    name = "AccountAdjustmentShortProceeds",
    module = "openpit.core",
    subclass,
    from_py_object,
    frozen
)]
#[derive(Clone)]
struct PyAccountAdjustmentShortProceeds {
    inner: AccountAdjustmentShortProceeds,
}

#[pyclass(
    name = "AccountAdjustmentAccountPnlOperation",
    module = "openpit.core",
    subclass,
    from_py_object
)]
#[derive(Clone)]
struct PyAccountAdjustmentAccountPnlOperation {
    state: PnlState,
}

#[pyclass(
    name = "AccountAdjustmentPositionOperation",
    module = "openpit.core",
    subclass,
    from_py_object
)]
#[derive(Clone)]
struct PyAccountAdjustmentPositionOperation {
    underlying_asset: Option<Asset>,
    settlement_asset: Option<Asset>,
    collateral_asset: Option<Asset>,
    average_entry_price: Option<Price>,
    mode: Option<PositionMode>,
    leverage: Option<Leverage>,
}

#[pyclass(
    name = "AccountAdjustmentBounds",
    module = "openpit.core",
    subclass,
    from_py_object
)]
#[derive(Clone)]
struct PyAccountAdjustmentBounds {
    balance_upper: Option<PositionSize>,
    balance_lower: Option<PositionSize>,
    held_upper: Option<PositionSize>,
    held_lower: Option<PositionSize>,
    incoming_upper: Option<PositionSize>,
    incoming_lower: Option<PositionSize>,
}

enum PyAccountAdjustmentOperation {
    Balance(Py<PyAccountAdjustmentBalanceOperation>),
    Position(Py<PyAccountAdjustmentPositionOperation>),
    AccountPnl(Py<PyAccountAdjustmentAccountPnlOperation>),
}

#[pyclass(name = "AccountAdjustment", module = "openpit.core", subclass)]
struct PyAccountAdjustment {
    operation: Option<PyAccountAdjustmentOperation>,
    amount: Option<Py<PyAccountAdjustmentAmount>>,
    bounds: Option<Py<PyAccountAdjustmentBounds>>,
}

#[pymethods]
impl PyInstrument {
    #[new]
    #[pyo3(signature = (underlying_asset, settlement_asset))]
    fn new(
        underlying_asset: &Bound<'_, PyAny>,
        settlement_asset: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: Instrument::new(
                parse_asset_input(underlying_asset)?,
                parse_asset_input(settlement_asset)?,
            ),
        })
    }

    #[getter]
    fn underlying_asset(&self) -> String {
        self.inner.underlying_asset().to_string()
    }

    #[getter]
    fn settlement_asset(&self) -> String {
        self.inner.settlement_asset().to_string()
    }

    fn __repr__(&self) -> String {
        format!(
            "Instrument(underlying_asset={:?}, settlement_asset={:?})",
            self.underlying_asset(),
            self.settlement_asset()
        )
    }
}

// Capability traits and generic wrapper combinators stay internal because
// they encode compile-time guarantees that do not map to Python runtime APIs.

#[pymethods]
impl PyOrder {
    #[new]
    #[pyo3(signature = (*, operation = None, position = None, margin = None, review = None))]
    fn new(
        py: Python<'_>,
        operation: Option<&Bound<'_, PyAny>>,
        position: Option<&Bound<'_, PyAny>>,
        margin: Option<&Bound<'_, PyAny>>,
        review: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let operation = operation
            .map(|v| {
                v.extract::<PyOrderOperation>()
                    .map(|op| Py::new(py, op))
                    .map_err(|_| {
                        PyTypeError::new_err("operation must be openpit.core.OrderOperation")
                    })
                    .and_then(|r| r)
            })
            .transpose()?;
        let position = position
            .map(|v| {
                v.extract::<PyOrderPosition>()
                    .map(|pos| Py::new(py, pos))
                    .map_err(|_| {
                        PyTypeError::new_err("position must be openpit.core.OrderPosition")
                    })
                    .and_then(|r| r)
            })
            .transpose()?;
        let margin = margin
            .map(|v| {
                v.extract::<PyOrderMargin>()
                    .map(|m| Py::new(py, m))
                    .map_err(|_| PyTypeError::new_err("margin must be openpit.core.OrderMargin"))
                    .and_then(|r| r)
            })
            .transpose()?;
        let review = review.map(|v| clone_order_review(py, v)).transpose()?;
        Ok(Self {
            operation,
            position,
            margin,
            review,
        })
    }

    #[getter]
    fn operation(&self, py: Python<'_>) -> Option<Py<PyOrderOperation>> {
        self.operation.as_ref().map(|v| v.clone_ref(py))
    }

    #[setter]
    fn set_operation(&mut self, py: Python<'_>, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.operation = value
            .map(|v| {
                v.extract::<PyOrderOperation>()
                    .map(|op| Py::new(py, op))
                    .map_err(|_| {
                        PyTypeError::new_err("operation must be openpit.core.OrderOperation")
                    })
                    .and_then(|r| r)
            })
            .transpose()?;
        Ok(())
    }

    #[getter]
    fn position(&self, py: Python<'_>) -> Option<Py<PyOrderPosition>> {
        self.position.as_ref().map(|v| v.clone_ref(py))
    }

    #[setter]
    fn set_position(&mut self, py: Python<'_>, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.position = value
            .map(|v| {
                v.extract::<PyOrderPosition>()
                    .map(|pos| Py::new(py, pos))
                    .map_err(|_| {
                        PyTypeError::new_err("position must be openpit.core.OrderPosition")
                    })
                    .and_then(|r| r)
            })
            .transpose()?;
        Ok(())
    }

    #[getter]
    fn margin(&self, py: Python<'_>) -> Option<Py<PyOrderMargin>> {
        self.margin.as_ref().map(|v| v.clone_ref(py))
    }

    #[setter]
    fn set_margin(&mut self, py: Python<'_>, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.margin = value
            .map(|v| {
                v.extract::<PyOrderMargin>()
                    .map(|m| Py::new(py, m))
                    .map_err(|_| PyTypeError::new_err("margin must be openpit.core.OrderMargin"))
                    .and_then(|r| r)
            })
            .transpose()?;
        Ok(())
    }

    #[getter]
    fn review(&self, py: Python<'_>) -> Option<Py<PyOrderReview>> {
        self.review.as_ref().map(|v| v.clone_ref(py))
    }

    #[setter]
    fn set_review(&mut self, py: Python<'_>, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.review = value.map(|v| clone_order_review(py, v)).transpose()?;
        Ok(())
    }

    fn __repr__(&self, py: Python<'_>) -> String {
        let operation = self
            .operation
            .as_ref()
            .map(|v| v.bind(py).borrow().__repr__(py));
        let position = self
            .position
            .as_ref()
            .map(|v| v.bind(py).borrow().__repr__(py));
        let margin = self.margin.as_ref().map(|v| v.bind(py).borrow().__repr__());
        let review = self.review.as_ref().map(|v| v.bind(py).borrow().__repr__());
        format!(
            "Order(operation={:?}, position={:?}, margin={:?}, review={:?})",
            operation, position, margin, review,
        )
    }
}

fn clone_order_review(py: Python<'_>, value: &Bound<'_, PyAny>) -> PyResult<Py<PyOrderReview>> {
    let review = value
        .extract::<PyOrderReview>()
        .map_err(|_| PyTypeError::new_err("review must be openpit.core.OrderReview"))?;
    Py::new(py, review)
}

#[pymethods]
impl PyLeverage {
    #[new]
    fn new(multiplier: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: parse_leverage_input(multiplier)?,
        })
    }

    #[staticmethod]
    fn from_int(multiplier: i64) -> PyResult<Self> {
        let multiplier = u16::try_from(multiplier)
            .map_err(|_| PyValueError::new_err("invalid leverage value"))?;
        Ok(Self {
            inner: Leverage::from_u16(multiplier)
                .map_err(|error| PyValueError::new_err(error.to_string()))?,
        })
    }

    #[staticmethod]
    fn from_float(multiplier: f64) -> PyResult<Self> {
        Ok(Self {
            inner: Leverage::from_f64(multiplier)
                .map_err(|error| PyValueError::new_err(error.to_string()))?,
        })
    }

    #[getter]
    fn value(&self) -> f32 {
        self.inner.value()
    }

    #[pyo3(signature = (notional))]
    fn calculate_margin_required(&self, notional: &Bound<'_, PyAny>) -> PyResult<PyNotional> {
        let notional = parse_notional_input(notional)?;
        Ok(PyNotional {
            inner: self
                .inner
                .calculate_margin_required(notional)
                .map_err(|error| create_param_error(error.to_string()))?,
        })
    }

    fn __repr__(&self) -> String {
        format!("Leverage(value={:?})", self.value())
    }
}

#[pymethods]
impl PyAccountId {
    /// Constructs an account identifier.
    ///
    /// No hashing. No collision risk.
    ///
    /// Raises ``OverflowError`` for negative values.
    #[staticmethod]
    fn from_int(value: &Bound<'_, PyAny>) -> PyResult<Self> {
        let raw = value.extract::<u64>().map_err(|_| {
            pyo3::exceptions::PyOverflowError::new_err(
                "account id must be a non-negative integer in range 0..=18446744073709551615",
            )
        })?;
        Ok(Self {
            inner: AccountId::from_u64(raw),
        })
    }

    /// Constructs an account identifier by hashing a string with FNV-1a 64-bit.
    ///
    /// Collisions are theoretically possible. For n distinct account strings
    /// the probability of at least one collision is approximately n^2 / 2^65.
    /// If collision risk is unacceptable, use ``from_int`` with a
    /// collision-free integer mapping instead. See
    /// <http://www.isthe.com/chongo/tech/comp/fnv/> for the algorithm
    /// specification.
    #[staticmethod]
    fn from_string(value: &str) -> PyResult<Self> {
        Ok(Self {
            inner: AccountId::from_str(value)
                .map_err(|error| PyValueError::new_err(error.to_string()))?,
        })
    }

    #[getter]
    fn value(&self) -> u64 {
        self.inner.as_u64()
    }

    fn __repr__(&self) -> String {
        // identifier(approved): repr is the identifier rendering surface
        format!("AccountId(value={:?})", self.value())
    }

    fn __richcmp__(&self, other: &Bound<'_, PyAny>, op: CompareOp) -> PyResult<Py<PyAny>> {
        let py = other.py();
        if let Ok(other) = other.extract::<PyRef<'_, Self>>() {
            let result = match op {
                CompareOp::Eq => self.inner == other.inner,
                CompareOp::Ne => self.inner != other.inner,
                _ => return Ok(py.NotImplemented().into()),
            };
            return Ok(pyo3::types::PyBool::new(py, result)
                .as_any()
                .clone()
                .unbind());
        }
        Ok(py.NotImplemented().into())
    }

    fn __hash__(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.inner.as_u64().hash(&mut hasher);
        hasher.finish()
    }
}

#[pyclass(name = "AccountGroupId", module = "openpit.param", from_py_object)]
#[derive(Clone, Copy)]
struct PyAccountGroupId {
    inner: AccountGroupId,
}

#[pymethods]
impl PyAccountGroupId {
    /// The account group an account belongs to until assigned to another.
    ///
    /// Mirrors the module-level ``openpit.param.DEFAULT_ACCOUNT_GROUP``. No
    /// constructor produces this value: ``from_int(0)`` raises and
    /// ``from_string`` never hashes to it.
    #[classattr]
    #[allow(non_snake_case)]
    fn DEFAULT() -> Self {
        Self {
            inner: AccountGroupId::DEFAULT,
        }
    }

    /// Constructs an account-group identifier from an integer.
    ///
    /// No hashing, no collision risk.
    ///
    /// Raises ``ValueError`` when ``value`` equals the reserved
    /// ``DEFAULT_ACCOUNT_GROUP`` (``0``); that group cannot be named by a
    /// constructor. Raises ``OverflowError`` for values outside
    /// ``1..=4294967295``.
    #[staticmethod]
    fn from_int(value: &Bound<'_, PyAny>) -> PyResult<Self> {
        let raw = value.extract::<u32>().map_err(|_| {
            pyo3::exceptions::PyOverflowError::new_err(
                "account_group_id must be an integer in range 1..=4294967295",
            )
        })?;
        Ok(Self {
            inner: AccountGroupId::from_u32(raw).map_err(convert_account_group_id_error)?,
        })
    }

    /// Constructs an account-group identifier by hashing a string with FNV-1a
    /// 32-bit.
    ///
    /// Hash collisions are possible. For n distinct group strings the
    /// probability of at least one collision is approximately n^2 / (2 * 2^32).
    /// If collision risk is unacceptable, use ``from_int`` with a
    /// collision-free integer mapping instead. See
    /// <http://www.isthe.com/chongo/tech/comp/fnv/> for the algorithm
    /// specification.
    #[staticmethod]
    fn from_string(value: &str) -> PyResult<Self> {
        Ok(Self {
            inner: AccountGroupId::from_str(value)
                .map_err(|error| PyValueError::new_err(error.to_string()))?,
        })
    }

    #[getter]
    fn value(&self) -> u32 {
        self.inner.as_u32()
    }

    fn __repr__(&self) -> String {
        // identifier(approved): repr is the identifier rendering surface
        format!("AccountGroupId(value={:?})", self.value())
    }

    fn __richcmp__(&self, other: &Bound<'_, PyAny>, op: CompareOp) -> PyResult<Py<PyAny>> {
        let py = other.py();
        if let Ok(other) = other.extract::<PyRef<'_, Self>>() {
            let result = match op {
                CompareOp::Eq => self.inner == other.inner,
                CompareOp::Ne => self.inner != other.inner,
                _ => return Ok(py.NotImplemented().into()),
            };
            return Ok(pyo3::types::PyBool::new(py, result)
                .as_any()
                .clone()
                .unbind());
        }
        Ok(py.NotImplemented().into())
    }

    fn __hash__(&self) -> u32 {
        self.inner.as_u32()
    }
}

fn parse_account_group_id_input(value: &Bound<'_, PyAny>) -> PyResult<AccountGroupId> {
    if let Ok(group) = value.extract::<PyRef<'_, PyAccountGroupId>>() {
        return Ok(group.inner);
    }
    let raw = value.extract::<u32>().map_err(|_| {
        PyValueError::new_err(
            "account_group_id must be an AccountGroupId or integer in range 1..=4294967295",
        )
    })?;
    AccountGroupId::from_u32(raw).map_err(convert_account_group_id_error)
}

fn parse_account_group_id_input_allow_default(
    value: &Bound<'_, PyAny>,
) -> PyResult<AccountGroupId> {
    if let Ok(group) = value.extract::<PyRef<'_, PyAccountGroupId>>() {
        return Ok(group.inner);
    }
    let raw = value.extract::<u32>().map_err(|_| {
        PyValueError::new_err(
            "account_group_id must be an AccountGroupId or integer in range 0..=4294967295",
        )
    })?;
    if raw == DEFAULT_ACCOUNT_GROUP.as_u32() {
        Ok(DEFAULT_ACCOUNT_GROUP)
    } else {
        AccountGroupId::from_u32(raw).map_err(convert_account_group_id_error)
    }
}

macro_rules! impl_decimal_pymethods {
    ($py_type:ident, $domain:ty, $parse_input:ident, $py_name:literal, signed, { $($extra:tt)* }) => {
        #[pymethods]
        impl $py_type {
            #[new]
            fn new(value: &Bound<'_, PyAny>) -> PyResult<Self> {
                Ok(Self {
                    inner: $parse_input(value)?,
                })
            }

            #[classattr]
            const ZERO: Self = Self {
                inner: <$domain>::ZERO,
            };

            #[staticmethod]
            fn from_decimal(value: &Bound<'_, PyAny>) -> PyResult<Self> {
                let decimal = parse_python_decimal(value, $py_name)?;
                Ok(Self {
                    inner: <$domain>::from_str(decimal.to_string().as_str())
                        .map_err(|error| create_param_error(error.to_string()))?,
                })
            }

            #[staticmethod]
            fn from_string(value: &str) -> PyResult<Self> {
                Ok(Self {
                    inner: <$domain>::from_str(value)
                        .map_err(|error| create_param_error(error.to_string()))?,
                })
            }

            #[staticmethod]
            fn from_int(value: &Bound<'_, PyAny>) -> PyResult<Self> {
                let value = extract_python_integer(value, $py_name)?;
                Ok(Self {
                    inner: <$domain>::from_str(value.to_string().as_str())
                        .map_err(|error| create_param_error(error.to_string()))?,
                })
            }

            #[staticmethod]
            /// WARNING:
            /// float values are inherently imprecise.
            /// Use decimal/string inputs for external monetary data.
            fn from_float(value: f64) -> PyResult<Self> {
                Ok(Self {
                    inner: <$domain>::from_f64(value)
                        .map_err(|error| create_param_error(error.to_string()))?,
                })
            }

            #[staticmethod]
            fn from_string_rounded(value: &str, scale: u32, strategy: &str) -> PyResult<Self> {
                Ok(Self {
                    inner: <$domain>::from_str_rounded(
                        value,
                        scale,
                        parse_rounding_strategy(strategy)?,
                    )
                    .map_err(|error| create_param_error(error.to_string()))?,
                })
            }

            #[staticmethod]
            fn from_float_rounded(value: f64, scale: u32, strategy: &str) -> PyResult<Self> {
                Ok(Self {
                    inner: <$domain>::from_f64_rounded(
                        value,
                        scale,
                        parse_rounding_strategy(strategy)?,
                    )
                    .map_err(|error| create_param_error(error.to_string()))?,
                })
            }

            #[staticmethod]
            fn from_decimal_rounded(
                value: &Bound<'_, PyAny>,
                scale: u32,
                strategy: &str,
            ) -> PyResult<Self> {
                let decimal = parse_python_decimal(value, $py_name)?;
                Ok(Self {
                    inner: <$domain>::from_decimal_rounded(
                        decimal,
                        scale,
                        parse_rounding_strategy(strategy)?,
                    )
                    .map_err(|error| create_param_error(error.to_string()))?,
                })
            }

            #[getter]
            fn decimal(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
                rust_decimal_to_python_decimal(py, self.inner.to_decimal())
            }

            fn to_json_value(&self) -> String {
                self.inner.to_string()
            }

            fn __repr__(&self) -> String {
                format!("{}(Decimal('{}'))", $py_name, self.inner)
            }

            fn __str__(&self) -> String {
                self.inner.to_string()
            }

            fn __richcmp__(&self, other: &Bound<'_, PyAny>, op: CompareOp) -> PyResult<Py<PyAny>> {
                let py = other.py();
                if let Ok(other) = other.extract::<PyRef<'_, $py_type>>() {
                    let result = match op {
                        CompareOp::Lt => self.inner < other.inner,
                        CompareOp::Le => self.inner <= other.inner,
                        CompareOp::Eq => self.inner == other.inner,
                        CompareOp::Ne => self.inner != other.inner,
                        CompareOp::Gt => self.inner > other.inner,
                        CompareOp::Ge => self.inner >= other.inner,
                    };
                    return Ok(pyo3::types::PyBool::new(py, result).as_any().clone().unbind());
                }
                Ok(py.NotImplemented().into())
            }

            fn __hash__(&self) -> u64 {
                let mut hasher = DefaultHasher::new();
                self.inner.to_decimal().hash(&mut hasher);
                hasher.finish()
            }

            fn __bool__(&self) -> bool {
                !self.inner.is_zero()
            }

            /// WARNING:
            /// float values are inherently imprecise.
            /// Use decimal/string inputs for external monetary data.
            fn __float__(&self) -> PyResult<f64> {
                self.inner.to_decimal().to_f64().ok_or_else(|| {
                    PyValueError::new_err(format!("{} cannot be represented as float", $py_name))
                })
            }

            fn __add__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
                let py = other.py();
                if let Ok(other) = other.extract::<PyRef<'_, $py_type>>() {
                    let result = self
                        .inner
                        .checked_add(other.inner)
                        .map_err(|error| create_param_error(error.to_string()))?;
                    return Ok(Py::new(py, Self { inner: result })?.into_any());
                }
                Ok(py.NotImplemented().into())
            }

            fn __radd__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
                self.__add__(other)
            }

            fn __sub__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
                let py = other.py();
                if let Ok(other) = other.extract::<PyRef<'_, $py_type>>() {
                    let result = self
                        .inner
                        .checked_sub(other.inner)
                        .map_err(|error| create_param_error(error.to_string()))?;
                    return Ok(Py::new(py, Self { inner: result })?.into_any());
                }
                Ok(py.NotImplemented().into())
            }

            fn __rsub__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
                let py = other.py();
                if let Ok(other) = other.extract::<PyRef<'_, $py_type>>() {
                    let result = other
                        .inner
                        .checked_sub(self.inner)
                        .map_err(|error| create_param_error(error.to_string()))?;
                    return Ok(Py::new(py, Self { inner: result })?.into_any());
                }
                Ok(py.NotImplemented().into())
            }

            fn __mul__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
                let py = other.py();
                if let Some(scalar) = extract_scalar_operand(other)? {
                    let result = match scalar {
                        ScalarOperand::I64(v) => self
                            .inner
                            .checked_mul_i64(v)
                            .map_err(|error| create_param_error(error.to_string()))?,
                        ScalarOperand::U64(v) => self
                            .inner
                            .checked_mul_u64(v)
                            .map_err(|error| create_param_error(error.to_string()))?,
                        ScalarOperand::F64(v) => self
                            .inner
                            .checked_mul_f64(v)
                            .map_err(|error| create_param_error(error.to_string()))?,
                    };
                    return Ok(Py::new(py, Self { inner: result })?.into_any());
                }
                Ok(py.NotImplemented().into())
            }

            fn __rmul__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
                self.__mul__(other)
            }

            fn __truediv__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
                let py = other.py();
                if let Some(divisor) = extract_scalar_operand(other)? {
                    let result = match divisor {
                        ScalarOperand::I64(v) => self
                            .inner
                            .checked_div_i64(v)
                            .map_err(|error| create_param_error(error.to_string()))?,
                        ScalarOperand::U64(v) => self
                            .inner
                            .checked_div_u64(v)
                            .map_err(|error| create_param_error(error.to_string()))?,
                        ScalarOperand::F64(v) => self
                            .inner
                            .checked_div_f64(v)
                            .map_err(|error| create_param_error(error.to_string()))?,
                    };
                    return Ok(Py::new(py, Self { inner: result })?.into_any());
                }
                Ok(py.NotImplemented().into())
            }

            fn __mod__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
                let py = other.py();
                if let Some(divisor) = extract_scalar_operand(other)? {
                    let result = match divisor {
                        ScalarOperand::I64(v) => self
                            .inner
                            .checked_rem_i64(v)
                            .map_err(|error| create_param_error(error.to_string()))?,
                        ScalarOperand::U64(v) => self
                            .inner
                            .checked_rem_u64(v)
                            .map_err(|error| create_param_error(error.to_string()))?,
                        ScalarOperand::F64(v) => self
                            .inner
                            .checked_rem_f64(v)
                            .map_err(|error| create_param_error(error.to_string()))?,
                    };
                    return Ok(Py::new(py, Self { inner: result })?.into_any());
                }
                Ok(py.NotImplemented().into())
            }

            fn __neg__(&self) -> PyResult<Self> {
                Ok(Self {
                    inner: self
                        .inner
                        .checked_neg()
                        .map_err(|error| create_param_error(error.to_string()))?,
                })
            }

            $($extra)*
        }
    };
    ($py_type:ident, $domain:ty, $parse_input:ident, $py_name:literal, unsigned, { $($extra:tt)* }) => {
        #[pymethods]
        impl $py_type {
            #[new]
            fn new(value: &Bound<'_, PyAny>) -> PyResult<Self> {
                Ok(Self {
                    inner: $parse_input(value)?,
                })
            }

            #[classattr]
            const ZERO: Self = Self {
                inner: <$domain>::ZERO,
            };

            #[staticmethod]
            fn from_decimal(value: &Bound<'_, PyAny>) -> PyResult<Self> {
                let decimal = parse_python_decimal(value, $py_name)?;
                Ok(Self {
                    inner: <$domain>::from_str(decimal.to_string().as_str())
                        .map_err(|error| create_param_error(error.to_string()))?,
                })
            }

            #[staticmethod]
            fn from_string(value: &str) -> PyResult<Self> {
                Ok(Self {
                    inner: <$domain>::from_str(value)
                        .map_err(|error| create_param_error(error.to_string()))?,
                })
            }

            #[staticmethod]
            fn from_int(value: &Bound<'_, PyAny>) -> PyResult<Self> {
                let value = extract_python_integer(value, $py_name)?;
                Ok(Self {
                    inner: <$domain>::from_str(value.to_string().as_str())
                        .map_err(|error| create_param_error(error.to_string()))?,
                })
            }

            #[staticmethod]
            /// WARNING:
            /// float values are inherently imprecise.
            /// Use decimal/string inputs for external monetary data.
            fn from_float(value: f64) -> PyResult<Self> {
                Ok(Self {
                    inner: <$domain>::from_f64(value)
                        .map_err(|error| create_param_error(error.to_string()))?,
                })
            }

            #[staticmethod]
            fn from_string_rounded(value: &str, scale: u32, strategy: &str) -> PyResult<Self> {
                Ok(Self {
                    inner: <$domain>::from_str_rounded(
                        value,
                        scale,
                        parse_rounding_strategy(strategy)?,
                    )
                    .map_err(|error| create_param_error(error.to_string()))?,
                })
            }

            #[staticmethod]
            fn from_float_rounded(value: f64, scale: u32, strategy: &str) -> PyResult<Self> {
                Ok(Self {
                    inner: <$domain>::from_f64_rounded(
                        value,
                        scale,
                        parse_rounding_strategy(strategy)?,
                    )
                    .map_err(|error| create_param_error(error.to_string()))?,
                })
            }

            #[staticmethod]
            fn from_decimal_rounded(
                value: &Bound<'_, PyAny>,
                scale: u32,
                strategy: &str,
            ) -> PyResult<Self> {
                let decimal = parse_python_decimal(value, $py_name)?;
                Ok(Self {
                    inner: <$domain>::from_decimal_rounded(
                        decimal,
                        scale,
                        parse_rounding_strategy(strategy)?,
                    )
                    .map_err(|error| create_param_error(error.to_string()))?,
                })
            }

            #[getter]
            fn decimal(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
                rust_decimal_to_python_decimal(py, self.inner.to_decimal())
            }

            fn to_json_value(&self) -> String {
                self.inner.to_string()
            }

            fn __repr__(&self) -> String {
                format!("{}(Decimal('{}'))", $py_name, self.inner)
            }

            fn __str__(&self) -> String {
                self.inner.to_string()
            }

            fn __richcmp__(&self, other: &Bound<'_, PyAny>, op: CompareOp) -> PyResult<Py<PyAny>> {
                let py = other.py();
                if let Ok(other) = other.extract::<PyRef<'_, $py_type>>() {
                    let result = match op {
                        CompareOp::Lt => self.inner < other.inner,
                        CompareOp::Le => self.inner <= other.inner,
                        CompareOp::Eq => self.inner == other.inner,
                        CompareOp::Ne => self.inner != other.inner,
                        CompareOp::Gt => self.inner > other.inner,
                        CompareOp::Ge => self.inner >= other.inner,
                    };
                    return Ok(pyo3::types::PyBool::new(py, result).as_any().clone().unbind());
                }
                Ok(py.NotImplemented().into())
            }

            fn __hash__(&self) -> u64 {
                let mut hasher = DefaultHasher::new();
                self.inner.to_decimal().hash(&mut hasher);
                hasher.finish()
            }

            fn __bool__(&self) -> bool {
                !self.inner.is_zero()
            }

            /// WARNING:
            /// float values are inherently imprecise.
            /// Use decimal/string inputs for external monetary data.
            fn __float__(&self) -> PyResult<f64> {
                self.inner.to_decimal().to_f64().ok_or_else(|| {
                    PyValueError::new_err(format!("{} cannot be represented as float", $py_name))
                })
            }

            fn __add__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
                let py = other.py();
                if let Ok(other) = other.extract::<PyRef<'_, $py_type>>() {
                    let result = self
                        .inner
                        .checked_add(other.inner)
                        .map_err(|error| create_param_error(error.to_string()))?;
                    return Ok(Py::new(py, Self { inner: result })?.into_any());
                }
                Ok(py.NotImplemented().into())
            }

            fn __radd__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
                self.__add__(other)
            }

            fn __sub__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
                let py = other.py();
                if let Ok(other) = other.extract::<PyRef<'_, $py_type>>() {
                    let result = self
                        .inner
                        .checked_sub(other.inner)
                        .map_err(|error| create_param_error(error.to_string()))?;
                    return Ok(Py::new(py, Self { inner: result })?.into_any());
                }
                Ok(py.NotImplemented().into())
            }

            fn __rsub__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
                let py = other.py();
                if let Ok(other) = other.extract::<PyRef<'_, $py_type>>() {
                    let result = other
                        .inner
                        .checked_sub(self.inner)
                        .map_err(|error| create_param_error(error.to_string()))?;
                    return Ok(Py::new(py, Self { inner: result })?.into_any());
                }
                Ok(py.NotImplemented().into())
            }

            fn __mul__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
                let py = other.py();
                if let Some(scalar) = extract_scalar_operand(other)? {
                    let result = match scalar {
                        ScalarOperand::I64(v) => self
                            .inner
                            .checked_mul_i64(v)
                            .map_err(|error| create_param_error(error.to_string()))?,
                        ScalarOperand::U64(v) => self
                            .inner
                            .checked_mul_u64(v)
                            .map_err(|error| create_param_error(error.to_string()))?,
                        ScalarOperand::F64(v) => self
                            .inner
                            .checked_mul_f64(v)
                            .map_err(|error| create_param_error(error.to_string()))?,
                    };
                    return Ok(Py::new(py, Self { inner: result })?.into_any());
                }
                Ok(py.NotImplemented().into())
            }

            fn __rmul__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
                self.__mul__(other)
            }

            fn __truediv__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
                let py = other.py();
                if let Some(divisor) = extract_scalar_operand(other)? {
                    let result = match divisor {
                        ScalarOperand::I64(v) => self
                            .inner
                            .checked_div_i64(v)
                            .map_err(|error| create_param_error(error.to_string()))?,
                        ScalarOperand::U64(v) => self
                            .inner
                            .checked_div_u64(v)
                            .map_err(|error| create_param_error(error.to_string()))?,
                        ScalarOperand::F64(v) => self
                            .inner
                            .checked_div_f64(v)
                            .map_err(|error| create_param_error(error.to_string()))?,
                    };
                    return Ok(Py::new(py, Self { inner: result })?.into_any());
                }
                Ok(py.NotImplemented().into())
            }

            fn __mod__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
                let py = other.py();
                if let Some(divisor) = extract_scalar_operand(other)? {
                    let result = match divisor {
                        ScalarOperand::I64(v) => self
                            .inner
                            .checked_rem_i64(v)
                            .map_err(|error| create_param_error(error.to_string()))?,
                        ScalarOperand::U64(v) => self
                            .inner
                            .checked_rem_u64(v)
                            .map_err(|error| create_param_error(error.to_string()))?,
                        ScalarOperand::F64(v) => self
                            .inner
                            .checked_rem_f64(v)
                            .map_err(|error| create_param_error(error.to_string()))?,
                    };
                    return Ok(Py::new(py, Self { inner: result })?.into_any());
                }
                Ok(py.NotImplemented().into())
            }

            $($extra)*
        }
    };
}

impl_decimal_pymethods!(
    PyQuantity,
    Quantity,
    parse_quantity_input,
    "Quantity",
    unsigned,
    {
        fn calculate_volume(&self, price: &PyPrice) -> PyResult<PyVolume> {
            Ok(PyVolume {
                inner: self
                    .inner
                    .calculate_volume(price.inner)
                    .map_err(|error| create_param_error(error.to_string()))?,
            })
        }

        fn to_position_size(&self) -> PyPositionSize {
            PyPositionSize {
                inner: self.inner.to_position_size(),
            }
        }
    }
);
impl_decimal_pymethods!(PyPrice, Price, parse_price_input, "Price", signed, {
    fn calculate_volume(&self, quantity: &PyQuantity) -> PyResult<PyVolume> {
        Ok(PyVolume {
            inner: self
                .inner
                .calculate_volume(quantity.inner)
                .map_err(|error| create_param_error(error.to_string()))?,
        })
    }

    fn calculate_position_size(&self, quantity: &PyQuantity) -> PyResult<PyPositionSize> {
        Ok(PyPositionSize {
            inner: self
                .inner
                .calculate_position_size(quantity.inner)
                .map_err(|error| create_param_error(error.to_string()))?,
        })
    }
});
impl_decimal_pymethods!(PyPnl, Pnl, parse_pnl_input, "Pnl", signed, {
    #[staticmethod]
    fn from_fee(fee: &PyFee) -> Self {
        Self {
            inner: Pnl::from_fee(fee.inner),
        }
    }

    fn to_cash_flow(&self) -> PyCashFlow {
        PyCashFlow {
            inner: self.inner.to_cash_flow(),
        }
    }

    fn to_position_size(&self) -> PyPositionSize {
        PyPositionSize {
            inner: self.inner.to_position_size(),
        }
    }
});
impl_decimal_pymethods!(PyFee, Fee, parse_fee_input, "Fee", signed, {
    fn to_pnl(&self) -> PyPnl {
        PyPnl {
            inner: self.inner.to_pnl(),
        }
    }

    fn to_position_size(&self) -> PyPositionSize {
        PyPositionSize {
            inner: self.inner.to_position_size(),
        }
    }

    fn to_cash_flow(&self) -> PyCashFlow {
        PyCashFlow {
            inner: self.inner.to_cash_flow(),
        }
    }
});
impl_decimal_pymethods!(PyVolume, Volume, parse_volume_input, "Volume", unsigned, {
    fn to_cash_flow_inflow(&self) -> PyCashFlow {
        PyCashFlow {
            inner: self.inner.to_cash_flow_inflow(),
        }
    }

    fn to_cash_flow_outflow(&self) -> PyCashFlow {
        PyCashFlow {
            inner: self.inner.to_cash_flow_outflow(),
        }
    }

    /// Calculate quantity from this volume and an explicit price.
    ///
    /// Returns zero when ``price`` is zero. Otherwise returns
    /// ``volume / abs(price)``; negative prices therefore produce the same
    /// quantity magnitude as their positive counterparts.
    fn calculate_quantity(&self, price: &PyPrice) -> PyResult<PyQuantity> {
        Ok(PyQuantity {
            inner: self
                .inner
                .calculate_quantity(price.inner)
                .map_err(|error| create_param_error(error.to_string()))?,
        })
    }

    fn to_position_size(&self) -> PyPositionSize {
        PyPositionSize {
            inner: self.inner.to_position_size(),
        }
    }
});
impl_decimal_pymethods!(
    PyNotional,
    Notional,
    parse_notional_input,
    "Notional",
    unsigned,
    {
        #[staticmethod]
        fn from_volume(volume: &PyVolume) -> Self {
            Self {
                inner: Notional::from_volume(volume.inner),
            }
        }

        #[staticmethod]
        fn from_price_quantity(price: &PyPrice, quantity: &PyQuantity) -> PyResult<Self> {
            Ok(Self {
                inner: Notional::from_price_quantity(price.inner, quantity.inner)
                    .map_err(|error| create_param_error(error.to_string()))?,
            })
        }

        fn to_volume(&self) -> PyVolume {
            PyVolume {
                inner: self.inner.to_volume(),
            }
        }

        fn calculate_margin_required(&self, leverage: &Bound<'_, PyAny>) -> PyResult<PyNotional> {
            let lev = parse_leverage_input(leverage)?;
            Ok(PyNotional {
                inner: self
                    .inner
                    .calculate_margin_required(lev)
                    .map_err(|error| create_param_error(error.to_string()))?,
            })
        }
    }
);
impl_decimal_pymethods!(
    PyCashFlow,
    CashFlow,
    parse_cash_flow_input,
    "CashFlow",
    signed,
    {
        #[staticmethod]
        fn from_pnl(pnl: &PyPnl) -> Self {
            Self {
                inner: CashFlow::from_pnl(pnl.inner),
            }
        }

        #[staticmethod]
        fn from_fee(fee: &PyFee) -> Self {
            Self {
                inner: CashFlow::from_fee(fee.inner),
            }
        }

        #[staticmethod]
        fn from_volume_inflow(volume: &PyVolume) -> Self {
            Self {
                inner: CashFlow::from_volume_inflow(volume.inner),
            }
        }

        #[staticmethod]
        fn from_volume_outflow(volume: &PyVolume) -> Self {
            Self {
                inner: CashFlow::from_volume_outflow(volume.inner),
            }
        }
    }
);
impl_decimal_pymethods!(
    PyPositionSize,
    PositionSize,
    parse_position_size_input,
    "PositionSize",
    signed,
    {
        #[staticmethod]
        fn from_quantity_and_side(quantity: &PyQuantity, side: &str) -> PyResult<Self> {
            Ok(Self {
                inner: PositionSize::from_quantity_and_side(quantity.inner, parse_side(side)?),
            })
        }

        #[staticmethod]
        fn from_pnl(pnl: &PyPnl) -> Self {
            Self {
                inner: PositionSize::from_pnl(pnl.inner),
            }
        }

        #[staticmethod]
        fn from_fee(fee: &PyFee) -> Self {
            Self {
                inner: PositionSize::from_fee(fee.inner),
            }
        }

        fn to_open_quantity(&self) -> (PyQuantity, String) {
            let (quantity, side) = self.inner.to_open_quantity();
            (PyQuantity { inner: quantity }, side_name(side).to_owned())
        }

        fn to_close_quantity(&self) -> (PyQuantity, Option<String>) {
            let (quantity, side) = self.inner.to_close_quantity();
            (
                PyQuantity { inner: quantity },
                side.map(|value| side_name(value).to_owned()),
            )
        }

        fn checked_add_quantity(&self, qty: &PyQuantity, side: &str) -> PyResult<Self> {
            Ok(Self {
                inner: self
                    .inner
                    .checked_add_quantity(qty.inner, parse_side(side)?)
                    .map_err(|error| create_param_error(error.to_string()))?,
            })
        }
    }
);

#[pymethods]
impl PyTrade {
    #[new]
    #[pyo3(signature = (*, price, quantity))]
    fn new(price: &Bound<'_, PyAny>, quantity: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: Trade {
                price: parse_price_input(price)?,
                quantity: parse_quantity_input(quantity)?,
            },
        })
    }

    #[getter]
    fn price(&self) -> PyPrice {
        PyPrice {
            inner: self.inner.price,
        }
    }

    #[getter]
    fn quantity(&self) -> PyQuantity {
        PyQuantity {
            inner: self.inner.quantity,
        }
    }

    fn __repr__(&self) -> String {
        format!(
            "Trade(price={:?}, quantity={:?})",
            self.inner.price.to_string(),
            self.inner.quantity.to_string()
        )
    }
}

#[pymethods]
impl PyAdjustmentAmount {
    /// Copy / subclass constructor - accepts another AdjustmentAmount instance.
    #[new]
    fn new(other: PyRef<'_, PyAdjustmentAmount>) -> Self {
        Self { inner: other.inner }
    }

    /// Create a delta-type adjustment amount.
    #[staticmethod]
    fn delta(value: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: AdjustmentAmount::Delta(parse_position_size_input(value)?),
        })
    }

    /// Create an absolute-type adjustment amount.
    #[staticmethod]
    fn absolute(value: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: AdjustmentAmount::Absolute(parse_position_size_input(value)?),
        })
    }

    #[getter]
    fn is_delta(&self) -> bool {
        matches!(self.inner, AdjustmentAmount::Delta(_))
    }

    #[getter]
    fn is_absolute(&self) -> bool {
        matches!(self.inner, AdjustmentAmount::Absolute(_))
    }

    #[getter]
    fn as_delta(&self) -> Option<PyPositionSize> {
        match self.inner {
            AdjustmentAmount::Delta(size) => Some(PyPositionSize { inner: size }),
            _ => None,
        }
    }

    #[getter]
    fn as_absolute(&self) -> Option<PyPositionSize> {
        match self.inner {
            AdjustmentAmount::Absolute(size) => Some(PyPositionSize { inner: size }),
            _ => None,
        }
    }

    fn __repr__(&self) -> String {
        match self.inner {
            AdjustmentAmount::Delta(size) => format!("AdjustmentAmount.delta(value={size:?})"),
            AdjustmentAmount::Absolute(size) => {
                format!("AdjustmentAmount.absolute(value={size:?})")
            }
            _ => "AdjustmentAmount(<unsupported>)".to_string(),
        }
    }
}

#[pymethods]
impl PyTradeAmount {
    /// Copy / subclass constructor - accepts another TradeAmount instance.
    #[new]
    fn new(other: PyRef<'_, PyTradeAmount>) -> Self {
        Self { inner: other.inner }
    }

    /// Create a quantity-based trade amount.
    #[staticmethod]
    fn quantity(value: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: TradeAmount::Quantity(parse_quantity_input(value)?),
        })
    }

    /// Create a volume-based trade amount.
    #[staticmethod]
    fn volume(value: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: TradeAmount::Volume(parse_volume_input(value)?),
        })
    }

    #[getter]
    fn is_quantity(&self) -> bool {
        matches!(self.inner, TradeAmount::Quantity(_))
    }

    #[getter]
    fn is_volume(&self) -> bool {
        matches!(self.inner, TradeAmount::Volume(_))
    }

    #[getter]
    fn as_quantity(&self) -> Option<PyQuantity> {
        match self.inner {
            TradeAmount::Quantity(qty) => Some(PyQuantity { inner: qty }),
            _ => None,
        }
    }

    #[getter]
    fn as_volume(&self) -> Option<PyVolume> {
        match self.inner {
            TradeAmount::Volume(vol) => Some(PyVolume { inner: vol }),
            _ => None,
        }
    }

    fn __repr__(&self) -> String {
        match self.inner {
            TradeAmount::Quantity(qty) => format!("TradeAmount.quantity(value={qty:?})"),
            TradeAmount::Volume(vol) => format!("TradeAmount.volume(value={vol:?})"),
            _ => "TradeAmount(<unsupported>)".to_string(),
        }
    }
}

#[pymethods]
impl PyAccountAdjustmentAmount {
    #[new]
    #[pyo3(signature = (*, balance = None, held = None, incoming = None))]
    fn new(
        balance: Option<&Bound<'_, PyAny>>,
        held: Option<&Bound<'_, PyAny>>,
        incoming: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            balance: balance.map(parse_adjustment_amount_input).transpose()?,
            held: held.map(parse_adjustment_amount_input).transpose()?,
            incoming: incoming.map(parse_adjustment_amount_input).transpose()?,
        })
    }

    #[getter]
    fn balance(&self) -> Option<PyAdjustmentAmount> {
        self.balance.map(|inner| PyAdjustmentAmount { inner })
    }

    #[setter]
    fn set_balance(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.balance = value.map(parse_adjustment_amount_input).transpose()?;
        Ok(())
    }

    #[getter]
    fn held(&self) -> Option<PyAdjustmentAmount> {
        self.held.map(|inner| PyAdjustmentAmount { inner })
    }

    #[setter]
    fn set_held(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.held = value.map(parse_adjustment_amount_input).transpose()?;
        Ok(())
    }

    #[getter]
    fn incoming(&self) -> Option<PyAdjustmentAmount> {
        self.incoming.map(|inner| PyAdjustmentAmount { inner })
    }

    #[setter]
    fn set_incoming(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.incoming = value.map(parse_adjustment_amount_input).transpose()?;
        Ok(())
    }

    fn __repr__(&self) -> String {
        format!(
            "AccountAdjustmentAmount(balance={:?}, held={:?}, incoming={:?})",
            self.balance().map(|v| v.__repr__()),
            self.held().map(|v| v.__repr__()),
            self.incoming().map(|v| v.__repr__()),
        )
    }
}

#[pymethods]
impl PyAccountAdjustmentBalanceOperation {
    #[new]
    #[pyo3(signature = (*, asset = None, average_entry_price = None, realized_pnl = None, short_proceeds = None))]
    fn new(
        asset: Option<&Bound<'_, PyAny>>,
        average_entry_price: Option<&Bound<'_, PyAny>>,
        realized_pnl: Option<&Bound<'_, PyAny>>,
        short_proceeds: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            asset: asset.map(parse_asset_input).transpose()?,
            average_entry_price: average_entry_price.map(parse_price_input).transpose()?,
            realized_pnl: realized_pnl.map(parse_pnl_state_input).transpose()?,
            short_proceeds: short_proceeds
                .map(parse_account_adjustment_short_proceeds_input)
                .transpose()?,
        })
    }

    #[getter]
    fn asset(&self) -> Option<String> {
        self.asset.clone().map(|inner| inner.to_string())
    }

    #[setter]
    fn set_asset(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.asset = value.map(parse_asset_input).transpose()?;
        Ok(())
    }

    #[getter]
    fn average_entry_price(&self) -> Option<PyPrice> {
        self.average_entry_price.map(|inner| PyPrice { inner })
    }

    #[setter]
    fn set_average_entry_price(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.average_entry_price = value.map(parse_price_input).transpose()?;
        Ok(())
    }

    #[getter]
    fn realized_pnl(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        self.realized_pnl
            .map(|value| pnl_state_to_python(py, value))
            .transpose()
    }

    #[setter]
    fn set_realized_pnl(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.realized_pnl = value.map(parse_pnl_state_input).transpose()?;
        Ok(())
    }

    #[getter]
    fn short_proceeds(&self) -> Option<PyAccountAdjustmentShortProceeds> {
        self.short_proceeds
            .clone()
            .map(|inner| PyAccountAdjustmentShortProceeds { inner })
    }

    #[setter]
    fn set_short_proceeds(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.short_proceeds = value
            .map(parse_account_adjustment_short_proceeds_input)
            .transpose()?;
        Ok(())
    }

    fn __repr__(&self) -> String {
        format!(
            "AccountAdjustmentBalanceOperation(asset={:?}, average_entry_price={:?}, realized_pnl={:?}, short_proceeds={:?})",
            self.asset(),
            self.average_entry_price().map(|v| v.inner.to_string()),
            self.realized_pnl.map(pnl_state_python_repr),
            self.short_proceeds().map(|v| v.__repr__()),
        )
    }
}

#[pymethods]
impl PyAccountAdjustmentShortProceeds {
    #[new]
    #[pyo3(signature = (*, currency, amount))]
    fn new(currency: &Bound<'_, PyAny>, amount: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: AccountAdjustmentShortProceeds {
                currency: parse_asset_input(currency)?,
                amount: parse_adjustment_amount_input(amount)?,
            },
        })
    }

    #[getter]
    fn currency(&self) -> String {
        self.inner.currency.to_string()
    }

    #[getter]
    fn amount(&self) -> PyAdjustmentAmount {
        PyAdjustmentAmount {
            inner: self.inner.amount,
        }
    }

    fn __repr__(&self) -> String {
        format!(
            "AccountAdjustmentShortProceeds(currency={:?}, amount={})",
            self.currency(),
            self.amount().__repr__(),
        )
    }
}

fn parse_account_adjustment_short_proceeds_input(
    value: &Bound<'_, PyAny>,
) -> PyResult<AccountAdjustmentShortProceeds> {
    value
        .extract::<PyRef<'_, PyAccountAdjustmentShortProceeds>>()
        .map(|value| value.inner.clone())
        .map_err(|_| {
            PyTypeError::new_err("short_proceeds must be openpit.account_adjustment.ShortProceeds")
        })
}

#[pymethods]
impl PyAccountAdjustmentAccountPnlOperation {
    #[new]
    #[pyo3(signature = (*, state))]
    fn new(state: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            state: parse_pnl_state_input(state)?,
        })
    }

    #[getter]
    fn state(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        pnl_state_to_python(py, self.state)
    }

    #[setter]
    fn set_state(&mut self, value: &Bound<'_, PyAny>) -> PyResult<()> {
        self.state = parse_pnl_state_input(value)?;
        Ok(())
    }

    fn __repr__(&self) -> String {
        format!(
            "AccountAdjustmentAccountPnlOperation(state={})",
            pnl_state_python_repr(self.state),
        )
    }
}

#[pymethods]
impl PyAccountAdjustmentPositionOperation {
    #[new]
    #[pyo3(signature = (*, underlying_asset = None, settlement_asset = None, collateral_asset = None, average_entry_price = None, mode = None, leverage = None))]
    fn new(
        underlying_asset: Option<&Bound<'_, PyAny>>,
        settlement_asset: Option<&Bound<'_, PyAny>>,
        collateral_asset: Option<&Bound<'_, PyAny>>,
        average_entry_price: Option<&Bound<'_, PyAny>>,
        mode: Option<&Bound<'_, PyAny>>,
        leverage: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            underlying_asset: underlying_asset.map(parse_asset_input).transpose()?,
            settlement_asset: settlement_asset.map(parse_asset_input).transpose()?,
            collateral_asset: collateral_asset.map(parse_asset_input).transpose()?,
            average_entry_price: average_entry_price.map(parse_price_input).transpose()?,
            mode: mode.map(parse_position_mode_input).transpose()?,
            leverage: leverage.map(parse_leverage_input).transpose()?,
        })
    }

    #[getter]
    fn underlying_asset(&self) -> Option<String> {
        self.underlying_asset.clone().map(|inner| inner.to_string())
    }

    #[setter]
    fn set_underlying_asset(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.underlying_asset = value.map(parse_asset_input).transpose()?;
        Ok(())
    }

    #[getter]
    fn settlement_asset(&self) -> Option<String> {
        self.settlement_asset.clone().map(|inner| inner.to_string())
    }

    #[setter]
    fn set_settlement_asset(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.settlement_asset = value.map(parse_asset_input).transpose()?;
        Ok(())
    }

    #[getter]
    fn collateral_asset(&self) -> Option<String> {
        self.collateral_asset.clone().map(|inner| inner.to_string())
    }

    #[setter]
    fn set_collateral_asset(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.collateral_asset = value.map(parse_asset_input).transpose()?;
        Ok(())
    }

    #[getter]
    fn average_entry_price(&self) -> Option<PyPrice> {
        self.average_entry_price.map(|inner| PyPrice { inner })
    }

    #[setter]
    fn set_average_entry_price(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.average_entry_price = value.map(parse_price_input).transpose()?;
        Ok(())
    }

    #[getter]
    fn mode(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        self.mode
            .map(|mode| {
                PyModule::import(py, "openpit.param")?
                    .getattr("PositionMode")?
                    .call1((position_mode_name(mode),))
                    .map(|obj| obj.unbind())
            })
            .transpose()
    }

    #[setter]
    fn set_mode(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.mode = value.map(parse_position_mode_input).transpose()?;
        Ok(())
    }

    #[getter]
    fn leverage(&self) -> Option<PyLeverage> {
        self.leverage.map(|inner| PyLeverage { inner })
    }

    #[setter]
    fn set_leverage(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.leverage = value.map(parse_leverage_input).transpose()?;
        Ok(())
    }

    fn __repr__(&self, py: Python<'_>) -> String {
        format!(
            "AccountAdjustmentPositionOperation(underlying_asset={:?}, settlement_asset={:?}, collateral_asset={:?}, average_entry_price={:?}, mode={:?}, leverage={:?})",
            self.underlying_asset(),
            self.settlement_asset(),
            self.collateral_asset(),
            self.average_entry_price().map(|v| v.inner.to_string()),
            self.mode(py),
            self.leverage().map(|v| v.value()),
        )
    }
}

#[pymethods]
impl PyAccountAdjustmentBounds {
    #[new]
    #[pyo3(signature = (*, balance_upper = None, balance_lower = None, held_upper = None, held_lower = None, incoming_upper = None, incoming_lower = None))]
    fn new(
        balance_upper: Option<&Bound<'_, PyAny>>,
        balance_lower: Option<&Bound<'_, PyAny>>,
        held_upper: Option<&Bound<'_, PyAny>>,
        held_lower: Option<&Bound<'_, PyAny>>,
        incoming_upper: Option<&Bound<'_, PyAny>>,
        incoming_lower: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            balance_upper: balance_upper.map(parse_position_size_input).transpose()?,
            balance_lower: balance_lower.map(parse_position_size_input).transpose()?,
            held_upper: held_upper.map(parse_position_size_input).transpose()?,
            held_lower: held_lower.map(parse_position_size_input).transpose()?,
            incoming_upper: incoming_upper.map(parse_position_size_input).transpose()?,
            incoming_lower: incoming_lower.map(parse_position_size_input).transpose()?,
        })
    }

    #[getter]
    fn balance_upper(&self) -> Option<PyPositionSize> {
        self.balance_upper.map(|inner| PyPositionSize { inner })
    }
    #[setter]
    fn set_balance_upper(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.balance_upper = value.map(parse_position_size_input).transpose()?;
        Ok(())
    }
    #[getter]
    fn balance_lower(&self) -> Option<PyPositionSize> {
        self.balance_lower.map(|inner| PyPositionSize { inner })
    }
    #[setter]
    fn set_balance_lower(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.balance_lower = value.map(parse_position_size_input).transpose()?;
        Ok(())
    }
    #[getter]
    fn held_upper(&self) -> Option<PyPositionSize> {
        self.held_upper.map(|inner| PyPositionSize { inner })
    }
    #[setter]
    fn set_held_upper(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.held_upper = value.map(parse_position_size_input).transpose()?;
        Ok(())
    }
    #[getter]
    fn held_lower(&self) -> Option<PyPositionSize> {
        self.held_lower.map(|inner| PyPositionSize { inner })
    }
    #[setter]
    fn set_held_lower(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.held_lower = value.map(parse_position_size_input).transpose()?;
        Ok(())
    }
    #[getter]
    fn incoming_upper(&self) -> Option<PyPositionSize> {
        self.incoming_upper.map(|inner| PyPositionSize { inner })
    }
    #[setter]
    fn set_incoming_upper(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.incoming_upper = value.map(parse_position_size_input).transpose()?;
        Ok(())
    }
    #[getter]
    fn incoming_lower(&self) -> Option<PyPositionSize> {
        self.incoming_lower.map(|inner| PyPositionSize { inner })
    }
    #[setter]
    fn set_incoming_lower(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.incoming_lower = value.map(parse_position_size_input).transpose()?;
        Ok(())
    }

    fn __repr__(&self) -> String {
        format!(
            "AccountAdjustmentBounds(balance_upper={:?}, balance_lower={:?}, held_upper={:?}, held_lower={:?}, incoming_upper={:?}, incoming_lower={:?})",
            self.balance_upper().map(|v| v.inner.to_string()),
            self.balance_lower().map(|v| v.inner.to_string()),
            self.held_upper().map(|v| v.inner.to_string()),
            self.held_lower().map(|v| v.inner.to_string()),
            self.incoming_upper().map(|v| v.inner.to_string()),
            self.incoming_lower().map(|v| v.inner.to_string()),
        )
    }
}

#[pymethods]
impl PyAccountAdjustment {
    #[new]
    #[pyo3(signature = (*, operation = None, amount = None, bounds = None))]
    fn new(
        py: Python<'_>,
        operation: Option<&Bound<'_, PyAny>>,
        amount: Option<&Bound<'_, PyAny>>,
        bounds: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            operation: operation
                .map(|value| parse_account_adjustment_operation(py, value))
                .transpose()?,
            amount: amount
                .map(|v| {
                    v.extract::<PyAccountAdjustmentAmount>()
                        .map(|obj| Py::new(py, obj))
                        .map_err(|_| {
                            PyTypeError::new_err(
                                "amount must be openpit.core.AccountAdjustmentAmount",
                            )
                        })
                        .and_then(|r| r)
                })
                .transpose()?,
            bounds: bounds
                .map(|v| {
                    v.extract::<PyAccountAdjustmentBounds>()
                        .map(|obj| Py::new(py, obj))
                        .map_err(|_| {
                            PyTypeError::new_err(
                                "bounds must be openpit.core.AccountAdjustmentBounds",
                            )
                        })
                        .and_then(|r| r)
                })
                .transpose()?,
        })
    }

    #[getter]
    fn operation(&self, py: Python<'_>) -> Option<Py<PyAny>> {
        self.operation.as_ref().map(|op| match op {
            PyAccountAdjustmentOperation::Balance(value) => value.clone_ref(py).into_any(),
            PyAccountAdjustmentOperation::Position(value) => value.clone_ref(py).into_any(),
            PyAccountAdjustmentOperation::AccountPnl(value) => value.clone_ref(py).into_any(),
        })
    }

    #[setter]
    fn set_operation(&mut self, py: Python<'_>, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.operation = value
            .map(|v| parse_account_adjustment_operation(py, v))
            .transpose()?;
        Ok(())
    }

    #[getter]
    fn amount(&self, py: Python<'_>) -> Option<Py<PyAccountAdjustmentAmount>> {
        self.amount.as_ref().map(|v| v.clone_ref(py))
    }

    #[setter]
    fn set_amount(&mut self, py: Python<'_>, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.amount = value
            .map(|v| {
                v.extract::<PyAccountAdjustmentAmount>()
                    .map(|obj| Py::new(py, obj))
                    .map_err(|_| {
                        PyTypeError::new_err("amount must be openpit.core.AccountAdjustmentAmount")
                    })
                    .and_then(|r| r)
            })
            .transpose()?;
        Ok(())
    }

    #[getter]
    fn bounds(&self, py: Python<'_>) -> Option<Py<PyAccountAdjustmentBounds>> {
        self.bounds.as_ref().map(|v| v.clone_ref(py))
    }

    #[setter]
    fn set_bounds(&mut self, py: Python<'_>, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.bounds = value
            .map(|v| {
                v.extract::<PyAccountAdjustmentBounds>()
                    .map(|obj| Py::new(py, obj))
                    .map_err(|_| {
                        PyTypeError::new_err("bounds must be openpit.core.AccountAdjustmentBounds")
                    })
                    .and_then(|r| r)
            })
            .transpose()?;
        Ok(())
    }

    fn __repr__(&self, py: Python<'_>) -> String {
        let operation = self.operation.as_ref().map(|op| match op {
            PyAccountAdjustmentOperation::Balance(value) => value.bind(py).borrow().__repr__(),
            PyAccountAdjustmentOperation::Position(value) => value.bind(py).borrow().__repr__(py),
            PyAccountAdjustmentOperation::AccountPnl(value) => value.bind(py).borrow().__repr__(),
        });
        let amount = self
            .amount
            .as_ref()
            .map(|value| value.bind(py).borrow().__repr__());
        let bounds = self
            .bounds
            .as_ref()
            .map(|value| value.bind(py).borrow().__repr__());
        format!(
            "AccountAdjustment(operation={:?}, amount={:?}, bounds={:?})",
            operation, amount, bounds
        )
    }
}

#[pyclass(name = "Request", module = "openpit.pretrade", unsendable)]
struct PyRequest {
    inner: RefCell<Option<PreTradeRequest<Order>>>,
}

#[pymethods]
impl PyRequest {
    /// Review marks from the start stage. Execute the request to get the final
    /// verdict and check the execution result's review marks before submission.
    ///
    /// Raises `RuntimeError` once the request has been executed.
    #[getter]
    fn reviews(&self) -> PyResult<Vec<PyReject>> {
        let request_ref = self.inner.borrow();
        let request = request_ref
            .as_ref()
            .ok_or_else(|| PyRuntimeError::new_err("request has already been executed"))?;
        Ok(request.reviews().iter().map(convert_reject).collect())
    }

    /// Run main-stage pre-trade checks.
    ///
    /// If discarding a review instance's tentative state fails, returns a
    /// rejected ExecuteResult with policy "Engine", scope RejectScope.ORDER,
    /// code RejectCode.SYSTEM_UNAVAILABLE, and reason "review rollback failed",
    /// instead of raising the rollback callback's exception. The kill switch is
    /// armed and later policies still ran. A policy callback exception raised
    /// in the same call still propagates with its original type and wins.
    /// Other mutation rollback failures, including ordinary reject
    /// compensation, still propagate with their original type, unless a review
    /// rollback in the same call also failed: then the full reject list is
    /// returned and nothing is raised.
    ///
    /// This identity is the engine's reserved report. A custom policy emitting
    /// it is treated as the engine: a mutation rollback exception parked in
    /// the same call is then not raised.
    ///
    /// Raises:
    ///     RuntimeError: If the request has already been executed.
    ///     TypeError: If a policy return value has a non-iterable collection
    ///         or an incompatible field type.
    ///     ValueError: If a policy return value has an invalid field.
    ///     openpit.param.ParamError: If a numeric field in a policy return
    ///         value fails domain parsing or exceeds the supported decimal
    ///         range.
    ///     AttributeError: If a policy return value lacks a required attribute.
    ///     OverflowError: If a policy return value has a `user_data` token
    ///         that fits in 64 bits but exceeds the platform's word size.
    ///     Exception: Policy callback errors, other mutation rollback errors,
    ///         and errors while reading policy return values keep their
    ///         original type, subject to the reserved report above.
    fn execute(&self, py: Python<'_>) -> PyResult<PyExecuteResult> {
        let request = self
            .inner
            .borrow_mut()
            .take()
            .ok_or_else(|| PyRuntimeError::new_err("request has already been executed"))?;
        let scope = PythonCallbackScope::enter();

        match request.execute() {
            Ok(reservation) => {
                if let Some(error) = scope.finish() {
                    return Err(error);
                }
                PyExecuteResult::from_reservation(py, reservation)
            }
            Err(rejects) => {
                if let Some(error) = scope.finish_execute(&rejects) {
                    return Err(error);
                }
                Ok(PyExecuteResult {
                    reservation: None,
                    rejects: rejects.iter().map(convert_reject).collect(),
                    reviews: Vec::new(),
                })
            }
        }
    }
}

#[pyclass(name = "Reservation", module = "openpit.pretrade", unsendable)]
struct PyReservation {
    inner: RefCell<Option<PreTradeReservation>>,
}

#[pyclass(name = "Lock", module = "openpit.pretrade", subclass, from_py_object)]
#[derive(Clone, Default)]
struct PyPreTradeLock {
    inner: PreTradeLock,
}

#[pymethods]
impl PyReservation {
    /// Review marks from the stages that ran. A non-empty list requires a
    /// human decision before submission. Commit this reservation immediately
    /// and keep the order unsent. The reservation keeps holds and policy
    /// results only if every review mark is with-hold.
    /// On approval, rerun with `confirmed=True` and add `already_held=True`
    /// only if Spot Funds kept its own hold in the committed review.
    /// See `Reservation` for the lifecycle.
    ///
    /// Raises `RuntimeError` once this reservation has been finalized.
    #[getter]
    fn reviews(&self) -> PyResult<Vec<PyReject>> {
        let reservation_ref = self.inner.borrow();
        let reservation = reservation_ref
            .as_ref()
            .ok_or_else(|| PyRuntimeError::new_err("reservation has already been finalized"))?;
        Ok(reservation.reviews().iter().map(convert_reject).collect())
    }

    #[getter]
    fn lock(&self) -> PyResult<PyPreTradeLock> {
        let reservation_ref = self.inner.borrow();
        let reservation = reservation_ref
            .as_ref()
            .ok_or_else(|| PyRuntimeError::new_err("reservation has already been finalized"))?;
        Ok(PyPreTradeLock {
            inner: reservation.lock().clone(),
        })
    }

    #[getter]
    fn account_adjustments(&self) -> PyResult<Vec<PyAccountAdjustmentOutcome>> {
        let reservation_ref = self.inner.borrow();
        let reservation = reservation_ref
            .as_ref()
            .ok_or_else(|| PyRuntimeError::new_err("reservation has already been finalized"))?;
        Ok(reservation
            .account_adjustments()
            .iter()
            .map(convert_adjustment_outcome)
            .collect())
    }

    /// Commits the reserved state. If there are review marks, commit before
    /// the human decision and keep the order unsent.
    ///
    /// Exceptions raised by mutation commit callbacks are re-raised with their
    /// original Python type and message once every callback has run.
    ///
    /// A finalizer has no right to fail, so such a failure independently arms
    /// the engine kill switch. Every `Mutation` registered from Python belongs
    /// to a custom policy whose state reach the engine cannot bound, so every
    /// account is blocked and later pre-trade calls are rejected with
    /// `SystemUnavailable` until an operator calls `Accounts.unblock_all`.
    ///
    /// Raises `RuntimeError` when the reservation was already finalized.
    fn commit(&self) -> PyResult<()> {
        let mut reservation = self.take_reservation()?;
        let scope = PythonCallbackScope::enter();
        reservation.commit();
        match scope.finish() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    /// Rolls the reserved state back.
    ///
    /// Exceptions raised by mutation rollback callbacks are re-raised with
    /// their original Python type and message once every callback has run.
    ///
    /// A finalizer has no right to fail, so such a failure independently arms
    /// the engine kill switch. Every `Mutation` registered from Python belongs
    /// to a custom policy whose state reach the engine cannot bound, so every
    /// account is blocked and later pre-trade calls are rejected with
    /// `SystemUnavailable` until an operator calls `Accounts.unblock_all`.
    ///
    /// Raises `RuntimeError` when the reservation was already finalized.
    fn rollback(&self) -> PyResult<()> {
        let mut reservation = self.take_reservation()?;
        let scope = PythonCallbackScope::enter();
        reservation.rollback();
        match scope.finish() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
}

impl Drop for PyReservation {
    fn drop(&mut self) {
        let Some(reservation) = self.inner.get_mut().take() else {
            return;
        };
        // The implicit rollback runs without a caller that could receive an
        // exception, and it may run in the middle of an unrelated operation.
        // Its own scope keeps a failing rollback callback from being reported
        // against that operation.
        let _scope = PythonCallbackScope::enter();
        drop(reservation);
    }
}

/// Single-use handle for applied drop-copy bookkeeping.
///
/// Every accessor raises `RuntimeError` once the operation is finalized, so
/// read them before committing or rolling back. Account-control operations
/// published by the drop-copy pipeline and consumed rate-limit attempts stay
/// outside that finalization boundary.
#[pyclass(name = "DropCopyOperation", module = "openpit.pretrade", unsendable)]
struct PyDropCopyOperation {
    inner: RefCell<Option<DropCopyOperation>>,
}

#[pymethods]
impl PyDropCopyOperation {
    /// Returns the lock context produced by the applied request.
    #[getter]
    fn lock(&self) -> PyResult<PyPreTradeLock> {
        let operation_ref = self.inner.borrow();
        let operation = operation_ref
            .as_ref()
            .ok_or_else(finalized_drop_copy_operation)?;
        Ok(PyPreTradeLock {
            inner: operation.lock().clone(),
        })
    }

    /// Returns the applied account position modifications.
    #[getter]
    fn account_adjustments(&self) -> PyResult<Vec<PyAccountAdjustmentOutcome>> {
        let operation_ref = self.inner.borrow();
        let operation = operation_ref
            .as_ref()
            .ok_or_else(finalized_drop_copy_operation)?;
        Ok(operation
            .account_adjustments()
            .iter()
            .map(convert_adjustment_outcome)
            .collect())
    }

    /// Returns the first account block requested by this operation.
    ///
    /// This is request-local history. Use `is_account_blocked` for the
    /// apply-time registry snapshot captured before `apply_drop_copy` returned.
    #[getter]
    fn account_block(&self) -> PyResult<Option<PyAccountBlock>> {
        let operation_ref = self.inner.borrow();
        let operation = operation_ref
            .as_ref()
            .ok_or_else(finalized_drop_copy_operation)?;
        Ok(operation.account_block().map(convert_account_block))
    }

    /// Returns the apply-time blocked-state snapshot for the order account.
    ///
    /// The snapshot does not track later registry changes.
    #[getter]
    fn is_account_blocked(&self) -> PyResult<bool> {
        let operation_ref = self.inner.borrow();
        let operation = operation_ref
            .as_ref()
            .ok_or_else(finalized_drop_copy_operation)?;
        Ok(operation.is_account_blocked())
    }

    /// Commits the applied bookkeeping.
    ///
    /// Exceptions raised by mutation commit callbacks are re-raised with their
    /// original Python type and message once every callback has run.
    ///
    /// A finalizer has no right to fail, so such a failure independently arms
    /// the engine kill switch. Every `Mutation` registered from Python belongs
    /// to a custom policy whose state reach the engine cannot bound, so every
    /// account is blocked and later pre-trade calls are rejected with
    /// `SystemUnavailable` until an operator calls `Accounts.unblock_all`.
    ///
    /// Raises `RuntimeError` when the operation was already finalized.
    fn commit(&self) -> PyResult<()> {
        let mut operation = self.take_operation()?;
        let scope = PythonCallbackScope::enter();
        operation.commit();
        match scope.finish() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    /// Rolls the applied bookkeeping back.
    ///
    /// Exceptions raised by mutation rollback callbacks are re-raised with
    /// their original Python type and message once every callback has run.
    ///
    /// A finalizer has no right to fail, so such a failure independently arms
    /// the engine kill switch. Every `Mutation` registered from Python belongs
    /// to a custom policy whose state reach the engine cannot bound, so every
    /// account is blocked and later pre-trade calls are rejected with
    /// `SystemUnavailable` until an operator calls `Accounts.unblock_all`.
    ///
    /// Raises `RuntimeError` when the operation was already finalized.
    fn rollback(&self) -> PyResult<()> {
        let mut operation = self.take_operation()?;
        let scope = PythonCallbackScope::enter();
        operation.rollback();
        match scope.finish() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
}

fn finalized_drop_copy_operation() -> PyErr {
    PyRuntimeError::new_err("drop-copy operation has already been finalized")
}

impl PyDropCopyOperation {
    fn take_operation(&self) -> PyResult<DropCopyOperation> {
        self.inner
            .borrow_mut()
            .take()
            .ok_or_else(finalized_drop_copy_operation)
    }
}

impl Drop for PyDropCopyOperation {
    fn drop(&mut self) {
        let Some(operation) = self.inner.get_mut().take() else {
            return;
        };
        // The implicit rollback runs without a caller that could receive an
        // exception, and it may run in the middle of an unrelated operation.
        // Its own scope keeps a failing rollback callback from being reported
        // against that operation.
        let _scope = PythonCallbackScope::enter();
        drop(operation);
    }
}

/// Inert verdict of a non-mutating pre-trade dry-run.
///
/// Describes what a real pre-trade call would have produced for the same order
/// and engine state, with zero effect on that state: no rate-limit budget is
/// spent, no reservation or hold is applied, and no account is blocked.
///
/// Use `is_pass` (or `bool(report)`) to check for rejects and `reviews` for
/// marks that require a human decision before submission. The `lock`,
/// `account_adjustments` and `account_block` describe the effects of a live
/// run.
#[pyclass(name = "DryRunReport", module = "openpit.pretrade")]
struct PyPreTradeDryRunReport {
    inner: PreTradeDryRunReport,
}

#[pymethods]
impl PyPreTradeDryRunReport {
    /// Whether the evaluated stages would find no rejects. Check `reviews`
    /// for marks that require a human decision before submission.
    #[getter]
    fn is_pass(&self) -> bool {
        self.inner.is_pass()
    }

    /// Returns the rejects the order would have collected, or `None` when it
    /// would have passed.
    #[getter]
    fn rejects(&self) -> Option<Vec<PyReject>> {
        self.inner
            .rejects()
            .map(|rejects| rejects.iter().map(convert_reject).collect())
    }

    /// Review marks that a live run would return. A non-empty list means a
    /// human decision is required before submission. A live run with review
    /// marks keeps holds and policy results only if every mark is with-hold.
    #[getter]
    fn reviews(&self) -> Vec<PyReject> {
        self.inner.reviews().iter().map(convert_reject).collect()
    }

    /// Returns the lock context the main stage would have produced.
    #[getter]
    fn lock(&self) -> PyPreTradeLock {
        PyPreTradeLock {
            inner: self.inner.lock().clone(),
        }
    }

    /// Returns the account position modifications the main stage would have
    /// produced.
    #[getter]
    fn account_adjustments(&self) -> Vec<PyAccountAdjustmentOutcome> {
        self.inner
            .account_adjustments()
            .iter()
            .map(convert_adjustment_outcome)
            .collect()
    }

    /// Returns the account block an account-scope reject would have latched, or
    /// `None` when the order would have passed or produced a non-account
    /// reject.
    #[getter]
    fn account_block(&self) -> Option<PyAccountBlock> {
        self.inner.account_block().map(convert_account_block)
    }

    /// Same as `is_pass`. Check `reviews` before submission.
    fn __bool__(&self) -> bool {
        self.is_pass()
    }

    fn __repr__(&self) -> String {
        if self.inner.is_pass() {
            let reviews = self.inner.reviews();
            if reviews.is_empty() {
                "DryRunReport(pass)".to_owned()
            } else {
                format!("DryRunReport(pass, reviews={})", reviews.len())
            }
        } else {
            format!(
                "DryRunReport(reject, rejects={})",
                self.inner.rejects().map_or(0, |r| r.len())
            )
        }
    }
}

#[pymethods]
impl PyPreTradeLock {
    #[new]
    #[pyo3(signature = (entries = None))]
    fn new(entries: Option<&Bound<'_, PyAny>>) -> PyResult<Self> {
        let Some(source) = entries else {
            return Ok(Self::default());
        };
        if let Ok(other) = source.extract::<PyRef<'_, PyPreTradeLock>>() {
            return Ok(Self {
                inner: other.inner.clone(),
            });
        }
        let mut lock = PreTradeLock::new();
        push_pairs_into_lock(&mut lock, source)?;
        Ok(Self { inner: lock })
    }

    fn push(
        &mut self,
        policy_group_id: &Bound<'_, PyAny>,
        price: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        self.inner.push(
            parse_policy_group_id_input(policy_group_id)?,
            parse_price_input(price)?,
        );
        Ok(())
    }

    fn push_many(
        &mut self,
        policy_group_id: &Bound<'_, PyAny>,
        prices: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        let policy_group_id = parse_policy_group_id_input(policy_group_id)?;
        let iterator = prices
            .try_iter()
            .map_err(|_| PyTypeError::new_err("prices must be an iterable of Price values"))?;
        let mut parsed = Vec::new();
        for item in iterator {
            parsed.push(parse_price_input(&item?)?);
        }
        self.inner.push_many(policy_group_id, parsed);
        Ok(())
    }

    fn extend(&mut self, entries: &Bound<'_, PyAny>) -> PyResult<()> {
        push_pairs_into_lock(&mut self.inner, entries)
    }

    fn merge(&mut self, other: &PyPreTradeLock) {
        self.inner.merge(&other.inner);
    }

    fn __len__(&self) -> usize {
        self.inner.len()
    }

    fn prices_of(&self, policy_group_id: &Bound<'_, PyAny>) -> PyResult<Vec<PyPrice>> {
        let policy_group_id = parse_policy_group_id_input(policy_group_id)?;
        Ok(self
            .inner
            .prices_of(policy_group_id)
            .map(|inner| PyPrice { inner })
            .collect())
    }

    fn entries(&self) -> Vec<(u16, PyPrice)> {
        self.inner
            .entries()
            .map(|(policy_group_id, price)| (policy_group_id.value(), PyPrice { inner: price }))
            .collect()
    }

    fn to_json(&self) -> PyResult<String> {
        serde_json::to_string(&self.inner)
            .map_err(|error| PyValueError::new_err(format!("lock json encode failed: {error}")))
    }

    #[staticmethod]
    fn from_json(text: &str) -> PyResult<Self> {
        let inner: PreTradeLock = serde_json::from_str(text)
            .map_err(|error| PyValueError::new_err(format!("lock json decode failed: {error}")))?;
        Ok(Self { inner })
    }

    fn to_msgpack<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyBytes>> {
        let bytes = rmp_serde::to_vec(&self.inner).map_err(|error| {
            PyValueError::new_err(format!("lock msgpack encode failed: {error}"))
        })?;
        Ok(PyBytes::new(py, &bytes))
    }

    #[staticmethod]
    fn from_msgpack(data: &[u8]) -> PyResult<Self> {
        let inner: PreTradeLock = rmp_serde::from_slice(data).map_err(|error| {
            PyValueError::new_err(format!("lock msgpack decode failed: {error}"))
        })?;
        Ok(Self { inner })
    }

    fn to_cbor<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyBytes>> {
        let mut buffer = Vec::new();
        ciborium::ser::into_writer(&self.inner, &mut buffer)
            .map_err(|error| PyValueError::new_err(format!("lock cbor encode failed: {error}")))?;
        Ok(PyBytes::new(py, &buffer))
    }

    #[staticmethod]
    fn from_cbor(data: &[u8]) -> PyResult<Self> {
        let inner: PreTradeLock = ciborium::de::from_reader(data)
            .map_err(|error| PyValueError::new_err(format!("lock cbor decode failed: {error}")))?;
        Ok(Self { inner })
    }

    fn __richcmp__(&self, other: &Self, op: CompareOp) -> PyResult<bool> {
        match op {
            CompareOp::Eq => Ok(self.inner == other.inner),
            CompareOp::Ne => Ok(self.inner != other.inner),
            _ => Err(PyTypeError::new_err("Lock supports only == and !=")),
        }
    }

    fn __repr__(&self) -> String {
        let mut out = String::from("Lock([");
        let mut first = true;
        for (policy_group_id, price) in self.inner.entries() {
            if !first {
                out.push_str(", ");
            }
            first = false;
            out.push_str(&format!("({}, {})", policy_group_id.value(), price));
        }
        out.push_str("])");
        out
    }
}

fn parse_policy_group_id_input(value: &Bound<'_, PyAny>) -> PyResult<PolicyGroupId> {
    let raw: u16 = value.extract().map_err(|_| {
        PyValueError::new_err("policy_group_id must be an integer in range 0..=65535")
    })?;
    Ok(PolicyGroupId::new(raw))
}

fn push_pairs_into_lock(lock: &mut PreTradeLock, entries: &Bound<'_, PyAny>) -> PyResult<()> {
    let iterator = entries.try_iter().map_err(|_| {
        PyTypeError::new_err("entries must be an iterable of (policy_group_id, price) pairs")
    })?;
    for item in iterator {
        let item = item?;
        let (policy_group_id, price): (Bound<'_, PyAny>, Bound<'_, PyAny>) =
            item.extract().map_err(|_| {
                PyTypeError::new_err(
                    "each entry must be a (policy_group_id, price) two-element tuple",
                )
            })?;
        lock.push(
            parse_policy_group_id_input(&policy_group_id)?,
            parse_price_input(&price)?,
        );
    }
    Ok(())
}

impl PyReservation {
    fn take_reservation(&self) -> PyResult<PreTradeReservation> {
        self.inner
            .borrow_mut()
            .take()
            .ok_or_else(|| PyRuntimeError::new_err("reservation has already been finalized"))
    }
}

#[pyclass(
    name = "ExecutionReportOperation",
    module = "openpit.core",
    subclass,
    from_py_object
)]
#[derive(Clone)]
struct PyExecutionReportOperation {
    underlying_asset: Option<Asset>,
    settlement_asset: Option<Asset>,
    account_id: Option<AccountId>,
    side: Option<Side>,
}

#[pymethods]
impl PyExecutionReportOperation {
    #[new]
    #[pyo3(signature = (*, underlying_asset = None, settlement_asset = None, account_id = None, side = None))]
    fn new(
        underlying_asset: Option<&Bound<'_, PyAny>>,
        settlement_asset: Option<&Bound<'_, PyAny>>,
        account_id: Option<&Bound<'_, PyAny>>,
        side: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            underlying_asset: underlying_asset.map(parse_asset_input).transpose()?,
            settlement_asset: settlement_asset.map(parse_asset_input).transpose()?,
            account_id: account_id.map(parse_account_id_input).transpose()?,
            side: side.map(parse_side_input).transpose()?,
        })
    }

    #[getter]
    fn underlying_asset(&self) -> Option<String> {
        self.underlying_asset.clone().map(|inner| inner.to_string())
    }

    #[setter]
    fn set_underlying_asset(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.underlying_asset = value.map(parse_asset_input).transpose()?;
        Ok(())
    }

    #[getter]
    fn settlement_asset(&self) -> Option<String> {
        self.settlement_asset.clone().map(|inner| inner.to_string())
    }

    #[setter]
    fn set_settlement_asset(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.settlement_asset = value.map(parse_asset_input).transpose()?;
        Ok(())
    }

    #[getter]
    fn account_id(&self) -> Option<PyAccountId> {
        self.account_id.map(|inner| PyAccountId { inner })
    }

    #[setter]
    fn set_account_id(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.account_id = value.map(parse_account_id_input).transpose()?;
        Ok(())
    }

    #[getter]
    fn side(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        self.side
            .map(|side| {
                PyModule::import(py, "openpit.param")?
                    .getattr("Side")?
                    .call1((side_name(side),))
                    .map(|obj| obj.unbind())
            })
            .transpose()
    }

    #[setter]
    fn set_side(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.side = value.map(parse_side_input).transpose()?;
        Ok(())
    }

    fn __repr__(&self, py: Python<'_>) -> String {
        // identifier(approved): repr is the identifier rendering surface
        format!(
            "ExecutionReportOperation(underlying_asset={:?}, settlement_asset={:?}, account_id={:?}, side={:?})",
            self.underlying_asset(),
            self.settlement_asset(),
            self.account_id().map(|a| a.inner.as_u64()),
            self.side(py),
        )
    }
}

#[pyclass(
    name = "FinancialImpact",
    module = "openpit.core",
    subclass,
    from_py_object
)]
#[derive(Clone)]
struct PyFinancialImpact {
    pnl: Pnl,
    fee: Fee,
}

#[pymethods]
impl PyFinancialImpact {
    #[new]
    #[pyo3(signature = (*, pnl, fee))]
    fn new(pnl: &Bound<'_, PyAny>, fee: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            pnl: parse_pnl_input(pnl)?,
            fee: parse_fee_input(fee)?,
        })
    }

    #[getter]
    fn pnl(&self) -> PyPnl {
        PyPnl { inner: self.pnl }
    }

    #[setter]
    fn set_pnl(&mut self, value: &Bound<'_, PyAny>) -> PyResult<()> {
        self.pnl = parse_pnl_input(value)?;
        Ok(())
    }

    #[getter]
    fn fee(&self) -> PyFee {
        PyFee { inner: self.fee }
    }

    #[setter]
    fn set_fee(&mut self, value: &Bound<'_, PyAny>) -> PyResult<()> {
        self.fee = parse_fee_input(value)?;
        Ok(())
    }

    fn __repr__(&self) -> String {
        format!(
            "FinancialImpact(pnl={:?}, fee={:?})",
            self.pnl().inner.to_string(),
            self.fee().inner.to_string(),
        )
    }
}

#[pyclass(
    name = "ExecutionReportFillDetails",
    module = "openpit.core",
    subclass,
    from_py_object
)]
#[derive(Clone)]
struct PyExecutionReportFillDetails {
    last_trade: Option<Trade>,
    fee: Option<MonetaryAmount>,
    remaining_reserved_quantity: Option<Quantity>,
    lock: PreTradeLock,
    is_final: Option<bool>,
}

#[pymethods]
impl PyExecutionReportFillDetails {
    #[new]
    #[pyo3(signature = (*, last_trade = None, fee = None, remaining_reserved_quantity = None, lock, is_final = None))]
    fn new(
        last_trade: Option<&Bound<'_, PyAny>>,
        fee: Option<&Bound<'_, PyAny>>,
        remaining_reserved_quantity: Option<&Bound<'_, PyAny>>,
        lock: &Bound<'_, PyAny>,
        is_final: Option<bool>,
    ) -> PyResult<Self> {
        Ok(Self {
            last_trade: last_trade
                .map(|value| {
                    value
                        .extract::<PyRef<'_, PyTrade>>()
                        .map(|value| value.inner)
                })
                .transpose()?,
            fee: fee
                .map(|value| parse_monetary_amount_input("fee", value))
                .transpose()?,
            remaining_reserved_quantity: remaining_reserved_quantity
                .map(parse_quantity_input)
                .transpose()?,
            lock: lock.extract::<PyRef<'_, PyPreTradeLock>>()?.inner.clone(),
            is_final,
        })
    }

    #[getter]
    fn last_trade(&self) -> Option<PyTrade> {
        self.last_trade.map(|inner| PyTrade { inner })
    }

    #[setter]
    fn set_last_trade(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.last_trade = value
            .map(|value| {
                value
                    .extract::<PyRef<'_, PyTrade>>()
                    .map(|value| value.inner)
            })
            .transpose()?;
        Ok(())
    }

    #[getter]
    fn fee<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.fee
            .as_ref()
            .map(|inner| make_python_monetary_amount(py, inner))
            .transpose()
    }

    #[setter]
    fn set_fee(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.fee = value
            .map(|value| parse_monetary_amount_input("fee", value))
            .transpose()?;
        Ok(())
    }

    #[getter]
    fn remaining_reserved_quantity(&self) -> Option<PyQuantity> {
        self.remaining_reserved_quantity
            .map(|inner| PyQuantity { inner })
    }

    #[setter]
    fn set_remaining_reserved_quantity(
        &mut self,
        value: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        self.remaining_reserved_quantity = value.map(parse_quantity_input).transpose()?;
        Ok(())
    }

    #[getter]
    fn lock(&self) -> PyPreTradeLock {
        PyPreTradeLock {
            inner: self.lock.clone(),
        }
    }

    #[setter]
    fn set_lock(&mut self, value: &Bound<'_, PyAny>) -> PyResult<()> {
        self.lock = value.extract::<PyRef<'_, PyPreTradeLock>>()?.inner.clone();
        Ok(())
    }

    #[getter]
    /// Whether this report closes the order's report stream.
    /// The order is filled, cancelled, or rejected.
    fn is_final(&self) -> Option<bool> {
        self.is_final
    }

    #[setter]
    fn set_is_final(&mut self, value: Option<bool>) {
        self.is_final = value;
    }

    fn __repr__(&self) -> String {
        format!(
            "ExecutionReportFillDetails(last_trade={:?}, fee={:?}, remaining_reserved_quantity={:?}, lock={:?}, is_final={:?})",
            self.last_trade().map(|trade| trade.__repr__()),
            self.fee,
            self.remaining_reserved_quantity()
                .map(|quantity| quantity.inner.to_string()),
            self.lock().__repr__(),
            self.is_final(),
        )
    }
}

#[pyclass(
    name = "ExecutionReportPositionImpact",
    module = "openpit.core",
    subclass,
    from_py_object
)]
#[derive(Clone)]
struct PyExecutionReportPositionImpact {
    position_effect: Option<PositionEffect>,
    position_side: Option<PositionSide>,
}

#[pymethods]
impl PyExecutionReportPositionImpact {
    #[new]
    #[pyo3(signature = (*, position_effect = None, position_side = None))]
    fn new(
        position_effect: Option<&Bound<'_, PyAny>>,
        position_side: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            position_effect: position_effect
                .map(parse_position_effect_input)
                .transpose()?,
            position_side: position_side.map(parse_position_side_input).transpose()?,
        })
    }

    #[getter]
    fn position_effect(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        self.position_effect
            .map(|effect| {
                PyModule::import(py, "openpit.param")?
                    .getattr("PositionEffect")?
                    .call1((position_effect_name(effect),))
                    .map(|obj| obj.unbind())
            })
            .transpose()
    }

    #[setter]
    fn set_position_effect(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.position_effect = value.map(parse_position_effect_input).transpose()?;
        Ok(())
    }

    #[getter]
    fn position_side(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        self.position_side
            .map(|side| {
                PyModule::import(py, "openpit.param")?
                    .getattr("PositionSide")?
                    .call1((position_side_name(side),))
                    .map(|obj| obj.unbind())
            })
            .transpose()
    }

    #[setter]
    fn set_position_side(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.position_side = value.map(parse_position_side_input).transpose()?;
        Ok(())
    }

    fn __repr__(&self, py: Python<'_>) -> String {
        format!(
            "ExecutionReportPositionImpact(position_effect={:?}, position_side={:?})",
            self.position_effect(py),
            self.position_side(py),
        )
    }
}

#[pyclass(name = "ExecutionReport", module = "openpit.core", subclass)]
struct PyExecutionReport {
    operation: Option<Py<PyExecutionReportOperation>>,
    financial_impact: Option<Py<PyFinancialImpact>>,
    fill: Option<Py<PyExecutionReportFillDetails>>,
    position_impact: Option<Py<PyExecutionReportPositionImpact>>,
}

#[pymethods]
impl PyExecutionReport {
    #[new]
    #[pyo3(signature = (*, operation = None, financial_impact = None, fill = None, position_impact = None))]
    fn new(
        py: Python<'_>,
        operation: Option<&Bound<'_, PyAny>>,
        financial_impact: Option<&Bound<'_, PyAny>>,
        fill: Option<&Bound<'_, PyAny>>,
        position_impact: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let operation = operation
            .map(|v| {
                v.extract::<PyExecutionReportOperation>()
                    .map(|op| Py::new(py, op))
                    .map_err(|_| {
                        PyTypeError::new_err(
                            "operation must be openpit.core.ExecutionReportOperation",
                        )
                    })
                    .and_then(|r| r)
            })
            .transpose()?;
        let financial_impact = financial_impact
            .map(|v| {
                v.extract::<PyFinancialImpact>()
                    .map(|fi| Py::new(py, fi))
                    .map_err(|_| {
                        PyTypeError::new_err(
                            "financial_impact must be openpit.core.FinancialImpact",
                        )
                    })
                    .and_then(|r| r)
            })
            .transpose()?;
        let fill = fill
            .map(|v| {
                v.extract::<PyExecutionReportFillDetails>()
                    .map(|f| Py::new(py, f))
                    .map_err(|_| {
                        PyTypeError::new_err("fill must be openpit.core.ExecutionReportFillDetails")
                    })
                    .and_then(|r| r)
            })
            .transpose()?;
        let position_impact = position_impact
            .map(|v| {
                v.extract::<PyExecutionReportPositionImpact>()
                    .map(|pi| Py::new(py, pi))
                    .map_err(|_| {
                        PyTypeError::new_err(
                            "position_impact must be openpit.core.ExecutionReportPositionImpact",
                        )
                    })
                    .and_then(|r| r)
            })
            .transpose()?;
        Ok(Self {
            operation,
            financial_impact,
            fill,
            position_impact,
        })
    }

    #[getter]
    fn operation(&self, py: Python<'_>) -> Option<Py<PyExecutionReportOperation>> {
        self.operation.as_ref().map(|v| v.clone_ref(py))
    }

    #[setter]
    fn set_operation(&mut self, py: Python<'_>, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.operation = value
            .map(|v| {
                v.extract::<PyExecutionReportOperation>()
                    .map(|op| Py::new(py, op))
                    .map_err(|_| {
                        PyTypeError::new_err(
                            "operation must be openpit.core.ExecutionReportOperation",
                        )
                    })
                    .and_then(|r| r)
            })
            .transpose()?;
        Ok(())
    }

    #[getter]
    fn financial_impact(&self, py: Python<'_>) -> Option<Py<PyFinancialImpact>> {
        self.financial_impact.as_ref().map(|v| v.clone_ref(py))
    }

    #[setter]
    fn set_financial_impact(
        &mut self,
        py: Python<'_>,
        value: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        self.financial_impact = value
            .map(|v| {
                v.extract::<PyFinancialImpact>()
                    .map(|fi| Py::new(py, fi))
                    .map_err(|_| {
                        PyTypeError::new_err(
                            "financial_impact must be openpit.core.FinancialImpact",
                        )
                    })
                    .and_then(|r| r)
            })
            .transpose()?;
        Ok(())
    }

    #[getter]
    fn fill(&self, py: Python<'_>) -> Option<Py<PyExecutionReportFillDetails>> {
        self.fill.as_ref().map(|v| v.clone_ref(py))
    }

    #[setter]
    fn set_fill(&mut self, py: Python<'_>, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.fill = value
            .map(|v| {
                v.extract::<PyExecutionReportFillDetails>()
                    .map(|f| Py::new(py, f))
                    .map_err(|_| {
                        PyTypeError::new_err("fill must be openpit.core.ExecutionReportFillDetails")
                    })
                    .and_then(|r| r)
            })
            .transpose()?;
        Ok(())
    }

    #[getter]
    fn position_impact(&self, py: Python<'_>) -> Option<Py<PyExecutionReportPositionImpact>> {
        self.position_impact.as_ref().map(|v| v.clone_ref(py))
    }

    #[setter]
    fn set_position_impact(
        &mut self,
        py: Python<'_>,
        value: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        self.position_impact = value
            .map(|v| {
                v.extract::<PyExecutionReportPositionImpact>()
                    .map(|pi| Py::new(py, pi))
                    .map_err(|_| {
                        PyTypeError::new_err(
                            "position_impact must be openpit.core.ExecutionReportPositionImpact",
                        )
                    })
                    .and_then(|r| r)
            })
            .transpose()?;
        Ok(())
    }

    fn __repr__(&self, py: Python<'_>) -> String {
        let operation = self
            .operation
            .as_ref()
            .map(|v| v.bind(py).borrow().__repr__(py));
        let financial_impact = self
            .financial_impact
            .as_ref()
            .map(|v| v.bind(py).borrow().__repr__());
        let fill = self.fill.as_ref().map(|v| v.bind(py).borrow().__repr__());
        let position_impact = self
            .position_impact
            .as_ref()
            .map(|v| v.bind(py).borrow().__repr__(py));
        format!(
            "ExecutionReport(operation={:?}, financial_impact={:?}, fill={:?}, position_impact={:?})",
            operation, financial_impact, fill, position_impact,
        )
    }
}

#[pyclass(name = "AccountBlock", module = "openpit.pretrade", from_py_object)]
#[derive(Clone)]
struct PyAccountBlock {
    code: String,
    policy: String,
    reason: String,
    details: String,
    user_data: u64,
}

#[pymethods]
impl PyAccountBlock {
    #[new]
    #[pyo3(signature = (*, policy, code, reason, details, user_data = 0))]
    fn new(
        policy: &str,
        code: &str,
        reason: &str,
        details: &str,
        user_data: u64,
    ) -> PyResult<Self> {
        parse_reject_code(code)?;
        Ok(Self {
            code: code.to_owned(),
            policy: policy.to_owned(),
            reason: reason.to_owned(),
            details: details.to_owned(),
            user_data,
        })
    }

    #[getter]
    fn code(&self) -> String {
        self.code.clone()
    }

    #[getter]
    fn policy(&self) -> String {
        self.policy.clone()
    }

    #[getter]
    fn reason(&self) -> String {
        self.reason.clone()
    }

    #[getter]
    fn details(&self) -> String {
        self.details.clone()
    }

    #[getter]
    fn user_data(&self) -> u64 {
        self.user_data
    }

    fn __repr__(&self) -> String {
        format!(
            "AccountBlock(code={:?}, policy={:?}, reason={:?}, details={:?}, user_data={})",
            self.code, self.policy, self.reason, self.details, self.user_data
        )
    }
}

fn convert_account_block(block: &openpit::pretrade::AccountBlock) -> PyAccountBlock {
    PyAccountBlock {
        code: block.code.as_str().to_owned(),
        policy: block.policy.clone(),
        reason: block.reason.clone(),
        details: block.details.clone(),
        user_data: block.user_data as u64,
    }
}

fn account_block_to_core(block: &PyAccountBlock) -> PyResult<openpit::pretrade::AccountBlock> {
    let user_data = user_data_to_usize(block.user_data)?;
    Ok(openpit::pretrade::AccountBlock::new(
        block.policy.clone(),
        parse_reject_code(&block.code)?,
        block.reason.clone(),
        block.details.clone(),
    )
    .with_user_data(user_data))
}

/// Account block inserted for an account selected by the engine.
#[pyclass(
    name = "AccountBlockOutcome",
    module = "openpit.pretrade",
    from_py_object
)]
#[derive(Clone)]
struct PyAccountBlockOutcome {
    inner: openpit::AccountBlockOutcome,
}

#[pymethods]
impl PyAccountBlockOutcome {
    /// Account for which the engine inserted the block.
    #[getter]
    fn account_id(&self) -> PyAccountId {
        PyAccountId {
            inner: self.inner.account_id,
        }
    }

    /// Account block inserted into engine state.
    #[getter]
    fn block(&self) -> PyAccountBlock {
        convert_account_block(&self.inner.block)
    }

    fn __repr__(&self) -> String {
        let block = convert_account_block(&self.inner.block).__repr__();
        // identifier(approved): repr is the identifier rendering surface
        format!(
            "AccountBlockOutcome(account_id={}, block={})",
            self.inner.account_id.as_u64(),
            block
        )
    }
}

/// Account-block outcomes for accounts selected by the engine.
#[pyclass(
    name = "AccountBlockOutcomes",
    module = "openpit.pretrade",
    from_py_object
)]
#[derive(Clone)]
struct PyAccountBlockOutcomes {
    inner: openpit::AccountBlockOutcomes,
}

#[pymethods]
impl PyAccountBlockOutcomes {
    /// Newly inserted blocks paired with their affected accounts.
    #[getter]
    fn account_blocks(&self) -> Vec<PyAccountBlockOutcome> {
        self.inner
            .account_blocks
            .iter()
            .cloned()
            .map(|inner| PyAccountBlockOutcome { inner })
            .collect()
    }

    fn __repr__(&self) -> String {
        format!(
            "AccountBlockOutcomes(account_blocks={})",
            self.inner.account_blocks.len()
        )
    }
}

#[pyclass(
    name = "PolicyConfigurationResult",
    module = "openpit.pretrade",
    from_py_object
)]
#[derive(Clone)]
struct PyPolicyConfigurationResult {
    inner: openpit::PolicyConfigurationResult,
}

#[pymethods]
impl PyPolicyConfigurationResult {
    #[getter]
    fn account_blocks(&self) -> Vec<PyAccountBlock> {
        self.inner
            .account_blocks
            .iter()
            .map(convert_account_block)
            .collect()
    }

    fn __repr__(&self) -> String {
        format!(
            "PolicyConfigurationResult(account_blocks={})",
            self.inner.account_blocks.len()
        )
    }
}

#[pyclass(name = "PostTradeResult", module = "openpit.pretrade", from_py_object)]
#[derive(Clone)]
struct PyPostTradeResult {
    inner: PostTradeResult,
}

#[pymethods]
impl PyPostTradeResult {
    #[new]
    #[pyo3(signature = (*, account_blocks = None, account_pnls = None, account_adjustments = None))]
    fn new(
        account_blocks: Option<&Bound<'_, PyAny>>,
        account_pnls: Option<&Bound<'_, PyAny>>,
        account_adjustments: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let blocks = match account_blocks {
            Some(value) => parse_account_block_list(value)?,
            None => Vec::new(),
        };
        let adjustments = match account_adjustments {
            Some(value) => parse_account_adjustment_outcome_list(value)?,
            None => Vec::new(),
        };
        let pnls = match account_pnls {
            Some(value) => parse_account_pnl_outcome_list(value)?,
            None => Vec::new(),
        };
        Ok(Self {
            inner: PostTradeResult {
                account_blocks: blocks,
                account_pnls: pnls,
                account_adjustments: adjustments,
            },
        })
    }

    fn __repr__(&self) -> String {
        format!(
            "PostTradeResult(account_blocks={}, account_pnls={}, account_adjustments={})",
            self.inner.account_blocks.len(),
            self.inner.account_pnls.len(),
            self.inner.account_adjustments.len()
        )
    }

    #[getter]
    fn account_blocks(&self) -> Vec<PyAccountBlock> {
        self.inner
            .account_blocks
            .iter()
            .map(convert_account_block)
            .collect()
    }

    /// Account-level PnL outcomes reported by policies.
    ///
    /// A computed outcome with a nonzero delta changed the ledger; a zero delta
    /// recomputed it without changing it. A halt reason means no authoritative
    /// PnL value is available and it must not be interpreted as zero. SpotFunds
    /// engages the account line only for a realizing fill or a nonzero fee.
    /// Opening, same-direction, and zero-quantity fills without a nonzero fee,
    /// plus zero fees alone, emit no account outcome and require no account
    /// currency or FX for this line. A nonzero fee engages both position and
    /// account rows regardless of fill quantity. SpotFunds emits a halt reason
    /// only when the current report transitions the account accumulator to
    /// halted; later reports omit the unchanged halt.
    #[getter]
    fn account_pnls(&self) -> Vec<PyAccountPnlOutcome> {
        self.inner
            .account_pnls
            .iter()
            .map(convert_account_pnl_outcome)
            .collect()
    }

    #[getter]
    fn account_adjustments(&self) -> Vec<PyAccountAdjustmentOutcome> {
        self.inner
            .account_adjustments
            .iter()
            .map(convert_adjustment_outcome)
            .collect()
    }
}

fn parse_side(value: &str) -> PyResult<Side> {
    match value.trim().to_ascii_lowercase().as_str() {
        "buy" => Ok(Side::Buy),
        "sell" => Ok(Side::Sell),
        other => Err(PyValueError::new_err(format!(
            "invalid side {other:?}; expected 'buy' or 'sell'"
        ))),
    }
}

// Leaf/value parsing and validation source of truth for Python bindings.
// Python layer keeps only structural aggregate checks and delegates value
// semantics to these native parsers/setters.
fn parse_account_id_input(value: &Bound<'_, PyAny>) -> PyResult<AccountId> {
    if let Ok(v) = value.extract::<PyRef<'_, PyAccountId>>() {
        return Ok(v.inner);
    }
    Err(PyTypeError::new_err(
        "account_id must be openpit.param.AccountId",
    ))
}

fn parse_instrument_input(value: &Bound<'_, PyAny>) -> PyResult<Instrument> {
    if let Ok(v) = value.extract::<PyRef<'_, PyInstrument>>() {
        return Ok(v.inner.clone());
    }
    if let Ok(inner) = value.getattr("_inner") {
        if let Ok(v) = inner.extract::<PyRef<'_, PyInstrument>>() {
            return Ok(v.inner.clone());
        }
    }
    let underlying_asset = value
        .getattr("underlying_asset")
        .map_err(|_| PyTypeError::new_err("instrument must be openpit.core.Instrument"))?;
    let settlement_asset = value
        .getattr("settlement_asset")
        .map_err(|_| PyTypeError::new_err("instrument must be openpit.core.Instrument"))?;
    Ok(Instrument::new(
        parse_asset_input(&underlying_asset)?,
        parse_asset_input(&settlement_asset)?,
    ))
}

fn parse_side_input(value: &Bound<'_, PyAny>) -> PyResult<Side> {
    let side = value
        .extract::<String>()
        .map_err(|_| PyTypeError::new_err("side must be a str or openpit.Side"))?;
    parse_side(&side).map_err(|error| PyTypeError::new_err(error.to_string()))
}

fn side_name(value: Side) -> &'static str {
    match value {
        Side::Buy => "BUY",
        Side::Sell => "SELL",
    }
}

fn parse_position_side(value: &str) -> PyResult<PositionSide> {
    match value.trim().to_ascii_lowercase().as_str() {
        "long" => Ok(PositionSide::Long),
        "short" => Ok(PositionSide::Short),
        other => Err(PyValueError::new_err(format!(
            "invalid position side {other:?}; expected 'long' or 'short'"
        ))),
    }
}

fn parse_position_side_input(value: &Bound<'_, PyAny>) -> PyResult<PositionSide> {
    let position_side = value
        .extract::<String>()
        .map_err(|_| PyTypeError::new_err("position_side must be a str or openpit.PositionSide"))?;
    parse_position_side(&position_side).map_err(|error| PyTypeError::new_err(error.to_string()))
}

fn position_side_name(value: PositionSide) -> &'static str {
    match value {
        PositionSide::Long => "LONG",
        PositionSide::Short => "SHORT",
    }
}

fn parse_position_effect(value: &str) -> PyResult<PositionEffect> {
    match value.trim().to_ascii_lowercase().as_str() {
        "open" => Ok(PositionEffect::Open),
        "close" => Ok(PositionEffect::Close),
        other => Err(PyValueError::new_err(format!(
            "invalid position effect {other:?}; expected 'open' or 'close'"
        ))),
    }
}

fn parse_position_effect_input(value: &Bound<'_, PyAny>) -> PyResult<PositionEffect> {
    let position_effect = value.extract::<String>().map_err(|_| {
        PyTypeError::new_err("position_effect must be a str or openpit.PositionEffect")
    })?;
    parse_position_effect(&position_effect).map_err(|error| PyTypeError::new_err(error.to_string()))
}

fn position_effect_name(value: PositionEffect) -> &'static str {
    match value {
        PositionEffect::Open => "OPEN",
        PositionEffect::Close => "CLOSE",
    }
}

fn parse_position_mode(value: &str) -> PyResult<PositionMode> {
    match value.trim().to_ascii_lowercase().as_str() {
        "netting" => Ok(PositionMode::Netting),
        "hedged" => Ok(PositionMode::Hedged),
        other => Err(PyValueError::new_err(format!(
            "invalid position mode {other:?}; expected 'netting' or 'hedged'"
        ))),
    }
}

fn parse_rounding_strategy(value: &str) -> PyResult<RoundingStrategy> {
    match value.trim().to_ascii_lowercase().as_str() {
        "midpointnearesteven" => Ok(RoundingStrategy::MidpointNearestEven),
        "midpointawayfromzero" => Ok(RoundingStrategy::MidpointAwayFromZero),
        "up" => Ok(RoundingStrategy::Up),
        "down" => Ok(RoundingStrategy::Down),
        other => Err(PyValueError::new_err(format!(
            "invalid rounding strategy {other:?}; expected 'MidpointNearestEven', 'MidpointAwayFromZero', 'Up', or 'Down'"
        ))),
    }
}

fn rounding_strategy_name(value: RoundingStrategy) -> &'static str {
    match value {
        RoundingStrategy::MidpointNearestEven => "MidpointNearestEven",
        RoundingStrategy::MidpointAwayFromZero => "MidpointAwayFromZero",
        RoundingStrategy::Up => "Up",
        RoundingStrategy::Down => "Down",
    }
}

fn parse_position_mode_input(value: &Bound<'_, PyAny>) -> PyResult<PositionMode> {
    let mode = value
        .extract::<String>()
        .map_err(|_| PyTypeError::new_err("mode must be a str or openpit.param.PositionMode"))?;
    parse_position_mode(&mode).map_err(|error| PyTypeError::new_err(error.to_string()))
}

fn position_mode_name(value: PositionMode) -> &'static str {
    match value {
        PositionMode::Netting => "netting",
        PositionMode::Hedged => "hedged",
    }
}

fn parse_adjustment_amount_input(value: &Bound<'_, PyAny>) -> PyResult<AdjustmentAmount> {
    if let Ok(value) = value.extract::<PyRef<'_, PyAdjustmentAmount>>() {
        return Ok(value.inner);
    }
    Err(PyTypeError::new_err(
        "value must be openpit.param.AdjustmentAmount",
    ))
}

fn parse_account_adjustment_operation(
    py: Python<'_>,
    value: &Bound<'_, PyAny>,
) -> PyResult<PyAccountAdjustmentOperation> {
    if let Ok(op) = value.extract::<PyAccountAdjustmentBalanceOperation>() {
        return Ok(PyAccountAdjustmentOperation::Balance(Py::new(py, op)?));
    }
    if let Ok(op) = value.extract::<PyAccountAdjustmentPositionOperation>() {
        return Ok(PyAccountAdjustmentOperation::Position(Py::new(py, op)?));
    }
    if let Ok(op) = value.extract::<PyAccountAdjustmentAccountPnlOperation>() {
        return Ok(PyAccountAdjustmentOperation::AccountPnl(Py::new(py, op)?));
    }
    Err(PyTypeError::new_err(concat!(
        "operation must be openpit.core.AccountAdjustmentBalanceOperation, ",
        "openpit.core.AccountAdjustmentPositionOperation, or ",
        "openpit.core.AccountAdjustmentAccountPnlOperation",
    )))
}

fn parse_quantity(value: &str) -> PyResult<Quantity> {
    Quantity::from_str(value).map_err(|error| create_param_error(error.to_string()))
}

fn parse_asset(value: &str) -> PyResult<Asset> {
    Asset::new(value).map_err(|error| PyValueError::new_err(error.to_string()))
}

fn parse_asset_input(value: &Bound<'_, PyAny>) -> PyResult<Asset> {
    if let Ok(value) = value.extract::<String>() {
        return parse_asset(&value);
    }
    Err(PyTypeError::new_err("asset must be a str"))
}

fn parse_monetary_amount_input(field: &str, value: &Bound<'_, PyAny>) -> PyResult<MonetaryAmount> {
    let type_error =
        || PyTypeError::new_err(format!("{field} must be openpit.param.MonetaryAmount"));
    let amount = value.getattr("amount").map_err(|_| type_error())?;
    let currency = value.getattr("currency").map_err(|_| type_error())?;
    Ok(MonetaryAmount {
        amount: parse_fee_input(&amount)?,
        currency: parse_asset_input(&currency)?,
    })
}

fn make_python_monetary_amount<'py>(
    py: Python<'py>,
    value: &MonetaryAmount,
) -> PyResult<Bound<'py, PyAny>> {
    let param = py.import("openpit.param")?;
    let cls = param.getattr("MonetaryAmount")?;
    let amount = Py::new(
        py,
        PyFee {
            inner: value.amount,
        },
    )?;
    cls.call1((amount, value.currency.to_string()))
}

#[pyfunction]
fn _validate_asset(value: &str) -> PyResult<()> {
    parse_asset(value).map(|_| ())
}

fn parse_price(value: &str) -> PyResult<Price> {
    Price::from_str(value).map_err(|error| create_param_error(error.to_string()))
}

fn parse_pnl(value: &str) -> PyResult<Pnl> {
    Pnl::from_str(value).map_err(|error| create_param_error(error.to_string()))
}

fn parse_fee(value: &str) -> PyResult<Fee> {
    Fee::from_str(value).map_err(|error| create_param_error(error.to_string()))
}

fn parse_volume(value: &str) -> PyResult<Volume> {
    Volume::from_str(value).map_err(|error| create_param_error(error.to_string()))
}

fn parse_notional(value: &str) -> PyResult<Notional> {
    Notional::from_str(value).map_err(|error| create_param_error(error.to_string()))
}

fn parse_cash_flow(value: &str) -> PyResult<CashFlow> {
    CashFlow::from_str(value).map_err(|error| create_param_error(error.to_string()))
}

fn parse_position_size(value: &str) -> PyResult<PositionSize> {
    PositionSize::from_str(value).map_err(|error| create_param_error(error.to_string()))
}

fn rust_decimal_to_python_decimal(
    py: Python<'_>,
    value: rust_decimal::Decimal,
) -> PyResult<Py<PyAny>> {
    let decimal_mod = PyModule::import(py, "decimal")?;
    let decimal_cls = decimal_mod.getattr("Decimal")?;
    let text = value.to_string();
    Ok(decimal_cls.call1((text,))?.unbind())
}

fn is_python_decimal(value: &Bound<'_, PyAny>) -> PyResult<bool> {
    let decimal_mod = PyModule::import(value.py(), "decimal")?;
    let decimal_cls = decimal_mod.getattr("Decimal")?;
    value.is_instance(&decimal_cls)
}

fn extract_python_integer(value: &Bound<'_, PyAny>, type_name: &str) -> PyResult<i128> {
    let integer = unsafe {
        Bound::from_owned_ptr_or_err(value.py(), pyo3::ffi::PyNumber_Index(value.as_ptr()))?
    };
    integer.extract::<i128>().map_err(|_| {
        create_param_error(format!(
            "{type_name} integer is outside the core decimal range"
        ))
    })
}

const DECIMAL_ERROR_EXCERPT_LENGTH: usize = 64;

fn parse_python_decimal(
    value: &Bound<'_, PyAny>,
    type_name: &str,
) -> PyResult<rust_decimal::Decimal> {
    let decimal_cls = PyModule::import(value.py(), "decimal")?.getattr("Decimal")?;
    if !value.is_instance(&decimal_cls)? {
        return Err(PyTypeError::new_err(format!(
            "{type_name}.from_decimal expects decimal.Decimal"
        )));
    }

    let finite = decimal_cls
        .call_method1("is_finite", (value,))?
        .extract::<bool>()?;
    let python_text = decimal_cls.call_method1("__str__", (value,))?;
    let text = python_text.extract::<&str>()?;
    let mut excerpt: String = text.chars().take(DECIMAL_ERROR_EXCERPT_LENGTH).collect();
    if excerpt.len() < text.len() {
        excerpt.push_str("...");
    }
    if !finite {
        return Err(create_param_error(format!(
            "{type_name} decimal {excerpt} is not finite"
        )));
    }

    let range_error = || {
        create_param_error(format!(
            "{type_name} decimal {excerpt} exceeds the core decimal range"
        ))
    };
    let negative = text.starts_with('-');
    let mut coefficient = 0_i128;
    let mut fractional_digits = 0_i64;
    let mut fractional = false;
    let mut exponent = 0_i64;
    for (index, byte) in text.bytes().enumerate().skip(usize::from(negative)) {
        match byte {
            b'0'..=b'9' => {
                coefficient = coefficient
                    .checked_mul(10)
                    .and_then(|number| number.checked_add(i128::from(byte - b'0')))
                    .ok_or_else(range_error)?;
                if fractional {
                    fractional_digits = fractional_digits.checked_add(1).ok_or_else(range_error)?;
                }
            }
            b'.' => fractional = true,
            b'E' | b'e' => {
                exponent = text[index + 1..]
                    .parse::<i64>()
                    .map_err(|_| range_error())?;
                break;
            }
            _ => return Err(range_error()),
        }
    }
    let exponent = exponent
        .checked_sub(fractional_digits)
        .ok_or_else(range_error)?;

    let scale = if exponent < 0 {
        exponent
            .checked_neg()
            .and_then(|scale| u32::try_from(scale).ok())
            .ok_or_else(range_error)?
    } else {
        // Skipping zero keeps the fold bounded even for enormous exponents.
        if coefficient != 0 {
            for _ in 0..exponent {
                coefficient = coefficient.checked_mul(10).ok_or_else(range_error)?;
            }
        }
        0
    };
    let mantissa = if negative { -coefficient } else { coefficient };
    rust_decimal::Decimal::try_from_i128_with_scale(mantissa, scale).map_err(|error| {
        create_param_error(format!(
            "{type_name} decimal {excerpt} exceeds the core decimal range: {error}"
        ))
    })
}

fn is_other_decimal_param_type(value: &Bound<'_, PyAny>, expected_type: &str) -> PyResult<bool> {
    let py_type = value.get_type();
    let module_name = py_type.getattr("__module__")?.extract::<String>()?;
    if module_name != "openpit.param" {
        return Ok(false);
    }

    let type_name = py_type.getattr("__name__")?.extract::<String>()?;
    if type_name == expected_type {
        return Ok(false);
    }

    Ok(matches!(
        type_name.as_str(),
        "Quantity" | "Volume" | "Notional" | "Price" | "Pnl" | "Fee" | "CashFlow" | "PositionSize"
    ))
}

fn is_decimal_param_type(value: &Bound<'_, PyAny>) -> PyResult<bool> {
    let py_type = value.get_type();
    let module_name = py_type.getattr("__module__")?.extract::<String>()?;
    if module_name != "openpit.param" {
        return Ok(false);
    }

    let type_name = py_type.getattr("__name__")?.extract::<String>()?;
    Ok(matches!(
        type_name.as_str(),
        "Quantity" | "Volume" | "Notional" | "Price" | "Pnl" | "Fee" | "CashFlow" | "PositionSize"
    ))
}

enum ScalarOperand {
    I64(i64),
    U64(u64),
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
        return Err(create_param_error(
            "integer operand is out of range for i64/u64",
        ));
    }

    if is_python_decimal(value)? {
        return Ok(None);
    }

    if let Ok(number) = value.extract::<f64>() {
        return Ok(Some(ScalarOperand::F64(number)));
    }

    Ok(None)
}

fn parse_leverage_input(value: &Bound<'_, PyAny>) -> PyResult<Leverage> {
    // Python bool is a subclass of int, so True/False would pass as 1/0 here.
    // We explicitly reject bool to avoid silently accepting it as a numeric
    // value.
    if value.extract::<bool>().is_ok() || is_python_decimal(value)? {
        return Err(PyValueError::new_err(
            "leverage must be openpit.param.Leverage, int, or float",
        ));
    }

    if let Ok(value) = value.extract::<PyRef<'_, PyLeverage>>() {
        return Ok(value.inner);
    }

    if let Ok(value) = value.extract::<u16>() {
        return Leverage::from_u16(value).map_err(|error| PyValueError::new_err(error.to_string()));
    }

    if let Ok(value) = value.extract::<f64>() {
        return Leverage::from_f64(value).map_err(|error| PyValueError::new_err(error.to_string()));
    }

    Err(PyValueError::new_err(
        "leverage must be openpit.param.Leverage, int, or float",
    ))
}

macro_rules! define_typed_decimal_input_parser {
    ($fn_name:ident, $py_wrapper:ident, $result_type:ty, $parse_fn:ident, $type_name:literal) => {
        fn $fn_name(value: &Bound<'_, PyAny>) -> PyResult<$result_type> {
            if let Ok(value) = value.extract::<PyRef<'_, $py_wrapper>>() {
                return Ok(value.inner);
            }

            if is_python_decimal(value)? {
                let decimal = parse_python_decimal(value, $type_name)?;
                return $parse_fn(&decimal.to_string());
            }

            let error_message = format!("{0} must be a Decimal, str, int, or float", $type_name);

            if is_other_decimal_param_type(value, $type_name)? {
                return Err(PyTypeError::new_err(error_message));
            }

            if value.extract::<bool>().is_ok() {
                return Err(PyValueError::new_err(error_message));
            }

            if let Ok(text) = value.extract::<String>() {
                return $parse_fn(&text);
            }

            match extract_python_integer(value, $type_name) {
                Ok(number) => return $parse_fn(&number.to_string()),
                Err(error) if error.is_instance_of::<PyTypeError>(value.py()) => {}
                Err(error) => return Err(error),
            }

            if let Ok(number) = value.extract::<f64>() {
                return $parse_fn(&format!("{number}"));
            }

            Err(PyValueError::new_err(error_message))
        }
    };
}

define_typed_decimal_input_parser!(
    parse_quantity_input,
    PyQuantity,
    Quantity,
    parse_quantity,
    "Quantity"
);
define_typed_decimal_input_parser!(parse_price_input, PyPrice, Price, parse_price, "Price");
define_typed_decimal_input_parser!(parse_pnl_input, PyPnl, Pnl, parse_pnl, "Pnl");
define_typed_decimal_input_parser!(parse_fee_input, PyFee, Fee, parse_fee, "Fee");
define_typed_decimal_input_parser!(parse_volume_input, PyVolume, Volume, parse_volume, "Volume");
define_typed_decimal_input_parser!(
    parse_notional_input,
    PyNotional,
    Notional,
    parse_notional,
    "Notional"
);
define_typed_decimal_input_parser!(
    parse_cash_flow_input,
    PyCashFlow,
    CashFlow,
    parse_cash_flow,
    "CashFlow"
);
define_typed_decimal_input_parser!(
    parse_position_size_input,
    PyPositionSize,
    PositionSize,
    parse_position_size,
    "PositionSize"
);

fn parse_trade_amount_input(value: &Bound<'_, PyAny>) -> PyResult<TradeAmount> {
    if let Ok(value) = value.extract::<PyRef<'_, PyTradeAmount>>() {
        return Ok(value.inner);
    }
    Err(PyTypeError::new_err(
        "trade_amount must be openpit.param.TradeAmount",
    ))
}

fn trade_amount_to_python(value: TradeAmount) -> PyTradeAmount {
    PyTradeAmount { inner: value }
}

fn convert_outcome_amount(value: &OutcomeAmount) -> PyOutcomeAmount {
    PyOutcomeAmount {
        delta: value.delta,
        absolute: value.absolute,
    }
}

fn convert_pnl_outcome_amount(value: &PnlOutcomeAmount) -> PyPnlOutcomeAmount {
    PyPnlOutcomeAmount {
        delta: value.delta,
        absolute: value.absolute,
    }
}

fn convert_pnl_halt_reason(value: PnlHaltReason) -> PyPnlHaltReason {
    match value {
        PnlHaltReason::MissingFx => PyPnlHaltReason::MissingFx,
        PnlHaltReason::MissingAccountCurrency => PyPnlHaltReason::MissingAccountCurrency,
        PnlHaltReason::MissingInitialPnl => PyPnlHaltReason::MissingInitialPnl,
        PnlHaltReason::MissingCostBasis => PyPnlHaltReason::MissingCostBasis,
        PnlHaltReason::ArithmeticOverflow => PyPnlHaltReason::ArithmeticOverflow,
    }
}

fn convert_pnl_outcome(value: &PnlOutcome) -> PyPnlOutcome {
    let (pnl, halt_reason) = match value {
        Ok(amount) => (Some(convert_pnl_outcome_amount(amount)), None),
        Err(reason) => (None, Some(convert_pnl_halt_reason(*reason))),
    };
    PyPnlOutcome { pnl, halt_reason }
}

fn convert_account_pnl_outcome(value: &AccountPnlOutcome) -> PyAccountPnlOutcome {
    let (pnl, halt_reason) = match &value.result {
        Ok(amount) => (
            Some(PyPnlOutcomeAmount {
                delta: amount.delta,
                absolute: amount.absolute,
            }),
            None,
        ),
        Err(reason) => (None, Some(convert_pnl_halt_reason(*reason))),
    };
    PyAccountPnlOutcome {
        policy_group_id: value.policy_group_id,
        account_id: value.account_id,
        pnl,
        halt_reason,
    }
}

fn convert_outcome_entry(value: &AccountOutcomeEntry) -> PyAccountOutcomeEntry {
    PyAccountOutcomeEntry {
        asset: value.asset.clone(),
        balance: value.balance.as_ref().map(convert_outcome_amount),
        held: value.held.as_ref().map(convert_outcome_amount),
        incoming: value.incoming.as_ref().map(convert_outcome_amount),
        realized_pnl: value.realized_pnl.as_ref().map(convert_pnl_outcome),
        average_entry_price: value.average_entry_price,
        short_proceeds: value
            .short_proceeds
            .as_ref()
            .map(|proceeds| PyShortProceedsOutcome {
                currency: proceeds.currency.clone(),
                amount: convert_outcome_amount(&proceeds.amount),
            }),
    }
}

fn convert_adjustment_outcome(value: &AccountAdjustmentOutcome) -> PyAccountAdjustmentOutcome {
    PyAccountAdjustmentOutcome {
        policy_group_id: value.policy_group_id,
        entry: convert_outcome_entry(&value.entry),
    }
}

fn convert_reject(reject: &Reject) -> PyReject {
    PyReject {
        code: reject.code.as_str().to_owned(),
        reason: reject.reason.clone(),
        details: reject.details.clone(),
        policy: reject.policy.to_owned(),
        scope: match reject.scope {
            RejectScope::Order => "order",
            RejectScope::Account => "account",
        }
        .to_owned(),
        user_data: reject.user_data as u64,
        mode: reject.mode,
    }
}

fn format_engine_build_error(error: EngineBuildError) -> String {
    match error {
        EngineBuildError::DuplicatePolicyName { name } => {
            format!("duplicate policy name in engine configuration: {name}")
        }
        _ => error.to_string(),
    }
}

#[pymodule]
fn _openpit(py: Python<'_>, module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("RejectError", py.get_type::<RejectError>())?;
    module.add("ParamError", py.get_type::<ParamError>())?;
    module.add("MarketDataError", py.get_type::<MarketDataError>())?;
    module.add("UnknownInstrument", py.get_type::<UnknownInstrument>())?;
    module.add("QuoteUnavailable", py.get_type::<QuoteUnavailable>())?;
    module.add("QuoteExpired", py.get_type::<QuoteExpired>())?;
    module.add("AlreadyRegistered", py.get_type::<AlreadyRegistered>())?;
    module.add("RegistrationError", py.get_type::<RegistrationError>())?;
    module.add("UnknownInstrumentId", py.get_type::<UnknownInstrumentId>())?;
    module.add(
        "ReferenceBookRegistrationError",
        py.get_type::<ReferenceBookRegistrationError>(),
    )?;
    module.add(
        "UnknownReferenceBookInstrumentId",
        py.get_type::<UnknownReferenceBookInstrumentId>(),
    )?;
    module.add(
        "AccountGroupRegistrationError",
        py.get_type::<AccountGroupRegistrationError>(),
    )?;
    module.add("AccountBlockError", py.get_type::<AccountBlockError>())?;
    module.add(
        "PolicyConfigureError",
        py.get_type::<PolicyConfigureError>(),
    )?;
    module.add_class::<PyConfigureErrorKind>()?;
    module.add(
        "_ROUNDING_STRATEGY_DEFAULT",
        rounding_strategy_name(RoundingStrategy::DEFAULT),
    )?;
    module.add(
        "_ROUNDING_STRATEGY_BANKER",
        rounding_strategy_name(RoundingStrategy::BANKER),
    )?;
    module.add(
        "_ROUNDING_STRATEGY_CONSERVATIVE_PROFIT",
        rounding_strategy_name(RoundingStrategy::CONSERVATIVE_PROFIT),
    )?;
    module.add(
        "_ROUNDING_STRATEGY_CONSERVATIVE_LOSS",
        rounding_strategy_name(RoundingStrategy::CONSERVATIVE_LOSS),
    )?;
    module.add("_DEFAULT_POLICY_GROUP_ID", DEFAULT_POLICY_GROUP_ID.value())?;
    module.add("_LEVERAGE_SCALE", Leverage::SCALE)?;
    module.add("_LEVERAGE_MIN", Leverage::MIN)?;
    module.add("_LEVERAGE_MAX", Leverage::MAX)?;
    module.add("_LEVERAGE_STEP", Leverage::STEP)?;
    module.add_function(wrap_pyfunction!(_validate_asset, module)?)?;
    module.add_function(wrap_pyfunction!(_check_review_rule_level, module)?)?;
    module.add_function(wrap_pyfunction!(
        _reject_code_is_evaluation_failure,
        module
    )?)?;
    module.add_class::<PyAccountId>()?;
    module.add_class::<PyAccountGroupId>()?;
    module.add_class::<PyQuantity>()?;
    module.add_class::<PyPrice>()?;
    module.add_class::<PyTrade>()?;
    module.add_class::<PyPnl>()?;
    module.add_class::<PyFee>()?;
    module.add_class::<PyVolume>()?;
    module.add_class::<PyNotional>()?;
    module.add_class::<PyCashFlow>()?;
    module.add_class::<PyPositionSize>()?;
    module.add_class::<PyInstrumentId>()?;
    module.add_class::<PySettlementUnit>()?;
    module.add_class::<PySettlementLag>()?;
    module.add_class::<PySettlementScheme>()?;
    module.add_class::<PyReferenceBook>()?;
    module.add_class::<PyQuoteTtl>()?;
    module.add_class::<PyQuote>()?;
    module.add_class::<PyQuoteResolution>()?;
    module.add_class::<PyMarketDataService>()?;
    module.add_class::<PyMarketDataBuilder>()?;
    module.add_class::<PyTradeAmount>()?;
    module.add_class::<PyAdjustmentAmount>()?;
    module.add_class::<PyAccountAdjustmentShortProceeds>()?;
    module.add_class::<PyLeverage>()?;
    module.add_class::<PyEngine>()?; // "Engine"
    module.add_class::<PyAccounts>()?;
    module.add_class::<PyConfigurator>()?;
    module.add_class::<PyReject>()?;
    module.add_class::<PyAccountBlock>()?;
    module.add_class::<PyAccountBlockOutcome>()?;
    module.add_class::<PyAccountBlockOutcomes>()?;
    module.add_class::<PyPolicyConfigurationResult>()?;
    module.add_class::<PyStartPreTradeResult>()?;
    module.add_class::<PyExecuteResult>()?;
    module.add_class::<PyAccountAdjustmentBatchResult>()?;
    module.add_class::<PyOutcomeAmount>()?;
    module.add_class::<PyPnlOutcomeAmount>()?;
    module.add_class::<PyPnlHaltReason>()?;
    module.add_class::<PyPnlOutcome>()?;
    module.add_class::<PyAccountPnlOutcome>()?;
    module.add_class::<PyShortProceedsOutcome>()?;
    module.add_class::<PyAccountOutcomeEntry>()?;
    module.add_class::<PyAccountAdjustmentOutcome>()?;
    module.add_class::<PyEngineBuilder>()?;
    module.add_class::<PySyncedEngineBuilder>()?;
    module.add_class::<PyReadyEngineBuilder>()?;
    module.add_class::<PyInstrument>()?;
    module.add_class::<PyOrderOperation>()?;
    module.add_class::<PyOrderPosition>()?;
    module.add_class::<PyOrderMargin>()?;
    module.add_class::<PyOrderReview>()?;
    module.add_class::<PyOrder>()?;
    module.add_class::<PyRequest>()?;
    module.add_class::<PyReservation>()?;
    module.add_class::<PyDropCopyResult>()?;
    module.add_class::<PyDropCopyOperation>()?;
    module.add_class::<PyPreTradeDryRunReport>()?;
    module.add_class::<PyExecutionReportOperation>()?;
    module.add_class::<PyFinancialImpact>()?;
    module.add_class::<PyExecutionReportFillDetails>()?;
    module.add_class::<PyExecutionReportPositionImpact>()?;
    module.add_class::<PyExecutionReport>()?;
    module.add_class::<PyAccountAdjustmentAmount>()?;
    module.add_class::<PyAccountAdjustmentBalanceOperation>()?;
    module.add_class::<PyAccountAdjustmentPositionOperation>()?;
    module.add_class::<PyAccountAdjustmentAccountPnlOperation>()?;
    module.add_class::<PyAccountAdjustmentBounds>()?;
    module.add_class::<PyAccountAdjustment>()?;
    module.add_class::<PyPostTradeResult>()?;
    module.add_class::<PyPreTradeLock>()?;
    module.add_class::<PyOrderSizeLimit>()?;
    module.add_class::<PyPreTradeContext>()?;
    module.add_class::<PyAccountAdjustmentContext>()?;
    module.add_class::<PyPostTradeContext>()?;
    module.add_class::<PyAccountControl>()?;
    Ok(())
}

#[cfg(test)]
mod field_access_tests {
    use super::*;
    use openpit::{
        HasAccountId, HasFee, HasInstrument, HasPnl, HasSide, HasTradeAmount,
        RequestFieldAccessError,
    };
    use pyo3::types::PyList;
    use std::sync::Once;

    fn ensure_python_initialized() {
        static INIT: Once = Once::new();
        INIT.call_once(|| {
            Python::initialize();
            // PyO3 embeds the interpreter against the base CPython install,
            // and the embedded binary has no `pyvenv.cfg`, so `site` never
            // resolves a venv prefix. As a result the `site-packages` of the
            // environment `maturin develop` installed into (and the `.pth`
            // that puts the editable `openpit` package on the path) are
            // absent from the embedded `sys.path`. Query that environment's
            // interpreter for its effective `sys.path` and prepend the
            // missing entries so `import openpit` resolves.
            if let Err(error) = Python::attach(prepend_venv_sys_path) {
                panic!("failed to configure venv sys.path for embedded python: {error}");
            }
        });
    }

    fn prepend_venv_sys_path(py: Python<'_>) -> PyResult<()> {
        // `maturin develop` installs into the environment VIRTUAL_ENV names.
        let venv = option_env!("VIRTUAL_ENV").ok_or_else(|| {
            PyRuntimeError::new_err(
                "VIRTUAL_ENV was unset at build time: build the tests in the \
                 environment `maturin develop` installed openpit into",
            )
        })?;
        let interpreter = if cfg!(windows) {
            std::path::Path::new(venv)
                .join("Scripts")
                .join("python.exe")
        } else {
            std::path::Path::new(venv).join("bin").join("python")
        };
        let output = std::process::Command::new(&interpreter)
            .args(["-c", "import sys; print('\\n'.join(sys.path))"])
            .output()
            .map_err(|error| {
                PyRuntimeError::new_err(format!(
                    "failed to run venv interpreter {interpreter:?}: {error}"
                ))
            })?;
        if !output.status.success() {
            return Err(PyRuntimeError::new_err(format!(
                "venv interpreter {interpreter:?} exited with {}: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr),
            )));
        }
        let venv_path = String::from_utf8_lossy(&output.stdout);

        let sys = py.import("sys")?;
        let path = sys.getattr("path")?.cast_into::<PyList>()?;
        let existing: Vec<String> = path.extract()?;
        // Preserve the venv ordering while prepending only entries that are
        // not already present, so the editable package directory wins without
        // duplicating the embedded interpreter's own search paths.
        for entry in venv_path.lines().rev() {
            let entry = entry.trim();
            if entry.is_empty() || existing.iter().any(|present| present == entry) {
                continue;
            }
            path.insert(0, entry)?;
        }
        Ok(())
    }

    fn order_without_operation() -> Order {
        ensure_python_initialized();
        Python::attach(|py| {
            openpit_interop::RequestWithPayload::new(
                openpit_interop::Order {
                    operation: OrderOperationAccess::Absent,
                    position: OrderPositionAccess::Absent,
                    margin: OrderMarginAccess::Absent,
                    review: OrderReviewAccess::Absent,
                },
                py.None(),
            )
        })
    }

    fn report_without_groups() -> ExecutionReport {
        ensure_python_initialized();
        Python::attach(|py| {
            openpit_interop::RequestWithPayload::new(
                openpit_interop::ExecutionReport {
                    operation: ExecutionReportOperationAccess::Absent,
                    financial_impact: FinancialImpactAccess::Absent,
                    fill: ExecutionReportFillAccess::Absent,
                    position_impact: ExecutionReportPositionImpactAccess::Absent,
                },
                py.None(),
            )
        })
    }

    #[test]
    fn python_order_instrument_returns_err_when_operation_absent() {
        let order = order_without_operation();
        assert_eq!(
            order.instrument(),
            Err(RequestFieldAccessError::new("operation.instrument"))
        );
    }

    #[test]
    fn python_order_side_returns_err_when_operation_absent() {
        let order = order_without_operation();
        assert_eq!(
            order.side(),
            Err(RequestFieldAccessError::new("operation.side"))
        );
    }

    #[test]
    fn python_order_account_id_returns_err_when_operation_absent() {
        let order = order_without_operation();
        assert_eq!(
            order.account_id(),
            Err(RequestFieldAccessError::new("operation.account_id"))
        );
    }

    #[test]
    fn python_order_trade_amount_returns_err_when_operation_absent() {
        let order = order_without_operation();
        assert_eq!(
            order.trade_amount(),
            Err(RequestFieldAccessError::new("operation.trade_amount"))
        );
    }

    #[test]
    fn python_report_instrument_returns_err_when_operation_absent() {
        let report = report_without_groups();
        assert_eq!(
            report.instrument(),
            Err(RequestFieldAccessError::new("operation.instrument"))
        );
    }

    #[test]
    fn python_report_pnl_returns_err_when_financial_impact_absent() {
        let report = report_without_groups();
        assert_eq!(
            report.pnl(),
            Err(RequestFieldAccessError::new("financial_impact.pnl"))
        );
    }

    #[test]
    fn python_report_fee_returns_err_when_financial_impact_absent() {
        let report = report_without_groups();
        assert_eq!(
            report.fee(),
            Err(RequestFieldAccessError::new("financial_impact.fee"))
        );
    }

    #[test]
    fn python_engine_end_to_end_covers_python_adapter_paths() {
        ensure_python_initialized();
        Python::attach(|py| -> PyResult<()> {
            let policy_module = PyModule::from_code(
                py,
                cr#"
from types import SimpleNamespace

class StartCheck:
    def __init__(self):
        self.name = "PythonAdmissionCheck"

    def check_pre_trade_start(self, ctx, order):
        return None

    def perform_pre_trade_check(self, ctx, order):
        return SimpleNamespace(rejects=[], mutations=[])

    def apply_execution_report(self, ctx, report):
        return False

    def apply_account_adjustment(self, ctx, account_id, adjustment):
        return SimpleNamespace(rejects=[], mutations=[], account_adjustments=[], account_blocks=[])

class ExecutionCheck:
    def __init__(self):
        self.name = "PythonExecutionCheck"

    def check_pre_trade_start(self, ctx, order):
        return None

    def perform_pre_trade_check(self, ctx, order):
        mutation = SimpleNamespace(commit=lambda: None, rollback=lambda: None)
        return SimpleNamespace(rejects=[], mutations=[mutation])

    def apply_execution_report(self, ctx, report):
        return False

    def apply_account_adjustment(self, ctx, account_id, adjustment):
        return SimpleNamespace(rejects=[], mutations=[], account_adjustments=[], account_blocks=[])

class AdjustmentCheck:
    def __init__(self):
        self.name = "PythonAccountCheck"

    def check_pre_trade_start(self, ctx, order):
        return None

    def perform_pre_trade_check(self, ctx, order):
        return SimpleNamespace(rejects=[], mutations=[])

    def apply_execution_report(self, ctx, report):
        return False

    def apply_account_adjustment(self, ctx, account_id, adjustment):
        return SimpleNamespace(rejects=[], mutations=[], account_adjustments=[], account_blocks=[])
"#,
                c"test_python_policies.py",
                c"test_python_policies",
            )?;

            let start_check = policy_module.getattr("StartCheck")?.call0()?;
            let execution_check = policy_module.getattr("ExecutionCheck")?.call0()?;
            let adjustment_check = policy_module.getattr("AdjustmentCheck")?.call0()?;

            let builder = PyReadyEngineBuilder::new(PySyncPolicy::None);

            let ov_policy = make_order_validation_start_check(DEFAULT_POLICY_GROUP_ID);
            builder.add_policy(ov_policy, openpit::PolicyInstance::default())?;

            let policies_module = py.import("openpit.pretrade.policies")?;
            let pnl_lower_bound = Py::new(
                py,
                PyPnl {
                    inner: Pnl::from_str("-500").expect("pnl must be valid"),
                },
            )?;
            let pnl_barrier_kwargs = PyDict::new(py);
            pnl_barrier_kwargs.set_item("settlement_asset", "USD")?;
            pnl_barrier_kwargs.set_item("lower_bound", pnl_lower_bound)?;
            let pnl_barrier_obj = policies_module
                .getattr("PnlBoundsBrokerBarrier")?
                .call((), Some(&pnl_barrier_kwargs))?;
            let (brokers, accounts) = parse_pnl_killswitch_barriers(&[pnl_barrier_obj], &[])?;
            let pnl_policy = builder.with_storage_builder(|storage_builder| {
                make_pnl_killswitch_policy(
                    storage_builder,
                    DEFAULT_POLICY_GROUP_ID,
                    brokers,
                    accounts,
                )
            })?;
            builder
                .add_configurable_pnl_killswitch(pnl_policy, openpit::PolicyInstance::default())?;

            let window_kwargs = PyDict::new(py);
            window_kwargs.set_item("milliseconds", 1_000)?;
            let window = py
                .import("datetime")?
                .getattr("timedelta")?
                .call((), Some(&window_kwargs))?;
            let rate_limit = policies_module.getattr("RateLimit")?.call1((100, window))?;
            let rl_barrier_obj = policies_module
                .getattr("RateLimitBrokerBarrier")?
                .call1((rate_limit,))?;
            let barriers = parse_rate_limit_barriers(vec![rl_barrier_obj], vec![], vec![], vec![])?;
            let rl_policy = builder.with_storage_builder(|storage_builder| {
                make_rate_limit_policy(storage_builder, DEFAULT_POLICY_GROUP_ID, barriers)
            })?;
            builder.add_configurable_rate_limit(rl_policy, openpit::PolicyInstance::default())?;

            let size_limit = PyOrderSizeLimit {
                max_quantity: Some("1000".to_owned()),
                max_notional: Some("1000000".to_owned()),
            };
            let size_limit_py = Py::new(py, size_limit)?;
            let sl_policy = make_order_size_limit_policy(
                DEFAULT_POLICY_GROUP_ID,
                None,
                vec![(size_limit_py.bind(py).borrow(), "USD".to_owned())],
                vec![],
            )?;
            builder
                .add_configurable_order_size_limit(sl_policy, openpit::PolicyInstance::default())?;
            builder.push_policy(&start_check, openpit::PolicyInstance::default())?;
            builder.push_policy(&execution_check, openpit::PolicyInstance::default())?;
            builder.push_policy(&adjustment_check, openpit::PolicyInstance::default())?;

            let engine = builder.build()?;

            let operation = Py::new(
                py,
                PyOrderOperation {
                    underlying_asset: Some(Asset::new("AAPL").expect("asset code must be valid")),
                    settlement_asset: Some(Asset::new("USD").expect("asset code must be valid")),
                    account_id: Some(AccountId::from_u64(99224416)),
                    side: Some(Side::Buy),
                    trade_amount: Some(TradeAmount::Quantity(
                        Quantity::from_str("1").expect("quantity must be valid"),
                    )),
                    price: Some(Price::from_str("100").expect("price must be valid")),
                },
            )?;
            let order = Py::new(
                py,
                PyOrder {
                    operation: Some(operation),
                    position: None,
                    margin: None,
                    review: None,
                },
            )?;

            let start_result = engine.start_pre_trade(py, order.bind(py).clone().into_any())?;
            assert!(start_result.ok());

            let request = start_result.request(py).expect("request must be present");
            let execute_result = request.bind(py).borrow().execute(py)?;
            assert!(execute_result.ok());

            let reservation = execute_result
                .reservation(py)
                .expect("reservation must be present");
            {
                let reservation_ref = reservation.bind(py).borrow();
                let reservation_borrow = reservation_ref.inner.borrow();
                let lock = reservation_borrow
                    .as_ref()
                    .expect("reservation must exist")
                    .lock();
                assert!(lock.entries().next().is_none());
            }
            reservation.bind(py).borrow().commit()?;

            let report_operation = Py::new(
                py,
                PyExecutionReportOperation {
                    underlying_asset: Some(Asset::new("AAPL").expect("asset code must be valid")),
                    settlement_asset: Some(Asset::new("USD").expect("asset code must be valid")),
                    account_id: Some(AccountId::from_u64(99224416)),
                    side: Some(Side::Buy),
                },
            )?;
            let report_impact = Py::new(
                py,
                PyFinancialImpact {
                    pnl: Pnl::from_str("1").expect("pnl must be valid"),
                    fee: Fee::from_str("0").expect("fee must be valid"),
                },
            )?;
            let report = Py::new(
                py,
                PyExecutionReport {
                    operation: Some(report_operation),
                    financial_impact: Some(report_impact),
                    fill: None,
                    position_impact: None,
                },
            )?;
            let _ = engine.apply_execution_report(py, &report.bind(py).clone().into_any())?;

            let adjustment = Py::new(
                py,
                PyAccountAdjustment {
                    operation: None,
                    amount: None,
                    bounds: None,
                },
            )?;
            let account_id = Py::new(
                py,
                PyAccountId {
                    inner: AccountId::from_u64(99224416),
                },
            )?;
            let adjustments = PyList::new(py, [adjustment.bind(py).clone().into_any()])?;
            let batch = engine.apply_account_adjustment(
                py,
                &account_id.bind(py).clone().into_any(),
                &adjustments.into_any(),
            )?;
            assert_eq!(batch.failed_index(), None);
            assert!(batch.rejects().is_empty());

            Ok(())
        })
        .expect("python adapter flow must succeed");
    }
}
