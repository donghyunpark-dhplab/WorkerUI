//! Helpers for screen tests (feature `test-support`): egui runs without a window, and a test
//! looks at what was drawn (shapes, positions, the accessibility tree). Also checks a product runs
//! with its own values: that its lucide subset comes from the crate's lucide package, and how far
//! its accent is in hue from the state green.
//!
//! - [`contrast_ratio`]: the WCAG 2.1 contrast of two colours (e.g. the bar of a selected row
//!   against its background, COL-2).
//! - [`assert_table_columns`]: the headings and values of a table drawn as LOG-1 and LOG-2 (U-3,
//!   U-27) want them, for the product's own tables.

use egui::{Align, Color32, Rect};

use crate::table::COLUMN_GAP;
use crate::theme::{Accent, STATE_GREEN};

/// Runs one egui pass without a window and returns its output. The texture changes are dropped
/// (egui panics when they are left unhandled).
pub fn run_frame(ctx: &egui::Context, run_ui: impl FnMut(&mut egui::Ui)) -> egui::FullOutput {
    let mut out = ctx.run_ui(egui::RawInput::default(), run_ui);
    out.textures_delta.clear();
    out
}

/// The crate's icon table; its header records the lucide package of the crate's subset font.
const CRATE_ICON_TABLE: &str = include_str!("lucide.gen.rs");

/// The `source-package` line of an icon table written by `tools/gen-icon-font.mjs` (for example
/// `lucide-static 1.82.0 (npm), font/lucide.ttf`), or `None` when the header has none.
pub fn lucide_source_package(table: &str) -> Option<&str> {
    header_value(table, "source-package")
}

fn header_value<'a>(table: &'a str, key: &str) -> Option<&'a str> {
    let prefix = format!("// {key}: ");
    table
        .lines()
        .take_while(|l| l.starts_with("//"))
        .find_map(|l| l.strip_prefix(prefix.as_str()))
        .map(str::trim_end)
}

/// Panics unless the product's icon table (the `.gen.rs` that `tools/gen-icon-font.mjs` wrote
/// for the product's subset font) comes from the same lucide package as the crate's: the same
/// `source-package` and `source-sha256` lines. The crate's and the product's subsets share the
/// icon family, so a different lucide version could draw a different icon at a codepoint.
///
/// A product test calls it with `include_str!` of its table.
pub fn assert_same_lucide_source(product_table: &str) {
    for key in ["source-package", "source-sha256"] {
        let crate_value = header_value(CRATE_ICON_TABLE, key);
        assert!(crate_value.is_some(), "the crate's icon table has no {key}");
        let product_value = header_value(product_table, key);
        assert!(
            product_value.is_some(),
            "the product's icon table has no {key} line; regenerate it with tools/gen-icon-font.mjs"
        );
        assert_eq!(
            product_value, crate_value,
            "{key}: the product's lucide subset and worker-ui's come from different lucide \
             packages; regenerate the product's with the lucide package the crate uses"
        );
    }
}

/// The hue of an opaque colour in degrees, from 0 up to 360; `None` for a grey (no hue).
pub fn hue(c: Color32) -> Option<f32> {
    let [r, g, b] = [c.r(), c.g(), c.b()].map(|v| f32::from(v) / 255.0);
    let max = r.max(g).max(b);
    let d = max - r.min(g).min(b);
    if d <= f32::EPSILON {
        return None;
    }
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    Some(h * 60.0)
}

/// How far apart the hues of two colours are, in degrees, from 0 up to 180; `None` when either
/// is a grey.
pub fn hue_distance(a: Color32, b: Color32) -> Option<f32> {
    let d = (hue(a)? - hue(b)?).abs();
    Some(d.min(360.0 - d))
}

/// How far the product's accent is in hue from the state green: the smaller distance of its fill
/// in the light and in the dark theme, in degrees. `None` when a fill is a grey. A product test
/// compares it with the series' least distance.
pub fn accent_hue_distance(accent: &Accent) -> Option<f32> {
    let light = hue_distance(accent.fill.light, STATE_GREEN)?;
    let dark = hue_distance(accent.fill.dark, STATE_GREEN)?;
    Some(light.min(dark))
}

/// WCAG 2.1 relative luminance of an opaque colour.
fn luminance(c: Color32) -> f64 {
    let channel = |v: u8| {
        let s = f64::from(v) / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
}

/// The WCAG 2.1 contrast ratio of two opaque colours, from 1 up to 21. Non-text contrast (1.4.11:
/// an input border, the bar of a selected table row) wants 3 or more.
pub fn contrast_ratio(a: Color32, b: Color32) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// How far a text of a table may be from where [`assert_table_columns`] wants it, in points: text
/// is placed on whole pixels, so it may be up to a pixel off at a scale of 1.
const TABLE_TOLERANCE: f32 = 1.0;

/// The texts drawn in one column of a table, for [`assert_table_columns`]. Rectangles are where
/// the texts were laid out (a text shape's galley rectangle at its position), not their ink.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnColumn {
    /// Where the heading was drawn. For a heading that sorts the table
    /// ([`ColumnHeadings::new_sortable`](crate::table::ColumnHeadings::new_sortable)), its text
    /// and the room of its arrow, whether the arrow is shown or not.
    pub heading: Rect,
    /// Where the values were drawn (e.g. the rows in view).
    pub values: Vec<Rect>,
    /// `Align::Min`: the heading and the values start at the column's left; `Align::Max`: they
    /// end at its right.
    pub align: Align,
    /// Marks a column fixed at the width of its largest value (decision U-27): its values have a
    /// known range, and the column is as wide as the largest of them whatever is shown now.
    /// The width is that largest value's text laid out in the column's font (e.g. "9999999" for
    /// lengths up to a maximum, [`crate::table::value_width`]), not the values drawn, and the
    /// column is measured from it (or from its widest text, when that is wider). E.g. the length
    /// column of SockWorker's log.
    ///
    /// It is also the upper end of a column with no upper end of its values
    /// ([`crate::table::shown_value_width`] with a `max`), but only while a value shown is cut
    /// with "…": the column is then as wide as the upper end and is measured from it, since a cut
    /// text may end before it by up to the width of the first character cut, a pixel (1/ppp pt)
    /// and 0.5 pt (and by a space the cut leaves out at its end), because egui snaps each glyph
    /// to a whole pixel and rounds the width it cuts in to a whole point. While every value shown
    /// is shorter than the upper end, the column is as wide as the widest of them: give no
    /// `fixed_width`, and the column is measured from its texts like any other.
    ///
    /// `None`: the column is as wide as its widest text.
    pub fixed_width: Option<f32>,
}

/// Panics unless the headings and values of a table, drawn as `columns` from left to right, keep
/// LOG-1 and LOG-2:
///
/// - Every heading is aligned like its values: a left-aligned heading starts where its values
///   start, a right-aligned one ends where its values end.
/// - From the end of the widest text of a column (its heading or a value, whichever is wider) to
///   the start of the widest text of the next column is [`COLUMN_GAP`] (decision U-3). A column
///   with a [`DrawnColumn::fixed_width`] counts as that wide (U-27), or as its widest text when
///   that is wider.
/// - The last column has no column after it, so no gap is checked after it: its texts may end
///   anywhere (e.g. a remainder column that fills the row).
///
/// It checks the first widths of a table, before the user drags a column wider or narrower
/// (decision U-39: LOG-2 looks at the first widths). Widths the user has changed are not for
/// this check: a product test calls it on a table as it first draws it.
///
/// Positions may be a point off: text is placed on whole pixels. A product test calls it with
/// what it drew in one pass, e.g. the heading row and the rows in view of its table.
pub fn assert_table_columns(columns: &[DrawnColumn]) {
    let tol = TABLE_TOLERANCE;
    let mut spans = Vec::with_capacity(columns.len());
    for (i, c) in columns.iter().enumerate() {
        for v in &c.values {
            let (heading, value, edge) = match c.align {
                Align::Max => (c.heading.right(), v.right(), "ends"),
                _ => (c.heading.left(), v.left(), "starts"),
            };
            assert!(
                (heading - value).abs() <= tol,
                "column {i}: the heading {edge} at {heading:.2}, a value at {value:.2} (LOG-1)"
            );
        }
        let texts = || std::iter::once(c.heading).chain(c.values.iter().copied());
        let left = texts().map(|r| r.left()).fold(f32::INFINITY, f32::min);
        let right = texts().map(|r| r.right()).fold(f32::NEG_INFINITY, f32::max);
        spans.push(match (c.fixed_width, c.align) {
            (Some(w), Align::Max) => (left.min(right - w), right),
            (Some(w), _) => (left, right.max(left + w)),
            (None, _) => (left, right),
        });
    }
    for (i, pair) in spans.windows(2).enumerate() {
        let gap = pair[1].0 - pair[0].1;
        assert!(
            (gap - COLUMN_GAP).abs() <= tol,
            "columns {i} and {}: {gap:.2} from the widest text to the next, not {COLUMN_GAP} \
             (LOG-2, U-3)",
            i + 1
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The distance is computed for an accent: the test accent (a blue) is about 72° from the
    /// state green, in its light fill.
    #[test]
    fn accent_hue_is_apart_from_state_green() {
        let d = accent_hue_distance(&crate::theme::TEST_ACCENT).unwrap();
        assert!((d - 72.2).abs() < 0.1, "{d}");
        assert_eq!(hue(Color32::from_rgb(255, 0, 0)), Some(0.0));
        assert_eq!(hue(Color32::from_rgb(0, 0, 255)), Some(240.0));
        assert_eq!(hue(Color32::GRAY), None);
        let (red, blue) = (Color32::from_rgb(255, 0, 0), Color32::from_rgb(0, 0, 255));
        assert_eq!(hue_distance(red, blue), Some(120.0), "the short way round");
        assert_eq!(hue_distance(red, Color32::GRAY), None);
    }

    #[test]
    fn the_crate_table_names_its_lucide_package() {
        let package = lucide_source_package(CRATE_ICON_TABLE).unwrap();
        assert!(package.starts_with("lucide-static "), "{package}");
    }

    #[test]
    fn the_same_source_passes() {
        assert_same_lucide_source(CRATE_ICON_TABLE);
    }

    #[test]
    #[should_panic(expected = "source-package")]
    fn another_lucide_version_fails() {
        let other = CRATE_ICON_TABLE.replacen(
            lucide_source_package(CRATE_ICON_TABLE).unwrap(),
            "lucide-static 0.0.1 (npm), font/lucide.ttf",
            1,
        );
        assert_same_lucide_source(&other);
    }

    #[test]
    #[should_panic(expected = "no source-package")]
    fn a_table_without_a_header_fails() {
        assert_same_lucide_source("pub enum Icon {}\n");
    }

    #[test]
    fn contrast_ratios_follow_wcag() {
        assert!((contrast_ratio(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 1e-9);
        assert_eq!(contrast_ratio(Color32::GRAY, Color32::GRAY), 1.0);
        let (a, b) = (Color32::from_rgb(0x1D, 0x4E, 0xD8), Color32::WHITE);
        assert_eq!(contrast_ratio(a, b), contrast_ratio(b, a));
    }

    fn rect(left: f32, width: f32) -> Rect {
        Rect::from_min_size(egui::pos2(left, 0.0), egui::vec2(width, 10.0))
    }

    /// Two columns as `table::Columns` lays them out: "Time" over values 80 wide, then a length
    /// column 50 wide (its largest value) right-aligned, the gap between them.
    fn two_columns(gap: f32) -> [DrawnColumn; 2] {
        let length_right = 80.0 + gap + 50.0;
        [
            DrawnColumn {
                heading: rect(0.0, 30.0),
                values: vec![rect(0.0, 80.0), rect(0.0, 75.0)],
                align: Align::Min,
                fixed_width: None,
            },
            DrawnColumn {
                heading: rect(length_right - 40.0, 40.0),
                values: vec![rect(length_right - 14.0, 14.0)],
                align: Align::Max,
                fixed_width: Some(50.0),
            },
        ]
    }

    #[test]
    fn columns_the_gap_apart_pass() {
        assert_table_columns(&two_columns(COLUMN_GAP));
        assert_table_columns(&two_columns(COLUMN_GAP + 0.9));
    }

    #[test]
    #[should_panic(expected = "LOG-2")]
    fn columns_further_apart_fail() {
        assert_table_columns(&two_columns(COLUMN_GAP + 8.0));
    }

    #[test]
    #[should_panic(expected = "LOG-2")]
    fn columns_too_close_fail() {
        assert_table_columns(&two_columns(8.0));
    }

    #[test]
    #[should_panic(expected = "LOG-1")]
    fn a_heading_not_aligned_like_its_values_fails() {
        let mut cols = two_columns(COLUMN_GAP);
        cols[1].heading = cols[1].heading.translate(egui::vec2(-3.0, 0.0));
        assert_table_columns(&cols);
    }

    /// A column fixed at its largest value (U-27) is measured from that value's width, not from
    /// the values drawn: without its fixed width, the length column's short values leave more
    /// than the gap to the column before it.
    #[test]
    #[should_panic(expected = "LOG-2")]
    fn a_known_range_column_is_measured_by_its_largest_value() {
        let mut cols = two_columns(COLUMN_GAP);
        assert_table_columns(&cols);
        cols[1].fixed_width = None;
        assert_table_columns(&cols);
    }

    /// The last column has nothing after it: its texts may run on (e.g. a remainder column that
    /// fills the row), and only the gap before it is checked.
    #[test]
    fn the_last_column_has_no_gap_after_it() {
        let [first, _] = two_columns(COLUMN_GAP);
        let start = 80.0 + COLUMN_GAP;
        let last = DrawnColumn {
            heading: rect(start, 30.0),
            values: vec![rect(start, 400.0), rect(start, 12.0)],
            align: Align::Min,
            fixed_width: None,
        };
        assert_table_columns(&[first, last]);
    }

    /// The check is for the first widths (U-39): after the user drags the first column 40 wider,
    /// the same table no longer passes, so a product checks the table as it first draws it.
    #[test]
    #[should_panic(expected = "LOG-2")]
    fn widths_the_user_dragged_are_not_for_this_check() {
        let mut cols = two_columns(COLUMN_GAP);
        assert_table_columns(&cols);
        let dragged = egui::vec2(40.0, 0.0);
        cols[1].heading = cols[1].heading.translate(dragged);
        for v in &mut cols[1].values {
            *v = v.translate(dragged);
        }
        assert_table_columns(&cols);
    }
}
