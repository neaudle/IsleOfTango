//! Local island saves. Only the simulation thread can pair a snapshot with
//! all of the driver's preceding commands. A quick save can then be checked
//! and published while the player continues driving.
use crate::{Feed, View, bridge::Cmd, rover::Rover};
use bevy::prelude::{ButtonInput, KeyCode};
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
const QUICK: usize = 4;
const LABELS: [&str; 5] = ["Island 1", "Island 2", "Island 3", "Before skip", "Quick save"];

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

type Snapshot = (sim_core::State, Vec<sim_core::Agent>);

pub struct WriteIsland(mpsc::Sender<Snapshot>);

impl WriteIsland {
    pub fn finish(self, sim: &Sim) {
        let _ = self.0.send(sim.snapshot());
    }
}

fn write(snapshot: Snapshot, path: &Path, place: &[u8], replace: bool) -> Outcome<()> {
    let seed = snapshot.0.seed;
    let minute = snapshot.0.clock.now;
    let mut bytes = vec![b'['];
    serde_json::to_writer(&mut bytes, &snapshot).map_err(err)?;
    drop(snapshot);
    bytes.push(b',');
    bytes.extend_from_slice(place);
    bytes.push(b']');
    let temp = path.with_extension(format!("{}.tmp", rand::random::<u64>()));
    let mut out = File::create_new(&temp).map_err(err)?;
    let result = (|| {
        out.write_all(MAGIC).map_err(err)?;
        for n in [seed, minute, checksum(&bytes)] {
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
    start_save(feed, v, path, replace)?.wait()
}

// A normal quit must finish an outstanding F6, even if no more frames run.
#[derive(Default)]
pub(crate) struct Pending(Option<std::thread::JoinHandle<Outcome<()>>>);

impl Pending {
    fn wait(&mut self) -> Outcome<()> {
        match self.0.take() {
            None => Ok(()),
            Some(job) => job.join().map_err(|_| "Save worker stopped".to_string())?,
        }
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        if let Err(e) = self.wait() {
            eprintln!("Quick save failed. {e}");
        }
    }
}

pub(crate) fn start_save(feed: &Feed, v: &View, path: PathBuf, replace: bool) -> Outcome<Pending> {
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
    let (tx, rx) = mpsc::channel();
    feed.input.try_send(Cmd::Save(WriteIsland(tx))).map_err(err)?;
    let job = std::thread::Builder::new().name("island-save".into()).spawn(move || {
        write(rx.recv().map_err(err)?, &path, &place, replace)
    }).map_err(err)?;
    Ok(Pending(Some(job)))
}

// A different seed owns different terrain, meshes, resident entities and
// renderer caches. Reopen with the same verified file handle, even if the
// slot gets replaced while the new renderer is starting.
fn verified(mut file: File) -> Outcome<File> {
    file.rewind().map_err(err)?;
    read(&mut file)?;
    file.rewind().map_err(err)?;
    Ok(file)
}

fn reopen(file: File) -> Outcome<()> {
    let file = verified(file)?;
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
    quick_load: Option<File>,
    pending: Pending,
    saved: Option<std::time::Instant>,
    confirm: Option<(usize, bool)>,
    message: String,
    resume: u32,
    until: Option<u64>,
    labels: Vec<Option<String>>,
}

pub fn controls(v: &mut View, feed: &Feed, keys: &ButtonInput<KeyCode>) -> bool {
    use KeyCode::*;
    // Resolve before another save or load so F9 never offers a stale slot.
    if feed.screened.is_none()
        && let Some(job) = &v.saves.pending.0
        && (job.is_finished() || keys.any_just_pressed([F5, F6, F9]))
    {
        match v.saves.pending.wait() {
            Ok(()) => v.saves.saved = Some(std::time::Instant::now()),
            Err(e) => {
                open(v, feed);
                v.saves.message = format!("Quick save failed. {e}");
                return true;
            }
        }
    }
    if v.saves.open {
        if keys.just_pressed(Escape) || keys.just_pressed(F5) {
            close(v, feed);
        } else if keys.just_pressed(F9) && v.saves.quick_load.is_some() {
            load_quick(v);
        }
        return true;
    }
    if !v.saves.enabled || feed.screened.is_some() {
        return false;
    }
    if keys.just_pressed(F5) {
        open(v, feed);
    } else if keys.just_pressed(F9) {
        open(v, feed);
        // Keep the exact file whose date the player confirms.
        let selected = folder().and_then(|root| {
            let mut file = File::open(slot(&root, QUICK)).map_err(|e| {
                if e.kind() == std::io::ErrorKind::NotFound {
                    "No quick save yet. Press F6 during play to make one.".into()
                } else {
                    err(e)
                }
            })?;
            let label = describe(&mut file)?;
            Ok((file, label))
        });
        match selected {
            Ok((file, label)) => {
                v.saves.quick_load = Some(file);
                v.saves.message = label;
            }
            Err(e) => v.saves.message = e,
        }
    } else if keys.just_pressed(F6) {
        v.saves.saved = None;
        match folder().and_then(|root| {
            fs::create_dir_all(&root).map_err(err)?;
            start_save(feed, v, slot(&root, QUICK), true)
        }) {
            Ok(job) => v.saves.pending = job,
            Err(e) => {
                open(v, feed);
                v.saves.message = format!("Quick save failed. {e}");
            }
        }
    } else {
        return false;
    }
    true
}

fn describe(file: &mut File) -> Outcome<String> {
    let (seed, t, _) = header(file)?;
    if t / 1440 >= 3650000 {
        return Err("Invalid save date".into());
    }
    Ok(format!("{}  ·  seed {seed}", crate::panel::calendar(t)))
}

fn load_quick(v: &mut View) {
    if let Some(file) = v.saves.quick_load.take() {
        match reopen(file) {
            Ok(()) => v.quit = true,
            Err(e) => v.saves.message = format!("Could not load. {e}"),
        }
    }
}

pub fn receipt(ctx: &egui::Context, v: &View) {
    let saving = v.saves.pending.0.is_some();
    if saving || v.saves.saved.is_some_and(|at| at.elapsed().as_secs() < 2) {
        egui::Area::new("quick save receipt".into())
            .anchor(egui::Align2::RIGHT_TOP, [-14., 14.])
            .interactable(false)
            .order(egui::Order::Tooltip)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.colored_label(crate::theme::GLASS, if saving { "Saving…" } else { "Quick saved   ·   F9 to load" });
                });
            });
    }
}

pub fn open(v: &mut View, feed: &Feed) {
    if !v.saves.enabled || feed.screened.is_some() { return; }
    let pending = v.saves.pending.wait();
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
                Ok(mut f) => Some(describe(&mut f).unwrap_or_else(|_| "Unreadable save".into())),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                Err(e) => Some(err(e)),
            };
            desk.labels.push(label);
        }
    } else { desk.message = "No home folder found".into(); }
    if feed.view.speed != 0 && feed.input.send(Cmd::Rate(0)).is_err() {
        desk.message = "Island unavailable".into();
    }
    if let Err(e) = pending {
        desk.message = format!("Quick save failed. {e}");
    }
    v.saves = desk;
}

pub fn close(v: &mut View, feed: &Feed) {
    v.saves.open = false;
    v.saves.quick_load = None;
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
    if v.saves.quick_load.is_some() {
        egui::Window::new("Quick load")
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .order(egui::Order::Foreground).collapsible(false).resizable(false).title_bar(false)
            .show(ctx, |ui| {
                ui.heading(egui::RichText::new("LOAD QUICK SAVE?").color(crate::theme::GLASS));
                ui.label(&v.saves.message);
                ui.colored_label(crate::theme::LAMP, "Unsaved changes will be lost.");
                ui.horizontal(|ui| {
                    if ui.button("Load island   (F9)").clicked() { load_quick(v); }
                    if ui.button("Cancel   (Esc)").clicked() { close(v, feed); }
                });
            });
        return;
    }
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
                    if n == QUICK { ui.weak("F6 save   ·   F9 load"); }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add_enabled(filled, egui::Button::new("Load")).clicked() {
                            v.saves.confirm = Some((n,false));
                        }
                        if n < BEFORE && ui.button("Save").clicked() {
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
                        let result = if writing {store(feed,v,n,filled)} else {folder().and_then(|root| File::open(slot(&root,n)).map_err(err).and_then(reopen))};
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

    let press = |v: &mut View, key| {
        let mut keys = ButtonInput::default();
        keys.press(key);
        assert!(controls(v, &feed, &keys));
    };
    use KeyCode::{Escape, F6, F9};
    press(&mut v, F9);
    assert!(v.saves.message.contains("No quick save"));
    press(&mut v, Escape);
    let start = std::time::Instant::now();
    press(&mut v, F6);
    let returned = start.elapsed();
    assert!(!v.saves.open && v.saves.saved.is_none() && v.saves.pending.0.is_some());
    while v.saves.saved.is_none() {
        assert!(start.elapsed().as_secs() < 30);
        assert!(!controls(&mut v, &feed, &ButtonInput::default()));
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    eprintln!("F6 returned in {returned:?}, verified in {:?}", start.elapsed());
    press(&mut v, F9);
    draw(&mut v, vec![]);
    assert!(draw(&mut v, vec![]).iter().any(|(s, _)| s.contains("seed 42")));
    press(&mut v, Escape);
    assert!(!v.saves.open && v.saves.quick_load.is_none());

    // Even a late failure in read-back must keep the previous quick save.
    let previous = fs::read(slot(&root, QUICK)).unwrap();
    let selected = v.selected;
    v.selected = usize::MAX;
    press(&mut v, F6);
    v.selected = selected;
    press(&mut v, F9);
    assert!(v.saves.open && v.saves.message.contains("Quick save failed"));
    assert!(v.saves.saved.is_none() && v.saves.quick_load.is_none());
    assert_eq!(previous, fs::read(slot(&root, QUICK)).unwrap());
    press(&mut v, Escape);

    v.yaw = 1.25;
    press(&mut v, F6);
    v.yaw = 0.;
    press(&mut v, F9);
    let pending = v.saves.quick_load.take().unwrap();
    let quick = slot(&root, QUICK);
    fs::remove_file(&quick).unwrap();
    fs::write(&quick, &first[..32]).unwrap();
    let (island, place) = read(verified(pending).unwrap()).unwrap();
    assert_eq!(island.state().clock.now, 740);
    place.install(&mut v, &feed);
    assert_eq!(v.yaw, 1.25);
    press(&mut v, Escape);

    press(&mut v, F9);
    press(&mut v, F9);
    assert!(v.saves.open && !v.quit && v.saves.message.contains("Could not load"));
    assert_eq!(first, fs::read(slot(&root, 0)).unwrap());
    assert_eq!(read(File::open(slot(&root, BEFORE)).unwrap()).unwrap().0.state().clock.now, 740);
    fs::remove_file(quick).unwrap();
    fs::remove_file(slot(&root, 0)).unwrap();
    fs::remove_file(slot(&root, BEFORE)).unwrap();
    fs::remove_dir(root).unwrap();
}
