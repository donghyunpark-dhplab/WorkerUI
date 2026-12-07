//! Theme: the colours, text sizes and widget shape every part uses.
//!
//! - The accent belongs to the product: [`Accent`] is passed to [`apply`] once, and the parts read
//!   it back from the context. It is for everything chosen, on or selected (the chosen segment, the
//!   primary button, `selection`), nothing else. The crate holds no product colour.
//! - The state colours ([`STATE_GREEN`], ...), the warning and error text colours, the warning
//!   band fill and the input border are common to the series.
//! - Four text sizes only ([`TEXT_SMALL`], [`TEXT_BODY`], [`TEXT_MONO`], [`TEXT_HEADING`]), set
//!   as the egui `TextStyle`s.
//! - One shape: every widget has the same corner radius ([`CORNER_RADIUS`]), and an input field
//!   has a visible 1 px border at rest in both themes ([`INPUT_BORDER_LIGHT`],
//!   [`INPUT_BORDER_DARK`]); the accent while focused.
//!
//! [`palette`] picks the dark or light set of colours for a `Visuals`.

use egui::{
    Color32, Context, CornerRadius, FontFamily, FontId, Id, Stroke, TextStyle, ThemePreference, Ui,
    Visuals,
};

// ---------------------------------------------------------------------------------------------
// Colours common to the series
// ---------------------------------------------------------------------------------------------

/// Warning text (and the border and text of a chosen "danger" segment), light.
pub const WARN_TEXT_LIGHT: Color32 = Color32::from_rgb(0xB4, 0x53, 0x09);
/// Warning text, dark.
pub const WARN_TEXT_DARK: Color32 = Color32::from_rgb(0xFB, 0xBF, 0x24);
/// Error text, light (red 700).
pub const ERROR_TEXT_LIGHT: Color32 = Color32::from_rgb(0xB9, 0x1C, 0x1C);
/// Error text, dark (red 400).
pub const ERROR_TEXT_DARK: Color32 = Color32::from_rgb(0xF8, 0x71, 0x71);

/// Background of a warning band, light (amber 50).
pub const WARN_FILL_LIGHT: Color32 = Color32::from_rgb(0xFF, 0xFB, 0xEB);
/// Background of a warning band, dark (amber 950).
pub const WARN_FILL_DARK: Color32 = Color32::from_rgb(0x45, 0x1A, 0x03);

/// Border of an input field and of the other framed widgets at rest (buttons, combo boxes, check
/// boxes, segment controls), light: 1 px. Against both the field and the window background it
/// has a contrast of at least 3:1 (WCAG 2.1, 1.4.11 non-text contrast).
pub const INPUT_BORDER_LIGHT: Color32 = Color32::from_rgb(0x71, 0x71, 0x7A);
/// Border of an input field at rest, dark. The same grey; egui's hovered border is lighter, so
/// rest and hover stay apart.
pub const INPUT_BORDER_DARK: Color32 = Color32::from_rgb(0x71, 0x71, 0x7A);

/// State colours, the same in both themes: open, listening.
pub const STATE_GREEN: Color32 = Color32::from_rgb(0x22, 0xC5, 0x5E);
/// Connecting, opening.
pub const STATE_YELLOW: Color32 = Color32::from_rgb(0xEA, 0xB3, 0x08);
/// Failed, error.
pub const STATE_RED: Color32 = Color32::from_rgb(0xEF, 0x44, 0x44);
/// Closed, finished.
pub const STATE_GRAY: Color32 = Color32::from_rgb(0x9C, 0xA3, 0xAF);

// ---------------------------------------------------------------------------------------------
// Text sizes and shape
// ---------------------------------------------------------------------------------------------

/// Secondary text: column headings, field errors, warnings, hints. Nothing is smaller.
pub const TEXT_SMALL: f32 = 11.0;
/// Body text and buttons.
pub const TEXT_BODY: f32 = 13.0;
/// Monospace: logs, dumps and input.
pub const TEXT_MONO: f32 = 12.5;
/// Window titles. Nothing in a window is larger.
pub const TEXT_HEADING: f32 = 15.0;
/// The four text sizes, smallest first. Every text of a part is one of them.
///
/// Room is kept for two "display" sizes (a key figure and the secondary value next to it), only
/// for screens whose main content is a large number. They are not defined yet.
pub const TEXT_SIZES: [f32; 4] = [TEXT_SMALL, TEXT_MONO, TEXT_BODY, TEXT_HEADING];

/// Corner radius of every widget, tab and band.
pub const CORNER_RADIUS: u8 = 4;

// ---------------------------------------------------------------------------------------------
// Accent and palette
// ---------------------------------------------------------------------------------------------

/// A colour with a value for each theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemeColor {
    pub light: Color32,
    pub dark: Color32,
}

impl ThemeColor {
    pub const fn new(light: Color32, dark: Color32) -> Self {
        ThemeColor { light, dark }
    }

    /// The value for the dark theme when `dark_mode`, else for the light one.
    pub const fn get(self, dark_mode: bool) -> Color32 {
        if dark_mode { self.dark } else { self.light }
    }
}

/// The product's accent, for both themes. Only what is chosen, on or selected uses it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Accent {
    /// Fill of the chosen segment, the primary button and `selection`.
    pub fill: ThemeColor,
    /// Text and border on [`Accent::fill`], and the border of a focused input.
    pub text: ThemeColor,
    /// [`Accent::fill`] under the mouse.
    pub hover: ThemeColor,
    /// A faint tint: the background of a selected table row and of an information band.
    pub soft: ThemeColor,
}

impl Default for Accent {
    /// egui's own selection colours: what the parts use when no accent was given ([`apply`],
    /// [`set_accent`]).
    fn default() -> Self {
        let (light, dark) = (Visuals::light().selection, Visuals::dark().selection);
        let fill = ThemeColor::new(light.bg_fill, dark.bg_fill);
        Accent {
            fill,
            text: ThemeColor::new(light.stroke.color, dark.stroke.color),
            hover: fill,
            soft: fill,
        }
    }
}

/// The colours of one theme, for the parts that paint themselves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub accent_fill: Color32,
    pub accent_text: Color32,
    pub accent_hover: Color32,
    /// The faint accent tint: a selected table row, an information band.
    pub accent_soft: Color32,
    pub warn_text: Color32,
    pub error_text: Color32,
    pub warn_fill: Color32,
    /// Border of an input field and of a framed group at rest.
    pub input_border: Color32,
    pub state_green: Color32,
    pub state_yellow: Color32,
    pub state_red: Color32,
    pub state_gray: Color32,
}

/// The dark or light colours, by `visuals.dark_mode`, with `accent` for the accent.
pub fn palette(visuals: &Visuals, accent: Accent) -> Palette {
    let dark = visuals.dark_mode;
    let pick = |light: Color32, dark_value: Color32| ThemeColor::new(light, dark_value).get(dark);
    Palette {
        accent_fill: accent.fill.get(dark),
        accent_text: accent.text.get(dark),
        accent_hover: accent.hover.get(dark),
        accent_soft: accent.soft.get(dark),
        warn_text: pick(WARN_TEXT_LIGHT, WARN_TEXT_DARK),
        error_text: pick(ERROR_TEXT_LIGHT, ERROR_TEXT_DARK),
        warn_fill: pick(WARN_FILL_LIGHT, WARN_FILL_DARK),
        input_border: pick(INPUT_BORDER_LIGHT, INPUT_BORDER_DARK),
        state_green: STATE_GREEN,
        state_yellow: STATE_YELLOW,
        state_red: STATE_RED,
        state_gray: STATE_GRAY,
    }
}

/// The palette of `ui`: its visuals (dark or light) and the accent of its context.
pub fn palette_of(ui: &Ui) -> Palette {
    palette(ui.visuals(), accent(ui.ctx()))
}

fn accent_id() -> Id {
    Id::unique("worker-ui-accent")
}

/// Keeps `accent` in `ctx` for the parts ([`apply`] does this).
pub fn set_accent(ctx: &Context, accent: Accent) {
    ctx.data_mut(|d| d.insert_temp(accent_id(), accent));
}

/// The accent kept in `ctx`, or egui's selection colours when none was given.
pub fn accent(ctx: &Context) -> Accent {
    ctx.data(|d| d.get_temp(accent_id())).unwrap_or_default()
}

// ---------------------------------------------------------------------------------------------
// Applying the theme
// ---------------------------------------------------------------------------------------------

/// The four text sizes as egui text styles.
fn text_styles(style: &mut egui::Style) {
    style.text_styles = [
        (
            TextStyle::Small,
            FontId::new(TEXT_SMALL, FontFamily::Proportional),
        ),
        (
            TextStyle::Body,
            FontId::new(TEXT_BODY, FontFamily::Proportional),
        ),
        (
            TextStyle::Button,
            FontId::new(TEXT_BODY, FontFamily::Proportional),
        ),
        (
            TextStyle::Monospace,
            FontId::new(TEXT_MONO, FontFamily::Monospace),
        ),
        (
            TextStyle::Heading,
            FontId::new(TEXT_HEADING, FontFamily::Proportional),
        ),
    ]
    .into();
}

/// Accent, state text colours and widget shape of one theme.
fn visuals(v: &mut Visuals, accent: Accent) {
    let p = palette(v, accent);
    v.selection.bg_fill = p.accent_fill;
    v.selection.stroke = Stroke::new(1.0, p.accent_text);
    v.warn_fg_color = p.warn_text;
    v.error_fg_color = p.error_text;
    // Fields have a border at rest in both themes. Buttons, combo boxes and check boxes share
    // this state, so they get the same thin border.
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.input_border);
    let radius = CornerRadius::same(CORNER_RADIUS);
    for w in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = radius;
    }
}

/// Sets the dark, light or system theme, keeps `accent` for the parts, and gives both themes the
/// accent, the text sizes and the widget shape.
pub fn apply(ctx: &Context, preference: ThemePreference, accent: Accent) {
    ctx.set_theme(preference);
    set_accent(ctx, accent);
    for t in [egui::Theme::Dark, egui::Theme::Light] {
        ctx.style_mut_of(t, |style| {
            text_styles(style);
            visuals(&mut style.visuals, accent);
        });
    }
}

/// A stand-in for a product's accent in the crate's own tests (a blue).
#[cfg(test)]
pub(crate) const TEST_ACCENT: Accent = Accent {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_sets_the_theme_and_accent() {
        let ctx = egui::Context::default();
        apply(&ctx, ThemePreference::Dark, TEST_ACCENT);
        assert_eq!(ctx.options(|o| o.theme_preference), ThemePreference::Dark);
        assert_eq!(ctx.theme(), egui::Theme::Dark);
        let dark = ctx.style_of(egui::Theme::Dark).visuals.selection.bg_fill;
        apply(&ctx, ThemePreference::Light, TEST_ACCENT);
        assert_eq!(ctx.options(|o| o.theme_preference), ThemePreference::Light);
        assert_eq!(ctx.theme(), egui::Theme::Light);
        let light = ctx.style_of(egui::Theme::Light).visuals.selection.bg_fill;
        assert_ne!(dark, light);
        apply(&ctx, ThemePreference::System, TEST_ACCENT);
        assert_eq!(ctx.options(|o| o.theme_preference), ThemePreference::System);
    }

    /// The accent given to `apply` is the accent of both themes, with the given values; no green
    /// is left.
    #[test]
    fn the_accent_is_the_design_blue() {
        let ctx = egui::Context::default();
        apply(&ctx, ThemePreference::Dark, TEST_ACCENT);
        let dark = ctx.style_of(egui::Theme::Dark).visuals.clone();
        let light = ctx.style_of(egui::Theme::Light).visuals.clone();
        assert_eq!(dark.selection.bg_fill, Color32::from_rgb(0x1E, 0x3A, 0x8A));
        assert_eq!(
            dark.selection.stroke.color,
            Color32::from_rgb(0x93, 0xC5, 0xFD)
        );
        assert_eq!(light.selection.bg_fill, Color32::from_rgb(0xDB, 0xEA, 0xFE));
        assert_eq!(
            light.selection.stroke.color,
            Color32::from_rgb(0x1D, 0x4E, 0xD8)
        );
        let accent = accent(&ctx);
        assert_eq!(
            palette(&dark, accent).accent_hover,
            Color32::from_rgb(0x1E, 0x40, 0xAF)
        );
        assert_eq!(
            palette(&light, accent).accent_hover,
            Color32::from_rgb(0xBF, 0xDB, 0xFE)
        );
        assert_eq!(
            palette(&dark, accent).accent_soft,
            Color32::from_rgb(0x17, 0x25, 0x54)
        );
        assert_eq!(
            palette(&light, accent).accent_soft,
            Color32::from_rgb(0xEF, 0xF6, 0xFF)
        );
        assert_eq!(dark.warn_fg_color, Color32::from_rgb(0xFB, 0xBF, 0x24));
        assert_eq!(light.warn_fg_color, Color32::from_rgb(0xB4, 0x53, 0x09));
        for v in [&dark, &light] {
            let c = v.selection.bg_fill;
            assert!(c.b() > c.g() && c.b() > c.r(), "blue, not green: {c:?}");
        }
        // The light theme's input border is visible at rest; focus uses the accent.
        assert_eq!(
            light.widgets.inactive.bg_stroke,
            Stroke::new(1.0, INPUT_BORDER_LIGHT)
        );
        assert_eq!(light.selection.stroke.width, 1.0);
    }

    /// Four text sizes, none under 11, and one corner radius.
    #[test]
    fn four_text_sizes_and_one_shape() {
        let ctx = egui::Context::default();
        apply(&ctx, ThemePreference::Light, TEST_ACCENT);
        for t in [egui::Theme::Dark, egui::Theme::Light] {
            let style = ctx.style_of(t);
            let size = |s: TextStyle| style.text_styles[&s].size;
            assert_eq!(size(TextStyle::Small), 11.0);
            assert_eq!(size(TextStyle::Body), 13.0);
            assert_eq!(size(TextStyle::Button), 13.0);
            assert_eq!(size(TextStyle::Monospace), 12.5);
            assert_eq!(size(TextStyle::Heading), 15.0);
            assert_eq!(
                style.text_styles[&TextStyle::Monospace].family,
                FontFamily::Monospace
            );
            assert!(style.text_styles.values().all(|f| f.size >= TEXT_SMALL));
            let w = &style.visuals.widgets;
            for v in [&w.inactive, &w.hovered, &w.active, &w.open] {
                assert_eq!(v.corner_radius, CornerRadius::same(CORNER_RADIUS));
            }
        }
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

    /// WCAG 2.1 contrast ratio of two opaque colours.
    fn contrast(a: Color32, b: Color32) -> f64 {
        let (la, lb) = (luminance(a), luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    /// In both themes an input field has a border at rest, and the border stands out by 3:1 or
    /// more (WCAG 2.1, 1.4.11) against the field and against the window and panel backgrounds.
    #[test]
    fn input_border_reaches_3_to_1_in_both_themes() {
        let ctx = egui::Context::default();
        apply(&ctx, ThemePreference::Light, TEST_ACCENT);
        for (t, border) in [
            (egui::Theme::Light, INPUT_BORDER_LIGHT),
            (egui::Theme::Dark, INPUT_BORDER_DARK),
        ] {
            let v = ctx.style_of(t).visuals.clone();
            assert_eq!(
                v.widgets.inactive.bg_stroke,
                Stroke::new(1.0, border),
                "{t:?}"
            );
            assert_eq!(palette(&v, TEST_ACCENT).input_border, border, "{t:?}");
            for (what, bg) in [
                ("field", v.text_edit_bg_color()),
                ("window", v.window_fill()),
                ("panel", v.panel_fill),
            ] {
                let ratio = contrast(border, bg);
                assert!(ratio >= 3.0, "{t:?} {what}: {ratio:.3} against {bg:?}");
            }
        }
        // The helper itself: black on white is 21:1.
        assert!((contrast(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 1e-9);
    }

    #[test]
    fn without_an_accent_the_parts_use_egui_selection_colours() {
        let ctx = egui::Context::default();
        assert_eq!(accent(&ctx), Accent::default());
        let light = Visuals::light();
        let p = palette(&light, accent(&ctx));
        assert_eq!(p.accent_fill, light.selection.bg_fill);
        assert_eq!(p.accent_text, light.selection.stroke.color);
        set_accent(&ctx, TEST_ACCENT);
        assert_eq!(accent(&ctx), TEST_ACCENT);
    }

    #[test]
    fn state_colours_are_the_same_in_both_themes() {
        let (d, l) = (
            palette(&Visuals::dark(), TEST_ACCENT),
            palette(&Visuals::light(), TEST_ACCENT),
        );
        assert_eq!(
            [d.state_green, d.state_yellow, d.state_red, d.state_gray],
            [l.state_green, l.state_yellow, l.state_red, l.state_gray]
        );
        assert_eq!(d.state_green, STATE_GREEN);
        assert_eq!(
            (d.warn_text, l.warn_text),
            (WARN_TEXT_DARK, WARN_TEXT_LIGHT)
        );
        assert_eq!(
            (d.error_text, l.error_text),
            (ERROR_TEXT_DARK, ERROR_TEXT_LIGHT)
        );
    }
}
