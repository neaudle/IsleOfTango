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

#[cfg(test)]
mod tests {
    use super::FigureKind::*;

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
