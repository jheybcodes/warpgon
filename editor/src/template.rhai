// Settings. They show up in the Inspector, so every object can have its own.
let speed = 200.0;

// runs once, when the game starts
fn start() {
}

// runs on every frame. dt is the time since the last one, in seconds
fn update(dt) {
    this.vx = 0.0;
    if key_down("left") { this.vx = -this.speed; }
    if key_down("right") { this.vx = this.speed; }
}

// runs when this object starts touching another one
fn touch(other) {
}

// `this` is the object the script is on:
//   this.x  this.y                its center, in pixels. y goes down
//   this.vx  this.vy              its speed, in pixels per second
//   this.width  this.height
//   this.visible                  true or false
//   this.on_ground                true while a Moving body stands on something
//   this.name
//   this.anything = 5             remembers a value of your own
//
// What scripts can do:
//   key_down("left")              true while a key is held
//   key_pressed("space")          true only when it goes down
//   play_sound("jump.wav")        or play_sound("jump.wav", 0.5) for half volume
//   find("Player")                another object: x, y, vx, vy, width, height, name.
//                                 Gives () if there isn't one
//   remove()                      removes this object
//   restart()                     restarts the scene
//   open_scene("level 2")
//   time()                        seconds since the scene started
//   random(1, 10)
//   print(this.x)                 shows a value in the Console
