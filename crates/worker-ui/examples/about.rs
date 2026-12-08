//! The about window on its own: `cargo run --example about` (light) or `-- --dark`.
//! Needs a window system; the crate's tests do not run it.

use worker_ui::about::{About, AboutTexts, third_party_row};
use worker_ui::theme::{self, Accent};

const NAMES: [&str; 4] = ["License", "Copyright", "Third-party licenses", "Links"];

struct Demo {
    open: bool,
    icon: Vec<u8>,
}

/// A stand-in app icon (the crate has no product icon): a 128 px PNG, a blue rounded square with a
/// light bar, made here so the example needs no file.
fn demo_icon() -> Vec<u8> {
    const N: u32 = 128;
    let mut rgba = Vec::with_capacity((N * N * 4) as usize);
    for y in 0..N {
        for x in 0..N {
            let (cx, cy) = (x.min(N - 1 - x), y.min(N - 1 - y));
            let r = 24;
            let outside = cx < r && cy < r && (r - cx).pow(2) + (r - cy).pow(2) > r * r;
            let bar = (40..88).contains(&x) && (56..72).contains(&y);
            let px: [u8; 4] = if outside {
                [0, 0, 0, 0]
            } else if bar {
                [240, 244, 255, 255]
            } else {
                [37, 99, 235, 255]
            };
            rgba.extend_from_slice(&px);
        }
    }
    let mut bytes = Vec::new();
    let mut enc = png::Encoder::new(&mut bytes, N, N);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().expect("png header");
    w.write_image_data(&rgba).expect("png data");
    w.finish().expect("png end");
    bytes
}

impl eframe::App for Demo {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        egui::CentralPanel::default().show(ui, |_| {});
        let texts = AboutTexts {
            title: "About Worker Demo",
            version: "Version 0.3.0",
            description: "A demo of the about window the Worker products share.",
        };
        let about = About::new("example-about", texts, 420.0).app_icon(&self.icon);
        about.show(&ctx, &mut self.open, &NAMES, |ui, grid| {
            grid.text_row(ui, NAMES[0], "MIT OR Apache-2.0");
            grid.text_row(ui, NAMES[1], "Copyright (c) 2026 DHPLab Consulting");
            third_party_row(
                ui,
                grid,
                NAMES[2],
                "THIRD-PARTY-NOTICES.txt",
                "Open",
                "The notices file is not next to the program.",
                None,
            );
            // Links are rows the product gives (as RouteWorker 0.4.0).
            grid.row(ui, NAMES[3], |ui| {
                ui.vertical(|ui| {
                    ui.hyperlink_to("Product page", "https://dhplab.com");
                    ui.hyperlink_to("dhplab.com", "https://dhplab.com");
                    ui.hyperlink_to(
                        "GitHub repository",
                        "https://github.com/donghyunpark-dhplab/WorkerUI",
                    );
                });
            });
        });
    }
}

fn main() -> eframe::Result {
    let dark = std::env::args().any(|a| a == "--dark");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1100.0, 720.0]),
        ..Default::default()
    };
    eframe::run_native(
        "about",
        options,
        Box::new(move |cc| {
            worker_ui::fonts::install(&cc.egui_ctx, None);
            let preference = if dark {
                egui::ThemePreference::Dark
            } else {
                egui::ThemePreference::Light
            };
            theme::apply(&cc.egui_ctx, preference, Accent::default());
            Ok(Box::new(Demo {
                open: true,
                icon: demo_icon(),
            }))
        }),
    )
}
