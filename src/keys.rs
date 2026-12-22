// SPDX-License-Identifier: GPL-3.0-only

//! The keyboard: which key of the calculator a key press is.

use cosmic::iced::keyboard::{Key, Modifiers, key::Named, key::Physical};
use cosmic::widget::menu::{KeyBind, key_bind::Modifier};

use crate::calculator::Key as Pressed;
use crate::expression::{Function, Op};

/// Keys found by their position when the layout is not Latin, as every shortcut of the stack.
pub fn binds() -> Vec<(KeyBind, Pressed)> {
    let letter = |modifiers: &[Modifier], letter: &str| KeyBind {
        modifiers: modifiers.to_vec(),
        key: Key::Character(letter.into()),
    };
    let named = |key: Named| KeyBind {
        modifiers: Vec::new(),
        key: Key::Named(key),
    };
    let ctrl = [Modifier::Ctrl];
    vec![
        (named(Named::Enter), Pressed::Equals),
        (named(Named::Backspace), Pressed::Backspace),
        (named(Named::Delete), Pressed::ClearEntry),
        (named(Named::F9), Pressed::Apply(Function::Negate)),
        (letter(&[], "q"), Pressed::Apply(Function::Square)),
        (letter(&[], "r"), Pressed::Apply(Function::Reciprocal)),
        (letter(&ctrl, "l"), Pressed::MemoryClear),
        (letter(&ctrl, "r"), Pressed::MemoryRecall),
        (letter(&ctrl, "p"), Pressed::MemoryAdd),
        (letter(&ctrl, "q"), Pressed::MemorySubtract),
        (letter(&ctrl, "m"), Pressed::MemoryStore),
    ]
}

/// `typed` is the character the layout gives with Shift taken into account, `key` the one
/// without it.
pub fn pressed(
    binds: &[(KeyBind, Pressed)],
    key: &Key,
    typed: &Key,
    physical: Option<&Physical>,
    modifiers: Modifiers,
) -> Option<Pressed> {
    if !modifiers.control()
        && !modifiers.alt()
        && !modifiers.logo()
        && let Key::Character(text) = typed
        && let Some(pressed) = character(text)
    {
        return Some(pressed);
    }
    binds
        .iter()
        .find(|(bind, _)| bind.matches(modifiers, key, physical))
        .map(|(_, pressed)| *pressed)
}

fn character(text: &str) -> Option<Pressed> {
    let mut chars = text.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return None;
    };
    Some(match c {
        '0'..='9' => Pressed::Digit(u8::try_from(c.to_digit(10)?).ok()?),
        '.' | ',' => Pressed::Point,
        '+' => Pressed::Op(Op::Add),
        '-' | '\u{2212}' => Pressed::Op(Op::Subtract),
        '*' | '\u{d7}' => Pressed::Op(Op::Multiply),
        '/' | ':' | '\u{f7}' => Pressed::Op(Op::Divide),
        '=' => Pressed::Equals,
        '%' => Pressed::Percent,
        '@' => Pressed::Apply(Function::Root),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use cosmic::iced::keyboard::key::Code;

    use super::*;

    fn press(key: &str, typed: &str, code: Code, modifiers: Modifiers) -> Option<Pressed> {
        pressed(
            &binds(),
            &Key::Character(key.into()),
            &Key::Character(typed.into()),
            Some(&Physical::Code(code)),
            modifiers,
        )
    }

    #[test]
    fn characters_come_from_the_layout() {
        let shift = Modifiers::SHIFT;
        assert_eq!(
            press("7", "7", Code::Digit7, Modifiers::empty()),
            Some(Pressed::Digit(7))
        );
        assert_eq!(
            press("=", "+", Code::Equal, shift),
            Some(Pressed::Op(Op::Add))
        );
        assert_eq!(
            press("8", "*", Code::Digit8, shift),
            Some(Pressed::Op(Op::Multiply))
        );
        assert_eq!(press("5", "%", Code::Digit5, shift), Some(Pressed::Percent));
        assert_eq!(press(".", ",", Code::Slash, shift), Some(Pressed::Point));
    }

    #[test]
    fn letters_work_in_a_layout_that_is_not_latin() {
        let none = Modifiers::empty();
        assert_eq!(
            press("\u{439}", "\u{439}", Code::KeyQ, none),
            Some(Pressed::Apply(Function::Square))
        );
        assert_eq!(
            press("\u{43a}", "\u{43a}", Code::KeyR, Modifiers::CTRL),
            Some(Pressed::MemoryRecall)
        );
        assert_eq!(
            press("q", "q", Code::KeyQ, Modifiers::CTRL),
            Some(Pressed::MemorySubtract)
        );
    }

    #[test]
    fn digits_under_modifiers_are_not_typed() {
        assert_eq!(press("7", "7", Code::Digit7, Modifiers::CTRL), None);
        assert_eq!(press("7", "7", Code::Digit7, Modifiers::ALT), None);
    }
}
