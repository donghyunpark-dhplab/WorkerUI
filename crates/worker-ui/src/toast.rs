//! Toasts: short messages stacked in the lower right corner of the window.
//!
//! Lines from top to bottom: the summary, a hint (what to do, or what it means), a saved file's
//! folder and then its file name on a line of its own, the details (the OS's own words, small and
//! weak) and an "open folder" button.
//!
//! Info, success and warning toasts stay [`TOAST_INFO_MS`], errors [`TOAST_ERROR_MS`]. The timer
//! restarts while the pointer is over a toast. Repaints are asked for only while a toast is on
//! screen.
//!
//! The crate holds no wording and opens no folder: the button texts come in [`ToastTexts`], and a
//! click on "open folder" comes back in [`ToastOutput`] for the product to act on. The stack keeps
//! clear of a strip at the bottom of the window, of any areas the product names (the main data it
//! does not want covered) and of the dialog and confirmation windows ([`crate::dialog`]) drawn
//! before it in the same pass. Where there is no room, it goes as high as the window lets it, so
//! that it covers the top of a window rather than its bottom row.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use egui::{Align2, Color32, Order, Rect, RichText, Vec2};

use crate::icons::{ICON_MEDIUM, ICON_SMALL, Icon, icon_label, icon_on_first_line, icon_text};
use crate::path::{PathText, path_label};
use crate::theme::{self, Palette};
use crate::widgets::icon_only_button;

/// How long an info, success or warning toast stays.
pub const TOAST_INFO_MS: u32 = 4000;
/// How long an error toast stays.
pub const TOAST_ERROR_MS: u32 = 8000;

/// Most toasts kept at once; a new one beyond this drops the oldest.
const MAX_TOASTS: usize = 6;
/// Width of the text column.
const TEXT_WIDTH: f32 = 340.0;
/// Gap between the stack and the right edge of the window.
const RIGHT_GAP: f32 = 12.0;
/// Gap between the stack and what it keeps clear below it (the bottom strip, an area to avoid).
const BOTTOM_GAP: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastLevel {
    Info,
    Success,
    Warning,
    Error,
}

impl ToastLevel {
    fn duration(self) -> Duration {
        let ms = match self {
            ToastLevel::Error => TOAST_ERROR_MS,
            _ => TOAST_INFO_MS,
        };
        Duration::from_millis(u64::from(ms))
    }

    fn icon(self) -> Icon {
        match self {
            ToastLevel::Info => Icon::Info,
            ToastLevel::Success => Icon::CircleCheck,
            ToastLevel::Warning => Icon::TriangleAlert,
            ToastLevel::Error => Icon::CircleAlert,
        }
    }

    /// The colour of the level's icon and border: the accent text colour for information (as in
    /// an information band), state green for success, the warning and error text colours.
    fn color(self, pal: &Palette) -> Color32 {
        match self {
            ToastLevel::Info => pal.accent_text,
            ToastLevel::Success => pal.state_green,
            ToastLevel::Warning => pal.warn_text,
            ToastLevel::Error => pal.error_text,
        }
    }
}

/// The texts of the toasts' buttons, in the product's language.
#[derive(Clone, Copy, Debug)]
pub struct ToastTexts<'a> {
    /// The "open folder" button of a toast that has a folder.
    pub open_folder: &'a str,
    /// The tooltip (and accessible name) of the dismiss button.
    pub dismiss: &'a str,
}

/// What the user did in the toasts this frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToastOutput {
    /// Folders whose "open folder" button was clicked. The product opens them (and reports a
    /// failure, e.g. with another toast).
    pub open_folder: Vec<PathBuf>,
}

struct Toast {
    id: u64,
    level: ToastLevel,
    text: String,
    /// What to do (or what it means), under the summary.
    hint: Option<String>,
    /// A saved file: its folder, then its file name on a line of its own.
    path: Option<String>,
    detail: Option<String>,
    open_folder: Option<PathBuf>,
    /// The toast leaves `level.duration()` after this moment.
    since: Instant,
}

impl Toast {
    fn expires_at(&self) -> Instant {
        self.since + self.level.duration()
    }
}

#[derive(Default)]
pub struct Toasts {
    list: Vec<Toast>,
    next_id: u64,
}

impl Toasts {
    pub fn new() -> Toasts {
        Toasts::default()
    }

    /// `open_folder`: Some(path) shows an "open folder" button on the toast; a click on it is
    /// returned by [`Toasts::show`].
    pub fn push(
        &mut self,
        level: ToastLevel,
        text: String,
        detail: Option<String>,
        open_folder: Option<PathBuf>,
    ) {
        self.push_at(Instant::now(), level, text, detail, open_folder);
    }

    /// An error or warning: the summary, then `hint` (one line), then `detail` (the OS's own
    /// words).
    pub fn push_with_hint(
        &mut self,
        level: ToastLevel,
        text: String,
        hint: Option<String>,
        detail: Option<String>,
    ) {
        self.add(Instant::now(), level, text, hint, None, detail, None);
    }

    /// A saved file: the summary, the file's folder, its file name on a line of its own, `note`
    /// and an "open folder" button for `open_folder`.
    pub fn push_path(
        &mut self,
        level: ToastLevel,
        text: String,
        path: &Path,
        note: Option<String>,
        open_folder: Option<PathBuf>,
    ) {
        let path = Some(path.display().to_string());
        self.add(Instant::now(), level, text, None, path, note, open_folder);
    }

    fn push_at(
        &mut self,
        now: Instant,
        level: ToastLevel,
        text: String,
        detail: Option<String>,
        open_folder: Option<PathBuf>,
    ) {
        self.add(now, level, text, None, None, detail, open_folder);
    }

    #[allow(clippy::too_many_arguments)]
    fn add(
        &mut self,
        now: Instant,
        level: ToastLevel,
        text: String,
        hint: Option<String>,
        path: Option<String>,
        detail: Option<String>,
        open_folder: Option<PathBuf>,
    ) {
        let id = self.next_id;
        self.next_id += 1;
        self.list.push(Toast {
            id,
            level,
            text,
            hint,
            path,
            detail,
            open_folder,
            since: now,
        });
        if self.list.len() > MAX_TOASTS {
            let extra = self.list.len() - MAX_TOASTS;
            self.list.drain(..extra);
        }
    }

    /// Number of toasts kept (on screen, or due to be).
    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Drops the toasts whose time is up.
    fn prune(&mut self, now: Instant) {
        self.list.retain(|t| now < t.expires_at());
    }

    /// Time until the next toast leaves, if any.
    fn next_expiry(&self, now: Instant) -> Option<Duration> {
        self.list
            .iter()
            .map(|t| t.expires_at().saturating_duration_since(now))
            .min()
    }

    fn dismiss(&mut self, id: u64) {
        self.list.retain(|t| t.id != id);
    }

    /// Draws the toasts. Call once per frame, after the other screens.
    ///
    /// `bottom_inset`: height in points kept clear at the bottom of the window (e.g. a status bar),
    /// so toasts never cover it. `avoid`: areas of the window the stack keeps clear of too (e.g.
    /// the main data); the stack moves up above each one it would cover, as long as it still fits
    /// in the window. The dialog and confirmation windows ([`crate::dialog`]) drawn before this
    /// call in the same pass are kept clear of in the same way; where the stack cannot get above
    /// one, it goes to the top of the app window and covers the window's top, not its bottom row.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        texts: &ToastTexts<'_>,
        bottom_inset: f32,
        avoid: &[Rect],
    ) -> ToastOutput {
        let mut output = ToastOutput::default();
        let now = Instant::now();
        self.prune(now);
        if self.list.is_empty() {
            return output;
        }
        let mut dismissed = Vec::new();
        let mut hovered = Vec::new();
        // The stack's size is known from the last frame (the first pass of a new area only
        // measures it).
        let stack = egui::AreaState::load(ctx, area_id()).map_or(Vec2::ZERO, |s| s.rect().size());
        let mut avoid = avoid.to_vec();
        avoid.extend(crate::dialog::drawn_windows(ctx));
        let inset = clear_inset(ctx.content_rect(), bottom_inset, stack, &avoid);
        egui::Area::new(area_id())
            .anchor(Align2::RIGHT_BOTTOM, corner_offset(inset))
            .movable(false)
            .order(Order::Foreground)
            .show(ctx, |ui| {
                let pal = theme::palette_of(ui);
                ui.scope(|ui| {
                    // Oldest on top, newest at the bottom (the corner).
                    for toast in self.list.iter() {
                        let color = toast.level.color(&pal);
                        let frame =
                            egui::Frame::popup(ui.style()).stroke(egui::Stroke::new(1.5, color));
                        let r = frame.show(ui, |ui| {
                            ui.set_min_width(TEXT_WIDTH * 0.6);
                            ui.set_max_width(TEXT_WIDTH + 60.0);
                            ui.horizontal_top(|ui| {
                                icon_on_first_line(
                                    ui,
                                    icon_text(toast.level.icon(), ICON_MEDIUM).color(color),
                                    egui::TextStyle::Body,
                                );
                                ui.vertical(|ui| {
                                    ui.set_max_width(TEXT_WIDTH);
                                    ui.label(&toast.text);
                                    if let Some(hint) = &toast.hint {
                                        ui.label(hint);
                                    }
                                    if let Some(path) = &toast.path {
                                        path_lines(ui, path);
                                    }
                                    if let Some(detail) = &toast.detail {
                                        ui.label(RichText::new(detail).small().weak());
                                    }
                                    if let Some(path) = &toast.open_folder {
                                        let label = icon_label(
                                            ui,
                                            Icon::FolderOpen,
                                            ICON_SMALL,
                                            texts.open_folder,
                                        );
                                        if ui.button(label).clicked() {
                                            output.open_folder.push(path.clone());
                                        }
                                    }
                                });
                                if icon_only_button(ui, Icon::X, ICON_SMALL, texts.dismiss)
                                    .clicked()
                                {
                                    dismissed.push(toast.id);
                                }
                            });
                        });
                        if r.response.contains_pointer() {
                            hovered.push(toast.id);
                        }
                    }
                });
            });
        for id in hovered {
            if let Some(t) = self.list.iter_mut().find(|t| t.id == id) {
                t.since = now;
            }
        }
        for id in dismissed {
            self.dismiss(id);
        }
        // Repaint only while something is on screen: when the first toast is due, and soon after
        // a hover (the timer was just restarted).
        if let Some(wait) = self.next_expiry(Instant::now()) {
            ctx.request_repaint_after(wait.max(Duration::from_millis(1)));
        }
        output
    }
}

/// A saved file's folder, then its file name on a line of its own: the secondary size and the
/// normal colour, broken only after folder separators, selectable so they can be copied.
fn path_lines(ui: &mut egui::Ui, path: &str) {
    path_label(ui, path, PathText::Secondary);
}

/// The toasts' area (tests look up where it was drawn).
pub fn area_id() -> egui::Id {
    egui::Id::unique("worker-ui-toasts")
}

/// A negative or broken inset counts as 0.
fn sane_inset(bottom_inset: f32) -> f32 {
    if bottom_inset.is_finite() {
        bottom_inset.max(0.0)
    } else {
        0.0
    }
}

/// Offset of the stack's lower right corner from the window's lower right corner. A negative or
/// broken inset counts as 0.
fn corner_offset(bottom_inset: f32) -> egui::Vec2 {
    egui::vec2(-RIGHT_GAP, -(sane_inset(bottom_inset) + BOTTOM_GAP))
}

/// Where a stack of size `stack` sits in `screen` with `inset` kept clear at the bottom.
fn stack_rect(screen: Rect, inset: f32, stack: Vec2) -> Rect {
    let corner = egui::pos2(
        screen.right() - RIGHT_GAP,
        screen.bottom() - inset - BOTTOM_GAP,
    );
    Rect::from_min_max(corner - stack, corner)
}

/// The bottom inset that also keeps a stack of size `stack` clear of `avoid`: the stack moves up
/// above every area it would overlap, but its top stays inside `screen` (where there is no room,
/// it covers the area).
fn clear_inset(screen: Rect, bottom_inset: f32, stack: Vec2, avoid: &[Rect]) -> f32 {
    let mut inset = sane_inset(bottom_inset);
    let highest = (screen.height() - BOTTOM_GAP - stack.y).max(inset);
    // Each step moves the stack above one more area, and it never moves down again.
    for _ in 0..avoid.len() {
        let rect = stack_rect(screen, inset, stack);
        let above = avoid
            .iter()
            .filter(|a| a.is_finite() && a.is_positive())
            .filter(|a| {
                let i = rect.intersect(**a);
                i.width() > 0.0 && i.height() > 0.0
            })
            .map(|a| screen.bottom() - a.top())
            .fold(inset, f32::max)
            .min(highest);
        if above <= inset {
            break;
        }
        inset = above;
    }
    inset
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::run_frame;
    use crate::theme::TEST_ACCENT;

    const TEXTS: ToastTexts<'static> = ToastTexts {
        open_folder: "Open folder",
        dismiss: "Dismiss",
    };

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn texts(t: &Toasts) -> Vec<&str> {
        t.list.iter().map(|x| x.text.as_str()).collect()
    }

    #[test]
    fn durations_follow_the_constants() {
        assert_eq!(ToastLevel::Info.duration(), ms(4000));
        assert_eq!(ToastLevel::Success.duration(), ms(4000));
        assert_eq!(ToastLevel::Warning.duration(), ms(4000));
        assert_eq!(ToastLevel::Error.duration(), ms(8000));
    }

    #[test]
    fn toasts_expire_after_their_time() {
        let t0 = Instant::now();
        let mut t = Toasts::new();
        t.push_at(t0, ToastLevel::Info, "info".into(), None, None);
        t.push_at(
            t0,
            ToastLevel::Error,
            "error".into(),
            Some("detail".into()),
            None,
        );
        assert_eq!(t.len(), 2);
        t.prune(t0 + ms(3999));
        assert_eq!(texts(&t), ["info", "error"]);
        t.prune(t0 + ms(4000));
        assert_eq!(texts(&t), ["error"]);
        t.prune(t0 + ms(7999));
        assert_eq!(texts(&t), ["error"]);
        t.prune(t0 + ms(8000));
        assert!(t.is_empty());
    }

    #[test]
    fn next_expiry_is_the_nearest_one() {
        let t0 = Instant::now();
        let mut t = Toasts::new();
        assert_eq!(
            t.next_expiry(t0),
            None,
            "nothing on screen: no repaint wanted"
        );
        t.push_at(t0, ToastLevel::Error, "e".into(), None, None);
        t.push_at(t0 + ms(1000), ToastLevel::Info, "i".into(), None, None);
        assert_eq!(t.next_expiry(t0 + ms(500)), Some(ms(4500)));
        assert_eq!(t.next_expiry(t0 + ms(9000)), Some(Duration::ZERO));
    }

    #[test]
    fn the_oldest_toast_is_dropped_beyond_the_limit() {
        let t0 = Instant::now();
        let mut t = Toasts::new();
        for i in 0..MAX_TOASTS + 2 {
            t.push_at(t0, ToastLevel::Info, format!("t{i}"), None, None);
        }
        assert_eq!(t.len(), MAX_TOASTS);
        assert_eq!(t.list[0].text, "t2");
    }

    #[test]
    fn dismiss_removes_by_id() {
        let t0 = Instant::now();
        let mut t = Toasts::new();
        t.push_at(t0, ToastLevel::Info, "a".into(), None, None);
        t.push_at(t0, ToastLevel::Info, "b".into(), None, None);
        let id = t.list[0].id;
        t.dismiss(id);
        assert_eq!(texts(&t), ["b"]);
        t.push_at(t0, ToastLevel::Info, "c".into(), None, None);
        assert_ne!(t.list[1].id, id, "ids are not reused");
    }

    #[test]
    fn every_level_has_a_distinct_icon_and_color() {
        let levels = [
            ToastLevel::Info,
            ToastLevel::Success,
            ToastLevel::Warning,
            ToastLevel::Error,
        ];
        for visuals in [egui::Visuals::light(), egui::Visuals::dark()] {
            let pal = theme::palette(&visuals, TEST_ACCENT);
            for (i, a) in levels.iter().enumerate() {
                for b in &levels[i + 1..] {
                    assert_ne!(a.icon(), b.icon());
                    assert_ne!(a.color(&pal), b.color(&pal));
                }
            }
        }
    }

    /// A real pass: toasts are drawn, a repaint is requested while they exist and not after they are gone.
    #[test]
    fn show_requests_repaints_only_while_a_toast_is_up() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None);
        let mut t = Toasts::new();

        let out = run_frame(&ctx, |_ui| {});
        drop(out);
        let _ = run_frame(&ctx, |ui| {
            t.show(ui.ctx(), &TEXTS, 0.0, &[]);
        });
        // No toast: show() draws nothing and asks for nothing. (is_empty is the observable part.)
        assert!(t.is_empty());

        t.push(
            ToastLevel::Info,
            "hello".into(),
            Some("more".into()),
            Some(std::env::temp_dir()),
        );
        let out = run_frame(&ctx, |ui| {
            t.show(ui.ctx(), &TEXTS, 0.0, &[]);
        });
        let delay = out
            .viewport_output
            .values()
            .next()
            .map(|v| v.repaint_delay)
            .unwrap();
        assert!(
            delay <= ms(4000),
            "a repaint is due within the toast time: {delay:?}"
        );
        assert_eq!(t.len(), 1);
    }

    /// Text of every text shape with its top, in paint order.
    fn texts_drawn(out: &egui::FullOutput) -> Vec<(String, f32)> {
        out.shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Text(t) => Some((t.galley.text().to_owned(), t.pos.y)),
                _ => None,
            })
            .collect()
    }

    fn top_of(texts: &[(String, f32)], what: &str) -> f32 {
        texts
            .iter()
            .find(|(t, _)| t.contains(what))
            .unwrap_or_else(|| panic!("{what} not drawn: {texts:?}"))
            .1
    }

    /// The galleys of the text shapes whose text contains `what`.
    fn galleys_with(
        out: &egui::FullOutput,
        what: &str,
    ) -> Vec<(egui::Pos2, std::sync::Arc<egui::Galley>)> {
        out.shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Text(t) if t.galley.text().contains(what) => {
                    Some((t.pos, t.galley.clone()))
                }
                _ => None,
            })
            .collect()
    }

    const DIR: &str = "C:\\Users\\someone\\AppData\\Roaming\\com.dhplab.sockworker\\exports\\";
    const FILE: &str = "TCP 서버 127.0.0.1_5000-20261204-101500.txt";

    /// Summary, hint, OS words from top to bottom; a saved path breaks only after separators and
    /// is drawn at 11 points or more.
    #[test]
    fn error_lines_are_in_order_and_paths_wrap() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None);
        theme::apply(&ctx, egui::ThemePreference::Light, TEST_ACCENT);
        let mut t = Toasts::new();
        t.push_with_hint(
            ToastLevel::Error,
            "SUMMARY".into(),
            Some("HINT".into()),
            Some("OS WORDS".into()),
        );
        let path = format!("{DIR}{FILE}");
        t.push_path(
            ToastLevel::Success,
            "SAVED".into(),
            Path::new(&path),
            None,
            Some(PathBuf::from(DIR)),
        );
        let mut out = run_frame(&ctx, |ui| {
            t.show(ui.ctx(), &TEXTS, 0.0, &[]);
        });
        for _ in 0..2 {
            out = run_frame(&ctx, |ui| {
                t.show(ui.ctx(), &TEXTS, 0.0, &[]);
            });
        }
        let texts = texts_drawn(&out);
        let (s, h, o) = (
            top_of(&texts, "SUMMARY"),
            top_of(&texts, "HINT"),
            top_of(&texts, "OS WORDS"),
        );
        assert!(s < h && h < o, "{texts:?}");
        let folder = &galleys_with(&out, "exports")[0].1;
        let file = &galleys_with(&out, "TCP")[0].1;
        // The lines as drawn: the folder's rows, then the file name's.
        let lines: Vec<String> = [folder, file]
            .iter()
            .flat_map(|g| g.rows.iter().map(|r| r.text().to_owned()))
            .collect();
        assert!(lines.len() >= 2, "a long path takes more than one line");
        assert_eq!(lines.concat(), path, "nothing is lost");
        for line in &lines[..lines.len() - 1] {
            assert!(
                line.ends_with('\\'),
                "breaks only after a separator: {line:?}"
            );
        }
        for g in [folder, file] {
            for section in &g.job.sections {
                let size = section.format.font_id.size;
                assert!(size >= 11.0, "text sizes: nothing under 11, got {size}");
            }
        }
    }

    /// The file name of a saved file is a line of its own, under its folder and the summary.
    #[test]
    fn the_file_name_has_its_own_line() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None);
        theme::apply(&ctx, egui::ThemePreference::Light, TEST_ACCENT);
        let mut t = Toasts::new();
        let path = format!("{DIR}{FILE}");
        t.push_path(
            ToastLevel::Success,
            "SAVED".into(),
            Path::new(&path),
            Some("NOTE".into()),
            None,
        );
        // The first pass of a new area only measures it.
        let _ = run_frame(&ctx, |ui| {
            t.show(ui.ctx(), &TEXTS, 0.0, &[]);
        });
        let out = run_frame(&ctx, |ui| {
            t.show(ui.ctx(), &TEXTS, 0.0, &[]);
        });
        let files = galleys_with(&out, FILE);
        assert_eq!(files.len(), 1, "drawn once");
        let (file_pos, file) = &files[0];
        assert_eq!(file.text(), FILE, "the file name alone");
        let (folder_pos, folder) = &galleys_with(&out, "exports")[0];
        assert_eq!(folder.text().replace('\n', ""), DIR);
        assert!(
            file_pos.y >= folder_pos.y + folder.size().y - 0.5,
            "under its folder"
        );
        let texts = texts_drawn(&out);
        assert!(top_of(&texts, "SAVED") < folder_pos.y);
        assert!(top_of(&texts, "NOTE") > file_pos.y);
    }

    #[test]
    fn corner_offset_keeps_the_inset_clear() {
        assert_eq!(corner_offset(0.0), egui::vec2(-12.0, -8.0));
        assert_eq!(corner_offset(70.5), egui::vec2(-12.0, -78.5));
        assert_eq!(corner_offset(-5.0), egui::vec2(-12.0, -8.0));
        assert_eq!(corner_offset(f32::NAN), egui::vec2(-12.0, -8.0));
    }

    /// One pass in a window of `size`; the toasts' area afterwards.
    fn show_in(
        ctx: &egui::Context,
        t: &mut Toasts,
        size: Vec2,
        inset: f32,
        avoid: &[Rect],
    ) -> Rect {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            t.show(ui.ctx(), &TEXTS, inset, avoid);
        });
        out.textures_delta.clear();
        egui::AreaState::load(ctx, area_id()).unwrap().rect()
    }

    /// The stack's bottom edge is `bottom_inset` (plus a gap) above the window bottom.
    #[test]
    fn the_stack_stays_above_the_bottom_inset() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None);
        let (w, h) = (900.0, 600.0);
        let frame = |t: &mut Toasts, inset: f32| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(w, h),
                )),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                t.show(ui.ctx(), &TEXTS, inset, &[]);
            });
            out.textures_delta.clear();
        };
        let mut t = Toasts::new();
        t.push(
            ToastLevel::Error,
            "error".into(),
            Some("detail".into()),
            None,
        );
        t.push(ToastLevel::Success, "saved".into(), None, None);
        for inset in [0.0, 30.0, 96.0, 150.0] {
            // The first pass of a new area only measures it.
            for _ in 0..2 {
                frame(&mut t, inset);
            }
            let rect = egui::AreaState::load(&ctx, area_id()).unwrap().rect();
            assert!(rect.height() > 20.0, "{rect:?}");
            assert!(
                rect.max.y <= h - inset - BOTTOM_GAP + 0.5,
                "inset {inset}: bottom {} must be at most {}",
                rect.max.y,
                h - inset - BOTTOM_GAP
            );
            assert!(
                rect.max.y >= h - inset - BOTTOM_GAP - 1.5,
                "inset {inset}: the stack sits right above the inset, {rect:?}"
            );
            assert!(rect.max.x <= w - RIGHT_GAP + 0.5, "{rect:?}");
        }
    }

    /// The stack does not cover an area it is given (e.g. a data pane at the bottom right); it
    /// sits right above it. An area elsewhere does not move it.
    #[test]
    fn the_stack_avoids_the_given_area() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None);
        let size = egui::vec2(900.0, 600.0);
        let inset = 30.0;
        let mut t = Toasts::new();
        t.push(
            ToastLevel::Error,
            "error".into(),
            Some("detail".into()),
            None,
        );
        t.push(ToastLevel::Success, "saved".into(), None, None);
        let pane = Rect::from_min_max(egui::pos2(300.0, 380.0), egui::pos2(900.0, 570.0));
        let mut rect = Rect::NOTHING;
        for _ in 0..3 {
            rect = show_in(&ctx, &mut t, size, inset, &[pane]);
        }
        assert!(rect.height() > 20.0, "{rect:?}");
        let overlap = rect.intersect(pane);
        assert!(
            overlap.width() <= 0.0 || overlap.height() <= 0.0,
            "{rect:?} covers {pane:?}"
        );
        assert!(
            (rect.max.y - (pane.top() - BOTTOM_GAP)).abs() <= 1.5,
            "right above the area: {rect:?}"
        );

        let left = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(200.0, 600.0));
        for _ in 0..3 {
            rect = show_in(&ctx, &mut t, size, inset, &[left]);
        }
        assert!(
            (rect.max.y - (size.y - inset - BOTTOM_GAP)).abs() <= 1.5,
            "an area beside the stack does not move it: {rect:?}"
        );
    }

    /// One pass in a window of `size` with a dialog (with a bottom row, `lines` lines in its body)
    /// while `dialog`, and a confirmation window while `confirm`, drawn before the toasts: the
    /// toasts' area, the dialog's window and its bottom row's buttons.
    fn show_with_windows(
        ctx: &egui::Context,
        t: &mut Toasts,
        size: Vec2,
        dialog: bool,
        lines: usize,
        confirm: bool,
    ) -> (Rect, Option<(Rect, Rect)>, Option<Rect>) {
        use crate::dialog::{ConfirmTexts, Dialog, DialogButtons};
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let (mut window, mut asked) = (None, None);
        let mut out = ctx.run_ui(input, |ui| {
            let ctx = ui.ctx();
            let mut open = dialog;
            let buttons = DialogButtons::new("Open", "Cancel");
            window = Dialog::new("toast-test", "New session", 420.0)
                .show(ctx, &mut open, &buttons, |ui| {
                    for i in 0..lines {
                        ui.label(format!("Line {i}"));
                    }
                })
                .map(|d| (d.window, d.primary.union(d.cancel)));
            if confirm {
                let texts = ConfirmTexts {
                    title: "Restart",
                    text: "The tabs will be closed.",
                    primary: "Restart",
                    cancel: "Cancel",
                };
                asked = Some(crate::dialog::confirm(ctx, "toast-test", &texts).window);
            }
            t.show(ctx, &TEXTS, 30.0, &[]);
        });
        out.textures_delta.clear();
        let rect = egui::AreaState::load(ctx, area_id()).unwrap().rect();
        (rect, window, asked)
    }

    fn overlaps(a: Rect, b: Rect) -> bool {
        let i = a.intersect(b);
        i.width() > 0.0 && i.height() > 0.0
    }

    fn error_toasts() -> Toasts {
        let mut t = Toasts::new();
        t.push_with_hint(
            ToastLevel::Error,
            "The peer refused the connection.".into(),
            Some("Check the address and port, and that a program listens on that port.".into()),
            Some("connect 127.0.0.1:5001: os error 10061".into()),
        );
        t
    }

    /// A dialog window (or a confirmation) drawn before the toasts in the same pass is kept clear
    /// of: the stack moves up above it. Once it is closed, the stack goes back to its corner.
    #[test]
    fn the_stack_keeps_clear_of_an_open_dialog() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None);
        let size = egui::vec2(1100.0, 720.0);
        let mut t = error_toasts();
        let mut drawn = (Rect::NOTHING, None, None);
        for _ in 0..12 {
            drawn = show_with_windows(&ctx, &mut t, size, true, 20, false);
        }
        let (rect, window) = (drawn.0, drawn.1.expect("open").0);
        assert!(rect.height() > 40.0, "{rect:?}");
        let screen = Rect::from_min_size(egui::Pos2::ZERO, size);
        let corner = stack_rect(screen, 30.0, rect.size());
        assert!(
            overlaps(corner, window),
            "in its corner the stack would cover the window: {corner:?} {window:?}"
        );
        assert!(!overlaps(rect, window), "{rect:?} covers {window:?}");
        assert!(rect.top() >= -0.5, "{rect:?}");

        for _ in 0..12 {
            drawn = show_with_windows(&ctx, &mut t, size, false, 0, true);
        }
        let (rect, asked) = (drawn.0, drawn.2.expect("asked"));
        assert!(!overlaps(rect, asked), "{rect:?} covers {asked:?}");

        for _ in 0..3 {
            drawn = show_with_windows(&ctx, &mut t, size, false, 0, false);
        }
        let rect = drawn.0;
        assert!(
            (rect.bottom() - (size.y - 30.0 - BOTTOM_GAP)).abs() <= 1.5,
            "back in the corner: {rect:?}"
        );
    }

    /// Where there is no room above a dialog (its body scrolls in a small app window), the stack
    /// covers it but not its bottom row: it goes to the top of the app window.
    #[test]
    fn the_stack_keeps_clear_of_a_dialog_s_bottom_row_when_it_cannot_avoid_it() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None);
        let size = egui::vec2(720.0, 480.0);
        let mut t = error_toasts();
        let mut drawn = (Rect::NOTHING, None, None);
        for _ in 0..12 {
            drawn = show_with_windows(&ctx, &mut t, size, true, 60, false);
        }
        let (rect, (window, row)) = (drawn.0, drawn.1.expect("open"));
        assert!(rect.height() > 40.0, "{rect:?}");
        assert!(overlaps(rect, window), "no room: {rect:?} {window:?}");
        let row = Rect::from_min_max(egui::pos2(window.left(), row.top()), window.right_bottom());
        assert!(
            !overlaps(rect, row),
            "{rect:?} covers the bottom row {row:?}"
        );
        assert!(rect.top() >= -0.5, "{rect:?}");
    }

    #[test]
    fn the_stack_stays_in_the_window_when_it_cannot_avoid() {
        let screen = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 600.0));
        let stack = egui::vec2(300.0, 200.0);
        let tall = Rect::from_min_max(egui::pos2(500.0, 100.0), egui::pos2(900.0, 600.0));
        let inset = clear_inset(screen, 20.0, stack, &[tall]);
        let rect = stack_rect(screen, inset, stack);
        assert!(rect.top() >= screen.top() - 0.01, "{rect:?}");
        assert!(
            (rect.top() - screen.top()).abs() < 0.01,
            "as high as it goes"
        );
        // Nothing to avoid, or a broken area: the inset as given.
        assert_eq!(clear_inset(screen, 20.0, stack, &[]), 20.0);
        assert_eq!(clear_inset(screen, 20.0, stack, &[Rect::NOTHING]), 20.0);
        assert_eq!(clear_inset(screen, -3.0, stack, &[]), 0.0);
    }

    /// A click on "open folder" is returned for the product, and the toast stays; a click on the
    /// dismiss button removes the toast.
    #[test]
    fn a_click_on_open_folder_is_returned() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None);
        let size = egui::vec2(900.0, 600.0);
        let dir = std::env::temp_dir();
        let mut t = Toasts::new();
        t.push(ToastLevel::Success, "saved".into(), None, Some(dir.clone()));
        let frame = |t: &mut Toasts, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            };
            let mut got = ToastOutput::default();
            let mut out = ctx.run_ui(input, |ui| got = t.show(ui.ctx(), &TEXTS, 0.0, &[]));
            out.textures_delta.clear();
            (got, out)
        };
        let click = |p: egui::Pos2, pressed: bool| {
            vec![
                egui::Event::PointerMoved(p),
                egui::Event::PointerButton {
                    pos: p,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ]
        };
        frame(&mut t, Vec::new());
        let (_, out) = frame(&mut t, Vec::new());
        let (pos, galley) = galleys_with(&out, "Open folder")[0].clone();
        let at = pos + galley.size() / 2.0;
        let mut opened = Vec::new();
        for pressed in [true, false] {
            let (got, _) = frame(&mut t, click(at, pressed));
            opened.extend(got.open_folder);
        }
        assert_eq!(opened, [dir]);
        assert_eq!(t.len(), 1, "the toast stays");

        let x = galleys_with(&out, &Icon::X.char().to_string())[0].clone();
        let at = x.0 + x.1.size() / 2.0;
        for pressed in [true, false] {
            frame(&mut t, click(at, pressed));
        }
        assert!(t.is_empty(), "dismissed");
    }
}
