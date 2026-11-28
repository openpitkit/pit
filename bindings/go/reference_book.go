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
	"errors"
	"fmt"
	"runtime"
	"sync"

	"go.openpit.dev/openpit/internal/native"
	"go.openpit.dev/openpit/param"
)

// Errors returned by ReferenceBook registration.
var (
	// ErrReferenceBookDuplicateID reports an instrument ID that is already
	// registered in this book.
	ErrReferenceBookDuplicateID = errors.New("reference book: instrument id is already registered")
	// ErrReferenceBookDuplicateInstrument reports an instrument that is already
	// registered under a different ID.
	ErrReferenceBookDuplicateInstrument = errors.New(
		"reference book: instrument is already registered",
	)
	// ErrReferenceBookClosed reports an operation attempted after Close.
	ErrReferenceBookClosed = errors.New("reference book: already closed")
)

// ReferenceBookRegistrationErrorKind identifies a reference-book conflict.
type ReferenceBookRegistrationErrorKind uint8

const (
	// ReferenceBookRegistrationErrorKindDuplicateID identifies an ID collision.
	ReferenceBookRegistrationErrorKindDuplicateID ReferenceBookRegistrationErrorKind = iota + 1
	// ReferenceBookRegistrationErrorKindDuplicateInstrument identifies an
	// instrument registered under another ID.
	ReferenceBookRegistrationErrorKindDuplicateInstrument
)

// ReferenceBookRegistrationError carries a reference-book conflict payload.
// Exactly one of InstrumentID and Instrument is set according to Kind.
type ReferenceBookRegistrationError struct {
	Instrument   *param.Instrument
	InstrumentID *InstrumentID
	Kind         ReferenceBookRegistrationErrorKind
}

func (e *ReferenceBookRegistrationError) Error() string {
	switch e.Kind {
	case ReferenceBookRegistrationErrorKindDuplicateID:
		if e.InstrumentID != nil {
			return fmt.Sprintf("instrument id %s is already registered", *e.InstrumentID)
		}
	case ReferenceBookRegistrationErrorKindDuplicateInstrument:
		if e.Instrument != nil {
			return fmt.Sprintf("instrument %s is already registered", *e.Instrument)
		}
	}
	return "reference-book registration failed"
}

// Unwrap preserves the corresponding sentinel for errors.Is.
func (e *ReferenceBookRegistrationError) Unwrap() error {
	switch e.Kind {
	case ReferenceBookRegistrationErrorKindDuplicateID:
		return ErrReferenceBookDuplicateID
	case ReferenceBookRegistrationErrorKindDuplicateInstrument:
		return ErrReferenceBookDuplicateInstrument
	default:
		return nil
	}
}

// ReferenceBook assigns instrument IDs independently of market data.
//
// Lifecycle and concurrency: the caller owns this handle and releases it with
// Close. Close is idempotent and may be called concurrently with itself and
// with any other method on the same value. Methods with an error result return
// ErrReferenceBookClosed after Close; Resolve returns its zero result.
type ReferenceBook struct {
	mu     sync.RWMutex
	handle native.ReferenceBook
}

// NewReferenceBook creates an empty instrument reference book.
func NewReferenceBook() *ReferenceBook {
	return &ReferenceBook{handle: native.CreateReferenceBook()}
}

// Close releases this reference-book handle. It is safe to call more than
// once; subsequent calls have no effect.
func (b *ReferenceBook) Close() {
	b.mu.Lock()
	defer b.mu.Unlock()
	if b.handle == nil {
		return
	}
	native.DestroyReferenceBook(b.handle)
	b.handle = nil
}

// Register assigns the next available ID to instrument.
func (b *ReferenceBook) Register(instrument param.Instrument) (InstrumentID, error) {
	b.mu.RLock()
	defer b.mu.RUnlock()
	if b.handle == nil {
		return InstrumentID{}, ErrReferenceBookClosed
	}
	status, id, err := native.ReferenceBookRegister(b.handle, instrument.Handle())
	runtime.KeepAlive(instrument)
	switch status {
	case native.ReferenceBookRegisterStatusOK:
		return newInstrumentIDFromHandle(id), nil
	case native.ReferenceBookRegisterStatusDuplicateInstrument:
		return InstrumentID{}, &ReferenceBookRegistrationError{
			Instrument: &instrument,
			Kind:       ReferenceBookRegistrationErrorKindDuplicateInstrument,
		}
	case native.ReferenceBookRegisterStatusError:
		return InstrumentID{}, err
	default:
		return InstrumentID{}, fmt.Errorf("openpit_reference_book_register: unexpected status %d", status)
	}
}

// RegisterWithID records instrument under caller-assigned id. The same ID can
// be reused with marketdata.Service.RegisterWithID without coupling the two
// registries.
func (b *ReferenceBook) RegisterWithID(
	instrument param.Instrument,
	id InstrumentID,
) (InstrumentID, error) {
	b.mu.RLock()
	defer b.mu.RUnlock()
	if b.handle == nil {
		return InstrumentID{}, ErrReferenceBookClosed
	}
	status, outID, err := native.ReferenceBookRegisterWithID(
		b.handle,
		instrument.Handle(),
		id.Handle(),
	)
	runtime.KeepAlive(instrument)
	switch status {
	case native.ReferenceBookRegisterStatusOK:
		return newInstrumentIDFromHandle(outID), nil
	case native.ReferenceBookRegisterStatusDuplicateID:
		return InstrumentID{}, &ReferenceBookRegistrationError{
			InstrumentID: &id,
			Kind:         ReferenceBookRegistrationErrorKindDuplicateID,
		}
	case native.ReferenceBookRegisterStatusDuplicateInstrument:
		return InstrumentID{}, &ReferenceBookRegistrationError{
			Instrument: &instrument,
			Kind:       ReferenceBookRegistrationErrorKindDuplicateInstrument,
		}
	case native.ReferenceBookRegisterStatusError:
		return InstrumentID{}, err
	default:
		return InstrumentID{}, fmt.Errorf("openpit_reference_book_register_with_id: unexpected status %d", status)
	}
}

// Resolve returns instrument's registered ID and whether it is present.
func (b *ReferenceBook) Resolve(instrument param.Instrument) (InstrumentID, bool) {
	b.mu.RLock()
	defer b.mu.RUnlock()
	if b.handle == nil {
		return InstrumentID{}, false
	}
	id, ok := native.ReferenceBookResolve(b.handle, instrument.Handle())
	runtime.KeepAlive(instrument)
	return newInstrumentIDFromHandle(id), ok
}
