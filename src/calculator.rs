// SPDX-License-Identifier: GPL-3.0-only

//! The Standard calculator: what every key does. Multiplication and division are done before
//! addition and subtraction, in the order the line above the result reads.

use std::collections::VecDeque;
use std::sync::Arc;

use crate::engine::{Engine, Fault, Number};
use crate::expression::{Expression, Function, Op, Term};
use crate::format::{DIGITS, Style};

/// Calculations the history keeps.
const HISTORY: usize = 100;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Key {
    Digit(u8),
    Point,
    Backspace,
    ClearEntry,
    Clear,
    Op(Op),
    Equals,
    Percent,
    Apply(Function),
    MemoryClear,
    MemoryRecall,
    MemoryAdd,
    MemorySubtract,
    MemoryStore,
}

/// A calculation the history shows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Past {
    pub id: u64,
    pub line: String,
    pub result: String,
}

/// Everything the window shows.
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub line: String,
    pub result: Result<Shown, Fault>,
    pub memory: bool,
    /// The newest first.
    pub history: Arc<Vec<Past>>,
    /// The decimal separator, for its key.
    pub decimal: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Shown {
    pub text: String,
    /// The same number for the clipboard, without groups.
    pub plain: String,
}

#[derive(Clone, Debug)]
struct Operand {
    value: Number,
    term: Term,
}

impl Operand {
    fn number(value: Number) -> Self {
        let term = Term::number(value.text());
        Operand { value, term }
    }
}

/// The number on the display.
#[derive(Clone, Debug)]
enum Current {
    /// Typed digit by digit: canonical text. `closed` once the number was used for something
    /// and the next digit begins another one.
    Typed { text: String, closed: bool },
    /// Made by a function, a percentage, the memory; `listed` when the line above shows it.
    Made { operand: Operand, listed: bool },
    /// The running result after an operator: nothing was entered since.
    Running(Number),
    /// The result of the finished calculation.
    Result(Number),
}

impl Current {
    fn empty() -> Self {
        Current::Typed {
            text: "0".to_owned(),
            closed: false,
        }
    }
}

/// Operations waiting for their right side: at most one of each precedence.
#[derive(Clone, Debug, Default)]
struct Pending {
    sum: Option<(Number, Op)>,
    product: Option<(Number, Op)>,
}

fn calculate(left: &Number, op: Op, right: &Number) -> Result<Number, Fault> {
    match op {
        Op::Add => left.add(right),
        Op::Subtract => left.subtract(right),
        Op::Multiply => left.multiply(right),
        Op::Divide => left.divide(right),
    }
}

impl Pending {
    /// Takes one more operand and the operator after it; also what the display shows then.
    fn then(&self, value: &Number, op: Op) -> Result<(Pending, Number), Fault> {
        let product = Self::close(self.product.as_ref(), value)?;
        if matches!(op, Op::Multiply | Op::Divide) {
            let sum = self.sum.clone();
            return Ok((
                Pending {
                    sum,
                    product: Some((product.clone(), op)),
                },
                product,
            ));
        }
        let sum = Self::close(self.sum.as_ref(), &product)?;
        Ok((
            Pending {
                sum: Some((sum.clone(), op)),
                product: None,
            },
            sum,
        ))
    }

    fn finish(&self, value: &Number) -> Result<Number, Fault> {
        Self::close(
            self.sum.as_ref(),
            &Self::close(self.product.as_ref(), value)?,
        )
    }

    fn close(waiting: Option<&(Number, Op)>, value: &Number) -> Result<Number, Fault> {
        match waiting {
            Some((left, op)) => calculate(left, *op, value),
            None => Ok(value.clone()),
        }
    }
}

struct Finished {
    past: Past,
    expression: Expression,
    result: Number,
}

pub struct Calculator {
    engine: Engine,
    style: Style,
    current: Current,
    pending: Pending,
    /// The operands and operators entered, or the whole finished calculation.
    expression: Expression,
    /// The state before the last operator, for another one pressed right after it.
    before: Option<(Pending, Operand)>,
    /// The last operation of the finished calculation, for `=` pressed again.
    repeat: Option<(Op, Operand)>,
    fault: Option<Fault>,
    memory: Option<Number>,
    history: VecDeque<Finished>,
    /// The history as the window shows it.
    past: Arc<Vec<Past>>,
    next_id: u64,
}

impl Calculator {
    pub fn new(engine: Engine, style: Style) -> Self {
        Calculator {
            engine,
            style,
            current: Current::empty(),
            pending: Pending::default(),
            expression: Expression::default(),
            before: None,
            repeat: None,
            fault: None,
            memory: None,
            history: VecDeque::new(),
            past: Arc::default(),
            next_id: 0,
        }
    }

    pub fn press(&mut self, key: Key) {
        if self.fault.is_some() {
            match key {
                // A new number starts over.
                Key::Digit(_) | Key::Point | Key::MemoryRecall => self.clear(),
                Key::Clear | Key::ClearEntry | Key::Backspace | Key::Equals => return self.clear(),
                Key::MemoryClear => {}
                _ => return,
            }
        }
        match key {
            Key::Digit(digit) => self.type_with(|text| push_digit(text, digit)),
            Key::Point => self.type_with(|text| {
                if !text.contains('.') {
                    text.push('.');
                }
            }),
            Key::Backspace => self.backspace(),
            Key::ClearEntry => match self.current {
                Current::Result(_) => self.clear(),
                _ => self.current = Current::empty(),
            },
            Key::Clear => self.clear(),
            Key::Op(op) => self.operator(op),
            Key::Equals => self.equals(),
            Key::Percent => self.percent(),
            Key::Apply(Function::Negate) if self.is_typing() => self.type_with(|text| {
                if let Some(positive) = text.strip_prefix('-') {
                    *text = positive.to_owned();
                } else if text != "0" {
                    text.insert(0, '-');
                }
            }),
            Key::Apply(function) => self.apply(function),
            Key::MemoryClear => self.memory = None,
            Key::MemoryRecall => {
                if let Some(value) = self.memory.clone() {
                    self.enter(value);
                }
            }
            Key::MemoryStore => self.memory = Some(self.used()),
            Key::MemoryAdd => self.change_memory(Op::Add),
            Key::MemorySubtract => self.change_memory(Op::Subtract),
        }
    }

    /// Puts a pasted number on the display; anything that is not a number changes nothing.
    pub fn paste(&mut self, text: &str) {
        let Some(value) = self
            .style
            .read(text)
            .and_then(|text| self.engine.number(&text))
        else {
            tracing::debug!("the clipboard holds no number");
            return;
        };
        if self.fault.is_some() {
            self.clear();
        }
        self.enter(value);
    }

    /// Brings a calculation of the history back, as if it had just been finished.
    pub fn recall(&mut self, id: u64) {
        let Some(finished) = self.history.iter().find(|finished| finished.past.id == id) else {
            return;
        };
        let (expression, result) = (finished.expression.clone(), finished.result.clone());
        self.clear();
        self.expression = expression;
        self.current = Current::Result(result);
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
        self.past = Arc::default();
    }

    pub fn snapshot(&self) -> Snapshot {
        let mut expression = self.expression.clone();
        if let Current::Made {
            operand,
            listed: true,
        } = &self.current
            && self.fault.is_none()
        {
            expression.last = Some(operand.term.clone());
        }
        let result = if let Some(fault) = self.fault {
            Err(fault)
        } else {
            let text = match &self.current {
                Current::Typed { text, .. } => text.clone(),
                Current::Made { operand, .. } => operand.value.text(),
                Current::Running(value) | Current::Result(value) => value.text(),
            };
            Ok(Shown {
                text: self.style.number(&text),
                plain: self.style.plain(&text),
            })
        };
        Snapshot {
            line: expression.write(&self.style),
            result,
            memory: self.memory.is_some(),
            history: self.past.clone(),
            decimal: self.style.decimal().to_owned(),
        }
    }

    fn clear(&mut self) {
        self.current = Current::empty();
        self.pending = Pending::default();
        self.expression = Expression::default();
        self.before = None;
        self.repeat = None;
        self.fault = None;
    }

    fn is_typing(&self) -> bool {
        matches!(self.current, Current::Typed { closed: false, .. })
    }

    /// Edits the number being typed, or a new one.
    fn type_with(&mut self, edit: impl FnOnce(&mut String)) {
        self.start_over_after_result();
        if !self.is_typing() {
            self.current = Current::empty();
        }
        if let Current::Typed { text, .. } = &mut self.current {
            edit(text);
        }
    }

    fn backspace(&mut self) {
        if let Current::Typed {
            text,
            closed: false,
        } = &mut self.current
        {
            text.pop();
            if text.is_empty() || text == "-" || text == "-0" {
                "0".clone_into(text);
            }
        }
    }

    /// Something entered after `=` begins another calculation.
    fn start_over_after_result(&mut self) {
        if matches!(self.current, Current::Result(_)) {
            self.clear();
        }
    }

    /// Puts a finished number on the display in place of a typed one.
    fn enter(&mut self, value: Number) {
        self.start_over_after_result();
        self.current = Current::Made {
            operand: Operand::number(value),
            listed: false,
        };
    }

    fn operand(&self) -> Operand {
        match &self.current {
            // The keys only make text the engine reads.
            Current::Typed { text, .. } => Operand::number(
                self.engine
                    .number(text)
                    .unwrap_or_else(|| self.engine.zero()),
            ),
            Current::Made { operand, .. } => operand.clone(),
            Current::Running(value) | Current::Result(value) => Operand::number(value.clone()),
        }
    }

    fn fail(&mut self, fault: Fault) {
        self.fault = Some(fault);
        self.pending = Pending::default();
        self.before = None;
        self.repeat = None;
    }

    fn operator(&mut self, op: Op) {
        let (pending, operand) = match (&self.current, self.before.take()) {
            (Current::Running(_), Some(before)) => {
                // Another operator in place of the last one.
                self.expression.entered.pop();
                before
            }
            _ => (self.pending.clone(), self.operand()),
        };
        if matches!(self.current, Current::Result(_)) {
            self.clear();
        }
        self.expression.entered.push((operand.term.clone(), op));
        match pending.then(&operand.value, op) {
            Ok((next, shown)) => {
                self.pending = next;
                self.before = Some((pending, operand));
                self.current = Current::Running(shown);
            }
            Err(fault) => self.fail(fault),
        }
    }

    fn equals(&mut self) {
        let (operand, last, result) = if let Current::Result(value) = &self.current {
            let Some((op, operand)) = self.repeat.clone() else {
                return;
            };
            let first = Operand::number(value.clone());
            self.expression = Expression {
                entered: vec![(first.term, op)],
                ..Expression::default()
            };
            let result = calculate(&first.value, op, &operand.value);
            (operand, Some(op), result)
        } else {
            let operand = self.operand();
            let last = self.expression.entered.last().map(|(_, op)| *op);
            let result = self.pending.finish(&operand.value);
            (operand, last, result)
        };
        self.expression.last = Some(operand.term.clone());
        self.expression.equals = true;
        match result {
            Ok(result) => {
                self.pending = Pending::default();
                self.before = None;
                self.current = Current::Result(result.clone());
                // A number alone is no calculation.
                if last.is_some() || !operand.term.is_number() {
                    self.remember(result);
                }
                self.repeat = last.map(|op| (op, operand));
            }
            Err(fault) => self.fail(fault),
        }
    }

    fn apply(&mut self, function: Function) {
        let operand = self.operand();
        self.start_over_after_result();
        let term = operand.term.under(function, operand.value.text());
        let result = match function {
            Function::Square => operand.value.square(),
            Function::Root => operand.value.root(),
            Function::Reciprocal => operand.value.reciprocal(),
            Function::Negate => Ok(operand.value.negate()),
        };
        match result {
            Ok(value) => {
                let listed = !term.is_number();
                self.current = Current::Made {
                    operand: Operand { value, term },
                    listed,
                };
            }
            Err(fault) => {
                self.expression.last = Some(term);
                self.fail(fault);
            }
        }
    }

    /// After `+` and `-` a percentage of what is on the left, after the other
    /// two operators a hundredth. With nothing on the left there is nothing to take it of.
    fn percent(&mut self) {
        let value = self.operand().value;
        let hundred = self.engine.number("100").expect("a hundred is a number");
        let result = if self.pending.product.is_some() {
            value.divide(&hundred)
        } else if let Some((sum, _)) = &self.pending.sum {
            sum.multiply(&value)
                .and_then(|product| product.divide(&hundred))
        } else {
            Ok(self.engine.zero())
        };
        self.start_over_after_result();
        match result {
            Ok(value) => {
                let listed = !self.expression.entered.is_empty();
                self.current = Current::Made {
                    operand: Operand::number(value),
                    listed,
                };
            }
            Err(fault) => self.fail(fault),
        }
    }

    /// The number on the display, taken for the memory: a digit after that begins another.
    fn used(&mut self) -> Number {
        if let Current::Typed { closed, .. } = &mut self.current {
            *closed = true;
        }
        self.operand().value
    }

    fn change_memory(&mut self, op: Op) {
        let value = self.used();
        let memory = self.memory.clone().unwrap_or_else(|| self.engine.zero());
        match calculate(&memory, op, &value) {
            Ok(memory) => self.memory = Some(memory),
            Err(fault) => self.fail(fault),
        }
    }

    fn remember(&mut self, result: Number) {
        self.history.truncate(HISTORY - 1);
        let past = Past {
            id: self.next_id,
            line: self.expression.write(&self.style),
            result: self.style.number(&result.text()),
        };
        self.next_id += 1;
        self.history.push_front(Finished {
            past,
            expression: self.expression.clone(),
            result,
        });
        let past = self.history.iter().map(|finished| finished.past.clone());
        self.past = Arc::new(past.collect());
    }
}

/// A digit more, up to [`DIGITS`] of them; a zero before the point is not one.
fn push_digit(text: &mut String, digit: u8) {
    let digits = text.bytes().filter(u8::is_ascii_digit).count();
    let leading = usize::from(text.trim_start_matches('-').starts_with("0."));
    if text == "0" {
        text.clear();
    } else if digits - leading >= DIGITS {
        return;
    }
    text.push(char::from(b'0' + digit));
}

#[cfg(test)]
mod tests;
