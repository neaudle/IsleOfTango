#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FigureKind {
    Human,
    Otter,
    Wolf,
    Fox,
    Seal,
    Bear,
    Lynx,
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
        "icon" => FigureKind::Machine,
        _ => FigureKind::Beast,
    }
}

// Body indices follow the numbered content/bodies files. The loaded Body
// retains its display name but drops the authored key.
pub(crate) fn body_kind(index: usize) -> FigureKind {
    let keys = [
        "human",
        "engineered-otter",
        "engineered-wolf",
        "engineered-fox",
        "engineered-seal",
        "engineered-bear",
        "engineered-lynx",
        "icon",
    ];
    figure_kind(keys.get(index).copied().unwrap_or(""))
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
    Coat,
    Fur,
    Pale,
    Ink,
}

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
    pub fur: u32,
    pub pale: u32,
    pub shoulder: f32,
    pub parts: Vec<Part>,
}

// Dimensions and centres in millimetres, facing +Z. Paw coordinates
// are relative to the swinging shoulder. Angles are XYZ radians.
pub(crate) fn model(kind: FigureKind) -> Model {
    use Feature::*;
    use FigureKind::*;
    use Shape::*;
    use Slot::*;

    // Head width, height, depth, shoulder width, paw dimensions, palette.
    let ([w, h, d, chest], paw, fur, pale) = match kind {
        Human => ([200, 260, 220, 440], [84, 180, 60], 0xae7351, 0xae7351),
        Otter => ([320, 280, 300, 400], [115, 150, 55], 0x604332, 0xd3b993),
        Wolf => ([290, 280, 300, 480], [115, 170, 105], 0x535556, 0xcdc5b5),
        Fox => ([320, 280, 270, 360], [78, 140, 72], 0xb65d32, 0xe9d7b7),
        Seal => ([310, 280, 300, 530], [148, 230, 50], 0x464d50, 0xbbc1bd),
        Bear => ([390, 340, 360, 640], [178, 210, 145], 0x493329, 0xaf8863),
        Lynx => ([340, 280, 290, 430], [145, 180, 105], 0xab8059, 0xd6be99),
        Beast => ([300, 280, 280, 440], [110, 160, 90], 0x987054, 0xd3b993),
        Machine => {
            return Model {
                fur: 0,
                pale: 0,
                shoulder: 0.,
                parts: vec![],
            };
        }
    };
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
                Torso | Paw => [0., 0.],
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
        Coat,
        [0, 870, 0],
        [waist, 730, waist * 3 / 4],
        flat,
    );
    add(
        Torso,
        Oval,
        Coat,
        [0, 1200, 0],
        [chest, if kind == Seal { 620 } else { 490 }, chest * 3 / 4],
        flat,
    );
    add(
        Torso,
        Oval,
        Fur,
        [0, 1400, 0],
        [w * 2 / 3, 230, d * 2 / 3],
        flat,
    );
    add(Head, Dome, Fur, [0, y, 0], [w, h, d], flat);
    add(
        Paw,
        if kind == Wolf { Block } else { Oval },
        Fur,
        [0, -600, 20],
        paw,
        flat,
    );
    if matches!(kind, Human | Seal) {
        add(Paw, Oval, Fur, [0, -592, paw[2] / 2], [42, 85, 50], flat);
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
            Otter => add(Ear, Oval, Fur, [s * 145, y + 24, -48], [60, 60, 46], flat),
            Bear => add(Ear, Oval, Fur, [s * 143, y + 119, 0], [100, 100, 55], flat),
            Wolf => add(Ear, Point, Fur, [s * 88, y + 149, 20], [110, 130, 80], flat),
            Fox => add(
                Ear,
                Point,
                Fur,
                [s * 124, y + 166, 0],
                [134, 180, 87],
                [0., 0., -0.38 * s as f32],
            ),
            Lynx => {
                add(Ear, Point, Fur, [s * 117, y + 136, 0], [120, 120, 80], flat);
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
        Otter => add(
            Tail,
            Point,
            Fur,
            [0, 690, -476],
            [170, 780, 170],
            [-1.88, 0., 0.],
        ),
        Wolf => {
            add(
                Tail,
                Oval,
                Fur,
                [0, 650, -209],
                [150, 400, 150],
                [0.6, 0., 0.],
            );
            add(
                Tail,
                Oval,
                Fur,
                [0, 411, -339],
                [142, 300, 142],
                [0.32, 0., 0.],
            );
        }
        Fox => {
            add(
                Tail,
                Oval,
                Fur,
                [95, 815, -238],
                [145, 145, 400],
                [0., -0.6, 0.],
            );
            add(
                Tail,
                Oval,
                Fur,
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
        Bear => add(Tail, Oval, Fur, [0, 925, -244], [100, 100, 110], flat),
        Lynx => add(
            Tail,
            Oval,
            Fur,
            [0, 894, -207],
            [103, 103, 204],
            [0.6, 0., 0.],
        ),
        Beast => add(Tail, Oval, Fur, [0, 800, -260], [100, 100, 300], flat),
        _ => {}
    }
    Model {
        fur,
        pale,
        shoulder: chest as f32 / 2000.,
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
        for kind in [Human, Otter, Wolf, Fox, Seal, Bear, Lynx, Beast, Machine] {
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
