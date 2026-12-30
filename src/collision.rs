use crate::entity::Entity;

// true if the two rectangles are touching each other's space
pub fn overlaps(a: &Entity, b: &Entity) -> bool {
    a.x < b.x + b.width
        && a.x + a.width > b.x
        && a.y < b.y + b.height
        && a.y + a.height > b.y
}
