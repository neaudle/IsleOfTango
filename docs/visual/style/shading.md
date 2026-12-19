# Materials, shading and edges

This pass opened the 97 references tagged `shading` in the
[catalogue](README.md) and skimmed the other 214 usable images at small
size. It compares them with the matte rule in [VISUAL.md](../../VISUAL.md)
(roughness 0.87 to 0.95), the matte-shading quality in
[STYLE-DIRECTION.md](../STYLE-DIRECTION.md) and the material and light
settings in `crates/sim_preview/src/style.rs`, `scene.rs`, `figure.rs` and
`terrain.rs`.

Some words used below:

- **Roughness** is the material setting that spreads a highlight out. At
  1.0 a surface has no visible highlight. Near 0 it is a mirror.
- **Lit tone** and **shadow tone** are the colours of one surface where
  the light reaches it and where it does not.
- **Shadow depth** is the lightness of the shadow tone divided by the
  lightness of the lit tone, with lightness taken as the L of HLS, from 0
  to 1. A depth of 0.70 means the shadow keeps 70% of the lit lightness.
- **Form shadow** is the dark side of an object. **Cast shadow** is the
  shadow an object throws on something else.
- **Fill** is the light that reaches shadows. In the preview it is the
  scene-wide ambient light.

Colours marked *(sampled)* are the average of one small patch that I
picked from a reduced view of the image. The patch can miss by a few
pixels, so treat each as good to about one part in five. Statements marked
*(by eye)* are my estimate. Anything marked *(inferred)* is my reading,
not something an image shows directly. No setting in this file has been
tried in the preview.

## What the references show

### Matte or glossy

- **Fur, cloth, wood, plaster and ground are matte.** They carry no
  highlight at all, only a lit tone and a shadow tone (r04, r13, r14,
  r18, r82, r138, r139, matcha-03, matcha-07).
- The clearest photograph of a matte surface is a red fabric chair. Its
  brightest patch is `#b63d2c` and its mid tone is `#7f2510` *(sampled)*.
  That is about 1.5 times the lightness, the same hue, and no white spot
  (r152). A matte grey motorbike and a black card sculpture show the same
  broad, faint highlight (r38, r222).
- The two 3D images closest to a village view are matte as well: a
  shingle house on a grass mound and a storybook mill among autumn trees
  (r137, r270).
- **Gloss appears only on small, hard things.** Eyes carry one small pale
  dot (r07, r11, r47). So do horns, claws and nails (r06, r17, matcha-09),
  strands of hair (matcha-11) and a few white dots on a body drawn in two
  flat colours (r163).
- Larger glossy surfaces are wet ground, water, glass and vehicle paint
  (r71, r115, r280, r52, r108, r302). None of them is a resident.
- Fully glossy figures exist but are outliers: a toy-like armoured runner
  and a scaly dragon with crisp highlights across the body (r08, r17).
  The catalogue already lists both as saturation outliers.

### Flat or soft shading

- **The largest group of character images uses two tones per surface:**
  one fill and one shadow, with a hard or slightly soft boundary (r04,
  r11, r14, r18, r64, r82, r163, r193, r218, r227, matcha-04, tanny-03).
- A smaller group uses soft gradients with no clear boundary (r07, r25,
  r47, r94, r261).
- A few use no shading at all, only flat fills (r74, r254, tanny-04,
  matcha-05).
- Hatching or ink texture stands in for shadow in print-like images
  (r15, r203, r210, r230). A 3D preview cannot copy that cheaply
  *(inferred)*.
- **Form shadows are shallow.** The shadow depths I sampled sit between
  about 0.6 and 0.85 (r16, r25, r68, r127, matcha-10):

  | Surface | Lit tone | Shadow tone | Depth | Reference |
  | --- | --- | --- | ---: | --- |
  | Orange hooded top | `#e4a11a` | `#7c3927` | 0.64 | r68 |
  | Red gate post | `#ba6149` | `#6d353b` | 0.63 | r127 |
  | White fur | `#f7f7f7` | `#838f9a` | 0.58 | r16 |
  | Grey jacket at dusk | `#757178` | `#4d5055` | 0.70 | matcha-10 |
  | Cream belly scales | `#d3cbc4` | `#b1a0a0` | 0.83 | r25 |

- Buildings are shaded one flat tone per face, with the change at the
  corner. This holds in a village photograph (r97) and in painted and
  drawn buildings (r167, r168, r178).
- Faceted bodies shaded plane by plane also appear on characters, so a
  low-polygon figure is not off-style in itself (r96, r193, tanny-03).

### Highlight size and strength

- Where a highlight exists it is small and hard-edged: a dot or a short
  stroke, not a wide sheen (r11, r17, r163, matcha-11).
- On dark hard surfaces the highlight is replaced by a thin coloured rim
  along the edge that faces the light: mint on dark plating (tanny-02,
  tanny-03), warm orange on fur and cloth (r68, r216, matcha-10).
- Broad highlights on matte surfaces stay within about 1.5 times the mid
  tone and keep the hue of the surface (r152, r38).

### Shadow colour

- **Shadows are tinted, never neutral grey or black** (r16, r68, r73,
  r121, r163). The points below give the colours.
- On pale or grey surfaces the shadow turns blue-grey to violet-grey.
  White fur shades to `#838f9a` (r16). Sunlit pavement at `#867f8e`
  shades to `#6e6b77`, and to `#424249` in the deepest part (r121). A
  grey jacket shades to `#4d5055` (matcha-10). The hues run from about
  210 to 255 degrees and the saturation stays low, about 0.05 to 0.10
  *(all sampled)*.
- Snow shadows are blue (r73, r287).
- On saturated warm surfaces the shadow moves toward red or violet and
  stays saturated, not toward grey. The orange top moves from hue 40 to
  hue 13 (r68). The red post moves from hue 13 to hue 354 (r127)
  *(sampled)*.
- One image pushes this to the limit: a pink body whose whole shadow is
  one saturated blue shape (r163).
- At low sun the cast shadows get a warm orange edge (r126, r131).
- **Cast shadows on the ground are soft and moderate in the calm daylight
  scenes, and deep only in hard low sun.** The pavement shadow keeps 0.83
  of the lit lightness, 0.51 at its darkest (r121). A sunset road keeps
  about 0.88 (r126). Hard side light on pale ground drops to about 0.24
  (r127, r131).
- Overcast scenes have no cast shadows at all (r56, r160, r266).

### Outlines and edge lines

- **Close-up character art mostly has a drawn line.** It ranges from a
  thick even black line (r11, r74, r227, matcha-03, matcha-07) through a
  thin even line (r14, r64, r218) to a scratchy line of changing width
  (r01, r18, matcha-02).
- The line is often not black. It takes the colour of the fill next to it
  (r05, matcha-05), turns mint on a dark body (tanny-04) or becomes a
  white sticker border around the whole figure (r138, r211).
- **Images that show a figure inside a place have no outline.** The
  figure separates from the ground by value, by a rim of light or by a
  colour accent (r113, r121, r127, r128, r133, r168, r255, r267).
- Small figures in wide views use a thin soft line or none (r209, r216).
- The two 3D references nearest to a village view have no outlines
  (r137, r270).
- Painterly portraits drop the line, or nearly, and let the edge go
  soft (r261, r55, r183).

### Faces in shadow

- **The face stays the lightest or most contrasting part of the figure,
  even in poor light.** A hooded head in low light keeps a pale muzzle
  and visible eyes against a near-black hood (r261). A figure at dusk
  keeps a pale face at `#e6c3ad` above a jacket at `#757178` *(sampled)*
  (matcha-10).
- A face in open shade stays readable. Of two figures facing each other
  across a line of sunlight, the shaded face is about 0.7 as light as
  the sunlit one *(sampled from very small faces, so a rough figure)*
  (r127).
- At night the figures keep their own colours with a blue cast. They do
  not drop to black, and the face stays the palest part (r28, r216).
- Shadows from hair, hoods and hats fall on the brow and stop above the
  eyes *(by eye)* (r261, r11, r13).
- Full silhouettes do appear, always against a bright sky at sunset or
  dusk, and always with the figure seen from behind or far away (r10,
  r117, r120, r126). They are a mood device, not the normal case.

## Where the preview differs today

- **One roughness for every figure, building and prop part, and it is
  the low end of the matte range.** The `mat` closure in
  `scene.rs::setup` builds one material per colour with
  `perceptual_roughness: 0.87`. Fur, cloth, eyes, walls and roofs all
  share it. The references keep fur and cloth fully matte and put a
  small highlight on the eyes only. [faces.md](faces.md) already notes
  the matte eyes.
- **Roughness outside the documented range in a few places.** Island
  roads use 1.0 (`terrain.rs::build_roads`) and scattered plants use 0.96
  (`flora.rs::scatter`). The ground uses 0.92 (`terrain.rs::build`).
  These are harmless and matte, but VISUAL.md states 0.87 to 0.95.
- **The strength of the highlight is never set.** No matte material sets
  `reflectance`, so each uses Bevy's default of 0.5. That is the value
  for ordinary plastic. With a low winter sun it can add a pale sheen to
  cloth and ground at shallow angles *(inferred from the settings; I did
  not find a clear example in a capture)*.
- **Form shadows are about twice as deep as in the references.** In
  [resident.png](../resident.png) the sunlit coat is `#d3694a` and its
  shaded side is `#5a2f24`, a depth of 0.45. The head goes from `#aa7051`
  to `#513e32`, a depth of 0.53. In [house.png](../house.png) the two
  roof slopes are `#934133` and `#4c241f`, a depth of 0.54. The
  references sit at 0.6 to 0.85. The cause is the balance in
  `style.rs::mood`: the sun is `day * 8600.` lux and the fill is
  `330. - 60. * day`, which is 270 at midday.
- **Shadows keep the hue of the surface.** In resident.png the coat
  moves from hue 14 to hue 12 between light and shadow. The references
  move a warm cloth by 20 to 30 degrees toward red or violet (r68,
  r127). The midday fill colour in `style.rs::mood` is `0xb4c8f6`, a
  pale blue at hue 222. That hue matches the references, but the fill
  is too weak beside the sun for its colour to show.
- **No capture shows the new ground shadows.** The ground used to refuse
  shadows. That was fixed after every capture under `docs/visual/` was
  taken, so [street.png](../street.png) and house.png still show houses
  with no shadow on the ground. The colour and depth of the cast shadows
  on the ground are therefore unverified.
- **Some things still take or give no shadow.** Island roads are spawned
  with `NotShadowReceiver` in `terrain.rs::build_roads`, so a house
  shadow would stop at the road edge. Utility poles and quay props are
  spawned with `NotShadowCaster` and `NotShadowReceiver` (`infra.rs::build`,
  `props.rs::build`). street.png shows the poles without shadows.
- **A shaded head leaves little room for the eyes.** The shaded head in
  resident.png has a lightness of 0.26. The eye colour `0x191619` in
  `scene.rs::setup` has a lightness of about 0.09. On the darker body
  tones from `figure.rs::palette` the gap is smaller still *(inferred;
  no capture shows a face from the front)*.
- **No outlines.** The preview draws none, and neither `scene.rs` nor
  `figure.rs` has an edge pass. This matches the references that show a
  figure inside a place.
- **The starting light values are never seen.** `scene.rs::setup` creates
  the ambient light at `0xe3f1ff` and 310, and the sun at 6100 lux.
  `scene.rs::atmosphere` replaces all three from `style.rs::mood` on the
  first frame. A change to the starting values alone would have no
  effect.
- **Night.** [night.png](../night.png) shows the village from far away
  in rain. Residents are a few pixels tall, so it says nothing about
  faces at night. The night fill is `0x6f84d0` at 330 in
  `style.rs::mood`.

## Targets

Every value below is a starting point to tune on same-camera captures.
None has been tried.

### Outlines: no

Do not add drawn outlines, in any file. The preview shows residents
inside a place, and the references that do the same have no line (r113,
r121, r127, r128, r168, r255, r137, r270). The drawn lines in the
close-up art disagree with each other in weight and colour (r11 against
r14 against r05), so no single line would match them. Edges should read
through value and the rim described below.

### Roughness: 0.87 to 0.95 stays, with a split

| File | Target |
| --- | --- |
| `crates/sim_preview/src/scene.rs` | In `setup`, split the `mat` closure in two. Fur, skin and cloth (the `Body`, `Pale`, `Coat` and `Cloth` slots) get a roughness of 0.95. Walls, roofs, timber and other kit parts keep 0.87 to 0.90. Both sit inside the 0.87 to 0.95 range, which the matte references support (r152, r38, r13, r04, matcha-03). |
| `crates/sim_preview/src/scene.rs` | In the same closures, set `reflectance` to 0.25 on fur, skin and cloth and 0.35 on kit parts, in place of the default 0.5. This halves the highlight or better, toward the faint highlight of r152 and the absent one of r04 and r14. *(Inferred; the numbers come from the material model, not from an image.)* |
| `crates/sim_preview/src/scene.rs` | Glossy accents stay small. Eyes get the 0.35 that [faces.md](faces.md) proposes (r07, r11, r47). Noses, horns and claws may go to 0.5 (r06, r17). Nothing else on a resident drops below 0.87. |
| `crates/sim_preview/src/terrain.rs` | In `build`, keep the ground at 0.92 and set `reflectance` to 0.25, so low sun leaves no sheen on heath (r137, r157, r264). In `build_roads`, 1.0 can stay. |
| `crates/sim_preview/src/figure.rs` | No change. It holds shapes and body tones, not materials. If a later change adds a material hint per slot, the matte and accent split above belongs there. |

Water, streams and lamp glass keep their own low roughness. They are the
large glossy surfaces the references allow (r71, r115, r280).

### Shading: soft, shallow, two tones

Keep standard lighting. Do not add a stepped toon shader in this pass.
On rounded parts it gives a lit side and a shadow side with a soft
boundary (r07, r25, r47). On cuboid buildings it gives one flat tone per
face (r97, r167, r178). The change needed is depth.

| File | Target |
| --- | --- |
| `crates/sim_preview/src/style.rs` | In `mood`, make form shadows in clear midday light keep 0.65 to 0.75 of the lit lightness, in place of 0.45 to 0.54 today (r68, r127, matcha-10, r25). A first try: a `fill_brightness` of about 520 at full day in place of 270, and `sun_lux` of `day * 7000.` in place of `day * 8600.`, so sunlit surfaces stay about as bright as now. *(Inferred from the three captures named above; tune on resident.png and house.png.)* |
| `crates/sim_preview/src/style.rs` | In `mood`, keep rain and fog flatter than clear weather, as now. Overcast references have no cast shadows (r56, r160, r266), and `Mood::shadows` is already off in fog. |
| `crates/sim_preview/src/style.rs` | Leave `CONTRAST` at 1.0. Shadow depth belongs to the light, not to the colour grade. |

### Highlight strength

On fur, cloth, walls and ground, the brightest point of a surface in
clear midday light should be no more than about 1.15 times the lightness
of its lit tone, with no white spot. The matte photograph allows 1.5
(r152), but the character art shows none (r04, r13, r14), so the target
sits near the low end *(inferred)*. The `reflectance` values above in
`scene.rs` and `terrain.rs` are the means. Check it on a pale coat
(`0xdcd3c0` in `style.rs::COATS`) at 13:00.

### Shadow tint

| File | Target |
| --- | --- |
| `crates/sim_preview/src/style.rs` | In `mood`, keep the midday fill colour at `#b4c8f6`. Its hue of 222 lies inside the 210 to 255 range of the sampled shadows (r16, r121, r73, matcha-10). My samples are too rough to justify moving it. |
| `crates/sim_preview/src/style.rs` | With the stronger fill, a cream pavement (`0xb5aa91` in `scene.rs::build_roads`) in a house shadow should land near `#6e6b77`, a violet-grey, and never a neutral grey or a brown (r121). A white wall in shade should land near `#838f9a` (r16). Use these two as the check colours on a capture. |
| `crates/sim_preview/src/style.rs` | In `mood`, keep the low-sun fill moving toward `#c7a4d8` as now. It gives the violet shadows of the sunset references (r126, r192, r255). |
| `crates/sim_preview/src/terrain.rs` | In `build_roads`, remove `NotShadowReceiver` from the road ribbons, so a house shadow crosses the road without a break (r121, r126). First check that this was not added to hide a flicker where road and ground overlap. |
| `crates/sim_preview/src/scene.rs` | In `setup`, cast shadows on the ground at street distance should have a soft edge of roughly 0.3 to 0.5 m and keep 0.55 to 0.80 of the lit ground lightness (r121, r126). If the edge looks stepped, lower `first_cascade_far_bound` from 80 or set a softer shadow filter on the camera. *(Inferred; no capture shows these shadows yet.)* |

### Rim, in place of a line

| File | Target |
| --- | --- |
| `crates/sim_preview/src/style.rs` | The cool fill already lights the edge that faces away from the sun. With the stronger fill above, a dark coat should show a slightly lighter, cooler edge against a dark wall, like the mint rim on dark plating (tanny-02, tanny-03). Add no separate rim light yet. Judge on a capture first. |

### Faces in shadow

| File | Target |
| --- | --- |
| `crates/sim_preview/src/style.rs` | In `mood`, a head in shade in clear daylight keeps at least 0.65 of its sunlit lightness (r127, r261). The fill change above should give this. |
| `crates/sim_preview/src/style.rs` | In `mood`, at night a pale face stays lighter than the coat below it (r28, r216, matcha-10). Check with a front close-up at 22:00. Raise the night `fill_brightness` above 330 only if the face is lost. |
| `crates/sim_preview/src/scene.rs` | In `setup`, keep the eye ink `0x191619` at least 0.15 of lightness darker than the shaded head around it. Where a dark body tone breaks that, use the pale patch beside the eye that [faces.md](faces.md) proposes. Do not lighten the eye. |
| `crates/sim_preview/src/figure.rs` | In `model`, keep brow, hood and hat parts from covering the eyes when seen from the preview's camera height, so their shadow stops above the eye (r261, r11, r13). *(Inferred; check on a front close-up.)* |

### Captures to take with any of these changes

A front close-up of one resident at 13:00 and at 22:00, house.png and
street.png again from the same camera, and the seed 42 roads and
portals. Tests do not cover the lighting, so the captures are the check.

## Open questions for the operator

1. **Is "no outlines" right for close-ups too?** The target is no line
   anywhere. Most close-up character art in the set has one (r11, r14,
   r64, matcha-03). If the front close-up of a resident should carry a
   line, it needs its own shader work, and a choice of weight and colour:
   thick black (r11, r74), thin and even (r14, r64) or the colour of the
   fill (r05, matcha-05).
2. **Soft shading or a hard two-tone step?** The largest group of
   character references uses a hard boundary between fill and shadow
   (r04, r14, r163, r218). The target keeps the soft boundary that
   standard lighting gives, because it needs no custom shader. Is a
   stepped shader wanted later for residents only?
3. **How deep may shadows go on a clear day?** The target of 0.65 to
   0.75 follows the calm references (r68, r121, matcha-10). It gives up
   the hard, dramatic light of r127 and r131. Should low winter sun keep
   some of that drama, with deep shadows only near sunrise and sunset?
4. **Should warm cloth shift hue in shadow?** The references move an
   orange top toward red in shade (r68). The preview cannot do that with
   light alone unless the fill becomes a stronger violet, which would
   also tint pale walls more. Is the plain blue-grey shadow enough?
5. **Glossy accents beyond the eyes.** Are small highlights on noses,
   horns and claws wanted (r06, r17), or should the eye be the only
   glossy point on a resident?
6. **Shadows from small things.** Poles and quay props cast no shadow
   today. Thin pole shadows would add many lines to the ground at low
   sun, against the "quiet ground" aim in STYLE-DIRECTION.md. Leave them
   off?
7. **Faceted or smooth bodies?** Heads and bodies are low-polygon balls,
   so the shadow boundary shows facets up close (resident.png). Some
   references shade plane by plane on purpose (r96, r193, tanny-03), and
   others are smooth (r47, r07). Which is wanted for close-ups?
8. **Was the right evidence used?** The shadow numbers come from about
   twenty patches in ten images, and the preview numbers from three
   captures taken before the ground received shadows. Fresh captures
   could move the fill target. If one image should set the shading above
   the others, name it and this file should be redone around it.
9. **VISUAL.md wording.** If the split above is accepted, the matte line
   in VISUAL.md should say that roads and plants may reach 1.0 and that
   eyes are the named exception. That is a later docs job.
