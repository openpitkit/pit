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

//! Pre-trade flow result handles and the post-trade result.
//!
//! The two-stage flow is reproduced exactly: `startPreTrade` yields a
//! [`JsStartResult`] carrying a single-use [`JsRequest`]; `request.execute()`
//! yields a [`JsExecuteResult`] carrying a single-use [`JsReservation`]; the
//! reservation is committed or rolled back exactly once. `applyDropCopy`
//! repeats that shape with a [`JsDropCopyResult`] carrying a single-use
//! [`JsDropCopyOperation`]. Single-use handles share their core value through
//! an `Rc<RefCell<Option<..>>>` and throw `LifecycleError` on reuse.

use std::{cell::RefCell, rc::Rc};

use js_sys::Array;
use openpit::param::AccountId;
use openpit::pretrade::{
    DropCopyOperation, PreTradeDryRunReport, PreTradeRequest, PreTradeReservation, Reject, Rejects,
};
use openpit::{AccountAdjustmentBatchError, AccountAdjustmentBatchResult, PostTradeResult};
use wasm_bindgen::convert::TryFromJsValue;
use wasm_bindgen::prelude::*;

use crate::context::LifecycleToken;
use crate::domain::extract_cloned_wrapper;
use crate::engine::Order;
use crate::error::{make_error, ErrorKind};
use crate::lock::JsLock;
use crate::outcome::{JsAccountAdjustmentOutcome, JsAccountPnlOutcome};
use crate::param::ids::JsAccountId;
use crate::policy::CallbackErrorScope;
use crate::reject::{JsAccountBlock, JsReject};

type SharedRequest = Rc<RefCell<Option<(PreTradeRequest<Order>, LifecycleToken)>>>;
type SharedReservation = Rc<RefCell<Option<(PreTradeReservation, LifecycleToken)>>>;
type SharedDropCopyOperation = Rc<RefCell<Option<(DropCopyOperation, LifecycleToken)>>>;

/// Maps core rejects or review marks to binding records.
fn convert_rejects(rejects: &[Reject]) -> Vec<JsReject> {
    rejects.iter().map(JsReject::from_core).collect()
}

/// Maps a core outcome slice to an array of binding outcomes.
fn convert_outcomes(
    outcomes: &[openpit::AccountAdjustmentOutcome],
) -> Vec<JsAccountAdjustmentOutcome> {
    outcomes
        .iter()
        .map(JsAccountAdjustmentOutcome::from_core)
        .collect()
}

/// Builds the error raised when a single-use handle is reused.
fn lifecycle_error(message: &str) -> JsValue {
    make_error(ErrorKind::Lifecycle, message, None)
}

// ─── StartResult ─────────────────────────────────────────────────────────────

/// Outcome of `engine.startPreTrade`.
///
/// On success `ok` is `true` and `request` is a single-use `Request`; on
/// rejection `ok` is `false` and `rejects` is non-empty.
#[wasm_bindgen(js_name = StartResult)]
pub struct JsStartResult {
    request: Option<JsRequest>,
    rejects: Vec<JsReject>,
    reviews: Vec<JsReject>,
}

#[wasm_bindgen(js_class = StartResult)]
impl JsStartResult {
    /// Whether the start stage had no rejects. A non-empty `reviews` means
    /// the order needs a human decision before it can be sent. Inspect the
    /// execute result as well because the main stage can add marks.
    #[wasm_bindgen(getter, js_name = ok)]
    pub fn ok(&self) -> bool {
        self.rejects.is_empty()
    }

    /// The shared single-use request, or `undefined` on rejection.
    ///
    /// Repeated reads return handles sharing the same one-shot lifecycle.
    #[wasm_bindgen(getter, js_name = request)]
    pub fn request(&self) -> Option<JsRequest> {
        self.request.clone()
    }

    /// The rejects, empty on success.
    #[wasm_bindgen(getter, js_name = rejects)]
    pub fn rejects(&self) -> Vec<JsReject> {
        self.rejects.clone()
    }

    /// Start-stage marks. A non-empty array requires a human decision before
    /// sending the order. Inspect the execute result for the final marks.
    #[wasm_bindgen(getter, js_name = reviews)]
    pub fn reviews(&self) -> Vec<JsReject> {
        self.reviews.clone()
    }
}

impl JsStartResult {
    /// Builds an accepted start result wrapping the request handle.
    pub(crate) fn accepted(request: PreTradeRequest<Order>, lifecycle: LifecycleToken) -> Self {
        let reviews = convert_rejects(request.reviews());
        Self {
            request: Some(JsRequest::new(request, lifecycle)),
            rejects: Vec::new(),
            reviews,
        }
    }

    /// Builds a rejected start result from the core rejects.
    pub(crate) fn rejected(rejects: &Rejects) -> Self {
        Self {
            request: None,
            rejects: convert_rejects(rejects),
            reviews: Vec::new(),
        }
    }
}

// ─── ExecuteResult ───────────────────────────────────────────────────────────

/// Outcome of `request.execute()` or `engine.executePreTrade`.
///
/// On success `ok` is `true` and `reservation` is a single-use `Reservation`;
/// on rejection `ok` is `false` and `rejects` is non-empty.
#[wasm_bindgen(js_name = ExecuteResult)]
pub struct JsExecuteResult {
    reservation: Option<JsReservation>,
    rejects: Vec<JsReject>,
    reviews: Vec<JsReject>,
}

#[wasm_bindgen(js_class = ExecuteResult)]
impl JsExecuteResult {
    /// Whether the order had no rejects. Check `reviews` before sending.
    /// A non-empty array requires a human decision even when `ok` is true.
    #[wasm_bindgen(getter, js_name = ok)]
    pub fn ok(&self) -> bool {
        self.rejects.is_empty()
    }

    /// The shared single-use reservation, or `undefined` on rejection.
    ///
    /// Repeated reads return handles sharing the same one-shot lifecycle.
    #[wasm_bindgen(getter, js_name = reservation)]
    pub fn reservation(&self) -> Option<JsReservation> {
        self.reservation.clone()
    }

    /// The rejects, empty on success.
    #[wasm_bindgen(getter, js_name = rejects)]
    pub fn rejects(&self) -> Vec<JsReject> {
        self.rejects.clone()
    }

    /// Marks from the stages that ran. A non-empty array requires a human
    /// decision before sending. Commit the reservation now and leave the order
    /// unsent. On approval, rerun with `review.confirmed` and add
    /// `review.alreadyHeld` only if Spot Funds kept its own hold in the
    /// committed review.
    /// See `Reservation.reviews()` for the lifecycle.
    #[wasm_bindgen(getter, js_name = reviews)]
    pub fn reviews(&self) -> Vec<JsReject> {
        self.reviews.clone()
    }
}

impl JsExecuteResult {
    /// Builds an accepted execute result wrapping the reservation handle.
    pub(crate) fn accepted(reservation: PreTradeReservation, lifecycle: LifecycleToken) -> Self {
        let reviews = convert_rejects(reservation.reviews());
        Self {
            reservation: Some(JsReservation::new(reservation, lifecycle)),
            rejects: Vec::new(),
            reviews,
        }
    }

    /// Builds a rejected execute result from the core rejects.
    pub(crate) fn rejected(rejects: &Rejects) -> Self {
        Self {
            reservation: None,
            rejects: convert_rejects(rejects),
            reviews: Vec::new(),
        }
    }
}

// ─── Request ─────────────────────────────────────────────────────────────────

/// Single-use deferred handle returned by a successful start stage.
///
/// `execute()` runs the main stage and consumes the handle; a second call
/// throws `LifecycleError`.
#[wasm_bindgen(js_name = Request)]
#[derive(Clone)]
pub struct JsRequest {
    inner: SharedRequest,
    callback_scope_id: u64,
}

#[wasm_bindgen(js_class = Request)]
impl JsRequest {
    /// Returns the start-stage marks. A non-empty array requires a human
    /// decision before sending. Inspect the execute result for the final marks.
    ///
    /// # Errors
    ///
    /// Throws `LifecycleError` when the request has already been executed or
    /// its owning engine is re-entered from one of its callbacks.
    #[wasm_bindgen(js_name = reviews)]
    pub fn reviews(&self) -> Result<Vec<JsReject>, JsValue> {
        CallbackErrorScope::ensure_callable(self.callback_scope_id)?;
        let request = self.inner.borrow();
        let (request, _) = request
            .as_ref()
            .ok_or_else(|| lifecycle_error("request has already been executed"))?;
        Ok(convert_rejects(request.reviews()))
    }

    /// Runs the main stage and returns a [`JsExecuteResult`].
    ///
    /// If discarding a review instance's tentative state fails, returns a
    /// rejected `ExecuteResult` with policy "Engine", scope "order", code
    /// "SystemUnavailable", and reason "review rollback failed", instead of
    /// throwing for the rollback callback. The engine kill switch is armed and
    /// later policies still ran. A policy callback exception in the same call
    /// still wins: `PolicyCallbackError` carries its original value as `cause`.
    /// Other mutation rollback failures, including ordinary reject
    /// compensation, still throw `PolicyCallbackError` with the original value
    /// and type preserved in `cause`, unless a review rollback in the same call
    /// also failed: then the full reject list is returned and nothing is
    /// thrown.
    ///
    /// This identity is the engine's reserved report. A custom policy emitting
    /// it is treated as the engine: a mutation rollback exception parked in
    /// the same call is then not thrown.
    ///
    /// # Errors
    ///
    /// Throws `LifecycleError` when the request has already been executed or
    /// this request's owning engine is re-entered from one of its callbacks.
    /// Throws `PolicyCallbackError` on other callback failures. A malformed
    /// return has a `TypeError` cause for a missing field, wrong type, or a
    /// fractional or non-finite money number, `RangeError` for an invalid
    /// scope, mode, other numeric bound, or a money integer beyond the safe
    /// range, `ParamError` for an invalid domain value, or `AssetError` for an
    /// invalid asset.
    #[wasm_bindgen(js_name = execute)]
    pub fn execute(&self) -> Result<JsExecuteResult, JsValue> {
        let callback_scope = CallbackErrorScope::capture(self.callback_scope_id)?;
        let (request, lifecycle) = self
            .inner
            .borrow_mut()
            .take()
            .ok_or_else(|| lifecycle_error("request has already been executed"))?;
        let (result, failure) = match request.execute() {
            Ok(reservation) => (
                JsExecuteResult::accepted(reservation, lifecycle.clone()),
                callback_scope.finish(),
            ),
            Err(rejects) => {
                lifecycle.invalidate();
                (
                    JsExecuteResult::rejected(&rejects),
                    callback_scope.finish_execute(&rejects),
                )
            }
        };
        if let Some(failure) = failure {
            return Err(failure.into_error(JsValue::UNDEFINED));
        }
        Ok(result)
    }
}

impl JsRequest {
    /// Wraps a core pre-trade request handle.
    fn new(inner: PreTradeRequest<Order>, lifecycle: LifecycleToken) -> Self {
        let callback_scope_id = lifecycle.callback_scope_id();
        Self {
            inner: Rc::new(RefCell::new(Some((inner, lifecycle)))),
            callback_scope_id,
        }
    }
}

impl Drop for JsRequest {
    fn drop(&mut self) {
        let Some(inner) = Rc::get_mut(&mut self.inner) else {
            return;
        };
        if let Some((request, lifecycle)) = inner.get_mut().take() {
            lifecycle.invalidate();
            drop(request);
        }
    }
}

// ─── Reservation ─────────────────────────────────────────────────────────────

/// Single-use handle for reserved pre-trade state.
///
/// `lock()`, `accountAdjustments()`, and `reviews()` may be read while the
/// reservation is live. `commit()` and `rollback()` each consume the handle;
/// calling either a second time (or after the other) throws `LifecycleError`.
///
/// A mutation finalizer - a `Mutation` commit or rollback callback - has no
/// right to fail: the decision is already made and the state it finalizes was
/// applied eagerly. One that throws anyway never stops the batch, and it is
/// reported on two independent channels. The throw reaches this caller as
/// `PolicyCallbackError` once every remaining callback has run. Separately the
/// engine arms its kill switch, because its own bookkeeping is now in an
/// unknown state; every `Mutation` registered from JavaScript belongs to a
/// custom policy whose state reach the engine cannot bound, so **every**
/// account is blocked, not only this order's. That block is not reported here:
/// it surfaces when the next pre-trade call is rejected with
/// `SystemUnavailable`, and an operator clears it with
/// `engine.accounts().unblockAll()`.
#[wasm_bindgen(js_name = Reservation)]
#[derive(Clone)]
pub struct JsReservation {
    inner: SharedReservation,
    callback_scope_id: u64,
}

#[wasm_bindgen(js_class = Reservation)]
impl JsReservation {
    /// Returns the marks from the stages that ran. A non-empty array requires
    /// a human decision before sending. Leave the order unsent and call
    /// `commit()` immediately. The reservation retains holds only when every
    /// mark is `ReviewWithHold`.
    /// A policy instance registered in a review mode that marked the order in
    /// its main-stage check retains none of its own. Save the first run's
    /// `lock()` before committing.
    /// `review.alreadyHeld` asserts Spot Funds' own hold. Spot Funds kept it
    /// only when every mark of that first run is with-hold and no Spot Funds
    /// instance registered in a review mode marked the order. On approval,
    /// rerun with `review.confirmed`, and also set `review.alreadyHeld` only if
    /// Spot Funds kept its hold. Otherwise the rerun carries `review.confirmed`
    /// only.
    /// With `review.alreadyHeld`, Spot Funds runs every check against the
    /// current balance with this order's own hold given back, writes nothing,
    /// and adds no prices to the rerun's lock. For a market order, this run
    /// prices the hold it gives back, so a price move since the first run
    /// shifts that amount. Keep a clean rerun's reservation until sending, and
    /// call `commit()` once the venue accepts the order. If it is not sent or
    /// the venue does not accept it, call `rollback()` and, if Spot Funds kept
    /// its hold in the review, release that hold as described below.
    ///
    /// Once an already-held rerun is committed, for each report of the order
    /// use the rerun's lock supplemented with the first run's Spot Funds
    /// prices. Read each Spot Funds group's prices with `Lock.pricesOf()` and
    /// append them with `Lock.pushMany()`. Merging the whole first lock would
    /// duplicate prices for groups recorded in both runs. If Spot Funds is the
    /// only policy that locks prices, use the first lock directly. Passing only
    /// the rerun's lock blocks the account with `MissingRequiredField`.
    ///
    /// Once a review in which Spot Funds kept its hold is committed, only a
    /// final cancel execution report carrying the remaining reserved quantity
    /// releases that hold. Send it whenever the order ends without a committed
    /// rerun: the reviewer rejects it, the rerun rejects it, or the rerun is
    /// rolled back because the order is not sent or the venue does not accept
    /// it.
    /// That report carries the first run's lock. Rolling back or rejecting the
    /// rerun does not touch the first run's hold.
    /// A without-hold review of a first run holds nothing and needs no cancel
    /// report.
    /// When a Spot Funds instance registered in a review mode marked the order
    /// in a first run, that instance holds nothing, and a final cancel report
    /// that carries the first run's lock and a remaining reserved quantity
    /// blocks the account with `MissingRequiredField`, because that lock has no
    /// price for that instance.
    /// A review of an already-held rerun changes no Spot Funds hold: whatever
    /// its marks, the hold the first review kept stays. On approval, rerun with
    /// `review.confirmed` and `review.alreadyHeld` again; if the order ends
    /// without a committed approval rerun, release that hold with a final
    /// cancel report carrying the remaining reserved quantity and the first
    /// run's Spot Funds lock prices.
    /// The engine trusts `review.alreadyHeld` without checking whether a
    /// matching hold exists. Setting it when Spot Funds kept no hold leaves the
    /// order without a Spot Funds hold.
    ///
    /// # Errors
    ///
    /// Throws `LifecycleError` when the reservation has been finalized or its
    /// owning engine is re-entered from one of its callbacks.
    #[wasm_bindgen(js_name = reviews)]
    pub fn reviews(&self) -> Result<Vec<JsReject>, JsValue> {
        CallbackErrorScope::ensure_callable(self.callback_scope_id)?;
        let reservation = self.inner.borrow();
        let (reservation, _) = reservation
            .as_ref()
            .ok_or_else(|| lifecycle_error("reservation has already been finalized"))?;
        Ok(convert_rejects(reservation.reviews()))
    }

    /// Returns the lock payload accumulated for this reservation.
    ///
    /// # Errors
    ///
    /// Throws `LifecycleError` when the reservation has been finalized.
    #[wasm_bindgen(js_name = lock)]
    pub fn lock(&self) -> Result<JsLock, JsValue> {
        CallbackErrorScope::ensure_callable(self.callback_scope_id)?;
        let reservation = self.inner.borrow();
        let (reservation, _) = reservation
            .as_ref()
            .ok_or_else(|| lifecycle_error("reservation has already been finalized"))?;
        Ok(JsLock::from_inner(reservation.lock().clone()))
    }

    /// Returns the account adjustments produced by this reservation.
    ///
    /// # Errors
    ///
    /// Throws `LifecycleError` when the reservation has been finalized.
    #[wasm_bindgen(js_name = accountAdjustments)]
    pub fn account_adjustments(&self) -> Result<Vec<JsAccountAdjustmentOutcome>, JsValue> {
        CallbackErrorScope::ensure_callable(self.callback_scope_id)?;
        let reservation = self.inner.borrow();
        let (reservation, _) = reservation
            .as_ref()
            .ok_or_else(|| lifecycle_error("reservation has already been finalized"))?;
        Ok(convert_outcomes(reservation.account_adjustments()))
    }

    /// Commits the reserved state.
    ///
    /// # Errors
    ///
    /// Throws `PolicyCallbackError` when a mutation commit callback throws, or
    /// `LifecycleError` when the reservation has already been finalized or its
    /// owning engine is re-entered from one of its callbacks.
    #[wasm_bindgen(js_name = commit)]
    pub fn commit(&self) -> Result<(), JsValue> {
        let callback_scope = CallbackErrorScope::capture(self.callback_scope_id)?;
        let (mut reservation, lifecycle) = self.take()?;
        reservation.commit();
        lifecycle.invalidate();
        match callback_scope.finish() {
            Some(failure) => Err(failure.into_error(JsValue::UNDEFINED)),
            None => Ok(()),
        }
    }

    /// Rolls back the reserved state.
    ///
    /// # Errors
    ///
    /// Throws `PolicyCallbackError` when a mutation rollback callback throws,
    /// or `LifecycleError` when the reservation has already been finalized or
    /// its owning engine is re-entered from one of its callbacks.
    #[wasm_bindgen(js_name = rollback)]
    pub fn rollback(&self) -> Result<(), JsValue> {
        let callback_scope = CallbackErrorScope::capture(self.callback_scope_id)?;
        let (mut reservation, lifecycle) = self.take()?;
        reservation.rollback();
        lifecycle.invalidate();
        match callback_scope.finish() {
            Some(failure) => Err(failure.into_error(JsValue::UNDEFINED)),
            None => Ok(()),
        }
    }
}

impl JsReservation {
    /// Wraps a core reservation handle.
    pub(crate) fn new(inner: PreTradeReservation, lifecycle: LifecycleToken) -> Self {
        let callback_scope_id = lifecycle.callback_scope_id();
        Self {
            inner: Rc::new(RefCell::new(Some((inner, lifecycle)))),
            callback_scope_id,
        }
    }

    /// Removes and returns the reservation, leaving the handle finalized.
    ///
    /// # Errors
    ///
    /// Throws `LifecycleError` when the reservation has already been finalized.
    fn take(&self) -> Result<(PreTradeReservation, LifecycleToken), JsValue> {
        self.inner
            .borrow_mut()
            .take()
            .ok_or_else(|| lifecycle_error("reservation has already been finalized"))
    }
}

impl Drop for JsReservation {
    fn drop(&mut self) {
        let Some(inner) = Rc::get_mut(&mut self.inner) else {
            return;
        };
        if let Some((reservation, lifecycle)) = inner.get_mut().take() {
            lifecycle.invalidate();
            if CallbackErrorScope::is_poisoned() {
                std::mem::forget(reservation);
                return;
            }
            let callback_scope = CallbackErrorScope::suppress(self.callback_scope_id);
            drop(reservation);
            callback_scope.finish();
        }
    }
}

// ─── DropCopyResult ──────────────────────────────────────────────────────────

/// Outcome of `engine.applyDropCopy`.
///
/// On success `ok` is `true` and `operation` is a single-use
/// `DropCopyOperation`; on rejection `ok` is `false` and `rejects` is
/// non-empty.
#[wasm_bindgen(js_name = DropCopyResult)]
pub struct JsDropCopyResult {
    operation: Option<JsDropCopyOperation>,
    rejects: Vec<JsReject>,
}

#[wasm_bindgen(js_class = DropCopyResult)]
impl JsDropCopyResult {
    /// Whether drop copy applied the historical order.
    #[wasm_bindgen(getter, js_name = ok)]
    pub fn ok(&self) -> bool {
        self.rejects.is_empty()
    }

    /// The shared single-use operation, or `undefined` on rejection.
    ///
    /// Repeated reads return handles sharing the same one-shot lifecycle.
    #[wasm_bindgen(getter, js_name = operation)]
    pub fn operation(&self) -> Option<JsDropCopyOperation> {
        self.operation.clone()
    }

    /// The fatal evaluation rejects, empty on success.
    #[wasm_bindgen(getter, js_name = rejects)]
    pub fn rejects(&self) -> Vec<JsReject> {
        self.rejects.clone()
    }
}

impl JsDropCopyResult {
    /// Builds an applied drop-copy result wrapping the operation handle.
    pub(crate) fn accepted(operation: DropCopyOperation, lifecycle: LifecycleToken) -> Self {
        Self {
            operation: Some(JsDropCopyOperation::new(operation, lifecycle)),
            rejects: Vec::new(),
        }
    }

    /// Builds a rejected drop-copy result from the core rejects.
    pub(crate) fn rejected(rejects: &Rejects) -> Self {
        Self {
            operation: None,
            rejects: convert_rejects(rejects),
        }
    }
}

// ─── DropCopyOperation ───────────────────────────────────────────────────────

/// Single-use handle for applied drop-copy bookkeeping.
///
/// `lock()`, `accountAdjustments()`, `accountBlock()`, and `isAccountBlocked()`
/// may be read while the operation is live. `commit()` and `rollback()` each
/// consume the handle; calling either a second time (or after the other) throws
/// `LifecycleError`.
///
/// Account-control operations published by the drop-copy pipeline and consumed
/// rate-limit attempts stay outside that finalization boundary.
///
/// Mutation finalizers carry the same contract as on `Reservation`: a callback
/// that throws is re-surfaced here as `PolicyCallbackError` without stopping
/// the batch, and independently arms the engine kill switch, which blocks every
/// account for a `Mutation` registered from JavaScript. Later pre-trade calls
/// are rejected with `SystemUnavailable` until an operator calls
/// `engine.accounts().unblockAll()`.
#[wasm_bindgen(js_name = DropCopyOperation)]
#[derive(Clone)]
pub struct JsDropCopyOperation {
    inner: SharedDropCopyOperation,
    callback_scope_id: u64,
}

#[wasm_bindgen(js_class = DropCopyOperation)]
impl JsDropCopyOperation {
    /// Returns the lock payload accumulated for this operation.
    ///
    /// # Errors
    ///
    /// Throws `LifecycleError` when the operation has been finalized.
    #[wasm_bindgen(js_name = lock)]
    pub fn lock(&self) -> Result<JsLock, JsValue> {
        CallbackErrorScope::ensure_callable(self.callback_scope_id)?;
        let operation = self.inner.borrow();
        let (operation, _) = operation
            .as_ref()
            .ok_or_else(|| lifecycle_error("drop-copy operation has already been finalized"))?;
        Ok(JsLock::from_inner(operation.lock().clone()))
    }

    /// Returns the account adjustments produced by this operation.
    ///
    /// # Errors
    ///
    /// Throws `LifecycleError` when the operation has been finalized.
    #[wasm_bindgen(js_name = accountAdjustments)]
    pub fn account_adjustments(&self) -> Result<Vec<JsAccountAdjustmentOutcome>, JsValue> {
        CallbackErrorScope::ensure_callable(self.callback_scope_id)?;
        let operation = self.inner.borrow();
        let (operation, _) = operation
            .as_ref()
            .ok_or_else(|| lifecycle_error("drop-copy operation has already been finalized"))?;
        Ok(convert_outcomes(operation.account_adjustments()))
    }

    /// Returns the first account block requested by this operation, or
    /// `undefined`.
    ///
    /// This request-local history may differ from the apply-time registry
    /// snapshot reported by `isAccountBlocked()`.
    ///
    /// # Errors
    ///
    /// Throws `LifecycleError` when the operation has been finalized.
    #[wasm_bindgen(js_name = accountBlock)]
    pub fn account_block(&self) -> Result<Option<JsAccountBlock>, JsValue> {
        CallbackErrorScope::ensure_callable(self.callback_scope_id)?;
        let operation = self.inner.borrow();
        let (operation, _) = operation
            .as_ref()
            .ok_or_else(|| lifecycle_error("drop-copy operation has already been finalized"))?;
        Ok(operation.account_block().map(JsAccountBlock::from_core))
    }

    /// Returns the apply-time blocked-state snapshot for the order account.
    ///
    /// The snapshot was captured before `applyDropCopy` returned and does not
    /// track later registry changes.
    ///
    /// # Errors
    ///
    /// Throws `LifecycleError` when the operation has been finalized.
    #[wasm_bindgen(js_name = isAccountBlocked)]
    pub fn account_blocked(&self) -> Result<bool, JsValue> {
        CallbackErrorScope::ensure_callable(self.callback_scope_id)?;
        let operation = self.inner.borrow();
        let (operation, _) = operation
            .as_ref()
            .ok_or_else(|| lifecycle_error("drop-copy operation has already been finalized"))?;
        Ok(operation.is_account_blocked())
    }

    /// Commits the applied bookkeeping.
    ///
    /// # Errors
    ///
    /// Throws `PolicyCallbackError` when a mutation commit callback throws, or
    /// `LifecycleError` when the operation has already been finalized or its
    /// owning engine is re-entered from one of its callbacks.
    #[wasm_bindgen(js_name = commit)]
    pub fn commit(&self) -> Result<(), JsValue> {
        let callback_scope = CallbackErrorScope::capture(self.callback_scope_id)?;
        let (mut operation, lifecycle) = self.take()?;
        operation.commit();
        lifecycle.invalidate();
        match callback_scope.finish() {
            Some(failure) => Err(failure.into_error(JsValue::UNDEFINED)),
            None => Ok(()),
        }
    }

    /// Rolls the applied bookkeeping back.
    ///
    /// # Errors
    ///
    /// Throws `PolicyCallbackError` when a mutation rollback callback throws,
    /// or `LifecycleError` when the operation has already been finalized or its
    /// owning engine is re-entered from one of its callbacks.
    #[wasm_bindgen(js_name = rollback)]
    pub fn rollback(&self) -> Result<(), JsValue> {
        let callback_scope = CallbackErrorScope::capture(self.callback_scope_id)?;
        let (mut operation, lifecycle) = self.take()?;
        operation.rollback();
        lifecycle.invalidate();
        match callback_scope.finish() {
            Some(failure) => Err(failure.into_error(JsValue::UNDEFINED)),
            None => Ok(()),
        }
    }
}

impl JsDropCopyOperation {
    /// Wraps a core drop-copy operation handle.
    pub(crate) fn new(inner: DropCopyOperation, lifecycle: LifecycleToken) -> Self {
        let callback_scope_id = lifecycle.callback_scope_id();
        Self {
            inner: Rc::new(RefCell::new(Some((inner, lifecycle)))),
            callback_scope_id,
        }
    }

    /// Removes and returns the operation, leaving the handle finalized.
    ///
    /// # Errors
    ///
    /// Throws `LifecycleError` when the operation has already been finalized.
    fn take(&self) -> Result<(DropCopyOperation, LifecycleToken), JsValue> {
        self.inner
            .borrow_mut()
            .take()
            .ok_or_else(|| lifecycle_error("drop-copy operation has already been finalized"))
    }
}

impl Drop for JsDropCopyOperation {
    fn drop(&mut self) {
        let Some(inner) = Rc::get_mut(&mut self.inner) else {
            return;
        };
        if let Some((operation, lifecycle)) = inner.get_mut().take() {
            lifecycle.invalidate();
            if CallbackErrorScope::is_poisoned() {
                std::mem::forget(operation);
                return;
            }
            let callback_scope = CallbackErrorScope::suppress(self.callback_scope_id);
            drop(operation);
            callback_scope.finish();
        }
    }
}

// ─── DryRunReport ────────────────────────────────────────────────────────────

/// Inert verdict returned by a pre-trade dry-run.
///
/// The report describes what a real pre-trade call would have produced without
/// spending rate-limit budget, applying holds, or latching account blocks.
#[wasm_bindgen(js_name = DryRunReport)]
#[derive(Clone)]
pub struct JsDryRunReport {
    inner: PreTradeDryRunReport,
}

#[wasm_bindgen(js_class = DryRunReport)]
impl JsDryRunReport {
    /// Whether the simulated stages had no rejects. A non-empty `reviews`
    /// means a human decision is required before sending the order.
    #[wasm_bindgen(getter, js_name = isPass)]
    pub fn is_pass(&self) -> bool {
        self.inner.is_pass()
    }

    /// The rejects the order would collect, empty when it would pass.
    #[wasm_bindgen(getter, js_name = rejects)]
    pub fn rejects(&self) -> Vec<JsReject> {
        self.inner
            .rejects()
            .map(|rejects| convert_rejects(rejects))
            .unwrap_or_default()
    }

    /// Marks from the simulated stages. A non-empty array requires a human
    /// decision before sending the order, even when `isPass` is true.
    #[wasm_bindgen(getter, js_name = reviews)]
    pub fn reviews(&self) -> Vec<JsReject> {
        convert_rejects(self.inner.reviews())
    }

    /// Returns the lock payload the main stage would produce.
    #[wasm_bindgen(js_name = lock)]
    pub fn lock(&self) -> JsLock {
        JsLock::from_inner(self.inner.lock().clone())
    }

    /// Returns the account adjustments the main stage would produce.
    #[wasm_bindgen(js_name = accountAdjustments)]
    pub fn account_adjustments(&self) -> Vec<JsAccountAdjustmentOutcome> {
        convert_outcomes(self.inner.account_adjustments())
    }

    /// The account block an account-scope reject would latch, or `undefined`.
    #[wasm_bindgen(getter, js_name = accountBlock)]
    pub fn account_block(&self) -> Option<JsAccountBlock> {
        self.inner.account_block().map(JsAccountBlock::from_core)
    }
}

impl JsDryRunReport {
    /// Wraps a core dry-run report.
    pub(crate) fn from_core(inner: PreTradeDryRunReport) -> Self {
        Self { inner }
    }
}

// ─── AccountAdjustmentBatchResult ────────────────────────────────────────────

/// Outcome of `engine.applyAccountAdjustment`.
///
/// On success `ok` is `true`, `failedIndex` is `undefined`, and `outcomes`
/// and `accountBlocks` hold the produced outcomes and blocks. On rejection
/// `ok` is `false`, `failedIndex` points at the failing adjustment, and
/// `rejects` is non-empty.
#[wasm_bindgen(js_name = AccountAdjustmentBatchResult)]
pub struct JsAccountAdjustmentBatchResult {
    failed_index: Option<usize>,
    rejects: Vec<JsReject>,
    outcomes: Vec<JsAccountAdjustmentOutcome>,
    account_blocks: Vec<JsAccountBlock>,
}

#[wasm_bindgen(js_class = AccountAdjustmentBatchResult)]
impl JsAccountAdjustmentBatchResult {
    /// Whether the batch was applied in full.
    #[wasm_bindgen(getter, js_name = ok)]
    pub fn ok(&self) -> bool {
        self.rejects.is_empty()
    }

    /// The index of the failing adjustment, or `undefined` on success.
    #[wasm_bindgen(getter, js_name = failedIndex)]
    pub fn failed_index(&self) -> Option<usize> {
        self.failed_index
    }

    /// The rejects, empty on success.
    #[wasm_bindgen(getter, js_name = rejects)]
    pub fn rejects(&self) -> Vec<JsReject> {
        self.rejects.clone()
    }

    /// The produced outcomes, empty on rejection.
    #[wasm_bindgen(getter, js_name = outcomes)]
    pub fn outcomes(&self) -> Vec<JsAccountAdjustmentOutcome> {
        self.outcomes.clone()
    }

    /// The account blocks reported after the accepted batch commits.
    #[wasm_bindgen(getter, js_name = accountBlocks)]
    pub fn account_blocks(&self) -> Vec<JsAccountBlock> {
        self.account_blocks.clone()
    }
}

impl JsAccountAdjustmentBatchResult {
    /// Builds a successful batch result from the core outcomes.
    pub(crate) fn accepted(result: &AccountAdjustmentBatchResult) -> Self {
        Self {
            failed_index: None,
            rejects: Vec::new(),
            outcomes: convert_outcomes(&result.outcomes),
            account_blocks: result
                .account_blocks
                .iter()
                .map(JsAccountBlock::from_core)
                .collect(),
        }
    }

    /// Builds a rejected batch result from the core batch error.
    pub(crate) fn rejected(error: &AccountAdjustmentBatchError) -> Self {
        Self {
            failed_index: Some(error.failed_adjustment_index),
            rejects: convert_rejects(&error.rejects),
            outcomes: Vec::new(),
            account_blocks: Vec::new(),
        }
    }
}

// ─── AccountBlockOutcomes ───────────────────────────────────────────────────

/// Account block inserted for an account selected by the engine.
#[wasm_bindgen(js_name = AccountBlockOutcome)]
#[derive(Clone)]
pub struct JsAccountBlockOutcome {
    account_id: AccountId,
    block: JsAccountBlock,
}

#[wasm_bindgen(js_class = AccountBlockOutcome)]
impl JsAccountBlockOutcome {
    /// Account for which the engine inserted the block.
    #[wasm_bindgen(getter, js_name = accountId)]
    pub fn account_id(&self) -> JsAccountId {
        JsAccountId::from_inner(self.account_id)
    }

    /// Account block inserted into engine state.
    #[wasm_bindgen(getter)]
    pub fn block(&self) -> JsAccountBlock {
        self.block.clone()
    }

    /// Returns a deep copy of this outcome.
    #[wasm_bindgen(js_name = clone)]
    pub fn js_clone(&self) -> JsAccountBlockOutcome {
        self.clone()
    }
}

impl JsAccountBlockOutcome {
    fn from_core(outcome: &openpit::AccountBlockOutcome) -> Self {
        Self {
            account_id: outcome.account_id,
            block: JsAccountBlock::from_core(&outcome.block),
        }
    }
}

/// Account-block outcomes for accounts selected by the engine.
#[wasm_bindgen(js_name = AccountBlockOutcomes)]
#[derive(Clone)]
pub struct JsAccountBlockOutcomes {
    account_blocks: Vec<JsAccountBlockOutcome>,
}

#[wasm_bindgen(js_class = AccountBlockOutcomes)]
impl JsAccountBlockOutcomes {
    /// Newly inserted blocks paired with their affected accounts.
    #[wasm_bindgen(getter, js_name = accountBlocks)]
    pub fn account_blocks(&self) -> Vec<JsAccountBlockOutcome> {
        self.account_blocks.clone()
    }

    /// Returns a deep copy of this result.
    #[wasm_bindgen(js_name = clone)]
    pub fn js_clone(&self) -> JsAccountBlockOutcomes {
        self.clone()
    }
}

impl JsAccountBlockOutcomes {
    pub(crate) fn from_core(result: &openpit::AccountBlockOutcomes) -> Self {
        Self {
            account_blocks: result
                .account_blocks
                .iter()
                .map(JsAccountBlockOutcome::from_core)
                .collect(),
        }
    }
}

// ─── PolicyConfigurationResult ───────────────────────────────────────────────

/// Result of an accepted runtime policy configuration operation.
#[wasm_bindgen(js_name = PolicyConfigurationResult)]
#[derive(Clone)]
pub struct JsPolicyConfigurationResult {
    account_blocks: Vec<JsAccountBlock>,
}

#[wasm_bindgen(js_class = PolicyConfigurationResult)]
impl JsPolicyConfigurationResult {
    /// Blocks exposed by the accepted operation.
    ///
    /// A SpotFunds account P&L force-set exposes its policy-reported breach or
    /// halt block even when an existing first-cause block prevents insertion.
    /// The engine processes every exposed block before returning without
    /// replacing that first cause. The caller supplied the affected account, so
    /// the blocks do not repeat it.
    #[wasm_bindgen(getter, js_name = accountBlocks)]
    pub fn account_blocks(&self) -> Vec<JsAccountBlock> {
        self.account_blocks.clone()
    }

    /// Returns a deep copy of this result.
    #[wasm_bindgen(js_name = clone)]
    pub fn js_clone(&self) -> JsPolicyConfigurationResult {
        self.clone()
    }
}

impl JsPolicyConfigurationResult {
    pub(crate) fn from_core(result: &openpit::PolicyConfigurationResult) -> Self {
        Self {
            account_blocks: result
                .account_blocks
                .iter()
                .map(JsAccountBlock::from_core)
                .collect(),
        }
    }
}

// ─── PostTradeResult ─────────────────────────────────────────────────────────

/// Result of `engine.applyExecutionReport`, also constructible for a custom
/// policy's post-trade return.
///
/// A non-empty `accountBlocks` means a kill switch fired. `accountPnls`
/// and `accountAdjustments` are already applied and must be consumed even when
/// a block is present.
#[wasm_bindgen(js_name = PostTradeResult)]
#[derive(Clone)]
pub struct JsPostTradeResult {
    account_blocks: Vec<JsAccountBlock>,
    account_pnls: Vec<JsAccountPnlOutcome>,
    account_adjustments: Vec<JsAccountAdjustmentOutcome>,
}

#[wasm_bindgen(js_class = PostTradeResult)]
impl JsPostTradeResult {
    /// Constructs a post-trade result from optional block, PnL, and adjustment
    /// outcome lists.
    ///
    /// All three default to empty. Used by a custom policy's
    /// `applyExecutionReport` return path.
    ///
    /// # Errors
    ///
    /// Throws `TypeError` when an array contains a value of the wrong type.
    /// Throws `RangeError` when capacity cannot be reserved for an outcome
    /// array.
    #[wasm_bindgen(constructor)]
    pub fn new(
        #[wasm_bindgen(unchecked_optional_param_type = "readonly AccountBlock[]")]
        account_blocks: Option<Array>,
        #[wasm_bindgen(unchecked_optional_param_type = "readonly AccountPnlOutcome[]")]
        account_pnls: Option<Array>,
        #[wasm_bindgen(unchecked_optional_param_type = "readonly AccountAdjustmentOutcome[]")]
        account_adjustments: Option<Array>,
    ) -> Result<JsPostTradeResult, JsValue> {
        Ok(Self {
            account_blocks: clone_array(account_blocks, "AccountBlock")?,
            account_pnls: clone_array(account_pnls, "AccountPnlOutcome")?,
            account_adjustments: clone_array(account_adjustments, "AccountAdjustmentOutcome")?,
        })
    }

    /// The account blocks; non-empty when a kill switch fired.
    #[wasm_bindgen(getter, js_name = accountBlocks)]
    pub fn account_blocks(&self) -> Vec<JsAccountBlock> {
        self.account_blocks.clone()
    }

    /// Account-level PnL outcomes reported by policies.
    ///
    /// A computed outcome with a nonzero delta changed the ledger; a zero delta
    /// recomputed it unchanged. A halt-reason outcome has no authoritative PnL
    /// value and must not be interpreted as zero. SpotFunds emits a halt reason
    /// only when the current report transitions the account accumulator to
    /// halted; later reports omit the unchanged halt. Position force-sets do
    /// not re-arm it, and unchanged halted position PnL is likewise omitted
    /// from `accountAdjustments`.
    #[wasm_bindgen(getter, js_name = accountPnls)]
    pub fn account_pnls(&self) -> Vec<JsAccountPnlOutcome> {
        self.account_pnls.clone()
    }

    /// The already-applied account adjustments.
    #[wasm_bindgen(getter, js_name = accountAdjustments)]
    pub fn account_adjustments(&self) -> Vec<JsAccountAdjustmentOutcome> {
        self.account_adjustments.clone()
    }

    /// Returns a deep copy of this result.
    #[wasm_bindgen(js_name = clone)]
    pub fn js_clone(&self) -> JsPostTradeResult {
        self.clone()
    }
}

/// Clones typed wasm wrappers from an optional JavaScript array.
fn clone_array<Wrapper>(values: Option<Array>, expected: &str) -> Result<Vec<Wrapper>, JsValue>
where
    Wrapper: TryFromJsValue,
{
    let Some(values) = values else {
        return Ok(Vec::new());
    };
    if !Array::is_array(values.as_ref()) {
        return Err(make_error(
            ErrorKind::Type,
            "post-trade result inputs must be arrays",
            None,
        ));
    }
    let mut result = Vec::new();
    result
        .try_reserve_exact(values.length() as usize)
        .map_err(|_| {
            make_error(
                ErrorKind::Range,
                &format!("post-trade result array cannot reserve capacity for {expected} values"),
                None,
            )
        })?;
    for value in values.iter() {
        let value = extract_cloned_wrapper::<Wrapper>(&value)?.ok_or_else(|| {
            make_error(
                ErrorKind::Type,
                &format!("post-trade result array must contain only {expected} values"),
                None,
            )
        })?;
        result.push(value);
    }
    Ok(result)
}

impl JsPostTradeResult {
    /// Builds a post-trade result from the core result.
    pub(crate) fn from_core(result: &PostTradeResult) -> Self {
        Self {
            account_blocks: result
                .account_blocks
                .iter()
                .map(JsAccountBlock::from_core)
                .collect(),
            account_pnls: result
                .account_pnls
                .iter()
                .map(JsAccountPnlOutcome::from_core)
                .collect(),
            account_adjustments: convert_outcomes(&result.account_adjustments),
        }
    }

    /// Builds the core post-trade result from this wrapper.
    ///
    /// # Errors
    ///
    /// Throws `ParamError` when a stored block code is no longer recognized.
    pub(crate) fn to_core(&self) -> Result<PostTradeResult, JsValue> {
        let account_blocks = self
            .account_blocks
            .iter()
            .map(JsAccountBlock::to_core)
            .collect::<Result<Vec<_>, _>>()?;
        let account_adjustments = self
            .account_adjustments
            .iter()
            .map(JsAccountAdjustmentOutcome::to_core)
            .collect::<Result<Vec<_>, _>>()?;
        let account_pnls = self
            .account_pnls
            .iter()
            .map(JsAccountPnlOutcome::to_core)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(PostTradeResult {
            account_blocks,
            account_pnls,
            account_adjustments,
        })
    }
}
