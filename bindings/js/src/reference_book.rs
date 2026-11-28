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

//! Core instrument reference-book bindings.

use js_sys::{Object, Reflect};
use openpit::{ReferenceBook, ReferenceBookRegistrationError};
use wasm_bindgen::prelude::*;

use crate::domain::{resolve_instrument_id, InstrumentIdLike};
use crate::error::{make_error_with, ErrorKind};
use crate::marketdata::{InstrumentLike, JsInstrument};
use crate::param::ids::JsInstrumentId;
use crate::policy::CallbackErrorScope;

/// Caller-owned registry of stable instrument identities.
///
/// Every method reads or writes the shared book, so every one of them throws
/// `InternalError` once a module panic has poisoned the module instance.
#[wasm_bindgen(js_name = ReferenceBook)]
pub struct JsReferenceBook {
    inner: ReferenceBook,
}

impl Default for JsReferenceBook {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen(js_class = ReferenceBook)]
impl JsReferenceBook {
    /// Creates an empty reference book.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            inner: ReferenceBook::new(),
        }
    }

    /// Registers `instrument` under the next available instrument id.
    ///
    /// # Errors
    ///
    /// Throws `ReferenceBookRegistrationError` when the instrument is already
    /// registered, or `TypeError` for a malformed instrument or an unknown
    /// init key, or `AssetError` for an invalid asset.
    #[wasm_bindgen(js_name = register)]
    pub fn register(&mut self, instrument: InstrumentLike) -> Result<JsInstrumentId, JsValue> {
        CallbackErrorScope::ensure_not_poisoned()?;
        let instrument = JsInstrument::coerce(instrument.into())?;
        self.inner
            .register(instrument)
            .map(JsInstrumentId::from_inner)
            .map_err(reference_book_registration_error_to_js)
    }

    /// Registers `instrument` under a caller-selected stable identifier.
    ///
    /// # Errors
    ///
    /// Throws `ReferenceBookRegistrationError` when the id or instrument is
    /// already registered, or `TypeError` for a malformed instrument or an
    /// unknown init key, `AssetError` for an invalid asset, or `ParamError`
    /// for an invalid identifier.
    #[wasm_bindgen(js_name = registerWithId)]
    pub fn register_with_id(
        &mut self,
        instrument: InstrumentLike,
        instrument_id: InstrumentIdLike,
    ) -> Result<JsInstrumentId, JsValue> {
        CallbackErrorScope::ensure_not_poisoned()?;
        let instrument = JsInstrument::coerce(instrument.into())?;
        let instrument_id = resolve_instrument_id(instrument_id.into())?;
        self.inner
            .register_with_id(instrument, instrument_id)
            .map(JsInstrumentId::from_inner)
            .map_err(reference_book_registration_error_to_js)
    }

    /// Resolves `instrument` to a registered id, or returns `undefined`.
    ///
    /// # Errors
    ///
    /// Throws `TypeError` for a malformed instrument or an unknown init key,
    /// or `AssetError` for an invalid asset.
    #[wasm_bindgen(js_name = resolve)]
    pub fn resolve(&self, instrument: InstrumentLike) -> Result<Option<JsInstrumentId>, JsValue> {
        CallbackErrorScope::ensure_not_poisoned()?;
        let instrument = JsInstrument::coerce(instrument.into())?;
        Ok(self
            .inner
            .resolve(&instrument)
            .map(JsInstrumentId::from_inner))
    }
}

fn reference_book_registration_error_to_js(error: ReferenceBookRegistrationError) -> JsValue {
    let message = error.to_string();
    let payload = Object::new();
    let kind = match error {
        ReferenceBookRegistrationError::DuplicateId { instrument_id } => {
            let _ = Reflect::set(
                &payload,
                &JsValue::from_str("instrumentId"),
                &JsInstrumentId::from_inner(instrument_id).into(),
            );
            "DuplicateId"
        }
        ReferenceBookRegistrationError::DuplicateInstrument { instrument } => {
            let _ = Reflect::set(
                &payload,
                &JsValue::from_str("instrument"),
                &JsInstrument::from_inner(instrument).into(),
            );
            "DuplicateInstrument"
        }
        _ => "Unknown",
    };
    let _ = Reflect::set(
        &payload,
        &JsValue::from_str("kind"),
        &JsValue::from_str(kind),
    );
    make_error_with(
        ErrorKind::ReferenceBookRegistration,
        &message,
        Some(kind),
        payload.into(),
        JsValue::UNDEFINED,
    )
}
