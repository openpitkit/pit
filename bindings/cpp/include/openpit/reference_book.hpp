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

#include "openpit/detail/handle.hpp"
#include "openpit/error.hpp"
#include "openpit/instrument_id.hpp"
#include "openpit/model/model.hpp"

#include <openpit.h>

#include <cstdint>
#include <optional>

namespace openpit {

// Outcome of a reference-book registration. Boundary failures throw Error.
enum class ReferenceBookRegisterStatus : std::uint8_t {
  Ok = 0,
  DuplicateId = 1,
  DuplicateInstrument = 2,
};

// Value result from a reference-book registration.
struct ReferenceBookRegisterResult {
  std::optional<InstrumentId> instrumentId;
  std::optional<InstrumentId> conflictingInstrumentId;
  std::optional<model::Instrument> conflictingInstrument;
  ReferenceBookRegisterStatus status = ReferenceBookRegisterStatus::Ok;

  [[nodiscard]] bool Ok() const noexcept {
    return status == ReferenceBookRegisterStatus::Ok;
  }
};

namespace detail {

struct ReferenceBookDeleter {
  void operator()(OpenPitReferenceBook* handle) const noexcept {
    openpit_destroy_reference_book(handle);
  }
};

}  // namespace detail

// Move-only RAII owner for the instrument ID registry.
class ReferenceBook {
 public:
  ReferenceBook() : m_handle(openpit_create_reference_book()) {
    if (!m_handle) {
      throw Error("openpit_create_reference_book failed");
    }
  }

  [[nodiscard]] explicit operator bool() const noexcept {
    return static_cast<bool>(m_handle);
  }

  [[nodiscard]] ReferenceBookRegisterResult Register(
      const model::Instrument& instrument) {
    const OpenPitInstrument raw = ::openpit::detail::Native(instrument);
    OpenPitInstrumentId id = 0;
    OpenPitSharedString* error = nullptr;
    const OpenPitReferenceBookRegisterStatus status =
        openpit_reference_book_register(m_handle.Get(), &raw, &id, &error);
    return MapRegister(status, error, "openpit_reference_book_register", id,
                       instrument, std::nullopt);
  }

  [[nodiscard]] ReferenceBookRegisterResult Register(
      const model::Instrument& instrument, InstrumentId id) {
    const OpenPitInstrument raw = ::openpit::detail::Native(instrument);
    OpenPitInstrumentId resolved = 0;
    OpenPitSharedString* error = nullptr;
    const OpenPitReferenceBookRegisterStatus status =
        openpit_reference_book_register_with_id(m_handle.Get(), &raw,
                                                ::openpit::detail::Native(id),
                                                &resolved, &error);
    return MapRegister(status, error, "openpit_reference_book_register_with_id",
                       resolved, instrument, id);
  }

  [[nodiscard]] std::optional<InstrumentId> Resolve(
      const model::Instrument& instrument) const {
    const OpenPitInstrument raw = ::openpit::detail::Native(instrument);
    OpenPitInstrumentId id = 0;
    if (!openpit_reference_book_resolve(m_handle.Get(), &raw, &id)) {
      return std::nullopt;
    }
    return InstrumentId(id);
  }

 private:
  [[nodiscard]] static ReferenceBookRegisterResult MapRegister(
      OpenPitReferenceBookRegisterStatus status, OpenPitSharedString* error,
      const char* fallback, OpenPitInstrumentId id,
      const model::Instrument& instrument,
      std::optional<InstrumentId> requestedId) {
    if (status == OpenPitReferenceBookRegisterStatus_Error) {
      detail::ThrowFromSharedString(error, fallback);
    }
    ReferenceBookRegisterResult result;
    result.status = static_cast<ReferenceBookRegisterStatus>(status);
    if (result.Ok()) {
      result.instrumentId = InstrumentId(id);
    } else if (status == OpenPitReferenceBookRegisterStatus_DuplicateId) {
      result.conflictingInstrumentId = requestedId;
    } else if (status ==
               OpenPitReferenceBookRegisterStatus_DuplicateInstrument) {
      result.conflictingInstrument = instrument;
    }
    return result;
  }

  detail::Handle<OpenPitReferenceBook, detail::ReferenceBookDeleter> m_handle;
};

}  // namespace openpit
