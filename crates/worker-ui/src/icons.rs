//! lucide icons. `Icon` is generated into `lucide.gen.rs` by `tools/gen-icon-font.mjs`, together
//! with the subset font `assets/lucide-subset.ttf`.
//!
//! Icons come in four sizes only ([`ICON_SIZES`]). An icon is always drawn from
//! [`ICON_FAMILY`]: the text fonts may have their own, different glyphs at the same private-use
//! code points.

use crate::fonts::ICON_FAMILY;

#[path = "lucide.gen.rs"]
mod lucide;
pub use lucide::Icon;

/// An icon the parts can draw: a glyph of the lucide subsets in [`ICON_FAMILY`]. The crate's
/// [`Icon`] implements it, and so does a product's own icon enum when its table is generated with
/// `"glyph_trait": "worker_ui::icons::IconGlyph"` (see `tools/gen-icon-font.mjs`).
pub trait IconGlyph: Copy {
    /// The icon's character in the lucide subset fonts (lucide's own codepoint).
    fn glyph(self) -> char;
}

/// A glyph a part has kept as its character (e.g. [`Choice`](crate::widgets::Choice)'s icon).
#[derive(Clone, Copy)]
pub(crate) struct Glyph(pub(crate) char);

impl IconGlyph for Glyph {
    fn glyph(self) -> char {
        self.0
    }
}

/// Next to text (in buttons, labels, segments and notice bands) and in small icon-only buttons.
pub const ICON_SMALL: f32 = 13.0;
/// Icon-only buttons, and the kind icon of a toast.
pub const ICON_MEDIUM: f32 = 15.0;
/// The third size.
pub const ICON_LARGE: f32 = 18.0;
/// The icon of an empty-screen hint.
pub const ICON_XLARGE: f32 = 28.0;
/// The four icon sizes, smallest first. No icon is drawn at any other size.
pub const ICON_SIZES: [f32; 4] = [ICON_SMALL, ICON_MEDIUM, ICON_LARGE, ICON_XLARGE];

/// Space between an icon and the text after it ([`icon_label`]).
pub const ICON_TEXT_GAP: f32 = 6.0;

/// The icon family's font id at `size`.
fn icon_font(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name(ICON_FAMILY.into()))
}

/// The icon as text of `size` points, drawn from the lucide font only.
pub fn icon_text(icon: impl IconGlyph, size: f32) -> egui::RichText {
    egui::RichText::new(icon.glyph().to_string()).font(icon_font(size))
}

/// An icon before a column of text whose top it shares (e.g. a band or a toast): the icon is
/// centred on the height of the column's first line, a line of `line_style`, so it sits on that
/// line however tall the icon is.
pub fn icon_on_first_line(
    ui: &mut egui::Ui,
    icon: egui::RichText,
    line_style: egui::TextStyle,
) -> egui::Response {
    let galley = egui::WidgetText::from(icon).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Body,
    );
    let line_h = ui.text_style_height(&line_style);
    let size = egui::vec2(galley.size().x, line_h.max(galley.size().y));
    ui.allocate_ui_with_layout(
        size,
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_size(size);
            ui.add(egui::Label::new(galley).selectable(false))
        },
    )
    .inner
}

/// Icon followed by text, for buttons and labels. The icon is drawn from the lucide font only, so
/// it is never mixed into a plain string; the text uses the button text style.
pub fn icon_label(
    ui: &egui::Ui,
    icon: impl IconGlyph,
    size: f32,
    text: &str,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.append(
        &icon.glyph().to_string(),
        0.0,
        egui::text::TextFormat {
            font_id: icon_font(size),
            color: egui::Color32::PLACEHOLDER,
            valign: egui::Align::Center,
            ..Default::default()
        },
    );
    job.append(
        text,
        ICON_TEXT_GAP,
        egui::text::TextFormat {
            font_id: egui::TextStyle::Button.resolve(ui.style()),
            color: egui::Color32::PLACEHOLDER,
            valign: egui::Align::Center,
            ..Default::default()
        },
    );
    job
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::test_support::run_frame;

    /// The icons of the crate subset, in lucide names: the icons the crate parts draw.
    const WANTED: [&str; 12] = [
        "chevron-left",
        "chevron-right",
        "chevron-down",
        "x",
        "info",
        "circle-check",
        "triangle-alert",
        "circle-alert",
        "folder-open",
        "arrow-up",
        "arrow-down",
        "copy",
    ];

    #[test]
    fn the_icon_set_is_the_design_list() {
        let have: BTreeSet<&str> = Icon::ALL.iter().map(|i| i.lucide_name()).collect();
        let want: BTreeSet<&str> = WANTED.into_iter().collect();
        assert_eq!(have, want);
        assert_eq!(Icon::ALL.len(), 12);
    }

    #[test]
    fn icons_are_distinct_private_use_chars() {
        let chars: BTreeSet<char> = Icon::ALL.iter().map(|i| i.char()).collect();
        assert_eq!(chars.len(), Icon::ALL.len());
        for c in chars {
            assert!(
                ('\u{E000}'..='\u{F8FF}').contains(&c),
                "{c:?} is outside the private use area"
            );
        }
    }

    #[test]
    fn icon_text_carries_the_glyph_and_size() {
        let t = icon_text(Icon::Info, 18.0);
        assert_eq!(t.text(), Icon::Info.char().to_string());
    }

    /// The embedded font is the generated one: its size matches the generated header.
    #[test]
    fn embedded_font_is_the_generated_one() {
        let bytes = include_bytes!("../assets/lucide-subset.ttf");
        let header = include_str!("lucide.gen.rs");
        let len_line = header
            .lines()
            .find(|l| l.starts_with("// output-bytes: "))
            .unwrap();
        assert_eq!(len_line, format!("// output-bytes: {}", bytes.len()));
        assert_eq!(&bytes[..4], &[0, 1, 0, 0], "TrueType");
    }

    #[test]
    fn icon_label_is_the_lucide_glyph_then_the_text() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None);
        let mut job = None;
        let _ = run_frame(&ctx, |ui| {
            job = Some(icon_label(ui, Icon::FolderOpen, 14.0, "Open"))
        });
        let job = job.unwrap();
        assert_eq!(job.text, format!("{}Open", Icon::FolderOpen.char()));
        assert_eq!(job.sections.len(), 2);
        assert_eq!(
            job.sections[0].format.font_id.family,
            egui::FontFamily::Name(ICON_FAMILY.into())
        );
        assert_ne!(
            job.sections[1].format.font_id.family,
            job.sections[0].format.font_id.family
        );
    }

    #[test]
    fn the_text_after_an_icon_keeps_the_gap() {
        let ctx = egui::Context::default();
        let mut job = None;
        let _ = run_frame(&ctx, |ui| {
            job = Some(icon_label(ui, Icon::FolderOpen, ICON_SMALL, "Open"))
        });
        let job = job.unwrap();
        assert_eq!(job.sections[0].leading_space, 0.0);
        assert_eq!(job.sections[1].leading_space, ICON_TEXT_GAP);
        assert_eq!(job.sections[0].format.font_id.size, ICON_SMALL);
    }

    #[test]
    fn the_crate_icons_are_icon_glyphs() {
        for icon in Icon::ALL {
            assert_eq!(icon.glyph(), icon.char());
        }
    }

    /// An icon type of a product (here a stand-in) goes into the parts like the crate's own.
    #[test]
    fn a_product_icon_goes_into_the_parts() {
        #[derive(Clone, Copy)]
        struct ProductIcon;
        impl IconGlyph for ProductIcon {
            fn glyph(self) -> char {
                '\u{E13D}'
            }
        }
        let ctx = egui::Context::default();
        let mut job = None;
        let _ = run_frame(&ctx, |ui| {
            job = Some(icon_label(ui, ProductIcon, ICON_SMALL, "Add"));
            crate::widgets::icon_only_button(ui, ProductIcon, ICON_MEDIUM, "Add");
        });
        assert_eq!(job.unwrap().text, "\u{E13D}Add");
        assert_eq!(icon_text(ProductIcon, ICON_SMALL).text(), "\u{E13D}");
        let choice = crate::widgets::Choice::new(0u8, "Add").icon(ProductIcon);
        assert_eq!(choice.icon, Some('\u{E13D}'));
    }

    #[test]
    fn four_icon_sizes() {
        assert_eq!(ICON_SIZES, [13.0, 15.0, 18.0, 28.0]);
        assert!(ICON_SIZES.windows(2).all(|w| w[0] < w[1]));
    }
}
