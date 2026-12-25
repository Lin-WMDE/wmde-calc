// SPDX-License-Identifier: GPL-3.0-only

//! The menu bar and the keys of its commands.

use std::collections::HashMap;
use std::sync::LazyLock;

use cosmic::iced::keyboard::Key;
use cosmic::widget::menu::{self, ItemHeight, ItemWidth, KeyBind, key_bind::Modifier};
use cosmic::widget::responsive_menu_bar;
use cosmic::{Core, Element};

use crate::app::Message;
use crate::fl;

/// The most a menu can take; it is as wide as its longest entry. Less than elsewhere in the
/// stack, because the window itself is narrower.
const MENU_WIDTH: u16 = 260;

static MENU_ID: LazyLock<cosmic::widget::Id> =
    LazyLock::new(|| cosmic::widget::Id::new("responsive-menu"));

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Action {
    Copy,
    Paste,
    History,
    ClearHistory,
    Repository,
    ReportProblem,
    About,
}

impl menu::Action for Action {
    type Message = Message;

    fn message(&self) -> Message {
        Message::Menu(*self)
    }
}

/// What the commands can act on right now.
#[derive(Clone, Copy, Debug, Default)]
pub struct State {
    /// There is a number to copy.
    pub number: bool,
    /// The history is on screen.
    pub history: bool,
    /// The history is not empty.
    pub past: bool,
}

/// The keys of the commands. The menus show them next to their entries; `App::key` runs them.
pub fn key_binds() -> HashMap<KeyBind, Action> {
    let bind = |modifiers: &[Modifier], letter: &str| KeyBind {
        modifiers: modifiers.to_vec(),
        key: Key::Character(letter.into()),
    };
    HashMap::from([
        (bind(&[Modifier::Ctrl], "c"), Action::Copy),
        (bind(&[Modifier::Ctrl], "v"), Action::Paste),
        (bind(&[Modifier::Ctrl], "h"), Action::History),
        (
            bind(&[Modifier::Ctrl, Modifier::Shift], "d"),
            Action::ClearHistory,
        ),
    ])
}

// reason: cosmic's `into_element` takes the default-hasher HashMap.
#[allow(clippy::implicit_hasher)]
pub fn bar<'a>(
    core: &Core,
    key_binds: &HashMap<KeyBind, Action>,
    state: State,
) -> Element<'a, Message> {
    let entry = |label: String, action: Action| menu::Entry::new(label, action);
    let edit = vec![
        menu::Item::Entry(entry(fl!("copy"), Action::Copy).enabled(state.number)),
        menu::Item::Entry(entry(fl!("paste"), Action::Paste)),
    ];
    let view = vec![
        menu::Item::Entry(entry(fl!("history"), Action::History).checked(state.history)),
        menu::Item::Divider,
        menu::Item::Entry(entry(fl!("clear-history"), Action::ClearHistory).enabled(state.past)),
    ];
    let help = vec![
        menu::Item::Entry(entry(fl!("repository"), Action::Repository)),
        menu::Item::Entry(entry(fl!("report-problem"), Action::ReportProblem)),
        menu::Item::Divider,
        menu::Item::Entry(entry(fl!("about"), Action::About)),
    ];

    responsive_menu_bar()
        .item_height(ItemHeight::Dynamic(20))
        .item_width(ItemWidth::Uniform(MENU_WIDTH))
        .spacing(cosmic::theme::spacing().space_xxxs.into())
        .into_element(
            core,
            key_binds,
            MENU_ID.clone(),
            Message::Surface,
            vec![
                (fl!("menu-edit"), edit),
                (fl!("menu-view"), view),
                (fl!("menu-help"), help),
            ],
        )
}
