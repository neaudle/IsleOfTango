# The on-screen interface

This pass covers the preview's panels, text and world labels. The references are catalogued in [README.md](README.md). The images tagged for this topic are r77, r80, r92, r104, r196, r199, r304 and tanny-01. All eight were opened for this pass, along with the other images in the catalogue that carry text, notes or labels: r191, r198, r183, r215, matcha-09 and tanny-03.

## What the references show

**No reference shows a game interface.** None of the images is a screenshot of panels drawn over a 3D world, so nothing here can be matched directly. What the set does show is how its makers put text, labels and controls next to a picture. Those habits are consistent enough to set a direction.

- **Screens are objects in the scene.** The interfaces in r77, r80 and r199 are glass screens set in chunky cream, olive or brown housings. They are props, not overlays. r215 paints two old desktop windows standing in a field, each with a dark title bar, a pale grey body and a thick black outline. They are useful for furniture and for the idea of a framed panel. They are not a layout to copy.
- **Dark ground, one pale ink.** Each screen in r80 and the map screen in r199 uses a near-black ground with lines and text in a single pale colour: pale cyan, pale grey or one green. r191 sets all its notes on a charcoal ground (`#1b1d22`, `#252328`, `#343b39`) in a pale blue-grey. r77 is the exception, with several blues and a colour-bar test card on one screen.
- **Pale ground, dark ink.** The other half of the set does the opposite. r92 is cream paper (`#cecec5`, `#e0e6e5`) with dark lettering. r304 is black ink on white. r183 puts small dark blue-grey notes on white. r198 puts white notes on a flat mint ground (`#abdbcb`). r104 shows black print on white notices pinned over a grey wall.
- **Colour is rationed.** r92 uses six colours for 21 signs and prints a key that gives each colour one meaning. r196 is white boxes with one small four-colour square each and small black lettering. r191 keeps red for the title and for a small marker beside each heading. tanny-01 is a dark head with one cyan eye. tanny-03 is a dark body with one small green charge bar. In each, the strong colour covers a few percent of the image.
- **Two sizes of type, clear steps between them.** r191 uses a heavy condensed heading about twice the height of its regular body text, with a thin rule running on from each heading. r198 has one large hand-script name and plain small notes. r92 has one large title and small capitals under each sign. r196 has two sizes only. None uses more than three sizes.
- **Short labels.** The arrows in r304 carry one to four words in capitals. The buttons in r199 carry three or four letters each. The signs in r92 carry one to five words. The longer notes in r191 are three to seven lines under a heading, set as a block with empty space around it.
- **Controls come in small labelled groups.** r199 has ten identical buttons in one row under the screen, then separate rows for weather, channels and tape, each named once at the left. r92 arranges its signs in three rows of seven. r80 has dozens of lamps and switches, but they sit in separate boxed groups of about six to twelve, and each screen shows one thing.
- **Rounded, chunky frames.** The sign borders in r92 are thick with rounded corners, and the whole sheet has a thick dark rounded border. The housings in r80 and r199 are bevelled with rounded corners. r215's windows have a hard black outline. Nothing in these has a soft drop shadow or a glassy blur.
- **Labels on people and places sit beside the subject and are tied to it.** r304 writes each name in capitals inside that character's oval frame and puts each relation on its own arrow. r191 writes the figure's name along a rule next to her, with height marks. matcha-09 uses a white speech bubble with a thin dark outline and a tail, plus a height line with two small notes. r198 and r183 place short notes in the empty space nearest the part they describe, with no box behind them.
- **Icons are simple enough to read small.** tanny-01 shows a whole character in a 128-pixel square through a beak shape and one glowing eye. The signs in r92 are built from squares, bars, dots and triangles with thick strokes.

## Where the preview differs today

The preview draws its interface with egui, the immediate-mode interface library used through `bevy_egui`. All of the styling is in `crates/sim_preview/src/panel.rs`. Captures: [after.png](https://github.com/neaudle/IsleOfTango/blob/716cc32c90e2f8387bc85669e4de8f19e423f21b/docs/visual/why-readout/after.png) and [changed-plans.png](https://github.com/neaudle/IsleOfTango/blob/716cc32c90e2f8387bc85669e4de8f19e423f21b/docs/visual/why-readout/changed-plans.png).

- **Two different panel fills.** The top bar is filled with `#12232b` in `panel.rs::panel`. The inspector (`panel.rs::inspect`), the event log (`panel.rs::events`), the chart window (`panel.rs::atlas`) and the news window (`observer.rs`) keep egui's stock dark fill, `#1b1b1b`. In both captures the bar is blue-black and the inspector is neutral black. The references use one ground per sheet (r191, r92).
- **Three saturated accents plus a fourth nobody chose.** `GOLD` is `#ffd072`, `MINT` is `#80e6cf` and `BLUE` is `#78c8ff`. Their saturations are 1.00, 0.67 and 1.00 on a scale of 0 to 1. The event links at the bottom of the inspector use egui's stock link colour, `#5aaaff`, which is a fourth bright colour. The catalogue's median saturation is 0.20, and the references spend strong colour on a few percent of the image (r196, tanny-01). In [changed-plans.png](https://github.com/neaudle/IsleOfTango/blob/716cc32c90e2f8387bc85669e4de8f19e423f21b/docs/visual/why-readout/changed-plans.png) gold and blue text fill about half the inspector.
- **Colour has no fixed meaning.** `GOLD` marks the selected resident, the chosen option, storms, feuds, closed crossings, trails and landmark dots. `MINT` marks the title, island names, reasons, resident dots and paths. `BLUE` marks machine residents and routes. r92 gives each colour one meaning and prints the key.
- **Stock type, one weight.** The only styling set in `panel.rs::panel` is button padding, item spacing and corner radius. Text stays at egui's defaults: 13 pt body and buttons, 18 pt headings, 9 pt small. The built-in font has one weight, so `strong()` only makes text brighter. Body text is egui's mid grey, `#8c8c8c`, which reads dim next to the gold and blue lines in [after.png](https://github.com/neaudle/IsleOfTango/blob/716cc32c90e2f8387bc85669e4de8f19e423f21b/docs/visual/why-readout/after.png). The references separate heading from body by weight and by a clear size step (r191, r198).
- **Too many controls at once.** `panel.rs::panel` lays out two wrapped rows. Row one holds ten controls: Resume, +1m, six speeds, Ground and Upper. Row two holds seventeen with the fixture's four settlements, plus a "?" hint. All 27 have the same size and weight, as the [playtest](https://github.com/neaudle/IsleOfTango/blob/7470edc9347255520a3f0d43ef2ff65356c5e709/docs/investigations/playtest-2026-12-18.md#looks-bad) noted, and both captures show them. The references group controls in rows of about seven to ten with one name per group (r199, r92).
- **Dense inspector.** `panel.rs::inspect` stacks about 25 lines with no group headings other than "Why" and "Recent events", and it mixes raw numbers with sentences ([after.png](https://github.com/neaudle/IsleOfTango/blob/716cc32c90e2f8387bc85669e4de8f19e423f21b/docs/visual/why-readout/after.png)). r191 gives each topic a heading, a rule and a short block.
- **World labels are black pills.** `panel.rs::label` draws 12 pt text on a black box at 69% opacity with 3 px corners. Names are white, the selected name and the caption from `why.rs::caption` are `GOLD`, and island names are `MINT`. The name pill reads "Eva Holt  Rest", with the activity printed straight from the code's name for it. The pill has no pointer to its subject, and in [changed-plans.png](https://github.com/neaudle/IsleOfTango/blob/716cc32c90e2f8387bc85669e4de8f19e423f21b/docs/visual/why-readout/changed-plans.png) the caption slides under the inspector. The references tie each label to its subject with a frame, a rule or a tail (r304, r191, matcha-09).
- **The follow view has no frame.** `pip.rs::follow` places the small second camera at the bottom left, one third of the window in each direction, 12 px in from the edges. It has no border and no title, so it can read as a hole in the main view. No capture under `docs/visual/` shows it. The references frame every inset picture (r191, r304, r215).
- **The chart has its own colours.** `panel.rs::atlas` fills its map with `#1d3f4e` and uses further blues and a pink that appear nowhere else in the interface. No capture under `docs/visual/` shows it.

## Targets

**Answer to [playtest question 12](https://github.com/neaudle/IsleOfTango/blob/7470edc9347255520a3f0d43ef2ff65356c5e709/docs/investigations/playtest-2026-12-18.md#needs-the-style-folder).** No, the references do not show in-game panels. They show interfaces as objects (r77, r80, r199), and they show how to set text and labels beside a picture (r92, r191, r304, r198). The style they point to is: one flat ground, one pale ink, one accent that means "this is the one you picked", two type sizes with a heavier heading, short labels, and controls in small named groups.

Everything below is *(inferred)*. The colours are drawn from the reference palette, mostly from swatches in the private `measurements.md`, and none copies the layout of any one image. Each needs a same-seed, same-camera capture before and after. Contrast figures are WCAG contrast ratios, where 4.5 to 1 is the usual minimum for body text.

Qualities to aim for:

- The interface is quieter than the world. A resident's clothing or a lit window should still be the strongest colour on screen with the inspector open.
- It looks like a harbour notice or a printed chart, not a developer tool: flat fills, a thin border, no shadow, no gradient.
- Each colour means one thing everywhere.
- A new observer can find Pause, the speed and the inspector without reading every button.

### Colours

All of these would change `crates/sim_preview/src/panel.rs`.

| Use | Today | Target | Drawn from | Where in `panel.rs` |
| --- | --- | --- | --- | --- |
| Panel fill, for the top bar, inspector, event log and windows | `#12232b` bar, `#1b1b1b` elsewhere | **`#1e282e`** | Charcoal ground of r191 (`#1b1d22`, `#343b39`) moved toward the slate of r77 (`#2a3540`) | `panel`: the `Frame` fill of the top bar, and `visuals.panel_fill` and `visuals.window_fill` in the `style_mut` block |
| Panel border and separators | `#3c3c3c` | **`#3b4a50`**, 1 px | r191 `#343b39` | `panel`: `visuals.window_stroke` and `visuals.widgets.noninteractive.bg_stroke` |
| Body text | `#8c8c8c` | **`#d9d7cc`** (10.4 to 1 on the fill) | Paper tones of r92 (`#cecec5`) and r01 (`#dfded5`) | `panel`: `visuals.widgets.noninteractive.fg_stroke` |
| Headings and names | white | **`#f0ebdc`** (12.6 to 1) | Lightest paper in r92 and r190 (`#ebe4dc`) | `panel`: `visuals.widgets.active.fg_stroke`, used by `strong()` and headings |
| Secondary text: times, units, hints | `#8c8c8c` at reduced strength | **`#8f9894`** (5.1 to 1) | r77 `#888b94`, r199 `#96928d` | `panel`: `visuals.weak_text_color` |
| Button fill, at rest and under the pointer | `#213740`, `#2d4a55` | **`#2a3840`**, **`#35474f`** | r77 `#2a3540` | `panel`: `widgets.inactive.weak_bg_fill`, `widgets.hovered.weak_bg_fill` |
| Switched-on button and selected row | `#23707d` | **`#3f5f66`**, with heading-colour text | r14 `#2d4045` and `#57737c` | `panel`: `visuals.selection.bg_fill` |
| `GOLD`: the selected resident or room, and the option they chose | `#ffd072` | **`#dab277`** (7.6 to 1) | r144 `#dab277`; a dimmer relative of the window lamp colour in [night.md](night.md) | `GOLD` |
| `MINT`: live, healthy state, such as the title, reasons, resident dots and open crossings | `#80e6cf` | **`#9fc5a4`** (7.9 to 1) | r223 `#9fc5a4`; near the mint ground of r198 | `MINT` |
| `BLUE`: links, routes and machine residents | `#78c8ff`, and `#5aaaff` for links | **`#82add0`** (6.3 to 1) | r28 `#82add0` | `BLUE`, and set `visuals.hyperlink_color` to `BLUE` in `panel` |
| Warning: storms, feuds, closed crossings, damaged road | `GOLD`, and `#f4734a` for damaged road | **`#dc7a62`** (5.0 to 1) | The red of r92's borders, lightened to read on a dark fill | New constant; replaces `GOLD` on the `Storm`, `Feuding with` and `sea.closed` lines in `inspect` and `atlas`, and the damaged-road colour in `panel` |
| Chart sea | `#1d3f4e` | **`#2a3540`** | r77 `#2a3540`; one step lighter than the panel fill | `atlas`: the `rect_filled` behind the map |

`GOLD` and `MINT` keep a clear difference in hue (36° against 128°). `MINT` and `BLUE` are also further apart than today (128° against 207°, where today it is 166° against 204°), which matters for the 3.4 px resident dots.

Give each colour one job. `GOLD` means "selected or chosen" and nothing else, so storms and feuds move to the warning colour, and trails and landmark dots in `panel.rs::panel` move to body-text colour.

### Type

| Use | Today | Target | File |
| --- | --- | --- | --- |
| Body and buttons | 13 pt | **13 pt**, unchanged | `panel.rs` · `panel` (`style.text_styles`) |
| Panel and section headings | 18 pt, same weight | **16 pt**, heading colour, with a 1 px rule under each section heading (r191) | `panel.rs` · `panel` for the size; `inspect` for the rules |
| Small text: times, units, hints | 9 pt | **11 pt**, secondary colour | `panel.rs` · `panel` |
| World labels | 12 pt | **13 pt** for names, **11 pt** for the caption | `panel.rs` · `label` |
| Weight | one weight; `strong()` only brightens | Two weights if a font is chosen (see the open questions). Until then, mark headings by size and colour only. | `panel.rs` · `panel` (`ctx.set_fonts`) |

Use two sizes in any one panel, with the small size as a third only for units and hints (r191, r196). Write labels in sentence case and keep them to four words or fewer (r304, r199). Keep capitals for the game's title only.

### Panels and density

| Part | Target | File under `crates/sim_preview/src/` |
| --- | --- | --- |
| Shape | Flat fill, 1 px border, 4 px corners on buttons and 6 px on windows as today, no shadow (r92, r199). | `panel.rs` · `panel` (`visuals.window_shadow`, `visuals.popup_shadow`) |
| Top bar | One row. Keep, left to right: the title, the date and time, the weather, **Pause or Resume**, **one speed control** that shows the current speed and opens the six choices, **Places** (a menu of the settlements, Harbor and Island), **Now** (a menu of Gathering, Working and Eating), **News**, **Inspector**, **View** and **Diagnostics**. That is eight controls where there are 27 today, in one group the size of a row in r199 or r92. | `panel.rs` · `panel` |
| View menu | Ground and Upper, Roofs, Top, Iso, World light and Follow view move here. | `panel.rs` · `panel` |
| Diagnostics menu | +1m, the resident count and the "?" key hint join what is already there. MAX stays in the speed control as its last choice. | `panel.rs` · `panel` |
| Keys | The speed keys 1 to 9, Space, F, Escape and R already work in `main.rs::control`. Show each key beside its menu entry, so the bar can shrink without hiding anything. | `panel.rs` · `panel` |
| Inspector | Four headed groups, in this order: who they are, what they are doing now, why, and recent events. Each group gets a heading, a rule and no more than about six lines before a foldout (r191). At most one `GOLD` line per group. Coordinates, raw scores and identifiers stay under Diagnostics, as the [playtest](https://github.com/neaudle/IsleOfTango/blob/7470edc9347255520a3f0d43ef2ff65356c5e709/docs/investigations/playtest-2026-12-18.md#looks-bad) asked. | `panel.rs` · `inspect`; wording in `why.rs` · `phrase`, `runner_up_lines` |
| Event log and news | Same fill, border and type as the inspector. Links in `BLUE`, everything else body colour. | `panel.rs` · `events`, `event_link`; `observer.rs` |
| Follow view | A 1 px border in the border colour around the inset, and a name tag in the top-left corner in the world-label style (r191, r304). | `pip.rs` · `follow` for the rectangle; the border and tag would be drawn in `panel.rs` · `panel` |

### World labels

| Part | Target | File under `crates/sim_preview/src/` |
| --- | --- | --- |
| Name tag | The panel fill at 85% opacity, where today it is black at 69%. A 1 px border in the border colour, 3 px corners, body-colour text. The tag then matches the panels. | `panel.rs` · `label` |
| Selected resident | The same tag with a `GOLD` border and heading-colour text, in place of all-gold text. Keep the `GOLD` ring around the figure. | `panel.rs` · `label`, `panel` |
| Tie to the subject | A short 1 px line or a small tail from the tag to the figure's head, so a tag in a crowd points at one resident (r304, matcha-09). | `panel.rs` · `label` |
| Activity | Show the activity as a plain word on a second, smaller line ("resting", not "Rest"). The word list already exists in `observer.rs`. | `panel.rs` · `panel` |
| Caption | "chose: rest at home" stays one short line under the figure at 11 pt. Drop the "chose:" prefix when the name tag is showing, and keep it to six words or fewer. | `why.rs` · `caption`; `panel.rs` · `panel` |
| Places | Island and settlement names in body colour at 13 pt with a small `MINT` dot. Landmarks in secondary colour. Names are plain text with no box when they sit over open sea (r198, r183). | `panel.rs` · `panel` (the island-label block) and `atlas` |
| Under the inspector | Skip any label whose centre is under an open side panel, and shift the follow focus as the [playtest](https://github.com/neaudle/IsleOfTango/blob/7470edc9347255520a3f0d43ef2ff65356c5e709/docs/investigations/playtest-2026-12-18.md#broken) proposed. | `panel.rs` · `panel`; `main.rs` · `control` |

## Open questions for the operator

1. **Dark panels or paper panels?** The references split evenly: dark ground with pale ink (r80, r191, r199) and pale paper with dark ink (r92, r304, r198). The targets keep dark panels because the preview runs through the night and a pale panel would be the brightest thing on screen after dusk. A paper version would use about `#e6e1d2` for the fill and `#1e282e` for the text. Is that wanted, either always or by day only?
2. **A typeface.** Real heading weight needs a second font file, because egui's built-in font has one weight. Core rule 1 allows only free fonts whose licence permits use in the game. Should a later job pick one free family with a regular and a bold weight, or should the built-in font stay?
3. **Icons.** r92 and tanny-01 suggest small pictograms for activities and small portrait icons for residents. Are icons wanted on the top bar and the name tags, or should the preview stay text-only for now?
4. **How much to hide.** The targets move the nine speed buttons, the place buttons and the camera buttons into menus. Is one click more for "50x" or "Lantern Bay" acceptable, given the keys 1 to 9 already set the speed?
5. **Names on by default?** Name tags show only when the Names or Activity overlay is on. Should names show by default at street distance, with the tie line, and hide when zoomed out?
6. **Screens inside the world.** The strongest interface images are props: the consoles in r80, the dashboard in r199 and the terminals in r77. Should the harbour office, the lighthouse and the ferry get screens or notice boards as models, showing the bulletin in the world? That belongs to the kit-models pass, not this one.
