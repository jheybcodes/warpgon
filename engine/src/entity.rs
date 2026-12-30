use macroquad::prelude::*;

// creating Entity type (struct)
pub struct Entity{
    pub x:f32, //pos x
    pub y:f32, //pos y
    pub vx:f32, //velocity x
    pub vy:f32, //velocity y
    pub width:f32,
    pub height:f32,
    pub gravity_scale:f32, //1.0 is normal gravity, 0.0 floats
    pub color:Color,
    pub solid:bool, //true for ground and walls: never moves, blocks others
    pub on_ground:bool, //true while standing on something solid
    pub alive:bool, //false once removed from the world
    pub texture:Option<Texture2D>, //image to draw, or None for a colored box
}

impl Entity{
    // Self is a keyword referring to the main struct Entity
    pub fn new(x:f32, y:f32, width:f32, height:f32)->Self{
        Self {
            x,y,vx: 0.0, vy: 0.0, width, height,
            gravity_scale: 1.0, color: GREEN, solid: false, on_ground: false, alive: true, texture: None,
        }
    }

    // & means borrow - it borrows the instance rather than take
    // dt for delta time
        pub fn update(&mut self, dt:f32) {
            self.x += self.vx * dt;
            self.y += self.vy * dt;
    }
}