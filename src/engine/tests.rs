// SPDX-License-Identifier: GPL-3.0-only

use std::time::{Duration, Instant};

use super::{Engine, Fault, Number, for_test};

fn number(engine: &Engine, text: &str) -> Number {
    engine.number(text).expect("a number")
}

#[test]
fn a_tenth_and_two_tenths_are_three_tenths() {
    let (_guard, engine) = for_test();
    let sum = number(&engine, "0.1").add(&number(&engine, "0.2")).unwrap();
    assert_eq!(sum.text(), "0.3");
    assert_eq!(sum.subtract(&number(&engine, "0.3")).unwrap().text(), "0");
}

#[test]
fn a_third_times_three_is_one() {
    let (_guard, engine) = for_test();
    let three = number(&engine, "3");
    let third = number(&engine, "1").divide(&three).unwrap();
    assert_eq!(third.text(), "0.3333333333333333");
    assert_eq!(third.multiply(&three).unwrap().text(), "1");
}

#[test]
fn numbers_survive_the_way_in_and_out() {
    let (_guard, engine) = for_test();
    for (written, shown) in [
        ("0", "0"),
        ("-12.50", "-12.5"),
        ("1234567890123456", "1234567890123456"),
        ("0.0000001", "0.0000001"),
        ("1e+20", "1e+20"),
        ("-1.5e-7", "-0.00000015"),
        ("1e-300", "1e-300"),
    ] {
        assert_eq!(number(&engine, written).text(), shown);
    }
    assert!(engine.number("1e999999999").is_none());
    assert!(engine.number("two").is_none());
}

#[test]
fn division_by_zero() {
    let (_guard, engine) = for_test();
    let (zero, one) = (engine.zero(), number(&engine, "1"));
    assert_eq!(one.divide(&zero).unwrap_err(), Fault::DivisionByZero);
    assert_eq!(zero.divide(&zero).unwrap_err(), Fault::Undefined);
    assert_eq!(zero.reciprocal().unwrap_err(), Fault::DivisionByZero);
    assert_eq!(zero.divide(&one).unwrap().text(), "0");
}

#[test]
fn roots_and_squares() {
    let (_guard, engine) = for_test();
    let two = number(&engine, "2");
    let root = two.root().unwrap();
    assert_eq!(root.text(), "1.414213562373095");
    assert_eq!(root.square().unwrap().text(), "2");
    // Nothing is left of the digits lost on the way.
    assert_eq!(root.square().unwrap().subtract(&two).unwrap().text(), "0");
    assert_eq!(number(&engine, "144").root().unwrap().text(), "12");
    assert_eq!(number(&engine, "0.25").root().unwrap().text(), "0.5");
    assert_eq!(number(&engine, "-1").root().unwrap_err(), Fault::Invalid);
    assert_eq!(engine.zero().root().unwrap().text(), "0");
}

#[test]
fn overflow_and_underflow() {
    let (_guard, engine) = for_test();
    let large = number(&engine, "1e6000");
    assert_eq!(large.square().unwrap_err(), Fault::Overflow);
    assert_eq!(large.multiply(&large).unwrap_err(), Fault::Overflow);
    let small = large.reciprocal().unwrap();
    assert_eq!(small.text(), "1e-6000");
    assert_eq!(small.square().unwrap_err(), Fault::Underflow);
    assert_eq!(small.multiply(&large).unwrap().text(), "1");
}

/// A fraction squared over and over doubles its digits each time; it must neither eat the
/// memory nor slow the keys down.
#[test]
fn squares_without_end_stay_fast() {
    let (_guard, engine) = for_test();
    let started = Instant::now();
    let mut value = number(&engine, "1.000000000000001");
    for _ in 0..200 {
        match value.square() {
            Ok(next) => value = next,
            Err(fault) => {
                assert_eq!(fault, Fault::Overflow);
                break;
            }
        }
    }
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
}

/// The first result has to be there before the window is.
#[test]
fn the_first_result_is_quick() {
    let (_guard, _) = for_test();
    let started = Instant::now();
    let engine = Engine::start();
    let sum = number(&engine, "2")
        .add(&number(&engine, "2"))
        .unwrap()
        .text();
    assert_eq!(sum, "4");
    assert!(
        started.elapsed() < Duration::from_millis(50),
        "{:?}",
        started.elapsed()
    );
}
