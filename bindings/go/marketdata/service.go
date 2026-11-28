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

// Package marketdata exposes the Go binding for the OpenPit market-data
// service: a registry of instruments and their latest quotes, shared between
// a feed that publishes quotes and the policies that read them.
package marketdata

import (
	"errors"
	"fmt"
	"runtime"
	"runtime/cgo"
	"sync"
	"time"

	"go.openpit.dev/openpit/internal/callback"
	"go.openpit.dev/openpit/internal/mdhandle"
	"go.openpit.dev/openpit/internal/native"
	"go.openpit.dev/openpit/param"
	"go.openpit.dev/openpit/pkg/optional"
)

// Errors returned by Service.Get, mirroring the SDK MarketDataError variants.
var (
	// ErrServiceClosed reports an operation attempted after Close released this
	// service handle.
	ErrServiceClosed = errors.New("market-data service already closed")
	// ErrUnknownInstrument reports that the requested instrument is not
	// registered with the service.
	ErrUnknownInstrument = errors.New("unknown instrument")
	// ErrQuoteUnavailable reports that no usable quote is available for the
	// instrument (never pushed or cleared).
	ErrQuoteUnavailable = errors.New("quote unavailable")
	// ErrQuoteExpired reports that the selected quote aged past its effective
	// TTL. Service.Get returns the stale quote together with this error.
	ErrQuoteExpired = errors.New("quote expired")
	// ErrInvalidQuoteResolution reports that a quote-resolution value is not
	// one of the documented selectors.
	ErrInvalidQuoteResolution = errors.New("invalid quote resolution")
	// ErrAccountGroupResolution reports that the caller's AccountInfo could not
	// supply the reading account's group, so no bucket could be selected on its
	// behalf.
	ErrAccountGroupResolution = errors.New("account group resolution failed")
)

// ErrNoTarget is returned by PushFor when both the account and account-group
// slices are empty (no target was specified).
var ErrNoTarget = errors.New("no target accounts or groups specified")

//------------------------------------------------------------------------------
// Service

// Service wraps a native market-data service handle.
//
// A service is a shared, reference-counted registry: Clone hands out an
// additional handle to the same underlying service so that, for example, a feed
// and a policy can operate on identical state.
//
// Lifecycle and concurrency: the caller owns this handle and releases it with
// Close. Close is idempotent and may be called concurrently with itself and
// with any other method on the same value. Methods with an error result return
// ErrServiceClosed after Close; other methods return their zero value or do
// nothing. Concurrent use of the underlying service itself additionally
// requires FullSync, chosen at builder time.
type Service struct {
	mu     sync.RWMutex
	handle native.MarketDataService
}

func newServiceFromHandle(handle native.MarketDataService) *Service {
	return &Service{handle: handle}
}

// Close releases this market-data service handle. The underlying service stays
// alive while other handles to it exist.
//
// Idempotency: safe to call more than once; subsequent calls are no-ops.
func (s *Service) Close() {
	s.mu.Lock()
	defer s.mu.Unlock()
	if s.handle == nil {
		return
	}
	native.DestroyMarketDataService(s.handle)
	s.handle = nil
}

// Clone returns a new handle referring to the same market-data service. The
// returned handle must be released independently with Close. Returns
// ErrServiceClosed after Close: a nil *Service would only surface later, as a
// nil-pointer dereference far from the closed handle that caused it.
func (s *Service) Clone() (*Service, error) {
	s.mu.RLock()
	defer s.mu.RUnlock()
	if s.handle == nil {
		return nil, ErrServiceClosed
	}
	return newServiceFromHandle(native.MarketDataServiceClone(s.handle)), nil
}

// cloneHandle returns a caller-owned native handle to the same service. Unlike
// the old borrowed Handle escape hatch, this handle remains valid if
// Service.Close runs concurrently. It stays off the public API because
// releasing it needs internal/native; mdhandle carries it to the policy
// builders of this module.
func (s *Service) cloneHandle() (native.MarketDataService, error) {
	s.mu.RLock()
	defer s.mu.RUnlock()
	if s.handle == nil {
		return nil, ErrServiceClosed
	}
	return native.MarketDataServiceClone(s.handle), nil
}

func init() {
	mdhandle.Clone = func(service any) (native.MarketDataService, error) {
		s, ok := service.(*Service)
		if !ok {
			return nil, mdhandle.ErrUnknownService
		}
		return s.cloneHandle()
	}
}

// Register registers instrument with the service-wide default TTL and returns
// its auto-assigned id.
func (s *Service) Register(instrument param.Instrument) (InstrumentID, error) {
	s.mu.RLock()
	defer s.mu.RUnlock()
	if s.handle == nil {
		return InstrumentID{}, ErrServiceClosed
	}
	status, id, err := native.MarketDataServiceRegister(s.handle, instrument.Handle())
	runtime.KeepAlive(instrument)
	switch status {
	case native.MarketDataRegisterStatusOk:
		return newInstrumentIDFromHandle(id), nil
	case native.MarketDataRegisterStatusAlreadyRegistered:
		return InstrumentID{}, &AlreadyRegisteredError{Instrument: instrument}
	case native.MarketDataRegisterStatusError:
		return InstrumentID{}, err
	default:
		return InstrumentID{}, fmt.Errorf("openpit_marketdata_service_register: unexpected status %d", status)
	}
}

// RegisterWithTTL registers instrument with a per-instrument TTL override and
// returns its auto-assigned id.
func (s *Service) RegisterWithTTL(
	instrument param.Instrument,
	ttl QuoteTTL,
) (InstrumentID, error) {
	s.mu.RLock()
	defer s.mu.RUnlock()
	if s.handle == nil {
		return InstrumentID{}, ErrServiceClosed
	}
	status, id, err := native.MarketDataServiceRegisterWithTTL(
		s.handle,
		instrument.Handle(),
		ttl.Handle(),
	)
	runtime.KeepAlive(instrument)
	switch status {
	case native.MarketDataRegisterStatusOk:
		return newInstrumentIDFromHandle(id), nil
	case native.MarketDataRegisterStatusAlreadyRegistered:
		return InstrumentID{}, &AlreadyRegisteredError{Instrument: instrument}
	case native.MarketDataRegisterStatusError:
		return InstrumentID{}, err
	default:
		return InstrumentID{}, fmt.Errorf("openpit_marketdata_service_register_with_ttl: unexpected status %d", status)
	}
}

// RegisterWithID registers instrument under the caller-supplied id with the
// service-wide default TTL and returns that id.
func (s *Service) RegisterWithID(
	instrument param.Instrument,
	id InstrumentID,
) (InstrumentID, error) {
	s.mu.RLock()
	defer s.mu.RUnlock()
	if s.handle == nil {
		return InstrumentID{}, ErrServiceClosed
	}
	status, outID, err := native.MarketDataServiceRegisterWithID(
		s.handle,
		instrument.Handle(),
		id.Handle(),
	)
	runtime.KeepAlive(instrument)
	switch status {
	case native.MarketDataRegisterStatusOk:
		return newInstrumentIDFromHandle(outID), nil
	case native.MarketDataRegisterStatusDuplicateID:
		return InstrumentID{}, &RegistrationError{
			Kind:         RegistrationErrorKindDuplicateID,
			InstrumentID: &id,
		}
	case native.MarketDataRegisterStatusDuplicateInstrument:
		return InstrumentID{}, &RegistrationError{
			Kind:       RegistrationErrorKindDuplicateInstrument,
			Instrument: &instrument,
		}
	case native.MarketDataRegisterStatusError:
		return InstrumentID{}, err
	default:
		return InstrumentID{}, fmt.Errorf("openpit_marketdata_service_register_with_id: unexpected status %d", status)
	}
}

// RegisterWithIDAndTTL registers instrument under the caller-supplied id with a
// per-instrument TTL override and returns that id.
func (s *Service) RegisterWithIDAndTTL(
	instrument param.Instrument,
	id InstrumentID,
	ttl QuoteTTL,
) (InstrumentID, error) {
	s.mu.RLock()
	defer s.mu.RUnlock()
	if s.handle == nil {
		return InstrumentID{}, ErrServiceClosed
	}
	status, outID, err := native.MarketDataServiceRegisterWithIDAndTTL(
		s.handle,
		instrument.Handle(),
		id.Handle(),
		ttl.Handle(),
	)
	runtime.KeepAlive(instrument)
	switch status {
	case native.MarketDataRegisterStatusOk:
		return newInstrumentIDFromHandle(outID), nil
	case native.MarketDataRegisterStatusDuplicateID:
		return InstrumentID{}, &RegistrationError{
			Kind:         RegistrationErrorKindDuplicateID,
			InstrumentID: &id,
		}
	case native.MarketDataRegisterStatusDuplicateInstrument:
		return InstrumentID{}, &RegistrationError{
			Kind:       RegistrationErrorKindDuplicateInstrument,
			Instrument: &instrument,
		}
	case native.MarketDataRegisterStatusError:
		return InstrumentID{}, err
	default:
		return InstrumentID{}, fmt.Errorf("openpit_marketdata_service_register_with_id_and_ttl: unexpected status %d", status)
	}
}

// PushFor publishes one quote observation for instrumentID, replacing the
// stored snapshot for each specified account and group. A missing quote field
// is absent from the observation, not retained from an older one. sourceAge is
// the time between observation and publication; a negative value is clamped to
// zero. At least one account or group must be supplied; passing empty slices
// returns ErrNoTarget. To target the default ("everyone-else") bucket, include
// [param.DefaultAccountGroup] in accountGroupIDs. An uninitialized element of
// accountGroupIDs returns [param.ErrUninitializedAccountGroupID] and publishes
// nothing: the service would take it as the default bucket.
func (s *Service) PushFor(
	instrumentID InstrumentID,
	quote Quote,
	sourceAge time.Duration,
	accountIDs []param.AccountID,
	accountGroupIDs []param.AccountGroupID,
) error {
	for i, g := range accountGroupIDs {
		if !g.IsInitialized() {
			return fmt.Errorf(
				"account group %d: %w",
				i,
				param.ErrUninitializedAccountGroupID,
			)
		}
	}
	s.mu.RLock()
	defer s.mu.RUnlock()
	if s.handle == nil {
		return ErrServiceClosed
	}
	nativeAccounts := make([]native.ParamAccountID, len(accountIDs))
	for i, a := range accountIDs {
		nativeAccounts[i] = a.Handle()
	}
	nativeGroups := make([]native.ParamAccountGroupID, len(accountGroupIDs))
	for i, g := range accountGroupIDs {
		nativeGroups[i] = g.Handle()
	}
	status, err := native.MarketDataServicePushFor(
		s.handle,
		instrumentID.Handle(),
		quote.Handle(),
		sourceAge,
		nativeAccounts,
		nativeGroups,
	)
	switch status {
	case native.MarketDataRegisterStatusOk:
		return nil
	case native.MarketDataRegisterStatusUnknownInstrument:
		return newUnknownInstrumentIDError(instrumentID)
	case native.MarketDataRegisterStatusNoTarget:
		return ErrNoTarget
	case native.MarketDataRegisterStatusError:
		return err
	default:
		return fmt.Errorf("openpit_marketdata_service_push_for: unexpected status %d", status)
	}
}

// SetInstrumentTTL updates the TTL of an already-registered instrument.
func (s *Service) SetInstrumentTTL(instrumentID InstrumentID, ttl QuoteTTL) error {
	s.mu.RLock()
	defer s.mu.RUnlock()
	if s.handle == nil {
		return ErrServiceClosed
	}
	status := native.MarketDataServiceSetInstrumentTTL(
		s.handle,
		instrumentID.Handle(),
		ttl.Handle(),
	)
	switch status {
	case native.MarketDataRegisterStatusOk:
		return nil
	case native.MarketDataRegisterStatusUnknownInstrument:
		return newUnknownInstrumentIDError(instrumentID)
	default:
		return fmt.Errorf("openpit_marketdata_service_set_instrument_ttl: unexpected status %d", status)
	}
}

// ClearInstrumentTTL removes the per-instrument TTL override for instrumentID,
// reverting to the service-wide default.
func (s *Service) ClearInstrumentTTL(instrumentID InstrumentID) error {
	s.mu.RLock()
	defer s.mu.RUnlock()
	if s.handle == nil {
		return ErrServiceClosed
	}
	status := native.MarketDataServiceClearInstrumentTTL(s.handle, instrumentID.Handle())
	switch status {
	case native.MarketDataRegisterStatusOk:
		return nil
	case native.MarketDataRegisterStatusUnknownInstrument:
		return newUnknownInstrumentIDError(instrumentID)
	default:
		return fmt.Errorf("openpit_marketdata_service_clear_instrument_ttl: unexpected status %d", status)
	}
}

// SetAccountTTL sets a service-wide TTL override for all instruments when
// read by accountID.
func (s *Service) SetAccountTTL(accountID param.AccountID, ttl QuoteTTL) {
	s.mu.RLock()
	defer s.mu.RUnlock()
	if s.handle == nil {
		return
	}
	native.MarketDataServiceSetAccountTTL(s.handle, accountID.Handle(), ttl.Handle())
}

// ClearAccountTTL removes the per-account TTL override.
func (s *Service) ClearAccountTTL(accountID param.AccountID) {
	s.mu.RLock()
	defer s.mu.RUnlock()
	if s.handle == nil {
		return
	}
	native.MarketDataServiceClearAccountTTL(s.handle, accountID.Handle())
}

// SetAccountGroupTTL sets a service-wide TTL override for all instruments when
// read by accountGroupID. Pass [param.DefaultAccountGroup] to target the
// service-level default-group TTL. Returns
// [param.ErrUninitializedAccountGroupID] when accountGroupID is uninitialized:
// the service would take it as the default group. It is a no-op on a closed
// service.
func (s *Service) SetAccountGroupTTL(accountGroupID param.AccountGroupID, ttl QuoteTTL) error {
	if !accountGroupID.IsInitialized() {
		return param.ErrUninitializedAccountGroupID
	}
	s.mu.RLock()
	defer s.mu.RUnlock()
	if s.handle == nil {
		return nil
	}
	native.MarketDataServiceSetAccountGroupTTL(s.handle, accountGroupID.Handle(), ttl.Handle())
	return nil
}

// ClearAccountGroupTTL removes the per-group TTL override. Pass
// [param.DefaultAccountGroup] to target the service-level default-group TTL.
// Returns [param.ErrUninitializedAccountGroupID] when accountGroupID is
// uninitialized: the service would take it as the default group. It is a no-op
// on a closed service.
func (s *Service) ClearAccountGroupTTL(accountGroupID param.AccountGroupID) error {
	if !accountGroupID.IsInitialized() {
		return param.ErrUninitializedAccountGroupID
	}
	s.mu.RLock()
	defer s.mu.RUnlock()
	if s.handle == nil {
		return nil
	}
	native.MarketDataServiceClearAccountGroupTTL(s.handle, accountGroupID.Handle())
	return nil
}

// SetInstrumentAccountTTL sets a per-instrument, per-account TTL override.
func (s *Service) SetInstrumentAccountTTL(
	instrumentID InstrumentID,
	accountID param.AccountID,
	ttl QuoteTTL,
) error {
	s.mu.RLock()
	defer s.mu.RUnlock()
	if s.handle == nil {
		return ErrServiceClosed
	}
	status := native.MarketDataServiceSetInstrumentAccountTTL(
		s.handle,
		instrumentID.Handle(),
		accountID.Handle(),
		ttl.Handle(),
	)
	switch status {
	case native.MarketDataRegisterStatusOk:
		return nil
	case native.MarketDataRegisterStatusUnknownInstrument:
		return newUnknownInstrumentIDError(instrumentID)
	default:
		return fmt.Errorf("openpit_marketdata_service_set_instrument_account_ttl: unexpected status %d", status)
	}
}

// ClearInstrumentAccountTTL removes the per-instrument, per-account TTL
// override.
func (s *Service) ClearInstrumentAccountTTL(
	instrumentID InstrumentID,
	accountID param.AccountID,
) error {
	s.mu.RLock()
	defer s.mu.RUnlock()
	if s.handle == nil {
		return ErrServiceClosed
	}
	status := native.MarketDataServiceClearInstrumentAccountTTL(
		s.handle,
		instrumentID.Handle(),
		accountID.Handle(),
	)
	switch status {
	case native.MarketDataRegisterStatusOk:
		return nil
	case native.MarketDataRegisterStatusUnknownInstrument:
		return newUnknownInstrumentIDError(instrumentID)
	default:
		return fmt.Errorf("openpit_marketdata_service_clear_instrument_account_ttl: unexpected status %d", status)
	}
}

// SetInstrumentAccountGroupTTL sets a per-instrument, per-group TTL override.
// Pass [param.DefaultAccountGroup] to target the instrument's default-group
// TTL cell. Returns [param.ErrUninitializedAccountGroupID] when accountGroupID
// is uninitialized: the service would take it as the default group.
func (s *Service) SetInstrumentAccountGroupTTL(
	instrumentID InstrumentID,
	accountGroupID param.AccountGroupID,
	ttl QuoteTTL,
) error {
	if !accountGroupID.IsInitialized() {
		return param.ErrUninitializedAccountGroupID
	}
	s.mu.RLock()
	defer s.mu.RUnlock()
	if s.handle == nil {
		return ErrServiceClosed
	}
	status := native.MarketDataServiceSetInstrumentAccountGroupTTL(
		s.handle,
		instrumentID.Handle(),
		accountGroupID.Handle(),
		ttl.Handle(),
	)
	switch status {
	case native.MarketDataRegisterStatusOk:
		return nil
	case native.MarketDataRegisterStatusUnknownInstrument:
		return newUnknownInstrumentIDError(instrumentID)
	default:
		return fmt.Errorf("openpit_marketdata_service_set_instrument_account_group_ttl: unexpected status %d", status)
	}
}

// ClearInstrumentAccountGroupTTL removes the per-instrument, per-group TTL
// override. Pass [param.DefaultAccountGroup] to target the instrument's
// default-group TTL cell. Returns [param.ErrUninitializedAccountGroupID] when
// accountGroupID is uninitialized: the service would take it as the default
// group.
func (s *Service) ClearInstrumentAccountGroupTTL(
	instrumentID InstrumentID,
	accountGroupID param.AccountGroupID,
) error {
	if !accountGroupID.IsInitialized() {
		return param.ErrUninitializedAccountGroupID
	}
	s.mu.RLock()
	defer s.mu.RUnlock()
	if s.handle == nil {
		return ErrServiceClosed
	}
	status := native.MarketDataServiceClearInstrumentAccountGroupTTL(
		s.handle,
		instrumentID.Handle(),
		accountGroupID.Handle(),
	)
	switch status {
	case native.MarketDataRegisterStatusOk:
		return nil
	case native.MarketDataRegisterStatusUnknownInstrument:
		return newUnknownInstrumentIDError(instrumentID)
	default:
		return fmt.Errorf("openpit_marketdata_service_clear_instrument_account_group_ttl: unexpected status %d", status)
	}
}

// Clear clears the stored quote for instrumentID. It is a no-op if
// instrumentID is not registered.
func (s *Service) Clear(instrumentID InstrumentID) {
	s.mu.RLock()
	defer s.mu.RUnlock()
	if s.handle == nil {
		return
	}
	native.MarketDataServiceClear(s.handle, instrumentID.Handle())
}

// Push publishes one quote observation for instrumentID, replacing the entire
// stored snapshot. A missing field is absent from the observation, not retained
// from an older quote. sourceAge is the time between observation and
// publication; a negative value is clamped to zero.
func (s *Service) Push(
	instrumentID InstrumentID,
	quote Quote,
	sourceAge time.Duration,
) error {
	s.mu.RLock()
	defer s.mu.RUnlock()
	if s.handle == nil {
		return ErrServiceClosed
	}
	status, err := native.MarketDataServicePush(
		s.handle,
		instrumentID.Handle(),
		quote.Handle(),
		sourceAge,
	)
	switch status {
	case native.MarketDataRegisterStatusOk:
		return nil
	case native.MarketDataRegisterStatusUnknownInstrument:
		return newUnknownInstrumentIDError(instrumentID)
	case native.MarketDataRegisterStatusError:
		return err
	default:
		return fmt.Errorf("openpit_marketdata_service_push: unexpected status %d", status)
	}
}

// PushByInstrument publishes one quote observation for instrument, replacing
// the stored snapshot, and returns the instrument's id. sourceAge is the time
// between observation and publication; a negative value is clamped to zero. If
// instrument is unregistered, a named slot is created with the service-default
// TTL.
func (s *Service) PushByInstrument(
	instrument param.Instrument,
	quote Quote,
	sourceAge time.Duration,
) (InstrumentID, error) {
	s.mu.RLock()
	defer s.mu.RUnlock()
	if s.handle == nil {
		return InstrumentID{}, ErrServiceClosed
	}
	id, err := native.MarketDataServicePushByInstrument(
		s.handle,
		instrument.Handle(),
		quote.Handle(),
		sourceAge,
	)
	runtime.KeepAlive(instrument)
	if err != nil {
		return InstrumentID{}, err
	}
	return newInstrumentIDFromHandle(id), nil
}

// GetOptional reads the latest quote for instrumentID with account-aware
// resolution.
// Policy callbacks pass their context's cheaper snapshotted account/group;
// identical pair/resolution queries share one result for the engine call.
// See [AccountInfo] for group resolution timing and callback restrictions.
//
// An unknown instrument or an unavailable or expired quote yields an empty
// option without an error. Other errors, including ErrAccountGroupResolution,
// are returned as by [Service.Get].
func (s *Service) GetOptional(
	instrumentID InstrumentID,
	accountID param.AccountID,
	accountInfo AccountInfo,
	resolution QuoteResolution,
) (optional.Option[Quote], error) {
	quote, err := s.Get(instrumentID, accountID, accountInfo, resolution)
	if err == nil {
		return optional.Some(quote), nil
	}
	if errors.Is(err, ErrUnknownInstrument) || errors.Is(err, ErrQuoteUnavailable) ||
		errors.Is(err, ErrQuoteExpired) {
		return optional.None[Quote](), nil
	}
	return optional.None[Quote](), err
}

// Get reads the latest quote for instrumentID with account-aware resolution,
// distinguishing read failures: ErrUnknownInstrument when instrumentID is not
// registered, ErrQuoteUnavailable when it is registered but holds no usable
// quote under the given resolution, and ErrQuoteExpired when the selected quote
// aged past TTL.
// Policy callbacks use their context's snapshotted account/group instead of
// resolving public registries again; repeated quote queries share the call
// cache.
//
// When accountInfo cannot answer AccountGroup - it panics or answers with an
// uninitialized group - the read fails with ErrAccountGroupResolution (an
// *AccountGroupResolutionError carrying the panic value, or
// param.ErrUninitializedAccountGroupID). A failed resolution is never degraded
// into "the account has no group", which would move the read onto the
// default-group bucket and bypass every group-scoped rule.
//
// On ErrQuoteExpired, the returned Quote is the stale quote selected by the
// core service. Other errors return a zero Quote.
func (s *Service) Get(
	instrumentID InstrumentID,
	accountID param.AccountID,
	accountInfo AccountInfo,
	resolution QuoteResolution,
) (Quote, error) {
	s.mu.RLock()
	defer s.mu.RUnlock()
	if s.handle == nil {
		return Quote{}, ErrServiceClosed
	}
	state := &resolverState{info: accountInfo}
	stateHandle := cgo.NewHandle(state)
	status, quote := native.MarketDataServiceGet(
		s.handle,
		instrumentID.Handle(),
		accountID.Handle(),
		accountGroupResolverFnAddr(),
		callback.NewUserDataFromHandle(stateHandle),
		resolution,
	)
	stateHandle.Delete()
	switch status {
	case native.MarketDataGetStatusFound:
		return newQuoteFromHandle(quote), nil
	case native.MarketDataGetStatusUnavailable:
		return Quote{}, ErrQuoteUnavailable
	case native.MarketDataGetStatusUnknownInstrument:
		return Quote{}, ErrUnknownInstrument
	case native.MarketDataGetStatusQuoteExpired:
		return newQuoteFromHandle(quote), ErrQuoteExpired
	case native.MarketDataGetStatusAccountGroupFailed:
		return Quote{}, newAccountGroupResolutionError(state.failure, state.err)
	case native.MarketDataGetStatusError:
		return Quote{}, ErrInvalidQuoteResolution
	default:
		return Quote{}, fmt.Errorf("openpit_marketdata_service_get: unexpected status %d", status)
	}
}

// Resolve resolves instrument to its registered id. The boolean result is true
// only when the instrument is registered by name.
func (s *Service) Resolve(instrument param.Instrument) (InstrumentID, bool) {
	s.mu.RLock()
	defer s.mu.RUnlock()
	if s.handle == nil {
		return InstrumentID{}, false
	}
	id, ok := native.MarketDataServiceResolve(s.handle, instrument.Handle())
	runtime.KeepAlive(instrument)
	if !ok {
		return InstrumentID{}, false
	}
	return newInstrumentIDFromHandle(id), true
}

//------------------------------------------------------------------------------
// Builder

// Builder starts a standalone market-data Service. Obtain one via
// [NewBuilder] and choose its sync mode with [Builder.NoSync] or
// [Builder.FullSync]. An engine-shared service starts from
// [go.openpit.dev/openpit.SyncedEngineBuilder.MarketData] instead.
type Builder struct {
	defaultTTL QuoteTTL
}

// NewBuilder constructs a Builder from a default TTL.
func NewBuilder(ttl QuoteTTL) *Builder {
	return &Builder{defaultTTL: ttl}
}

// NoSync creates a builder that does not synchronize with the engine.
func (b *Builder) NoSync() *ReadyBuilder {
	return newReadyBuilder(native.SyncPolicyNone, b.defaultTTL)
}

// FullSync creates a builder to use full synchronization, making the
// resulting service safe for concurrent access from multiple goroutines.
func (b *Builder) FullSync() *ReadyBuilder {
	return newReadyBuilder(native.SyncPolicyFull, b.defaultTTL)
}

// ReadyBuilder builds a market-data Service once its sync mode is set. It is
// returned by [Builder.NoSync], [Builder.FullSync] and
// [go.openpit.dev/openpit.SyncedEngineBuilder.MarketData].
type ReadyBuilder struct {
	syncPolicy native.SyncPolicy
	defaultTTL QuoteTTL
}

func newReadyBuilder(syncPolicy native.SyncPolicy, defaultTTL QuoteTTL) *ReadyBuilder {
	return &ReadyBuilder{syncPolicy: syncPolicy, defaultTTL: defaultTTL}
}

// FullSync upgrades the builder to use full synchronization, making the
// resulting service safe for concurrent access from multiple goroutines.
func (b *ReadyBuilder) FullSync() *ReadyBuilder {
	return newReadyBuilder(native.SyncPolicyFull, b.defaultTTL)
}

// Build constructs the market-data service. On success, ownership of the
// returned service passes to the caller, who must release it by calling Close.
func (b *ReadyBuilder) Build() (*Service, error) {
	svc, err := native.CreateMarketDataService(b.syncPolicy, b.defaultTTL.Handle())
	if err != nil {
		return nil, err
	}
	return newServiceFromHandle(svc), nil
}
