//! An opt-in control path that lets a playtest harness drive one detached
//! Preview window with the same actions a viewer has.
//!
//! Started with `--playtest TOKEN --playtest-build SHA`. The SHA must equal
//! the commit this binary was built from (`ISLE_BUILD_COMMIT` at build time),
//! so commands are bound both to this one session and to a verified build. A
//! normal Preview never starts the reader, so nothing it is sent can reach it.
//!
//! Commands arrive as one JSON object per line on standard input; there is no
//! listener, no shell and no file reading. Each command carries the session
//! token, the build SHA and an `id`, and is answered by one line on standard
//! output starting with [`REPLY_PREFIX`]. The same replies are appended to
//! `target/playtest/TOKEN/session.jsonl`, next to the captures, which stay in
//! the ignored `target/` folder and are never uploaded.
//!
//! What a session may do is deliberately small: move or reset the ordinary
//! camera, follow or stop following a resident, open the existing panels,
//! change or pause the speed, step a paused minute, set a scripted free-camera
//! frame, fly the player's free camera with the same moves its keys make and
//! save its photo, wait, and save stills or a short sequence. No command writes to the
//! simulation, forces an event or touches saves and bookmarks. Launch flags
//! that stage a scene are refused, so every resident action a session sees is
//! the island's own. Replies label each action `ordinary` (a viewer could do
//! the same), `staged` (scripted framing a viewer cannot reach) or `observe`
//! (reads or waits without changing anything).
//!
//! The Feedback commands press the same tabs and buttons a viewer does. Only
//! `feedback-submit` writes anything: the viewer's private draft, into the
//! `ISLE_FEEDBACK_DIR` folder, exactly as the Submit button would.

pub mod mailbox;
pub mod presentation;

use crate::{
    View,
    bridge::{Cmd, Feed},
    finder::Target,
    free_camera, navigation,
    observer::Watch,
    panel, pip,
    speed_keys::SPEED_KEYS,
};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    io::{BufRead, Write},
    sync::{Mutex, mpsc},
};

/// Starts a playtest session with this token.
pub const FLAG: &str = "--playtest";
/// The full commit SHA the harness verified; must match the build.
pub const BUILD_FLAG: &str = "--playtest-build";
/// Prefix of every reply line on standard output.
pub const REPLY_PREFIX: &str = "Playtest: ";
/// A session ends itself after this many seconds whatever it is doing.
pub const SESSION_LIMIT_SECS: u64 = 1800;
/// Longest single wait, in real seconds.
const WAIT_LIMIT_SECS: f32 = 120.;
/// Commands waiting beyond this are refused as busy.
const QUEUE_LIMIT: usize = 64;

/// Flags a session may combine with: the ones that leave the island's own
/// behaviour alone. Pairs are (flag, number of values it takes).
const ALLOWED_FLAGS: [(&str, usize); 6] = [
    (FLAG, 1),
    (BUILD_FLAG, 1),
    ("--minute", 1),
    ("--window-size", 2),
    ("--watch-mode", 0),
    ("--pip", 0),
];

/// Every command name, so an unknown one gets its own error rather than a
/// parse failure.
pub const COMMANDS: &[&str] = &[
    "play-stories",
    "next-story",
    "stay",
    "state",
    "routines",
    "find",
    "inspect",
    "embody",
    "leave-embodiment",
    "locate",
    "follow",
    "unfollow",
    "back",
    "camera",
    "free-camera",
    "stage-frame",
    "ordinary-camera",
    "player-camera",
    "fly",
    "photo",
    "speed",
    "step",
    "panel",
    "wait",
    "capture",
    "sequence",
    "routine",
    "leave",
    "feedback",
    "feedback-note",
    "feedback-capture",
    "feedback-mark",
    "feedback-submit",
];

/// The session the command line started, checked against the build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub token: String,
    pub build: String,
}

impl Session {
    /// Reads `--playtest` and `--playtest-build`. `Ok(None)` when neither is
    /// given. `built` is the commit compiled into this binary, if any.
    pub fn from_args(args: &[String], built: Option<&str>) -> Result<Option<Self>, String> {
        let value = |flag: &str| {
            let at = args.iter().position(|a| a == flag)?;
            Some(args.get(at + 1).cloned().unwrap_or_default())
        };
        let (token, build) = match (value(FLAG), value(BUILD_FLAG)) {
            (None, None) => return Ok(None),
            (Some(token), Some(build)) => (token, build),
            _ => return Err(format!("{FLAG} and {BUILD_FLAG} must be given together")),
        };
        if args.iter().filter(|a| *a == FLAG).count() > 1 {
            return Err(format!("{FLAG} may be given only once"));
        }
        if !(8..=64).contains(&token.len())
            || !token
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err(format!(
                "{FLAG}: the token must be 8 to 64 letters, digits, '-' or '_'"
            ));
        }
        if !full_sha(&build) {
            return Err(format!(
                "{BUILD_FLAG}: give the full 40-character commit SHA"
            ));
        }
        match built {
            Some(built) if full_sha(built) && built == build => {}
            Some(built) if full_sha(built) => {
                return Err(format!(
                    "{BUILD_FLAG}: this Preview was built from {built}, not {build}"
                ));
            }
            _ => {
                return Err(format!(
                    "{BUILD_FLAG}: this Preview has no verified build commit; \
                     build it with ISLE_BUILD_COMMIT set to the checked-out SHA"
                ));
            }
        }
        // Skip the seed, then every flag must be one that leaves the island alone.
        let mut i = usize::from(args.first().is_some_and(|a| !a.starts_with("--")));
        while i < args.len() {
            let flag = args[i].as_str();
            let Some(&(_, values)) = ALLOWED_FLAGS.iter().find(|(name, _)| *name == flag) else {
                return Err(format!(
                    "{FLAG} runs ordinary Preview only; {flag:?} is not allowed in a session"
                ));
            };
            i += 1 + values;
        }
        Ok(Some(Self { token, build }))
    }

    /// Where this session's captures and log go, inside the ignored `target/`.
    pub fn folder(&self) -> String {
        format!("target/playtest/{}", self.token)
    }
}

pub(crate) fn full_sha(text: &str) -> bool {
    text.len() == 40 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// A speed: a number from the speed list, 0 to pause, or `"max"`.
#[derive(Deserialize, Debug, Clone, PartialEq)]
#[serde(untagged)]
pub enum Rate {
    Number(u32),
    Name(String),
}

#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum PanelName {
    News,
    IslandLife,
    Chronicle,
    Chart,
    Log,
    Inspector,
    Finder,
}

/// Which Feedback tab to open, or `closed`.
#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum FeedbackTab {
    NewNote,
    SentNotes,
    Closed,
}

#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Routine {
    /// Reset to the opening view, capture it and report the state.
    Orient,
    /// Follow the first resident Find lists for the target (a name or an
    /// activity such as "fishing"), then capture twice as they carry on.
    FollowAction,
    /// Open a place the way Find does, let it settle, capture it.
    InspectPlace,
    /// Capture a target in the ordinary camera, then in a scripted frame.
    CompareViews,
}

/// One command, after the envelope (session, build, id) is checked.
/// Targets are `resident:N`, `place:N` or words for Find.
#[derive(Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "do", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Command {
    State,
    PlayStories,
    NextStory,
    Stay,
    #[serde(skip)]
    WatchNow,
    Routines,
    Find {
        query: String,
    },
    Inspect {
        target: String,
    },
    Embody {
        target: String,
    },
    LeaveEmbodiment,
    Locate {
        target: String,
    },
    Follow {
        target: String,
    },
    Unfollow,
    Back,
    Camera {
        #[serde(default)]
        aim: Option<[f32; 2]>,
        #[serde(default)]
        span: Option<f32>,
        #[serde(default)]
        yaw_deg: Option<f32>,
        #[serde(default)]
        tilt_deg: Option<f32>,
        #[serde(default)]
        reset: bool,
    },
    FreeCamera {
        eye: [f32; 3],
        target: [f32; 3],
        fov: f32,
    },
    StageFrame {
        target: String,
    },
    OrdinaryCamera,
    /// The player's free camera, as C turns it on and off.
    PlayerCamera {
        on: bool,
    },
    /// Moves the player's free camera: `move` is metres right, up and
    /// forward along the flat heading, `turn` degrees of yaw and pitch (up
    /// positive), turned first. The same limits as the keys apply.
    Fly {
        #[serde(default, rename = "move")]
        offset: Option<[f32; 3]>,
        #[serde(default)]
        turn: Option<[f32; 2]>,
    },
    /// The free camera's photo, as P saves it.
    Photo,
    Speed {
        rate: Rate,
    },
    Step,
    Panel {
        name: PanelName,
        open: bool,
    },
    Wait {
        #[serde(default)]
        minutes: Option<u64>,
        #[serde(default)]
        seconds: Option<f32>,
    },
    Capture {
        name: String,
    },
    Sequence {
        name: String,
        frames: u32,
        every_seconds: f32,
    },
    Routine {
        name: Routine,
        #[serde(default)]
        target: Option<String>,
    },
    Leave,
    /// The toolbar's Feedback button and the window's two tabs.
    Feedback {
        tab: FeedbackTab,
    },
    /// Typing the note: replaces the draft text.
    FeedbackNote {
        text: String,
    },
    /// "Capture current view"; the step waits until the picture arrives.
    FeedbackCapture,
    /// One click on the captured picture, in 0..1 image coordinates.
    FeedbackMark {
        at: [f32; 2],
    },
    /// "Submit feedback" to the private `ISLE_FEEDBACK_DIR` folder.
    FeedbackSubmit,
}

/// Why a line was refused. Nothing in a refused line is applied.
#[derive(Debug, Clone, PartialEq)]
pub struct Reject {
    pub id: Value,
    pub error: &'static str,
    pub detail: String,
}

impl Reject {
    fn new(id: &Value, error: &'static str, detail: impl Into<String>) -> Self {
        Self {
            id: id.clone(),
            error,
            detail: detail.into(),
        }
    }
    pub fn reply(&self) -> Value {
        json!({"id": self.id, "ok": false, "error": self.error, "detail": self.detail})
    }
}

/// Checks one input line against the session and returns its id and the
/// primitive steps it expands to.
pub fn parse_line(session: &Session, line: &str) -> Result<(u64, Vec<Command>), Reject> {
    let none = Value::Null;
    let mut value: Value =
        serde_json::from_str(line).map_err(|e| Reject::new(&none, "bad-json", e.to_string()))?;
    let Some(object) = value.as_object_mut() else {
        return Err(Reject::new(&none, "bad-json", "expected one JSON object"));
    };
    let id_value = object.remove("id").unwrap_or(Value::Null);
    if object.remove("session").as_ref().and_then(Value::as_str) != Some(session.token.as_str()) {
        // Don't echo the token back: a wrong one may be another session's.
        return Err(Reject::new(
            &id_value,
            "wrong-session",
            "this window belongs to another session",
        ));
    }
    if object.remove("build").as_ref().and_then(Value::as_str) != Some(session.build.as_str()) {
        return Err(Reject::new(
            &id_value,
            "wrong-build",
            format!("this window runs {}", session.build),
        ));
    }
    let Some(id) = id_value.as_u64() else {
        return Err(Reject::new(
            &id_value,
            "bad-id",
            "id must be a whole number",
        ));
    };
    let name = object.get("do").and_then(Value::as_str).unwrap_or("");
    if !COMMANDS.contains(&name) {
        return Err(Reject::new(
            &id_value,
            "unknown-command",
            format!(
                "{name:?} is not a playtest command; send {{\"do\":\"routines\"}} for the list"
            ),
        ));
    }
    let command: Command = serde_json::from_value(value)
        .map_err(|e| Reject::new(&id_value, "bad-arguments", e.to_string()))?;
    check(&command).map_err(|why| Reject::new(&id_value, "bad-arguments", why))?;
    Ok((id, expand(command)))
}

fn check(command: &Command) -> Result<(), String> {
    fn name_ok(name: &str) -> bool {
        (1..=40).contains(&name.len())
            && name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    }
    fn text_ok(text: &str) -> bool {
        (1..=80).contains(&text.len())
    }
    match command {
        Command::Find { query: t }
        | Command::Inspect { target: t }
        | Command::Embody { target: t }
        | Command::Locate { target: t }
        | Command::Follow { target: t }
        | Command::StageFrame { target: t }
            if !text_ok(t) =>
        {
            Err("targets and queries are 1 to 80 characters".into())
        }
        Command::Camera {
            aim,
            span,
            yaw_deg,
            tilt_deg,
            ..
        } => {
            let mut values = aim
                .iter()
                .flatten()
                .chain(span)
                .chain(yaw_deg)
                .chain(tilt_deg);
            if values.any(|v| !v.is_finite()) {
                return Err("camera values must be finite".into());
            }
            if aim.is_some_and(|[x, z]| {
                x.abs() > free_camera::XZ_LIMIT || z.abs() > free_camera::XZ_LIMIT
            }) {
                return Err("aim must be on the map".into());
            }
            if span.is_some_and(|s| !(7. ..=45000.).contains(&s)) {
                return Err("span is 7 to 45000 metres, as the mouse wheel allows".into());
            }
            if tilt_deg.is_some_and(|t| !(11.5..=90.).contains(&t)) {
                return Err("tilt is 11.5 to 90 degrees, as the arrow keys allow".into());
            }
            Ok(())
        }
        Command::FreeCamera { eye, target, fov } => {
            let fields = [
                eye[0].to_string(),
                eye[1].to_string(),
                eye[2].to_string(),
                "at".into(),
                target[0].to_string(),
                target[1].to_string(),
                target[2].to_string(),
                fov.to_string(),
            ];
            let refs: Vec<&str> = fields.iter().map(String::as_str).collect();
            free_camera::parse(&refs).map(|_| ())
        }
        Command::Fly { offset, turn } => {
            let mut values = offset.iter().flatten().chain(turn.iter().flatten());
            if values.any(|v| !v.is_finite()) {
                return Err("fly values must be finite".into());
            }
            if offset.is_some_and(|m| m.iter().any(|v| v.abs() > 2000.)) {
                return Err("fly moves at most 2000 m along each axis at a time".into());
            }
            if turn.is_some_and(|t| t.iter().any(|v| v.abs() > 360.)) {
                return Err("fly turns at most 360 degrees at a time".into());
            }
            Ok(())
        }
        Command::Speed { rate } => rate_value(rate).map(|_| ()),
        Command::Wait { minutes, seconds } => match (minutes, seconds) {
            (Some(m), None) if (1..=1440).contains(m) => Ok(()),
            (None, Some(s)) if (0. ..=WAIT_LIMIT_SECS).contains(s) => Ok(()),
            _ => Err(format!(
                "wait takes minutes (1 to 1440 sim minutes) or seconds (0 to {WAIT_LIMIT_SECS})"
            )),
        },
        Command::Capture { name } if !name_ok(name) => {
            Err("capture names are 1 to 40 lowercase letters, digits or '-'".into())
        }
        Command::Sequence {
            name,
            frames,
            every_seconds,
        } => {
            if !name_ok(name) {
                Err("capture names are 1 to 40 lowercase letters, digits or '-'".into())
            } else if !(2..=12).contains(frames) {
                Err("a sequence has 2 to 12 frames".into())
            } else if !(0.2..=5.).contains(every_seconds) {
                Err("sequence frames are 0.2 to 5 seconds apart".into())
            } else {
                Ok(())
            }
        }
        Command::FeedbackNote { text } if text.trim().is_empty() || text.len() > 4000 => {
            Err("a feedback note is 1 to 4000 bytes".into())
        }
        Command::FeedbackMark { at } if at.iter().any(|p| !(0.0..=1.0).contains(p)) => {
            Err("a mark is two numbers from 0 to 1 across and down the picture".into())
        }
        Command::Routine { name, target } => match (name, target) {
            (Routine::Orient, _) => Ok(()),
            (_, Some(t)) if text_ok(t) => Ok(()),
            _ => Err("this routine needs a target of 1 to 80 characters".into()),
        },
        _ => Ok(()),
    }
}

/// The simulation rate a speed asks for: 0 pauses, `u32::MAX` is Max.
fn rate_value(rate: &Rate) -> Result<u32, String> {
    let listed = || SPEED_KEYS.iter().map(|(_, s)| *s);
    match rate {
        Rate::Number(0) => Ok(0),
        Rate::Number(n) if listed().any(|s| s == *n) => Ok(*n),
        Rate::Name(name) if name == "pause" => Ok(0),
        Rate::Name(name) if name == "max" => Ok(u32::MAX),
        _ => Err(format!(
            "speed is 0, \"pause\", \"max\" or one of {:?}",
            listed().filter(|s| *s != u32::MAX).collect::<Vec<_>>()
        )),
    }
}

/// Expands a routine into the primitive commands it is made of; any other
/// command is its own single step.
pub fn expand(command: Command) -> Vec<Command> {
    let Command::Routine { name, target } = command else {
        return vec![command];
    };
    let target = target.unwrap_or_default();
    let capture = |name: &str| Command::Capture { name: name.into() };
    let settle = |seconds: f32| Command::Wait {
        minutes: None,
        seconds: Some(seconds),
    };
    match name {
        Routine::Orient => vec![
            Command::Unfollow,
            Command::OrdinaryCamera,
            Command::Camera {
                aim: None,
                span: None,
                yaw_deg: None,
                tilt_deg: None,
                reset: true,
            },
            settle(1.),
            capture("orient"),
            Command::State,
        ],
        Routine::FollowAction => vec![
            Command::OrdinaryCamera,
            Command::Follow { target },
            settle(2.),
            capture("follow-start"),
            settle(5.),
            capture("follow-later"),
            Command::State,
        ],
        Routine::InspectPlace => vec![
            Command::OrdinaryCamera,
            Command::Locate {
                target: target.clone(),
            },
            Command::Inspect { target },
            settle(2.),
            capture("place"),
            Command::State,
        ],
        Routine::CompareViews => vec![
            Command::OrdinaryCamera,
            Command::Locate {
                target: target.clone(),
            },
            settle(2.),
            capture("compare-ordinary"),
            Command::StageFrame { target },
            settle(1.),
            capture("compare-scripted"),
            Command::OrdinaryCamera,
            Command::State,
        ],
    }
}

/// The routine list sent for `{"do":"routines"}`.
pub fn catalog() -> Value {
    json!([
        {"name": "orient", "target": false,
         "does": "unfollow, reset to the opening view, capture it, report state"},
        {"name": "follow-action", "target": true,
         "does": "follow the first resident Find lists for a name or activity, capture twice 5 s apart"},
        {"name": "inspect-place", "target": true,
         "does": "open a place as Find does, let it settle, capture it"},
        {"name": "compare-views", "target": true,
         "does": "capture a target in the ordinary camera, then in a staged frame, then return"},
    ])
}

fn routines_response() -> Value {
    json!({"routines": catalog(), "commands": COMMANDS})
}

/// What kind of action a step is, for the record.
pub fn origin(command: &Command) -> &'static str {
    match command {
        Command::FreeCamera { .. } | Command::StageFrame { .. } => "staged",
        Command::State
        | Command::Routines
        | Command::Find { .. }
        | Command::Wait { .. }
        | Command::Capture { .. }
        | Command::Photo
        | Command::Sequence { .. } => "observe",
        Command::Leave => "session",
        _ => "ordinary",
    }
}

fn name(command: &Command) -> &'static str {
    match command {
        Command::State => "state",
        Command::PlayStories => "play-stories",
        Command::NextStory => "next-story",
        Command::Stay => "stay",
        Command::WatchNow => "watch-now",
        Command::Routines => "routines",
        Command::Find { .. } => "find",
        Command::Inspect { .. } => "inspect",
        Command::Embody { .. } => "embody",
        Command::LeaveEmbodiment => "leave-embodiment",
        Command::Locate { .. } => "locate",
        Command::Follow { .. } => "follow",
        Command::Unfollow => "unfollow",
        Command::Back => "back",
        Command::Camera { .. } => "camera",
        Command::FreeCamera { .. } => "free-camera",
        Command::StageFrame { .. } => "stage-frame",
        Command::OrdinaryCamera => "ordinary-camera",
        Command::PlayerCamera { .. } => "player-camera",
        Command::Fly { .. } => "fly",
        Command::Photo => "photo",
        Command::Speed { .. } => "speed",
        Command::Step => "step",
        Command::Panel { .. } => "panel",
        Command::Wait { .. } => "wait",
        Command::Capture { .. } => "capture",
        Command::Sequence { .. } => "sequence",
        Command::Routine { .. } => "routine",
        Command::Leave => "leave",
        Command::Feedback { .. } => "feedback",
        Command::FeedbackNote { .. } => "feedback-note",
        Command::FeedbackCapture => "feedback-capture",
        Command::FeedbackMark { .. } => "feedback-mark",
        Command::FeedbackSubmit => "feedback-submit",
    }
}

/// A scripted free-camera frame set by a session. The ordinary camera keeps
/// its own state underneath and comes back on `ordinary-camera`.
#[derive(Resource, Clone, Copy)]
pub struct Staged(pub free_camera::Pose);

struct Job {
    id: u64,
    steps: VecDeque<Command>,
    results: Vec<Value>,
}

#[derive(Clone, Copy)]
enum Hold {
    /// Until this real time, in seconds.
    Until(f64),
    /// Until the sim reaches this minute, or the real deadline passes.
    Minute(u64, f64),
    /// Until the Feedback screenshot arrives, or the real deadline passes.
    FeedbackShot(f64),
}

/// The running session: its input, the command in progress and the record.
#[derive(Resource)]
pub struct Link {
    session: Session,
    mailbox: Option<mailbox::Mailbox>,
    input: Mutex<mpsc::Receiver<Option<String>>>,
    queue: VecDeque<Result<(u64, Vec<Command>), Reject>>,
    job: Option<Job>,
    hold: Option<Hold>,
    leaving: Option<f64>,
    announced: bool,
    view: u64,
    shots: u32,
    /// The ordinary lens, kept while a staged frame swaps in a perspective one.
    lens: Option<Projection>,
    /// The player's free-camera pose while it is on, for state and captures.
    flying: Option<free_camera::Pose>,
}

impl Link {
    /// Starts the stdin reader and the session's lifetime limit.
    pub fn start(session: Session, mailbox: Option<mailbox::Mailbox>) -> Self {
        let (send, input) = mpsc::channel();
        if mailbox.is_none() {
            std::thread::spawn(move || {
                for line in std::io::stdin().lock().lines() {
                    let Ok(line) = line else { break };
                    if send.send(Some(line)).is_err() {
                        return;
                    }
                }
                // The harness closed its end: leave as if it had asked.
                let _ = send.send(None);
            });
            let _ = std::fs::create_dir_all(session.folder());
        }
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_secs(SESSION_LIMIT_SECS));
            eprintln!("Playtest session ran past {SESSION_LIMIT_SECS} seconds; ending it.");
            std::process::exit(2);
        });
        Self {
            mailbox,
            session,
            input: Mutex::new(input),
            queue: VecDeque::new(),
            job: None,
            hold: None,
            leaving: None,
            announced: false,
            view: 0,
            shots: 0,
            lens: None,
            flying: None,
        }
    }

    fn send(&mut self, reply: &Value) {
        // Broken model files go to Runner once each, with the next reply.
        let faults = crate::asset_watch::take_reports();
        let with_faults;
        let reply = if faults.is_empty() || !reply.is_object() {
            reply
        } else {
            let mut copy = reply.clone();
            copy["asset_faults"] = json!(faults);
            with_faults = copy;
            &with_faults
        };
        if let Some(mailbox) = &mut self.mailbox {
            mailbox.reply(&self.session.build, reply);
            return;
        }
        let text = reply.to_string();
        println!("{REPLY_PREFIX}{text}");
        let _ = std::io::stdout().flush();
        if let Ok(mut log) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(format!("{}/session.jsonl", self.session.folder()))
        {
            let _ = writeln!(log, "{text}");
        }
    }
}

/// Stable ID text for a target.
fn target_id(target: Target) -> String {
    match target {
        Target::Resident(id) => format!("resident:{id}"),
        Target::Place(id) => format!("place:{id}"),
    }
}

/// Reads `resident:N`, `place:N`, or words Find would match.
fn resolve(feed: &Feed, text: &str) -> Result<Target, String> {
    let people = feed.data.people.len().min(feed.view.poses.len());
    let number = |rest: &str| rest.parse::<usize>().ok();
    if let Some(id) = text.strip_prefix("resident:").and_then(number) {
        return (id < people)
            .then_some(Target::Resident(id))
            .ok_or_else(|| format!("no resident {id}"));
    }
    if let Some(id) = text.strip_prefix("place:").and_then(number) {
        return (id < feed.data.rooms.len())
            .then_some(Target::Place(id))
            .ok_or_else(|| format!("no place {id}"));
    }
    crate::finder::first_match(feed, text).ok_or_else(|| format!("Find has nothing for {text:?}"))
}

fn where_is(feed: &Feed, target: Target) -> Vec3 {
    match target {
        Target::Resident(id) => crate::location(feed, id),
        Target::Place(id) => crate::scene::center(&feed.data.rooms[id]),
    }
}

fn round(v: f32) -> f64 {
    ((v as f64) * 100.).round() / 100.
}

fn resident_brief(feed: &Feed, id: usize) -> Value {
    let Some(pose) = feed.view.poses.get(id) else {
        return Value::Null;
    };
    let doing =
        panel::transit_activity(feed, id).unwrap_or_else(|| panel::finder_activity(pose.act));
    json!({
        "id": format!("resident:{id}"),
        "name": feed.data.people[id].name,
        "doing": doing,
        "place": format!("place:{}", pose.room),
        "place_name": feed.data.rooms[pose.room].name,
    })
}

/// Compact game state with stable IDs.
fn state(
    link: &Link,
    feed: &Feed,
    v: &View,
    watch: &Watch,
    staged: Option<&Staged>,
    eye: Vec3,
) -> Value {
    let speed = match feed.view.speed {
        0 => json!("paused"),
        u32::MAX => json!("max"),
        n => json!(n),
    };
    let camera = match (staged, link.flying.filter(|_| v.embodiment.is_none())) {
        (None, Some(pose)) => {
            let mut replay = vec![
                feed.seed.to_string(),
                "--minute".into(),
                feed.view.minute.to_string(),
            ];
            replay.extend(free_camera::replay_args(&pose));
            json!({
                "framing": "player free camera",
                "eye": [round(pose.eye.x), round(pose.eye.y), round(pose.eye.z)],
                "target": [round(pose.target.x), round(pose.target.y), round(pose.target.z)],
                "yaw_deg": round(pose.yaw_deg()), "pitch_deg": round(pose.pitch_deg()),
                "fov_deg": round(pose.fov_deg),
                "replay": replay,
            })
        }
        (Some(Staged(pose)), _) => json!({
            "framing": "scripted",
            "eye": [round(pose.eye.x), round(pose.eye.y), round(pose.eye.z)],
            "target": [round(pose.target.x), round(pose.target.y), round(pose.target.z)],
            "yaw_deg": round(pose.yaw_deg()), "pitch_deg": round(pose.pitch_deg()),
            "fov_deg": round(pose.fov_deg),
        }),
        (None, None) => json!({
            "framing": "ordinary",
            "aim": [round(v.aim.x), round(v.aim.z)],
            "span": round(v.zoom),
            "yaw_deg": round(v.yaw.to_degrees()),
            "tilt_deg": round(v.tilt.to_degrees()),
            "eye": [round(eye.x), round(eye.y), round(eye.z)],
        }),
    };
    json!({
        "session": link.session.token,
        "build": link.session.build,
        "seed": feed.seed,
        "minute": feed.view.minute,
        "clock": panel::calendar(feed.view.minute),
        "speed": speed,
        "view": format!("view:{}", link.view),
        "camera": camera,
        "following": v.follow.then(|| format!("resident:{}", v.selected)),
        "embodied": v.embodiment.as_ref().map(|active| match active.subject {
            crate::spirit::Subject::Resident(id) => format!("resident:{id}"),
            crate::spirit::Subject::Generator => "generator".to_owned(),
        }),
        "selected": resident_brief(feed, v.selected),
        "room": v.room.map(|r| json!({"id": format!("place:{r}"), "name": feed.data.rooms[r].name})),
        "panels": {
            "news": watch.news, "island_life": watch.island_life.open,
            "chronicle": watch.chronicle.open, "chart": v.atlas, "log": v.history,
            "inspector": v.inspect, "finder": v.finder.open,
        },
        "auto_camera": watch.auto,
        // Model files drawn as pink boxes with the corner note; empty when all
        // art loaded. Lets a session tell a recovered harbour from a broken one.
        "placeholders": crate::asset_watch::shown_as_placeholders(),
        "watch_layout": v.quiet_ui,
        "on_air": watch.on_air(feed),
        // Launch flags that stage scenes are refused and no command writes to
        // the simulation, so what residents do here is always their own choice.
        "behavior": "natural",
    })
}

/// Runs queued commands, one step at a time, after `control` has moved the
/// camera for this frame.
#[allow(clippy::too_many_arguments)]
pub(crate) fn drive(
    mut link: ResMut<Link>,
    mut commands: Commands,
    feed: Res<Feed>,
    mut v: ResMut<View>,
    mut watch: ResMut<Watch>,
    real: Res<Time<Real>>,
    staged: Option<Res<Staged>>,
    cam: Single<(&Transform, &mut Projection), With<pip::MainCam>>,
    mut exit: MessageWriter<AppExit>,
    mut flight: ResMut<free_camera::Flight>,
    windowless: Option<Res<presentation::Windowless>>,
    mut feedback: ResMut<crate::feedback::Feedback>,
) {
    let now = real.elapsed_secs_f64();
    let flight = &mut *flight;
    link.flying = flight.fly().map(|f| f.pose(free_camera::floor(&feed)));
    let (link, v, watch) = (&mut *link, &mut *v, &mut *watch);
    let (camera, mut lens) = cam.into_inner();
    let mut staged = staged.map(|s| *s);
    if let Some(at) = link.leaving {
        // Give the last screenshots a moment to reach the disk.
        if now >= at {
            exit.write(AppExit::Success);
        }
        return;
    }
    if let Some(mailbox) = &mut link.mailbox {
        if !mailbox
            .root
            .symlink_metadata()
            .is_ok_and(|meta| meta.is_dir())
        {
            exit.write(AppExit::Success);
            return;
        }
        if !link.announced {
            // Without a window nothing else holds the opening back while
            // shaders compile and models load, so wait for the first steady
            // drawn world and UI, under the separate cold-start deadline.
            if let Some(state) = windowless.as_deref()
                && state.ready.is_none()
            {
                if let Some(why) = state.startup_overdue(now) {
                    eprintln!("Playtest mailbox: {why}");
                    let _ = mailbox.fail(&link.session.build, &why);
                    exit.write(AppExit::Error(std::num::NonZeroU8::new(3).unwrap()));
                    link.leaving = Some(f64::INFINITY);
                }
                return;
            }
            link.announced = true;
            link.queue.push_back(Ok((0, mailbox.opening())));
        } else if link.job.is_none() {
            match mailbox.poll(&link.session.build, v.selected, flight.active()) {
                Ok(Some(job)) => link.queue.push_back(Ok(job)),
                Ok(None) => {}
                Err(error) => {
                    eprintln!("Playtest mailbox: {error}");
                    exit.write(AppExit::Error(std::num::NonZeroU8::MIN));
                    return;
                }
            }
        }
    } else if !link.announced {
        link.announced = true;
        let s = state(link, &feed, v, watch, staged.as_ref(), camera.translation);
        link.send(&json!({"ready": true, "routines": catalog(), "state": s}));
    }
    // Read every line that has arrived.
    let mut lines = Vec::new();
    let mut closed = false;
    if let Ok(input) = link.input.lock() {
        while let Ok(line) = input.try_recv() {
            match line {
                Some(line) => lines.push(line),
                None => closed = true,
            }
        }
    }
    for line in lines {
        if line.trim().is_empty() {
            continue;
        }
        let parsed = parse_line(&link.session, &line);
        if link.queue.len() >= QUEUE_LIMIT {
            let id = parsed.as_ref().map_or(Value::Null, |(id, _)| json!(id));
            link.send(&Reject::new(&id, "busy", "too many commands waiting").reply());
            continue;
        }
        link.queue.push_back(parsed);
    }
    if closed {
        link.queue.push_back(Ok((0, vec![Command::Leave])));
    }
    let mut moved_now = false;
    loop {
        if link.job.is_none() {
            match link.queue.pop_front() {
                None => return,
                Some(Err(reject)) => {
                    link.send(&reject.reply());
                    continue;
                }
                Some(Ok((id, steps))) => {
                    link.job = Some(Job {
                        id,
                        steps: steps.into(),
                        results: Vec::new(),
                    })
                }
            }
        }
        // A wait in progress holds the rest of its command.
        match link.hold {
            Some(Hold::Until(at)) if now < at => return,
            Some(Hold::Minute(minute, deadline)) if feed.view.minute < minute => {
                if now < deadline {
                    return;
                }
                link.hold = None;
                finish(
                    link,
                    &feed,
                    v,
                    watch,
                    staged.as_ref(),
                    camera.translation,
                    Some(format!("timed out before minute {minute}")),
                );
                continue;
            }
            Some(Hold::FeedbackShot(deadline)) => {
                if !feedback.capture_settled() && now < deadline {
                    return;
                }
                link.hold = None;
                if !feedback.has_shot() {
                    let why = format!("no screenshot: {}", feedback.message());
                    finish(
                        link,
                        &feed,
                        v,
                        watch,
                        staged.as_ref(),
                        camera.translation,
                        Some(why),
                    );
                    continue;
                }
            }
            _ => link.hold = None,
        }
        // A capture right after a camera change would save this frame, which
        // was drawn from the old camera; take it on the next frame instead.
        if moved_now
            && link.job.as_ref().is_some_and(|job| {
                matches!(
                    job.steps.front(),
                    Some(Command::Capture { .. } | Command::Photo)
                )
            })
        {
            return;
        }
        let Some(step) = link.job.as_mut().and_then(|job| job.steps.pop_front()) else {
            finish(
                link,
                &feed,
                v,
                watch,
                staged.as_ref(),
                camera.translation,
                None,
            );
            continue;
        };
        let outcome = run(
            link,
            &mut commands,
            &feed,
            v,
            watch,
            &mut staged,
            &mut lens,
            camera.translation,
            now,
            &step,
            flight,
            &mut feedback,
        );
        link.flying = flight.fly().map(|f| f.pose(free_camera::floor(&feed)));
        if outcome.is_ok() && matches!(origin(&step), "ordinary" | "staged") {
            moved_now = true;
        }
        let mut record = json!({"do": name(&step), "origin": origin(&step)});
        match outcome {
            Ok(Value::Null) => {}
            Ok(detail) => record["result"] = detail,
            Err(why) => {
                record["error"] = json!(why);
                if let Some(job) = link.job.as_mut() {
                    job.results.push(record);
                }
                // A failed step ends its command; later steps would act on
                // a view the harness did not ask for.
                finish(
                    link,
                    &feed,
                    v,
                    watch,
                    staged.as_ref(),
                    camera.translation,
                    Some(format!("{} failed", name(&step))),
                );
                continue;
            }
        }
        if let Some(job) = link.job.as_mut() {
            job.results.push(record);
        }
        if matches!(step, Command::Leave) {
            finish(
                link,
                &feed,
                v,
                watch,
                staged.as_ref(),
                camera.translation,
                None,
            );
            link.leaving = Some(now + 1.);
            return;
        }
    }
}

fn finish(
    link: &mut Link,
    feed: &Feed,
    v: &View,
    watch: &Watch,
    staged: Option<&Staged>,
    eye: Vec3,
    failed: Option<String>,
) {
    let Some(job) = link.job.take() else { return };
    let mut reply = json!({
        "id": job.id,
        "ok": failed.is_none(),
        "steps": job.results,
        "state": state(link, feed, v, watch, staged, eye),
    });
    if let Some(why) = failed {
        reply["error"] = json!("step-failed");
        reply["detail"] = json!(why);
    }
    link.send(&reply);
}

#[allow(clippy::too_many_arguments)]
fn run(
    link: &mut Link,
    commands: &mut Commands,
    feed: &Feed,
    v: &mut View,
    watch: &mut Watch,
    staged: &mut Option<Staged>,
    lens: &mut Projection,
    eye: Vec3,
    now: f64,
    step: &Command,
    flight: &mut free_camera::Flight,
    feedback: &mut crate::feedback::Feedback,
) -> Result<Value, String> {
    use navigation::{Destination, Source};
    let mut moved = true;
    let result = match step {
        Command::State => {
            moved = false;
            Ok(state(link, feed, v, watch, staged.as_ref(), eye))
        }
        Command::PlayStories => {
            if staged.is_some() || flight.active() {
                return Err("Return to the ordinary camera first".into());
            }
            watch.play_stories(v, feed);
            Ok(Value::Null)
        }
        Command::NextStory | Command::Stay => {
            if !watch.auto || !v.quiet_ui {
                return Err("Start Play stories first".into());
            }
            if matches!(step, Command::NextStory) {
                watch.next_story();
            } else if !watch.stay(v, feed) {
                return Err("No subject on screen yet".into());
            }
            Ok(Value::Null)
        }
        Command::WatchNow => {
            let target = crate::observer::watch_now::first(feed)
                .ok_or("There is nothing to watch right now.")?;
            navigation::go(
                v,
                feed,
                watch,
                crate::finder::destination(target, crate::finder::Action::Follow),
                Source::WatchActivity,
            );
            Ok(json!({"target": target_id(target)}))
        }
        Command::Routines => {
            moved = false;
            Ok(routines_response())
        }
        Command::Find { query } => {
            moved = false;
            let rows = crate::finder::search(feed, query, 5);
            Ok(json!(rows
                .into_iter()
                .map(|(t, name, detail)| json!({"id": target_id(t), "name": name, "detail": detail}))
                .collect::<Vec<_>>()))
        }
        Command::Inspect { target } => {
            let t = resolve(feed, target)?;
            navigation::go(v, feed, watch, Destination::Inspect(t), Source::Scene);
            Ok(json!({"target": target_id(t)}))
        }
        Command::Embody { target } => {
            use crate::spirit::Subject;
            if staged.is_some() {
                return Err("Return to the ordinary camera first".into());
            }
            let subject = if target == "generator" {
                Subject::Generator
            } else if let Target::Resident(id) = resolve(feed, target)? {
                Subject::Resident(id)
            } else {
                return Err("Choose the generator or a resident".into());
            };
            if !navigation::embody(v, feed, watch, subject) {
                return Err(
                    "Leave the current perspective or choose a subject on the island".into(),
                );
            }
            Ok(json!({"target": target_id(subject.inspector(feed))}))
        }
        Command::LeaveEmbodiment => {
            if !navigation::leave(v, feed, watch) {
                return Err("There is no embodiment to leave".into());
            }
            Ok(Value::Null)
        }
        Command::Locate { target } => {
            let t = resolve(feed, target)?;
            let to = match t {
                Target::Resident(id) => Destination::LocateResident(id),
                Target::Place(id) => Destination::Room(id, 52.),
            };
            navigation::go(v, feed, watch, to, Source::Scene);
            Ok(json!({"target": target_id(t)}))
        }
        Command::Follow { target } => match resolve(feed, target)? {
            Target::Resident(id) => {
                navigation::go(v, feed, watch, Destination::Follow(id, None), Source::Scene);
                if !v.follow {
                    return Err(format!("resident:{id} is not on the island to follow"));
                }
                Ok(resident_brief(feed, id))
            }
            Target::Place(id) => Err(format!("place:{id} is a place; follow takes a resident")),
        },
        Command::Unfollow => {
            // The same as Escape.
            v.inspect = false;
            v.peek = None;
            v.ferry = None;
            v.room = None;
            v.follow = false;
            Ok(Value::Null)
        }
        Command::Back => {
            if !navigation::back(v, feed, watch) {
                return Err("there is no earlier view".into());
            }
            Ok(Value::Null)
        }
        Command::Camera {
            aim,
            span,
            yaw_deg,
            tilt_deg,
            reset,
        } => {
            navigation::change_camera(v, |v| {
                if *reset {
                    v.reset_camera();
                }
                if let Some([x, z]) = aim {
                    v.follow = false;
                    v.aim = Vec3::new(*x, 0., *z);
                }
                if let Some(span) = span {
                    v.zoom = *span;
                }
                if let Some(yaw) = yaw_deg {
                    v.yaw = yaw.to_radians();
                }
                if let Some(tilt) = tilt_deg {
                    v.tilt = tilt.to_radians().clamp(0.2, 1.57);
                }
            });
            watch.auto = false;
            Ok(Value::Null)
        }
        Command::FreeCamera { eye, target, fov } => {
            let fields = [
                eye[0].to_string(),
                eye[1].to_string(),
                eye[2].to_string(),
                "at".into(),
                target[0].to_string(),
                target[1].to_string(),
                target[2].to_string(),
                fov.to_string(),
            ];
            let refs: Vec<&str> = fields.iter().map(String::as_str).collect();
            let pose = free_camera::parse(&refs)?;
            flight.leave(v, feed, lens);
            stage(link, commands, feed, staged, lens, pose)
        }
        Command::StageFrame { target } => {
            let t = resolve(feed, target)?;
            let at = where_is(feed, t);
            // Stand back along the ordinary camera's heading, a little above
            // head height, so the staged frame shows the same side.
            let back = Quat::from_rotation_y(v.yaw) * Vec3::new(0., 0., 1.);
            let distance = if matches!(t, Target::Place(_)) {
                24.
            } else {
                9.
            };
            let eye = at + back * distance + Vec3::Y * (distance * 0.35 + 1.6);
            let aim = at + Vec3::Y * 1.2;
            let fields = [
                eye.x.to_string(),
                eye.y.to_string(),
                eye.z.to_string(),
                "at".into(),
                aim.x.to_string(),
                aim.y.to_string(),
                aim.z.to_string(),
                "50".into(),
            ];
            let refs: Vec<&str> = fields.iter().map(String::as_str).collect();
            let pose = free_camera::parse(&refs)?;
            flight.leave(v, feed, lens);
            stage(link, commands, feed, staged, lens, pose).map(|mut r| {
                r["target"] = json!(target_id(t));
                r
            })
        }
        Command::OrdinaryCamera => {
            if staged.take().is_some() {
                commands.remove_resource::<Staged>();
                if let Some(ordinary) = link.lens.take() {
                    *lens = ordinary;
                }
            } else if flight.active() {
                flight.leave(v, feed, lens);
            } else {
                moved = false;
            }
            Ok(Value::Null)
        }
        Command::PlayerCamera { on: true } => {
            if staged.is_some() {
                return Err("a staged frame is showing; send ordinary-camera first".into());
            }
            flight.enter(v, feed, lens);
            let pose = flight
                .fly()
                .map(|f| f.pose(free_camera::floor(feed)))
                .ok_or("the free camera did not start")?;
            Ok(pose.report(feed.seed, feed.view.minute, None))
        }
        Command::PlayerCamera { on: false } => {
            if flight.active() {
                flight.leave(v, feed, lens);
            } else {
                moved = false;
            }
            Ok(Value::Null)
        }
        Command::Fly { offset, turn } => {
            let ground = free_camera::floor(feed);
            let Some(fly) = flight.fly_mut() else {
                return Err("the free camera is off; send player-camera with on true".into());
            };
            if let Some([yaw, pitch]) = turn {
                fly.turn(*yaw, *pitch);
            }
            if let Some([right, up, forward]) = offset {
                fly.travel(Vec3::new(*right, *up, *forward), &ground);
            }
            let pose = fly.pose(&ground);
            let mut report = pose.report(feed.seed, feed.view.minute, None);
            report["eye_above_floor"] = json!(round(pose.eye.y - ground(pose.eye.x, pose.eye.z)));
            Ok(report)
        }
        Command::Photo => {
            moved = false;
            if !flight.active() {
                return Err("the free camera is off; send player-camera with on true".into());
            }
            link.shots += 1;
            flight
                .photo(feed)
                .ok_or_else(|| "a photo is still being saved; wait a moment".to_string())
        }
        Command::Speed { rate } => {
            let rate = rate_value(rate)?;
            feed.input
                .try_send(Cmd::Rate(rate))
                .map_err(|_| "the simulation is busy; try again".to_string())?;
            moved = false;
            let asked = if rate == u32::MAX {
                json!("max")
            } else {
                json!(rate)
            };
            Ok(json!({ "asked": asked }))
        }
        Command::Step => {
            moved = false;
            if feed.view.speed != 0 {
                return Err("step works only while paused".into());
            }
            feed.input
                .try_send(Cmd::Step)
                .map_err(|_| "the simulation is busy; try again".to_string())?;
            Ok(Value::Null)
        }
        Command::Panel { name, open } => {
            let open = *open;
            match name {
                PanelName::Chart => {
                    if v.atlas != open {
                        panel::toggle_overview(v, feed, watch);
                    }
                }
                PanelName::Finder if open => crate::finder::open(v),
                _ => navigation::jump(v, watch, |v, watch| match name {
                    PanelName::News => watch.news = open,
                    PanelName::IslandLife => watch.island_life.open = open,
                    PanelName::Chronicle => watch.chronicle.open = open,
                    PanelName::Log => v.history = open,
                    PanelName::Inspector => v.inspect = open,
                    PanelName::Finder => v.finder.open = false,
                    PanelName::Chart => {}
                }),
            }
            Ok(Value::Null)
        }
        Command::Wait { minutes, seconds } => {
            moved = false;
            if let Some(m) = minutes {
                if feed.view.speed == 0 {
                    return Err(
                        "the island is paused; set a speed before waiting for minutes".into(),
                    );
                }
                link.hold = Some(Hold::Minute(
                    feed.view.minute + m,
                    now + WAIT_LIMIT_SECS as f64,
                ));
            } else {
                link.hold = Some(Hold::Until(now + seconds.unwrap_or(0.) as f64));
            }
            Ok(json!({"from_minute": feed.view.minute}))
        }
        Command::Capture { name } => {
            moved = false;
            Ok(shoot(link, commands, feed, v, staged.as_ref(), eye, name))
        }
        Command::Sequence {
            name,
            frames,
            every_seconds,
        } => {
            moved = false;
            // Unroll into captures with waits between them, ahead of the
            // rest of this command: the first frame is taken straight away.
            let mut unrolled = Vec::new();
            for n in 0..*frames {
                if n > 0 {
                    unrolled.push(Command::Wait {
                        minutes: None,
                        seconds: Some(*every_seconds),
                    });
                }
                unrolled.push(Command::Capture {
                    name: format!("{name}-{n:02}"),
                });
            }
            if let Some(job) = link.job.as_mut() {
                for step in unrolled.into_iter().rev() {
                    job.steps.push_front(step);
                }
            }
            Ok(json!({"frames": frames, "every_seconds": every_seconds}))
        }
        Command::Routine { .. } => Err("routines are expanded when read".into()),
        Command::Leave => {
            moved = false;
            Ok(json!({"shots": link.shots}))
        }
        Command::Feedback { tab } => {
            moved = false;
            feedback.show(match tab {
                FeedbackTab::NewNote => Some(false),
                FeedbackTab::SentNotes => Some(true),
                FeedbackTab::Closed => None,
            });
            if *tab != FeedbackTab::SentNotes {
                return Ok(Value::Null);
            }
            // The rows the tab is about to draw, so a harness can check the
            // Runner status without reading the private folder itself.
            let root = crate::feedback::root().map_err(String::from)?;
            let rows: Vec<Value> = feedback
                .sent_notes(&root)
                .into_iter()
                .map(|(id, status)| json!({"report": id, "status": status}))
                .collect();
            Ok(json!({ "sent": rows }))
        }
        Command::FeedbackNote { text } => {
            moved = false;
            feedback.write(text);
            Ok(json!({ "bytes": text.len() }))
        }
        Command::FeedbackCapture => {
            moved = false;
            feedback.request_capture().map_err(String::from)?;
            // Twice the window's own screenshot wait, so its timeout message
            // is what the reply carries.
            link.hold = Some(Hold::FeedbackShot(now + 20.));
            Ok(Value::Null)
        }
        Command::FeedbackMark { at } => {
            moved = false;
            let marks = feedback.mark(*at).map_err(String::from)?;
            Ok(json!({ "marks": marks }))
        }
        Command::FeedbackSubmit => {
            moved = false;
            let root = crate::feedback::root().map_err(String::from)?;
            // The open window records the scene on its first drawn frame; a
            // made-up camera here would be a false reading in the report.
            if !feedback.has_context() {
                return Err("Feedback has not drawn yet; wait a moment after opening it".into());
            }
            match feedback.submit(&root, || json!({})) {
                Ok(id) => Ok(json!({"report": id, "message": feedback.message()})),
                Err(()) => Err(feedback.message().to_string()),
            }
        }
    };
    if moved && result.is_ok() {
        link.view += 1;
    }
    result
}

fn stage(
    link: &mut Link,
    commands: &mut Commands,
    feed: &Feed,
    staged: &mut Option<Staged>,
    lens: &mut Projection,
    pose: free_camera::Pose,
) -> Result<Value, String> {
    let ground = crate::terrain::surface(&feed.ground, pose.eye.x as f64, pose.eye.z as f64) as f32;
    if pose.eye.y < ground + free_camera::MIN_CLEARANCE {
        return Err(format!(
            "the eye would be under the ground ({ground:.2} m) there"
        ));
    }
    if link.lens.is_none() {
        link.lens = Some(lens.clone());
    }
    *lens = pose.projection();
    *staged = Some(Staged(pose));
    commands.insert_resource(Staged(pose));
    Ok(pose.report(feed.seed, feed.view.minute, Some(ground)))
}

fn shoot(
    link: &mut Link,
    commands: &mut Commands,
    feed: &Feed,
    v: &View,
    staged: Option<&Staged>,
    eye: Vec3,
    name: &str,
) -> Value {
    link.shots += 1;
    if let Some(mailbox) = &link.mailbox {
        let sample = 1 + link.job.as_ref().map_or(0, |job| {
            job.results
                .iter()
                .filter(|step| step["do"] == "capture")
                .count()
        });
        mailbox.capture(commands, sample);
        return json!({"sample": sample});
    }
    let file = format!("{}/{:03}-{name}.png", link.session.folder(), link.shots);
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(file.clone()));
    let framing = if staged.is_some() {
        "scripted"
    } else if link.flying.is_some() {
        "player free camera"
    } else {
        "ordinary"
    };
    json!({
        "file": file,
        "view": format!("view:{}", link.view),
        "framing": framing,
        "behavior": "natural",
        "build": link.session.build,
        "minute": feed.view.minute,
        "clock": panel::calendar(feed.view.minute),
        "following": v.follow.then(|| format!("resident:{}", v.selected)),
        "selected": resident_brief(feed, v.selected),
        "eye": [round(eye.x), round(eye.y), round(eye.z)],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

    fn args(text: &str) -> Vec<String> {
        text.split_whitespace().map(String::from).collect()
    }

    fn session() -> Session {
        Session {
            token: "fixture-1".into(),
            build: SHA.into(),
        }
    }

    fn line(body: &str) -> String {
        format!(r#"{{"session":"fixture-1","build":"{SHA}","id":7,{body}}}"#)
    }

    #[test]
    fn playtest_normal_preview_has_no_session() {
        assert_eq!(
            Session::from_args(&args("42 --minute 900"), Some(SHA)),
            Ok(None)
        );
        assert_eq!(Session::from_args(&[], None), Ok(None));
    }

    #[test]
    fn playtest_session_binds_to_the_built_commit() {
        let text = format!("42 --minute 900 --playtest fixture-1 --playtest-build {SHA}");
        assert_eq!(
            Session::from_args(&args(&text), Some(SHA)),
            Ok(Some(session()))
        );
        // An unverified or different build refuses to start a session.
        assert!(Session::from_args(&args(&text), None).is_err());
        let other = "f".repeat(40);
        assert!(Session::from_args(&args(&text), Some(other.as_str())).is_err());
        // Both flags or neither; short tokens and short SHAs are refused.
        assert!(Session::from_args(&args("--playtest fixture-1"), Some(SHA)).is_err());
        assert!(
            Session::from_args(
                &args(&format!("--playtest x --playtest-build {SHA}")),
                Some(SHA)
            )
            .is_err()
        );
        assert!(
            Session::from_args(
                &args("--playtest fixture-1 --playtest-build 0123"),
                Some("0123")
            )
            .is_err()
        );
    }

    #[test]
    fn playtest_session_refuses_staged_scene_flags() {
        for flag in [
            "--construction ready",
            "--capture-harbor",
            "--boat-assist",
            "--scenario x.json",
        ] {
            let text = format!("42 --playtest fixture-1 --playtest-build {SHA} {flag}");
            assert!(
                Session::from_args(&args(&text), Some(SHA)).is_err(),
                "allowed {flag}"
            );
        }
        let ok = format!(
            "7 --window-size 1280 800 --playtest fixture-1 --playtest-build {SHA} --watch-mode"
        );
        assert!(Session::from_args(&args(&ok), Some(SHA)).unwrap().is_some());
    }

    #[test]
    fn playtest_lines_are_bound_to_session_and_build() {
        let s = session();
        let (id, steps) = parse_line(&s, &line(r#""do":"follow","target":"fishing""#)).unwrap();
        assert_eq!(id, 7);
        assert_eq!(
            steps,
            vec![Command::Follow {
                target: "fishing".into()
            }]
        );

        let wrong = format!(r#"{{"session":"someone-else","build":"{SHA}","id":1,"do":"state"}}"#);
        let reject = parse_line(&s, &wrong).unwrap_err();
        assert_eq!(reject.error, "wrong-session");
        assert!(!reject.reply().to_string().contains("someone-else"));

        let stale = r#"{"session":"fixture-1","build":"ffffffffffffffffffffffffffffffffffffffff","id":1,"do":"state"}"#;
        assert_eq!(parse_line(&s, stale).unwrap_err().error, "wrong-build");
        assert_eq!(parse_line(&s, "not json").unwrap_err().error, "bad-json");
        assert_eq!(
            parse_line(&s, &line(r#""do":"shell","cmd":"ls""#))
                .unwrap_err()
                .error,
            "unknown-command"
        );
        // Known commands refuse fields they don't take.
        assert_eq!(
            parse_line(&s, &line(r#""do":"capture","name":"a","path":"/etc""#))
                .unwrap_err()
                .error,
            "bad-arguments"
        );
    }

    #[test]
    fn playtest_arguments_stay_within_ordinary_limits() {
        let s = session();
        let bad = [
            r#""do":"capture","name":"../escape""#,
            r#""do":"speed","rate":7"#,
            r#""do":"camera","span":2"#,
            r#""do":"camera","tilt_deg":5"#,
            r#""do":"wait","seconds":600"#,
            r#""do":"wait""#,
            r#""do":"sequence","name":"walk","frames":40,"every_seconds":1"#,
            r#""do":"free-camera","eye":[0,2,0],"target":[0,2,0],"fov":50"#,
            r#""do":"routine","name":"follow-action""#,
            r#""do":"feedback","tab":"inbox""#,
            r#""do":"feedback-note","text":"   ""#,
            r#""do":"feedback-mark","at":[1.5,0.2]"#,
        ];
        for body in bad {
            assert_eq!(
                parse_line(&s, &line(body)).unwrap_err().error,
                "bad-arguments",
                "accepted {body}"
            );
        }
        for body in [
            r#""do":"speed","rate":"pause""#,
            r#""do":"speed","rate":"max""#,
            r#""do":"speed","rate":50"#,
            r#""do":"panel","name":"island-life","open":true"#,
            r#""do":"camera","aim":[86,347],"span":120,"yaw_deg":-30,"tilt_deg":40"#,
            r#""do":"feedback","tab":"sent-notes""#,
            r#""do":"feedback-note","text":"The boat label covers the jetty""#,
            r#""do":"feedback-capture""#,
            r#""do":"feedback-mark","at":[0.4,0.6]"#,
            r#""do":"feedback-submit""#,
        ] {
            assert!(parse_line(&s, &line(body)).is_ok(), "refused {body}");
        }
    }

    #[test]
    fn playtest_routines_expand_to_labelled_primitives() {
        let s = session();
        let (_, steps) = parse_line(
            &s,
            &line(r#""do":"routine","name":"compare-views","target":"place:3""#),
        )
        .unwrap();
        let origins: Vec<_> = steps.iter().map(origin).collect();
        assert!(origins.contains(&"staged"));
        assert!(origins.contains(&"ordinary"));
        let captures = steps
            .iter()
            .filter(|s| matches!(s, Command::Capture { .. }))
            .count();
        assert_eq!(captures, 2);
        // The staged frame is always undone before the routine ends.
        let last_stage = steps
            .iter()
            .rposition(|s| matches!(s, Command::StageFrame { .. }))
            .unwrap();
        assert!(steps[last_stage..].contains(&Command::OrdinaryCamera));
        let response = routines_response();
        let commands: Vec<String> = serde_json::from_value(response["commands"].clone()).unwrap();
        assert!(
            commands
                .iter()
                .map(String::as_str)
                .eq(COMMANDS.iter().copied())
        );

        // Every routine advertised in the response parses.
        for routine in response["routines"].as_array().unwrap() {
            let body = format!(
                r#""do":"routine","name":{},"target":"fishing""#,
                routine["name"]
            );
            assert!(parse_line(&s, &line(&body)).is_ok(), "{body}");
        }
    }

    #[test]
    fn playtest_targets_resolve_to_stable_ids() {
        let feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::ISLAND), 480);
        assert_eq!(resolve(&feed, "resident:0"), Ok(Target::Resident(0)));
        assert_eq!(resolve(&feed, "place:1"), Ok(Target::Place(1)));
        assert!(resolve(&feed, "resident:99999").is_err());
        let market = feed
            .data
            .rooms
            .iter()
            .position(|room| room.key == "bay-market")
            .unwrap();
        let name = feed.data.rooms[market].name.clone();
        // Words go through Find; an exact place name finds that place (or a
        // place of the same name in another settlement).
        match resolve(&feed, &name).unwrap() {
            Target::Place(id) => assert_eq!(feed.data.rooms[id].name, name),
            other => panic!("{name} found {other:?}"),
        }
        assert_eq!(target_id(Target::Place(market)), format!("place:{market}"));
        assert!(resolve(&feed, "zzzz-no-such-thing").is_err());
    }
}
