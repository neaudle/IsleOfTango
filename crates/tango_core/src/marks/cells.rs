// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A stroke usually touches several neighbouring cells in each row.
//! Store the offset once for a whole run, retaining every byte of depth.
use super::{Arc, N};
use base64::{Engine, engine::general_purpose::STANDARD_NO_PAD as BASE64};

const AREA: usize = N * N;
const _: () = assert!(AREA <= 65536);

#[derive(serde::Deserialize)]
#[serde(untagged)]
pub(super) enum Cells {
    Runs(String),
    Legacy(Vec<(u16, u8)>),
}

impl Cells {
    pub(super) fn unpack(self) -> Option<Arc<[u8]>> {
        let mut whole = vec![0; AREA];
        match self {
            Self::Legacy(cells) => {
                for (i, value) in cells {
                    *whole.get_mut(i as usize)? = value;
                }
            }
            Self::Runs(text) => {
                // At worst each cell has its own three-byte header.
                if text.len() > (4 * AREA).div_ceil(3) * 4 {
                    return None;
                }
                let bytes = BASE64.decode(text).ok()?;
                let mut left = bytes.as_slice();
                let mut end = 0;
                while !left.is_empty() {
                    let (&[lo, hi, count], rest) = left.split_first_chunk::<3>()?;
                    let start = u16::from_le_bytes([lo, hi]) as usize;
                    if start < end || count == 0 {
                        return None;
                    }
                    end = start + count as usize;
                    let (values, tail) = rest.split_at_checked(count as usize)?;
                    whole.get_mut(start..end)?.copy_from_slice(values);
                    left = tail;
                }
            }
        }
        Some(whole.into())
    }
}

pub(super) struct Layer {
    cells: Option<Arc<[u8]>>,
    pub legacy: bool,
}

impl Layer {
    pub fn new(cells: Option<Arc<[u8]>>) -> Self {
        Self { cells, legacy: false }
    }

    pub fn empty(&self) -> bool {
        self.cells.as_deref().is_none_or(|cells| cells.iter().all(|&v| v == 0))
    }
}

impl serde::Serialize for Layer {
    fn serialize<S: serde::Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
        let cells = self.cells.as_deref().unwrap_or_default();
        if self.legacy {
            return out.collect_seq(cells.iter().enumerate().filter_map(|(i, &v)| (v != 0).then_some((i as u16, v))));
        }
        let mut bytes = Vec::new();
        let mut i = 0;
        while i < cells.len() {
            if cells[i] == 0 {
                i += 1;
                continue;
            }
            let start = i;
            while i < cells.len() && i - start < u8::MAX as usize && cells[i] != 0 {
                i += 1;
            }
            bytes.extend_from_slice(&(start as u16).to_le_bytes());
            bytes.push((i - start) as u8);
            bytes.extend_from_slice(&cells[start..i]);
        }
        out.serialize_str(&BASE64.encode(bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_strokes_gaps_and_last_cell_survive() {
        let mut values = vec![255; AREA];
        values[255..260].fill(0);
        values[AREA - 2] = 0;
        values[AREA - 1] = 1;
        let layer = Layer::new(Some(values.clone().into()));
        let text = ron::to_string(&layer).unwrap();
        assert!(text.len() < 2 * AREA);
        let cells: Cells = ron::from_str(&text).unwrap();
        assert_eq!(&*cells.unpack().unwrap(), values);
    }

    #[test]
    fn malformed_runs_cannot_overwrite_cells_or_cross_a_tile_boundary() {
        for bytes in [
            &[0, 0][..],
            &[0, 0, 0],
            &[0, 0, 2, 1],
            &[255, 63, 2, 1, 1],
            &[3, 0, 1, 1, 3, 0, 1, 2],
        ] {
            assert!(Cells::Runs(BASE64.encode(bytes)).unpack().is_none());
        }
    }
}
