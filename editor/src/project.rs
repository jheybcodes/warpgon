// A project is a folder: scenes sit in it, images and sounds in its assets folder.
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const SCENE_ENDING: &str = ".scene.json";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileKind {
    Scene,
    Image,
    Sound,
}

#[derive(Clone, PartialEq, Debug)]
pub struct File {
    pub name: String, // for scenes, without the ending
    pub kind: FileKind,
}

pub struct Project {
    pub root: PathBuf,
    pub files: Vec<File>,
}

pub fn kind_of(path: &Path) -> Option<FileKind> {
    match path.extension()?.to_str()?.to_lowercase().as_str() {
        "png" | "jpg" | "jpeg" | "bmp" => Some(FileKind::Image),
        "wav" | "ogg" => Some(FileKind::Sound),
        _ => None,
    }
}

impl Project {
    pub fn open(root: PathBuf) -> Self {
        let mut project = Self { root, files: Vec::new() };
        project.refresh();
        project
    }

    pub fn name(&self) -> String {
        self.root.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
    }

    // looks at what's in the folder right now
    pub fn refresh(&mut self) {
        self.files.clear();
        for path in list(&self.root) {
            let name = file_name(&path);
            if let Some(name) = name.strip_suffix(SCENE_ENDING) {
                self.files.push(File { name: name.to_string(), kind: FileKind::Scene });
            }
        }
        for path in list(&self.root.join("assets")) {
            if let Some(kind) = kind_of(&path) {
                self.files.push(File { name: file_name(&path), kind });
            }
        }
    }

    pub fn names(&self, kind: FileKind) -> Vec<String> {
        self.files.iter().filter(|file| file.kind == kind).map(|file| file.name.clone()).collect()
    }

    pub fn read_asset(&self, name: &str) -> io::Result<Vec<u8>> {
        fs::read(self.root.join("assets").join(name))
    }

    // copies a file into the project and gives its new name. Never replaces another file
    pub fn import(&mut self, from: &Path) -> Result<String, String> {
        let bytes = fs::read(from).map_err(|error| error.to_string())?;
        let folder = self.root.join("assets");
        fs::create_dir_all(&folder).map_err(|error| error.to_string())?;

        let stem = from.file_stem().unwrap_or_default().to_string_lossy();
        let ending = from.extension().unwrap_or_default().to_string_lossy();
        let mut name = file_name(from);
        let mut number = 2;
        while folder.join(&name).exists() {
            if fs::read(folder.join(&name)).is_ok_and(|old| old == bytes) {
                return Ok(name); // the same file is already here
            }
            name = format!("{stem} {number}.{ending}");
            number += 1;
        }
        fs::write(folder.join(&name), bytes).map_err(|error| error.to_string())?;
        self.refresh();
        Ok(name)
    }

    pub fn has_scene(&self, name: &str) -> bool {
        self.scene_path(name).exists()
    }

    pub fn read_scene(&self, name: &str) -> Result<String, String> {
        fs::read_to_string(self.scene_path(name)).map_err(|error| error.to_string())
    }

    pub fn write_scene(&mut self, name: &str, text: &str) -> Result<(), String> {
        fs::create_dir_all(&self.root).map_err(|error| error.to_string())?;
        // write beside the old file first, so a crash can't leave half a scene
        let path = self.scene_path(name);
        let temporary = path.with_extension("saving");
        fs::write(&temporary, text).map_err(|error| error.to_string())?;
        fs::rename(&temporary, &path).map_err(|error| error.to_string())?;
        self.refresh();
        Ok(())
    }

    fn scene_path(&self, name: &str) -> PathBuf {
        self.root.join(format!("{name}{SCENE_ENDING}"))
    }
}

// a name that is safe to use for a file on every system
pub fn valid_name(name: &str) -> bool {
    !name.trim().is_empty() && name.len() < 100 && name.chars().all(|c| c.is_alphanumeric() || " -_".contains(c)) && name.trim() == name
}

fn list(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).filter(|path| path.is_file()).collect();
    paths.sort();
    paths
}

fn file_name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}
