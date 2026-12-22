// SPDX-License-Identifier: GPL-3.0-only

#pragma once

#include <memory>
#include <utility>

#include <libqalculate/Number.h>

#include "rust/cxx.h"

namespace wmde::calc {

enum class Fault : std::uint8_t;

// A real number of libqalculate: an exact fraction for as long as it stays one, an interval
// of floating point numbers after that.
struct Value {
    explicit Value(::Number number) : number(std::move(number)) {}

    ::Number number;
};

void start();

std::unique_ptr<Value> parse(rust::Str text);
std::unique_ptr<Value> copy(const Value &value);
rust::String print(const Value &value);

// Each changes `value` in place and says what is wrong with the result; a value with a fault
// is not to be used any more.
Fault add(Value &value, const Value &other);
Fault subtract(Value &value, const Value &other);
Fault multiply(Value &value, const Value &other);
Fault divide(Value &value, const Value &other);
Fault square(Value &value);
Fault root(Value &value);
Fault reciprocal(Value &value);
void negate(Value &value);

}  // namespace wmde::calc
