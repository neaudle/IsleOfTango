//! Private, explicit feedback export. Ordinary play neither writes reports nor talks to a service.
use super::*;
use bevy::render::view::screenshot::ScreenshotCaptured;
use serde_json::{Value, json};
use std::{
    fs::{self, OpenOptions},
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const NOTE_BYTES: usize = 4_000;
const MARK_LIMIT: usize = 32;
const JSON_LIMIT: usize = 32 * 1024;
const PNG_LIMIT: usize = 12 * 1024 * 1024;
const CAPTURE_WAIT: Duration = Duration::from_secs(10);

struct ReportRow {
    id: String,
    note: String,
    status: String,
}

struct Shot {
    image: image::RgbImage,
    texture: Option<egui::TextureHandle>,
    context: Value,
}

#[derive(Resource, Default)]
pub(crate) struct Feedback {
    open: bool,
    inbox: bool,
    note: String,
    marks: Vec<[f32; 2]>,
    note_context: Option<Value>,
    requested: bool,
    pending: Option<(u128, Instant)>,
    shot: Option<Shot>,
    message: String,
    reports: Vec<ReportRow>,
    inbox_checked: Option<Instant>,
}

impl Feedback {
    pub(crate) fn open(&mut self) {
        // An abandoned empty draft should never label a later scene with an old time.
        if self.note.trim().is_empty() && self.shot.is_none() {
            self.note_context = None;
        }
        self.open = true;
        self.inbox = false;
    }

    // The methods below are what the Feedback window's tabs and buttons do.
    // A playtest session calls them too, so a scripted round trip exercises
    // the same draft, capture and file-writing code a viewer does.

    /// Opens the window on New note or Sent notes, or closes it.
    pub(crate) fn show(&mut self, tab: Option<bool>) {
        match tab {
            None => self.open = false,
            Some(sent) => {
                self.open();
                self.inbox = sent;
                self.inbox_checked = None;
            }
        }
    }

    /// Typing into the note box: replaces the draft text.
    pub(crate) fn write(&mut self, note: &str) {
        self.note = note.chars().take(NOTE_BYTES).collect();
    }

    /// "Capture current view". The screenshot arrives a frame or more later.
    pub(crate) fn request_capture(&mut self) -> Result<(), &'static str> {
        if !self.open || self.inbox {
            return Err("Open Feedback on New note first");
        }
        self.requested = true;
        Ok(())
    }

    /// True once a requested screenshot has arrived, failed or timed out.
    pub(crate) fn capture_settled(&self) -> bool {
        !self.requested && self.pending.is_none()
    }

    pub(crate) fn has_shot(&self) -> bool {
        self.shot.is_some()
    }

    /// Whether Submit has a recorded scene: the picture's, or the moment the
    /// open window first drew this draft.
    pub(crate) fn has_context(&self) -> bool {
        self.shot.is_some() || self.note_context.is_some()
    }

    /// A click on the captured picture, in 0..1 image coordinates.
    pub(crate) fn mark(&mut self, at: [f32; 2]) -> Result<usize, &'static str> {
        if self.shot.is_none() {
            return Err("Capture the view before marking it");
        }
        if self.marks.len() >= MARK_LIMIT || at.iter().any(|p| !(0.0..=1.0).contains(p)) {
            return Err("The mark is outside the picture or there are too many marks");
        }
        self.marks.push(at);
        Ok(self.marks.len())
    }

    pub(crate) fn message(&self) -> &str {
        &self.message
    }

    /// "Submit feedback": writes the private draft and clears the editor, or
    /// leaves everything in place and says why. `now` gives the scene context
    /// when neither a screenshot nor the opened draft recorded one.
    pub(crate) fn submit(
        &mut self,
        root: &Path,
        now: impl FnOnce() -> Value,
    ) -> Result<String, ()> {
        let context = self
            .shot
            .as_ref()
            .map(|s| s.context.clone())
            .or_else(|| self.note_context.clone())
            .unwrap_or_else(now);
        let encoded = self
            .shot
            .as_ref()
            .map(|s| {
                let mut bytes = Cursor::new(Vec::new());
                s.image
                    .write_to(&mut bytes, image::ImageFormat::Png)
                    .map(|_| bytes.into_inner())
            })
            .transpose();
        let Ok(bytes) = encoded else {
            self.message = "Couldn't encode the screenshot. Remove it or try again.".into();
            return Err(());
        };
        match publish(root, &self.note, &context, &self.marks, bytes.as_deref()) {
            Ok(id) => {
                self.note.clear();
                self.note_context = None;
                self.shot = None;
                self.marks.clear();
                self.message =
                    format!("Saved privately as report {id}. Runner approval is separate.");
                Ok(id)
            }
            Err(error) => {
                self.message = error.into();
                Err(())
            }
        }
    }

    /// The Sent notes rows as the tab shows them, newest first: report ID and
    /// Runner status. The note text stays out of the returned rows.
    pub(crate) fn sent_notes(&mut self, root: &Path) -> Vec<(String, String)> {
        self.reports = inbox(root);
        self.inbox_checked = Some(Instant::now());
        self.reports
            .iter()
            .map(|row| (row.id.clone(), row.status.clone()))
            .collect()
    }
}

/// The configured private folder, checked the way the window checks it.
pub(crate) fn root() -> Result<PathBuf, &'static str> {
    feedback_root()
}

fn view_context(feed: &Feed, view: &View, camera: &Transform, watch: &observer::Watch) -> Value {
    let mut camera_state = json!({
        "aim": view.aim.to_array(), "focus": view.focus.to_array(),
        "span": view.span, "zoom": view.zoom, "yaw": view.yaw, "tilt": view.tilt,
        "translation": camera.translation.to_array(), "rotation": camera.rotation.to_array(),
        "follow": view.follow,
    });
    if let Some(ferry) = view.ferry {
        camera_state["ferry"] = json!({"service": ferry.service, "from": ferry.from, "to": ferry.to,
                                      "start": ferry.start, "end": ferry.end});
    }
    let resident = feed.view.poses.get(view.selected);
    let mut context = json!({
        "seed": feed.seed, "minute": feed.view.minute, "speed": feed.view.speed,
        "watch_layout": view.quiet_ui, "on_air": watch.on_air(feed),
        "camera": camera_state, "resident": view.selected, "room": view.room, "event": view.event,
        "resident_room": resident.map(|r| r.room),
        "resident_activity": resident.map(|r| format!("{:?}", r.act)),
        "floor": view.floor, "roofs": view.roofs, "cutaway": view.cut, "world_light": view.atmosphere,
        "inspector": view.inspect, "chart": view.atlas, "event_log": view.history,
    });
    if let Some(rev) = option_env!("ISLE_BUILD_COMMIT").filter(|rev| rev.len() == 40 && is_hex(rev))
    {
        context["build_commit"] = json!(rev);
    }
    context
}

pub(crate) fn capture(
    mut commands: Commands,
    mut draft: ResMut<Feedback>,
    feed: Res<Feed>,
    watch: Res<observer::Watch>,
    view: Res<View>,
    camera: Single<&Transform, With<pip::MainCam>>,
) {
    if !draft.requested {
        return;
    }
    draft.requested = false;
    let token = rand::random::<u128>();
    draft.pending = Some((token, Instant::now()));
    let mut context = view_context(&feed, &view, &camera, &watch);
    commands.spawn(Screenshot::primary_window()).observe(
        move |event: On<ScreenshotCaptured>, mut draft: ResMut<Feedback>| {
            if draft.pending.is_none_or(|(current, _)| current != token) {
                return;
            }
            draft.pending = None;
            match event.image.clone().try_into_dynamic() {
                Ok(image) if image.width() <= 8192 && image.height() <= 8192 => {
                    context["viewport_px"] = json!([image.width(), image.height()]);
                    draft.shot = Some(Shot {
                        image: image.to_rgb8(),
                        texture: None,
                        context: context.clone(),
                    });
                    draft.marks.clear();
                    draft.message = "Click the image to circle a spot.".into();
                }
                _ => {
                    draft.message =
                        "Couldn't capture this window. You can still send the note.".into()
                }
            }
        },
    );
}

fn is_hex(text: &str) -> bool {
    text.bytes()
        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn valid_id(text: &str) -> bool {
    text.len() == 32 && is_hex(text)
}

fn feedback_root() -> Result<PathBuf, &'static str> {
    let configured = std::env::var_os("ISLE_FEEDBACK_DIR")
        .filter(|p| !p.is_empty())
        .ok_or(
            "No feedback folder set. Set ISLE_FEEDBACK_DIR to a private folder and restart Tango.",
        )?;
    private_root(Path::new(&configured))
}

fn private_root(path: &Path) -> Result<PathBuf, &'static str> {
    if !path.is_absolute() {
        return Err("The feedback folder must be an absolute path.");
    }
    if path.ancestors().any(|ancestor| {
        ancestor
            .symlink_metadata()
            .is_ok_and(|m| m.file_type().is_symlink())
    }) {
        return Err("Use the real feedback folder path, not a symlink.");
    }
    let root = path
        .canonicalize()
        .map_err(|_| "Create the configured private feedback folder first.")?;
    if !root.is_dir()
        || root
            .ancestors()
            .any(|dir| dir.join(".git").symlink_metadata().is_ok())
    {
        return Err("The feedback folder must be a directory outside any Git checkout.");
    }
    Ok(root)
}

fn checked_subdir(root: &Path, name: &str, create: bool) -> std::io::Result<PathBuf> {
    let dir = root.join(name);
    if create {
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        match builder.create(&dir) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    if let Ok(metadata) = dir.symlink_metadata()
        && (!metadata.is_dir() || metadata.file_type().is_symlink())
    {
        return Err(std::io::Error::other("unsafe feedback subfolder"));
    }
    Ok(dir)
}

fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let temp = path.with_extension(format!("tmp-{:032x}", rand::random::<u128>()));
    let mut options = OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&temp)?;
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

fn publish(
    root: &Path,
    note: &str,
    context: &Value,
    marks: &[[f32; 2]],
    png: Option<&[u8]>,
) -> Result<String, &'static str> {
    let note = note.trim();
    if note.is_empty() || note.len() > NOTE_BYTES {
        return Err("Write a note of 1 to 4,000 bytes first.");
    }
    if marks.len() > MARK_LIMIT
        || marks.iter().flatten().any(|p| !(0.0..=1.0).contains(p))
        || (png.is_none() && !marks.is_empty())
        || !context.is_object()
    {
        return Err("The note has invalid screenshot marks.");
    }
    if png.is_some_and(|bytes| bytes.is_empty() || bytes.len() > PNG_LIMIT) {
        return Err("The screenshot is too large. Remove it or capture a smaller window.");
    }
    let path = checked_subdir(root, "reports", true)
        .map_err(|_| "Can't write to the private feedback folder.")?;
    let id = format!("{:032x}", rand::random::<u128>());
    let report = path.join(format!("{id}.json"));
    let screenshot = path.join(format!("{id}.png"));
    let points: Vec<_> = marks.iter().map(|[x, y]| json!({"x": x, "y": y})).collect();
    let mut record = json!({"version":1, "id":id, "note":note, "context":context, "marks":points});
    if png.is_some() {
        record["screenshot"] = json!(true);
    }
    let payload = serde_json::to_vec(&record).map_err(|_| "Can't encode this feedback.")?;
    if report.exists() || screenshot.exists() {
        return Err("Report ID already exists. Try submitting again.");
    }
    if let Some(bytes) = png {
        write_atomic(&screenshot, bytes)
            .map_err(|_| "Can't write this screenshot to the feedback folder.")?;
    }
    // This is the commit marker. Consumers never process a half-written JSON or a PNG alone.
    if write_atomic(&report, &payload).is_err() {
        if png.is_some() {
            let _ = fs::remove_file(screenshot);
        }
        return Err("Can't save this feedback. The note is still in the editor.");
    }
    Ok(id)
}

fn read_record(path: &Path, id: &str) -> Option<Value> {
    let metadata = path.symlink_metadata().ok()?;
    if !metadata.is_file() || metadata.len() as usize > JSON_LIMIT {
        return None;
    }
    let mut text = String::new();
    fs::File::open(path)
        .ok()?
        .take(JSON_LIMIT as u64 + 1)
        .read_to_string(&mut text)
        .ok()?;
    if text.len() > JSON_LIMIT {
        return None;
    }
    let record: Value = serde_json::from_str(&text).ok()?;
    (record["id"].as_str() == Some(id) && record["version"].as_u64() == Some(1)).then_some(record)
}

fn inbox(root: &Path) -> Vec<ReportRow> {
    let Ok(reports) = checked_subdir(root, "reports", false) else {
        return Vec::new();
    };
    let results = checked_subdir(root, "results", false).ok();
    let Ok(entries) = fs::read_dir(reports) else {
        return Vec::new();
    };
    let mut paths: Vec<_> = entries
        .take(4096)
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let name = entry.file_name();
            let id = name.to_str()?.strip_suffix(".json")?;
            valid_id(id).then(|| {
                (
                    entry.metadata().ok().and_then(|m| m.modified().ok()),
                    id.to_owned(),
                    entry.path(),
                )
            })
        })
        .collect();
    paths.sort_unstable_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    paths
        .into_iter()
        .take(50)
        .filter_map(|(_, id, file)| {
            let report = read_record(&file, &id)?;
            let note = report["note"].as_str()?.chars().take(NOTE_BYTES).collect();
            let result = results
                .as_ref()
                .and_then(|dir| read_record(&dir.join(format!("{id}.json")), &id));
            let mut status = "Waiting for Runner".to_string();
            if let Some(result) = result {
                let bounded = |key: &str| {
                    result[key]
                        .as_str()
                        .map(|s| {
                            s.chars()
                                .filter(|c| !c.is_control())
                                .take(100)
                                .collect::<String>()
                        })
                        .filter(|s| !s.is_empty())
                };
                if let Some(label) = bounded("status") {
                    status = label;
                }
                if let Some(label) = bounded("validation") {
                    status.push_str(&format!(" · validation: {label}"));
                }
                if let Some(commit) = bounded("commit").filter(|rev| rev.len() == 40 && is_hex(rev))
                {
                    status.push_str(&format!(" · {}", &commit[..12]));
                }
                if let Some(job) = bounded("job_id") {
                    status.push_str(&format!(" · {job}"));
                }
            }
            Some(ReportRow { id, note, status })
        })
        .collect()
}

fn draw_shot(ui: &mut egui::Ui, shot: &mut Shot, marks: &mut Vec<[f32; 2]>) {
    let w = shot.image.width() as usize;
    let h = shot.image.height() as usize;
    let texture = shot.texture.get_or_insert_with(|| {
        let img = egui::ColorImage::from_rgb([w, h], shot.image.as_raw());
        ui.ctx()
            .load_texture("feedback-screenshot", img, egui::TextureOptions::LINEAR)
    });
    let max = (ui.available_width() / w as f32)
        .min(360. / h as f32)
        .min(1.);
    let response = ui.add(
        egui::Image::new((texture.id(), egui::vec2(w as f32 * max, h as f32 * max)))
            .sense(egui::Sense::click()),
    );
    let rect = response.rect;
    if response.clicked()
        && marks.len() < MARK_LIMIT
        && let Some(at) = response.interact_pointer_pos()
    {
        marks.push([
            ((at.x - rect.left()) / rect.width()).clamp(0., 1.),
            ((at.y - rect.top()) / rect.height()).clamp(0., 1.),
        ]);
    }
    for (i, [x, y]) in marks.iter().enumerate() {
        let point = egui::pos2(
            rect.left() + x * rect.width(),
            rect.top() + y * rect.height(),
        );
        let color = egui::Color32::from_rgb(255, 193, 78);
        ui.painter()
            .circle_stroke(point, 12., egui::Stroke::new(4_f32, egui::Color32::BLACK));
        ui.painter()
            .circle_stroke(point, 12., egui::Stroke::new(2_f32, color));
        ui.painter().text(
            point + egui::vec2(14., 0.),
            egui::Align2::LEFT_CENTER,
            i + 1,
            egui::FontId::proportional(13.),
            color,
        );
    }
}

pub(crate) fn ui(
    mut contexts: EguiContexts,
    mut draft: ResMut<Feedback>,
    feed: Res<Feed>,
    watch: Res<observer::Watch>,
    mut view: ResMut<View>,
    camera: Single<&Transform, With<pip::MainCam>>,
    mut root_cache: Local<Option<Result<PathBuf, &'static str>>>,
) -> Result {
    if !draft.open {
        *root_cache = None;
        return Ok(());
    }
    if draft.requested {
        // Keep the report editor out of the captured window.
        return Ok(());
    }
    if let Some((_, at)) = draft.pending {
        if at.elapsed() < CAPTURE_WAIT {
            return Ok(());
        }
        draft.pending = None;
        draft.message = "The screenshot did not arrive. Try again or send the note alone.".into();
    }
    if draft.note_context.is_none() {
        draft.note_context = Some(view_context(&feed, &view, &camera, &watch));
    }
    let root = root_cache.get_or_insert_with(feedback_root).clone();
    let ctx = contexts.ctx_mut()?;
    if draft.inbox
        && let Ok(dir) = &root
    {
        let interval = Duration::from_secs(2);
        if draft
            .inbox_checked
            .is_none_or(|at| at.elapsed() >= interval)
        {
            draft.reports = inbox(dir);
            draft.inbox_checked = Some(Instant::now());
        }
        ctx.request_repaint_after(interval);
    }
    let mut open = draft.open;
    egui::Window::new("Feedback")
        .open(&mut open)
        .default_width(640.)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.selectable_label(!draft.inbox, "New note").clicked() {
                    draft.inbox = false;
                }
                if ui.selectable_label(draft.inbox, "Sent notes").clicked() {
                    draft.inbox = true;
                    if let Ok(root) = &root {
                        draft.reports = inbox(root);
                    }
                }
            });
            ui.separator();
            if let Err(error) = &root {
                ui.label(*error);
            }
            if draft.inbox {
                if ui.button("Refresh").clicked()
                    && let Ok(root) = &root
                {
                    draft.reports = inbox(root);
                }
                if draft.reports.is_empty() {
                    ui.weak("No sent notes yet.");
                }
                egui::ScrollArea::vertical()
                    .max_height(500.)
                    .show(ui, |ui| {
                        for row in &draft.reports {
                            ui.strong(&row.status);
                            ui.weak(format!("Report {}", row.id));
                            ui.label(&row.note);
                            ui.separator();
                        }
                    });
                return;
            }
            ui.weak("Describe what you saw. Only Submit saves a private draft for Runner review.");
            if let Some(c) = draft
                .shot
                .as_ref()
                .map(|s| &s.context)
                .or(draft.note_context.as_ref())
            {
                ui.weak(format!("Seed {} · minute {}", c["seed"], c["minute"]));
                if let Some(headline) = c["on_air"]["headline"].as_str() {
                    ui.label(headline);
                }
            }
            ui.add(
                egui::TextEdit::multiline(&mut draft.note)
                    .hint_text("What should change?")
                    .desired_rows(4)
                    .desired_width(f32::INFINITY)
                    .char_limit(NOTE_BYTES),
            );
            ui.horizontal(|ui| {
                if ui.button("Capture current view").clicked() {
                    draft.requested = true;
                }
                if draft.shot.is_some() && ui.button("Undo mark").clicked() {
                    draft.marks.pop();
                }
                if draft.shot.is_some() && ui.button("Remove screenshot").clicked() {
                    draft.shot = None;
                    draft.marks.clear();
                }
            });
            let Feedback { shot, marks, .. } = &mut *draft;
            if let Some(shot) = shot {
                draw_shot(ui, shot, marks);
            }
            let enabled = root.is_ok()
                && !draft.note.trim().is_empty()
                && draft.note.trim().len() <= NOTE_BYTES;
            if ui
                .add_enabled(enabled, egui::Button::new("Submit feedback"))
                .clicked()
                && let Ok(root) = &root
            {
                let _ = draft.submit(root, || view_context(&feed, &view, &camera, &watch));
            }
            ui.label(&draft.message);
        });
    draft.open = open;
    view.pointer |= ctx.is_pointer_over_area();
    view.keyboard |= ctx.wants_keyboard_input();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Directory(PathBuf);
    impl Directory {
        fn new() -> Self {
            let p = std::env::temp_dir()
                .join(format!("tango-feedback-{:032x}", rand::random::<u128>()));
            fs::create_dir(&p).unwrap();
            Self(p.canonicalize().unwrap())
        }
    }
    impl Drop for Directory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn story_tour_keeps_the_shown_subject_in_private_feedback() {
        let d = Directory::new();
        let feed = Feed::at(42, 5060);
        let mut v = View {
            follow: true,
            inspect: true,
            ..Default::default()
        };
        let mut watch = observer::Watch::new(false);
        watch.play_stories(&mut v, &feed);
        assert!(v.quiet_ui && watch.auto && !v.follow && !v.inspect);
        watch.direct(1., 1., &feed, &mut v);
        let shown = watch.on_air(&feed).expect("a real subject around noon");
        assert!(v.story_room.is_some());
        let context = view_context(&feed, &v, &Transform::default(), &watch);
        assert_eq!(context["on_air"], shown);
        let id = publish(&d.0, "Check the action at normal zoom", &context, &[], None).unwrap();
        watch.direct(30., 1., &feed, &mut v);
        assert_eq!(
            watch.on_air(&feed).unwrap(),
            shown,
            "a paused frame stays put"
        );
        // The tour moves on to other live subjects; the next one that is a
        // resident on foot is framed close, not at block scale. Boat and place
        // stories in between are framed by their own deck or site.
        let mut seen = vec![];
        let next = (0..8)
            .find_map(|k| {
                watch.next_story();
                watch.direct(31. + k as f64, 1., &feed, &mut v);
                let next = watch.on_air(&feed).expect("another live subject");
                assert_ne!(shown["target"], next["target"]);
                let on_foot = next["target"]
                    .as_str()
                    .and_then(|t| t.strip_prefix("resident:"))
                    .and_then(|i| i.parse::<usize>().ok())
                    .is_some_and(|i| {
                        feed.view.poses[i].voyage.is_none() && feed.fleet.passenger(i).is_none()
                    });
                seen.push(next["target"].clone());
                on_foot.then_some(next)
            })
            .unwrap_or_else(|| panic!("no resident story on foot among {seen:?}"));
        assert!(
            v.zoom < 30.,
            "frame the person, not the block: {next} at {}",
            v.zoom
        );
        assert!(watch.stay(&mut v, &feed));
        assert!(!watch.auto);
        if v.follow {
            assert_eq!(next["target"], format!("resident:{}", v.selected));
        } else {
            assert_eq!(next["target"], format!("place:{}", v.room.unwrap()));
        }
        let saved = read_record(&d.0.join("reports").join(format!("{id}.json")), &id).unwrap();
        assert_eq!(saved["context"]["on_air"], shown);
        assert!(crate::navigation::back(&mut v, &feed, &mut watch));
        assert!(crate::navigation::back(&mut v, &feed, &mut watch));
        assert!(v.follow && v.inspect && !v.quiet_ui);
    }

    #[test]
    fn empty_feedback_draft_reopens_at_the_new_moment() {
        let mut draft = Feedback::default();
        draft.note_context = Some(json!({"minute": 1}));
        draft.open();
        assert!(draft.note_context.is_none());
        draft.note_context = Some(json!({"minute": 5}));
        draft.note = "Keep this moment".into();
        draft.open();
        assert_eq!(draft.note_context.unwrap()["minute"], 5);
    }

    #[test]
    fn export_and_receive_status_for_only_the_same_id() {
        let d = Directory::new();
        let context = json!({"seed": 42, "minute": 119});
        let id = publish(
            &d.0,
            "a private note",
            &context,
            &[[0.25, 0.8]],
            Some(b"fixture"),
        )
        .unwrap();
        assert!(valid_id(&id));
        let reports = d.0.join("reports");
        let record = read_record(&reports.join(format!("{id}.json")), &id).unwrap();
        assert_eq!(record["context"], context);
        assert_eq!(record["screenshot"], true);
        assert_eq!(record["marks"][0]["x"], 0.25);
        assert_eq!(
            fs::read(reports.join(format!("{id}.png"))).unwrap(),
            b"fixture"
        );
        assert_eq!(fs::read_dir(reports).unwrap().count(), 2);
        assert_eq!(inbox(&d.0)[0].status, "Waiting for Runner");
        assert_eq!(inbox(&d.0)[0].id, id);

        let results = checked_subdir(&d.0, "results", true).unwrap();
        let result = results.join(format!("{id}.json"));
        fs::write(
            &result,
            json!({"version":1,"id":"different","status":"landed"}).to_string(),
        )
        .unwrap();
        assert_eq!(inbox(&d.0)[0].status, "Waiting for Runner");
        fs::write(
            &result,
            json!({"version":1,"id":id,"status":"landed","validation":"passed"}).to_string(),
        )
        .unwrap();
        let messages = inbox(&d.0);
        assert_eq!(messages[0].status, "landed · validation: passed");
        assert_eq!(messages[0].note, "a private note");
    }

    #[test]
    fn window_actions_submit_one_marked_picture_and_show_the_runner_job() {
        let d = Directory::new();
        let mut draft = Feedback::default();
        draft.show(Some(false));
        draft.write("The jetty label hides the boat");
        assert!(draft.mark([0.5, 0.5]).is_err(), "nothing to mark yet");
        draft.note_context = Some(json!({"seed": 42, "minute": 5060}));
        draft.shot = Some(Shot {
            image: image::RgbImage::new(4, 3),
            texture: None,
            context: json!({"seed": 42, "minute": 5061, "viewport_px": [4, 3]}),
        });
        assert!(draft.mark([1.2, 0.5]).is_err());
        assert_eq!(draft.mark([0.25, 0.75]), Ok(1));
        let id = draft.submit(&d.0, || json!({})).unwrap();
        assert!(draft.message().contains(&id));
        assert!(!draft.has_shot() && draft.note.is_empty() && draft.marks.is_empty());
        let reports = d.0.join("reports");
        let record = read_record(&reports.join(format!("{id}.json")), &id).unwrap();
        assert_eq!(
            record["context"]["minute"], 5061,
            "the picture's moment wins"
        );
        assert_eq!(record["marks"], json!([{"x": 0.25, "y": 0.75}]));
        assert!(reports.join(format!("{id}.png")).is_file());
        assert!(
            draft.submit(&d.0, || json!({})).is_err(),
            "an empty editor sends nothing"
        );

        draft.show(Some(true));
        assert_eq!(
            draft.sent_notes(&d.0),
            vec![(id.clone(), String::from("Waiting for Runner"))]
        );
        let job = format!("player-feedback-{id}");
        let results = checked_subdir(&d.0, "results", true).unwrap();
        fs::write(
            results.join(format!("{id}.json")),
            json!({"version": 1, "id": id, "job_id": job, "status": "proposed"}).to_string(),
        )
        .unwrap();
        assert_eq!(draft.sent_notes(&d.0)[0].1, format!("proposed · {job}"));
    }

    #[test]
    fn note_and_mark_limits_leave_no_files_and_notes_need_no_picture() {
        let d = Directory::new();
        let c = json!({"seed": 1});
        assert!(publish(&d.0, "", &c, &[], None).is_err());
        assert!(publish(&d.0, &"あ".repeat(1500), &c, &[], None).is_err());
        assert!(publish(&d.0, "note", &c, &[[f32::NAN, 0.2]], Some(b"x")).is_err());
        assert!(publish(&d.0, "note", &c, &[[0.2, 0.1]], None).is_err());
        assert!(!d.0.join("reports").exists());
        let id = publish(&d.0, "note", &c, &[], None).unwrap();
        let record = read_record(&d.0.join("reports").join(format!("{id}.json")), &id).unwrap();
        assert!(record.get("screenshot").is_none());
        assert_eq!(record["marks"], json!([]));
    }

    #[test]
    fn root_cannot_be_a_checkout_and_symlinked_subfolders_are_refused() {
        let d = Directory::new();
        assert!(private_root(&d.0).is_ok());
        fs::create_dir(d.0.join(".git")).unwrap();
        assert!(private_root(&d.0).is_err());
        assert!(private_root(Path::new("relative")).is_err());
        #[cfg(unix)]
        {
            let other = Directory::new();
            std::os::unix::fs::symlink(&other.0, d.0.join("reports")).unwrap();
            assert!(checked_subdir(&d.0, "reports", true).is_err());
        }
    }
}
