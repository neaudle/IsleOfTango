// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What `--help` prints.

pub const HELP: &str = "Isle of Tango.

usage: tango_game [SEED] [FLAGS...]

Starts on the main menu, and keeps your islands between sessions.
Watching, in Cinema Tango:
  A / D                  previous or next subject
  W                      automatic subject selection
  N                      switch between Cinema Tango and driving

In any view:
  Hold right click or I  look closer: how somebody or a house is and what has happened
                         to them, or what a thing is for and the state it is in
                         [hold LB, or B while watching]

Driving, with a controller's buttons in brackets:
  W A S D or arrows      drive and steer [RT, LT, left stick]
  Space                  handbrake [A]
  Mouse, wheel           look round and zoom [right stick]
  Left click             have Chompy fetch, put down or fit an object, or spit
                         his grapnel at it; hold to be reeled in [X or RB]
  F                      headlamps [Up]
  H                      let go of the trailer, or hitch it up close behind [B]
  C                      chase or driver's view [right stick click]
  V                      free camera, and back [Left]
  M                      map: click marks a stop, X rubs one out [Right, A, X]
  Tab                    keep the map in the corner, or not [hold Right]
  Hold R                 tow home [hold Down]
  T                      tap for the time and tides, hold to let time go by [View]
  Escape                 pause and the main menu, or resume [Menu]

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
  --capture-harbor           chase view (target/harbor.png)
  --capture-town X Z SPAN    look down at X,Z from the south, SPAN metres across (target/town.png)
  --capture-pose EX EY EZ at TX TY TZ FOV
                             camera at E looking at T (target/pose.png)
  --capture-views JSON       several of the above: [[x,z,span], null, ...] where null is
                             the harbor view (target/view-N.png)

Playtest (watch the game from files in a mailbox folder):
  --isolated-playtester-v1 MAILBOX SHA [--windowless]
                             see docs/PLAYTEST.md for the request format
";
