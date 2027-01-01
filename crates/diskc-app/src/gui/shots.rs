//! Scripted screenshots for --shots <dir>. The script is a list of small steps that the window
//! walks through one per frame (or after a short wait), so it drives the real UI: the same
//! buttons are "clicked", the same confirmation is answered. Demo mode touches nothing real;
//! --live only performs a read-only scan and never confirms a cleanup.

use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Clone, Debug)]
pub enum ShotStep {
    /// Wait a fixed number of milliseconds, then continue.
    Wait(u64),
    /// Capture the window into dir/name.png and continue once the image has arrived.
    Shot(&'static str),
    /// Start a scan (demo or live, depending on how the window was opened).
    StartScan,
    /// Wait until no background job is running; gives up after the given milliseconds.
    WaitIdle(u64),
    /// Wait until the results screen is showing.
    WaitResults(u64),
    /// Expand the first n categories that have items.
    ExpandFirst(usize),
    /// Collapse every category.
    CollapseAll,
    /// Select every category, or restore each category's default selection.
    SelectAll(bool),
    /// Press "clean selected" as a user would.
    CleanClick,
    /// Wait until the confirmation dialog is showing.
    WaitConfirm(u64),
    /// Press "再想想".
    ConfirmCancel,
    /// Wait until the dialog is gone and nothing is running.
    WaitNoConfirm(u64),
    /// Press the confirm button of the dialog.
    ConfirmOk,
    /// Wait until the done screen is showing and nothing is running.
    WaitDone(u64),
    /// Switch to the space map tab (loading drives the first time).
    GoSpace,
    /// Wait until the space map shows a folder listing.
    WaitSpace(u64),
    /// Open the biggest folder in the current listing.
    EnterFirstFolder,
    /// Close the window.
    Close,
}

pub struct ShotScript {
    pub dir: PathBuf,
    pub steps: Vec<ShotStep>,
    pub index: usize,
    /// Deadline for the step currently being waited on.
    pub wait_until: Option<Instant>,
    /// Screenshot file that has been requested but not received yet.
    pub pending_file: Option<PathBuf>,
    pub pending_since: Option<Instant>,
    /// True once the screenshot for the current Shot step was requested.
    pub shot_requested: bool,
}

impl ShotScript {
    fn new(dir: &Path, steps: Vec<ShotStep>) -> Self {
        Self {
            dir: dir.to_path_buf(),
            steps,
            index: 0,
            wait_until: None,
            pending_file: None,
            pending_since: None,
            shot_requested: false,
        }
    }

    /// --shots <dir>: runs the demo and saves a PNG of every screen. Nothing real is read or touched.
    pub fn demo(dir: &Path) -> Self {
        Self::new(
            dir,
            vec![
                ShotStep::Wait(700),
                ShotStep::Shot("01-home.png"),
                ShotStep::StartScan,
                ShotStep::WaitResults(5000),
                ShotStep::Wait(500),
                ShotStep::Shot("02-results.png"),
                ShotStep::ExpandFirst(4),
                ShotStep::Wait(400),
                ShotStep::Shot("03-results-expanded.png"),
                ShotStep::CollapseAll,
                // Select every category to preview the confirmation dialog, then cancel it.
                ShotStep::SelectAll(true),
                ShotStep::Wait(300),
                ShotStep::CleanClick,
                ShotStep::WaitConfirm(3000),
                ShotStep::Wait(300),
                ShotStep::Shot("04-confirm.png"),
                ShotStep::ConfirmCancel,
                ShotStep::WaitNoConfirm(3000),
                ShotStep::Wait(300),
                // Restore the default selection and confirm the demo cleanup, as a user would.
                ShotStep::SelectAll(false),
                ShotStep::Wait(200),
                ShotStep::CleanClick,
                ShotStep::WaitConfirm(3000),
                ShotStep::Wait(200),
                ShotStep::ConfirmOk,
                ShotStep::WaitDone(10000),
                ShotStep::Wait(500),
                ShotStep::Shot("05-done.png"),
                ShotStep::GoSpace,
                ShotStep::WaitSpace(12000),
                ShotStep::Wait(700),
                ShotStep::Shot("06-space-map.png"),
                // Drill into the biggest folder for one more shot.
                ShotStep::EnterFirstFolder,
                ShotStep::WaitSpace(12000),
                ShotStep::Wait(900),
                ShotStep::Shot("07-space-map-inside.png"),
                ShotStep::Close,
            ],
        )
    }

    /// --shots <dir> --live: a real, read-only scan of this PC, saving only the home screen and the
    /// results (nothing is deleted and the confirm dialog is never confirmed).
    pub fn live(dir: &Path) -> Self {
        Self::new(
            dir,
            vec![
                ShotStep::Wait(700),
                ShotStep::Shot("live-01-home.png"),
                ShotStep::StartScan,
                ShotStep::WaitIdle(300_000),
                ShotStep::Wait(600),
                ShotStep::Shot("live-02-results.png"),
                ShotStep::ExpandFirst(3),
                ShotStep::Wait(400),
                ShotStep::Shot("live-03-results-expanded.png"),
                ShotStep::Close,
            ],
        )
    }
}
