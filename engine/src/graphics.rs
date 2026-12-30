use macroquad::prelude::*;
use crate::assets::Assets;
use crate::entity::Entity;
use crate::scene::Object;

// draws the entity's image if it has one, otherwise a colored box
pub fn draw(entity:&Entity){
    match &entity.texture{
        Some(texture) => draw_texture_ex(
            texture,
            entity.x,
            entity.y,
            WHITE,
            DrawTextureParams{
                dest_size: Some(vec2(entity.width, entity.height)),
                ..Default::default()
            },
        ),
        None => draw_rectangle(entity.x, entity.y, entity.width, entity.height, entity.color),
    }
}

pub fn text(message:&str, x:f32, y:f32, size:f32, color:Color){
    draw_text(message, x, y, size, color);
}

// draws a scene object: its picture (or the current frame of its animation), or its color
pub fn object(object:&Object, time:f32, flipped:bool, assets:&Assets){
    let (x, y) = (object.x - object.width / 2.0, object.y - object.height / 2.0);

    if let Some([r, g, b, a]) = object.color{
        draw_rectangle(x, y, object.width, object.height, Color::from_rgba(r, g, b, a));
    }

    let Some(sprite) = &object.sprite else { return };
    let Some(texture) = assets.texture(&sprite.image) else {
        if !sprite.image.is_empty(){
            // the picture is missing: make that easy to see
            draw_rectangle(x, y, object.width, object.height, MAGENTA);
        }
        return;
    };
    let (columns, rows) = (sprite.columns.max(1), sprite.rows.max(1));
    let step = (time * sprite.speed.max(0.0)) as u32 % sprite.frames.max(1);
    let frame = (sprite.first + step) % (columns * rows);
    let (width, height) = (texture.width() / columns as f32, texture.height() / rows as f32);
    draw_texture_ex(
        &texture,
        x,
        y,
        WHITE,
        DrawTextureParams{
            dest_size: Some(vec2(object.width, object.height)),
            source: Some(Rect::new((frame % columns) as f32 * width, (frame / columns) as f32 * height, width, height)),
            flip_x: sprite.flip != flipped,
            ..Default::default()
        },
    );
}
