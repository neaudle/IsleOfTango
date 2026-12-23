# Preview style direction

Start with one resident. At street distance, the outline should tell us
what kind of animal we see. Up close, we should notice the face first,
then the cut and colour of the clothes. Keep the ground quiet enough for
both to stand out.

## Art direction: expressive, atmospheric, particular

The island should feel beautiful and inhabited even with every label hidden. Human-scale gestures, expressive creature silhouettes, well-made useful objects and warmly lit everyday rooms contrast with enormous ridges, weather, worn coastal machinery and quiet stretches worth exploring. Look for deliberate Japanese illustration and graphic-design qualities: expressive shape, strong composition, focal color, appealing character acting, restrained detail, and attractive, legible signs and interfaces. That is a family of possibilities, not a demand for generic anime or a change of setting. The geography and architecture still belong to this particular Aleutian-inspired island.

A resident is recognizable by weight, posture, movement and personal style as much as color. Shape the ears, muzzle, eyelids, hair, paws, hips and tails as a coherent body. Let some tails be enormous, substantial and expressive, arising naturally from posture and anatomy; use varied lengths, stances and species rather than one template. A rounded triangular reptilian section may have a broad underside with a slight inward curve and soft lower corners, tapering naturally. For real model details see the [cast](cast/README.md). Quiet physical contact, rest, tools held correctly and different ways of taking up space make a person feel present. Named Icons retain their distinct designed mechanical bodies.

The technical targets below document prior choices, in some cases the old fallback figures and captures. They are useful comparisons, not mandatory ratios, color caps, camera settings or mesh limits. Prefer a stronger, legible result supported by the references and actual play over obeying a stale number.

## Reference qualities

The [20 topic passes](style/README.md#topic-files) set these targets for new work.

- **Confirmed** — Round the [cheeks and shoulders](style/proportions.md). Keep pointed ears sharp.
- **Changed** — Aim for [5.5 head heights](style/proportions.md) from sole to crown for an organic adult. Exclude ears, ornaments and loose hair.
- **Changed** — Use [dark eyes](style/faces.md) on simple figures. Up close, allow coloured irises and visible whites. Give dark eyes a pale patch where they would disappear into fur.
- **Confirmed** — Use [six large shapes](style/proportions.md) for the head, trunk and four limbs. A visible tail makes seven. Keep small details sparse.
- **Changed** — Keep [land, sea and sky muted](style/palette.md). Let clothing, paint and warm window light carry the strongest colours.
- **Changed** — Keep [matte surfaces](style/shading.md) and two broad tones with a soft transition on curves. Let the eyes catch a small highlight. Draw no outlines.
- **Changed** — Give each [species](style/species.md) one distinctive shape at a distance, such as a bear's broad shoulders or a fox's sweeping brush. Ears and muzzle help closer in.
- **Confirmed** — Give [clothes](style/clothing.md) their own layer of colour, independent of [fur and skin](style/fur-and-skin.md).

### Operator notes

_Add observations here. Mark which qualities to keep, change or drop._

## How to draw these qualities

Use these targets for new models and future changes to the fallback figures
in `crates/sim_preview/src/`. The [character sheet](CHARACTERS.md) describes
the fallback shapes. Keep the [Icons](cast/README.md) as designed.

| Quality | Where and how to draw it |
| --- | --- |
| Proportions | In `figure.rs::model`, allow 309 mm from chin to crown on a 1.70 m adult. That leaves 4.5 head heights below the chin (1.391 m). Keep species differences in width. |
| Silhouette | Join the torso into one curve from collar to hip. Round limbs in `scene.rs` and keep the tail clear of the hem. Check each figure in solid colour from the front, at 45° and from above. |
| Eyes | In `figure.rs`, make each simple eye 15% of head width, with centres half a head width apart just above the muzzle. At 45°, check that at least a third of the far eye shows. |
| Clothes | Choose the cut per resident in `figure.rs`. Keep the body tone from `figure.rs::palette` fixed. Choose a dye from `style.rs::COATS` at least 0.10 away in Oklab colour distance. Leave a strip of throat visible above the collar. |
| Light | In `style.rs::mood`, aim for the shaded side of a face to retain 65–75% of its sunlit lightness at clear noon. Check the same face at night against its collar. |
| Surroundings | Keep broad patches underfoot in `terrain.rs`. In [cutaway rooms](style/interiors.md), group small objects away from hands. With labels off, look for the resident first, then the cup or tool they are using. |

## Palette decision

Keep `CHROMA` and `CONTRAST` at 1.0. Build the [palette](style/palette.md)
into the materials. Against olive heath and grey rock, separate dark roofs,
mid-tone walls and pale trim by lightness (r97, r240). At street distance
use at most three accent hues. Let residents and lit windows stand out.
Repeat their colours sparingly on paint and signs.

Use [slate water](style/sea-and-shore.md) across the bay and harbour
(r101, r240, r266). Keep teal `0x3d6a6a` in shallow coves and over shelves,
with patches of grey-olive seabed `0x50594f` showing through. Fade to slate
`0x2c4a5e` by 20 m depth. Break the off-white wash `0xd9e2e1` into short
arcs along wet shingle and leave gaps at rocks. Use `0x4c8782` for fresh water.

## Answers from the references

Use these as art targets when making or reviewing changes. They describe the intended look, not what the current build already does. For live work and priorities, check Programs.

1. [Saturation](style/palette.md) — Keep the landscape muted and weathered. Use clear colour on small areas of paint, dyed cloth and lamps. Leave the global grade at 1.0.
2. [Ground](style/ground.md) — Paint broad patches with ragged edges and faint, directional procedural grain. Retire the optional photographic grass in `cc0.rs`.
3. [Kit models](style/kit-models.md) — Shape chunky props for the island with one to three telling details. Reuse a fitting kit shape only after giving it the island's colours and matte finish.
4. [Houses](style/houses.md) — Clad simple rectangular houses in painted or weathered boards with pale trim. Pitch gable roofs at 35° on homes and 25° on public buildings. Pair painted walls with neutral roofs. Avoid red on red. Limit cream rows to three homes and give at least one a rust or red roof.
5. [Harbour](style/harbour.md) — Build a small timber fishing landing with a 4 m wide pier, 4.5 × 1.6 m rowing boats and 7 × 2.4 m open fishing boats. Use one hand derrick with a 4 m mast and 4.5 m boom. Leave out industrial cranes and containers.
6. [Vegetation](style/vegetation.md) — Keep ridges treeless. Group low crowberry and grass tussocks around basalt, with a few flowers in summer.
7. [Night](style/night.md) — Keep unlit heath at about 40% of noon lightness. Light windows where someone is awake and staying put. Allow one street lamp per group of doors or junction, at least 60 m apart. Show soft pools that reveal the gravel.
8. [Weather](style/weather.md) — Flatten the light and darken wet ground before adding faint slanting rain. Show sparse round flakes over patchy blue-grey snow and capped roofs. Avoid sheets and keep precipitation dimmer than lamps.
9. [Camera](style/camera.md) — Open on a doorway and its approach in orthographic view, looking down 25° from horizontal with a 20 m vertical span. A standing adult fills about 7.7% of the height.
10. [Residents](style/proportions.md) — Give adults a single torso, rounded limbs and a distinct [species silhouette](style/species.md). Put the identity colour across the [outer garment](style/clothing.md). Keep fur and cloth matte. Coats never glow.
11. [Roads](style/roads.md) — Lay 4 m of grey-brown gravel (`#9a8f7c` new to `#7f776a` worn) with a 0.6 m verge on each side. Keep earth trails 0.5–1.2 m wide. Run poles only to serve buildings and light only door groups and junctions.
12. [Interface](style/ui.md) — No reference shows in-game panels. Use flat charcoal panels (`#1e282e`), pale text (`#d9d7cc`) and gold for selection. Keep the built-in type at 13 pt with 16 pt headings, short labels and one row of grouped controls.
