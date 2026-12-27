//! Local island saves. Only the simulation thread can pair a snapshot with
//! all of the driver's preceding commands. The driver stays frozen until
//! the file is checked and published.
use crate::{Feed, View, bridge::Cmd, rover::Rover};
use bevy_egui::egui;
use sim_core::Sim;
use std::{
    fs::{self, File},
    io::{Read, Seek, Write},
    path::{Path, PathBuf},
    sync::mpsc,
};

type Outcome<T> = Result<T, String>;
const MAGIC: &[u8; 8] = b"TANGO001";
const BEFORE: usize = 3;
const LABELS: [&str; 4] = ["Island 1", "Island 2", "Island 3", "Before skip"];

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Place<R = Rover> {
    rover: R,
    selected: usize,
    follow: bool,
    focus: [f32; 3],
    span: f32,
    yaw: f32,
    tilt: f32,
}

impl Place {
    pub fn install(self, v: &mut View, feed: &Feed) {
        v.selected = self.selected;
        v.follow = self.follow;
        v.focus = self.focus.into();
        v.aim = v.focus;
        v.span = self.span;
        v.zoom = self.span;
        v.yaw = self.yaw;
        v.tilt = self.tilt;
        v.rover = self.rover;
        v.rover.restored(feed);
        let _ = feed.input.try_send(Cmd::Select(v.selected));
    }
}

#[cfg(not(test))]
fn folder() -> Outcome<PathBuf> {
    std::env::home_dir()
        .map(|p| p.join(".isle-of-tango").join("saves"))
        .ok_or_else(|| "No home folder found".into())
}

#[cfg(test)]
fn folder() -> Outcome<PathBuf> {
    // Test play must never read or write the player's actual saves.
    Ok(PathBuf::from(format!("../../target/islands-test-{}", std::process::id())))
}

fn slot(root: &Path, n: usize) -> PathBuf {
    root.join(format!("island-{n}.save"))
}

fn err(e: impl std::fmt::Display) -> String { e.to_string() }

fn header(input: &mut impl Read) -> Outcome<(u64, u64, u64)> {
    let mut word = [0; 8];
    input.read_exact(&mut word).map_err(err)?;
    if &word != MAGIC { return Err("Unknown save format".into()); }
    let mut next = || {
        input.read_exact(&mut word).map_err(err)?;
        Ok::<_,String>(u64::from_le_bytes(word))
    };
    Ok((next()?, next()?, next()?))
}

// Detect accidental edits and incomplete copies before deserializing local data.
fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100000001b3))
}

pub fn read(mut file: impl Read) -> Outcome<(Sim, Place)> {
    let (seed, minute, expected) = header(&mut file)?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).map_err(err)?;
    if checksum(&bytes) != expected { return Err("Damaged island save".into()); }
    let ((state, agents), place): ((sim_core::State, Vec<sim_core::Agent>), Place) =
        serde_json::from_slice(&bytes).map_err(err)?;
    if state.seed != seed || state.clock.now != minute || place.selected >= agents.len() {
        return Err("Island and camera do not match".into());
    }
    let sim = Sim::restore(state, agents)?;
    place.rover.validate_save(&sim)?;
    Ok((sim, place))
}

pub struct WriteIsland {
    path: PathBuf,
    place: Vec<u8>,
    replace: bool,
    done: mpsc::Sender<Outcome<()>>,
}

impl WriteIsland {
    pub fn finish(self, sim: &Sim) {
        let _ = self.done.send(write(sim, &self.path, &self.place, self.replace));
    }
}

fn write(sim: &Sim, path: &Path, place: &[u8], replace: bool) -> Outcome<()> {
    let mut bytes = vec![b'['];
    serde_json::to_writer(&mut bytes, &sim.snapshot()).map_err(err)?;
    bytes.push(b',');
    bytes.extend_from_slice(place);
    bytes.push(b']');
    let temp = path.with_extension(format!("{}.tmp", rand::random::<u64>()));
    let mut out = File::create_new(&temp).map_err(err)?;
    let result = (|| {
        out.write_all(MAGIC).map_err(err)?;
        for n in [sim.state().seed, sim.state().clock.now, checksum(&bytes)] {
            out.write_all(&n.to_le_bytes()).map_err(err)?;
        }
        out.write_all(&bytes).map_err(err)?;
        out.sync_all().map_err(err)?;
        drop(out);
        // Never displace a working save with a snapshot this build can't open.
        read(File::open(&temp).map_err(err)?)?;
        if replace {
            fs::rename(&temp, path).map_err(err)
        } else {
            fs::hard_link(&temp, path).map_err(err)
        }
    })();
    let _ = fs::remove_file(temp);
    result
}

pub(crate) fn save(feed: &Feed, v: &View, path: PathBuf, replace: bool) -> Outcome<()> {
    // Borrow the rover, including an in-progress lift, without cloning the
    // terrain collision cache or handing render resources to the worker.
    let place = serde_json::to_vec(&Place {
        rover: &v.rover,
        selected: v.selected,
        follow: v.follow,
        focus: v.focus.to_array(),
        span: v.span,
        yaw: v.yaw,
        tilt: v.tilt,
    }).map_err(err)?;
    let (done, rx) = mpsc::channel();
    feed.input.try_send(Cmd::Save(WriteIsland { path, place, replace, done })).map_err(err)?;
    rx.recv().map_err(err)?
}

// A different seed owns different terrain, meshes, resident entities and
// renderer caches. Reopen with the same verified file handle, even if the
// slot gets replaced while the new renderer is starting.
fn reopen(path: &Path) -> Outcome<()> {
    let mut file = File::open(path).map_err(err)?;
    read(&mut file)?;
    file.rewind().map_err(err)?;
    let mut cmd = std::process::Command::new(std::env::current_exe().map_err(err)?);
    cmd.arg("--resume-island").stdin(file);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        Err(err(cmd.exec()))
    }
    #[cfg(not(unix))]
    {
        cmd.spawn().map_err(err)?;
        Ok(())
    }
}

#[derive(Default)]
pub struct Desk {
    pub enabled: bool,
    pub open: bool,
    confirm: Option<(usize, bool)>,
    message: String,
    resume: u32,
    until: Option<u64>,
    labels: Vec<Option<String>>,
}

pub fn open(v: &mut View, feed: &Feed) {
    if !v.saves.enabled || feed.screened.is_some() { return; }
    let mut desk = Desk {
        enabled: true,
        open: true,
        resume: feed.view.speed,
        until: feed.view.stop_at,
        ..Default::default()
    };
    if let Ok(root) = folder() {
        for n in 0..LABELS.len() {
            let label = match File::open(slot(&root,n)) {
                Ok(mut f) => Some(match header(&mut f) {
                    Ok((seed, t, _)) if t / 1440 < 3650000 => format!("{}  ·  seed {seed}", crate::panel::calendar(t)),
                    _ => "Unreadable save".into(),
                }),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                Err(e) => Some(err(e)),
            };
            desk.labels.push(label);
        }
    } else { desk.message = "No home folder found".into(); }
    if feed.view.speed != 0 && feed.input.send(Cmd::Rate(0)).is_err() {
        desk.message = "Island unavailable".into();
    }
    v.saves = desk;
}

pub fn close(v: &mut View, feed: &Feed) {
    v.saves.open = false;
    if v.saves.resume != 0 {
        let command = match v.saves.until {
            Some(target) if target > feed.view.minute => Cmd::RunUntil(target),
            Some(_) => return,
            None if v.saves.resume == u32::MAX => return,
            None => Cmd::Rate(v.saves.resume),
        };
        let _ = feed.input.try_send(command);
    }
}

pub fn before_skip(feed: &Feed, v: &mut View) -> bool {
    if !v.saves.enabled { return true; }
    match store(feed, v, BEFORE, true) {
        Ok(()) => true,
        Err(e) => {
            open(v,feed);
            v.saves.message = format!("Skip stopped. Could not save first. {e}");
            false
        }
    }
}

fn store(feed: &Feed, v: &View, n: usize, replace: bool) -> Outcome<()> {
    let root = folder()?;
    fs::create_dir_all(&root).map_err(err)?;
    save(feed, v, slot(&root,n), replace)
}

pub fn show(ctx: &egui::Context, v: &mut View, feed: &Feed) {
    egui::Window::new("Island saves")
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .order(egui::Order::Foreground).collapsible(false).resizable(false).title_bar(false)
        .show(ctx, |ui| {
            ui.set_width(420.);
            ui.heading(egui::RichText::new("ISLAND SAVES").color(crate::theme::GLASS));
            ui.label(format!("Now   ·   {}", crate::panel::calendar(feed.view.minute)));
            ui.separator();
            for (n, name) in LABELS.iter().enumerate().take(v.saves.labels.len()) {
                let filled = v.saves.labels[n].is_some();
                ui.horizontal(|ui| {
                    ui.strong(*name);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add_enabled(filled, egui::Button::new("Load")).clicked() {
                            v.saves.confirm = Some((n,false));
                        }
                        if n != BEFORE && ui.button("Save").clicked() {
                            v.saves.confirm = Some((n,true));
                        }
                    });
                });
                ui.label(v.saves.labels[n].as_deref().unwrap_or("Empty"));
                ui.separator();
            }
            if let Some((n, writing)) = v.saves.confirm {
                let filled = v.saves.labels[n].is_some();
                ui.label(if writing {
                    format!("Replace {} with the current island?",LABELS[n])
                } else {
                    format!("Reopen {}? Unsaved changes will be lost.",LABELS[n])
                });
                ui.horizontal(|ui| {
                    if writing && !filled || ui.button(if writing {"Replace"} else {"Load island"}).clicked() {
                        v.saves.confirm = None;
                        let result = if writing {store(feed,v,n,filled)} else {folder().and_then(|root| reopen(&slot(&root,n)))};
                        match result {
                            Ok(()) if writing => {
                                let (resume, until) = (v.saves.resume, v.saves.until);
                                open(v, feed);
                                v.saves.resume = resume;
                                v.saves.until = until;
                                v.saves.message = format!("Saved to {}",LABELS[n]);
                            }
                            Ok(()) => v.quit = true,
                            Err(e) => v.saves.message = format!("Could not {}. {e}", if writing {"save"} else {"load"}),
                        }
                    }
                    if ui.button("Cancel").clicked() { v.saves.confirm = None; }
                });
            } else {
                ui.weak("Season and 90+ day skips replace only Before skip.");
                ui.colored_label(crate::theme::LAMP, &v.saves.message);
            }
            if ui.button("Back   (Esc)").clicked() {close(v,feed);}
        });
}

#[test]
fn slots_accept_clicks_and_keep_manual_saves_separate_from_skips() {
    use egui::{Event, PointerButton, Shape};
    let feed = Feed::at(42, 740);
    let mut v = View::default();
    v.saves.enabled = true;
    open(&mut v, &feed);
    let ctx = egui::Context::default();
    let draw = |v: &mut View, events| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800., 600.))),
            events,
            ..Default::default()
        };
        ctx.run(input, |ctx| show(ctx, v, &feed)).shapes.into_iter().filter_map(|s| {
            if let Shape::Text(t) = s.shape {
                Some((t.galley.text().to_owned(), t.visual_bounding_rect().center()))
            } else {
                None
            }
        }).collect::<Vec<_>>()
    };
    let click = |v: &mut View, name: &str| {
        draw(v, vec![]);
        let labels = draw(v, vec![]);
        let pos = labels.iter().find(|(text, _)| text == name).unwrap_or_else(|| panic!("{labels:?}")).1;
        assert!((0. ..600.).contains(&pos.y));
        for pressed in [true, false] {
            draw(v, vec![Event::PointerMoved(pos), Event::PointerButton {
                pos, button: PointerButton::Primary, pressed, modifiers: Default::default(),
            }]);
        }
    };
    click(&mut v, "Save");
    assert_eq!(v.saves.message, "Saved to Island 1");
    let root = folder().unwrap();
    let first = fs::read(slot(&root, 0)).unwrap();
    click(&mut v, "Save");
    assert_eq!(v.saves.confirm, Some((0, true)));
    click(&mut v, "Cancel");
    click(&mut v, "Load");
    assert_eq!(v.saves.confirm, Some((0, false)));
    click(&mut v, "Cancel");
    click(&mut v, "Back   (Esc)");
    assert!(!v.saves.open);
    assert!(before_skip(&feed, &mut v));
    assert_eq!(first, fs::read(slot(&root, 0)).unwrap());
    assert_eq!(read(File::open(slot(&root, BEFORE)).unwrap()).unwrap().0.state().clock.now, 740);
    fs::remove_file(slot(&root, 0)).unwrap();
    fs::remove_file(slot(&root, BEFORE)).unwrap();
    fs::remove_dir(root).unwrap();
}
