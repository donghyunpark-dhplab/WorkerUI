//! Shared egui UI parts of the DHPLab Worker series. For the series' egui products only; not a
//! general-purpose library.
//!
//! The crate holds the parts, the theme values, the lucide icon subset, the font setup and a
//! helper for screen tests. It holds no wording and no product colour: button texts and tooltips
//! are arguments, and the product passes its accent ([`theme::Accent`]) to [`theme::apply`].
//!
//! - [`theme`]: the common colours, the four text sizes, the widget shape and the product's accent.
//! - [`fonts`]: the OS fonts and the lucide subset, installed into an egui context.
//! - [`icons`]: lucide icons and the four icon sizes.
//! - [`widgets`]: segment control, buttons, form grid with a unit column, read-only facts
//!   grid, check box with dependents, notice band, state colours and dots.
//! - [`dialog`]: the dialog window frame and the confirmation window.
//! - [`about`]: the about window (app icon, version, description, company logo, facts grid).
//! - [`tabs`]: the tab strip.
//! - [`toggle_button`]: the toolbar toggle button.
//! - [`toolbar`]: a toolbar that wraps by groups.
//! - [`status_bar`]: the status bar line.
//! - [`table`]: column headings and widths of a table.
//! - [`panel`]: the side panel that folds in a narrow window.
//! - [`fold`]: a header with a chevron that folds what is under it.
//! - [`path`]: file paths broken only after folder separators.
//! - [`value`]: values never broken inside a word (identifiers, dates, fingerprints, addresses).
//! - [`toast`]: short messages stacked in a corner of the window.
//! - `test_support` (feature `test-support`): run one egui pass without a window, and checks a
//!   product runs with its own values.
//!
//! Copyright (c) DHPLab Consulting. Licensed under MIT OR Apache-2.0.

#![forbid(unsafe_code)]

pub mod about;
pub mod dialog;
pub mod fold;
pub mod fonts;
pub mod icons;
pub mod panel;
pub mod path;
pub mod status_bar;
pub mod table;
pub mod tabs;
#[cfg(any(test, feature = "test-support"))]
pub mod test_support;
pub mod theme;
pub mod toast;
pub mod toggle_button;
pub mod toolbar;
pub mod value;
pub mod widgets;

#[cfg(test)]
mod part_tests;
