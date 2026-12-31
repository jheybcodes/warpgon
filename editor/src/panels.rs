// The menus, toolbar, hierarchy, console and pop-up windows.
use crate::app::{App, Next, Tab};
use crate::project::{FileKind, join, split, valid_name};
use crate::theme::{self, icon};
use crate::viewport::Tool;
use crate::warp;
use egui_macroquad::egui::{self, Align, Color32, DragValue, Frame, Key, KeyboardShortcut, Layout, Modifiers, RichText, ScrollArea, Ui};
use warpgon::scene::Object;

const CTRL: Modifiers = Modifiers::COMMAND;

// what an object looks like in the hierarchy, from its most telling component
fn object_icon(object: &Object) -> &'static str {
    if object.controls.is_some() || object.script.as_ref().is_some_and(|script| script.player) {
        icon::GAME_CONTROLLER
    } else if object.trigger.is_some() {
        icon::LIGHTNING
    } else if object.sprite.is_some() {
        icon::IMAGE
    } else if object.script.is_some() {
        icon::FILE_CODE
    } else if !object.sounds.is_empty() {
        icon::SPEAKER_HIGH
    } else {
        icon::CUBE
    }
}

impl App {
    pub fn panels(&mut self, ctx: &egui::Context) {
        let popup = self.asking.is_some() || self.naming.is_some() || self.new_script.is_some() || self.deleting.is_some() || self.naming_folder.is_some();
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
        egui::TopBottomPanel::bottom("files").resizable(true).default_height(215.0).height_range(80.0..=450.0).show(ctx, |ui| {
            self.bottom(ui);
        });
        egui::SidePanel::left("hierarchy").default_width(200.0).width_range(140.0..=400.0).show(ctx, |ui| {
            ui.add_enabled_ui(editing, |ui| self.hierarchy(ui));
        });
        egui::SidePanel::right("inspector").default_width(270.0).width_range(250.0..=450.0).show(ctx, |ui| {
            ui.add_space(4.0);
            warp::title(ui, icon::SLIDERS_HORIZONTAL, "Inspector");
            ui.separator();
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
            let (rect, _) = ui.allocate_exact_size(egui::vec2(22.0, 20.0), egui::Sense::hover());
            warp::logo(ui.painter(), rect.center(), 8.0);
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
                if item(ui, "Import files...", "", true) {
                    self.choose_import();
                }
                if item(ui, "Import a folder...", "", true) {
                    self.choose_import_folder();
                }
                if item(ui, "New script...", "", editing) {
                    self.new_script = Some(("script".into(), None));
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
            for (tool, name, key) in [
                (Tool::Hand, format!("{}  Hand", icon::HAND), "Q"),
                (Tool::Move, format!("{}  Move", icon::ARROWS_OUT_CARDINAL), "W"),
                (Tool::Scale, format!("{}  Scale", icon::BOUNDING_BOX), "R"),
            ] {
                ui.selectable_value(&mut self.tool, tool, name).on_hover_text(format!("Shortcut: {key}"));
            }
            ui.separator();
            ui.toggle_value(&mut self.snap, format!("{}  Snap", icon::MAGNET)).on_hover_text("Snap to the grid while dragging");
            ui.add(DragValue::new(&mut self.grid).range(1.0..=512.0).suffix(" px")).on_hover_text("Grid size");
        });

        // play controls, in the middle of the window
        let area = egui::Rect::from_center_size(ui.max_rect().center(), egui::vec2(140.0, 26.0));
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(area).layout(Layout::left_to_right(Align::Center)), |ui| {
            let size = egui::vec2(66.0, 24.0);
            match self.playing.as_ref().map(|playing| playing.paused) {
                None => {
                    ui.add_space(37.0);
                    if ui.add(egui::Button::new(RichText::new(format!("{}  Play", icon::PLAY)).color(Color32::WHITE)).min_size(size).fill(theme::ACCENT)).on_hover_text("Ctrl+P").clicked() {
                        self.play();
                    }
                }
                Some(paused) => {
                    if ui.add(egui::Button::new(format!("{}  Stop", icon::STOP)).min_size(size)).on_hover_text("Esc").clicked() {
                        self.stop();
                    }
                    let name = if paused { format!("{}  Resume", icon::PLAY) } else { format!("{}  Pause", icon::PAUSE) };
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
                ui.label(RichText::new("Playing. Press Esc to stop").small().color(theme::GLOW));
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
            warp::title(ui, icon::TREE_STRUCTURE, "Hierarchy");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.menu_button(format!("{}  Add", icon::PLUS), |ui| self.add_menu(ui));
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
                let text = format!("{}  {}", object_icon(object), object.name);
                let response = ui.scope(|ui| {
                    if !object.visible {
                        ui.visuals_mut().override_text_color = Some(theme::DIM);
                    }
                    theme::list_row(ui, self.selected == Some(i), &text)
                });
                let response = response.inner;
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
            ui.selectable_value(&mut self.tab, Tab::Assets, format!("{}  Content", icon::FOLDERS));
            ui.selectable_value(&mut self.tab, Tab::Console, format!("{}  Console", icon::TERMINAL_WINDOW));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| match self.tab {
                Tab::Assets => self.browser_tools(ui),
                Tab::Console => {
                    if ui.button("Clear").clicked() {
                        self.log.clear();
                    }
                }
            });
        });
        ui.separator();
        match self.tab {
            Tab::Assets => self.browser(ui),
            Tab::Console => {
                ScrollArea::vertical().auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
                    for (error, text) in &self.log {
                        let (picture, color) = if *error { (icon::WARNING_CIRCLE, theme::ERROR) } else { (icon::INFO, theme::DIM) };
                        ui.label(RichText::new(format!("{picture}  {text}")).color(color));
                    }
                });
            }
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

        if let Some(file) = self.deleting.clone() {
            egui::Modal::new(egui::Id::new("delete")).show(ctx, |ui| {
                ui.set_width(300.0);
                ui.heading(format!("Delete {}?", file.name));
                match self.users(&file) {
                    0 => {}
                    1 => _ = ui.label("1 object in this scene uses it."),
                    count => _ = ui.label(format!("{count} objects in this scene use it.")),
                }
                ui.label("This deletes the file for good. Undo can't bring it back.");
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button(RichText::new("Delete").color(theme::ERROR)).clicked() {
                        self.deleting = None;
                        self.delete_file(&file);
                    }
                    if ui.button("Cancel").clicked() || ui.input(|input| input.key_pressed(Key::Escape)) {
                        self.deleting = None;
                    }
                });
            });
        }

        if let Some((mut name, object)) = self.new_script.take() {
            let mut keep = true;
            egui::Modal::new(egui::Id::new("new script")).show(ctx, |ui| {
                ui.set_width(300.0);
                ui.heading("New script");
                let edit = ui.text_edit_singleline(&mut name);
                let enter = edit.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
                let taken = self.project.find(&format!("{name}.rhai"), FileKind::Script).is_some();
                let valid = valid_name(&name) && !taken;
                if taken {
                    ui.label(RichText::new("There is already a script with this name").small().color(theme::ERROR));
                } else if !valid {
                    ui.label(RichText::new("Use letters, numbers, spaces, - and _").small().color(theme::DIM));
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let create = ui.add_enabled(valid, egui::Button::new("Create")).clicked();
                    if create || (enter && valid) {
                        self.create_script(&name, object);
                        keep = false;
                    }
                    if ui.button("Cancel").clicked() || ui.input(|input| input.key_pressed(Key::Escape)) {
                        keep = false;
                    }
                });
            });
            if keep {
                self.new_script = Some((name, object));
            }
        }

        if let Some((mut name, old)) = self.naming_folder.take() {
            let mut keep = true;
            egui::Modal::new(egui::Id::new("folder")).show(ctx, |ui| {
                ui.set_width(300.0);
                ui.heading(if old.is_some() { "Rename folder" } else { "New folder" });
                let edit = ui.text_edit_singleline(&mut name);
                let enter = edit.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
                let new = join(old.as_ref().map_or(self.folder.as_str(), |old| split(old).0), &name).to_lowercase();
                // changing only capital letters is fine
                let same = old.as_ref().is_some_and(|old| old.to_lowercase() == new);
                let taken = !same && self.project.folders.iter().any(|folder| folder.to_lowercase() == new);
                let valid = valid_name(&name) && !taken;
                if taken {
                    ui.label(RichText::new("There is already a folder with this name").small().color(theme::ERROR));
                } else if !valid {
                    ui.label(RichText::new("Use letters, numbers, spaces, - and _").small().color(theme::DIM));
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let done = ui.add_enabled(valid, egui::Button::new(if old.is_some() { "Rename" } else { "Create" })).clicked();
                    if done || (enter && valid) {
                        self.name_folder(&name, old.clone());
                        keep = false;
                    }
                    if ui.button("Cancel").clicked() || ui.input(|input| input.key_pressed(Key::Escape)) {
                        keep = false;
                    }
                });
            });
            if keep {
                self.naming_folder = Some((name, old));
            }
        }

        if let Some((mut name, then)) = self.naming.take() {
            let mut keep = true;
            egui::Modal::new(egui::Id::new("naming")).show(ctx, |ui| {
                ui.set_width(300.0);
                ui.heading("Save scene");
                let edit = ui.text_edit_singleline(&mut name);
                let enter = edit.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
                let valid = valid_name(&name);
                let replaces = self.project.find(&name, FileKind::Scene).is_some() && self.scene_name.as_ref() != Some(&name);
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
