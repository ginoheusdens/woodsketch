//! The Templates panel in the tray: make a cabinet, door, drawer, face frame or table from a few
//! sizes, or change the sizes of one that's selected.

use eframe::egui;
use woodsketch_doc::joinery::LOOSE_TENONS;
use woodsketch_doc::library::LIBRARY;
use woodsketch_doc::template::{BackJoint, CaseJoints, DoorStyle, DrawerJoints, Fill, FrameJoints, Fronts, HingeSide, Made, Pulls, Template};
use woodsketch_doc::units::{format_length, parse_shown};
use woodsketch_i18n::t;

use woodsketch_doc::{Document, InstanceId, MaterialKind};

/// Making a new one: which template (with its sizes) and wood, kept between frames.
#[derive(Clone)]
struct Draft {
    template: Template,
    wood: String,
}

/// The panel for making a new template. The new one is carried by the Move tool until a click
/// puts it down, so it goes where you want it rather than a foot to the right of everything.
pub fn new(ui: &mut egui::Ui, doc: &mut Document, tools: &mut woodsketch_tools::Tools) {
    let id = egui::Id::new("template_draft");
    let mut draft = ui.data(|d| d.get_temp::<Draft>(id)).unwrap_or_else(|| Draft { template: Template::all()[0], wood: "Pine".into() });
    ui.horizontal_wrapped(|ui| {
        for template in Template::all() {
            let on = std::mem::discriminant(&template) == std::mem::discriminant(&draft.template);
            if ui.selectable_label(on, template.name()).clicked() && !on {
                draft.template = template;
            }
        }
    });
    ui.add_space(4.0);
    let woods = woods(doc);
    egui::Grid::new("template_wood").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(t!("template-wood"));
        egui::ComboBox::from_id_salt("template_wood_pick").selected_text(&draft.wood).height(400.0).show_ui(ui, |ui| {
            for name in &woods {
                ui.selectable_value(&mut draft.wood, name.clone(), name);
            }
        });
        ui.end_row();
    });
    let valid = sizes(ui, "new", &mut draft.template, &thicknesses(doc, &draft.wood), &thicknesses(doc, "Plywood"));
    let check = draft.template.check();
    if let Err(why) = &check
        && valid
    {
        ui.colored_label(ui.visuals().warn_fg_color, why);
    }
    let make = ui.add_enabled(valid && check.is_ok(), egui::Button::new(t!("template-add", "template" => draft.template.name().to_lowercase())));
    if make.on_hover_text(t!("template-add-hint")).clicked() {
        let wood = wood_id_for(doc, &draft.wood);
        match tools.place_template(doc, &draft.template, wood) {
            Err(e) => {
                ui.data_mut(|d| d.insert_temp(egui::Id::new("template_error"), e));
            }
            Ok(()) => {
                ui.data_mut(|d| d.remove::<String>(egui::Id::new("template_error")));
            }
        }
    }
    if let Some(e) = ui.data(|d| d.get_temp::<String>(egui::Id::new("template_error"))) {
        ui.colored_label(ui.visuals().error_fg_color, e);
    }
    ui.data_mut(|d| d.insert_temp(id, draft));
}

/// The panel for a selected template group: its sizes, to change.
pub fn change(ui: &mut egui::Ui, doc: &mut Document, instance: InstanceId, made: Made) {
    let id = egui::Id::new(("template_change", instance));
    let mut template = ui.data(|d| d.get_temp::<Template>(id)).unwrap_or(made.template);
    // The wood it's made of, to change too.
    let wood_id = egui::Id::new(("template_change_wood", instance));
    let current = made.wood.and_then(|m| doc.scene().material(m)).map_or_else(|| "Pine".to_owned(), |m| m.name.clone());
    let mut wood = ui.data(|d| d.get_temp::<String>(wood_id)).unwrap_or_else(|| current.clone());
    let woods = woods(doc);
    egui::Grid::new(("template_change_wood_grid", instance)).num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(t!("template-wood"));
        egui::ComboBox::from_id_salt(wood_id).selected_text(&wood).height(400.0).show_ui(ui, |ui| {
            for name in &woods {
                ui.selectable_value(&mut wood, name.clone(), name);
            }
        });
        ui.end_row();
    });
    ui.data_mut(|d| d.insert_temp(wood_id, wood.clone()));
    let valid = sizes(ui, &format!("{instance:?}"), &mut template, &thicknesses(doc, &wood), &thicknesses(doc, "Plywood"));
    let check = template.check();
    if let Err(why) = &check
        && valid
    {
        ui.colored_label(ui.visuals().warn_fg_color, why);
    }
    let changed = template != made.template || wood != current;
    let button = ui.add_enabled(valid && check.is_ok() && changed, egui::Button::new(t!("template-change-size")));
    if button.on_hover_text(t!("template-change-size-hint")).clicked() {
        let wood = wood_id_for(doc, &wood);
        match doc.rebuild_template(instance, &template, wood) {
            Ok(_) => ui.data_mut(|d| {
                d.remove::<Template>(id);
                d.remove::<String>(wood_id);
            }),
            Err(e) => {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
        }
        return;
    }
    ui.data_mut(|d| d.insert_temp(id, template));
}

/// The woods a template can be made of: the drawing's, then the library's others.
fn woods(doc: &Document) -> Vec<String> {
    let usable = |kind: MaterialKind| matches!(kind, MaterialKind::SolidWood | MaterialKind::SheetGood);
    let mut names: Vec<String> = doc.scene().materials().filter(|(_, m)| usable(m.kind)).map(|(_, m)| m.name.clone()).collect();
    for preset in LIBRARY.iter().filter(|p| usable(p.kind)) {
        if !names.iter().any(|n| n == preset.name) {
            names.push(preset.name.to_owned());
        }
    }
    names
}

/// The drawing's material named `name`, adding it from the library if it isn't there yet.
fn wood_id_for(doc: &mut Document, name: &str) -> Option<woodsketch_doc::MaterialId> {
    if let Some((id, _)) = doc.scene().materials().find(|(_, m)| m.name == name) {
        return Some(id);
    }
    LIBRARY.iter().find(|p| p.name == name).map(|p| doc.add_preset(p))
}

/// The thicknesses the wood called `name` comes in (the drawing's material, else the library's),
/// for the Stock drop-down.
fn thicknesses(doc: &Document, name: &str) -> Vec<f64> {
    let standard = doc.scene().materials().find(|(_, m)| m.name == name).map(|(_, m)| m.standard.clone());
    let standard = standard.or_else(|| LIBRARY.iter().find(|p| p.name == name).map(|p| p.material().standard));
    standard.map(|s| s.thicknesses).unwrap_or_default()
}

/// The template's sizes and joints; `false` while a size doesn't read as one. `thicknesses` are
/// the wood's standard ones, offered beside each Stock field, and `panels` the plywood's, beside
/// a cabinet's back.
fn sizes(ui: &mut egui::Ui, key: &str, template: &mut Template, thicknesses: &[f64], panels: &[f64]) -> bool {
    let mut valid = true;
    // Each template keeps its own typed text, so switching from Cabinet to Drawer doesn't carry a
    // cabinet's width over.
    let key = &format!("{key} {}", template.name());
    egui::Grid::new(("template_sizes", key, template.name())).num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        let mut length = |ui: &mut egui::Ui, salt: &str, label: &str, value: &mut f64| {
            let offered = match salt {
                "Stock" => thicknesses,
                "Back thickness" => panels,
                _ => &[],
            };
            valid &= length_field(ui, (key, salt), label, value, offered);
        };
        match template {
            Template::Cabinet(c) => {
                length(ui, "Width", &t!("template-width"), &mut c.width);
                length(ui, "Height", &t!("template-height"), &mut c.height);
                length(ui, "Depth", &t!("template-depth"), &mut c.depth);
                length(ui, "Stock", &t!("template-stock"), &mut c.stock);
                ui.label(t!("template-shelves")).on_hover_text(t!("template-shelves-hint"));
                ui.add(egui::DragValue::new(&mut c.shelves).range(0..=20));
                ui.end_row();
                if c.shelves > 0 {
                    ui.label("");
                    ui.checkbox(&mut c.adjustable, t!("template-adjustable"));
                    ui.end_row();
                }
                pick(ui, key, "Joints", &t!("template-joints"), &mut c.joints, &CaseJoints::ALL, |j| j.name());
                if c.joints == CaseJoints::LooseTenons {
                    tenon_size(ui, key, &mut c.tenon);
                }
                if matches!(c.joints, CaseJoints::Biscuits | CaseJoints::LooseTenons) {
                    ui.label(t!("template-count")).on_hover_text(t!("template-count-hint"));
                    ui.add(
                        egui::DragValue::new(&mut c.count)
                            .range(0..=20)
                            .custom_formatter(|n, _| if n == 0.0 { t!("template-count-auto") } else { format!("{n}") }),
                    );
                    ui.end_row();
                    if c.count == 0 {
                        length(ui, "Spacing", &t!("template-spacing"), &mut c.spacing);
                    }
                }
                ui.label(t!("template-back"));
                ui.checkbox(&mut c.back, t!("template-back-ply"));
                ui.end_row();
                if c.back {
                    pick(ui, key, "Back joint", &t!("template-back-joint"), &mut c.back_joint, &BackJoint::ALL, |j| j.name());
                    length(ui, "Back thickness", &t!("template-back-thickness"), &mut c.back_thickness);
                    if matches!(c.back_joint, BackJoint::Groove | BackJoint::Between) {
                        length(ui, "Back inset", &t!("template-back-inset"), &mut c.back_inset);
                    }
                }
                // Each opening, top first as you see them: open, a drawer, or doors.
                let n = c.shelves as usize;
                for k in (0..=n.min(c.fills.len() - 1)).rev() {
                    let label = match (k, n) {
                        (0, 0) => t!("template-opening"),
                        (0, _) => t!("template-opening-bottom"),
                        (k, n) if k == n => t!("template-opening-top"),
                        (k, _) => t!("template-opening-n", "n" => k + 1),
                    };
                    // The salt is the opening's number, so each keeps its own dropdown however
                    // the openings happen to be named.
                    valid &= opening_row(ui, key, k, &label, &mut c.fills[k], &mut c.heights[k]);
                    // The division under it: a shelf, or nothing, as between stacked drawers.
                    if k > 0 {
                        let mut shelf = !c.no_shelf[k - 1];
                        ui.label("");
                        ui.checkbox(&mut shelf, t!("template-shelf-here")).on_hover_text(t!("template-shelf-here-hint"));
                        ui.end_row();
                        c.no_shelf[k - 1] = !shelf;
                    }
                }
                let used = &c.fills[..=n.min(c.fills.len() - 1)];
                let (drawers, doors) = (used.contains(&Fill::Drawer), used.contains(&Fill::Doors));
                if drawers || doors {
                    pick(ui, key, "Fronts", &t!("template-fronts"), &mut c.fronts, &Fronts::ALL, |f| f.name());
                    pick(ui, key, "Pulls", &t!("template-pulls"), &mut c.pulls, &Pulls::ALL, |p| p.name());
                }
                if doors {
                    pick(ui, key, "Doors", &t!("template-doors"), &mut c.doors, &DoorStyle::ALL, |d| d.name());
                    pick(ui, key, "Single doors hinge", &t!("template-hinge"), &mut c.hinge, &HingeSide::ALL, |h| h.name());
                }
                if drawers {
                    pick(ui, key, "Drawer corners", &t!("template-drawer-corners"), &mut c.drawer_joints, &DrawerJoints::ALL, |j| j.name());
                }
            }
            Template::Door(d) => {
                length(ui, "Width", &t!("template-width"), &mut d.width);
                length(ui, "Height", &t!("template-height"), &mut d.height);
                pick(ui, key, "Style", &t!("template-style"), &mut d.style, &DoorStyle::ALL, |s| s.name());
                length(ui, "Stock", &t!("template-stock"), &mut d.stock);
                if d.style == DoorStyle::FrameAndPanel {
                    length(ui, "Stiles", &t!("template-stiles"), &mut d.stile);
                    length(ui, "Rails", &t!("template-rails"), &mut d.rail);
                    length(ui, "Panel", &t!("template-panel"), &mut d.panel);
                    pick(ui, key, "Joints", &t!("template-joints"), &mut d.joints, &FrameJoints::ALL, |j| j.name());
                }
            }
            Template::Drawer(d) => {
                length(ui, "Width", &t!("template-width"), &mut d.width);
                length(ui, "Height", &t!("template-height"), &mut d.height);
                length(ui, "Depth", &t!("template-depth"), &mut d.depth);
                length(ui, "Stock", &t!("template-stock"), &mut d.stock);
                pick(ui, key, "Corners", &t!("template-corners"), &mut d.joints, &DrawerJoints::ALL, |j| j.name());
            }
            Template::FaceFrame(f) => {
                length(ui, "Width", &t!("template-width"), &mut f.width);
                length(ui, "Height", &t!("template-height"), &mut f.height);
                length(ui, "Stiles", &t!("template-stiles"), &mut f.stile);
                length(ui, "Rails", &t!("template-rails"), &mut f.rail);
                length(ui, "Stock", &t!("template-stock"), &mut f.stock);
                ui.label(t!("template-middle-rails"));
                ui.add(egui::DragValue::new(&mut f.middle_rails).range(0..=10));
                ui.end_row();
                pick(ui, key, "Joints", &t!("template-joints"), &mut f.joints, &FrameJoints::ALL, |j| j.name());
            }
            Template::Table(t) => {
                length(ui, "Width", &t!("template-width"), &mut t.width);
                length(ui, "Depth", &t!("template-depth"), &mut t.depth);
                length(ui, "Height", &t!("template-height"), &mut t.height);
                length(ui, "Legs", &t!("template-legs"), &mut t.leg);
                length(ui, "Aprons", &t!("template-aprons"), &mut t.apron);
                length(ui, "Top", &t!("template-top"), &mut t.top);
                pick(ui, key, "Joints", &t!("template-joints"), &mut t.joints, &FrameJoints::ALL, |j| j.name());
            }
        }
    });
    ui.weak(match template {
        Template::Cabinet(_) => t!("template-note-cabinet"),
        Template::Door(_) => t!("template-note-door"),
        Template::Drawer(_) => t!("template-note-drawer"),
        Template::FaceFrame(_) => t!("template-note-face-frame"),
        Template::Table(_) => t!("template-note-table"),
    });
    valid
}

/// A length typed as in the Measurements box (`30`, `2'6"`, `760mm`). Keeps what's typed
/// while it doesn't read; `false` then. Where `offered` has sizes (a wood's standard
/// thicknesses), a drop-down beside the field picks one of them instead of typing it.
fn length_field(ui: &mut egui::Ui, key: (&str, &str), label: &str, value: &mut f64, offered: &[f64]) -> bool {
    let id = egui::Id::new(("template_length", key));
    let mut text = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| format_length(*value));
    ui.label(label);
    let mut picked = None;
    let response = ui
        .horizontal(|ui| {
            let (response, _) = crate::chrome::value_field(ui, &mut text, 80.0);
            if !offered.is_empty() {
                // A drop-down for the mouse only: clickable but never given the keyboard, so Tab
                // and Enter go on from the field to the next size rather than stopping at it.
                let height = ui.spacing().interact_size.y;
                let (rect, button) = ui.allocate_exact_size(egui::vec2(24.0, height), egui::Sense::CLICK);
                let hint = t!("template-stock-pick-hint");
                button.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, &hint));
                let look = ui.style().interact(&button);
                ui.painter().rect(rect, look.corner_radius, look.weak_bg_fill, look.bg_stroke, egui::StrokeKind::Inside);
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    egui_phosphor::regular::CARET_DOWN,
                    egui::FontId::proportional(12.0),
                    look.text_color(),
                );
                let button = button.on_hover_text(hint.clone());
                egui::Popup::menu(&button).show(|ui| {
                    for &size in offered {
                        if ui.selectable_label((size - *value).abs() < 1e-9, format_length(size)).clicked() {
                            picked = Some(size);
                            ui.close();
                        }
                    }
                });
            }
            response
        })
        .inner;
    ui.end_row();
    // A size picked from the list is that size exactly, even where it shows rounded.
    if let Some(size) = picked {
        *value = size;
        text = format_length(size);
    }
    // A back's inset may be none at all (flush with the back edges); every other size is more.
    let parsed = parse_shown(&text, *value).ok().filter(|v| *v > 0.0 || (key.1 == "Back inset" && *v == 0.0));
    if let Some(v) = parsed {
        *value = v;
    }
    if response.lost_focus() && parsed.is_some() {
        text = format_length(*value);
    }
    ui.data_mut(|d| d.insert_temp(id, text));
    parsed.is_some()
}

/// One of a cabinet's openings: what fills it, and its height -- `Auto` (0) to share what is left.
/// `false` while the height doesn't read.
fn opening_row(ui: &mut egui::Ui, key: &str, k: usize, label: &str, fill: &mut Fill, height: &mut f64) -> bool {
    let auto = t!("template-height-auto");
    let id = egui::Id::new(("template_opening_height", key, k));
    let shown = |h: f64| if h <= 0.0 { auto.clone() } else { format_length(h) };
    let mut text = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| shown(*height));
    ui.label(label);
    let response = ui
        .horizontal(|ui| {
            egui::ComboBox::from_id_salt(("template_pick", key, format!("opening {k}"))).selected_text(fill.name()).show_ui(ui, |ui| {
                for option in Fill::ALL {
                    ui.selectable_value(fill, option, option.name());
                }
            });
            crate::chrome::value_field(ui, &mut text, 70.0).0.on_hover_text(t!("template-height-hint"))
        })
        .inner;
    ui.end_row();
    let typed = text.trim();
    let parsed = if typed.is_empty() || typed.eq_ignore_ascii_case(&auto) || typed.eq_ignore_ascii_case("auto") {
        Some(0.0)
    } else {
        parse_shown(typed, *height).ok().filter(|v| *v > 0.0)
    };
    if let Some(h) = parsed {
        *height = h;
    }
    if response.lost_focus() && parsed.is_some() {
        text = shown(*height);
    }
    ui.data_mut(|d| d.insert_temp(id, text));
    parsed.is_some()
}

/// The loose tenon size for a cabinet's joints: one picked for the stock, or a size of its own.
fn tenon_size(ui: &mut egui::Ui, key: &str, tenon: &mut Option<usize>) {
    let name = |i: usize| {
        let (t, w, l) = LOOSE_TENONS[i];
        format!("{t} x {w} x {l} mm")
    };
    ui.label(t!("template-tenon"));
    let shown = tenon.map_or_else(|| t!("template-tenon-auto"), name);
    egui::ComboBox::from_id_salt(("template_tenon", key)).selected_text(shown).show_ui(ui, |ui| {
        ui.selectable_value(tenon, None, t!("template-tenon-auto"));
        for i in 0..LOOSE_TENONS.len() {
            ui.selectable_value(tenon, Some(i), name(i));
        }
    });
    ui.end_row();
}

/// A drop-down of `all`, keyed by the panel (`key`) as well as by what it picks, since the
/// Templates panel and a made template's own Sizes panel can stand open together and two
/// drop-downs with one id are one drop-down to egui.
fn pick<T: Copy + PartialEq>(ui: &mut egui::Ui, key: &str, salt: &str, label: &str, value: &mut T, all: &[T], name: impl Fn(T) -> &'static str) {
    ui.label(label);
    egui::ComboBox::from_id_salt(("template_pick", key, salt)).selected_text(name(*value)).show_ui(ui, |ui| {
        for &option in all {
            ui.selectable_value(value, option, name(option));
        }
    });
    ui.end_row();
}
