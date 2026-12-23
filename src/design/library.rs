//! Designs and components kept in the data folder of the user.

use std::path::PathBuf;
use std::time::SystemTime;

use anyhow::Result;
use std::collections::HashSet;

use super::{Design, Fill, Item, Slide, bounds_of, fresh, store};

pub struct Entry {
    pub path: PathBuf,
    pub about: store::About,
    pub changed: SystemTime,
    pub preview: Option<image::RgbaImage>,
}

fn list(folder: &str) -> Vec<Entry> {
    let files = std::fs::read_dir(crate::paths::file(folder)).into_iter().flatten().flatten().map(|e| e.path());
    let mut out: Vec<Entry> = files
        .filter(|p| p.extension().is_some_and(|e| e == store::EXT))
        .filter_map(|path| {
            let (about, preview) = store::peek(&path).ok()?;
            let changed = std::fs::metadata(&path).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
            Some(Entry { path, about, changed, preview })
        })
        .collect();
    out.sort_by_key(|e| std::cmp::Reverse(e.changed));
    out
}

pub fn designs() -> Vec<Entry> {
    list("designs")
}

pub fn components() -> Vec<Entry> {
    list("components")
}

/// Designs the user keeps to start others from.
pub fn templates() -> Vec<Entry> {
    list("templates")
}

pub fn save_template(design: &Design, sketches: &HashSet<String>) -> Result<()> {
    let design = Design { id: format!("{:x}", super::new_id()), ..design.clone() };
    let path = crate::paths::file("templates").join(format!("{}.{}", design.id, store::EXT));
    Ok(crate::paths::write_atomic(&path, &store::write_without(&design, sketches)?)?)
}

/// Writes a component that was changed back to its file.
pub fn update_component(path: &std::path::Path, change: impl FnOnce(&mut Design)) -> Result<()> {
    let mut design = store::read(&std::fs::read(path)?)?;
    change(&mut design);
    Ok(crate::paths::write_atomic(path, &store::write(&design)?)?)
}

/// Takes a design file from elsewhere into the components: its first slide becomes the component.
pub fn import_component(bytes: &[u8]) -> Result<String> {
    let d = store::read(bytes)?;
    let name = d.name.clone();
    if d.slides[0].items.is_empty() {
        anyhow::bail!("There are no layers on the first slide of this design");
    }
    save_component(&name, &d.slides[0].items, &d, &HashSet::new())?;
    Ok(name)
}

/// Where a design is saved by itself.
pub fn path_of(design: &Design) -> PathBuf {
    let id: String = design.id.chars().filter(|c| c.is_ascii_alphanumeric()).take(40).collect();
    crate::paths::file("designs").join(format!("{}.{}", if id.is_empty() { "design" } else { &id }, store::EXT))
}

/// `sketches` are pictures that are still being painted.
pub fn save(design: &Design, sketches: &HashSet<String>) -> Result<()> {
    Ok(crate::paths::write_atomic(&path_of(design), &store::write_without(design, sketches)?)?)
}

/// Keeps layers as a component that can be put on any slide.
pub fn save_component(name: &str, items: &[Item], from: &Design, sketches: &HashSet<String>) -> Result<()> {
    let design = component(name, items, from);
    let path = crate::paths::file("components").join(format!("{}.{}", design.id, store::EXT));
    Ok(crate::paths::write_atomic(&path, &store::write_without(&design, sketches)?)?)
}

/// Saves the layers of a design over the component it was opened from.
pub fn save_component_at(path: &std::path::Path, design: &Design, sketches: &HashSet<String>) -> Result<()> {
    let Some(slide) = design.slides.first().filter(|s| !s.items.is_empty()) else { return Ok(()) };
    Ok(crate::paths::write_atomic(path, &store::write_without(&component(&design.name, &slide.items, design), sketches)?)?)
}

fn component(name: &str, items: &[Item], from: &Design) -> Design {
    let b = bounds_of(&items.iter().flat_map(|i| i.corners()).collect::<Vec<_>>());
    let mut items = fresh(items);
    for i in &mut items {
        i.x -= b[0];
        i.y -= b[1];
        i.locked = false;
        i.hidden = false;
    }
    Design {
        name: name.into(),
        size: [(b[2] - b[0]).max(16.0), (b[3] - b[1]).max(16.0)],
        pt: from.pt,
        look: from.look.clone(),
        slides: vec![Slide { fill: Fill::None, items, ..Default::default() }],
        assets: from.assets.clone(),
        ..Default::default()
    }
}
