use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId, TextStyle};

mod icons;
#[cfg(test)]
pub use icons::icon_id;
pub use icons::{ICON_BUTTON_SIZE, Icon, icon_badge, icon_button};

pub const ACCENT: Color32 = Color32::from_rgb(67, 91, 192);
pub const GREEN: Color32 = Color32::from_rgb(38, 118, 91);
pub const AMBER: Color32 = Color32::from_rgb(146, 94, 24);
pub const RED: Color32 = Color32::from_rgb(174, 41, 57);
/// Shared by native controls and custom-painted selection/focus feedback.
pub const CONTROL_RADIUS: u8 = 8;

pub fn ink(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(221, 229, 242)
    } else {
        Color32::from_rgb(32, 43, 61)
    }
}
pub fn muted(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(153, 169, 190)
    } else {
        Color32::from_rgb(86, 100, 122)
    }
}
pub fn canvas(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(25, 33, 47)
    } else {
        Color32::from_rgb(246, 248, 251)
    }
}
pub fn sidebar(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(30, 40, 56)
    } else {
        Color32::from_rgb(237, 241, 247)
    }
}
pub fn paper(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(34, 45, 62)
    } else {
        Color32::WHITE
    }
}
pub fn line(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(53, 66, 85)
    } else {
        Color32::from_rgb(222, 228, 237)
    }
}

/// Foreground variants remain readable on every surface in either appearance.
pub fn foreground(color: Color32, dark: bool) -> Color32 {
    if dark {
        match color {
            ACCENT => Color32::from_rgb(156, 178, 255),
            GREEN => Color32::from_rgb(110, 210, 168),
            AMBER => Color32::from_rgb(235, 187, 111),
            RED => Color32::from_rgb(255, 151, 164),
            _ => color,
        }
    } else {
        color
    }
}

/// Visible control boundaries; intentionally stronger than decorative separators.
pub fn control_border(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(139, 155, 179)
    } else {
        Color32::from_rgb(122, 136, 159)
    }
}

pub fn semibold() -> FontFamily {
    FontFamily::Name("Be Vietnam Pro SemiBold".into())
}

pub fn title(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text).family(semibold()).size(20.0)
}

fn button_feedback(ui: &mut egui::Ui, button: egui::Button<'_>) -> egui::Response {
    // egui makes selected buttons square unless the radius is explicit.
    let response = ui.add(button.corner_radius(CONTROL_RADIUS));
    paint_button_feedback(ui, &response);
    response
}

pub(crate) fn paint_button_feedback(ui: &egui::Ui, response: &egui::Response) {
    if response.has_focus() || (response.enabled() && response.hovered()) {
        // A filled/selected Button overrides the normal focus border; draw it outside
        // the control so focus remains visible against both the fill and canvas.
        ui.painter().rect_stroke(
            response.rect.expand(2.0),
            CONTROL_RADIUS + 2,
            egui::Stroke::new(
                if response.has_focus() {
                    2.0_f32
                } else {
                    1.0_f32
                },
                foreground(ACCENT, ui.visuals().dark_mode),
            ),
            egui::StrokeKind::Outside,
        );
    }
}

pub fn toggle(text: &str, selected: bool) -> impl egui::Widget + '_ {
    move |ui: &mut egui::Ui| {
        let text = egui::RichText::new(text);
        button_feedback(
            ui,
            egui::Button::new(if selected {
                text.color(Color32::WHITE)
            } else {
                text
            })
            .selected(selected)
            .truncate(),
        )
    }
}

pub fn primary(text: &str) -> impl egui::Widget + '_ {
    move |ui: &mut egui::Ui| {
        button_feedback(
            ui,
            egui::Button::new(egui::RichText::new(text).color(Color32::WHITE))
                .fill(ACCENT)
                .stroke(egui::Stroke::new(1.0_f32, ACCENT))
                .min_size(egui::vec2(80.0, 32.0)),
        )
    }
}

pub fn apply(ctx: &egui::Context, dark: bool) {
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = egui::CornerRadius::same(CONTROL_RADIUS);
    }
    visuals.panel_fill = canvas(dark);
    visuals.window_fill = paper(dark);
    visuals.override_text_color = None;
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, ink(dark));
    visuals.selection.bg_fill = ACCENT;
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, line(dark));
    visuals.widgets.inactive.bg_fill = paper(dark);
    visuals.widgets.inactive.weak_bg_fill = paper(dark);
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, control_border(dark));
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, ink(dark));
    visuals.widgets.hovered.bg_fill = if dark {
        Color32::from_rgb(50, 65, 90)
    } else {
        Color32::from_rgb(228, 234, 248)
    };
    visuals.widgets.hovered.weak_bg_fill = visuals.widgets.hovered.bg_fill;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.5_f32, foreground(ACCENT, dark));
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, ink(dark));
    visuals.widgets.active.bg_fill = visuals.widgets.hovered.bg_fill;
    visuals.widgets.active.weak_bg_fill = visuals.widgets.hovered.bg_fill;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(2.0_f32, foreground(ACCENT, dark));
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, ink(dark));
    visuals.widgets.open.bg_fill = visuals.widgets.hovered.bg_fill;
    visuals.widgets.open.weak_bg_fill = visuals.widgets.hovered.bg_fill;
    visuals.widgets.open.bg_stroke = visuals.widgets.hovered.bg_stroke;
    visuals.widgets.open.fg_stroke = visuals.widgets.hovered.fg_stroke;
    ctx.set_visuals(visuals);
    let mut style = (*ctx.style()).clone();
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(15.0));
    style.text_styles.insert(
        TextStyle::Button,
        FontId::new(13.0, FontFamily::Name("Be Vietnam Pro Medium".into())),
    );
    style
        .text_styles
        .insert(TextStyle::Small, FontId::proportional(12.0));
    style
        .text_styles
        .insert(TextStyle::Heading, FontId::new(20.0, semibold()));
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.interact_size = egui::vec2(36.0, 32.0);
    ctx.set_style(style);
}

pub fn load_font(ctx: &egui::Context) {
    // Embedded OFL fonts: consistent Vietnamese rendering without OS/network dependencies.
    // Keep egui's built-in glyph fallbacks and monospace family for tool/code output.
    let mut fonts = FontDefinitions::default();
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    for (name, bytes) in [
        (
            "Be Vietnam Pro Regular",
            include_bytes!("../assets/fonts/BeVietnamPro-Regular.ttf").as_slice(),
        ),
        (
            "Be Vietnam Pro Medium",
            include_bytes!("../assets/fonts/BeVietnamPro-Medium.ttf").as_slice(),
        ),
        (
            "Be Vietnam Pro SemiBold",
            include_bytes!("../assets/fonts/BeVietnamPro-SemiBold.ttf").as_slice(),
        ),
    ] {
        fonts
            .font_data
            .insert(name.into(), FontData::from_static(bytes).into());
        let mut family = vec![name.to_string()];
        family.extend(fallback.clone());
        fonts.families.insert(FontFamily::Name(name.into()), family);
    }
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "Be Vietnam Pro Regular".into());
    ctx.set_fonts(fonts);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(color: Color32) -> f64 {
        let linear = |channel: u8| {
            let value = f64::from(channel) / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(color.r()) + 0.7152 * linear(color.g()) + 0.0722 * linear(color.b())
    }
    fn contrast(a: Color32, b: Color32) -> f64 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn normal_controls_and_text_are_distinguishable_in_both_themes() {
        for dark in [false, true] {
            for background in [paper(dark), canvas(dark), sidebar(dark)] {
                assert!(
                    contrast(control_border(dark), background) >= 3.0,
                    "control boundary, dark={dark}"
                );
                assert!(contrast(ink(dark), background) >= 4.5);
                assert!(contrast(muted(dark), background) >= 4.5);
            }
        }
        assert!(contrast(Color32::WHITE, ACCENT) >= 4.5);
    }
}
