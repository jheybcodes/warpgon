use crate::collision;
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

    // adds an entity and returns its id, reusing the place of a removed one if it can
    pub fn spawn(&mut self, entity:Entity)-> usize{
        if let Some(id) = self.entities.iter().position(|e| !e.alive){
            self.entities[id] = entity;
            return id;
        }
        self.entities.push(entity);
        self.entities.len()-1
    }

    pub fn entity_mut(&mut self, id:usize)->Option<&mut Entity>{
        self.entities.get_mut(id).filter(|e| e.alive)
    }

    pub fn entity(&self, id:usize)->Option<&Entity>{
        self.entities.get(id).filter(|e| e.alive)
    }

    // removes an entity; other ids stay the same. Don't use this id afterwards
    pub fn despawn(&mut self, id:usize){
        if let Some(entity) = self.entities.get_mut(id){
            entity.alive = false;
        }
    }

    // moves every entity, then pushes the ones that aren't solid out of the solid ones
    pub fn update(&mut self, dt:f32){
        for entity in &mut self.entities{
            if !entity.alive{
                continue;
            }
            if entity.solid{
                entity.update(dt); // no gravity: it stays still unless something gives it a speed
                continue;
            }
            entity.on_ground = false; // push_out sets it again if we land
            entity.vy += self.gravity * entity.gravity_scale * dt;
            entity.update(dt);
        }

        for i in 0..self.entities.len(){
            for j in 0..self.entities.len(){
                if self.entities[i].solid || !self.entities[j].solid{
                    continue;
                }
                if !self.entities[i].alive || !self.entities[j].alive{
                    continue;
                }
                // borrow two different entities from the list at the same time
                if let Ok([mover, wall]) = self.entities.get_disjoint_mut([i, j]){
                    collision::push_out(mover, wall);
                }
            }
        }
    }

    // draws every entity
    pub fn draw(&self){
        for entity in &self.entities{
            if entity.alive{
                graphics::draw(entity);
            }
        }
    }
}
