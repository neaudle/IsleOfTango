//! What was in the hand when its owner went over.
//!
//! Nobody keeps hold of a lantern, a gaff or a cooking pot through a fall.
//! The moment someone loses their feet (`tumble`), whatever they were
//! holding leaves the hand with the speed the hand had, and from then on
//! it is a small weight of its own: it flies, comes down on the ground
//! that is really there, bounces as much as a thing of its kind does,
//! rolls down a slope if it is round enough to, fetches up against a wall,
//! and lies on its side where it stopped. A lantern goes on burning where
//! it lies, so at night the light leaves with it.
//!
//! Its owner gets up without it. Once they are steady they look at what
//! put them down, then go over to the thing, bend, pick it up and only
//! then go back to their day. A barrow is too heavy to fling: it stays
//! where its handles were let go, and is walked back to.
//!
//! Like `tumble`, this is where things are drawn, not what the island
//! knows: the island still has the tool in that resident's hands, and
//! nothing here can lose it for them.
use crate::bridge::Feed;
use bevy::math::{Affine3A, Vec3Swizzles};
use bevy::prelude::*;

const G: f32 = 9.81;
/// Steps of the weight's own motion in a second.
const RATE: f32 = 180.;
/// Slower than this on the ground, for this long, and it has stopped.
const STILL: f32 = 0.07;
const SETTLE: f32 = 0.25;
/// A hit on the ground slower than this does not bounce.
const DEAD: f32 = 0.7;
/// Left lying longer than this, it is simply back in the hand.
const FORGOTTEN: f32 = 60.;
/// How far through the stoop the hand closes on it.
const GRASP: f32 = 0.45;

/// What kind of weight a held thing is once it is let go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// The middle of it in its own frame, before its scale.
    pub centre: Vec3,
    /// Half its thickness lying down, metres.
    pub radius: f32,
    /// Share of the speed it comes back up with off the ground.
    pub bounce: f32,
    /// What the ground takes off its speed along it, metres a second
    /// squared: a pail rolls, a rake digs in.
    pub drag: f32,
    /// Too heavy to throw: it stays where it was let go.
    pub stays: bool,
}

impl Shape {
    /// A hand lamp: a glass box with a cap and a wire handle.
    pub const LAMP: Self = Self { centre: Vec3::new(0., 0.03, 0.), radius: 0.07, bounce: 0.32, drag: 3.2, stays: false };
    /// A pot, pail, basin or basket standing on its base.
    pub const VESSEL: Self = Self { centre: Vec3::new(0., 0.14, 0.), radius: 0.14, bounce: 0.3, drag: 1.5, stays: false };
    /// A soft armful: a net or a sack.
    pub const SOFT: Self = Self { centre: Vec3::new(0., 0.1, 0.), radius: 0.12, bounce: 0.04, drag: 9., stays: false };
    /// Something small held in the fist: a drill, a hammer, a knife.
    pub const HAND: Self = Self { centre: Vec3::new(0., 0.1, 0.05), radius: 0.05, bounce: 0.25, drag: 5.5, stays: false };
    /// A barrow on its wheel and legs.
    pub const HEAVY: Self = Self { centre: Vec3::ZERO, radius: 0.1, bounce: 0., drag: 20., stays: true };

    /// A long-handled tool standing `height` tall on its foot.
    pub fn long(height: f32) -> Self {
        Self { centre: Vec3::Y * height * 0.5, radius: 0.045, bounce: 0.18, drag: 6.5, stays: false }
    }
}

/// Which held thing it is: the lamp someone carries after dark, or
/// something drawn in their hands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Lamp,
    Held(Entity),
}

#[derive(Clone, Copy, Debug)]
pub struct Thing {
    pub who: usize,
    pub key: Key,
    shape: Shape,
    /// How large it is drawn, and its middle from its own origin, turned.
    scale: Vec3,
    /// The middle of it, on the map.
    pub pos: Vec3,
    pub vel: Vec3,
    turn: Quat,
    spin: Vec3,
    /// The floor it is over, for places with one floor above another.
    level: f32,
    /// Where its owner stood when it left them.
    home: Vec2,
    age: f32,
    quiet: f32,
    pub asleep: bool,
    /// Times it has struck the ground hard enough to hear.
    pub knocks: u32,
    /// How far the hand that came for it has closed, 0 to 1.
    taken: Option<f32>,
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

/// A number from 0 to 1 that is this fall's own.
fn chance(who: usize, salt: u32) -> f32 {
    let mut x = (who as u32).wrapping_mul(0x9e37_79b9) ^ salt.wrapping_mul(0x85eb_ca6b);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^= x >> 12;
    (x % 1000) as f32 / 1000.
}

impl Thing {
    /// Let go at `at` (the thing's own origin and turn) by someone going
    /// over `way` at `rate` radians a second, the hand already moving at
    /// `hand`.
    fn let_go(who: usize, key: Key, shape: Shape, at: Transform, way: Vec2, rate: f32, hand: Vec3, home: Vec3, n: u32) -> Self {
        let offset = at.rotation * (at.scale * shape.centre);
        let (a, b, c) = (chance(who, n * 3 + 1), chance(who, n * 3 + 2), chance(who, n * 3 + 3));
        let way3 = Vec3::new(way.x, 0., way.y);
        let side = Vec3::Y.cross(way3);
        // The arm is thrown out as the body goes: the hand is quicker than
        // the shoulder it hangs from, and lets go a little upward.
        let fling = way3 * (1.1 + 0.9 * rate.min(3.) + 0.8 * a) + side * (b - 0.5) * 1.6 + Vec3::Y * (1.6 + 1.3 * c);
        let (vel, spin) = if shape.stays {
            (Vec3::ZERO, Vec3::ZERO)
        } else {
            (hand.clamp_length_max(4.) * 0.6 + fling, (side * (5. + 6. * a) + Vec3::Y * (b - 0.5) * 8.) * if c > 0.5 { 1. } else { -1. })
        };
        Self {
            who,
            key,
            shape,
            scale: at.scale,
            pos: at.translation + offset,
            vel,
            turn: at.rotation,
            spin,
            level: home.y,
            home: home.xz(),
            age: 0.,
            quiet: 0.,
            asleep: shape.stays,
            knocks: 0,
            taken: None,
        }
    }

    /// Where its own origin is and how it is turned.
    pub fn placed(&self) -> Transform {
        Transform { translation: self.pos - self.turn * (self.scale * self.shape.centre), rotation: self.turn, scale: self.scale }
    }

    /// Where it is drawn, given where the hand would have it: on the
    /// ground, or on its way up into the hand that has come for it.
    pub fn shown(&self, held: Transform) -> Transform {
        let lies = self.placed();
        match self.taken {
            Some(f) => {
                let f = smooth(f);
                Transform {
                    translation: lies.translation.lerp(held.translation, f),
                    rotation: lies.rotation.slerp(held.rotation, f),
                    scale: lies.scale.lerp(held.scale, f),
                }
            }
            None => lies,
        }
    }

    /// Where its owner has to stand to have it again.
    pub fn spot(&self) -> Vec3 {
        if self.shape.stays { Vec3::new(self.home.x, self.level, self.home.y) } else { self.pos.with_y(self.level) }
    }

    /// One step of a thing with nobody holding it. `floor` is the height
    /// of the ground under a point, `open` whether a point is somewhere a
    /// thing can be (not inside a wall, not out in the water).
    fn step(&mut self, h: f32, floor: &dyn Fn(Vec3) -> f32, open: &dyn Fn(Vec2) -> bool) {
        self.age += h;
        if self.asleep || self.taken.is_some() {
            return;
        }
        let r = self.shape.radius;
        self.vel.y -= G * h;
        let mut next = self.pos + self.vel * h;
        if !open(next.xz()) {
            // A wall, or the water's edge: it comes back off it, dulled.
            self.vel.x *= -0.3;
            self.vel.z *= -0.3;
            next = self.pos + Vec3::Y * self.vel.y * h;
        }
        let under = |p: Vec3| floor(p.with_y(self.level));
        let ground = under(next);
        let touching = next.y <= ground + r;
        if touching {
            // The lie of the ground here, from the ground itself.
            let e = 0.25;
            let dx = under(next + Vec3::X * e) - under(next - Vec3::X * e);
            let dz = under(next + Vec3::Z * e) - under(next - Vec3::Z * e);
            let n = Vec3::new(-dx, 2. * e, -dz).normalize();
            let into = self.vel.dot(n);
            if into < 0. {
                let hard = -into > DEAD;
                self.vel -= n * into * (1. + if hard { self.shape.bounce } else { 0. });
                if hard {
                    self.knocks += 1;
                    // A knock takes some of the speed along the ground with
                    // it and sets the thing turning the way it is going.
                    let along = self.vel - n * self.vel.dot(n);
                    self.vel -= along * 0.25;
                    self.spin = self.spin * 0.5 + n.cross(along) / r.max(0.05) * 0.35;
                }
            }
            next.y = ground + r;
            self.level = ground;
            let along = self.vel - n * self.vel.dot(n);
            let speed = along.length();
            let lost = self.shape.drag * h;
            self.vel -= if speed <= lost { along } else { along / speed * lost };
            // On the ground it turns only as fast as it travels, and it
            // ends up lying along the ground, not standing on its end.
            let rolling = n.cross(self.vel) / r.max(0.05);
            self.spin += (rolling - self.spin) * (h * 14.).min(1.);
            let axis = self.turn * Vec3::Y;
            let up = axis.dot(n).clamp(-1., 1.);
            let over = axis.cross(n).try_normalize().unwrap_or_else(|| n.any_orthonormal_vector());
            self.turn = Quat::from_axis_angle(over, -up.asin() * (h * 9.).min(1.)) * self.turn;
            self.quiet = if self.vel.length() < STILL && up.abs() < 0.08 { self.quiet + h } else { 0. };
            if self.quiet > SETTLE {
                self.asleep = true;
                self.vel = Vec3::ZERO;
                self.spin = Vec3::ZERO;
            }
        } else {
            self.quiet = 0.;
        }
        self.pos = next;
        if self.spin != Vec3::ZERO {
            self.turn = (Quat::from_scaled_axis(self.spin * h) * self.turn).normalize();
        }
    }
}

#[derive(Default)]
pub struct Store {
    things: Vec<Thing>,
    /// How many things have been let go, so no two fly alike.
    count: u32,
}

pub type Dropped = std::sync::Mutex<Store>;

/// Everything lying about, for whoever wants to look.
pub fn things(feed: &Feed) -> Vec<Thing> {
    feed.dropped.lock().map(|s| s.things.clone()).unwrap_or_default()
}

pub fn clear(feed: &Feed) {
    if let Ok(mut store) = feed.dropped.lock() {
        store.things.clear();
    }
}

/// `who`, on their way down, lets go of the thing `key` at `at`. Nothing
/// happens if it is already out of their hand.
fn release(feed: &Feed, store: &mut Store, who: usize, key: Key, shape: Shape, at: Transform, hand: Vec3) {
    if store.things.iter().any(|t| t.who == who && t.key == key) {
        return;
    }
    let home = crate::sample_pose(feed, who).0;
    // Come upon already on the ground, it lies the way they are facing.
    let (way, rate) = crate::tumble::toppling(feed, who).unwrap_or_else(|| {
        let lie = crate::tumble::lying(feed, who).map(|[feet, _, head]| (head - feet).xz().normalize_or_zero());
        (lie.filter(|w| *w != Vec2::ZERO).unwrap_or(Vec2::X), 0.)
    });
    store.count += 1;
    let thing = Thing::let_go(who, key, shape, at, way, rate, hand, home, store.count);
    store.things.push(thing);
}

/// Where the lamp `who` carries is, if it is out of their hand; `hung` is
/// where it would hang from their fist. Someone going over lets go of it.
pub fn lamp(feed: &Feed, who: usize, hung: Vec3) -> Option<(Vec3, Quat)> {
    let mut store = feed.dropped.lock().ok()?;
    if crate::tumble::floored(feed, who) {
        release(feed, &mut store, who, Key::Lamp, Shape::LAMP, Transform::from_translation(hung), Vec3::ZERO);
    }
    let t = store.things.iter().find(|t| t.who == who && t.key == Key::Lamp)?;
    let shown = t.shown(Transform::from_translation(hung));
    Some((shown.translation, shown.rotation))
}

/// One frame for everything out of somebody's hand: it moves, and its
/// owner is told where it is.
pub fn step(feed: &Feed, dt: f32) {
    let Ok(mut store) = feed.dropped.lock() else { return };
    if store.things.is_empty() {
        return;
    }
    let walls = crate::tumble::barriers(feed);
    let dt = dt.min(0.1);
    let n = (dt * RATE).ceil().max(1.) as usize;
    let h = dt / n as f32;
    let floor = |p: Vec3| crate::roadbed::stand(feed, crate::ground_walker(feed, p)).y;
    for t in store.things.iter_mut().filter(|t| !t.asleep && t.taken.is_none()) {
        let level = t.level;
        let open = |p: Vec2| crate::tumble::open(feed, &walls, level, p);
        for _ in 0..n {
            t.step(h, &floor, &open);
        }
    }
    for t in store.things.iter_mut().filter(|t| t.asleep || t.taken.is_some()) {
        t.age += dt;
    }
    // Each owner goes for the first thing of theirs; the hand closes on
    // it partway through the stoop, and it is theirs again when they are
    // upright.
    let mut seen: Vec<usize> = vec![];
    let mut gone: Vec<usize> = vec![];
    for (k, t) in store.things.iter_mut().enumerate() {
        if !crate::tumble::busy(feed, t.who) || t.age > FORGOTTEN {
            gone.push(k);
            continue;
        }
        if seen.contains(&t.who) {
            continue;
        }
        seen.push(t.who);
        match crate::tumble::stooping(feed, t.who) {
            Some(bent) if bent > GRASP => t.taken = Some((bent - GRASP) / (0.92 - GRASP)),
            Some(_) => {}
            None if t.taken.is_some() => gone.push(k),
            None => crate::tumble::send(feed, t.who, t.spot()),
        }
    }
    for k in gone.into_iter().rev() {
        store.things.remove(k);
    }
    // Whoever has nothing left on the ground has nothing to go after.
    for who in crate::tumble::errands(feed) {
        if !store.things.iter().any(|t| t.who == who) && crate::tumble::stooping(feed, who).is_none() {
            crate::tumble::recall(feed, who);
        }
    }
}

pub fn run(feed: Res<Feed>, time: Res<Time<Real>>) {
    if feed.view.speed == u32::MAX || crate::tumble::held() {
        return;
    }
    if feed.view.speed > 20 {
        return clear(&feed);
    }
    step(&feed, time.delta_secs());
}

/// The back and arms of someone bending for what they dropped.
pub fn body(feed: &Feed, i: usize) -> Option<crate::labour::Acted> {
    const LOOSE: Vec3 = Vec3::new(-0.4, -0.92, 0.04);
    const REACHED: Vec3 = Vec3::new(0.3, -2.2, 0.42);
    let bent = crate::tumble::stooping(feed, i)?;
    let person = &feed.data.people[i];
    if person.machine.is_some() || crate::figure::resident_kind(&feed.data, person) == crate::figure::FigureKind::Dragon {
        return None;
    }
    let f = smooth(bent / 0.42) * (1. - smooth((bent - 0.68) / 0.32));
    let right = Vec3::new(-LOOSE.x, LOOSE.y, LOOSE.z);
    // No deeper than a back bends from the hips with the feet under it:
    // past that the figure is tipped whole, like a plank.
    Some(crate::labour::posed(0.66 * f, 0., LOOSE, right.lerp(REACHED, f)))
}

/// What is going on, in a line for under the picture.
pub fn caption(feed: &Feed, i: usize) -> Option<String> {
    let store = feed.dropped.lock().ok()?;
    let t = store.things.iter().find(|t| t.who == i)?;
    let name = feed.data.people[i].name.split_whitespace().next().unwrap_or("");
    let what = match t.key {
        Key::Lamp => "lantern",
        Key::Held(_) if t.shape.stays => "barrow",
        Key::Held(_) => "things",
    };
    Some(if crate::tumble::floored(feed, i) {
        format!("{name} has let go of the {what}")
    } else if t.shape.stays {
        format!("{name} goes back for the {what}")
    } else {
        format!("{name} goes after the {what}")
    })
}

/// Lets go of whatever is drawn in the hands of anyone going over, and
/// draws each such thing where it now is. Runs once every figure and
/// everything on it has been placed for the frame.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn carry(
    feed: Res<Feed>,
    time: Res<Time<Real>>,
    held: Query<
        (
            Entity,
            Option<&crate::work_tools::HeldTool>,
            Option<&crate::household_goods::HeldEquipment>,
            Has<crate::hand_objects::RegistryProp>,
            Option<&crate::portage::Load>,
            &InheritedVisibility,
        ),
        Or<(
            With<crate::portage::Load>,
            With<crate::work_tools::HeldTool>,
            With<crate::household_goods::HeldEquipment>,
            With<crate::hand_objects::RegistryProp>,
            With<crate::labour::Held>,
        )>,
    >,
    parents: Query<&ChildOf>,
    figures: Query<&crate::scene::Figure>,
    children: Query<&Children>,
    mut globals: Query<&mut GlobalTransform>,
    mut locals: Query<&mut Transform>,
    mut before: Local<std::collections::HashMap<Entity, Vec3>>,
) {
    let down = crate::tumble::unsteady(&feed);
    let Ok(mut store) = feed.dropped.lock() else { return };
    if down.is_empty() && store.things.is_empty() {
        before.clear();
        return;
    }
    let dt = time.delta_secs().max(1e-3);
    let mut now = std::collections::HashMap::new();
    for (entity, tool, equipment, registry, load, seen) in &held {
        if !seen.get() || store.things.iter().any(|t| t.key == Key::Held(entity)) {
            continue;
        }
        // A load from work rides beside its carrier, not on their figure.
        let owner = load
            .map(|l| l.person())
            .or_else(|| parents.iter_ancestors(entity).find_map(|e| figures.get(e).ok()).map(|f| f.0));
        let Some(who) = owner.filter(|w| down.contains(w)) else { continue };
        let Ok(at) = globals.get(entity).map(|g| g.compute_transform()) else { continue };
        // How fast the hand was going, from where the thing was last frame.
        now.insert(entity, at.translation);
        if !crate::tumble::floored(&feed, who) {
            continue;
        }
        let hand = before.get(&entity).map_or(Vec3::ZERO, |was| (at.translation - *was) / dt);
        let shape = match (tool, equipment, registry) {
            _ if load.is_some() => load.unwrap().dropped(),
            (Some(tool), ..) => tool.dropped(),
            (_, Some(equipment), _) => equipment.dropped(),
            _ => Shape::HAND,
        };
        release(&feed, &mut store, who, Key::Held(entity), shape, at, hand);
    }
    *before = now;
    store.things.retain(|t| match t.key {
        Key::Held(entity) => globals.contains(entity),
        Key::Lamp => true,
    });
    for t in &store.things {
        let Key::Held(entity) = t.key else { continue };
        let Ok(was) = globals.get(entity).map(|g| g.affine()) else { continue };
        let held = Transform::from_matrix(Mat4::from(was));
        let shown = t.shown(held);
        // The whole of it goes where the thing is, each piece as it was
        // to the rest.
        let moved = shown.compute_affine() * was.inverse();
        for piece in std::iter::once(entity).chain(children.iter_descendants(entity)) {
            if let Ok(mut global) = globals.get_mut(piece) {
                *global = GlobalTransform::from(Affine3A::from(moved * global.affine()));
            }
        }
        // Next frame its place in the hand is worked out afresh, so the
        // hand it goes back to is where the hand really is.
        if let Ok(mut local) = locals.get_mut(entity) {
            local.set_changed();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(_: Vec3) -> f32 {
        0.
    }

    fn fly(shape: Shape, floor: &dyn Fn(Vec3) -> f32, open: &dyn Fn(Vec2) -> bool) -> (Thing, f32) {
        let at = Transform::from_xyz(0., 0.9, 0.);
        let mut t = Thing::let_go(3, Key::Lamp, shape, at, Vec2::X, 2., Vec3::ZERO, Vec3::ZERO, 1);
        let mut high = 0f32;
        for _ in 0..(20. * RATE) as usize {
            t.step(1. / RATE, floor, open);
            high = high.max(t.pos.y);
            assert!(t.pos.y >= floor(t.pos) + shape.radius - 1e-3, "{:?} went through the ground", t.pos);
        }
        (t, high)
    }

    #[test]
    fn a_lantern_let_go_flies_knocks_and_lies_on_its_side() {
        let (t, high) = fly(Shape::LAMP, &flat, &|_| true);
        // Up out of the hand, away the way its owner fell, and down.
        assert!(high > 1.0, "{high}");
        assert!(t.pos.x > 0.8 && t.pos.x < 6., "{:?}", t.pos);
        assert!(t.asleep && t.knocks >= 2, "{t:?}");
        assert!((t.pos.y - Shape::LAMP.radius).abs() < 1e-3);
        // On its side: what was up is along the ground.
        assert!((t.turn * Vec3::Y).y.abs() < 0.1, "{:?}", t.turn * Vec3::Y);
    }

    #[test]
    fn a_pail_runs_away_down_a_slope_and_a_rake_does_not() {
        // One in six, falling toward +x.
        let slope = |p: Vec3| -p.x / 6.;
        let (pail, _) = fly(Shape::VESSEL, &slope, &|_| true);
        let (rake, _) = fly(Shape::long(1.6), &slope, &|_| true);
        assert!(rake.asleep && rake.pos.x < 5., "{:?}", rake.pos);
        assert!(pail.pos.x > rake.pos.x + 8., "pail {:?} rake {:?}", pail.pos, rake.pos);
        // A wall across the way stops it.
        let (stopped, _) = fly(Shape::VESSEL, &slope, &|p| p.x < 4.);
        assert!(stopped.pos.x < 4.01, "{:?}", stopped.pos);
    }

    #[test]
    fn a_barrow_stays_where_it_was_let_go() {
        let (t, _) = fly(Shape::HEAVY, &flat, &|_| true);
        assert_eq!(t.pos, Vec3::new(0., 0.9, 0.));
        assert_eq!(t.spot(), Vec3::ZERO);
    }

    /// Both halves of a frame, as the game does them.
    fn frame(feed: &Feed) {
        crate::tumble::advance(feed, 0.02);
    }

    /// Prints what a push in the town at night comes to, second by second.
    #[test]
    #[ignore]
    fn where_it_goes() {
        let feed = Feed::at(42, 5370);
        let aim = Vec2::new(259.8, 250.2);
        let mut near: Vec<(usize, Vec3)> = (0..feed.data.people.len())
            .filter(|&i| crate::tumble::meetable(&feed, i) && feed.data.rooms[feed.view.poses[i].room].outdoor)
            .map(|i| (i, crate::location(&feed, i)))
            .collect();
        near.sort_by(|a, b| a.1.xz().distance(aim).total_cmp(&b.1.xz().distance(aim)));
        for &(who, stood) in near.iter().take(2) {
            println!("{} ({who}) at {stood}", feed.data.people[who].name);
            crate::tumble::push(&feed, who, Vec3::X * 3.6, stood - Vec3::X * 2.);
            for k in 0..1200 {
                frame(&feed);
                let at = crate::location(&feed, who);
                let seen = lamp(&feed, who, at + Vec3::new(0.3, 0.6, 0.));
                if k % 25 == 0 {
                    println!(
                        "{:5.1}s body {:6.1} {:5.1} {:6.1} floored {} stoop {:?} lamp {:?} thing {:?}",
                        k as f32 * 0.02,
                        at.x,
                        at.y,
                        at.z,
                        crate::tumble::floored(&feed, who),
                        crate::tumble::stooping(&feed, who),
                        seen.map(|(p, _)| p),
                        things(&feed).first().map(|t| (t.pos, t.asleep, t.taken)),
                    );
                }
                if !crate::tumble::busy(&feed, who) {
                    break;
                }
            }
        }
    }

    #[test]
    fn whoever_is_floored_lets_go_of_the_lamp_and_goes_after_it() {
        let feed = Feed::at(42, 5060);
        let walls = crate::tumble::barriers(&feed);
        let who = (0..feed.data.people.len())
            .filter(|&i| crate::tumble::meetable(&feed, i))
            .find(|&i| {
                let at = crate::base_pose(&feed, i).0;
                let room = &feed.data.rooms[feed.view.poses[i].room];
                (room.outdoor || room.building == "outside")
                    && (0..12).all(|k| crate::tumble::open(&feed, &walls, at.y, at.xz() + Vec2::X * (k as f32 * 0.4)))
            })
            .expect("someone in the open");
        let stood = crate::location(&feed, who);
        let hung = |feed: &Feed| crate::location(feed, who) + Vec3::new(0.3, 0.6, 0.);
        // On their feet the lamp is in the hand.
        assert!(lamp(&feed, who, hung(&feed)).is_none());
        // A nudge is not a fall: they keep hold of it.
        crate::tumble::push(&feed, who, Vec3::X * 0.5, stood - Vec3::X * 2.);
        for _ in 0..60 {
            frame(&feed);
            assert!(lamp(&feed, who, hung(&feed)).is_none());
        }
        crate::tumble::push(&feed, who, Vec3::X * 3.6, stood - Vec3::X * 2.);
        let (mut left, mut far, mut bent, mut lifted) = (None, 0f32, false, false);
        let mut back = None;
        for k in 0..3000 {
            frame(&feed);
            let hand = hung(&feed);
            let Some((at, _)) = lamp(&feed, who, hand) else {
                if left.is_some() {
                    back = Some(k);
                    break;
                }
                continue;
            };
            left.get_or_insert(k);
            far = far.max(at.distance(hand));
            if crate::tumble::stooping(&feed, who).is_some() {
                // Bent over it, they are standing where it lies.
                bent = true;
                assert!(crate::location(&feed, who).xz().distance(things(&feed)[0].pos.xz()) < 1.6);
                lifted |= things(&feed)[0].taken.is_some_and(|f| f > 0.5);
            } else if !crate::tumble::floored(&feed, who) {
                // Nobody walks off without it.
                assert!(crate::tumble::busy(&feed, who));
            }
        }
        assert!(left.is_some(), "the lamp never left the hand");
        assert!(far > 1., "it went {far} m");
        assert!(bent && lifted, "bent {bent} lifted {lifted}");
        assert!(back.is_some(), "the lamp was never picked up");
        assert!(things(&feed).is_empty());
        // And then back to where the island has them.
        for _ in 0..1500 {
            frame(&feed);
        }
        assert!(!crate::tumble::busy(&feed, who));
        assert_eq!(crate::location(&feed, who), stood);
    }
}
