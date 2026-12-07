//! A fold: a header that shows or hides what is under it. The header starts with a lucide chevron
//! ([`Icon::ChevronRight`] while folded, [`Icon::ChevronDown`] while open) in the colour of the
//! header text; egui's own collapsing triangle is not used.
//!
//! The open state is kept in egui memory, like egui's `CollapsingHeader`, so a fold stays as the
//! user left it.

use std::hash::Hash;

use egui::collapsing_header::CollapsingState;
use egui::{Id, Response, Sense, Ui, UiBuilder, WidgetInfo, WidgetText};

use crate::icons::{ICON_SMALL, Icon, icon_text};

/// The chevron of a fold: down while open, right while folded.
pub fn fold_icon(open: bool) -> Icon {
    if open {
        Icon::ChevronDown
    } else {
        Icon::ChevronRight
    }
}

/// A header and the content it folds. Build it with [`Fold::new`] and the setters, then
/// [`Fold::show`] or [`Fold::show_unindented`].
pub struct Fold {
    text: WidgetText,
    id_salt: Option<Id>,
    default_open: bool,
    open: Option<bool>,
}

/// What a [`Fold`] drew.
pub struct FoldResponse<R> {
    /// The header: chevron and text. A click on it folds or unfolds.
    pub header: Response,
    /// What the body returned, when it was drawn (open, or still closing).
    pub body: Option<R>,
    /// Whether the fold is open now (after this frame's click, if any).
    pub open: bool,
}

impl Fold {
    /// A fold with `text` as its header, folded at first.
    pub fn new(text: impl Into<WidgetText>) -> Self {
        Fold {
            text: text.into(),
            id_salt: None,
            default_open: false,
            open: None,
        }
    }

    /// What tells this fold apart from others in the same `Ui` (default: the header text).
    pub fn id_salt(mut self, id_salt: impl Hash + std::fmt::Debug) -> Self {
        self.id_salt = Some(Id::unique(id_salt));
        self
    }

    /// Open the first time it is shown.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// `Some(open)`: set the state now (e.g. keep it open while it holds an error); `None`: leave
    /// it to the user.
    pub fn open(mut self, open: Option<bool>) -> Self {
        self.open = open;
        self
    }

    /// The header, then the body indented under it while open.
    pub fn show<R>(self, ui: &mut Ui, add_body: impl FnOnce(&mut Ui) -> R) -> FoldResponse<R> {
        self.show_dyn(ui, true, add_body)
    }

    /// The header, then the body (not indented) under it while open.
    pub fn show_unindented<R>(
        self,
        ui: &mut Ui,
        add_body: impl FnOnce(&mut Ui) -> R,
    ) -> FoldResponse<R> {
        self.show_dyn(ui, false, add_body)
    }

    fn show_dyn<R>(
        self,
        ui: &mut Ui,
        indent: bool,
        add_body: impl FnOnce(&mut Ui) -> R,
    ) -> FoldResponse<R> {
        let salt = self.id_salt.unwrap_or_else(|| Id::unique(self.text.text()));
        let id = ui.make_persistent_id(salt);
        let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, self.default_open);
        if let Some(open) = self.open {
            state.set_open(open);
        }
        let header = fold_header(ui, id, state.is_open(), self.text);
        if header.clicked() {
            state.toggle(ui);
        }
        let open = state.is_open();
        let body = if indent {
            state.show_body_indented(&header, ui, add_body)
        } else {
            state.show_body_unindented(ui, add_body)
        };
        FoldResponse {
            header,
            body: body.map(|b| b.inner),
            open,
        }
    }
}

/// The header row of a fold: the chevron, then the text, both in the label colour. The whole row
/// takes the click.
fn fold_header(ui: &mut Ui, id: Id, open: bool, text: WidgetText) -> Response {
    let label = text.text().to_owned();
    let builder = UiBuilder::new()
        .id_salt(id.with("header"))
        .sense(Sense::click());
    let response = ui
        .scope_builder(builder, |ui| {
            ui.horizontal(|ui| {
                let color = ui.visuals().text_color();
                let chevron = icon_text(fold_icon(open), ICON_SMALL).color(color);
                ui.add(egui::Label::new(chevron).selectable(false));
                ui.add(egui::Label::new(text).selectable(false));
            });
        })
        .response;
    let enabled = response.enabled();
    response.widget_info(|| WidgetInfo::labeled(egui::Role::DisclosureTriangle, enabled, &label));
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fonts::{self, ICON_FAMILY};
    use crate::test_support::run_frame;

    fn ctx() -> egui::Context {
        let ctx = egui::Context::default();
        fonts::install(&ctx, None);
        ctx
    }

    /// The icon glyphs drawn, and whether any filled polygon (egui's triangle) was painted.
    fn drawn(out: &egui::FullOutput) -> (Vec<char>, bool) {
        let mut glyphs = Vec::new();
        let mut polygon = false;
        fn walk(s: &egui::Shape, glyphs: &mut Vec<char>, polygon: &mut bool) {
            match s {
                egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, glyphs, polygon)),
                egui::Shape::Path(_) => *polygon = true,
                egui::Shape::Text(t) => {
                    for section in &t.galley.job.sections {
                        if section.format.font_id.family
                            == egui::FontFamily::Name(ICON_FAMILY.into())
                        {
                            let r = section.byte_range.start.0..section.byte_range.end.0;
                            glyphs.extend(t.galley.job.text[r].chars());
                        }
                    }
                }
                _ => {}
            }
        }
        for c in &out.shapes {
            walk(&c.shape, &mut glyphs, &mut polygon);
        }
        (glyphs, polygon)
    }

    /// Folded, the header has a chevron pointing right and the body is not drawn; a click on the
    /// chevron opens it, with a chevron pointing down. No egui triangle is painted.
    #[test]
    fn a_fold_draws_a_chevron_and_opens_on_a_click() {
        let ctx = ctx();
        let frame = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let (mut header, mut body) = (egui::Rect::NOTHING, false);
            let mut out = ctx.run_ui(input, |ui| {
                let r = Fold::new("Advanced").show(ui, |ui| {
                    ui.label("Inside");
                });
                header = r.header.rect;
                body = r.body.is_some();
            });
            out.textures_delta.clear();
            (out, body, header)
        };
        let (out, body, header) = frame(Vec::new());
        assert!(!body, "folded at first");
        let (glyphs, polygon) = drawn(&out);
        assert_eq!(glyphs, [Icon::ChevronRight.char()]);
        assert!(!polygon, "no painted triangle");
        // On the chevron, at the left of the header.
        let at = egui::pos2(header.left() + 6.0, header.center().y);
        for pressed in [true, false] {
            frame(vec![
                egui::Event::PointerMoved(at),
                egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ]);
        }
        let mut last = None;
        for _ in 0..20 {
            last = Some(frame(Vec::new()));
        }
        let (out, body, _) = last.unwrap();
        assert!(body, "open after the click");
        let (glyphs, polygon) = drawn(&out);
        assert_eq!(glyphs, [Icon::ChevronDown.char()]);
        assert!(!polygon);
    }

    /// `open(Some(true))` opens it whatever the user did; `default_open` is only the start.
    #[test]
    fn open_overrides_and_default_open_starts() {
        let ctx = ctx();
        let mut got = (false, false);
        let _ = run_frame(&ctx, |ui| {
            got.0 = Fold::new("A").default_open(true).show(ui, |_| ()).open;
            got.1 = Fold::new("B")
                .open(Some(true))
                .show_unindented(ui, |_| ())
                .open;
        });
        assert_eq!(got, (true, true));
    }
}
