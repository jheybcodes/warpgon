// The editor's state and everything it can do. The windows are drawn in the other files.
use crate::drops;
use crate::project::{self, File, FileKind, Project, file_name, kind_of};
use crate::theme;
use crate::viewport::{Drag, Tool};
use egui_macroquad::egui;
use macroquad::prelude::*;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{Receiver, Sender, channel};
use warpgon::assets::Assets;
use warpgon::audio::Audio;
use warpgon::camera::Camera;
use warpgon::engine::Game;
use warpgon::runtime::{Buttons, Event, Runtime};
use warpgon::scene::{Body, Object, Scene, Script, SoundEffect, Sprite, Trigger, Value};
use warpgon::scripting::{self, Sources};

// answers from the system's file windows
pub enum Picked {
    Import(Vec<PathBuf>),
    Project(PathBuf),
}

// things that would lose unsaved work, so we ask first
#[derive(Clone, PartialEq, Debug)]
pub enum Next {
    NewScene,
    OpenScene(String),
    OpenProject(PathBuf),
    Quit,
}

#[derive(PartialEq)]
pub enum Tab {
    Assets,
    Console,
}

// a script file as it was when we last looked
pub struct ScriptFile {
    source: String,
    pub settings: Result<Vec<(String, Value)>, String>,
}

pub struct Playing {
    pub runtime: Runtime,
    pub paused: bool,
}

pub struct App {
    pub project: Project,
    pub scene: Scene,
    pub scene_name: Option<String>, // None until it's saved
    pub selected: Option<usize>,
    pub playing: Option<Playing>,
    played: Scene, // the scene being played, for restarting
    pub assets: Assets,
    pub audio: Audio,
    pub thumbnails: HashMap<String, (egui::TextureHandle, [usize; 2])>,
    pub scripts: HashMap<String, ScriptFile>,
    loaded_files: HashSet<(FileKind, String)>,
    checked: f64, // when we last looked at the files
    problems: Vec<String>,
    pub log: Vec<(bool, String)>, // true for errors
    pub tab: Tab,
    pub folder: String, // the one that's open in the content browser
    pub search: String,
    pub chosen_file: Option<File>,
    pub chosen_folder: Option<String>,

    pub tool: Tool,
    pub snap: bool,
    pub grid: f32,
    pub show_grid: bool,
    pub camera: Camera,
    pub area: egui::Rect, // where the viewport is in the window
    pub drag: Option<Drag>,
    pub view_ready: bool,
    pub framed: Option<[f32; 3]>, // the camera right after showing the game view

    pub asking: Option<Next>,
    pub naming: Option<(String, Option<Next>)>, // the "save as" window
    pub renaming: Option<(usize, String)>,
    pub deleting: Option<File>, // the file we're asking about
    pub naming_folder: Option<(String, Option<String>)>, // its name, and the folder to rename if it isn't new
    pub new_script: Option<(String, Option<usize>)>, // its name, and the object to put it on

    saved: Scene,
    committed: Scene, // the last scene that undo knows about
    undo: Vec<Scene>,
    redo: Vec<Scene>,
    pub picked: (Sender<Picked>, Receiver<Picked>),
    waiting_for_window: bool,
    loaded: bool,
}

impl App {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            project: Project::open(folder),
            scene: Scene::default(),
            scene_name: None,
            selected: None,
            playing: None,
            played: Scene::default(),
            assets: Assets::new(),
            audio: Audio::new(),
            thumbnails: HashMap::new(),
            scripts: HashMap::new(),
            loaded_files: HashSet::new(),
            checked: 0.0,
            problems: Vec::new(),
            log: Vec::new(),
            tab: Tab::Assets,
            folder: String::new(),
            search: String::new(),
            chosen_file: None,
            chosen_folder: None,
            tool: Tool::Move,
            snap: true,
            grid: 16.0,
            show_grid: true,
            camera: Camera::new(0.0, 0.0),
            area: egui::Rect::NOTHING,
            drag: None,
            view_ready: false,
            framed: None,
            asking: None,
            naming: None,
            renaming: None,
            deleting: None,
            naming_folder: None,
            new_script: None,
            saved: Scene::default(),
            committed: Scene::default(),
            undo: Vec::new(),
            redo: Vec::new(),
            picked: channel(),
            waiting_for_window: false,
            loaded: false,
        }
    }

    pub fn info(&mut self, text: impl Into<String>) {
        self.write(false, text.into());
    }

    pub fn error(&mut self, text: impl Into<String>) {
        self.write(true, text.into());
        self.tab = Tab::Console;
    }

    // scripts can print on every frame, so the oldest lines are dropped
    fn write(&mut self, error: bool, text: String) {
        self.log.push((error, text));
        if self.log.len() > 500 {
            self.log.remove(0);
        }
    }

    // ---- projects and files ----

    fn load_project(&mut self, ctx: &egui::Context) {
        self.assets = Assets::new();
        self.audio = Audio::new();
        self.thumbnails.clear();
        self.scripts.clear();
        self.loaded_files.clear();
        self.problems.clear();
        self.folder.clear();
        self.chosen_file = None;
        self.chosen_folder = None;
        self.check_files(ctx);
        let scenes = self.project.names(FileKind::Scene);
        let first = scenes.iter().find(|name| *name == "main").or(scenes.first()).cloned();
        match first {
            Some(name) => self.open_scene(&name),
            None => self.new_scene(),
        }
        self.info(format!("Opened project \"{}\"", self.project.name()));
    }

    // notices files that appeared or disappeared, in the editor or in Explorer
    pub fn check_files(&mut self, ctx: &egui::Context) {
        self.checked = get_time();
        self.check_scripts();
        let files = self.project.files.clone();
        let here: HashSet<_> = files.iter().map(|file| (file.kind, file.name.clone())).collect();
        for (kind, name) in self.loaded_files.difference(&here) {
            match kind {
                FileKind::Image => {
                    self.assets.remove(name);
                    self.thumbnails.remove(name);
                }
                FileKind::Sound => self.audio.remove(name),
                _ => {}
            }
        }
        self.loaded_files.retain(|file| here.contains(file));
        for file in &files {
            let key = (file.kind, file.name.clone());
            if matches!(file.kind, FileKind::Image | FileKind::Sound) && !self.loaded_files.contains(&key) {
                // a file that's still being copied can be read next time
                let Ok(bytes) = self.project.read(file) else { continue };
                self.loaded_files.insert(key);
                self.load_asset(ctx, &file.name, file.kind, &bytes);
            }
        }

        if !self.project.folders.contains(&self.folder) {
            self.folder.clear();
        }
        let problems = self.project.problems.clone();
        for problem in problems.iter().filter(|problem| !self.problems.contains(problem)).cloned().collect::<Vec<_>>() {
            self.error(problem);
        }
        self.problems = problems;
    }

    fn load_asset(&mut self, ctx: &egui::Context, name: &str, kind: FileKind, bytes: &[u8]) {
        let result = if kind == FileKind::Sound {
            self.audio.add(name, bytes)
        } else {
            self.assets.add_texture(name, bytes).map(|image| {
                let size = [image.width as usize, image.height as usize];
                let pixels = egui::ColorImage::from_rgba_unmultiplied(size, &image.bytes);
                // small images are probably pixel art
                let look = if size[0].max(size[1]) <= 64 { egui::TextureOptions::NEAREST } else { egui::TextureOptions::LINEAR };
                let texture = ctx.load_texture(name, pixels, look);
                self.thumbnails.insert(name.to_string(), (texture, size));
                self.assets.set_smooth(self.scene.smooth);
            })
        };
        if let Err(error) = result {
            self.error(format!("Can't load {name}: {error}"));
        }
    }

    // copies files and whole folders into the folder that's open
    pub fn import(&mut self, ctx: &egui::Context, paths: Vec<PathBuf>) {
        let into = self.folder.clone();
        for path in paths {
            if path.is_dir() {
                self.import_folder(&path, &into);
            } else if let Some(kind) = kind_of(&path) {
                self.import_file(&path, kind, &into);
            } else {
                self.error(format!("Can't import {}: use PNG, JPG or BMP images, WAV or OGG sounds, and RHAI scripts", file_name(&path)));
            }
        }
        self.search.clear();
        self.check_files(ctx);
    }

    fn import_file(&mut self, path: &Path, kind: FileKind, into: &str) {
        let shown = file_name(path);
        match readable(path, kind).and_then(|_| self.project.import(path, kind, into)) {
            Ok(Some(name)) => self.info(format!("Imported {name}")),
            Ok(None) => self.info(format!("{shown} is already in the project")),
            Err(error) => self.error(format!("Can't import {shown}: {error}")),
        }
    }

    // files that a game can't use are left out
    fn import_folder(&mut self, path: &Path, into: &str) {
        let shown = file_name(path);
        // copying a folder into itself would never end
        let full = |path: &Path| path.canonicalize().unwrap_or(path.to_path_buf());
        let (from, root) = (full(path), full(&self.project.root));
        if from.starts_with(&root) || root.starts_with(&from) {
            self.error(format!("Can't import {shown}: it's already part of this project"));
            return;
        }
        let folder = project::join(into, &shown);
        if let Err(error) = self.project.make_folder(&folder) {
            self.error(format!("Can't import {shown}: {error}"));
            return;
        }
        let (folders, files) = project::list(path);
        for file in files {
            if let Some(kind) = kind_of(&file) {
                self.import_file(&file, kind, &folder);
            }
        }
        for inside in folders {
            self.import_folder(&inside, &folder);
        }
    }

    // makes a folder inside the open one, or gives an old one a new name
    pub fn name_folder(&mut self, name: &str, old: Option<String>) {
        let result = match &old {
            Some(old) => {
                let new = project::join(project::split(old).0, name);
                let result = self.project.rename_folder(old, &new);
                // stay in the same place if we're inside it
                let rest = self.folder.strip_prefix(old.as_str()).filter(|rest| rest.is_empty() || rest.starts_with('/'));
                if let (Ok(()), Some(rest)) = (&result, rest) {
                    self.folder = format!("{new}{rest}");
                }
                if result.is_ok() && self.chosen_folder.as_ref() == Some(old) {
                    self.chosen_folder = Some(new);
                }
                result
            }
            None => self.project.make_folder(&project::join(&self.folder, name)),
        };
        if let Err(error) = result {
            self.error(format!("Can't use the name {name}: {error}"));
        }
    }

    pub fn delete_folder(&mut self, folder: &str) {
        match self.project.delete_folder(folder) {
            Ok(()) => self.info(format!("Deleted the folder {folder}")),
            Err(error) => self.error(format!("Can't delete the folder {folder}: {error}")),
        }
        if !self.project.folders.contains(&self.folder) {
            self.folder.clear();
        }
    }

    pub fn move_file(&mut self, file: &File, folder: &str) {
        if file.folder == folder {
            return;
        }
        if let Err(error) = self.project.move_file(file, folder) {
            self.error(format!("Can't move {}: {error}", file.name));
        }
    }

    pub fn delete_file(&mut self, file: &File) {
        match self.project.delete(file) {
            Ok(()) => self.info(format!("Deleted {}", file.name)),
            Err(error) => self.error(format!("Can't delete {}: {error}", file.name)),
        }
        self.checked = f64::NEG_INFINITY; // check the files on the next frame
    }

    // the objects in this scene that use a file
    pub fn users(&self, file: &File) -> usize {
        let name = &file.name;
        let uses = |object: &&Object| match file.kind {
            FileKind::Image => object.sprite.as_ref().is_some_and(|sprite| sprite.image == *name),
            FileKind::Sound => object.sounds.iter().any(|sound| sound.file == *name),
            FileKind::Script => object.script.as_ref().is_some_and(|script| script.file == *name),
            FileKind::Scene => object.trigger == Some(Trigger::OpenScene(name.clone())),
        };
        self.scene.objects.iter().filter(uses).count()
    }

    // the file windows run on their own thread, so the editor keeps drawing meanwhile
    pub fn choose(&mut self, pick: fn() -> Option<Picked>) {
        if self.waiting_for_window {
            return;
        }
        self.waiting_for_window = true;
        let answer = self.picked.0.clone();
        std::thread::spawn(move || {
            // an empty list means it was cancelled
            let _ = answer.send(pick().unwrap_or(Picked::Import(Vec::new())));
        });
    }

    pub fn choose_import(&mut self) {
        self.choose(|| {
            rfd::FileDialog::new()
                .set_title("Import files")
                .add_filter("Images, sounds and scripts", &["png", "jpg", "jpeg", "bmp", "wav", "ogg", "rhai"])
                .pick_files()
                .map(Picked::Import)
        });
    }

    pub fn choose_import_folder(&mut self) {
        self.choose(|| rfd::FileDialog::new().set_title("Import a folder").pick_folder().map(|folder| Picked::Import(vec![folder])));
    }

    pub fn choose_project(&mut self) {
        self.choose(|| rfd::FileDialog::new().set_title("Open a project folder").pick_folder().map(Picked::Project));
    }

    // ---- scripts ----

    // reads the scripts again, and shows mistakes in the ones that changed
    pub fn check_scripts(&mut self) {
        self.project.refresh();
        let names = self.project.names(FileKind::Script);
        self.scripts.retain(|name, _| names.contains(name));
        for name in names {
            // a file that's being saved right now can be read next time
            let Some(file) = self.project.find(&name, FileKind::Script) else { continue };
            let Ok(source) = std::fs::read_to_string(self.project.path(file)) else { continue };
            if self.scripts.get(&name).is_some_and(|script| script.source == source) {
                continue;
            }
            let settings = scripting::settings(&name, &source);
            if let Err(error) = &settings {
                self.error(error.clone());
            }
            self.scripts.insert(name, ScriptFile { source, settings });
        }
    }

    pub fn create_script(&mut self, name: &str, object: Option<usize>) {
        let file = format!("{name}.rhai");
        match self.project.create_script(&file, &self.folder, include_str!("template.rhai")) {
            Ok(()) => {
                self.check_scripts();
                self.info(format!("Created {file}"));
                self.search.clear();
                if let Some(object) = object.and_then(|i| self.scene.objects.get_mut(i)) {
                    object.script.get_or_insert_default().file = file.clone();
                }
                self.open_script(&file);
            }
            Err(error) => self.error(format!("Can't create {file}: {error}")),
        }
    }

    // in VS Code if it's there, otherwise in the system's text editor
    pub fn open_script(&mut self, name: &str) {
        let Some(file) = self.project.find(name, FileKind::Script) else { return };
        let path = self.project.path(file);
        let path = std::path::absolute(&path).unwrap_or(path);
        let editors: &[&str] = if cfg!(windows) { &["code.cmd", "notepad.exe"] } else { &["code", "xdg-open", "open"] };
        if !editors.iter().any(|editor| Command::new(editor).arg(&path).spawn().is_ok()) {
            self.error(format!("Can't open a text editor. The script is at {}", path.display()));
        }
    }

    // ---- scenes ----

    pub fn dirty(&self) -> bool {
        self.scene != self.saved
    }

    fn show_scene(&mut self, scene: Scene, name: Option<String>) {
        self.assets.set_smooth(scene.smooth);
        self.saved = scene.clone();
        self.committed = scene.clone();
        self.scene = scene;
        self.scene_name = name;
        self.selected = None;
        self.renaming = None;
        self.drag = None;
        self.undo.clear();
        self.redo.clear();
        self.view_ready = false;
    }

    fn new_scene(&mut self) {
        self.show_scene(Scene::default(), None);
    }

    fn open_scene(&mut self, name: &str) {
        match self.project.read_scene(name).and_then(|text| Scene::from_json(&text)) {
            Ok(scene) => self.show_scene(scene, Some(name.to_string())),
            Err(error) => self.error(format!("Can't open scene {name}: {error}")),
        }
    }

    pub fn save(&mut self, then: Option<Next>) {
        match self.scene_name.clone() {
            Some(name) => {
                self.save_as(&name, then);
            }
            None => self.naming = Some(("main".to_string(), then)),
        }
    }

    pub fn save_as(&mut self, name: &str, then: Option<Next>) {
        let result = self.scene.to_json().and_then(|text| self.project.write_scene(name, &self.folder, &text));
        match result {
            Ok(()) => {
                self.saved = self.scene.clone();
                self.scene_name = Some(name.to_string());
                self.info(format!("Saved scene {name}"));
                if let Some(next) = then {
                    self.go(next);
                }
            }
            Err(error) => self.error(format!("Can't save: {error}")),
        }
    }

    // does it now, or asks first if there are unsaved changes
    pub fn request(&mut self, next: Next) {
        self.stop();
        if self.dirty() {
            self.asking = Some(next);
        } else {
            self.go(next);
        }
    }

    pub fn go(&mut self, next: Next) {
        match next {
            Next::NewScene => self.new_scene(),
            Next::OpenScene(name) => self.open_scene(&name),
            Next::OpenProject(folder) => {
                self.project = Project::open(folder);
                self.loaded = false; // loads on the next frame
            }
            Next::Quit => std::process::exit(0),
        }
    }

    // ---- editing ----

    pub fn undo(&mut self) {
        if let Some(scene) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.scene, scene));
            self.after_undo();
        }
    }

    pub fn redo(&mut self) {
        if let Some(scene) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.scene, scene));
            self.after_undo();
        }
    }

    pub fn can_undo(&self) -> (bool, bool) {
        (!self.undo.is_empty(), !self.redo.is_empty())
    }

    fn after_undo(&mut self) {
        self.committed = self.scene.clone();
        self.selected = self.selected.filter(|i| *i < self.scene.objects.len());
        self.renaming = None;
        self.drag = None;
        self.assets.set_smooth(self.scene.smooth);
    }

    // turns whatever changed into one undo step, once the mouse and keyboard are done with it
    fn commit(&mut self, ctx: &egui::Context) {
        let busy = ctx.input(|input| input.pointer.any_down()) || ctx.wants_keyboard_input();
        if !busy && self.scene != self.committed {
            self.undo.push(std::mem::replace(&mut self.committed, self.scene.clone()));
            self.redo.clear();
            if self.undo.len() > 200 {
                self.undo.remove(0);
            }
        }
    }

    pub fn add(&mut self, mut object: Object) {
        object.name = self.free_name(&object.name);
        self.scene.objects.push(object);
        self.selected = Some(self.scene.objects.len() - 1);
    }

    fn free_name(&self, wanted: &str) -> String {
        let taken = |name: &str| self.scene.objects.iter().any(|object| object.name == name);
        if !taken(wanted) {
            return wanted.to_string();
        }
        let base = wanted.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end();
        (2..).map(|n| format!("{base} {n}")).find(|name| !taken(name)).unwrap_or_default()
    }

    // makes an object out of an imported file
    pub fn add_asset(&mut self, name: &str, x: f32, y: f32) {
        let title = name.rsplit_once('.').map_or(name, |(title, _)| title).to_string();
        let mut object = Object { name: title, x, y, ..Default::default() };
        if let Some((_, [width, height])) = self.thumbnails.get(name) {
            object.width = *width as f32;
            object.height = *height as f32;
            object.sprite = Some(Sprite { image: name.to_string(), ..Default::default() });
        } else if self.scripts.contains_key(name) {
            object.script = Some(Script { file: name.to_string(), ..Default::default() });
        } else {
            object.sounds.push(SoundEffect { file: name.to_string(), ..Default::default() });
        }
        self.add(object);
    }

    pub fn add_block(&mut self) {
        self.add(Object {
            name: "Block".into(),
            x: self.camera.x.round(),
            y: self.camera.y.round(),
            width: 256.0,
            height: 32.0,
            color: Some([120, 126, 138, 255]),
            body: Some(Body::default()),
            ..Default::default()
        });
    }

    pub fn add_empty(&mut self) {
        self.add(Object { x: self.camera.x.round(), y: self.camera.y.round(), ..Default::default() });
    }

    pub fn duplicate(&mut self) {
        if let Some(i) = self.selected {
            let mut copy = self.scene.objects[i].clone();
            copy.x += self.grid;
            copy.y += self.grid;
            self.add(copy);
        }
    }

    pub fn delete(&mut self) {
        if let Some(i) = self.selected.take() {
            self.scene.objects.remove(i);
            self.renaming = None;
        }
    }

    // ---- playing ----

    pub fn play(&mut self) {
        self.drag = None;
        self.renaming = None;
        self.check_scripts();
        self.start(self.scene.clone());
    }

    fn start(&mut self, scene: Scene) {
        self.audio.stop_all();
        self.assets.set_smooth(scene.smooth);
        let sources: Sources = self.scripts.iter().map(|(name, script)| (name.clone(), script.source.clone())).collect();
        let (runtime, events) = Runtime::start(&scene, &sources);
        self.playing = Some(Playing { runtime, paused: false });
        self.played = scene;
        self.handle(events);
    }

    pub fn stop(&mut self) {
        if self.playing.take().is_some() {
            self.audio.stop_all();
            self.assets.set_smooth(self.scene.smooth);
        }
    }

    pub fn step(&mut self, dt: f32, buttons: &Buttons) {
        let Some(playing) = &mut self.playing else { return };
        if !playing.paused {
            let events = playing.runtime.update(dt, buttons);
            self.handle(events);
        }
    }

    fn handle(&mut self, events: Vec<Event>) {
        for event in events {
            match event {
                Event::Print(text) => self.info(text),
                Event::Error(text) => self.error(text),
                Event::PlaySound(sound) if !self.audio.has(&sound.file) => self.error(format!("Can't find the sound \"{}\"", sound.file)),
                Event::PlaySound(sound) if sound.repeat => self.audio.play_music(&sound.file, sound.volume),
                Event::PlaySound(sound) => self.audio.play(&sound.file, sound.volume),
                Event::Restart => return self.start(self.played.clone()),
                Event::OpenScene(name) => {
                    // the scene being edited may have changes that aren't in its file yet
                    let scene = if self.scene_name.as_ref() == Some(&name) {
                        Ok(self.scene.clone())
                    } else {
                        self.project.read_scene(&name).and_then(|text| Scene::from_json(&text))
                    };
                    return match scene {
                        Ok(scene) => self.start(scene),
                        Err(error) => self.error(format!("Can't open scene \"{name}\": {error}")),
                    };
                }
            }
        }
    }

    // ---- one frame ----

    pub fn frame(&mut self, ctx: &egui::Context) {
        // egui-miniquad only notices the screen's scaling when it changes, not at the start.
        // This makes one egui point the same size as one macroquad unit
        let scale = screen_dpi_scale();
        let zoom = scale / ctx.native_pixels_per_point().unwrap_or(1.0);
        if ctx.zoom_factor() != zoom {
            ctx.set_zoom_factor(zoom); // counts from the next frame
            self.view_ready = false;
        }
        if !self.loaded {
            self.loaded = true;
            theme::apply(ctx);
            self.load_project(ctx);
        }
        while let Ok(picked) = self.picked.1.try_recv() {
            self.waiting_for_window = false;
            match picked {
                Picked::Import(paths) => self.import(ctx, paths),
                Picked::Project(folder) => self.request(Next::OpenProject(folder)),
            }
        }
        if self.playing.is_none() && get_time() - self.checked > 1.0 {
            self.check_files(ctx);
        }
        self.panels(ctx);
        self.commit(ctx);
    }
}

// checks a file before it's copied into the project
fn readable(path: &Path, kind: FileKind) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    match kind {
        FileKind::Sound => Audio::new().add("test", &bytes),
        FileKind::Scene => Scene::from_json(&String::from_utf8_lossy(&bytes)).map(|_| ()),
        FileKind::Script => String::from_utf8(bytes).map(|_| ()).map_err(|_| "this isn't a text file".to_string()),
        FileKind::Image => Image::from_file_with_format(&bytes, None).map(|_| ()).map_err(|_| "this image can't be read".to_string()),
    }
}

impl Game for App {
    fn update(&mut self, dt: f32) {
        let dropped = drops::take();
        if is_quit_requested() && self.asking.is_none() {
            self.request(Next::Quit);
        }
        egui_macroquad::ui(|ctx| {
            if !dropped.is_empty() {
                self.import(ctx, dropped.clone());
            }
            self.frame(ctx);
        });
        self.step(dt, &Buttons::read());
    }

    fn draw(&self) {
        self.draw_viewport();
    }

    fn draw_ui(&self) {
        egui_macroquad::draw();
    }

    fn background(&self) -> Color {
        Color::from_rgba(18, 20, 28, 255)
    }
}
