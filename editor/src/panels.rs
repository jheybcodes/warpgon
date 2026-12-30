// The menus, toolbar, hierarchy, asset browser, console and pop-up windows.
use crate::app::{App, Next, Tab};
use crate::project::{FileKind, valid_name};
use crate::theme;
use crate::viewport::Tool;
use egui_macroquad::egui::{self, Align, Align2, Color32, DragValue, Frame, Key, KeyboardShortcut, Layout, Modifiers, RichText, ScrollArea, Sense, Ui};

const CTRL: Modifiers = Modifiers::COMMAND;

impl App {
    pub fn panels(&mut self, ctx: &egui::Context) {
        let popup = self.asking.is_some() || self.naming.is_some();
        if !popup {
            self.shortcuts(ctx);
        }
        if self.playing.is_some() {
            // or Space and the arrow keys would press buttons
            ctx.memory_mut(|memory| {
                if let Some(id) = memory.focused() {
                    memory.surrender_focus(id);
                }
            });
        }
        let editing = self.playing.is_none();

        egui::TopBottomPanel::top("menu").show(ctx, |ui| self.menu(ui));
        egui::TopBottomPanel::top("toolbar").exact_height(34.0).show(ctx, |ui| self.toolbar(ui));
        egui::TopBottomPanel::bottom("status").exact_height(22.0).show(ctx, |ui| self.status(ui));
        egui::TopBottomPanel::bottom("files").resizable(true).default_height(170.0).height_range(80.0..=400.0).show(ctx, |ui| {
            self.bottom(ui);
        });
        egui::SidePanel::left("hierarchy").default_width(200.0).width_range(140.0..=400.0).show(ctx, |ui| {
            ui.add_enabled_ui(editing, |ui| self.hierarchy(ui));
        });
        egui::SidePanel::right("inspector").default_width(270.0).width_range(250.0..=450.0).show(ctx, |ui| {
            ui.add_space(4.0);
            ui.label(RichText::new("INSPECTOR").small().color(theme::DIM));
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.add_enabled_ui(editing, |ui| self.inspector(ui));
            });
        });
        egui::CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| self.viewport(ui));
        self.popups(ctx);
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        let pressed = |modifiers, key| ctx.input_mut(|input| input.consume_shortcut(&KeyboardShortcut::new(modifiers, key)));
        if pressed(CTRL, Key::P) {
            if self.playing.is_some() { self.stop() } else { self.play() }
        }
        if self.playing.is_some() {
            if pressed(Modifiers::NONE, Key::Escape) {
                self.stop();
            }
            return;
        }
        if pressed(CTRL | Modifiers::SHIFT, Key::S) {
            self.naming = Some((self.scene_name.clone().unwrap_or("main".into()), None));
        } else if pressed(CTRL, Key::S) {
            self.save(None);
        }
        if pressed(CTRL, Key::N) {
            self.request(Next::NewScene);
        }
        if ctx.wants_keyboard_input() {
            return; // the other keys are for typing
        }
        if pressed(CTRL | Modifiers::SHIFT, Key::Z) || pressed(CTRL, Key::Y) {
            self.redo();
        } else if pressed(CTRL, Key::Z) {
            self.undo();
        }
        if pressed(CTRL, Key::D) {
            self.duplicate();
        }
        if pressed(Modifiers::NONE, Key::Delete) {
            self.delete();
        }
        if pressed(Modifiers::NONE, Key::Escape) {
            self.selected = None;
        }
        for (key, tool) in [(Key::Q, Tool::Hand), (Key::W, Tool::Move), (Key::R, Tool::Scale)] {
            if pressed(Modifiers::NONE, key) {
                self.tool = tool;
            }
        }
        if pressed(Modifiers::NONE, Key::F) {
            self.focus_selected();
        }
        if pressed(Modifiers::NONE, Key::G) {
            self.show_grid = !self.show_grid;
        }
        // nudge with the arrow keys
        let step = if self.snap { self.grid } else { 1.0 };
        for (key, x, y) in [(Key::ArrowLeft, -1.0, 0.0), (Key::ArrowRight, 1.0, 0.0), (Key::ArrowUp, 0.0, -1.0), (Key::ArrowDown, 0.0, 1.0)] {
            if pressed(Modifiers::NONE, key) {
                if let Some(i) = self.selected {
                    self.scene.objects[i].x += x * step;
                    self.scene.objects[i].y += y * step;
                }
            }
        }
    }

    fn menu(&mut self, ui: &mut Ui) {
        fn item(ui: &mut Ui, name: &str, keys: &str, enabled: bool) -> bool {
            let clicked = ui.add_enabled(enabled, egui::Button::new(name).shortcut_text(keys)).clicked();
            if clicked {
                ui.close_menu();
            }
            clicked
        }
        let editing = self.playing.is_none();
        let chosen = self.selected.is_some() && editing;

        egui::menu::bar(ui, |ui| {
            ui.menu_button("File", |ui| {
                ui.set_min_width(210.0);
                if item(ui, "New scene", "Ctrl+N", true) {
                    self.request(Next::NewScene);
                }
                if item(ui, "Save scene", "Ctrl+S", editing) {
                    self.save(None);
                }
                if item(ui, "Save scene as...", "Ctrl+Shift+S", editing) {
                    self.naming = Some((self.scene_name.clone().unwrap_or("main".into()), None));
                }
                ui.separator();
                if item(ui, "Open project folder...", "", true) {
                    self.choose_project();
                }
                if item(ui, "Import images and sounds...", "", true) {
                    self.choose_import();
                }
                ui.separator();
                if item(ui, "Quit", "", true) {
                    self.request(Next::Quit);
                }
            });
            ui.menu_button("Edit", |ui| {
                ui.set_min_width(180.0);
                let (undo, redo) = self.can_undo();
                if item(ui, "Undo", "Ctrl+Z", undo && editing) {
                    self.undo();
                }
                if item(ui, "Redo", "Ctrl+Y", redo && editing) {
                    self.redo();
                }
                ui.separator();
                if item(ui, "Duplicate", "Ctrl+D", chosen) {
                    self.duplicate();
                }
                if item(ui, "Delete", "Del", chosen) {
                    self.delete();
                }
            });
            ui.menu_button("Object", |ui| {
                ui.set_min_width(160.0);
                ui.add_enabled_ui(editing, |ui| self.add_menu(ui));
            });
            ui.menu_button("View", |ui| {
                ui.set_min_width(180.0);
                if item(ui, "Focus selected", "F", editing) {
                    self.focus_selected();
                }
                if item(ui, "Show game view", "", editing) {
                    self.frame_view();
                }
                if item(ui, if self.show_grid { "Hide grid" } else { "Show grid" }, "G", editing) {
                    self.show_grid = !self.show_grid;
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let name = self.scene_name.clone().unwrap_or("untitled".into());
                let star = if self.dirty() { " *" } else { "" };
                ui.label(RichText::new(format!("{} / {name}{star}", self.project.name())).color(theme::DIM));
            });
        });
    }

    fn add_menu(&mut self, ui: &mut Ui) {
        if ui.button("Empty object").clicked() {
            self.add_empty();
            ui.close_menu();
        }
        if ui.button("Solid block").clicked() {
            self.add_block();
            ui.close_menu();
        }
        let images = self.project.names(FileKind::Image);
        ui.menu_button("Sprite", |ui| {
            for image in &images {
                if ui.button(image).clicked() {
                    self.add_asset(image, self.camera.x.round(), self.camera.y.round());
                    ui.close_menu();
                }
            }
            if images.is_empty() {
                ui.label("Import an image first");
            }
        });
    }

    fn toolbar(&mut self, ui: &mut Ui) {
        ui.horizontal_centered(|ui| {
            for (tool, name, key) in [(Tool::Hand, "Hand", "Q"), (Tool::Move, "Move", "W"), (Tool::Scale, "Scale", "R")] {
                ui.selectable_value(&mut self.tool, tool, name).on_hover_text(format!("Shortcut: {key}"));
            }
            ui.separator();
            ui.toggle_value(&mut self.snap, "Snap").on_hover_text("Snap to the grid while dragging");
            ui.add(DragValue::new(&mut self.grid).range(1.0..=512.0).suffix(" px")).on_hover_text("Grid size");
        });

        // play controls, in the middle of the window
        let area = egui::Rect::from_center_size(ui.max_rect().center(), egui::vec2(140.0, 26.0));
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(area).layout(Layout::left_to_right(Align::Center)), |ui| {
            let size = egui::vec2(66.0, 24.0);
            match self.playing.as_ref().map(|playing| playing.paused) {
                None => {
                    ui.add_space(37.0);
                    if ui.add(egui::Button::new(RichText::new("▶ Play").color(Color32::WHITE)).min_size(size).fill(theme::ACCENT)).on_hover_text("Ctrl+P").clicked() {
                        self.play();
                    }
                }
                Some(paused) => {
                    if ui.add(egui::Button::new("⏹ Stop").min_size(size)).on_hover_text("Esc").clicked() {
                        self.stop();
                    }
                    let name = if paused { "▶ Resume" } else { "⏸ Pause" };
                    if ui.add(egui::Button::new(name).min_size(size)).clicked() {
                        if let Some(playing) = &mut self.playing {
                            playing.paused = !paused;
                        }
                    }
                }
            }
        });
    }

    fn status(&mut self, ui: &mut Ui) {
        ui.horizontal_centered(|ui| {
            if self.playing.is_some() {
                ui.label(RichText::new("Playing. Press Esc to stop").small().color(theme::ACCENT));
                return;
            }
            if let Some((error, text)) = self.log.last() {
                ui.label(RichText::new(text).small().color(if *error { theme::ERROR } else { theme::DIM }));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(format!("{:.0}%", self.camera.zoom * 100.0)).small().color(theme::DIM));
                ui.separator();
                let mouse = ui.input(|input| input.pointer.hover_pos()).filter(|point| self.area.contains(*point));
                if let Some(point) = mouse.map(|point| self.to_scene(point)) {
                    ui.label(RichText::new(format!("X {:.0}   Y {:.0}", point.x, point.y)).small().color(theme::DIM));
                    ui.separator();
                }
                ui.label(RichText::new(format!("{} objects", self.scene.objects.len())).small().color(theme::DIM));
            });
        });
    }

    fn hierarchy(&mut self, ui: &mut Ui) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("HIERARCHY").small().color(theme::DIM));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.menu_button("+ Add", |ui| self.add_menu(ui));
            });
        });
        ui.separator();

        let mut swap = None;
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for i in 0..self.scene.objects.len() {
                if let Some((_, name)) = self.renaming.as_mut().filter(|(n, _)| *n == i) {
                    let edit = ui.add(egui::TextEdit::singleline(name).desired_width(f32::INFINITY));
                    if edit.lost_focus() {
                        let cancelled = ui.input(|input| input.key_pressed(Key::Escape));
                        if !name.trim().is_empty() && !cancelled {
                            self.scene.objects[i].name = name.trim().to_string();
                        }
                        self.renaming = None;
                    } else if !edit.has_focus() {
                        edit.request_focus();
                    }
                    continue;
                }

                let object = &self.scene.objects[i];
                let color = if object.visible { ui.visuals().text_color() } else { theme::DIM };
                let label = egui::SelectableLabel::new(self.selected == Some(i), RichText::new(&object.name).color(color));
                let response = ui.add_sized([ui.available_width(), 20.0], |ui: &mut Ui| {
                    ui.with_layout(Layout::top_down_justified(Align::Min), |ui| ui.add(label)).inner
                });
                if response.clicked() || response.secondary_clicked() {
                    self.selected = Some(i);
                }
                if response.double_clicked() {
                    self.renaming = Some((i, self.scene.objects[i].name.clone()));
                }
                response.context_menu(|ui| {
                    if ui.button("Rename").clicked() {
                        self.renaming = Some((i, self.scene.objects[i].name.clone()));
                        ui.close_menu();
                    }
                    if ui.button("Duplicate").clicked() {
                        self.duplicate();
                        ui.close_menu();
                    }
                    ui.separator();
                    // later objects are drawn on top
                    if ui.add_enabled(i + 1 < self.scene.objects.len(), egui::Button::new("Move down (draw in front)")).clicked() {
                        swap = Some((i, i + 1));
                        ui.close_menu();
                    }
                    if ui.add_enabled(i > 0, egui::Button::new("Move up (draw behind)")).clicked() {
                        swap = Some((i, i - 1));
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Delete").clicked() {
                        self.selected = Some(i);
                        swap = Some((i, usize::MAX));
                        ui.close_menu();
                    }
                });
            }
        });
        match swap {
            Some((_, usize::MAX)) => self.delete(),
            Some((from, to)) => {
                self.scene.objects.swap(from, to);
                self.selected = Some(to);
            }
            None => {}
        }
    }

    fn bottom(&mut self, ui: &mut Ui) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.tab, Tab::Assets, "Assets");
            ui.selectable_value(&mut self.tab, Tab::Console, "Console");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| match self.tab {
                Tab::Assets => {
                    if ui.button("Import...").clicked() {
                        self.choose_import();
                    }
                }
                Tab::Console => {
                    if ui.button("Clear").clicked() {
                        self.log.clear();
                    }
                }
            });
        });
        ui.separator();
        match self.tab {
            Tab::Assets => self.asset_browser(ui),
            Tab::Console => {
                ScrollArea::vertical().auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
                    for (error, text) in &self.log {
                        ui.label(RichText::new(text).color(if *error { theme::ERROR } else { theme::DIM }));
                    }
                });
            }
        }
    }

    fn asset_browser(&mut self, ui: &mut Ui) {
        let files = self.project.files.clone();
        if files.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new("No files yet. Drop images and sounds into the window, or press Import").color(theme::DIM));
            });
            return;
        }
        let mut open = None;
        let editing = self.playing.is_none();
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for file in &files {
                    let sense = if file.kind == FileKind::Scene { Sense::click() } else { Sense::click_and_drag() };
                    let (rect, response) = ui.allocate_exact_size(egui::vec2(84.0, 92.0), sense);
                    if !ui.is_rect_visible(rect) {
                        continue;
                    }
                    let picture = egui::Rect::from_min_size(rect.min + egui::vec2(10.0, 6.0), egui::vec2(64.0, 60.0));
                    ui.painter().rect_filled(rect, 4.0, if response.hovered() { Color32::from_rgb(56, 58, 65) } else { theme::DARK });
                    if let Some((texture, _)) = self.thumbnails.get(&file.name) {
                        let size = texture.size_vec2();
                        let fit = size * (picture.width() / size.x).min(picture.height() / size.y);
                        let whole = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                        ui.painter().image(texture.id(), egui::Rect::from_center_size(picture.center(), fit), whole, Color32::WHITE);
                    } else {
                        let icon = match file.kind {
                            FileKind::Scene => "🎬",
                            FileKind::Sound => "🔊",
                            FileKind::Image => "✖",
                        };
                        ui.painter().text(picture.center(), Align2::CENTER_CENTER, icon, egui::FontId::proportional(28.0), theme::DIM);
                    }
                    let name = egui::WidgetText::from(RichText::new(&file.name).small());
                    let name = name.into_galley(ui, Some(egui::TextWrapMode::Truncate), rect.width() - 8.0, egui::TextStyle::Small);
                    let corner = egui::pos2(rect.center().x - name.size().x / 2.0, rect.max.y - 19.0);
                    ui.painter().galley(corner, name, ui.visuals().text_color());

                    let hint = match file.kind {
                        FileKind::Scene => "Double-click to open",
                        FileKind::Sound => "Click to listen, drag into the scene to use",
                        FileKind::Image => "Drag into the scene to use",
                    };
                    let response = response.on_hover_text(format!("{}\n{hint}", file.name));
                    if file.kind == FileKind::Scene {
                        if response.double_clicked() {
                            open = Some(file.name.clone());
                        }
                        continue;
                    }
                    if response.clicked() && file.kind == FileKind::Sound {
                        self.audio.stop(&file.name);
                        self.audio.play(&file.name, 1.0);
                    }
                    if editing {
                        response.dnd_set_drag_payload(file.name.clone());
                        if response.dragged() {
                            if let Some(mouse) = ui.input(|input| input.pointer.latest_pos()) {
                                let layer = egui::LayerId::new(egui::Order::Tooltip, response.id);
                                ui.ctx().layer_painter(layer).text(mouse + egui::vec2(14.0, 6.0), Align2::LEFT_TOP, &file.name, egui::FontId::proportional(13.0), Color32::WHITE);
                            }
                        }
                    }
                }
            });
        });
        if let Some(name) = open {
            self.request(Next::OpenScene(name));
        }
    }

    fn popups(&mut self, ctx: &egui::Context) {
        if let Some(next) = self.asking.clone() {
            egui::Modal::new(egui::Id::new("unsaved")).show(ctx, |ui| {
                ui.set_width(300.0);
                ui.heading("Save your changes?");
                ui.label("This scene has changes that aren't saved.");
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() {
                        self.asking = None;
                        self.save(Some(next.clone()));
                    }
                    if ui.button("Don't save").clicked() {
                        self.asking = None;
                        self.go(next.clone());
                    }
                    if ui.button("Cancel").clicked() {
                        self.asking = None;
                    }
                });
            });
        }

        if let Some((mut name, then)) = self.naming.take() {
            let mut keep = true;
            egui::Modal::new(egui::Id::new("naming")).show(ctx, |ui| {
                ui.set_width(300.0);
                ui.heading("Save scene");
                let edit = ui.text_edit_singleline(&mut name);
                let enter = edit.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
                let valid = valid_name(&name);
                let replaces = self.project.has_scene(&name) && self.scene_name.as_ref() != Some(&name);
                if !valid {
                    ui.label(RichText::new("Use letters, numbers, spaces, - and _").small().color(theme::DIM));
                } else if replaces {
                    ui.label(RichText::new("This replaces the scene that already has this name").small().color(theme::ERROR));
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let save = ui.add_enabled(valid, egui::Button::new(if replaces { "Replace" } else { "Save" })).clicked();
                    // Enter never replaces another scene: that takes a click
                    if save || (enter && valid && !replaces) {
                        self.save_as(&name, then.clone());
                        keep = false;
                    }
                    if ui.button("Cancel").clicked() || ui.input(|input| input.key_pressed(Key::Escape)) {
                        keep = false;
                    }
                });
            });
            if keep {
                self.naming = Some((name, then));
            }
        }
    }
}
