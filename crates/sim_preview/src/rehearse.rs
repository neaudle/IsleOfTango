//! A rehearsal: a development rig for looking at acting in a still.
//!
//! A still capture freezes the world, so no line is ever on screen in one
//! and nobody acts. When `target/rehearse.txt` exists, a `--capture-town`
//! run takes the talking pair nearest its aim, gives one of them a line of
//! the named feeling at the named moment, and photographs the two from
//! beside them instead of from overhead. The file is one line of
//! `key=value` fields, all optional:
//!
//! `tone=sorry age=0.8 pair=0 swap=0 dist=4.5 side=1 around=0 height=1.2 fov=24 ui=0 settle=1.8`
//!
//! `pair` counts outward from the aim, `swap=1` lets the other one speak,
//! `around` swings the camera in degrees round the pair, `settle` is how
//! many real seconds they get to step into the pose, and `part=spoke` shows
//! the pose held after the words. `tone` also takes the gestures (`greet`,
//! `yes`, `no`, `shrug`, `think`, `point`, `count`); `habit=folded` gives
//! everyone with idle hands that way of standing (`folded`, `hips`, `pouch`,
//! `clasped`, `hip`, `chin`, `nape`, `hug`) in place of their own, and
//! `quiet=1` stages no line, to see how they stand between lines. `close=1` is a portrait of the speaker's
//! face from where the listener stands and `close=2` of the listener's
//! (`height` is then the height of the face; capture with a small `span`,
//! since the overview draws people larger than life). `walk=1.5` rehearses the feet instead:
//! the speaker walks away for that many seconds, stops and turns back, and
//! `settle` picks the moment (the walk begins at 0.4). `handoff=1` stages
//! the delivery bot instead: it stands loaded at a shop with someone in,
//! `deliver=8` sets its bag down eight seconds in, and `settle` picks the
//! moment (the run prints where the pad is, to aim the capture at).
//! `gull=9` looks at the gull at somebody's dinner nearest the aim, nine
//! seconds after it came down (`sim_core`'s ignored
//! `snatch::tests::a_month_of_gulls` lists minutes and places).
//! `pass=5` looks at the two people passing on the lane nearest the aim,
//! five seconds after they are taken up (they come level at about 5.8;
//! `sim_core`'s ignored `passing::tests::where_to_look` lists minutes and
//! places).
//! `fall=3.6` pushes whoever stands out of doors nearest the aim that hard
//! (metres a second; `pair=1` the next nearest, `close=1` only someone with
//! a tool or a pot in hand, `around=180` the other way) and watches what
//! they were holding leave the hand (`dropped`); `settle` picks the moment
//! and `bent=0.5` stops instead halfway through the stoop to pick it up.
//! `pitch=4`
//! alone stages nothing and takes an ordinary capture with the football
//! pitch four seconds past the minute, for what happens after the whistle.
//! `runaway=7` stages a loaded hand cart getting away at the steepest place
//! on the made way within 220 m of the aim and holds it seven seconds in
//! (`sim_core`'s ignored `runaway::tests::where_the_hills_are` lists the
//! pitches; the hauler and two walkers are whoever is nearest, borrowed for
//! the still).
//! `meal=0.5` looks at whoever is eating on their feet nearest the aim,
//! halfway through the bowl (`standing_meal`).
//! `gangway=4` looks at whoever a launch has left standing over the water
//! at the landing nearest the aim, four seconds after they hung back to be
//! last off (`sim_core`'s ignored `gangway::tests::when` lists minutes and
//! berths; capture at that minute).
//! `ride=30` likewise shows everyone on a bicycle thirty seconds past the
//! minute and `skid=1.2` every bicycle that has just gone from under its
//! rider that long after (`sim_core`'s ignored
//! `cycling::tests::where_to_look` lists minutes and places). The file is `rehearse.txt` in the working
//! directory (git ignores it; the render sandbox does not see `target`) or
//! `target/rehearse.txt`. Nothing reads it outside a town capture, and with
//! no file a capture is what it always was.
use crate::bridge::Feed;
use crate::cast::acting::{Cue, Part, Tone};
use crate::scene::Figure;
use bevy::prelude::*;
use sim_core::Act;

/// The second is for a render sandbox that does not share `target`; git
/// ignores it.
pub const FILES: [&str; 2] = ["target/rehearse.txt", "rehearse.txt"];
const FILE: &str = FILES[0];

#[derive(Debug, Clone, PartialEq, Default)]
struct Bot {
    /// Stage the delivery bot handing a bag over at a shop instead of a
    /// talk (`handoff=1`), with the bag set down `deliver` seconds in
    /// (0 for never).
    handoff: bool,
    deliver: f32,
    /// Take the wheel of the bot instead (`drive=W,W,WA,B`): the keys held
    /// for each half second in turn, W A S D, B for the brake, L for the
    /// range lever in low (it is in high in any step without one) and a dot
    /// for none; the last are held until `settle`. `chase=1` photographs
    /// it from the seat behind the bot that the player has.
    drive: String,
    chase: bool,
    /// Stage the bot at the yard shed nearest the aim (`shed=1`: it starts
    /// a run-up from the wall and `drive` is what it does; `shed=2`: the
    /// wall is already holed, the owner has agreed terms and the bot holds
    /// board after board across the gap).
    shed: u8,
}

#[derive(Debug, Clone, PartialEq, Default)]
struct Incidents {
    /// Look at two people shifting crates instead of two talking
    /// (`haul=40` holds every such job forty seconds in, and `haul=1000.5`
    /// half a second after a handle first gets away; see `haul`).
    haul: bool,
    /// Look at an armful of shopping going down instead (`spill=2.5`
    /// holds every spill that many seconds in; see `spill`).
    spill: bool,
    /// Look at an umbrella the wind has instead (`gust=6` holds every
    /// gust that many seconds in; see `gust`).
    gust: bool,
    /// Stage a loaded hand cart getting away at the steepest place on the
    /// made way nearest the aim (`runaway=7` holds it that many seconds
    /// in; see `runaway::stage`).
    runaway: bool,
    /// Look at a gull at somebody's dinner instead (`gull=9` holds every
    /// raid that many seconds in; see `snatch`).
    gull: bool,
    /// Look at a tail coming round into somebody instead (`tail=3.4`
    /// holds every sweep that many seconds in; see `sweep`).
    tail: bool,
    /// Look at somebody left standing over the water at a landing
    /// instead (`gangway=4` holds every gap that many seconds in; see
    /// `gangway`).
    gangway: bool,
    /// The newest noticed absence (`observer::habit`): 1 stands beside the
    /// regular who noticed, 2 beside the one who was missed.
    trail: u8,
    /// Look at a trouble being pointed out instead (`point=0` opens the
    /// card for the trouble nearest the aim; `point=2` points it out to
    /// the second person on the card and photographs their answer, with
    /// the trouble beyond them).
    point: Option<usize>,
    /// Look at two people passing on the lane instead (`pass=4.5` holds
    /// every pass that many seconds after the two are taken up, 7.5 m
    /// each from where they come level; see `passing`).
    pass: bool,
    /// Look at whoever is eating on their feet nearest the aim instead
    /// (`meal=0.5` halfway through the bowl, `meal=0.9` drinking the last
    /// of it; `pair=1` the next nearest; see `standing_meal`).
    meal: bool,
    /// Push whoever stands nearest the aim out of doors this hard, metres
    /// a second (`fall=3.6` puts a grown adult on the ground, and whatever
    /// they were holding goes with it; `around` turns the push, `settle`
    /// picks the moment).
    fall: f32,
    bent: f32,
}

impl Bot {
    fn keys(&self, held: f32) -> &str {
        let mut steps = self.drive.split(',');
        let mut keys = steps.next().unwrap_or_default();
        for step in steps.take((held / 0.5) as usize) {
            keys = step;
        }
        keys
    }
}

#[derive(Resource, Debug, Clone, PartialEq)]
pub struct Rehearsal {
    pub tone: Tone,
    pub age: f32,
    pub part: Part,
    pub nth: usize,
    pub swap: bool,
    pub dist: f32,
    pub side: f32,
    pub around: f32,
    pub height: f32,
    pub fov: f32,
    /// Metres the camera stands above what it looks at (`rise=4` looks
    /// down into a crowd).
    pub rise: f32,
    pub ui: bool,
    /// Speaker and listener, once found.
    pub pair: Option<(usize, usize)>,
    /// Real seconds the pair is given to step into the pose.
    pub settle: f32,
    /// Seconds the speaker walks away before stopping and turning back to
    /// the listener; 0 for a line said standing. The shot follows them.
    pub walk: f32,
    /// `pitch=SECONDS` only moves the football pitch on past the minute.
    pub pitch: bool,
    /// `soccer=SECONDS` uses the live Tango TV camera and score strip.
    soccer: bool,
    /// A portrait instead of the two-shot: 1 looks at the speaker's face
    /// from where the listener stands, 2 at the listener's. `height` is
    /// then the height of the face and `around` swings off the line
    /// between them.
    pub close: u8,
    /// Stage no line at all (`quiet=1`), to see how they stand between
    /// lines.
    pub quiet: bool,
    incidents: Incidents,
    bot: Bot,
    /// The asking sent, and how many answers there were before it.
    asked: Option<u32>,
    /// The way they walk, once found.
    pub away: Vec3,
    /// The shot may be taken.
    pub ready: bool,
    waited: u32,
    held: f32,
}

impl Default for Rehearsal {
    fn default() -> Self {
        Self {
            tone: Tone::Plain,
            age: 0.8,
            part: Part::Speaking,
            nth: 0,
            swap: false,
            dist: 4.5,
            side: 1.,
            around: 0.,
            height: 1.2,
            fov: 24.,
            rise: 0.,
            ui: false,
            pair: None,
            settle: 1.8,
            walk: 0.,
            pitch: false,
            soccer: false,
            close: 0,
            quiet: false,
            incidents: Incidents::default(),
            bot: Bot::default(),
            asked: None,
            away: Vec3::ZERO,
            ready: false,
            waited: 0,
            held: 0.,
        }
    }
}

pub fn parse(text: &str) -> Result<Rehearsal, String> {
    let mut r = Rehearsal::default();
    for field in text.split_whitespace() {
        let (key, value) = field.split_once('=').ok_or_else(|| format!("{field}: want key=value"))?;
        let number = || value.parse::<f32>().map_err(|_| format!("{field}: not a number"));
        let mut hold = |active: &mut bool, stage: fn(f32)| -> Result<(), String> {
            stage(number()?);
            *active = true;
            r.quiet = true;
            Ok(())
        };
        match key {
            "tone" => {
                r.tone = Tone::ALL
                    .into_iter()
                    .find(|tone| format!("{tone:?}").eq_ignore_ascii_case(value))
                    .ok_or_else(|| format!("{value}: no such feeling"))?
            }
            "part" => {
                r.part = match value {
                    "speaking" => Part::Speaking,
                    "spoke" => Part::Spoke,
                    _ => return Err(format!("{value}: want speaking or spoke")),
                }
            }
            "age" => r.age = number()?,
            "pair" => r.nth = number()? as usize,
            "swap" => r.swap = number()? != 0.,
            "dist" => r.dist = number()?.clamp(1., 40.),
            "side" => r.side = if number()? < 0. { -1. } else { 1. },
            "around" => r.around = number()?,
            "height" => r.height = number()?,
            "fov" => r.fov = number()?.clamp(5., 90.),
            "rise" => r.rise = number()?.clamp(0., 40.),
            "ui" => r.ui = number()? != 0.,
            "settle" => r.settle = number()?.clamp(0., 60.),
            "walk" => r.walk = number()?.clamp(0., 10.),
            "close" => r.close = number()? as u8,
            // Everyone with idle hands stands in this one habit (`business`).
            "habit" => crate::business::force(value)?,

            "handoff" => r.bot.handoff = number()? != 0.,
            "deliver" => r.bot.deliver = number()?.clamp(0., 60.),
            "drive" => r.bot.drive = value.to_string(),
            "chase" => r.bot.chase = number()? != 0.,
            "shed" => r.bot.shed = number()? as u8,

            "quiet" => r.quiet = number()? != 0.,
            "haul" => hold(&mut r.incidents.haul, crate::haul::hold)?,
            // Someone missed from their usual place: `trail=look` follows the
            // regular who noticed, `trail=found` the one who was missed, with
            // the interface on, as a viewer who pressed Find would have it.
            "trail" => {
                r.incidents.trail = match value {
                    "look" => {
                        crate::observer::habit::hold(1.6);
                        1
                    }
                    "found" => 2,
                    _ => return Err(format!("{value}: want look or found")),
                };
                r.ui = true;
                r.quiet = true;
            }
            "spill" => hold(&mut r.incidents.spill, crate::spill::hold)?,
            "gust" => hold(&mut r.incidents.gust, crate::gust::hold)?,
            "runaway" => hold(&mut r.incidents.runaway, crate::runaway::hold)?,
            "gull" => hold(&mut r.incidents.gull, crate::snatch::hold)?,
            "tail" => hold(&mut r.incidents.tail, crate::sweep::hold)?,
            "gangway" => hold(&mut r.incidents.gangway, crate::gangway::hold)?,
            "point" => r.incidents.point = Some(number()? as usize),
            "bent" => r.incidents.bent = number()?.clamp(0., 1.),
            "fall" => {
                r.incidents.fall = number()?.clamp(0., 8.);
                r.quiet = true;
            }
            "pass" => hold(&mut r.incidents.pass, crate::passing::hold)?,
            "meal" => {
                hold(&mut r.incidents.meal, crate::standing_meal::hold)?;
                r.quiet = true;
            }
            // The pitch this many seconds past the minute, and nothing else staged.
            "soccer" => {
                crate::field_game::ahead(number()?);
                r.soccer = true;
            }
            "pitch" => {
                crate::field_game::ahead(number()?);
                r.pitch = true;
            }
            // Bicycles this many seconds past the minute, and nothing else staged.
            "ride" => {
                crate::cycling::ahead(number()?);
                r.pitch = true;
            }
            // Every bicycle spill lately begun, this many seconds in.
            "skid" => {
                crate::cycling::hold(number()?);
                r.pitch = true;
            }
            // The rope this many seconds past the minute, and nothing else staged.
            "rope" => {
                crate::ring::ahead(number()?);
                r.pitch = true;
            }
            _ => return Err(format!("{key}: unknown field")),
        }
    }
    Ok(r)
}

/// The rehearsal asked for, in a town capture only.
pub fn load(args: &[String]) -> Option<Rehearsal> {
    if !args.iter().any(|a| a == "--capture-town") {
        return None;
    }
    let text = FILES.iter().find_map(|file| std::fs::read_to_string(file).ok())?;
    match parse(&text) {
        Ok(r) if r.pitch => None,
        Ok(r) => Some(r),
        Err(why) => {
            eprintln!("{FILE}: {why}");
            std::process::exit(2);
        }
    }
}

/// Where the camera stands for two people at `a` (speaking) and `b`.
pub fn camera(r: &Rehearsal, a: Vec3, b: Vec3) -> crate::free_camera::Pose {
    let mid = a.midpoint(b);
    let along = (a - b).with_y(0.).normalize_or(Vec3::X);
    let across = Vec3::new(-along.z, 0., along.x) * r.side;
    let out = Quat::from_rotation_y(r.around.to_radians() * r.side) * across;
    let target = mid + Vec3::Y * r.height;
    let eye = target + out * r.dist + Vec3::Y * (0.25 + r.rise);
    crate::free_camera::Pose {
        eye,
        forward: (target - eye).normalize(),
        target,
        fov_deg: r.fov,
        form: "at",
    }
}

/// Where the camera stands to look into the face of someone at `face` who
/// is turned toward `other`.
pub fn portrait(r: &Rehearsal, face: Vec3, other: Vec3) -> crate::free_camera::Pose {
    let toward = (other - face).with_y(0.).normalize_or(Vec3::X);
    let out = Quat::from_rotation_y(r.around.to_radians() * r.side) * toward;
    let target = face + Vec3::Y * r.height;
    let eye = target + out * r.dist + Vec3::Y * 0.05;
    crate::free_camera::Pose {
        eye,
        forward: (target - eye).normalize(),
        target,
        fov_deg: r.fov,
        form: "at",
    }
}

/// Find the pair and put the camera beside them. The capture waits for it.
pub fn frame(
    mut commands: Commands,
    mut r: ResMut<Rehearsal>,
    feed: Res<Feed>,
    mut view: ResMut<crate::View>,
    figures: Query<(&Figure, &GlobalTransform)>,
    time: Res<Time>,
    real: Res<Time<Real>>,
    mut exit: MessageWriter<AppExit>,
    mut watch: ResMut<crate::observer::Watch>,
) {
    if r.soccer {
        r.waited += 1;
        if r.waited == 3 {
            let Some(game) = &feed.view.field_game else {
                eprintln!("No soccer at minute {}", feed.view.minute);
                exit.write(AppExit::error());
                return;
            };
            watch.soccer(&mut view, &feed, game);
            r.ready = true;
        }
        return;
    }
    if r.incidents.trail > 0 {
        r.waited += 1;
        if r.waited < 12 {
            return;
        }
        if r.pair.is_none() {
            // The question asked this very minute, if one was; else the
            // newest look.
            let minute = feed.view.minute;
            let asked = feed
                .view
                .missed
                .iter()
                .rev()
                .find(|m| m.asked.is_some_and(|(at, _)| at <= minute && minute <= at + 3));
            let Some(m) = asked.or(feed.view.missed.last()).cloned() else {
                if r.waited > 400 {
                    eprintln!("rehearsal: nobody has been missed by minute {}", feed.view.minute);
                    exit.write(AppExit::error());
                }
                return;
            };
            let d = &feed.data;
            let who = if r.incidents.trail == 1 { m.by } else { m.who };
            let report = format!(
                "rehearsal: {} ({}) missed {} ({}) at {} at minute {}; they were at {}, {}; open {}",
                d.people[m.by].name,
                m.by,
                d.people[m.who].name,
                m.who,
                d.rooms[m.usual].name,
                m.at,
                d.rooms[m.instead.room].name,
                m.instead.doing(d),
                m.asked.is_none(),
            );
            println!("{report}");
            let _ = std::fs::write("rehearse.log", report);
            crate::navigation::go(
                &mut view,
                &feed,
                &mut watch,
                crate::finder::destination(crate::finder::Target::Resident(who), crate::finder::Action::Follow),
                crate::navigation::Source::WatchActivity,
            );
            view.quiet_ui = true;
            r.pair = Some((m.by, m.who));
        }
        r.held = (r.held + time.delta_secs().min(0.1)).min(r.settle);
        r.ready = r.held >= r.settle;
        return;
    }
    if r.bot.shed > 0 {
        if r.held < r.settle {
            let dt = time.delta_secs().min(0.05);
            let keys = r.bot.keys(r.held);
            let aim = view.aim;
            let Some((a, b, seat)) = view.rover.stage_shed(&feed, aim, r.bot.shed, keys, dt) else { return };
            let pose = if r.bot.chase {
                let forward = seat.rotation * Vec3::NEG_Z;
                crate::free_camera::Pose { eye: seat.translation, forward, target: seat.translation + forward * 4., fov_deg: 67.6, form: "at" }
            } else {
                camera(&r, a, b)
            };
            commands.insert_resource(pose);
            if r.pair.is_none() {
                r.pair = Some((usize::MAX, usize::MAX));
                if !r.ui {
                    commands.insert_resource(crate::free_camera::GameOnly);
                }
            }
            r.held += dt;
            if r.held >= r.settle {
                let report = view.rover.stage_shed_report(&feed);
                println!("rehearsal: {report}");
                // The render sandbox keeps its own output: leave it where
                // the rig's file was read from.
                let _ = std::fs::write("rehearse.log", report);
            }
        }
        r.ready = r.held >= r.settle;
        return;
    }
    if !r.bot.drive.is_empty() {
        if r.held < r.settle {
            let dt = time.delta_secs().min(0.05);
            let keys = r.bot.keys(r.held);
            let Some((bot, ahead, seat)) = view.rover.stage_drive(&feed, keys, dt) else { return };
            let pose = if r.bot.chase {
                let forward = seat.rotation * Vec3::NEG_Z;
                crate::free_camera::Pose { eye: seat.translation, forward, target: seat.translation + forward * 4., fov_deg: 67.6, form: "at" }
            } else {
                camera(&r, bot + ahead * 0.5, bot - ahead * 0.5)
            };
            commands.insert_resource(pose);
            if r.pair.is_none() {
                r.pair = Some((usize::MAX, usize::MAX));
                if !r.ui {
                    commands.insert_resource(crate::free_camera::GameOnly);
                }
            }
            r.held += dt;
            if r.held >= r.settle {
                println!("rehearsal: the bot is at x {:.1} z {:.1}, {}", bot.x, bot.z, view.rover.stage_report());
            }
        }
        r.ready = r.held >= r.settle;
        return;
    }
    if r.bot.handoff {
        let dt = if r.held < r.settle { time.delta_secs().min(0.1) } else { 0. };
        let deliver = r.bot.deliver > 0. && r.held >= r.bot.deliver;
        if let Some((bot, pad)) = view.rover.stage_handoff(&feed, deliver, dt) {
            if r.pair.is_none() {
                println!("rehearsal: the bot is at the pad at x {:.1} z {:.1}", pad.x, pad.z);
                r.pair = Some((usize::MAX, usize::MAX));
                commands.insert_resource(camera(&r, bot, pad));
                if !r.ui {
                    commands.insert_resource(crate::free_camera::GameOnly);
                }
            }
            r.held += dt;
            r.ready = r.held >= r.settle;
        }
        return;
    }
    if r.incidents.meal {
        r.waited += 1;
        if r.waited < 12 {
            return;
        }
        if r.pair.is_none() {
            let aim = view.aim;
            let mut near: Vec<(usize, Vec3)> = (0..feed.data.people.len())
                .filter(|&i| crate::standing_meal::on(&feed, i))
                .map(|i| (i, crate::location(&feed, i)))
                .collect();
            // Among those within reach of the aim, whoever has the most
            // room round them first: a still of a crush shows nobody.
            let everyone: Vec<Vec3> = (0..feed.data.people.len()).map(|i| crate::location(&feed, i)).collect();
            let room = |who: usize, at: Vec3| everyone.iter().enumerate().filter(|(j, _)| *j != who).map(|(_, p)| p.distance(at)).fold(f32::MAX, f32::min);
            if near.iter().any(|(_, at)| at.xz().distance(aim.xz()) < 400.) {
                near.retain(|(_, at)| at.xz().distance(aim.xz()) < 400.);
            }
            near.sort_by(|a, b| room(b.0, b.1).total_cmp(&room(a.0, a.1)));
            let Some(&(who, at)) = near.get(r.nth.min(near.len().saturating_sub(1))) else { return };
            let report = format!("{} ({who}) eats standing at x {:.1} z {:.1}, {} in all", feed.data.people[who].name, at.x, at.z, near.len());
            println!("rehearsal: {report}");
            let _ = std::fs::write("rehearse.log", report);
            r.pair = Some((who, who));
            // Square on to how they stand; `around` swings it.
            let facing = crate::sample_pose(&feed, who).1.map_or(Vec3::X, |h| Vec3::new(h.cos() as f32, 0., h.sin() as f32));
            let side = Vec3::new(-facing.z, 0., facing.x);
            commands.insert_resource(camera(&r, at + side * 0.5, at - side * 0.5));
            if !r.ui {
                commands.insert_resource(crate::free_camera::GameOnly);
            }
        }
        r.held += real.delta_secs().min(0.1);
        r.ready = r.held >= r.settle;
        return;
    }
    if r.incidents.fall > 0. {
        r.waited += 1;
        if r.waited < 12 {
            return;
        }
        if r.pair.is_none() {
            let aim = view.aim;
            // `pair=1` takes the next nearest instead, and so on.
            let mut near: Vec<(usize, Vec3)> = (0..feed.data.people.len())
                .filter(|&i| crate::tumble::meetable(&feed, i) && feed.data.rooms[feed.view.poses[i].room].outdoor)
                // `close=1` only takes someone with a tool or a pot in hand.
                .filter(|&i| {
                    r.close == 0
                        || feed.view.poses[i].work_tool.is_some()
                        || feed.view.household_hands.get(i).is_some_and(|h| h.iter().any(Option::is_some))
                })
                .map(|i| (i, crate::location(&feed, i)))
                .collect();
            near.sort_by(|a, b| a.1.xz().distance(aim.xz()).total_cmp(&b.1.xz().distance(aim.xz())));
            let Some(&(who, at)) = near.get(r.nth.min(near.len().saturating_sub(1))) else { return };
            let way = Quat::from_rotation_y(r.around.to_radians()) * Vec3::X;
            crate::tumble::push(&feed, who, way * r.incidents.fall, at - way * 2.);
            let report = format!("{} ({who}) is pushed at x {:.1} z {:.1}", feed.data.people[who].name, at.x, at.z);
            println!("rehearsal: {report}");
            let _ = std::fs::write("rehearse.log", report);
            r.pair = Some((who, who));
            r.away = way;
            let mut shot = r.clone();
            shot.around = 0.;
            commands.insert_resource(camera(&shot, at + way * 1.4, at + way * 5.4));
            if !r.ui {
                commands.insert_resource(crate::free_camera::GameOnly);
            }
        }
        if r.held < r.settle {
            // The bodies move by their own clock (`tumble::run`); this only
            // counts it, and stops them at the moment asked for.
            r.held += real.delta_secs().min(0.1);
            // `bent=0.5` stops instead when they are that far through
            // stooping for what they dropped.
            if r.incidents.bent > 0. && r.pair.is_some_and(|(who, _)| crate::tumble::stooping(&feed, who).is_some_and(|b| b >= r.incidents.bent)) {
                r.held = r.settle;
                // The shot moves to where they are bending.
                let at = crate::location(&feed, r.pair.map_or(0, |p| p.0));
                let mut shot = r.clone();
                shot.around = 0.;
                commands.insert_resource(camera(&shot, at - r.away * 1.2, at + r.away * 1.2));
            }
            if r.held >= r.settle {
                crate::tumble::hold();
                let things: Vec<String> = crate::dropped::things(&feed)
                    .iter()
                    .map(|t| format!("{:?} of {} at {:.1} {:.1} {:.1} asleep {}", t.key, t.who, t.pos.x, t.pos.y, t.pos.z, t.asleep))
                    .collect();
                let report = format!("on the ground: {things:?}");
                println!("rehearsal: {report}");
                let old = std::fs::read_to_string("rehearse.log").unwrap_or_default();
                let _ = std::fs::write("rehearse.log", format!("{old}\n{report}"));
            }
        }
        r.ready = r.held >= r.settle;
        return;
    }
    if r.pair.is_some() {
        // The clock the bodies move by, so a slow frame skips nothing.
        // It stops at the moment asked for, however long the shot then takes.
        r.held = (r.held + time.delta_secs().min(crate::cast::stance::LONGEST)).min(r.settle);
        r.ready = r.held >= r.settle;
        return;
    }
    r.waited += 1;
    if r.waited < 12 {
        return;
    }
    if let Some(nth) = r.incidents.point {
        let spot = |t: &sim_core::pointing::Trouble| match (t.fix, t.who) {
            (sim_core::pointing::Fix::Rope, Some(who)) => crate::location(&feed, who),
            _ => crate::scene::world(t.at),
        };
        let aim = view.aim;
        if let Some(before) = r.asked {
            // The answer has come back: stand behind the one asked, with
            // what they were shown beyond them.
            let Some(a) = feed.view.pointed.last().filter(|a| a.serial > before) else { return };
            let d = &feed.data;
            let event = feed.view.events.iter().find(|e| e.id == a.event);
            let report = format!(
                "asked {} -> {:?}; {} {:?}",
                d.people[a.whom].name,
                a.answer,
                event.map_or("", |e| e.detail.as_str()),
                a.said.iter().map(|l| l.text.as_str()).collect::<Vec<_>>()
            );
            println!("rehearsal: {report}");
            let old = std::fs::read_to_string("rehearse.log").unwrap_or_default();
            let _ = std::fs::write("rehearse.log", format!("{old}\n{report}"));
            // The shot is the one the player gets: the film's own.
            r.pair = Some((usize::MAX, usize::MAX));
            if !r.ui {
                commands.insert_resource(crate::free_camera::GameOnly);
            }
            return;
        }
        let nearest = feed
            .view
            .troubles
            .iter()
            .min_by(|a, b| spot(&a.0).xz().distance(aim.xz()).total_cmp(&spot(&b.0).xz().distance(aim.xz())));
        let Some((t, near)) = nearest else {
            if r.waited > 400 {
                eprintln!("rehearsal: nothing is going wrong at minute {}", feed.view.minute);
                exit.write(AppExit::error());
            }
            return;
        };
        let at = spot(t);
        let d = &feed.data;
        let report = format!(
            "{} at x {:.1} z {:.1} | {} | near: {:?}",
            t.title,
            at.x,
            at.z,
            t.hint,
            near.iter().map(|n| (d.people[n.who].name.as_str(), n.metres, n.hint.as_str())).collect::<Vec<_>>()
        );
        println!("rehearsal: {report}");
        let _ = std::fs::write("rehearse.log", report);
        r.away = at;
        match nth.checked_sub(1).and_then(|k| near.get(k)) {
            Some(n) => {
                r.asked = Some(feed.view.pointed.last().map_or(0, |a| a.serial));
                crate::panel::pointing::choose(&mut view, &feed, &mut watch, t.fix, n.who);
            }
            None => {
                view.pointing = Some(t.fix);
                crate::panel::focus(&mut view, at, 34.);
                r.pair = Some((usize::MAX, usize::MAX));
            }
        }
        return;
    }
    if r.incidents.pass {
        match crate::passing::nearest(view.aim) {
            Some((who, spot, along)) => {
                println!(
                    "rehearsal: {} and {} at x {:.1} z {:.1}; {}",
                    feed.data.people[who[0]].name,
                    feed.data.people[who[1]].name,
                    spot.x,
                    spot.z,
                    crate::passing::report()
                );
                r.pair = Some((who[0], who[1]));
                commands.insert_resource(camera(&r, spot + along * 0.5, spot - along * 0.5));
                if !r.ui {
                    commands.insert_resource(crate::free_camera::GameOnly);
                }
            }
            None if r.waited > 400 => {
                eprintln!(
                    "rehearsal: nobody is passing anybody at minute {} (speed {}); the island has {:?}",
                    feed.view.minute,
                    feed.view.speed,
                    feed.view.passes.iter().map(|p| (p.serial, p.at, p.settled)).collect::<Vec<_>>()
                );
                exit.write(AppExit::error());
            }
            None => {}
        }
        return;
    }
    if r.incidents.gangway {
        match crate::gangway::nearest(&feed, view.aim) {
            Some((who, helper, spot, away)) => {
                println!(
                    "rehearsal: {} ({who}) over the water, {:?} on the line, at x {:.1} z {:.1}; {}",
                    feed.data.people[who].name,
                    helper.map(|j| feed.data.people[j].name.as_str()),
                    spot.x,
                    spot.z,
                    crate::gangway::report()
                );
                r.pair = Some((who, helper.unwrap_or(who)));
                // From along the pier's edge, with the gap across the picture.
                commands.insert_resource(camera(&r, spot + away * 0.5, spot - away * 0.5));
                if !r.ui {
                    commands.insert_resource(crate::free_camera::GameOnly);
                }
            }
            None if r.waited > 400 => {
                eprintln!(
                    "rehearsal: nobody is astride a gap at minute {} (speed {}); the island has {:?}; the fleet has {}",
                    feed.view.minute,
                    feed.view.speed,
                    feed.view.gangways.iter().map(|g| (g.serial, g.at, g.berth)).collect::<Vec<_>>(),
                    feed.fleet.report()
                );
                exit.write(AppExit::error());
            }
            None => {}
        }
        return;
    }
    if r.incidents.tail {
        match crate::sweep::nearest(view.aim) {
            Some((who, other, spot, along)) => {
                println!(
                    "rehearsal: {} ({who}) and {} ({other}) at x {:.1} z {:.1}; {}",
                    feed.data.people[who].name,
                    feed.data.people[other].name,
                    spot.x,
                    spot.z,
                    crate::sweep::report()
                );
                r.pair = Some((who, other));
                commands.insert_resource(camera(&r, spot + along * 0.5, spot - along * 0.5));
                if !r.ui {
                    commands.insert_resource(crate::free_camera::GameOnly);
                }
            }
            None if r.waited > 400 => {
                eprintln!(
                    "rehearsal: no tail is finding anybody at minute {} (speed {}); the island has {:?}",
                    feed.view.minute,
                    feed.view.speed,
                    feed.view.sweeps.iter().map(|s| (s.serial, s.at, s.until)).collect::<Vec<_>>()
                );
                exit.write(AppExit::error());
            }
            None => {}
        }
        return;
    }
    if r.incidents.gull {
        match crate::snatch::nearest(&feed, view.aim) {
            Some((who, eater, bird)) => {
                println!("rehearsal: {} ({who}) at x {:.1} z {:.1}, bird at x {:.1} z {:.1}; {}", feed.data.people[who].name, eater.x, eater.z, bird.x, bird.z, crate::snatch::report());
                r.pair = Some((who, who));
                let apart = (bird - eater).with_y(0.);
                let (a, b) = if apart.length() > 1.5 { (eater, bird.with_y(eater.y)) } else { (eater - Vec3::X, eater + Vec3::X) };
                commands.insert_resource(camera(&r, a, b));
                if !r.ui {
                    commands.insert_resource(crate::free_camera::GameOnly);
                }
            }
            None if r.waited > 400 => {
                eprintln!(
                    "rehearsal: no gull is at anybody's dinner at minute {} (speed {}); the island remembers {:?}",
                    feed.view.minute,
                    feed.view.speed,
                    feed.view.snatches.iter().map(|s| (s.serial, s.at, s.until, s.end)).collect::<Vec<_>>()
                );
                exit.write(AppExit::error());
            }
            None => {}
        }
        return;
    }
    if r.incidents.runaway {
        crate::runaway::stage(&feed, view.aim);
        if let Some((who, owner, load)) = crate::runaway::nearest(&feed, view.aim) {
            println!("rehearsal: {} ({who}) at x {:.1} z {:.1}, load at x {:.1} z {:.1}; {}", feed.data.people[who].name, owner.x, owner.z, load.x, load.z, crate::runaway::report());
            r.pair = Some((who, who));
            let apart = (load - owner).with_y(0.);
            // Far apart, stay with the load and look back up the hill.
            let (a, b) = if apart.length() > 14. {
                (load - apart.normalize() * 5., load + apart.normalize() * 5.)
            } else if apart.length() > 1.5 {
                (owner, load)
            } else {
                (owner - Vec3::X, owner + Vec3::X)
            };
            commands.insert_resource(camera(&r, a, b));
            if !r.ui {
                commands.insert_resource(crate::free_camera::GameOnly);
            }
        }
        return;
    }
    if r.incidents.gust {
        match crate::gust::nearest(view.aim) {
            Some((who, owner, brolly)) => {
                println!("rehearsal: {} ({who}) at x {:.1} z {:.1}, umbrella at x {:.1} z {:.1}; {}", feed.data.people[who].name, owner.x, owner.z, brolly.x, brolly.z, crate::gust::report());
                r.pair = Some((who, who));
                let apart = (brolly - owner).with_y(0.);
                let (a, b) = if apart.length() > 1.5 { (owner, brolly) } else { (owner - Vec3::X, owner + Vec3::X) };
                commands.insert_resource(camera(&r, a, b));
                if !r.ui {
                    commands.insert_resource(crate::free_camera::GameOnly);
                }
            }
            None if r.waited > 400 => {
                eprintln!(
                    "rehearsal: no umbrella is in the wind at minute {} (speed {}); the island remembers {:?}",
                    feed.view.minute,
                    feed.view.speed,
                    feed.view.gusts.iter().map(|g| (g.serial, g.at, g.until, g.end)).collect::<Vec<_>>()
                );
                exit.write(AppExit::error());
            }
            None => {}
        }
        return;
    }
    if r.incidents.spill {
        match crate::spill::nearest(&feed, view.aim) {
            Some((who, other, spot, along)) => {
                println!(
                    "rehearsal: {} ({who}) and {:?} at x {:.1} z {:.1}; {}",
                    feed.data.people[who].name,
                    other.map(|j| feed.data.people[j].name.as_str()),
                    spot.x,
                    spot.z,
                    crate::spill::report()
                );
                r.pair = Some((who, other.unwrap_or(who)));
                commands.insert_resource(camera(&r, spot + along * 0.5, spot - along * 0.5));
                if !r.ui {
                    commands.insert_resource(crate::free_camera::GameOnly);
                }
            }
            None if r.waited > 400 => {
                eprintln!(
                    "rehearsal: nothing is being spilled at minute {} (speed {}); the island remembers {:?}",
                    feed.view.minute,
                    feed.view.speed,
                    feed.view.spills.iter().map(|s| (s.serial, s.at, s.until)).collect::<Vec<_>>()
                );
                exit.write(AppExit::error());
            }
            None => {}
        }
        return;
    }
    let at = |i: usize| figures.iter().find(|(f, _)| f.0 == i).map(|(_, t)| t.translation());
    let poses = &feed.view.poses;
    let mut pairs: Vec<(f32, usize, usize, Vec3, Vec3)> = poses
        .iter()
        .enumerate()
        .filter_map(|(i, a)| {
            let j = a.partner.filter(|&j| j > i)?;
            let b = poses.get(j)?;
            let wanted = if r.incidents.haul { Act::Assist } else { Act::Talk };
            (a.act == wanted && b.act == wanted && b.partner == Some(i)).then_some(())?;
            if r.incidents.haul && crate::haul::plan(&feed, i).is_none() {
                return None;
            }
            let (p, q) = (at(i)?, at(j)?);
            Some((p.midpoint(q).xz().distance(view.aim.xz()), i, j, p, q))
        })
        .collect();
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let Some(&(away, i, j, p, q)) = pairs.get(r.nth.min(pairs.len().saturating_sub(1))) else {
        if r.waited > 400 {
            eprintln!("rehearsal: nobody is talking at minute {}", feed.view.minute);
            exit.write(AppExit::error());
        }
        return;
    };
    let ((speaker, from), (listener, to)) = if r.swap { ((j, q), (i, p)) } else { ((i, p), (j, q)) };
    println!(
        "rehearsal: {} ({speaker}) says something {:?} to {} ({listener}), {away:.1} m from the aim, {:.2} m apart",
        feed.data.people[speaker].name,
        r.tone,
        feed.data.people[listener].name,
        from.distance(to),
    );
    if r.incidents.haul && let Some(plan) = crate::haul::plan(&feed, i) {
        println!("rehearsal: the job is at {:?}; a handle first gets away at {:?} s", plan.stage(), plan.first_slip());
    }
    r.pair = Some((speaker, listener));
    if r.walk > 0. {
        // Beside the spot where the walk will end.
        r.away = (from - to).with_y(0.).normalize_or(Vec3::X);
        let stop = from + r.away * (PACE * r.walk);
        commands.insert_resource(camera(&r, stop + r.away * 0.5, stop - r.away * 0.5));
    } else if r.close > 0 {
        let (face, other) = if r.close == 1 { (from, to) } else { (to, from) };
        commands.insert_resource(portrait(&r, face, other));
    } else {
        // The camera keeps its side whoever speaks.
        commands.insert_resource(camera(&r, p, q));
    }
    if !r.ui {
        commands.insert_resource(crate::free_camera::GameOnly);
    }
}

/// Walking pace in a rehearsed walk, metres a second, and how long they
/// stand before setting off.
const PACE: f32 = 1.4;
const WAIT: f32 = 0.4;

/// A rehearsed walk: the speaker, who stands at `from`, sets off away from
/// the listener, walks for `walk` seconds and stops. Returns who it is and
/// where they are now, which way they go, and whether they are walking.
pub fn walker(r: &Rehearsal, from: impl Fn(usize) -> Vec3) -> Option<(usize, (Vec3, Option<f64>, bool))> {
    let (speaker, _) = r.pair.filter(|_| r.walk > 0.)?;
    let t = r.held - WAIT;
    let gone = r.away * (PACE * t.clamp(0., r.walk));
    let walking = t > 0. && t < r.walk;
    let heading = walking.then(|| f64::from(r.away.z.atan2(r.away.x)));
    Some((speaker, (from(speaker) + gone, heading, walking)))
}

/// The moment asked for has come: the bodies hold it for the shot.
pub fn held(r: &Rehearsal) -> bool {
    r.pair.is_some() && r.walk > 0. && r.held >= r.settle
}

/// The staged line, laid over whatever the interface says is on screen.
pub fn cues(r: &Rehearsal, stage: &mut [Option<Cue>]) {
    let Some((speaker, listener)) = r.pair.filter(|_| r.walk == 0. && !r.quiet) else { return };
    if let Some(slot) = stage.get_mut(speaker) {
        *slot = Some(Cue { part: r.part, tone: r.tone, age: r.age, with: Some(listener) });
    }
    if let Some(slot) = stage.get_mut(listener) {
        *slot = Some(Cue { part: Part::Hearing, tone: r.tone, age: r.age, with: Some(speaker) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_names_a_feeling_and_a_camera() {
        let r = parse("tone=sorry age=1.2 pair=2 swap=1 around=30 side=-1").unwrap();
        assert_eq!((r.tone, r.age, r.nth, r.swap, r.side), (Tone::Sorry, 1.2, 2, true, -1.));
        assert_eq!(parse("").unwrap(), Rehearsal::default());
        assert!(parse("tone=purple").is_err() && parse("zoom=3").is_err() && parse("age").is_err());
    }

    #[test]
    fn mixed_scenarios_keep_field_order_and_the_last_drive_step() {
        let r = parse("drive=W,WA,B chase=1 deliver=70 fall=10 quiet=0 point=0").unwrap();
        assert_eq!(r.bot.keys(0.), "W");
        assert_eq!(r.bot.keys(0.5), "WA");
        assert_eq!(r.bot.keys(4.), "B");
        assert!(r.bot.chase && r.bot.deliver == 60.);
        assert_eq!((r.incidents.fall, r.incidents.point, r.quiet), (8., Some(0), false));
        assert!(parse("quiet=0 fall=1").unwrap().quiet);
        assert_eq!(parse("gust=oops").unwrap_err(), "gust=oops: not a number");
    }

    #[test]
    fn the_camera_stands_beside_the_pair_and_the_line_reaches_both() {
        let mut r = Rehearsal::default();
        let (a, b) = (Vec3::new(10., 2., 5.), Vec3::new(11., 2., 5.));
        let pose = camera(&r, a, b);
        // Square on: as far from one as from the other, looking level-ish at chest height.
        assert!((pose.eye.distance(a) - pose.eye.distance(b)).abs() < 1e-4);
        assert!((pose.target.y - 3.2).abs() < 1e-5 && pose.forward.y.abs() < 0.1);
        assert!((pose.eye.xz().distance(a.midpoint(b).xz()) - r.dist).abs() < 1e-4);
        r.around = 40.;
        let turned = camera(&r, a, b);
        assert!(turned.eye.distance(a) < turned.eye.distance(b));
        r.pair = Some((3, 1));
        r.tone = Tone::Cross;
        let mut stage = vec![None; 4];
        cues(&r, &mut stage);
        assert_eq!(stage[3].map(|c| (c.part, c.tone, c.with)), Some((Part::Speaking, Tone::Cross, Some(1))));
        assert_eq!(stage[1].map(|c| (c.part, c.with)), Some((Part::Hearing, Some(3))));
        assert_eq!(stage[0], None);
    }
}
