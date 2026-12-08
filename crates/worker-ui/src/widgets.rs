//! Shared widgets, used by every screen so that a choice, a button, a form row and a notice look
//! the same everywhere.
//!
//! - [`segmented`], [`segmented_grid`]: "pick one" as cells framed together; only the chosen cell
//!   is filled, with the accent; a chosen "danger" cell has the warning colour instead.
//! - [`primary_button`] (accent fill, one per window; a blocked one says why in its tooltip),
//!   [`icon_only_button`] (no background or border until hovered; its tooltip is its name). The
//!   secondary button is egui's own `ui.button`.
//! - [`FormGrid`]: a label column and an input column of fixed widths, so input fields start on
//!   one line whatever the label; an optional term tooltip on the label, and a unit column so
//!   inputs with and without a unit end on one line. Errors, hints and check boxes under an input
//!   start on the same line.
//! - [`FactsGrid`]: read-only names and values; the values start on one line and wrap in their
//!   column.
//! - [`checkbox_group`]: a check box with a text label, and the fields that depend on it,
//!   dimmed while it is off.
//! - [`notice_band`]: a warning or information band with room for one button; an information
//!   band is folded to one line.
//! - [`selected_row_bg`], [`state_color`], [`paint_dot`]: the selected table row background, the
//!   state colours and the state dot.
//!
//! Colours come from the theme ([`theme::palette_of`]), so they follow the dark or light visuals
//! of the `Ui` and the accent given to [`theme::apply`].

use std::hash::Hash;

use egui::emath::GuiRounding as _;
use egui::{
    Align, Color32, CornerRadius, InnerResponse, Layout, Rect, Response, RichText, Sense, Stroke,
    StrokeKind, TextStyle, TextWrapMode, Ui, WidgetInfo, WidgetText, vec2,
};

use crate::fold::fold_icon;
use crate::icons::{Glyph, ICON_SMALL, Icon, IconGlyph, icon_on_first_line, icon_text};
use crate::path::{PathLabel, PathText, path_label};
use crate::theme::{self, CORNER_RADIUS, STATE_GRAY, STATE_GREEN, STATE_RED, STATE_YELLOW};

// ---------------------------------------------------------------------------------------------
// Segment control
// ---------------------------------------------------------------------------------------------

/// One choice of a segment control. Build it with [`Choice::new`] and the setters.
#[derive(Clone, Copy, Debug)]
pub struct Choice<'a, T> {
    pub value: T,
    pub text: &'a str,
    /// An icon before the text, as its glyph ([`IconGlyph::glyph`]); drawn from the icon family
    /// at [`ICON_SMALL`]. Set it with [`Choice::icon`].
    pub icon: Option<char>,
    /// Shown on hover, also while the choice is disabled (say why).
    pub tooltip: Option<&'a str>,
    /// A risky choice (e.g. a certificate check turned off): when chosen it is drawn with a
    /// warning-coloured border and text instead of the accent.
    pub danger: bool,
    pub enabled: bool,
}

impl<'a, T> Choice<'a, T> {
    pub fn new(value: T, text: &'a str) -> Self {
        Choice {
            value,
            text,
            icon: None,
            tooltip: None,
            danger: false,
            enabled: true,
        }
    }

    pub fn icon(mut self, icon: impl IconGlyph) -> Self {
        self.icon = Some(icon.glyph());
        self
    }

    pub fn tooltip(mut self, tooltip: &'a str) -> Self {
        self.tooltip = Some(tooltip);
        self
    }

    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

/// What a segment control drew.
pub struct Segments {
    /// The whole control. `changed()` is true in the frame the user picked another value.
    pub response: Response,
    /// One rectangle per choice, in the order given (all the same size).
    pub cells: Vec<Rect>,
}

/// "Pick one" in one row of equal-width cells. Every cell is as wide as the widest text. Clicking
/// an enabled cell sets `current` to its value. An on/off setting is a check box, not a segment
/// control.
pub fn segmented<T: PartialEq + Copy>(
    ui: &mut Ui,
    id_salt: impl Hash + std::fmt::Debug,
    current: &mut T,
    choices: &[Choice<'_, T>],
) -> Segments {
    segmented_grid(ui, id_salt, current, choices, choices.len(), None)
}

/// Least room between a segment cell's widest label (with its mark, e.g. ⚠) and the cell's left
/// and right borders: the theme's button padding left only 3 to 4 pixels beside a mark at the end
/// of the widest label (SEG-3).
pub const SEGMENT_SIDE_PADDING: f32 = 8.0;

/// [`segmented`] in rows of `columns` cells (e.g. eight kinds in 4 × 2). `cell_width`: a fixed
/// cell width (e.g. to fill a window's width); None = the widest choice. A cell is never narrower
/// than its widest choice, and cells are whole points wide. With a fixed cell width the grid is
/// centred in the width available (on whole pixels): a width that does not split into whole cells
/// leaves the same room on both sides, and the cells stay equal.
pub fn segmented_grid<T: PartialEq + Copy>(
    ui: &mut Ui,
    id_salt: impl Hash + std::fmt::Debug,
    current: &mut T,
    choices: &[Choice<'_, T>],
    columns: usize,
    cell_width: Option<f32>,
) -> Segments {
    let base = ui.make_persistent_id(id_salt);
    let n = choices.len();
    if n == 0 {
        let (_, response) = ui.allocate_exact_size(vec2(0.0, 0.0), Sense::hover());
        return Segments {
            response,
            cells: Vec::new(),
        };
    }
    let cols = columns.clamp(1, n);
    let rows = n.div_ceil(cols);
    let pad = ui.spacing().button_padding;
    let icon_gap = ui.spacing().icon_spacing;

    let galleys: Vec<_> = choices
        .iter()
        .map(|c| {
            let text = WidgetText::from(c.text).into_galley(
                ui,
                Some(TextWrapMode::Extend),
                f32::INFINITY,
                TextStyle::Button,
            );
            let icon = c.icon.map(|i| {
                WidgetText::from(icon_text(Glyph(i), ICON_SMALL)).into_galley(
                    ui,
                    Some(TextWrapMode::Extend),
                    f32::INFINITY,
                    TextStyle::Button,
                )
            });
            (icon, text)
        })
        .collect();
    let widest = galleys
        .iter()
        .map(|(icon, text)| icon.as_ref().map_or(0.0, |g| g.size().x + icon_gap) + text.size().x)
        .fold(0.0, f32::max)
        + 2.0 * pad.x.max(SEGMENT_SIDE_PADDING);
    let cell_w = cell_width.unwrap_or(0.0).max(widest).ceil();
    let tallest = galleys
        .iter()
        .map(|(i, t)| t.size().y.max(i.as_ref().map_or(0.0, |g| g.size().y)))
        .fold(0.0, f32::max);
    let cell_h = ui.spacing().interact_size.y.max(tallest + 2.0 * pad.y);

    let grid = vec2(cell_w * cols as f32, cell_h * rows as f32);
    let room = match cell_width {
        Some(_) => vec2(grid.x.max(ui.available_width()), grid.y),
        None => grid,
    };
    let (space, mut response) = ui.allocate_exact_size(room, Sense::hover());
    let ppp = ui.pixels_per_point();
    let offset = ((space.width() - grid.x) / 2.0 * ppp).round() / ppp;
    let outer = Rect::from_min_size(space.min + vec2(offset, 0.0), grid);
    let visuals = ui.visuals().clone();
    let pal = theme::palette_of(ui);
    let r = CORNER_RADIUS;
    let mut cells = Vec::with_capacity(n);
    let mut danger_cell = None;

    for (i, (choice, (icon, text))) in choices.iter().zip(galleys).enumerate() {
        let (row, col) = (i / cols, i % cols);
        let rect = Rect::from_min_size(
            outer.min + vec2(cell_w * col as f32, cell_h * row as f32),
            vec2(cell_w, cell_h),
        );
        cells.push(rect);
        let sense = if choice.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let mut resp = ui.interact(rect, base.with(i), sense);
        let selected = *current == choice.value;
        if choice.enabled && resp.clicked() && !selected {
            *current = choice.value;
            response.mark_changed();
        }
        // The value may have just changed: paint what is chosen now.
        let selected = *current == choice.value;
        let hovered = choice.enabled && resp.hovered();

        let fill = match (selected, choice.danger) {
            (true, false) if hovered => Some(pal.accent_hover),
            (true, false) => Some(pal.accent_fill),
            (false, _) if hovered => Some(visuals.widgets.hovered.weak_bg_fill),
            _ => None,
        };
        let last_row = row + 1 == rows;
        let corners = CornerRadius {
            nw: if row == 0 && col == 0 { r } else { 0 },
            ne: if row == 0 && (col + 1 == cols) { r } else { 0 },
            sw: if last_row && col == 0 { r } else { 0 },
            se: if last_row && col + 1 == cols { r } else { 0 },
        };
        if let Some(fill) = fill {
            ui.painter().rect_filled(rect, corners, fill);
        }
        let color = if !choice.enabled {
            visuals.weak_text_color()
        } else if selected && choice.danger {
            pal.warn_text
        } else if selected {
            pal.accent_text
        } else {
            visuals.widgets.inactive.text_color()
        };
        let w = icon.as_ref().map_or(0.0, |g| g.size().x + icon_gap) + text.size().x;
        let mut x = rect.center().x - w / 2.0;
        if let Some(g) = icon {
            let pos = egui::pos2(x, rect.center().y - g.size().y / 2.0);
            x += g.size().x + icon_gap;
            ui.painter().galley(pos, g, color);
        }
        let pos = egui::pos2(x, rect.center().y - text.size().y / 2.0);
        ui.painter().galley(pos, text, color);
        if selected && choice.danger {
            danger_cell = Some((rect, corners));
        }

        if let Some(tip) = choice.tooltip {
            resp = resp.on_hover_text(tip);
        }
        let (enabled, label) = (choice.enabled, choice.text);
        resp.widget_info(|| {
            WidgetInfo::selected(egui::Role::RadioButton, enabled, selected, label)
        });
    }

    // Lines between the cells, then the frame around them all, in the input border colour.
    let stroke = Stroke::new(1.0, pal.input_border);
    let painter = ui.painter();
    for col in 1..cols {
        let x = outer.min.x + cell_w * col as f32;
        painter.vline(x, outer.y_range(), stroke);
    }
    for row in 1..rows {
        let y = outer.min.y + cell_h * row as f32;
        painter.hline(outer.x_range(), y, stroke);
    }
    painter.rect_stroke(outer, CornerRadius::same(r), stroke, StrokeKind::Inside);
    if let Some((rect, corners)) = danger_cell {
        painter.rect_stroke(
            rect,
            corners,
            Stroke::new(1.0, pal.warn_text),
            StrokeKind::Inside,
        );
    }
    Segments { response, cells }
}

// ---------------------------------------------------------------------------------------------
// Buttons
// ---------------------------------------------------------------------------------------------

/// The primary button of a window: accent fill, accent text and border; the accent hover fill
/// under the mouse. One per window. `blocked`: why the action cannot be done now; the button is
/// then disabled and the reason is its tooltip. `text` may be an [`icon_label`] job.
///
/// [`icon_label`]: crate::icons::icon_label
pub fn primary_button(ui: &mut Ui, blocked: Option<&str>, text: impl Into<WidgetText>) -> Response {
    let pal = theme::palette_of(ui);
    let text = text.into();
    let response = ui
        .scope(|ui| {
            let w = &mut ui.visuals_mut().widgets;
            for (v, fill) in [
                (&mut w.inactive, pal.accent_fill),
                (&mut w.hovered, pal.accent_hover),
                (&mut w.active, pal.accent_hover),
            ] {
                v.weak_bg_fill = fill;
                v.bg_fill = fill;
                v.bg_stroke = Stroke::new(1.0, pal.accent_text);
                v.fg_stroke.color = pal.accent_text;
            }
            ui.add_enabled(blocked.is_none(), egui::Button::new(text))
        })
        .inner;
    match blocked {
        Some(why) => response.on_disabled_hover_text(why),
        None => response,
    }
}

/// A button that shows only an icon: no background or border at rest, the hover background under
/// the mouse. The tooltip is also its accessible name (in place of the icon's glyph), so it is
/// required. It is at least as tall as egui makes a button with one line of text (the row height
/// of the button text plus the button padding, at least `interact_size.y`), so the buttons of a
/// toolbar are one height.
pub fn icon_only_button(ui: &mut Ui, icon: impl IconGlyph, size: f32, tooltip: &str) -> Response {
    let side = size + 2.0 * ui.spacing().button_padding.y;
    let button = egui::Button::new(icon_text(icon, size))
        .frame_when_inactive(false)
        .min_size(vec2(side, side.max(text_button_height(ui))));
    let response = ui.add(button).on_hover_text(tooltip);
    let enabled = response.enabled();
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, enabled, tooltip));
    response
}

/// The height egui gives a button with one line of text: the row height of the button text,
/// rounded as egui lays out a row (to a physical pixel, then to egui's GUI rounding of 1/32 point,
/// so at a pixel scale like 1.25 it can be a little off the pixel grid), plus the vertical button
/// padding (whole points, as egui's frame margin) above and below; at least `interact_size.y`. It
/// follows the fonts of the OS and the product's spacing. The crate's theme gives the body and the
/// button text one size, so a plain text button and an
/// [`icon_label`](crate::icons::icon_label) button are this tall.
fn text_button_height(ui: &Ui) -> f32 {
    let ppp = ui.pixels_per_point();
    let row = ui
        .text_style_height(&TextStyle::Button)
        .round_to_pixels(ppp)
        .round_ui();
    let pad = ui.spacing().button_padding.y.round();
    (row + 2.0 * pad).max(ui.spacing().interact_size.y)
}

// ---------------------------------------------------------------------------------------------
// Form grid
// ---------------------------------------------------------------------------------------------

/// The width of `text` in one line of `style`.
pub fn text_width(ui: &Ui, text: &str, style: TextStyle) -> f32 {
    WidgetText::from(text)
        .into_galley(ui, Some(TextWrapMode::Extend), f32::INFINITY, style)
        .size()
        .x
}

/// A label that explains a term on hover. With a tooltip, a dotted line under the text says there
/// is one. Normal text colour (a label).
pub fn term_label(ui: &mut Ui, text: &str, tooltip: Option<&str>) -> Response {
    let label = egui::Label::new(text).truncate().sense(Sense::hover());
    let resp = ui.add(label);
    match tooltip {
        Some(tip) => {
            let y = resp.rect.bottom() - 1.0;
            let color = ui.visuals().weak_text_color();
            ui.painter().extend(egui::Shape::dotted_line(
                &[
                    egui::pos2(resp.rect.left(), y),
                    egui::pos2(resp.rect.right(), y),
                ],
                color,
                3.0,
                0.6,
            ));
            resp.on_hover_text(tip)
        }
        None => resp,
    }
}

/// Rows of a label column and an input column, both of fixed width: every input starts on the
/// same vertical line whatever its label. Choose `label_width` with [`FormGrid::label_width_for`]
/// over every label the form can show (all variants, one language), so changing what the form
/// shows does not move the line.
///
/// A form with units must turn the unit column on ([`FormGrid::unit_column`]): a slot of fixed
/// width after the input column, empty in rows without a unit, so that inputs with and without a
/// unit end on one line. Without it a unit takes its room from its own input, and that input ends
/// short of the others.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FormGrid {
    pub label_width: f32,
    pub input_width: f32,
    /// Width of the unit column after the input column; 0 for none.
    pub unit_width: f32,
}

/// One row of a [`FormGrid`].
pub struct FormRow<R> {
    /// What `add_input` returned.
    pub inner: R,
    pub label: Response,
    /// The input column of the row (fixed width). Without a unit column, a unit is inside it, at
    /// the right of the input.
    pub input: Rect,
    /// The row's slot in the unit column (whether or not the row has a unit); `None` when the grid
    /// has no unit column.
    pub unit: Option<Rect>,
}

impl FormGrid {
    pub fn new(label_width: f32, input_width: f32) -> Self {
        FormGrid {
            label_width,
            input_width,
            unit_width: 0.0,
        }
    }

    /// The grid with a unit column `unit_width` wide after the input column (choose it with
    /// [`FormGrid::unit_width_for`] over every unit the form can show).
    pub fn unit_column(mut self, unit_width: f32) -> Self {
        self.unit_width = unit_width.max(0.0);
        self
    }

    /// The widest of `labels` in the body text style, plus a little room.
    pub fn label_width_for(ui: &Ui, labels: &[&str]) -> f32 {
        let widest = labels
            .iter()
            .map(|l| text_width(ui, l, TextStyle::Body))
            .fold(0.0, f32::max);
        (widest + ui.spacing().item_spacing.x).ceil()
    }

    /// The widest of `units` in the body text style: the width of a unit column.
    pub fn unit_width_for(ui: &Ui, units: &[&str]) -> f32 {
        units
            .iter()
            .map(|u| text_width(ui, u, TextStyle::Body))
            .fold(0.0, f32::max)
            .ceil()
    }

    /// Where the input column starts, from the left of the grid.
    pub fn input_offset(&self, ui: &Ui) -> f32 {
        self.label_width + ui.spacing().item_spacing.x
    }

    /// A row: the label (with its term tooltip, if any) in the label column, then `add_input`
    /// in the input column. With a `unit` (e.g. "ms"): in the unit column when the grid has one,
    /// otherwise right after the input, and `add_input` gets the width left for the input. Give
    /// the field `desired_width(ui.available_width())` (or use [`text_input`]).
    pub fn row<R>(
        &self,
        ui: &mut Ui,
        label: &str,
        term_tip: Option<&str>,
        unit: Option<&str>,
        add_input: impl FnOnce(&mut Ui) -> R,
    ) -> FormRow<R> {
        if self.unit_width > 0.0 {
            return self.row_with_unit_column(ui, label, term_tip, unit, add_input);
        }
        let h = ui.spacing().interact_size.y;
        let unit_w = unit.map_or(0.0, |u| {
            text_width(ui, u, TextStyle::Body) + ui.spacing().item_spacing.x
        });
        let label_w = self.label_width;
        let input_w = self.input_width;
        ui.horizontal(|ui| {
            let label = ui
                .allocate_ui_with_layout(
                    vec2(label_w, h),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.set_min_size(vec2(label_w, h));
                        term_label(ui, label, term_tip)
                    },
                )
                .inner;
            let cell = ui.allocate_ui_with_layout(
                vec2(input_w, h),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_min_size(vec2(input_w, h));
                    let inner = ui
                        .allocate_ui_with_layout(
                            vec2((input_w - unit_w).max(0.0), h),
                            Layout::left_to_right(Align::Center),
                            add_input,
                        )
                        .inner;
                    if let Some(u) = unit {
                        ui.label(u);
                    }
                    inner
                },
            );
            FormRow {
                inner: cell.inner,
                label,
                input: cell.response.rect,
                unit: None,
            }
        })
        .inner
    }

    /// [`FormGrid::row`] of a grid with a unit column: the input column as wide as in every row,
    /// then the unit's slot, empty without a unit.
    fn row_with_unit_column<R>(
        &self,
        ui: &mut Ui,
        label: &str,
        term_tip: Option<&str>,
        unit: Option<&str>,
        add_input: impl FnOnce(&mut Ui) -> R,
    ) -> FormRow<R> {
        let h = ui.spacing().interact_size.y;
        let (label_w, input_w, unit_w) = (self.label_width, self.input_width, self.unit_width);
        ui.horizontal(|ui| {
            let label = ui
                .allocate_ui_with_layout(
                    vec2(label_w, h),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.set_min_size(vec2(label_w, h));
                        term_label(ui, label, term_tip)
                    },
                )
                .inner;
            let cell = ui.allocate_ui_with_layout(
                vec2(input_w, h),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_min_size(vec2(input_w, h));
                    add_input(ui)
                },
            );
            let slot = ui.allocate_ui_with_layout(
                vec2(unit_w, h),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_min_size(vec2(unit_w, h));
                    if let Some(u) = unit {
                        ui.add(egui::Label::new(u).truncate());
                    }
                },
            );
            FormRow {
                inner: cell.inner,
                label,
                input: cell.response.rect,
                unit: Some(slot.response.rect),
            }
        })
        .inner
    }

    /// Something under the input column of the row above (a field error, a hint, a check box),
    /// on the inputs' starting line. `add_space` adds no item spacing after itself, so the space
    /// is the whole offset.
    pub fn below<R>(&self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
        let offset = self.input_offset(ui);
        let input_w = self.input_width;
        ui.horizontal(|ui| {
            ui.add_space(offset);
            ui.vertical(|ui| {
                ui.set_max_width(input_w);
                add(ui)
            })
            .inner
        })
        .inner
    }

    /// A field error under the input column: small, error colour, wrapped to the column.
    pub fn error(&self, ui: &mut Ui, text: &str) -> Response {
        let color = ui.visuals().error_fg_color;
        self.below(ui, |ui| {
            ui.add(egui::Label::new(RichText::new(text).small().color(color)).wrap())
        })
    }

    /// A hint under the input column: small and weak, wrapped to the column.
    pub fn hint(&self, ui: &mut Ui, text: &str) -> Response {
        self.below(ui, |ui| {
            ui.add(egui::Label::new(RichText::new(text).small().weak()).wrap())
        })
    }
}

// ---------------------------------------------------------------------------------------------
// Read-only facts grid
// ---------------------------------------------------------------------------------------------

/// Read-only names and values (e.g. an about window, the details of a connection) in a name
/// column and a value column, both of fixed width: every value starts on the same vertical line,
/// and a value that wraps goes on in its column. Names are in the normal colour, values strong.
/// Choose `name_width` with [`FactsGrid::name_width_for`] over every name the grid can show.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FactsGrid {
    pub name_width: f32,
    pub value_width: f32,
}

/// One row of a [`FactsGrid`].
pub struct FactRow<R> {
    /// What `add_value` returned.
    pub inner: R,
    pub name: Response,
    /// The value column of the row (fixed width; as tall as the value).
    pub value: Rect,
}

impl FactsGrid {
    pub fn new(name_width: f32, value_width: f32) -> Self {
        FactsGrid {
            name_width,
            value_width,
        }
    }

    /// The widest of `names` in the body text style, plus a little room.
    pub fn name_width_for(ui: &Ui, names: &[&str]) -> f32 {
        FormGrid::label_width_for(ui, names)
    }

    /// A row: `name` in the name column, then `add_value` in the value column, top-aligned with
    /// the name.
    pub fn row<R>(
        &self,
        ui: &mut Ui,
        name: &str,
        add_value: impl FnOnce(&mut Ui) -> R,
    ) -> FactRow<R> {
        let (name_w, value_w) = (self.name_width, self.value_width);
        ui.horizontal_top(|ui| {
            let name = ui
                .allocate_ui_with_layout(vec2(name_w, 0.0), Layout::top_down(Align::LEFT), |ui| {
                    ui.set_width(name_w);
                    ui.add(egui::Label::new(name).wrap())
                })
                .inner;
            let value = ui.allocate_ui_with_layout(
                vec2(value_w, 0.0),
                Layout::top_down(Align::LEFT),
                |ui| {
                    ui.set_width(value_w);
                    add_value(ui)
                },
            );
            FactRow {
                inner: value.inner,
                name,
                value: value.response.rect,
            }
        })
        .inner
    }

    /// A row whose value is text: strong, wrapped in the value column, selectable.
    pub fn text_row(&self, ui: &mut Ui, name: &str, value: &str) -> FactRow<Response> {
        self.row(ui, name, |ui| {
            ui.add(
                egui::Label::new(RichText::new(value).strong())
                    .wrap()
                    .selectable(true),
            )
        })
    }

    /// A row whose value is a file or folder path ([`path_label`]): broken only after folder
    /// separators, the file name on a line of its own.
    pub fn path_row(&self, ui: &mut Ui, name: &str, path: &str) -> FactRow<PathLabel> {
        self.row(ui, name, |ui| path_label(ui, path, PathText::Value))
    }

    /// A subheading over the rows that follow, from the name column's left edge: the strong
    /// colour, the body size (the fonts have no bold face).
    pub fn heading(&self, ui: &mut Ui, text: &str) -> Response {
        ui.add(egui::Label::new(RichText::new(text).strong()).wrap())
    }
}

/// A one-line text field as wide as the room left, with the error border when `error` (the red
/// border of a wrong field).
pub fn text_input(ui: &mut Ui, value: &mut String, hint: &str, error: bool) -> Response {
    let mut edit = egui::TextEdit::singleline(value)
        .hint_text(hint)
        .desired_width(ui.available_width());
    if error {
        let stroke = Stroke::new(1.0, ui.visuals().error_fg_color);
        let frame = egui::Frame::new()
            .fill(ui.visuals().text_edit_bg_color())
            .stroke(stroke)
            .corner_radius(CORNER_RADIUS)
            .inner_margin(ui.spacing().button_padding);
        edit = edit.frame(frame);
    }
    ui.add(edit)
}

// ---------------------------------------------------------------------------------------------
// Check box with dependents
// ---------------------------------------------------------------------------------------------

/// What [`checkbox_group`] drew.
pub struct CheckboxGroup<R> {
    /// The check box and its label: one widget. `changed()` is true in the frame it was clicked.
    pub checkbox: Response,
    /// What `add_dependents` returned.
    pub inner: R,
    /// Where the dependents were drawn.
    pub dependents: Rect,
}

/// A check box with a text label (nothing else between the box and the label), then the fields
/// that depend on it in the same row. While the box is off, the dependents stay where they are,
/// dimmed and disabled.
pub fn checkbox_group<R>(
    ui: &mut Ui,
    checked: &mut bool,
    label: &str,
    add_dependents: impl FnOnce(&mut Ui) -> R,
) -> CheckboxGroup<R> {
    ui.horizontal(|ui| {
        let checkbox = ui.checkbox(checked, label);
        let dependents = ui.add_enabled_ui(*checked, |ui| ui.horizontal(add_dependents).inner);
        CheckboxGroup {
            checkbox,
            inner: dependents.inner,
            dependents: dependents.response.rect,
        }
    })
    .inner
}

// ---------------------------------------------------------------------------------------------
// Notice band
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeKind {
    /// Warning colour: something blocks or may surprise (e.g. "needs administrator rights").
    /// Always unfolded.
    Warning,
    /// Accent colour: good to know. Folded to one line at first (see [`notice_band`]).
    Info,
}

/// A band as wide as the room: a tinted background, a thin border and an icon in the notice
/// colour, the text, then `add_contents` under the text, for one button (e.g. a primary "Restart
/// as administrator") and a weak line. Pass `|_| ()` for none.
///
/// A warning band shows its whole text. An information band is folded: its text is cut to one
/// line with "…" and a chevron ([`crate::fold`]) before the icon unfolds it to the whole text;
/// a text that fits on one line has no chevron. `add_contents` is drawn either way.
pub fn notice_band<R>(
    ui: &mut Ui,
    kind: NoticeKind,
    text: &str,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    let pal = theme::palette_of(ui);
    let (fill, color, icon) = match kind {
        NoticeKind::Warning => (pal.warn_fill, pal.warn_text, Icon::TriangleAlert),
        NoticeKind::Info => (pal.accent_soft, pal.accent_text, Icon::Info),
    };
    let fold_id = ui.make_persistent_id(("worker-ui-notice", text));
    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, color))
        .corner_radius(CORNER_RADIUS)
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_top(|ui| {
                let mut fold =
                    (kind == NoticeKind::Info).then(|| InfoFold::begin(ui, fold_id, text));
                icon_on_first_line(
                    ui,
                    icon_text(icon, ICON_SMALL).color(color),
                    TextStyle::Body,
                );
                let inner = ui
                    .vertical(|ui| {
                        match &mut fold {
                            Some(fold) => fold.text(ui, text),
                            None => {
                                ui.add(egui::Label::new(text).wrap());
                            }
                        }
                        add_contents(ui)
                    })
                    .inner;
                if let Some(fold) = fold {
                    fold.end(ui);
                }
                inner
            })
            .inner
        })
}

/// The fold of an information band: one line cut with "…" while folded, the whole text while
/// open. When the text does not fit on one line, a chevron comes first; a click on it or on the
/// text folds or unfolds the band.
struct InfoFold {
    state: egui::collapsing_header::CollapsingState,
    fits: bool,
    clicked: bool,
}

impl InfoFold {
    /// Draws the chevron when the text does not fit on one line next to the icon.
    fn begin(ui: &mut Ui, id: egui::Id, text: &str) -> Self {
        let state =
            egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);
        let gap = ui.spacing().item_spacing.x;
        let icon_w = text_width_of(ui, icon_text(Icon::Info, ICON_SMALL));
        let fits = text_width(ui, text, TextStyle::Body) <= ui.available_width() - icon_w - gap;
        let mut clicked = false;
        if !fits {
            let color = ui.visuals().text_color();
            let chevron = icon_text(fold_icon(state.is_open()), ICON_SMALL).color(color);
            let rect = icon_on_first_line(ui, chevron, TextStyle::Body).rect;
            clicked = ui
                .interact(rect, id.with("chevron"), Sense::click())
                .clicked();
        }
        InfoFold {
            state,
            fits,
            clicked,
        }
    }

    /// The text: whole when it fits or is unfolded, otherwise one line cut with "…".
    fn text(&mut self, ui: &mut Ui, text: &str) {
        if self.fits {
            ui.add(egui::Label::new(text).wrap());
            return;
        }
        let label = egui::Label::new(text).sense(Sense::click());
        let label = if self.state.is_open() {
            label.wrap()
        } else {
            label.truncate().show_tooltip_when_elided(false)
        };
        self.clicked |= ui.add(label).clicked();
    }

    fn end(mut self, ui: &Ui) {
        if self.clicked {
            self.state.toggle(ui);
        }
        self.state.store(ui.ctx());
    }
}

/// The width of `text` in one line.
fn text_width_of(ui: &Ui, text: RichText) -> f32 {
    WidgetText::from(text)
        .into_galley(
            ui,
            Some(TextWrapMode::Extend),
            f32::INFINITY,
            TextStyle::Body,
        )
        .size()
        .x
}

// ---------------------------------------------------------------------------------------------
// Colours and the state dot
// ---------------------------------------------------------------------------------------------

/// Background of a selected table row: the faint accent tint, only behind the row; the row's text
/// colours stay as they are.
pub fn selected_row_bg(ui: &Ui) -> Color32 {
    theme::palette_of(ui).accent_soft
}

/// The four state colours, the same in both themes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateColor {
    /// Open, listening.
    Green,
    /// Connecting, opening.
    Yellow,
    /// Failed, error.
    Red,
    /// Closed, finished.
    Gray,
}

/// The colour of a state dot.
pub fn state_color(state: StateColor) -> Color32 {
    match state {
        StateColor::Green => STATE_GREEN,
        StateColor::Yellow => STATE_YELLOW,
        StateColor::Red => STATE_RED,
        StateColor::Gray => STATE_GRAY,
    }
}

/// Side of the square a state dot is painted in.
pub const DOT_SIDE: f32 = ICON_SMALL * 0.75;

/// A state dot: a filled circle in the state colour (painted, not an icon), in a square of
/// [`DOT_SIDE`].
pub fn paint_dot(ui: &mut Ui, state: StateColor) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(DOT_SIDE, DOT_SIDE), Sense::hover());
    ui.painter()
        .circle_filled(rect.center(), DOT_SIDE * 0.4, state_color(state));
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{INPUT_BORDER_DARK, INPUT_BORDER_LIGHT, TEST_ACCENT, WARN_TEXT_LIGHT};
    use egui::ThemePreference;

    fn ctx(theme: ThemePreference) -> egui::Context {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None);
        theme::apply(&ctx, theme, TEST_ACCENT);
        ctx
    }

    fn input(events: Vec<egui::Event>) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(800.0, 600.0))),
            events,
            ..Default::default()
        }
    }

    fn run_out(
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        mut f: impl FnMut(&mut Ui),
    ) -> egui::FullOutput {
        let mut out = ctx.run_ui(input(events), |ui| {
            egui::CentralPanel::default().show(ui, |ui| f(ui));
        });
        out.textures_delta.clear();
        out
    }

    fn run(ctx: &egui::Context, events: Vec<egui::Event>, f: impl FnMut(&mut Ui)) {
        let _ = run_out(ctx, events, f);
    }

    fn click_at(p: egui::Pos2, pressed: bool) -> Vec<egui::Event> {
        vec![
            egui::Event::PointerMoved(p),
            egui::Event::PointerButton {
                pos: p,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            },
        ]
    }

    /// Where a text was laid out: its galley's rect at its place. Relations (overlap, inside a
    /// cell) are measured with it, not with the ink, which a glyph may draw a little past its
    /// advance with some fonts.
    fn laid_out(t: &egui::epaint::TextShape) -> Rect {
        t.galley.rect.translate(t.pos.to_vec2())
    }

    /// Where a shape is: the layout rect of a text, the bounding rect of anything else.
    fn place_of(s: &egui::Shape) -> Rect {
        match s {
            egui::Shape::Text(t) => laid_out(t),
            s => s.visual_bounding_rect(),
        }
    }

    /// Every shape of a pass, with nested lists flattened.
    fn shapes(out: &egui::FullOutput) -> Vec<egui::Shape> {
        fn flat(s: &egui::Shape, into: &mut Vec<egui::Shape>) {
            match s {
                egui::Shape::Vec(v) => v.iter().for_each(|s| flat(s, into)),
                s => into.push(s.clone()),
            }
        }
        let mut all = Vec::new();
        for c in &out.shapes {
            flat(&c.shape, &mut all);
        }
        all
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Pick {
        A,
        B,
        C,
    }

    fn choices() -> [Choice<'static, Pick>; 3] {
        [
            Choice::new(Pick::A, "Text"),
            Choice::new(Pick::B, "A much longer choice").icon(Icon::Info),
            Choice::new(Pick::C, "Off").danger().tooltip("not checked"),
        ]
    }

    /// One frame of a segment control: its cells and whether it changed.
    fn seg_frame(
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        current: &mut Pick,
        list: &[Choice<'_, Pick>],
    ) -> (Vec<Rect>, bool) {
        let mut got = (Vec::new(), false);
        run(ctx, events, |ui| {
            let s = segmented(ui, "pick", current, list);
            got = (s.cells, s.response.changed());
        });
        got
    }

    #[test]
    fn segments_have_equal_cells_and_a_click_picks() {
        let ctx = ctx(ThemePreference::Light);
        let list = choices();
        let mut current = Pick::A;
        let mut changes = 0;
        let (cells, _) = seg_frame(&ctx, Vec::new(), &mut current, &list);
        assert_eq!(cells.len(), 3);
        for c in &cells {
            assert!((c.width() - cells[0].width()).abs() < 0.01, "{cells:?}");
            assert!((c.top() - cells[0].top()).abs() < 0.01, "one row");
        }
        assert!(cells[0].max.x <= cells[1].min.x + 0.01);
        let c = cells[2].center();
        for _ in 0..2 {
            for pressed in [true, false] {
                let (_, changed) = seg_frame(&ctx, click_at(c, pressed), &mut current, &list);
                changes += usize::from(changed);
            }
            // Clicking the chosen cell again changes nothing.
            assert_eq!(current, Pick::C);
            assert_eq!(changes, 1);
        }
    }

    /// The widest label (with its mark at the end) is at least `SEGMENT_SIDE_PADDING` from the
    /// cell's left and right borders (SEG-3; it used to be 3 to 4 pixels).
    #[test]
    fn the_widest_segment_label_keeps_its_side_padding() {
        let ctx = ctx(ThemePreference::Light);
        let mut current = Pick::A;
        let list = [
            Choice::new(Pick::A, "TCP"),
            Choice::new(Pick::B, "Packet capture \u{26a0}"),
        ];
        let mut cells = Vec::new();
        let out = run_out(&ctx, Vec::new(), |ui| {
            cells = segmented(ui, "pick", &mut current, &list).cells;
        });
        let text = shapes(&out)
            .into_iter()
            .find_map(|s| match s {
                egui::Shape::Text(t) if t.galley.text() == "Packet capture \u{26a0}" => {
                    Some(laid_out(&t))
                }
                _ => None,
            })
            .expect("the widest label");
        let cell = cells[1];
        assert!(
            text.left() - cell.left() >= SEGMENT_SIDE_PADDING - 0.5,
            "{text:?} in {cell:?}"
        );
        assert!(
            cell.right() - text.right() >= SEGMENT_SIDE_PADDING - 0.5,
            "{text:?} in {cell:?}"
        );
    }

    #[test]
    fn a_disabled_choice_cannot_be_picked() {
        let ctx = ctx(ThemePreference::Dark);
        let mut current = Pick::A;
        let list = [
            Choice::new(Pick::A, "A"),
            Choice::new(Pick::B, "B").enabled(false).tooltip("why"),
        ];
        let (cells, _) = seg_frame(&ctx, Vec::new(), &mut current, &list);
        let c = cells[1].center();
        for pressed in [true, false] {
            let (_, changed) = seg_frame(&ctx, click_at(c, pressed), &mut current, &list);
            assert!(!changed);
        }
        assert_eq!(current, Pick::A);
    }

    #[test]
    fn a_segment_grid_has_rows_of_equal_cells() {
        let ctx = ctx(ThemePreference::Light);
        let mut current = 0u8;
        let names = ["a", "bb", "ccc", "dddd", "e", "f", "g", "packet capture"];
        let list: Vec<_> = names
            .iter()
            .enumerate()
            .map(|(i, n)| Choice::new(i as u8, n))
            .collect();
        let mut cells = Vec::new();
        run(&ctx, Vec::new(), |ui| {
            cells = segmented_grid(ui, "grid", &mut current, &list, 4, Some(120.0)).cells;
        });
        assert_eq!(cells.len(), 8);
        for c in &cells {
            assert!((c.width() - 120.0).abs() < 0.01 || c.width() > 120.0);
            assert!((c.width() - cells[0].width()).abs() < 0.01);
        }
        assert!((cells[4].left() - cells[0].left()).abs() < 0.01, "column 1");
        assert!(cells[4].top() >= cells[0].bottom() - 0.01, "second row");
        assert!((cells[3].top() - cells[0].top()).abs() < 0.01);
    }

    /// A grid of a given cell width (a width split into whole cells, e.g. 546 / 4 rounded down to
    /// 136) is centred in the width it has: the room left over is the same on both sides, and the
    /// cells stay equal. At 1 and 2 pixels per point.
    #[test]
    fn a_grid_of_fixed_cells_is_centred_in_its_width() {
        for ppp in [1.0, 2.0] {
            let ctx = ctx(ThemePreference::Light);
            ctx.set_pixels_per_point(ppp);
            let mut current = 0u8;
            let names = ["a", "b", "c", "d", "e", "f", "g", "h"];
            let list: Vec<_> = names
                .iter()
                .enumerate()
                .map(|(i, n)| Choice::new(i as u8, n))
                .collect();
            let (mut cells, mut room) = (Vec::new(), Rect::NOTHING);
            for _ in 0..2 {
                run(&ctx, Vec::new(), |ui| {
                    ui.scope(|ui| {
                        ui.set_max_width(546.0);
                        room =
                            Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 1.0));
                        let cell_w = (ui.available_width() / 4.0).floor();
                        cells =
                            segmented_grid(ui, "grid", &mut current, &list, 4, Some(cell_w)).cells;
                    });
                });
            }
            assert!((room.width() - 546.0).abs() < 0.01, "{room:?}");
            let left = cells[0].left() - room.left();
            let right = room.right() - cells[3].right();
            assert!((left - right).abs() <= 0.5, "{ppp}: {left} vs {right}");
            assert!(
                left > 0.5,
                "{ppp}: the grid is narrower than its width: {left}"
            );
            for c in &cells {
                assert!((c.width() - 136.0).abs() < 0.01, "{ppp}: {cells:?}");
            }
            assert!((cells[4].left() - cells[0].left()).abs() < 0.01, "column 1");
        }
    }

    /// Filled rectangles drawn inside `area`.
    fn fills_in(shapes: &[egui::Shape], area: Rect) -> Vec<(Rect, Color32)> {
        shapes
            .iter()
            .filter_map(|s| match s {
                egui::Shape::Rect(r)
                    if r.fill != Color32::TRANSPARENT && area.expand(0.5).contains_rect(r.rect) =>
                {
                    Some((r.rect, r.fill))
                }
                _ => None,
            })
            .collect()
    }

    /// Only the chosen cell is filled, and with the accent; the others have no fill at rest.
    #[test]
    fn only_the_chosen_cell_is_filled() {
        for theme in [ThemePreference::Light, ThemePreference::Dark] {
            let ctx = ctx(theme);
            let list = choices();
            let mut current = Pick::B;
            let mut seg = (Rect::NOTHING, Vec::new(), None);
            let out = run_out(&ctx, Vec::new(), |ui| {
                let s = segmented(ui, "pick", &mut current, &list);
                seg = (s.response.rect, s.cells, Some(theme::palette_of(ui)));
            });
            let (outer, cells, pal) = seg;
            let fills = fills_in(&shapes(&out), outer);
            assert_eq!(fills.len(), 1, "{theme:?}: {fills:?}");
            assert_eq!(fills[0].0, cells[1], "{theme:?}");
            assert_eq!(fills[0].1, pal.unwrap().accent_fill, "{theme:?}");
        }
    }

    /// A chosen "danger" cell has a warning-coloured border and text, and no accent fill.
    #[test]
    fn a_chosen_danger_cell_takes_the_warning_colour() {
        let ctx = ctx(ThemePreference::Light);
        let list = choices();
        let mut current = Pick::C;
        let mut seg = (Rect::NOTHING, Vec::new());
        let out = run_out(&ctx, Vec::new(), |ui| {
            let s = segmented(ui, "pick", &mut current, &list);
            seg = (s.response.rect, s.cells);
        });
        let (outer, cells) = seg;
        let all = shapes(&out);
        assert!(fills_in(&all, outer).is_empty(), "no fill at rest");
        let border = all.iter().any(|s| {
            matches!(s, egui::Shape::Rect(r)
                if r.rect == cells[2] && r.stroke.color == WARN_TEXT_LIGHT && r.stroke.width > 0.0)
        });
        assert!(border, "a warning border around the chosen cell");
        let text = all.iter().find_map(|s| match s {
            egui::Shape::Text(t) if t.galley.text() == "Off" => Some(t.fallback_color),
            _ => None,
        });
        assert_eq!(text, Some(WARN_TEXT_LIGHT));
    }

    /// The frame and the lines between the cells are the input border colour in both themes.
    #[test]
    fn the_segment_frame_is_the_input_border_in_both_themes() {
        for (theme, border) in [
            (ThemePreference::Light, INPUT_BORDER_LIGHT),
            (ThemePreference::Dark, INPUT_BORDER_DARK),
        ] {
            let ctx = ctx(theme);
            let list = choices();
            let mut current = Pick::A;
            let mut outer = Rect::NOTHING;
            let out = run_out(&ctx, Vec::new(), |ui| {
                outer = segmented(ui, "pick", &mut current, &list).response.rect;
            });
            let all = shapes(&out);
            let frame = all.iter().find_map(|s| match s {
                egui::Shape::Rect(r) if r.rect == outer => Some(r.stroke),
                _ => None,
            });
            assert_eq!(frame, Some(Stroke::new(1.0, border)), "{theme:?}");
            let lines = all
                .iter()
                .filter(|s| matches!(s, egui::Shape::LineSegment { stroke, .. } if stroke.color == border))
                .count();
            assert_eq!(lines, 2, "{theme:?}: a line between each two cells");
        }
    }

    #[test]
    fn buttons_draw_and_icon_only_has_its_size() {
        for theme in [ThemePreference::Dark, ThemePreference::Light] {
            let ctx = ctx(theme);
            let mut sizes = Vec::new();
            run(&ctx, Vec::new(), |ui| {
                sizes.push(primary_button(ui, None, "Open").rect.size());
                sizes.push(primary_button(ui, Some("Not now."), "Open").rect.size());
                sizes.push(icon_only_button(ui, Icon::X, 13.0, "Close").rect.size());
            });
            assert!(sizes[0].x > 20.0 && sizes[0].y > 10.0, "{sizes:?}");
            assert_eq!(sizes[0], sizes[1]);
            assert!(sizes[2].x >= 13.0 && sizes[2].y >= 13.0, "{sizes:?}");
        }
    }

    #[test]
    fn a_primary_button_clicks() {
        let ctx = ctx(ThemePreference::Light);
        let frame = |events| {
            let mut got = (Rect::NOTHING, false);
            run(&ctx, events, |ui| {
                let r = primary_button(ui, None, "Open");
                got = (r.rect, r.clicked());
            });
            got
        };
        let (rect, _) = frame(Vec::new());
        let c = rect.center();
        let clicks = [frame(click_at(c, true)), frame(click_at(c, false))]
            .iter()
            .filter(|(_, clicked)| *clicked)
            .count();
        assert_eq!(clicks, 1);
    }

    /// Texts drawn in a pass.
    fn texts(out: &egui::FullOutput) -> Vec<String> {
        shapes(out)
            .iter()
            .filter_map(|s| match s {
                egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
                _ => None,
            })
            .collect()
    }

    /// A blocked primary button is disabled and its tooltip says why; an enabled one has none.
    #[test]
    fn a_disabled_primary_button_says_why() {
        let ctx = ctx(ThemePreference::Light);
        ctx.all_styles_mut(|s| {
            s.interaction.tooltip_delay = 0.0;
            s.interaction.show_tooltips_only_when_still = false;
        });
        for blocked in [Some("Enter a port first."), None] {
            // One pass: what was drawn, and the button's rect, enabled state and click.
            let frame = |events| {
                let mut button = (Rect::NOTHING, true, false);
                let out = run_out(&ctx, events, |ui| {
                    let r = primary_button(ui, blocked, "Open");
                    button = (r.rect, r.enabled(), r.clicked());
                });
                (out, button)
            };
            let (_, (rect, enabled, _)) = frame(Vec::new());
            let at = rect.center();
            let mut out = frame(vec![egui::Event::PointerMoved(at)]).0;
            for _ in 0..2 {
                out = frame(Vec::new()).0;
            }
            let shown = texts(&out);
            match blocked {
                Some(why) => {
                    assert!(!enabled, "disabled");
                    assert!(shown.iter().any(|t| t == why), "{shown:?}");
                    for pressed in [true, false] {
                        let (_, (_, _, clicked)) = frame(click_at(at, pressed));
                        assert!(!clicked, "a blocked button does not click");
                    }
                }
                None => {
                    assert!(enabled, "enabled");
                    assert_eq!(shown, ["Open"], "no tooltip");
                }
            }
        }
    }

    /// The inputs of every row start on one line, whatever the label, and a unit stays inside the
    /// input column.
    #[test]
    fn form_inputs_start_on_one_line() {
        let ctx = ctx(ThemePreference::Light);
        let mut rows = Vec::new();
        let mut fields = Vec::new();
        let mut values = [String::from("5000"), String::new(), String::from("x")];
        run(&ctx, Vec::new(), |ui| {
            let labels = ["Host", "A rather long label", "Connect timeout"];
            let lw = FormGrid::label_width_for(ui, &labels);
            assert!(lw >= text_width(ui, labels[1], TextStyle::Body));
            let grid = FormGrid::new(lw, 220.0);
            let [a, b, c] = &mut values;
            let r = grid.row(ui, labels[0], None, None, |ui| text_input(ui, a, "", false));
            fields.push(r.inner.rect);
            rows.push(r.input);
            let r = grid.row(ui, labels[1], Some("A term."), None, |ui| {
                text_input(ui, b, "empty = auto", false)
            });
            fields.push(r.inner.rect);
            rows.push(r.input);
            let r = grid.row(ui, labels[2], None, Some("ms"), |ui| {
                text_input(ui, c, "", true)
            });
            fields.push(r.inner.rect);
            rows.push(r.input);
            grid.error(ui, "Enter a whole number from 1 to 60000.");
            grid.hint(ui, "A hint.");
        });
        for r in &rows {
            assert!((r.left() - rows[0].left()).abs() < 0.5, "{rows:?}");
            assert!((r.width() - 220.0).abs() < 0.5, "{r:?}");
        }
        for f in &fields {
            assert!((f.left() - rows[0].left()).abs() < 0.5, "{fields:?}");
        }
        assert!(
            fields[2].right() < rows[2].right() - 10.0,
            "room for the unit"
        );
        assert!((fields[0].right() - rows[0].right()).abs() < 1.0);
    }

    /// What goes under the input column (`below`, `error`, `hint`) starts on the inputs' line,
    /// not one item spacing left of it, and stays inside the column.
    #[test]
    fn below_error_and_hint_start_on_the_input_line() {
        let ctx = ctx(ThemePreference::Light);
        let mut input = Rect::NOTHING;
        let mut under = Vec::new();
        let mut value = String::from("5000");
        let mut checked = false;
        run(&ctx, Vec::new(), |ui| {
            let grid = FormGrid::new(FormGrid::label_width_for(ui, &["Port"]), 220.0);
            input = grid
                .row(ui, "Port", None, None, |ui| {
                    text_input(ui, &mut value, "", true)
                })
                .input;
            under.push(grid.below(ui, |ui| ui.checkbox(&mut checked, "Check")).rect);
            under.push(grid.error(ui, "Enter a whole number from 1 to 65535.").rect);
            under.push(grid.hint(ui, "A hint.").rect);
        });
        assert!(input.width() > 0.0, "{input:?}");
        for r in &under {
            assert!((r.left() - input.left()).abs() < 0.5, "{r:?} vs {input:?}");
            assert!(r.right() <= input.right() + 0.5, "{r:?} vs {input:?}");
        }
    }

    /// The tooltip of an icon-only button is its accessible name, not the icon's glyph.
    #[test]
    fn an_icon_only_button_is_named_by_its_tooltip() {
        let ctx = ctx(ThemePreference::Light);
        ctx.enable_accesskit();
        let mut out = ctx.run_ui(input(Vec::new()), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                icon_only_button(ui, Icon::X, 13.0, "Close session");
            });
        });
        out.textures_delta.clear();
        let update = out
            .platform_output
            .accesskit_update
            .as_ref()
            .expect("accesskit on");
        let buttons: Vec<_> = update
            .nodes
            .iter()
            .filter(|(_, n)| n.role() == egui::Role::Button)
            .map(|(_, n)| n.label().map(str::to_owned))
            .collect();
        assert_eq!(buttons, vec![Some("Close session".to_owned())]);
    }

    #[test]
    fn icon_button_has_a_tooltip_and_minimum_size() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None);
        let mut size = egui::Vec2::ZERO;
        let _ = crate::test_support::run_frame(&ctx, |ui| {
            let r = icon_only_button(ui, Icon::X, 15.0, "Settings");
            size = r.rect.size();
        });
        assert!(size.x >= 15.0 && size.y >= 15.0, "{size:?}");
    }

    /// An icon-only button (small and medium icon) is as tall as egui's text buttons, Latin or
    /// Hangul, with or without an icon, whatever the minimum widget height (egui's 20, or a
    /// product's 22) and the pixel scale; and that height is exactly `text_button_height`. At
    /// scales like 1.25 and 1.5 the text row rounded to a pixel is off egui's 1/32 point grid, so
    /// these cases check that the height follows egui's rounding of the row.
    #[test]
    fn an_icon_only_button_is_as_tall_as_a_text_button() {
        for theme in [ThemePreference::Light, ThemePreference::Dark] {
            for interact_y in [20.0, 22.0] {
                for ppp in [1.0, 1.25, 1.5, 2.0] {
                    let ctx = ctx(theme);
                    ctx.all_styles_mut(|s| s.spacing.interact_size.y = interact_y);
                    ctx.set_pixels_per_point(ppp);
                    let (mut texts, mut icons, mut want) = (Vec::new(), Vec::new(), 0.0);
                    run(&ctx, Vec::new(), |ui| {
                        texts.clear();
                        icons.clear();
                        ui.horizontal(|ui| {
                            texts.push(ui.button("Clear").rect.height());
                            texts.push(ui.button("지우기").rect.height());
                            let job = crate::icons::icon_label(ui, Icon::FolderOpen, 13.0, "저장");
                            texts.push(ui.button(job).rect.height());
                            texts.push(primary_button(ui, None, "Connect").rect.height());
                            for size in [ICON_SMALL, crate::icons::ICON_MEDIUM] {
                                let r = icon_only_button(ui, Icon::X, size, "Close");
                                icons.push(r.rect.height());
                            }
                        });
                        want = text_button_height(ui);
                    });
                    let case = format!("{theme:?} {interact_y} {ppp}");
                    for h in texts.iter().chain(&icons) {
                        assert!(*h == want, "{case}: {texts:?} {icons:?}, want {want}");
                    }
                }
            }
        }
    }

    /// At rest an icon-only button has no background and no border: only its glyph is drawn.
    #[test]
    fn an_icon_only_button_has_no_frame_at_rest() {
        for theme in [ThemePreference::Light, ThemePreference::Dark] {
            let ctx = ctx(theme);
            let mut rect = Rect::NOTHING;
            let out = run_out(&ctx, Vec::new(), |ui| {
                rect = icon_only_button(ui, Icon::X, ICON_SMALL, "Close").rect;
            });
            let framed: Vec<_> = shapes(&out)
                .into_iter()
                .filter(|s| match s {
                    egui::Shape::Rect(r) => {
                        let visible_stroke = r.stroke.width > 0.0 && r.stroke.color.a() > 0;
                        rect.expand(1.0).contains_rect(r.rect) && (r.fill.a() > 0 || visible_stroke)
                    }
                    _ => false,
                })
                .collect();
            assert!(framed.is_empty(), "{theme:?} {rect:?}: {framed:?}");
        }
    }

    #[test]
    fn a_notice_band_fills_the_width_and_holds_a_button() {
        for theme in [ThemePreference::Dark, ThemePreference::Light] {
            let ctx = ctx(theme);
            for kind in [NoticeKind::Warning, NoticeKind::Info] {
                let mut band = Rect::NOTHING;
                let mut width = 0.0;
                let mut ran = false;
                run(&ctx, Vec::new(), |ui| {
                    width = ui.available_width();
                    band = notice_band(ui, kind, "Needs administrator rights.", |ui| {
                        ran = true;
                        primary_button(ui, None, "Restart as administrator");
                    })
                    .response
                    .rect;
                });
                assert!(ran);
                assert!((band.width() - width).abs() < 1.0, "{band:?} vs {width}");
            }
        }
    }

    #[test]
    fn colors_follow_the_design() {
        let mut bg = Vec::new();
        for theme in [ThemePreference::Light, ThemePreference::Dark] {
            run(&ctx(theme), Vec::new(), |ui| bg.push(selected_row_bg(ui)));
        }
        assert_eq!(bg[0], Color32::from_rgb(0xEF, 0xF6, 0xFF));
        assert_eq!(bg[1], Color32::from_rgb(0x17, 0x25, 0x54));
        let all = [
            StateColor::Green,
            StateColor::Yellow,
            StateColor::Red,
            StateColor::Gray,
        ]
        .map(state_color);
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert_ne!(a, b);
            }
        }
        let g = state_color(StateColor::Green);
        assert!(g.g() > g.r() && g.g() > g.b(), "green: {g:?}");
    }

    /// A state dot is a filled circle in the state colour, centred in its square.
    #[test]
    fn a_state_dot_is_a_circle_of_the_state_colour() {
        let ctx = ctx(ThemePreference::Light);
        for state in [
            StateColor::Green,
            StateColor::Yellow,
            StateColor::Red,
            StateColor::Gray,
        ] {
            let mut rect = Rect::NOTHING;
            let out = run_out(&ctx, Vec::new(), |ui| rect = paint_dot(ui, state).rect);
            assert_eq!(rect.size(), vec2(DOT_SIDE, DOT_SIDE));
            let circles: Vec<_> = shapes(&out)
                .into_iter()
                .filter_map(|s| match s {
                    egui::Shape::Circle(c) => Some(c),
                    _ => None,
                })
                .collect();
            assert_eq!(circles.len(), 1, "{state:?}");
            assert_eq!(circles[0].fill, state_color(state));
            assert_eq!(circles[0].center, rect.center());
            assert!((circles[0].radius - DOT_SIDE * 0.4).abs() < 1e-6);
        }
    }

    /// In a grid with a unit column, the inputs with a unit and those without end on one line,
    /// and every unit starts on one line after them.
    #[test]
    fn unit_fields_end_on_one_line() {
        let ctx = ctx(ThemePreference::Light);
        let mut fields = Vec::new();
        let mut units = Vec::new();
        let mut values = [String::from("5000"), String::from("60"), String::new()];
        run(&ctx, Vec::new(), |ui| {
            let labels = ["Port", "Connect timeout", "Payload"];
            let unit_w = FormGrid::unit_width_for(ui, &["ms", "bytes"]);
            let grid =
                FormGrid::new(FormGrid::label_width_for(ui, &labels), 220.0).unit_column(unit_w);
            let [a, b, c] = &mut values;
            let rows = [
                grid.row(ui, labels[0], None, None, |ui| text_input(ui, a, "", false)),
                grid.row(ui, labels[1], None, Some("ms"), |ui| {
                    text_input(ui, b, "", false)
                }),
                grid.row(ui, labels[2], None, Some("bytes"), |ui| {
                    text_input(ui, c, "", true)
                }),
            ];
            for r in rows {
                fields.push(r.inner.rect);
                units.push(r.unit.expect("a unit column"));
            }
        });
        for f in &fields {
            assert!((f.right() - fields[0].right()).abs() < 0.5, "{fields:?}");
            assert!((f.left() - fields[0].left()).abs() < 0.5, "{fields:?}");
        }
        for u in &units {
            assert!((u.left() - units[0].left()).abs() < 0.5, "{units:?}");
            assert!(u.left() >= fields[0].right(), "after the inputs: {units:?}");
        }
    }

    /// The values of a facts grid start on one line whatever the name, and a long value wraps
    /// within the value column (its lines start on the same line); names keep the normal colour,
    /// values are strong, and a subheading starts at the name column.
    #[test]
    fn values_start_on_one_line_and_wrap_in_their_column() {
        let ctx = ctx(ThemePreference::Light);
        let mut rows = Vec::new();
        let mut grid_left = 0.0;
        let long = "A long value that does not fit on one line of the value column and goes on \
                    under itself";
        let out = run_out(&ctx, Vec::new(), |ui| {
            grid_left = ui.cursor().left();
            let names = ["Licence", "Data folder", "A rather long name"];
            let grid = FactsGrid::new(FactsGrid::name_width_for(ui, &names), 200.0);
            grid.heading(ui, "About");
            rows.push(grid.text_row(ui, names[0], "MIT OR Apache-2.0").value);
            let folder = "C:\\Users\\someone\\AppData\\Roaming\\com.example.worker";
            rows.push(grid.path_row(ui, names[1], folder).value);
            rows.push(grid.text_row(ui, names[2], long).value);
        });
        for r in &rows {
            assert!((r.left() - rows[0].left()).abs() < 0.5, "{rows:?}");
            assert!(r.width() <= 200.5, "{r:?}");
        }
        assert!(rows[0].left() > grid_left);
        let texts: Vec<_> = shapes(&out)
            .into_iter()
            .filter_map(|s| match s {
                egui::Shape::Text(t) => Some(t),
                _ => None,
            })
            .collect();
        let value = texts
            .iter()
            .find(|t| t.galley.text() == long)
            .expect("drawn");
        assert!(value.galley.rows.len() >= 2, "it wraps");
        let r = laid_out(value);
        assert!(
            r.left() >= rows[2].left() - 0.5 && r.right() <= rows[2].right() + 0.5,
            "{r:?}"
        );
        let visuals = ctx.style_of(egui::Theme::Light).visuals.clone();
        let value_color = value.galley.job.sections[0].format.color;
        assert_eq!(value_color, visuals.strong_text_color(), "strong");
        let name = texts
            .iter()
            .find(|t| t.galley.text() == "Licence")
            .expect("drawn");
        assert_eq!(name.fallback_color, visuals.text_color());
        let heading = texts
            .iter()
            .find(|t| t.galley.text() == "About")
            .expect("drawn");
        assert!(
            (heading.pos.x - grid_left).abs() < 0.5,
            "from the name column"
        );
    }

    /// The check box and its label are one widget, with nothing drawn between the box and the
    /// label.
    #[test]
    fn nothing_between_the_box_and_its_label() {
        let ctx = ctx(ThemePreference::Light);
        ctx.enable_accesskit();
        let mut on = true;
        let mut got = None;
        let mut out = ctx.run_ui(input(Vec::new()), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let g = checkbox_group(ui, &mut on, "Repeat", |ui| {
                    ui.label("every");
                });
                got = Some((g.checkbox.rect, g.dependents));
            });
        });
        out.textures_delta.clear();
        let (checkbox, dependents) = got.unwrap();
        let update = out
            .platform_output
            .accesskit_update
            .as_ref()
            .expect("accesskit on");
        let boxes: Vec<_> = update
            .nodes
            .iter()
            .filter(|(_, n)| n.role() == egui::Role::CheckBox)
            .map(|(_, n)| n.label().map(str::to_owned))
            .collect();
        assert_eq!(boxes, [Some("Repeat".to_owned())]);
        // Inside the widget: its box, its tick and its label only.
        let inside: Vec<_> = shapes(&out)
            .into_iter()
            .filter(|s| checkbox.expand(0.5).contains_rect(place_of(s)))
            .collect();
        let texts: Vec<String> = inside
            .iter()
            .filter_map(|s| match s {
                egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
                _ => None,
            })
            .collect();
        assert_eq!(texts, ["Repeat"], "{inside:?}");
        assert!(
            dependents.left() >= checkbox.right(),
            "the dependents come after it"
        );
    }

    /// While the box is off, its dependents stay where they are, disabled and dimmed; on, they
    /// are enabled.
    #[test]
    fn dependents_dim_and_stay() {
        let ctx = ctx(ThemePreference::Light);
        let mut seen = Vec::new();
        for on in [true, false] {
            let mut checked = on;
            let mut got = None;
            let out = run_out(&ctx, Vec::new(), |ui| {
                let g = checkbox_group(ui, &mut checked, "Repeat", |ui| ui.button("Interval"));
                got = Some((g.inner.rect, g.inner.enabled()));
            });
            let (rect, enabled) = got.unwrap();
            let color = shapes(&out)
                .into_iter()
                .find_map(|s| match s {
                    egui::Shape::Text(t) if t.galley.text() == "Interval" => Some(t.fallback_color),
                    _ => None,
                })
                .expect("drawn either way");
            seen.push((rect, enabled, color));
        }
        let (on, off) = (seen[0], seen[1]);
        assert!(on.1 && !off.1, "enabled only while on");
        assert_eq!(on.0, off.0, "it stays where it is");
        assert!(
            off.2.a() < on.2.a(),
            "dimmed while off: {:?} vs {:?}",
            off.2,
            on.2
        );
    }

    /// An information band is folded: its long text is cut to one line, with a chevron before
    /// it; a click on the text unfolds it. A short text has no chevron. A warning band is never
    /// folded.
    #[test]
    fn an_information_band_is_folded_to_one_line() {
        let ctx = ctx(ThemePreference::Light);
        let long = "Packets of other programs are captured too, and the capture filter decides \
                    which ones are kept in the log of this session.";
        let frame = |kind: NoticeKind, text: &str, events: Vec<egui::Event>| {
            run_out(&ctx, events, |ui| {
                ui.allocate_ui_with_layout(
                    vec2(400.0, 300.0),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        notice_band(ui, kind, text, |_| ());
                    },
                );
            })
        };
        let galley = |out: &egui::FullOutput, text: &str| {
            shapes(out).into_iter().find_map(|s| match s {
                egui::Shape::Text(t) if t.galley.text().starts_with(&text[..20]) => {
                    Some((t.galley.clone(), laid_out(&t)))
                }
                _ => None,
            })
        };
        let chevrons = |out: &egui::FullOutput| -> Vec<char> {
            shapes(out)
                .into_iter()
                .filter_map(|s| match s {
                    egui::Shape::Text(t) => t.galley.text().chars().next(),
                    _ => None,
                })
                .filter(|c| [Icon::ChevronRight.char(), Icon::ChevronDown.char()].contains(c))
                .collect()
        };
        let out = frame(NoticeKind::Info, long, Vec::new());
        let (g, rect) = galley(&out, long).expect("drawn");
        assert_eq!(g.rows.len(), 1, "one line");
        assert!(g.elided, "cut with …");
        assert_eq!(chevrons(&out), [Icon::ChevronRight.char()]);
        for pressed in [true, false] {
            frame(NoticeKind::Info, long, click_at(rect.center(), pressed));
        }
        let out = frame(NoticeKind::Info, long, Vec::new());
        let (g, _) = galley(&out, long).expect("drawn");
        assert!(g.rows.len() >= 2 && !g.elided, "unfolded: the whole text");
        assert_eq!(chevrons(&out), [Icon::ChevronDown.char()]);

        let out = frame(NoticeKind::Info, "Good to know.", Vec::new());
        assert!(chevrons(&out).is_empty(), "a short text has no chevron");
        let out = frame(NoticeKind::Warning, long, Vec::new());
        let (g, _) = galley(&out, long).expect("drawn");
        assert!(
            g.rows.len() >= 2 && !g.elided,
            "a warning shows its whole text"
        );
        assert!(chevrons(&out).is_empty());
    }
}
