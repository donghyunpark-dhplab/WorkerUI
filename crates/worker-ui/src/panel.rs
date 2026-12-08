//! The side panel at the left ([`SidePanel::show`]) or the right ([`SidePanel::show_right`]) of
//! the window. It can be dragged between a least and a largest width. In an app window narrower
//! than [`SidePanel::fold_below`] it starts folded to a thin strip with a show button (a lucide
//! chevron pointing into the window: chevron-right at the left, chevron-left at the right); open,
//! its head has the title and a hide button (the chevron pointing out). What the user picks is kept while the window stays on the same side of that
//! width. The product draws the panel's contents.

use std::hash::Hash;

use egui::{Context, Id, Rect, Response, RichText, Ui, WidgetText};

use crate::icons::{ICON_SMALL, Icon, icon_text};
use crate::widgets::icon_only_button;

/// The widths of a side panel and the app width under which it starts folded.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidePanel {
    pub min_width: f32,
    pub max_width: f32,
    pub default_width: f32,
    /// In an app window narrower than this the panel starts folded.
    pub fold_below: f32,
}

impl Default for SidePanel {
    fn default() -> Self {
        SidePanel {
            min_width: 200.0,
            max_width: 360.0,
            default_width: 260.0,
            fold_below: 900.0,
        }
    }
}

/// The texts of a side panel, in the product's language.
#[derive(Clone, Copy, Debug)]
pub struct PanelTexts<'a> {
    /// The panel's title, at the left of its head (strong, cut with "…").
    pub title: &'a str,
    /// Tooltip and accessible name of the hide button.
    pub hide: &'a str,
    /// Tooltip and accessible name of the show button.
    pub show: &'a str,
}

/// What a side panel drew.
pub struct PanelResponse<R> {
    /// Whether the panel is open (after this frame's click, if any).
    pub open: bool,
    /// The panel, or the folded strip.
    pub rect: Rect,
    /// What the contents returned, when the panel was open.
    pub inner: Option<R>,
}

/// The user's last pick, and on which side of `fold_below` the window was then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Fold {
    open: bool,
    narrow: bool,
}

impl SidePanel {
    fn is_narrow(&self, window_w: f32) -> bool {
        window_w < self.fold_below
    }

    /// Whether the panel is open in an app window `window_w` wide: the user's pick while the
    /// window stays on the side of `fold_below` it was picked on, otherwise open unless narrow.
    pub fn is_open(&self, ctx: &Context, id: Id, window_w: f32) -> bool {
        let narrow = self.is_narrow(window_w);
        match ctx.data(|d| d.get_temp::<Fold>(id)) {
            Some(f) if f.narrow == narrow => f.open,
            _ => !narrow,
        }
    }

    /// Whether the panel shown with `id_salt` (the same value passed to [`SidePanel::show`]) is
    /// open in an app window `window_w` wide. Lets a screen without the panel lay itself out like
    /// one with it (for example the rows of a toolbar), without knowing the panel's ids.
    pub fn is_open_for(
        &self,
        ctx: &Context,
        id_salt: impl Hash + std::fmt::Debug,
        window_w: f32,
    ) -> bool {
        self.is_open(ctx, fold_id(id_salt), window_w)
    }

    /// The width the folded strip takes in `ui`: the show button and the strip's inner margin on
    /// both sides, and 1 more. The open panel's width is the user's; it is the `rect` of
    /// [`PanelResponse`].
    pub fn folded_width(ui: &Ui) -> f32 {
        fold_button_width(ui) + 2.0 * f32::from(FOLDED_MARGIN) + 1.0
    }

    fn set_open(&self, ctx: &Context, id: Id, open: bool) {
        let narrow = self.is_narrow(ctx.content_rect().width());
        ctx.data_mut(|d| d.insert_temp(id, Fold { open, narrow }));
    }

    /// Shows the panel at the left of `ui` (draw it before the central panel): open, its head
    /// (title and hide button) and then `add_contents`; folded, a thin strip with the show button.
    pub fn show<R>(
        &self,
        ui: &mut Ui,
        id_salt: impl Hash + std::fmt::Debug,
        texts: &PanelTexts<'_>,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> PanelResponse<R> {
        self.show_on(Side::Left, ui, id_salt, texts, add_contents)
    }

    /// [`SidePanel::show`] at the right of `ui` (draw it before the central panel): for details of
    /// what is selected in the central panel. The hide button points right, the show button left.
    pub fn show_right<R>(
        &self,
        ui: &mut Ui,
        id_salt: impl Hash + std::fmt::Debug,
        texts: &PanelTexts<'_>,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> PanelResponse<R> {
        self.show_on(Side::Right, ui, id_salt, texts, add_contents)
    }

    fn show_on<R>(
        &self,
        side: Side,
        ui: &mut Ui,
        id_salt: impl Hash + std::fmt::Debug,
        texts: &PanelTexts<'_>,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> PanelResponse<R> {
        let id = panel_id(id_salt);
        let fold_id = id.with("fold");
        let ctx = ui.ctx().clone();
        if self.is_open(&ctx, fold_id, ctx.content_rect().width()) {
            let mut hide = false;
            let shown = side
                .panel(id.with("open"))
                .resizable(true)
                .default_size(self.default_width)
                .size_range(self.min_width..=self.max_width)
                .show(ui, |ui| {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            hide = fold_button(ui, side.hide_icon(), texts.hide).clicked();
                            ui.with_layout(
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.add(
                                        egui::Label::new(RichText::new(texts.title).strong())
                                            .truncate(),
                                    );
                                },
                            );
                        });
                    });
                    ui.add_space(2.0);
                    add_contents(ui)
                });
            if hide {
                self.set_open(&ctx, fold_id, false);
            }
            PanelResponse {
                open: !hide,
                rect: shown.response.rect,
                inner: Some(shown.inner),
            }
        } else {
            let frame = egui::Frame::side_top_panel(ui.style()).inner_margin(FOLDED_MARGIN);
            let mut show = false;
            let shown = side
                .panel(id.with("folded"))
                .resizable(false)
                .frame(frame)
                .exact_size(Self::folded_width(ui))
                .show(ui, |ui| {
                    ui.add_space(4.0);
                    show = fold_button(ui, side.show_icon(), texts.show).clicked();
                });
            if show {
                self.set_open(&ctx, fold_id, true);
            }
            PanelResponse {
                open: show,
                rect: shown.response.rect,
                inner: None,
            }
        }
    }
}

/// The edge of the window a panel is at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Left,
    Right,
}

impl Side {
    fn panel(self, id: Id) -> egui::Panel {
        match self {
            Side::Left => egui::Panel::left(id),
            Side::Right => egui::Panel::right(id),
        }
    }

    /// The hide button's chevron, pointing out of the window.
    fn hide_icon(self) -> Icon {
        match self {
            Side::Left => Icon::ChevronLeft,
            Side::Right => Icon::ChevronRight,
        }
    }

    /// The show button's chevron, pointing into the window.
    fn show_icon(self) -> Icon {
        match self {
            Side::Left => Icon::ChevronRight,
            Side::Right => Icon::ChevronLeft,
        }
    }
}

/// The inner margin of the folded strip, on each side.
const FOLDED_MARGIN: i8 = 4;

/// The id of the panel shown with `id_salt`.
fn panel_id(id_salt: impl Hash + std::fmt::Debug) -> Id {
    Id::unique(("worker-ui-panel", id_salt))
}

/// The id under which the user's fold pick of the panel shown with `id_salt` is kept.
fn fold_id(id_salt: impl Hash + std::fmt::Debug) -> Id {
    panel_id(id_salt).with("fold")
}

/// The hide or show button: an icon-only button with the chevron.
fn fold_button(ui: &mut Ui, icon: Icon, tooltip: &str) -> Response {
    icon_only_button(ui, icon, ICON_SMALL, tooltip)
}

/// The width of the fold button, as `icon_only_button` sizes it.
fn fold_button_width(ui: &Ui) -> f32 {
    let pad = ui.spacing().button_padding;
    let glyph = WidgetText::from(icon_text(Icon::ChevronRight, ICON_SMALL))
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::TextStyle::Button,
        )
        .size()
        .x;
    (glyph + 2.0 * pad.x).max(ICON_SMALL + 2.0 * pad.y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fonts::ICON_FAMILY;
    use crate::theme::{self, TEST_ACCENT};
    use egui::{Event, Modifiers, PointerButton, Pos2, vec2};

    const TEXTS: PanelTexts<'static> = PanelTexts {
        title: "Connections",
        hide: "Hide the panel",
        show: "Show the panel",
    };

    fn ctx() -> Context {
        let ctx = Context::default();
        crate::fonts::install(&ctx, None);
        theme::apply(&ctx, egui::ThemePreference::Light, TEST_ACCENT);
        ctx.enable_accesskit();
        ctx
    }

    /// One pass in an app window `w` wide: the output and the left edge of the central panel.
    fn frame(ctx: &Context, w: f32, events: Vec<Event>) -> (egui::FullOutput, f32) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, 720.0))),
            events,
            ..Default::default()
        };
        let mut left = 0.0;
        let mut out = ctx.run_ui(input, |ui| {
            SidePanel::default().show(ui, "conns", &TEXTS, |ui| {
                ui.label("Statistics");
            });
            left = egui::CentralPanel::default()
                .show(ui, |_| {})
                .response
                .rect
                .left();
        });
        out.textures_delta.clear();
        (out, left)
    }

    fn settled(ctx: &Context, w: f32) -> (egui::FullOutput, f32) {
        frame(ctx, w, Vec::new());
        frame(ctx, w, Vec::new())
    }

    /// The centre of the button named `name` in the accessibility tree.
    fn button(out: &egui::FullOutput, name: &str) -> Option<Pos2> {
        let update = out.platform_output.accesskit_update.as_ref()?;
        update.nodes.iter().find_map(|(_, n)| {
            (n.role() == egui::Role::Button && n.label() == Some(name)).then(|| {
                let b = n.bounds().unwrap();
                Pos2::new(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32)
            })
        })
    }

    fn click(ctx: &Context, w: f32, at: Pos2) -> (egui::FullOutput, f32) {
        for pressed in [true, false] {
            frame(
                ctx,
                w,
                vec![
                    Event::PointerMoved(at),
                    Event::PointerButton {
                        pos: at,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
        settled(ctx, w)
    }

    fn has_text(out: &egui::FullOutput, text: &str) -> bool {
        out.shapes
            .iter()
            .any(|c| matches!(&c.shape, egui::Shape::Text(t) if t.galley.text() == text))
    }

    /// The icon glyphs drawn, and whether a filled polygon was painted.
    fn icons(out: &egui::FullOutput) -> (Vec<char>, bool) {
        let mut glyphs = Vec::new();
        let mut polygon = false;
        for c in &out.shapes {
            match &c.shape {
                egui::Shape::Text(t)
                    if t.galley.job.sections[0].format.font_id.family
                        == egui::FontFamily::Name(ICON_FAMILY.into()) =>
                {
                    glyphs.extend(t.galley.text().chars());
                }
                egui::Shape::Path(_) => polygon = true,
                _ => {}
            }
        }
        (glyphs, polygon)
    }

    /// `is_open_for` answers for the panel shown with the same id salt, and `folded_width` is
    /// the width the folded strip takes (a screen without the panel can lay out like one with it).
    #[test]
    fn the_fold_state_and_the_folded_width_are_public() {
        let ctx = ctx();
        let panel = SidePanel::default();
        settled(&ctx, 1100.0);
        assert!(panel.is_open_for(&ctx, "conns", 1100.0));
        let (out, left) = settled(&ctx, 720.0);
        assert!(!panel.is_open_for(&ctx, "conns", 720.0));
        // Measured in another context, so this one keeps its pointer state for the click below.
        let mut folded = 0.0;
        let mut measured = super::tests::ctx().run_ui(egui::RawInput::default(), |ui| {
            folded = SidePanel::folded_width(ui);
        });
        measured.textures_delta.clear();
        assert!((left - folded).abs() <= 1.0, "strip {left} vs {folded}");
        // The user's pick: shown at 720 and asked for at 720.
        let p = button(&out, TEXTS.show).expect("show button");
        let (_, shown) = click(&ctx, 720.0, p);
        assert!(shown > panel.min_width, "shown after the click: {shown}");
        assert!(panel.is_open_for(&ctx, "conns", 720.0));
        // Another salt is another panel.
        assert!(!panel.is_open_for(&ctx, "other", 720.0));
    }

    /// Open at the default width in a wide window, folded in a narrow one; the user's pick is
    /// kept while the window stays on the same side. The buttons are lucide chevrons, left to
    /// hide and right to show, not painted triangles.
    #[test]
    fn the_panel_folds_in_a_narrow_window() {
        let ctx = ctx();
        let panel = SidePanel::default();
        let (out, left) = settled(&ctx, 1100.0);
        assert!(
            (left - panel.default_width).abs() <= 1.0,
            "open, default: {left}"
        );
        assert!(has_text(&out, "Statistics"));
        assert_eq!(icons(&out), (vec![Icon::ChevronLeft.char()], false));

        let (out, left) = settled(&ctx, 720.0);
        assert!(left < 40.0, "folded: {left}");
        assert!(!has_text(&out, "Statistics"));
        assert_eq!(icons(&out), (vec![Icon::ChevronRight.char()], false));

        // Show it at 720, and it stays shown at 760.
        let p = button(&out, TEXTS.show).expect("show button");
        let (out, left) = click(&ctx, 720.0, p);
        assert!((left - panel.default_width).abs() <= 1.0, "shown: {left}");
        assert!(has_text(&out, "Statistics"));
        let (_, left) = settled(&ctx, 760.0);
        assert!(left > panel.min_width, "kept: {left}");

        // At 1100 it is open; hide it there: hidden at 1100 and at 1200.
        let (out, _) = settled(&ctx, 1100.0);
        let p = button(&out, TEXTS.hide).expect("hide button");
        let (_, left) = click(&ctx, 1100.0, p);
        assert!(left < 40.0, "hidden: {left}");
        let (_, left) = settled(&ctx, 1200.0);
        assert!(left < 40.0, "kept hidden: {left}");
        assert!(panel.min_width < panel.default_width && panel.default_width < panel.max_width);
    }

    /// One pass with the panel at the right of an app window `w` wide: the output and the right
    /// edge of the central panel.
    fn right_frame(ctx: &Context, w: f32, events: Vec<Event>) -> (egui::FullOutput, f32) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, 720.0))),
            events,
            ..Default::default()
        };
        let mut right = 0.0;
        let mut out = ctx.run_ui(input, |ui| {
            SidePanel::default().show_right(ui, "details", &TEXTS, |ui| {
                ui.label("Statistics");
            });
            right = egui::CentralPanel::default()
                .show(ui, |_| {})
                .response
                .rect
                .right();
        });
        out.textures_delta.clear();
        (out, right)
    }

    /// At the right the panel works as at the left, mirrored: open at the default width in a wide
    /// window with the hide chevron pointing right, folded in a narrow one with the show chevron
    /// pointing left; the show button opens it.
    #[test]
    fn a_panel_at_the_right_mirrors_the_left_one() {
        let ctx = ctx();
        let panel = SidePanel::default();
        let settle = |w: f32| {
            right_frame(&ctx, w, Vec::new());
            right_frame(&ctx, w, Vec::new())
        };
        let (out, right) = settle(1100.0);
        assert!(
            (1100.0 - right - panel.default_width).abs() <= 1.0,
            "open, default: {right}"
        );
        assert!(has_text(&out, "Statistics"));
        assert_eq!(icons(&out), (vec![Icon::ChevronRight.char()], false));

        let (out, right) = settle(720.0);
        assert!(720.0 - right < 40.0, "folded: {right}");
        assert!(!has_text(&out, "Statistics"));
        assert_eq!(icons(&out), (vec![Icon::ChevronLeft.char()], false));

        let p = button(&out, TEXTS.show).expect("show button");
        assert!(p.x > right, "the strip is at the right: {p:?}");
        for pressed in [true, false] {
            right_frame(
                &ctx,
                720.0,
                vec![
                    Event::PointerMoved(p),
                    Event::PointerButton {
                        pos: p,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
        let (out, right) = settle(720.0);
        assert!(
            (720.0 - right - panel.default_width).abs() <= 1.0,
            "shown: {right}"
        );
        assert!(has_text(&out, "Statistics"));
    }
}
