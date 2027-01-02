// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// One stem names both the Blender export and its simulation layout.
// The importer, core and renderer expand this list independently.
houses! {
    Gable "house-gable" { roof: Roof::Gable, rise: 3.3, paint: None, tin: &HARBOUR_TIN, furnished: true, board: 2.62, boardwalk: false },
    Quonset "house-quonset" { roof: Roof::Round, rise: 3.0, paint: None, tin: &ROUND_TIN, furnished: true, board: 2.62, boardwalk: false },
    Store "house-store" { roof: Roof::Gable, rise: 5.1, paint: Some(0xa63b30), tin: &[0x2c2e31], furnished: false, board: 2.81, boardwalk: true },
}
