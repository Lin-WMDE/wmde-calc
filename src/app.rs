// SPDX-License-Identifier: GPL-3.0-only

//! The window: the menu bar, the line of what was entered, the result, the memory keys and
//! the keypad. The history stands beside them in a wide window and covers the keypad in a
//! narrow one.

use std::collections::HashMap;
use std::sync::Arc;

use cosmic::app::{Core, Settings, TitleBar};
use cosmic::iced::core::text::{Ellipsize, EllipsizeHeightLimit, LineHeight, Wrapping};
use cosmic::iced::keyboard::{self, Modifiers, key::Physical};
use cosmic::iced::{Alignment, Length, Limits, Size, Subscription, clipboard, event, window};
use cosmic::prelude::*;
use cosmic::widget::about::About;
use cosmic::widget::menu::KeyBind;
use cosmic::widget::{self, icon};
use cosmic::{ApplicationExt, theme};

use crate::calculator::{Key, Past, Snapshot};
use crate::engine::Fault;
use crate::expression::{Function, Op};
use crate::menu::{self, Action};
use crate::worker::{self, Command, Worker};
use crate::{fl, keys};

/// The basename of `res/fun.wmde.Calculator.desktop` and its `Icon=`.
pub const APP_ID: &str = "fun.wmde.Calculator";

const WINDOW: Size = Size::new(320.0, 500.0);
const MIN_WINDOW: Size = Size::new(280.0, 400.0);

/// From this width on the history stands beside the keypad.
const WIDE: f32 = 560.0;
const HISTORY_WIDTH: f32 = 260.0;

/// What the content container of the window keeps at both sides together, at most.
const WINDOW_PADDING: f32 = 16.0;

/// The row of the memory, as high as a row of a menu.
const MEMORY_HEIGHT: f32 = 28.0;

/// Between the keys.
const GAP: u16 = 2;

/// The result, the largest size that fits the window first. The line keeps one height, so
/// the keypad does not move when the size changes.
const RESULT_SIZES: [f32; 4] = [35.0, 29.0, 24.0, 20.0];
const RESULT_HEIGHT: f32 = 52.0;

/// The same for a result in the history.
const PAST_SIZES: [f32; 2] = [20.0, 16.0];
const PAST_HEIGHT: f32 = 30.0;

/// What the scroll bar of the history takes.
const SCROLL_BAR: f32 = 8.0;

/// Widths in ems of the interface font: a digit, and what separates digits.
const DIGIT_WIDTH: f32 = 0.6;
const SEPARATOR_WIDTH: f32 = 0.3;

const DIGIT_SIZE: f32 = 20.0;
const FUNCTION_SIZE: f32 = 16.0;
const SIGN_SIZE: u16 = 16;

#[derive(Clone, Debug)]
pub enum Message {
    /// A command from the menu bar or its key.
    Menu(Action),
    Surface(cosmic::surface::Action<Message>),
    /// A key of the calculator, clicked.
    Press(Key),
    /// A key of the keyboard no widget took.
    Key {
        window: window::Id,
        key: keyboard::Key,
        typed: keyboard::Key,
        physical: Physical,
        modifiers: Modifiers,
    },
    Pasted(Option<String>),
    Recall(u64),
    Calculated(Snapshot),
}

type Task = cosmic::app::Task<Message>;

pub struct App {
    core: Core,
    /// `None` when the thread could not be started.
    worker: Option<Worker>,
    shown: Snapshot,
    width: f32,
    /// The history beside the keypad, when the window is wide enough for it.
    beside: bool,
    /// The history over the keypad of a narrow window.
    over: bool,
    menu_keys: HashMap<KeyBind, Action>,
    keys: Vec<(KeyBind, Key)>,
    about: About,
}

impl cosmic::Application for App {
    type Executor = cosmic::executor::Default;
    type Flags = ();
    type Message = Message;

    const APP_ID: &'static str = APP_ID;

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(mut core: Core, (): ()) -> (Self, Task) {
        core.window.title_bar = TitleBar::Normal;
        let (worker, snapshots) = match worker::spawn() {
            Ok((worker, mut snapshots)) => {
                let stream = cosmic::iced::futures::stream::poll_fn(move |context| {
                    snapshots
                        .poll_recv(context)
                        .map(|snapshot| snapshot.map(Message::Calculated))
                });
                (Some(worker), cosmic::task::stream(stream))
            }
            Err(error) => {
                tracing::error!("the calculating thread did not start: {error}");
                (None, Task::none())
            }
        };
        let mut app = App {
            core,
            worker,
            shown: Snapshot {
                line: String::new(),
                result: Ok(crate::calculator::Shown {
                    text: "0".to_owned(),
                    plain: "0".to_owned(),
                }),
                memory: false,
                history: Arc::default(),
                decimal: ".".to_owned(),
            },
            width: WINDOW.width,
            beside: true,
            over: false,
            menu_keys: menu::key_binds(),
            keys: keys::binds(),
            about: About::default()
                .name(fl!("app-title"))
                .icon(icon::from_name(APP_ID))
                .version(env!("CARGO_PKG_VERSION"))
                .author("WMDE")
                .comments(fl!("comment"))
                .license("GPL-3.0-only")
                .license_url("https://spdx.org/licenses/GPL-3.0-only")
                .links([
                    (fl!("repository"), "https://github.com/Lin-WMDE/wmde-calc"),
                    (
                        fl!("support"),
                        "https://github.com/Lin-WMDE/wmde-calc/issues",
                    ),
                ]),
        };
        let title = match app.core.main_window_id() {
            Some(id) => app.set_window_title(fl!("app-title"), id),
            None => Task::none(),
        };
        (app, Task::batch([title, snapshots]))
    }

    fn header_strip(&self) -> Vec<Element<'_, Message>> {
        let state = menu::State {
            number: self.shown.result.is_ok(),
            history: self.history_shown(),
            past: !self.shown.history.is_empty(),
        };
        vec![menu::bar(&self.core, &self.menu_keys, state)]
    }

    fn update(&mut self, message: Message) -> Task {
        match message {
            Message::Menu(action) => return self.menu_action(action),
            Message::Surface(action) => {
                return cosmic::task::message(cosmic::Action::Surface(action));
            }
            Message::Press(key) => self.send(Command::Press(key)),
            Message::Key {
                window,
                key,
                typed,
                physical,
                modifiers,
            } => {
                if self.core.main_window_id() != Some(window) {
                    return Task::none();
                }
                let physical = Some(&physical);
                let action = self
                    .menu_keys
                    .iter()
                    .find(|(bind, _)| bind.matches(modifiers, &key, physical))
                    .map(|(_, action)| *action);
                if let Some(action) = action {
                    return self.menu_action(action);
                }
                if let Some(key) = keys::pressed(&self.keys, &key, &typed, physical, modifiers) {
                    self.send(Command::Press(key));
                }
            }
            Message::Pasted(Some(text)) => self.send(Command::Paste(text)),
            Message::Pasted(None) => {}
            Message::Recall(id) => {
                self.over = false;
                self.send(Command::Recall(id));
            }
            Message::Calculated(snapshot) => self.shown = snapshot,
        }
        Task::none()
    }

    fn on_window_resize(&mut self, id: window::Id, width: f32, _height: f32) {
        if self.core.main_window_id() == Some(id) {
            self.width = width;
        }
    }

    /// Closes the history that covers the keypad, otherwise clears the calculation.
    fn on_escape(&mut self) -> Task {
        if self.over && !self.is_wide() {
            self.over = false;
        } else {
            self.send(Command::Press(Key::Clear));
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let spacing = theme::spacing();
        let wide = self.is_wide();
        let below = if self.over && !wide {
            self.history()
        } else {
            keypad(&self.shown)
        };
        let calculator = widget::column::with_children([self.display(), self.memory(), below])
            .spacing(spacing.space_xxs)
            .width(Length::Fill)
            .height(Length::Fill);
        if !(wide && self.beside) {
            return calculator.into();
        }
        widget::row::with_children([
            calculator.into(),
            widget::container(self.history())
                .width(Length::Fixed(HISTORY_WIDTH))
                .into(),
        ])
        .spacing(spacing.space_s)
        .into()
    }

    fn subscription(&self) -> Subscription<Message> {
        event::listen_with(|event, status, window| match event {
            cosmic::iced::Event::Keyboard(keyboard::Event::KeyPressed {
                key,
                modified_key,
                physical_key,
                modifiers,
                ..
            }) if status == event::Status::Ignored => Some(Message::Key {
                window,
                key,
                typed: modified_key,
                physical: physical_key,
                modifiers,
            }),
            _ => None,
        })
    }
}

impl App {
    fn send(&self, command: Command) {
        if let Some(worker) = &self.worker {
            worker.send(command);
        }
    }

    fn is_wide(&self) -> bool {
        self.width >= WIDE
    }

    fn history_shown(&self) -> bool {
        if self.is_wide() {
            self.beside
        } else {
            self.over
        }
    }

    fn menu_action(&mut self, action: Action) -> Task {
        match action {
            Action::Copy => {
                if let Ok(number) = &self.shown.result {
                    return clipboard::write(number.plain.clone());
                }
            }
            Action::Paste => {
                return clipboard::read().map(|text| cosmic::Action::App(Message::Pasted(text)));
            }
            Action::History if self.is_wide() => self.beside = !self.beside,
            Action::History => self.over = !self.over,
            Action::ClearHistory => self.send(Command::ClearHistory),
            Action::About => return self.open_about(self.about.clone()),
        }
        Task::none()
    }

    /// The width the display has.
    fn display_width(&self) -> f32 {
        let spacing = theme::spacing();
        let history = if self.is_wide() && self.beside {
            HISTORY_WIDTH + f32::from(spacing.space_s)
        } else {
            0.0
        };
        self.width - history - WINDOW_PADDING - 2.0 * f32::from(spacing.space_xxs)
    }

    fn display(&self) -> Element<'_, Message> {
        let spacing = theme::spacing();
        let (text, size) = match &self.shown.result {
            Ok(number) => (
                number.text.clone(),
                fitting(&number.text, self.display_width(), &RESULT_SIZES),
            ),
            Err(fault) => (fault_text(*fault), RESULT_SIZES[RESULT_SIZES.len() - 1]),
        };
        let result = widget::text(text)
            .size(size)
            .line_height(LineHeight::Absolute(RESULT_HEIGHT.into()))
            .font(cosmic::font::semibold())
            .wrapping(Wrapping::None)
            .align_x(Alignment::End)
            .width(Length::Fill);
        widget::column::with_children([line(&self.shown.line), result.into()])
            .padding([spacing.space_xxs, spacing.space_xxs, 0, spacing.space_xxs])
            .width(Length::Fill)
            .into()
    }

    fn memory(&self) -> Element<'_, Message> {
        let number = self.shown.result.is_ok();
        let kept = self.shown.memory;
        let key = |label: &'static str, key: Key, enabled: bool| {
            widget::button::custom(centered(widget::text::body(label)))
                .class(theme::Button::MenuItem)
                .padding(0)
                .width(Length::Fill)
                .height(Length::Fixed(MEMORY_HEIGHT))
                .on_press_maybe(enabled.then_some(Message::Press(key)))
                .into()
        };
        let history = widget::button::custom(centered(sign(
            include_bytes!("../res/keys/history.svg"),
            true,
        )))
        .class(theme::Button::MenuItem)
        .padding(0)
        .width(Length::Fill)
        .height(Length::Fixed(MEMORY_HEIGHT))
        .on_press(Message::Menu(Action::History))
        .into();
        widget::row::with_children([
            key("MC", Key::MemoryClear, kept),
            key("MR", Key::MemoryRecall, kept),
            key("M+", Key::MemoryAdd, number),
            key("M-", Key::MemorySubtract, number),
            key("MS", Key::MemoryStore, number),
            history,
        ])
        .spacing(GAP)
        .into()
    }

    fn history(&self) -> Element<'_, Message> {
        let spacing = theme::spacing();
        if self.shown.history.is_empty() {
            return widget::container(
                widget::text::body(fl!("history-empty")).class(theme::Text::Custom(dim)),
            )
            .padding(spacing.space_xs)
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
        }
        let whole = if self.is_wide() {
            HISTORY_WIDTH
        } else {
            self.width - WINDOW_PADDING
        };
        let beside = 2 * spacing.space_xxs + spacing.space_xxxs;
        let width = whole - f32::from(beside) - SCROLL_BAR;
        let entries = self.shown.history.iter().map(|entry| past(entry, width));
        let list = widget::column::with_children(entries).width(Length::Fill);
        let clear = widget::button::standard(fl!("clear-history"))
            .on_press(Message::Menu(Action::ClearHistory));
        widget::column::with_children([
            widget::scrollable(list)
                .spacing(spacing.space_xxxs)
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
            widget::container(clear)
                .align_x(Alignment::End)
                .width(Length::Fill)
                .into(),
        ])
        .spacing(spacing.space_xxs)
        .height(Length::Fill)
        .into()
    }
}

/// One calculation of the history; a click brings it back.
fn past(past: &Past, width: f32) -> Element<'_, Message> {
    let spacing = theme::spacing();
    let result = widget::text(past.result.as_str())
        .size(fitting(&past.result, width, &PAST_SIZES))
        .line_height(LineHeight::Absolute(PAST_HEIGHT.into()))
        .font(cosmic::font::semibold())
        .wrapping(Wrapping::None)
        .align_x(Alignment::End)
        .width(Length::Fill);
    widget::button::custom(
        widget::column::with_children([line(&past.line), result.into()]).width(Length::Fill),
    )
    .class(theme::Button::MenuItem)
    .padding(spacing.space_xxs)
    .width(Length::Fill)
    .on_press(Message::Recall(past.id))
    .into()
}

/// What was entered: dim, and cut at its beginning when it does not fit.
fn line(text: &str) -> Element<'_, Message> {
    widget::text::body(text)
        .class(theme::Text::Custom(dim))
        .wrapping(Wrapping::None)
        .ellipsize(Ellipsize::Start(EllipsizeHeightLimit::Lines(1)))
        .align_x(Alignment::End)
        .width(Length::Fill)
        .into()
}

fn dim(theme: &cosmic::Theme) -> cosmic::iced::widget::text::Style {
    cosmic::iced::widget::text::Style {
        color: Some(widget::header_unfocused_color(theme)),
        ..Default::default()
    }
}

/// The face of a key in its middle. The container is one of no style: those of the theme put
/// their own text colour over the button's.
fn centered<'a>(face: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    widget::container(face)
        .class(theme::Container::custom(|_| {
            cosmic::iced::widget::container::Style::default()
        }))
        .center(Length::Fill)
        .into()
}

/// The first of `sizes` at which the number fits, the last one when none does.
fn fitting(number: &str, width: f32, sizes: &[f32]) -> f32 {
    let ems: f32 = number
        .chars()
        .map(|c| {
            if c.is_ascii_digit() || c.is_alphabetic() || c == '+' {
                DIGIT_WIDTH
            } else {
                SEPARATOR_WIDTH
            }
        })
        .sum();
    let fits = sizes.iter().find(|size| ems * **size <= width);
    *fits.or(sizes.last()).unwrap_or(&FUNCTION_SIZE)
}

fn fault_text(fault: Fault) -> String {
    match fault {
        Fault::DivisionByZero => fl!("division-by-zero"),
        Fault::Undefined => fl!("undefined"),
        Fault::Overflow => fl!("overflow"),
        Fault::Underflow => fl!("underflow"),
        _ => fl!("invalid"),
    }
}

/// What a key of the keypad is, for its fill.
#[derive(Clone, Copy)]
enum Kind {
    Digit,
    Function,
    Equals,
}

/// What stands on a key.
#[derive(Clone, Copy)]
enum Face<'a> {
    Text(&'a str),
    Sign(&'static [u8]),
}

fn keypad(shown: &Snapshot) -> Element<'_, Message> {
    use Face::{Sign, Text};
    use Kind::{Digit, Function as Flat};

    macro_rules! sign {
        ($name:literal) => {
            Sign(include_bytes!(concat!("../res/keys/", $name, ".svg")))
        };
    }

    let number = shown.result.is_ok();
    let digit = |digit: u8, label: &'static str| key(Text(label), Digit, Some(Key::Digit(digit)));
    let when = |key: Key| number.then_some(key);
    let rows = [
        [
            key(Text("%"), Flat, when(Key::Percent)),
            key(Text("CE"), Flat, Some(Key::ClearEntry)),
            key(Text("C"), Flat, Some(Key::Clear)),
            key(sign!("backspace"), Flat, Some(Key::Backspace)),
        ],
        [
            key(Text("1/x"), Flat, when(Key::Apply(Function::Reciprocal))),
            key(Text("x\u{b2}"), Flat, when(Key::Apply(Function::Square))),
            key(Text("\u{221a}x"), Flat, when(Key::Apply(Function::Root))),
            key(sign!("divide"), Flat, when(Key::Op(Op::Divide))),
        ],
        [
            digit(7, "7"),
            digit(8, "8"),
            digit(9, "9"),
            key(sign!("multiply"), Flat, when(Key::Op(Op::Multiply))),
        ],
        [
            digit(4, "4"),
            digit(5, "5"),
            digit(6, "6"),
            key(sign!("subtract"), Flat, when(Key::Op(Op::Subtract))),
        ],
        [
            digit(1, "1"),
            digit(2, "2"),
            digit(3, "3"),
            key(sign!("add"), Flat, when(Key::Op(Op::Add))),
        ],
        [
            key(sign!("negate"), Digit, when(Key::Apply(Function::Negate))),
            digit(0, "0"),
            key(Text(&shown.decimal), Digit, Some(Key::Point)),
            key(sign!("equals"), Kind::Equals, Some(Key::Equals)),
        ],
    ];
    widget::column::with_children(rows.map(|row| {
        widget::row::with_children(row)
            .spacing(GAP)
            .height(Length::Fill)
            .into()
    }))
    .spacing(GAP)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

/// A sign takes the colour of the button's text, but not how transparent it is: the renderer
/// leaves that out. A disabled key has to dim its sign itself.
fn sign<'a>(svg: &'static [u8], enabled: bool) -> Element<'a, Message> {
    let opacity = if enabled {
        1.0
    } else {
        let theme = theme::active();
        theme.cosmic().background(false).component.on_disabled.alpha
    };
    icon::icon(icon::from_svg_bytes(svg).symbolic(true))
        .size(SIGN_SIZE)
        .opacity(opacity)
        .into()
}

fn key<'a>(face: Face<'a>, kind: Kind, press: Option<Key>) -> Element<'a, Message> {
    let face: Element<'a, Message> = match face {
        Face::Text(text) => {
            let text = widget::text(text);
            match kind {
                Kind::Digit => text.size(DIGIT_SIZE).font(cosmic::font::semibold()),
                _ => text.size(FUNCTION_SIZE),
            }
            .into()
        }
        Face::Sign(svg) => sign(svg, press.is_some()),
    };
    widget::button::custom(centered(face))
        .class(match kind {
            Kind::Digit => theme::Button::Standard,
            Kind::Function => theme::Button::MenuItem,
            Kind::Equals => theme::Button::Suggested,
        })
        .padding(0)
        .width(Length::Fill)
        .height(Length::Fill)
        .on_press_maybe(press.map(Message::Press))
        .into()
}

pub fn run() -> cosmic::iced::Result {
    let settings = Settings::default().size(WINDOW).size_limits(
        Limits::NONE
            .min_width(MIN_WINDOW.width)
            .min_height(MIN_WINDOW.height),
    );
    cosmic::app::run::<App>(settings, ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_result_is_written_smaller() {
        let width = 288.0;
        let size = |number: &str, width: f32| fitting(number, width, &RESULT_SIZES);
        assert_eq!(size("0", width), 35.0);
        assert_eq!(size("123 456 789", width), 35.0);
        assert!(size("1 234 567 890 123 456", width) < 35.0);
        assert_eq!(size("-1,234567890123456e+10000", width), 20.0);
    }

    /// Without its exponent a number in the history would read as another one.
    #[test]
    fn the_longest_result_fits_the_history() {
        // 21 digits, `e+`, the sign and the separator.
        let ems = 23.0 * DIGIT_WIDTH + 2.0 * SEPARATOR_WIDTH;
        let width = HISTORY_WIDTH - 20.0 - SCROLL_BAR;
        assert!(ems * PAST_SIZES[PAST_SIZES.len() - 1] <= width);
    }
}
