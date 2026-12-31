// A project is a folder on the computer. The files in it can be sorted into any folders.
// Objects remember a file by its name only, so moving a file never breaks a scene.
// That's why two files of the same kind can't share a name, even in different folders.
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

const SCENE_ENDING: &str = ".scene.json";
const MOST_FOLDERS: usize = 1000; // in case someone opens their whole disk

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum FileKind {
    Scene,
    Image,
    Sound,
    Script,
}

#[derive(Clone, PartialEq, Debug)]
pub struct File {
    pub name: String, // for scenes, without the ending
    pub kind: FileKind,
    pub folder: String, // like "Images/Enemies". Empty for the project's own folder
}

pub struct Project {
    pub root: PathBuf,
    pub files: Vec<File>,
    pub folders: Vec<String>,
    pub problems: Vec<String>,
}

pub fn kind_of(path: &Path) -> Option<FileKind> {
    if file_name(path).ends_with(SCENE_ENDING) {
        return Some(FileKind::Scene);
    }
    match path.extension()?.to_str()?.to_lowercase().as_str() {
        "png" | "jpg" | "jpeg" | "bmp" => Some(FileKind::Image),
        "wav" | "ogg" => Some(FileKind::Sound),
        "rhai" => Some(FileKind::Script),
        _ => None,
    }
}

impl Project {
    pub fn open(root: PathBuf) -> Self {
        let mut project = Self { root, files: Vec::new(), folders: Vec::new(), problems: Vec::new() };
        project.refresh();
        project
    }

    pub fn name(&self) -> String {
        self.root.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
    }

    // ---- looking ----

    // looks at what's in the project's folder right now
    pub fn refresh(&mut self) {
        self.files.clear();
        self.folders.clear();
        self.problems.clear();
        self.look_in("");
        if self.folders.len() >= MOST_FOLDERS {
            self.problems.push("This project has too many folders to show them all".into());
        }
    }

    // finds the files in a folder, then does the same for every folder inside it
    fn look_in(&mut self, folder: &str) {
        let (folders, files) = list(&self.root.join(folder));
        for path in files {
            let Some(kind) = kind_of(&path) else { continue };
            let name = short_name(&path);
            if let Some(other) = self.find(&name, kind) {
                let place = if other.folder.is_empty() { "Content" } else { &other.folder };
                self.problems.push(format!("\"{}\" is hidden, because {place} has a file with the same name", join(folder, &name)));
            } else {
                self.files.push(File { name, kind, folder: folder.to_string() });
            }
        }
        for path in folders {
            if self.folders.len() < MOST_FOLDERS {
                let inside = join(folder, &file_name(&path));
                self.folders.push(inside.clone());
                self.look_in(&inside);
            }
        }
    }

    pub fn find(&self, name: &str, kind: FileKind) -> Option<&File> {
        self.files.iter().find(|file| file.kind == kind && file.name == name)
    }

    pub fn names(&self, kind: FileKind) -> Vec<String> {
        let mut names: Vec<String> = self.files.iter().filter(|file| file.kind == kind).map(|file| file.name.clone()).collect();
        names.sort();
        names
    }

    // where a file is on the computer
    pub fn path(&self, file: &File) -> PathBuf {
        let ending = if file.kind == FileKind::Scene { SCENE_ENDING } else { "" };
        self.root.join(&file.folder).join(format!("{}{ending}", file.name))
    }

    // ---- folders ----

    pub fn make_folder(&mut self, folder: &str) -> Result<(), String> {
        fs::create_dir_all(self.root.join(folder)).map_err(|error| error.to_string())?;
        self.refresh();
        Ok(())
    }

    pub fn rename_folder(&mut self, from: &str, to: &str) -> Result<(), String> {
        fs::rename(self.root.join(from), self.root.join(to)).map_err(|error| error.to_string())?;
        self.refresh();
        Ok(())
    }

    // only works on empty folders, so it can't delete anyone's files
    pub fn delete_folder(&mut self, folder: &str) -> Result<(), String> {
        fs::remove_dir(self.root.join(folder)).map_err(|error| match error.kind() {
            ErrorKind::DirectoryNotEmpty => "there are still files in it".to_string(),
            _ => error.to_string(),
        })?;
        self.refresh();
        Ok(())
    }

    // ---- files ----

    // copies a file into a folder of the project. Gives its new name, or None if it was already here
    pub fn import(&mut self, from: &Path, kind: FileKind, folder: &str) -> Result<Option<String>, String> {
        let bytes = fs::read(from).map_err(|error| error.to_string())?;
        fs::create_dir_all(self.root.join(folder)).map_err(|error| error.to_string())?;

        let whole = short_name(from);
        // scenes have no ending here
        let (stem, ending) = if kind == FileKind::Scene { (whole.as_str(), "") } else { whole.split_at(whole.rfind('.').unwrap_or(whole.len())) };
        let mut file = File { name: whole.clone(), kind, folder: folder.to_string() };
        let mut number = 2;
        loop {
            let taken = self.find(&file.name, kind).map(|other| self.path(other)).unwrap_or(self.path(&file));
            if !taken.exists() {
                break;
            }
            if fs::read(taken).is_ok_and(|old| old == bytes) {
                return Ok(None);
            }
            file.name = format!("{stem} {number}{ending}");
            number += 1;
        }
        fs::write(self.path(&file), bytes).map_err(|error| error.to_string())?;
        self.files.push(file.clone());
        Ok(Some(file.name))
    }

    // makes a new script to start from. Never replaces another file
    pub fn create_script(&mut self, name: &str, folder: &str, source: &str) -> Result<(), String> {
        if self.find(name, FileKind::Script).is_some() {
            return Err("there is already a script with this name".into());
        }
        let folder = self.root.join(folder);
        fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
        let mut file = fs::File::create_new(folder.join(name)).map_err(|error| error.to_string())?;
        file.write_all(source.as_bytes()).map_err(|error| error.to_string())?;
        self.refresh();
        Ok(())
    }

    pub fn read(&self, file: &File) -> io::Result<Vec<u8>> {
        fs::read(self.path(file))
    }

    pub fn move_file(&mut self, file: &File, folder: &str) -> Result<(), String> {
        let to = self.path(&File { folder: folder.to_string(), ..file.clone() });
        if to.exists() {
            return Err("there is already a file with this name".into());
        }
        fs::rename(self.path(file), to).map_err(|error| error.to_string())?;
        self.refresh();
        Ok(())
    }

    pub fn delete(&mut self, file: &File) -> Result<(), String> {
        fs::remove_file(self.path(file)).map_err(|error| error.to_string())?;
        self.refresh();
        Ok(())
    }

    // ---- scenes ----

    pub fn read_scene(&self, name: &str) -> Result<String, String> {
        let file = self.find(name, FileKind::Scene).ok_or("there is no scene with this name")?;
        fs::read_to_string(self.path(file)).map_err(|error| error.to_string())
    }

    // a scene that already exists stays in its own folder
    pub fn write_scene(&mut self, name: &str, folder: &str, text: &str) -> Result<(), String> {
        let new = File { name: name.to_string(), kind: FileKind::Scene, folder: folder.to_string() };
        let path = self.path(self.find(name, FileKind::Scene).unwrap_or(&new));
        fs::create_dir_all(path.parent().unwrap_or(&self.root)).map_err(|error| error.to_string())?;
        // write beside the old file first, so a crash can't leave half a scene
        let temporary = path.with_extension("saving");
        fs::write(&temporary, text).map_err(|error| error.to_string())?;
        fs::rename(&temporary, &path).map_err(|error| error.to_string())?;
        self.refresh();
        Ok(())
    }
}

// a name that is safe to use for a file on every system
pub fn valid_name(name: &str) -> bool {
    !name.trim().is_empty() && name.len() < 100 && name.chars().all(|c| c.is_alphanumeric() || " -_".contains(c)) && name.trim() == name
}

// "Images" and "Enemies" give "Images/Enemies"
pub fn join(folder: &str, name: &str) -> String {
    if folder.is_empty() { name.to_string() } else { format!("{folder}/{name}") }
}

// "Images/Enemies" gives "Images" and "Enemies"
pub fn split(folder: &str) -> (&str, &str) {
    folder.rsplit_once('/').unwrap_or(("", folder))
}

// the folders and the files in a folder. Hidden folders and shortcuts are left out
pub fn list(folder: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let (mut folders, mut files) = (Vec::new(), Vec::new());
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        match entry.file_type() {
            Ok(kind) if kind.is_dir() && !entry.file_name().to_string_lossy().starts_with('.') => folders.push(entry.path()),
            Ok(kind) if kind.is_file() => files.push(entry.path()),
            _ => {}
        }
    }
    folders.sort();
    files.sort();
    (folders, files)
}

pub fn file_name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn short_name(path: &Path) -> String {
    let name = file_name(path);
    name.strip_suffix(SCENE_ENDING).map(String::from).unwrap_or(name)
}
