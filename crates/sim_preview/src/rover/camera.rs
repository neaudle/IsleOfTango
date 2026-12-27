//! The view from behind the bot, low and near enough to see the machine
//! work. It trails the turn, comes in close rather
//! than look at the back of a truck or a wall, looks over the head of anyone
//! standing behind, and while the bot stands still swings round once
//! to whoever is speaking to it so the player sees who it was. Driving
//! always has the view behind the bot.
use super::*;
use std::f32::consts::{PI, TAU};

/// How far back and how high the eye rides with nothing in the way.
const BACK: f32 = 2.7;
const UP: f32 = 1.65;
/// The closest the eye comes, looking down over the lid.
const NEAR: f32 = 1.3;
/// A speaker this near is worth turning to.
const HEARD: f32 = 16.;
/// How long the view stays on someone who spoke before it comes back.
const LOOK: f32 = 4.5;

#[derive(Default)]
pub(super) struct Chase {
    yaw: f32,
    back: f32,
    /// How far the view has turned to a speaker, 0 to 1.
    glance: f32,
    live: bool,
    /// How far back the eye would like to be, and whom it is turning to.
    want: f32,
    speaker: Option<Vec3>,
    /// Extra height, to see over a cart or a stack of crates.
    lift: f32,
    /// The nearest clear seat among the scenery, measured on the drawn
    /// meshes: how far back and how much higher.
    scene: Option<(f32, f32)>,
    /// Seconds since the player last steered, whom the view last turned
    /// to and for how long it has been on them.
    idle: f32,
    heard: Option<Vec3>,
    looked: f32,
    /// Alt held: how far the player has turned and tipped the view.
    pub(super) look: Vec2,
}

/// Seats to try when the usual one is hidden, as a share of the distance
/// and metres of extra height: over it first, then nearer.
const SEATS: [(f32, f32); 6] = [(1., 0.), (1., 1.3), (1., 2.6), (0.7, 0.7), (0.5, 0.5), (0.36, 0.)];

fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

/// Where along `a` to `b` a ground box is entered, in metres from `a`.
fn enters(f: &scene::Footprint, a: Vec3, b: Vec3, margin: f32) -> Option<f32> {
    let turn = Quat::from_rotation_y(-f.yaw);
    let p = (turn * (a - f.centre)).xz();
    let d = (turn * (b - a)).xz();
    let half = f.half + Vec2::splat(margin);
    if p.abs().cmple(half).all() {
        // Already inside: the bot is leaning on it. Nothing to come round.
        return None;
    }
    let (mut t0, mut t1) = (0_f32, 1_f32);
    for (p, d, h) in [(p.x, d.x, half.x), (p.y, d.y, half.y)] {
        if d.abs() < 1e-6 {
            if p.abs() > h {
                return None;
            }
            continue;
        }
        let (near, far) = ((-h - p) / d, (h - p) / d);
        t0 = t0.max(near.min(far));
        t1 = t1.min(near.max(far));
    }
    (t0 <= t1).then(|| t0 * (b - a).xz().length())
}

impl Rover {
    /// Alt and the mouse look round without moving the arm. Letting go
    /// swings the view back behind the bot.
    pub(super) fn cam_look(&mut self, by: Option<Vec2>, dt: f32) {
        let look = &mut self.cam.look;
        match by {
            Some(by) => {
                look.x = wrap(look.x - by.x * 0.006);
                look.y = (look.y + by.y * 0.006).clamp(-0.6, 1.4);
            }
            None => *look *= (-7. * dt).exp(),
        }
    }

    /// How far behind the bot the eye is riding.
    pub(super) fn chase_back(&self) -> f32 {
        self.cam.back
    }

    /// Start again from straight behind, as on taking the wheel.
    pub(super) fn chase_reset(&mut self) {
        self.cam = Chase::default();
    }

    /// Someone speaking to the bot from close enough to turn to.
    fn speaker(&self, feed: &Feed) -> Option<Vec3> {
        let (who, _) = self.caption(feed)?;
        let at = crate::location(feed, who);
        let gap = at - self.pos;
        (gap.xz().length() < HEARD && gap.xz().length() > 0.3 && gap.y.abs() < 4.).then_some(at)
    }

    /// Where a voice is, for someone who cannot be seen: how far, which way.
    pub fn whereabouts(&self, feed: &Feed, who: usize) -> String {
        let gap = Quat::from_rotation_y(-self.yaw) * (crate::location(feed, who) - self.pos);
        let metres = gap.xz().length();
        let side = if gap.z.abs() >= gap.x.abs() {
            if gap.z < 0. { "ahead" } else { "behind you" }
        } else if gap.x < 0. {
            "to your left"
        } else {
            "to your right"
        };
        if metres < 1.5 {
            "right beside you".into()
        } else {
            format!("{metres:.0} m {side}")
        }
    }

    /// How much room there is behind the bot along `dir` before something
    /// would stand between the eye and the bot.
    fn room_behind(&self, dir: Vec3, want: f32) -> f32 {
        let from = self.pos;
        let to = self.pos + dir * want;
        let mut free = want;
        for f in &self.walls {
            if f.centre.distance_squared(from) > 900. || (f.centre.y - from.y).abs() > 6. {
                continue;
            }
            if let Some(at) = enters(f, from, to, 0.25) {
                free = free.min(at - 0.2);
            }
        }
        // A yard shed is in the way too, and inside one the eye stays in.
        free = free.min(crate::shed::room_along(from, dir, want));
        free.max(NEAR)
    }

    /// Someone is standing between the bot and the eye `back` metres
    /// behind it along `dir`. A person is not a wall: the eye looks over
    /// their head instead of diving in on top of the lid.
    fn someone_behind(&self, dir: Vec3, back: f32) -> bool {
        self.near().iter().any(|&(_, at)| {
            let gap = (at - self.pos).with_y(0.);
            let along = gap.dot(dir);
            along > 0.5 && along < back + 0.4 && (gap - dir * along).length() < 0.55
        })
    }

    /// `driven` is set while the player is steering or the bot is under
    /// way: the view then stays behind the bot, whoever is talking.
    pub(super) fn chase_view(&mut self, feed: &Feed, driven: bool, dt: f32) -> Transform {
        // Turn to a speaker only once the bot has stood a moment, and only
        // for one look: a long caption does not keep the view sideways.
        let c = &mut self.cam;
        c.idle = if driven { 0. } else if c.live { c.idle + dt } else { 1. };
        let speaker = self.speaker(feed);
        let c = &mut self.cam;
        match speaker {
            Some(at) if c.heard.is_some_and(|was| was.distance(at) < 3.) => c.looked += dt,
            Some(at) => (c.heard, c.looked) = (Some(at), 0.),
            None => c.heard = None,
        }
        let speaker = speaker.filter(|_| c.idle > 0.7 && c.looked < LOOK);
        let ease = |rate: f32| 1. - (-rate * dt).exp();
        let mut want_yaw = self.yaw;
        let mut want_back = BACK;
        if let Some(at) = speaker {
            let to = (at - self.pos).with_y(0.);
            // Off to one side, so the bot does not hide who it is facing.
            let side = if wrap((-to.x).atan2(-to.z) - self.cam.yaw) < 0. { 0.32 } else { -0.32 };
            want_yaw = (-to.x).atan2(-to.z) + side;
            want_back = (to.length() * 0.45 + 2.6).clamp(BACK, 7.5);
        }
        let c = &mut self.cam;
        if !c.live {
            // Taking the wheel always opens straight behind, on the pad.
            c.yaw = self.yaw;
        }
        let goal = f32::from(speaker.is_some());
        c.glance += (goal - c.glance).clamp(-dt * 2.2, dt * 2.2);
        c.yaw += wrap(want_yaw - c.yaw) * ease(if speaker.is_some() { 3. } else { 4.5 });
        let yaw = c.yaw + c.look.x;
        let behind = Quat::from_rotation_y(yaw) * Vec3::Z;
        let (seat, lift) = self.cam.scene.unwrap_or((want_back, 0.));
        let room = self.room_behind(behind, want_back).min(seat);
        let over = if self.someone_behind(behind, room) { 0.9 } else { 0. };
        let c = &mut self.cam;
        c.want = want_back;
        c.speaker = speaker;
        if !c.live || room < c.back {
            // Coming in is immediate: never a frame of the back of a truck.
            c.back = room;
        } else {
            c.back += (room - c.back).min(dt * 2.5);
        }
        let wanted = lift.max(over);
        c.lift = if !c.live {
            wanted
        } else if lift > c.lift {
            lift
        } else if wanted > c.lift {
            c.lift + (wanted - c.lift).min(dt * 3.)
        } else {
            c.lift - (c.lift - wanted).min(dt * 1.8)
        };
        c.live = true;
        self.chase_pose(feed, self.cam.back, self.cam.lift)
    }

    /// The eye `back` metres behind the bot, on the bearing already chosen.
    fn chase_pose(&self, feed: &Feed, back: f32, lift: f32) -> Transform {
        let c = &self.cam;
        let behind = Quat::from_rotation_y(c.yaw + c.look.x) * Vec3::Z;
        let glance = c.glance * c.glance * (3. - 2. * c.glance);
        // Shorter means steeper, until it is looking down over the lid.
        // Squeezed in, it stays low enough to see the way ahead.
        let rise = UP + lift + c.look.y * 2.2 + (BACK - back).max(0.) * 0.3 + (back - BACK).max(0.) * 0.35;
        // Close in, the bot itself stays in the picture.
        let glance = glance * ((back - NEAR) / (BACK - NEAR)).clamp(0., 1.);
        let eye = self.pos + behind * back + Vec3::Y * rise;
        let eye = eye.with_y(eye.y.max(ground(feed, eye).y + 0.5));
        let mut look = self.pos - behind * 1.7 + Vec3::Y * 0.5;
        if let Some(at) = c.speaker {
            let both = (self.pos + Vec3::Y * 0.6).lerp(at + Vec3::Y * 1.25, 0.6);
            look = look.lerp(both, glance);
        }
        Transform::from_translation(eye).looking_at(look, Vec3::Y)
    }
}

/// Sheds, canopies, stacked crates and parked carts are only known as what
/// is drawn. Measure the line from the lid to where the eye would like to
/// be against those meshes, and come in this very frame if one is across it.
#[allow(clippy::type_complexity)]
pub fn sight(
    mut v: ResMut<crate::View>,
    feed: Res<Feed>,
    assets: Option<Res<Assets<Mesh>>>,
    meshes: Query<
        (&GlobalTransform, &bevy::camera::primitives::Aabb, &InheritedVisibility, &Mesh3d),
        (
            Without<Part>,
            Without<terrain::Ground>,
            Without<scene::Base>,
            Without<bevy::mesh::skinning::SkinnedMesh>,
        ),
    >,
    mut camera: Single<&mut Transform, With<crate::scene::MainCam>>,
) {
    let r = &mut v.rover;
    let behind_the_bot = !r.cockpit || r.lift.is_some();
    if !r.active || !r.cam.live || !behind_the_bot {
        r.cam.scene = None;
        return;
    }
    let from = r.pos + Vec3::Y * 0.8;
    let want = r.cam.want;
    // Whatever is near enough to matter, gathered once for every seat.
    let near: Vec<_> = meshes
        .iter()
        .filter(|(pose, bounds, shown, _)| {
            let (scale, _, _) = pose.to_scale_rotation_translation();
            let half = Vec3::from(bounds.half_extents) * scale.abs();
            let centre = pose.transform_point(bounds.center.into());
            // Not posts and wires too thin to hide anything, nor the
            // island-wide sheets (shore lines, tracks) that enclose the bot.
            // Nor anything that lies lower than the lid: a kerb, a road
            // bed or a tussock hides nothing from an eye above it.
            shown.get()
                && centre.y + half.y > from.y - 0.1
                && centre.distance(from) < want + 6. + half.length()
                && (0.3..60.).contains(&half.max_element())
        })
        .collect();
    let hidden = |to: Vec3| {
        let Ok((dir, length)) = Dir3::new_and_length(to - from) else { return false };
        let ray = Ray3d::new(from, dir);
        near.iter().any(|(pose, bounds, _, mesh)| {
            // Only real faces count: bounds alone would make the sky and
            // the sea, which enclose the bot, hide it from everywhere.
            let Some(mesh) = assets.as_ref().and_then(|a| a.get(&mesh.0)) else { return false };
            crate::scene_pick::mesh_distance(ray, pose, bounds, Some(mesh)).is_some_and(|t| t < length + 0.3)
        })
    };
    let seat = SEATS
        .into_iter()
        .map(|(share, lift)| ((want * share).max(NEAR), lift))
        .find(|&(back, lift)| !hidden(r.chase_pose(&feed, back, lift).translation))
        .unwrap_or((NEAR, 0.));
    r.cam.scene = (seat != (want, 0.)).then_some(seat);
    if seat.0 < r.cam.back || seat.1 > r.cam.lift {
        r.cam.back = r.cam.back.min(seat.0);
        r.cam.lift = r.cam.lift.max(seat.1);
        **camera = r.chase_pose(&feed, r.cam.back, r.cam.lift);
    }
}

#[test]
fn a_box_behind_the_bot_brings_the_eye_in() {
    let wall = scene::Footprint { centre: Vec3::new(0., 0., 3.), yaw: 0.4, half: Vec2::new(4., 0.5) };
    let hit = enters(&wall, Vec3::ZERO, Vec3::Z * BACK, 0.).unwrap();
    assert!(hit > 2. && hit < 3., "{hit}");
    assert!(enters(&wall, Vec3::ZERO, Vec3::NEG_Z * BACK, 0.).is_none());
    assert!(enters(&wall, Vec3::ZERO, Vec3::X * BACK, 0.).is_none());
    // Leaning on it: the view stays where it is instead of jumping through.
    assert!(enters(&wall, wall.centre, Vec3::ZERO, 0.).is_none());
    assert!((wrap(3. * PI + 0.25) - (PI + 0.25 - TAU)).abs() < 1e-4);
}

#[test]
#[ignore = "full island"]
fn first_view() {
    // Day 4, 12:32 on seed 42: a van stood beside the bay and filled the
    // old view from the bot's own lens.
    let mut callers = 0;
    for minute in [5072, 3580, 5060] {
        let feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::EVERYONE), minute);
        let mut r = Rover::default();
        r.start(&feed);
        r.chase_reset();
        let parked = knock::cars(&feed);
        assert!(knock::off_cars(&parked, r.pos, 1.6) && knock::off_cars(&parked, r.depot_pad, 1.6));
        let seen = |camera: Transform, p: Vec3| {
            let local = camera.rotation.inverse() * (p - camera.translation);
            local.z < -0.5 && local.x.abs() < -local.z * 0.9 && local.y.abs() < -local.z * 0.55
        };
        // Taking the wheel opens from behind, with the bot and its bag both in view.
        let first = r.frame(&feed, &ButtonInput::default(), 0.016);
        let ahead = Quat::from_rotation_y(r.yaw) * Vec3::NEG_Z;
        assert!((first.translation - r.pos).dot(ahead) < -1.);
        assert!(seen(first, r.pos + Vec3::Y * 0.5) && seen(first, r.pad_bag(&feed)));
        // Someone calls out: the view comes round to them without losing the bot.
        // (Whether anyone is on the quay to call is the island's business.)
        if let Some((who, _)) = r.caption(&feed) {
            callers += 1;
            let caller = crate::location(&feed, who) + Vec3::Y * 1.2;
            let mut camera = first;
            for _ in 0..120 {
                camera = r.frame(&feed, &ButtonInput::default(), 0.016);
            }
            assert!(seen(camera, caller), "caller {:?} from {:?}", caller - r.pos, camera.translation - r.pos);
            assert!(seen(camera, r.pos + Vec3::Y * 0.5));
            assert!(r.whereabouts(&feed, who).contains(" m "));
        }
        // The bot's own lens is one key away, and so is the way back.
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::KeyV);
        let lens = r.frame(&feed, &keys, 0.016);
        assert!(r.cockpit && lens.translation.distance(r.pos) < 1.2);
    }
    assert!(callers > 0, "nobody called out at any of the three moments");
}
