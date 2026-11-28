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

template <typename Derived, typename Traits> class ExactValue {
public:
  // ruleid: money-no-float-cpp
  [[nodiscard]] static Derived FromDouble(double value) {
    NativeType native{};
    ::OpenPitParamError *error = nullptr;
    // ruleid: money-no-float-cpp
    if (!Traits::FromDouble(value, &native, &error)) {
      Throw(error, "construction from double");
    }
    return Derived(native);
  }

  // ruleid: money-no-float-cpp
  [[nodiscard]] static Derived FromDoubleRounded(double value,
                                                 std::uint32_t scale,
                                                 RoundingStrategy rounding) {
    NativeType native{};
    ::OpenPitParamError *error = nullptr;
    // ruleid: money-no-float-cpp
    if (!Traits::FromDoubleRounded(value, scale, NativeRounding(rounding),
                                   &native, &error)) {
      Throw(error, "rounded construction from double");
    }
    return Derived(native);
  }

  // ruleid: money-no-float-cpp
  [[nodiscard]] double ToDouble() const {
    // ruleid: money-no-float-cpp
    double result = 0.0;
    ::OpenPitParamError *error = nullptr;
    // ruleid: money-no-float-cpp
    if (!Traits::ToDouble(m_value, &result, &error)) {
      Throw(error, "double conversion");
    }
    return result;
  }

  // ruleid: money-no-float-cpp
  [[nodiscard]] Derived CheckedMulFloat(double scalar) const {
    // ruleid: money-no-float-cpp
    return ApplyScalar(Traits::CheckedMulFloat, scalar,
                       "floating-point multiplication");
  }

  // ruleid: money-no-float-cpp
  [[nodiscard]] Derived CheckedDivFloat(double divisor) const {
    // ruleid: money-no-float-cpp
    return ApplyScalar(Traits::CheckedDivFloat, divisor,
                       "floating-point division");
  }

  // ruleid: money-no-float-cpp
  [[nodiscard]] Derived CheckedRemFloat(double divisor) const {
    // ruleid: money-no-float-cpp
    return ApplyScalar(Traits::CheckedRemFloat, divisor,
                       "floating-point remainder");
  }

  template <typename Scalar,
            std::enable_if_t<std::is_floating_point_v<Scalar>, int> = 0>
  // ok: money-no-float-cpp
  static Derived FromInt64(Scalar) = delete;
  template <typename Scalar,
            std::enable_if_t<std::is_floating_point_v<Scalar>, int> = 0>
  // ok: money-no-float-cpp
  static Derived FromUint64(Scalar) = delete;
  template <typename Scalar,
            std::enable_if_t<std::is_floating_point_v<Scalar>, int> = 0>
  // ok: money-no-float-cpp
  Derived CheckedMulInt(Scalar) const = delete;
  template <typename Scalar,
            std::enable_if_t<std::is_floating_point_v<Scalar>, int> = 0>
  // ok: money-no-float-cpp
  Derived CheckedMulUint(Scalar) const = delete;
  template <typename Scalar,
            std::enable_if_t<std::is_floating_point_v<Scalar>, int> = 0>
  // ok: money-no-float-cpp
  Derived CheckedDivInt(Scalar) const = delete;
  template <typename Scalar,
            std::enable_if_t<std::is_floating_point_v<Scalar>, int> = 0>
  // ok: money-no-float-cpp
  Derived CheckedDivUint(Scalar) const = delete;
  template <typename Scalar,
            std::enable_if_t<std::is_floating_point_v<Scalar>, int> = 0>
  // ok: money-no-float-cpp
  Derived CheckedRemInt(Scalar) const = delete;
  template <typename Scalar,
            std::enable_if_t<std::is_floating_point_v<Scalar>, int> = 0>
  // ok: money-no-float-cpp
  Derived CheckedRemUint(Scalar) const = delete;
  // ok: money-no-float-cpp
  static Derived FromInt64(std::int64_t value) { return Derived(value); }
  // ok: money-no-float-cpp
  static Derived FromUint64(std::uint64_t value) { return Derived(value); }
  // ok: money-no-float-cpp
  static Derived FromString(std::string_view value) { return Parse(value); }
  // ok: money-no-float-cpp
  static Derived FromDecimal(Decimal value) { return Derived(value); }
  // ok: money-no-float-cpp
  Derived CheckedMulInt(std::int64_t value) const { return Multiply(value); }
  // ok: money-no-float-cpp
  Derived CheckedDivUint(std::uint64_t value) const { return Divide(value); }
};

struct ValueTraits {
  // ruleid: money-no-float-cpp
  static constexpr auto FromDouble = CreateFromFloat;
  // ruleid: money-no-float-cpp
  static constexpr auto FromDoubleRounded = CreateFloatRounded;
  // ruleid: money-no-float-cpp
  static constexpr auto ToDouble = ToFloat;
  // ruleid: money-no-float-cpp
  static constexpr auto CheckedMulFloat = MultiplyFloat;
  // ruleid: money-no-float-cpp
  static constexpr auto CheckedDivFloat = DivideFloat;
  // ruleid: money-no-float-cpp
  static constexpr auto CheckedRemFloat = RemainderFloat;
  // ok: money-no-float-cpp
  static constexpr auto FromInt64 = CreateFromSigned;
  // ok: money-no-float-cpp
  static constexpr auto FromUint64 = CreateFromUnsigned;
  // ok: money-no-float-cpp
  static constexpr auto FromString = CreateFromString;
};

void leverage_and_non_money_numbers() {
  // ok: money-no-float-cpp
  auto leverage = Leverage::FromFloat(10.1);
  // ok: money-no-float-cpp
  auto temperature = 23.5;
}

// ok: money-no-float-cpp
constexpr auto CONTINUED_MESSAGE = "decimal text \
or an integer number";

struct ContinuedExactValue {
  // ruleid: money-no-float-cpp
  [[nodiscard]] double ToDouble() const {
    // ruleid: money-no-float-cpp
    double result = 0.0;
    ::OpenPitParamError *error = nullptr;
    // ruleid: money-no-float-cpp
    if (!Traits::ToDouble(m_value, &result, &error)) {
      Throw(error, "double conversion");
    }
    return result;
  }
};

// ok: money-no-float-cpp
constexpr auto AFTER_CONTINUATION = "exact text";

class Leverage final {
public:
  // ruleid: money-no-float-cpp
  [[nodiscard]] Notional CalculateMarginRequired(double notional) const;

  // ok: money-no-float-cpp
  static constexpr float Step = 0.1F;

  // ok: money-no-float-cpp
  [[nodiscard]] static Leverage FromFloat(float multiplier) {
    const auto raw = std::round(static_cast<double>(multiplier) * Scale);
    return Leverage(raw);
  }

  // ok: money-no-float-cpp
  [[nodiscard]] constexpr float Value() const noexcept {
    return static_cast<float>(m_value) / static_cast<float>(Scale);
  }

  // ruleid: money-no-float-cpp
  [[nodiscard]] Notional MarginAfterValue(double notional) const {
    return Notional{};
  }
};
