# Resident faces, eyes and noses

This pass opened the 53 references tagged `faces` in the
[catalogue](README.md) and skimmed twelve more full-figure character
images. It compares them with [STYLE-DIRECTION.md](../STYLE-DIRECTION.md),
the Face lines in [CHARACTERS.md](../CHARACTERS.md) and the face code in
`crates/sim_preview/src/figure.rs` and `scene.rs`.

Ratios below are fractions of head width, measured across the head without
ears or loose hair. I estimated them from pixel positions on enlarged
crops, so treat each as good to about one part in five. Colours marked
*(sampled)* are one small patch of an image. Colours marked *(by eye)* are
my estimate. Anything marked *(inferred)* is my reading, not something an
image shows directly.

## What the references show

### Eye whites

**The references reject "no eye whites" as a rule for every resident, and
keep it only for small or simplified figures.** Bright irises on a white
surround are the largest group (r07, r11, matcha-05), and plain dark eyes
the smallest (r138, r183). I counted the tagged images by the kind of eye
they show. The counts are by eye, a few images sit between groups, and
r143 is left out because its face is too small to judge.

| Kind of eye | Images | References |
| --- | ---: | --- |
| Coloured iris with a visible white or pale surround | about 20 | r05, r07, r11, r14, r15, r28, r47, r64, r74, r175, r181, r303, r307, matcha-01, matcha-02, matcha-04, matcha-05, matcha-08, matcha-11, and the taller figure in r04 |
| Coloured eye that fills the socket, no white | about 14 | r01, r02, r06, r16, r25, r37, r40, r136, r164, r174, r225, r249, r250, tanny-01 |
| Dark eye with no white | 6 | r138, r183, r204, r216, r261, and the smaller figure in r04 |
| White disc with a dark dot | 2 | r139, r254 |
| Eyes closed, hidden or too small to see | about 7 | r93, r94, r127, r163, r193, r268, tanny-04 |

- Two of the game's own residents have coloured eyes. One has a pale blue
  or cyan iris on a white surround (matcha-02, matcha-04, matcha-05,
  matcha-11 in magenta). The other has a single cyan swirl or a closed
  teal arc on a dark head (tanny-01, tanny-04).
- The dark eye with no white appears where the figure is small on the
  page or drawn very simply: a sheet of travellers a few centimetres tall
  (r138), a one-head-tall mascot (r183), a dog and a crowd of robots
  beside the main figure (r216). It also appears on real animals and on
  near-realistic paint, where the eye is a dark slit or a dark globe with
  a faint highlight (r204, r261).
- The eye is often the one saturated accent in an otherwise quiet image:
  yellow on blue-grey (r01, r16), purple on dark grey (r11), teal on
  yellow (r74), cyan against tan fur (matcha-02), cyan on dark plating
  (tanny-01).

### Eye size, shape and spacing

- Dark dot eyes are about 0.15 to 0.21 of head width: 0.15 on the smaller
  figure in r04 and on the two-headed traveller in r138, 0.16 on the
  mascot in r183, and 0.21 in r261.
- Eyes with an iris and white are larger, about 0.20 to 0.30 of head
  width (r07, r11, r74, r139).
- Dark eyes are round or a little taller than wide (r183, r04). They are
  never a flat line unless the lid is lowered (r139, r204).
- Eyes are set wide. Centre to centre they span 0.51 of head width in
  r183 and 0.57 in r261, which leaves more than one eye width of plain
  face between them. The same holds in r74 and r11.
- Eyes sit level with the top of the muzzle or just above it, on either
  side of the bridge, never on the muzzle itself (r07, r74, r261, r249,
  matcha-11). In big-headed figures the eye line is about halfway down
  the head (r74, r183).
- Most dark eyes carry one small pale highlight, about a third of the
  eye across, towards the top (r183, r04, r261). The flattest sheet does
  without (r138).
- Dark eye colours are near-black with a slight cast: about `#18213E`
  in r183 *(sampled)*, `#050303` in r04 *(sampled)* and `#2B2D2C` in r261
  *(sampled)*.

### Eyes on dark fur

- No reference leaves a plain dark eye on dark fur. A dark-furred head
  gets a bright iris (r11, r249, r250), a pale patch under the eye (r15,
  and the tan cheek in r04) or pale spots above it (r138).
- The eye in r249 and r250 sits in a band of the darkest fur with a
  bright muzzle directly below. These are photographs of a sculpted head,
  the only three-dimensional faces in the set. *(Inferred:)* a light patch
  touching a dark eye is what lets the eye show on a solid model.

### Noses

- Dog-like, fox-like and bear-like heads carry a near-black nose on the
  tip of the muzzle (r01, r04, r37, r204, r249, r250). The nose in r11 is
  about `#0F0D15` *(sampled)*.
- Cat-like and small soft-faced heads have a pink or dusky nose that is
  lighter than the eyes (r07, r28, r261). The nose in r07 is about
  `#E0B7B3` *(sampled)*. The mascot in r183 has a grey-brown one.
- In the simplest drawings the nose is no wider than one eye (r74, r183,
  r47). On longer muzzles it is one to one and a half eye widths (r04,
  r139, r250).
- Human and near-human faces have no dark nose. It is a small mark in
  skin colour, or left out (r93, r175, r216, r268).

### Muzzle and cheek patches

- A paler muzzle and jaw against darker fur on the crown is the most
  common marking. It appears as cream on orange (r07, r74, matcha-11),
  white on grey and black (r15, r37, r204) and bright teal over a white
  jaw (r250). In r74 the muzzle is about `#FCF4D9` against `#FED978` fur
  *(sampled)*.
- The edge of the pale patch runs just under the eyes, so each eye sits
  on the boundary between dark and light (r07, r74, r15, matcha-11).
- Short cat-like muzzles show two rounded pads with a crease running
  down from the nose (r11, r261). Long muzzles are one tapering form
  with no pads (r01, r37, r138, r204).

### Brows and lids

- Brows and the upper lid carry most of the expression. Thick dark brows
  (r11), two short slanted strokes (r183), a heavy lid line (r07,
  matcha-05, matcha-11) and a brow ridge that shades the eye (r138, r261)
  all change the mood without changing the eye.
- A lowered lid that covers the top half of the eye reads as tired or
  unimpressed at any size (r139, r204, matcha-04).
- Pale spots above the eyes stand in for brows on a dark head (r138).

### Mouths

- At rest the mouth is a short line, or a small curve under the nose
  (r04, r07, r139, r183, r216).
- Open mouths with teeth and tongue belong to loud, expressive portraits
  (r02, r14, r15, r68, r250, matcha-01, matcha-02). *(Inferred:)* they
  are not a resting face for a resident.
- On small figures the mouth is not drawn (r127, r163, r254).

### Three-quarter and side views

- In a three-quarter view the near eye stays whole. The far eye narrows
  to a half or a third of its width and tucks against the bridge of the
  muzzle (r07, r11, r139), or hair covers it (r04, matcha-05).
- In profile one eye, the muzzle line and the nose carry the whole face
  (r01, r06, r15, r37, r249, matcha-02, matcha-11, tanny-04).
- The eye sits on the side of the head at the root of the muzzle, so a
  long muzzle does not cover it when the head turns (r37, r249, r204).

### Faces at small size

- Figures that fill a fifth of the picture height or less have no facial
  features. Head shape, hair and clothing carry them (r127, r268).
- The next step up is two dark dots, or one bright dot (r216, r138).
- At icon size one eye and the outline of the beak or muzzle are the
  whole face (tanny-01, r163).
- A dark dot inside a pale disc stays visible smaller than a dark dot
  alone (r254, r139).
- Among the full figures I skimmed, the eye survives at small size only
  where it is a bright accent (r18, r200, matcha-03, matcha-07,
  matcha-09). In the grey line-up of r308 the smallest figures read by
  ears and muzzle alone.

## Where the preview differs today

The face is built in `crates/sim_preview/src/figure.rs` in `model` and
drawn in `crates/sim_preview/src/scene.rs` in `setup`. The Eyes row in
STYLE-DIRECTION.md still points at `scene.rs` for eye geometry. The sizes
and positions now live in `figure.rs`.

- **Eyes are too small.** `model` gives every kind the same eye,
  30 × 36 × 32 mm. That is 0.15 of head width on the human but 0.09 on
  the otter and fox, 0.10 on the wolf and seal, and 0.08 on the bear. The
  dark-eyed references sit at 0.15 to 0.21.
- **Dark eyes sit on dark fur.** `scene.rs` draws eyes and noses in one
  colour, `ink`, `#191619` (lightness 0.09). The darker body tones in
  `figure.rs::palette` are close to it: bear `#493329` (0.22), otter
  `#604332` (0.29), seal `#464D50` (0.29), wolf `#535556` (0.33) and the
  darkest human skin `#704538` (0.33). Nothing pale touches the eye. The
  pale muzzle parts stop below it.
- **The bear's eyes are close together.** `model` places them at ±65 mm,
  0.33 of head width centre to centre. Every other kind uses a quarter of
  head width each side, which gives 0.50 and matches the references.
- **Eyes are faceted and fully matte.** The eye uses `Shape::Oval`, which
  `setup` draws with the 20-face `oval` mesh (`ico(0)`). The `mat` helper
  in `setup` gives every material a roughness of 0.87, so the eye has no
  highlight.
- **The human has a black nose.** `model` adds a 32 × 45 × 50 mm nose in
  `Slot::Ink` to the human head. The references keep human noses in skin
  colour.
- **Every nose is the same near-black**, including the lynx's. The noses
  are also 2.4 to 3.5 eye widths across on the otter, wolf and bear
  (72, 86 and 104 mm against a 30 mm eye). The references keep them to
  one or one and a half.
- **The paired muzzle pads merge.** On the otter, seal and lynx the two
  105 mm pads sit at ±38 mm and overlap by 29 mm, so no crease shows
  between them.
- **No brows, lids or mouth.** `Feature` has no part for them.
- **Faces cannot be seen at the default framing.** `View::default` in
  `crates/sim_preview/src/main.rs` sets a span of 316 m in a 900 px high
  window, so one metre is 2.85 px. The transform update in `main.rs`
  enlarges a beast-folk figure 3.18 times at that span. The figure is then
  about 15 px tall, the head 3 px wide and the eye 0.27 px. The paired
  muzzle patch is about 1.6 px. At street distance (span 140) the eye is
  0.33 px and the head 3.6 px.
- **Eyes only reach two pixels below a span of about 17 m.** At the 7 m
  span of `--capture-resident --close` the eye is 4.8 px wide.

No capture under `docs/visual/` shows a face. [resident.png](../resident.png)
frames a seated human at a 7 m span from behind and to one side, so only
the back of a plain head shows. In [shopfront.png](../shopfront.png), at a
26 m span, the heads are six to ten pixels wide in the saved image. The
ears show and the eyes do not. [street.png](../street.png) has no resident
in frame. The size figures above come from the code, not from a capture.

## Targets

These are proposed model dimensions before scaling, for the present head
sizes. If the proportions pass changes head size, keep the ratios.

### Eyes

| Preview source | Target |
| --- | --- |
| `crates/sim_preview/src/figure.rs` | In `model`, set eye width to 0.15 of head width: otter 48 mm, wolf 44 mm, fox 48 mm, seal 46 mm, bear 58 mm, lynx 50 mm, beast 45 mm. The human stays at 30 mm. |
| `crates/sim_preview/src/figure.rs` | In `model`, keep eye height at 1.2 times the width (58, 53, 58, 55, 70, 60, 54 and 36 mm in the same order). Set eye depth to half the width, so the eye stands 7 to 14 mm proud of the head. *(Inferred:)* that keeps the far eye visible in a 45° view. |
| `crates/sim_preview/src/figure.rs` | In `model`, place every kind's eyes a quarter of head width each side of the centre line, 0.50 of head width centre to centre. This moves the bear's eyes from ±65 mm to ±98 mm. |
| `crates/sim_preview/src/figure.rs` | In `model`, raise the eye centre from 22 mm to 28 mm above head centre (34 mm on the bear), so the lower edge of the larger eye sits within 6 mm of the top edge of the pale muzzle and does not sink into it. The bear's eyes sit beside the upper muzzle, as its Face line in CHARACTERS.md asks. |
| `crates/sim_preview/src/figure.rs` | In `model`, switch the eye from `Shape::Oval` to `Shape::Dome`, the 80-face mesh, so it reads as round at a 7 m span. |
| `crates/sim_preview/src/scene.rs` | In `setup`, keep the eye colour at `#191619` and keep white eyeball spheres out. Give eyes their own material with a roughness of 0.35 in place of 0.87, so the sun leaves one small highlight. Everything else stays matte. *(Inferred; not tested in the preview.)* |

### Pale patch beside the eye

| Preview source | Target |
| --- | --- |
| `crates/sim_preview/src/figure.rs` | In `model`, add one `Slot::Pale` oval behind each eye on the otter, wolf, seal and bear: 1.6 eye widths wide, 1.5 eye heights tall, on the same centre, standing no more than 3 mm proud of the head. For the otter that is 77 × 87 mm. Its lower edge should run into the pale muzzle so the two read as one marking. |
| `crates/sim_preview/src/figure.rs` | In `palette`, keep the existing pale tones for the patch: otter `#D3B993`, wolf `#CDC5B5`, seal `#BBC1BD`, bear `#AF8863`. Each is at least 0.30 lighter than that kind's darkest body tone. |
| `crates/sim_preview/src/figure.rs` | In `model`, leave the fox (`#B65D32`, lightness 0.45) and lynx (`#AB8059`, 0.51) without the patch. Their fur is already 0.35 or more lighter than the eye. |

### Nose and muzzle

| Preview source | Target |
| --- | --- |
| `crates/sim_preview/src/figure.rs` | In `model`, move the human nose from `Slot::Ink` to `Slot::Body`, and keep its 32 × 45 mm size and 25 mm projection. |
| `crates/sim_preview/src/figure.rs` | In `model`, keep the present nose widths (otter 72 mm, wolf 86 mm, fox 44 mm, seal 65 mm, bear 104 mm, lynx 54 mm). With the larger eyes they fall to between 0.9 and 2.0 eye widths. |
| `crates/sim_preview/src/scene.rs` | In `setup`, keep `#191619` for the otter, wolf, fox, seal and bear noses. Give the lynx a dusky pink nose, about `#7A5350` *(by eye, from r261 and r07)*. This needs a second dark slot beside `Slot::Ink` in `figure.rs`. |
| `crates/sim_preview/src/figure.rs` | In `model`, move the paired muzzle pads on the otter, seal and lynx from ±38 mm to ±46 mm. The overlap drops from 29 mm to 13 mm and leaves a crease under the nose that stands in for a mouth. *(Inferred.)* |

### Brows, mouth and distance

| Preview source | Target |
| --- | --- |
| `crates/sim_preview/src/figure.rs` | In `model`, add no brow, lid or mouth parts for now: 0 new parts. The pale patch above gives dark heads their brow line, and the open questions ask whether moods should move a lid. |
| `crates/sim_preview/src/figure.rs` | In `model`, keep each pale muzzle at least 0.40 of head width across (today 0.44 to 0.58). At the default 316 m span that is 1.2 to 1.6 px, enough for the head to show two tones and so which way it faces. Do not enlarge eyes to chase this framing. An eye would need to be about 0.11 m wide in the model, a third of the head, to cover one pixel. |
| `crates/sim_preview/src/main.rs` | In the capture handling for `--capture-resident`, add a way to frame the chosen resident from the front at a 7 m span, and a second view turned 45° from it. The existing `--close` uses a fixed world direction, so the face shows only by chance. Check both eyes in each view: the far eye should keep at least a third of its width at 45°. |
| `crates/sim_preview/src/figure.rs` | In the test `species_silhouette`, keep the checks for exactly two `Eye` parts in `Slot::Ink`. Give the pale patch its own `Feature` so it does not count as an eye. |

After the change, the wolf is the kind to check first in the 45° view.
Its muzzle block is 127 mm wide and reaches 160 mm in front of the face,
and its eyes sit only 9 mm outside the muzzle's sides. *(Inferred:)* the
muzzle will cover most of the far eye unless the eyes move outward or up.

## Open questions for the operator

1. The references mostly show coloured irises, and both of the game's own
   reference residents have a bright eye (matcha-02, tanny-01). Should
   residents keep plain dark eyes, as these targets assume, or should
   each get an iris colour that shows at close range? A coloured iris
   could stay inside the dark eye and would still add no whites.
2. Is the pale patch beside the eye acceptable on dark-furred kinds? It
   is not an eyeball, but it does put a light shape around the eye. The
   alternative from the references is a bright iris (r11, r249).
3. Humans with the darkest skin tone (`#704538`) have the same low
   contrast between eye and face. The references offer no dark-eyed
   human with dark skin to follow. Should humans be the one kind with
   visible whites?
4. Should mood show on the face at close range, for example a lowered
   lid as in r139 when a resident is tired? That would need a lid part
   and a link from the simulation's mood to the figure.
5. Should the highlight be a small pale dot on the eye, as in r183 and
   r04, in place of the glossier eye material? A dot always shows. A
   glint depends on where the sun is.
6. Faces cannot show at the default 316 m span. Is facing direction from
   the pale muzzle enough there, or should the inspector panel show a
   close portrait of the selected resident?
