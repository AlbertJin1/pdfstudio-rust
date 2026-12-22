//! Background work: long operations run on a worker thread while the UI shows progress.
//! A job returns a closure that is applied to the app on the UI thread when it finishes.

use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use super::app::App;

pub type Apply = Box<dyn FnOnce(&mut App) + Send>;

#[derive(Clone)]
pub struct Progress {
    label: Arc<Mutex<String>>,
    fraction: Arc<Mutex<Option<f32>>>,
    ctx: egui::Context,
}

impl Progress {
    pub fn set(&self, label: impl Into<String>) {
        if let Ok(mut l) = self.label.lock() {
            *l = label.into();
        }
        self.ctx.request_repaint();
    }

    pub fn fraction(&self, value: Option<f32>) {
        if let Ok(mut f) = self.fraction.lock() {
            *f = value;
        }
        self.ctx.request_repaint();
    }

    pub fn step(&self, label: impl Into<String>, done: usize, total: usize) {
        self.set(label);
        self.fraction(if total > 0 { Some(done as f32 / total as f32) } else { None });
    }
}

pub struct Job {
    pub title: String,
    progress: Progress,
    rx: Receiver<Result<Apply, String>>,
    pub started: Instant,
}

impl Job {
    pub fn spawn<F>(ctx: &egui::Context, title: &str, work: F) -> Job
    where
        F: FnOnce(&Progress) -> anyhow::Result<Apply> + Send + 'static,
    {
        let progress = Progress { label: Arc::new(Mutex::new(title.to_string())), fraction: Arc::new(Mutex::new(None)), ctx: ctx.clone() };
        let (tx, rx) = channel();
        let worker_progress = progress.clone();
        let repaint = ctx.clone();
        std::thread::Builder::new()
            .name("job".into())
            .spawn(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(&worker_progress)));
                let outcome = match result {
                    Ok(Ok(apply)) => Ok(apply),
                    Ok(Err(error)) => Err(format!("{error:#}")),
                    Err(_) => Err("The operation stopped unexpectedly. Please try again.".to_string()),
                };
                let _ = tx.send(outcome);
                repaint.request_repaint();
            })
            .expect("job thread");
        Job { title: title.to_string(), progress, rx, started: Instant::now() }
    }

    pub fn label(&self) -> String {
        self.progress.label.lock().map(|l| l.clone()).unwrap_or_default()
    }

    pub fn fraction(&self) -> Option<f32> {
        self.progress.fraction.lock().ok().and_then(|f| *f)
    }

    pub fn poll(&self) -> Option<Result<Apply, String>> {
        self.rx.try_recv().ok()
    }
}
