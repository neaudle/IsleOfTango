// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What `--help` prints.

pub const HELP: &str = "Isle of Tango: drive a small rover around a living island.

usage: tango_game [SEED] [FLAGS...]

Keys are given as they are to begin with. Settings, in the menu, moves them.

Driving:
  W / S                  throttle forward / brake and reverse
  A / D                  steer (the arrows drive too)
  Space                  handbrake
  Shift / Ctrl (hold)    boost, until the motor is too hot / go gently
  H                      switch headlights until dawn or dusk.
  A D A / W S W / H H    body language, parked beside somebody: quick taps swing the
                         wheels (hello), lurch the rover on the spot (a nod), or blink the
                         lamps at whoever is up the road. Say hello when you are running
                         flat and somebody may wind a charge into you; with a thing of
                         somebody's aboard, they may point the way to them
  E                      look closely at whatever is in the middle of the view:
                         what it is, how it stands, what has happened to it. Hold and point with the mouse to choose. Tap again to close
  Backspace (hold)       tow to the depot (costs half an hour). It is in the menu too
  B                      fit parts in a workshop bay
  G                      let the wagon on the tail hook go, or take it again (back up to a
                         wagon's nose and its bar drops on the hook by itself)
  Tab                    parked or riding the ferry: wait for whatever is next (the ferry,
                         a full charge, first light). Any control stops it. Hold Tab to
                         let time go by until you let go

The arm (Chompy):
  Left click             fetch whatever is marked near the middle of the view. Loaded, set it
                         down where the view points, or on the rack; off the rack, on the
                         ground. Click while it is moving to let go at once
  Left click (hold)      loaded, swing it the way you look; let go of the button to throw.
  Z / X                  turn what it is holding

The arm by hand (Q):
  Q                      take the crane in hand, or give it back to Chompy
  Mouse                  swing and lift the arm. Hold Alt to look around instead
  Middle click           toggle claw view in chase camera
  R / F                  run the boom out / draw it in
  Z / X                  turn the claw left / right
  Left click             close the claw on whatever it is around
                         (on turf, mud, rock or a post it bites and holds: F then hauls
                         the rover up to its claw and R pushes it off)
  Right click            open the claw

Looking:
  V                      chase camera / mounted camera
  K                      wipe the mounted camera
  C                      free camera (W A S D, Space up, Ctrl down, Shift faster,
                         hold right mouse to look)
  N                      Cinema Tango: a live camera on whatever the islanders are up to
                         (A / D pick somebody, W let the island choose, Tab faster,
                         N or V back to the rover, C fly on from there)
  Alt (hold) + mouse     hold viewing angle; scroll or pinch (Mac) to zoom
  M                      map. On it: drag or W A S D to move, scroll, pinch or - / +
                         to zoom, click to put a flag down or take it up. Chompy looks
                         along the way to the flag as you drive
  Escape                 close a panel, or pause and open the menu
  F6 / F9                save / load

Controller (alone, or along with the keys and mouse):
  RT / LT, left stick    go / brake and reverse, steer
  Right stick            look, or aim the arm; click it for the claw view
  A / B / X / Y          Chompy or claw / handbrake / inspect (hold + right stick to point) / arm mode
  LB / RB                turn what Chompy holds, or run the boom by hand;
                         RB held on the move: boost
  D-pad                  up headlights, left camera, right wait
                         down hitch, parts in a workshop, or a tow when stuck
  View / Menu            map / pause, with Cinema Tango and a tow; Settings there lists every button

Flags:
  -h, --help                 print this help and exit
  --new                      start a separate game at once, past the title screen
  --minute M                 the same, at island minute M (default 5060: day 3, 12:20)
  --at X Z [HEADING]         the same, with the rover at X,Z facing HEADING degrees
  --window-size W H          window or capture size (default 1440 900)

Capture (render one or more PNGs under target/ without a window, then exit):
  --windowless-capture SHA   required last; SHA is echoed in the report
  --capture-harbor           the game as it opens, rover in the depot yard (target/harbor.png)
  --capture-town X Z SPAN    look down at X,Z from the south, SPAN metres across (target/town.png)
  --capture-pose EX EY EZ at TX TY TZ FOV
                             camera at E looking at T (target/pose.png)
  --capture-views JSON       several of the above: [[x,z,span], null, ...] where null is
                             the harbor view (target/view-N.png)

Playtest (drive the real game from files in a mailbox folder):
  --isolated-playtester-v1 MAILBOX SHA [--windowless]
                             see HOWTORUN.md for the request format
";
