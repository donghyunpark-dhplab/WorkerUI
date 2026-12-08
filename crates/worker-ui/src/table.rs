//! Column headings and widths of a table (the table itself is the product's: its rows, colours
//! and scrolling).
//!
//! - A column is as wide as its widest value, never narrower than its heading. A column whose
//!   values have a known range (e.g. a length up to a maximum) may be as wide as its largest
//!   value instead, so it does not move as values grow ([`value_width`]).
//! - A heading is in the secondary size and the label colour, aligned like its values: a right
//!   aligned column's heading ends where its values end.
//! - Two columns are [`COLUMN_GAP`] apart: from the end of the widest text of a column to the
//!   start of the text of the next (LOG-2, decision U-3; [`Columns::with_default_gap`]). A column
//!   whose values have no upper end (an address, an interface name) is as wide as the values
//!   shown, up to an upper end ([`shown_value_width`]); a longer value is cut with "…"
//!   ([`crate::value`]).
//! - Headings may sort the table ([`ColumnHeadings::new_sortable`]): a click on one sorts by its
//!   column, and the column sorted by has an arrow for its direction.
//! - A selected row has a faint accent background and an accent bar at its left; its text
//!   colours stay ([`RowSelection`], COL-2, decision U-1).
//! - An `egui_extras::TableBuilder` table gets its first column widths and the spacing between
//!   its columns from [`BuilderColumns`], so that its texts are [`COLUMN_GAP`] apart too.

use std::hash::Hash;
use std::sync::Arc;

use egui::{
    Align, Color32, Galley, Painter, Pos2, Rect, Response, Sense, TextStyle, TextWrapMode, Ui,
    Vec2, WidgetInfo, WidgetText, pos2, vec2,
};

use crate::icons::{ICON_SMALL, ICON_TEXT_GAP, Icon, icon_text};
use crate::theme;
use crate::widgets::text_width;

/// The gap between two columns of a table: from the end of the widest text of a column (its
/// heading or a value) to the start of the text of the next column (LOG-2, decision U-3). In
/// egui points, so the same on every OS; it also covers the ink a glyph may draw past its advance
/// (at most 1.23 measured, with the Linux fonts).
pub const COLUMN_GAP: f32 = 14.0;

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

    /// The columns from left to right: the first `pad` from the row's left, [`COLUMN_GAP`]
    /// between two (LOG-2, decision U-3).
    pub fn with_default_gap(pad: f32, columns: &[Column]) -> Self {
        Self::new(pad, COLUMN_GAP, columns)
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

    /// How column `i` aligns its heading and values ([`Column::align`]).
    pub fn align(&self, i: usize) -> Align {
        self.cols[i].2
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

/// The value width of a column from the values shown, e.g. the rows in view (LOG-2): the widest
/// of `values` in `style`, but no more than `max` for a column whose values have no upper end
/// (an IPv6 address, an interface name); a wider value is cut with "…" in the column
/// ([`crate::value::unbroken_value`]); the cut text may end before `max` by the bound given at
/// [`crate::value::fit_value`], and the gap to the next column is measured from `max`. 0
/// without values.
pub fn shown_value_width<S: AsRef<str>>(
    ui: &Ui,
    values: impl IntoIterator<Item = S>,
    style: TextStyle,
    max: Option<f32>,
) -> f32 {
    let widest = values
        .into_iter()
        .map(|v| text_width(ui, v.as_ref(), style.clone()))
        .fold(0.0, f32::max);
    max.map_or(widest, |max| widest.min(max))
}

// ---------------------------------------------------------------------------------------------
// egui_extras::TableBuilder
// ---------------------------------------------------------------------------------------------

/// The first column widths and the column spacing of an `egui_extras::TableBuilder` table, so
/// that its texts are [`COLUMN_GAP`] apart like those of [`Columns`] (LOG-2, decision U-3).
///
/// `TableBuilder` puts the table's `item_spacing.x` between two cells, and a cell's text starts
/// at the cell's left (or ends at its right, in a right-aligned cell). So every column starts as
/// wide as its widest text ([`BuilderColumns::widths`], for `Column::initial`), and the table
/// gets [`COLUMN_GAP`] as its `item_spacing.x` ([`BuilderColumns::spacing`]) in place of egui's
/// 8. The crate does not depend on `egui_extras`; the product passes the values on:
///
/// ```text
/// let cols = BuilderColumns::new(&columns);
/// ui.scope(|ui| {
///     ui.spacing_mut().item_spacing.x = cols.spacing;
///     let mut table = egui_extras::TableBuilder::new(ui);
///     for w in &cols.widths[..cols.widths.len() - 1] {
///         table = table.column(egui_extras::Column::initial(*w).clip(true));
///     }
///     let table = table.column(egui_extras::Column::remainder());
///     // ...
/// });
/// ```
///
/// - Nothing in a cell may come before its text: a framed button puts a margin there. Draw the
///   headings with [`ColumnHeadings::cell`], and the values that must not break with
///   [`crate::value::unbroken_value`].
/// - The spacing also comes between two widgets in one cell; such a cell sets its own back.
/// - `Column::initial` is the width before the user drags a column, which is what LOG-2 looks at
///   (decision U-39).
#[derive(Clone, Debug, PartialEq)]
pub struct BuilderColumns {
    /// The first width of every column, left to right, for `Column::initial`: its widest text,
    /// the value width or the heading, whichever is wider (as [`Columns::width`]).
    pub widths: Vec<f32>,
    /// The table's `item_spacing.x`: [`COLUMN_GAP`].
    pub spacing: f32,
}

impl BuilderColumns {
    /// The widths and the spacing for `columns`, left to right.
    pub fn new(columns: &[Column]) -> Self {
        let cols = Columns::new(0.0, 0.0, columns);
        BuilderColumns {
            widths: (0..columns.len()).map(|i| cols.width(i)).collect(),
            spacing: COLUMN_GAP,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The selected row
// ---------------------------------------------------------------------------------------------

/// Width of the accent bar at the left of a selected table row (COL-2, decision U-1).
pub const SELECTED_ROW_BAR: f32 = 2.0;

/// How a selected table row is painted (COL-2, decision U-1): the faint accent tint behind the
/// whole row ([`crate::widgets::selected_row_bg`]) and a bar [`SELECTED_ROW_BAR`] wide at its
/// left in the accent's text colour. The bar carries the 3:1 non-text contrast (WCAG 2.1, 1.4.11)
/// against the tint and against the rows around it, so the background can stay faint and the
/// text on it readable. The row's text colours do not change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowSelection {
    /// The background of the whole row: the accent's faint tint.
    pub background: Color32,
    /// The bar at the row's left: the accent's text colour.
    pub bar: Color32,
}

impl RowSelection {
    /// The colours for `ui`: its theme (dark or light) and the accent given to [`theme::apply`].
    pub fn of(ui: &Ui) -> Self {
        let p = theme::palette_of(ui);
        RowSelection {
            background: p.accent_soft,
            bar: p.accent_text,
        }
    }

    /// Paints the selection of `row` with `painter`: the background over the whole row, then the
    /// bar at its left, as tall as the row. Paint it before the row's texts. Returns where the bar
    /// is.
    ///
    /// A table that paints its own rows passes the painter of the row. An
    /// `egui_extras::TableBuilder` table does not call `TableRow::set_selected`, which fills the
    /// row with the accent fill and gives its text the accent text colour; its first cell paints
    /// the row's selection before its own content, with a painter whose clip rectangle holds the
    /// whole row (a clipped cell's own painter ends at the cell). `TableRow::set_hovered(false)`
    /// on a selected row keeps the hover fill of the other cells off the selection.
    pub fn paint(&self, painter: &Painter, row: Rect) -> Rect {
        painter.rect_filled(row, 0.0, self.background);
        let bar = Rect::from_min_max(row.min, pos2(row.left() + SELECTED_ROW_BAR, row.bottom()));
        painter.rect_filled(bar, 0.0, self.bar);
        bar
    }
}

/// Paints the selection of `row` in `ui`: [`RowSelection::paint`] with the colours of `ui` and
/// its painter, clipped to `row`. Returns where the bar is.
pub fn paint_selected_row(ui: &Ui, row: Rect) -> Rect {
    RowSelection::of(ui).paint(&ui.painter_at(row), row)
}

// ---------------------------------------------------------------------------------------------
// Headings
// ---------------------------------------------------------------------------------------------

/// The order of a table's rows: the column sorted by (the index of its heading) and the
/// direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SortOrder {
    /// The index of the heading of the column sorted by.
    pub column: usize,
    /// Smallest first.
    pub ascending: bool,
}

impl SortOrder {
    pub fn new(column: usize, ascending: bool) -> Self {
        SortOrder { column, ascending }
    }

    /// A click on the heading of `column`: the other direction when the table is sorted by it,
    /// otherwise that column, ascending.
    pub fn click(&mut self, column: usize) {
        if self.column == column {
            self.ascending = !self.ascending;
        } else {
            *self = SortOrder::new(column, true);
        }
    }

    /// The arrow beside the heading of the column sorted by: up while ascending, down while
    /// descending.
    pub fn arrow(self) -> Icon {
        if self.ascending {
            Icon::ArrowUp
        } else {
            Icon::ArrowDown
        }
    }
}

/// What [`ColumnHeadings::paint_sortable`] drew.
pub struct SortHeadings {
    /// Where the text of each heading was painted.
    pub texts: Vec<Rect>,
    /// One per heading: its text and the room of its arrow, clickable when it sorts the table.
    pub responses: Vec<Response>,
    /// Where the arrow was painted: beside the heading of the column sorted by.
    pub arrow: Option<Rect>,
    /// A click changed the order in this pass.
    pub changed: bool,
}

/// The headings of a table, laid out in the secondary size and the label colour.
pub struct ColumnHeadings {
    galleys: Vec<Arc<Galley>>,
    /// Per heading, whether a click on it sorts the table; empty when no heading does
    /// ([`ColumnHeadings::new`]).
    sortable: Vec<bool>,
    /// The size of the direction arrow's glyph ([`Vec2::ZERO`] when no heading sorts).
    arrow_size: Vec2,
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
        ColumnHeadings {
            galleys,
            sortable: Vec::new(),
            arrow_size: Vec2::ZERO,
        }
    }

    /// Headings that sort the table (LOG-1, LOG-2): a click on a heading whose `sortable` is true
    /// sorts by its column ([`SortOrder::click`]), and the column sorted by has an arrow for its
    /// direction (lucide arrow up or down, [`ICON_SMALL`], in the heading's colour).
    ///
    /// A heading that sorts keeps the arrow's room ([`ICON_TEXT_GAP`] and the arrow) beside its
    /// text, whether or not the table is sorted by it: its width ([`ColumnHeadings::widths`],
    /// counted in the column's width) does not change with the order, and the arrow never comes
    /// nearer the next column than [`COLUMN_GAP`]. The arrow is after the text of a left-aligned
    /// column and before the text of a right-aligned one, so the text stays aligned like the
    /// values.
    pub fn new_sortable(ui: &Ui, headings: &[&str], sortable: &[bool]) -> Self {
        let mut heads = Self::new(ui, headings);
        heads.sortable = (0..headings.len())
            .map(|i| sortable.get(i).copied().unwrap_or(false))
            .collect();
        let size = |icon| arrow_galley(ui, icon, Color32::PLACEHOLDER).size();
        heads.arrow_size = size(Icon::ArrowUp).max(size(Icon::ArrowDown));
        heads
    }

    /// Whether heading `i` sorts the table.
    fn sorts(&self, i: usize) -> bool {
        self.sortable.get(i).copied().unwrap_or(false)
    }

    /// The room of the arrow beside the text of heading `i`: none unless it sorts the table.
    fn arrow_room(&self, i: usize) -> f32 {
        if self.sorts(i) {
            ICON_TEXT_GAP + self.arrow_size.x
        } else {
            0.0
        }
    }

    /// The width of every heading, for [`Column::heading_width`]. A heading that sorts the table
    /// counts the room of its arrow ([`ColumnHeadings::new_sortable`]).
    pub fn widths(&self) -> Vec<f32> {
        self.galleys
            .iter()
            .enumerate()
            .map(|(i, g)| g.size().x + self.arrow_room(i))
            .collect()
    }

    /// The height of the headings' line (with the arrow, when a heading sorts the table).
    pub fn height(&self) -> f32 {
        self.galleys
            .iter()
            .map(|g| g.size().y)
            .fold(self.arrow_size.y, f32::max)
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

    /// Paints the headings in `row` (the heading row) like [`ColumnHeadings::paint`], with those
    /// that sort the table as buttons: a click on one sorts by its column ([`SortOrder::click`])
    /// and the column of `order` has the arrow of its direction. Each heading is centred on the
    /// height of the row. `id_salt` tells these headings from those of another table.
    pub fn paint_sortable(
        &self,
        ui: &Ui,
        id_salt: impl Hash + std::fmt::Debug,
        row: Rect,
        columns: &Columns,
        order: &mut SortOrder,
    ) -> SortHeadings {
        let id = ui.make_persistent_id(("worker-ui-sort-headings", id_salt));
        let painter = ui.painter_at(row);
        let widths = self.widths();
        let mut out = SortHeadings {
            texts: Vec::with_capacity(widths.len()),
            responses: Vec::with_capacity(widths.len()),
            arrow: None,
            changed: false,
        };
        for (i, w) in widths.into_iter().enumerate() {
            let x = row.left() + columns.text_x(i, w);
            let block = Rect::from_min_size(
                pos2(x, row.center().y - self.height() / 2.0),
                vec2(w, self.height()),
            );
            let response = self.interact(ui.interact(block, id.with(i), self.sense(i)), i, order);
            out.changed |= response.changed();
            let (text, arrow) = self.draw(&painter, ui, &response, i, columns.align(i), order);
            out.texts.push(text);
            out.arrow = out.arrow.or(arrow);
            out.responses.push(response);
        }
        out
    }

    /// Heading `i` in a cell of its own, e.g. the header row of an `egui_extras::TableBuilder`
    /// table ([`BuilderColumns`]): at the cell's left, or at its right when `align` is
    /// `Align::Max`, centred on the cell's height. A heading that sorts the table is a button as
    /// in [`ColumnHeadings::paint_sortable`]. Nothing comes before it (no frame, no margin), so it
    /// starts or ends where the column's values do (LOG-1).
    pub fn cell(&self, ui: &mut Ui, i: usize, align: Align, order: &mut SortOrder) -> Response {
        let w = self.galleys[i].size().x + self.arrow_room(i);
        let cell = ui.max_rect();
        let x = match align {
            Align::Max => cell.right() - w,
            _ => cell.left(),
        };
        let block = Rect::from_min_size(
            pos2(x, cell.center().y - self.height() / 2.0),
            vec2(w, self.height()),
        );
        let response = self.interact(ui.allocate_rect(block, self.sense(i)), i, order);
        self.draw(ui.painter(), ui, &response, i, align, order);
        response
    }

    fn sense(&self, i: usize) -> Sense {
        if self.sorts(i) {
            Sense::click()
        } else {
            Sense::hover()
        }
    }

    /// Sorts by column `i` when its heading was clicked, and names a heading that sorts as a
    /// button (its text).
    fn interact(&self, mut response: Response, i: usize, order: &mut SortOrder) -> Response {
        if !self.sorts(i) {
            return response;
        }
        if response.clicked() {
            order.click(i);
            response.mark_changed();
        }
        let enabled = response.enabled();
        let text = self.galleys[i].text().to_owned();
        response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, enabled, &text));
        response
    }

    /// Paints heading `i` in its block (`response.rect`: its text and arrow room): the text at
    /// the block's left, or at its right when `align` is `Align::Max`; the arrow of `order` in the
    /// room beside it when the table is sorted by this column. The label colour, the strong
    /// colour under the mouse when it sorts. Returns where the text and the arrow are.
    fn draw(
        &self,
        painter: &Painter,
        ui: &Ui,
        response: &Response,
        i: usize,
        align: Align,
        order: &SortOrder,
    ) -> (Rect, Option<Rect>) {
        let block = response.rect;
        let galley = &self.galleys[i];
        let hovered = self.sorts(i) && response.hovered();
        let color = if hovered {
            ui.visuals().strong_text_color()
        } else {
            ui.visuals().text_color()
        };
        let room = self.arrow_room(i);
        let (text_x, arrow_x) = match align {
            Align::Max => (block.right() - galley.size().x, block.left()),
            _ => (block.left(), block.left() + galley.size().x + ICON_TEXT_GAP),
        };
        let text = Rect::from_min_size(
            pos2(text_x, block.center().y - galley.size().y / 2.0),
            galley.size(),
        );
        if hovered {
            // The galley holds the label colour.
            painter.galley_with_override_text_color(text.min, galley.clone(), color);
        } else {
            painter.galley(text.min, galley.clone(), color);
        }
        let arrow = (room > 0.0 && order.column == i).then(|| {
            let arrow = arrow_galley(ui, order.arrow(), color);
            let rect = Rect::from_min_size(
                pos2(arrow_x, text.center().y - arrow.size().y / 2.0),
                arrow.size(),
            );
            painter.galley(rect.min, arrow, color);
            rect
        });
        (text, arrow)
    }
}

/// The direction arrow `icon` laid out at [`ICON_SMALL`] in `color`.
fn arrow_galley(ui: &Ui, icon: Icon, color: Color32) -> Arc<Galley> {
    WidgetText::from(icon_text(icon, ICON_SMALL).color(color)).into_galley(
        ui,
        Some(TextWrapMode::Extend),
        f32::INFINITY,
        TextStyle::Body,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{DrawnColumn, assert_table_columns, contrast_ratio, run_frame};
    use crate::theme::{self, Accent, TEST_ACCENT, TEXT_SMALL, ThemeColor};

    /// Every text shape of a pass, nested lists flattened.
    fn text_shapes(out: &egui::FullOutput) -> Vec<egui::epaint::TextShape> {
        fn flat(s: &egui::Shape, into: &mut Vec<egui::epaint::TextShape>) {
            match s {
                egui::Shape::Vec(v) => v.iter().for_each(|s| flat(s, into)),
                egui::Shape::Text(t) => into.push(t.clone()),
                _ => {}
            }
        }
        let mut all = Vec::new();
        for c in &out.shapes {
            flat(&c.shape, &mut all);
        }
        all
    }

    fn ctx(theme_preference: egui::ThemePreference, accent: Accent) -> egui::Context {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None);
        theme::apply(&ctx, theme_preference, accent);
        ctx
    }

    /// The texts of a log-like table drawn with [`Columns::with_default_gap`]: a time, a peer
    /// (as wide as the peers shown), a length of a known range (as wide as "9999999") and a
    /// direction whose heading is wider than its values. Per column: the heading's and the
    /// values' rectangles.
    const HEADINGS: [&str; 4] = ["Time", "Peer", "Length", "Direction"];
    const ROWS: [[&str; 4]; 3] = [
        ["10:21:03.120", "192.168.0.10:50123", "12", "RX"],
        ["10:21:03.480", "127.0.0.1:5000", "1234", "TX"],
        ["10:21:04.001", "[fe80::1]:5000", "1", "RX"],
    ];
    const ALIGN: [Align; 4] = [Align::Min, Align::Min, Align::Max, Align::Min];

    /// A column is as wide as its widest text, heading or value, and the next column's text
    /// starts [`COLUMN_GAP`] after it (LOG-2, decision U-3); a column with a known range is as
    /// wide as its largest value, whatever is shown now (decision U-27).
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
        assert_eq!(COLUMN_GAP, 14.0, "decision U-3");
        let d = Columns::with_default_gap(
            6.0,
            &[Column {
                value_width: 72.0,
                heading_width: 30.0,
                align: Align::Min,
            }; 2],
        );
        assert_eq!(d.left(1) - d.right(0), COLUMN_GAP, "the default gap");

        let ctx = ctx(egui::ThemePreference::Light, TEST_ACCENT);
        let mut widths = (0.0, 0.0);
        let mut got = None;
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

            // The table: the headings, then the rows, the values in the monospace size.
            let mono = TextStyle::Monospace;
            let heads = ColumnHeadings::new(ui, &HEADINGS);
            let hw = heads.widths();
            let column = |i: usize| Column {
                value_width: if i == 2 {
                    max
                } else {
                    shown_value_width(ui, ROWS.iter().map(|r| r[i]), mono.clone(), None)
                },
                heading_width: hw[i],
                align: ALIGN[i],
            };
            let cols = Columns::with_default_gap(6.0, &(0..4).map(column).collect::<Vec<_>>());
            let (_, head_row) = ui.allocate_space(vec2(600.0, heads.height()));
            let heads = heads.paint(ui, head_row, &cols);
            let mut values = vec![Vec::new(); 4];
            for row in ROWS {
                let (_, r) = ui.allocate_space(vec2(600.0, 20.0));
                for (i, v) in row.iter().enumerate() {
                    let w = value_width(ui, v, mono.clone());
                    values[i].push(ui.painter().text(
                        pos2(r.left() + cols.text_x(i, w), r.top()),
                        egui::Align2::LEFT_TOP,
                        *v,
                        mono.resolve(ui.style()),
                        ui.visuals().text_color(),
                    ));
                }
            }
            got = Some((cols, max, heads, values));
        });
        assert!(widths.0 > widths.1, "{widths:?}");
        let (cols, max, heads, values) = got.unwrap();

        let drawn: Vec<DrawnColumn> = (0..4)
            .map(|i| DrawnColumn {
                heading: heads[i],
                values: values[i].clone(),
                align: ALIGN[i],
                fixed_width: (i == 2).then_some(max),
            })
            .collect();
        assert_table_columns(&drawn);
        for (i, column) in drawn.iter().enumerate() {
            // Every column but the length is as wide as its widest text, heading or value.
            let widest = column
                .values
                .iter()
                .chain([&column.heading])
                .map(|r| r.width())
                .fold(0.0, f32::max);
            let want = if i == 2 { max } else { widest };
            assert!(
                (cols.width(i) - want).abs() < 0.01,
                "{i}: {} vs {want}",
                cols.width(i)
            );
            if i > 0 {
                assert_eq!(cols.left(i) - cols.right(i - 1), COLUMN_GAP);
            }
        }
        // The length column is as wide as "9999999", wider than the values shown; the direction
        // column is as wide as its heading.
        assert!(drawn[2].values.iter().all(|r| r.width() < max));
        assert!((cols.width(3) - drawn[3].heading.width()).abs() < 0.01);
    }

    /// The headings are in the secondary size and the label colour; a left-aligned heading starts
    /// where its values start, a right-aligned one ends where its values end (LOG-1), with the
    /// columns [`COLUMN_GAP`] apart (LOG-2).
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
            let cols = Columns::with_default_gap(
                6.0,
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
            let fixed = value_width(ui, "9999999", mono.clone());
            got = Some((head_rects, value_rects, ui.visuals().text_color(), fixed));
        });
        let (heads, values, label, fixed) = got.unwrap();
        assert!(
            (heads[0].left() - values[0].left()).abs() < 0.5,
            "{heads:?} {values:?}"
        );
        assert!(
            (heads[1].right() - values[1].right()).abs() < 1.0,
            "{heads:?} {values:?}"
        );
        assert_table_columns(&[
            DrawnColumn {
                heading: heads[0],
                values: vec![values[0]],
                align: Align::Min,
                fixed_width: None,
            },
            DrawnColumn {
                heading: heads[1],
                values: vec![values[1]],
                align: Align::Max,
                fixed_width: Some(fixed),
            },
        ]);
        for c in &out.shapes {
            if let egui::Shape::Text(t) = &c.shape
                && ["Time", "Length"].contains(&t.galley.text())
            {
                assert_eq!(t.galley.job.sections[0].format.font_id.size, TEXT_SMALL);
                assert_eq!(t.fallback_color, label, "label colour");
            }
        }
    }

    /// One pass of a two-column table with sorting headings, "Time" (left-aligned) and "Length"
    /// (right-aligned), in `order`; `click` clicks the heading of that column first.
    fn sorted_table(
        ctx: &egui::Context,
        order: &mut SortOrder,
        events: Vec<egui::Event>,
    ) -> (SortHeadings, Vec<Rect>, f32, egui::FullOutput) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, 300.0))),
            events,
            ..Default::default()
        };
        let mut got = None;
        let mut out = ctx.run_ui(input, |ui| {
            let heads = ColumnHeadings::new_sortable(ui, &["Time", "Length"], &[true, true]);
            let mono = TextStyle::Monospace;
            let hw = heads.widths();
            let fixed = value_width(ui, "9999999", mono.clone());
            let cols = Columns::with_default_gap(
                6.0,
                &[
                    Column {
                        value_width: value_width(ui, "10:21:03.120", mono.clone()),
                        heading_width: hw[0],
                        align: Align::Min,
                    },
                    Column {
                        value_width: fixed,
                        heading_width: hw[1],
                        align: Align::Max,
                    },
                ],
            );
            let (_, head_row) = ui.allocate_space(vec2(400.0, heads.height()));
            let drawn = heads.paint_sortable(ui, "log", head_row, &cols, order);
            let (_, value_row) = ui.allocate_space(vec2(400.0, 20.0));
            let values: Vec<Rect> = ["10:21:03.120", "1234"]
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    let w = value_width(ui, v, mono.clone());
                    ui.painter().text(
                        pos2(value_row.left() + cols.text_x(i, w), value_row.top()),
                        egui::Align2::LEFT_TOP,
                        *v,
                        mono.resolve(ui.style()),
                        ui.visuals().text_color(),
                    )
                })
                .collect();
            got = Some((drawn, values, fixed));
        });
        out.textures_delta.clear();
        let (drawn, values, fixed) = got.unwrap();
        (drawn, values, fixed, out)
    }

    /// A heading that sorts keeps the room of its arrow whether or not its column is sorted by,
    /// so the columns keep their width and gap when the order changes (LOG-2). Its text stays
    /// small, in the label colour and aligned like the values (LOG-1); the arrow, in the same
    /// colour, is after the text of a left-aligned column and before that of a right-aligned one,
    /// inside the heading's room.
    #[test]
    fn sort_headings_keep_their_width_and_alignment() {
        let ctx = ctx(egui::ThemePreference::Light, TEST_ACCENT);
        let label = ctx.style_of(egui::Theme::Light).visuals.text_color();
        let mut previous: Option<Vec<Rect>> = None;
        for order in [SortOrder::new(0, true), SortOrder::new(1, false)] {
            let mut order = order;
            let (drawn, values, fixed, out) = sorted_table(&ctx, &mut order, Vec::new());
            assert!(!drawn.changed);
            let blocks: Vec<Rect> = drawn.responses.iter().map(|r| r.rect).collect();
            if let Some(before) = &previous {
                assert_eq!(&blocks, before, "the headings do not move with the order");
            }
            previous = Some(blocks.clone());
            let arrow = drawn.arrow.expect("an arrow");
            let (block, text) = (blocks[order.column], drawn.texts[order.column]);
            assert!(
                block.contains_rect(arrow.shrink(0.01)),
                "{arrow:?} in {block:?}"
            );
            if order.column == 0 {
                assert!(
                    arrow.left() >= text.right() + ICON_TEXT_GAP - 0.01,
                    "after the text"
                );
            } else {
                assert!(
                    arrow.right() <= text.left() - ICON_TEXT_GAP + 0.01,
                    "before the text"
                );
            }
            assert!(
                (arrow.center().y - text.center().y).abs() < 0.01,
                "on the text's line"
            );
            assert_table_columns(&[
                DrawnColumn {
                    heading: blocks[0],
                    values: vec![values[0]],
                    align: Align::Min,
                    fixed_width: None,
                },
                DrawnColumn {
                    heading: blocks[1],
                    values: vec![values[1]],
                    align: Align::Max,
                    fixed_width: Some(fixed),
                },
            ]);
            assert!((drawn.texts[0].left() - values[0].left()).abs() < 0.5);
            assert!((drawn.texts[1].right() - values[1].right()).abs() < 1.0);
            let arrow_char = order.arrow().char().to_string();
            let mut seen_arrow = false;
            for t in text_shapes(&out) {
                let size = t.galley.job.sections[0].format.font_id.size;
                if ["Time", "Length"].contains(&t.galley.text()) {
                    assert_eq!(size, TEXT_SMALL);
                    assert_eq!(t.fallback_color, label, "label colour");
                } else if t.galley.text() == arrow_char {
                    assert_eq!(size, ICON_SMALL);
                    assert_eq!(t.galley.job.sections[0].format.color, label, "arrow colour");
                    seen_arrow = true;
                }
            }
            assert!(seen_arrow, "{} drawn", order.arrow().lucide_name());
        }
    }

    /// A click on a heading that sorts sorts by its column, ascending; a click on the heading of
    /// the column sorted by turns the direction. A heading that does not sort is not a button.
    #[test]
    fn a_click_on_a_heading_sorts_by_its_column() {
        let mut order = SortOrder::new(0, true);
        order.click(0);
        assert_eq!(order, SortOrder::new(0, false));
        order.click(1);
        assert_eq!(order, SortOrder::new(1, true));
        assert_eq!(order.arrow(), Icon::ArrowUp);
        order.click(1);
        assert_eq!(order.arrow(), Icon::ArrowDown);

        let ctx = ctx(egui::ThemePreference::Light, TEST_ACCENT);
        let mut order = SortOrder::new(0, true);
        let (drawn, ..) = sorted_table(&ctx, &mut order, Vec::new());
        let at = drawn.responses[1].rect.center();
        let click = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        sorted_table(
            &ctx,
            &mut order,
            vec![egui::Event::PointerMoved(at), click(true)],
        );
        let (drawn, ..) = sorted_table(&ctx, &mut order, vec![click(false)]);
        assert!(drawn.changed);
        assert_eq!(order, SortOrder::new(1, true));
        let (drawn, ..) = sorted_table(&ctx, &mut order, Vec::new());
        assert!(!drawn.changed);
        sorted_table(&ctx, &mut order, vec![click(true)]);
        sorted_table(&ctx, &mut order, vec![click(false)]);
        assert_eq!(order, SortOrder::new(1, false), "the other direction");

        // Headings that do not sort take no room for an arrow and ignore clicks.
        let mut widths = None;
        let _ = run_frame(&ctx, |ui| {
            let plain = ColumnHeadings::new(ui, &["Netmask", "Metric"]);
            let some = ColumnHeadings::new_sortable(ui, &["Netmask", "Metric"], &[false, true]);
            widths = Some((plain.widths(), some.widths(), plain.height(), some.height()));
        });
        let (plain, some, plain_h, some_h) = widths.unwrap();
        assert_eq!(plain[0], some[0]);
        assert!(some[1] > plain[1] + ICON_TEXT_GAP);
        assert!(some_h >= plain_h);
    }

    /// In a cell of its own (an `egui_extras::TableBuilder` header), a heading starts at the
    /// cell's left or ends at its right, with nothing before it.
    #[test]
    fn a_heading_in_a_cell_starts_or_ends_with_the_cell() {
        let ctx = ctx(egui::ThemePreference::Light, TEST_ACCENT);
        let mut got = Vec::new();
        let _ = run_frame(&ctx, |ui| {
            let heads = ColumnHeadings::new_sortable(ui, &["Destination", "Metric"], &[true, true]);
            let w = heads.widths();
            let mut order = SortOrder::new(1, false);
            for (i, align) in [(0, Align::Min), (1, Align::Max)] {
                let cell = Rect::from_min_size(
                    pos2(40.0 + 200.0 * i as f32, 10.0),
                    vec2(w[i] + 30.0, 24.0),
                );
                let r = ui
                    .scope_builder(egui::UiBuilder::new().max_rect(cell), |ui| {
                        heads.cell(ui, i, align, &mut order)
                    })
                    .inner;
                got.push((cell, r.rect, w[i]));
            }
        });
        let (cell, block, w) = got[0];
        assert_eq!(block.left(), cell.left());
        assert!((block.width() - w).abs() < 0.01);
        assert!((block.center().y - cell.center().y).abs() < 0.01);
        let (cell, block, _) = got[1];
        assert!((block.right() - cell.right()).abs() < 0.01);
    }

    /// The widths and spacing for an `egui_extras::TableBuilder` table put [`COLUMN_GAP`]
    /// between the widest text of a column and the text of the next, as `TableBuilder` lays
    /// cells out: side by side with the table's `item_spacing.x` between them, a left-aligned
    /// text at its cell's left, a right-aligned one at its right. A column with an upper end is as
    /// wide as the widest value shown while all are shorter, and measured from its texts; once a
    /// value is cut with "…", it is as wide as the upper end and measured from it.
    #[test]
    fn builder_columns_put_the_gap_between_texts() {
        let columns = [
            Column {
                value_width: 80.0,
                heading_width: 60.0,
                align: Align::Min,
            },
            Column {
                value_width: 20.0,
                heading_width: 35.0,
                align: Align::Max,
            },
            Column {
                value_width: 50.0,
                heading_width: 10.0,
                align: Align::Min,
            },
        ];
        let b = BuilderColumns::new(&columns);
        assert_eq!(b.widths, vec![80.0, 35.0, 50.0]);
        assert_eq!(b.spacing, COLUMN_GAP);

        let ctx = ctx(egui::ThemePreference::Light, TEST_ACCENT);
        let mut mono_char = 0.0;
        let _ = run_frame(&ctx, |ui| {
            mono_char = value_width(ui, "0", TextStyle::Monospace);
        });
        // The destinations shown in full: without an upper end, then under an upper end wider
        // than them all (the column is as wide as the widest shown, measured from the texts);
        // then up to an upper end that cuts the longest (measured from the upper end).
        for cap in [None, Some(300.0), Some(90.0)] {
            let (cells, widths, cut) = builder_table(&ctx, cap);
            let widest_value = cells[0][1..].iter().map(|r| r.width()).fold(0.0, f32::max);
            let fills_cap = cap.is_some_and(|cap| widths[0] >= cap);
            assert_eq!(cut, fills_cap, "{cap:?}");
            if let Some(cap) = cap {
                if fills_cap {
                    assert_eq!(widths[0], cap, "the upper end");
                    // The cut text ends within the upper end, less than the first character cut,
                    // a pixel and half a point before it (a space left out at its end adds to
                    // that; the text here has none). The first character cut would have ended (with
                    // "…") past the upper end, but egui snaps each glyph to a whole pixel: the
                    // step from one character's end to the next is up to a pixel more than its
                    // advance, and the "…" may start up to a pixel before the end of the last
                    // character kept (together under a character and a pixel). egui also rounds
                    // the width it cuts in to a whole point and reports no wider a text, so the
                    // text may seem up to half a point shorter. The width of "…" drops out (it is
                    // measured from the face egui draws it with); the widths are rounded to
                    // egui's 1/32 point.
                    let pixel = 1.0 / ctx.pixels_per_point();
                    let rounding = 2.0 * egui::emath::GUI_ROUNDING;
                    let least = cap - (mono_char + pixel + 0.5) - rounding;
                    assert!(
                        widest_value <= cap + 0.01 && widest_value > least,
                        "cut text {widest_value} under {cap}, after {least}: \
                         a character {mono_char}, a pixel {pixel}"
                    );
                } else {
                    // `shown_value_width`: the widest value shown, not the upper end.
                    assert!(widths[0] < cap, "{widths:?} under {cap}");
                    let widest = widest_value.max(cells[0][0].width());
                    assert!((widths[0] - widest).abs() < 0.01, "{widths:?} vs {widest}");
                }
            }
            assert_table_columns(&[
                DrawnColumn {
                    heading: cells[0][0],
                    values: cells[0][1..].to_vec(),
                    align: Align::Min,
                    // Only a column cut at its upper end is measured from it.
                    fixed_width: cap.filter(|_| fills_cap),
                },
                DrawnColumn {
                    heading: cells[1][0],
                    values: cells[1][1..].to_vec(),
                    align: Align::Max,
                    fixed_width: None,
                },
            ]);
        }
    }

    /// A two-column table of sorting headings and two rows, laid out as `TableBuilder` lays out
    /// [`BuilderColumns`]: per column, the rectangles of its heading and values; the widths; and
    /// whether a value was cut with "…". The destination column is no wider than `cap`.
    fn builder_table(ctx: &egui::Context, cap: Option<f32>) -> (Vec<Vec<Rect>>, Vec<f32>, bool) {
        let values = [["192.168.100.0/24", "25"], ["10.0.0.0/8", "281"]];
        let mut got = None;
        let out = run_frame(ctx, |ui| {
            let heads = ColumnHeadings::new_sortable(ui, &["Destination", "Metric"], &[true, true]);
            let hw = heads.widths();
            let column = |i: usize, align| Column {
                value_width: shown_value_width(
                    ui,
                    values.iter().map(|r| r[i]),
                    TextStyle::Monospace,
                    if i == 0 { cap } else { None },
                ),
                heading_width: hw[i],
                align,
            };
            let b = BuilderColumns::new(&[column(0, Align::Min), column(1, Align::Max)]);
            let mut order = SortOrder::new(0, true);
            let mut cells = Vec::new();
            // The cells of a header row and two rows, as `TableBuilder` places them.
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing = vec2(b.spacing, 0.0);
                ui.horizontal(|ui| {
                    for (i, align) in [(0, Align::Min), (1, Align::Max)] {
                        let r = ui
                            .allocate_ui_with_layout(
                                vec2(b.widths[i], 20.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.set_min_size(vec2(b.widths[i], 20.0));
                                    heads.cell(ui, i, align, &mut order).rect
                                },
                            )
                            .inner;
                        cells.push(vec![r]);
                    }
                });
                for row in values {
                    ui.horizontal(|ui| {
                        for (i, align) in [(0, Align::Min), (1, Align::Max)] {
                            let layout = match align {
                                Align::Max => egui::Layout::right_to_left(egui::Align::Center),
                                _ => egui::Layout::left_to_right(egui::Align::Center),
                            };
                            let r = ui
                                .allocate_ui_with_layout(vec2(b.widths[i], 20.0), layout, |ui| {
                                    ui.set_min_size(vec2(b.widths[i], 20.0));
                                    crate::value::unbroken_value(
                                        ui,
                                        egui::RichText::new(row[i]).monospace(),
                                    )
                                    .rect
                                })
                                .inner;
                            cells[i].push(r);
                        }
                    });
                }
            });
            got = Some((cells, b.widths));
        });
        let cut = text_shapes(&out).iter().any(|t| t.galley.elided);
        let (cells, widths) = got.unwrap();
        (cells, widths, cut)
    }

    /// SockWorker's accent (`infra/theme.rs` `SOCK_ACCENT`, SockWorker 0.1.1): the series blue.
    const SOCK_BLUE: Accent = Accent {
        fill: ThemeColor::new(
            Color32::from_rgb(0xDB, 0xEA, 0xFE),
            Color32::from_rgb(0x1E, 0x3A, 0x8A),
        ),
        text: ThemeColor::new(
            Color32::from_rgb(0x1D, 0x4E, 0xD8),
            Color32::from_rgb(0x93, 0xC5, 0xFD),
        ),
        hover: ThemeColor::new(
            Color32::from_rgb(0xBF, 0xDB, 0xFE),
            Color32::from_rgb(0x1E, 0x40, 0xAF),
        ),
        soft: ThemeColor::new(
            Color32::from_rgb(0xEF, 0xF6, 0xFF),
            Color32::from_rgb(0x17, 0x25, 0x54),
        ),
    };

    /// A selected row (COL-2, decision U-1): its background is the faint accent tint over the
    /// whole row, a bar 2 wide and as tall as the row is at its left, and its text keeps its
    /// colour. The bar stands out by 3:1 or more (WCAG 2.1, 1.4.11) against the row's background
    /// and against the rows around it (the panel, a striped row), in both themes, with egui's
    /// colours (the default accent) and with the blue SockWorker uses.
    #[test]
    fn a_selected_row_has_a_faint_background_and_a_3_to_1_bar() {
        assert_eq!(
            TEST_ACCENT, SOCK_BLUE,
            "the crate's test accent is SockWorker's blue"
        );
        for accent in [Accent::default(), SOCK_BLUE] {
            for pref in [egui::ThemePreference::Light, egui::ThemePreference::Dark] {
                let ctx = ctx(pref, accent);
                let mut got = None;
                let out = run_frame(&ctx, |ui| {
                    let (_, row) = ui.allocate_space(vec2(300.0, 20.0));
                    let bar = paint_selected_row(ui, row);
                    ui.painter().text(
                        row.left_top() + vec2(6.0, 2.0),
                        egui::Align2::LEFT_TOP,
                        "10:21:03.120",
                        TextStyle::Monospace.resolve(ui.style()),
                        ui.visuals().text_color(),
                    );
                    let v = ui.visuals();
                    let striped = v.panel_fill.blend(v.faint_bg_color);
                    got = Some((
                        row,
                        bar,
                        RowSelection::of(ui),
                        v.panel_fill,
                        striped,
                        v.text_color(),
                    ));
                });
                let (row, bar, sel, panel, striped, text) = got.unwrap();
                let rects: Vec<(Rect, Color32)> = out
                    .shapes
                    .iter()
                    .filter_map(|c| match &c.shape {
                        egui::Shape::Rect(r) => Some((r.rect, r.fill)),
                        _ => None,
                    })
                    .collect();
                assert!(
                    rects.contains(&(row, sel.background)),
                    "{pref:?}: {rects:?}"
                );
                assert!(rects.contains(&(bar, sel.bar)), "{pref:?}: {rects:?}");
                assert_eq!(bar.width(), SELECTED_ROW_BAR);
                assert_eq!(
                    (bar.left(), bar.top(), bar.bottom()),
                    (row.left(), row.top(), row.bottom())
                );
                let visuals = match pref {
                    egui::ThemePreference::Dark => egui::Visuals::dark(),
                    _ => egui::Visuals::light(),
                };
                let p = theme::palette(&visuals, accent);
                assert_eq!((sel.background, sel.bar), (p.accent_soft, p.accent_text));
                assert_eq!(panel, visuals.panel_fill, "{pref:?}");
                // The row's text colour stays.
                let drawn = text_shapes(&out)
                    .into_iter()
                    .find(|t| t.galley.text() == "10:21:03.120")
                    .unwrap();
                assert_eq!(drawn.galley.job.sections[0].format.color, text);
                for (what, bg) in [
                    ("its background", sel.background),
                    ("the panel", panel),
                    ("a striped row", striped),
                ] {
                    let ratio = contrast_ratio(sel.bar, bg);
                    assert!(
                        ratio >= 3.0,
                        "{accent:?} {pref:?}: the bar against {what} {bg:?}: {ratio:.3}"
                    );
                }
                // The background is faint: nearer the panel than the fill is.
                assert!(
                    contrast_ratio(sel.background, panel) < contrast_ratio(p.accent_fill, panel)
                );
            }
        }
    }
}
