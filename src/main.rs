// SPDX-License-Identifier: GPL-3.0-only

mod app;
mod calculator;
mod engine;
mod expression;
mod format;
mod keys;
mod localize;
mod menu;
mod worker;

use std::process::ExitCode;

fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    localize::localize();

    match app::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!("the window failed: {error}");
            ExitCode::FAILURE
        }
    }
}
