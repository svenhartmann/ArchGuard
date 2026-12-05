//! The header's progress bar: shown while at least one background job
//! (project analysis, tab build, arc42 write) runs. A job holds a [`Job`]
//! for as long as it works, also when it panics.
use std::cell::RefCell;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::ui::AppWindow;
use slint::ComponentHandle;

static RUNNING: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    static WINDOW: RefCell<Option<slint::Weak<AppWindow>>> = const { RefCell::new(None) };
}

/// Show the running jobs in `ui` (UI thread, once at start).
pub fn wire(ui: &AppWindow) {
    WINDOW.with_borrow_mut(|w| *w = Some(ui.as_weak()));
    show();
}

/// One running job; dropping it ends the job.
pub struct Job(());

/// Count a job as running until the returned value is dropped.
pub fn start() -> Job {
    RUNNING.fetch_add(1, Ordering::SeqCst);
    refresh();
    Job(())
}

impl Drop for Job {
    fn drop(&mut self) {
        RUNNING.fetch_sub(1, Ordering::SeqCst);
        refresh();
    }
}

/// How many jobs run now.
pub fn running() -> usize {
    RUNNING.load(Ordering::SeqCst)
}

/// Update the window from any thread; without an event loop (tests) nothing.
fn refresh() {
    let _ = slint::invoke_from_event_loop(show);
}

fn show() {
    WINDOW.with_borrow(|w| {
        if let Some(ui) = w.as_ref().and_then(slint::Weak::upgrade) {
            ui.set_analysis_busy(running() > 0);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Other tests run jobs in parallel, so this holds the count at least
    /// one above zero instead of comparing exact numbers.
    #[test]
    fn a_job_counts_until_dropped() {
        let job = start();
        assert!(running() >= 1);
        let second = start();
        assert!(running() >= 2);
        drop(second);
        drop(job);
    }
}
