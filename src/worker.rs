// SPDX-License-Identifier: GPL-3.0-only

//! The thread that calculates. libqalculate is bound to the thread that started it, and a
//! long calculation there does not hold the window up.

use std::sync::mpsc;
use std::thread;

use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::calculator::{Calculator, Key, Snapshot};
use crate::engine::Engine;
use crate::format::Style;

#[derive(Clone, Debug)]
pub enum Command {
    Press(Key),
    Paste(String),
    Recall(u64),
    ClearHistory,
}

/// The way to the calculating thread, which ends when this is dropped.
pub struct Worker(mpsc::Sender<Command>);

impl Worker {
    pub fn send(&self, command: Command) {
        if self.0.send(command).is_err() {
            tracing::error!("the calculating thread is gone");
        }
    }
}

/// Starts the thread. What the window is to show comes through the receiver: once at the
/// start and after every command.
pub fn spawn() -> std::io::Result<(Worker, UnboundedReceiver<Snapshot>)> {
    let (commands_tx, commands_rx) = mpsc::channel();
    let (snapshots_tx, snapshots_rx) = unbounded_channel();
    thread::Builder::new()
        .name("calc".to_owned())
        .spawn(move || run(&commands_rx, &snapshots_tx))?;
    Ok((Worker(commands_tx), snapshots_rx))
}

fn run(commands: &mpsc::Receiver<Command>, snapshots: &UnboundedSender<Snapshot>) {
    let mut calculator = Calculator::new(Engine::start(), Style::of_process());
    while snapshots.send(calculator.snapshot()).is_ok() {
        let Ok(first) = commands.recv() else {
            return;
        };
        // Keys pressed while the last one was calculated are done before the window is told.
        for command in std::iter::once(first).chain(commands.try_iter()) {
            match command {
                Command::Press(key) => calculator.press(key),
                Command::Paste(text) => calculator.paste(&text),
                Command::Recall(id) => calculator.recall(id),
                Command::ClearHistory => calculator.clear_history(),
            }
        }
    }
}
