//! Values that must not break inside a word (FRM-7, decision U-31): identifiers (e.g. a cipher
//! suite), dates, fingerprints, addresses and interface names. Such a value stays on one line.
//! When it does not fit its room, its end is cut with "…" and the whole value shows in a
//! tooltip, only then. A long fingerprint shows its first characters and a button that copies the
//! whole value.
//!
//! The cut is measured like the status line's ([`crate::status_bar::status_line`]): from where
//! egui lays each character out, so that the characters kept and the "…" end within the room.
//! Whether a value fits is egui's own width of it, the width [`crate::table::shown_value_width`]
//! gives a table column.
//!
//! - [`unbroken_value`]: the value as a label, e.g. in a facts grid or a table cell.
//! - [`fit_value`]: the value laid out in a width, for a table that paints its own cells.
//! - [`fingerprint`]: the first characters of a long fingerprint and a copy button.

use std::sync::Arc;

use egui::text::LayoutJob;
use egui::{
    Color32, FontSelection, Galley, Response, RichText, TextStyle, TextWrapMode, Ui, WidgetText,
};

use crate::icons::{ICON_SMALL, Icon, icon_text};
use crate::status_bar::cut_status;
use crate::widgets::icon_only_button;

/// `text` laid out on one line in `width`: whole when it fits, otherwise cut with "…" so that
/// the characters kept and the "…" end within `width` (`galley.elided` is then true, and
/// `galley.text()` is still the whole value). Without a text style of its own, `text` is in the
/// body size.
///
/// For a table that paints its cells: paint the galley where the column's text goes, and when it
/// is cut give the cell a tooltip with the whole value (e.g. `ui.interact(cell, id,
/// Sense::hover()).on_hover_text(…)`).
///
/// A cut value ends within `width` but may end before it: by up to the width of the first
/// character cut, plus a pixel (1/ppp pt) and 0.5 pt (1/32 pt rounding included), and by a space
/// the cut leaves out at its end. egui snaps each glyph's x to a whole pixel (subpixel binning)
/// and rounds the width it cuts in to a whole point. A gap between columns is measured from
/// the upper end `width`, not from the end of a cut text.
pub fn fit_value(ui: &Ui, text: impl Into<RichText>, width: f32) -> Arc<Galley> {
    fit(ui, WidgetText::from(text.into()), width)
}

fn fit(ui: &Ui, text: WidgetText, width: f32) -> Arc<Galley> {
    let whole = text.clone().into_galley(
        ui,
        Some(TextWrapMode::Extend),
        f32::INFINITY,
        TextStyle::Body,
    );
    if whole.size().x <= width {
        return whole;
    }
    // Where egui puts each character, and the width of "…" in the value's font.
    let glyphs = whole.rows.iter().flat_map(|r| r.glyphs.iter());
    let chars: Vec<char> = glyphs.clone().map(|g| g.chr).collect();
    let ends: Vec<f32> = glyphs.map(|g| g.max_x()).collect();
    let font = whole.job.sections.first().map_or_else(
        || TextStyle::Body.resolve(ui.style()),
        |s| s.format.font_id.clone(),
    );
    let ellipsis = ui.ctx().fonts_mut(|f| {
        f.layout_no_wrap("…".to_owned(), font, Color32::PLACEHOLDER)
            .size()
            .x
    });
    match cut_status(&chars, &ends, &[], ellipsis, width) {
        None => whole,
        // Give egui the room of the characters kept and "…", and less than any character more
        // (egui may allow itself half a point more than the room), so that it cuts just there.
        Some(kept) => {
            let end = kept.checked_sub(1).map_or(0.0, |i| ends[i]);
            text.into_galley(
                ui,
                Some(TextWrapMode::Truncate),
                end + ellipsis + 0.05,
                TextStyle::Body,
            )
        }
    }
}

/// A value that must not break inside a word, as a label in the room left (FRM-7, decision
/// U-31): one line, cut with "…" when it does not fit ([`fit_value`]), and the whole value in a
/// tooltip only when it is cut. `text` carries its style (e.g. `RichText::new(address)
/// .monospace()`, `.strong()` for a value of a facts grid); without one it is in the body size.
///
/// In a table cell (e.g. an `egui_extras::TableBuilder` cell) the room is the cell's width.
pub fn unbroken_value(ui: &mut Ui, text: impl Into<RichText>) -> Response {
    let text = text.into();
    let whole = text.text().to_owned();
    let galley = fit_value(ui, text, ui.available_width());
    let cut = galley.elided;
    let response = ui.add(egui::Label::new(galley).show_tooltip_when_elided(false));
    if cut {
        response.on_hover_text(whole)
    } else {
        response
    }
}

/// What [`fingerprint`] drew.
pub struct Fingerprint {
    /// The first characters of the value, with "…" when they are not all of it.
    pub value: Response,
    /// The copy button.
    pub copy: Response,
    /// The first characters are not the whole value (it then shows on hover).
    pub cut: bool,
}

/// A long fingerprint (e.g. a certificate's SHA-256) on one line (FRM-7, decision U-31): its
/// first `shown` characters, "…" when the value is longer, and an icon-only button that copies
/// the whole value to the clipboard. The whole value shows on hover over the characters when they
/// are not all of it, or when the room cuts them further. `copy_tooltip` names the button (BTN-5).
///
/// FRM-7 (decision U-31) does not set how many characters a fingerprint shows: the product
/// passes `shown`. `value` carries its style, as in [`unbroken_value`] (e.g.
/// `RichText::new(sha256).monospace()`).
pub fn fingerprint(
    ui: &mut Ui,
    value: impl Into<RichText>,
    shown: usize,
    copy_tooltip: &str,
) -> Fingerprint {
    let value = value.into();
    let whole = value.text().to_owned();
    let head: WidgetText = if whole.chars().count() > shown {
        // The first characters and "…", in the value's format.
        let job = WidgetText::from(value).into_layout_job(
            ui.style(),
            FontSelection::Style(TextStyle::Body),
            ui.text_valign(),
        );
        let format = job
            .sections
            .first()
            .map(|s| s.format.clone())
            .unwrap_or_default();
        let head: String = whole.chars().take(shown).chain(['…']).collect();
        LayoutJob::single_section(head, format).into()
    } else {
        value.into()
    };
    ui.horizontal(|ui| {
        // The room left by the copy button, as `icon_only_button` sizes it: the glyph and the
        // button padding, at least a square.
        let pad = ui.spacing().button_padding;
        let glyph = WidgetText::from(icon_text(Icon::Copy, ICON_SMALL))
            .into_galley(
                ui,
                Some(TextWrapMode::Extend),
                f32::INFINITY,
                TextStyle::Body,
            )
            .size()
            .x;
        let copy_w = (glyph + 2.0 * pad.x).max(ICON_SMALL + 2.0 * pad.y);
        let room = ui.available_width() - copy_w - ui.spacing().item_spacing.x;
        let galley = fit(ui, head, room.max(0.0));
        let cut = galley.elided || galley.text() != whole;
        let mut value = ui.add(egui::Label::new(galley).show_tooltip_when_elided(false));
        if cut {
            value = value.on_hover_text(&whole);
        }
        let copy = icon_only_button(ui, Icon::Copy, ICON_SMALL, copy_tooltip);
        if copy.clicked() {
            ui.ctx().copy_text(whole.clone());
        }
        Fingerprint { value, copy, cut }
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{self, TEST_ACCENT};
    use egui::{Context, Event, Pos2, Rect, ThemePreference, vec2};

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

    /// One pass of `add` in a column `width` wide.
    fn frame<R>(
        ctx: &Context,
        width: f32,
        events: Vec<Event>,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> (R, egui::FullOutput) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 400.0))),
            events,
            ..Default::default()
        };
        let mut add = Some(add);
        let mut got = None;
        let mut out = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                ui.allocate_ui(vec2(width, 300.0), |ui| {
                    ui.set_max_width(width);
                    got = Some((add.take().unwrap())(ui));
                });
            });
        });
        out.textures_delta.clear();
        (got.unwrap(), out)
    }

    /// The galleys of every text drawn, nested lists flattened.
    fn galleys(out: &egui::FullOutput) -> Vec<Arc<Galley>> {
        fn flat(s: &egui::Shape, into: &mut Vec<Arc<Galley>>) {
            match s {
                egui::Shape::Vec(v) => v.iter().for_each(|s| flat(s, into)),
                egui::Shape::Text(t) => into.push(t.galley.clone()),
                _ => {}
            }
        }
        let mut all = Vec::new();
        for c in &out.shapes {
            flat(&c.shape, &mut all);
        }
        all
    }

    /// How many times `text` was drawn whole and how many cut, in the passes after the pointer
    /// moved onto the value (a tooltip draws it whole once more).
    fn drawn_after_hover(ctx: &Context, width: f32, text: &str) -> (usize, usize, Rect) {
        let (rect, _) = frame(ctx, width, Vec::new(), |ui| unbroken_value(ui, text).rect);
        frame(ctx, width, vec![Event::PointerMoved(rect.center())], |ui| {
            unbroken_value(ui, text)
        });
        let (mut whole, mut cut) = (0, 0);
        for _ in 0..3 {
            let (_, out) = frame(ctx, width, Vec::new(), |ui| unbroken_value(ui, text));
            let drawn: Vec<_> = galleys(&out)
                .into_iter()
                .filter(|g| g.text() == text)
                .collect();
            whole = whole.max(drawn.iter().filter(|g| !g.elided).count());
            cut = cut.max(drawn.iter().filter(|g| g.elided).count());
        }
        (whole, cut, rect)
    }

    const CIPHER: &str = "TLS13_AES_256_GCM_SHA384";

    /// A value too long for its room stays on one line and ends in "…", within the room; the
    /// whole value shows on hover.
    #[test]
    fn a_long_value_ends_in_an_ellipsis_with_a_tooltip() {
        let ctx = ctx();
        for width in [60.0, 90.0, 120.0] {
            let (galley, _) = frame(&ctx, width, Vec::new(), |ui| {
                fit_value(ui, CIPHER, ui.available_width())
            });
            assert!(galley.elided, "{width}: cut");
            assert_eq!(galley.rows.len(), 1, "{width}: one line");
            let shown = galley.rows[0].text();
            let kept = shown
                .strip_suffix('…')
                .unwrap_or_else(|| panic!("{width}: {shown:?} ends in …"));
            assert!(CIPHER.starts_with(kept), "{width}: {shown:?}");
            assert!(
                galley.size().x <= width + 0.01,
                "{width}: {:?}",
                galley.size()
            );
            assert_eq!(galley.text(), CIPHER, "the galley keeps the whole value");
            let (whole, cut, _) = drawn_after_hover(&ctx, width, CIPHER);
            assert_eq!(
                (whole, cut),
                (1, 1),
                "{width}: cut, and whole in the tooltip"
            );
        }
    }

    /// A value that fits is drawn whole and has no tooltip.
    #[test]
    fn a_value_that_fits_has_no_tooltip() {
        let ctx = ctx();
        let (whole, cut, rect) = drawn_after_hover(&ctx, 400.0, CIPHER);
        assert_eq!((whole, cut), (1, 0), "drawn once, not cut, no tooltip");
        assert!(rect.width() > 0.0);
        // Exactly as wide as its room (a table column as wide as its widest value) is whole too.
        let mut w = 0.0;
        let _ = frame(&ctx, 400.0, Vec::new(), |ui| {
            w = crate::table::shown_value_width(ui, [CIPHER], TextStyle::Body, None);
        });
        let (galley, _) = frame(&ctx, w, Vec::new(), |ui| fit_value(ui, CIPHER, w));
        assert!(!galley.elided, "{w}");
    }

    /// Identifiers, dates and addresses never break into a second line, in a room where a
    /// wrapping label would break them (one galley row).
    #[test]
    fn a_value_does_not_break_inside_a_word() {
        let ctx = ctx();
        for text in [
            CIPHER,
            "Dec 7 10:21:03 2026 GMT ~ Mar 7 10:21:03 2027 GMT",
            "ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff/128",
            "vEthernet (WSL (Hyper-V firewall))",
        ] {
            let (rows, out) = frame(&ctx, 70.0, Vec::new(), |ui| {
                let wrapped = ui.add(egui::Label::new(text).wrap()).rect;
                unbroken_value(ui, egui::RichText::new(text).monospace());
                wrapped
            });
            assert!(rows.height() > 20.0, "{text}: a wrapping label breaks it");
            let cut: Vec<_> = galleys(&out)
                .into_iter()
                .filter(|g| g.text() == text && g.elided)
                .collect();
            assert_eq!(cut.len(), 1, "{text}");
            assert_eq!(cut[0].rows.len(), 1, "{text}: one line");
        }
    }

    const SHA256: &str = "A0:A1:A2:A3:A4:A5:A6:A7:A8:A9:AA:AB:AC:AD:AE:AF:\
                          B0:B1:B2:B3:B4:B5:B6:B7:B8:B9:BA:BB:BC:BD:BE:BF";

    /// A long fingerprint shows its first characters and "…" on one line, the whole value on
    /// hover, and a copy button named by its tooltip that puts the whole value on the clipboard.
    #[test]
    fn a_fingerprint_shows_its_start_and_copies_the_whole() {
        let ctx = ctx();
        let add =
            |ui: &mut Ui| fingerprint(ui, egui::RichText::new(SHA256).monospace(), 11, "Copy");
        let (fp, out) = frame(&ctx, 400.0, Vec::new(), add);
        assert!(fp.cut);
        let head = galleys(&out)
            .into_iter()
            .find(|g| g.text().starts_with("A0:"))
            .expect("drawn");
        assert_eq!(head.text(), "A0:A1:A2:A3…");
        assert_eq!(head.rows.len(), 1);
        assert!(fp.copy.rect.left() >= fp.value.rect.right());
        // The copy button: a click copies the whole value.
        let at = fp.copy.rect.center();
        let click = |pressed| Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(&ctx, 400.0, vec![Event::PointerMoved(at), click(true)], add);
        let (_, out) = frame(&ctx, 400.0, vec![click(false)], add);
        assert!(
            out.platform_output
                .commands
                .contains(&egui::OutputCommand::CopyText(SHA256.to_owned())),
            "{:?}",
            out.platform_output.commands
        );
        // A short value is whole: not cut, no "…".
        let (fp, out) = frame(&ctx, 400.0, Vec::new(), |ui| {
            fingerprint(ui, "A0:A1", 11, "Copy")
        });
        assert!(!fp.cut);
        assert!(
            galleys(&out)
                .iter()
                .any(|g| g.text() == "A0:A1" && !g.elided)
        );
    }
}
