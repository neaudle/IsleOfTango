// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What `--help` prints.

use crate::binds::{Act, Binds};
use crate::pad::Family;

pub fn help() -> String {
    let binds = Binds::default();
    let line = |act: &Act| {
        let [keys, pad] = [false, true].map(|by_pad| binds.both(*act, by_pad, Family::Letters));
        format!("  {:<24}{keys:<18}{pad}\n", act.what())
    };
    let controls: String = Act::ALL.iter().map(line).collect();
    format!("{USAGE}{controls}{FLAGS}")
}

const USAGE: &str = "Isle of Tango.

usage: tango_game [SEED] [FLAGS...]

Starts on the main menu, and keeps your islands between sessions.

Controls as they come, on keyboard and mouse and on a controller. Change them from the menu.
The mouse or right stick looks round, and the wheel zooms.
  THIS MENU, AND PAUSE    ESC               MENU
";

const FLAGS: &str = "
Flags:
  -h, --help                 print this help and exit
  --islands FOLDER           keep islands here instead of the usual place
  --open NAME                go straight to a kept island
  --new                      start another
  --save FILE                resume or start an island in a file of its own
  --from FILE                play a temporary copy, or add --save NEW_FILE to keep the copy
With a SEED, --minute or --at the island is not kept unless --save or --islands says so.
  --minute M                 at island minute M (default 5060: day 3, 12:20)
  --at X Z [HEADING]         with the rover at X,Z facing HEADING degrees
  --window-size W H          window or capture size (default 1440 900)

Capture (render one or more PNGs under target/ without a window, then exit):
  --windowless-capture SHA   required last; SHA is echoed in the report
  --from FILE                hold the saved moment and camera, read-only
  --capture-harbor           saved view or fresh chase view (target/harbor.png)
  --capture-town X Z SPAN    look down at X,Z from the south, SPAN metres across (target/town.png)
  --capture-pose EX EY EZ at TX TY TZ FOV
                             camera at E looking at T (target/pose.png)
  --capture-views JSON       list of null (harbor), [x,z,span] (town), or
                             {\"rover\":[right,up,forward],\"fov\":45} (target/view-N.png)

Playtest (watch the game from files in a mailbox folder):
  --isolated-playtester-v1 MAILBOX SHA [--windowless]
                             see docs/PLAYTEST.md for the request format
";
