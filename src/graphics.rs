use macroquad::prelude::*;
use crate::entity::Entity;

pub fn draw(entity:&Entity){
    draw_rectangle(entity.x, entity.y,entity.width, entity.height, entity.color);
}