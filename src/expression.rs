// SPDX-License-Identifier: GPL-3.0-only

//! The line above the result: what was entered, written so that it reads as a true equation.

use crate::format::Style;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Op {
    Add,
    Subtract,
    Multiply,
    Divide,
}

impl Op {
    fn sign(self) -> &'static str {
        match self {
            Op::Add => "+",
            Op::Subtract => "-",
            Op::Multiply => "\u{d7}",
            Op::Divide => "\u{f7}",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Function {
    Square,
    Root,
    Reciprocal,
    Negate,
}

/// Functions one operand may be wrapped in before the line starts over from its value: the
/// keys repeat for as long as they are held.
const MAX_DEPTH: usize = 16;

/// One operand: a number and the functions applied to it, the innermost first.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Term {
    /// Canonical text, as [`crate::format::Decimal::shown`] gives it.
    number: String,
    functions: Vec<Function>,
}

impl Term {
    pub fn number(text: String) -> Self {
        Term {
            number: text,
            functions: Vec::new(),
        }
    }

    pub fn is_number(&self) -> bool {
        self.functions.is_empty()
    }

    /// This operand under one more function; `before` is its value written out.
    pub fn under(mut self, function: Function, before: String) -> Self {
        if self.functions.len() >= MAX_DEPTH {
            self = Term::number(before);
        }
        if function == Function::Negate {
            if self.functions.is_empty() {
                self.number = match self.number.strip_prefix('-') {
                    Some(positive) => positive.to_owned(),
                    None if self.number == "0" => self.number,
                    None => format!("-{}", self.number),
                };
                return self;
            }
            if self.functions.last() == Some(&Function::Negate) {
                self.functions.pop();
                return self;
            }
        }
        self.functions.push(function);
        self
    }

    fn is_negative(&self) -> bool {
        match self.functions.last() {
            None => self.number.starts_with('-'),
            Some(last) => *last == Function::Negate,
        }
    }

    /// As it stands alone.
    fn write(&self, style: &Style) -> String {
        let mut text = style.number(&self.number);
        // Whether the text can take a power or stand under a fraction bar as it is.
        let mut whole = !self.number.starts_with('-') && !self.number.contains('e');
        for function in &self.functions {
            let held = if whole {
                text.clone()
            } else {
                format!("({text})")
            };
            (text, whole) = match function {
                Function::Square => (format!("{held}\u{b2}"), false),
                Function::Root => (format!("\u{221a}({text})"), true),
                Function::Reciprocal => (format!("1/{held}"), false),
                Function::Negate => (format!("-{held}"), false),
            };
        }
        text
    }

    /// As it stands among other operands.
    fn write_among(&self, style: &Style, first: bool) -> String {
        let text = self.write(style);
        let fraction = self.functions.last() == Some(&Function::Reciprocal);
        if fraction || (self.is_negative() && !first) {
            format!("({text})")
        } else {
            text
        }
    }
}

/// Operands and the operators after them, then perhaps the last operand and the equals sign.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Expression {
    pub entered: Vec<(Term, Op)>,
    pub last: Option<Term>,
    pub equals: bool,
}

/// Operands of a long sum that are still written; the line has room for fewer.
const WRITTEN: usize = 40;

impl Expression {
    pub fn write(&self, style: &Style) -> String {
        let skipped = self.entered.len().saturating_sub(WRITTEN);
        let mut parts = Vec::with_capacity(2 * WRITTEN + 3);
        if skipped > 0 {
            parts.push("...".to_owned());
        }
        for (index, (term, op)) in self.entered.iter().enumerate().skip(skipped) {
            parts.push(term.write_among(style, index == 0));
            parts.push(op.sign().to_owned());
        }
        if let Some(last) = &self.last {
            parts.push(if self.entered.is_empty() {
                last.write(style)
            } else {
                last.write_among(style, false)
            });
        }
        if self.equals {
            parts.push("=".to_owned());
        }
        parts.join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn term(number: &str, functions: &[Function]) -> Term {
        functions
            .iter()
            .fold(Term::number(number.to_owned()), |term, function| {
                term.under(*function, "7".to_owned())
            })
    }

    fn alone(number: &str, functions: &[Function]) -> String {
        term(number, functions).write(&Style::of("uk_UA.UTF-8"))
    }

    #[test]
    fn functions_wrap_what_they_apply_to() {
        use Function::{Negate, Reciprocal, Root, Square};
        assert_eq!(alone("9", &[Root]), "\u{221a}(9)");
        assert_eq!(alone("5", &[Square]), "5\u{b2}");
        assert_eq!(alone("-5", &[Square]), "(-5)\u{b2}");
        assert_eq!(alone("5", &[Square, Square]), "(5\u{b2})\u{b2}");
        assert_eq!(alone("1e+20", &[Square]), "(1e+20)\u{b2}");
        assert_eq!(alone("4", &[Reciprocal]), "1/4");
        assert_eq!(alone("4", &[Reciprocal, Reciprocal]), "1/(1/4)");
        assert_eq!(alone("9", &[Root, Reciprocal]), "1/\u{221a}(9)");
        assert_eq!(alone("9", &[Root, Negate]), "-\u{221a}(9)");
        assert_eq!(alone("9", &[Root, Negate, Negate]), "\u{221a}(9)");
        assert_eq!(alone("5", &[Negate]), "-5");
        assert_eq!(alone("0", &[Negate]), "0");
    }

    #[test]
    fn a_held_key_does_not_grow_the_line_for_ever() {
        let mut long = term("2", &[]);
        for _ in 0..10_000 {
            long = long.under(Function::Root, "1".to_owned());
        }
        assert!(long.functions.len() <= MAX_DEPTH);
    }

    #[test]
    fn negative_and_fractional_operands_stand_in_brackets() {
        let style = Style::of("C");
        let expression = Expression {
            entered: vec![
                (term("-5", &[]), Op::Subtract),
                (term("-3", &[]), Op::Divide),
            ],
            last: Some(term("4", &[Function::Reciprocal])),
            equals: true,
        };
        assert_eq!(expression.write(&style), "-5 - (-3) \u{f7} (1/4) =");
    }

    #[test]
    fn only_the_end_of_a_long_sum_is_written() {
        let expression = Expression {
            entered: vec![(term("1", &[]), Op::Add); 1000],
            ..Expression::default()
        };
        let written = expression.write(&Style::of("C"));
        assert!(written.starts_with("... 1 + 1"));
        assert_eq!(written.matches('1').count(), WRITTEN);
    }
}
