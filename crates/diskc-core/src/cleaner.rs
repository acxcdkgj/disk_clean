//! Deletes what the user selected. Every path is checked against the guard again right before it is
//! touched; in-use files are skipped, never forced. "Review" items are sent to the Recycle Bin when
//! `recycle_review` is on, and the Recycle Bin is emptied before anything is recycled so a single
//! cleanup never wipes what it just put there.

use std::path::Path;
use std::time::Duration;

use crate::guard::Guard;
use crate::model::{CleanAction, CleanJob, CleanProgress, CleanResult, Safety};
use crate::native::{self, RecycleBinInfo};
use crate::safe_fs::{self, Cancel, Cancelled, DeleteOutcome};

type RecycleProbe = Box<dyn Fn() -> RecycleBinInfo + Send + Sync>;
type EmptyBin = Box<dyn Fn() -> bool + Send + Sync>;
type RecycleFile = Box<dyn Fn(&Path, Option<Duration>) -> DeleteOutcome + Send + Sync>;

pub struct Cleaner {
    guard: Guard,
    recycle_probe: RecycleProbe,
    empty_recycle_bin: EmptyBin,
    recycle_file: RecycleFile,
}

impl Cleaner {
    pub fn new(guard: Guard) -> Self {
        Self {
            guard,
            recycle_probe: Box::new(native::query_recycle_bin),
            empty_recycle_bin: Box::new(native::empty_recycle_bin),
            recycle_file: Box::new(safe_fs::recycle),
        }
    }

    pub fn with_recycle_probe(mut self, probe: impl Fn() -> RecycleBinInfo + Send + Sync + 'static) -> Self {
        self.recycle_probe = Box::new(probe);
        self
    }

    pub fn with_empty_recycle_bin(mut self, empty: impl Fn() -> bool + Send + Sync + 'static) -> Self {
        self.empty_recycle_bin = Box::new(empty);
        self
    }

    pub fn with_recycle_file(mut self, recycle: impl Fn(&Path, Option<Duration>) -> DeleteOutcome + Send + Sync + 'static) -> Self {
        self.recycle_file = Box::new(recycle);
        self
    }

    /// True when every "your call" job on offer is a Downloads pick (installers, big downloads).
    pub fn review_is_downloads_only(review_jobs: &[CleanJob]) -> bool {
        review_jobs.iter().all(|j| j.category.id == "installers" || j.category.id == "downloads")
    }

    pub fn run(
        &self,
        jobs: &[CleanJob],
        progress: &(dyn Fn(CleanProgress) + Sync),
        recycle_review: bool,
        cancel: Cancel,
    ) -> Result<CleanResult, Cancelled> {
        let total = jobs.iter().flat_map(|j| j.items.iter()).map(|i| i.size).sum::<u64>().max(1);
        let mut done = 0u64;
        let mut freed = 0u64;
        let mut skipped = 0u64;
        let mut recycled = 0u64;
        let mut files = 0u64;

        // Emptying the bin goes first, so files recycled in this run are not wiped right after.
        let mut ordered: Vec<&CleanJob> = jobs.iter().collect();
        if recycle_review {
            ordered.sort_by_key(|j| if j.category.action == CleanAction::EmptyRecycleBin { 0 } else { 1 });
        }

        for job in ordered {
            if cancel() {
                return Err(Cancelled);
            }
            let step = format!("正在清理：{}", job.category.title);
            (progress)(CleanProgress { fraction: done as f32 / total as f32, step: step.clone() });

            if job.category.action == CleanAction::EmptyRecycleBin {
                let size: u64 = job.items.iter().map(|i| i.size).sum();
                let before = (self.recycle_probe)().bytes;
                (self.empty_recycle_bin)();
                let after = (self.recycle_probe)().bytes;
                let got = before.saturating_sub(after);
                freed += got;
                skipped += size.saturating_sub(got);
                done += size;
                (progress)(CleanProgress { fraction: done as f32 / total as f32, step });
                continue;
            }
            if job.category.action != CleanAction::Delete {
                continue; // OpenSettings is handled by the app
            }

            let recycle = recycle_review && job.category.safety == Safety::Review;
            for item in &job.items {
                if cancel() {
                    return Err(Cancelled);
                }
                let mut got = 0u64;
                for path in &item.paths {
                    if !self.guard.can_delete(path) {
                        continue;
                    }
                    if recycle && item.is_file {
                        let r = (self.recycle_file)(path, item.min_age);
                        recycled += r.freed;
                        files += r.deleted;
                        got += r.freed;
                    } else {
                        let r = safe_fs::delete(path, item.min_age, false, cancel)?;
                        freed += r.freed;
                        files += r.deleted;
                        got += r.freed;
                    }
                }
                skipped += item.size.saturating_sub(got);
                done += item.size;
                (progress)(CleanProgress { fraction: done as f32 / total as f32, step: step.clone() });
            }
        }

        (progress)(CleanProgress { fraction: 1.0, step: "清理完成".to_string() });
        Ok(CleanResult { freed, skipped, files, recycled })
    }
}
