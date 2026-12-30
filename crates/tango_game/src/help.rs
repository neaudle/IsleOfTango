// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What `--help` prints.

pub const HELP: &str = "Isle of Tango: drive a small rover around a living island.

usage: tango_game [SEED] [FLAGS...]

Keys are given as they are to begin with. Controls, in the menu, moves them.

Driving:
  Tap Shift              hold throttle / release, braking cancels
  - / + or mouse sides   down sets speed, up resumes if faster, then adjust (also S/W)
  W / S                  throttle forward / brake and reverse
  A / D                  steer
  Space                  handbrake
  Y                      crawl / drive / boost, one up at a time
  Z / X                  with a manual gearbox on and the crane not in hand: gear down / up.
                         It changes by itself while you work the crane
  Arrows                 open the rover's menu on its display and go through it while W A S D
                         still drive. Move in any direction to choose. In details, up / down
                         select a row and left / right adjust it
  Enter  \\  /  Backspace  in that menu: work the tool, show its details and settings, put
                         it on a key of your own, go back or close
  H                      switch headlights until dawn or dusk. With the dusk relay off, in
                         the lamps' details in the menu, they only light by hand
  B                      tyre pump if fitted (road / soft ground)
                         In Lamps, Tyres or Blower details, change SWITCH INPUT to share a
                         switch or choose NONE to disconnect manual control.
  U                      at a charging post: take the spanners down to change the setup and
                         move the rover's parts (W / S next part, A / D off / on, Enter picks
                         up a crane, winch, blower or pack: W A S D slide it over the lid,
                         or push the winch off either end onto the bumper,
                         Z / X turn it, Enter bolts it down, Escape puts it back; or do it
                         by pointing and clicking; V cycles lid, settings,
                         wiring and overview, Alt + mouse looks round, wheel
                         zooms; U when done). In the wiring click a part, then what
                         feeds it. Z / X turn to the signals: click a window, the
                         cruise control or the thermostat, then the sensor it is to
                         read. The buttons along the top wire all of it, clear all
                         of it, or undo
  A D A / W S W / H H    body language, parked beside somebody: quick taps swing the
                         wheels (hello), lurch the rover on the spot (a nod), or blink the
                         lamps at whoever is up the road. Say hello when you are running
                         flat and somebody may wind a charge into you; with a thing of
                         somebody's aboard, they may point the way to them
  I                      look closely at whatever is in the middle of the view:
                         what it is, how it stands, what has happened to it. Hold and point with the mouse to choose. Tap again to close
  Backspace (hold)       call for recovery to the last safe ground (costs half an hour)
  2                      line winch (kept at the Halfway Hut): throw the hook the way
                         you are looking; with the hook out, wind in / stop
  3                      line winch: pay out / stop. Standing still, that drops the hook
  4                      pressure washer (the depot sells one): Chompy takes the wand and
                         holds it on the middle of the view, or puts it away. Hold left
                         click to spray. Stop in water or at a post to fill the tank
  Enter                  let the wagon on the tail hook go, or take it again (back up to a
                         wagon's nose and its bar drops on the hook by itself)
  Tab (hold)             let time pass while parked or riding the ferry

The arm (Chompy):
  Left click             fetch whatever is marked near the middle of the view. Loaded, set it
                         down where the view points, or on the rack; off the rack, on the
                         ground. Click while it is moving to let go at once
  Left click (hold)      loaded, swing it the way you look; let go of the button to throw
  Z / X                  turn what it is holding

The arm by hand (Q, or 1):
  Q / 1                  take the crane in hand, or give it back to Chompy
  Mouse                  swing and lift the arm. Hold Alt to look around instead
  Middle click           toggle claw view in chase camera
  R / F                  run the boom out / draw it in
  Z / X                  turn the claw left / right
  Left click             close the claw on whatever it is around
                         (on turf, mud, rock or a post it bites and holds: F then hauls
                         the rover up to its claw and R pushes it off)
  Right click            open the claw

The helper drone (the depot sells one), once it is on the rover:
  O                      send it up / take it over again / call it in with what it has
  W A S D, Space, Ctrl   fly, up, down. The mouse turns it and tilts the view, scroll
                         stands closer or further back
  Left click             close its claw on what is under it, or let go. A light part let
                         go over its place on the parked rover is clipped on
  V                      back to the rover, leaving it hanging there

Looking:
  V                      chase camera / mounted camera
  J                      mounted damping: soft / steady / rigid
  K                      wipe the mounted camera
  C                      free camera (W A S D, Space up, Ctrl down, Shift faster,
                         hold right mouse to look)
  N                      Cinema Tango: a live camera on whatever the islanders are up to
                         (A / D pick somebody, W let the island choose, Tab faster,
                         N or V back to the rover, C fly on from there)
  Alt (hold) + mouse     hold viewing angle; scroll or pinch (Mac) to zoom
  M                      map / Shift+M minimap. On the map: drag or W A S D to move,
                         scroll, pinch or - / + to zoom, click to pin
  P                      pause; Escape closes a panel or opens the menu
  F6 / F9                save / load

Controller (alone, or along with the keys and mouse):
  RT / LT, left stick    go / brake and reverse, steer
  Right stick            look, or aim the arm; click it for the claw view
  RB                     hold throttle, LB set speed / RB resume, then LB slower / RB faster
                         With a manual gearbox: LB gear down, RB gear up, and the speed
                         is held from the rover's menu
  A / B / X / Y          Chompy or claw / handbrake / inspect (hold + right stick to point) / arm mode
  D-pad                  open the rover's menu and go through it while you drive. In it, A
                         works a tool, X shows its details and settings, Y puts it on a
                         button of your own, B goes back or closes. In details use up / down
                         to choose a row and left / right to adjust it
  LB                     send up the helper drone, if there is one and LB has nothing else
                         to do. Then: sticks fly and turn, RT / LT up / down, A claw,
                         B call it in, Y back to the rover
  View / Menu            map / pause; Controls there lists every button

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

Playtest:
  --workshop                 fresh Tern Holm workshop with all parts and separate saves

Playtest (drive the real game from files in a mailbox folder):
  --isolated-playtester-v1 MAILBOX SHA [--windowless]
                             see HOWTORUN.md for the request format
";
