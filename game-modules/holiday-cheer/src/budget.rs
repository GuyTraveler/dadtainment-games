//! The phone budget, tested: every mini-game's camera (and each half of a
//! split) counts the triangles of the pieces it has in view (bounding
//! spheres against the view's frustum, as the engine culls per node; an
//! instance group counts whole if any of it shows). Each view must stay
//! under ~100k scene triangles, the other 3D games' budget.
//!
//! The engine's avatars are counted at AVATAR_TRIS each on top (an
//! allowance; they're the engine's, baked once per player).

#[cfg(test)]
mod tests {
    use dadtainment_sdk::Ctx;
    use dadtainment_sdk::scene3d::{Camera3, Vec3};

    use crate::common::cam;
    use crate::quality::TIERS;
    use crate::world::{Piece, Set, World};
    use crate::{decor, fight, sled, snowman};

    /// The most scene triangles one view may draw.
    const BUDGET: usize = 100_000;
    /// The engine's sculpted avatar, counted per player in view.
    const AVATAR_TRIS: usize = 12_000;
    /// Beyond this the fog has the view (m): nothing past it counts.
    const FOG_FAR: f32 = 320.0;

    fn visible(c: &Camera3, aspect: f32, p: &Piece) -> bool {
        if p.radius > 1e5 {
            return true;
        }
        let v = c.rot.inverse() * (p.centre - c.pos);
        let d = -v.z;
        if d + p.radius < c.near || d - p.radius > FOG_FAR {
            return false;
        }
        let ty = (c.fov_y_deg.to_radians() * 0.5).tan();
        let tx = ty * aspect;
        v.x.abs() <= d * tx + p.radius * (1.0 + tx * tx).sqrt()
            && v.y.abs() <= d * ty + p.radius * (1.0 + ty * ty).sqrt()
    }

    fn count(pieces: &[Piece], sets: &[Set], c: &Camera3, aspect: f32) -> usize {
        pieces
            .iter()
            .filter(|p| sets.contains(&p.set) && visible(c, aspect, p))
            .map(|p| p.tris)
            .sum()
    }

    struct All {
        pieces: Vec<Piece>,
        course: sled::Course,
    }

    fn all() -> All {
        let mut ctx = Ctx::new();
        let w = World::spawn(&mut ctx, TIERS[0]);
        let course = sled::Course::new();
        let mut pieces = w.pieces.clone();
        pieces.extend(fight::pieces());
        pieces.extend(decor::pieces());
        pieces.extend(snowman::pieces());
        pieces.extend(sled::pieces(&course));
        All { pieces, course }
    }

    fn check(name: &str, n: usize, players: usize) {
        println!(
            "{name:<40} {:>7} scene + {:>6} avatars = {:>7}",
            n,
            players * AVATAR_TRIS,
            n + players * AVATAR_TRIS
        );
        assert!(
            n < BUDGET,
            "{name}: {n} scene triangles in view (budget {BUDGET})"
        );
    }

    #[test]
    fn what_the_pieces_cost() {
        let a = all();
        let mut by: Vec<(&str, usize, usize)> = Vec::new();
        for p in &a.pieces {
            match by.iter_mut().find(|b| b.0 == p.name) {
                Some(b) => {
                    b.1 += p.tris;
                    b.2 += 1;
                }
                None => by.push((p.name, p.tris, 1)),
            }
        }
        by.sort_by_key(|b| std::cmp::Reverse(b.1));
        for (name, tris, n) in by {
            println!("{name:<20} {tris:>8} triangles in {n} piece(s)");
        }
    }

    #[test]
    fn every_view_of_every_mini_game_fits_the_phone_budget() {
        let a = all();
        let full = 16.0 / 9.0;
        let half = full * 0.5;
        let square = [Set::Always, Set::Village, Set::Forest, Set::TreeDone];
        // The title's drifting camera.
        check(
            "title",
            count(
                &a.pieces,
                &square,
                &cam(Vec3::new(4.0, 3.0, 9.0), Vec3::new(0.0, 3.0, -11.0), 50.0),
                full,
            ),
            2,
        );
        // The snowball fight: alone (full screen) and each half of a split.
        let mut sets = square.to_vec();
        sets.push(Set::Fight);
        for x in [-1.2f32, 0.0, 1.2] {
            check(
                &format!("fight alone (x {x})"),
                count(&a.pieces, &sets, &fight::side_camera(0, x), full),
                1,
            );
            for side in 0..2 {
                check(
                    &format!("fight split, side {side} (x {x})"),
                    count(&a.pieces, &sets, &fight::side_camera(side, x), half),
                    2,
                );
            }
        }
        // Decorating, and its finale.
        let sets = vec![Set::Always, Set::Village, Set::Forest, Set::Decorating];
        check(
            "tree",
            count(&a.pieces, &sets, &decor::camera(false), full),
            2,
        );
        check(
            "tree finale",
            count(&a.pieces, &sets, &decor::camera(true), full),
            2,
        );
        // Snowmen.
        let mut sets = square.to_vec();
        sets.push(Set::Snowmen);
        check(
            "snowmen",
            count(&a.pieces, &sets, &snowman::camera(false), full),
            2,
        );
        check(
            "snowmen alive",
            count(&a.pieces, &sets, &snowman::camera(true), full),
            2,
        );
        // The hill, every 10 m: the stretches near the camera, the village
        // near the end; shared and split.
        let mut worst = (0, 0.0);
        let mut s = 0.0;
        while s <= sled::LENGTH + 4.0 {
            let mut sets = vec![Set::Always, Set::Sled];
            for c in 0..sled::CHUNKS {
                let (lo, hi) = (c as f32 * sled::CHUNK, (c + 1) as f32 * sled::CHUNK);
                if hi > s - sled::SHOW_BEHIND && lo < s + sled::SHOW_AHEAD {
                    sets.push(Set::Hill(c));
                }
            }
            if s > sled::VILLAGE_FROM {
                sets.push(Set::Village);
                sets.push(Set::TreeDone);
            }
            for (aspect, x) in [(full, 0.0f32), (half, -3.0), (half, 3.0)] {
                let c = sled::chase_camera(&a.course, s, x, 0.0);
                let n = count(&a.pieces, &sets, &c, aspect);
                if n > worst.0 {
                    worst = (n, s);
                }
                assert!(n < BUDGET, "sled at {s} m (x {x}): {n}");
            }
            s += 10.0;
        }
        check(&format!("sled, worst (at {:.0} m)", worst.1), worst.0, 2);
    }
}
