//! The toggle button: a view state of a toolbar that the user turns on and off (e.g. auto-scroll,
//! pause, auto-refresh, a filter that hides or shows rows). It stands alone, unlike the cells of
//! a segment control, and is not a switch.
//!
//! - It is a button with an optional icon and a text. While on, it has the accent fill and the
//!   accent text ([`Accent::fill`], [`Accent::text`]), and the accent hover fill
//!   ([`Accent::hover`]) under the mouse: the same fills as a chosen segment cell. While off, it
//!   looks like a secondary button (egui's own `ui.button`): the same fill and the same border
//!   at rest (the theme's input border), and egui's hover frame under the mouse. A blocked one
//!   is drawn dimmed.
//! - It is as tall as the other buttons of a toolbar: egui's text button, the primary button and
//!   the icon-only button.
//! - The icon, the crate's [`Icon`](crate::icons::Icon) or a product's own ([`IconGlyph`]), is
//!   drawn at [`ICON_SMALL`] before the text, [`ICON_TEXT_GAP`] apart ([`icon_label`]).
//! - Every toggle button has a tooltip, even with a text, like every button of a toolbar. A
//!   blocked one says why instead.
//! - Its accessible name is its text, and it tells whether it is on (toggled).
//! - The caller keeps the state: the button returns its response, and a click (`clicked()`) asks
//!   for the other state.
//!
//! UI rules: BTN-1 (an off toggle button is a secondary button, not bare text), SEG-5 (toolbar view states are toggle buttons, not switches or segments; on is
//! `Accent.fill` with `Accent.text`, `Accent.hover` under the mouse, the fill of a chosen segment
//! cell; decision U-37 shares the part across the series), BTN-5 (decision U-32: every toolbar
//! button has a tooltip), BTN-4 (a blocked button says why in its tooltip).
//!
//! [`ICON_TEXT_GAP`]: crate::icons::ICON_TEXT_GAP
//! [`Accent::fill`]: crate::theme::Accent::fill
//! [`Accent::text`]: crate::theme::Accent::text
//! [`Accent::hover`]: crate::theme::Accent::hover

use egui::{Response, Ui, WidgetInfo, WidgetText};

use crate::icons::{Glyph, ICON_SMALL, IconGlyph, icon_label};
use crate::theme;

/// One toggle button. Build it with [`ToggleButton::new`] and the setters, and draw it with
/// [`toggle_button`].
#[derive(Clone, Copy, Debug)]
pub struct ToggleButton<'a> {
    /// Whether the view state is on: drawn with the accent.
    pub on: bool,
    /// The text after the icon; also the accessible name.
    pub text: &'a str,
    /// An icon before the text, as its glyph ([`IconGlyph::glyph`]); drawn from the icon family
    /// at [`ICON_SMALL`]. Set it with [`ToggleButton::icon`].
    pub icon: Option<char>,
    /// Shown on hover while the button can be used. Required: every toolbar button has one.
    pub tooltip: &'a str,
    /// Why the button cannot be used now: it is then disabled, and this is its tooltip.
    pub blocked: Option<&'a str>,
}

impl<'a> ToggleButton<'a> {
    pub fn new(on: bool, text: &'a str, tooltip: &'a str) -> Self {
        ToggleButton {
            on,
            text,
            icon: None,
            tooltip,
            blocked: None,
        }
    }

    pub fn icon(mut self, icon: impl IconGlyph) -> Self {
        self.icon = Some(icon.glyph());
        self
    }

    /// `Some(why)` blocks the button (disabled, `why` as its tooltip); `None` leaves it usable.
    pub fn blocked(mut self, why: Option<&'a str>) -> Self {
        self.blocked = why;
        self
    }
}

/// Draws a toggle button and returns its response; `clicked()` is true in the frame the user
/// asked for the other state. The accent comes from the theme ([`theme::palette_of`]).
pub fn toggle_button(ui: &mut Ui, button: ToggleButton<'_>) -> Response {
    let pal = theme::palette_of(ui);
    let label: WidgetText = match button.icon {
        Some(glyph) => icon_label(ui, Glyph(glyph), ICON_SMALL, button.text).into(),
        None => button.text.into(),
    };
    let enabled = button.blocked.is_none();
    let response = ui
        .scope(|ui| {
            // Hovered or pressed in the last pass, as egui styles its buttons: an "on" button
            // then takes the accent hover fill, like a chosen segment cell.
            let hot = enabled
                && ui
                    .ctx()
                    .read_response(ui.next_auto_id())
                    .is_some_and(|r| r.hovered() || r.is_pointer_button_down_on());
            let selection = &mut ui.visuals_mut().selection;
            selection.bg_fill = if hot {
                pal.accent_hover
            } else {
                pal.accent_fill
            };
            selection.stroke.color = pal.accent_text;
            // Off, it keeps the frame of a secondary button at rest (egui hides it for a
            // selectable button that is not selected).
            let widget = egui::Button::selectable(button.on, label).frame_when_inactive(true);
            ui.add_enabled(enabled, widget)
        })
        .inner;
    // The name is the text alone, without the icon's glyph.
    let (on, text) = (button.on, button.text);
    response.widget_info(|| WidgetInfo::selected(egui::Role::Button, enabled, on, text));
    match button.blocked {
        Some(why) => response.on_disabled_hover_text(why),
        None => response.on_hover_text(button.tooltip),
    }
}

#[cfg(test)]
mod tests {
    use egui::{Color32, Rect, ThemePreference, vec2};

    use super::*;
    use crate::icons::{ICON_MEDIUM, Icon};
    use crate::theme::TEST_ACCENT;
    use crate::toolbar::toolbar;
    use crate::widgets::{icon_only_button, primary_button};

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

    /// The toggle buttons of the tests: with and without an icon, Latin and Hangul texts.
    fn samples(on: bool) -> [ToggleButton<'static>; 4] {
        [
            ToggleButton::new(on, "Auto-scroll", "Scroll to new lines.").icon(Icon::Info),
            ToggleButton::new(on, "Hide fe80::/64", "Hide link-local routes."),
            ToggleButton::new(on, "자동 새로 고침", "2초마다 새로 고칩니다.").icon(Icon::Info),
            ToggleButton::new(
                on,
                "연결 끊긴 인터페이스 포함",
                "끊긴 인터페이스도 보입니다.",
            ),
        ]
    }

    /// While on, a toggle button is filled with the accent and its text is in the accent text
    /// colour; while off, at rest, it has no fill and no visible border, and its text is in the
    /// normal button text colour. So on and off are told apart without hovering.
    #[test]
    fn on_is_filled_with_the_accent_and_off_is_not() {
        for theme in [ThemePreference::Light, ThemePreference::Dark] {
            let ctx = ctx(theme);
            for on in [true, false] {
                for (i, sample) in samples(on).into_iter().enumerate() {
                    let mut got = (Rect::NOTHING, None, Color32::TRANSPARENT, None);
                    let out = run_out(&ctx, Vec::new(), |ui| {
                        let rect = toggle_button(ui, sample).rect;
                        let w = &ui.visuals().widgets.inactive;
                        let rest = (w.text_color(), w.weak_bg_fill, w.bg_stroke);
                        got = (rect, Some(theme::palette_of(ui)), rest.0, Some(rest));
                    });
                    let (rect, pal, rest_text, rest) = got;
                    let (_, rest_fill, rest_stroke) = rest.unwrap();
                    let pal = pal.unwrap();
                    let all = shapes(&out);
                    let framed: Vec<_> = all
                        .iter()
                        .filter_map(|s| match s {
                            egui::Shape::Rect(r) if rect.expand(1.0).contains_rect(r.rect) => {
                                Some(r.clone())
                            }
                            _ => None,
                        })
                        .collect();
                    let fills: Vec<Color32> = framed
                        .iter()
                        .map(|r| r.fill)
                        .filter(|f| f.a() > 0)
                        .collect();
                    let text = all.iter().find_map(|s| match s {
                        egui::Shape::Text(t) if t.galley.text().ends_with(sample.text) => {
                            Some(t.clone())
                        }
                        _ => None,
                    });
                    let text = text.expect("the text is drawn");
                    // The colour of each section, icon and text: a placeholder takes the colour
                    // the button gave.
                    let colors: Vec<Color32> = text
                        .galley
                        .job
                        .sections
                        .iter()
                        .map(|s| match s.format.color {
                            Color32::PLACEHOLDER => text.fallback_color,
                            c => c,
                        })
                        .collect();
                    assert!(!colors.is_empty(), "{theme:?} {on} {i}");
                    if on {
                        assert_eq!(fills, [pal.accent_fill], "{theme:?} {i}: {framed:?}");
                        for c in &colors {
                            assert_eq!(*c, pal.accent_text, "{theme:?} {i}");
                        }
                    } else {
                        assert_eq!(fills, [rest_fill], "{theme:?} {i}: {framed:?}");
                        let border: Vec<_> = framed
                            .iter()
                            .filter(|r| r.stroke.width > 0.0 && r.stroke.color.a() > 0)
                            .map(|r| r.stroke)
                            .collect();
                        assert_eq!(border, [rest_stroke], "{theme:?} {i}: {framed:?}");
                        for c in &colors {
                            assert_eq!(*c, rest_text, "{theme:?} {i}");
                            assert_ne!(*c, pal.accent_text, "{theme:?} {i}");
                        }
                    }
                }
            }
        }
    }

    /// An off toggle button is drawn like the secondary button (`ui.button`) beside it: the same
    /// fill and the same border, and the border stands out from the panel by 3:1 or more in both
    /// themes (WCAG 2.1, 1.4.11).
    #[test]
    fn an_off_toggle_button_looks_like_a_secondary_button() {
        use crate::test_support::contrast_ratio;
        for theme in [ThemePreference::Light, ThemePreference::Dark] {
            let ctx = ctx(theme);
            let mut rects = (Rect::NOTHING, Rect::NOTHING);
            let mut panel = Color32::TRANSPARENT;
            let out = run_out(&ctx, Vec::new(), |ui| {
                ui.horizontal(|ui| {
                    let a = toggle_button(ui, ToggleButton::new(false, "Pause", "Stop."));
                    let b = ui.button("Clear");
                    rects = (a.rect, b.rect);
                });
                panel = ui.visuals().panel_fill;
            });
            let look = |rect: Rect| -> (Vec<Color32>, Vec<egui::Stroke>) {
                let rs: Vec<_> = shapes(&out)
                    .into_iter()
                    .filter_map(|s| match s {
                        egui::Shape::Rect(r) if rect.expand(1.0).contains_rect(r.rect) => Some(r),
                        _ => None,
                    })
                    .collect();
                (
                    rs.iter().map(|r| r.fill).filter(|f| f.a() > 0).collect(),
                    rs.iter()
                        .map(|r| r.stroke)
                        .filter(|s| s.width > 0.0 && s.color.a() > 0)
                        .collect(),
                )
            };
            let (toggle, secondary) = (look(rects.0), look(rects.1));
            assert_eq!(toggle.0.len(), 1, "{theme:?}: {toggle:?}");
            assert_eq!(toggle.1.len(), 1, "{theme:?}: {toggle:?}");
            assert_eq!(toggle, secondary, "{theme:?}");
            let ratio = contrast_ratio(toggle.1[0].color, panel);
            assert!(
                ratio >= 3.0,
                "{theme:?}: border {ratio:.3} against the panel"
            );
            println!("{theme:?} border contrast {ratio:.3}");
        }
    }

    /// Every toggle button shows its tooltip on hover, on or off (every toolbar button has one).
    /// A blocked one is disabled, does not click, and shows why instead.
    #[test]
    fn a_toggle_button_always_has_a_tooltip() {
        let why = "Nothing is logged yet.";
        for on in [true, false] {
            for blocked in [None, Some(why)] {
                // A context of its own: egui holds tooltips back after a click until the pointer
                // moves.
                let ctx = ctx(ThemePreference::Light);
                ctx.all_styles_mut(|s| {
                    s.interaction.tooltip_delay = 0.0;
                    s.interaction.show_tooltips_only_when_still = false;
                });
                let button = ToggleButton::new(on, "Auto-scroll", "Scroll to new lines.")
                    .icon(Icon::Info)
                    .blocked(blocked);
                let frame = |events| {
                    let mut got = (Rect::NOTHING, true, false);
                    let out = run_out(&ctx, events, |ui| {
                        let r = toggle_button(ui, button);
                        got = (r.rect, r.enabled(), r.clicked());
                    });
                    (out, got)
                };
                let (_, (rect, enabled, _)) = frame(Vec::new());
                let at = rect.center();
                let mut out = frame(vec![egui::Event::PointerMoved(at)]).0;
                for _ in 0..2 {
                    out = frame(Vec::new()).0;
                }
                let shown = texts(&out);
                match blocked {
                    None => {
                        assert!(enabled, "{on}");
                        assert!(
                            shown.iter().any(|t| t == "Scroll to new lines."),
                            "{on}: {shown:?}"
                        );
                    }
                    Some(why) => {
                        assert!(!enabled, "{on}");
                        assert!(shown.iter().any(|t| t == why), "{on}: {shown:?}");
                        assert!(
                            !shown.iter().any(|t| t == "Scroll to new lines."),
                            "{on}: {shown:?}"
                        );
                        for pressed in [true, false] {
                            let (_, (_, _, clicked)) = frame(click_at(at, pressed));
                            assert!(!clicked, "{on}: a blocked button does not click");
                        }
                    }
                }
            }
        }
    }

    /// A click on a usable toggle button is returned once; the caller flips the state.
    #[test]
    fn a_click_asks_for_the_other_state() {
        let ctx = ctx(ThemePreference::Dark);
        let mut on = false;
        let frame = |events, on: &mut bool| {
            let mut rect = Rect::NOTHING;
            run_out(&ctx, events, |ui| {
                let r = toggle_button(ui, ToggleButton::new(*on, "Pause", "Stop the view."));
                if r.clicked() {
                    *on = !*on;
                }
                rect = r.rect;
            });
            rect
        };
        let at = frame(Vec::new(), &mut on).center();
        frame(click_at(at, true), &mut on);
        frame(click_at(at, false), &mut on);
        assert!(on, "one click turns it on");
        frame(click_at(at, true), &mut on);
        frame(click_at(at, false), &mut on);
        assert!(!on, "the next turns it off");
    }

    /// The accessible node is a button named by its text (not the icon's glyph) that tells
    /// whether it is on.
    #[test]
    fn a_toggle_button_is_named_by_its_text_and_tells_its_state() {
        let ctx = ctx(ThemePreference::Light);
        ctx.enable_accesskit();
        let mut out = ctx.run_ui(input(Vec::new()), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                toggle_button(
                    ui,
                    ToggleButton::new(true, "Auto-scroll", "Scroll.").icon(Icon::Info),
                );
                toggle_button(ui, ToggleButton::new(false, "Pause", "Stop."));
            });
        });
        out.textures_delta.clear();
        let update = out
            .platform_output
            .accesskit_update
            .as_ref()
            .expect("accesskit on");
        let mut buttons: Vec<_> = update
            .nodes
            .iter()
            .filter(|(_, n)| n.role() == egui::Role::Button)
            .map(|(_, n)| (n.label().map(str::to_owned), n.toggled()))
            .collect();
        buttons.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(
            buttons,
            vec![
                (
                    Some("Auto-scroll".to_owned()),
                    Some(egui::accesskit::Toggled::True)
                ),
                (
                    Some("Pause".to_owned()),
                    Some(egui::accesskit::Toggled::False)
                ),
            ]
        );
    }

    /// In one toolbar, a toggle button is as tall as the other buttons of the bar: a secondary
    /// button with text, one with an icon and text, the primary button and icon-only buttons
    /// (small and medium icon). On or off, with or without an icon, Latin or Hangul text, in both
    /// themes, with egui's minimum widget height and a product's taller one, at pixel scales that
    /// put the text row on and off egui's 1/32 point grid.
    #[test]
    fn a_toggle_button_is_as_tall_as_the_other_toolbar_buttons() {
        let cases = [20.0, 22.0]
            .into_iter()
            .flat_map(|interact_y| [1.0, 1.25, 1.5].map(|ppp| (interact_y, ppp)));
        for theme in [ThemePreference::Light, ThemePreference::Dark] {
            for (interact_y, ppp) in cases.clone() {
                let ctx = ctx(theme);
                ctx.all_styles_mut(|s| s.spacing.interact_size.y = interact_y);
                ctx.set_pixels_per_point(ppp);
                let mut toggles = Vec::new();
                let mut others = Vec::new();
                // A few passes: the toolbar lays out from the sizes of the last pass.
                for _ in 0..3 {
                    toggles.clear();
                    others.clear();
                    run_out(&ctx, Vec::new(), |ui| {
                        let left = [false; 8];
                        let right = [false; 5];
                        toolbar(ui, "bar", &left, &right, |ui, block, i| match block {
                            crate::toolbar::Block::Left => {
                                let on = i < 4;
                                let r = toggle_button(ui, samples(on)[i % 4]);
                                toggles.push((on, i, r.rect.height()));
                            }
                            crate::toolbar::Block::Right => {
                                let r = match i {
                                    0 => ui.button("Clear"),
                                    1 => {
                                        let job =
                                            icon_label(ui, Icon::FolderOpen, ICON_SMALL, "저장");
                                        ui.button(job)
                                    }
                                    2 => primary_button(ui, None, "Connect"),
                                    3 => icon_only_button(ui, Icon::Info, ICON_MEDIUM, "About"),
                                    _ => icon_only_button(ui, Icon::X, ICON_SMALL, "Close"),
                                };
                                others.push((i, r.rect.height()));
                            }
                        });
                    });
                }
                let case = format!("{theme:?} {interact_y} {ppp}");
                assert_eq!(toggles.len(), 8, "{case}");
                assert_eq!(others.len(), 5, "{case}");
                let reference = others[0].1;
                for (i, h) in &others {
                    assert!(
                        (h - reference).abs() < 0.01,
                        "{case}: button {i} is {h}, not {reference}: {others:?}"
                    );
                }
                for (on, i, h) in &toggles {
                    assert!(
                        (h - reference).abs() < 0.01,
                        "{case}: toggle {i} ({on}) is {h}, the buttons {reference}: {toggles:?}"
                    );
                }
            }
        }
    }

    /// Under the mouse, an "on" toggle button takes the accent hover fill (like a chosen segment
    /// cell); an "off" one keeps egui's hover fill, not an accent colour.
    #[test]
    fn an_on_toggle_button_takes_the_accent_hover_fill_under_the_mouse() {
        for theme in [ThemePreference::Light, ThemePreference::Dark] {
            for on in [true, false] {
                let ctx = ctx(theme);
                let button = ToggleButton::new(on, "Auto-scroll", "Scroll.").icon(Icon::Info);
                let frame = |events| {
                    let mut got = (Rect::NOTHING, None, Color32::TRANSPARENT);
                    let out = run_out(&ctx, events, |ui| {
                        let rect = toggle_button(ui, button).rect;
                        let hover = ui.visuals().widgets.hovered.weak_bg_fill;
                        got = (rect, Some(theme::palette_of(ui)), hover);
                    });
                    (out, got)
                };
                let (_, (rect, _, _)) = frame(Vec::new());
                let mut out = frame(vec![egui::Event::PointerMoved(rect.center())]).0;
                let mut got = (rect, None, Color32::TRANSPARENT);
                for _ in 0..2 {
                    (out, got) = frame(Vec::new());
                }
                let (rect, pal, egui_hover) = got;
                let pal = pal.unwrap();
                let fills: Vec<Color32> = shapes(&out)
                    .iter()
                    .filter_map(|s| match s {
                        egui::Shape::Rect(r)
                            if r.fill.a() > 0 && rect.expand(2.0).contains_rect(r.rect) =>
                        {
                            Some(r.fill)
                        }
                        _ => None,
                    })
                    .collect();
                let case = format!("{theme:?} {on}");
                if on {
                    assert_eq!(fills, [pal.accent_hover], "{case}");
                } else {
                    assert_eq!(fills, [egui_hover], "{case}");
                    for accent in [pal.accent_fill, pal.accent_hover, pal.accent_soft] {
                        assert_ne!(fills[0], accent, "{case}");
                    }
                }
            }
        }
    }
}
