//! The tab strip: one tab per open item, in a row that scrolls sideways when the tabs do not fit.
//!
//! - One mark per tab: the active tab is filled with the accent and its name and icon are in the
//!   accent text colour; the other tabs have no fill and no border (the hover fill under the
//!   mouse). The icon next to a name always has the name's colour.
//! - A tab is as wide as its content, up to a maximum width; a longer name ends in "…" and shows
//!   whole on hover.
//! - The strip scrolls by whole tabs: the first tab in view is always whole. The scroll bar, with
//!   its own space under the tabs, is there only while the tabs overflow. The mouse wheel (either
//!   direction) moves one tab at a time. A tab that becomes active is scrolled into view, and so
//!   is the active tab when the strip gets narrower or wider.

use std::hash::Hash;

use egui::{
    Color32, Event, Id, Rect, RichText, Sense, Ui, UiBuilder, Vec2, WidgetText, scroll_area, vec2,
};

use crate::icons::{Glyph, ICON_SMALL, Icon, IconGlyph, icon_text};
use crate::theme::{self, CORNER_RADIUS};
use crate::widgets::{DOT_SIDE, StateColor, icon_only_button, paint_dot, text_width};

/// The default widest a tab gets (dot, icon, name, close button and margins). Wide enough that a
/// default session name of a product, such as "TCP 클라이언트 127.0.0.1:5000", is not cut with
/// the fonts of either OS: what a tab takes besides its name (87.75 with egui's default spacing)
/// plus a name room of 181 (Linux Noto CJK 176.2 + 4 px margin, for other versions of the
/// fonts, rounded up; see the tests). Provisional until the screens are checked on both OSes.
pub const TAB_MAX_WIDTH: f32 = 269.0;
/// Horizontal inner margin of a tab.
const TAB_PAD_X: i8 = 6;
/// Vertical inner margin of a tab.
const TAB_PAD_Y: i8 = 2;

/// One tab. Build it with [`Tab::new`] and the setters.
#[derive(Clone, Copy, Debug)]
pub struct Tab<'a> {
    pub name: &'a str,
    /// An icon before the name (e.g. the kind of the item), as its glyph.
    pub icon: Option<char>,
    /// Shown on hover over the icon.
    pub icon_tooltip: Option<&'a str>,
    /// A state dot first.
    pub state: Option<StateColor>,
    /// Shown on hover over the dot.
    pub state_tooltip: Option<&'a str>,
}

impl<'a> Tab<'a> {
    pub fn new(name: &'a str) -> Self {
        Tab {
            name,
            icon: None,
            icon_tooltip: None,
            state: None,
            state_tooltip: None,
        }
    }

    pub fn icon(mut self, icon: impl IconGlyph, tooltip: Option<&'a str>) -> Self {
        self.icon = Some(icon.glyph());
        self.icon_tooltip = tooltip;
        self
    }

    pub fn state(mut self, state: StateColor, tooltip: Option<&'a str>) -> Self {
        self.state = Some(state);
        self.state_tooltip = tooltip;
        self
    }
}

/// What the tab strip drew and what the user did, in screen coordinates.
#[derive(Clone, Debug)]
pub struct TabStrip {
    /// The whole strip, scroll bar included.
    pub outer: Rect,
    /// The part that shows tabs (without the scroll bar).
    pub inner: Rect,
    /// How far the tabs are scrolled: always the left edge of a tab.
    pub offset_x: f32,
    /// One rectangle per tab, in the order given.
    pub tabs: Vec<Rect>,
    /// The scroll bar, while the tabs overflow.
    pub scroll_bar: Option<Rect>,
    /// A tab other than the active one was clicked.
    pub selected: Option<usize>,
    /// The close button of a tab was clicked.
    pub closed: Option<usize>,
}

/// What the strip keeps between frames.
#[derive(Clone, Debug, Default)]
struct Memory {
    /// The first tab in view.
    first: usize,
    /// Left edge of every tab, from the left of the first, as last drawn.
    lefts: Vec<f32>,
    /// Room after the last tab, so that the strip can scroll to the left edge of every tab it may
    /// start with.
    pad: f32,
    /// The active tab last scrolled into view.
    scrolled_to: Option<usize>,
    /// The width of the part that shows tabs, as last drawn.
    view_w: f32,
}

/// The tab strip. `active`: the index of the active tab. `max_width`: the widest a tab gets
/// ([`TAB_MAX_WIDTH`] unless the product needs another). `close_tooltip`: the tooltip and
/// accessible name of every tab's close button.
pub fn tab_strip(
    ui: &mut Ui,
    id_salt: impl Hash + std::fmt::Debug,
    tabs: &[Tab<'_>],
    active: Option<usize>,
    max_width: f32,
    close_tooltip: &str,
) -> TabStrip {
    let id = ui.make_persistent_id(("worker-ui-tabs", id_salt));
    let mut mem: Memory = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let n = tabs.len();
    let first_used = mem.first.min(n.saturating_sub(1));
    let offset = mem.lefts.get(first_used).copied().unwrap_or(0.0);
    let pad_used = mem.pad;

    let scope = ui.scope(|ui| {
        let area = egui::ScrollArea::horizontal()
            .id_salt(id.with("area"))
            .auto_shrink([false, true])
            .scroll_source(scroll_area::ScrollSource::NONE)
            .scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden)
            .horizontal_scroll_offset(offset);
        let out = area.show(ui, |ui| {
            ui.horizontal(|ui| {
                // Every tab starts on a whole pixel from the first, so that scrolling to a tab's
                // edge puts it exactly at the left of the strip (the content is placed on whole
                // pixels).
                let start = ui.cursor().left();
                let px = 1.0 / ui.pixels_per_point();
                let mut drawn = Vec::with_capacity(n);
                for (i, t) in tabs.iter().enumerate() {
                    let x = ui.cursor().left() - start;
                    let snap = (x / px).ceil() * px - x;
                    if snap > 0.001 {
                        ui.add_space(snap);
                    }
                    drawn.push(tab(
                        ui,
                        id.with(i),
                        t,
                        active == Some(i),
                        max_width,
                        close_tooltip,
                    ));
                }
                if pad_used > 0.0 {
                    ui.add_space(pad_used);
                }
                drawn
            })
            .inner
        });
        let rects: Vec<Rect> = out.inner.iter().map(|t| t.rect).collect();
        let lefts: Vec<f32> = rects.iter().map(|r| r.left() - rects[0].left()).collect();
        let content_w = rects.last().map_or(0.0, |r| r.right() - rects[0].left());
        let view_w = out.inner_rect.width();
        let overflow = content_w > view_w + 0.5;
        // The last tab the strip may start with: from it on, every tab fits.
        let max_first = if overflow {
            (0..n)
                .find(|&i| content_w - lefts[i] <= view_w + 0.5)
                .unwrap_or(n - 1)
        } else {
            0
        };
        let mut first = first_used;
        let mut bar = None;
        if overflow {
            let reach = lefts[max_first].max(1.0);
            let bar_h = ui.spacing().scroll.bar_width;
            let (rect, resp) = ui.allocate_exact_size(vec2(view_w, bar_h), Sense::click_and_drag());
            let handle_min = ui.spacing().scroll.handle_min_length;
            let handle_w = (view_w * view_w / (content_w + 1.0)).clamp(handle_min, view_w);
            let track = (rect.width() - handle_w).max(1.0);
            if (resp.dragged() || resp.clicked())
                && let Some(p) = resp.interact_pointer_pos()
            {
                let want = ((p.x - rect.left() - handle_w / 2.0) / track).clamp(0.0, 1.0) * reach;
                first = (0..=max_first)
                    .min_by(|a, b| {
                        (lefts[*a] - want)
                            .abs()
                            .total_cmp(&(lefts[*b] - want).abs())
                    })
                    .unwrap_or(0);
            }
            let at = (offset / reach).clamp(0.0, 1.0);
            let handle = Rect::from_min_size(
                egui::pos2(rect.left() + track * at, rect.top()),
                vec2(handle_w, rect.height()),
            );
            let visuals = ui.style().interact(&resp);
            let painter = ui.painter();
            painter.rect_filled(rect, CORNER_RADIUS, ui.visuals().extreme_bg_color);
            painter.rect_filled(handle, CORNER_RADIUS, visuals.bg_fill);
            bar = Some(rect);
        }
        (
            out, lefts, content_w, view_w, overflow, max_first, first, bar,
        )
    });
    let (out, lefts, content_w, view_w, overflow, max_first, mut first, scroll_bar) = scope.inner;

    // The wheel over the strip moves one tab, either way; nothing else scrolls with it.
    if overflow && ui.rect_contains_pointer(scope.response.rect) {
        let wheel = ui.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    Event::MouseWheel { delta, .. } => Some(*delta),
                    _ => None,
                })
                .fold(Vec2::ZERO, |a, b| a + b)
        });
        let d = if wheel.x != 0.0 { wheel.x } else { wheel.y };
        if d > 0.0 {
            first = first.saturating_sub(1);
        } else if d < 0.0 {
            first += 1;
        }
        if d != 0.0 {
            ui.input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO);
        }
    }
    // A tab that became active comes into view, whole; so does the active tab when the strip
    // changes width (e.g. the app window is made narrower).
    if active != mem.scrolled_to || (view_w - mem.view_w).abs() > 0.5 {
        if let Some(a) = active.filter(|a| *a < n) {
            let right = out.inner[a].rect.right() - out.inner[0].rect.left();
            if a < first {
                first = a;
            }
            while first < a && right - lefts[first] > view_w + 0.5 {
                first += 1;
            }
        }
        mem.scrolled_to = active;
    }
    let first = first.min(max_first);
    let pad = if overflow {
        (lefts[max_first] - (content_w - view_w)).max(0.0)
    } else {
        0.0
    };
    let moved = first != first_used
        || (pad - pad_used).abs() > 0.5
        || lefts
            .get(first)
            .is_some_and(|l| (l - mem.lefts.get(first).copied().unwrap_or(0.0)).abs() > 0.5);
    mem.first = first;
    mem.lefts = lefts;
    mem.pad = pad;
    mem.view_w = view_w;
    ui.data_mut(|d| d.insert_temp(id, mem));
    if moved {
        ui.ctx().request_discard("tab strip scrolled");
        ui.ctx().request_repaint();
    }

    let drawn = out.inner;
    TabStrip {
        outer: scope.response.rect,
        inner: out.inner_rect,
        offset_x: offset,
        tabs: drawn.iter().map(|t| t.rect).collect(),
        scroll_bar,
        selected: drawn
            .iter()
            .position(|t| t.clicked)
            .filter(|i| Some(*i) != active),
        closed: drawn.iter().position(|t| t.close),
    }
}

/// What one tab drew and what was clicked.
struct TabOutput {
    rect: Rect,
    clicked: bool,
    close: bool,
}

/// One tab: the state dot, the icon, the name (as wide as it is, cut with "…" so the tab is at
/// most `max_width`) and the close button. A click anywhere on it but the close button selects it.
fn tab(
    ui: &mut Ui,
    id: Id,
    t: &Tab<'_>,
    active: bool,
    max_width: f32,
    close_tooltip: &str,
) -> TabOutput {
    let pal = theme::palette_of(ui);
    let hover_fill = ui.visuals().widgets.hovered.weak_bg_fill;
    let name_color = if active {
        pal.accent_text
    } else {
        ui.visuals().widgets.inactive.text_color()
    };
    let (name_max, elided) = name_room(ui, t, max_width);
    let builder = UiBuilder::new().id_salt(id).sense(Sense::click());
    let mut close = false;
    let scope = ui.scope_builder(builder, |ui| {
        let fill = if active {
            pal.accent_fill
        } else if ui.response().hovered() {
            hover_fill
        } else {
            Color32::TRANSPARENT
        };
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(TAB_PAD_X, TAB_PAD_Y))
            .corner_radius(CORNER_RADIUS)
            .fill(fill)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some(state) = t.state {
                        let dot = paint_dot(ui, state);
                        if let Some(tip) = t.state_tooltip {
                            dot.on_hover_text(tip);
                        }
                    }
                    if let Some(icon) = t.icon {
                        let label =
                            egui::Label::new(icon_text(Glyph(icon), ICON_SMALL).color(name_color))
                                .selectable(false);
                        let r = ui.add(label);
                        if let Some(tip) = t.icon_tooltip {
                            r.on_hover_text(tip);
                        }
                    }
                    ui.scope(|ui| {
                        ui.set_max_width(name_max);
                        ui.add(
                            egui::Label::new(RichText::new(t.name).color(name_color))
                                .truncate()
                                .selectable(false)
                                .show_tooltip_when_elided(false),
                        );
                    });
                    close = icon_only_button(ui, Icon::X, ICON_SMALL, close_tooltip).clicked();
                });
            });
    });
    let mut response = scope.response;
    if elided {
        response = response.on_hover_text(t.name);
    }
    TabOutput {
        rect: response.rect,
        clicked: response.clicked(),
        close,
    }
}

/// The room a tab of at most `max_width` leaves for its name, and whether the name is cut.
fn name_room(ui: &Ui, t: &Tab<'_>, max_width: f32) -> (f32, bool) {
    let gap = ui.spacing().item_spacing.x;
    let room = (max_width - fixed_width(ui, t.state.is_some(), t.icon, gap)).floor();
    (
        room.max(0.0),
        text_width(ui, t.name, egui::TextStyle::Body) > room,
    )
}

/// What a tab takes besides its name: the margins, the dot, the icon, the close button and the
/// gaps between them.
fn fixed_width(ui: &Ui, dot: bool, icon: Option<char>, gap: f32) -> f32 {
    let pad = ui.spacing().button_padding;
    let glyph_w = |c: char| {
        WidgetText::from(icon_text(Glyph(c), ICON_SMALL))
            .into_galley(
                ui,
                Some(egui::TextWrapMode::Extend),
                f32::INFINITY,
                egui::TextStyle::Body,
            )
            .size()
            .x
    };
    // As `icon_only_button` sizes it: the glyph and the button padding, at least a square.
    let close_w = (glyph_w(Icon::X.char()) + 2.0 * pad.x).max(ICON_SMALL + 2.0 * pad.y);
    let dot_w = if dot { DOT_SIDE + gap } else { 0.0 };
    let icon_w = icon.map_or(0.0, |c| glyph_w(c) + gap);
    2.0 * f32::from(TAB_PAD_X) + dot_w + icon_w + gap + close_w
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fonts::ICON_FAMILY;
    use crate::theme::TEST_ACCENT;
    use egui::{
        Context, FontFamily, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2,
        ThemePreference, TouchPhase, pos2,
    };

    fn ctx() -> Context {
        let ctx = Context::default();
        crate::fonts::install(&ctx, None);
        theme::apply(&ctx, ThemePreference::Light, TEST_ACCENT);
        ctx.all_styles_mut(|s| {
            s.interaction.tooltip_delay = 0.0;
            s.interaction.show_tooltips_only_when_still = false;
        });
        ctx
    }

    /// One pass of a strip in a top panel of an app window `w` wide.
    fn frame(
        ctx: &Context,
        w: f32,
        events: Vec<Event>,
        tabs: &[Tab<'_>],
        active: Option<usize>,
    ) -> (TabStrip, egui::FullOutput) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, 300.0))),
            events,
            ..Default::default()
        };
        let mut strip = None;
        let mut out = ctx.run_ui(input, |ui| {
            egui::Panel::top("tabs").show(ui, |ui| {
                strip = Some(tab_strip(ui, "s", tabs, active, TAB_MAX_WIDTH, "Close"));
            });
        });
        out.textures_delta.clear();
        (strip.unwrap(), out)
    }

    fn settled(
        ctx: &Context,
        w: f32,
        tabs: &[Tab<'_>],
        active: Option<usize>,
    ) -> (TabStrip, egui::FullOutput) {
        for _ in 0..3 {
            frame(ctx, w, Vec::new(), tabs, active);
        }
        frame(ctx, w, Vec::new(), tabs, active)
    }

    fn press(at: Pos2, pressed: bool) -> Vec<Event> {
        vec![
            Event::PointerMoved(at),
            Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            },
        ]
    }

    fn wheel(at: Pos2, dy: f32) -> Vec<Event> {
        vec![
            Event::PointerMoved(at),
            Event::MouseWheel {
                unit: MouseWheelUnit::Line,
                delta: vec2(0.0, dy),
                phase: TouchPhase::Move,
                source: MouseWheelSource::Wheel,
                modifiers: Modifiers::NONE,
            },
        ]
    }

    /// Every shape of a pass, nested lists flattened.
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

    fn named<'a>(names: &'a [String]) -> Vec<Tab<'a>> {
        names
            .iter()
            .map(|n| {
                Tab::new(n)
                    .icon(Icon::Info, Some("Kind"))
                    .state(StateColor::Green, Some("Open"))
            })
            .collect()
    }

    /// One mark per tab: the active one filled with the accent, the others flat, no borders. Tabs
    /// are as wide as their names up to the maximum, and there is no scroll bar (nor its space)
    /// while they fit. A click on a tab selects it; its close button closes it.
    #[test]
    fn one_mark_per_tab() {
        let ctx = ctx();
        let names = [
            "TCP client h:5000".to_owned(),
            "TCP client a-very-long-host-name-that-does-not-fit.example.com:5001".to_owned(),
        ];
        let tabs = named(&names);
        let (l, out) = settled(&ctx, 1100.0, &tabs, Some(0));
        assert_eq!(l.tabs.len(), 2);
        assert!(l.scroll_bar.is_none());
        assert!(
            (l.outer.height() - l.inner.height()).abs() < 0.5,
            "no bar space while the tabs fit: {:?} {:?}",
            l.outer,
            l.inner
        );
        assert!(l.tabs[1].width() <= TAB_MAX_WIDTH + 0.5, "{:?}", l.tabs[1]);
        assert!(
            l.tabs[1].width() > TAB_MAX_WIDTH - 10.0,
            "the long name is cut at the max"
        );
        assert!(l.tabs[0].width() < l.tabs[1].width(), "as wide as the name");

        let accent = theme::palette(&ctx.style_of(egui::Theme::Light).visuals, TEST_ACCENT);
        let all = shapes(&out);
        let filled: Vec<Rect> = all
            .iter()
            .filter_map(|s| match s {
                egui::Shape::Rect(r) if r.fill == accent.accent_fill => Some(r.rect),
                _ => None,
            })
            .collect();
        let stroked = all
            .iter()
            .filter(|s| match s {
                egui::Shape::Rect(r) => {
                    l.tabs.iter().any(|t| t.expand(1.0).contains_rect(r.rect))
                        && r.stroke.width > 0.0
                        && r.stroke.color != Color32::TRANSPARENT
                }
                _ => false,
            })
            .count();
        assert_eq!(filled.len(), 1, "{filled:?}");
        assert!(l.tabs[0].contains_rect(filled[0].shrink(0.5)), "{filled:?}");
        assert_eq!(stroked, 0, "flat tabs, no borders");

        // A click on the second tab's name selects it.
        let p = l.tabs[1].center();
        let mut selected = Vec::new();
        for pressed in [true, false] {
            let (s, _) = frame(&ctx, 1100.0, press(p, pressed), &tabs, Some(0));
            selected.extend(s.selected);
            assert_eq!(s.closed, None);
        }
        assert_eq!(selected, [1]);

        // Its close button (the right end of the tab) closes it and does not select it.
        let x = pos2(l.tabs[1].max.x - 10.0, l.tabs[1].center().y);
        let mut closed = Vec::new();
        for pressed in [true, false] {
            let (s, _) = frame(&ctx, 1100.0, press(x, pressed), &tabs, Some(0));
            closed.extend(s.closed);
            assert_eq!(s.selected, None);
        }
        assert_eq!(closed, [1]);
    }

    /// The first tab in view is whole: when the active tab is scrolled into view, after the
    /// mouse wheel, and after dragging the scroll bar anywhere.
    #[test]
    fn the_first_visible_tab_is_whole() {
        let ctx = ctx();
        let names: Vec<String> = (0..10)
            .map(|i| format!("TCP client 127.0.0.1:50{i:02}"))
            .collect();
        let tabs = named(&names);
        let check = |l: &TabStrip, case: &str| {
            let first = l
                .tabs
                .iter()
                .find(|t| t.right() > l.inner.left() + 0.5)
                .expect("a tab in view");
            assert!(
                first.left() >= l.inner.left() - 0.5,
                "{case}: {first:?} cut at {:?}",
                l.inner
            );
            let boundary = l
                .tabs
                .iter()
                .any(|t| (t.left() - l.inner.left()).abs() < 0.5);
            assert!(boundary, "{case}: scrolled to a tab's edge, {:?}", l.tabs);
        };
        let (l, _) = settled(&ctx, 720.0, &tabs, Some(9));
        assert!(l.scroll_bar.is_some(), "ten tabs overflow 720");
        assert!(
            l.inner.expand(0.5).contains_rect(l.tabs[9]),
            "the active tab in view"
        );
        check(&l, "active");

        let over = l.inner.center();
        let mut offsets = vec![l.offset_x];
        for (i, dy) in [1.0, 1.0, 1.0, -1.0, 1.0].into_iter().enumerate() {
            frame(&ctx, 720.0, wheel(over, dy), &tabs, Some(9));
            let (l, _) = settled(&ctx, 720.0, &tabs, Some(9));
            check(&l, &format!("wheel {i}"));
            offsets.push(l.offset_x);
        }
        assert!(offsets[3] < offsets[0], "the wheel scrolls: {offsets:?}");

        let bar = l.scroll_bar.unwrap();
        for share in [0.1, 0.33, 0.5, 0.71, 0.95] {
            let at = pos2(bar.left() + bar.width() * share, bar.center().y);
            frame(&ctx, 720.0, press(at, true), &tabs, Some(9));
            let (l, _) = frame(&ctx, 720.0, vec![Event::PointerMoved(at)], &tabs, Some(9));
            check(&l, &format!("dragging at {share}"));
            frame(&ctx, 720.0, press(at, false), &tabs, Some(9));
            let (l, _) = settled(&ctx, 720.0, &tabs, Some(9));
            check(&l, &format!("bar at {share}"));
        }
    }

    /// When the strip gets narrower, the active tab comes into view, whole, and the first tab in
    /// view is whole too: the last tab picked in a wide window, then the window made narrower in
    /// steps; also a tab in the middle.
    #[test]
    fn the_active_tab_stays_in_view_when_the_strip_narrows() {
        let names: Vec<String> = (0..5)
            .map(|i| format!("TCP client 127.0.0.1:500{i}"))
            .collect();
        let tabs = named(&names);
        for active in [4, 2] {
            let ctx = ctx();
            let (wide, _) = settled(&ctx, 1600.0, &tabs, Some(active));
            assert!(wide.scroll_bar.is_none(), "five tabs fit 1600");
            for w in [900.0, 720.0, 560.0] {
                let (l, _) = settled(&ctx, w, &tabs, Some(active));
                let case = format!("tab {active} in {w}");
                assert!(l.scroll_bar.is_some(), "{case}: five tabs overflow");
                assert!(
                    l.inner.expand(0.5).contains_rect(l.tabs[active]),
                    "{case}: {:?} in {:?}",
                    l.tabs[active],
                    l.inner
                );
                let first = l
                    .tabs
                    .iter()
                    .find(|t| t.right() > l.inner.left() + 0.5)
                    .expect("a tab in view");
                assert!(
                    first.left() >= l.inner.left() - 0.5,
                    "{case}: {first:?} cut"
                );
            }
        }
    }

    /// A name longer than the room ends in "…" and the tab shows it whole on hover.
    #[test]
    fn a_long_name_ends_in_an_ellipsis_with_a_tooltip() {
        let ctx = ctx();
        let long = "TCP client a-very-long-host-name-that-does-not-fit.example.com:5001".to_owned();
        let names = [long.clone()];
        let tabs = named(&names);
        let (l, out) = settled(&ctx, 1100.0, &tabs, Some(0));
        let cut = shapes(&out)
            .into_iter()
            .find_map(|s| match s {
                egui::Shape::Text(t) if t.galley.text().starts_with("TCP client a-very") => {
                    Some(t.galley.clone())
                }
                _ => None,
            })
            .expect("drawn");
        assert!(cut.elided, "cut");
        assert_eq!(cut.rows.len(), 1, "one line");
        let hover = l.tabs[0].center();
        frame(
            &ctx,
            1100.0,
            vec![Event::PointerMoved(hover)],
            &tabs,
            Some(0),
        );
        let mut shown = false;
        for _ in 0..3 {
            let (_, out) = frame(&ctx, 1100.0, Vec::new(), &tabs, Some(0));
            shown |= shapes(&out)
                .iter()
                .any(|s| matches!(s, egui::Shape::Text(t) if t.galley.text() == long));
        }
        assert!(shown, "the whole name on hover");
    }

    /// The colour a text shape is drawn in.
    fn color_of(t: &egui::epaint::TextShape) -> Color32 {
        let c = t.galley.job.sections[0].format.color;
        if c == Color32::PLACEHOLDER {
            t.fallback_color
        } else {
            c
        }
    }

    /// The icon next to a tab's name has the name's colour: the accent text on the active tab,
    /// the normal colour on the others.
    #[test]
    fn the_kind_icon_takes_the_name_colour() {
        let ctx = ctx();
        let names = [
            "TCP server 0.0.0.0:5000".to_owned(),
            "UDP 0.0.0.0:6000".to_owned(),
        ];
        let tabs = named(&names);
        let (_, out) = settled(&ctx, 1100.0, &tabs, Some(0));
        let all = shapes(&out);
        let texts: Vec<&egui::epaint::TextShape> = all
            .iter()
            .filter_map(|s| match s {
                egui::Shape::Text(t) => Some(t),
                _ => None,
            })
            .collect();
        let icons: Vec<Color32> = texts
            .iter()
            .filter(|t| {
                t.galley.job.sections[0].format.font_id.family
                    == FontFamily::Name(ICON_FAMILY.into())
                    && t.galley.text() == Icon::Info.char().to_string()
            })
            .map(|t| color_of(t))
            .collect();
        let name = |n: &str| color_of(texts.iter().find(|t| t.galley.text() == n).unwrap());
        assert_eq!(icons.len(), 2, "one kind icon per tab");
        let visuals = ctx.style_of(egui::Theme::Light).visuals.clone();
        let accent = theme::palette(&visuals, TEST_ACCENT);
        assert_eq!(icons[0], name(&names[0]));
        assert_eq!(icons[0], accent.accent_text, "the active tab");
        assert_eq!(icons[1], name(&names[1]));
        assert_eq!(icons[1], visuals.widgets.inactive.text_color());
    }

    /// The default maximum width leaves room for a default session name with the fonts of
    /// this OS, and for its width with the Linux fonts (Noto Sans CJK KR: 176.2 for the Korean
    /// name below).
    #[test]
    fn a_default_name_is_not_cut() {
        let ctx = ctx();
        const LINUX_KO_WIDTH: f32 = 176.2;
        let names = [
            "TCP 클라이언트 127.0.0.1:5000".to_owned(),
            "TCP client 127.0.0.1:5000".to_owned(),
        ];
        let tabs = named(&names);
        let mut room = 0.0;
        let mut widths = Vec::new();
        let _ = crate::test_support::run_frame(&ctx, |ui| {
            room = name_room(ui, &tabs[0], TAB_MAX_WIDTH).0;
            widths = names
                .iter()
                .map(|n| text_width(ui, n, egui::TextStyle::Body))
                .collect();
        });
        let mut fixed = 0.0;
        let _ = crate::test_support::run_frame(&ctx, |ui| {
            let gap = ui.spacing().item_spacing.x;
            fixed = fixed_width(ui, true, tabs[0].icon, gap);
        });
        eprintln!(
            "tab name room {room}, fixed {fixed}, names {widths:?} (max width {TAB_MAX_WIDTH})"
        );
        assert!(room >= LINUX_KO_WIDTH, "{room}");
        let (_, out) = settled(&ctx, 1100.0, &tabs, Some(0));
        for s in shapes(&out) {
            if let egui::Shape::Text(t) = s
                && t.galley.text().starts_with("TCP")
            {
                assert!(!t.galley.elided, "{:?} is cut", t.galley.text());
            }
        }
    }
}
