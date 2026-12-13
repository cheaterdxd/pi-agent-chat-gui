//! Runtime-only clipboard image drafts and the bounded composer tray.
use super::*;
use crate::image_paste::{self, ClipboardImage, ResultImage};

impl HarnessApp {
    pub(super) fn active_image_paste_pending(&self) -> bool {
        self.image_paste_pending.as_ref() == Some(&self.sessions[self.active].id)
    }

    pub(super) fn composer_image_shortcut_enabled(&self, ctx: &egui::Context) -> bool {
        !self.preview
            && !self.settings
            && !self.palette.open
            && !self.setup_expanded
            && !self.applied_config
            && !self.notice_details
            && self.management.is_none()
            && self.live.dialog.is_none()
            && !self.workspace_loading()
            && !self.workspace_closing()
            && !self.workspace_allow_close()
            && self.composer_input.as_ref().is_some_and(|(session, id)| {
                *session == self.sessions[self.active].id
                    && ctx.memory(|memory| memory.has_focus(*id))
            })
    }

    pub(super) fn request_image_paste(&mut self, ctx: &egui::Context) {
        if self.preview
            || self.settings
            || self.management.is_some()
            || self.palette.open
            || self.setup_expanded
            || self.live.dialog.is_some()
            || self.attachment_send.is_some()
            || self.workspace_loading()
            || self.workspace_closing()
            || self.workspace_allow_close()
        {
            return;
        }
        if self.image_paste_pending.is_some() {
            self.notice = "Wait for clipboard image preparation to finish.".into();
            return;
        }
        let session_id = self.sessions[self.active].id.clone();
        if self
            .composer_images
            .get(&session_id)
            .is_some_and(|images| images.len() >= image_paste::MAX_IMAGES)
        {
            self.notice = format!(
                "Attach no more than {} images to one message.",
                image_paste::MAX_IMAGES
            );
            return;
        }
        if self.image_paste.is_none() {
            match image_paste::ImagePaste::new(ctx.clone()) {
                Ok(service) => self.image_paste = Some(service),
                Err(error) => {
                    self.notice = error;
                    return;
                }
            }
        }
        match self
            .image_paste
            .as_ref()
            .unwrap()
            .request(session_id.clone())
        {
            Ok(()) => {
                self.image_paste_pending = Some(session_id);
                self.notice = "Reading an image from the clipboard…".into();
            }
            Err(error) => self.notice = error,
        }
    }

    pub(super) fn poll_image_paste(&mut self, ctx: &egui::Context) {
        if let Some(result) = self.image_paste.as_ref().and_then(|service| service.poll()) {
            self.receive_image_paste(ctx, result);
        }
    }

    fn receive_image_paste(&mut self, ctx: &egui::Context, result: ResultImage) {
        if self.image_paste_pending.as_ref() != Some(&result.session_id) {
            return;
        }
        self.image_paste_pending = None;
        if !self
            .sessions
            .iter()
            .any(|session| session.id == result.session_id)
        {
            return;
        }
        match result.result {
            Ok(image) => {
                if let Err(error) = self.add_composer_image(ctx, result.session_id.clone(), image) {
                    self.set_session_notice(&result.session_id, error);
                }
            }
            Err(error) => self.set_session_notice(&result.session_id, error),
        }
    }

    fn add_composer_image(
        &mut self,
        ctx: &egui::Context,
        session_id: String,
        image: ClipboardImage,
    ) -> Result<(), String> {
        let current = self.composer_images.get(&session_id);
        if current.is_some_and(|images| images.len() >= image_paste::MAX_IMAGES) {
            return Err(format!(
                "Attach no more than {} images to one message.",
                image_paste::MAX_IMAGES
            ));
        }
        let current_bytes = image_paste::total_png_bytes(
            current.into_iter().flatten().map(|image| image.png.len()),
        );
        if current_bytes.saturating_add(image.png.len()) > image_paste::MAX_TOTAL_IMAGE_BYTES {
            return Err(format!(
                "Clipboard images exceed the {} MiB combined PNG limit for this draft.",
                image_paste::MAX_TOTAL_IMAGE_BYTES / (1024 * 1024)
            ));
        }
        let all_images = || self.composer_images.values().flatten();
        if all_images().count() >= image_paste::MAX_DRAFT_IMAGES
            || image_paste::total_png_bytes(all_images().map(|image| image.png.len()))
                .saturating_add(image.png.len())
                > image_paste::MAX_DRAFT_IMAGE_BYTES
        {
            return Err("Image draft memory is full. Send or remove images in other sessions before pasting more.".into());
        }
        let id = self.next_image_id;
        self.next_image_id = self.next_image_id.saturating_add(1);
        let texture = ctx.load_texture(
            format!("composer-image-{id}"),
            image.thumbnail,
            egui::TextureOptions::LINEAR,
        );
        self.composer_images
            .entry(session_id.clone())
            .or_default()
            .push(ComposerImage {
                id,
                width: image.width,
                height: image.height,
                png: std::sync::Arc::from(image.png),
                base64: std::sync::Arc::from(image.base64),
                texture,
            });
        if self.sessions[self.active].id == session_id {
            self.autocomplete.close();
        }
        self.set_session_notice(
            &session_id,
            format!(
                "Image added to its session's draft ({} × {}).",
                image.width, image.height
            ),
        );
        Ok(())
    }

    pub(super) fn remove_composer_images(&mut self, session_id: &str, ids: &[u64]) {
        if let Some(images) = self.composer_images.get_mut(session_id) {
            images.retain(|image| !ids.contains(&image.id));
            if images.is_empty() {
                self.composer_images.remove(session_id);
            }
        }
    }

    pub(super) fn composer_image_tray(&mut self, ui: &mut egui::Ui) {
        let session_id = &self.sessions[self.active].id;
        let Some(images) = self
            .composer_images
            .get(session_id)
            .filter(|images| !images.is_empty())
        else {
            if self.active_image_paste_pending() {
                ui.label(
                    RichText::new("Preparing clipboard image…")
                        .small()
                        .color(theme::muted(self.dark)),
                );
            }
            return;
        };
        let mut remove = None;
        ui.add_space(5.0);
        egui::ScrollArea::horizontal()
            .id_salt(("composer-images", session_id))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (index, image) in images.iter().enumerate() {
                        ui.push_id(image.id, |ui| {
                            Frame::new()
                                .fill(theme::sidebar(self.dark))
                                .stroke(Stroke::new(1.0_f32, theme::line(self.dark)))
                                .corner_radius(theme::CONTROL_RADIUS)
                                .inner_margin(6)
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.add(
                                            egui::Image::new(&image.texture)
                                                .max_size(Vec2::new(112.0, 64.0)),
                                        )
                                        .on_hover_text(
                                            format!(
                                                "Image {} · {} × {}",
                                                index + 1,
                                                image.width,
                                                image.height
                                            ),
                                        );
                                        ui.vertical(|ui| {
                                            ui.label(
                                                RichText::new(format!(
                                                    "{} × {}",
                                                    image.width, image.height
                                                ))
                                                .small()
                                                .color(theme::muted(self.dark)),
                                            );
                                            let response = ui
                                                .add_enabled_ui(
                                                    self.attachment_send.is_none(),
                                                    |ui| {
                                                        theme::icon_button(
                                                            ui,
                                                            &format!("remove-image-{}", image.id),
                                                            theme::Icon::Close,
                                                            &format!("Remove image {}", index + 1),
                                                            false,
                                                        )
                                                    },
                                                )
                                                .inner;
                                            if response.clicked() {
                                                remove = Some(image.id);
                                            }
                                        });
                                    });
                                });
                        });
                    }
                });
            });
        ui.label(
            RichText::new("Images aren't saved when you close PI GUI.")
                .small()
                .color(theme::muted(self.dark)),
        );
        if let Some(id) = remove {
            let session_id = self.sessions[self.active].id.clone();
            self.remove_composer_images(&session_id, &[id]);
        }
    }
}

#[cfg(test)]
mod tests;
