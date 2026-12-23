//! Background reading and drawing of pages, so that the interface never waits for a page.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use egui::TextureHandle;

use super::{Editor, PageSlot, Source, color_image};
use crate::pdf::edit::{ObjEdit, PageObjects};

enum Request {
    Picture { uid: u64, version: u64, source: Arc<Source>, index: usize, rotate: i32, edits: Vec<ObjEdit>, scale: f32, thumb: bool },
    Objects { key: Key, source: Arc<Source>, index: usize, rotate: i32 },
}

impl Request {
    /// Content and pages in view come before thumbnails.
    fn rank(&self) -> u8 {
        match self {
            Request::Objects { .. } => 0,
            Request::Picture { thumb: false, .. } => 1,
            _ => 2,
        }
    }
}

/// Address of the source file in memory, page and rotation: what a page's content depends on.
type Key = (usize, usize, i32);

enum Reply {
    Picture { uid: u64, version: u64, scale: f32, thumb: bool, image: Option<image::RgbaImage> },
    Objects { key: Key, objects: PageObjects },
}

#[derive(Clone)]
pub struct Picture {
    pub version: u64,
    pub scale: f32,
    pub texture: TextureHandle,
}

#[derive(Default)]
pub struct Renderer {
    link: Option<(Sender<Request>, Receiver<Reply>)>,
    pictures: HashMap<(u64, bool), Picture>,
    pending: HashMap<(u64, bool), (u64, f32)>,
    reading: HashMap<Key, Arc<Source>>,
}

impl Renderer {
    fn link(&mut self, ctx: &egui::Context) -> &(Sender<Request>, Receiver<Reply>) {
        self.link.get_or_insert_with(|| {
            let (tx, requests) = channel::<Request>();
            let (replies, rx) = channel();
            let ctx = ctx.clone();
            std::thread::Builder::new().name("editor-render".into()).spawn(move || work(requests, replies, ctx)).expect("editor render thread");
            (tx, rx)
        })
    }

    pub fn picture(&self, uid: u64, thumb: bool) -> Option<&Picture> {
        self.pictures.get(&(uid, thumb))
    }

    pub fn put_back(&mut self, uid: u64, picture: Picture) {
        self.pictures.insert((uid, false), picture);
    }

    /// Frees the pictures of pages that are out of view.
    pub fn keep_pages(&mut self, near: &[u64]) {
        self.pictures.retain(|(uid, thumb), _| *thumb || near.contains(uid));
    }
}

fn work(requests: Receiver<Request>, replies: Sender<Reply>, ctx: egui::Context) {
    let mut waiting: Vec<Request> = Vec::new();
    loop {
        if waiting.is_empty() {
            match requests.recv() {
                Ok(request) => waiting.push(request),
                Err(_) => return,
            }
        }
        for request in requests.try_iter() {
            // Only the latest picture of a page matters.
            if let Request::Picture { uid, thumb, .. } = &request {
                waiting.retain(|w| !matches!(w, Request::Picture { uid: u, thumb: t, .. } if u == uid && t == thumb));
            }
            waiting.push(request);
        }
        let next = (0..waiting.len()).min_by_key(|i| waiting[*i].rank()).expect("work to do");
        let reply = match waiting.remove(next) {
            Request::Picture { uid, version, source, index, rotate, edits, scale, thumb } => {
                let image = crate::pdf::edit::render_edited(&source.bytes, source.password.as_deref(), index, rotate, &edits, scale).ok();
                Reply::Picture { uid, version, scale, thumb, image }
            }
            Request::Objects { key, source, index, rotate } => {
                Reply::Objects { key, objects: crate::pdf::edit::read_page(&source.bytes, source.password.as_deref(), index, rotate).unwrap_or_default() }
            }
        };
        if replies.send(reply).is_err() {
            return;
        }
        ctx.request_repaint();
    }
}

impl Editor {
    pub(super) fn poll(&mut self, ctx: &egui::Context) {
        let replies: Vec<Reply> = self.render.link(ctx).1.try_iter().collect();
        for reply in replies {
            match reply {
                Reply::Picture { uid, version, scale, thumb, image } => {
                    if self.render.pending.get(&(uid, thumb)).is_some_and(|p| p.0 == version) {
                        self.render.pending.remove(&(uid, thumb));
                    }
                    if let Some(image) = image {
                        let texture = ctx.load_texture(format!("page-{uid}-{thumb}"), color_image(&image), egui::TextureOptions::LINEAR);
                        self.render.pictures.insert((uid, thumb), Picture { version, scale, texture });
                    }
                }
                Reply::Objects { key, objects } => {
                    let objects = Arc::new(objects);
                    if let Some(source) = self.render.reading.remove(&key) {
                        for page in &mut self.pages {
                            if Arc::ptr_eq(&self.source, &source) && page.slot == (PageSlot::Keep { index: key.1, rotate: key.2 }) {
                                page.objects = Some(objects.clone());
                            }
                        }
                        self.epoch_objects();
                    }
                }
            }
        }
    }

    fn epoch_objects(&mut self) {
        if let Some(find) = &mut self.find {
            find.stale = true;
        }
    }

    pub(super) fn want_objects(&mut self, page: usize) {
        let data = &self.pages[page];
        let PageSlot::Keep { index, rotate } = data.slot else { return };
        let key = (Arc::as_ptr(&self.source) as usize, index, rotate);
        if data.objects.is_some() || self.render.reading.contains_key(&key) {
            return;
        }
        if let Some((tx, _)) = &self.render.link {
            self.render.reading.insert(key, self.source.clone());
            let _ = tx.send(Request::Objects { key, source: self.source.clone(), index, rotate });
        }
    }

    /// Asks for a picture of a page unless a good one is there or on its way.
    pub(super) fn want_picture(&mut self, page: usize, scale: f32, thumb: bool) {
        let data = &self.pages[page];
        let PageSlot::Keep { index, rotate } = data.slot else { return };
        let (uid, mut version, mut edits) = (data.uid, data.version, None);
        if let Some((hidden_uid, hidden, hidden_version)) = &self.hidden
            && *hidden_uid == uid
            && !thumb
        {
            version = *hidden_version;
            let mut list = data.edits.clone();
            for index in hidden {
                match list.iter_mut().find(|e| e.index == *index) {
                    Some(edit) => edit.deleted = true,
                    None => {
                        let mut edit = ObjEdit::new(*index);
                        edit.deleted = true;
                        list.push(edit);
                    }
                }
            }
            edits = Some(list);
        }
        let scale = scale.min(5000.0 / data.w.max(data.h));
        let good = |v: u64, s: f32| v == version && s >= scale * 0.93 && s <= scale * 2.3;
        if self.render.picture(uid, thumb).is_some_and(|p| good(p.version, p.scale)) || self.render.pending.get(&(uid, thumb)).is_some_and(|p| good(p.0, p.1)) {
            return;
        }
        if let Some((tx, _)) = &self.render.link {
            let edits = edits.unwrap_or_else(|| data.edits.clone());
            self.render.pending.insert((uid, thumb), (version, scale));
            let _ = tx.send(Request::Picture { uid, version, source: self.source.clone(), index, rotate, edits, scale, thumb });
        }
    }
}
