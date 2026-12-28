use super::helpers::color_swatch;
use super::state::{PendingConfirm, ShinyApp};
use crate::theme::{icon_button, BAD, BORDER, GOOD, SURFACE_2, TEXT, TEXT_DIM};
use eframe::egui;
use shiny_counter::i18n::parse_hex;
use shiny_counter::types::{Color, MIN_PICKERS};

impl ShinyApp {
    /// Renders a single picker row. Deletion is routed through the confirm modal.
    pub(super) fn render_picker_row(
        &mut self,
        ui: &mut egui::Ui,
        i: usize,
        live_color: Option<Color>,
    ) {
        let p = self.active().active_group().pickers[i];
        let tol = self.active().tolerance;
        let matches = live_color
            .map(|l| l.matches(p.target, tol))
            .unwrap_or(false);
        let border_color = match (live_color.is_some(), matches) {
            (true, true) => GOOD,
            (true, false) => BAD,
            _ => BORDER,
        };
        let accent = self.accent32();

        egui::Frame::NONE
            .fill(SURFACE_2)
            .stroke(egui::Stroke::new(1.0, border_color))
            .corner_radius(egui::CornerRadius::same(10))
            .inner_margin(egui::Margin::symmetric(12, 6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    // Slot badge (preset accent)
                    let badge_bg = if matches && live_color.is_some() {
                        GOOD
                    } else {
                        accent
                    };
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::hover());
                    ui.painter()
                        .circle_filled(rect.center(), 13.0, badge_bg.linear_multiply(0.55));
                    ui.painter().circle_stroke(
                        rect.center(),
                        12.0,
                        egui::Stroke::new(1.5, badge_bg),
                    );
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        format!("{}", i + 1),
                        egui::FontId::proportional(12.5),
                        TEXT,
                    );

                    let mut x = p.x;
                    let mut y = p.y;
                    if ui
                        .add(
                            egui::DragValue::new(&mut x)
                                .speed(1.0)
                                .range(0..=10_000)
                                .prefix("x:")
                                .max_decimals(0),
                        )
                        .changed()
                    {
                        self.active_mut().active_group_mut().pickers[i].x = x;
                        self.mark_dirty();
                    }
                    if ui
                        .add(
                            egui::DragValue::new(&mut y)
                                .speed(1.0)
                                .range(0..=10_000)
                                .prefix("y:")
                                .max_decimals(0),
                        )
                        .changed()
                    {
                        self.active_mut().active_group_mut().pickers[i].y = y;
                        self.mark_dirty();
                    }

                    // Custom color popup with hex paste-able input.
                    let popup_id = ui.make_persistent_id(("color_popup", i));
                    let swatch_resp = ui.add(
                        egui::Button::new("")
                            .fill(egui::Color32::from_rgb(p.target.r, p.target.g, p.target.b))
                            .stroke(egui::Stroke::new(1.0, BORDER))
                            .corner_radius(egui::CornerRadius::same(6))
                            .min_size(egui::vec2(34.0, 30.0)),
                    );
                    let mut commit_color: Option<Color> = None;
                    egui::Popup::from_toggle_button_response(&swatch_resp)
                        .id(popup_id)
                        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                        .show(|ui| {
                            ui.set_min_width(260.0);
                            ui.spacing_mut().slider_width = 200.0;
                            let mut c32 =
                                egui::Color32::from_rgb(p.target.r, p.target.g, p.target.b);
                            let changed = egui::widgets::color_picker::color_picker_color32(
                                ui,
                                &mut c32,
                                egui::widgets::color_picker::Alpha::Opaque,
                            );
                            if changed {
                                let [r, g, b, _] = c32.to_array();
                                commit_color = Some(Color::new(r, g, b));
                            }
                            ui.add_space(6.0);
                            ui.separator();
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new("Hex").color(TEXT_DIM).small());
                                let buf =
                                    self.hex_buf.entry(i).or_insert_with(|| p.target.to_hex());
                                let resp = ui.add(
                                    egui::TextEdit::singleline(buf)
                                        .font(egui::TextStyle::Monospace)
                                        .desired_width(110.0)
                                        .hint_text("#RRGGBB"),
                                );
                                let enter = resp.ctx.input(|i| i.key_pressed(egui::Key::Enter));
                                if resp.lost_focus() || enter {
                                    if let Some((r, g, b)) = parse_hex(buf) {
                                        let new_c = Color::new(r, g, b);
                                        if new_c != p.target {
                                            commit_color = Some(new_c);
                                        }
                                        *self.hex_buf.entry(i).or_default() = new_c.to_hex();
                                    } else {
                                        *self.hex_buf.entry(i).or_default() = p.target.to_hex();
                                    }
                                }
                                if ui.small_button("Copier").clicked() {
                                    ui.ctx().copy_text(p.target.to_hex());
                                }
                            });
                        });
                    if let Some(new_c) = commit_color {
                        self.active_mut().active_group_mut().pickers[i].target = new_c;
                        self.hex_buf.insert(i, new_c.to_hex());
                        self.mark_dirty();
                    }

                    ui.label(
                        egui::RichText::new(p.target.to_hex())
                            .monospace()
                            .color(TEXT_DIM)
                            .small(),
                    );

                    if let Some(l) = live_color {
                        ui.separator();
                        ui.label(egui::RichText::new(self.s().live).color(TEXT_DIM).small());
                        color_swatch(ui, l, 22.0);
                    }

                    ui.add_space(8.0);
                    let can_remove = self.active().active_group().pickers.len() > MIN_PICKERS;
                    let col = if can_remove { BAD } else { TEXT_DIM };
                    let resp = icon_button(ui, "x", col).on_hover_text(self.s().remove_slot_tip);
                    if can_remove && resp.clicked() {
                        self.pending_confirm = PendingConfirm::DeletePicker(i);
                    }
                });
            });
        ui.add_space(6.0);
    }
}
