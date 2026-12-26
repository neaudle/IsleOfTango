//! The old loading ramp at the top of the beach below Lantern Bay: a strip
//! of steel landing mat running off the road and a curved deck on rusted
//! girders and driftwood trestles, left from when stores were run down onto
//! barges. It ends in the air a man's height above the sand, and everybody
//! has looked at it.
//!
//! It is ground like any other. `over` is the deck's height where there is
//! deck, and the delivery bot's wheels, loose cargo and spilled food stand on
//! it; nothing here knows about jumping. What a bot does off the end is
//! `rover::air`, and the stake somebody drives in where the longest jump
//! they saw came down is `sim_core::bot_jump`.
use crate::infra::Soup;
use crate::{Feed, scene::color};
use bevy::prelude::*;
use std::sync::OnceLock;

/// The deck, foot to lip, and how high the lip stands over the foot.
pub const LENGTH: f32 = 7.;
pub const RISE: f32 = 1.5;
/// Half the width of the deck and of the mat.
const HALF: f32 = 1.7;
/// Landing mat laid on the ground from the road to the foot.
const STRIP: f32 = 16.;
/// One plank of mat, and the gap to the next.
const PLANK: f32 = 0.38;
/// The trestle posts, out from the centre line.
const POST: f32 = HALF - 0.3;

const RUST: u32 = 0x6e4630;
const RUST_PALE: u32 = 0x8f6242;
const RUST_DARK: u32 = 0x4a3226;
const ZINC: u32 = 0x8a8c86;
const HOLE: u32 = 0x2b2622;
const TIMBER: u32 = 0x8b8578;
const TIMBER_DARK: u32 = 0x6b665b;
const CONCRETE: u32 = 0x9a968c;
const PAINT: u32 = 0xc7a23c;
const DRUM: u32 = 0x4f6f78;
const RAG: u32 = 0xe2742c;

fn rgb(c: u32) -> [f32; 4] {
    color(c).to_linear().to_f32_array()
}

/// A small fixed scatter in [0, 1).
fn jitter(k: u32) -> f32 {
    let x = k.wrapping_mul(0x9e37_79b9) ^ 0x85eb_ca6b;
    let x = (x ^ (x >> 15)).wrapping_mul(0x2c1b_3c6d);
    (x ^ (x >> 13)) as f32 / u32::MAX as f32
}

/// Where the ramp stands: the middle of its foot on the ground, and the
/// level way it points.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub foot: Vec3,
    pub dir: Vec3,
}

impl Site {
    fn side(&self) -> Vec3 {
        self.dir.cross(Vec3::Y)
    }

    /// Metres along the ramp from its foot, and across from its centre line.
    fn local(&self, p: Vec3) -> (f32, f32) {
        let d = (p - self.foot).with_y(0.);
        (d.dot(self.dir), d.dot(self.side()))
    }

    /// The deck's height `s` metres up from the foot.
    fn deck(&self, s: f32) -> f32 {
        let u = (s / LENGTH).clamp(0., 1.);
        self.foot.y + RISE * u * u
    }

    /// A point on the centre line, or `t` metres to one side of it.
    fn at(&self, s: f32, t: f32) -> Vec3 {
        (self.foot + self.dir * s + self.side() * t).with_y(self.deck(s))
    }

    /// The middle of the lip.
    pub fn lip(&self) -> Vec3 {
        self.at(LENGTH, 0.)
    }

    /// Whether wheels here are on steel: the mat or the deck.
    pub fn steel(&self, p: Vec3) -> bool {
        let (s, t) = self.local(p);
        (-STRIP..=LENGTH).contains(&s) && t.abs() <= HALF
    }

    /// The deck under `p`, where it stands above the ground there.
    fn deck_at(&self, p: Vec3) -> Option<f32> {
        let (s, t) = self.local(p);
        ((0. ..=LENGTH).contains(&s) && t.abs() <= HALF).then(|| self.deck(s))
    }
}

static SITE: OnceLock<Option<Site>> = OnceLock::new();

/// The ramp, if this island has the beach it stands on.
pub fn site(feed: &Feed) -> Option<Site> {
    *SITE.get_or_init(|| {
        let room = feed.data.rooms.iter().find(|r| r.key == "bay-ferry")?;
        let c = crate::scene::center(room);
        let (x, z) = (c.x + 60., c.z - 14.);
        let y = crate::terrain::surface(&feed.ground, x as f64, z as f64) as f32;
        (y > crate::water::LEVEL + 1.).then_some(Site { foot: Vec3::new(x, y, z), dir: Vec3::Z })
    })
}

/// What stands on the ground at `p` stands on the deck where there is one.
pub fn over(feed: &Feed, p: Vec3) -> Vec3 {
    match site(feed).and_then(|s| s.deck_at(p)) {
        Some(deck) => p.with_y(p.y.max(deck)),
        None => p,
    }
}

/// Whether wheels at `p` are on the ramp's steel, which rolls like a road.
pub fn steel(feed: &Feed, p: Vec3) -> bool {
    site(feed).is_some_and(|s| s.steel(p))
}

/// Whether `p` is on the ramp or the mat leading to it, or within `near`
/// metres of them.
pub fn near(feed: &Feed, p: Vec3, near: f32) -> bool {
    site(feed).is_some_and(|s| {
        let (along, across) = s.local(p);
        (-STRIP - near..=LENGTH + near).contains(&along) && across.abs() <= HALF + near
    })
}

/// The stake at the longest jump anyone has seen.
#[derive(Component)]
pub struct Stake;

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(site) = site(&feed) else { return };
    let material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.9,
        ..default()
    });
    let ground = |p: Vec3| p.with_y(crate::terrain::surface(&feed.ground, p.x as f64, p.z as f64) as f32);
    let flat = |s: f32, t: f32| ground(site.foot + site.dir * s + site.side() * t);
    let mut soup = Soup::default();
    let turn = Quat::from_rotation_arc(Vec3::Z, site.dir);
    let plank_tint = |k: u32| match (jitter(k) * 10.) as u32 {
        0..=3 => RUST,
        4..=6 => RUST_PALE,
        7 => ZINC,
        _ => RUST_DARK,
    };

    // The mat: planks across the way, laid on the turf. A few are gone and
    // a few have walked sideways.
    let n = (STRIP / PLANK) as u32;
    for k in 0..n {
        let s0 = -STRIP + k as f32 * PLANK;
        if jitter(k * 3 + 1) < 0.1 && k > 1 && k + 2 < n {
            continue;
        }
        let shift = (jitter(k * 7 + 2) - 0.5) * 0.22;
        let lift = Vec3::Y * 0.035;
        let (a, b) = (s0 + 0.01, s0 + PLANK - 0.02);
        soup.quad(
            [
                flat(a, -HALF + shift) + lift,
                flat(b, -HALF + shift) + lift,
                flat(b, HALF + shift) + lift,
                flat(a, HALF + shift) + lift,
            ],
            rgb(plank_tint(k)),
        );
        // The punched holes down the middle of each plank.
        for h in 0..11 {
            let t = (h as f32 - 5.) * 0.3 + shift;
            let m = (a + b) * 0.5;
            let lift = Vec3::Y * 0.042;
            soup.quad(
                [
                    flat(m - 0.05, t - 0.05) + lift,
                    flat(m + 0.05, t - 0.05) + lift,
                    flat(m + 0.05, t + 0.05) + lift,
                    flat(m - 0.05, t + 0.05) + lift,
                ],
                rgb(HOLE),
            );
        }
    }

    // The deck: the same planks, bolted across three girders.
    let n = (LENGTH / PLANK).ceil() as u32;
    let step = LENGTH / n as f32;
    for k in 0..n {
        let (s0, s1) = (k as f32 * step, (k + 1) as f32 * step);
        let (a, b) = (site.at(s0 + 0.01, 0.), site.at(s1 - 0.02, 0.));
        let along = (b - a).normalize();
        let rot = Quat::from_rotation_arc(Vec3::Z, along);
        let mid = (a + b) * 0.5 - rot * Vec3::Y * 0.02;
        soup.boxed(mid, Vec3::new(HALF, 0.02, (b - a).length() * 0.5), rot, rgb(plank_tint(k + 40)));
        for h in 0..11 {
            let t = (h as f32 - 5.) * 0.3;
            let c = (a + b) * 0.5 + site.side() * t + rot * Vec3::Y * 0.004;
            soup.boxed(c, Vec3::new(0.05, 0.002, 0.05), rot, rgb(HOLE));
        }
        // Girders and the low kerb angles that kept a wheel on.
        for t in [-HALF + 0.45, 0., HALF - 0.45] {
            let under = site.side() * t - Vec3::Y * 0.13;
            soup.beam(site.at(s0, 0.) + under, site.at(s1, 0.) + under, 0.075, rgb(RUST_DARK));
        }
        for t in [-HALF + 0.04, HALF - 0.04] {
            let up = site.side() * t + Vec3::Y * 0.05;
            soup.beam(site.at(s0, 0.) + up, site.at(s1, 0.) + up, 0.035, rgb(RUST));
        }
    }

    // Trestles: driftwood posts under a cap, braced where they are tall.
    for (i, s) in [0.34_f32, 0.5, 0.66, 0.82, 0.96].into_iter().map(|u| u * LENGTH).enumerate() {
        let top = site.deck(s) - 0.21;
        let foot = |t: f32| {
            let g = flat(s, t);
            g - Vec3::Y * 0.3
        };
        let head = |t: f32| flat(s, t).with_y(top);
        if top - flat(s, 0.).y < 0.12 {
            continue;
        }
        soup.beam(head(-POST - 0.2) - Vec3::Y * 0.07, head(POST + 0.2) - Vec3::Y * 0.07, 0.07, rgb(TIMBER_DARK));
        for t in [-POST, POST] {
            let lean = site.side() * (t.signum() * 0.1);
            soup.beam(foot(t) + lean, head(t) - Vec3::Y * 0.14, 0.065, rgb(if i % 2 == 0 { TIMBER } else { TIMBER_DARK }));
        }
        if top - flat(s, 0.).y > 0.5 {
            soup.beam(foot(-POST) + Vec3::Y * 0.4, head(POST) - Vec3::Y * 0.2, 0.022, rgb(RUST));
            soup.beam(foot(POST) + Vec3::Y * 0.4, head(-POST) - Vec3::Y * 0.2, 0.022, rgb(RUST_PALE));
        }
    }
    // A raking shore each side from the last trestle back to the ground.
    for t in [-POST - 0.12, POST + 0.12] {
        let (low, high) = (LENGTH * 0.5, LENGTH * 0.94);
        let a = flat(low, t) - Vec3::Y * 0.2;
        let b = flat(high, t).with_y(site.deck(high) - 0.3);
        soup.beam(a, b, 0.05, rgb(TIMBER));
    }

    // The sill at the foot, and what is left of the paint on the lip.
    let sill = flat(-0.12, 0.);
    soup.boxed(sill + Vec3::Y * 0.01, Vec3::new(HALF + 0.15, 0.07, 0.16), turn, rgb(CONCRETE));
    let lip = site.lip();
    let pitch = Quat::from_rotation_arc(Vec3::Z, (site.at(LENGTH, 0.) - site.at(LENGTH - 0.3, 0.)).normalize());
    for k in 0..10 {
        let t = (k as f32 - 4.5) * (HALF * 2. / 10.);
        let tint = if k % 2 == 0 && jitter(k + 90) > 0.25 { PAINT } else { RUST_DARK };
        soup.boxed(
            lip + site.side() * t + pitch * Vec3::new(0., -0.06, 0.03),
            Vec3::new(HALF / 10., 0.08, 0.03),
            pitch,
            rgb(tint),
        );
    }

    // What collects beside a thing nobody uses: two drums and spare planks.
    let d0 = flat(1.4, -HALF - 0.8);
    soup.drum(d0 - Vec3::Y * 0.05, 0.29, 0.9, rgb(DRUM));
    soup.drum(d0 + Vec3::Y * 0.84, 0.3, 0.03, rgb(RUST_DARK));
    let d1 = flat(2.1, -HALF - 1.05);
    soup.drum(d1 - Vec3::Y * 0.05, 0.29, 0.88, rgb(RUST));
    for k in 0..4 {
        let base = flat(0.6, HALF + 0.7 + k as f32 * 0.02) + Vec3::Y * (0.04 + k as f32 * 0.05);
        let skew = Quat::from_rotation_y((jitter(k + 70) - 0.5) * 0.25);
        soup.boxed(base, Vec3::new(0.19, 0.02, 1.5), turn * skew, rgb(plank_tint(k + 80)));
    }

    // The pole at the lip that once carried a lamp for the barges. It
    // carries a rag now, and tells a driver which way the wind is.
    let pole = flat(LENGTH - 0.3, -HALF - 0.3);
    soup.beam(pole - Vec3::Y * 0.4, pole + Vec3::new(0.05, 3.6, 0.), 0.06, rgb(TIMBER_DARK));
    soup.beam(pole + Vec3::Y * 3.3, pole + Vec3::Y * 3.3 + site.side() * -0.7, 0.03, rgb(RUST));
    soup.boxed(pole + Vec3::Y * 3.05 + site.side() * -0.45, Vec3::new(0.012, 0.22, 0.3), turn, rgb(RAG));
    soup.boxed(pole + Vec3::Y * 2.78 + site.side() * -0.5, Vec3::new(0.012, 0.1, 0.16), turn * Quat::from_rotation_x(0.3), rgb(RAG));

    commands.spawn((
        Name::new("Old loading ramp"),
        Mesh3d(meshes.add(soup.mesh())),
        MeshMaterial3d(material.clone()),
    ));

    // The stake: a length of driftwood with a rag nailed to it.
    let mut stake = Soup::default();
    stake.beam(Vec3::new(0., -0.3, 0.), Vec3::new(0.05, 1.35, 0.), 0.035, rgb(TIMBER));
    stake.boxed(Vec3::new(0.24, 1.18, 0.), Vec3::new(0.2, 0.1, 0.008), Quat::from_rotation_z(-0.12), rgb(RAG));
    stake.boxed(Vec3::new(0.47, 1.08, 0.), Vec3::new(0.08, 0.05, 0.008), Quat::from_rotation_z(-0.5), rgb(RAG));
    commands.spawn((
        Stake,
        Name::new("Jump stake"),
        Mesh3d(meshes.add(stake.mesh())),
        MeshMaterial3d(material),
        Transform::default(),
        Visibility::Hidden,
    ));
}

/// The stake stands where the longest jump anyone watched came down.
pub fn stake(feed: Res<Feed>, mut stakes: Query<(&mut Transform, &mut Visibility), With<Stake>>) {
    let Ok((mut t, mut vis)) = stakes.single_mut() else { return };
    match &feed.view.rover_jump {
        Some(j) => {
            let (x, z) = (j.landed[0], j.landed[1]);
            // Just off the line, so the next landing does not flatten it.
            let at = Vec3::new(x as f32, crate::roadbed::ground(&feed, x, z), z as f32);
            let off = site(&feed).map_or(Vec3::X, |s| s.side()) * 1.6;
            let p = at + off;
            t.translation = p.with_y(crate::roadbed::ground(&feed, p.x as f64, p.z as f64));
            t.rotation = Quat::from_rotation_y((x * 0.37) as f32);
            *vis = Visibility::Visible;
        }
        None => *vis = Visibility::Hidden,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_deck_rises_from_the_ground_to_the_lip() {
        let site = Site { foot: Vec3::new(10., 2., 5.), dir: Vec3::Z };
        assert_eq!(site.deck_at(Vec3::new(10., 0., 5.)), Some(2.));
        assert_eq!(site.deck_at(site.lip()), Some(2. + RISE));
        // Beside it, beyond the lip and on the mat there is only the ground.
        assert_eq!(site.deck_at(Vec3::new(10. + HALF + 0.1, 0., 7.)), None);
        assert_eq!(site.deck_at(Vec3::new(10., 0., 5. + LENGTH + 0.1)), None);
        assert_eq!(site.deck_at(Vec3::new(10., 0., 4.)), None);
        assert!(site.steel(Vec3::new(10., 0., 5. - STRIP + 0.5)) && !site.steel(Vec3::new(10., 0., 5. - STRIP - 0.5)));
        // It leaves the lip at about 23 degrees.
        let d = 0.01;
        let grade = (site.deck(LENGTH) - site.deck(LENGTH - d)) / d;
        assert!((grade - 2. * RISE / LENGTH).abs() < 0.01, "{grade}");
    }
}
