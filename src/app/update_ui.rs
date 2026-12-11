//! The update notice: checking and downloading happen off the main thread.

use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};

use eframe::egui::{self, Vec2};

use super::*;
use crate::update::{self, Release};

#[derive(Default)]
pub(crate) enum UpdateState {
    #[default]
    Idle,
    /// The flag is set when the person asked, so "up to date" and errors are worth showing.
    Checking(Receiver<Result<Option<Release>, String>>, bool),
    Available(Release),
    Downloading(Release, Receiver<Result<PathBuf, String>>),
    Failed(Release, String),
}

/// Runs `work` on its own thread and wakes the window when it is done.
fn background<T: Send + 'static>(ctx: &egui::Context, work: impl FnOnce() -> T + Send + 'static) -> Receiver<T> {
    let (send, receive) = channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let _ = send.send(work());
        ctx.request_repaint();
    });
    receive
}

impl LinewrightApp {
    pub(crate) fn check_for_updates(&mut self, ctx: &egui::Context, asked: bool) {
        if matches!(self.update, UpdateState::Downloading(..)) {
            return;
        }
        if asked {
            self.set_status("Checking for updates…");
        }
        self.update = UpdateState::Checking(background(ctx, || update::check(about::VERSION)), asked);
    }

    pub(crate) fn update_ui(&mut self, ctx: &egui::Context) {
        self.update = match std::mem::take(&mut self.update) {
            UpdateState::Checking(rx, asked) => match rx.try_recv() {
                Ok(Ok(Some(release))) => UpdateState::Available(release),
                Ok(result) => {
                    if asked {
                        self.set_status(result.err().unwrap_or_else(|| format!("Linewright {} is up to date", about::VERSION)));
                    }
                    UpdateState::Idle
                }
                Err(_) => UpdateState::Checking(rx, asked),
            },
            UpdateState::Downloading(release, rx) => match rx.try_recv() {
                Ok(Ok(path)) => {
                    if update::run_installer(&path) {
                        // the usual closing steps keep open tabs and unsaved work
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        UpdateState::Idle
                    } else {
                        UpdateState::Failed(release, "The installer was not started.".into())
                    }
                }
                Ok(Err(error)) => UpdateState::Failed(release, error),
                Err(_) => UpdateState::Downloading(release, rx),
            },
            other => other,
        };

        let (release, error, busy) = match &self.update {
            UpdateState::Available(r) => (r.clone(), None, false),
            UpdateState::Failed(r, e) => (r.clone(), Some(e.clone()), false),
            UpdateState::Downloading(r, _) => (r.clone(), None, true),
            _ => return,
        };
        let (mut install, mut later) = (false, false);
        egui::Window::new("Update available").collapsible(false).resizable(false).anchor(egui::Align2::RIGHT_BOTTOM, Vec2::new(-16.0, -40.0)).show(ctx, |ui| {
            ui.label(format!("Linewright {} is available. You have {}.", release.version, about::VERSION));
            if let Some(error) = &error {
                ui.colored_label(self.theme.accent, error);
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if busy {
                    ui.spinner();
                    ui.label("Downloading…");
                    return;
                }
                if release.installer.is_some() {
                    install = ui.button("Install update").clicked();
                    ui.hyperlink_to("Release notes", &release.page);
                } else {
                    ui.hyperlink_to("Open download page", &release.page);
                }
                later = ui.button("Later").clicked();
            });
        });
        if later {
            self.update = UpdateState::Idle;
        } else if install {
            if let Some(installer) = release.installer.clone() {
                self.update = UpdateState::Downloading(release, background(ctx, move || update::download(&installer)));
            }
        }
    }
}
