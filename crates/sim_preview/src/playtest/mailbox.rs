use super::*;
use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

pub const FLAG: &str = "--isolated-playtester-v1";

pub fn launch(args: &[String], built: Option<&str>) -> Result<Option<(Session, Mailbox)>, String> {
    if !args.iter().any(|arg| arg == FLAG) {
        return Ok(None);
    }
    // `--windowless` is the only optional extra; it changes where frames are
    // drawn, never what the session may do.
    let (flag, root, build, windowless) = match args {
        [flag, root, build] => (flag, root, build, false),
        [flag, root, build, mode] if mode == presentation::FLAG => (flag, root, build, true),
        _ => {
            return Err(format!(
                "expected {FLAG} MAILBOX BUILD_SHA [{}]",
                presentation::FLAG
            ));
        }
    };
    if flag != FLAG || !full_sha(build) || built != Some(build) {
        return Err("isolated playtest requires the exact build commit".into());
    }
    let root = PathBuf::from(root);
    if !root.is_absolute() || !root.symlink_metadata().is_ok_and(|meta| meta.is_dir()) {
        return Err("isolated playtest requires an existing absolute mailbox directory".into());
    }
    Ok(Some((
        Session {
            token: "isolated".into(),
            build: build.clone(),
        },
        Mailbox {
            root,
            step: 0,
            diagnostic: false,
            pending: None,
            windowless,
            frames: Arc::default(),
        },
    )))
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "kebab-case", deny_unknown_fields)]
enum Action {
    Orient,
    Find {
        query: String,
    },
    Follow {
        target: String,
    },
    WatchNow,
    Inspect,
    Back,
    FreeCamera,
    Move {
        direction: Direction,
    },
    Look {
        direction: Direction,
    },
    Observe {
        speed: Speed,
        seconds: u8,
    },
    Still,
    Motion {
        seconds: u8,
    },
    DiagnosticSeed {
        #[serde(rename = "seed")]
        _seed: u32,
    },
    DiagnosticReplay,
    DiagnosticTrace,
}

#[derive(Deserialize)]
enum Speed {
    #[serde(rename = "1x")]
    Normal,
    #[serde(rename = "2x")]
    Two,
    #[serde(rename = "4x")]
    Four,
    #[serde(rename = "MAX")]
    Max,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Direction {
    Left,
    Right,
    Up,
    Down,
    Forward,
    Back,
    In,
    Out,
}

impl Action {
    fn parse(request: Value) -> Result<Self, &'static str> {
        const UNSUPPORTED: &str = "Unsupported Preview action or arguments.";
        let fields = request.as_object().ok_or(UNSUPPORTED)?.len();
        let action: Self = serde_json::from_value(request).map_err(|_| UNSUPPORTED)?;
        let expected = match action {
            Self::Observe { .. } => 3,
            Self::Find { .. }
            | Self::Follow { .. }
            | Self::Move { .. }
            | Self::Look { .. }
            | Self::Motion { .. }
            | Self::DiagnosticSeed { .. } => 2,
            _ => 1,
        };
        (fields == expected).then_some(action).ok_or(UNSUPPORTED)
    }

    fn commands(self, selected: usize, flying: bool) -> Result<Vec<Command>, &'static str> {
        let steps = match self {
            Self::Orient => expand(Command::Routine {
                name: Routine::Orient,
                target: None,
            }),
            Self::Find { query } => vec![Command::Find { query }],
            Self::Follow { target } => vec![Command::Follow { target }, settle(0.2), still()],
            Self::Inspect => vec![
                Command::Inspect {
                    target: format!("resident:{selected}"),
                },
                settle(0.2),
                still(),
            ],
            Self::Back => vec![Command::Back, settle(0.2), still()],
            Self::FreeCamera => vec![Command::PlayerCamera { on: !flying }, settle(0.2), still()],
            Self::Move { direction } => {
                let offset = match direction {
                    Direction::Left => [-5., 0., 0.],
                    Direction::Right => [5., 0., 0.],
                    Direction::Up => [0., 5., 0.],
                    Direction::Down => [0., -5., 0.],
                    Direction::Forward | Direction::In => [0., 0., 5.],
                    Direction::Back | Direction::Out => [0., 0., -5.],
                };
                vec![
                    Command::Fly {
                        offset: Some(offset),
                        turn: None,
                    },
                    settle(0.2),
                    still(),
                ]
            }
            Self::Look { direction } => {
                let turn = match direction {
                    Direction::Left => [-15., 0.],
                    Direction::Right => [15., 0.],
                    Direction::Up => [0., 15.],
                    Direction::Down => [0., -15.],
                    _ => return Err("Look takes left, right, up or down."),
                };
                vec![
                    Command::Fly {
                        offset: None,
                        turn: Some(turn),
                    },
                    settle(0.2),
                    still(),
                ]
            }
            Self::Observe {
                speed,
                seconds: seconds @ 1..=12,
            } => {
                let rate = match speed {
                    Speed::Normal => Rate::Number(1),
                    Speed::Max => Rate::Name("max".into()),
                    _ => return Err("Preview's speed controls do not offer that rate."),
                };
                vec![Command::Speed { rate }, settle(seconds.into()), still()]
            }
            Self::WatchNow => vec![Command::WatchNow, settle(0.2), still()],
            Self::Still => vec![still()],
            Self::Motion {
                seconds: seconds @ 1..=6,
            } => {
                vec![Command::Sequence {
                    name: "motion".into(),
                    frames: 3,
                    every_seconds: f32::from(seconds) / 2.,
                }]
            }
            _ => return Err("This action is unavailable in this Preview session."),
        };
        if steps.iter().any(|step| check(step).is_err()) {
            return Err("Invalid arguments for this Preview action.");
        }
        Ok(steps)
    }
}

fn settle(seconds: f32) -> Command {
    Command::Wait {
        minutes: None,
        seconds: Some(seconds),
    }
}

fn still() -> Command {
    Command::Capture {
        name: "still".into(),
    }
}

/// What happened to one requested frame, keyed by file name. Only frames this
/// process captured count, so a stale file in the folder can never answer.
type Frames = Arc<Mutex<std::collections::HashMap<String, Result<[u32; 2], String>>>>;

pub struct Mailbox {
    pub root: PathBuf,
    step: u64,
    diagnostic: bool,
    pending: Option<(Instant, Value)>,
    /// Frames come from the windowless image instead of the primary window.
    pub windowless: bool,
    frames: Frames,
}

impl Mailbox {
    pub fn opening(&self) -> Vec<Command> {
        vec![settle(1.), still()]
    }

    pub fn frame_path(&self, sample: usize) -> PathBuf {
        self.root.join(format!("frame-{}-{sample}.png", self.step))
    }

    pub fn capture(&self, commands: &mut Commands, sample: usize) {
        use bevy::render::view::screenshot::ScreenshotCaptured;
        let path = self.frame_path(sample);
        let name = format!("frame-{}-{sample}.png", self.step);
        let frames = self.frames.clone();
        let expected = self.windowless.then(presentation::physical);
        let shot = if self.windowless {
            Screenshot::image(presentation::OUTPUT)
        } else {
            Screenshot::primary_window()
        };
        commands
            .spawn(shot)
            .observe(move |event: On<ScreenshotCaptured>| {
                let temp = path.with_extension("pending.png");
                let outcome = match event.image.clone().try_into_dynamic() {
                    Err(_) => Err("Preview could not read the captured frame.".to_owned()),
                    Ok(image) => {
                        let image = image.to_rgb8();
                        match presentation::frame_fault(&image, expected) {
                            Some(fault) => Err(fault),
                            None if image.save(&temp).is_ok()
                                && fs::rename(&temp, &path).is_ok() =>
                            {
                                Ok([image.width(), image.height()])
                            }
                            None => Err("Preview could not save the captured frame.".to_owned()),
                        }
                    }
                };
                if let Ok(mut frames) = frames.lock() {
                    frames.insert(name.clone(), outcome);
                }
            });
    }

    pub fn reply(&mut self, build: &str, result: &Value) {
        let state = &result["state"];
        let steps = result["steps"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        let find = steps.iter().find(|step| step["do"] == "find");
        let images: Vec<_> = steps
            .iter()
            .filter(|step| step["do"] == "capture" && step.get("result").is_some())
            .enumerate()
            .map(|(i, _)| format!("frame-{}-{}.png", self.step, i + 1))
            .collect();
        let speed_unconfirmed = steps
            .iter()
            .any(|step| step["do"] == "speed" && step["result"]["asked"] != state["speed"]);
        let observed = result["ok"] == true && !speed_unconfirmed;
        let summary = if speed_unconfirmed {
            "Preview did not reach the requested speed.".into()
        } else if !observed {
            steps
                .iter()
                .find_map(|step| step["error"].as_str())
                .or_else(|| result["detail"].as_str())
                .unwrap_or("Preview could not perform that action.")
                .to_owned()
        } else if let Some(find) = find {
            let matches = find["result"]
                .as_array()
                .into_iter()
                .flatten()
                .take(3)
                .map(|row| {
                    format!(
                        "{} ({})",
                        row["name"].as_str().unwrap_or_default(),
                        row["id"].as_str().unwrap_or_default()
                    )
                })
                .collect::<Vec<_>>();
            if matches.is_empty() {
                "Find returned no matches.".into()
            } else {
                format!("Find matched {}.", matches.join(", "))
            }
        } else {
            let selected = &state["selected"];
            let clock = state["clock"].as_str().unwrap_or("Island time");
            if state["following"].is_string() {
                format!(
                    "{clock}, speed {}. Following {} at {}. {}",
                    state["speed"],
                    selected["name"].as_str().unwrap_or("a resident"),
                    selected["place_name"]
                        .as_str()
                        .unwrap_or("their current stop"),
                    selected["doing"].as_str().unwrap_or_default()
                )
            } else {
                format!(
                    "{clock}, speed {}. {} view of the island.",
                    state["speed"],
                    state["camera"]["framing"].as_str().unwrap_or("ordinary")
                )
            }
        };
        let summary: String = summary
            .chars()
            .filter(|c| !c.is_control())
            .take(240)
            .collect();
        let mut reply = json!({
            "build": build, "step": self.step,
            "phase": if self.diagnostic { "diagnostic" } else { "ordinary" },
            "status": if observed { "observed" } else { "unavailable" },
            "summary": if summary.chars().count() >= 8 { &summary } else { "Preview could not perform that action." },
        });
        if observed && !images.is_empty() {
            reply["images"] = json!(images);
            reply["scene"] = json!("island-preview");
        }
        if let Some(faults) = result.get("asset_faults") {
            reply["asset_faults"] = faults.clone();
        }
        if state.is_object() {
            // Enough to compare a windowless frame with a windowed one of the
            // same seed, minute and camera, and to see the clock move.
            reply["presentation"] = json!({
                "mode": if self.windowless { "windowless" } else { "window" },
                "viewport": [presentation::VIEWPORT.0, presentation::VIEWPORT.1],
                "seed": state["seed"], "minute": state["minute"], "clock": state["clock"],
                "speed": state["speed"], "camera": state["camera"],
                "following": state["following"],
                "placeholders": state["placeholders"],
            });
        }
        self.pending = Some((Instant::now(), reply));
    }

    /// Answers the opening request with a failure straight away, for a
    /// session that cannot start (such as a cold startup that ran out of time).
    pub fn fail(&mut self, build: &str, detail: &str) -> io::Result<()> {
        self.reply(build, &json!({"ok": false, "detail": detail}));
        self.deliver()
    }

    fn deliver(&mut self) -> io::Result<()> {
        let Some((_, reply)) = self.pending.take() else {
            return Ok(());
        };
        let pending = self.root.join(format!(".response-{}", self.step));
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&pending)?
            .write_all(reply.to_string().as_bytes())?;
        fs::rename(
            pending,
            self.root.join(format!("response-{}.json", self.step)),
        )?;
        self.step += 1;
        Ok(())
    }

    pub fn poll(
        &mut self,
        build: &str,
        selected: usize,
        flying: bool,
    ) -> io::Result<Option<(u64, Vec<Command>)>> {
        if let Some((since, reply)) = &mut self.pending {
            let names: Vec<String> = reply["images"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|name| name.as_str().map(str::to_owned))
                .collect();
            let frames = self.frames.lock().map(|f| f.clone()).unwrap_or_default();
            let fault = names
                .iter()
                .find_map(|name| frames.get(name).and_then(|f| f.as_ref().err()));
            let done = names.iter().all(|name| frames.contains_key(name));
            let limit = if self.windowless {
                presentation::WINDOWLESS_CAPTURE_SECS
            } else {
                presentation::WINDOW_CAPTURE_SECS
            };
            let late = !done && since.elapsed() >= Duration::from_secs_f64(limit);
            if !done && !late {
                return Ok(None);
            }
            if let Some(why) = fault.cloned().or_else(|| {
                late.then(|| {
                    format!("Preview could not finish the requested captures within {limit:.0} s.")
                })
            }) {
                reply.as_object_mut().unwrap().remove("images");
                reply.as_object_mut().unwrap().remove("scene");
                reply["status"] = json!("unavailable");
                reply["summary"] = json!(why);
            } else if !names.is_empty() {
                reply["presentation"]["frames"] = names
                    .iter()
                    .map(|name| json!({"name": name, "size": frames[name].as_ref().ok()}))
                    .collect();
            }
            self.deliver()?;
        }
        let path = self.root.join(format!("request-{}.json", self.step));
        let Some(request) = read_request(&path)? else {
            return Ok(None);
        };
        if request["action"]
            .as_str()
            .is_some_and(|name| name.starts_with("diagnostic-"))
        {
            self.diagnostic = true;
        }
        let steps = Action::parse(request).and_then(|action| action.commands(selected, flying));
        match steps {
            Ok(steps) => Ok(Some((self.step, steps))),
            Err(detail) => {
                self.reply(build, &json!({"ok": false, "detail": detail}));
                Ok(None)
            }
        }
    }
}

fn read_request(path: &Path) -> io::Result<Option<Value>> {
    match path.symlink_metadata() {
        Ok(meta) if meta.is_file() && meta.len() <= 8192 => {
            let mut bytes = Vec::new();
            fs::File::open(path)?.take(8193).read_to_end(&mut bytes)?;
            Ok(Some(serde_json::from_slice(&bytes).unwrap_or(Value::Null)))
        }
        Ok(_) => Ok(Some(Value::Null)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mailbox_binds_launch_and_rejects_unsupported_requests() {
        let sha = "a".repeat(40);
        let root = std::env::current_dir().unwrap();
        let mut args = vec![FLAG.into(), root.to_str().unwrap().into(), sha.clone()];
        assert!(launch(&args, Some(&"b".repeat(40))).is_err());
        assert!(launch(&args, Some(&sha)).unwrap().is_some());
        let mut windowless = args.clone();
        windowless.push(presentation::FLAG.into());
        assert!(
            launch(&windowless, Some(&sha))
                .unwrap()
                .unwrap()
                .1
                .windowless
        );
        assert!(!launch(&args, Some(&sha)).unwrap().unwrap().1.windowless);
        // A real Preview flag still cannot ride along after `--windowless`.
        windowless.push("--boat-assist".into());
        assert!(launch(&windowless, Some(&sha)).is_err());
        args.push("42".into());
        assert!(launch(&args, Some(&sha)).is_err());
        assert!(launch(&["42".into()], Some(&sha)).unwrap().is_none());

        for request in [
            json!({"action":"still","path":"elsewhere.png"}),
            json!({"action":"shell"}),
            json!({"action":"observe","speed":"1x","seconds":13}),
            json!({"action":"diagnostic-seed","seed":9}),
        ] {
            assert!(
                Action::parse(request)
                    .and_then(|action| action.commands(0, false))
                    .is_err()
            );
        }
        assert_eq!(
            Action::parse(json!({"action":"back"}))
                .unwrap()
                .commands(0, false)
                .unwrap()[0],
            Command::Back
        );
    }

    #[test]
    fn windowless_mailbox_replies_only_with_fresh_checked_frames() {
        let root = std::env::temp_dir().join(format!("isle-windowless-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let sha = "c".repeat(40);
        let args = [
            FLAG.into(),
            root.to_str().unwrap().into(),
            sha.clone(),
            presentation::FLAG.into(),
        ];
        let (_, mut mailbox) = launch(&args, Some(&sha)).unwrap().unwrap();
        // A frame file left in the folder is not this session's capture.
        fs::write(root.join("frame-0-1.png"), b"stale").unwrap();
        let result = json!({"ok": true, "steps": [{"do": "capture", "result": {"sample": 1}}],
            "state": {"seed": 7, "minute": 5060, "clock": "Day 4", "speed": 1,
                "camera": {"framing": "ordinary"}}});
        mailbox.reply(&sha, &result);
        assert!(mailbox.poll(&sha, 0, false).unwrap().is_none());
        assert!(!root.join("response-0.json").exists());
        mailbox
            .frames
            .lock()
            .unwrap()
            .insert("frame-0-1.png".into(), Ok([1440, 900]));
        assert!(mailbox.poll(&sha, 0, false).unwrap().is_none());
        let reply: Value =
            serde_json::from_slice(&fs::read(root.join("response-0.json")).unwrap()).unwrap();
        assert_eq!(reply["status"], "observed");
        assert_eq!(reply["images"], json!(["frame-0-1.png"]));
        assert_eq!(reply["presentation"]["mode"], "windowless");
        assert_eq!(reply["presentation"]["viewport"], json!([1440, 900]));
        assert_eq!(reply["presentation"]["minute"], 5060);
        assert_eq!(
            reply["presentation"]["frames"][0]["size"],
            json!([1440, 900])
        );

        // A blank frame fails the action plainly instead of being shown.
        mailbox.reply(&sha, &result);
        mailbox.frames.lock().unwrap().insert(
            "frame-1-1.png".into(),
            Err("Preview drew a blank frame.".into()),
        );
        mailbox.poll(&sha, 0, false).unwrap();
        let reply: Value =
            serde_json::from_slice(&fs::read(root.join("response-1.json")).unwrap()).unwrap();
        assert_eq!(reply["status"], "unavailable");
        assert_eq!(reply["summary"], "Preview drew a blank frame.");
        assert!(reply.get("images").is_none());

        // Cold startup failure answers the waiting request in its own words.
        mailbox.fail(&sha, "Windowless Preview was not ready after 900 s of cold startup (still waiting for the first UI frame).").unwrap();
        let reply: Value =
            serde_json::from_slice(&fs::read(root.join("response-2.json")).unwrap()).unwrap();
        assert_eq!(reply["status"], "unavailable");
        assert!(reply["summary"].as_str().unwrap().contains("cold startup"));
        fs::remove_dir_all(&root).unwrap();
    }
}
