//! The palette's controls in the config panel: switch the palette, and pin any
//! role to a colour of your choosing, live. "Copy pins" gives the `.tags` lines
//! that keep them.

use egui::{Color32, RichText, Ui, vec2};

use super::{builtin, current, egui_color, pins_text, role, set_pin, use_palette};

fn swatch(ui: &mut Ui, hex: u32) {
    let (rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), egui::Sense::hover());
    let c = Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8);
    ui.painter().rect_filled(rect, 3.0, c);
}

/// The palette's name, which opens and shuts its controls.
pub(crate) fn header(ui: &mut Ui, open: &mut bool) {
    let button = egui::Button::new(format!("Palette: {}", current().palette.name)).selected(*open);
    if ui.add(button).clicked() {
        *open = !*open;
    }
}

pub(crate) fn controls(ui: &mut Ui) {
    let t = current();
    ui.horizontal_wrapped(|ui| {
        for p in builtin() {
            if ui.selectable_label(p.name == t.palette.name, &p.name).clicked() && p.name != t.palette.name {
                use_palette(&p.name);
            }
        }
    });
    // Room below for the button and the note, which may wrap.
    let max = (ui.available_height() - 5.0 * crate::EM).max(4.0 * crate::EM);
    egui::ScrollArea::vertical().id_salt("palette roles").max_height(max).show(ui, |ui| {
        for rule in t.roles.rules.iter() {
            let picks = t.picks(&rule.name);
            let pinned = t.pinned(&rule.name);
            ui.horizontal(|ui| {
                for &i in picks {
                    swatch(ui, t.palette.swatches[i].hex);
                }
                let label = RichText::new(&rule.name).color(egui_color(role::TEXT, 1.0));
                if rule.count.is_some() {
                    ui.label(label);
                    return;
                }
                let now = &t.palette.swatches[picks[0]].name;
                let text =
                    if pinned { format!("{} · pinned {now}", rule.name) } else { format!("{} · {now}", rule.name) };
                egui::ComboBox::from_id_salt(("role pin", &rule.name)).selected_text(text).show_ui(ui, |ui| {
                    if ui.selectable_label(!pinned, "by its rule").clicked() {
                        set_pin(&rule.name, None);
                    }
                    for s in &t.palette.swatches {
                        ui.horizontal(|ui| {
                            swatch(ui, s.hex);
                            let chosen = pinned && picks[0] == s.index;
                            if ui.selectable_label(chosen, &s.name).clicked() {
                                set_pin(&rule.name, Some(vec![s.index]));
                            }
                        });
                    }
                });
            });
        }
    });
    if ui.button("Copy pins").clicked() {
        ui.ctx().copy_text(pins_text());
    }
    ui.label(
        RichText::new("Pins last until reload; send the copied lines to Claude to keep them.")
            .small()
            .color(egui_color(role::DIM, 1.0)),
    );
}
