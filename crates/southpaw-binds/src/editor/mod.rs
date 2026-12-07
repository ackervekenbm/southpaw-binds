// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The editor session: user edits as override ops on a base binding set, the tray, undo.

mod ops;
mod session;
pub mod store;
mod view;

pub use ops::{Op, Overrides, Start};
pub use session::Session;
pub(crate) use view::key_str;
pub use view::{view, FileStateView, GameFacts, KeyStatus, KeyView, Summary, TrayView, ViewModel};
