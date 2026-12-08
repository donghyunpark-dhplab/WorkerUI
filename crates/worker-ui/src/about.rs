//! The about window the products share: app icon (optional), version, description, the company
//! logo for the theme and a read-only facts grid the product fills. Also the logo files, the
//! lookup of the third-party notices file and opening a file with the OS's program.
//!
//! The crate holds no wording: the title, the version line and the description come from the
//! product ([`AboutTexts`]), as do the grid rows. Neither the colours nor the proportions of the
//! logo are changed (BRAND).

use std::fmt::Debug;
use std::hash::Hash;
use std::io::{self, Cursor};
use std::path::{Path, PathBuf};
use std::process::Command;

use egui::{ColorImage, Context, Id, Image, TextureHandle, TextureOptions, Ui, vec2};

use crate::dialog::{Dialog, PlainDialogResponse};
use crate::widgets::FactsGrid;

/// The company logo for a light background (horizontal, 640 px wide).
pub const COMPANY_LOGO_PNG: &[u8] =
    include_bytes!("../assets/brand/dhplab-logo-horizontal-640.png");
/// The company logo for a dark background (the brand folder's on-dark file, reduced to 640 px the
/// same way as the light one).
pub const COMPANY_LOGO_ON_DARK_PNG: &[u8] =
    include_bytes!("../assets/brand/dhplab-logo-horizontal-on-dark-640.png");

/// Shown width of the logo (BRAND: at least 140).
const LOGO_W: f32 = 180.0;
/// Shown size of the app icon.
const APP_ICON: f32 = 72.0;
/// Space above and below the logo.
const LOGO_GAP: f32 = 8.0;

/// The logo file for the theme: the dark theme gets the on-dark file (BRAND). Only the given files
/// are picked, nothing is recoloured.
pub fn company_logo_png(dark_mode: bool) -> &'static [u8] {
    if dark_mode {
        COMPANY_LOGO_ON_DARK_PNG
    } else {
        COMPANY_LOGO_PNG
    }
}

/// The logo texture for the theme, loaded once per context.
pub fn company_logo(ctx: &Context, dark_mode: bool) -> TextureHandle {
    let name = if dark_mode {
        "company_logo_on_dark"
    } else {
        "company_logo"
    };
    png_texture(
        ctx,
        Id::unique(("worker-ui-company-logo", dark_mode)),
        name,
        company_logo_png(dark_mode),
    )
}

/// The texture of `png`, loaded once per context under `id`.
fn png_texture(ctx: &Context, id: Id, name: &str, png: &[u8]) -> TextureHandle {
    if let Some(t) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return t;
    }
    let image = decode_png(png).expect("the PNG is valid");
    let t = ctx.load_texture(name, image, TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    t
}

/// Decodes a PNG (any colour type, 8 or 16 bits) to straight RGBA.
fn decode_png(bytes: &[u8]) -> Result<ColorImage, png::DecodingError> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info()?;
    let mut buf = vec![
        0;
        reader
            .output_buffer_size()
            .expect("the PNG's size fits memory")
    ];
    let info = reader.next_frame(&mut buf)?;
    let data = &buf[..info.buffer_size()];
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => data.to_vec(),
        png::ColorType::Rgb => data
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => data
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        png::ColorType::Grayscale => data.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => unreachable!("EXPAND turns indexed colours into RGB(A)"),
    };
    Ok(ColorImage::from_rgba_unmultiplied(
        [info.width as usize, info.height as usize],
        &rgba,
    ))
}

/// Where a third-party notices file may be, for the program in `exe_dir`: next to it (Windows
/// installer, zip); on Linux also the doc folder next to `bin`
/// (`usr/bin/..` → `usr/share/doc/<package>`), which covers the deb (`/usr/...`) and the AppImage
/// (its `AppDir/usr/...`).
pub fn notices_candidates(exe_dir: &Path, file_name: &str, package: &str) -> Vec<PathBuf> {
    let mut v = vec![exe_dir.join(file_name)];
    if cfg!(target_os = "linux") {
        v.push(exe_dir.join("../share/doc").join(package).join(file_name));
    }
    v
}

/// Opens a file with the OS's default program: Windows explorer.exe, Linux xdg-open.
pub fn open_file(path: &Path) -> io::Result<()> {
    let program = if cfg!(windows) {
        "explorer.exe"
    } else {
        "xdg-open"
    };
    let mut child = Command::new(program).arg(path).spawn()?;
    // Waited for on a helper thread so a finished xdg-open does not stay a zombie.
    std::thread::Builder::new()
        .name("open-file-reaper".into())
        .spawn(move || {
            let _ = child.wait();
        })?;
    Ok(())
}

/// The product's wording of the about window.
#[derive(Clone, Copy, Debug)]
pub struct AboutTexts<'a> {
    /// The window's title, e.g. "About SockWorker".
    pub title: &'a str,
    /// The version line, already filled in, e.g. "Version 0.2.0".
    pub version: &'a str,
    pub description: &'a str,
}

/// The about window ([`Dialog`] without a bottom row): [app icon], version, description, the logo
/// for the theme, then the product's rows. Build it with [`About::new`], then call
/// [`About::show`] every frame, open or not (the dialog forgets its place when it closes).
#[derive(Clone, Copy, Debug)]
pub struct About<'a> {
    texts: AboutTexts<'a>,
    width: f32,
    app_icon: Option<&'a [u8]>,
    dialog: Dialog<'a>,
}

impl<'a> About<'a> {
    /// An about window whose content is `width` wide.
    pub fn new(id_salt: impl Hash + Debug, texts: AboutTexts<'a>, width: f32) -> Self {
        About {
            texts,
            width,
            app_icon: None,
            dialog: Dialog::new(id_salt, texts.title, width),
        }
    }

    /// The product's icon as a PNG: shown 72 × 72, centred at the top.
    pub fn app_icon(mut self, png: &'a [u8]) -> Self {
        self.app_icon = Some(png);
        self
    }

    /// Shows the window while `open` (the close button and Escape clear it). `fact_names` are
    /// every name the grid can show, for the width of its name column; `facts` draws the rows
    /// (and what belongs under the grid, such as a button or a [`crate::fold::Fold`]).
    pub fn show<R>(
        self,
        ctx: &Context,
        open: &mut bool,
        fact_names: &[&str],
        facts: impl FnOnce(&mut Ui, &FactsGrid) -> R,
    ) -> Option<PlainDialogResponse<R>> {
        let id_salt = self.dialog.id();
        let Self {
            texts,
            width,
            app_icon,
            dialog,
        } = self;
        dialog.show_plain(ctx, open, |ui| {
            // The head, centred (as RouteWorker 0.4.0): the app icon, the version, the
            // description, then the company logo for the theme above the facts. Clear space
            // around the logo: at least a quarter of the mark's height (BRAND).
            let logo = company_logo(ui.ctx(), ui.ctx().theme() == egui::Theme::Dark);
            let [lw, lh] = logo.size();
            ui.vertical_centered(|ui| {
                if let Some(png) = app_icon {
                    let key = (png.as_ptr() as usize, png.len());
                    let icon = png_texture(
                        ui.ctx(),
                        id_salt.with(("app-icon", key)),
                        "about_app_icon",
                        png,
                    );
                    ui.add(Image::new((icon.id(), vec2(APP_ICON, APP_ICON))));
                    ui.add_space(4.0);
                }
                ui.label(texts.version);
                ui.add_space(4.0);
                ui.add(egui::Label::new(texts.description).wrap());
                ui.add_space(LOGO_GAP);
                ui.add(Image::new((
                    logo.id(),
                    vec2(LOGO_W, LOGO_W * lh as f32 / lw as f32),
                )));
            });
            ui.add_space(LOGO_GAP);
            let name_w = FactsGrid::name_width_for(ui, fact_names);
            let value_w = (width - name_w - ui.spacing().item_spacing.x).floor();
            facts(ui, &FactsGrid::new(name_w, value_w))
        })
    }
}

/// A third-party notices row: the file's name and an open button. Without a `path` the button is
/// disabled and `missing_tip` is its tooltip (BTN-4). Returns the result of opening the file in
/// the frame the button was pressed, so the product can tell the user when it failed.
pub fn third_party_row(
    ui: &mut Ui,
    grid: &FactsGrid,
    name: &str,
    file_name: &str,
    open_label: &str,
    missing_tip: &str,
    path: Option<&Path>,
) -> Option<io::Result<()>> {
    grid.row(ui, name, |ui| {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(file_name).strong());
            let resp = ui
                .add_enabled(path.is_some(), egui::Button::new(open_label))
                .on_disabled_hover_text(missing_tip);
            match path {
                Some(p) if resp.clicked() => Some(open_file(p)),
                _ => None,
            }
        })
        .inner
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fonts;
    use crate::theme::{self, TEST_ACCENT};
    use egui::{Event, FullOutput, Pos2, Rect, ThemePreference};

    const TEXTS: AboutTexts<'static> = AboutTexts {
        title: "About Demo",
        version: "Version 1.2.3",
        description: "A demo of the shared about window.",
    };
    const WIDTH: f32 = 420.0;
    const NAMES: [&str; 2] = ["License", "Third-party licenses"];

    fn ctx(theme: ThemePreference) -> Context {
        let ctx = Context::default();
        fonts::install(&ctx, None);
        theme::apply(&ctx, theme, TEST_ACCENT);
        ctx.enable_accesskit();
        ctx
    }

    /// One pass of the window: its response and the output (texture changes dropped).
    fn frame(
        ctx: &Context,
        about: About<'_>,
        events: Vec<Event>,
    ) -> (FullOutput, Option<PlainDialogResponse<()>>) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1100.0, 720.0))),
            events,
            ..Default::default()
        };
        let mut open = true;
        let mut resp = None;
        let mut out = ctx.run_ui(input, |ui| {
            resp = about.show(ui.ctx(), &mut open, &NAMES, |ui, grid| {
                grid.text_row(ui, "License", "MIT OR Apache-2.0");
            });
        });
        out.textures_delta.clear();
        (out, resp)
    }

    fn settled(ctx: &Context, about: About<'_>) -> (FullOutput, PlainDialogResponse<()>) {
        frame(ctx, about, Vec::new());
        frame(ctx, about, Vec::new());
        let (out, resp) = frame(ctx, about, Vec::new());
        (out, resp.expect("open"))
    }

    /// The top of the text `what` and the bounds of the textured rectangles (images), drawn.
    fn text_top(out: &FullOutput, what: &str) -> f32 {
        out.shapes
            .iter()
            .find_map(|c| match &c.shape {
                egui::Shape::Text(t) if t.galley.text() == what => Some(t.pos.y),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{what} not drawn"))
    }

    /// The horizontal centre of the text `what`, drawn.
    fn text_centre_x(out: &FullOutput, what: &str) -> f32 {
        out.shapes
            .iter()
            .find_map(|c| match &c.shape {
                egui::Shape::Text(t) if t.galley.text() == what => {
                    Some(t.galley.rect.translate(t.pos.to_vec2()).center().x)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("{what} not drawn"))
    }

    fn images(out: &FullOutput) -> Vec<(egui::TextureId, Rect)> {
        out.shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Rect(r) if r.fill_texture_id() != egui::TextureId::default() => {
                    Some((r.fill_texture_id(), r.rect))
                }
                egui::Shape::Mesh(m) if m.texture_id != egui::TextureId::default() => {
                    Some((m.texture_id, m.calc_bounds()))
                }
                _ => None,
            })
            .collect()
    }

    /// A tiny PNG (2 × 2, RGBA) for an app icon.
    fn tiny_png() -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut enc = png::Encoder::new(&mut bytes, 2, 2);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().unwrap();
        w.write_image_data(&[255; 16]).unwrap();
        w.finish().unwrap();
        bytes
    }

    /// The logo follows the theme: the on-dark file in the dark theme (BRAND); both are valid
    /// 640 px wide PNGs, and a texture is loaded once per context.
    #[test]
    fn the_company_logo_follows_the_theme() {
        assert_eq!(company_logo_png(false), COMPANY_LOGO_PNG);
        assert_eq!(company_logo_png(true), COMPANY_LOGO_ON_DARK_PNG);
        assert_ne!(COMPANY_LOGO_PNG, COMPANY_LOGO_ON_DARK_PNG);
        for png in [COMPANY_LOGO_PNG, COMPANY_LOGO_ON_DARK_PNG] {
            assert_eq!(decode_png(png).unwrap().size[0], 640);
        }
        let ctx = Context::default();
        let light = company_logo(&ctx, false);
        let dark = company_logo(&ctx, true);
        assert_ne!(light.id(), dark.id());
        assert_eq!(company_logo(&ctx, true).id(), dark.id(), "loaded once");
        assert_eq!(company_logo(&ctx, false).id(), light.id(), "loaded once");
    }

    /// The notices next to the program first; the doc folder only on Linux.
    #[test]
    fn notices_are_looked_up_next_to_the_program() {
        let dir = Path::new("prog");
        let c = notices_candidates(dir, "NOTICES.txt", "demo");
        assert_eq!(c[0], dir.join("NOTICES.txt"));
        assert_eq!(c.len(), if cfg!(target_os = "linux") { 2 } else { 1 });
        if cfg!(target_os = "linux") {
            assert_eq!(c[1], dir.join("../share/doc/demo/NOTICES.txt"));
        }
    }

    /// In both themes: the version and the description are drawn, the logo of the theme is under
    /// the description and above the grid, the product's row is there, the window is `width` wide.
    #[test]
    fn the_window_shows_version_description_logo_and_rows() {
        for (pref, dark) in [
            (ThemePreference::Light, false),
            (ThemePreference::Dark, true),
        ] {
            let ctx = ctx(pref);
            let (out, resp) = settled(&ctx, About::new("t", TEXTS, WIDTH));
            let description = text_top(&out, TEXTS.description);
            assert!(text_top(&out, TEXTS.version) < description);
            let row = text_top(&out, "License");
            text_top(&out, "MIT OR Apache-2.0");
            let logo = company_logo(&ctx, dark);
            let imgs = images(&out);
            assert_eq!(imgs.len(), 1, "{imgs:?}");
            let (id, rect) = imgs[0];
            assert_eq!(id, logo.id(), "the logo of the theme");
            assert!(
                rect.top() >= description + LOGO_GAP,
                "{rect:?} under the text"
            );
            assert!(
                rect.bottom() + LOGO_GAP <= row + 0.5,
                "{rect:?} above the grid"
            );
            assert!((rect.width() - LOGO_W).abs() < 0.5);
            let centre = resp.window.center().x;
            assert!((rect.center().x - centre).abs() < 12.0, "centred");
            // The version and the description are centred too (as RouteWorker 0.4.0).
            for what in [TEXTS.version, TEXTS.description] {
                let x = text_centre_x(&out, what);
                assert!((x - centre).abs() < 12.0, "{what}: {x} vs {centre}");
            }
            // The window's content is `width` wide: the window adds its own margins around it.
            let margins = resp.window.width() - WIDTH;
            assert!((0.0..40.0).contains(&margins), "{:?}", resp.window);
        }
    }

    /// With an app icon: it is the first thing drawn, 72 × 72 and centred, above the version.
    #[test]
    fn an_app_icon_is_on_top() {
        let ctx = ctx(ThemePreference::Light);
        let png = tiny_png();
        let (out, resp) = settled(&ctx, About::new("t", TEXTS, WIDTH).app_icon(&png));
        let imgs = images(&out);
        assert_eq!(imgs.len(), 2, "{imgs:?}");
        let icon = imgs
            .iter()
            .find(|(_, r)| (r.width() - APP_ICON).abs() < 0.5)
            .expect("the icon");
        assert!((icon.1.height() - APP_ICON).abs() < 0.5);
        assert!(icon.1.bottom() <= text_top(&out, TEXTS.version));
        assert!((icon.1.center().x - resp.window.center().x).abs() < 12.0);
        let logo = imgs.iter().find(|(id, _)| *id != icon.0).unwrap();
        assert!(icon.1.top() < logo.1.top());
    }

    /// Escape closes the window, as the close button of its title bar does.
    #[test]
    fn escape_closes_the_window() {
        let ctx = ctx(ThemePreference::Light);
        settled(&ctx, About::new("t", TEXTS, WIDTH));
        let esc = Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let mut open = true;
        let about = About::new("t", TEXTS, WIDTH);
        let input = egui::RawInput {
            events: vec![esc],
            ..Default::default()
        };
        let _ = ctx.run_ui(input, |ui| {
            about.show(ui.ctx(), &mut open, &NAMES, |_, _| {});
        });
        assert!(!open);
    }

    /// Without a file the open button is disabled and says why; with one it is enabled.
    #[test]
    fn a_missing_notices_file_disables_the_button_and_says_why() {
        let tip = "The file is not installed.";
        for (path, enabled) in [(None, false), (Some(Path::new("N.txt")), true)] {
            let ctx = ctx(ThemePreference::Light);
            ctx.all_styles_mut(|s| s.interaction.tooltip_delay = 0.0);
            let run = |events: Vec<Event>| {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, 400.0))),
                    events,
                    ..Default::default()
                };
                let mut clicked = None;
                let mut out = ctx.run_ui(input, |ui| {
                    egui::CentralPanel::default().show(ui, |ui| {
                        let grid = FactsGrid::new(120.0, 300.0);
                        clicked = third_party_row(
                            ui,
                            &grid,
                            "Third-party",
                            "NOTICES.txt",
                            "Open",
                            tip,
                            path,
                        );
                    });
                });
                out.textures_delta.clear();
                (out, clicked)
            };
            run(Vec::new());
            let (out, _) = run(Vec::new());
            let update = out.platform_output.accesskit_update.as_ref().unwrap();
            let node = update
                .nodes
                .iter()
                .find(|(_, n)| n.label() == Some("Open"))
                .map(|(_, n)| n)
                .expect("the open button");
            assert_eq!(node.is_disabled(), !enabled);
            let b = node.bounds().unwrap();
            let at = Pos2::new(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32);
            let mut shown = false;
            let mut last = None;
            for _ in 0..4 {
                let (out, _) = run(vec![Event::PointerMoved(at)]);
                shown |= out
                    .shapes
                    .iter()
                    .any(|c| matches!(&c.shape, egui::Shape::Text(t) if t.galley.text() == tip));
                last = Some(out);
            }
            drop(last);
            assert_eq!(
                shown, !enabled,
                "the tooltip is there only without the file"
            );
        }
    }
}
