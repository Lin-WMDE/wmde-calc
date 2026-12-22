// SPDX-License-Identifier: GPL-3.0-only

#include "wmde-calc/src/engine/bridge.h"

#include <string>

#include <libqalculate/qalculate.h>

#include "wmde-calc/src/engine/mod.rs.h"

namespace wmde::calc {

namespace {

// Digits kept in what is no longer an exact fraction. The window shows 16 of them; the rest
// is what a chain of roots and quotients may lose.
constexpr int KEPT_DIGITS = 40;

// The largest power of ten a result may reach, and the smallest.
constexpr long int LIMIT = 10000;

// What came out of an operation, checked before anyone reads it.
Fault settle(::Number &number) {
    static const ::Number largest(1, 1, LIMIT);
    static const ::Number smallest(1, 1, -LIMIT);

    if (number.hasImaginaryPart()) {
        return Fault::Invalid;
    }
    if (number.includesInfinity()) {
        return Fault::Overflow;
    }
    if (number.isZero()) {
        return Fault::None;
    }
    if (!number.isNonZero()) {
        // The interval has zero inside: the operands were equal to the last digit known, as
        // in the square of the root of 2 minus 2.
        number.clear();
        return Fault::None;
    }
    ::Number size(number);
    size.abs();
    if (size.isGreaterThan(largest)) {
        return Fault::Overflow;
    }
    if (size.isLessThan(smallest)) {
        return Fault::Underflow;
    }
    return Fault::None;
}

}  // namespace

// Definitions - functions, units, currencies - are not loaded: arithmetic needs none of them.
//
// The overloads of Calculator that take a time limit are not to be called: they start a
// thread of the library's own, which holds the lock of a stdio pipe while it waits for work,
// and exit() then waits for that lock forever.
void start() {
    if (CALCULATOR == nullptr) {
        // true: digits and signs do not depend on the locale; the window localises them.
        new ::Calculator(true);
        CALCULATOR->setPrecision(KEPT_DIGITS);
    }
}

std::unique_ptr<Value> parse(rust::Str text) {
    return std::make_unique<Value>(::Number(std::string(text)));
}

std::unique_ptr<Value> copy(const Value &value) {
    return std::make_unique<Value>(value.number);
}

rust::String print(const Value &value) {
    ::PrintOptions options;
    options.min_exp = EXP_PRECISION;
    options.number_fraction_format = FRACTION_DECIMAL;
    options.interval_display = INTERVAL_DISPLAY_SIGNIFICANT_DIGITS;
    options.use_unicode_signs = false;
    return rust::String::lossy(value.number.print(options));
}

Fault add(Value &value, const Value &other) {
    return value.number.add(other.number) ? settle(value.number) : Fault::Overflow;
}

Fault subtract(Value &value, const Value &other) {
    return value.number.subtract(other.number) ? settle(value.number) : Fault::Overflow;
}

Fault multiply(Value &value, const Value &other) {
    return value.number.multiply(other.number) ? settle(value.number) : Fault::Overflow;
}

Fault divide(Value &value, const Value &other) {
    if (other.number.isZero()) {
        return value.number.isZero() ? Fault::Undefined : Fault::DivisionByZero;
    }
    return value.number.divide(other.number) ? settle(value.number) : Fault::Overflow;
}

Fault square(Value &value) {
    return value.number.square() ? settle(value.number) : Fault::Overflow;
}

Fault root(Value &value) {
    if (value.number.isNegative()) {
        return Fault::Invalid;
    }
    return value.number.sqrt() ? settle(value.number) : Fault::Overflow;
}

Fault reciprocal(Value &value) {
    if (value.number.isZero()) {
        return Fault::DivisionByZero;
    }
    return value.number.recip() ? settle(value.number) : Fault::Overflow;
}

void negate(Value &value) {
    value.number.negate();
}

}  // namespace wmde::calc
