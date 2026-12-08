//! Tests over all the parts at once: what every part draws keeps to the text and icon sizes, and
//! an icon sits centred on the line of the text next to it.

use std::path::Path;

use egui::{Align, Context, FontFamily, Pos2, Rect, ThemePreference, Ui, vec2};

use crate::dialog::{ConfirmTexts, Dialog, DialogButtons, confirm};
use crate::fold::Fold;
use crate::fonts::{self, ICON_FAMILY};
use crate::icons::{ICON_MEDIUM, ICON_SIZES, ICON_SMALL, Icon, icon_label};
use crate::panel::{PanelTexts, SidePanel};
use crate::path::{PathText, path_label};
use crate::status_bar::{StatusRight, status_bar, status_line};
use crate::table::{Column, ColumnHeadings, Columns, SortOrder, paint_selected_row, value_width};
use crate::tabs::{TAB_MAX_WIDTH, Tab, tab_strip};
use crate::theme::{self, TEST_ACCENT, TEXT_SIZES};
use crate::toast::{ToastLevel, ToastTexts, Toasts};
use crate::toggle_button::{ToggleButton, toggle_button};
use crate::toolbar::toolbar;
use crate::value::{fingerprint, unbroken_value};
use crate::widgets::{
    Choice, FactsGrid, FormGrid, NoticeKind, StateColor, checkbox_group, icon_only_button,
    notice_band, paint_dot, primary_button, segmented, segmented_grid, term_label, text_input,
};

const TEXTS: ToastTexts<'static> = ToastTexts {
    open_folder: "Open folder",
    dismiss: "Dismiss",
};

/// How far the vertical centre of an icon's glyph may be from the centre of the line of the text
/// next to it, in points. Measured on Windows (Segoe UI, Malgun Gothic) and to be measured on
/// Linux (Noto Sans CJK); provisional, a little above the largest value measured, until the
/// screens are checked on both OSes.
const ICON_CENTRE_TOLERANCE: f32 = 1.0;

/// Every part drawn in a central panel.
fn all_parts(ui: &mut Ui) {
    let mut pick = 1u8;
    let choices = [
        Choice::new(0u8, "Text").icon(Icon::Info),
        Choice::new(1u8, "Hex"),
        Choice::new(2u8, "Off").danger().tooltip("not checked"),
    ];
    let names = ["TCP client 127.0.0.1:5000", "UDP 0.0.0.0:6000"];
    let tabs: Vec<Tab<'_>> = names
        .iter()
        .map(|n| {
            Tab::new(n)
                .icon(Icon::Info, Some("Kind"))
                .state(StateColor::Green, Some("Open"))
        })
        .collect();
    tab_strip(ui, "tabs", &tabs, Some(0), TAB_MAX_WIDTH, "Close");
    toolbar(ui, "bar", &[false, true], &[false], |ui, block, i| {
        let _ = ui.button(format!("{block:?} {i}"));
    });
    // Toggle buttons, on and off, with and without an icon.
    ui.horizontal(|ui| {
        toggle_button(
            ui,
            ToggleButton::new(true, "Auto-scroll", "Follow new lines").icon(Icon::ChevronDown),
        );
        toggle_button(
            ui,
            ToggleButton::new(false, "Filter", "Hide the other rows").icon(Icon::Info),
        );
        toggle_button(ui, ToggleButton::new(false, "Pause", "Pause the log"));
    });
    segmented(ui, "seg", &mut pick, &choices);
    segmented_grid(ui, "grid", &mut pick, &choices, 2, Some(80.0));
    let label = icon_label(ui, Icon::FolderOpen, ICON_SMALL, "Open");
    primary_button(ui, None, label);
    primary_button(ui, Some("Not now."), "Save");
    let _ = ui.button("Cancel");
    icon_only_button(ui, Icon::X, ICON_MEDIUM, "Settings");
    icon_only_button(ui, Icon::X, ICON_SMALL, "Close");
    term_label(ui, "SNI", Some("Server name indication."));
    let grid = FormGrid::new(FormGrid::label_width_for(ui, &["Host", "Timeout"]), 220.0);
    let mut host = String::new();
    let mut timeout = String::from("x");
    grid.row(ui, "Host", None, None, |ui| {
        text_input(ui, &mut host, "127.0.0.1", false)
    });
    grid.row(ui, "Timeout", Some("A term."), Some("ms"), |ui| {
        text_input(ui, &mut timeout, "", true)
    });
    grid.error(ui, "Enter a whole number.");
    grid.hint(ui, "A hint.");
    let units = grid.unit_column(FormGrid::unit_width_for(ui, &["ms", "bytes"]));
    units.row(ui, "Interval", None, Some("ms"), |ui| {
        text_input(ui, &mut host, "", false)
    });
    let mut repeat = false;
    checkbox_group(ui, &mut repeat, "Repeat", |ui| {
        ui.label("every");
    });
    let facts = FactsGrid::new(
        FactsGrid::name_width_for(ui, &["Licence", "Data folder"]),
        300.0,
    );
    facts.heading(ui, "About");
    facts.text_row(ui, "Licence", "MIT OR Apache-2.0");
    facts.path_row(
        ui,
        "Data folder",
        "C:\\Users\\someone\\AppData\\Roaming\\example",
    );
    path_label(
        ui,
        "/home/someone/exports/capture.pcap",
        PathText::Secondary,
    );
    Fold::new("Advanced").show(ui, |ui| {
        ui.label("Folded away");
    });
    Fold::new("TLS details")
        .default_open(true)
        .show_unindented(ui, |ui| {
            ui.label("TLSv1.3");
        });
    for kind in [NoticeKind::Warning, NoticeKind::Info] {
        notice_band(ui, kind, "Needs administrator rights.", |ui| {
            primary_button(ui, None, "Restart as administrator");
        });
    }
    let long = "Packets of other programs are captured too. ".repeat(4);
    notice_band(ui, NoticeKind::Info, &long, |_| ());
    for state in [StateColor::Green, StateColor::Gray] {
        paint_dot(ui, state);
    }
    let heads = ColumnHeadings::new(ui, &["Time", "Length"]);
    let widths = heads.widths();
    let mono = egui::TextStyle::Monospace;
    let cols = Columns::new(
        6.0,
        14.0,
        &[
            Column {
                value_width: value_width(ui, "10:21:03.120", mono.clone()),
                heading_width: widths[0],
                align: Align::Min,
            },
            Column {
                value_width: value_width(ui, "9999999", mono),
                heading_width: widths[1],
                align: Align::Max,
            },
        ],
    );
    let (_, row) = ui.allocate_space(vec2(300.0, heads.height()));
    heads.paint(ui, row, &cols);
    // Headings that sort, sorted up and down, and a selected row.
    let sort_heads = ColumnHeadings::new_sortable(ui, &["Destination", "Metric"], &[true, true]);
    let widths = sort_heads.widths();
    let sort_cols = Columns::with_default_gap(
        6.0,
        &[
            Column {
                value_width: value_width(ui, "192.168.100.0/24", egui::TextStyle::Monospace),
                heading_width: widths[0],
                align: Align::Min,
            },
            Column {
                value_width: value_width(ui, "9999", egui::TextStyle::Body),
                heading_width: widths[1],
                align: Align::Max,
            },
        ],
    );
    for (salt, order) in [
        ("up", SortOrder::new(0, true)),
        ("down", SortOrder::new(1, false)),
    ] {
        let (_, row) = ui.allocate_space(vec2(300.0, sort_heads.height()));
        let mut order = order;
        sort_heads.paint_sortable(ui, salt, row, &sort_cols, &mut order);
    }
    let (_, selected) = ui.allocate_space(vec2(300.0, 18.0));
    paint_selected_row(ui, selected);
    ui.scope(|ui| {
        ui.set_max_width(120.0);
        unbroken_value(
            ui,
            egui::RichText::new("TLS13_AES_256_GCM_SHA384").monospace(),
        );
    });
    let sha256 = "A0:A1:A2:A3:A4:A5:A6:A7:A8:A9:AA:AB:AC:AD:AE:AF";
    fingerprint(ui, egui::RichText::new(sha256).monospace(), 11, "Copy");
    let right = StatusRight {
        text: "Standard user",
        tooltip: "Not elevated.",
    };
    status_bar(ui, Some(right), |ui| {
        status_line(ui, Some(StateColor::Green), &["Open", "1 connection"])
    });
}

/// The parts that are windows of their own, or panels of the root `Ui`.
fn all_windows(ctx: &Context) {
    let mut open = true;
    let buttons = DialogButtons::new("Open", "Cancel").icon(Icon::FolderOpen);
    Dialog::new("dialog", "New session", 420.0).show(ctx, &mut open, &buttons, |ui| {
        ui.label("Kind");
    });
    let mut open = true;
    Dialog::new("plain", "Settings", 360.0).show_plain(ctx, &mut open, |ui| {
        ui.label("Theme");
    });
    let texts = ConfirmTexts {
        title: "Restart as administrator",
        text: "3 tabs and their logs will be closed. Continue?",
        primary: "Restart",
        cancel: "Cancel",
    };
    confirm(ctx, "confirm", &texts);
}

/// Every toast line and button.
fn all_toasts() -> Toasts {
    let mut t = Toasts::new();
    t.push(ToastLevel::Info, "Info".into(), None, None);
    t.push_with_hint(
        ToastLevel::Error,
        "Error".into(),
        Some("Hint".into()),
        Some("OS words".into()),
    );
    t.push(ToastLevel::Warning, "Warning".into(), None, None);
    t.push_path(
        ToastLevel::Success,
        "Saved".into(),
        Path::new("/srv/exports/a.txt"),
        Some("Note".into()),
        Some(std::env::temp_dir()),
    );
    t
}

/// What every part, window and toast drew in the last of a few passes, in `theme`.
fn draw_all(theme: ThemePreference) -> egui::FullOutput {
    let ctx = Context::default();
    fonts::install(&ctx, None);
    theme::apply(&ctx, theme, TEST_ACCENT);
    let mut toasts = all_toasts();
    let input = || egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1100.0, 1400.0))),
        ..Default::default()
    };
    let mut out = None;
    // The first passes of new areas and windows only measure them; windows then fade in.
    for _ in 0..12 {
        let mut o = ctx.run_ui(input(), |ui| {
            let texts = PanelTexts {
                title: "Connections",
                hide: "Hide the panel",
                show: "Show the panel",
            };
            SidePanel::default().show(ui, "panel", &texts, |ui| {
                ui.label("Statistics");
            });
            egui::CentralPanel::default().show(ui, all_parts);
            all_windows(ui.ctx());
            toasts.show(ui.ctx(), &TEXTS, 0.0, &[]);
        });
        o.textures_delta.clear();
        out = Some(o);
    }
    out.unwrap()
}

/// Every text shape of a pass, nested lists flattened, with the clip rectangle it was drawn in.
fn text_shapes(out: &egui::FullOutput) -> Vec<(Rect, egui::epaint::TextShape)> {
    fn flat(clip: Rect, s: &egui::Shape, into: &mut Vec<(Rect, egui::epaint::TextShape)>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|s| flat(clip, s, into)),
            egui::Shape::Text(t) => into.push((clip, t.clone())),
            _ => {}
        }
    }
    let mut all = Vec::new();
    for c in &out.shapes {
        flat(c.clip_rect, &c.shape, &mut all);
    }
    all
}

/// (family, size, text) of every text section drawn with every part and toast, in both themes.
fn drawn_fonts() -> Vec<(FontFamily, f32, String)> {
    let mut found = Vec::new();
    for theme in [ThemePreference::Light, ThemePreference::Dark] {
        for (_, t) in text_shapes(&draw_all(theme)) {
            for section in &t.galley.job.sections {
                let range = section.byte_range.start.0..section.byte_range.end.0;
                let text = t.galley.job.text[range].to_owned();
                let f = &section.format.font_id;
                found.push((f.family.clone(), f.size, text));
            }
        }
    }
    found
}

/// Every text a part draws is one of the four text sizes (icons aside).
#[test]
fn every_text_of_a_part_is_one_of_the_four_sizes() {
    let found = drawn_fonts();
    let texts: Vec<_> = found
        .iter()
        .filter(|(family, _, _)| *family != FontFamily::Name(ICON_FAMILY.into()))
        .collect();
    assert!(texts.len() > 20, "{texts:?}");
    for (family, size, text) in &texts {
        assert!(
            TEXT_SIZES.contains(size),
            "{text:?} in {family:?} is {size}, not one of {TEXT_SIZES:?}"
        );
    }
    for wanted in [
        "Open folder",
        "OS words",
        "Enter a whole number.",
        "SNI",
        "a.txt",
        "Repeat",
        "MIT OR Apache-2.0",
        "capture.pcap",
        "Advanced",
        "Time",
        "Standard user",
        "New session",
        "Restart as administrator",
        "Connections",
        "UDP 0.0.0.0:6000",
        "Left 1",
        "Auto-scroll",
        "Filter",
        "Pause",
    ] {
        assert!(
            texts.iter().any(|(_, _, t)| t == wanted),
            "{wanted} drawn: {texts:?}"
        );
    }
}

/// Every icon a part draws is one of the four icon sizes, from the icon family.
#[test]
fn icons_use_the_four_sizes() {
    let found = drawn_fonts();
    let icons: Vec<_> = found
        .iter()
        .filter(|(family, _, _)| *family == FontFamily::Name(ICON_FAMILY.into()))
        .collect();
    for (_, size, text) in &icons {
        assert!(
            ICON_SIZES.contains(size),
            "icon {text:?} is {size}, not one of {ICON_SIZES:?}"
        );
    }
    // Every glyph drawn from the icon family, and every icon drawn from it.
    let icon_chars: Vec<char> = Icon::ALL.iter().map(|i| i.char()).collect();
    for (family, _, text) in &found {
        let is_icon = text.chars().any(|c| icon_chars.contains(&c));
        let in_family = *family == FontFamily::Name(ICON_FAMILY.into());
        assert_eq!(is_icon, in_family, "{text:?} in {family:?}");
    }
    for icon in Icon::ALL {
        let c = icon.char().to_string();
        assert!(
            icons.iter().any(|(_, _, t)| *t == c),
            "{} drawn",
            icon.lucide_name()
        );
    }
}

/// A glyph as drawn: whether it is an icon, the rectangle of its ink, the line box of its font
/// (from ascent to descent), the span of its advance, and the clip rectangle it was drawn in (a
/// window, an area).
struct Drawn {
    clip: Rect,
    chr: char,
    icon: bool,
    ink: Rect,
    line: egui::Rangef,
    span: egui::Rangef,
    size: f32,
}

fn drawn_glyphs(out: &egui::FullOutput) -> Vec<Drawn> {
    let mut all = Vec::new();
    for (clip, t) in text_shapes(out) {
        let icon_section = |s: &egui::text::LayoutSection| {
            s.format.font_id.family == FontFamily::Name(ICON_FAMILY.into())
        };
        let has_icon = t.galley.job.sections.iter().any(icon_section);
        for row in &t.galley.rows {
            for g in &row.glyphs {
                if g.chr.is_whitespace() || g.uv_rect.is_nothing() {
                    continue;
                }
                let base = t.pos + row.pos.to_vec2() + g.pos.to_vec2();
                let icon = has_icon && ('\u{E000}'..='\u{F8FF}').contains(&g.chr);
                all.push(Drawn {
                    clip,
                    chr: g.chr,
                    icon,
                    ink: Rect::from_min_size(base + g.uv_rect.offset, g.uv_rect.size),
                    line: egui::Rangef::new(
                        base.y - g.font_ascent,
                        base.y - g.font_ascent + g.font_height,
                    ),
                    span: egui::Rangef::new(base.x, base.x + g.advance_width),
                    size: g.font_height,
                });
            }
        }
    }
    all
}

/// An icon next to text sits centred on the text's line: the vertical centre of the icon's
/// glyph is within [`ICON_CENTRE_TOLERANCE`] of the centre of the line of the first letter after
/// it. Measured over every part that draws an icon before a text, in both themes.
#[test]
fn an_icon_is_centred_on_its_text() {
    let mut pairs = Vec::new();
    for theme in [ThemePreference::Light, ThemePreference::Dark] {
        let glyphs = drawn_glyphs(&draw_all(theme));
        for icon in glyphs.iter().filter(|g| g.icon) {
            let reach = icon.span.max + 2.0 * ICON_SMALL;
            let next = glyphs
                .iter()
                .filter(|g| !g.icon && g.clip == icon.clip)
                .filter(|g| g.span.min >= icon.span.max - 0.5 && g.span.min <= reach)
                .filter(|g| g.line.min < icon.ink.bottom() && g.line.max > icon.ink.top())
                .min_by(|a, b| a.span.min.total_cmp(&b.span.min));
            if let Some(text) = next {
                let off = icon.ink.center().y - text.line.center();
                pairs.push((theme, icon.chr, icon.size, text.chr, off));
            }
        }
    }
    let worst = pairs.iter().map(|p| p.4.abs()).fold(0.0, f32::max);
    for (theme, icon, size, text, off) in &pairs {
        eprintln!(
            "icon U+{:04X} ({size:.1}) before {text:?}, {theme:?}: {off:+.2}",
            *icon as u32
        );
    }
    eprintln!(
        "icon centring: {} pairs, largest offset {worst:.2}",
        pairs.len()
    );
    assert!(
        pairs.len() >= 8,
        "icons before texts measured: {}",
        pairs.len()
    );
    assert!(
        worst <= ICON_CENTRE_TOLERANCE,
        "an icon is {worst:.2} off the centre of its text's line"
    );
}
