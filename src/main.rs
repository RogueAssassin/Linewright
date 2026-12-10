#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Quillforge — a fast, free code editor with packages.

mod app;
mod buffer;
mod diagnostics;
mod diff;
mod editor;
mod formats;
mod fuzzy;
mod highlight;
mod packages;
mod settings;
mod snippets;
mod syntax;
mod theme;

use std::path::PathBuf;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let mut screenshot: Option<PathBuf> = None;
    let mut show = Vec::new();
    let mut files = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--screenshot" => match args.next() {
                Some(p) => screenshot = Some(PathBuf::from(p)),
                None => {
                    eprintln!("--screenshot needs a file name, for example: --screenshot shot.png");
                    std::process::exit(2);
                }
            },
            // with --screenshot: run a command first, e.g. --show command_palette
            "--show" => show.extend(args.next()),
            // used when making installers: --export-icon icon.png 256
            "--export-icon" => {
                let (Some(p), size) = (args.next(), args.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(256)) else {
                    eprintln!("--export-icon needs a file name");
                    std::process::exit(2);
                };
                let icon = app_icon(size.clamp(16, 1024));
                if let Some(dir) = std::path::Path::new(&p).parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                match image::RgbaImage::from_raw(icon.width, icon.height, icon.rgba).map(|img| img.save(&p)) {
                    Some(Ok(())) => std::process::exit(0),
                    _ => {
                        eprintln!("couldn't write {p}");
                        std::process::exit(1);
                    }
                }
            }
            _ => files.push(PathBuf::from(a)),
        }
    }

    set_app_id();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Quillforge Code Editor")
        .with_app_id("quillforge")
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([480.0, 320.0])
        // large, as macOS uses this for the Dock while the app runs
        .with_icon(app_icon(256));
    if screenshot.is_some() {
        // a check runs in the background: never take focus, stay behind other windows
        viewport = viewport.with_active(false);
        #[cfg(windows)]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    let mut options = eframe::NativeOptions { viewport, ..Default::default() };
    if screenshot.is_some() {
        options.run_and_return = true;
        #[cfg(target_os = "macos")]
        {
            options.event_loop_builder = Some(Box::new(|b| {
                use winit::platform::macos::EventLoopBuilderExtMacOS;
                b.with_activate_ignoring_other_apps(false);
            }));
        }
    }
    eframe::run_native("Quillforge", options, Box::new(move |cc| {
        let mut app = app::QuillApp::new(cc, screenshot, files);
        app.show_in_screenshot(show);
        Ok(Box::new(app))
    }))
}

/// Windows groups taskbar buttons by this ID. It must match the one the installer puts on the
/// shortcuts (the packager `identifier`), or a pinned shortcut and the window show separately.
fn set_app_id() {
    #[cfg(windows)]
    {
        #[link(name = "shell32")]
        extern "system" {
            fn SetCurrentProcessExplicitAppUserModelID(id: *const u16) -> i32;
        }
        let id: Vec<u16> = "app.quillforge.editor\0".encode_utf16().collect();
        // SAFETY: `id` is a NUL-terminated UTF-16 string that outlives the call.
        unsafe { SetCurrentProcessExplicitAppUserModelID(id.as_ptr()) };
    }
}

/// The app icon, drawn in code at any size: an ember-orange rounded square with a dark
/// quill nib over a "<" code mark.
fn app_icon(n: u32) -> egui::IconData {
    let n = n as usize;
    let s = n as f32 / 64.0; // design grid is 64 x 64
    let mut rgba = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let (fx, fy) = (x as f32 / s, y as f32 / s);
            let r = 12.0;
            let cx = fx.clamp(r, 63.0 - r);
            let cy = fy.clamp(r, 63.0 - r);
            let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
            if d > r + 0.5 {
                continue;
            }
            let alpha = ((r + 0.5 - d).clamp(0.0, 1.0) * 255.0) as u8;
            let t = (fx + fy) / 128.0;
            let (mut red, mut green, mut blue) = (255.0 - 40.0 * t, 140.0 - 60.0 * t, 66.0 + 30.0 * t);
            // "<" mark
            let chevron = (fx - 13.0 - (fy - 32.0).abs() * 0.7).abs() < 3.0 && (19.0..=45.0).contains(&fy);
            // quill: a slanted blade from top right to a nib at bottom centre, with a slit
            let along = (fx - 30.0) * 0.6 + (fy - 50.0) * -0.8; // distance along the blade
            let across = (fx - 30.0) * 0.8 + (fy - 50.0) * 0.6;
            let width = (along * 0.16).clamp(0.0, 6.0);
            let blade = (0.0..=40.0).contains(&along) && across.abs() < width;
            let slit = (2.0..=14.0).contains(&along) && across.abs() < 0.8;
            if (chevron || blade) && !slit {
                red = 31.0;
                green = 34.0;
                blue = 40.0;
            }
            let i = (y * n + x) * 4;
            rgba[i] = red as u8;
            rgba[i + 1] = green as u8;
            rgba[i + 2] = blue as u8;
            rgba[i + 3] = alpha;
        }
    }
    egui::IconData { rgba, width: n as u32, height: n as u32 }
}
