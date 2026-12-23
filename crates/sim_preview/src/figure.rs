#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FigureKind {
    Human,
    Otter,
    Wolf,
    Fox,
    Seal,
    Bear,
    Lynx,
    Dragon,
    Machine,
    Beast,
}

pub(crate) fn figure_kind(body_key: &str) -> FigureKind {
    match body_key {
        "human" => FigureKind::Human,
        "engineered-otter" => FigureKind::Otter,
        "engineered-wolf" => FigureKind::Wolf,
        "engineered-fox" => FigureKind::Fox,
        "engineered-seal" => FigureKind::Seal,
        "engineered-bear" => FigureKind::Bear,
        "engineered-lynx" => FigureKind::Lynx,
        "engineered-dragon" => FigureKind::Dragon,
        "icon" => FigureKind::Machine,
        _ => FigureKind::Beast,
    }
}

pub(crate) fn resident_kind(data: &sim_core::Content, person: &sim_core::Person) -> FigureKind {
    if person.machine.is_some() {
        FigureKind::Machine
    } else {
        figure_kind(&data.bodies[person.body].key)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Shape {
    Oval,
    Dome,
    Point,
    Block,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Slot {
    /// The resident's identity colour: the one dyed garment (coat, smock
    /// or scarf).
    Coat,
    /// Plain undyed cloth: trousers and anything else worn but not dyed.
    Cloth,
    /// The natural body tone chosen for this resident (`body_tone`).
    Body,
    /// The lighter natural patch (muzzle, cheeks, tail tip).
    Pale,
    Ink,
}

/// Undyed, weathered homespun for trousers. Never an identity colour.
pub(crate) const CLOTH: u32 = 0x4a443d;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Feature {
    Torso,
    Head,
    Eye,
    Nose,
    Ear,
    Muzzle,
    Tail,
    Paw,
    /// The seal's identity-coloured scarf over the upper chest.
    Scarf,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Part {
    pub feature: Feature,
    pub mesh: Shape,
    pub slot: Slot,
    pub at: [f32; 3],
    pub size: [f32; 3],
    pub rotation: [f32; 3],
    pub amp: [f32; 2],
}

pub(crate) struct Model {
    /// Natural body tones for this kind, from docs/visual/CHARACTERS.md.
    /// Each resident wears one of them (`body_tone`).
    pub tones: &'static [u32],
    pub pale: u32,
    pub shoulder: f32,
    /// What the arms and legs are dressed in.
    pub sleeve: Slot,
    pub legs: Slot,
    pub parts: Vec<Part>,
}

impl Model {
    /// One natural body tone per founder, shared by descendants along that line. The ID is
    /// mixed first so body tone and coat colour (`id % COATS.len()`) do not
    /// move in step.
    pub(crate) fn body_tone(&self, id: usize) -> u32 {
        if self.tones.is_empty() {
            return self.pale;
        }
        let mixed = (id as u64 ^ 0x9e37).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 33;
        self.tones[mixed as usize % self.tones.len()]
    }
}

/// Body tones and the pale patch for each kind, as listed in
/// docs/visual/CHARACTERS.md. Humans take one of the three skin bases;
/// each beast takes its main or second tone, with the lightest listed tone
/// kept for muzzle and cheeks. Unknown bodies borrow the otter's browns.
pub(crate) fn palette(kind: FigureKind) -> (&'static [u32], u32) {
    use FigureKind::*;
    match kind {
        Human => (&[0x704538, 0xae7351, 0xe2b18b], 0xe2b18b),
        Otter | Beast => (&[0x604332, 0x896347], 0xd3b993),
        Wolf => (&[0x535556, 0x89877f], 0xcdc5b5),
        Fox => (&[0xb65d32], 0xe9d7b7),
        Seal => (&[0x464d50, 0x80898a], 0xbbc1bd),
        Bear => (&[0x493329, 0x75503a], 0xaf8863),
        Lynx => (&[0xab8059], 0xd6be99),
        Dragon => (&[0x426d66, 0x80616e], 0xe1cbaa),
        Machine => (&[], 0),
    }
}

// Dimensions and centres in millimetres, facing +Z. Paw coordinates
// are relative to the swinging shoulder. Angles are XYZ radians.
pub(crate) fn model(kind: FigureKind) -> Model {
    use Feature::*;
    use FigureKind::*;
    use Shape::*;
    use Slot::*;

    // Head width, height, depth, shoulder width, paw dimensions.
    let ([w, h, d, chest], paw) = match kind {
        Human => ([200, 260, 220, 440], [84, 180, 60]),
        Otter => ([320, 280, 300, 400], [115, 150, 55]),
        Wolf => ([290, 280, 300, 480], [115, 170, 105]),
        Fox => ([320, 280, 270, 360], [78, 140, 72]),
        Seal => ([310, 280, 300, 530], [148, 230, 50]),
        Bear => ([390, 340, 360, 640], [178, 210, 145]),
        Lynx => ([340, 280, 290, 430], [145, 180, 105]),
        Dragon => ([315, 280, 295, 420], [115, 175, 90]),
        Beast => ([300, 280, 280, 440], [110, 160, 90]),
        Machine => {
            return Model {
                tones: &[],
                pale: 0,
                shoulder: 0.,
                sleeve: Coat,
                legs: Coat,
                parts: vec![],
            };
        }
    };
    let (tones, pale) = palette(kind);
    // The seal's identity colour is a scarf; its body is otherwise bare.
    let garment = if kind == Seal { Body } else { Coat };
    let mut parts = Vec::new();
    let mut add = |feature, mesh, slot, at: [i32; 3], size: [i32; 3], rotation| {
        let metres = |v: i32| v as f32 / 1000.;
        parts.push(Part {
            feature,
            mesh,
            slot,
            at: at.map(metres),
            size: size.map(metres),
            rotation,
            amp: match feature {
                Torso | Paw | Scarf => [0., 0.],
                Tail => [metres(-at[2] - 120) * 0.08, 0.006],
                _ => [0., 0.008],
            },
        });
    };
    let flat = [0.; 3];
    let y = 1700 - h / 2;
    let z = d / 2;
    let waist = match kind {
        Seal => 560,
        Wolf => 340,
        Bear => 610,
        _ => chest - 30,
    };
    add(
        Torso,
        Oval,
        garment,
        [0, 870, 0],
        [waist, 730, waist * 3 / 4],
        flat,
    );
    add(
        Torso,
        Oval,
        garment,
        [0, 1200, 0],
        [chest, if kind == Seal { 620 } else { 490 }, chest * 3 / 4],
        flat,
    );
    if kind == Seal {
        // A broad band of cloth wrapped over the upper chest, just wider
        // than the torso at that height so it reads as one flat piece.
        add(
            Scarf,
            Oval,
            Coat,
            [0, 1360, 10],
            [chest * 9 / 10, 200, chest * 3 / 4],
            flat,
        );
    }
    add(
        Torso,
        Oval,
        Body,
        [0, 1400, 0],
        [w * 2 / 3, 230, d * 2 / 3],
        flat,
    );
    add(Head, Dome, Body, [0, y, 0], [w, h, d], flat);
    add(
        Paw,
        if kind == Wolf { Block } else { Oval },
        Body,
        [0, -600, 20],
        paw,
        flat,
    );
    if matches!(kind, Human | Seal) {
        add(Paw, Oval, Body, [0, -592, paw[2] / 2], [42, 85, 50], flat);
    }

    let (reach, nose) = match kind {
        Human => (0, [32, 45, 50]),
        Otter => (70, [72, 37, 32]),
        Wolf => (160, [86, 53, 45]),
        Fox => (110, [44, 40, 38]),
        Seal => (60, [65, 30, 30]),
        Bear => (100, [104, 55, 48]),
        Lynx => (50, [54, 38, 32]),
        _ => (80, [58, 40, 36]),
    };
    if kind != Dragon {
        add(
            Nose,
            if matches!(kind, Fox | Lynx) {
                Point
            } else {
                Oval
            },
            Ink,
            [0, y - if kind == Fox { 46 } else { 25 }, z + reach],
            nose,
            [0., 0., std::f32::consts::PI],
        );
    }
    for s in [-1, 1] {
        let x = if kind == Bear { 65 } else { w / 4 };
        add(
            Eye,
            Oval,
            Ink,
            [s * x, y + 22, z * if kind == Bear { 91 } else { 84 } / 100],
            [30, 36, 32],
            flat,
        );
        match kind {
            Otter => add(Ear, Oval, Body, [s * 145, y + 24, -48], [60, 60, 46], flat),
            Bear => add(Ear, Oval, Body, [s * 143, y + 119, 0], [100, 100, 55], flat),
            Wolf => add(
                Ear,
                Point,
                Body,
                [s * 88, y + 149, 20],
                [110, 130, 80],
                flat,
            ),
            Fox => add(
                Ear,
                Point,
                Body,
                [s * 124, y + 166, 0],
                [134, 180, 87],
                [0., 0., -0.38 * s as f32],
            ),
            Dragon => add(
                Ear,
                Point,
                Body,
                [s * 134, y + 153, -34],
                [100, 236, 88],
                [0., 0., -0.48 * s as f32],
            ),
            Lynx => {
                add(
                    Ear,
                    Point,
                    Body,
                    [s * 117, y + 136, 0],
                    [120, 120, 80],
                    flat,
                );
                add(Ear, Point, Ink, [s * 117, y + 215, 0], [24, 50, 22], flat);
                add(
                    Head,
                    Point,
                    Pale,
                    [s * 131, y - 65, 28],
                    [112, 165, 125],
                    [0., 0., std::f32::consts::PI - 0.2 * s as f32],
                );
            }
            _ => {}
        }
        if matches!(kind, Otter | Seal | Lynx) {
            add(
                Muzzle,
                Oval,
                Pale,
                [s * 38, y - 53, z + reach - 55],
                [105, 94, 110],
                flat,
            );
        }
    }
    match kind {
        Dragon => add(
            Muzzle,
            Oval,
            Pale,
            [0, y - 48, z + 74],
            [168, 105, 235],
            flat,
        ),
        Wolf => add(
            Muzzle,
            Block,
            Pale,
            [0, y - 54, z + 60],
            [127, 95, 200],
            flat,
        ),
        Fox => add(
            Muzzle,
            Point,
            Pale,
            [0, y - 51, z + 35],
            [168, 150, 124],
            [std::f32::consts::FRAC_PI_2, 0., 0.],
        ),
        Bear | Beast => add(
            Muzzle,
            Oval,
            Pale,
            [0, y - 56, z + 20],
            [w / 2, 142, 2 * (reach - 20)],
            flat,
        ),
        _ => {}
    }
    match kind {
        Dragon => add(
            Tail,
            Oval,
            Body,
            [0, 510, -825],
            [370, 420, 1540],
            [-0.42, 0., 0.],
        ),
        Otter => add(
            Tail,
            Point,
            Body,
            [0, 690, -476],
            [170, 780, 170],
            [-1.88, 0., 0.],
        ),
        Wolf => {
            add(
                Tail,
                Oval,
                Body,
                [0, 650, -209],
                [150, 400, 150],
                [0.6, 0., 0.],
            );
            add(
                Tail,
                Oval,
                Body,
                [0, 411, -339],
                [142, 300, 142],
                [0.32, 0., 0.],
            );
        }
        Fox => {
            add(
                Tail,
                Oval,
                Body,
                [95, 815, -238],
                [145, 145, 400],
                [0., -0.6, 0.],
            );
            add(
                Tail,
                Oval,
                Body,
                [308, 839, -444],
                [270, 270, 525],
                [0.16, -0.95, 0.],
            );
            add(
                Tail,
                Oval,
                Pale,
                [547, 893, -578],
                [145, 145, 262],
                [0.46, -1.12, 0.],
            );
        }
        Bear => add(Tail, Oval, Body, [0, 925, -244], [100, 100, 110], flat),
        Lynx => add(
            Tail,
            Oval,
            Body,
            [0, 894, -207],
            [103, 103, 204],
            [0.6, 0., 0.],
        ),
        Beast => add(Tail, Oval, Body, [0, 800, -260], [100, 100, 300], flat),
        _ => {}
    }
    Model {
        tones,
        pale,
        shoulder: chest as f32 / 2000.,
        sleeve: garment,
        legs: if kind == Seal { Body } else { Cloth },
        parts,
    }
}

#[cfg(test)]
mod tests {
    use super::FigureKind::*;

    #[test]
    fn species_silhouette() {
        use super::{Feature::*, Slot, model};
        let mut seen = Vec::new();
        for kind in [
            Human, Otter, Wolf, Fox, Seal, Bear, Lynx, Dragon, Beast, Machine,
        ] {
            let parts = model(kind).parts;
            if kind == Machine {
                assert!(parts.is_empty());
                continue;
            }
            let eyes: Vec<_> = parts.iter().filter(|p| p.feature == Eye).collect();
            assert_eq!(eyes.len(), 2);
            assert!(eyes.iter().all(|p| p.slot == Slot::Ink));
            let outline: Vec<_> = parts
                .iter()
                .filter(|p| matches!(p.feature, Ear | Muzzle | Tail))
                .map(|p| (p.feature, p.mesh, p.at, p.size, p.rotation))
                .collect();
            if kind == Human {
                assert!(outline.is_empty());
            } else {
                for (other, previous) in &seen {
                    assert_ne!(&outline, previous, "{kind:?} and {other:?}");
                }
                seen.push((kind, outline));
            }
        }
    }

    /// Body and head wear natural tones from the character sheet; the
    /// identity colour sits only on clothing.
    #[test]
    fn body_and_clothing() {
        use super::{CLOTH, Feature::*, Slot, model, palette};
        use crate::style::COATS;
        let sheet = include_str!("../../../docs/visual/CHARACTERS.md");
        // The hex values listed in one kind's section of the sheet.
        let listed = |heading: &str| -> Vec<u32> {
            let start = sheet.find(heading).unwrap_or_else(|| panic!("{heading}"));
            let rest = &sheet[start + heading.len()..];
            let section = &rest[..rest.find("\n## ").unwrap_or(rest.len())];
            section
                .split('`')
                .filter_map(|t| t.strip_prefix('#'))
                .filter_map(|h| u32::from_str_radix(h, 16).ok())
                .collect()
        };
        for (kind, heading) in [
            (Human, "## 0000 · Human"),
            (Otter, "## 0001 · Engineered otter"),
            (Wolf, "## 0002 · Engineered wolf"),
            (Fox, "## 0003 · Engineered fox"),
            (Seal, "## 0004 · Engineered seal"),
            (Bear, "## 0005 · Engineered bear"),
            (Lynx, "## 0006 · Engineered lynx"),
            // Unknown bodies borrow the otter's tones.
            (Beast, "## 0001 · Engineered otter"),
        ] {
            let sheet_tones = listed(heading);
            assert!(sheet_tones.len() >= 3, "{kind:?}: {sheet_tones:x?}");
            let design = model(kind);
            let (tones, pale) = palette(kind);
            assert_eq!(design.tones, tones);
            assert!(!tones.is_empty());
            for c in tones.iter().chain([&pale]) {
                assert!(sheet_tones.contains(c), "{kind:?}: {c:06x} not listed");
                assert!(!COATS.contains(c), "{kind:?}: {c:06x} is a coat colour");
            }
            // Every resident gets one of the listed tones, and a village
            // of them uses more than one where the sheet offers a choice.
            let worn: std::collections::HashSet<u32> =
                (0..64).map(|id| design.body_tone(id)).collect();
            assert!(worn.iter().all(|c| tones.contains(c)));
            assert_eq!(worn.len(), tones.len(), "{kind:?}");
            // Identity colour is cloth only: never on head, ears, muzzle,
            // tail or paws, and always on some garment.
            for p in &design.parts {
                if p.slot == Slot::Coat {
                    assert!(matches!(p.feature, Torso | Scarf), "{kind:?}: {p:?}");
                }
                if matches!(p.feature, Head | Ear | Muzzle | Tail | Paw) {
                    assert!(matches!(p.slot, Slot::Body | Slot::Pale | Slot::Ink));
                }
            }
            assert!(design.parts.iter().any(|p| p.slot == Slot::Coat));
            assert_ne!(design.legs, Slot::Coat);
        }
        assert!(!COATS.contains(&CLOTH));
    }

    #[test]
    fn figure_kind() {
        for (key, expected) in [
            ("human", Human),
            ("engineered-otter", Otter),
            ("engineered-wolf", Wolf),
            ("engineered-fox", Fox),
            ("engineered-seal", Seal),
            ("engineered-bear", Bear),
            ("engineered-lynx", Lynx),
            ("icon", Machine),
            ("unknown", Beast),
        ] {
            assert_eq!(super::figure_kind(key), expected, "{key}");
        }
    }
}
