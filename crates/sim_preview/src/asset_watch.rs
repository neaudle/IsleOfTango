//! Keeps the island playable when an optional model file fails.
//!
//! Every model Preview loads from a file (a `SceneRoot`, or a `Mesh3d` cut
//! from a GLB such as a resident's body part) is watched until it and
//! everything it depends on (textures, buffers) has loaded. If a file is
//! missing, unreadable, of an unsupported kind, depends on a broken file, or is
//! still loading after `STUCK_SECS`, the rest of Preview carries on and that
//! one model is drawn as a see-through pink box of its real size: a marker that
//! art is missing, never a substitute for it. The box comes from the file's own
//! bounds when its header can still be read, else from the documented size in
//! `tango_models`, else one kit unit.
//!
//! What must stay true:
//! - A file that loads is never touched: it gets no placeholder and no report.
//! - Each broken file is logged and handed to Runner once (`take_reports`,
//!   attached to the next playtest reply as `asset_faults`), with its project
//!   path, so a real repair can be requested through the usual asset route.
//! - A broken file is retried when it appears or changes on disk, and a stuck
//!   one keeps being watched; when either loads, its placeholder goes and the
//!   real model shows without a restart.
//! - Nothing here touches the simulation, saves or tests. Release checks such
//!   as `tango_models` still fail on a bad file.
use bevy::{
    asset::{
        AssetLoadError, AssetPath, LoadState, RecursiveDependencyLoadState, UntypedAssetId,
        UntypedAssetLoadFailedEvent,
        io::{AssetReaderError, file::FileAssetReader},
    },
    light::NotShadowCaster,
    prelude::*,
};
use bevy_egui::{EguiContexts, egui};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
    sync::Mutex,
    time::SystemTime,
};

/// Longest a model may stay loading before Preview stops waiting for it and
/// shows its placeholder. Ordinary loads take seconds even on a cold debug
/// build; this only catches a file or dependency that never finishes.
pub const STUCK_SECS: f64 = 120.;

/// How often broken files are looked at on disk for a retry.
const RETRY_SECS: f64 = 15.;

/// Why a model is not drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// No file at the path.
    Missing,
    /// The file is there but could not be read as a model (corrupt or truncated).
    Unreadable,
    /// No loader for the file's kind, or the file lacks the part asked for.
    Unsupported,
    /// The model itself read, but a texture or other file it needs did not.
    Dependency,
    /// Still loading after `STUCK_SECS`.
    Stuck,
}

impl Failure {
    pub fn word(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Unreadable => "unreadable",
            Self::Unsupported => "unsupported",
            Self::Dependency => "dependency failed",
            Self::Stuck => "stuck loading",
        }
    }
}

/// Where one watched model stands this frame.
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Waiting,
    Ready,
    Broken(Failure, String),
}

pub fn classify(own: &LoadState, error: &AssetLoadError) -> Failure {
    if matches!(own, LoadState::Loaded) {
        return Failure::Dependency;
    }
    match error {
        AssetLoadError::AssetReaderError(AssetReaderError::NotFound(_)) => Failure::Missing,
        AssetLoadError::MissingAssetLoader { .. }
        | AssetLoadError::MissingAssetLoaderForExtension(_)
        | AssetLoadError::MissingAssetLoaderForTypeName(_)
        | AssetLoadError::MissingAssetLoaderForTypeIdError(_)
        | AssetLoadError::RequestedHandleTypeMismatch { .. }
        | AssetLoadError::MissingLabel { .. } => Failure::Unsupported,
        _ => Failure::Unreadable,
    }
}

/// Judges one handle from the server's load states and how long Preview has
/// waited for it. `None` (no state, so not loaded from a file) counts as ready.
pub fn judge(
    own: Option<&LoadState>,
    recursive: Option<&RecursiveDependencyLoadState>,
    waited: f64,
) -> Status {
    match (own, recursive) {
        (_, None) | (None, _) => Status::Ready,
        (_, Some(RecursiveDependencyLoadState::Loaded)) => Status::Ready,
        (Some(own), Some(RecursiveDependencyLoadState::Failed(error))) => {
            Status::Broken(classify(own, error), error.to_string())
        }
        _ if waited >= STUCK_SECS => {
            Status::Broken(Failure::Stuck, format!("still loading after {waited:.0} s"))
        }
        _ => Status::Waiting,
    }
}

/// A handle still waiting on a file whose load already failed is broken.
/// Bevy reports a failed file only on the handle the load was started for; a
/// labeled handle such as `crate.glb#Scene0`, whose file is read but cut
/// short, would otherwise wait until `STUCK_SECS` and be called stuck.
pub fn settle(status: Status, failed: Option<&(Failure, String)>) -> Status {
    match (status, failed) {
        (Status::Waiting, Some((failure, detail))) => Status::Broken(*failure, detail.clone()),
        (status, _) => status,
    }
}

/// Marks a watched entity whose model has loaded.
#[derive(Component)]
struct Settled;

/// On a watched entity whose model is broken: the placeholder drawn for it,
/// if one was (a module's own primitive stand-in may already cover it).
#[derive(Component)]
pub struct GaveUp {
    stand_in: Option<Entity>,
}

/// The pink placeholder box under a broken model.
#[derive(Component)]
pub struct StandIn;

/// One broken file.
pub struct Fault {
    pub failure: Failure,
    pub detail: String,
    /// The real model has since loaded.
    pub restored: bool,
    /// The file's modification time when it was last tried; a change asks for
    /// a reload.
    stamp: Option<SystemTime>,
    /// One full asset path (label included, such as `skiff.glb#Scene0`) that a
    /// placed model still holds. Without Bevy's file watcher a failed file has
    /// no live handle under its bare path, so reloading that does nothing;
    /// reloading a held labeled path loads the whole file again and fills
    /// every handle waiting on it.
    held: Option<AssetPath<'static>>,
}

#[derive(Resource, Default)]
pub struct AssetHealth {
    /// Real seconds at which each still-loading asset was first seen.
    since: HashMap<UntypedAssetId, f64>,
    /// Broken files by asset path without its label, such as
    /// `models/tango/skiff.glb`.
    pub faults: BTreeMap<String, Fault>,
    /// Files whose last load failed, by asset path without its label, as
    /// heard from the server. Cleared when the file is loaded again.
    failed: HashMap<String, (Failure, String)>,
    next_retry: f64,
}

impl AssetHealth {
    /// The broken files not yet restored.
    pub fn open(&self) -> impl Iterator<Item = (&String, &Fault)> {
        self.faults.iter().filter(|(_, fault)| !fault.restored)
    }

    /// Records a broken file. Returns the report for Runner the first time
    /// a file breaks (or breaks again after a restore); `None` otherwise.
    pub fn record(&mut self, file: &str, failure: Failure, detail: &str) -> Option<Value> {
        let detail = scrub(detail);
        if let Some(fault) = self.faults.get_mut(file)
            && !fault.restored
        {
            // A load that was only slow can still fail properly later: keep the
            // more precise reason, without a second report.
            if fault.failure == Failure::Stuck && failure != Failure::Stuck {
                fault.failure = failure;
                fault.detail = detail;
            }
            return None;
        }
        self.faults.insert(
            file.to_owned(),
            Fault {
                failure,
                detail: detail.clone(),
                restored: false,
                stamp: modified(file),
                held: None,
            },
        );
        Some(json!({
            "model_path": format!("crates/sim_preview/assets/{file}"),
            "failure": failure.word(),
            "detail": detail,
            "shown_as": "pink placeholder box of the model's size; not finished art",
        }))
    }

    /// Notes that a file now loads. True if it had been broken.
    pub fn restore(&mut self, file: &str) -> bool {
        match self.faults.get_mut(file) {
            Some(fault) if !fault.restored => {
                fault.restored = true;
                true
            }
            _ => false,
        }
    }
}

/// Reports not yet handed to Runner. Kept outside the ECS because playtest
/// replies are written from several places.
static OUTBOX: Mutex<Vec<Value>> = Mutex::new(Vec::new());

/// Takes the broken-file reports collected since the last call, each once.
pub fn take_reports() -> Vec<Value> {
    OUTBOX
        .lock()
        .map(|mut out| std::mem::take(&mut *out))
        .unwrap_or_default()
}

/// The files drawn as placeholders right now, mirrored for playtest replies,
/// which are built outside the systems that own `AssetHealth`. Empty means no
/// pink box and no corner note.
static SHOWN: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Asset paths (such as `models/tango/skiff.glb`) currently shown as
/// placeholders.
pub fn shown_as_placeholders() -> Vec<String> {
    SHOWN.lock().map(|shown| shown.clone()).unwrap_or_default()
}

fn asset_root() -> PathBuf {
    FileAssetReader::get_base_path().join("assets")
}

fn modified(file: &str) -> Option<SystemTime> {
    std::fs::metadata(asset_root().join(file))
        .and_then(|meta| meta.modified())
        .ok()
}

/// Keeps machine paths (asset root, home folder) out of logs and reports.
fn scrub(text: &str) -> String {
    let mut text = text.replace(&asset_root().display().to_string(), "assets");
    if let Some(home) = std::env::var_os("HOME").filter(|home| home.len() > 1) {
        text = text.replace(&*home.to_string_lossy(), "~");
    }
    text.chars().filter(|c| !c.is_control()).take(400).collect()
}

/// `(mesh, primitive)` from a label such as `Mesh2/Primitive0`.
fn primitive_of(label: &str) -> Option<(usize, usize)> {
    let (mesh, primitive) = label.split_once('/')?;
    Some((
        mesh.strip_prefix("Mesh")?.parse().ok()?,
        primitive.strip_prefix("Primitive")?.parse().ok()?,
    ))
}

/// Centre and size of the placeholder, in the watched entity's own space.
pub fn footprint(file: &str, label: Option<&str>, bytes: Option<&[u8]>) -> (Vec3, Vec3) {
    let only = label.and_then(primitive_of);
    if let Some(glb) = bytes.and_then(|bytes| crate::tango_models::parse(bytes, only).ok()) {
        let (min, max) = (Vec3::from_array(glb.min), Vec3::from_array(glb.max));
        return ((min + max) / 2., (max - min).max(Vec3::splat(0.05)));
    }
    if only.is_none()
        && let Some([w, h, d]) = file
            .strip_prefix("models/tango/")
            .and_then(crate::tango_models::documented)
    {
        return (Vec3::Y * h / 2., Vec3::new(w, h, d).max(Vec3::splat(0.05)));
    }
    if only.is_some() {
        // A part of a figure whose file cannot be read: a small block at the
        // part's pivot.
        (Vec3::ZERO, Vec3::splat(0.3))
    } else {
        // Kit models are about one unit; callers scale them to metres.
        (Vec3::Y * 0.5, Vec3::ONE)
    }
}

/// The placeholder look, made on first need.
#[derive(Default)]
struct Look(Option<(Handle<Mesh>, Handle<StandardMaterial>)>);

#[allow(clippy::too_many_arguments)]
fn watch(
    mut commands: Commands,
    server: Res<AssetServer>,
    real: Res<Time<Real>>,
    mut health: ResMut<AssetHealth>,
    scenes: Query<
        (Entity, Ref<SceneRoot>, Option<&GaveUp>, Has<Settled>),
        Or<(Without<Settled>, Changed<SceneRoot>)>,
    >,
    meshes: Query<
        (Entity, Ref<Mesh3d>, Option<&GaveUp>, Has<Settled>),
        (Or<(Without<Settled>, Changed<Mesh3d>)>, Without<StandIn>),
    >,
    family: (
        Query<&ChildOf>,
        Query<&Children>,
        Query<&crate::kenney::Stand>,
    ),
    mut look: Local<Look>,
    mut mesh_assets: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let now = real.elapsed_secs_f64();
    let mut judged: HashMap<UntypedAssetId, Status> = HashMap::new();
    let mut visit = |entity: Entity,
                     id: UntypedAssetId,
                     path: Option<&AssetPath<'static>>,
                     gave_up: Option<&GaveUp>,
                     settled: bool,
                     scene: Option<AssetId<Scene>>| {
        let Some(path) = path else {
            // Built in code, not loaded from a file: nothing to watch.
            if !settled {
                commands.entity(entity).try_insert(Settled);
            }
            return;
        };
        let file = path.without_label().to_string();
        let status = judged
            .entry(id)
            .or_insert_with(|| {
                let waited = now - *health.since.entry(id).or_insert(now);
                let states = server.get_load_states(id);
                settle(
                    judge(
                        states.as_ref().map(|s| &s.0),
                        states.as_ref().map(|s| &s.2),
                        waited,
                    ),
                    health.failed.get(&file),
                )
            })
            .clone();
        match status {
            // A settled entity is only seen again when its model was swapped
            // for another; unsettle it so the new one is watched every frame.
            Status::Waiting => {
                if settled {
                    commands.entity(entity).try_remove::<Settled>();
                }
            }
            Status::Ready => {
                health.since.remove(&id);
                health.failed.remove(&file);
                if let Some(gave_up) = gave_up {
                    if let Some(stand_in) = gave_up.stand_in {
                        commands.entity(stand_in).try_despawn();
                    }
                    commands.entity(entity).try_remove::<GaveUp>();
                    if health.restore(&file) {
                        info!("Model restored: {file} loaded and replaces its placeholder.");
                    }
                }
                if !settled {
                    commands.entity(entity).try_insert(Settled);
                }
            }
            Status::Broken(failure, detail) => {
                if let Some(report) = health.record(&file, failure, &detail) {
                    warn!(
                        "Model {} ({}): {}. Drawn as a pink placeholder until a real file loads; Preview carries on.",
                        report["model_path"].as_str().unwrap_or(&file),
                        failure.word(),
                        report["detail"].as_str().unwrap_or_default()
                    );
                    if let Ok(mut out) = OUTBOX.lock() {
                        out.push(report);
                    }
                }
                if let Some(fault) = health.faults.get_mut(&file)
                    && fault.held.is_none()
                {
                    fault.held = Some(path.clone());
                }
                if gave_up.is_some() {
                    return;
                }
                // A module's own primitive stand-in (`kenney::Stand`, a
                // sibling holding the same model) already fills this place;
                // don't stack a second one on it. Other placements of the same
                // file still get theirs.
                let (parents, children, stands) = &family;
                let covered = scene.is_some_and(|scene| {
                    parents
                        .get(entity)
                        .ok()
                        .and_then(|parent| children.get(parent.parent()).ok())
                        .is_some_and(|siblings| {
                            let siblings: &[Entity] = siblings;
                            siblings.iter().any(|&sibling| {
                                stands.get(sibling).is_ok_and(|stand| stand.0.id() == scene)
                            })
                        })
                });
                let stand_in = (!covered).then(|| {
                    let (mesh, material) = look
                        .0
                        .get_or_insert_with(|| {
                            (
                                mesh_assets.add(Cuboid::new(1., 1., 1.)),
                                materials.add(StandardMaterial {
                                    base_color: Color::srgba(0.95, 0.2, 0.7, 0.45),
                                    unlit: true,
                                    alpha_mode: AlphaMode::Blend,
                                    ..default()
                                }),
                            )
                        })
                        .clone();
                    let bytes = std::fs::read(asset_root().join(path.path())).ok();
                    let (centre, size) = footprint(&file, path.label(), bytes.as_deref());
                    commands
                        .spawn((
                            StandIn,
                            Name::new(format!("placeholder: {file} {}", failure.word())),
                            Mesh3d(mesh),
                            MeshMaterial3d(material),
                            Transform::from_translation(centre).with_scale(size),
                            NotShadowCaster,
                            ChildOf(entity),
                        ))
                        .id()
                });
                commands
                    .entity(entity)
                    .try_insert(GaveUp { stand_in })
                    .try_remove::<Settled>();
            }
        }
    };
    for (entity, root, gave_up, settled) in &scenes {
        visit(
            entity,
            root.0.id().untyped(),
            root.0.path(),
            gave_up,
            settled,
            Some(root.0.id()),
        );
    }
    for (entity, mesh, gave_up, settled) in &meshes {
        visit(
            entity,
            mesh.0.id().untyped(),
            mesh.0.path(),
            gave_up,
            settled,
            None,
        );
    }
    if health.is_changed()
        && let Ok(mut shown) = SHOWN.lock()
    {
        shown.clear();
        shown.extend(health.open().map(|(file, _)| file.clone()));
    }
}

/// Notes every failed load by file, so a labeled handle waiting on that file
/// (see `settle`) is judged broken at once.
fn hear_failures(
    mut failures: MessageReader<UntypedAssetLoadFailedEvent>,
    mut health: ResMut<AssetHealth>,
) {
    for failed in failures.read() {
        let file = failed.path.without_label().to_string();
        // The handle the event names may be the file's own, already gone;
        // its state never read as loaded, so this is the file's fault.
        let failure = classify(&LoadState::NotLoaded, &failed.error);
        health
            .failed
            .insert(file, (failure, failed.error.to_string()));
    }
}

/// Asks the server to load a broken file again once it appears or changes on
/// disk. A stuck load is left running; `watch` still notices if it finishes.
fn retry(server: Res<AssetServer>, real: Res<Time<Real>>, mut health: ResMut<AssetHealth>) {
    let now = real.elapsed_secs_f64();
    if now < health.next_retry {
        return;
    }
    health.next_retry = now + RETRY_SECS;
    let AssetHealth { faults, failed, .. } = &mut *health;
    for (file, fault) in faults.iter_mut() {
        if fault.restored || fault.failure == Failure::Stuck {
            continue;
        }
        let stamp = modified(file);
        if stamp.is_some() && stamp != fault.stamp {
            fault.stamp = stamp;
            info!("Model {file} changed on disk; loading it again.");
            // The old failure no longer speaks for the file; a new one is
            // heard again if this load fails too.
            failed.remove(file);
            match &fault.held {
                Some(held) => server.reload(held.clone()),
                None => server.reload(file.clone()),
            }
        }
    }
}

/// A small corner note while any model is drawn as a placeholder, so nobody
/// mistakes the pink boxes for art. Details are in the log and Runner report.
fn notice(mut contexts: EguiContexts, health: Res<AssetHealth>) -> Result {
    let open: Vec<_> = health.open().collect();
    if open.is_empty() {
        return Ok(());
    }
    // Some capture runs draw no UI. A missing context must not turn a model
    // fault into a failed system.
    let Ok(ctx) = contexts.ctx_mut() else {
        return Ok(());
    };
    egui::Area::new(egui::Id::new("asset-faults"))
        .anchor(egui::Align2::LEFT_BOTTOM, egui::vec2(12., -12.))
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.colored_label(
                    egui::Color32::from_rgb(242, 80, 180),
                    format!(
                        "Missing art: {} model file{} shown as pink boxes",
                        open.len(),
                        if open.len() == 1 { "" } else { "s" }
                    ),
                );
                for (file, fault) in open.iter().take(3) {
                    ui.small(format!("{file} · {}", fault.failure.word()));
                }
                if open.len() > 3 {
                    ui.small(format!("and {} more in the log", open.len() - 3));
                }
            });
        });
    Ok(())
}

pub struct AssetWatchPlugin;

impl Plugin for AssetWatchPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AssetHealth>()
            .add_systems(Last, (hear_failures, watch, retry).chain())
            .add_systems(bevy_egui::EguiPrimaryContextPass, notice);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn failed(error: AssetLoadError) -> RecursiveDependencyLoadState {
        RecursiveDependencyLoadState::Failed(Arc::new(error))
    }

    #[test]
    fn asset_watch_judges_missing_corrupt_dependency_and_stuck_models() {
        let missing = AssetLoadError::AssetReaderError(AssetReaderError::NotFound(
            "models/tango/gone.glb".into(),
        ));
        let own_failed = LoadState::Failed(Arc::new(AssetLoadError::AssetMetaReadError));
        assert!(matches!(
            judge(Some(&own_failed), Some(&failed(missing)), 0.),
            Status::Broken(Failure::Missing, _)
        ));
        assert!(matches!(
            judge(
                Some(&own_failed),
                Some(&failed(AssetLoadError::AssetMetaReadError)),
                0.
            ),
            Status::Broken(Failure::Unreadable, _)
        ));
        // The model read, but a texture it needs did not.
        assert!(matches!(
            judge(
                Some(&LoadState::Loaded),
                Some(&failed(AssetLoadError::AssetMetaReadError)),
                0.
            ),
            Status::Broken(Failure::Dependency, _)
        ));
        let loading = RecursiveDependencyLoadState::Loading;
        assert_eq!(
            judge(Some(&LoadState::Loaded), Some(&loading), STUCK_SECS - 1.),
            Status::Waiting
        );
        assert!(matches!(
            judge(Some(&LoadState::Loaded), Some(&loading), STUCK_SECS),
            Status::Broken(Failure::Stuck, _)
        ));
        // A valid model is left exactly as it is.
        assert_eq!(
            judge(
                Some(&LoadState::Loaded),
                Some(&RecursiveDependencyLoadState::Loaded),
                STUCK_SECS * 9.
            ),
            Status::Ready
        );
        // Built in code: nothing to watch.
        assert_eq!(judge(None, None, STUCK_SECS * 9.), Status::Ready);
    }

    #[test]
    fn asset_watch_labeled_handle_of_a_failed_file_is_broken_at_once() {
        // A cut-short `crate.glb`: the failure lands on the file, while the
        // placed `crate.glb#Scene0` still reads as loading.
        let cut = (Failure::Unreadable, "invalid glTF".to_owned());
        let waiting = judge(
            Some(&LoadState::Loading),
            Some(&RecursiveDependencyLoadState::Loading),
            0.,
        );
        assert_eq!(waiting, Status::Waiting);
        assert_eq!(
            settle(waiting.clone(), Some(&cut)),
            Status::Broken(Failure::Unreadable, "invalid glTF".to_owned())
        );
        // No failure heard: keep waiting. A loaded or already broken handle
        // speaks for itself.
        assert_eq!(settle(waiting, None), Status::Waiting);
        assert_eq!(settle(Status::Ready, Some(&cut)), Status::Ready);
        let missing = Status::Broken(Failure::Missing, "gone".to_owned());
        assert_eq!(settle(missing.clone(), Some(&cut)), missing);
        // A cut-short file is unreadable, not missing.
        assert_eq!(
            classify(&LoadState::NotLoaded, &AssetLoadError::AssetMetaReadError),
            Failure::Unreadable
        );
    }

    #[test]
    fn asset_watch_reports_each_broken_file_once_until_it_is_restored() {
        let mut health = AssetHealth::default();
        let file = "models/tango/nowhere/fixture.glb";
        let first = health.record(file, Failure::Stuck, "still loading after 120 s");
        let first = first.expect("the first failure is reported");
        assert_eq!(
            first["model_path"],
            "crates/sim_preview/assets/models/tango/nowhere/fixture.glb"
        );
        assert_eq!(first["failure"], "stuck loading");
        // A later, more precise reason replaces the stuck one without a
        // second report.
        assert!(health.record(file, Failure::Missing, "gone").is_none());
        assert_eq!(health.faults[file].failure, Failure::Missing);
        assert_eq!(health.open().count(), 1);
        assert!(health.restore(file));
        assert!(!health.restore(file));
        assert_eq!(health.open().count(), 0);
        // Breaking again after a restore is news again.
        assert!(health.record(file, Failure::Unreadable, "bad").is_some());
    }

    #[test]
    fn asset_watch_placeholder_keeps_the_model_footprint() {
        // A readable header gives the file's own bounds.
        let skiff = std::fs::read(format!(
            "{}/assets/models/tango/skiff.glb",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        let (centre, size) = footprint(
            "models/tango/skiff.glb",
            Some("Scene0"),
            Some(skiff.as_slice()),
        );
        assert!((size.z - 5.2).abs() < 0.3 && (size.x - 2.7).abs() < 0.3);
        assert!(centre.y > 0.);
        // A corrupt or missing file falls back to the documented size.
        let (centre, size) =
            footprint("models/tango/skiff.glb", Some("Scene0"), Some(&skiff[..40]));
        assert_eq!(size, Vec3::new(2.7, 0.95, 5.2));
        assert_eq!(centre, Vec3::Y * 0.475);
        let (_, size) = footprint("models/tango/skiff.glb", Some("Scene0"), None);
        assert_eq!(size, Vec3::new(2.7, 0.95, 5.2));
        // An undocumented kit model is one unit, scaled by its placement.
        assert_eq!(
            footprint("models/kenney/nature/rock_largeA.glb", None, None),
            (Vec3::Y * 0.5, Vec3::ONE)
        );
        // A figure part reads just that part's bounds.
        assert_eq!(primitive_of("Mesh2/Primitive1"), Some((2, 1)));
        assert_eq!(primitive_of("Scene0"), None);
    }
}
