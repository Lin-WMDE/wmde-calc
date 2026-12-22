// SPDX-License-Identifier: GPL-3.0-only

//! Arithmetic, done by libqalculate inside this process.
//!
//! The library keeps its state in one global object and is not thread safe, so everything
//! here belongs to the thread that started the engine: neither [`Engine`] nor [`Number`] can
//! be sent to another one.

use std::marker::PhantomData;

use cxx::UniquePtr;

use crate::format::Decimal;

#[cxx::bridge(namespace = "wmde::calc")]
mod ffi {
    /// Why an operation has no result to show.
    #[derive(Debug)]
    enum Fault {
        None,
        DivisionByZero,
        /// Zero divided by zero.
        Undefined,
        /// The root of a negative number.
        Invalid,
        Overflow,
        Underflow,
    }

    unsafe extern "C++" {
        include!("wmde-calc/src/engine/bridge.h");

        type Value;

        fn start();
        fn parse(text: &str) -> UniquePtr<Value>;
        fn copy(value: &Value) -> UniquePtr<Value>;
        fn print(value: &Value) -> String;

        fn add(value: Pin<&mut Value>, other: &Value) -> Fault;
        fn subtract(value: Pin<&mut Value>, other: &Value) -> Fault;
        fn multiply(value: Pin<&mut Value>, other: &Value) -> Fault;
        fn divide(value: Pin<&mut Value>, other: &Value) -> Fault;
        fn square(value: Pin<&mut Value>) -> Fault;
        fn root(value: Pin<&mut Value>) -> Fault;
        fn reciprocal(value: Pin<&mut Value>) -> Fault;
        fn negate(value: Pin<&mut Value>);
    }
}

pub use ffi::Fault;

/// The largest power of ten a number read from text may have: the engine's own limit. The
/// library writes a number out in full before anything can check it, so a pasted `1e999999999`
/// has to be refused before it gets there.
const MAX_EXPONENT: i64 = 10_000;

/// The started library. Numbers are only made through it.
pub struct Engine(PhantomData<*const ()>);

impl Engine {
    pub fn start() -> Self {
        ffi::start();
        Engine(PhantomData)
    }

    /// A number written with ASCII digits: `-12.5`, `1.5e-7`. `None` for anything else and
    /// for a number past the engine's limits.
    // reason: only a started library can read a number.
    #[allow(clippy::unused_self)]
    pub fn number(&self, text: &str) -> Option<Number> {
        let decimal = Decimal::parse(text)?;
        (decimal.exponent().abs() <= MAX_EXPONENT).then(|| Number(ffi::parse(&decimal.exact())))
    }

    pub fn zero(&self) -> Number {
        self.number("0").expect("zero is a number")
    }
}

/// A number of the library.
pub struct Number(UniquePtr<ffi::Value>);

impl Clone for Number {
    fn clone(&self) -> Self {
        Number(ffi::copy(&self.0))
    }
}

impl std::fmt::Debug for Number {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&ffi::print(&self.0))
    }
}

type Outcome = Result<Number, Fault>;

impl Number {
    fn with(
        &self,
        other: &Number,
        operation: fn(std::pin::Pin<&mut ffi::Value>, &ffi::Value) -> Fault,
    ) -> Outcome {
        let mut result = self.clone();
        let fault = operation(result.0.pin_mut(), &other.0);
        result.unless(fault)
    }

    fn on(&self, operation: fn(std::pin::Pin<&mut ffi::Value>) -> Fault) -> Outcome {
        let mut result = self.clone();
        let fault = operation(result.0.pin_mut());
        result.unless(fault)
    }

    fn unless(self, fault: Fault) -> Outcome {
        if fault == Fault::None {
            Ok(self)
        } else {
            Err(fault)
        }
    }

    pub fn add(&self, other: &Number) -> Outcome {
        self.with(other, ffi::add)
    }

    pub fn subtract(&self, other: &Number) -> Outcome {
        self.with(other, ffi::subtract)
    }

    pub fn multiply(&self, other: &Number) -> Outcome {
        self.with(other, ffi::multiply)
    }

    pub fn divide(&self, other: &Number) -> Outcome {
        self.with(other, ffi::divide)
    }

    pub fn square(&self) -> Outcome {
        self.on(ffi::square)
    }

    pub fn root(&self) -> Outcome {
        self.on(ffi::root)
    }

    pub fn reciprocal(&self) -> Outcome {
        self.on(ffi::reciprocal)
    }

    pub fn negate(&self) -> Number {
        let mut result = self.clone();
        ffi::negate(result.0.pin_mut());
        result
    }

    /// The number as the window writes it: at most 16 significant digits, ASCII, with a dot.
    pub fn text(&self) -> String {
        let printed = ffi::print(&self.0);
        if let Some(decimal) = Decimal::parse(&printed) {
            decimal.shown()
        } else {
            tracing::error!("libqalculate printed something that is not a number: {printed}");
            printed
        }
    }
}

/// The engine for a test. Tests run on threads of their own and the library has one state for
/// all of them, so each holds this lock for as long as it calculates.
#[cfg(test)]
pub fn for_test() -> (std::sync::MutexGuard<'static, ()>, Engine) {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let guard = LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    (guard, Engine::start())
}

#[cfg(test)]
mod tests;
