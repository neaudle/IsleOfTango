# Preview style direction

Start with one resident. At street distance, the outline should tell us
what kind of animal we see. Up close, we should notice the face first,
then the cut and colour of the clothes. Keep the ground quiet enough for
both to stand out.

## Reference qualities

These are starting points drawn from cosy animal-folk illustration in
general. Each awaits operator confirmation against the private references.

- **Provisional** — Round off the outline. Let cheeks and shoulders flow into soft curves.
- **Provisional** — Give a short body a big head. Aim for 2.5 to 3 head heights from sole to crown, excluding ears.
- **Provisional** — Use small, simple dark eyes without visible whites.
- **Provisional** — Build each figure from a few large shapes. Keep small details sparse.
- **Provisional** — Use warm, slightly muted colours. Save stronger accents for a few places.
- **Provisional** — Keep surfaces matte and shading nearly flat, with just enough shadow to show form.
- **Provisional** — Make species easy to tell apart by ear, muzzle and tail shape alone.
- **Provisional** — Give clothes their own layer of colour, independent of fur.

### Operator notes

_Add observations here. Mark which qualities to keep, change or drop._

## How to draw these qualities

The preview builds shapes in code. See the [visual guide](../VISUAL.md)
and [asset guide](../ASSETS.md). The files below live in
`crates/sim_preview/src/`. These are drawing instructions for future edits.

| Quality | Where and how to draw it |
| --- | --- |
| Soft outline | In `scene.rs`, find the beast-folk figures in the scene builder `setup`. Overlap rounded balls made of triangles (ico spheres) for cheeks and use capsules for limbs. Keep cuboid corners inside the coat outline. |
| Proportions | In the same figure block, measure the head from chin to crown. Allow another 1.5 to 2 of those lengths for the torso and legs together. |
| Eyes | In `scene.rs`, set two small dark, flattened spheres just above the muzzle. Check that both still read as dots in a three-quarter view. |
| Large shapes | In `scene.rs`, give the torso one clear mass. In `terrain.rs`, group ground colour into broad patches. Check scenery in `cc0.rs` and `kenney.rs` for clusters of small parts that compete with faces. |
| Colour | In `style.rs`, use `CHROMA` to control colour intensity and `CONTRAST` for light and dark separation. Choose subdued base colours in the paint palette `PAINT`. Check how the scene lighting in `mood` affects them at dusk. |
| Matte shading | Keep highlights broad and faint on figures in `scene.rs`, ground in `terrain.rs` and props in `cc0.rs` and `kenney.rs`. Use the lighting in `style.rs` to keep shadowed faces readable. |
| Species | In `scene.rs`, vary ear width and tilt, muzzle length and tail curve. Use cones for taper, capsules for blunt tips and a small generated mesh for a bent ear or swept tail. Test the outline in one solid colour. |
| Clothes | In `scene.rs`, draw a separate garment over the torso. Body tones come from `figure.rs::palette` (the hex lists in CHARACTERS.md), never from the cloth colours `COATS` in `style.rs`; the test `body_and_clothing` checks this. Check that the collar stays visible against both pale and dark fur. |

## Palette decision

The [visual guide](../VISUAL.md) takes precedence over the header in
`style.rs`. Use muted, weathered colours, including a softened teal sea.
The header calls for saturated teal, which would draw the eye away from
residents across much of the frame. A later code change will update it.

## Playtest proposals

The numbers follow [the playtest questions](../investigations/playtest-2026-12-18.md#needs-the-style-folder).

1. **Proposed** — Use muted, weathered colours. They fit the visual guide and give warm faces room to stand out.
