//! File paths on screen: a path breaks only after a folder separator (`\` or `/`), which stays at
//! the end of its line, and the file name has a line of its own. The text is the secondary size or
//! larger, and it can be selected and copied.

use egui::{Response, RichText, TextStyle, Ui};

use crate::widgets::text_width;

/// How a path is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathText {
    /// Secondary size, normal colour (e.g. the saved file of a toast).
    Secondary,
    /// Body size, strong colour: a value (e.g. a folder in a read-only facts grid).
    Value,
}

impl PathText {
    fn style(self) -> TextStyle {
        match self {
            PathText::Secondary => TextStyle::Small,
            PathText::Value => TextStyle::Body,
        }
    }

    fn rich(self, text: String) -> RichText {
        match self {
            PathText::Secondary => RichText::new(text).small(),
            PathText::Value => RichText::new(text).strong(),
        }
    }
}

/// Breaks `path` into lines no wider than `max_width` (by `measure`), only after a folder
/// separator (`\` or `/`), which stays at the end of its line. A part between separators wider
/// than the line is left whole.
pub fn wrap_at_separators(path: &str, max_width: f32, measure: impl Fn(&str) -> f32) -> String {
    let mut parts = Vec::new();
    let mut start = 0;
    for (i, c) in path.char_indices() {
        if matches!(c, '\\' | '/') {
            parts.push(&path[start..i + 1]);
            start = i + 1;
        }
    }
    if start < path.len() {
        parts.push(&path[start..]);
    }
    let mut out = String::with_capacity(path.len() + 8);
    let mut line = String::new();
    for part in parts {
        if !line.is_empty() && measure(&format!("{line}{part}")) > max_width {
            out.push_str(&line);
            out.push('\n');
            line.clear();
        }
        line.push_str(part);
    }
    out.push_str(&line);
    out
}

/// `path` split after its last folder separator: the folder, ending in its separator, and the
/// file name (empty when the path ends in a separator).
pub fn split_file_name(path: &str) -> (&str, &str) {
    match path.rfind(['\\', '/']) {
        Some(i) => path.split_at(i + 1),
        None => ("", path),
    }
}

/// What [`path_label`] drew.
pub struct PathLabel {
    /// The folder, broken after its separators to the width available; `None` without a folder.
    pub folder: Option<Response>,
    /// The file name on a line of its own; `None` when the path ends in a separator.
    pub file: Option<Response>,
}

/// A path: its folder, broken only after folder separators to the width available, then its file
/// name on a line of its own. Both can be selected and copied.
pub fn path_label(ui: &mut Ui, path: &str, look: PathText) -> PathLabel {
    let (folder, file) = split_file_name(path);
    let style = look.style();
    let width = ui.available_width();
    let folder = (!folder.is_empty()).then(|| {
        let lines = wrap_at_separators(folder, width, |s| text_width(ui, s, style.clone()));
        ui.add(egui::Label::new(look.rich(lines)).wrap().selectable(true))
    });
    let file = (!file.is_empty()).then(|| {
        ui.add(
            egui::Label::new(look.rich(file.to_owned()))
                .wrap()
                .selectable(true),
        )
    });
    PathLabel { folder, file }
}

/// A path as one text, e.g. a file the user must find or copy in a form: one line when it fits,
/// otherwise broken only after folder separators; the file name stays on the line of the folder
/// before it while it fits (unlike [`path_label`], which gives the file name a line of its own,
/// U-17). It can be selected and copied.
pub fn path_line(ui: &mut Ui, path: &str, look: PathText) -> Response {
    let style = look.style();
    let width = ui.available_width();
    let lines = wrap_at_separators(path, width, |s| text_width(ui, s, style.clone()));
    ui.add(egui::Label::new(look.rich(lines)).wrap().selectable(true))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::run_frame;

    #[test]
    fn paths_wrap_after_folder_separators() {
        let chars = |s: &str| s.chars().count() as f32;
        assert_eq!(
            wrap_at_separators("C:\\Users\\me\\exports\\a.txt", 13.0, chars),
            "C:\\Users\\me\\\nexports\\a.txt"
        );
        assert_eq!(
            wrap_at_separators("/home/me/.local/share/x.pcap", 10.0, chars),
            "/home/me/\n.local/\nshare/\nx.pcap"
        );
        // A part wider than the line stays whole; a short path stays one line.
        assert_eq!(
            wrap_at_separators("/a/very-long-name.txt", 5.0, chars),
            "/a/\nvery-long-name.txt"
        );
        assert_eq!(wrap_at_separators("x.txt", 100.0, chars), "x.txt");
        assert_eq!(wrap_at_separators("", 100.0, chars), "");
    }

    /// A path that fits is one line, file name included; a narrow column breaks it only after a
    /// separator.
    #[test]
    fn a_path_line_is_one_line_when_it_fits() {
        let path = "C:\\ACSWorker-demo\\config\\tls\\ca.pem";
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None);
        let mut wide = 0.0;
        run_frame(&ctx, |ui| {
            ui.set_width(600.0);
            wide = path_line(ui, path, PathText::Secondary).rect.height();
        });
        let mut narrow = 0.0;
        run_frame(&ctx, |ui| {
            ui.set_width(80.0);
            narrow = path_line(ui, path, PathText::Secondary).rect.height();
        });
        assert!(narrow > wide * 1.5, "{wide} {narrow}");
        let chars = |s: &str| s.chars().count() as f32;
        assert_eq!(wrap_at_separators(path, 100.0, chars), path);
    }

    #[test]
    fn a_path_splits_after_its_last_separator() {
        assert_eq!(split_file_name("C:\\a\\b.txt"), ("C:\\a\\", "b.txt"));
        assert_eq!(split_file_name("/a/b/c.pcap"), ("/a/b/", "c.pcap"));
        assert_eq!(split_file_name("x.txt"), ("", "x.txt"));
        assert_eq!(split_file_name("/a/"), ("/a/", ""));
    }

    /// In a narrow column every line of the folder ends in a separator, the file name is a line
    /// of its own under it, nothing is lost, and both can be selected; nothing is under the
    /// secondary size.
    #[test]
    fn a_path_label_breaks_after_separators_and_keeps_the_file_name_apart() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None);
        crate::theme::apply(
            &ctx,
            egui::ThemePreference::Light,
            crate::theme::TEST_ACCENT,
        );
        let path = "/home/someone/.local/share/com.example/exports/capture-1.pcap";
        for look in [PathText::Secondary, PathText::Value] {
            let mut got = None;
            let out = run_frame(&ctx, |ui| {
                ui.set_max_width(120.0);
                let p = path_label(ui, path, look);
                got = Some((p.folder.unwrap().rect, p.file.unwrap().rect));
            });
            let (folder_rect, file_rect) = got.unwrap();
            assert!(file_rect.top() >= folder_rect.bottom() - 0.5, "{look:?}");
            let galleys: Vec<_> = out
                .shapes
                .iter()
                .filter_map(|c| match &c.shape {
                    egui::Shape::Text(t) => Some(t.galley.clone()),
                    _ => None,
                })
                .collect();
            assert_eq!(galleys.len(), 2, "{look:?}");
            let (folder, file) = (&galleys[0], &galleys[1]);
            assert!(folder.rows.len() >= 2, "{look:?}: it breaks in 120");
            for row in &folder.rows {
                let text = row.text();
                assert!(text.ends_with('/'), "{look:?}: {text:?}");
            }
            assert_eq!(file.text(), "capture-1.pcap");
            assert_eq!(
                format!("{}{}", folder.text().replace('\n', ""), file.text()),
                path
            );
            for g in [folder, file] {
                for s in &g.job.sections {
                    assert!(s.format.font_id.size >= crate::theme::TEXT_SMALL);
                }
            }
        }
    }
}
