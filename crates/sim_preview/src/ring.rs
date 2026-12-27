//! The rope by the Hall yard, as it is seen.
//!
//! The island plays the bouts (`sim_core::ring::bout`) a minute at a time.
//! Between minutes the picture steps a copy of the same state, so every
//! foot is where the island will say it was. Whoever goes down is handed
//! to `tumble`, which lands them however that fall lands and gets them up.
use crate::{Feed, center};
use bevy::prelude::*;
use sim_core::{
    Act, Content, Id,
    ring::{
        Ring, RingPhase, VENUE,
        bout::{self, Floor, How, MINUTE, Plan, Stage},
    },
};
use std::sync::Mutex;

/// The sand the rope lies on, above the grass round it.
pub const SAND: f32 = 0.06;
const PAD: f32 = bout::RADIUS + 0.75;
const ROPE: f32 = 0.085;

/// The middle of the rope: out on the open ground beside the yard.
pub fn middle(data: &Content, room: Id) -> Vec3 {
    let r = &data.rooms[room];
    let yaw = data.yaw(room) as f32;
    // Off the yard's long side, clear of the boards and the lamp posts.
    let out = Quat::from_rotation_y(yaw) * Vec3::new(-(r.width as f32 / 2. + 9.), 0., 6.);
    center(r) + out
}

/// The top of the sand: just proud of the highest ground under the pad, so
/// it never floats over a dip and is never buried by a rise.
pub fn top(feed: &Feed, room: Id) -> Vec3 {
    let at = middle(&feed.data, room);
    let ground = |p: Vec3| crate::terrain::surface(&feed.ground, p.x as f64, p.z as f64) as f32;
    let rim = (0..8).map(|k| {
        let a = k as f32 * std::f32::consts::FRAC_PI_4;
        ground(at + Vec3::new(a.cos(), 0., a.sin()) * PAD)
    });
    let middle = ground(at);
    at.with_y((rim.fold(middle, f32::max) + middle) / 2. + SAND)
}

/// The floor stepped on from the island's last minute to the moment on screen.
struct Stepped {
    base: Floor,
    before: Floor,
    now: Floor,
}

static STEPPED: Mutex<Option<Stepped>> = Mutex::new(None);
/// Ticks a still is taken past its minute (`rehearse.txt`, `rope=SECONDS`).
static AHEAD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// Falls the picture has reached and not yet shown: slot and how fast.
static FALLS: Mutex<Vec<(usize, Vec2)>> = Mutex::new(Vec::new());

pub fn ahead(seconds: f32) {
    let ticks = (seconds.clamp(0., 59.) * bout::TICKS as f32) as u32;
    AHEAD.store(ticks, std::sync::atomic::Ordering::Relaxed);
}

/// The floor one tick either side of the moment on screen, and how far between.
fn seen<R>(feed: &Feed, ring: &Ring, f: impl FnOnce(&Floor, &Floor, f32) -> R) -> R {
    if !ring.phase.live() {
        return f(&ring.floor, &ring.floor, 0.);
    }
    let ahead = f64::from(AHEAD.load(std::sync::atomic::Ordering::Relaxed));
    let ticks = ((feed.view.visual_time() - ring.opened as f64) * f64::from(MINUTE) + ahead)
        .clamp(f64::from(ring.floor.tick), f64::from(ring.floor.tick + MINUTE));
    let whole = ticks.floor();
    let (target, blend) = (whole as u32, (ticks - whole) as f32);
    let mut cache = STEPPED.lock().unwrap_or_else(|e| e.into_inner());
    let stale = cache.as_ref().is_none_or(|c| c.base != ring.floor || c.before.tick > target);
    if stale {
        *cache = Some(Stepped { base: ring.floor, before: ring.floor, now: ring.floor });
    }
    let c = cache.as_mut().unwrap();
    while c.now.tick <= target {
        c.before = c.now;
        c.now.step();
        // Whoever went down on this tick.
        if let (Some(was), Some(is)) = (c.before.bout, c.now.bout) {
            let fresh = (0..2).filter(|&k| is.men[k].down && !was.men[k].down && was.men[k].slot == is.men[k].slot);
            if let Ok(mut falls) = FALLS.lock() {
                falls.extend(fresh.map(|k| {
                    let m = &is.men[k];
                    // The way the weight was going, or failing that the way it hung.
                    let way = if m.fell.len() > 0.3 { m.fell } else { m.lean() };
                    (m.slot as usize, Vec2::new(way.x, way.z))
                }));
            }
        }
    }
    f(&c.before, &c.now, blend)
}

fn flat(p: bout::P2) -> Vec3 {
    Vec3::new(p.x, 0., p.z)
}

/// Whether this resident is at the rope, and in which place.
pub fn at_rope(frame: &crate::bridge::Frame, who: Id) -> Option<(Ring, usize)> {
    let ring = frame.ring.as_ref()?;
    let slot = ring.people.iter().position(|&p| p == Some(who))?;
    let pose = &frame.poses[who];
    (pose.act == Act::Personal && pose.room == ring.room && pose.start == ring.started[slot])
        .then_some((*ring, slot))
}

/// Who a shot of the rope is about: whoever is in it, else whoever stayed
/// in last, else the first to have come.
pub fn subject(ring: &Ring) -> Option<Id> {
    ring.pair()
        .map(|[a, _]| a)
        .or_else(|| ring.floor.king.and_then(|k| ring.people[k as usize]))
        .or_else(|| ring.people.into_iter().flatten().next())
}

/// Where they stand, which way they face and whether their feet are moving.
pub fn pose(feed: &Feed, who: Id) -> Option<(Vec3, f64, bool)> {
    let (ring, slot) = at_rope(&feed.view, who)?;
    let (at, heading, moving) = seen(feed, &ring, |before, now, blend| {
        if let (Some((_, a)), Some((_, b))) = (before.man(slot), now.man(slot)) {
            let turn = b.face - a.face;
            let face = a.face + turn.sin().atan2(turn.cos()) * blend;
            return (a.feet.lerp(b.feet, blend), face, b.stepping);
        }
        let (a, b) = (before.at[slot], now.at[slot]);
        let at = a.lerp(b, blend);
        let moving = (b - a).len() > 0.01;
        // Walking, they look where they are going. Standing, they watch
        // the two in the rope, or the middle of it.
        let look = if moving {
            b - a
        } else {
            let middle = now
                .bout
                .map(|bt| (bt.men[0].feet + bt.men[1].feet) * 0.5)
                .unwrap_or_default();
            middle - at
        };
        (at, look.angle(), moving)
    });
    // Inside the rope they are on the sand; outside it, on the grass.
    let sand = top(feed, ring.room);
    let mut place = sand + flat(at);
    if at.len() > PAD {
        place.y = crate::terrain::surface(&feed.ground, place.x as f64, place.z as f64) as f32;
    }
    Some((place, f64::from(heading), moving))
}

/// How far the weight is out past the feet, as a lean in the ground plane.
pub fn lean(feed: &Feed, who: Id) -> Option<Vec2> {
    let (ring, slot) = at_rope(&feed.view, who)?;
    seen(feed, &ring, |before, now, blend| {
        let (a, b) = (before.man(slot)?.1, now.man(slot)?.1);
        if b.down {
            return None;
        }
        let l = a.lean().lerp(b.lean(), blend);
        let angle = (l.len() / 0.95).atan().min(0.6);
        let way = l.unit();
        Some(Vec2::new(way.x, way.z) * angle)
    })
}

/// Crouched at the mark, and a little sunk into the knees with somebody's
/// weight on the arms: how far the trunk is bent and the hips dropped.
pub fn stance(feed: &Feed, who: Id) -> Option<(f32, f32)> {
    let (ring, slot) = at_rope(&feed.view, who)?;
    seen(feed, &ring, |_, now, blend| {
        let (b, m) = now.man(slot)?;
        if m.down {
            return None;
        }
        match b.stage {
            Stage::Set { since } => {
                let t = ((b.tick - since) as f32 + blend) / bout::TICKS as f32;
                let down = (t / 0.45).clamp(0., 1.);
                let down = down * down * (3. - 2. * down);
                Some((0.52 * down, -0.2 * down))
            }
            Stage::Fight { .. } => Some((0., -0.07 - 0.07 * (b.press / 400.).min(1.))),
            _ => None,
        }
    })
}

/// What the arms are doing: the angle of the shoulder for this hand.
pub fn arms(feed: &Feed, who: Id, side: f32) -> Option<f32> {
    let (ring, slot) = at_rope(&feed.view, who)?;
    seen(feed, &ring, |_, now, blend| {
        let t = now.tick as f32 + blend;
        let wave = || -2.3 + 0.3 * (t * 0.5 + slot as f32).sin();
        let Some((b, m)) = now.man(slot) else {
            // Round the rope: up go the arms when somebody is put out, a
            // clap from the rest, and fists up for a friend in trouble.
            let (tick, winner) = now.cheer?;
            let since = now.tick - tick;
            if since > 4 * bout::TICKS || winner as usize == slot {
                return (winner as usize == slot && since < 5 * bout::TICKS).then(wave);
            }
            return Some(if slot % 2 == 0 {
                wave()
            } else {
                -1.05 + 0.24 * (t * 0.8 + slot as f32).sin() * side.signum()
            });
        };
        if m.down {
            return None;
        }
        match b.stage {
            Stage::Enter => None,
            // Fists to the sand.
            Stage::Set { .. } => Some(-0.42),
            Stage::Fight { .. } => Some(match m.plan {
                Plan::Slip => -0.55 - 0.5 * side.signum() * m.arm,
                // Hands on the other's shoulders, further out as they are thrown.
                _ => -1.05 - 1.15 * m.arm,
            }),
            Stage::Over { winner, how, since } => {
                let mine = b.men[winner as usize].slot as usize == slot;
                let age = b.tick - since;
                let loser = &b.men[1 - winner as usize];
                if !mine {
                    // Out and still on their feet: hands on knees, or on the head.
                    return (age > 20).then_some(if how == How::Missed { -2.85 } else { -0.5 });
                }
                if loser.down && (loser.com - m.feet).len() < 1.2 {
                    // A hand held down to them.
                    return Some(if side > 0. { -0.95 } else { -0.15 });
                }
                (age < 4 * bout::TICKS).then(wave)
            }
        }
    })
}

pub fn caption(feed: &Feed, ring: Ring) -> (String, String) {
    let data = &feed.data;
    let name = |slot: usize| {
        ring.people[slot].map_or("Someone", |i| data.people[i].name.split(' ').next().unwrap_or_default())
    };
    let title = "The rope".to_string();
    match ring.phase {
        RingPhase::Waiting => (title, format!("{} is in the rope, waiting for somebody", name(0))),
        RingPhase::Closed => (title, "That will do for today".into()),
        RingPhase::Bouts => seen(feed, &ring, |_, now, _| {
            let round = now.count();
            let Some(b) = now.bout else {
                let detail = match now.king {
                    Some(k) if now.streak >= 2 => {
                        format!("{} has stayed in for {} · who is next?", name(k as usize), now.streak)
                    }
                    Some(k) => format!("{} stays in · who is next?", name(k as usize)),
                    None => format!("{round} round the rope"),
                };
                return (title, detail);
            };
            let [a, c] = [name(b.men[0].slot as usize), name(b.men[1].slot as usize)];
            let detail = match b.stage {
                Stage::Enter => format!("{a} and {c} step in"),
                Stage::Set { .. } => format!("{a} and {c} set themselves"),
                Stage::Fight { .. } => format!("{a} against {c}"),
                Stage::Over { winner, how, .. } => {
                    let (w, l) = if winner == 0 { (a, c) } else { (c, a) };
                    let down = b.men[1 - winner as usize].down;
                    match how {
                        How::Out if down => format!("{l} goes over the rope and sits down"),
                        How::Out => format!("{w} walks {l} out"),
                        How::Down => format!("{w} puts {l} on the sand"),
                        How::Missed if down => format!("{l} finds nobody there and goes over"),
                        How::Missed => format!("{l} finds nobody there and keeps going"),
                        How::Gave => format!("{l} has had enough"),
                    }
                }
            };
            (title, detail)
        }),
    }
}

/// Sand, a circle of old hawser and the floats that mark it from the road.
pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
) {
    let Some(room) = feed.data.rooms.iter().position(|r| r.key == VENUE) else {
        return;
    };
    let at = top(&feed, room) - Vec3::Y * SAND;
    let matte = |c: Color| StandardMaterial { base_color: c, perceptual_roughness: 0.95, ..default() };
    let sand = materials.add(matte(Color::srgb(0.71, 0.63, 0.47)));
    let trodden = materials.add(matte(Color::srgb(0.62, 0.54, 0.4)));
    let hemp = materials.add(matte(Color::srgb(0.5, 0.42, 0.27)));
    let tar = materials.add(matte(Color::srgb(0.16, 0.14, 0.12)));
    let post = materials.add(matte(Color::srgb(0.36, 0.3, 0.24)));
    // A bed of beach sand barrowed up from the cove, deep enough to fall on.
    commands.spawn((
        Mesh3d(meshes.add(Cylinder::new(PAD, 0.8))),
        MeshMaterial3d(sand),
        Transform::from_translation(at + Vec3::Y * (SAND - 0.4)),
    ));
    // Where everyone's feet have been.
    commands.spawn((
        Mesh3d(meshes.add(Cylinder::new(bout::RADIUS - 0.25, 0.02))),
        MeshMaterial3d(trodden),
        Transform::from_translation(at + Vec3::Y * (SAND + 0.004)),
    ));
    // The hawser, with the splice that closes it whipped in tarred twine.
    let lay = bout::RADIUS + ROPE;
    commands.spawn((
        Mesh3d(meshes.add(Torus::new(lay - ROPE, lay + ROPE))),
        MeshMaterial3d(hemp.clone()),
        Transform::from_translation(at + Vec3::Y * (SAND + ROPE * 0.8)),
    ));
    for k in 0..3 {
        let a = 2.1 + k as f32 * 0.085;
        commands.spawn((
            Mesh3d(meshes.add(Cylinder::new(ROPE * 1.16, 0.12))),
            MeshMaterial3d(tar.clone()),
            Transform::from_translation(at + Vec3::new(a.cos() * lay, SAND + ROPE * 0.8, a.sin() * lay))
                .with_rotation(Quat::from_rotation_y(-a) * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
        ));
    }
    // Two stakes on the yard side with a net float on each, faded by the
    // weather, and the loose end of the hawser coiled at the foot of one.
    let floats = [Color::srgb(0.82, 0.4, 0.16), Color::srgb(0.86, 0.72, 0.3)];
    for (k, colour) in floats.into_iter().enumerate() {
        let a = 3.6 + k as f32 * 0.9;
        let foot = at + Vec3::new(a.cos(), 0., a.sin()) * (PAD + 0.25);
        commands.spawn((
            Mesh3d(meshes.add(Cylinder::new(0.045, 1.5))),
            MeshMaterial3d(post.clone()),
            Transform::from_translation(foot + Vec3::Y * 0.6),
        ));
        commands.spawn((
            Mesh3d(meshes.add(Sphere::new(0.15))),
            MeshMaterial3d(materials.add(matte(colour))),
            Transform::from_translation(foot + Vec3::Y * 1.42).with_scale(Vec3::new(1., 1.25, 1.)),
        ));
        if k == 0 {
            for turn in 0..3 {
                let r = 0.34 - turn as f32 * 0.07;
                commands.spawn((
                    Mesh3d(meshes.add(Torus::new(r - 0.04, r + 0.04))),
                    MeshMaterial3d(hemp.clone()),
                    Transform::from_translation(foot + Vec3::new(0.5, 0.04 + turn as f32 * 0.07, 0.2)),
                ));
            }
        }
    }
}

/// Hand whoever has just gone down to `tumble`, which lands them however
/// that fall lands, lays them where they fell and gets them up again.
pub fn show(feed: Res<Feed>) {
    let falls: Vec<_> = FALLS.lock().map(|mut f| std::mem::take(&mut *f)).unwrap_or_default();
    let Some(ring) = feed.view.ring.filter(|_| feed.view.speed <= 4) else {
        return;
    };
    // Keep the copy stepped even when nobody at the rope is on screen.
    seen(&feed, &ring, |_, _, _| ());
    for (slot, way) in falls {
        let Some(who) = ring.people[slot] else { continue };
        let at = crate::sample_pose(&feed, who).0;
        let way = Vec3::new(way.x, 0., way.y).normalize_or_zero();
        if way == Vec3::ZERO {
            continue;
        }
        // As hard as it takes: the island has already said they went over.
        let mut dv = way * 2.2;
        for _ in 0..8 {
            if crate::tumble::would_fall(&feed, who, dv) {
                break;
            }
            dv *= 1.3;
        }
        crate::tumble::push(&feed, who, dv, at - way);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rope_lies_clear_of_the_yard() {
        let sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        let data = &sim.state().data;
        let room = data.rooms.iter().position(|r| r.key == VENUE).unwrap();
        let r = &data.rooms[room];
        let at = middle(data, room);
        let local = Quat::from_rotation_y(-(data.yaw(room) as f32)) * (at - center(r));
        let clear = local.x.abs() - r.width as f32 / 2.;
        assert!(clear > PAD + bout::RINGSIDE - bout::RADIUS, "the rope is {clear} m off the boards");
    }
}
