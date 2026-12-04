//! The levels: four places gone grey, picked on the title's carousel.
//! Each is built in the same frame (the players on the plaza at z = 4, a
//! main building facing them at z = -8, one either side, a background), so
//! the camera, the throws and the timings work alike everywhere.

use crate::town::Town;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Square,
    Harbour,
    Park,
    Castle,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Square, Kind::Harbour, Kind::Park, Kind::Castle];

    pub fn index(self) -> usize {
        Kind::ALL.iter().position(|&k| k == self).unwrap_or(0)
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Square => "Town Square",
            Kind::Harbour => "Sunny Harbour",
            Kind::Park => "Playground Park",
            Kind::Castle => "Castle Courtyard",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Kind::Square => "The fountain, the bakery, the cafe",
            Kind::Harbour => "Boats, a lighthouse, ice cream",
            Kind::Park => "A play fort, swings, a merry-go-round",
            Kind::Castle => "A castle gate, banners, a fountain",
        }
    }

    /// The start option `level=...` (and the card art's name).
    pub fn arg(self) -> &'static str {
        match self {
            Kind::Square => "square",
            Kind::Harbour => "harbour",
            Kind::Park => "park",
            Kind::Castle => "castle",
        }
    }

    pub fn from_arg(s: &str) -> Option<Kind> {
        Kind::ALL.iter().copied().find(|k| k.arg() == s)
    }

    pub fn card_image(self) -> &'static str {
        match self {
            Kind::Square => "cards/square.jpg",
            Kind::Harbour => "cards/harbour.jpg",
            Kind::Park => "cards/park.jpg",
            Kind::Castle => "cards/castle.jpg",
        }
    }

    /// The cheer when the whole place has its colour back.
    pub fn done_line(self) -> &'static str {
        match self {
            Kind::Square => "The whole town is in colour!",
            Kind::Harbour => "The whole harbour is in colour!",
            Kind::Park => "The whole park is in colour!",
            Kind::Castle => "The whole castle is in colour!",
        }
    }

    /// How much more of it a squad paints than the usual goal (pace.rs): a
    /// level with smaller walls goes quicker, so it asks a little more.
    pub fn goal_scale(self) -> f32 {
        match self {
            Kind::Park => 1.1,
            _ => 1.0,
        }
    }

    /// Builds it (surfaces unpacked: pack them, then `finish` the chunks).
    pub fn build(self) -> Town {
        match self {
            Kind::Square => crate::town::square(),
            Kind::Harbour => crate::harbour::build(),
            Kind::Park => crate::park::build(),
            Kind::Castle => crate::castle::build(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::{REGION_FOUNTAIN, pack};
    use crate::town::flower_cluster;

    #[test]
    fn every_level_has_a_name_a_blurb_an_arg_and_a_card() {
        for k in Kind::ALL {
            assert!(!k.name().is_empty() && !k.blurb().is_empty() && !k.done_line().is_empty());
            assert_eq!(Kind::from_arg(k.arg()), Some(k));
            let card = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("assets")
                .join(k.card_image());
            assert!(
                card.exists(),
                "{} has no card art ({})",
                k.name(),
                card.display()
            );
        }
        assert_eq!(Kind::from_arg("moon"), None);
    }

    #[test]
    fn every_level_fits_the_phone_budget() {
        // Phone plan (proposal round 2): ~120k triangles a frame at 720p.
        // The static town gets ~100k of it (its moving parts too), the
        // comic ink hull ~25k; the avatars, flowers, balloons and droplets
        // the rest.
        for k in Kind::ALL {
            let town = k.build();
            let movers: usize = town.movers.iter().map(|m| m.b.tri_count()).sum();
            let tris: usize = town
                .chunks
                .iter()
                .map(|(_, b)| b.tri_count())
                .sum::<usize>()
                + movers;
            let ink: usize = town
                .chunks
                .iter()
                .map(|(_, b)| b.ink_tri_count())
                .sum::<usize>()
                + town
                    .movers
                    .iter()
                    .map(|m| m.b.ink_tri_count())
                    .sum::<usize>();
            let flower = flower_cluster(&town.pal, 1, 0).tri_count() * town.flowers.len();
            println!(
                "{}: town {tris} tris (movers {movers}), ink hull {ink}, flowers {flower} ({} clusters)",
                k.name(),
                town.flowers.len()
            );
            for (name, b) in &town.chunks {
                println!("  {name}: {}", b.tri_count());
            }
            assert!(tris < 100_000, "{}: static town {tris} triangles", k.name());
            assert!(ink < 25_000, "{}: ink hull {ink} triangles", k.name());
            assert!(flower < 8_000, "{}: flowers {flower} triangles", k.name());
            // The low-detail background (Medium and Low tiers) is much cheaper.
            let full = town
                .chunks
                .iter()
                .find(|(n, _)| *n == "houses")
                .map(|(_, b)| b.tri_count())
                .unwrap_or(0);
            let lod = town.houses_lod.tri_count();
            println!("  houses lod: {lod}");
            assert!(lod * 2 < full, "{}: houses lod {lod} vs {full}", k.name());
        }
    }

    #[test]
    fn every_level_has_the_chunks_the_tiers_expect() {
        for k in Kind::ALL {
            let town = k.build();
            let names: Vec<&str> = town.chunks.iter().map(|(n, _)| *n).collect();
            assert_eq!(
                names,
                ["ground", "hall", "shops", "houses", "plaza", "bunting"],
                "{}",
                k.name()
            );
            assert_eq!(town.surfaces[0].name, "ground", "{}", k.name());
        }
    }

    #[test]
    fn every_levels_surfaces_fit_the_atlas_and_the_meter_counts_whats_reachable() {
        for k in Kind::ALL {
            let mut town = k.build();
            let used = pack(&mut town.surfaces);
            assert!(used < 0.6, "{}: atlas {used}", k.name());
            // The main building's front, the two either side and the plaza.
            let walls = town
                .surfaces
                .iter()
                .filter(|s| s.meter && s.vertical && s.n.z > 0.3)
                .count();
            assert!(walls >= 3, "{}: {walls} walls count", k.name());
            assert!(
                town.regions.iter().any(|p| p.counts && p.surf == 0),
                "{}: the plaza counts",
                k.name()
            );
            // Nothing that counts faces away from the players.
            for s in town.surfaces.iter().filter(|s| s.meter) {
                assert!(
                    s.n.z > 0.2 || s.n.y > 0.9,
                    "{}: {} faces away",
                    k.name(),
                    s.name
                );
            }
        }
    }

    #[test]
    fn every_landmark_has_somewhere_to_wake_and_its_own_id() {
        for k in Kind::ALL {
            let town = k.build();
            assert!(town.landmarks.len() >= 5, "{}", k.name());
            let mut ids: Vec<u32> = town.landmarks.iter().map(|l| l.id).collect();
            ids.sort_unstable();
            ids.dedup();
            assert_eq!(
                ids.len(),
                town.landmarks.len(),
                "{}: one landmark per id",
                k.name()
            );
            for l in &town.landmarks {
                assert!(
                    l.id >= 1 && l.id <= 6,
                    "{}: landmark ids 1-6 (7 is the town, 8 always lit)",
                    k.name()
                );
                assert!(l.threshold > 0.0 && l.threshold < 1.0);
                for r in &l.regions {
                    let known = (*r as usize) < town.surfaces.len()
                        || town.regions.iter().any(|p| p.region == *r)
                        || *r == REGION_FOUNTAIN;
                    assert!(
                        known,
                        "{}: {} wakes on an unknown region {r}",
                        k.name(),
                        l.msg
                    );
                }
            }
            for m in &town.movers {
                assert!(
                    town.landmarks.iter().any(|l| l.id == m.lm),
                    "{}: a mover on landmark {} that never wakes",
                    k.name(),
                    m.lm
                );
            }
        }
    }
}
