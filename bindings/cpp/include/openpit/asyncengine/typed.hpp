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

#pragma once

#include "openpit/accountadjustment/account_adjustment.hpp"
#include "openpit/accounts/accounts.hpp"
#include "openpit/asyncengine/engine.hpp"
#include "openpit/asyncengine/future.hpp"
#include "openpit/engine.hpp"
#include "openpit/error.hpp"
#include "openpit/model/model.hpp"
#include "openpit/param/account_id.hpp"
#include "openpit/pretrade/decision.hpp"
#include "openpit/pretrade/policies.hpp"

#include <openpit.h>

#include <chrono>
#include <condition_variable>
#include <cstddef>
#include <exception>
#include <functional>
#include <memory>
#include <mutex>
#include <optional>
#include <string>
#include <utility>
#include <variant>
#include <vector>

// Concrete typed async surface over `openpit::Engine`.
//
// `async_engine.hpp` provides the generic `AsyncEngine<Driver>` plus its
// `Call`/`Call2`/`Submit` driver seam. This header layers the named operations
// on top - `StartPreTrade`, `ExecutePreTrade`, `ApplyExecutionReport`,
// `ApplyAccountAdjustment`, and account administration - mapping the
// synchronous engine surface one-to-one. The generic seam is left untouched;
// this is purely additive.
//
// DRIVER. `EngineAdapter` adapts a borrowed `openpit::Engine&` to the driver
// seam and is the default driver of `TypedAsyncEngine`; a test or interposing
// layer can supply any type exposing the same members. The borrowed engine
// object must remain alive at the same address and must not be moved while an
// adapter or async wrapper refers to it.
//
// ACCOUNT PINNING. Every named method routes through the per-account queue
// keyed by the order/report account id (read without mutating the caller's
// payload), or by the supplied id for adjustments and admin ops. An order
// whose account id cannot be read is refused up front, drop copy included.
// `StartPreTrade` and `ExecutePreTrade` yield an `AsyncRequest` /
// `AsyncReservation`, while `ApplyDropCopy` yields an
// `AsyncDropCopyOperation`. Their follow-up calls (`Execute`, `Commit`,
// `Rollback`, `Close`, ...) re-enter the same per-account queue, preserving the
// AccountSync invariant across the start->execute->finalize boundary.
//
// EXCLUSIVE OPERATIONS. Account-group membership (`RegisterGroup`,
// `UnregisterGroup`), all account/group currency setters and clearers
// (including default/global currency), and the SpotFunds retune (the
// `Configurator` methods `SpotFunds`, `SpotFundsPnlBoundsKillSwitch`,
// `SpotFundsGlobalLimitMode`, `SpotFundsAccountLimitMode`,
// `SpotFundsPositionLimit`, `SpotFundsShortLimit`, and
// `SpotFundsAccountGroupLimitMode`) are caller-exclusive in every mode,
// including FullSync. No other engine call may be in flight for the entire
// operation. They have no queue of their own: run them through the driver that
// `Exclusive` hands its callback, while every lane is stopped.
//
// RESULT SHAPES. The futures carry the same values the synchronous engine
// returns. Because `pretrade::Request`, `pretrade::Reservation`,
// `pretrade::DropCopyOperation`, and `accountadjustment::BatchError` are
// move-only RAII handles while the follow-up wrappers are observed from a
// shared state, the accepted-channel value is held by `shared_ptr`: the worker
// that resolves the future and the consumer that drives the follow-up calls
// genuinely share ownership of one wrapper, so `shared_ptr` is the correct
// model rather than a copy or a raw move.
//
// ERROR MODEL. A missing account id resolves the future with the value
// `ErrorCode::MissingAccountId`. Stop, queue-limit, and dispatch errors,
// including `ErrorCode::SubmitCancelled`, are the same value-typed errors the
// generic layer uses. `SubmitCancelled` means the task was never enqueued. For
// a post-trade call, the already-occurred fact remains unregistered: a
// reservation is not released and spot funds are not settled, so the caller
// MUST retry. Pre-trade rejects and adjustment batch rejects are values in the
// accepted-or-rejected tuple, not errors. A runtime failure inside a driver
// call surfaces as `ErrorCode::TaskFailed` carrying the thrown message. An
// exception from the engine never crosses the worker boundary.
// A null payload is a precondition violation reported synchronously as
// `openpit::Error` before work is queued, distinct from value-typed dispatch
// errors.

namespace openpit::asyncengine {

//------------------------------------------------------------------------------
// Driver

/// \brief Adapter that exposes `openpit::Engine` methods to `TypedAsyncEngine`.
//
// Adapts a borrowed `openpit::Engine&` to the async driver seam. Non-owning:
// the same engine object must remain alive at its original address and must not
// be moved while any adapter or async engine built over it exists. Rvalue
// engines are rejected at compile time. Copyable and cheap (one pointer); the
// typed layer borrows it by reference like the generic `AsyncEngine`. Each
// member is just the corresponding synchronous engine call; the async layer
// supplies all concurrency.
class EngineAdapter {
 public:
  explicit EngineAdapter(const ::openpit::Engine& engine) noexcept
      : m_engine(&engine) {}
  EngineAdapter(::openpit::Engine&&) = delete;
  EngineAdapter(const ::openpit::Engine&&) = delete;

  [[nodiscard]] ::openpit::pretrade::StartResult StartPreTrade(
      std::unique_ptr<const ::openpit::Order> order) const {
    return m_engine->StartPreTrade(std::move(order));
  }

  [[nodiscard]] ::openpit::pretrade::ExecuteResult ExecutePreTrade(
      std::unique_ptr<const ::openpit::Order> order) const {
    if (!order) {
      throw ::openpit::Error("ExecutePreTrade requires a non-null order");
    }
    return m_engine->ExecutePreTrade(*order);
  }

  [[nodiscard]] ::openpit::pretrade::DropCopyResult ApplyDropCopy(
      std::unique_ptr<const ::openpit::Order> order) const {
    if (!order) {
      throw ::openpit::Error("ApplyDropCopy requires a non-null order");
    }
    return m_engine->ApplyDropCopy(*order);
  }

  [[nodiscard]] ::openpit::PostTradeResult ApplyExecutionReport(
      std::unique_ptr<const ::openpit::ExecutionReport> report) const {
    if (!report) {
      throw ::openpit::Error(
          "ApplyExecutionReport requires a non-null execution report");
    }
    return m_engine->ApplyExecutionReport(*report);
  }

  // Applies a batch adjustment, returning the (batch-reject-or-none, outcomes)
  template <typename Adjustment>
  [[nodiscard]] ::openpit::AdjustmentResult ApplyAccountAdjustment(
      ::openpit::param::AccountId accountId,
      const std::vector<Adjustment>& adjustments) const {
    return m_engine->ApplyAccountAdjustment(accountId, adjustments);
  }

  [[nodiscard]] ::openpit::accounts::Accounts Accounts() const noexcept {
    return m_engine->Accounts();
  }

  [[nodiscard]] ::openpit::Configurator Configure() const noexcept {
    return m_engine->Configure();
  }

 private:
  const ::openpit::Engine* m_engine;
};

//------------------------------------------------------------------------------
// Result aliases

// Forward declarations: the wrappers re-enter the engine that produced them.
template <typename Driver>
class TypedAsyncEngine;
template <typename Driver>
class AsyncRequest;
template <typename Driver>
class AsyncReservation;
template <typename Driver>
class AsyncDropCopyOperation;

/// \brief Result value for an async start-stage call.
//
// Accepted-or-rejected start-stage outcome. On accept `request` is non-null and
// `rejects` is empty; on a policy reject `request` is null and `rejects` is
// populated.
template <typename Driver>
struct StartOutcome {
  std::shared_ptr<AsyncRequest<Driver>> request;
  std::vector<::openpit::pretrade::Reject> rejects;

  /// Returns whether a request is available. If its `Reviews()` is non-empty,
  /// a human decision is required before sending the order.
  [[nodiscard]] bool Passed() const noexcept {
    return static_cast<bool>(request);
  }
};

/// \brief Result value for an async full pre-trade call.
//
// Accepted-or-rejected main-stage outcome. On accept `reservation` is non-null;
// on a policy reject `reservation` is null and `rejects` is populated.
template <typename Driver>
struct ExecuteOutcome {
  std::shared_ptr<AsyncReservation<Driver>> reservation;
  std::vector<::openpit::pretrade::Reject> rejects;

  /// Returns whether a reservation is available. If its `Reviews()` is
  /// non-empty, a human decision is required before sending the order.
  [[nodiscard]] bool Passed() const noexcept {
    return static_cast<bool>(reservation);
  }
};

/// \brief Result value for an async drop-copy call.
//
// Applied-or-rejected drop-copy outcome. On accept `operation` is non-null; on
// a fatal evaluation failure `operation` is null and `rejects` is populated.
template <typename Driver>
struct DropCopyOutcome {
  std::shared_ptr<AsyncDropCopyOperation<Driver>> operation;
  std::vector<::openpit::pretrade::Reject> rejects;

  [[nodiscard]] bool Passed() const noexcept {
    return static_cast<bool>(operation);
  }
};

/// \brief Result value for an async account-adjustment batch.
//
// Accepted-or-rejected adjustment outcome. On accept `batchError` is null and
// `outcomes` and `accountBlocks` carry the per-adjustment outcomes and
// recorded account blocks; on reject `batchError` is set. This mirrors the
// synchronous `AdjustmentResult` value shape.
struct AdjustmentOutcome {
  std::shared_ptr<::openpit::accountadjustment::BatchError> batchError;
  std::vector<::openpit::accountadjustment::Outcome> outcomes;
  std::vector<::openpit::accounts::AccountBlock> accountBlocks;

  [[nodiscard]] bool Passed() const noexcept { return !batchError; }
};

namespace detail {

// The caller tests the native handle before entering this cold path.
template <typename Handle, typename Driver, typename SerializationCheck>
void ReleaseImplicitHandle(Handle& handle, AsyncEngine<Driver>& engine,
                           ::openpit::param::AccountId accountId,
                           SerializationCheck serializedHere) noexcept {
  if (serializedHere()) {
    handle = Handle();
    return;
  }
  const auto owned = std::make_shared<Handle>(std::move(handle));
  try {
    // Keep our copy alive until hand-off succeeds or terminate is called.
    (void)engine.ScheduleMandatoryCleanup(accountId,
                                          [owned] { *owned = Handle(); });
  } catch (...) {
    std::terminate();
  }
}

enum class AsyncHandleState { Open, Finalizing, Closed };

class AsyncHandleLifecycle {
 public:
  class ReadGuard {
   public:
    explicit ReadGuard(const AsyncHandleLifecycle* lifecycle) noexcept
        : m_lifecycle(lifecycle) {}

    ReadGuard(ReadGuard&& other) noexcept
        : m_lifecycle(std::exchange(other.m_lifecycle, nullptr)) {}

    ~ReadGuard() {
      if (m_lifecycle != nullptr) {
        m_lifecycle->FinishRead();
      }
    }

    ReadGuard(const ReadGuard&) = delete;
    ReadGuard& operator=(const ReadGuard&) = delete;
    ReadGuard& operator=(ReadGuard&&) = delete;

   private:
    const AsyncHandleLifecycle* m_lifecycle;
  };

  explicit AsyncHandleLifecycle(const char* resourceName) noexcept
      : m_resourceName(resourceName) {}

  [[nodiscard]] ReadGuard BeginRead() const {
    std::lock_guard<std::mutex> lock(m_mutex);
    RequireOpen();
    ++m_activeReaders;
    return ReadGuard(this);
  }

  void BeginFinalization() {
    std::unique_lock<std::mutex> lock(m_mutex);
    m_finalizationDone.wait(
        lock, [this] { return m_state != AsyncHandleState::Finalizing; });
    m_state = AsyncHandleState::Finalizing;
    m_readersDone.wait(lock, [this] { return m_activeReaders == 0; });
  }

  void FinishFinalization(bool closed) {
    {
      std::lock_guard<std::mutex> lock(m_mutex);
      m_closed = m_closed || closed;
      m_state = m_closed ? AsyncHandleState::Closed : AsyncHandleState::Open;
    }
    m_finalizationDone.notify_one();
  }

 private:
  void RequireOpen() const {
    if (m_closed) {
      throw ::openpit::Error(std::string(m_resourceName) + " is closed");
    }
    switch (m_state) {
      case AsyncHandleState::Open:
        return;
      case AsyncHandleState::Finalizing:
        throw ::openpit::FinalizationInProgressError(
            std::string(m_resourceName) + " finalization is in progress");
      case AsyncHandleState::Closed:
        throw ::openpit::Error(std::string(m_resourceName) + " is closed");
    }
    throw ::openpit::Error(std::string(m_resourceName) +
                           " has invalid lifecycle state");
  }

  void FinishRead() const {
    bool notify = false;
    {
      std::lock_guard<std::mutex> lock(m_mutex);
      --m_activeReaders;
      notify = m_activeReaders == 0;
    }
    if (notify) {
      m_readersDone.notify_one();
    }
  }

  const char* m_resourceName;
  std::condition_variable m_finalizationDone;
  mutable std::condition_variable m_readersDone;
  mutable std::mutex m_mutex;
  mutable std::size_t m_activeReaders = 0;
  AsyncHandleState m_state = AsyncHandleState::Open;
  bool m_closed = false;
};

// Reads the account id off an order's operation view without mutating it.
[[nodiscard]] inline std::optional<::openpit::param::AccountId> OrderAccountId(
    const ::openpit::Order& order) {
  // Every client payload derives from `model::Order`; the base constructor is
  // private. `nullopt` therefore means only that the account id is absent.
  const auto& modelOrder = static_cast<const ::openpit::model::Order&>(order);
  if (!modelOrder.operation.has_value()) {
    return std::nullopt;
  }
  if (!modelOrder.operation->accountId.has_value()) {
    return std::nullopt;
  }
  return modelOrder.operation->accountId;
}

// `extractReportAccountID`.
[[nodiscard]] inline std::optional<::openpit::param::AccountId> ReportAccountId(
    const ::openpit::ExecutionReport& report) {
  // Every client payload derives from `model::ExecutionReport`; the base
  // constructor is private. `nullopt` therefore means only no account id.
  const auto& modelReport =
      static_cast<const ::openpit::model::ExecutionReport&>(report);
  if (!modelReport.operation.has_value()) {
    return std::nullopt;
  }
  if (!modelReport.operation->accountId.has_value()) {
    return std::nullopt;
  }
  return modelReport.operation->accountId;
}

// The shared "account id is not set on the order or report" failure, matching
[[nodiscard]] inline Error MissingAccountId() {
  return Error(ErrorCode::MissingAccountId,
               "openpit/asyncengine: account ID is not set on the order or "
               "report");
}

template <typename LifecycleHandle>
void ValidatePreTradeResultShape(
    const char* operationName, const char* handleName,
    const std::optional<LifecycleHandle>& handle,
    const std::vector<::openpit::pretrade::Reject>& rejects) {
  const bool accepted =
      handle.has_value() && static_cast<bool>(*handle) && rejects.empty();
  const bool rejected = !handle.has_value() && !rejects.empty();
  if (!accepted && !rejected) {
    throw ::openpit::Error(
        std::string(operationName) +
        " returned invalid result shape: expected either a live " + handleName +
        " with empty rejects or an absent " + handleName +
        " with non-empty rejects");
  }
}

// Hands a failed submit's handle release to the account lane and deliberately
// drops the future that tracks it. The error the caller is already waiting for
// is the actionable outcome, and a cleanup failure must never replace or mask
// it; cleanup itself reports through the future the caller does observe (see
// `CompleteMandatoryCleanup`), so nothing is lost by not observing this one.
// Naming the discard keeps that decision explicit at every call site.
template <typename Driver>
void DetachMandatoryCleanup(AsyncEngine<Driver>& engine,
                            ::openpit::param::AccountId accountId,
                            std::function<void()> cleanup) {
  (void)engine.ScheduleMandatoryCleanup(accountId, std::move(cleanup));
}

template <typename PromiseType, typename Cleanup>
void CompleteMandatoryCleanup(PromiseType promise, Error originalError,
                              Cleanup cleanup) {
  try {
    cleanup();
  } catch (const std::exception& ex) {
    promise.Fail(Error(ErrorCode::TaskFailed, ex.what()));
    return;
  } catch (...) {
    promise.Fail(Error(ErrorCode::TaskFailed,
                       "mandatory cleanup threw a non-standard exception"));
    return;
  }
  promise.Fail(std::move(originalError));
}

}  // namespace detail

//------------------------------------------------------------------------------
// AsyncReservation

/// \brief Async wrapper around an accepted pre-trade reservation.
//
// Wraps the reservation lifecycle after `ExecutePreTrade` or request
// execution, so that finalization re-enters the same per-account queue as the
// call that produced it, preserving AccountSync through finalization. Obtained
// from an `ExecuteOutcome`; held by `shared_ptr`.
// The non-null engine must outlive every reference, including the last
// release; violating that lifetime is undefined behavior. An unclosed last
// release rolls back inline on the section thread or its account's worker;
// otherwise it queues behind accepted lane work, or runs under the account
// fence when the account has no worker. Off-thread releases during a section
// wait until its callback ends. Release never creates a lane or thread; a
// hand-off failure terminates. Mutation and rollback callbacks must not call
// their engine or release its unclosed handles; debug builds assert on
// inline-cleanup reentry. Calls and releases for another engine are allowed
// while that engine's callbacks never call back into this one.
//
// Like the synchronous reservation, misuse (commit after close, double commit)
// is a programmer error. The async layer does not invent a failure mode the
// synchronous API lacks: `Commit` has no error channel, so a misuse is not
// turned into a resolved-with-error future. The void futures resolve with
// `std::monostate` on success. Snapshot reads distinguish three states. While
// open, an admitted read completes before native finalization starts. While
// finalizing, a read throws `openpit::FinalizationInProgressError`
// immediately. That signal is transient, the read may succeed later, and the
// caller still owns the handle and owes it a terminal call. Once closed, reads
// throw `openpit::Error` permanently. Reads resume after Commit or Rollback;
// closing operations leave the wrapper closed.
template <typename Driver>
class AsyncReservation
    : public std::enable_shared_from_this<AsyncReservation<Driver>> {
 public:
  AsyncReservation(::openpit::pretrade::Reservation reservation,
                   AsyncEngine<Driver>* engine,
                   ::openpit::param::AccountId accountId)
      : m_lifecycle("async reservation"),
        m_reservation(std::move(reservation)),
        m_engine(engine),
        m_accountId(accountId) {}

  // The engine must be non-null and outlive the last reference's release.
  // An unclosed handle rolls back inline if this thread serializes its
  // account; otherwise cleanup is ordered through the engine. A failed
  // hand-off terminates before the native handle can unwind off its lane.
  ~AsyncReservation() {
    if (m_reservation) {
      detail::ReleaseImplicitHandle(m_reservation, *m_engine, m_accountId,
                                    [engine = m_engine, account = m_accountId] {
                                      return engine->SerializesAccount(account);
                                    });
    }
  }

  [[nodiscard]] ::openpit::param::AccountId AccountId() const noexcept {
    return m_accountId;
  }

  // Returns an owned lock snapshot. While open, it returns the snapshot. While
  // finalizing, it throws `openpit::FinalizationInProgressError` immediately;
  // this signal is transient and a later read may succeed. Once closed, it
  // throws `openpit::Error` permanently.
  [[nodiscard]] ::openpit::pretrade::PreTradeLock Lock() const {
    const auto reader = m_lifecycle.BeginRead();
    return m_reservation.Lock();
  }

  /// Returns detached review marks with the same lifetime rules as `Lock()`.
  /// A non-empty list requires a human decision before sending the order.
  [[nodiscard]] std::vector<::openpit::pretrade::Reject> Reviews() const {
    const auto reader = m_lifecycle.BeginRead();
    return m_reservation.Reviews();
  }

  // Returns detached account-adjustment outcomes. While open, it returns the
  // outcomes. While finalizing, it throws
  // `openpit::FinalizationInProgressError` immediately; this signal is
  // transient and a later read may succeed. Once closed, it throws
  // `openpit::Error` permanently.
  [[nodiscard]] std::vector<::openpit::accountadjustment::Outcome>
  AccountAdjustments() const {
    const auto reader = m_lifecycle.BeginRead();
    return m_reservation.AccountAdjustments();
  }

  // Enqueues Commit; the reservation is not closed. Pair with Close. A throwing
  // mutation commit callback fails this future with `ErrorCode::TaskFailed` and
  // arms the engine kill switch, blocking every account; see
  // `pretrade::Reservation` for that contract.
  //
  // A hard stop aborts this task and fails the future with
  // `ErrorCode::Stopped` without releasing the underlying reservation, so the
  // caller must still `Close` it (or use `CommitAndClose`) to avoid leaking the
  // native handle.
  [[nodiscard]] Future<std::monostate> Commit(
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    return Run([](::openpit::pretrade::Reservation& r) { r.Commit(); }, timeout,
               /*abortCloses=*/false);
  }

  // Enqueues Rollback; the reservation is not closed. Pair with Close. A
  // throwing mutation rollback callback fails this future with
  // `ErrorCode::TaskFailed` and arms the engine kill switch, blocking every
  // account; see `pretrade::Reservation` for that contract.
  //
  // A hard stop aborts this task and fails the future with
  // `ErrorCode::Stopped` without releasing the underlying reservation, so the
  // caller must still `Close` it (or use `RollbackAndClose`) to avoid leaking
  // the native handle.
  [[nodiscard]] Future<std::monostate> Rollback(
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    return Run([](::openpit::pretrade::Reservation& r) { r.Rollback(); },
               timeout, /*abortCloses=*/false);
  }

  // Enqueues Commit followed by releasing the reservation handle.
  [[nodiscard]] Future<std::monostate> CommitAndClose(
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    return Run(
        [](::openpit::pretrade::Reservation& r) {
          r.Commit();
          r = ::openpit::pretrade::Reservation();
        },
        timeout, /*abortCloses=*/true);
  }

  // Enqueues Rollback followed by releasing the reservation handle.
  [[nodiscard]] Future<std::monostate> RollbackAndClose(
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    return Run(
        [](::openpit::pretrade::Reservation& r) {
          r.Rollback();
          r = ::openpit::pretrade::Reservation();
        },
        timeout, /*abortCloses=*/true);
  }

  // Enqueues a plain release: destroying the reservation rolls back any
  // still-pending mutations if Commit was not called first.
  [[nodiscard]] Future<std::monostate> Close(
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    return Run(
        [](::openpit::pretrade::Reservation& r) {
          r = ::openpit::pretrade::Reservation();
        },
        timeout, /*abortCloses=*/true);
  }

 private:
  // Routes `op(reservation)` through the account queue. The task pins this
  // wrapper alive via `shared_from_this`, so dropping the caller's handle while
  // the task is queued does not dangle. Closing tasks transfer submit failures
  // and hard-stop aborts to the account lane before releasing the reservation.
  template <typename Operation>
  [[nodiscard]] Future<std::monostate> Run(Operation op,
                                           std::chrono::nanoseconds timeout,
                                           bool abortCloses);

  template <typename Operation>
  void Finalize(const Operation& op) {
    m_lifecycle.BeginFinalization();
    try {
      op(m_reservation);
    } catch (...) {
      m_lifecycle.FinishFinalization(!m_reservation);
      throw;
    }
    m_lifecycle.FinishFinalization(!m_reservation);
  }

  detail::AsyncHandleLifecycle m_lifecycle;
  ::openpit::pretrade::Reservation m_reservation;
  AsyncEngine<Driver>* m_engine;
  ::openpit::param::AccountId m_accountId;
};

//------------------------------------------------------------------------------
// AsyncDropCopyOperation

/// \brief Async wrapper around an applied drop-copy operation.
//
// Wraps the operation lifecycle after `ApplyDropCopy`, so that finalization
// re-enters the same per-account queue as the call that produced it. Obtained
// from a `DropCopyOutcome`; held by `shared_ptr`.
// The engine lifetime and implicit-release rules match `AsyncReservation`.
//
// Finalization is idempotent. Snapshot reads distinguish three states. While
// open, an admitted read completes before native finalization starts. While
// finalizing, a read throws `openpit::FinalizationInProgressError`
// immediately. That signal is transient, the read may succeed later, and the
// caller still owns the handle and owes it a terminal call. Once closed, reads
// throw `openpit::Error` permanently. Reads resume after Commit or Rollback;
// closing operations leave the wrapper closed. The void futures resolve with
// `std::monostate` on success.
template <typename Driver>
class AsyncDropCopyOperation
    : public std::enable_shared_from_this<AsyncDropCopyOperation<Driver>> {
 public:
  AsyncDropCopyOperation(::openpit::pretrade::DropCopyOperation operation,
                         AsyncEngine<Driver>* engine,
                         ::openpit::param::AccountId accountId)
      : m_lifecycle("async drop-copy operation"),
        m_operation(std::move(operation)),
        m_engine(engine),
        m_accountId(accountId) {}

  // The engine must be non-null and outlive the last reference's release.
  // Implicit rollback follows the same account-lane rules as a reservation.
  ~AsyncDropCopyOperation() {
    if (m_operation) {
      detail::ReleaseImplicitHandle(m_operation, *m_engine, m_accountId,
                                    [engine = m_engine, account = m_accountId] {
                                      return engine->SerializesAccount(account);
                                    });
    }
  }

  [[nodiscard]] ::openpit::param::AccountId AccountId() const noexcept {
    return m_accountId;
  }

  // Returns an owned lock snapshot. While open, it returns the snapshot. While
  // finalizing, it throws `openpit::FinalizationInProgressError` immediately;
  // this signal is transient and a later read may succeed. Once closed, it
  // throws `openpit::Error` permanently.
  [[nodiscard]] ::openpit::pretrade::PreTradeLock Lock() const {
    const auto reader = m_lifecycle.BeginRead();
    return m_operation.Lock();
  }

  // Returns detached account-adjustment outcomes. While open, it returns the
  // outcomes. While finalizing, it throws
  // `openpit::FinalizationInProgressError` immediately; this signal is
  // transient and a later read may succeed. Once closed, it throws
  // `openpit::Error` permanently.
  [[nodiscard]] std::vector<::openpit::accountadjustment::Outcome>
  AccountAdjustments() const {
    const auto reader = m_lifecycle.BeginRead();
    return m_operation.AccountAdjustments();
  }

  // Returns the first account-block snapshot, if any. While open, it returns
  // the snapshot. While finalizing, it throws
  // `openpit::FinalizationInProgressError` immediately; this signal is
  // transient and a later read may succeed. Once closed, it throws
  // `openpit::Error` permanently.
  [[nodiscard]] std::optional<::openpit::accounts::AccountBlock> AccountBlock()
      const {
    const auto reader = m_lifecycle.BeginRead();
    return m_operation.AccountBlock();
  }

  // Returns the apply-time blocked-state snapshot. While open, it returns the
  // snapshot. While finalizing, it throws
  // `openpit::FinalizationInProgressError` immediately; this signal is
  // transient and a later read may succeed. Once closed, it throws
  // `openpit::Error` permanently.
  [[nodiscard]] bool IsAccountBlocked() const {
    const auto reader = m_lifecycle.BeginRead();
    return m_operation.IsAccountBlocked();
  }

  // Enqueues Commit; the operation is not closed. Pair with Close. A throwing
  // mutation commit callback fails this future with `ErrorCode::TaskFailed` and
  // arms the engine kill switch, blocking every account; see
  // `pretrade::DropCopyOperation` for that contract.
  //
  // A hard stop aborts this task and fails the future with
  // `ErrorCode::Stopped` without releasing the underlying operation, so the
  // caller must still `Close` it (or use `CommitAndClose`) to avoid leaking the
  // native handle.
  [[nodiscard]] Future<std::monostate> Commit(
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    return Run(
        [](::openpit::pretrade::DropCopyOperation& operation) {
          operation.Commit();
        },
        timeout, /*abortCloses=*/false);
  }

  // Enqueues Rollback; the operation is not closed. Pair with Close. A throwing
  // mutation rollback callback fails this future with `ErrorCode::TaskFailed`
  // and arms the engine kill switch, blocking every account; see
  // `pretrade::DropCopyOperation` for that contract.
  //
  // A hard stop aborts this task and fails the future with
  // `ErrorCode::Stopped` without releasing the underlying operation, so the
  // caller must still `Close` it (or use `RollbackAndClose`) to avoid leaking
  // the native handle.
  [[nodiscard]] Future<std::monostate> Rollback(
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    return Run(
        [](::openpit::pretrade::DropCopyOperation& operation) {
          operation.Rollback();
        },
        timeout, /*abortCloses=*/false);
  }

  // Enqueues Commit followed by releasing the operation handle.
  [[nodiscard]] Future<std::monostate> CommitAndClose(
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    return Run(
        [](::openpit::pretrade::DropCopyOperation& operation) {
          operation.Commit();
          operation = ::openpit::pretrade::DropCopyOperation();
        },
        timeout, /*abortCloses=*/true);
  }

  // Enqueues Rollback followed by releasing the operation handle.
  [[nodiscard]] Future<std::monostate> RollbackAndClose(
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    return Run(
        [](::openpit::pretrade::DropCopyOperation& operation) {
          operation.Rollback();
          operation = ::openpit::pretrade::DropCopyOperation();
        },
        timeout, /*abortCloses=*/true);
  }

  // Enqueues a plain release: destroying the operation rolls back any
  // still-pending mutations if Commit was not called first.
  [[nodiscard]] Future<std::monostate> Close(
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    return Run(
        [](::openpit::pretrade::DropCopyOperation& operation) {
          operation = ::openpit::pretrade::DropCopyOperation();
        },
        timeout, /*abortCloses=*/true);
  }

 private:
  // Routes `op(operation)` through the account queue. The task pins this
  // wrapper alive via `shared_from_this`, so dropping the caller's handle while
  // the task is queued does not dangle. A closing task transfers a submit
  // failure or hard-stop abort to the same lane before releasing the operation.
  template <typename Operation>
  [[nodiscard]] Future<std::monostate> Run(Operation op,
                                           std::chrono::nanoseconds timeout,
                                           bool abortCloses);

  template <typename Operation>
  void Finalize(const Operation& op) {
    m_lifecycle.BeginFinalization();
    try {
      op(m_operation);
    } catch (...) {
      m_lifecycle.FinishFinalization(!m_operation);
      throw;
    }
    m_lifecycle.FinishFinalization(!m_operation);
  }

  detail::AsyncHandleLifecycle m_lifecycle;
  ::openpit::pretrade::DropCopyOperation m_operation;
  AsyncEngine<Driver>* m_engine;
  ::openpit::param::AccountId m_accountId;
};

//------------------------------------------------------------------------------
// AsyncRequest

/// \brief Async wrapper around a start-stage request.
//
// Wraps a `pretrade::Request` so that `Execute`/`Close` re-enter the same
// per-account queue as the `StartPreTrade` call that produced it. Obtained from
// a `StartOutcome`; held by `shared_ptr`.
//
// As in the synchronous contract, a request may be executed at most once;
// executing it again is a programmer error. `Close` stays allowed after a
// failed `Execute` and on a released request. A request dropped without
// `Execute` or `Close` is released on the thread that drops the last
// reference, outside its account lane.
template <typename Driver>
class AsyncRequest : public std::enable_shared_from_this<AsyncRequest<Driver>> {
 public:
  AsyncRequest(::openpit::pretrade::Request request,
               AsyncEngine<Driver>* engine,
               ::openpit::param::AccountId accountId)
      : m_request(std::move(request)),
        m_engine(engine),
        m_accountId(accountId) {}

  [[nodiscard]] ::openpit::param::AccountId AccountId() const noexcept {
    return m_accountId;
  }

  /// Returns the start-stage review marks. A non-empty list requires a human
  /// decision before sending the order. Throws `Error` once execution starts
  /// or the request closes. After execution, read marks from the reservation.
  [[nodiscard]] std::vector<::openpit::pretrade::Reject> Reviews() const {
    std::lock_guard<std::mutex> lock(m_mutex);
    return m_request.Reviews();
  }

  // Enqueues the main stage. The future mirrors `ExecutePreTrade`: a non-null
  // reservation on accept, populated rejects on a policy reject. The underlying
  // request is released once the main stage has been issued or the task
  // aborted. The one exception is an aborted task whose release cannot be
  // handed to the account lane (allocation failure): the future fails with
  // `ErrorCode::TaskFailed` and the request stays open until `Close`.
  [[nodiscard]] PairFuture<std::shared_ptr<AsyncReservation<Driver>>,
                           std::vector<::openpit::pretrade::Reject>>
  Execute(std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0));

  // Enqueues a release of the request without running the main stage. Still
  // serializes through the account queue so concurrent same-account calls stay
  // disallowed.
  [[nodiscard]] Future<std::monostate> Close(
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0));

 private:
  ::openpit::pretrade::Request m_request;
  AsyncEngine<Driver>* m_engine;
  ::openpit::param::AccountId m_accountId;
  mutable std::mutex m_mutex;
};

//------------------------------------------------------------------------------
// AsyncAccounts

/// \brief Async account-administration view.
//
// Account and account/group-block administration bound to a
// `TypedAsyncEngine`. Carries no state of its own: every call routes through
// the parent engine. Account-group membership and group currency are exclusive
// operations and are not here: run them through `TypedAsyncEngine::Exclusive`.
//
// Group-scoped ops carry no account, so they pin to a deterministic queue keyed
// by the group id. Group ids share the numeric routing space with account ids,
// which is benign because admin ops are rare and under AccountSync the engine
// keeps its block tables safe for concurrent callers.
//
// The engine-wide unblock names neither an account nor a group, so it pins to
// its own deterministic queue for the same reason.
template <typename Driver>
class AsyncAccounts {
 public:
  explicit AsyncAccounts(AsyncEngine<Driver>* engine) noexcept
      : m_engine(engine) {}

  // Looks up the account-group of `account`, empty when it belongs to none.
  [[nodiscard]] Future<std::optional<::openpit::param::AccountGroupId>> GroupOf(
      ::openpit::param::AccountId account,
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0));

  // Blocks `account`; infallible (resolves with `std::monostate`).
  [[nodiscard]] Future<std::monostate> Block(
      ::openpit::param::AccountId account, std::string reason,
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0));

  // Restores a persisted cause on the account queue. The restored cause has no
  // provenance, so rollback cannot remove it; only `Unblock` can.
  //
  // The first cause in the account's own slot wins. Group and engine-wide
  // blocks do not occupy that slot, so the account cause is reported first.
  //
  // Call and await this on a newly built engine before pre-trade, account
  // adjustment, execution report, drop copy, policy reconfiguration, or
  // account-group work can record a cause for this account. The queue orders it
  // only against operations submitted through this async engine. A provisional
  // cause already in the slot makes this a successful no-op and can later roll
  // back, leaving no block.
  //
  // A malformed cause fails the future with `ErrorCode::TaskFailed` and its
  // message.
  [[nodiscard]] Future<std::monostate> BlockWithCause(
      ::openpit::param::AccountId account,
      ::openpit::accounts::AccountBlock cause,
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0));

  // Unblocks `account`; infallible (resolves with `std::monostate`).
  [[nodiscard]] Future<std::monostate> Unblock(
      ::openpit::param::AccountId account,
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0));

  // Clears the engine-wide block; infallible (resolves with `std::monostate`).
  // Lifting an inactive engine-wide block is a no-op, and accounts and account
  // groups blocked individually stay blocked. Pinned to the engine-wide queue,
  // so engine-wide clears serialize against each other.
  //
  // An engine-wide block never comes from `Block` or `BlockGroup`: the engine
  // raises it itself, on a kill switch reported for an execution report with no
  // readable account, or on a failed mutation finalizer of a custom policy -
  // which every mutation registered from C++ is.
  [[nodiscard]] Future<std::monostate> UnblockAll(
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0));

  // Replaces a blocked account's reason. Resolves with the optional
  // `AccountBlockError` (set with kind `AccountNotBlocked` when not blocked).
  [[nodiscard]] Future<std::optional<::openpit::accounts::AccountBlockError>>
  ReplaceBlockReason(
      ::openpit::param::AccountId account, std::string reason,
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0));

  // Blocks `group`. Resolves with the optional `AccountBlockError` (kind
  // `ReservedGroup` for the default group). Pinned to the group's queue.
  [[nodiscard]] Future<std::optional<::openpit::accounts::AccountBlockError>>
  BlockGroup(::openpit::param::AccountGroupId group, std::string reason,
             std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0));

  // Unblocks `group`. Mirrors `BlockGroup`. Pinned to the group's queue.
  [[nodiscard]] Future<std::optional<::openpit::accounts::AccountBlockError>>
  UnblockGroup(::openpit::param::AccountGroupId group,
               std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0));

  // Replaces a blocked group's reason. Resolves with the optional
  // `AccountBlockError` (kind `ReservedGroup` / `GroupNotBlocked`). Pinned to
  // the group's queue.
  [[nodiscard]] Future<std::optional<::openpit::accounts::AccountBlockError>>
  ReplaceGroupBlockReason(
      ::openpit::param::AccountGroupId group, std::string reason,
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0));

 private:
  // Stable per-group routing key. Group ids (uint32) share the numeric routing
  // space with account ids (uint64); benign for rare admin ops.
  [[nodiscard]] static ::openpit::param::AccountId GroupRoutingKey(
      ::openpit::param::AccountGroupId group) noexcept {
    return ::openpit::detail::FromNative<::openpit::param::AccountId>(
        ::openpit::detail::Native(group));
  }

  // Stable routing key for admin ops that name neither an account nor a group,
  // so they pin to one deterministic queue instead of an arbitrary one. The
  // collision with account and group keys is benign for the same reason it is
  // in `GroupRoutingKey`.
  [[nodiscard]] static ::openpit::param::AccountId
  EngineWideRoutingKey() noexcept {
    return ::openpit::param::AccountId::FromUint64(0);
  }

  AsyncEngine<Driver>* m_engine;
};

//------------------------------------------------------------------------------
// TypedAsyncEngine

/// \brief Typed async facade exposing named OpenPit engine operations.
//
// Wraps the generic `AsyncEngine<Driver>` (all dispatch/threading/lifecycle)
// and adds the typed methods; lifecycle (`StopGraceful`/`StopHard`) forwards
// straight to it.
//
// Non-copyable and move-constructible. The dispatch state has a stable address,
// so moving this facade does not invalidate follow-up `AsyncRequest` or
// `AsyncReservation` wrappers. Move assignment is disabled because replacing a
// live target could invalidate wrappers produced by that target. The engine
// must still outlive every wrapper it produced, including its last reference's
// release. Violating that lifetime is undefined behavior. Moving the generic
// dispatch engine itself invalidates its wrappers; moving this facade keeps
// that dispatch engine at its stable address.
//
// SERIALIZATION. This facade adds whole-pipeline isolation beyond a fully
// synchronized direct engine. Every operation is routed by account id to one
// queue drained by one worker, so two complete pipelines for the same account
// never overlap, and follow-up calls on `AsyncRequest` and `AsyncReservation`
// re-enter that same queue. Callers need no locking of their own on top; the
// exclusive operations run through `Exclusive` instead of a queue.
template <typename Driver>
class TypedAsyncEngine {
 public:
  TypedAsyncEngine(const TypedAsyncEngine&) = delete;
  TypedAsyncEngine& operator=(const TypedAsyncEngine&) = delete;
  TypedAsyncEngine(TypedAsyncEngine&&) noexcept = default;
  TypedAsyncEngine& operator=(TypedAsyncEngine&&) = delete;
  ~TypedAsyncEngine() = default;

  //----------------------------------------------------------------------------
  // Pre-trade pipeline

  // Enqueues a start-stage call for `order`, pinned to its account. The future
  // resolves with a `StartOutcome`: a non-null request on accept, populated
  // rejects on a policy reject. Resolves immediately with `MissingAccountId`
  // when the order carries no account id.
  [[nodiscard]] Future<StartOutcome<Driver>> StartPreTrade(
      std::unique_ptr<const ::openpit::Order> order,
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    if (!order) {
      throw ::openpit::Error("StartPreTrade requires a non-null order");
    }
    const std::optional<::openpit::param::AccountId> accountId =
        detail::OrderAccountId(*order);
    if (!accountId.has_value()) {
      Promise<StartOutcome<Driver>> promise;
      Future<StartOutcome<Driver>> future = promise.GetFuture();
      promise.Fail(detail::MissingAccountId());
      return future;
    }
    const ::openpit::param::AccountId pinned = *accountId;
    AsyncEngine<Driver>* engine = m_engine.get();
    // Delegate to the generic `Call` seam: it owns abort (resolves with
    // `Stopped`) and synchronous submit-failure (resolves with the queue error)
    // so the returned future is always resolved exactly once.
    return m_engine->Call(
        pinned,
        [engine, pinned, order = std::move(order)](Driver& driver) mutable {
          ::openpit::pretrade::StartResult result =
              driver.StartPreTrade(std::move(order));
          detail::ValidatePreTradeResultShape("StartPreTrade", "request",
                                              result.request, result.rejects);
          if (!result.request.has_value()) {
            return StartOutcome<Driver>{nullptr, std::move(result.rejects)};
          }
          auto request = std::make_shared<AsyncRequest<Driver>>(
              std::move(*result.request), engine, pinned);
          return StartOutcome<Driver>{std::move(request), {}};
        },
        timeout);
  }

  template <
      typename OrderT,
      std::enable_if_t<
          std::is_base_of_v<::openpit::Order, std::decay_t<OrderT>>, int> = 0>
  [[nodiscard]] Future<StartOutcome<Driver>> StartPreTrade(
      OrderT&& order,
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    return StartPreTrade(
        ::openpit::detail::OwnExactPolymorphic<::openpit::Order>(
            std::forward<OrderT>(order),
            "StartPreTrade cannot own a base-typed reference to a derived "
            "order; pass std::unique_ptr<const openpit::Order> instead"),
        timeout);
  }

  // Enqueues a full pre-trade pipeline call for `order`, pinned to its account.
  // The future resolves with an `ExecuteOutcome`: a non-null reservation on
  // accept, populated rejects on a policy reject. Resolves immediately with
  // `MissingAccountId` when the order carries no account id.
  [[nodiscard]] Future<ExecuteOutcome<Driver>> ExecutePreTrade(
      std::unique_ptr<const ::openpit::Order> order,
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    if (!order) {
      throw ::openpit::Error("ExecutePreTrade requires a non-null order");
    }
    const std::optional<::openpit::param::AccountId> accountId =
        detail::OrderAccountId(*order);
    if (!accountId.has_value()) {
      Promise<ExecuteOutcome<Driver>> promise;
      Future<ExecuteOutcome<Driver>> future = promise.GetFuture();
      promise.Fail(detail::MissingAccountId());
      return future;
    }
    const ::openpit::param::AccountId pinned = *accountId;
    AsyncEngine<Driver>* engine = m_engine.get();
    return m_engine->Call(
        pinned,
        [engine, pinned, order = std::move(order)](Driver& driver) mutable {
          ::openpit::pretrade::ExecuteResult result =
              driver.ExecutePreTrade(std::move(order));
          detail::ValidatePreTradeResultShape("ExecutePreTrade", "reservation",
                                              result.reservation,
                                              result.rejects);
          if (!result.reservation.has_value()) {
            return ExecuteOutcome<Driver>{nullptr, std::move(result.rejects)};
          }
          auto reservation = std::make_shared<AsyncReservation<Driver>>(
              std::move(*result.reservation), engine, pinned);
          return ExecuteOutcome<Driver>{std::move(reservation), {}};
        },
        timeout);
  }

  template <
      typename OrderT,
      std::enable_if_t<
          std::is_base_of_v<::openpit::Order, std::decay_t<OrderT>>, int> = 0>
  [[nodiscard]] Future<ExecuteOutcome<Driver>> ExecutePreTrade(
      OrderT&& order,
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    return ExecutePreTrade(
        ::openpit::detail::OwnExactPolymorphic<::openpit::Order>(
            std::forward<OrderT>(order),
            "ExecutePreTrade cannot own a base-typed reference to a derived "
            "order; pass std::unique_ptr<const openpit::Order> instead"),
        timeout);
  }

  // Enqueues a drop-copy call for `order`, pinned to its account. The future
  // resolves with a `DropCopyOutcome`: a non-null operation on accept,
  // populated rejects on a fatal evaluation failure. Resolves immediately with
  // `MissingAccountId` when the order carries no readable account id: drop copy
  // requires one, and the engine rejects an unreadable one with
  // `MissingRequiredField` before any policy runs, so there is nothing to gain
  // by queueing such an order.
  //
  // `timeout` bounds only the wait for queue space. Before enqueue, a positive
  // timeout can fail with `ErrorCode::SubmitCancelled`, and a dynamic strategy
  // can fail with `ErrorCode::QueueLimit`. A hard stop can fail an enqueued or
  // waiting call with `ErrorCode::Stopped`. The drop-copy fact is then
  // unregistered, so the caller MUST retry.
  //
  // This overload always transfers ownership. Whenever a retry may be required,
  // retain the upstream payload or an independent copy of the exact concrete
  // order before submission; otherwise a failure consumes the only payload.
  [[nodiscard]] Future<DropCopyOutcome<Driver>> ApplyDropCopy(
      std::unique_ptr<const ::openpit::Order> order,
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    if (!order) {
      throw ::openpit::Error("ApplyDropCopy requires a non-null order");
    }
    const std::optional<::openpit::param::AccountId> accountId =
        detail::OrderAccountId(*order);
    if (!accountId.has_value()) {
      Promise<DropCopyOutcome<Driver>> promise;
      Future<DropCopyOutcome<Driver>> future = promise.GetFuture();
      promise.Fail(detail::MissingAccountId());
      return future;
    }
    const ::openpit::param::AccountId pinned = *accountId;
    AsyncEngine<Driver>* engine = m_engine.get();
    return m_engine->Call(
        pinned,
        [engine, pinned, order = std::move(order)](Driver& driver) mutable {
          ::openpit::pretrade::DropCopyResult result =
              driver.ApplyDropCopy(std::move(order));
          detail::ValidatePreTradeResultShape("ApplyDropCopy", "operation",
                                              result.operation, result.rejects);
          if (!result.operation.has_value()) {
            return DropCopyOutcome<Driver>{nullptr, std::move(result.rejects)};
          }
          auto operation = std::make_shared<AsyncDropCopyOperation<Driver>>(
              std::move(*result.operation), engine, pinned);
          return DropCopyOutcome<Driver>{std::move(operation), {}};
        },
        timeout);
  }

  // A non-const rvalue order is moved; an lvalue or const rvalue is copied.
  // Pass an lvalue to retain a retry payload. A named const object cast to an
  // rvalue is copied, but only the named original survives for retry; an
  // unnamed const rvalue temporary does not leave a caller-owned payload.
  //
  // The decayed static type of `order` must be a concrete subclass of
  // `openpit::Order` and match the dynamic type. A payload whose decayed static
  // type is exactly `openpit::Order` is rejected at compile time. A reference
  // whose static type is a concrete intermediate base such as
  // `openpit::model::Order`, but whose dynamic type is more derived, throws
  // `openpit::Error` synchronously before ownership transfer. Type-erased
  // callers must use the
  // `std::unique_ptr<const openpit::Order>` overload and retain an upstream
  // payload or independent concrete copy before transferring ownership.
  //
  // This overload has the same mandatory retry contract for
  // `SubmitCancelled`, `QueueLimit`, and `Stopped` as the pointer overload.
  template <
      typename OrderT,
      std::enable_if_t<
          std::is_base_of_v<::openpit::Order, std::decay_t<OrderT>>, int> = 0>
  [[nodiscard]] Future<DropCopyOutcome<Driver>> ApplyDropCopy(
      OrderT&& order,
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    return ApplyDropCopy(
        ::openpit::detail::OwnExactPolymorphic<::openpit::Order>(
            std::forward<OrderT>(order),
            "ApplyDropCopy cannot own a base-typed reference to a derived "
            "order; pass std::unique_ptr<const openpit::Order> instead"),
        timeout);
  }

  // Enqueues a post-trade call for `report`, pinned to its account. Resolves
  // with the `PostTradeResult`, or immediately with `MissingAccountId` when the
  // report carries no account id.
  //
  // `timeout` bounds only the wait for queue space. Before enqueue, a positive
  // timeout can fail with `ErrorCode::SubmitCancelled`, and a dynamic strategy
  // can fail with `ErrorCode::QueueLimit`. A hard stop can fail an enqueued or
  // waiting call with `ErrorCode::Stopped`. An execution that already occurred
  // then remains unregistered: its reservation is not released and its spot
  // funds are not settled. The caller MUST retry.
  //
  // This overload always transfers ownership. Whenever a retry may be required,
  // retain the upstream message or an independent copy of the exact concrete
  // report before submission; otherwise a failure consumes the only payload.
  [[nodiscard]] Future<::openpit::PostTradeResult> ApplyExecutionReport(
      std::unique_ptr<const ::openpit::ExecutionReport> report,
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    if (!report) {
      throw ::openpit::Error(
          "ApplyExecutionReport requires a non-null execution report");
    }
    const std::optional<::openpit::param::AccountId> accountId =
        detail::ReportAccountId(*report);
    if (!accountId.has_value()) {
      Promise<::openpit::PostTradeResult> promise;
      Future<::openpit::PostTradeResult> future = promise.GetFuture();
      promise.Fail(detail::MissingAccountId());
      return future;
    }
    return m_engine->Call(
        *accountId,
        [report = std::move(report)](Driver& driver) mutable {
          return driver.ApplyExecutionReport(std::move(report));
        },
        timeout);
  }

  // A non-const rvalue report is moved; an lvalue or const rvalue is copied.
  // Copying deep-clones the pre-trade lock through the C ABI when the fill
  // carries one, so it can throw. Pass an lvalue to retain a retry payload. A
  // named const object cast to an rvalue is copied, but only the named original
  // survives for retry; an unnamed const rvalue temporary does not leave a
  // caller-owned payload.
  //
  // The decayed static type of `report` must be a concrete subclass of
  // `openpit::ExecutionReport` and match the dynamic type. A payload whose
  // decayed static type is exactly `openpit::ExecutionReport` is rejected at
  // compile time. A reference whose static type is the concrete intermediate
  // base `openpit::model::ExecutionReport`, but whose dynamic type is more
  // derived, throws `openpit::Error` synchronously before this call creates a
  // `Future`. The check precedes the copy or move, leaving the caller's report
  // unchanged. Type-erased callers must use the
  // `std::unique_ptr<const openpit::ExecutionReport>` overload and retain the
  // upstream message or an independent concrete copy before ownership transfer.
  //
  // This overload has the same mandatory retry contract for
  // `SubmitCancelled`, `QueueLimit`, and `Stopped` as the pointer overload.
  template <typename ExecutionReportT,
            std::enable_if_t<std::is_base_of_v<::openpit::ExecutionReport,
                                               std::decay_t<ExecutionReportT>>,
                             int> = 0>
  [[nodiscard]] Future<::openpit::PostTradeResult> ApplyExecutionReport(
      ExecutionReportT&& report,
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    return ApplyExecutionReport(
        ::openpit::detail::OwnExactPolymorphic<::openpit::ExecutionReport>(
            std::forward<ExecutionReportT>(report),
            "ApplyExecutionReport cannot own a base-typed reference to a "
            "derived execution report; pass std::unique_ptr<const "
            "openpit::ExecutionReport> instead"),
        timeout);
  }

  // Enqueues a batch adjustment for `accountId` (supplied explicitly because
  // adjustments carry no account). Resolves with an `AdjustmentOutcome`: a
  // non-null batch error on reject, or outcomes and account blocks on accept.
  //
  // `timeout` bounds only the wait for queue space. A positive timeout can
  // return `ErrorCode::SubmitCancelled` before enqueue, leaving an adjustment
  // for an already-occurred fact unregistered. The caller MUST retry.
  // `adjustments` is by value: passing an lvalue copies it and preserves the
  // caller's batch for retry. Passing `std::move(...)` consumes it, so it
  // cannot be resubmitted after `SubmitCancelled`, `QueueLimit`, or `Stopped`.
  // The default non-positive timeout waits indefinitely; a hard stop returns
  // `ErrorCode::Stopped`. A hard stop can abort an enqueued task before it
  // starts, so a non-positive timeout does not remove the need to retain the
  // batch.
  template <typename Adjustment>
  [[nodiscard]] Future<AdjustmentOutcome> ApplyAccountAdjustment(
      ::openpit::param::AccountId accountId,
      std::vector<Adjustment> adjustments,
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    return m_engine->Call(
        accountId,
        [accountId, adjustments = std::move(adjustments)](Driver& driver) {
          ::openpit::AdjustmentResult result =
              driver.template ApplyAccountAdjustment<Adjustment>(accountId,
                                                                 adjustments);
          AdjustmentOutcome out;
          if (result.batchError.has_value()) {
            out.batchError =
                std::make_shared<::openpit::accountadjustment::BatchError>(
                    std::move(*result.batchError));
          }
          out.outcomes = std::move(result.accountAdjustmentOutcomes);
          out.accountBlocks = std::move(result.accountBlocks);
          return out;
        },
        timeout);
  }

  // Returns the account-administration accessor bound to this engine.
  [[nodiscard]] AsyncAccounts<Driver> Accounts() noexcept {
    return AsyncAccounts<Driver>(m_engine.get());
  }

  //----------------------------------------------------------------------------
  // Caller-owned work

  // Enqueues an arbitrary closure into the queue for `accountId`. Mirrors the
  // generic `AsyncEngine::Submit`.
  [[nodiscard]] Future<std::monostate> Submit(
      ::openpit::param::AccountId accountId, std::function<void()> fn,
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    return m_engine->Submit(accountId, std::move(fn), timeout);
  }

  //----------------------------------------------------------------------------
  // Exclusive sections

  // Runs `fn(driver)` while every lane of this engine is stopped. Mirrors the
  // generic `AsyncEngine::Exclusive`; the exclusive operations listed at the
  // top of this header run here.
  [[nodiscard]] std::optional<Error> Exclusive(
      const std::function<void(Driver&)>& fn,
      std::chrono::nanoseconds timeout) {
    return m_engine->Exclusive(fn, timeout);
  }

  //----------------------------------------------------------------------------
  // Lifecycle

  [[nodiscard]] bool StopGraceful(
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    return m_engine->StopGraceful(timeout);
  }

  [[nodiscard]] bool StopHard(
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    return m_engine->StopHard(timeout);
  }

  // The underlying generic engine, for the rare case a caller wants the generic
  // `Call`/`Call2` seam alongside the typed methods.
  [[nodiscard]] AsyncEngine<Driver>& Generic() noexcept { return *m_engine; }

 private:
  template <typename PeerDriver>
  friend class TypedShardedBuilder;
  template <typename PeerDriver>
  friend class TypedDynamicBuilder;
  template <typename PeerDriver>
  friend class AsyncRequest;
  template <typename PeerDriver>
  friend class AsyncReservation;
  template <typename PeerDriver>
  friend class AsyncDropCopyOperation;
  template <typename PeerDriver>
  friend class AsyncAccounts;

  explicit TypedAsyncEngine(AsyncEngine<Driver> engine)
      : m_engine(std::make_unique<AsyncEngine<Driver>>(std::move(engine))) {}

  std::unique_ptr<AsyncEngine<Driver>> m_engine;
};

//------------------------------------------------------------------------------
// AsyncRequest / AsyncReservation / AsyncDropCopyOperation / AsyncAccounts
// out-of-line definitions

template <typename Driver>
template <typename Operation>
[[nodiscard]] Future<std::monostate> AsyncReservation<Driver>::Run(
    Operation op, std::chrono::nanoseconds timeout, bool abortCloses) {
  auto self = this->shared_from_this();
  if (!abortCloses) {
    return m_engine->Submit(
        m_accountId, [self, op = std::move(op)]() { self->Finalize(op); },
        timeout);
  }

  AsyncEngine<Driver>* engine = m_engine;
  const ::openpit::param::AccountId accountId = m_accountId;
  return m_engine->Submit(
      accountId, [self, op = std::move(op)]() { self->Finalize(op); },
      [self, engine, accountId](Promise<std::monostate> promise, Error error,
                                bool inAccountLane) mutable {
        auto cleanup = [self, promise, error = std::move(error)]() mutable {
          detail::CompleteMandatoryCleanup(promise, std::move(error), [self] {
            self->Finalize([](::openpit::pretrade::Reservation& reservation) {
              reservation = ::openpit::pretrade::Reservation();
            });
          });
        };
        if (inAccountLane) {
          cleanup();
          return;
        }
        if (auto& before =
                detail::WorkerSeams::BeforeReservationCleanupHandoff()) {
          before();
        }
        detail::DetachMandatoryCleanup(*engine, accountId, std::move(cleanup));
      },
      timeout);
}

template <typename Driver>
template <typename Operation>
[[nodiscard]] Future<std::monostate> AsyncDropCopyOperation<Driver>::Run(
    Operation op, std::chrono::nanoseconds timeout, bool abortCloses) {
  auto self = this->shared_from_this();
  if (!abortCloses) {
    return m_engine->Submit(
        m_accountId, [self, op = std::move(op)]() { self->Finalize(op); },
        timeout);
  }

  AsyncEngine<Driver>* engine = m_engine;
  const ::openpit::param::AccountId accountId = m_accountId;
  return m_engine->Submit(
      accountId, [self, op = std::move(op)]() { self->Finalize(op); },
      [self, engine, accountId](Promise<std::monostate> promise, Error error,
                                bool inAccountLane) mutable {
        auto cleanup = [self, promise, error = std::move(error)]() mutable {
          detail::CompleteMandatoryCleanup(promise, std::move(error), [self] {
            self->Finalize(
                [](::openpit::pretrade::DropCopyOperation& operation) {
                  operation = ::openpit::pretrade::DropCopyOperation();
                });
          });
        };
        if (inAccountLane) {
          cleanup();
          return;
        }
        detail::DetachMandatoryCleanup(*engine, accountId, std::move(cleanup));
      },
      timeout);
}

template <typename Driver>
[[nodiscard]] PairFuture<std::shared_ptr<AsyncReservation<Driver>>,
                         std::vector<::openpit::pretrade::Reject>>
AsyncRequest<Driver>::Execute(std::chrono::nanoseconds timeout) {
  using ReservationPtr = std::shared_ptr<AsyncReservation<Driver>>;
  using Rejects = std::vector<::openpit::pretrade::Reject>;
  auto self = this->shared_from_this();
  AsyncEngine<Driver>* engine = m_engine;
  const ::openpit::param::AccountId accountId = m_accountId;
  return m_engine->template Call2<ReservationPtr, Rejects>(
      accountId,
      [self](Driver&) -> std::pair<ReservationPtr, Rejects> {
        std::unique_lock<std::mutex> lock(self->m_mutex);
        auto request = std::move(self->m_request);
        // Policy callbacks can read the async wrapper.
        lock.unlock();
        ::openpit::pretrade::ExecuteResult result = request.Execute();
        if (!result.Passed()) {
          return {nullptr, std::move(result.rejects)};
        }
        auto reservation = std::make_shared<AsyncReservation<Driver>>(
            std::move(*result.reservation), self->m_engine, self->m_accountId);
        return {std::move(reservation), Rejects{}};
      },
      [self, engine, accountId](PairPromise<ReservationPtr, Rejects> promise,
                                Error error, bool inAccountLane) mutable {
        auto cleanup = [self, promise, error = std::move(error)]() mutable {
          detail::CompleteMandatoryCleanup(promise, std::move(error), [self] {
            std::lock_guard<std::mutex> lock(self->m_mutex);
            self->m_request = ::openpit::pretrade::Request();
          });
        };
        if (inAccountLane) {
          cleanup();
          return;
        }
        detail::DetachMandatoryCleanup(*engine, accountId, std::move(cleanup));
      },
      timeout);
}

template <typename Driver>
[[nodiscard]] Future<std::monostate> AsyncRequest<Driver>::Close(
    std::chrono::nanoseconds timeout) {
  auto self = this->shared_from_this();
  AsyncEngine<Driver>* engine = m_engine;
  const ::openpit::param::AccountId accountId = m_accountId;
  return m_engine->Submit(
      accountId,
      [self]() {
        std::lock_guard<std::mutex> lock(self->m_mutex);
        self->m_request = ::openpit::pretrade::Request();
      },
      [self, engine, accountId](Promise<std::monostate> promise, Error error,
                                bool inAccountLane) mutable {
        auto cleanup = [self, promise, error = std::move(error)]() mutable {
          detail::CompleteMandatoryCleanup(promise, std::move(error), [self] {
            std::lock_guard<std::mutex> lock(self->m_mutex);
            self->m_request = ::openpit::pretrade::Request();
          });
        };
        if (inAccountLane) {
          cleanup();
          return;
        }
        detail::DetachMandatoryCleanup(*engine, accountId, std::move(cleanup));
      },
      timeout);
}

template <typename Driver>
[[nodiscard]] Future<std::optional<::openpit::param::AccountGroupId>>
AsyncAccounts<Driver>::GroupOf(::openpit::param::AccountId account,
                               std::chrono::nanoseconds timeout) {
  return m_engine->Call(
      account,
      [account](Driver& driver) { return driver.Accounts().GroupOf(account); },
      timeout);
}

template <typename Driver>
[[nodiscard]] Future<std::monostate> AsyncAccounts<Driver>::Block(
    ::openpit::param::AccountId account, std::string reason,
    std::chrono::nanoseconds timeout) {
  AsyncEngine<Driver>* engine = m_engine;
  return engine->Submit(
      account,
      [engine, account, reason = std::move(reason)]() {
        engine->DriverRef().Accounts().Block(account, reason);
      },
      timeout);
}

template <typename Driver>
[[nodiscard]] Future<std::monostate> AsyncAccounts<Driver>::BlockWithCause(
    ::openpit::param::AccountId account,
    ::openpit::accounts::AccountBlock cause, std::chrono::nanoseconds timeout) {
  AsyncEngine<Driver>* engine = m_engine;
  return engine->Submit(
      account,
      [engine, account, cause = std::move(cause)]() {
        engine->DriverRef().Accounts().BlockWithCause(account, cause);
      },
      timeout);
}

template <typename Driver>
[[nodiscard]] Future<std::monostate> AsyncAccounts<Driver>::Unblock(
    ::openpit::param::AccountId account, std::chrono::nanoseconds timeout) {
  AsyncEngine<Driver>* engine = m_engine;
  return engine->Submit(
      account,
      [engine, account]() { engine->DriverRef().Accounts().Unblock(account); },
      timeout);
}

template <typename Driver>
[[nodiscard]] Future<std::monostate> AsyncAccounts<Driver>::UnblockAll(
    std::chrono::nanoseconds timeout) {
  AsyncEngine<Driver>* engine = m_engine;
  return engine->Submit(
      EngineWideRoutingKey(),
      [engine]() { engine->DriverRef().Accounts().UnblockAll(); }, timeout);
}

template <typename Driver>
[[nodiscard]] Future<std::optional<::openpit::accounts::AccountBlockError>>
AsyncAccounts<Driver>::ReplaceBlockReason(::openpit::param::AccountId account,
                                          std::string reason,
                                          std::chrono::nanoseconds timeout) {
  return m_engine->Call(
      account,
      [account, reason = std::move(reason)](Driver& driver) {
        return driver.Accounts().ReplaceBlockReason(account, reason);
      },
      timeout);
}

template <typename Driver>
[[nodiscard]] Future<std::optional<::openpit::accounts::AccountBlockError>>
AsyncAccounts<Driver>::BlockGroup(::openpit::param::AccountGroupId group,
                                  std::string reason,
                                  std::chrono::nanoseconds timeout) {
  return m_engine->Call(
      GroupRoutingKey(group),
      [group, reason = std::move(reason)](Driver& driver) {
        return driver.Accounts().BlockGroup(group, reason);
      },
      timeout);
}

template <typename Driver>
[[nodiscard]] Future<std::optional<::openpit::accounts::AccountBlockError>>
AsyncAccounts<Driver>::UnblockGroup(::openpit::param::AccountGroupId group,
                                    std::chrono::nanoseconds timeout) {
  return m_engine->Call(
      GroupRoutingKey(group),
      [group](Driver& driver) { return driver.Accounts().UnblockGroup(group); },
      timeout);
}

template <typename Driver>
[[nodiscard]] Future<std::optional<::openpit::accounts::AccountBlockError>>
AsyncAccounts<Driver>::ReplaceGroupBlockReason(
    ::openpit::param::AccountGroupId group, std::string reason,
    std::chrono::nanoseconds timeout) {
  return m_engine->Call(
      GroupRoutingKey(group),
      [group, reason = std::move(reason)](Driver& driver) {
        return driver.Accounts().ReplaceGroupBlockReason(group, reason);
      },
      timeout);
}

//------------------------------------------------------------------------------
// TypedBuilder

/// \brief Typed builder stage for a fixed number of account shards.
//
// Second stage after `TypedShardedBuilder`/`TypedDynamicBuilder` advance from
// `TypedBuilder`. The builder reuses the generic `Builder<Driver>` chain
// verbatim and wraps the resulting `AsyncEngine<Driver>` into a
// `TypedAsyncEngine<Driver>`.
template <typename Driver>
class TypedShardedBuilder {
 public:
  [[nodiscard]] TypedAsyncEngine<Driver> Build() {
    return TypedAsyncEngine<Driver>(m_inner.Build());
  }

 private:
  template <typename PeerDriver>
  friend class TypedBuilder;

  explicit TypedShardedBuilder(ShardedBuilder<Driver> inner)
      : m_inner(std::move(inner)) {}

  ShardedBuilder<Driver> m_inner;
};

/// \brief Typed builder stage for demand-created account queues.
template <typename Driver>
class TypedDynamicBuilder {
 public:
  TypedDynamicBuilder& MaxQueues(std::size_t maxQueues) {
    m_inner.MaxQueues(maxQueues);
    return *this;
  }

  TypedDynamicBuilder& IdleCleanupAfter(std::chrono::nanoseconds idle) {
    m_inner.IdleCleanupAfter(idle);
    return *this;
  }

  [[nodiscard]] TypedAsyncEngine<Driver> Build() {
    return TypedAsyncEngine<Driver>(m_inner.Build());
  }

 private:
  template <typename PeerDriver>
  friend class TypedBuilder;

  explicit TypedDynamicBuilder(DynamicBuilder<Driver> inner)
      : m_inner(std::move(inner)) {}

  DynamicBuilder<Driver> m_inner;
};

/// \brief Entry builder for `TypedAsyncEngine`.
//
// Entry point of the typed builder chain. Wraps the generic `Builder<Driver>`,
// exposing the same configuration knobs, then advances to a strategy stage that
// produces a `TypedAsyncEngine`.
template <typename Driver>
class TypedBuilder {
 public:
  explicit TypedBuilder(Driver& driver) : m_inner(driver) {}

  TypedBuilder& WithStopUnderlying(StopUnderlying stop) {
    m_inner.WithStopUnderlying(std::move(stop));
    return *this;
  }

  TypedBuilder& WithObserver(Observer& observer) {
    m_inner.WithObserver(observer);
    return *this;
  }

  TypedBuilder& WithQueueCapacity(std::size_t capacity) {
    m_inner.WithQueueCapacity(capacity);
    return *this;
  }

  TypedBuilder& WithSlowSubmitThreshold(std::chrono::nanoseconds threshold) {
    m_inner.WithSlowSubmitThreshold(threshold);
    return *this;
  }

  [[nodiscard]] TypedShardedBuilder<Driver> Sharded(std::size_t workers) {
    return TypedShardedBuilder<Driver>(m_inner.Sharded(workers));
  }

  [[nodiscard]] TypedDynamicBuilder<Driver> Dynamic() {
    return TypedDynamicBuilder<Driver>(m_inner.Dynamic());
  }

 private:
  Builder<Driver> m_inner;
};

/// \brief Owning typed async engine built over the default `EngineAdapter`.
//
// Convenience wrapper returned by `MakeTypedAsyncEngine`. It owns the adapter
// object that the typed engine borrows, so callers do not need to manage a
// separate driver lifetime for the common `openpit::Engine` case. It does not
// own the source engine, whose stable-address requirement still applies.
class OwnedTypedAsyncEngine {
 public:
  using Driver = EngineAdapter;

  OwnedTypedAsyncEngine(const OwnedTypedAsyncEngine&) = delete;
  OwnedTypedAsyncEngine& operator=(const OwnedTypedAsyncEngine&) = delete;
  OwnedTypedAsyncEngine(OwnedTypedAsyncEngine&&) noexcept = default;
  OwnedTypedAsyncEngine& operator=(OwnedTypedAsyncEngine&&) = delete;
  ~OwnedTypedAsyncEngine() = default;

  [[nodiscard]] Future<StartOutcome<Driver>> StartPreTrade(
      std::unique_ptr<const ::openpit::Order> order,
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    return m_engine.StartPreTrade(std::move(order), timeout);
  }

  template <
      typename OrderT,
      std::enable_if_t<
          std::is_base_of_v<::openpit::Order, std::decay_t<OrderT>>, int> = 0>
  [[nodiscard]] Future<StartOutcome<Driver>> StartPreTrade(
      OrderT&& order,
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    return m_engine.StartPreTrade(std::forward<OrderT>(order), timeout);
  }

  [[nodiscard]] Future<ExecuteOutcome<Driver>> ExecutePreTrade(
      std::unique_ptr<const ::openpit::Order> order,
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    return m_engine.ExecutePreTrade(std::move(order), timeout);
  }

  template <
      typename OrderT,
      std::enable_if_t<
          std::is_base_of_v<::openpit::Order, std::decay_t<OrderT>>, int> = 0>
  [[nodiscard]] Future<ExecuteOutcome<Driver>> ExecutePreTrade(
      OrderT&& order,
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    return m_engine.ExecutePreTrade(std::forward<OrderT>(order), timeout);
  }

  // Transfers ownership of `order`. On `SubmitCancelled`, `QueueLimit`, or
  // `Stopped`, the caller MUST retry from a retained upstream payload or an
  // independent copy of the exact concrete order.
  [[nodiscard]] Future<DropCopyOutcome<Driver>> ApplyDropCopy(
      std::unique_ptr<const ::openpit::Order> order,
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    return m_engine.ApplyDropCopy(std::move(order), timeout);
  }

  // A non-const rvalue order is moved; an lvalue or const rvalue is copied.
  // Pass an lvalue to retain a retry payload. An unnamed const rvalue temporary
  // leaves no caller-owned payload. A payload whose decayed static type is
  // exactly `openpit::Order` is rejected at compile time. A reference whose
  // static type is a concrete intermediate base such as
  // `openpit::model::Order`, but whose dynamic type is more derived, throws
  // `openpit::Error` synchronously. Type-erased callers use the pointer
  // overload and retain an independent payload before transferring ownership.
  // On `SubmitCancelled`, `QueueLimit`, or `Stopped`, the caller MUST retry.
  template <
      typename OrderT,
      std::enable_if_t<
          std::is_base_of_v<::openpit::Order, std::decay_t<OrderT>>, int> = 0>
  [[nodiscard]] Future<DropCopyOutcome<Driver>> ApplyDropCopy(
      OrderT&& order,
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    return m_engine.ApplyDropCopy(std::forward<OrderT>(order), timeout);
  }

  // Transfers ownership of `report`. On `SubmitCancelled`, `QueueLimit`, or
  // `Stopped`, the caller MUST retry from a retained upstream message or an
  // independent copy of the exact concrete report.
  [[nodiscard]] Future<::openpit::PostTradeResult> ApplyExecutionReport(
      std::unique_ptr<const ::openpit::ExecutionReport> report,
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    return m_engine.ApplyExecutionReport(std::move(report), timeout);
  }

  // A non-const rvalue report is moved; an lvalue or const rvalue is copied.
  // Copying deep-clones a fill's pre-trade lock and can throw. Pass an lvalue
  // to retain a retry payload. A named const object cast to an rvalue is
  // copied, but only the named original survives for retry; an unnamed const
  // rvalue temporary leaves no caller-owned payload.
  //
  // A payload whose decayed static type is exactly `openpit::ExecutionReport`
  // is rejected at compile time. A reference whose static type is the concrete
  // intermediate base `openpit::model::ExecutionReport`, but whose dynamic type
  // is more derived, throws `openpit::Error` synchronously before ownership
  // transfer. Type-erased callers must use the pointer overload and retain an
  // upstream message or independent concrete copy before transfer.
  //
  // On `SubmitCancelled`, `QueueLimit`, or `Stopped`, the caller MUST retry.
  template <typename ExecutionReportT,
            std::enable_if_t<std::is_base_of_v<::openpit::ExecutionReport,
                                               std::decay_t<ExecutionReportT>>,
                             int> = 0>
  [[nodiscard]] Future<::openpit::PostTradeResult> ApplyExecutionReport(
      ExecutionReportT&& report,
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    return m_engine.ApplyExecutionReport(std::forward<ExecutionReportT>(report),
                                         timeout);
  }

  // `adjustments` is by value: passing an lvalue copies it and keeps the
  // caller's batch available, while passing an rvalue consumes it. The local
  // batch is moved into the queued task. On `SubmitCancelled`, `QueueLimit`,
  // or `Stopped`, the caller MUST retry from a retained batch.
  template <typename Adjustment>
  [[nodiscard]] Future<AdjustmentOutcome> ApplyAccountAdjustment(
      ::openpit::param::AccountId accountId,
      std::vector<Adjustment> adjustments,
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    return m_engine.ApplyAccountAdjustment(accountId, std::move(adjustments),
                                           timeout);
  }

  [[nodiscard]] AsyncAccounts<Driver> Accounts() noexcept {
    return m_engine.Accounts();
  }

  [[nodiscard]] Future<std::monostate> Submit(
      ::openpit::param::AccountId accountId, std::function<void()> fn,
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    return m_engine.Submit(accountId, std::move(fn), timeout);
  }

  [[nodiscard]] std::optional<Error> Exclusive(
      const std::function<void(Driver&)>& fn,
      std::chrono::nanoseconds timeout) {
    return m_engine.Exclusive(fn, timeout);
  }

  [[nodiscard]] bool StopGraceful(
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    return m_engine.StopGraceful(timeout);
  }

  [[nodiscard]] bool StopHard(
      std::chrono::nanoseconds timeout = std::chrono::nanoseconds(0)) {
    return m_engine.StopHard(timeout);
  }

  [[nodiscard]] TypedAsyncEngine<Driver>& Typed() noexcept { return m_engine; }
  [[nodiscard]] const TypedAsyncEngine<Driver>& Typed() const noexcept {
    return m_engine;
  }

 private:
  friend OwnedTypedAsyncEngine MakeTypedAsyncEngine(
      const ::openpit::Engine& engine, std::size_t workers);

  OwnedTypedAsyncEngine(std::unique_ptr<Driver> driver, std::size_t workers)
      : m_driver(std::move(driver)),
        m_engine(TypedBuilder<Driver>(*m_driver).Sharded(workers).Build()) {}

  std::unique_ptr<Driver> m_driver;
  TypedAsyncEngine<Driver> m_engine;
};

/// \brief Builds a sharded typed async engine over `openpit::Engine`.
//
// Shortcut for the common production path. The returned wrapper owns the
// `EngineAdapter`; the same source engine object must outlive the async wrapper
// at its original address and must not be moved. Rvalue engines are rejected at
// compile time.
[[nodiscard]] inline OwnedTypedAsyncEngine MakeTypedAsyncEngine(
    const ::openpit::Engine& engine, std::size_t workers) {
  auto driver = std::make_unique<EngineAdapter>(engine);
  return OwnedTypedAsyncEngine(std::move(driver), workers);
}

OwnedTypedAsyncEngine MakeTypedAsyncEngine(::openpit::Engine&&,
                                           std::size_t) = delete;
OwnedTypedAsyncEngine MakeTypedAsyncEngine(const ::openpit::Engine&&,
                                           std::size_t) = delete;

}  // namespace openpit::asyncengine
