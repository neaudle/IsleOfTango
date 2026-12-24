//! What walkers have made of each open-ground line: how worn it is now.
use sim_core::{Id, Surface};

/// Tread at which the sim calls a line a desire path (`TREAD_MAX` in
/// `sim_core::walk::roads`; every pass adds 3, daily fading takes it back).
pub(crate) const DESIRE_TREAD: u8 = 100;

/// How worn an open-ground line looks, read from the tread on its sections.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Wear {
    /// No live tread: never walked, or faded back into the grass.
    Unworn,
    /// Feet have pressed a line into the grass, not yet a settled path.
    Faint,
    /// Tread at its maximum: a desire path.
    Desire,
}

impl Wear {
    pub(crate) fn of(tread: u8) -> Self {
        match tread {
            0 => Self::Unworn,
            t if t >= DESIRE_TREAD => Self::Desire,
            _ => Self::Faint,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Unworn => "unworn",
            Self::Faint => "faint path",
            Self::Desire => "desire path",
        }
    }
}

/// The surface a whole line shows: its least-trodden section, since a line
/// is only a path where every stretch of it is.
pub(crate) fn line_surface(d: &sim_core::Content, surfaces: &[Surface], c: Id) -> Surface {
    let segments = &d.crossings()[c].segments;
    let mut out = segments
        .first()
        .and_then(|&id| surfaces.get(id).copied())
        .unwrap_or_default();
    for &id in segments {
        if let Some(s) = surfaces.get(id) {
            out.tread = out.tread.min(s.tread);
            out.passes = out.passes.max(s.passes);
        }
    }
    out
}

