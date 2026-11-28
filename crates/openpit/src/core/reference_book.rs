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

use std::collections::{HashMap, HashSet};
use std::fmt::{Display, Formatter};

use super::{Instrument, InstrumentId};

/// Error returned when an instrument registration conflicts with an existing
/// reference-book entry.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ReferenceBookRegistrationError {
    /// The supplied ID already names a different registered instrument.
    DuplicateId {
        /// The conflicting instrument ID.
        instrument_id: InstrumentId,
    },
    /// The supplied instrument is already registered under a different ID.
    DuplicateInstrument {
        /// The conflicting instrument.
        instrument: Instrument,
    },
}

impl Display for ReferenceBookRegistrationError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DuplicateId { instrument_id } => {
                write!(f, "instrument id {} is already registered", instrument_id.0)
            }
            Self::DuplicateInstrument { instrument } => {
                write!(f, "instrument {:?} is already registered", instrument)
            }
        }
    }
}

impl std::error::Error for ReferenceBookRegistrationError {}

/// Registry of stable instrument IDs, independent of market-data registration.
///
/// A reference book assigns or records stable [`InstrumentId`] values.
/// Market-data registration is independent. To share an ID across both
/// registries, pass it to
/// [`MarketDataService::register_with_id`].
///
/// [`MarketDataService::register_with_id`]:
/// crate::marketdata::MarketDataService::register_with_id
#[derive(Default)]
pub struct ReferenceBook {
    ids: HashSet<InstrumentId>,
    by_instrument: HashMap<Instrument, InstrumentId>,
    next_auto_id: u64,
}

impl ReferenceBook {
    /// Creates an empty reference book.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers an instrument under the next available automatically assigned
    /// ID.
    ///
    /// # Errors
    ///
    /// Returns [`ReferenceBookRegistrationError::DuplicateInstrument`] when the
    /// instrument is already registered.
    pub fn register(
        &mut self,
        instrument: Instrument,
    ) -> Result<InstrumentId, ReferenceBookRegistrationError> {
        if self.by_instrument.contains_key(&instrument) {
            return Err(ReferenceBookRegistrationError::DuplicateInstrument { instrument });
        }

        let instrument_id = self.next_auto_id();
        self.insert(instrument, instrument_id);
        Ok(instrument_id)
    }

    /// Registers an instrument under a caller-assigned ID.
    ///
    /// This permits a caller to share an explicit identity with a separate
    /// market-data registration without coupling the two registries.
    ///
    /// # Errors
    ///
    /// - Returns [`ReferenceBookRegistrationError::DuplicateId`] when `id` is
    ///   already registered.
    /// - Returns [`ReferenceBookRegistrationError::DuplicateInstrument`] when
    ///   `instrument` is already registered.
    pub fn register_with_id(
        &mut self,
        instrument: Instrument,
        instrument_id: InstrumentId,
    ) -> Result<InstrumentId, ReferenceBookRegistrationError> {
        if self.by_instrument.contains_key(&instrument) {
            return Err(ReferenceBookRegistrationError::DuplicateInstrument { instrument });
        }
        if self.ids.contains(&instrument_id) {
            return Err(ReferenceBookRegistrationError::DuplicateId { instrument_id });
        }

        self.insert(instrument, instrument_id);
        Ok(instrument_id)
    }

    /// Resolves an instrument to its registered ID.
    pub fn resolve(&self, instrument: &Instrument) -> Option<InstrumentId> {
        self.by_instrument.get(instrument).copied()
    }

    fn next_auto_id(&mut self) -> InstrumentId {
        loop {
            let candidate = InstrumentId(self.next_auto_id);
            self.next_auto_id += 1;
            if !self.ids.contains(&candidate) {
                return candidate;
            }
        }
    }

    fn insert(&mut self, instrument: Instrument, instrument_id: InstrumentId) {
        self.by_instrument.insert(instrument, instrument_id);
        self.ids.insert(instrument_id);
        if self.next_auto_id == instrument_id.0 {
            self.next_auto_id += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::param::Asset;

    use super::{Instrument, InstrumentId, ReferenceBook, ReferenceBookRegistrationError};

    fn instrument() -> Instrument {
        Instrument::new(
            Asset::new("AAPL").expect("asset code must be valid"),
            Asset::new("USD").expect("asset code must be valid"),
        )
    }

    #[test]
    fn resolves_registered_instruments() {
        let mut book = ReferenceBook::new();
        let instrument = instrument();
        let instrument_id = InstrumentId::new(42);

        assert_eq!(
            book.register_with_id(instrument.clone(), instrument_id),
            Ok(instrument_id)
        );
        assert_eq!(book.resolve(&instrument), Some(instrument_id));
    }

    #[test]
    fn auto_registration_skips_caller_assigned_ids() {
        let mut book = ReferenceBook::new();
        let first = instrument();
        let second = Instrument::new(Asset::new("MSFT").unwrap(), Asset::new("USD").unwrap());
        let third = Instrument::new(Asset::new("NVDA").unwrap(), Asset::new("USD").unwrap());
        let reserved = InstrumentId::new(1);
        assert_eq!(book.register_with_id(first.clone(), reserved), Ok(reserved));
        assert_eq!(book.register(second), Ok(InstrumentId::new(0)));
        assert_eq!(book.register(third), Ok(InstrumentId::new(2)));
        assert_eq!(book.resolve(&first), Some(reserved));
    }

    #[test]
    fn rejects_duplicate_ids_and_instruments() {
        let mut book = ReferenceBook::new();
        let aapl = instrument();
        let msft = Instrument::new(
            Asset::new("MSFT").expect("asset code must be valid"),
            Asset::new("USD").expect("asset code must be valid"),
        );
        let id = InstrumentId::new(42);

        assert_eq!(book.register_with_id(aapl.clone(), id), Ok(id));
        assert_eq!(
            book.register_with_id(msft, id),
            Err(ReferenceBookRegistrationError::DuplicateId { instrument_id: id })
        );
        assert_eq!(
            book.register_with_id(aapl.clone(), InstrumentId::new(43)),
            Err(ReferenceBookRegistrationError::DuplicateInstrument { instrument: aapl })
        );
    }

    #[test]
    fn marketdata_instrument_id_is_the_core_type() {
        let core_id = InstrumentId::new(7);
        let marketdata_id: crate::marketdata::InstrumentId = core_id;

        assert_eq!(marketdata_id, core_id);
    }
}
