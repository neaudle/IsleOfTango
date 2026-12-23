# Resident character design sheet

Follow the body key resolved by the simulation from a resident's authored
body or biological family. For character design, species changes appearance only. It
never implies personality, job or social role. Any resident can wear any
of the clothing cuts below. See [the original brief, §1.3](https://github.com/neaudle/IsleOfTango/blob/38b843948cfbdc11b8a935e4b52c2b28e53d654c/docs/BRIEF.md) and
[style direction](STYLE-DIRECTION.md).

Keep fur and skin tied to an individual design; a clear cloth accent is useful, not mandatory. The round neck ruff and hornless heads below describe fallback figures, not rules for new models. The [style direction](STYLE-DIRECTION.md) describes the broader artistic goal: distinctive, expressive bodies of varied proportions and posture, including large, weight-bearing tails where appropriate. The [cast](cast/README.md) documents actual modeled bodies and should take precedence for those designs.

Wolves, foxes, lynxes and two of the Icons now have modelled designs,
described in [cast/README.md](cast/README.md). Where that page and this
sheet differ, the modelled design is following its references: Tanny
keeps a crest and the dragon keeps horns, and ears and tails are larger
than the figures below.

## Reading the shapes

These are proposed drawing dimensions in metres. For a 1.70 m adult,
measure from sole to crown, excluding ears. A ratio of 1:5 means one
head height to five heights below the chin. Head dimensions give width
then height. Torso widths are across the shoulders. Round the edges of
blocks, use tapered capsules for limbs and keep fingers in a single mass
with a separate thumb. Measure muzzle projection from the face and tail
length along the curve from the rump.

Use matte surfaces and broad patches of lighter fur. The fallback figures
use simple dark eyes. For new close-up models, follow the
[face guide](style/faces.md) for iris colour and visible whites. At the
default 300 m preview framing, check each **far read** in silhouette from above
and slightly to one side. These are design targets, not verified captures.
Keep the defining outline clear of sleeves, hems and ground shadows.

### Preview approximations

The preview uses the dimensions below before camera and body scaling.
It omits human ears to keep the crown clear. Low-detail ellipsoids stand
in for the head outlines, including the bear block and canine wedges.
Two overlapping ovals form the coat. Sleeves and legs still use blocks.
Paw lengths refer to hands. Feet share a flattened oval shape. Only the
human and seal have separate thumbs. The wolf muzzle is a blunt block.
Small noses use ovals or inverted cones without sculpted dips. The seal
has no ear marks. Tail lengths are approximate where overlapping ovals
form bends or enter the coat. Each resident's body and head take one
natural tone from their kind's list below (`figure.rs::palette`, chosen
by the founder ID on the inherited line, or their own ID for a founder),
with the lightest listed tone on muzzle and cheeks.
Bodies are smooth flat-shaded shapes with no fur geometry or texture.
The identity colour (`style.rs::COATS`) sits only on cloth: the coat or
smock over the torso and sleeves, or the seal's scarf. Trousers are
plain undyed cloth. Nothing on the figure glows; only the activity disc
underneath does. Finer clothing cuts and markings remain design targets.

## 0000 · Human

- **Shape** — 1:5.5. A 0.20 × 0.26 egg above a 0.44 wide gently tapered
  torso. Two 0.06 oval ears sit flat halfway down the sides. No muzzle
  or tail (both 0 m). Use 0.18 long flattened hands with visible thumbs.
- **Skin** — Choose a base such as `#704538`, `#AE7351` or `#E2B18B`.
- **Face** — Small dark eyes under the brow and a short wedge nose
  projecting 0.025. Keep the chin distinct from the neck.
- **Cloth** — A coat hangs straight from the shoulders to mid-thigh.
  Carry the identity colour across the back and both front panels.
- **Far read** — A narrow upright oval crown clear above the collar.

## 0001 · Engineered otter

- **Shape** — 1:5. A 0.32 × 0.28 flattened ball on a 0.40 wide long
  capsule torso. Sink two 0.06 round ears low into the rear sides.
  Project a paired cushion muzzle 0.07. Sweep a 0.78 tapering tail
  back from a 0.17 thick root. Flatten the 0.15 long webbed paws.
- **Fur** — River brown `#604332`, warm flank `#896347`, oat chin `#D3B993`.
- **Face** — Place small dark eyes just above the pale muzzle and a
  broad dark oval nose across the join between its two halves.
- **Cloth** — Wrap a smock close to the ribs. Give the identity-coloured
  back a short split above the thick tail root.
- **Far read** — A long low tail narrowing smoothly to a point.

## 0002 · Engineered wolf

- **Shape** — 1:5. A 0.29 × 0.28 wedge on a 0.48 wide inverted
  trapezoid chest. Set two upright 0.13 triangular ears over the outer
  brows. Extend a blunt wedge muzzle 0.16. Hang a 0.62 long brush,
  0.15 thick at the root and 0.19 at the middle, in a shallow outward
  bend. Use 0.17 long blocky paws.
- **Fur** — Slate `#535556`, grey `#89877F`, pale jaw `#CDC5B5`.
- **Face** — Set small dark eyes on either side of the bridge and cap
  the muzzle with a dark rounded rectangular nose.
- **Cloth** — A coat follows the broad chest and narrows at the hip.
  Use the identity colour across its shoulder yoke and sleeves.
- **Far read** — The long blunt snout projecting beyond the chest.

## 0003 · Engineered fox

- **Shape** — 1:5. A 0.32 × 0.28 cheek wedge above a 0.36 wide slim
  torso. Flare two 0.18 tall triangular ears out from the crown corners.
  Taper the muzzle over 0.11. Curve a 0.82 long spindle tail sideways,
  swelling to 0.27 through the middle. Use narrow 0.14 long paws.
- **Fur** — Russet `#B4703F`, dark legs `#50382E`, cream tip `#E9D7B7`.
  The preview still uses `#B65D32` for the fox body in daylight and under street lamps.
- **Face** — Small dark eyes sit wide over the narrowing cheeks.
  Finish the muzzle with a small triangular dark nose.
- **Cloth** — End the smock at the hip above the brush. Keep the whole
  upper back in the resident's identity colour.
- **Far read** — A full leaf-shaped brush sweeping outside the hip.

## 0004 · Engineered seal

- **Shape** — 1:5. Sink a 0.31 × 0.28 dome into a 0.53 wide pear-shaped
  torso. Flush ear openings sit behind the eyes with 0 m external ears.
  Round the muzzle forward 0.06. No separate visible tail (0 m).
  End the arms in flat 0.23 long paddle paws with a thumb notch.
- **Fur** — Charcoal `#464D50`, pebble grey `#80898A`, silver `#BBC1BD`.
- **Face** — Small dark eyes sit above two soft muzzle pads. Use a
  shallow dark nose with a central dip.
- **Cloth** — Lay a broad identity-coloured scarf flat over the upper
  chest. Tuck the ends in to preserve the shoulder curve.
- **Far read** — One unbroken dome from crown to shoulders.

## 0005 · Engineered bear

- **Shape** — 1:4. A 0.39 × 0.34 rounded block over a 0.64 wide barrel.
  Raise two 0.10 round half-discs at the upper outside corners.
  Project a thick oval muzzle 0.10. Set a 0.08 button tail high on the
  rump. Use heavy 0.21 long mitten paws.
- **Fur** — Umber `#493329`, chestnut `#75503A`, tan muzzle `#AF8863`.
- **Face** — Small dark eyes sit close to the muzzle root. A wide
  dark nose fills the upper third of the muzzle.
- **Cloth** — Cut a roomy coat over the barrel with loose cuffs above
  the paws. Give the entire coat back the identity colour.
- **Far read** — The unusually wide barrel across the shoulders.

## 0006 · Engineered lynx

- **Shape** — 1:5. A 0.34 × 0.28 ball with two downward cheek wedges
  sits above a 0.43 wide chest. Set 0.12 triangular ears high and wide,
  each tipped by a 0.05 tuft. Project the short muzzle 0.05. Lift a
  blunt 0.17 bobtail clear of the coat. Use broad 0.18 long oval paws.
- **Fur** — Tawny `#AB8059`, pale cheeks `#D6BE99`, dark tips `#403832`.
- **Face** — Set small dark eyes above a short bridge. Fit a dark
  triangular nose between the two rounded muzzle pads.
- **Cloth** — Keep the smock neckline below the cheek points. Spread
  the identity colour over the shoulders and upper sleeves.
- **Far read** — The wide diamond formed by the pointed cheeks.

## 0007 · Icon

Keep the separate icon figures exactly as drawn. The following is a
1.70 m comparison guide only. Existing geometry, face, palette and
clothing take precedence in every case. Do not build a resident mesh
for this key or recolour the icons.

- **Shape** — For scale, a 1:5 figure has a 0.26 × 0.28 oval head above
  a 0.44 wide coat block and 0.16 long mitten hands. Allow 0 m of added
  ear projection, muzzle or tail. Add no pieces to the crown or sides.
- **Skin** — Natural comparison swatches `#89583F` and `#D6A47C`.
- **Face** — Small dark eye marks and a simple nose are the comparison
  standard. Leave existing facial marks intact.
- **Cloth** — Treat the existing outer garment as the identity-colour
  layer. Preserve its cut and colour without adding a scarf or coat.
- **Far read** — Preserve the existing icon's full outline.
