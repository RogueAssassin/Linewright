#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Linewright — a fast, free code editor with packages.

mod abbrev;
mod app;
mod buffer;
mod diagnostics;
mod diff;
mod editor;
mod editorconfig;
mod encoding;
mod fold;
mod font;
mod formats;
mod fuzzy;
mod highlight;
mod packages;
mod policy;
mod pretty;
mod settings;
mod snippets;
mod syntax;
mod theme;
mod update;
mod wrap;

use std::path::PathBuf;

use eframe::egui;

fn main() {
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
        .with_title("Linewright Code Editor")
        .with_app_id("linewright")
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
    #[cfg(windows)]
    use_directx(&mut options);
    let started = eframe::run_native("Linewright", options, Box::new(move |cc| {
        let mut app = app::LinewrightApp::new(cc, screenshot, files);
        app.show_in_screenshot(show);
        Ok(Box::new(app))
    }));
    if let Err(error) = started {
        report_startup_error(&error.to_string());
        std::process::exit(1);
    }
}

/// Draws with DirectX 12. Windows picks a graphics card if there is one and its own software
/// renderer if not. Setting LINEWRIGHT_SOFTWARE_RENDER=1 forces software, for faulty drivers.
#[cfg(windows)]
fn use_directx(options: &mut eframe::NativeOptions) {
    use eframe::{egui_wgpu, wgpu};
    let mut setup = egui_wgpu::WgpuSetupCreateNew::default();
    setup.instance_descriptor.backends = wgpu::Backends::DX12;
    if std::env::var_os("LINEWRIGHT_SOFTWARE_RENDER").is_some_and(|v| v == "1") {
        setup.native_adapter_selector = Some(std::sync::Arc::new(|adapters, _| {
            let software = adapters.iter().find(|a| a.get_info().device_type == wgpu::DeviceType::Cpu);
            software.cloned().ok_or_else(|| "no software renderer found".to_owned())
        }));
    }
    options.renderer = eframe::Renderer::Wgpu;
    options.wgpu_options.wgpu_setup = egui_wgpu::WgpuSetup::CreateNew(setup);
}

/// The release build has no console on Windows, so a failure to start is shown in a message box.
fn report_startup_error(error: &str) {
    let message = format!("Linewright could not start.\n\n{error}");
    eprintln!("{message}");
    rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("Linewright").set_description(message).show();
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
        let id: Vec<u16> = "app.linewright.editor\0".encode_utf16().collect();
        // SAFETY: `id` is a NUL-terminated UTF-16 string that outlives the call.
        unsafe { SetCurrentProcessExplicitAppUserModelID(id.as_ptr()) };
    }
}

/// The Linewright mark, drawn here so no image files ship with the source: an amber "L"
/// (a cursor and the line it sits on) holding three indented lines of code.
fn app_icon(n: u32) -> egui::IconData {
    // (left, top, right, bottom, corner radius, colour) on a 64 x 64 grid, painted in order
    const AMBER: [f32; 3] = [255.0, 178.0, 62.0];
    const SHAPES: [(f32, f32, f32, f32, f32, [f32; 3]); 5] = [
        (11.0, 10.0, 20.0, 54.0, 4.5, AMBER),
        (11.0, 45.0, 54.0, 54.0, 4.5, AMBER),
        (26.0, 12.0, 49.0, 18.5, 3.25, [238.0, 241.0, 248.0]),
        (33.0, 23.0, 54.0, 29.5, 3.25, [64.0, 214.0, 196.0]),
        (26.0, 34.0, 43.0, 40.5, 3.25, [137.0, 150.0, 186.0]),
    ];
    let n = n as usize;
    let s = n as f32 / 64.0;
    let mut rgba = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            // sample the middle of the pixel; the distance to an edge gives its coverage
            let (fx, fy) = ((x as f32 + 0.5) / s, (y as f32 + 0.5) / s);
            let cover = |l: f32, t: f32, r: f32, b: f32, radius: f32| {
                let dx = ((l + radius) - fx).max(fx - (r - radius));
                let dy = ((t + radius) - fy).max(fy - (b - radius));
                let outside = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius;
                (0.5 - outside * s).clamp(0.0, 1.0)
            };
            let alpha = cover(0.0, 0.0, 64.0, 64.0, 14.0);
            if alpha == 0.0 {
                continue;
            }
            // deep slate, a little lighter towards the top left
            let k = (fx + fy) / 128.0;
            let mut colour = [44.0 - 22.0 * k, 54.0 - 27.0 * k, 84.0 - 40.0 * k];
            for &(l, t, r, b, radius, paint) in &SHAPES {
                let c = cover(l, t, r, b, radius);
                for (have, want) in colour.iter_mut().zip(paint) {
                    *have += (want - *have) * c;
                }
            }
            let i = (y * n + x) * 4;
            rgba[i..i + 3].copy_from_slice(&colour.map(|v| v.round() as u8));
            rgba[i + 3] = (alpha * 255.0).round() as u8;
        }
    }
    egui::IconData { rgba, width: n as u32, height: n as u32 }
}
