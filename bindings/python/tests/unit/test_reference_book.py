# Copyright The Pit Project Owners. All rights reserved.
# SPDX-License-Identifier: Apache-2.0
#
# Licensed under the Apache License, Version 2.0 (the "License");
# you may not use this file except in compliance with the License.
# You may obtain a copy of the License at
#
#     http://www.apache.org/licenses/LICENSE-2.0
#
# Unless required by applicable law or agreed to in writing, software
# distributed under the License is distributed on an "AS IS" BASIS,
# WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
# See the License for the specific language governing permissions and
# limitations under the License.
#
# Please see https://openpit.dev and the OWNERS file for details.

import openpit
import pytest


def instrument(symbol: str = "AAPL") -> openpit.core.Instrument:
    return openpit.core.Instrument(
        openpit.param.Asset(symbol),
        openpit.param.Asset("USD"),
    )


@pytest.mark.unit
def test_reference_book_resolves_ids() -> None:
    book = openpit.core.ReferenceBook()
    identifier = openpit.core.InstrumentId(42)
    aapl = instrument()

    assert book.register_with_id(aapl, identifier) == identifier
    assert book.resolve(aapl) == identifier


@pytest.mark.unit
def test_reference_book_reports_duplicate_registrations() -> None:
    book = openpit.core.ReferenceBook()
    identifier = openpit.core.InstrumentId(42)
    book.register_with_id(instrument(), identifier)

    with pytest.raises(openpit.core.ReferenceBookRegistrationError) as duplicate_id:
        book.register_with_id(instrument("MSFT"), identifier)
    assert duplicate_id.value.instrument_id == identifier
    assert duplicate_id.value.instrument is None

    with pytest.raises(
        openpit.core.ReferenceBookRegistrationError,
    ) as duplicate_instrument:
        book.register_with_id(instrument(), openpit.core.InstrumentId(43))
    assert duplicate_instrument.value.instrument_id is None
    assert duplicate_instrument.value.instrument.underlying_asset == "AAPL"


@pytest.mark.unit
def test_marketdata_aliases_id() -> None:
    assert openpit.marketdata.InstrumentId is openpit.core.InstrumentId
