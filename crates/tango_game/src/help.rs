// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What `--help` prints.

pub const HELP: &str = "Isle of Tango.

usage: tango_game [SEED] [FLAGS...]

Cinema Tango starts automatically. Sessions are temporary.
  A / D                  previous or next subject
  W                      automatic subject selection
  N                      switch between Cinema Tango and driving

Driving, with a controller's buttons in brackets:
  W A S D or arrows      drive and steer [RT, LT, left stick]
  Space                  handbrake [A]
  Mouse, wheel           look round and zoom [right stick]
  Left click             have Chompy fetch, put down or fit an object [X or RB]
  F                      headlamps [Up]
  C                      chase or driver's view [right stick click]
  V                      free camera, and back [Left]
  Hold R                 tow home [hold Down]
  Tab                    folded map in the corner, or not [Right]
  Escape                 pause or resume [Menu]

The map, at any time:
  M                      open or close [View or Back]
  Drag, W A S D          move about [left stick]
  Wheel, E and Q         zoom [RT, LT]
  Right drag             turn and tip [right stick], and N for north up [click it]
  Left click, Space      put in a flag, or take it out [A]
  X                      take back the last flag [X]
  G                      find the rover, or not [Up]

Flags:
  -h, --help                 print this help and exit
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
