//! Helpers for screen tests (feature `test-support`): egui runs without a window, and a test
//! looks at what was drawn (shapes, positions, the accessibility tree). Also checks a product runs
//! with its own values: that its lucide subset comes from the crate's lucide package, and how far
//! its accent is in hue from the state green.

use egui::Color32;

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
}
