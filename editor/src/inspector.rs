// The right panel: everything about the selected object, or the scene if nothing is selected.
use crate::app::App;
use crate::project::FileKind;
use crate::theme;
use egui_macroquad::egui::{self, CollapsingHeader, ComboBox, DragValue, RichText, Ui};
use warpgon::scene::{Body, BodyKind, Controls, SoundEffect, Sprite, Style, Trigger, When};

const LABEL: f32 = 92.0;

// a name on the left and its value on the right
fn row<R>(ui: &mut Ui, label: &str, value: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(LABEL, 18.0), egui::Sense::hover());
        ui.painter().text(rect.left_center(), egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(13.0), theme::DIM);
        value(ui)
    })
    .inner
}

fn choose_file(ui: &mut Ui, id: &str, value: &mut String, files: &[String]) {
    let shown = if value.is_empty() { "None".to_string() } else { value.clone() };
    ComboBox::from_id_salt(id).selected_text(shown).width(130.0).truncate().show_ui(ui, |ui| {
        for file in files {
            ui.selectable_value(value, file.clone(), file);
        }
        if files.is_empty() {
            ui.label("Import a file first");
        }
    });
}

// a section with a remove button. Gives false once it's removed
fn component(ui: &mut Ui, title: &str, contents: impl FnOnce(&mut Ui)) -> bool {
    ui.separator();
    let top = ui.cursor().top();
    let right = ui.max_rect().right();
    CollapsingHeader::new(RichText::new(title).strong()).id_salt(title).default_open(true).show(ui, contents);
    // drawn by hand, because adding a normal button here would move everything below it
    let button = egui::Rect::from_min_size(egui::pos2(right - 20.0, top), egui::vec2(20.0, 20.0));
    let response = ui.interact(button, ui.id().with(("remove", title)), egui::Sense::click()).on_hover_text("Remove");
    let color = if response.hovered() { egui::Color32::WHITE } else { theme::DIM };
    ui.painter().text(button.center(), egui::Align2::CENTER_CENTER, "✖", egui::FontId::proportional(11.0), color);
    !response.clicked()
}

impl App {
    pub fn inspector(&mut self, ui: &mut Ui) {
        match self.selected {
            Some(i) => self.object_inspector(ui, i),
            None => self.scene_inspector(ui),
        }
    }

    fn scene_inspector(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("Scene").heading());
        ui.separator();
        let scene = &mut self.scene;
        row(ui, "Background", |ui| ui.color_edit_button_srgb(&mut scene.background));
        row(ui, "Gravity", |ui| ui.add(DragValue::new(&mut scene.gravity).speed(5.0).range(-20000.0..=20000.0)));
        row(ui, "Game view", |ui| {
            ui.add(DragValue::new(&mut scene.view_width).range(16.0..=8192.0));
            ui.label("x");
            ui.add(DragValue::new(&mut scene.view_height).range(16.0..=8192.0));
        });
        let changed = row(ui, "Smooth images", |ui| ui.checkbox(&mut scene.smooth, "").on_hover_text("Off keeps pixel art sharp").changed());
        if changed {
            self.assets.set_smooth(self.scene.smooth);
        }
        ui.add_space(10.0);
        ui.label(RichText::new("Select an object to edit it").color(theme::DIM));
    }

    fn object_inspector(&mut self, ui: &mut Ui, i: usize) {
        let images = self.project.names(FileKind::Image);
        let sounds = self.project.names(FileKind::Sound);
        let scenes = self.project.names(FileKind::Scene);
        let mut size_to_image = None;
        let mut listen = None;
        let object = &mut self.scene.objects[i];

        ui.horizontal(|ui| {
            ui.checkbox(&mut object.visible, "").on_hover_text("Visible");
            ui.add(egui::TextEdit::singleline(&mut object.name).desired_width(f32::INFINITY));
        });
        ui.separator();
        CollapsingHeader::new(RichText::new("Transform").strong()).default_open(true).show(ui, |ui| {
            row(ui, "Position", |ui| {
                ui.add(DragValue::new(&mut object.x).prefix("X  ").max_decimals(1));
                ui.add(DragValue::new(&mut object.y).prefix("Y  ").max_decimals(1));
            });
            row(ui, "Size", |ui| {
                ui.add(DragValue::new(&mut object.width).prefix("W  ").range(1.0..=100000.0).max_decimals(1));
                ui.add(DragValue::new(&mut object.height).prefix("H  ").range(1.0..=100000.0).max_decimals(1));
            });
        });

        if let Some(sprite) = &mut object.sprite {
            let keep = component(ui, "Sprite", |ui| {
                row(ui, "Image", |ui| choose_file(ui, "image", &mut sprite.image, &images));
                row(ui, "Flip", |ui| ui.checkbox(&mut sprite.flip, ""));
                row(ui, "Face movement", |ui| ui.checkbox(&mut sprite.face_movement, "").on_hover_text("Turn around when walking left"));
                row(ui, "Sheet", |ui| {
                    ui.add(DragValue::new(&mut sprite.columns).range(1..=256).speed(0.1).suffix(" columns"));
                    ui.add(DragValue::new(&mut sprite.rows).range(1..=256).speed(0.1).suffix(" rows"));
                });
                row(ui, "Animation", |ui| {
                    ui.add(DragValue::new(&mut sprite.first).prefix("from ").range(0..=65535).speed(0.1));
                    ui.add(DragValue::new(&mut sprite.frames).suffix(" frames").range(1..=65535).speed(0.1));
                });
                row(ui, "Speed", |ui| ui.add(DragValue::new(&mut sprite.speed).suffix(" per second").range(0.0..=240.0).speed(0.1)));
                if ui.button("Use the image's size").clicked() {
                    size_to_image = Some((sprite.image.clone(), sprite.columns, sprite.rows));
                }
            });
            if !keep {
                object.sprite = None;
            }
        }

        if let Some(color) = &mut object.color {
            let keep = component(ui, "Color", |ui| {
                row(ui, "Fill", |ui| ui.color_edit_button_srgba_unmultiplied(color));
            });
            if !keep {
                object.color = None;
            }
        }

        if let Some(body) = &mut object.body {
            let controlled = object.controls.is_some();
            let keep = component(ui, "Body", |ui| {
                if controlled {
                    ui.label(RichText::new("Moved by its controls").color(theme::DIM));
                } else {
                    row(ui, "Type", |ui| {
                        ui.selectable_value(&mut body.kind, BodyKind::Fixed, "Fixed").on_hover_text("Blocks others and never moves");
                        ui.selectable_value(&mut body.kind, BodyKind::Moving, "Moving").on_hover_text("Falls, and is blocked by fixed bodies");
                    });
                }
                if controlled || body.kind == BodyKind::Moving {
                    row(ui, "Gravity", |ui| ui.add(DragValue::new(&mut body.gravity).speed(0.05).range(-10.0..=10.0).prefix("x ")));
                }
            });
            if !keep {
                object.body = None;
            }
        }

        if let Some(controls) = &mut object.controls {
            let keep = component(ui, "Controls", |ui| {
                row(ui, "View", |ui| {
                    ui.selectable_value(&mut controls.style, Style::SideView, "Side");
                    ui.selectable_value(&mut controls.style, Style::TopDown, "Top-down");
                });
                row(ui, "Speed", |ui| ui.add(DragValue::new(&mut controls.speed).speed(2.0).range(0.0..=10000.0)));
                if controls.style == Style::SideView {
                    row(ui, "Jump", |ui| ui.add(DragValue::new(&mut controls.jump).speed(2.0).range(0.0..=10000.0)));
                }
                ui.label(RichText::new("Arrow keys or WASD, Space to jump").small().color(theme::DIM));
            });
            if !keep {
                object.controls = None;
            }
        }

        if let Some(trigger) = &mut object.trigger {
            let keep = component(ui, "Trigger", |ui| {
                ui.label(RichText::new("When a controlled object touches it").small().color(theme::DIM));
                row(ui, "Do", |ui| {
                    let name = match trigger {
                        Trigger::Remove => "Remove this object",
                        Trigger::Restart => "Restart the scene",
                        Trigger::OpenScene(_) => "Open a scene",
                    };
                    ComboBox::from_id_salt("trigger").selected_text(name).width(130.0).show_ui(ui, |ui| {
                        ui.selectable_value(trigger, Trigger::Remove, "Remove this object");
                        ui.selectable_value(trigger, Trigger::Restart, "Restart the scene");
                        if ui.selectable_label(matches!(trigger, Trigger::OpenScene(_)), "Open a scene").clicked() {
                            *trigger = Trigger::OpenScene(String::new());
                        }
                    });
                });
                if let Trigger::OpenScene(name) = trigger {
                    row(ui, "Scene", |ui| choose_file(ui, "scene", name, &scenes));
                }
            });
            if !keep {
                object.trigger = None;
            }
        }

        if !object.sounds.is_empty() {
            let mut remove = None;
            let keep = component(ui, "Sounds", |ui| {
                for (n, sound) in object.sounds.iter_mut().enumerate() {
                    ui.push_id(n, |ui| {
                        row(ui, "File", |ui| {
                            choose_file(ui, "sound", &mut sound.file, &sounds);
                        });
                        row(ui, "Play on", |ui| {
                            ui.selectable_value(&mut sound.when, When::Start, "Start");
                            ui.selectable_value(&mut sound.when, When::Jump, "Jump");
                            ui.selectable_value(&mut sound.when, When::Touch, "Touch");
                        });
                        row(ui, "Volume", |ui| ui.add(egui::Slider::new(&mut sound.volume, 0.0..=1.0)));
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut sound.repeat, "Repeat");
                            if ui.button("Listen").clicked() {
                                listen = Some((sound.file.clone(), sound.volume));
                            }
                            if ui.button("Remove").clicked() {
                                remove = Some(n);
                            }
                        });
                        ui.add_space(6.0);
                    });
                }
            });
            if let Some(n) = remove {
                object.sounds.remove(n);
            }
            if !keep {
                object.sounds.clear();
            }
        }

        if object.camera && !component(ui, "Camera follow", |ui| {
            ui.label(RichText::new("The camera stays on this object").color(theme::DIM));
        }) {
            object.camera = false;
        }

        ui.separator();
        ui.vertical_centered_justified(|ui| {
            ui.menu_button("Add component", |ui| {
                ui.set_min_width(160.0);
                let item = |ui: &mut Ui, name: &str, has: bool| {
                    let clicked = ui.add_enabled(!has, egui::Button::new(name)).clicked();
                    if clicked {
                        ui.close_menu();
                    }
                    clicked
                };
                if item(ui, "Sprite", object.sprite.is_some()) {
                    object.sprite = Some(Sprite { image: images.first().cloned().unwrap_or_default(), ..Default::default() });
                }
                if item(ui, "Color", object.color.is_some()) {
                    object.color = Some([200, 200, 200, 255]);
                }
                if item(ui, "Body", object.body.is_some()) {
                    object.body = Some(Body::default());
                }
                if item(ui, "Controls", object.controls.is_some()) {
                    object.controls = Some(Controls::default());
                    object.body.get_or_insert_default().kind = BodyKind::Moving;
                }
                if item(ui, "Trigger", object.trigger.is_some()) {
                    object.trigger = Some(Trigger::default());
                }
                if item(ui, "Sound", false) {
                    object.sounds.push(SoundEffect { file: sounds.first().cloned().unwrap_or_default(), ..Default::default() });
                }
                if item(ui, "Camera follow", object.camera) {
                    object.camera = true;
                }
            });
        });

        if let Some((image, columns, rows)) = size_to_image {
            if let Some((_, [width, height])) = self.thumbnails.get(&image) {
                object.width = (*width as f32 / columns as f32).max(1.0);
                object.height = (*height as f32 / rows as f32).max(1.0);
            }
        }
        if let Some((file, volume)) = listen {
            self.audio.stop(&file);
            self.audio.play(&file, volume);
        }
    }
}
