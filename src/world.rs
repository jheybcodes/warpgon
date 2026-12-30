use crate::entity::Entity;
use crate::graphics;

pub struct World{
    pub entities:Vec<Entity>,
    pub gravity:f32,
}
impl World{

    pub fn new()->Self{
        Self{entities:Vec::new(),gravity:0.0}
    }

    pub fn spawn(&mut self, entity:Entity)-> usize{
        self.entities.push(entity);
        self.entities.len()-1
    }

    pub fn entity_mut(&mut self, id:usize)->Option<&mut Entity>{
        self.entities.get_mut(id)
    }

    // moves every entity, with gravity pulling it down
    pub fn update(&mut self, dt:f32){
        for entity in &mut self.entities{
            entity.vy += self.gravity * dt;
            entity.update(dt);
        }
    }

    // draws every entity
    pub fn draw(&self){
        for entity in &self.entities{
            graphics::draw(entity);
        }
    }
}
