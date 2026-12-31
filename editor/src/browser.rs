// The content browser: the project's folders and the files in them.
use crate::app::{App, Next};
use crate::project::{File, FileKind, join, split};
use crate::theme::{self, icon};
use crate::warp;
use egui_macroquad::egui::{self, Align, Align2, Color32, FontId, Rect, Response, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

const CARD: egui::Vec2 = vec2(92.0, 118.0);

// how each kind of file looks: its name, its icon and its color
fn look(kind: FileKind) -> (&'static str, &'static str, Color32) {
    match kind {
        FileKind::Scene => ("Scene", icon::FILM_SLATE, Color32::from_rgb(232, 150, 60)),
        FileKind::Image => ("Image", icon::IMAGE, Color32::from_rgb(200, 75, 80)),
        FileKind::Sound => ("Sound", icon::SPEAKER_HIGH, Color32::from_rgb(80, 150, 225)),
        FileKind::Script => ("Script", icon::FILE_CODE, Color32::from_rgb(95, 185, 120)),
    }
}

// text for a card, cut off with ... if it's too long
fn short(ui: &Ui, text: &str, size: f32) -> std::sync::Arc<egui::Galley> {
    let text = egui::WidgetText::from(RichText::new(text).size(size));
    text.into_galley(ui, Some(egui::TextWrapMode::Truncate), CARD.x - 12.0, egui::TextStyle::Body)
}

impl App {
    pub fn browser(&mut self, ui: &mut Ui) {
        egui::SidePanel::left("folders").default_width(150.0).width_range(110.0..=300.0).show_inside(ui, |ui| self.folders(ui));
        egui::CentralPanel::default().show_inside(ui, |ui| {
            self.path(ui);
            ui.add_space(4.0);
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.cards(ui));
        });
    }

    fn count(&self, folder: &str) -> usize {
        let files = self.project.files.iter().filter(|file| file.folder == folder).count();
        files + self.project.folders.iter().filter(|inside| split(inside).0 == folder).count()
    }

    // selects a file or a folder, or neither
    fn choose_card(&mut self, file: Option<&File>, folder: Option<&str>) {
        self.chosen_file = file.cloned();
        self.chosen_folder = folder.map(String::from);
    }

    fn go_to(&mut self, folder: &str) {
        self.folder = folder.to_string();
        self.choose_card(None, None);
        self.search.clear();
    }

    // the list of all folders on the left
    fn folders(&mut self, ui: &mut Ui) {
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let row = theme::list_row(ui, self.folder.is_empty(), &format!("{}  Content", icon::FOLDERS));
            self.use_folder(ui, "", &row, row.clicked());
            for folder in self.project.folders.clone() {
                let open = self.folder == folder;
                let picture = if open { icon::FOLDER_OPEN } else { icon::FOLDER };
                let depth = folder.matches('/').count() + 1;
                let row = theme::list_row(ui, open, &format!("{}{picture}  {}", "    ".repeat(depth), split(&folder).1));
                self.use_folder(ui, &folder, &row, row.clicked());
            }
        });
    }

    // opening a folder, dropping a file into it, and its right-click menu
    fn use_folder(&mut self, ui: &mut Ui, folder: &str, response: &Response, open: bool) {
        if open {
            self.go_to(folder);
        }
        let editing = self.playing.is_none();
        if editing && response.dnd_hover_payload::<File>().is_some() {
            ui.painter().rect_stroke(response.rect, 3.0, Stroke::new(1.5_f32, theme::ACCENT), StrokeKind::Inside);
        }
        if let Some(file) = response.dnd_release_payload::<File>() {
            self.move_file(&file, folder);
        }
        if folder.is_empty() {
            return;
        }
        response.context_menu(|ui| {
            ui.set_min_width(120.0);
            if ui.add_enabled(editing, egui::Button::new(format!("{}  Rename...", icon::PENCIL_SIMPLE))).clicked() {
                self.naming_folder = Some((split(folder).1.to_string(), Some(folder.to_string())));
                ui.close_menu();
            }
            // only empty ones, so a click can never lose a folder full of work
            let empty = self.count(folder) == 0;
            let delete = ui.add_enabled(editing && empty, egui::Button::new(format!("{}  Delete", icon::TRASH)));
            if delete.on_disabled_hover_text(if editing { "Empty this folder first" } else { "Stop the game first" }).clicked() {
                self.delete_folder(folder);
                ui.close_menu();
            }
        });
    }

    // where we are, like "Content > Images > Enemies"
    fn path(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if ui.add(egui::Button::new(format!("{}  Content", icon::FOLDER_OPEN)).frame(false)).clicked() {
                self.go_to("");
            }
            let mut place = String::new();
            for name in self.folder.clone().split('/').filter(|name| !name.is_empty()) {
                place = join(&place, name);
                ui.label(RichText::new(icon::CARET_RIGHT).small().color(theme::DIM));
                if ui.add(egui::Button::new(name).frame(false)).clicked() {
                    self.go_to(&place);
                }
            }
        });
    }

    fn cards(&mut self, ui: &mut Ui) {
        // the space around the cards, for its right-click menu
        let space = ui.interact(ui.clip_rect(), ui.id().with("space"), Sense::click());
        space.context_menu(|ui| self.add_buttons(ui));
        if space.clicked() {
            self.choose_card(None, None);
        }

        // searching also looks inside the folders in this one
        let search = self.search.trim().to_lowercase();
        let inside = |folder: &str| self.folder.is_empty() || folder == self.folder || folder.starts_with(&format!("{}/", self.folder));
        let shown = |file: &&File| match search.is_empty() {
            true => file.folder == self.folder,
            false => inside(&file.folder) && file.name.to_lowercase().contains(&search),
        };
        let files: Vec<File> = self.project.files.iter().filter(shown).cloned().collect();
        let mut folders = self.project.folders.clone();
        folders.retain(|folder| search.is_empty() && split(folder).0 == self.folder);

        if files.is_empty() && folders.is_empty() {
            let text = if search.is_empty() { "Nothing here yet. Drop files or folders into the window, or right-click" } else { "Nothing found" };
            ui.add_space(50.0);
            ui.vertical_centered(|ui| ui.label(RichText::new(text).color(theme::DIM)));
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for folder in &folders {
                let card = self.folder_card(ui, folder);
                if card.clicked() || card.secondary_clicked() {
                    self.choose_card(None, Some(folder));
                }
                self.use_folder(ui, folder, &card, card.double_clicked());
            }
            for file in &files {
                let card = self.file_card(ui, file);
                self.use_card(ui, file, card);
            }
        });
    }

    fn folder_card(&self, ui: &mut Ui, folder: &str) -> Response {
        let (rect, response) = ui.allocate_exact_size(CARD, Sense::click());
        if self.chosen_folder.as_deref() == Some(folder) {
            warp::cut_box(ui.painter(), rect, 10.0, theme::SELECTED, Stroke::new(1.0_f32, theme::GLOW));
        } else if response.hovered() {
            warp::cut_box(ui.painter(), rect, 10.0, theme::HEADER, Stroke::NONE);
        }
        let place = |y: f32| rect.center_top() + vec2(0.0, y);
        warp::text(ui.painter(), place(42.0), Align2::CENTER_CENTER, icon::FOLDER, 66.0, theme::FOLDER, warp::strength(ui, &response));
        let name = short(ui, split(folder).1, 13.0);
        ui.painter().galley(place(80.0) - vec2(name.size().x / 2.0, 0.0), name, theme::TEXT);
        let count = match self.count(folder) {
            0 => "Empty".to_string(),
            1 => "1 item".to_string(),
            count => format!("{count} items"),
        };
        ui.painter().text(place(105.0), Align2::CENTER_CENTER, count, FontId::proportional(10.0), theme::DIM);
        response.on_hover_text(format!("{}\nDouble-click to open", split(folder).1))
    }

    // a picture, a line in the color of its kind, and its name
    fn file_card(&self, ui: &mut Ui, file: &File) -> Response {
        let (rect, response) = ui.allocate_exact_size(CARD, Sense::click_and_drag());
        if !ui.is_rect_visible(rect) {
            return response;
        }
        let (kind, picture, color) = look(file.kind);
        let chosen = self.chosen_file.as_ref() == Some(file);
        let fill = if chosen {
            theme::SELECTED
        } else if response.hovered() {
            theme::HOVER
        } else {
            theme::HEADER
        };
        let top = Rect::from_min_size(rect.min, vec2(rect.width(), 78.0));
        let strength = warp::strength(ui, &response);
        let painter = ui.painter();
        let border = Stroke::new(1.0_f32, if chosen { theme::GLOW } else { Color32::TRANSPARENT });
        warp::cut_box(painter, rect, 10.0, fill, border);
        warp::cut_box(&painter.with_clip_rect(top.intersect(ui.clip_rect())), rect.shrink(1.0), 10.0, theme::DARK, Stroke::NONE);
        painter.rect_filled(Rect::from_min_size(top.left_bottom(), vec2(rect.width(), 2.0)), 0.0, color);

        if let Some((texture, _)) = self.thumbnails.get(&file.name) {
            let space = top.shrink(8.0);
            let size = texture.size_vec2();
            let size = size * (space.width() / size.x).min(space.height() / size.y);
            let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            let image = Rect::from_center_size(space.center(), size);
            // pictures stay clean until the mouse is on them, so you can see what they look like
            if strength < 0.05 {
                painter.image(texture.id(), image, whole, Color32::WHITE);
            } else {
                warp::glitch(painter, image, strength, |painter, offset, copy| {
                    painter.image(texture.id(), image.translate(offset), whole, copy.unwrap_or(Color32::WHITE));
                });
            }
        } else {
            warp::text(painter, top.center(), Align2::CENTER_CENTER, picture, 38.0, color, strength);
        }

        let name = file.name.strip_suffix(".rhai").unwrap_or(&file.name);
        let name = short(ui, name, 12.0);
        ui.painter().galley(top.left_bottom() + vec2(6.0, 5.0), name, theme::TEXT);
        ui.painter().text(rect.left_bottom() + vec2(6.0, -4.0), Align2::LEFT_BOTTOM, kind, FontId::proportional(10.0), theme::DIM);
        response
    }

    // clicking, dragging and the right-click menu
    fn use_card(&mut self, ui: &mut Ui, file: &File, card: Response) {
        let editing = self.playing.is_none();
        let hint = match file.kind {
            FileKind::Scene => "Double-click to open",
            FileKind::Sound => "Click to listen, drag into the scene to use",
            FileKind::Script => "Double-click to edit, drag onto an object to use",
            FileKind::Image => "Drag into the scene to use",
        };
        let card = card.on_hover_text(format!("{}\n{hint}", file.name));
        if card.clicked() || card.secondary_clicked() {
            self.choose_card(Some(file), None);
        }
        if card.clicked() && file.kind == FileKind::Sound {
            self.audio.stop(&file.name);
            self.audio.play(&file.name, 1.0);
        }
        if card.double_clicked() {
            self.open_file(file);
        }

        card.context_menu(|ui| {
            ui.set_min_width(120.0);
            let name = if file.kind == FileKind::Script { "Edit" } else { "Open" };
            if matches!(file.kind, FileKind::Script | FileKind::Scene) && ui.button(format!("{}  {name}", icon::PENCIL_SIMPLE)).clicked() {
                self.open_file(file);
                ui.close_menu();
            }
            // the open scene would only come back the next time it's saved
            let in_use = file.kind == FileKind::Scene && self.scene_name.as_ref() == Some(&file.name);
            let delete = ui.add_enabled(editing && !in_use, egui::Button::new(format!("{}  Delete...", icon::TRASH)));
            if delete.on_disabled_hover_text(if editing { "This scene is open" } else { "Stop the game first" }).clicked() {
                self.deleting = Some(file.clone());
                ui.close_menu();
            }
        });

        if editing {
            card.dnd_set_drag_payload(file.clone());
            if let Some(mouse) = ui.input(|input| input.pointer.latest_pos()).filter(|_| card.dragged()) {
                let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, card.id));
                painter.text(mouse + vec2(14.0, 6.0), Align2::LEFT_TOP, &file.name, FontId::proportional(13.0), Color32::WHITE);
            }
        }
    }

    fn open_file(&mut self, file: &File) {
        match file.kind {
            FileKind::Scene => self.request(Next::OpenScene(file.name.clone())),
            FileKind::Script => self.open_script(&file.name),
            _ => {}
        }
    }

    // for the right-click menu
    fn add_buttons(&mut self, ui: &mut Ui) {
        ui.set_min_width(150.0);
        let editing = self.playing.is_none();
        if ui.add_enabled(editing, egui::Button::new(format!("{}  New folder...", icon::FOLDER_PLUS))).clicked() {
            self.naming_folder = Some(("New folder".into(), None));
            ui.close_menu();
        }
        if ui.add_enabled(editing, egui::Button::new(format!("{}  New script...", icon::FILE_CODE))).clicked() {
            self.new_script = Some(("script".into(), None));
            ui.close_menu();
        }
        ui.separator();
        if ui.button(format!("{}  Import files...", icon::DOWNLOAD_SIMPLE)).clicked() {
            self.choose_import();
            ui.close_menu();
        }
        if ui.button(format!("{}  Import a folder...", icon::FOLDERS)).clicked() {
            self.choose_import_folder();
            ui.close_menu();
        }
    }

    // the search box and button beside the tabs, from right to left
    pub fn browser_tools(&mut self, ui: &mut Ui) {
        ui.menu_button(format!("{}  Add", icon::PLUS), |ui| self.add_buttons(ui));
        let hint = format!("{}  Search", icon::MAGNIFYING_GLASS);
        ui.add(egui::TextEdit::singleline(&mut self.search).hint_text(hint).desired_width(170.0).vertical_align(Align::Center));
    }
}
