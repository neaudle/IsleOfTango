mod bridge;
mod panel;
mod scene;
use bevy::{
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui};
use bridge::*;
use scene::*;
use sim_core::Act;
#[derive(Resource)]
struct View {
    aim: Vec3,
    focus: Vec3,
    zoom: f32,
    span: f32,
    yaw: f32,
    tilt: f32,
    selected: usize,
    room: Option<usize>,
    follow: bool,
    inspect: bool,
    floor: usize,
    roofs: bool,
    cut: bool,
    options: [bool; 11],
    event: Option<u64>,
    history: bool,
    kind: String,
    person: String,
    place: String,
    after: String,
    pointer: bool,
    keyboard: bool,
    fps: f32,
    atlas: bool,
}
impl Default for View {
    fn default() -> Self {
        let aim = Vec3::new(86., 0., 347.);
        Self {
            aim,
            focus: aim,
            zoom: 316.,
            span: 316.,
            yaw: -0.57,
            tilt: 0.67,
            selected: 0,
            room: None,
            follow: false,
            inspect: false,
            floor: 1,
            roofs: true,
            cut: false,
            options: [
                false, false, false, false, false, false, false, false, true, false, true,
            ],
            event: None,
            history: false,
            kind: String::new(),
            person: String::new(),
            place: String::new(),
            after: String::new(),
            pointer: false,
            keyboard: false,
            fps: 0.,
            atlas: false,
        }
    }
}
fn main() {
    let seed = match std::env::args().nth(1).as_deref() {
        Some("random") => rand::random_range(1..=999_999_999),
        Some(value) => value.parse().unwrap_or(42),
        None => 42,
    };
    println!("Preview seed: {seed}");
    App::new()
        .insert_resource(Feed::new(seed))
        .init_resource::<View>()
        .insert_resource(ClearColor(color(0x89a9b1)))
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: format!("Tango / Island survey - Seed {seed}"),
                resolution: (1440, 900).into(),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(EguiPlugin::default())
        .add_systems(Startup, setup)
        .add_systems(Update, (control, animate, capture).chain())
        .add_systems(EguiPrimaryContextPass, panel::panel)
        .run();
}
fn capture(
    mut commands: Commands,
    mut frame: Local<u32>,
    mut v: ResMut<View>,
    keys: Res<ButtonInput<KeyCode>>,
    mut exit: MessageWriter<AppExit>,
    feed: Res<Feed>,
) {
    *frame += 1;
    let test = std::env::args().any(|s| s == "--capture");
    if keys.just_pressed(KeyCode::F12) || test && matches!(*frame, 55 | 115 | 170 | 235 | 300 | 370)
    {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!("target/tango-{}.png", *frame)));
    }
    if test {
        match *frame {
            62 => {
                v.inspect = true;
                v.follow = true;
                v.zoom = 38.;
                v.options[0] = true;
                let _ = feed.input.try_send(Cmd::Rate(100));
            }
            122 => {
                v.follow = false;
                v.inspect = false;
                v.atlas = true;
                v.history = true;
            }
            178 => {
                v.atlas = false;
                v.history = false;
                v.inspect = true;
                let cafe = feed
                    .data
                    .objects
                    .iter()
                    .find(|o| o.key == "reach-main")
                    .unwrap()
                    .room;
                v.room = Some(cafe);
                v.aim = center(&feed.data.rooms[cafe]);
                v.options[0] = false;
                v.zoom = 37.;
                v.floor = 0;
            }
            242 => {
                v.inspect = false;
                v.room = None;
                v.zoom = 780.;
                v.floor = 1;
                v.aim = Vec3::new(20420., 0., 350.);
                v.focus = v.aim;
                v.options[2] = true;
            }
            310 => {
                v.selected = 50;
                v.follow = true;
                v.inspect = true;
                v.zoom = 19.;
                v.span = 19.;
                v.focus = location(&feed, 50);
                v.yaw = (50.0 * 1.71) + 0.98;
                v.tilt = 0.28;
                v.options[2] = false;
                v.options[8] = false;
                v.options[10] = false;
                let _ = feed.input.try_send(Cmd::Select(50));
                let _ = feed.input.try_send(Cmd::Rate(0));
            }
            395 => {
                exit.write(AppExit::Success);
            }
            _ => {}
        }
    }
}
fn control(
    mut feed: ResMut<Feed>,
    mut v: ResMut<View>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    time: Res<Time>,
    cam: Single<(&mut Transform, &mut Projection), With<Camera3d>>,
) {
    feed.refresh();
    let dt = time.delta_secs().min(0.1);
    v.fps = v.fps * 0.93 + 0.07 / dt.max(0.001);
    let held = |k| if keys.pressed(k) { 1.0 } else { 0.0 };
    let rot = Quat::from_rotation_y(v.yaw);
    if !v.keyboard {
        use KeyCode::*;
        if keys.just_pressed(KeyR) {
            *v = View::default()
        }
        if keys.just_pressed(Space) {
            let _ = feed
                .input
                .try_send(Cmd::Rate(if feed.view.speed == 0 { 10 } else { 0 }));
        }
        if keys.just_pressed(ArrowRight) {
            let _ = feed.input.try_send(Cmd::Step);
        }
        v.yaw += (held(KeyQ) - held(KeyE)) * dt * 1.7;
        v.tilt = (v.tilt + dt * (held(ArrowUp) - held(ArrowDown))).clamp(0.2, 1.57);
        let mut pan = Vec3::new(held(KeyD) - held(KeyA), 0., held(KeyS) - held(KeyW)) * dt;
        if mouse.pressed(MouseButton::Middle) && !v.pointer {
            pan -= Vec3::new(motion.delta.x, 0., motion.delta.y / v.tilt.sin()) / 800.;
        }
        if pan != Vec3::ZERO {
            v.follow = false;
            let span = v.span;
            v.aim += rot * pan * span
        }
    }
    if !v.pointer {
        v.zoom = (v.zoom * (-scroll.delta.y.clamp(-6., 6.) * 0.16).exp()).clamp(7., 1800.)
    }
    if v.follow {
        v.aim = location(&feed, v.selected);
        v.floor = usize::from(v.aim.y > 1.);
        v.aim.y += if feed.data.people[v.selected].machine.is_some() {
            5.6
        } else {
            1.0
        }
    }
    let alpha = 1. - (-12. * dt).exp();
    v.focus = v.focus.lerp(v.aim, alpha);
    v.span += (v.zoom - v.span) * alpha;
    let (mut camera, mut proj) = cam.into_inner();
    if let Projection::Orthographic(p) = &mut *proj {
        p.scaling_mode = bevy::camera::ScalingMode::FixedVertical {
            viewport_height: v.span,
        };
    }
    let dir = rot * Vec3::new(0., v.tilt.sin(), v.tilt.cos());
    *camera = Transform::from_translation(v.focus + dir * (v.span * 0.95 + 20.))
        .looking_at(v.focus, Vec3::Y)
}
// Display offsets spread occupants around an otherwise shared activity anchor.
fn location(feed: &Feed, i: usize) -> Vec3 {
    let f = &feed.view;
    let a = &f.poses[i];
    let point = |j: usize| {
        let r = &feed.data.rooms[j];
        let p = center(r);
        let offset = if r.building == "outside" { 5. } else { 1. };
        let t = i as f32 * 2.39996;
        p + Vec3::new(t.cos(), 0., t.sin()) * (1.3 + (i % 5) as f32 * 0.55) * offset
    };
    let t = ((f.visual_time() - a.start as f64) / (a.end - a.start) as f64).clamp(0., 1.) as f32;
    if a.room == a.target {
        if a.act == Act::Eat {
            return center(&feed.data.rooms[a.room])
                + facing(&feed.data, a.room)
                    * chair(
                        feed.data.objects.iter().find(|o| o.room == a.room).unwrap(),
                        a.seat.unwrap(),
                    );
        }
        return point(a.room);
    }
    let r = &feed.data.rooms[a.room];
    let dest = &feed.data.rooms[a.target];
    let x = center(r);
    let y = center(dest);
    if r.z != dest.z {
        let s = if r.z == 0. { t } else { 1. - t };
        return Vec3::new(x.x, s * 4., x.z + 4. - s * 8.);
    }
    if t < 0.08 {
        point(a.room).lerp(x, t / 0.08)
    } else if t > 0.92 {
        y.lerp(point(a.target), (t - 0.92) / 0.08)
    } else {
        x.lerp(y, (t - 0.08) / 0.84)
    }
}
fn animate(
    feed: Res<Feed>,
    v: Res<View>,
    mut people: Query<(&Figure, &mut Transform, &mut Visibility), Without<Part>>,
    mut limbs: Query<(&Limb, &mut Transform), Without<Figure>>,
    mut parts: Query<(&Part, &Transform, &mut Visibility), (Without<Figure>, Without<Limb>)>,
) {
    let d = &feed.data;
    let now = feed.view.visual_time() as f32;
    for (part, wall_pose, mut vis) in &mut parts {
        let r = &d.rooms[part.room];
        let inspecting = v.inspect
            && d.rooms[v.room.unwrap_or(feed.view.poses[v.selected].room)].building == r.building;
        let hide = r.z > 0. && v.floor == 0
            || part.roof && (!v.roofs || inspecting || v.span < 45.)
            || part.wall
                && (v.cut
                    || inspecting
                        && v.span < 90.
                        && (wall_pose.translation - center(r))
                            .dot(Quat::from_rotation_y(v.yaw) * Vec3::Z)
                            > 0.);
        vis.set_if_neq(if hide {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
    for (Figure(i), mut tr, mut vis) in &mut people {
        let i = *i;
        let a = &feed.view.poses[i];
        let p = location(&feed, i);
        *vis = if p.y > 3.9 && v.floor == 0 {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        let dir = if let Some(j) = a.partner {
            location(&feed, j) - p
        } else {
            center(&d.rooms[a.target]) - center(&d.rooms[a.room])
        };
        let yaw = if a.act == Act::Eat {
            let dir = facing(d, a.room) * Vec3::Z;
            dir.x.atan2(dir.z)
                + if a.seat.unwrap() % 6 < 3 {
                    0.
                } else {
                    std::f32::consts::PI
                }
        } else if dir.length() > 0.1 {
            dir.x.atan2(dir.z)
        } else {
            i as f32 * 1.71
        };
        let wave = (now * 11. + i as f32).sin();
        let (pitch, h) = match a.act {
            Act::Sleep | Act::Wake => (1.57, 0.36),
            Act::Work | Act::Assist => (0.18 + wave * 0.11, 0.),
            Act::Talk => (wave * 0.09, 0.),
            Act::Rest | Act::Eat => (0.13, -0.35),
            Act::Travel => (0.05, wave.abs() * 0.07),
            _ => (0., 0.),
        };
        tr.translation = p + Vec3::Y * (0.19 + h);
        tr.rotation = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch);
    }
    for (l, mut tr) in &mut limbs {
        let a = &feed.view.poses[l.0];
        let angle = match a.act {
            Act::Travel => l.1 * (now * 11.).sin() * 0.62,
            Act::Eat | Act::Rest => -1.32,
            _ => 0.,
        };
        tr.rotation = Quat::from_rotation_x(angle);
        tr.translation.y = 0.7 - 0.35 * angle.cos();
        tr.translation.z = -0.35 * angle.sin();
    }
}
