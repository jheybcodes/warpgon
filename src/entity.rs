use macroquad::prelude::*;

// creating Entity type (struct)
pub struct Entity{
    pub x:f32, //pos x
    pub y:f32, //pos y
    pub vx:f32, //velocity x
    pub vy:f32, //velocity y
    pub width:f32,
    pub height:f32,
    pub color:Color,
}

impl Entity{
    // Self is a keyword referring to the main struct Entity
    pub fn new(x:f32, y:f32, width:f32, height:f32)->Self{
        Self {x,y,vx: 0.0, vy: 0.0, width, height, color: GREEN}
    }

    // & means borrow - it borrows the instance rather than take
    // dt for delta time
        pub fn update(&mut self, dt:f32) {
            self.x += self.vx * dt;
            self.y += self.vy * dt;
    }
}