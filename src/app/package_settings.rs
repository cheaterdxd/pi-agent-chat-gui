use super::*;
use crate::pi::packages::{Change, Target};
use std::sync::mpsc::{self, Receiver};

type Outcome = Result<Option<Change>, &'static str>;
#[derive(Default)]
pub(super) struct Panel {
    project: bool,
    folder: String,
    remove: bool,
    pending: Option<Change>,
    undo: Option<Change>,
    worker: Option<Receiver<Outcome>>,
    message: &'static str,
}
impl Panel {
    pub(super) fn busy(&self) -> bool {
        self.worker.is_some()
    }
    fn start(&mut self, work: impl FnOnce() -> Outcome + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        self.message = "Checking package settings…";
        if std::thread::Builder::new()
            .name("package-settings".into())
            .spawn(move || {
                let _ = tx.send(work());
            })
            .is_ok()
        {
            self.worker = Some(rx);
        } else {
            self.message = "Could not start the settings worker.";
        }
    }
}
impl HarnessApp {
    pub(super) fn poll_packages(&mut self, ctx: &egui::Context) {
        let Some(worker) = &self.packages.worker else {
            return;
        };
        let outcome = match worker.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(40));
                return;
            }
            Err(_) => Err("Worker stopped. Verify settings before retrying."),
        };
        let panel = &mut self.packages;
        panel.worker = None;
        match outcome {
            Err(error) => panel.message = error,
            Ok(Some(change)) if change.restoring => {
                panel.undo = Some(change);
                panel.message = "Saved. PI reads this change on the next trusted connection.";
            }
            Ok(Some(change)) => {
                panel.pending = Some(change);
                panel.message = "Review the folder and settings file before applying.";
            }
            Ok(None) => {
                panel.undo = None;
                panel.message = "Previous settings restored.";
            }
        }
    }
    fn package_block(&self) -> Option<&'static str> {
        if self.preview
            || self.workspace_loading()
            || self.workspace_closing()
            || self.workspace_allow_close()
            || self.workspace_read_only()
        {
            Some("A writable live workspace is required.")
        } else if self.owned_runtime_count() > 0 {
            Some("Disconnect all PI sessions to change package settings.")
        } else if self.launch_read_only {
            Some("Package changes are disabled in read-only test mode.")
        } else if self.packages.project && self.launch_skip_project {
            Some("Project changes are disabled while skipping project resources.")
        } else {
            None
        }
    }
    pub(super) fn package_settings(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("Local packages").show(ui, |ui| self.package_controls(ui));
    }

    fn package_controls(&mut self, ui: &mut egui::Ui) {
        ui.label("PI 1.10 · Declare a folder to load in place, or remove its absolute path. Files stay in the folder.");
        if self.packages.busy() {
            ui.spinner();
            ui.label(self.packages.message);
            return;
        }
        let session = &self.sessions[self.active];
        let panel = &mut self.packages;
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut panel.project, false, "User");
            ui.selectable_value(&mut panel.project, true, "Project");
        });
        let Some(target) = Target::new(session.id.clone(), &session.folder, panel.project) else {
            ui.label("Cannot resolve the settings folder.");
            return;
        };
        ui.add(egui::Label::new(target.file.display().to_string()).wrap());
        if let Some(reason) = self.package_block() {
            self.packages.pending = None;
            ui.label(reason);
            return;
        }
        let panel = &mut self.packages;
        if panel.pending.as_ref().is_some_and(|p| p.target != target) {
            panel.pending = None;
            panel.message = "Scope or session changed. Review again.";
        }
        ui.label("Extensions can run code with PI’s permissions. Only add trusted folders. Project settings may be shared through version control.");
        ui.small("Close external PI processes first. Undo keeps the previous settings in memory until the next change or exit.");
        if !panel.message.is_empty() {
            ui.strong(panel.message);
        }
        if let Some(change) = &panel.pending {
            let label = if change.restoring {
                "Restore previous settings"
            } else if change.remove {
                "Remove declaration"
            } else {
                "Add declaration"
            };
            ui.add(egui::Label::new(&change.folder).wrap());
            ui.horizontal_wrapped(|ui| {
                if ui.button(label).clicked() {
                    let change = panel.pending.take().unwrap();
                    panel.start(move || change.apply());
                } else if ui.button("Cancel").clicked() {
                    panel.pending = None;
                    panel.message = "";
                }
            });
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut panel.remove, false, "Add folder");
            ui.selectable_value(&mut panel.remove, true, "Remove folder");
        });
        ui.add(
            egui::TextEdit::singleline(&mut panel.folder)
                .hint_text("Absolute package folder")
                .char_limit(2048)
                .desired_width(f32::INFINITY),
        );
        if ui
            .add_enabled(!panel.folder.is_empty(), egui::Button::new("Review change"))
            .clicked()
        {
            let folder = panel.folder.clone();
            let remove = panel.remove;
            panel.start(move || Change::review(target, folder, remove).map(Some));
        } else if panel.undo.as_ref().is_some_and(|u| u.target == target)
            && ui.button("Review undo").clicked()
        {
            panel.pending = panel.undo.clone();
            panel.message = "Undo the last change to this settings file?";
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn package_writes_require_writable_scope_and_disconnected_runtimes() {
        let ctx = egui::Context::default();
        let mut app = HarnessApp::live(&ctx);
        app.launch_read_only = true;
        assert!(app.package_block().is_some());
        app.launch_read_only = false;
        assert!(app.package_block().is_none());
        app.packages.project = true;
        app.launch_skip_project = true;
        assert!(app.package_block().is_some());
        app.launch_skip_project = false;
        assert!(app.package_block().is_none());
        let (tx, rx) = mpsc::channel();
        app.packages.worker = Some(rx);
        app.connect_live(&ctx);
        assert!(!app.live.connected());
        drop(tx);
        app.poll_packages(&ctx);
        assert!(!app.packages.busy());
        app.preview = true;
        assert!(app.package_block().is_some());
    }
}
