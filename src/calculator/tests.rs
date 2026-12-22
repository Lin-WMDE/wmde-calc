// SPDX-License-Identifier: GPL-3.0-only

use super::{Calculator, HISTORY, Key};
use crate::engine::{Fault, for_test};
use crate::expression::{Function, Op};
use crate::format::Style;

/// Runs keys written as text on a new calculator: digits, `.`, `+-*/=%`, `q` square, `r` root,
/// `i` reciprocal, `n` sign, `<` backspace, `e` CE, `c` C, `S` MS, `R` MR, `P` M+, `M` M-,
/// `L` MC.
fn run(keys: &str, check: impl FnOnce(&mut Calculator)) {
    let (_guard, engine) = for_test();
    let mut calculator = Calculator::new(engine, Style::of("C"));
    press(&mut calculator, keys);
    check(&mut calculator);
}

fn press(calculator: &mut Calculator, keys: &str) {
    for key in keys.chars().filter(|key| *key != ' ') {
        calculator.press(match key {
            '0'..='9' => Key::Digit(key as u8 - b'0'),
            '.' => Key::Point,
            '+' => Key::Op(Op::Add),
            '-' => Key::Op(Op::Subtract),
            '*' => Key::Op(Op::Multiply),
            '/' => Key::Op(Op::Divide),
            '=' => Key::Equals,
            '%' => Key::Percent,
            'q' => Key::Apply(Function::Square),
            'r' => Key::Apply(Function::Root),
            'i' => Key::Apply(Function::Reciprocal),
            'n' => Key::Apply(Function::Negate),
            '<' => Key::Backspace,
            'e' => Key::ClearEntry,
            'c' => Key::Clear,
            'S' => Key::MemoryStore,
            'R' => Key::MemoryRecall,
            'P' => Key::MemoryAdd,
            'M' => Key::MemorySubtract,
            'L' => Key::MemoryClear,
            other => panic!("no key {other}"),
        });
    }
}

/// The display after the keys, and the line above it.
fn shows(keys: &str, line: &str, result: &str) {
    run(keys, |calculator| {
        let snapshot = calculator.snapshot();
        assert_eq!(
            snapshot.result.map(|shown| shown.text).as_deref(),
            Ok(result),
            "{keys}"
        );
        assert_eq!(snapshot.line, line, "{keys}");
    });
}

fn fails(keys: &str, line: &str, fault: Fault) {
    run(keys, |calculator| {
        let snapshot = calculator.snapshot();
        assert_eq!(snapshot.result, Err(fault), "{keys}");
        assert_eq!(snapshot.line, line, "{keys}");
    });
}

#[test]
fn typing() {
    shows("", "", "0");
    shows("007", "", "7");
    shows("1234567", "", "1,234,567");
    shows(".5", "", "0.5");
    shows("1.2.3", "", "1.23");
    shows("0.500", "", "0.500");
    shows("12345678901234567", "", "1,234,567,890,123,456");
    shows("0.12345678901234567", "", "0.1234567890123456");
    shows("123<<", "", "1");
    shows("123<<<<", "", "0");
    shows("5n<", "", "0");
    shows("0.5n<<<", "", "0");
    shows("5n", "", "-5");
    shows("5nn", "", "5");
    shows("0n", "", "0");
}

#[test]
fn multiplication_goes_first() {
    shows("2+3*4=", "2 + 3 \u{d7} 4 =", "14");
    shows("2*3+4=", "2 \u{d7} 3 + 4 =", "10");
    shows("10-6/3-1=", "10 - 6 \u{f7} 3 - 1 =", "7");
    shows("2+3*4*5-1=", "2 + 3 \u{d7} 4 \u{d7} 5 - 1 =", "61");
    shows("2+3=*4=", "5 \u{d7} 4 =", "20");
}

#[test]
fn an_operator_shows_the_running_result() {
    shows("2+3+", "2 + 3 +", "5");
    shows("2+3*", "2 + 3 \u{d7}", "3");
    shows("2+3*4*", "2 + 3 \u{d7} 4 \u{d7}", "12");
    shows("2+3*4+", "2 + 3 \u{d7} 4 +", "14");
}

#[test]
fn an_operator_replaces_the_last_one() {
    shows("2+3+*4=", "2 + 3 \u{d7} 4 =", "14");
    shows("2+3*+4=", "2 + 3 + 4 =", "9");
    shows("6+-*/3=", "6 \u{f7} 3 =", "2");
    shows("5=+-2=", "5 - 2 =", "3");
}

#[test]
fn equals_without_a_right_side_and_again() {
    shows("5+=", "5 + 5 =", "10");
    shows("5+3==", "8 + 3 =", "11");
    shows("5+3===", "11 + 3 =", "14");
    shows("2+3*4==", "14 \u{d7} 4 =", "56");
    shows("5=", "5 =", "5");
    shows("5==", "5 =", "5");
    shows("5+3=7=", "7 =", "7");
}

#[test]
fn a_tenth_and_two_tenths() {
    shows("0.1+0.2=", "0.1 + 0.2 =", "0.3");
    shows("1/3*3=", "1 \u{f7} 3 \u{d7} 3 =", "1");
    shows("1/3=*3=", "0.3333333333333333 \u{d7} 3 =", "1");
}

#[test]
fn percentages() {
    shows("200+10%", "200 + 20", "20");
    shows("200+10%=", "200 + 20 =", "220");
    shows("200-10%=", "200 - 20 =", "180");
    shows("200*10%=", "200 \u{d7} 0.1 =", "20");
    shows("200/10%=", "200 \u{f7} 0.1 =", "2,000");
    shows("100+50*10%=", "100 + 50 \u{d7} 0.1 =", "105");
    shows("100+200-10%=", "100 + 200 - 30 =", "270");
    shows("200+%", "200 + 400", "400");
    shows("50%", "", "0.5");
    shows("50%%", "", "0.005");
    shows("50%*8=", "0.5 \u{d7} 8 =", "4");
    shows("5+3=%", "", "0.08");
    shows("0%", "", "0");
}

#[test]
fn functions() {
    shows("9r", "\u{221a}(9)", "3");
    shows("5q", "5\u{b2}", "25");
    shows("4i", "1/4", "0.25");
    shows("9r=", "\u{221a}(9) =", "3");
    shows("2+9r*2=", "2 + \u{221a}(9) \u{d7} 2 =", "8");
    shows("2q+3q=", "2\u{b2} + 3\u{b2} =", "13");
    shows("8/4i=", "8 \u{f7} (1/4) =", "32");
    shows("5+r", "5 + \u{221a}(5)", "2.23606797749979");
    shows("5+n=", "5 + (-5) =", "0");
    shows("2rq-2=", "\u{221a}(2)\u{b2} - 2 =", "0");
    shows("2+7=q", "9\u{b2}", "81");
    shows("9r5", "", "5");
}

#[test]
fn faults() {
    fails("5/0=", "5 \u{f7} 0 =", Fault::DivisionByZero);
    fails("5/0+", "5 \u{f7} 0 +", Fault::DivisionByZero);
    fails("0/0=", "0 \u{f7} 0 =", Fault::Undefined);
    fails("0i", "1/0", Fault::DivisionByZero);
    fails("5nr", "\u{221a}(-5)", Fault::Invalid);
    fails(
        "9999999999999999qqqqqqqqqqqqqqqq",
        &{
            let mut line = "9,999,999,999,999,999\u{b2}".to_owned();
            for _ in 0..9 {
                line = format!("({line})\u{b2}");
            }
            line
        },
        Fault::Overflow,
    );
}

#[test]
fn after_a_fault() {
    shows("5/0=7", "", "7");
    shows("5/0=c", "", "0");
    shows("5/0=e", "", "0");
    shows("5/0=<", "", "0");
    shows("5/0==", "", "0");
    fails("5/0=+", "5 \u{f7} 0 =", Fault::DivisionByZero);
    fails("5/0=S", "5 \u{f7} 0 =", Fault::DivisionByZero);
    shows("5/0=7+1=", "7 + 1 =", "8");
}

#[test]
fn clearing() {
    shows("5+3e4=", "5 + 4 =", "9");
    shows("5+3c", "", "0");
    shows("5+3=e", "", "0");
    shows("5+3=2", "", "2");
    shows("5+3=.5", "", "0.5");
    shows("5+3=<", "5 + 3 =", "8");
}

#[test]
fn memory() {
    shows("5Sc3+R=", "3 + 5 =", "8");
    shows("5PP3MR", "", "7");
    shows("5M cR", "", "-5");
    shows("5S7", "", "7");
    shows("5SL9R", "", "9");
    shows("2+3=S c R*2=", "5 \u{d7} 2 =", "10");
    shows("1/3=S c R*3=", "0.3333333333333333 \u{d7} 3 =", "1");
    shows("5+S", "5 +", "5");
    run("5S", |calculator| assert!(calculator.snapshot().memory));
    run("5Sc", |calculator| assert!(calculator.snapshot().memory));
    run("5SL", |calculator| assert!(!calculator.snapshot().memory));
}

#[test]
fn history() {
    run("1+2= 4r= 7= 5/0= 2*3=", |calculator| {
        let past = calculator.snapshot().history;
        let lines: Vec<_> = past
            .iter()
            .map(|past| (past.line.as_str(), past.result.as_str()))
            .collect();
        assert_eq!(
            lines,
            [
                ("2 \u{d7} 3 =", "6"),
                ("\u{221a}(4) =", "2"),
                ("1 + 2 =", "3")
            ]
        );

        calculator.recall(past[2].id);
        let snapshot = calculator.snapshot();
        assert_eq!(snapshot.line, "1 + 2 =");
        assert_eq!(snapshot.result.unwrap().text, "3");
        press(calculator, "*5=");
        assert_eq!(calculator.snapshot().result.unwrap().text, "15");

        calculator.clear_history();
        assert!(calculator.snapshot().history.is_empty());
        assert_eq!(calculator.snapshot().result.unwrap().text, "15");
    });
}

#[test]
fn history_keeps_the_newest() {
    run("1+1=", |calculator| {
        for _ in 0..HISTORY + 20 {
            calculator.press(Key::Equals);
        }
        let past = calculator.snapshot().history;
        assert_eq!(past.len(), HISTORY);
        assert_eq!(past[0].result, (2 + HISTORY + 20).to_string());
    });
}

#[test]
fn the_clipboard() {
    run("1234567/2=", |calculator| {
        assert_eq!(calculator.snapshot().result.unwrap().plain, "617283.5");
    });
    run("2*", |calculator| {
        calculator.paste(" 1,000.5\n");
        press(calculator, "=");
        assert_eq!(calculator.snapshot().result.unwrap().text, "2,001");
    });
    run("2*", |calculator| {
        calculator.paste("not a number");
        calculator.paste("1e999999999");
        assert_eq!(calculator.snapshot().line, "2 \u{d7}");
        assert_eq!(calculator.snapshot().result.unwrap().text, "2");
    });
    run("5/0=", |calculator| {
        calculator.paste("7");
        assert_eq!(calculator.snapshot().result.unwrap().text, "7");
    });
}

#[test]
fn the_locale_of_the_window() {
    let (_guard, engine) = for_test();
    let mut calculator = Calculator::new(engine, Style::of("uk_UA.UTF-8"));
    press(&mut calculator, "1234.5+0.5=");
    let snapshot = calculator.snapshot();
    assert_eq!(snapshot.line, "1\u{a0}234,5 + 0,5 =");
    assert_eq!(snapshot.result.unwrap().text, "1\u{a0}235");
}
