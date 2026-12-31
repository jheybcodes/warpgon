// Plays a scene. It works on a copy, so the original scene never changes.
use crate::assets::Assets;
use crate::entity::Entity;
use crate::graphics;
use crate::input::{self, Action};
use crate::scene::{BodyKind, Object, Scene, SoundEffect, Style, Trigger, When};
use crate::scripting::{Motion, Running, Scripts, Seen, Sources};
use crate::world::World;

#[derive(Default, Clone)]
pub struct Buttons {
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    pub jump: bool,
    // the names of keys, for scripts
    pub down_keys: Vec<&'static str>,
    pub pressed_keys: Vec<&'static str>,
}

impl Buttons {
    pub fn read() -> Self {
        let (down_keys, pressed_keys) = input::keys();
        Self {
            down_keys,
            pressed_keys,
            left: input::is_active(Action::Left),
            right: input::is_active(Action::Right),
            up: input::is_active(Action::Up),
            down: input::is_active(Action::Down),
            jump: input::is_active(Action::Jump),
        }
    }
}

// things the runtime asks whoever is running it to do
#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    PlaySound(SoundEffect),
    Restart,
    OpenScene(String),
    Print(String), // from a script
    Error(String), // a mistake in a script
}

struct Actor {
    object: Object,
    alive: bool,
    body: Option<usize>, // its entity in the world, if it has a body
    facing_left: bool,
    touched: bool, // was being touched last frame
    motion: Motion, // only used without a body: the world moves the others
    script: Option<Running>,
    touching: Vec<usize>, // what the script's object touched last frame
}

pub struct Runtime {
    world: World,
    scripts: Scripts,
    waiting: Vec<Event>, // for the next update
    actors: Vec<Actor>,
    time: f32,
    view: (f32, f32),
}

impl Runtime {
    // also gives the events that happen at the start, like sounds
    pub fn start(scene: &Scene, sources: &Sources) -> (Self, Vec<Event>) {
        let mut world = World::new();
        world.gravity = scene.gravity;
        let scripts = Scripts::new(sources);
        let (mut events, _) = scripts.requests();

        let actors = scene
            .objects
            .iter()
            .map(|object| {
                push_sounds(object, When::Start, &mut events);
                let script = object.script.as_ref().filter(|script| !script.file.is_empty());
                let script = script.and_then(|script| scripts.attach(script).map_err(|error| push_error(error, &mut events)).ok());
                Actor {
                    script,
                    motion: Motion::default(),
                    touching: Vec::new(),
                    body: make_body(object).map(|entity| world.spawn(entity)),
                    object: object.clone(),
                    alive: true,
                    facing_left: false,
                    touched: false,
                }
            })
            .collect();

        let view = (scene.view_width, scene.view_height);
        let mut runtime = Self { world, scripts, waiting: Vec::new(), actors, time: 0.0, view };
        runtime.look(&Buttons::default());
        for i in 0..runtime.actors.len() {
            runtime.run_script(i, "start", Vec::new(), &mut events);
        }
        // changing the scene has to wait, or a script that restarts at the start would never end
        let changes_scene = |event: &Event| matches!(event, Event::Restart | Event::OpenScene(_));
        (runtime.waiting, events) = events.into_iter().partition(changes_scene);
        (runtime, events)
    }

    pub fn update(&mut self, dt: f32, buttons: &Buttons) -> Vec<Event> {
        let mut events = std::mem::take(&mut self.waiting);
        self.time += dt;
        self.steer(buttons, &mut events);
        self.update_scripts(dt, buttons, &mut events);
        self.world.update(dt);

        for actor in &mut self.actors {
            if let Some(entity) = actor.body.and_then(|id| self.world.entity(id)) {
                actor.object.x = entity.x + entity.width / 2.0;
                actor.object.y = entity.y + entity.height / 2.0;
            } else {
                actor.object.x += actor.motion.vx * dt;
                actor.object.y += actor.motion.vy * dt;
            }
        }
        self.touch(&mut events);
        self.touch_scripts(&mut events);
        events
    }

    fn steer(&mut self, buttons: &Buttons, events: &mut Vec<Event>) {
        for actor in &mut self.actors {
            let Some(controls) = &actor.object.controls else { continue };
            let Some(entity) = actor.body.and_then(|id| self.world.entity_mut(id)) else { continue };
            let x = buttons.right as i32 as f32 - buttons.left as i32 as f32;
            let y = buttons.down as i32 as f32 - buttons.up as i32 as f32;

            match controls.style {
                Style::SideView => {
                    entity.vx = x * controls.speed;
                    if buttons.jump && entity.on_ground {
                        entity.vy = -controls.jump;
                        push_sounds(&actor.object, When::Jump, events);
                    }
                }
                Style::TopDown => {
                    // without this, walking diagonally would be faster
                    let length = if x != 0.0 && y != 0.0 { std::f32::consts::SQRT_2 } else { 1.0 };
                    entity.vx = x / length * controls.speed;
                    entity.vy = y / length * controls.speed;
                }
            }
            if x != 0.0 {
                actor.facing_left = x < 0.0;
            }
        }
    }

    // finds objects that a player has just started touching
    fn touch(&mut self, events: &mut Vec<Event>) {
        for i in 0..self.actors.len() {
            let actor = &self.actors[i];
            if !actor.alive {
                continue;
            }
            let touching = self
                .actors
                .iter()
                .enumerate()
                .any(|(j, other)| i != j && other.alive && is_player(&other.object) && near(&actor.object, &other.object));
            let started = touching && !actor.touched;
            self.actors[i].touched = touching;
            if !started {
                continue;
            }

            let actor = &mut self.actors[i];
            push_sounds(&actor.object, When::Touch, events);
            match &actor.object.trigger {
                Some(Trigger::Remove) => self.remove(i),
                Some(Trigger::Restart) => events.push(Event::Restart),
                Some(Trigger::OpenScene(name)) => events.push(Event::OpenScene(name.clone())),
                None => {}
            }
        }
    }

    fn remove(&mut self, i: usize) {
        let actor = &mut self.actors[i];
        actor.alive = false;
        actor.script = None;
        if let Some(id) = actor.body.take() {
            self.world.despawn(id);
        }
    }

    // ---- scripts ----

    fn motion(&self, actor: &Actor) -> Motion {
        match actor.body.and_then(|id| self.world.entity(id)) {
            Some(entity) => Motion { vx: entity.vx, vy: entity.vy, on_ground: entity.on_ground },
            None => actor.motion,
        }
    }

    fn see(&self, actor: &Actor) -> Seen {
        let Object { name, x, y, width, height, .. } = &actor.object;
        Seen { name: name.clone(), x: *x, y: *y, width: *width, height: *height, motion: self.motion(actor) }
    }

    // shows the scripts how everything is right now
    fn look(&self, buttons: &Buttons) {
        if self.actors.iter().any(|actor| actor.script.is_some()) {
            let objects = self.actors.iter().filter(|actor| actor.alive).map(|actor| self.see(actor)).collect();
            self.scripts.look(buttons, self.time, objects);
        }
    }

    fn update_scripts(&mut self, dt: f32, buttons: &Buttons, events: &mut Vec<Event>) {
        self.look(buttons);
        for i in 0..self.actors.len() {
            if self.actors[i].script.is_none() {
                continue;
            }
            self.run_script(i, "update", vec![(dt as f64).into()], events);
            let vx = self.motion(&self.actors[i]).vx;
            if vx != 0.0 {
                self.actors[i].facing_left = vx < 0.0;
            }
        }
    }

    // tells scripts about the objects they have just started touching
    fn touch_scripts(&mut self, events: &mut Vec<Event>) {
        for i in 0..self.actors.len() {
            if !self.actors[i].script.as_ref().is_some_and(|script| script.has("touch")) {
                continue;
            }
            let object = &self.actors[i].object;
            let touching: Vec<usize> =
                (0..self.actors.len()).filter(|j| *j != i && self.actors[*j].alive && near(object, &self.actors[*j].object)).collect();
            let before = std::mem::replace(&mut self.actors[i].touching, touching.clone());
            for j in touching.into_iter().filter(|j| !before.contains(j)) {
                let other = self.see(&self.actors[j]).to_script();
                self.run_script(i, "touch", vec![other], events);
            }
        }
    }

    // runs one function of an object's script and does what it asked for
    fn run_script(&mut self, i: usize, function: &str, values: Vec<rhai::Dynamic>, events: &mut Vec<Event>) {
        let Some(mut script) = self.actors[i].script.take() else { return };
        let mut motion = self.motion(&self.actors[i]);
        let actor = &mut self.actors[i];
        let result = self.scripts.call(&mut script, &mut actor.object, &mut motion, function, values);

        actor.motion = motion;
        if let Some(entity) = actor.body.and_then(|id| self.world.entity_mut(id)) {
            let object = &actor.object;
            (entity.vx, entity.vy) = (motion.vx, motion.vy);
            (entity.width, entity.height) = (object.width, object.height);
            (entity.x, entity.y) = (object.x - object.width / 2.0, object.y - object.height / 2.0);
        }
        let (requests, remove) = self.scripts.requests();
        events.extend(requests);
        match result {
            Ok(()) => actor.script = Some(script),
            // the script stays off, or it would give the same error on every frame
            Err(error) => push_error(error, events),
        }
        if remove {
            self.remove(i);
        }
    }

    // the point the camera should look at
    pub fn camera(&self) -> (f32, f32) {
        self.actors
            .iter()
            .find(|actor| actor.alive && actor.object.camera)
            .map(|actor| (actor.object.x, actor.object.y))
            .unwrap_or((self.view.0 / 2.0, self.view.1 / 2.0))
    }

    // the objects as they are right now
    pub fn objects(&self) -> impl Iterator<Item = &Object> {
        self.actors.iter().filter(|actor| actor.alive).map(|actor| &actor.object)
    }

    pub fn draw(&self, assets: &Assets) {
        for actor in &self.actors {
            if actor.alive && actor.object.visible {
                let turns = actor.object.sprite.as_ref().is_some_and(|sprite| sprite.face_movement);
                graphics::object(&actor.object, self.time, turns && actor.facing_left, assets);
            }
        }
    }
}

// players set off triggers
fn is_player(object: &Object) -> bool {
    object.controls.is_some() || object.script.as_ref().is_some_and(|script| script.player)
}

// objects that share a broken script would all give the same error
fn push_error(error: String, events: &mut Vec<Event>) {
    let event = Event::Error(error);
    if !events.contains(&event) {
        events.push(event);
    }
}

fn push_sounds(object: &Object, when: When, events: &mut Vec<Event>) {
    let sounds = object.sounds.iter().filter(|sound| sound.when == when && !sound.file.is_empty());
    events.extend(sounds.cloned().map(Event::PlaySound));
}

fn make_body(object: &Object) -> Option<Entity> {
    if object.body.is_none() && object.controls.is_none() {
        return None;
    }
    let mut entity = Entity::new(
        object.x - object.width / 2.0,
        object.y - object.height / 2.0,
        object.width,
        object.height,
    );
    if let Some(body) = &object.body {
        entity.solid = body.kind == BodyKind::Fixed && object.controls.is_none();
        entity.gravity_scale = body.gravity;
    }
    if object.controls.as_ref().is_some_and(|controls| controls.style == Style::TopDown) {
        entity.gravity_scale = 0.0;
    }
    Some(entity)
}

// touching or overlapping. The extra pixel matters for solid objects, which
// get pushed apart and so never really overlap
fn near(a: &Object, b: &Object) -> bool {
    (a.x - b.x).abs() < (a.width + b.width) / 2.0 + 1.0 && (a.y - b.y).abs() < (a.height + b.height) / 2.0 + 1.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Body, Controls, Sprite};

    const DT: f32 = 1.0 / 60.0;
    const RIGHT: Buttons = Buttons { left: false, right: true, up: false, down: false, jump: false, down_keys: Vec::new(), pressed_keys: Vec::new() };

    fn floor() -> Object {
        Object { name: "floor".into(), y: 100.0, width: 2000.0, height: 20.0, body: Some(Body::default()), ..Default::default() }
    }

    fn hero(style: Style) -> Object {
        Object { name: "hero".into(), controls: Some(Controls { style, ..Default::default() }), ..Default::default() }
    }

    fn find<'a>(runtime: &'a Runtime, name: &str) -> Option<&'a Object> {
        runtime.objects().find(|object| object.name == name)
    }

    fn run(runtime: &mut Runtime, buttons: Buttons, frames: u32) -> Vec<Event> {
        (0..frames).flat_map(|_| runtime.update(DT, &buttons)).collect()
    }

    #[test]
    fn side_view_lands_walks_and_jumps_with_sound() {
        let mut hero = hero(Style::SideView);
        hero.sounds.push(SoundEffect { file: "jump.wav".into(), when: When::Jump, ..Default::default() });
        let scene = Scene { objects: vec![floor(), hero], ..Default::default() };
        let (mut runtime, _) = Runtime::start(&scene, &Sources::new());
        run(&mut runtime, Buttons::default(), 60);
        assert!((find(&runtime, "hero").unwrap().y - 58.0).abs() < 0.01);
        run(&mut runtime, RIGHT, 60);
        assert!((find(&runtime, "hero").unwrap().x - 260.0).abs() < 1.0);
        // holding the button gives one jump, because it's only allowed on the ground
        let events = run(&mut runtime, Buttons { jump: true, ..Default::default() }, 10);
        assert_eq!(events.len(), 1);
        assert!(find(&runtime, "hero").unwrap().y < 0.0);
        assert_eq!(scene.objects[1].x, 0.0, "the original scene must not change");
    }

    #[test]
    fn top_down_ignores_gravity_and_diagonal_is_not_faster() {
        let scene = Scene { objects: vec![hero(Style::TopDown)], ..Default::default() };
        let (mut runtime, _) = Runtime::start(&scene, &Sources::new());
        run(&mut runtime, Buttons::default(), 60);
        assert_eq!(find(&runtime, "hero").unwrap().y, 0.0);
        run(&mut runtime, Buttons { down: true, ..RIGHT }, 60);
        let hero = find(&runtime, "hero").unwrap();
        assert!((hero.x.hypot(hero.y) - 260.0).abs() < 1.0);
    }

    #[test]
    fn triggers_fire_once_when_touched() {
        for (trigger, expected) in [
            (Trigger::Remove, vec![]),
            (Trigger::Restart, vec![Event::Restart]),
            (Trigger::OpenScene("two".into()), vec![Event::OpenScene("two".into())]),
        ] {
            let target = Object { name: "target".into(), x: 200.0, trigger: Some(trigger.clone()), ..Default::default() };
            let scene = Scene { objects: vec![hero(Style::TopDown), target], ..Default::default() };
            let (mut runtime, _) = Runtime::start(&scene, &Sources::new());
            assert_eq!(run(&mut runtime, RIGHT, 40), expected);
            assert_eq!(find(&runtime, "target").is_none(), trigger == Trigger::Remove);
        }
    }

    #[test]
    fn solid_objects_can_be_touched_and_removing_them_stops_them_blocking() {
        let wall = Object { name: "wall".into(), x: 200.0, body: Some(Body::default()), trigger: Some(Trigger::Remove), ..Default::default() };
        let (mut runtime, _) = Runtime::start(&Scene { objects: vec![hero(Style::TopDown), wall], ..Default::default() }, &Sources::new());
        run(&mut runtime, RIGHT, 120);
        assert!(find(&runtime, "wall").is_none());
        assert!(find(&runtime, "hero").unwrap().x > 400.0);
    }

    #[test]
    fn objects_without_a_body_stay_put_and_moving_bodies_fall() {
        let still = Object { name: "still".into(), ..Default::default() };
        let falls = Object { name: "falls".into(), body: Some(Body { kind: BodyKind::Moving, gravity: 1.0 }), ..Default::default() };
        let (mut runtime, _) = Runtime::start(&Scene { objects: vec![still, falls], ..Default::default() }, &Sources::new());
        run(&mut runtime, Buttons::default(), 30);
        assert_eq!(find(&runtime, "still").unwrap().y, 0.0);
        assert!(find(&runtime, "falls").unwrap().y > 50.0);
    }

    #[test]
    fn start_sounds_and_saving() {
        let mut object = Object { sprite: Some(Sprite::default()), camera: true, x: 5.0, y: 6.0, ..Default::default() };
        object.sounds.push(SoundEffect { file: "music.ogg".into(), repeat: true, ..Default::default() });
        object.trigger = Some(Trigger::OpenScene("next".into()));
        let scene = Scene { objects: vec![object], ..Default::default() };
        let (runtime, events) = Runtime::start(&scene, &Sources::new());
        assert_eq!(events.len(), 1);
        assert_eq!(runtime.camera(), (5.0, 6.0));
        assert_eq!(Scene::from_json(&scene.to_json().unwrap()), Ok(scene));
        assert!(Scene::from_json("nonsense").is_err());
    }
}
