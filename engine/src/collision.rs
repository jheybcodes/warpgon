use crate::entity::Entity;

// true if the two rectangles are touching each other's space
pub fn overlaps(a: &Entity, b: &Entity) -> bool {
    a.x < b.x + b.width
        && a.x + a.width > b.x
        && a.y < b.y + b.height
        && a.y + a.height > b.y
}

// if mover is inside wall, push it back out the shortest way and stop it
pub fn push_out(mover: &mut Entity, wall: &Entity) {
    if !overlaps(mover, wall) {
        return;
    }

    // how far mover would have to go to get out in each direction
    let up = mover.y + mover.height - wall.y;
    let down = wall.y + wall.height - mover.y;
    let left = mover.x + mover.width - wall.x;
    let right = wall.x + wall.width - mover.x;

    let shortest = up.min(down).min(left).min(right);

    if shortest == up {
        // landed on top
        mover.y -= up;
        mover.on_ground = mover.vy >= 0.0;
        mover.vy = mover.vy.min(0.0);
    } else if shortest == down {
        // hit its head from below
        mover.y += down;
        mover.vy = mover.vy.max(0.0);
    } else if shortest == left {
        // hit the wall's left side
        mover.x -= left;
        mover.vx = mover.vx.min(0.0);
    } else {
        // hit the wall's right side
        mover.x += right;
        mover.vx = mover.vx.max(0.0);
    }
}
