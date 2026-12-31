// A scene is a list of objects. What an object does depends only on which
// components it has, so the engine doesn't know about any particular game.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Scene {
    pub gravity: f32,
    pub background: [u8; 3],
    pub view_width: f32, // how much of the world the game shows
    pub view_height: f32,
    pub smooth: bool, // smooth images, or sharp pixels
    pub objects: Vec<Object>,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            gravity: 1200.0,
            background: [40, 44, 52],
            view_width: 1280.0,
            view_height: 720.0,
            smooth: false,
            objects: Vec::new(),
        }
    }
}

impl Scene {
    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|error| error.to_string())
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|error| error.to_string())
    }
}

// x and y are the center
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Object {
    pub name: String,
    pub visible: bool,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub color: Option<[u8; 4]>,
    pub sprite: Option<Sprite>,
    pub body: Option<Body>,
    pub controls: Option<Controls>,
    pub trigger: Option<Trigger>,
    pub sounds: Vec<SoundEffect>,
    pub script: Option<Script>,
    pub camera: bool, // the camera follows this object
}

impl Default for Object {
    fn default() -> Self {
        Self {
            name: "Object".to_string(),
            visible: true,
            x: 0.0,
            y: 0.0,
            width: 64.0,
            height: 64.0,
            color: None,
            sprite: None,
            body: None,
            controls: None,
            trigger: None,
            sounds: Vec::new(),
            script: None,
            camera: false,
        }
    }
}

// an image, or an animation if the image is a sheet of frames
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Sprite {
    pub image: String,
    pub columns: u32,
    pub rows: u32,
    pub first: u32,  // first frame of the animation, counting from 0
    pub frames: u32, // how many frames it has
    pub speed: f32,  // frames per second
    pub flip: bool,
    pub face_movement: bool, // turn around when moving left
}

impl Default for Sprite {
    fn default() -> Self {
        Self {
            image: String::new(),
            columns: 1,
            rows: 1,
            first: 0,
            frames: 1,
            speed: 8.0,
            flip: false,
            face_movement: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum BodyKind {
    #[default]
    Fixed, // never moves and blocks others
    Moving, // falls and is blocked by fixed bodies
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Body {
    pub kind: BodyKind,
    pub gravity: f32, // 1.0 is normal
}

impl Default for Body {
    fn default() -> Self {
        Self { kind: BodyKind::Fixed, gravity: 1.0 }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum Style {
    #[default]
    SideView, // walk left and right, and jump
    TopDown, // walk in all directions
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Controls {
    pub style: Style,
    pub speed: f32,
    pub jump: f32,
}

impl Default for Controls {
    fn default() -> Self {
        Self { style: Style::SideView, speed: 260.0, jump: 620.0 }
    }
}

// what happens when an object with Controls touches this one
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum Trigger {
    #[default]
    Remove,
    Restart,
    OpenScene(String),
}

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum When {
    #[default]
    Start,
    Jump,
    Touch,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct SoundEffect {
    pub file: String,
    pub when: When,
    pub volume: f32,
    pub repeat: bool,
}

impl Default for SoundEffect {
    fn default() -> Self {
        Self { file: String::new(), when: When::Start, volume: 1.0, repeat: false }
    }
}

// a script file, with this object's own values for the variables at the top of it
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Script {
    pub file: String,
    pub values: BTreeMap<String, Value>, // only the ones that were changed
    pub player: bool, // sets off triggers, like an object with Controls does
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Switch(bool),
    Whole(i64),
    Number(f64),
    Text(String),
}

impl Value {
    pub fn same_type(&self, other: &Value) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}
