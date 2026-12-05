//! Small, font-independent line icons with native egui interaction and labels.
use eframe::egui::{self, Color32, Pos2, Response, Stroke, Ui, WidgetInfo, WidgetType, vec2};

pub const ICON_BUTTON_SIZE: f32 = 32.0;

#[derive(Clone, Copy)]
pub enum Icon {
    Sidebar(bool),
    Queue,
    Sliders,
    Projects,
    Settings,
    Sun,
    Moon,
    Close,
    Copy,
    Image,
}

pub fn icon_id(key: &str) -> egui::Id {
    egui::Id::new(("app-icon", key))
}

pub fn icon_button(ui: &mut Ui, key: &str, icon: Icon, label: &str, selected: bool) -> Response {
    let (_, rect) = ui.allocate_space(vec2(ICON_BUTTON_SIZE, ICON_BUTTON_SIZE));
    // Sense::click supplies native pointer, Tab, Space and Enter behavior.
    let response = ui.interact(rect, icon_id(key), egui::Sense::click());
    response
        .widget_info(|| WidgetInfo::selected(WidgetType::Button, ui.is_enabled(), selected, label));
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact_selectable(&response, selected);
        ui.painter().rect(
            rect,
            super::CONTROL_RADIUS,
            visuals.weak_bg_fill,
            if selected {
                Stroke::new(1.0_f32, super::ACCENT)
            } else {
                visuals.bg_stroke
            },
            egui::StrokeKind::Inside,
        );
        paint_icon(
            ui,
            icon,
            rect.center(),
            visuals.fg_stroke.color,
            visuals.weak_bg_fill,
        );
        super::paint_button_feedback(ui, &response);
    }
    response.on_hover_text(label)
}

pub fn icon_badge(ui: &Ui, response: &Response, count: usize) {
    let text = if count > 99 {
        "99+".into()
    } else {
        count.to_string()
    };
    let width = if count > 99 {
        23.0
    } else if count > 9 {
        18.0
    } else {
        14.0
    };
    let rect = egui::Rect::from_center_size(
        response.rect.right_top() + vec2(-width / 2.0, 7.0),
        vec2(width, 14.0),
    );
    ui.painter().rect_filled(rect, 7, super::ACCENT);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        egui::FontId::proportional(10.0),
        Color32::WHITE,
    );
}

fn paint_icon(ui: &Ui, icon: Icon, center: Pos2, color: Color32, fill: Color32) {
    let painter = ui.painter();
    let stroke = Stroke::new(1.5_f32, color);
    let point = |x, y| center + vec2(x, y);
    let line = |a: (f32, f32), b: (f32, f32)| {
        painter.line_segment([point(a.0, a.1), point(b.0, b.1)], stroke);
    };
    let outline = |min: (f32, f32), max: (f32, f32)| {
        painter.rect_stroke(
            egui::Rect::from_min_max(point(min.0, min.1), point(max.0, max.1)),
            2,
            stroke,
            egui::StrokeKind::Inside,
        );
    };
    match icon {
        Icon::Sidebar(open) => {
            outline((-9.0, -7.0), (9.0, 7.0));
            line((-3.0, -7.0), (-3.0, 7.0));
            let direction = if open { -1.0 } else { 1.0 };
            painter.add(egui::Shape::line(
                vec![
                    point(3.0 - direction * 2.0, -3.0),
                    point(3.0 + direction * 2.0, 0.0),
                    point(3.0 - direction * 2.0, 3.0),
                ],
                stroke,
            ));
        }
        Icon::Queue => {
            for y in [-5.0, 0.0, 5.0] {
                painter.circle_filled(point(-7.0, y), 1.2, color);
                line((-3.0, y), (8.0, y));
            }
        }
        Icon::Sliders => {
            for (x, y) in [(-3.0, -6.0), (4.0, 0.0), (-1.0, 6.0)] {
                line((-9.0, y), (9.0, y));
                painter.circle(point(x, y), 2.3, fill, stroke);
            }
        }
        Icon::Projects => {
            painter.add(egui::Shape::closed_line(
                vec![
                    point(-9.0, -7.0),
                    point(-3.0, -7.0),
                    point(0.0, -4.0),
                    point(9.0, -4.0),
                    point(9.0, 7.0),
                    point(-9.0, 7.0),
                ],
                stroke,
            ));
        }
        Icon::Settings | Icon::Sun => {
            let sun = matches!(icon, Icon::Sun);
            painter.circle_stroke(center, if sun { 3.5 } else { 5.5 }, stroke);
            if !sun {
                painter.circle_stroke(center, 2.0, stroke);
            }
            for index in 0..8 {
                let angle = index as f32 * std::f32::consts::TAU / 8.0;
                let direction = vec2(angle.cos(), angle.sin());
                painter.line_segment(
                    [
                        center + direction * if sun { 5.8 } else { 6.0 },
                        center + direction * 8.5,
                    ],
                    stroke,
                );
            }
        }
        Icon::Moon => {
            painter.add(egui::Shape::closed_line(
                vec![
                    point(2.0, -8.0),
                    point(-3.0, -6.0),
                    point(-7.0, -1.0),
                    point(-6.0, 5.0),
                    point(-1.0, 8.0),
                    point(5.0, 6.0),
                    point(8.0, 2.0),
                    point(3.0, 3.0),
                    point(-1.0, 0.0),
                    point(-1.0, -4.0),
                ],
                stroke,
            ));
        }
        Icon::Close => {
            line((-5.0, -5.0), (5.0, 5.0));
            line((-5.0, 5.0), (5.0, -5.0));
        }
        Icon::Copy => {
            outline((-8.0, -8.0), (3.0, 3.0));
            painter.rect(
                egui::Rect::from_min_max(point(-3.0, -3.0), point(8.0, 8.0)),
                2,
                fill,
                stroke,
                egui::StrokeKind::Inside,
            );
        }
        Icon::Image => {
            outline((-9.0, -7.0), (9.0, 7.0));
            painter.circle_filled(point(4.0, -3.0), 1.4, color);
            painter.add(egui::Shape::line(
                vec![
                    point(-7.0, 4.0),
                    point(-2.0, -1.0),
                    point(1.0, 2.0),
                    point(4.0, -1.0),
                    point(7.0, 3.0),
                ],
                stroke,
            ));
        }
    }
}
