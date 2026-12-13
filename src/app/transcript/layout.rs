//! Bounded, active-session height metadata. No text/galleys are retained here.
//! Unknown/changed rows are measured exactly, even offscreen; known offscreen
//! rows reserve their measured space without constructing selectable widgets.
use super::*;
use std::{
    collections::HashMap,
    hash::{Hash, Hasher},
    sync::Arc,
};

pub(super) const MAX_CACHED_ROWS: usize = 16_384;

struct Entry {
    fingerprint: u64,
    height: f32,
    seen: u64,
}

#[derive(Default)]
pub(in crate::app) struct LayoutCache {
    session: String,
    style: Option<Arc<egui::Style>>,
    width: f32,
    pixels_per_point: f32,
    epoch: u64,
    entries: HashMap<u64, Entry>,
    focused_copy: Option<(u64, egui::Id)>,
    #[cfg(test)]
    pub measured: usize,
    #[cfg(test)]
    pub skipped: usize,
}

impl LayoutCache {
    pub fn begin(&mut self, ui: &egui::Ui, session: &str) {
        let width = ui.available_width();
        let pixels_per_point = ui.ctx().pixels_per_point();
        if self.session != session
            || self.width != width
            || self.pixels_per_point != pixels_per_point
            || self.style.as_deref() != Some(ui.style().as_ref())
        {
            self.entries.clear();
            self.session = session.into();
            self.width = width;
            self.pixels_per_point = pixels_per_point;
            self.style = Some(ui.style().clone());
        }
        if let Some((_, id)) = self.focused_copy
            && !ui.memory(|memory| memory.has_focus(id))
        {
            self.focused_copy = None;
        }
        self.epoch = self.epoch.wrapping_add(1);
        #[cfg(test)]
        {
            self.measured = 0;
            self.skipped = 0;
        }
    }

    pub fn keeps_focus(&self, id: u64) -> bool {
        self.focused_copy.is_some_and(|(message, _)| message == id)
    }

    pub fn observe_copy(&mut self, message: u64, response: &egui::Response) {
        if response.has_focus() {
            self.focused_copy = Some((message, response.id));
        }
    }

    pub fn fingerprint(message: &Message) -> u64 {
        // Hash bytes rather than retaining text or trusting length/pointer:
        // authoritative replacements can change wrapping without changing size.
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        message.user.hash(&mut hash);
        message.thinking.hash(&mut hash);
        message.text.hash(&mut hash);
        message.image_count.hash(&mut hash);
        hash.finish()
    }

    pub fn height(&mut self, id: u64, fingerprint: u64) -> Option<f32> {
        let entry = self.entries.get_mut(&id)?;
        entry.seen = self.epoch;
        (entry.fingerprint == fingerprint).then_some(entry.height)
    }

    pub fn measured(&mut self, id: u64, fingerprint: u64, height: f32) {
        #[cfg(test)]
        {
            self.measured += 1;
        }
        if height.is_finite()
            && height >= 0.0
            && (self.entries.contains_key(&id) || self.entries.len() < MAX_CACHED_ROWS)
        {
            self.entries.insert(
                id,
                Entry {
                    fingerprint,
                    height,
                    seen: self.epoch,
                },
            );
        }
    }

    pub fn skip(&mut self, ui: &mut egui::Ui, height: f32) {
        // A message push_id scope consumes one parent auto-ID and adds one
        // item spacing. Reproduce both so surviving labels keep their IDs and
        // min_rect/content_size stay identical to the full layout.
        ui.allocate_space(Vec2::new(
            ui.available_width(),
            (height - ui.spacing().item_spacing.y).max(0.0),
        ));
        #[cfg(test)]
        {
            self.skipped += 1;
        }
    }

    pub fn finish(&mut self) {
        self.entries.retain(|_, entry| entry.seen == self.epoch);
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.entries.len()
    }
}
