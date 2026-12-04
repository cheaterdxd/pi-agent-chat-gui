//! Metadata discovery UI; starting a scan is always an explicit user action.
use super::*;

impl Import {
    pub(super) fn show_body(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        projects: &[Project],
        sessions: &[Session],
        enabled: bool,
    ) {
        egui::ScrollArea::vertical()
            .id_salt("import-body")
            .max_height((ctx.screen_rect().height() - 290.0).max(140.0))
            .show(ui, |ui| {
                project_picker(ui, projects, &mut self.project);
                ui.strong("Source locations");
                ui.checkbox(&mut self.use_defaults, "Include known PI locations");
                if self.use_defaults {
                    for root in &self.roots {
                        ui.add(egui::Label::new(RichText::new(root.display().to_string()).small()).wrap());
                    }
                }
                ui.add(egui::TextEdit::singleline(&mut self.extra)
                    .hint_text("Additional absolute sessions folder (optional)")
                    .desired_width(f32::INFINITY));
                if ui.add_enabled(self.job.is_none() && enabled, egui::Button::new("Scan locations")).clicked() {
                    self.start_scan(ctx, sessions);
                }
                if self.job.is_some() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Scanning session metadata…");
                    });
                }
                ui.label("Search reads bounded metadata near each file's beginning/end, up to two subfolder levels, 2000 results and 128 MiB per scan. Names are best-effort; paths identify conversations.");
                if ui.add(egui::TextEdit::singleline(&mut self.query)
                    .id_salt("import-search")
                    .hint_text("Search name, original folder, date or path…")
                    .desired_width(f32::INFINITY)).changed() {
                    self.page = 0;
                }
                if self.scanned {
                    ui.label(format!("{} found · {} skipped", self.report.candidates.len(), self.report.skipped));
                }
                if self.report.limited {
                    ui.label("Scan limit reached. Turn off known locations and choose a narrower source directory for the remaining conversations.");
                }
                for warning in &self.report.warnings { ui.label(warning); }
                self.candidates_ui(ui);
                if !self.error.is_empty() { ui.label(&self.error); }
            });
    }

    fn start_scan(&mut self, ctx: &egui::Context, sessions: &[Session]) {
        self.error.clear();
        let mut roots = if self.use_defaults {
            self.roots.clone()
        } else {
            vec![]
        };
        if !self.extra.trim().is_empty() {
            let path = PathBuf::from(self.extra.trim());
            if path.is_absolute() {
                roots.push(path);
            } else {
                self.error = "Use an absolute sessions directory.".into();
            }
        }
        if roots.is_empty() && self.error.is_empty() {
            self.error = "Choose at least one source location.".into();
        }
        if !self.error.is_empty() {
            return;
        }
        self.page = 0;
        self.selected.clear();
        self.report = Report::default();
        self.scanned = false;
        let linked = sessions
            .iter()
            .filter_map(|session| session.pi_file.clone())
            .collect();
        match Job::start(roots, linked, ctx.clone()) {
            Ok(job) => self.job = Some(job),
            Err(error) => self.error = error,
        }
    }

    fn candidates_ui(&mut self, ui: &mut egui::Ui) {
        let query = self.query.to_lowercase();
        let matching: Vec<_> = self
            .report
            .candidates
            .iter()
            .filter(|candidate| {
                let text = format!(
                    "{} {} {} {}",
                    candidate.title, candidate.folder, candidate.timestamp, candidate.path
                )
                .to_lowercase();
                query.split_whitespace().all(|word| text.contains(word))
            })
            .collect();
        let pages = matching.len().div_ceil(30).max(1);
        self.page = self.page.min(pages - 1);
        if pages > 1 {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(self.page > 0, egui::Button::new("Previous page"))
                    .clicked()
                {
                    self.page -= 1;
                }
                ui.label(format!("Page {} / {pages}", self.page + 1));
                if ui
                    .add_enabled(self.page + 1 < pages, egui::Button::new("Next page"))
                    .clicked()
                {
                    self.page += 1;
                }
            });
        }
        for candidate in matching.iter().skip(self.page * 30).take(30) {
            ui.push_id(&candidate.path, |ui| {
                let mut selected = self.selected.contains(&candidate.path);
                if ui
                    .add_enabled(
                        !candidate.linked,
                        egui::Checkbox::new(&mut selected, &candidate.title),
                    )
                    .changed()
                {
                    if selected {
                        self.selected.insert(candidate.path.clone());
                    } else {
                        self.selected.remove(&candidate.path);
                    }
                }
                let linked = if candidate.linked {
                    " · Already in this workspace"
                } else {
                    ""
                };
                let metadata = format!(
                    "{}{linked}\n{}\n{}",
                    candidate.timestamp, candidate.folder, candidate.path
                );
                ui.add(egui::Label::new(RichText::new(metadata).small()).wrap());
                ui.separator();
            });
        }
        if self.scanned && matching.is_empty() {
            ui.label("No matching conversations. Try another source folder or search.");
        }
    }
}
