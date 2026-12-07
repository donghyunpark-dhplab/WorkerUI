//! Column headings and widths of a table (the table itself is the product's: its rows, colours
//! and scrolling).
//!
//! - A column is as wide as its widest value, never narrower than its heading. A column whose
//!   values have a known range (e.g. a length up to a maximum) may be as wide as its largest
//!   value instead, so it does not move as values grow ([`value_width`]).
//! - A heading is in the secondary size and the label colour, aligned like its values: a right
//!   aligned column's heading ends where its values end.

use std::sync::Arc;

use egui::{Align, Galley, Pos2, Rect, TextStyle, Ui, pos2};

use crate::widgets::text_width;

/// One column of a table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Column {
    /// Width of the widest value: of the values shown so far, or of the largest value a column
    /// with a known range can hold.
    pub value_width: f32,
    /// Width of its heading ([`ColumnHeadings::widths`]).
    pub heading_width: f32,
    /// `Align::Min`: values start at the left of the column; `Align::Max`: they end at its right.
    pub align: Align,
}

/// Where the columns of a table are, relative to the left of a row.
#[derive(Clone, Debug, PartialEq)]
pub struct Columns {
    cols: Vec<(f32, f32, Align)>,
}

impl Columns {
    /// The columns from left to right: the first `pad` from the row's left, `gap` between two.
    pub fn new(pad: f32, gap: f32, columns: &[Column]) -> Self {
        let mut x = pad;
        let cols = columns
            .iter()
            .map(|c| {
                let w = c.value_width.max(c.heading_width).max(0.0);
                let col = (x, w, c.align);
                x += w + gap;
                col
            })
            .collect();
        Columns { cols }
    }

    /// The left of column `i`.
    pub fn left(&self, i: usize) -> f32 {
        self.cols[i].0
    }

    /// The width of column `i`.
    pub fn width(&self, i: usize) -> f32 {
        self.cols[i].1
    }

    /// The right of column `i`.
    pub fn right(&self, i: usize) -> f32 {
        self.cols[i].0 + self.cols[i].1
    }

    /// Where a text `text_width` wide starts in column `i`: at its left, or so that it ends at
    /// its right in a right-aligned column.
    pub fn text_x(&self, i: usize, text_width: f32) -> f32 {
        match self.cols[i].2 {
            Align::Max => self.right(i) - text_width,
            _ => self.left(i),
        }
    }
}

/// The width of `widest` (e.g. "9999999" for lengths up to a maximum) in `style`: the value width
/// of a column with a known range.
pub fn value_width(ui: &Ui, widest: &str, style: TextStyle) -> f32 {
    text_width(ui, widest, style)
}

/// The headings of a table, laid out in the secondary size and the label colour.
pub struct ColumnHeadings {
    galleys: Vec<Arc<Galley>>,
}

impl ColumnHeadings {
    pub fn new(ui: &Ui, headings: &[&str]) -> Self {
        let font = TextStyle::Small.resolve(ui.style());
        let color = ui.visuals().text_color();
        let galleys = headings
            .iter()
            .map(|h| {
                ui.painter()
                    .layout_no_wrap((*h).to_owned(), font.clone(), color)
            })
            .collect();
        ColumnHeadings { galleys }
    }

    /// The width of every heading, for [`Column::heading_width`].
    pub fn widths(&self) -> Vec<f32> {
        self.galleys.iter().map(|g| g.size().x).collect()
    }

    /// The height of the headings' line.
    pub fn height(&self) -> f32 {
        self.galleys.iter().map(|g| g.size().y).fold(0.0, f32::max)
    }

    /// Paints the headings in `row` (the heading row), each aligned like its column's values.
    /// Returns where each was painted.
    pub fn paint(&self, ui: &Ui, row: Rect, columns: &Columns) -> Vec<Rect> {
        let painter = ui.painter_at(row);
        let color = ui.visuals().text_color();
        self.galleys
            .iter()
            .enumerate()
            .map(|(i, g)| {
                let x = row.left() + columns.text_x(i, g.size().x);
                let pos: Pos2 = pos2(x, row.top());
                painter.galley(pos, g.clone(), color);
                Rect::from_min_size(pos, g.size())
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::run_frame;
    use crate::theme::{self, TEST_ACCENT, TEXT_SMALL};

    /// A column is as wide as its widest value, or as its heading when that is wider; a column
    /// with a known range is as wide as its largest value, whatever is shown now.
    #[test]
    fn a_column_is_no_wider_than_its_widest_value() {
        let c = Columns::new(
            6.0,
            14.0,
            &[
                Column {
                    value_width: 72.0,
                    heading_width: 30.0,
                    align: Align::Min,
                },
                Column {
                    value_width: 16.0,
                    heading_width: 30.0,
                    align: Align::Min,
                },
                Column {
                    value_width: 52.5,
                    heading_width: 40.0,
                    align: Align::Max,
                },
            ],
        );
        assert_eq!(c.width(0), 72.0, "the widest value");
        assert_eq!(c.width(1), 30.0, "never narrower than its heading");
        assert_eq!(c.width(2), 52.5);
        assert_eq!(c.left(0), 6.0);
        assert_eq!(c.left(1), 6.0 + 72.0 + 14.0);
        assert_eq!(c.text_x(2, 20.0), c.right(2) - 20.0, "right-aligned");

        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None);
        let mut widths = (0.0, 0.0);
        let _ = run_frame(&ctx, |ui| {
            let max = value_width(ui, "9999999", TextStyle::Monospace);
            let shown = value_width(ui, "12", TextStyle::Monospace);
            let cols = Columns::new(
                0.0,
                0.0,
                &[Column {
                    value_width: max,
                    heading_width: 0.0,
                    align: Align::Max,
                }],
            );
            widths = (cols.width(0), shown);
            assert_eq!(cols.width(0), max);
        });
        assert!(widths.0 > widths.1, "{widths:?}");
    }

    /// The headings are in the secondary size and the label colour; a left-aligned heading starts
    /// where its values start, a right-aligned one ends where its values end.
    #[test]
    fn headings_are_small_and_aligned_like_their_values() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None);
        theme::apply(&ctx, egui::ThemePreference::Light, TEST_ACCENT);
        let mut got = None;
        let out = run_frame(&ctx, |ui| {
            let heads = ColumnHeadings::new(ui, &["Time", "Length"]);
            let mono = TextStyle::Monospace;
            let values = ["10:21:03.120", "1234"];
            let hw = heads.widths();
            let cols = Columns::new(
                6.0,
                14.0,
                &[
                    Column {
                        value_width: value_width(ui, values[0], mono.clone()),
                        heading_width: hw[0],
                        align: Align::Min,
                    },
                    Column {
                        value_width: value_width(ui, "9999999", mono.clone()),
                        heading_width: hw[1],
                        align: Align::Max,
                    },
                ],
            );
            let (_, head_row) = ui.allocate_space(egui::vec2(400.0, heads.height()));
            let head_rects = heads.paint(ui, head_row, &cols);
            let (_, value_row) = ui.allocate_space(egui::vec2(400.0, 20.0));
            let value_rects: Vec<Rect> = values
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    let w = value_width(ui, v, mono.clone());
                    let pos = pos2(value_row.left() + cols.text_x(i, w), value_row.top());
                    ui.painter().text(
                        pos,
                        egui::Align2::LEFT_TOP,
                        *v,
                        mono.resolve(ui.style()),
                        ui.visuals().text_color(),
                    )
                })
                .collect();
            got = Some((head_rects, value_rects, ui.visuals().text_color()));
        });
        let (heads, values, label) = got.unwrap();
        assert!(
            (heads[0].left() - values[0].left()).abs() < 0.5,
            "{heads:?} {values:?}"
        );
        assert!(
            (heads[1].right() - values[1].right()).abs() < 1.0,
            "{heads:?} {values:?}"
        );
        for c in &out.shapes {
            if let egui::Shape::Text(t) = &c.shape
                && ["Time", "Length"].contains(&t.galley.text())
            {
                assert_eq!(t.galley.job.sections[0].format.font_id.size, TEXT_SMALL);
                assert_eq!(t.fallback_color, label, "label colour");
            }
        }
    }
}
