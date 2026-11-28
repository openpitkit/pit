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

//! FFI surface for the core instrument ID registry.

#![allow(clippy::not_unsafe_ptr_arg_deref)]

use openpit::{InstrumentId, ReferenceBook, ReferenceBookRegistrationError};

use crate::instrument::{import_instrument, import_required_instrument, OpenPitInstrument};
use crate::last_error::{write_error, OpenPitOutError};
use crate::marketdata::OpenPitInstrumentId;

/// Registration result for a reference book.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenPitReferenceBookRegisterStatus {
    /// The instrument was registered and `out_id` was populated.
    Ok = 0,
    /// The supplied ID is already registered.
    DuplicateId = 1,
    /// The supplied instrument is already registered.
    DuplicateInstrument = 2,
    /// The input payload or handle was invalid.
    Error = 255,
}

/// Opaque handle to a core instrument reference book.
pub struct OpenPitReferenceBook {
    inner: ReferenceBook,
}

/// Creates an empty core instrument reference book.
///
/// The returned handle is caller-owned and must be released with
/// [`openpit_destroy_reference_book`].
#[no_mangle]
pub extern "C" fn openpit_create_reference_book() -> *mut OpenPitReferenceBook {
    Box::into_raw(Box::new(OpenPitReferenceBook {
        inner: ReferenceBook::new(),
    }))
}

/// Releases a caller-owned reference-book handle.
///
/// Passing null is allowed and has no effect.
#[no_mangle]
pub extern "C" fn openpit_destroy_reference_book(book: *mut OpenPitReferenceBook) {
    if book.is_null() {
        return;
    }
    unsafe { drop(Box::from_raw(book)) };
}

/// Registers `instrument` under the next available reference-book ID.
///
/// `out_id` receives the assigned ID on success. The function reports duplicate
/// registrations through its return status; malformed inputs use `out_error`.
#[no_mangle]
pub extern "C" fn openpit_reference_book_register(
    book: *mut OpenPitReferenceBook,
    instrument: *const OpenPitInstrument,
    out_id: *mut OpenPitInstrumentId,
    out_error: OpenPitOutError,
) -> OpenPitReferenceBookRegisterStatus {
    if book.is_null() {
        write_error(out_error, "reference book is null");
        return OpenPitReferenceBookRegisterStatus::Error;
    }
    if instrument.is_null() {
        write_error(out_error, "instrument is null");
        return OpenPitReferenceBookRegisterStatus::Error;
    }
    if out_id.is_null() {
        write_error(out_error, "out_id is null");
        return OpenPitReferenceBookRegisterStatus::Error;
    }
    let Ok(instrument) = import_required_instrument(unsafe { &*instrument })
        .map_err(|message| write_error(out_error, &message))
    else {
        return OpenPitReferenceBookRegisterStatus::Error;
    };
    match unsafe { &mut *book }.inner.register(instrument) {
        Ok(instrument_id) => {
            unsafe { *out_id = instrument_id.as_u64() };
            OpenPitReferenceBookRegisterStatus::Ok
        }
        Err(ReferenceBookRegistrationError::DuplicateInstrument { .. }) => {
            OpenPitReferenceBookRegisterStatus::DuplicateInstrument
        }
        Err(ReferenceBookRegistrationError::DuplicateId { .. }) => {
            OpenPitReferenceBookRegisterStatus::DuplicateId
        }
        Err(error) => {
            write_error(out_error, error.to_string().as_str());
            OpenPitReferenceBookRegisterStatus::Error
        }
    }
}

/// Registers `instrument` under a caller-assigned `instrument_id`.
///
/// `out_id` receives the same ID on success. The supplied ID can be reused in
/// an independent market-data registration.
#[no_mangle]
pub extern "C" fn openpit_reference_book_register_with_id(
    book: *mut OpenPitReferenceBook,
    instrument: *const OpenPitInstrument,
    instrument_id: OpenPitInstrumentId,
    out_id: *mut OpenPitInstrumentId,
    out_error: OpenPitOutError,
) -> OpenPitReferenceBookRegisterStatus {
    if book.is_null() {
        write_error(out_error, "reference book is null");
        return OpenPitReferenceBookRegisterStatus::Error;
    }
    if instrument.is_null() {
        write_error(out_error, "instrument is null");
        return OpenPitReferenceBookRegisterStatus::Error;
    }
    if out_id.is_null() {
        write_error(out_error, "out_id is null");
        return OpenPitReferenceBookRegisterStatus::Error;
    }
    let Ok(instrument) = import_required_instrument(unsafe { &*instrument })
        .map_err(|message| write_error(out_error, &message))
    else {
        return OpenPitReferenceBookRegisterStatus::Error;
    };
    match unsafe { &mut *book }
        .inner
        .register_with_id(instrument, InstrumentId::new(instrument_id))
    {
        Ok(registered_id) => {
            unsafe { *out_id = registered_id.as_u64() };
            OpenPitReferenceBookRegisterStatus::Ok
        }
        Err(ReferenceBookRegistrationError::DuplicateId { .. }) => {
            OpenPitReferenceBookRegisterStatus::DuplicateId
        }
        Err(ReferenceBookRegistrationError::DuplicateInstrument { .. }) => {
            OpenPitReferenceBookRegisterStatus::DuplicateInstrument
        }
        Err(error) => {
            write_error(out_error, error.to_string().as_str());
            OpenPitReferenceBookRegisterStatus::Error
        }
    }
}

/// Resolves an instrument to its reference-book ID.
///
/// Returns `true` and populates `out_id` when the instrument is registered.
/// Returns `false` when it is absent or an input pointer is null.
#[no_mangle]
pub extern "C" fn openpit_reference_book_resolve(
    book: *const OpenPitReferenceBook,
    instrument: *const OpenPitInstrument,
    out_id: *mut OpenPitInstrumentId,
) -> bool {
    if book.is_null() || instrument.is_null() || out_id.is_null() {
        return false;
    }
    let Ok(Some(instrument)) = import_instrument(unsafe { &*instrument }) else {
        return false;
    };
    let Some(instrument_id) = unsafe { &*book }.inner.resolve(&instrument) else {
        return false;
    };
    unsafe { *out_id = instrument_id.as_u64() };
    true
}

#[cfg(test)]
mod tests {
    use std::ptr;

    use super::{
        openpit_create_reference_book, openpit_destroy_reference_book,
        openpit_reference_book_register, openpit_reference_book_register_with_id,
        openpit_reference_book_resolve, OpenPitInstrumentId, OpenPitReferenceBookRegisterStatus,
    };
    use crate::instrument::OpenPitInstrument;
    use crate::last_error::OpenPitOutError;
    use crate::string::OpenPitStringView;

    fn instrument() -> OpenPitInstrument {
        OpenPitInstrument {
            underlying_asset: OpenPitStringView::from_utf8("AAPL"),
            settlement_asset: OpenPitStringView::from_utf8("USD"),
        }
    }

    #[test]
    fn reference_book_round_trips_ids() {
        let book = openpit_create_reference_book();
        let instrument = instrument();
        let mut id: OpenPitInstrumentId = 0;

        assert_eq!(
            openpit_reference_book_register(
                book,
                &instrument,
                &mut id,
                ptr::null_mut::<_>() as OpenPitOutError,
            ),
            OpenPitReferenceBookRegisterStatus::Ok
        );
        let mut resolved = 0;
        assert!(openpit_reference_book_resolve(
            book,
            &instrument,
            &mut resolved
        ));
        assert_eq!(resolved, id);
        openpit_destroy_reference_book(book);
    }

    #[test]
    fn reference_book_rejects_duplicate_instrument() {
        let book = openpit_create_reference_book();
        let instrument = instrument();
        let mut id = 0;
        assert_eq!(
            openpit_reference_book_register_with_id(
                book,
                &instrument,
                42,
                &mut id,
                ptr::null_mut::<_>() as OpenPitOutError,
            ),
            OpenPitReferenceBookRegisterStatus::Ok
        );
        assert_eq!(
            openpit_reference_book_register_with_id(
                book,
                &instrument,
                43,
                &mut id,
                ptr::null_mut::<_>() as OpenPitOutError,
            ),
            OpenPitReferenceBookRegisterStatus::DuplicateInstrument
        );
        openpit_destroy_reference_book(book);
    }
}
