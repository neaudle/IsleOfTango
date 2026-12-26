//! Room-local exterior dimensions shared by the walls, roof and smoke.
use crate::cladding::Finish;
use sim_core::{Content, Id, Room};

pub const TRIM: u32 = 0xece4d2;

// House paints: marine pigments at full strength. The weather, not the
// palette, takes the edge off them (`cladding.wgsl`).
const OXIDE: u32 = 0xa5372b;
const BARN: u32 = 0x7f2a26;
const COBALT: u32 = 0x2c66a8;
const SKY: u32 = 0x4a93c4;
const NAVY: u32 = 0x27496b;
const PINE: u32 = 0x2d7a52;
const MINT: u32 = 0x7fbf9f;
const TEAL: u32 = 0x23908a;
const YOLK: u32 = 0xe0ac33;
const TANGERINE: u32 = 0xd46f2a;
const ROSE: u32 = 0xc2647a;
const CHALK: u32 = 0xe6e1d2;
/// Never painted: silvered boards, always board and batten.
const DRIFT: u32 = 0x8c867b;
// Roofing: tarred felt, painted sheet, bare and rusted galvanised sheet.
pub const TAR: u32 = 0x2b2d30;
const ROOF_RED: u32 = 0x98302a;
const ROOF_GREEN: u32 = 0x3a6a4f;
const ROOF_BLUE: u32 = 0x2d5c8c;
const ZINC: u32 = 0xa3abab;
const RUSTED: u32 = 0x6b4532;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    Home,
    Shop,
    Workshop,
    Other,
}

/// The shape a building inherited: a framed, pitched house or a sheet hut
/// with a vaulted roof.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    Gable,
    Hut,
}

/// Houses drawn to their own design; the rest take what `plot` plans.
fn bespoke(key: &str) -> bool {
    matches!(
        key,
        "kitt-cottage-middle"
            | "kitt-cottage-south"
            | "kitt-cottage-north"
            | "alder-sill-house"
            | "light-cottage"
    )
}

fn roll(key: &str) -> usize {
    key.bytes().fold(17_u32, |hash, byte| {
        hash.wrapping_mul(37).wrapping_add(u32::from(byte))
    }) as usize
}

impl Role {
    /// Many homes are wartime huts a family moved into and never left.
    pub fn form(self, room: &Room) -> Form {
        match self {
            Self::Workshop => Form::Hut,
            Self::Home if room.is_hut() => Form::Hut,
            _ => Form::Gable,
        }
    }

    /// Whether `plot` plans this home's entry, additions and yard.
    pub fn plotted(self, room: &Room) -> bool {
        self == Self::Home && room.z == 0. && !bespoke(&room.key)
    }

    pub fn of(d: &Content, room: Id) -> Self {
        use sim_preview::storefront::{Trade, trade};
        match trade(d, room) {
            Some(Trade::Workshop) => Self::Workshop,
            Some(Trade::Shop) => Self::Shop,
            None if d.is_home(room) => Self::Home,
            None => Self::Other,
        }
    }

    /// Wall paint and roofing. Islanders paint inherited wartime buildings in
    /// strong marine pigments, so each house is told from its neighbour at a
    /// glance and a town is told from the next by which pigments it favours.
    /// One building keeps one paint and one roof across all its rooms.
    pub fn finishes(self, j: usize, town: &str, building: &str) -> (u32, u32) {
        let hash = building.bytes().fold(0_u32, |hash, byte| {
            hash.wrapping_mul(31).wrapping_add(u32::from(byte))
        }) as usize;
        let (walls, roofs): (&[u32; 8], &[u32; 4]) = match town {
            // Bay: working waterfront in harbour blues and tide teal.
            "bay" => (
                &[COBALT, TEAL, CHALK, SKY, YOLK, NAVY, OXIDE, TEAL],
                &[TAR, ZINC, ROOF_BLUE, ROOF_RED],
            ),
            // Light: the white station with its red roofs.
            "light" => (
                &[CHALK, CHALK, SKY, OXIDE, CHALK, NAVY, YOLK, CHALK],
                &[ROOF_RED, ROOF_RED, TAR, ROOF_BLUE],
            ),
            // Kittiwake: yolk and tangerine cottages among rock and sea.
            "kittiwake" => (
                &[YOLK, TANGERINE, DRIFT, PINE, OXIDE, YOLK, MINT, SKY],
                &[TAR, RUSTED, ROOF_GREEN, ZINC],
            ),
            // Alder Cut: pine green and barn red beside bare boards.
            "alder-cut" => (
                &[PINE, BARN, DRIFT, YOLK, MINT, BARN, PINE, CHALK],
                &[TAR, ROOF_GREEN, RUSTED, TAR],
            ),
            // Driftbank: bare driftwood with the odd bold door-colour house.
            "driftbank" => (
                &[DRIFT, BARN, CHALK, TEAL, DRIFT, ROSE, NAVY, TANGERINE],
                &[ZINC, RUSTED, TAR, ROOF_RED],
            ),
            // Switchback: bright against the slope so it shows from the road.
            "switchback" => (
                &[SKY, TANGERINE, OXIDE, CHALK, COBALT, YOLK, ROSE, PINE],
                &[TAR, ROOF_RED, ZINC, ROOF_BLUE],
            ),
            // Mast Landing: tarred boards and chalk under the hill, one yolk door.
            "mast-landing" => (
                &[DRIFT, CHALK, NAVY, DRIFT, YOLK, PINE, CHALK, OXIDE],
                &[TAR, ZINC, RUSTED, TAR],
            ),
            // Reach: the old centre wears every pigment the island has.
            _ => (
                &[OXIDE, YOLK, COBALT, CHALK, PINE, OXIDE, SKY, TANGERINE],
                &[TAR, ROOF_RED, ZINC, ROOF_GREEN],
            ),
        };
        match self {
            Self::Shop => (CHALK, ROOF_RED),
            // Wartime sheet huts: galvanised, army olive, red lead, depot blue.
            Self::Workshop => (
                [0x8d9896, 0x6f7657, 0x9a5a3a, 0x55778a][hash % 4],
                [ZINC, RUSTED, ZINC, 0x5d6650][hash / 4 % 4],
            ),
            // Building names differ only in their last digits, so the roof
            // takes well-stirred bits or a whole street gets the same sheet.
            Self::Home => (
                walls[hash % 8],
                roofs[((hash as u32).wrapping_mul(0x9e37_79b1) >> 28) as usize % 4],
            ),
            Self::Other => (walls[(hash + j) % 8], TAR),
        }
    }

    /// How the walls are made and how far the weather has got with them
    /// (0 freshly painted .. 1 long neglected).
    pub fn cladding(self, town: &str, building: &str) -> (Finish, f32) {
        let hash = building.bytes().fold(7_u32, |hash, byte| {
            hash.wrapping_mul(131).wrapping_add(u32::from(byte))
        });
        let worn = (hash % 97) as f32 / 96.;
        match self {
            Self::Workshop => (Finish::Sheet, 0.45 + 0.55 * worn),
            Self::Other => (Finish::Batten, 0.3 + 0.6 * worn),
            Self::Shop => (Finish::Lapped, 0.1 + 0.3 * worn),
            Self::Home if self.finishes(0, town, building).0 == DRIFT => {
                (Finish::Batten, 0.5 + 0.5 * worn)
            }
            Self::Home => (Finish::Lapped, 0.08 + 0.8 * worn * worn),
        }
    }

    pub fn pitch(self, room: &Room) -> f32 {
        match self {
            Self::Home
                if matches!(
                    room.key.as_str(),
                    "kitt-cottage-middle" | "kitt-cottage-south"
                ) =>
            {
                23_f32
            }
            Self::Home if room.key == "alder-sill-house" => 42_f32,
            Self::Home if self.form(room) == Form::Hut => 31.,
            Self::Home if bespoke(&room.key) => 35.,
            // Steep where the snow has to slide, low where the wind bites.
            Self::Home => [30_f32, 35., 35., 40., 44.][roll(&room.key) / 5 % 5],
            Self::Workshop if room.key == "switch-fuel-shed" => 34.,
            Self::Workshop => 28.,
            _ => 25.,
        }
        .to_radians()
    }

    pub fn rise(self, room: &Room) -> f32 {
        // A lived-in hut's vault spans its width; every other roof its depth.
        let span = if self == Self::Home && room.is_hut() { room.width } else { room.depth };
        span as f32 * 0.5 * self.pitch(room).tan()
    }

    // Width, projection beyond the wall. Keep the three metre walk opening clear.
    pub fn porch(self, room: &Room) -> (f32, f32) {
        match self {
            Self::Home if room.key == "alder-sill-house" => (7., 2.8),
            Self::Home if room.key == "kitt-cottage-north" => (9., 2.8),
            Self::Shop => (13., 3.2),
            Self::Workshop => (7., 2.8),
            Self::Home if self.plotted(room) => crate::plot::entry_size(&room.key),
            _ => (4.2, 1.9),
        }
    }
}

/// The exterior kit only builds a canopy at a ground-floor exterior door.
pub(crate) fn door_canopy(d: &Content, j: Id) -> Option<(f32, f32)> {
    let r = &d.rooms[j];
    (r.z == 0.
        && !r.outdoor
        && r.building != "outside"
        && d.rooms[r.parent].building != r.building
        && d.door(j).is_some()
        && crate::interior::wall_height(d, j) < 4.)
        .then(|| Role::of(d, j).porch(r))
}
