// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The menu's glass: amber letters on a dark screen with the island behind
//! it, every dot of it a whole number of pixels.

use super::{Menu, Page, Panel};
use crate::shelf::Next;
use crate::{Play, Stage, overlay::{AMBER, DARK, DIM, Lens, MENU, PAPER, Sheet}};
use bevy::prelude::*;

/// Dots: in from the rim, down to the first row, and from row to row.
const IN: usize = 12;
const HEAD: usize = 46;
const ROW: usize = 14;
const FOOT: usize = 18;
/// As many rows as there is room for at once.
const SHOWN: usize = 9;
/// The same for the controls, which are closer together.
const LINE: usize = 11;
const LINES: usize = 15;
const WIDE: usize = 244;
/// How many letters go across those.
pub(super) const LETTERS: usize = (WIDE - IN * 2) / 6;
/// The window is at least this many dots across and down.
const ROOM: Vec2 = Vec2::new(256.0, 240.0);
/// From the corner of the window, in dots.
const OFF: f32 = 12.0;

impl Menu {
    /// How tall a row is on this page, and how many there is room for.
    pub(super) fn grid(&self) -> (usize, usize) {
        match self.page {
            Page::Controls | Page::Debug(_) => (LINE, LINES),
            Page::Front => (ROW, 10),
            _ => (ROW, SHOWN),
        }
    }

    /// The first row there is room for.
    fn first(&self, rows: usize) -> usize {
        let shown = self.grid().1;
        if matches!(self.page, Page::Debug(_)) { return self.top; }
        (self.at + 2).saturating_sub(shown).min(rows.saturating_sub(shown))
    }

    fn shows_wallet(&self) -> bool {
        self.page == Page::Front && !self.title || self.page == Page::Debug(Panel::Kolikko)
    }

    fn size(&self) -> (usize, usize) {
        let (tall, shown) = self.grid();
        let wide = match self.page {
            Page::Controls | Page::Debug(_) => WIDE,
            Page::Front => 204,
            _ => 224,
        };
        (wide, HEAD + self.rows().len().min(shown) * tall + FOOT + if self.shows_wallet() { ROW } else { 0 })
    }

    /// The row under a dot of the panel.
    pub(super) fn row_at(&self, dot: Vec2) -> Option<usize> {
        let (rows, wide) = (self.rows().len(), self.size().0 as f32);
        let (tall, shown) = self.grid();
        let k = ((dot.y - HEAD as f32) / tall as f32).floor();
        ((0.0..rows.min(shown) as f32).contains(&k) && (0.0..wide).contains(&dot.x)).then_some(self.first(rows) + k as usize)
    }

    #[cfg(test)]
    pub(super) fn middle(&self, k: usize) -> Vec2 {
        let tall = self.grid().0;
        Vec2::new(40.0, (HEAD + (k - self.first(self.rows().len())) * tall + tall / 2) as f32)
    }
}

fn draw(menu: &Menu, clock: f64, scene: UVec2, balance: Option<u64>) -> Sheet {
    let (wide, tall) = menu.size();
    let mut sheet = Sheet::new(wide, tall);
    sheet.write("ISLE OF TANGO", IN, 11, 2, AMBER);
    sheet.write(&menu.heading(clock), IN, 31, 1, DIM);
    let mut rows = menu.rows();
    if let Some(row) = rows.iter_mut().find(|r| r.does == super::Do::Scale) {
        let detail = format!("{} {}X{}", row.aside, scene.x, scene.y);
        if row.label.len() + detail.len() < (wide - IN * 2) / 6 {
            row.aside = detail;
        }
    }
    let first = menu.first(rows.len());
    let (step, shown) = menu.grid();
    // On the controls the keys are what is being looked for.
    let keys = if menu.page == Page::Controls { AMBER } else { DIM };
    for (k, row) in rows.iter().enumerate().skip(first).take(shown) {
        let y = HEAD + (k - first) * step;
        let (ink, aside) = if k == menu.at { (DARK, DARK) } else { (PAPER, keys) };
        if k == menu.at {
            sheet.fill(IN - 5..wide - IN + 5, y..y + step - 1, AMBER);
        }
        let y = y + (step - 8) / 2;
        sheet.write(&row.label, IN, y, 1, ink);
        sheet.write(&row.aside, (wide - IN + 1).saturating_sub(row.aside.chars().count() * 6), y, 1, aside);
    }
    // Rows there is no room for.
    for (more, y) in [(first > 0, HEAD - 4), (first + shown < rows.len(), HEAD + shown * step + 1)] {
        if more {
            for k in 0..3 {
                // At the end of the line, clear of what the last one says.
                let x = wide - IN - 12 + k * 5;
                sheet.fill(x..x + 2, y..y + 2, AMBER);
            }
        }
    }
    if let Some(amount) = balance {
        let y = tall - 29;
        for (row, inset) in [3, 2, 1, 0, 0, 0, 0, 0, 1, 2, 3].into_iter().enumerate() {
            sheet.fill(IN + inset..IN + 11 - inset, y + row..y + row + 1, AMBER);
        }
        sheet.write("K", IN + 3, y + 2, 1, DARK);
        sheet.write(&format!("{amount}"), IN + 16, y + 2, 1, PAPER);
    }
    let foot = match &menu.leave {
        Some(Next::Quit) => "GOODBYE",
        Some(_) => "ONE MOMENT",
        None if menu.save_failed => "SAVE FAILED - RETRYING",
        None if menu.note.is_empty() && matches!(menu.page, Page::Debug(_)) => "TEST COPY - CHANGES NOT SAVED",
        None => &menu.note,
    };
    sheet.write(foot, IN, tall - 13, 1, AMBER);
    sheet
}

#[derive(Component)]
struct Pane;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup)
        .add_systems(Update, show.in_set(Stage::Show));
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    commands.spawn((
        Pane,
        MENU,
        Mesh3d(meshes.add(Rectangle::new(1.0, 1.0))),
        MeshMaterial3d(materials.add(StandardMaterial { unlit: true, alpha_mode: AlphaMode::Blend, ..default() })),
        Transform::default(),
    ));
}

/// What the glass was last drawn for, so that it is drawn only when it changes.
type Drawn = Option<(Vec<super::Row>, usize, usize, String, String, Option<Next>, bool, UVec2, Option<u64>)>;

fn show(
    mut play: ResMut<Play>,
    lens: Single<&Camera, With<Lens>>,
    pane: Single<(&mut Transform, &MeshMaterial3d<StandardMaterial>), With<Pane>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut drawn: Local<Drawn>,
) {
    let badge = !play.menu_up();
    if (badge && play.menu.original.is_none()) || play.chart.open {
        return;
    }
    let (Some(glass), Some(logical)) = (lens.physical_target_size(), lens.logical_target_size()) else { return };
    let scene = play.menu.scale.size(glass);
    let (wide, tall) = if badge { (66, 15) } else { play.menu.size() };
    let (glass, size) = (glass.as_vec2(), Vec2::new(wide as f32, tall as f32));
    let pixels = ((glass / ROOM).min_element() * if badge { 0.6 } else { 1. }).floor().max(1.);
    // From here on in logical pixels, which is what the lens and the mouse go by.
    let dot = pixels * logical.x / glass.x;
    let corner = if badge {
        Vec2::new(logical.x - (size.x + OFF) * dot, OFF * dot)
    } else {
        Vec2::new(OFF * dot, ((logical.y - size.y * dot) * 0.5 / dot).floor().max(0.) * dot)
    };
    if play.menu.place != Some((corner, dot)) {
        play.menu.place = Some((corner, dot));
    }
    let (mut at, material) = pane.into_inner();
    let middle = corner + size * dot * 0.5;
    let put = Transform::from_xyz(middle.x - logical.x * 0.5, logical.y * 0.5 - middle.y, 0.0).with_scale((size * dot).extend(1.0));
    at.set_if_neq(put);

    if badge {
        if drawn.take().is_some() {
            let mut sheet = Sheet::new(wide, tall);
            sheet.write("TEST COPY", 6, 4, 1, AMBER);
            if let Some(material) = materials.get_mut(&material.0) {
                material.base_color_texture = Some(images.add(sheet.image()));
            }
        }
        return;
    }
    let clock = play.game.clock;
    let menu = &play.menu;
    let balance = menu.shows_wallet().then(|| play.game.wallet.balance());
    let now = (menu.rows(), menu.at, menu.top, menu.heading(clock), menu.note.clone(), menu.leave.clone(), menu.save_failed, scene, balance);
    if drawn.as_ref() == Some(&now) {
        return;
    }
    let sheet = draw(menu, clock, scene, balance);
    *drawn = Some(now);
    if let Some(material) = materials.get_mut(&material.0) {
        material.base_color_texture = Some(images.add(sheet.image()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::binds::Act;
    use crate::pad::Family;

    #[test]
    fn debug_panels_fit() {
        use super::super::debug::Panel::*;
        let mut play = Play::fresh();
        play.menu.debug(&play.game);
        let panels = [Home, Scenes, Places, Upgrades, Watch, Visit, Rover, Weather, Kolikko];
        let upgrades = (0..tango_core::island::upgrade_sites::SITES.len()).map(Upgrade);
        for panel in panels.into_iter().chain(upgrades) {
            play.menu.go(Page::Debug(panel));
            let sheet = draw(&play.menu, play.game.clock, UVec2::ZERO, None);
            assert!(sheet.tall <= ROOM.y as usize);
            for row in play.menu.rows() {
                assert!(row.label.len() + row.aside.len() < LETTERS, "{row:?}");
            }
        }
    }

    #[test]
    fn everything_fits_the_glass() {
        let mut menu = Menu::default();
        let long = "SEA GLASS 2".to_owned();
        for by_pad in [false, true] {
            for page in [Page::Front, Page::Islands, Page::Island(long.clone()), Page::Sure(long.clone()), Page::Unsaved(Next::New), Page::Controls] {
                (menu.page, menu.by_pad, menu.name) = (page, by_pad, long.clone());
                let (wide, tall) = menu.size();
                let room = (wide - IN * 2) / 6;
                assert!(menu.heading(1e7).len() <= room, "{:?}", menu.page);
                assert!(Vec2::new(wide as f32 + OFF, tall as f32).cmple(ROOM).all(), "{:?} is {wide} by {tall}", menu.page);
                for family in [Family::Letters, Family::Sony] {
                    menu.family = family;
                    assert!(menu.heading(1e7).len() <= room);
                    for row in menu.rows() {
                        assert!(row.label.len() + row.aside.len() < room, "{row:?}");
                    }
                }
            }
        }
        // The longest things the last line has to say, and the longest name for a key.
        for act in Act::ALL {
            assert!(act.what().len() + " HAS NONE NOW".len() <= LETTERS && act.what().len() + "RIGHT CLICK".len() < LETTERS);
        }
    }
}
