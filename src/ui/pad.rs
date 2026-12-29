use super::*;
use huefletch::pad::{Lane, Motion};

impl App {
    pub(super) fn adjustment_pad(&mut self, ui: &mut Ui, ids: &[String]) {
        // This prototype never attaches to a physical device or a live client.
        if !self.offline() || ids.is_empty() {
            self.pad.cancel();
            return;
        }
        self.focus = self.focus.min(ids.len() - 1);
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                caption(ui, "PRACTICE PAD");
                ui.weak("Drag left or right to adjust. Drag up or down to select. Lift to switch.");
            });
            let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 264.), Sense::drag());
            let normalize = |p: Pos2| {
                [
                    (p.x - rect.left()) / rect.width(),
                    (p.y - rect.top()) / rect.height(),
                ]
            };
            if self.radial
                || self.configure
                || ui.ctx().wants_keyboard_input()
                || ui.input(|i| {
                    !i.focused
                        || i.modifiers.any()
                        || i.raw_scroll_delta != Vec2::ZERO
                        || !i.keys_down.is_empty()
                        || i.pointer.secondary_down()
                        || i.multi_touch().is_some()
                })
            {
                self.pad.cancel()
            } else {
                if r.drag_started_by(PointerButton::Primary)
                    && let Some(pos) = ui.input(|i| i.pointer.press_origin())
                {
                    self.pad.begin(normalize(pos), rect.width() / rect.height());
                }
                if (r.dragged_by(PointerButton::Primary)
                    || r.drag_stopped_by(PointerButton::Primary))
                    && let Some(pos) = r.interact_pointer_pos()
                    && let Some(m) = self.pad.sample(normalize(pos))
                {
                    match m {
                        Motion::Select(steps) => {
                            self.focus =
                                (self.focus as i32 + steps).clamp(0, ids.len() as i32 - 1) as usize
                        }
                        Motion::Adjust(steps) => self.nudge(steps, self.profile.coarse),
                    }
                }
                if !r.dragged_by(PointerButton::Primary) {
                    self.pad.cancel()
                }
            }
            let active = self.pad.active();
            let painter = ui.painter_at(rect);
            let muted = ui.visuals().weak_text_color();
            let ink = ui.visuals().text_color();
            let highlight = accent(ui);
            painter.rect_filled(rect, 10., ui.visuals().extreme_bg_color);
            let spot = |x: f32, y: f32| {
                pos2(
                    rect.left() + rect.width() * x,
                    rect.top() + rect.height() * y,
                )
            };
            let text = |x, y, label: &str, color, size| {
                painter.text(
                    spot(x, y),
                    Align2::CENTER_CENTER,
                    label,
                    FontId::proportional(size),
                    color,
                );
            };
            for (lane, y, title) in [
                (Lane::Precision, 0.05, "←   PRECISION   →"),
                (Lane::Normal, 0.95, "←   NORMAL   →"),
            ] {
                let strip = Rect::from_center_size(
                    spot(0.5, y),
                    rect.size() * 0.1 + vec2(rect.width() * 0.7, 0.),
                );
                painter.rect_filled(
                    strip,
                    5.,
                    highlight.gamma_multiply(if active == Some(lane) { 0.32 } else { 0.11 }),
                );
                text(0.5, y, title, highlight, 12.);
            }
            let side = Rect::from_center_size(
                spot(0.95, 0.5),
                vec2(rect.width() * 0.1, rect.height() * 0.8),
            );
            painter.rect_filled(
                side,
                5.,
                highlight.gamma_multiply(if active == Some(Lane::Select) {
                    0.32
                } else {
                    0.11
                }),
            );
            text(0.95, 0.25, "↑", highlight, 23.);
            text(
                0.95,
                0.5,
                &format!("{} / {}", self.focus + 1, ids.len()),
                highlight,
                13.,
            );
            text(0.95, 0.75, "↓", highlight, 23.);
            let i = self.focus;
            for (offset, y) in [(-1, 0.21), (1, 0.79)] {
                if let Some(key) = ids.get(i.wrapping_add_signed(offset)) {
                    text(0.5, y, label(key), muted, 15.)
                }
            }
            let key = &ids[i];
            text(0.5, 0.41, label(key), ink, 22.);
            if let Some(v) = self.reading(key) {
                text(0.5, 0.56, &format!("{:+.2}", v.value), highlight, 32.);
            }
            text(0.24, 0.48, "−", muted, 28.);
            text(0.76, 0.48, "+", muted, 28.);
            if let Some(pos) = r.interact_pointer_pos()
                && r.dragged()
            {
                painter.circle_stroke(pos, 10., Stroke::new(2_f32, highlight));
            }
        });
    }
}
