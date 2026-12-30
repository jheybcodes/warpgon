// The editor's state and everything it can do. The windows are drawn in the other files.
use crate::project::{FileKind, Project, kind_of};
use crate::theme;
use crate::viewport::{Drag, Tool};
use egui_macroquad::egui;
use macroquad::prelude::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use warpgon::assets::Assets;
use warpgon::audio::Audio;
use warpgon::camera::Camera;
use warpgon::engine::Game;
use warpgon::runtime::{Buttons, Event, Runtime};
use warpgon::scene::{Body, Object, Scene, SoundEffect, Sprite};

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
    pub log: Vec<(bool, String)>, // true for errors
    pub tab: Tab,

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
            log: Vec::new(),
            tab: Tab::Assets,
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
        self.log.push((false, text.into()));
    }

    pub fn error(&mut self, text: impl Into<String>) {
        self.log.push((true, text.into()));
        self.tab = Tab::Console;
    }

    // ---- projects and files ----

    fn load_project(&mut self, ctx: &egui::Context) {
        self.assets = Assets::new();
        self.audio = Audio::new();
        self.thumbnails.clear();
        self.project.refresh();
        for file in self.project.files.clone() {
            if file.kind != FileKind::Scene {
                self.load_asset(ctx, &file.name, file.kind);
            }
        }
        let scenes = self.project.names(FileKind::Scene);
        let first = scenes.iter().find(|name| *name == "main").or(scenes.first()).cloned();
        match first {
            Some(name) => self.open_scene(&name),
            None => self.new_scene(),
        }
        self.info(format!("Opened project \"{}\"", self.project.name()));
    }

    fn load_asset(&mut self, ctx: &egui::Context, name: &str, kind: FileKind) -> bool {
        let result = self.project.read_asset(name).map_err(|error| error.to_string()).and_then(|bytes| {
            if kind == FileKind::Sound {
                return self.audio.add(name, &bytes);
            }
            let image = self.assets.add_texture(name, &bytes)?;
            let size = [image.width as usize, image.height as usize];
            let pixels = egui::ColorImage::from_rgba_unmultiplied(size, &image.bytes);
            // small images are probably pixel art
            let look = if size[0].max(size[1]) <= 64 { egui::TextureOptions::NEAREST } else { egui::TextureOptions::LINEAR };
            let texture = ctx.load_texture(name, pixels, look);
            self.thumbnails.insert(name.to_string(), (texture, size));
            Ok(())
        });
        self.assets.set_smooth(self.scene.smooth);
        if let Err(error) = &result {
            self.error(format!("Can't load {name}: {error}"));
        }
        result.is_ok()
    }

    pub fn import(&mut self, ctx: &egui::Context, paths: Vec<PathBuf>) {
        for path in paths {
            let shown = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let Some(kind) = kind_of(&path) else {
                self.error(format!("Can't import {shown}: use PNG, JPG or BMP images, and WAV or OGG sounds"));
                continue;
            };
            if let Err(error) = readable(&path, kind) {
                self.error(format!("Can't import {shown}: {error}"));
                continue;
            }
            match self.project.import(&path) {
                Ok(name) => {
                    if self.load_asset(ctx, &name, kind) {
                        self.info(format!("Imported {name}"));
                    }
                }
                Err(error) => self.error(format!("Can't import {shown}: {error}")),
            }
        }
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
                .set_title("Import images and sounds")
                .add_filter("Images and sounds", &["png", "jpg", "jpeg", "bmp", "wav", "ogg"])
                .pick_files()
                .map(Picked::Import)
        });
    }

    pub fn choose_project(&mut self) {
        self.choose(|| rfd::FileDialog::new().set_title("Open a project folder").pick_folder().map(Picked::Project));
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
        let result = self.scene.to_json().and_then(|text| self.project.write_scene(name, &text));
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
        self.start(self.scene.clone());
    }

    fn start(&mut self, scene: Scene) {
        self.audio.stop_all();
        self.assets.set_smooth(scene.smooth);
        let (runtime, events) = Runtime::start(&scene);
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

    pub fn step(&mut self, dt: f32, buttons: Buttons) {
        let Some(playing) = &mut self.playing else { return };
        if !playing.paused {
            let events = playing.runtime.update(dt, buttons);
            self.handle(events);
        }
    }

    fn handle(&mut self, events: Vec<Event>) {
        for event in events {
            match event {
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
        self.panels(ctx);
        self.commit(ctx);
    }
}

// checks a file before it's copied into the project
fn readable(path: &Path, kind: FileKind) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    match kind {
        FileKind::Sound => Audio::new().add("test", &bytes),
        _ => Image::from_file_with_format(&bytes, None).map(|_| ()).map_err(|_| "this image can't be read".to_string()),
    }
}

impl Game for App {
    fn update(&mut self, dt: f32) {
        let dropped: Vec<PathBuf> = get_dropped_files().into_iter().filter_map(|file| file.path).collect();
        if is_quit_requested() && self.asking.is_none() {
            self.request(Next::Quit);
        }
        egui_macroquad::ui(|ctx| {
            if !dropped.is_empty() {
                self.import(ctx, dropped.clone());
            }
            self.frame(ctx);
        });
        self.step(dt, Buttons::read());
    }

    fn draw(&self) {
        self.draw_viewport();
    }

    fn draw_ui(&self) {
        egui_macroquad::draw();
    }

    fn background(&self) -> Color {
        Color::from_rgba(27, 28, 31, 255)
    }
}
