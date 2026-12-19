# Telling species apart by outline

This pass covers what makes each body kind in `content/bodies/` readable
from its outline alone: ear shape and tilt, muzzle length, tail shape and
the "far read", the one shape that still shows when the figure is a few
pixels tall. Species changes appearance only. Nothing here ties a look to
personality, job or social role.

All ratios from the references are estimates made by eye on enlarged
images. "Head height" means crown to chin without ears. Lines marked
*(inferred)* are my reasoning, not something an image shows.

## What the references show

### Which body kinds the references cover

- **Wolf: well covered.** Dog-like and wolf-like figures and animals are
  the largest group (r01, r04, r09, r14, r15, r18, r37, r68, r125, r218,
  r245, r306, r308).
- **Fox: covered.** One real fox (r204), two drawn foxes (r12, r138) and
  the game's own fox-like resident (matcha-01, matcha-03, matcha-07,
  matcha-09).
- **Human: covered at a distance.** Humans appear mostly as small figures
  in scenery (r73, r117, r121, r128, r132, r134) and a few times close up
  (r94, r298).
- **Seal: one image.** A beach crowded with real seals, drawn small in an
  old print (r54). No reference shows a seal standing or clothed.
- **Lynx: no image.** The cats in the set are a house cat (r11), a
  hairless cat (r261), a striped cat (r74), a long-haired cat (r47), a
  snow leopard (r263) and a tiger (r272). All of them that show a tail
  have a long one (r11, r47, r74, r263). None has a short tail or ear
  tufts.
- **Otter: no image.** I opened every numbered image and both character
  sets and found none. The closest long-bodied figures with a thick tail
  are reptiles (r13, r95, r96).
- **Bear: no image.** The stockiest animal in the set is a short-legged
  dog seen from behind (r113).
- **Icon: note only.** The game's own machine resident reads by a hooked
  beak and a fan of flat crest panels (tanny-01, tanny-02, tanny-04). It
  is kept exactly as drawn.
- **No help for these seven kinds.** Many images tagged for this topic
  show dragons, reptiles, birds, fish or invented creatures (r02, r06,
  r17, r25, r55, r155, r183, r193, r198, r200, r227, r254). I used them
  only for the general points below.

### Ears

- Ears are the first thing that separates two kinds drawn side by side.
  One pair shows tall pointed ears held out sideways beside short ears
  with rounded tips, and the two heads cannot be confused (r04).
- Wolf-like ears are upright triangles about 0.45 to 0.5 of head height.
  Each base is about a third of the head's width. They lean outward by
  roughly 15 to 20 degrees and sit at the upper corners of the head
  (r01, r18, r125).
- Fox ears are larger against the head than wolf ears and flare further
  out. They are about 0.45 of head height on the real fox (r204), about
  0.6 on a drawn one (r138), and 0.8 to 1.0 on the game's own fox-like
  resident, where the tips spread wider than the cheeks (matcha-03,
  matcha-07).
- Cat ears have a wide base, close to a third of head width each. They
  sit on the corners and lean out by about 25 to 30 degrees (r11, r261).
  The snow leopard's are small and round, about a quarter of head
  height, and set far apart (r263).
- Drawn ears are sometimes far taller than the animal's. One dog-like
  figure has ears a full head high (r14). The outline still reads as
  that kind because the tip shape and the tilt stay the same (r14, r01).
- Hair can hide most of an ear. Where it does, the species reads from
  the tail and muzzle instead (r68, r218).
- Seals show no outer ear at the size they are drawn (r54).
- A near-human face with animal ears on top reads as its kind by the
  ears and tail alone (r28).

### Muzzle

- A long muzzle and a short one tell two kinds apart in profile even
  when the ears are alike (r04, r15, r261).
- Wolf-like muzzles take up about 0.4 to 0.5 of the head's depth in
  profile. They are deep at the root and end bluntly at the nose (r15,
  r37, r01).
- Fox muzzles are narrow. On the real fox the muzzle is about a third as
  wide as the head, and the head is widest at the cheek fur below the
  eyes (r204). The drawn fox keeps the same thin taper (r138).
- Cat muzzles barely leave the face. Two rounded pads project less than
  0.15 of head depth (r11, r261). Cheek fur points outward below the
  ears and makes the head wider than it is tall (r11, r47, r74).
- The seal's muzzle is short and blunt, and the head is no wider than
  the neck behind it (r54).

### Tail

- A tail reads only where it clears the body. Tails are drawn lifted
  away from the legs or swept to one side, never hanging straight down
  behind them (r12, r18, r68, r218, matcha-07).
- Wolf-like tails are about as long as the torso. They are widest in
  the middle, about as thick as the waist at that point, and have a
  ragged edge (r18, r68).
- Fox tails are thicker for their length. The widest point is past the
  middle, and the tip is pale on the drawn foxes (r12, r138). On the
  real fox the tail is as thick as the thigh (r204).
- The game's own fox-like resident has a tail wider than its thigh that
  ends in a fin, so it is not a plain fox brush (matcha-03, matcha-07).
- The cats in the set have long tails: thin and striped (r74), full and
  fluffy (r47), or as long as the body and as thick as a foreleg (r263).
- Seals have no tail in the outline. The body narrows to a pair of
  flippers (r54).

### Whole outline and the far read

- In a line-up drawn in grey at one scale, each figure can be picked out
  by one feature: an ear pair, a thick tail resting on the ground, or a
  crest of panels (r308).
- Small figures in scenery keep their ears and tail after the face has
  gone. A wolf about an eighth of the image high still shows two points
  and a long muzzle (r125). A dog a few dozen pixels tall still shows
  two upright ears (r121, r128).
- From behind, a dog reads by two upright ears above a wide rump with no
  tail (r113). *(Inferred:)* the game's raised camera sees residents from
  a similar angle, so ear spacing and tail matter more than the muzzle.
- Humans at a distance read as a plain oval head, often with a mass of
  hair, and nothing breaking the outline above or behind (r117, r121,
  r132, r134).
- The seals read as one tapering mass with no step between head, neck
  and shoulders (r54).

## Where the preview differs today

The outline parts are built in `crates/sim_preview/src/figure.rs` in
`model` and drawn in `crates/sim_preview/src/scene.rs` in `setup`. Sizes
below are in metres before scaling. I worked them out from the code, not
from a capture. The `point` mesh in `setup` is a cone centred on its
middle, so an ear's tip is half its height above the part's centre.

| Kind | Ear size (wide × tall) | Tilt outward | Tip above crown | Tips apart | Muzzle reach | Tail |
| --- | --- | --- | --- | --- | --- | --- |
| Human | none | n/a | 0 | n/a | 0 | none |
| Otter | 0.06 ball | 0 | below crown | n/a | 0.07 | 0.78 cone, 0.17 at root |
| Wolf | 0.11 × 0.13 | 0° | 0.074 | 0.18 | 0.16 | two 0.15 ovals, hanging |
| Fox | 0.134 × 0.18 | 22° | 0.11 | 0.31 | 0.11 | three ovals to one side, 0.27 at widest |
| Seal | none | n/a | 0 | n/a | 0.06 | none |
| Bear | 0.10 disc | 0 | 0.00 | n/a | 0.10 | 0.10 ball |
| Lynx | 0.12 × 0.12, plus 0.024 × 0.05 tuft | 0° | 0.056, tuft 0.10 | 0.23 | 0.05 | 0.10 × 0.20 oval |

- **Wolf ears stand straight up and close together.** `model` gives the
  wolf's ears no rotation and puts them 0.088 from the centre line. The
  references lean them out and set them on the corners.
- **Lynx ears also stand straight up.** `model` gives them no rotation.
  Cat ears in the references lean out by 25 to 30 degrees.
- **Wolf, fox and lynx ears end at nearly the same height.** The tips
  are 0.074, 0.11 and 0.10 above the crown. Only the fox's are tilted.
- **The bear's ears do not break the head's outline.** `model` centres
  the 0.10 discs 0.119 above the middle of a head that is 0.34 high and
  0.39 wide. Their tops are level with the crown and their outer edges
  are 0.002 inside the head's widest point. CHARACTERS.md asks for them
  to be raised at the upper outside corners.
- **The wolf's muzzle is a block.** `model` uses `Shape::Block`, 0.127
  wide, 0.095 high and 0.20 deep. The references show a tapering form
  with a blunt end.
- **The fox's muzzle is wide at the root.** The cone is 0.168 across
  where it meets a 0.32 head, a little over half the head's width. The
  references show about a third.
- **The wolf's tail hangs behind the legs.** The two ovals in `model`
  run from the rump down to about 0.26 above the ground and reach about
  0.4 behind the body's centre. From the front the legs hide it.
- **The fox's tail always points to the same side.** `model` places all
  three ovals at positive x, so every fox carries its tail on its right.
- **The lynx's cheek wedges point straight down.** They sit 0.131 from
  the centre line inside a head 0.34 wide, so they lengthen the jaw but
  do not widen the head. The sheet's far read is a wide diamond.
- **The seal has a notch at the neck.** The neck oval in `model` is two
  thirds of head width, 0.207, under a 0.31 head and over a 0.53 chest.
  The one seal reference has no step there.
- **Beast-folk are a quarter larger than humans.** `setup` scales every
  figure whose body is not the first one by 1.24 and humans by 1. A
  beast-folk resident therefore stands 2.11 m against a 1.70 m human.
  CHARACTERS.md gives one 1.70 m height for all kinds. Height is already
  the strongest species signal in the preview, and no document asks for it.
- **Most outline parts are about one pixel at the default view.**
  [faces.md](faces.md) works out that a figure is about 15 px tall at
  the default 316 m span, which is about 9 px per model metre. A 0.13
  ear is then 1.2 px, the wolf's 0.16 muzzle 1.4 px, the lynx's tail
  1.5 px and its ear tuft 0.45 px. Only the otter's and fox's tails
  (about 7 px) and shoulder width (3.2 px on the fox, 5.8 px on the
  bear) are large enough to tell kinds apart. *(Inferred from the code's
  numbers, not measured in a capture.)*

Captures under `docs/visual/`:

- [shopfront.png](../shopfront.png) shows three beast-folk residents at
  a 26 m span. Each has two dark points above the head. I cannot tell
  which kind any of them is, and no tail or muzzle shows.
- [resident.png](../resident.png) shows a seated human from behind: a
  plain round head with nothing added, as the sheet intends.
- [village.png](../village.png) shows residents only as coloured dots.
  No outline can be seen.
- No capture shows two kinds side by side, or any tail.

## Targets

Sizes are in metres for the 1.70 m figure, before scaling. Each list
names the file it would change. Where a list says no reference covers
the kind, the numbers come from [CHARACTERS.md](../CHARACTERS.md) and
from the code as it stands, and I mark them *(inferred)*.

One rule for all kinds *(inferred from r308 and r125)*: each kind owns
one large shape that no other kind has, at least 0.30 in size so that
it covers about 3 px at the default view. Ears and muzzle are the
second read, for street distance and closer.

### Human

Changes `crates/sim_preview/src/figure.rs` (`model`).

- Ears: none above or beside the head at a distance. Up close, the
  sheet's 0.06 ovals may sit flat on the sides and stand no more than
  0.015 proud *(inferred; the references do not show human ears at
  resident size)*.
- Muzzle: 0. Tail: 0.
- Head: keep 0.20 wide × 0.26 high over 0.44 shoulders. The head is
  0.45 of shoulder width, the only kind under half (the others are 0.58
  to 0.89).
- Far read: a narrow upright oval on wide shoulders, with nothing above
  the crown and nothing behind the hips (r117, r132).

### Otter

No reference covers the otter. Changes
`crates/sim_preview/src/figure.rs` (`model`) only if the operator
confirms these.

- Ears: keep the 0.06 round ears low on the rear sides, showing no more
  than 0.02 beyond the head *(inferred)*.
- Muzzle: keep 0.07, as two cushions *(inferred)*.
- Tail: keep 0.78 long, 0.17 thick at the root, tapering to a point,
  carried 15 to 20 degrees below level so that it reaches about 0.85
  behind the body's centre *(inferred)*.
- Far read: a long, low, straight tail that narrows evenly. It is the
  only tail that is thickest at the root.

### Wolf

Changes `crates/sim_preview/src/figure.rs` (`model`).

- Ears: 0.10 wide at the base and 0.13 tall, which is 0.46 of head
  height (r01, r18). Lean each out by 15 degrees (0.26 rad). Move the
  centres from 0.088 to 0.095 from the centre line, so the tips are
  about 0.22 apart on a 0.29 head (0.18 today).
- Muzzle: keep the 0.16 reach, about half the head's depth (r15, r37).
  Replace the block with a rounded form 0.13 wide at the root and 0.09
  at the nose, 0.095 high.
- Tail: 0.62 long. Make it 0.15 thick at the root and 0.19 at the
  middle (r18). Carry it about 35 degrees below level, so the tip is at
  least 0.30 behind the back of the coat and clear of the legs (r18,
  r68).
- Far read: the longest shape from front to back. A blunt snout in
  front and a straight brush behind lie on one line, about 0.9 from
  nose to tail tip, over a chest 0.48 wide.

### Fox

Changes `crates/sim_preview/src/figure.rs` (`model`).

- Ears: 0.14 wide at the base and 0.18 tall, which is 0.64 of head
  height (r138). Lean each out by 25 degrees (0.44 rad) and move the
  centres from 0.124 to 0.13 from the centre line, so the tips are
  about 0.34 apart and just wider than the 0.32 head (matcha-03).
- Muzzle: keep the 0.11 reach. Narrow the root from 0.168 to 0.10,
  about a third of head width, and taper it to 0.04 at the nose (r204,
  r138). Keep the head widest at the cheeks, 0.32.
- Tail: keep 0.82 long and 0.27 at its widest. Put the widest point at
  about 0.5 from the root, and keep the last 0.20 pale (r12, r138).
  Keep it swept outside the hip at hip height.
- Far read: a leaf-shaped brush as wide as three quarters of the
  shoulders (0.27 against 0.36), swinging outside the hip.

### Seal

Only r54 covers the seal, and only as an animal. Changes
`crates/sim_preview/src/figure.rs` (`model`).

- Ears: none (r54).
- Muzzle: keep 0.06, round and blunt (r54).
- Neck: widen the neck oval from 0.207 to 0.28, which is 0.9 of head
  width, so that no notch shows between the 0.31 head and the 0.53
  chest (r54).
- Tail: none. *(Inferred:)* the hind flippers in r54 belong to an animal
  lying down and give nothing to add to a standing figure.
- Far read: one unbroken dome from crown to shoulders, widening all the
  way down, with nothing above, behind or beside it.

### Bear

No reference covers the bear. Changes
`crates/sim_preview/src/figure.rs` (`model`).

- Ears: keep the 0.10 round discs. Move each centre to 0.16 from the
  centre line and 0.15 above the middle of the head, so the ear rises
  0.03 above the crown and 0.015 beyond the head's side *(inferred from
  the sheet's "upper outside corners")*.
- Muzzle: keep 0.10, thick and oval, half the head's width *(inferred)*.
- Tail: keep the 0.08 to 0.10 button high on the rump. It is under one
  pixel at the default view and is not part of the far read.
- Far read: the widest shoulders, 0.64, a third wider than any other
  kind except the seal (0.53), under a block head 0.39 wide with two
  round bumps.

### Lynx

No reference shows a lynx. The cat references guide the ears, cheeks
and muzzle only. Changes `crates/sim_preview/src/figure.rs` (`model`).

- Ears: keep 0.12 wide and 0.12 tall. Lean each out by 20 degrees
  (0.35 rad) (r11, r261). Keep the dark tuft 0.05 long and widen it
  from 0.024 to 0.03 *(tuft inferred from the sheet; no reference shows
  one)*.
- Muzzle: keep 0.05, as two rounded pads (r11, r261).
- Cheeks: turn each cheek wedge so its point aims outward and down, and
  let the points stand 0.03 beyond the head on each side. The head with
  cheeks is then about 0.40 wide and 0.28 high (r11, r74).
- Tail: keep the blunt 0.17 bobtail and lift it clear of the coat
  *(inferred from the sheet; every cat tail in the references is
  long)*.
- Far read: a head wider than it is tall, coming to a point at each
  cheek, with two leaning ears. At the default view the bobtail is too
  small to help, so the wide head has to carry it.

### Icon

Not a target. Keep the icon exactly as drawn (tanny-01, tanny-02).

### Checking

Changes nothing in the figure itself; it would add a capture option in
`crates/sim_preview/src/main.rs`.

- Capture the six beast-folk kinds and a human standing in a row, from
  the front, from the side and from the default raised angle, in one
  flat colour. No capture today shows two kinds together.
- Extend the test `species_silhouette` in
  `crates/sim_preview/src/figure.rs`. It checks today that no two kinds
  share the same ear, muzzle and tail parts. It could also check that
  each kind's far-read shape is at least 0.30 in size.

## Open questions for the operator

1. The references hold no otter, no bear and no lynx, and one print of
   seals. Should images of these be added to the reference set, or
   should CHARACTERS.md stay the only guide for them?
2. Should beast-folk stay 1.24 times the size of humans? It is the
   strongest species signal in the preview today, and CHARACTERS.md
   describes one 1.70 m height.
3. The lynx's short tail comes from the sheet. Every cat in the
   references has a long tail. Should the lynx keep the bobtail and
   rely on its cheeks and tufts?
4. The game's own fox-like resident has ears close to a full head high
   and a tail that ends in a fin. Should ordinary foxes move toward
   that (ears of about 0.25), or stay at 0.18 so that this resident
   remains distinct?
5. Should a fox's tail sweep left on some residents and right on
   others, chosen by resident ID? This would add variety without tying
   it to anything about the resident.
6. Is a wolf tail carried out behind acceptable, or should it hang as
   it does now and the wolf read by snout and ears alone?
7. Should humans get the sheet's small ears in close views, or stay
   without them?
