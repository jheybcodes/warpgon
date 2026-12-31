// Runs the scripts people write for their objects, in the Rhai language.
// A script only changes its own object. For anything bigger it leaves a request,
// and the runtime carries that out afterwards.
use crate::input::KEYS;
use crate::runtime::{Buttons, Event};
use crate::scene::{Object, Script, SoundEffect, Value};
use rhai::{AST, CallFnOptions, Dynamic, Engine, EvalAltResult, FLOAT, INT, ImmutableString, Map, Scope};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

// what is in each script file, by file name
pub type Sources = HashMap<String, String>;

// the functions the engine calls, and how many values it gives them
const FUNCTIONS: [(&str, usize); 3] = [("start", 0), ("update", 1), ("touch", 1)];

// the parts of `this` that belong to the engine
const FIELDS: [&str; 9] = ["name", "x", "y", "vx", "vy", "width", "height", "visible", "on_ground"];

type ScriptResult<T> = Result<T, Box<EvalAltResult>>;

#[derive(Clone, Copy, Default)]
pub struct Motion {
    pub vx: f32,
    pub vy: f32,
    pub on_ground: bool,
}

// what a script can find out about another object
#[derive(Clone)]
pub struct Seen {
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub motion: Motion,
}

impl Seen {
    pub fn to_script(&self) -> Dynamic {
        let mut map = Map::new();
        map.insert("name".into(), self.name.clone().into());
        for (name, value) in [
            ("x", self.x),
            ("y", self.y),
            ("width", self.width),
            ("height", self.height),
            ("vx", self.motion.vx),
            ("vy", self.motion.vy),
        ] {
            map.insert(name.into(), (value as FLOAT).into());
        }
        map.into()
    }
}

// what the script functions can see, and the requests they leave
#[derive(Default)]
struct Shared {
    buttons: Buttons,
    time: FLOAT,
    objects: Vec<Seen>,
    events: Vec<Event>,
    remove: bool,
}

// a script file that has been read and checked
struct Program {
    file: String,
    code: AST,
    values: Map, // the variables at the top of the file
    settings: Vec<(String, Value)>, // the ones the Inspector can show
}

// a script on one object, with that object's own variables
pub struct Running {
    program: Rc<Program>,
    this: Dynamic,
}

impl Running {
    pub fn has(&self, function: &str) -> bool {
        self.program.code.iter_functions().any(|f| f.name == function)
    }
}

pub struct Scripts {
    engine: Engine,
    shared: Rc<RefCell<Shared>>,
    programs: HashMap<String, Result<Rc<Program>, String>>,
}

impl Scripts {
    pub fn new(sources: &Sources) -> Self {
        let shared = Rc::new(RefCell::new(Shared::default()));
        let engine = make_engine(&shared);
        let programs = sources.iter().map(|(file, source)| (file.clone(), compile(&engine, file, source).map(Rc::new))).collect();
        Self { engine, shared, programs }
    }

    // gives an object its own copy of a script
    pub fn attach(&self, script: &Script) -> Result<Running, String> {
        let program = match self.programs.get(&script.file) {
            Some(program) => program.clone()?,
            None => return Err(format!("Can't find the script \"{}\"", script.file)),
        };
        let mut this = program.values.clone();
        for (name, default) in &program.settings {
            // a value of another type is left over from an older version of the script
            if let Some(value) = script.values.get(name).filter(|value| value.same_type(default)) {
                this.insert(name.as_str().into(), to_script(value));
            }
        }
        Ok(Running { program, this: this.into() })
    }

    // what the scripts can see during this frame
    pub fn look(&self, buttons: &Buttons, time: f32, objects: Vec<Seen>) {
        let mut shared = self.shared.borrow_mut();
        shared.buttons = buttons.clone();
        shared.time = time as FLOAT;
        shared.objects = objects;
    }

    // the requests since last time, and whether the object wants to be removed
    pub fn requests(&self) -> (Vec<Event>, bool) {
        let mut shared = self.shared.borrow_mut();
        (std::mem::take(&mut shared.events), std::mem::take(&mut shared.remove))
    }

    // runs one of the script's functions, if it has it
    pub fn call(&self, running: &mut Running, object: &mut Object, motion: &mut Motion, function: &str, values: Vec<Dynamic>) -> Result<(), String> {
        if !running.has(function) {
            return Ok(());
        }
        let program = running.program.clone();
        if let Some(mut this) = running.this.write_lock::<Map>() {
            put(&mut this, object, motion);
        }
        let options = CallFnOptions::new().eval_ast(false).bind_this_ptr(&mut running.this);
        self.engine
            .call_fn_with_options::<Dynamic>(options, &mut Scope::new(), &program.code, function, values)
            .map(|_| ())
            .map_err(|error| explain(&program, &error))?;

        let this = running.this.read_lock::<Map>().ok_or(format!("{}: `this` was replaced", program.file))?;
        take(&this, object, motion).map_err(|error| format!("{} in {function}: {error}", program.file))
    }
}

// the variables at the top of a script, for the Inspector
pub fn settings(file: &str, source: &str) -> Result<Vec<(String, Value)>, String> {
    let engine = make_engine(&Rc::default());
    compile(&engine, file, source).map(|program| program.settings)
}

fn compile(engine: &Engine, file: &str, source: &str) -> Result<Program, String> {
    let code = engine.compile(source).map_err(|error| format!("{file}: {error}"))?;
    for function in code.iter_functions() {
        if let Some((name, count)) = FUNCTIONS.iter().find(|(name, _)| *name == function.name) {
            if function.params.len() != *count {
                let right = ["start()", "update(dt)", "touch(other)"].into_iter().find(|text| text.starts_with(name)).unwrap_or_default();
                return Err(format!("{file}: write this function as fn {right}"));
            }
        }
    }

    // running the file itself creates the variables at the top
    let mut scope = Scope::new();
    engine.run_ast_with_scope(&mut scope, &code).map_err(|error| format!("{file}: {error}"))?;
    let mut values = Map::new();
    let mut settings = Vec::new();
    for (name, constant, value) in scope.iter() {
        if FIELDS.contains(&name) {
            return Err(format!("{file}: \"{name}\" is already used by the engine, so pick another name"));
        }
        if let (false, Some(setting)) = (constant, to_setting(&value)) {
            settings.retain(|(old, _)| old != name);
            settings.push((name.to_string(), setting));
        }
        values.insert(name.into(), value);
    }
    Ok(Program { file: file.to_string(), code, values, settings })
}

fn explain(program: &Program, error: &EvalAltResult) -> String {
    let mut text = format!("{}: {error}", program.file);
    match error.unwrap_inner() {
        EvalAltResult::ErrorVariableNotFound(name, _) if program.values.contains_key(name.as_str()) => {
            text += &format!(". Inside a function, write this.{name}");
        }
        EvalAltResult::ErrorTooManyOperations(_) => text += ". Is there a loop that never ends?",
        EvalAltResult::ErrorStackOverflow(_) => text += ". Is there a function that keeps calling itself?",
        _ => {}
    }
    text
}

fn to_script(value: &Value) -> Dynamic {
    match value {
        Value::Switch(value) => (*value).into(),
        Value::Whole(value) => (*value as INT).into(),
        Value::Number(value) => (*value as FLOAT).into(),
        Value::Text(value) => value.clone().into(),
    }
}

fn to_setting(value: &Dynamic) -> Option<Value> {
    if let Ok(value) = value.as_bool() {
        Some(Value::Switch(value))
    } else if let Ok(value) = value.as_int() {
        Some(Value::Whole(value))
    } else if let Ok(value) = value.as_float() {
        Some(Value::Number(value))
    } else {
        value.clone().into_string().ok().map(Value::Text)
    }
}

// scripts can use whole numbers and decimals for the same things
fn number(value: &Dynamic) -> Option<FLOAT> {
    value.as_float().ok().or(value.as_int().ok().map(|value| value as FLOAT)).filter(|value| value.is_finite())
}

// copies the object into the script's `this`
fn put(this: &mut Map, object: &Object, motion: &Motion) {
    let mut set = |name: &str, value: Dynamic| this.insert(name.into(), value);
    set("name", object.name.clone().into());
    set("visible", object.visible.into());
    set("on_ground", motion.on_ground.into());
    set("x", (object.x as FLOAT).into());
    set("y", (object.y as FLOAT).into());
    set("width", (object.width as FLOAT).into());
    set("height", (object.height as FLOAT).into());
    set("vx", (motion.vx as FLOAT).into());
    set("vy", (motion.vy as FLOAT).into());
}

// copies what the script changed back to the object
fn take(this: &Map, object: &mut Object, motion: &mut Motion) -> Result<(), String> {
    let get = |name: &str| this.get(name).and_then(number).map(|value| value as f32).ok_or(format!("this.{name} has to be a number"));
    object.x = get("x")?;
    object.y = get("y")?;
    object.width = get("width")?.max(1.0);
    object.height = get("height")?.max(1.0);
    motion.vx = get("vx")?;
    motion.vy = get("vy")?;
    object.visible = this.get("visible").and_then(|value| value.as_bool().ok()).ok_or("this.visible has to be true or false")?;
    Ok(())
}

// the language, plus everything the engine adds to it
fn make_engine(shared: &Rc<RefCell<Shared>>) -> Engine {
    let mut engine = Engine::new();
    // a mistake like an endless loop should give an error, not freeze or crash the editor
    engine.set_max_operations(1_000_000);
    engine.set_max_call_levels(16);
    engine.set_max_expr_depths(64, 32);
    engine.set_max_string_size(100_000);
    engine.set_max_array_size(100_000);
    engine.set_max_map_size(10_000);
    engine.set_fail_on_invalid_map_property(true); // so typing mistakes are noticed

    let s = shared.clone();
    engine.on_print(move |text| s.borrow_mut().events.push(Event::Print(text.to_string())));
    let s = shared.clone();
    engine.on_debug(move |text, _, _| s.borrow_mut().events.push(Event::Print(text.to_string())));

    let s = shared.clone();
    engine.register_fn("key_down", move |name: &str| -> ScriptResult<bool> { Ok(s.borrow().buttons.down_keys.contains(&key(name)?)) });
    let s = shared.clone();
    engine.register_fn("key_pressed", move |name: &str| -> ScriptResult<bool> { Ok(s.borrow().buttons.pressed_keys.contains(&key(name)?)) });

    let s = shared.clone();
    engine.register_fn("time", move || s.borrow().time);
    engine.register_fn("random", |from: Dynamic, to: Dynamic| -> ScriptResult<FLOAT> {
        let (from, to) = number(&from).zip(number(&to)).ok_or("random needs two numbers")?;
        Ok(from + macroquad::rand::gen_range(0.0, 1.0) * (to - from))
    });
    let s = shared.clone();
    engine.register_fn("find", move |name: &str| {
        s.borrow().objects.iter().find(|object| object.name == name).map_or(Dynamic::UNIT, Seen::to_script)
    });

    let s = shared.clone();
    engine.register_fn("play_sound", move |file: &str| s.borrow_mut().events.push(sound(file, 1.0)));
    let s = shared.clone();
    engine.register_fn("play_sound", move |file: &str, volume: Dynamic| -> ScriptResult<()> {
        let volume = number(&volume).ok_or("the volume has to be a number")?;
        s.borrow_mut().events.push(sound(file, volume.clamp(0.0, 1.0) as f32));
        Ok(())
    });
    let s = shared.clone();
    engine.register_fn("restart", move || s.borrow_mut().events.push(Event::Restart));
    let s = shared.clone();
    engine.register_fn("open_scene", move |name: ImmutableString| s.borrow_mut().events.push(Event::OpenScene(name.to_string())));
    let s = shared.clone();
    engine.register_fn("remove", move || s.borrow_mut().remove = true);
    engine
}

fn sound(file: &str, volume: f32) -> Event {
    Event::PlaySound(SoundEffect { file: file.to_string(), volume, ..Default::default() })
}

fn key(name: &str) -> ScriptResult<&'static str> {
    let wanted = name.to_lowercase();
    match KEYS.iter().find(|(name, _)| *name == wanted) {
        Some((name, _)) => Ok(name),
        None => Err(format!("there is no key called \"{name}\"").into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::Runtime;
    use crate::scene::{Body, BodyKind, Scene, Trigger};

    const DT: f32 = 1.0 / 60.0;

    // a scene where the first object has this script
    fn play(source: &str, mut object: Object, others: Vec<Object>) -> (Runtime, Vec<Event>) {
        let mut script = object.script.take().unwrap_or_default();
        script.file = "test.rhai".into();
        object.name = "me".into();
        object.script = Some(script);
        let mut objects = vec![object];
        objects.extend(others);
        Runtime::start(&Scene { objects, ..Default::default() }, &Sources::from([("test.rhai".to_string(), source.to_string())]))
    }

    fn run(runtime: &mut Runtime, down: &[&'static str], frames: u32) -> Vec<Event> {
        let buttons = Buttons { down_keys: down.to_vec(), pressed_keys: down.to_vec(), ..Default::default() };
        (0..frames).flat_map(|_| runtime.update(DT, &buttons)).collect()
    }

    fn me(runtime: &Runtime) -> &Object {
        runtime.objects().find(|object| object.name == "me").unwrap()
    }

    fn body(kind: BodyKind) -> Option<Body> {
        Some(Body { kind, gravity: 1.0 })
    }

    fn floor() -> Object {
        Object { name: "floor".into(), y: 100.0, width: 2000.0, height: 20.0, body: body(BodyKind::Fixed), ..Default::default() }
    }

    fn only_error(events: &[Event]) -> &str {
        match events {
            [Event::Error(text)] => text,
            other => panic!("expected one error, got {other:?}"),
        }
    }

    #[test]
    fn keys_move_an_object_without_a_body() {
        let source = "let speed = 200; fn update(dt) { this.vx = 0; if key_down(\"right\") { this.vx = this.speed; } }";
        let (mut runtime, events) = play(source, Object::default(), vec![]);
        assert_eq!(events, vec![]);
        run(&mut runtime, &["right"], 60);
        assert!((me(&runtime).x - 200.0).abs() < 0.1);
        run(&mut runtime, &[], 60);
        assert!((me(&runtime).x - 200.0).abs() < 0.1);
    }

    #[test]
    fn a_body_with_a_script_falls_lands_and_jumps() {
        let source = "fn update(dt) { if this.on_ground && key_pressed(\"space\") { this.vy = -600.0; play_sound(\"jump.wav\"); } }";
        let object = Object { body: body(BodyKind::Moving), ..Default::default() };
        let (mut runtime, _) = play(source, object, vec![floor()]);
        assert_eq!(run(&mut runtime, &[], 60), vec![]);
        assert!((me(&runtime).y - 58.0).abs() < 0.01);
        let events = run(&mut runtime, &["space"], 10);
        assert_eq!(events, vec![Event::PlaySound(SoundEffect { file: "jump.wav".into(), ..Default::default() })]);
        assert!(me(&runtime).y < 0.0);
    }

    #[test]
    fn each_object_has_its_own_values_and_remembers_things() {
        let source = "let speed = 10.0; fn start() { this.home = this.x; } fn update(dt) { this.x = this.home + this.speed; }";
        let mut object = Object { x: 5.0, ..Default::default() };
        let mut script = Script::default();
        script.values.insert("speed".into(), Value::Number(30.0));
        script.values.insert("gone".into(), Value::Number(1.0));
        object.script = Some(script);
        let twin = Object { name: "twin".into(), script: Some(Script { file: "test.rhai".into(), ..Default::default() }), ..Default::default() };
        let (mut runtime, events) = play(source, object, vec![twin]);
        assert_eq!(events, vec![]);
        run(&mut runtime, &[], 2);
        assert_eq!(me(&runtime).x, 35.0);
        assert_eq!(runtime.objects().nth(1).unwrap().x, 10.0);
    }

    #[test]
    fn touch_runs_once_and_can_remove() {
        let source = "fn start() { this.vx = 100; } fn touch(other) { print(other.name); if other.name == \"coin\" { remove(); } }";
        let thing = |name: &str, x| Object { name: name.into(), x, ..Default::default() };
        let (mut runtime, _) = play(source, Object::default(), vec![thing("wall", 100.0), thing("coin", 400.0)]);
        let events = run(&mut runtime, &[], 300);
        assert_eq!(events, vec![Event::Print("wall".into()), Event::Print("coin".into())]);
        assert!(!runtime.objects().any(|object| object.name == "me"));
    }

    #[test]
    fn only_player_scripts_set_off_triggers() {
        for player in [true, false] {
            let object = Object { script: Some(Script { player, ..Default::default() }), ..Default::default() };
            let coin = Object { name: "coin".into(), x: 100.0, trigger: Some(Trigger::Remove), ..Default::default() };
            let (mut runtime, _) = play("fn update(dt) { this.vx = 200; }", object, vec![coin]);
            run(&mut runtime, &[], 60);
            assert_eq!(runtime.objects().count(), if player { 1 } else { 2 });
        }
    }

    #[test]
    fn find_follows_another_object() {
        let source = "fn update(dt) { let p = find(\"target\"); if p != () { this.vx = if p.x > this.x { 60 } else { -60 }; } if find(\"nobody\") != () { restart(); } }";
        let target = Object { name: "target".into(), x: -500.0, ..Default::default() };
        let (mut runtime, _) = play(source, Object::default(), vec![target]);
        assert_eq!(run(&mut runtime, &[], 60), vec![]);
        assert!((me(&runtime).x + 60.0).abs() < 0.1);
    }

    #[test]
    fn a_fixed_body_moves_only_if_its_script_says_so() {
        let object = Object { body: body(BodyKind::Fixed), ..Default::default() };
        let (mut runtime, _) = play("fn start() { this.vx = 50; }", object, vec![floor()]);
        run(&mut runtime, &[], 60);
        assert!((me(&runtime).x - 50.0).abs() < 0.1);
        assert_eq!((me(&runtime).y, runtime.objects().nth(1).unwrap().x), (0.0, 0.0));
    }

    #[test]
    fn restarting_at_the_start_waits_for_the_next_frame() {
        let (mut runtime, events) = play("fn start() { print(\"hi\"); restart(); }", Object::default(), vec![]);
        assert_eq!(events, vec![Event::Print("hi".into())]);
        assert_eq!(run(&mut runtime, &[], 2), vec![Event::Restart]);
    }

    #[test]
    fn mistakes_give_one_clear_error_and_nothing_crashes() {
        for (source, expected) in [
            ("fn update(dt) { this.vx = ; }", "line 1"),
            ("fn update() { }", "update(dt)"),
            ("let x = 5;", "already used"),
            ("let speed = 5; fn update(dt) { this.vx = speed; }", "write this.speed"),
            ("fn update(dt) { this.vx = this.sped; }", "sped"),
            ("fn update(dt) { this.vx = \"fast\"; }", "this.vx has to be a number"),
            ("fn update(dt) { this.x = 0.0 / 0.0; }", "this.x has to be a number"),
            ("fn update(dt) { this = 5; }", "test.rhai"),
            ("fn update(dt) { key_down(\"spcae\"); }", "no key called \"spcae\""),
            ("fn update(dt) { nothing(); }", "nothing"),
            ("fn update(dt) { loop { } }", "never ends"),
            ("fn again() { again(); } fn update(dt) { again(); }", "keeps calling itself"),
            ("fn update(dt) { let a = \"aaaa\"; loop { a += a; } }", "test.rhai"),
        ] {
            let (mut runtime, mut events) = play(source, Object::default(), vec![]);
            events.extend(run(&mut runtime, &[], 5));
            let error = only_error(&events);
            println!("{error}");
            assert!(error.starts_with("test.rhai") && error.contains(expected), "{source}\ngave: {error}");
        }
    }

    #[test]
    fn a_missing_script_gives_one_error_for_all_its_objects() {
        let object = || Object { script: Some(Script { file: "gone.rhai".into(), ..Default::default() }), ..Default::default() };
        let (_, events) = Runtime::start(&Scene { objects: vec![object(), object()], ..Default::default() }, &Sources::new());
        assert!(only_error(&events).contains("gone.rhai"));
    }

    #[test]
    fn settings_are_the_variables_at_the_top_and_survive_saving() {
        let found = settings("a.rhai", "let speed = 1.5; let lives = 3; let on = true; let title = \"hi\"; const G = 9; fn start() { let inside = 1; }").unwrap();
        let expected = [("speed", Value::Number(1.5)), ("lives", Value::Whole(3)), ("on", Value::Switch(true)), ("title", Value::Text("hi".into()))];
        assert_eq!(found, expected.map(|(name, value)| (name.to_string(), value)));

        let mut script = Script { file: "a.rhai".into(), player: true, ..Default::default() };
        script.values = found.into_iter().collect();
        script.values.insert("round".into(), Value::Number(2.0));
        let scene = Scene { objects: vec![Object { script: Some(script), ..Default::default() }], ..Default::default() };
        assert_eq!(Scene::from_json(&scene.to_json().unwrap()), Ok(scene));
        assert!(Scene::from_json("{\"objects\": [{\"name\": \"old\"}]}").unwrap().objects[0].script.is_none());
    }

    #[test]
    fn many_scripts_are_fast_enough() {
        let source = "let speed = 50.0; fn start() { this.home = this.x; this.vx = this.speed; } fn update(dt) { if this.x > this.home + 100.0 { this.vx = -this.speed; } if this.x < this.home - 100.0 { this.vx = this.speed; } }";
        let others = (0..99).map(|i| Object { name: format!("{i}"), x: i as f32 * 200.0, script: Some(Script { file: "test.rhai".into(), ..Default::default() }), ..Default::default() }).collect();
        let (mut runtime, _) = play(source, Object::default(), others);
        let begin = std::time::Instant::now();
        run(&mut runtime, &[], 120);
        println!("100 scripts: {:?} per frame", begin.elapsed() / 120);
    }
}
