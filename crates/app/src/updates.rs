//! Keeping Cascade Engine up to date. The launcher asks GitHub as it opens, without
//! waiting for the answer. When a newer build is out it offers it: Update
//! now downloads it, checked against its published checksum, and it
//! installs when the window closes, or at once with Restart to update.
//! A copy that wasn't installed (one run from a build's zip) is only told
//! a newer build is out: the `updater` crate refuses to download or
//! install for it.

use crate::branding;
use eframe::egui;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use updater::{Release, Status};

/// An installer to start once the window has closed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Pending {
    /// The downloaded, checked installer.
    pub(crate) installer: PathBuf,
    /// Whether to open Cascade again afterwards.
    pub(crate) relaunch: bool,
}

/// Shared between the window and `main`, which starts the installer once
/// the window is gone.
pub(crate) type PendingSlot = Arc<Mutex<Option<Pending>>>;

/// Where the updates stand, as the launcher shows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum State {
    /// Not asked yet.
    NotChecked,
    /// Asking GitHub.
    Checking,
    /// This copy is the newest build.
    UpToDate(u64),
    /// A newer build is out, and not one the person chose to skip.
    Available(Release),
    /// A newer build is out, but it's the one skipped.
    Skipped(u64),
    /// Downloading the newer build.
    Downloading(u64),
    /// Downloaded and checked, ready to install.
    Ready {
        /// Its number.
        build: u64,
        /// The installer.
        installer: PathBuf,
    },
    /// Built from the code, so it has no build number and never updates.
    FromSource,
    /// The check or the download didn't work, and why.
    Failed(String),
}

/// The launcher's side of updating.
pub(crate) struct Updates {
    /// This copy: its build, whether it was installed, where updates go.
    pub(crate) copy: updater::Copy,
    /// Where things stand.
    pub(crate) state: State,
    /// The build the person chose to skip, if any.
    pub(crate) skipped: Option<u64>,
    /// Whether `skipped` changed since it was last saved.
    skip_unsaved: bool,
    /// Whether the person asked (Check now), so a skipped build is offered.
    asked: bool,
    /// The check or download under way.
    work: Option<Receiver<Status>>,
    /// The installer to start when the window closes.
    pending: PendingSlot,
}

impl Updates {
    /// The updates for `copy`, remembering the `skipped` build.
    pub(crate) fn new(copy: updater::Copy, skipped: Option<u64>, pending: PendingSlot) -> Self {
        Self {
            copy,
            state: State::NotChecked,
            skipped,
            skip_unsaved: false,
            asked: false,
            work: None,
            pending,
        }
    }

    /// Asks GitHub, quietly as the launcher opens (`asked` false) or
    /// because the person pressed Check now.
    pub(crate) fn check(&mut self, ctx: &egui::Context, asked: bool) {
        self.asked = asked;
        self.state = State::Checking;
        let ctx = ctx.clone();
        self.work = Some(updater::start(source(), self.copy.clone(), move || {
            ctx.request_repaint()
        }));
    }

    /// Downloads the newer build being offered.
    pub(crate) fn update_now(&mut self, ctx: &egui::Context) {
        let State::Available(release) = &self.state else {
            return;
        };
        let ctx = ctx.clone();
        self.work = Some(updater::start_download(
            source(),
            self.copy.clone(),
            release.clone(),
            move || ctx.request_repaint(),
        ));
    }

    /// Stops offering the build being offered, until a newer one comes.
    pub(crate) fn skip(&mut self) {
        if let State::Available(release) = &self.state {
            self.skipped = Some(release.build);
            self.skip_unsaved = true;
            self.state = State::Skipped(release.build);
        }
    }

    /// The skipped build, once, when it has changed and needs saving.
    pub(crate) fn take_unsaved_skip(&mut self) -> Option<Option<u64>> {
        std::mem::take(&mut self.skip_unsaved).then_some(self.skipped)
    }

    /// Takes in what the check or download has said since the last frame.
    pub(crate) fn frame(&mut self) {
        let Some(work) = &self.work else {
            return;
        };
        let statuses: Vec<Status> = work.try_iter().collect();
        for status in statuses {
            if status.is_final() {
                self.work = None;
            }
            self.follow(status);
        }
    }

    /// Moves on with one step of the check or download.
    pub(crate) fn follow(&mut self, status: Status) {
        self.state = match status {
            Status::Checking => State::Checking,
            Status::UpToDate(build) => State::UpToDate(build),
            Status::Available(release) => {
                if updater::should_offer(release.build, self.skipped, self.asked) {
                    State::Available(release)
                } else {
                    State::Skipped(release.build)
                }
            }
            Status::Downloading(build) => State::Downloading(build),
            Status::Ready { build, installer } => {
                self.set_pending(&installer, false);
                State::Ready { build, installer }
            }
            Status::FromSource => State::FromSource,
            Status::Failed(why) => State::Failed(why),
        };
    }

    /// Installs the ready build now: Cascade closes, updates and opens again.
    pub(crate) fn restart_to_update(&mut self, ctx: &egui::Context) {
        if let State::Ready { installer, .. } = &self.state {
            let installer = installer.clone();
            self.set_pending(&installer, true);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// Takes the downloaded build waiting to install when Cascade closes, to
    /// hand on to the editor's copy as the launcher closes.
    pub(crate) fn hand_on(&self) -> Option<PathBuf> {
        let mut pending = self.pending.lock().ok()?;
        pending.take().map(|p| p.installer)
    }

    /// Puts back a build taken by `hand_on` when the editor didn't start.
    pub(crate) fn put_back(&self, installer: PathBuf) {
        self.set_pending(&installer, false);
    }

    fn set_pending(&self, installer: &std::path::Path, relaunch: bool) {
        if let Ok(mut pending) = self.pending.lock() {
            *pending = Some(Pending {
                installer: installer.to_path_buf(),
                relaunch,
            });
        }
    }
}

/// Where GitHub's builds are, and who's asking.
pub(crate) fn source() -> updater::Source {
    updater::Source {
        repo: branding::UPDATE_REPO.to_string(),
        installer_name: branding::INSTALLER_NAME.to_string(),
        user_agent: format!("{}/{}", branding::APP_ID, env!("CARGO_PKG_VERSION")),
    }
}

/// This copy: its build, whether it was installed, where updates go.
pub(crate) fn this_copy() -> updater::Copy {
    let installed = std::env::current_exe().is_ok_and(|exe| updater::is_installed(&exe));
    updater::Copy {
        build: updater::this_build(),
        installed,
        folder: updater::updates_folder(branding::APP_ID),
    }
}

/// The page listing every build.
pub(crate) fn releases_page() -> String {
    format!("https://github.com/{}/releases", branding::UPDATE_REPO)
}

/// A slot holding `installer`, handed on by the launcher: it installs
/// when the editor's copy closes.
pub(crate) fn handed_on(installer: PathBuf) -> PendingSlot {
    Arc::new(Mutex::new(Some(Pending {
        installer,
        relaunch: false,
    })))
}

/// Starts the pending installer, if any: called once the window is gone.
pub(crate) fn install_pending(pending: &PendingSlot) {
    let Some(pending) = pending.lock().ok().and_then(|mut p| p.take()) else {
        return;
    };
    // Nothing more can be shown: the window has closed. A failure leaves
    // this copy as it was, and the next start offers the build again.
    let _ = updater::start_installer(&this_copy(), &pending.installer, pending.relaunch);
}

#[cfg(test)]
#[path = "updates_tests.rs"]
mod tests;
