//! Asynchronous page thumbnails rendered on a worker thread and cached as textures.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender, channel};

use egui::{ColorImage, TextureHandle, TextureOptions};

use crate::workspace::{PageContent, Source};

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct ThumbKey {
    pub source: u64,
    pub index: usize,
    pub blank: Option<(u32, u32)>,
    pub rotation: i32,
    pub size: u32,
}

struct Request {
    key: ThumbKey,
    source: Option<Source>,
    content: PageContent,
}

pub struct Thumbs {
    textures: HashMap<ThumbKey, TextureHandle>,
    pending: HashSet<ThumbKey>,
    failed: HashSet<ThumbKey>,
    tx: Sender<Request>,
    rx: Receiver<(ThumbKey, Option<ColorImage>)>,
}

impl Thumbs {
    pub fn new(ctx: &egui::Context) -> Self {
        let (tx, worker_rx) = channel::<Request>();
        let (worker_tx, rx) = channel();
        let repaint = ctx.clone();
        std::thread::Builder::new()
            .name("thumbnails".into())
            .spawn(move || {
                while let Ok(first) = worker_rx.recv() {
                    // Newest requests first: the user is looking at them.
                    let mut batch = vec![first];
                    while let Ok(more) = worker_rx.try_recv() {
                        batch.push(more);
                    }
                    for request in batch.into_iter().rev() {
                        let image = crate::pdf::render::workspace_thumbnail(request.source.as_ref(), &request.content, request.key.rotation, request.key.size)
                            .ok()
                            .map(|img| ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()));
                        if worker_tx.send((request.key, image)).is_err() {
                            return;
                        }
                        repaint.request_repaint();
                    }
                }
            })
            .expect("thumbnail thread");
        Self { textures: HashMap::new(), pending: HashSet::new(), failed: HashSet::new(), tx, rx }
    }

    pub fn key_for(content: &PageContent, rotation: i32, size: u32) -> ThumbKey {
        match content {
            PageContent::Source { source_id, index } => ThumbKey { source: *source_id, index: *index, blank: None, rotation, size },
            PageContent::Blank { width, height } => ThumbKey { source: 0, index: 0, blank: Some((*width as u32, *height as u32)), rotation, size },
        }
    }

    /// Returns the texture if ready, queueing a render otherwise.
    pub fn get(&mut self, source: Option<&Source>, content: &PageContent, rotation: i32, size: u32) -> Option<TextureHandle> {
        let key = Self::key_for(content, rotation, size);
        if let Some(texture) = self.textures.get(&key) {
            return Some(texture.clone());
        }
        if !self.pending.contains(&key) && !self.failed.contains(&key) {
            self.pending.insert(key.clone());
            let _ = self.tx.send(Request { key, source: source.cloned(), content: content.clone() });
        }
        None
    }

    /// A picture that is already rendered, without asking for one.
    pub fn peek(&self, content: &PageContent, rotation: i32, size: u32) -> Option<TextureHandle> {
        self.textures.get(&Self::key_for(content, rotation, size)).cloned()
    }

    pub fn is_failed(&self, content: &PageContent, rotation: i32, size: u32) -> bool {
        self.failed.contains(&Self::key_for(content, rotation, size))
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        while let Ok((key, image)) = self.rx.try_recv() {
            self.pending.remove(&key);
            match image {
                Some(image) => {
                    let texture = ctx.load_texture(format!("thumb-{key:?}"), image, TextureOptions::LINEAR);
                    self.textures.insert(key, texture);
                }
                None => {
                    self.failed.insert(key);
                }
            }
        }
    }

    /// Frees textures of sources that are no longer open.
    pub fn retain_sources(&mut self, open: &HashSet<u64>) {
        self.textures.retain(|k, _| k.source == 0 || open.contains(&k.source));
    }
}
