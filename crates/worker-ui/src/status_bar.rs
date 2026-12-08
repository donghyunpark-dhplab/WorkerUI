//! The status bar line: the parts of the line joined with " · " (one separator, no colon or full
//! stop added), cut with "…" to the room left (never just after a separator) and shown whole on
//! hover; at the right, an optional
//! word with a tooltip (e.g. the privilege the app runs with) after a separator line. The texts
//! never overlap each other or the separator.

use egui::{Align, Color32, Layout, Rect, Response, RichText, TextStyle, Ui};

use crate::widgets::{StateColor, paint_dot};

/// The separator between the parts of a status line.
pub const STATUS_SEPARATOR: &str = " · ";

/// `parts` joined with [`STATUS_SEPARATOR`]: each part trimmed, empty parts left out, so there is
/// exactly one separator between two parts and none at either end.
pub fn join_status<S: AsRef<str>>(parts: &[S]) -> String {
    parts
        .iter()
        .map(|p| p.as_ref().trim())
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(STATUS_SEPARATOR)
}

/// The word at the right end of a status bar.
#[derive(Clone, Copy, Debug)]
pub struct StatusRight<'a> {
    /// Drawn weak.
    pub text: &'a str,
    /// Shown on hover.
    pub tooltip: &'a str,
}

/// What [`status_bar`] drew.
pub struct StatusBar<R> {
    /// What `add_left` returned.
    pub inner: R,
    /// The separator line before the right word.
    pub separator: Option<Rect>,
    /// The right word.
    pub right: Option<Response>,
}

/// A status bar row: `add_left` (e.g. [`status_line`]) in the room the right word leaves, then
/// a separator and `right` at the right end.
pub fn status_bar<R>(
    ui: &mut Ui,
    right: Option<StatusRight<'_>>,
    add_left: impl FnOnce(&mut Ui) -> R,
) -> StatusBar<R> {
    ui.horizontal(|ui| match right {
        Some(word) => {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let right = ui
                    .label(RichText::new(word.text).weak())
                    .on_hover_text(word.tooltip);
                let separator = ui.separator().rect;
                let inner = ui
                    .with_layout(Layout::left_to_right(Align::Center), add_left)
                    .inner;
                StatusBar {
                    inner,
                    separator: Some(separator),
                    right: Some(right),
                }
            })
            .inner
        }
        None => StatusBar {
            inner: add_left(ui),
            separator: None,
            right: None,
        },
    })
    .inner
}

/// The status line: the state dot, then `parts` joined with " · " ([`join_status`]) on one line,
/// cut with "…" to the room left; the whole line shows on hover when it is cut. The cut comes
/// after the last part that fits whole; only when not even the first part fits is that part cut,
/// and then a space the cut would leave just before the "…" is left out.
pub fn status_line<S: AsRef<str>>(ui: &mut Ui, dot: Option<StateColor>, parts: &[S]) -> Response {
    if let Some(state) = dot {
        paint_dot(ui, state);
    }
    let line = join_status(parts);
    // The room the label gets, and the line and "…" laid out as the label lays them out (its
    // font, on the same pixels): egui cuts a line too long for its room after the last character
    // that still leaves room for "…".
    let room = ui.available_width();
    let font = TextStyle::Body.resolve(ui.style());
    let (chars, ends, ellipsis) = ui.ctx().fonts_mut(|f| {
        let galley = f.layout_no_wrap(line.clone(), font.clone(), Color32::PLACEHOLDER);
        let glyphs = galley.rows.iter().flat_map(|r| r.glyphs.iter());
        let chars: Vec<char> = glyphs.clone().map(|g| g.chr).collect();
        let ends: Vec<f32> = glyphs.map(|g| g.max_x()).collect();
        let ellipsis = f
            .layout_no_wrap("…".to_owned(), font, Color32::PLACEHOLDER)
            .size()
            .x;
        (chars, ends, ellipsis)
    });
    // Where each part but the last ends, in characters of the line.
    let sep = STATUS_SEPARATOR.chars().count();
    let mut part_ends = Vec::new();
    let mut at = 0;
    for part in parts
        .iter()
        .map(|p| p.as_ref().trim())
        .filter(|p| !p.is_empty())
    {
        at += part.chars().count();
        part_ends.push(at);
        at += sep;
    }
    part_ends.pop();
    if chars.len() != line.chars().count() {
        // Not one glyph a character: cut by characters only.
        part_ends.clear();
    }
    match cut_status(&chars, &ends, &part_ends, ellipsis, room) {
        None => ui.add(egui::Label::new(line).truncate()),
        // Give egui the room of the part kept and "…", and less than any character more (egui
        // may allow itself half a point more than the room), so that it cuts the line just there.
        Some(kept) => {
            let end = kept.checked_sub(1).map_or(0.0, |i| ends[i]);
            ui.scope(|ui| {
                ui.set_max_width(end + ellipsis + 0.05);
                ui.add(egui::Label::new(line).truncate())
            })
            .inner
        }
    }
}

/// How many characters of a line are kept when it is cut to `room` with "…" after it: `chars`
/// are its characters and `ends` where each one ends, `part_ends` where its parts end (in
/// characters, the last part left out), `ellipsis` the width of "…". Up to the end of the last
/// part that leaves room for "…"; when none does, as many characters as do, less the separator or
/// the spaces they would end in. `None` when the whole line fits.
pub(crate) fn cut_status(
    chars: &[char],
    ends: &[f32],
    part_ends: &[usize],
    ellipsis: f32,
    room: f32,
) -> Option<usize> {
    if ends.last().is_none_or(|end| *end <= room) {
        return None;
    }
    let mut kept = ends.partition_point(|end| end + ellipsis <= room);
    if let Some(part) = part_ends.iter().rev().find(|end| **end <= kept) {
        return Some(*part);
    }
    let separator = STATUS_SEPARATOR.trim();
    let trim = |kept: &mut usize| {
        while *kept > 0 && chars[*kept - 1].is_whitespace() {
            *kept -= 1;
        }
    };
    trim(&mut kept);
    if kept > 0 && separator.starts_with(chars[kept - 1]) {
        kept -= 1;
        trim(&mut kept);
    }
    Some(kept)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{self, TEST_ACCENT};

    const PARTS: [&str; 5] = [
        "Connected to fe80::1111:2222:3333:4444%12 port 5000",
        "1 connection",
        " Sent 1.2 KB ",
        "",
        "Received 30.5 KB",
    ];

    /// What one pass of a status bar `w` wide drew: the line's text, its rect and whether it was
    /// cut; the separator; the right word's rect.
    fn draw(w: f32) -> (String, Rect, bool, Rect, Rect) {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None);
        theme::apply(&ctx, egui::ThemePreference::Light, TEST_ACCENT);
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, 40.0))),
            ..Default::default()
        };
        let mut sep = Rect::NOTHING;
        let mut out = ctx.run_ui(input, |ui| {
            let right = StatusRight {
                text: "Standard user",
                tooltip: "Not elevated.",
            };
            let bar = status_bar(ui, Some(right), |ui| {
                status_line(ui, Some(StateColor::Green), &PARTS)
            });
            sep = bar.separator.unwrap();
        });
        out.textures_delta.clear();
        let mut line = None;
        let mut word = None;
        for c in &out.shapes {
            if let egui::Shape::Text(t) = &c.shape {
                // Where the text was laid out, not its ink (a glyph may draw a little past its
                // advance with some fonts).
                let r = t.galley.rect.translate(t.pos.to_vec2());
                if t.galley.text() == "Standard user" {
                    word = Some(r);
                } else if t.galley.text().contains("fe80") {
                    line = Some((t.galley.text().to_owned(), r, t.galley.elided));
                }
            }
        }
        let (text, rect, elided) = line.expect("status line drawn");
        (text, rect, elided, sep, word.expect("right word drawn"))
    }

    /// Parts are joined with one " · " (no doubled or trailing separator, no empty part); a line
    /// longer than the room is cut with "…".
    #[test]
    fn parts_join_with_one_dot_and_cut_with_an_ellipsis() {
        let joined = join_status(&PARTS);
        assert_eq!(
            joined,
            "Connected to fe80::1111:2222:3333:4444%12 port 5000 · 1 connection · Sent 1.2 KB · \
             Received 30.5 KB"
        );
        assert_eq!(joined.matches(STATUS_SEPARATOR).count(), 3);
        assert!(!joined.contains(". ·") && !joined.ends_with(' '));
        assert_eq!(join_status::<&str>(&[]), "");
        let (wide, _, elided, ..) = draw(1100.0);
        assert!(!elided, "fits in 1100");
        assert_eq!(wide, joined);
        let (_, _, elided, ..) = draw(400.0);
        assert!(elided, "cut with … in 400");
    }

    /// Where the room ends at a separator, the cut line does not end in it: the "…" follows the
    /// last part shown, never " · " or a space. The cut line is the start of the whole line, and
    /// the whole line shows on hover.
    #[test]
    fn a_cut_line_does_not_end_in_a_separator() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None);
        theme::apply(&ctx, egui::ThemePreference::Light, TEST_ACCENT);
        let parts = [
            "Ping finished 127.0.0.1",
            "Replies 5/5",
            "Loss 0%",
            "Round trip 0.1/0.2/0.4 ms",
            "Log 0.0/16 MB",
        ];
        let line = join_status(&parts);
        let mut at_separator = Vec::new();
        for w in 40..=480 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(w as f32, 40.0),
                )),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                ui.horizontal(|ui| status_line(ui, Some(StateColor::Gray), &parts));
            });
            out.textures_delta.clear();
            let galley = out
                .shapes
                .iter()
                .find_map(|c| match &c.shape {
                    egui::Shape::Text(t) if t.galley.text() == line => Some(t.galley.clone()),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("{w}: the line is drawn"));
            if !galley.elided {
                continue;
            }
            assert_eq!(galley.rows.len(), 1, "{w}: one line");
            let shown = galley.rows[0].text();
            let kept = shown
                .strip_suffix('…')
                .unwrap_or_else(|| panic!("{w}: {shown:?} ends in …"));
            assert!(line.starts_with(kept), "{w}: {shown:?}");
            assert!(
                !kept.ends_with(' ') && !kept.ends_with('·'),
                "{w}: {shown:?} ends in the separator"
            );
            if line[kept.len()..].starts_with(STATUS_SEPARATOR) {
                at_separator.push(w);
            }
        }
        assert!(
            !at_separator.is_empty(),
            "some widths end the room at a separator"
        );
    }

    /// A line too long for its room is cut after its last whole part: the text before "…" is the
    /// first parts joined, never the start of the next part. Only when not even the first part
    /// fits is it cut inside that part. Korean and English, in widths a quarter point apart.
    #[test]
    fn a_cut_line_ends_after_a_whole_part() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None);
        theme::apply(&ctx, egui::ThemePreference::Light, TEST_ACCENT);
        let lines: [&[&str]; 2] = [
            &[
                "Ping 끝남 127.0.0.1",
                "응답 5/5",
                "손실 0%",
                "왕복 0.03/0.04/0.05 ms",
                "로그 0.0/16 MB",
            ],
            &[
                "Ping finished 127.0.0.1",
                "Replies 5/5",
                "Loss 0%",
                "Round trip 0.03/0.04/0.05 ms",
                "Log 0.0/16 MB",
            ],
        ];
        for parts in lines {
            let line = join_status(parts);
            let whole: Vec<String> = (1..parts.len()).map(|n| join_status(&parts[..n])).collect();
            let (mut after_parts, mut inside_first) = (0, 0);
            for i in 0..(560 * 4) {
                let w = 40.0 + i as f32 / 4.0;
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, 40.0))),
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| {
                    ui.horizontal(|ui| status_line(ui, Some(StateColor::Gray), parts));
                });
                out.textures_delta.clear();
                let galley = out
                    .shapes
                    .iter()
                    .find_map(|c| match &c.shape {
                        egui::Shape::Text(t) if t.galley.text() == line => Some(t.galley.clone()),
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("{w}: the line is drawn"));
                if !galley.elided {
                    continue;
                }
                let shown = galley.rows[0].text();
                let kept = shown
                    .strip_suffix('…')
                    .unwrap_or_else(|| panic!("{w}: {shown:?} ends in …"));
                if whole.iter().any(|p| p == kept) {
                    after_parts += 1;
                } else {
                    assert!(
                        parts[0].starts_with(kept) && kept.len() < parts[0].len(),
                        "{w}: {shown:?} is not cut after a whole part"
                    );
                    inside_first += 1;
                }
            }
            assert!(
                after_parts > 0 && inside_first > 0,
                "{after_parts} {inside_first}"
            );
        }
    }

    /// The line, the separator and the right word do not overlap, wide or narrow, and the line
    /// stays in the window.
    #[test]
    fn status_texts_do_not_overlap() {
        for w in [1100.0, 720.0, 400.0] {
            let (_, line, _, sep, word) = draw(w);
            assert!(line.right() <= sep.left() + 0.5, "{w}: {line:?} vs {sep:?}");
            assert!(sep.right() <= word.left() + 0.5, "{w}: {sep:?} vs {word:?}");
            assert!(
                line.right() < word.left() - 4.0,
                "{w}: {line:?} vs {word:?}"
            );
            assert!(line.right() <= w + 0.5, "{w}: {line:?}");
            assert!(word.right() <= w + 0.5, "{w}: {word:?}");
        }
    }
}
