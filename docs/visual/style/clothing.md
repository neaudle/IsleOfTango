# Resident clothing: cuts and identity colour

This pass opened the 65 references tagged `clothing` in the
[catalogue](README.md) and skimmed the other 260 images at small size. It
compares them with the Cloth lines in [CHARACTERS.md](../CHARACTERS.md),
the clothing quality in [STYLE-DIRECTION.md](../STYLE-DIRECTION.md), the
cloth colours `COATS` in `crates/sim_preview/src/style.rs` and the garment
code in `crates/sim_preview/src/figure.rs` and `scene.rs`.

Some words used below:

- **Identity colour** is the one dyed colour that tells residents apart.
  Today it is picked from `COATS` by resident ID.
- **Cut** is the shape of a garment: where it opens, how long it is and
  what kind of neck it has.
- **Hem** is the bottom edge of a garment. Hem heights are in metres above
  the sole of a 1.70 m figure, the same figure CHARACTERS.md measures.
- **Undyed cloth** is the plain second layer: shirt, trousers, lining.

Colours marked *(sampled)* are the median of one small patch of an image.
Colours marked *(by eye)* are my estimate. Lengths taken from an image
were estimated from pixel positions and are good to about one part in
five. Anything marked *(inferred)* is my reading, not something an image
shows directly.

## What the references show

### Garment cuts

The references show eight kinds of garment. The first five cover the torso
and could carry an identity colour.

| Cut | What it looks like | References |
| --- | --- | --- |
| Open coat or jacket | Opens down the front over a second layer. Lapels or a plain edge. Hip length or knee length. | r01, r04, r12, r18, r308, matcha-07, matcha-10, tanny-02 |
| Pullover smock, tunic or hooded top | No front opening, or a short one closed with toggles. Straight sides. Hem between waist and upper thigh. | r14, r68, r138, r139, matcha-03, matcha-05, matcha-09 |
| Long hooded pullover | One straight tube from shoulder to mid-calf with a hood. Built from horizontal bands. | r54, r107, r161 |
| Cape, capelet or poncho | Lies over both shoulders and ends between elbow and waist. Arms come out underneath. | r13, r49, r203, r224 |
| Wrap robe or long dress | Crosses at the chest or hangs from the shoulders to the shin. Held by a sash. | r09, r16, r181, r218, r220 |
| Scarf or neckerchief | A band at the neck, with or without a hanging end. Always worn with something else or on bare fur. | r02, r13, r74 |
| Apron, sash or belt | A panel or band at the waist over the main garment. | r07, r49, r138, r220, r256 |
| One-piece work suit | Shirt and trousers, or a single suit, in one colour. | r35, r159, r273, r276, r281, r287, r293 |

- The open coat is the most common cut on beast-folk, and it always shows
  a second layer underneath: a white shirt (r04, matcha-07), a lighter top
  (r01), a waistcoat and scarf (r12) or a dark one-piece (r18).
- Coat length varies from cropped above the waist (r18) through hip
  length (r01, r04, matcha-07) to knee length (r12, r308) and shin length
  (tanny-02).
- Smock and tunic hems are straight and sit high. The tunic on the larger
  fox-like traveller in r138 ends at about 0.40 of standing height, which
  is about 0.67 m on a 1.70 m figure. The hooded top in r68 ends at the
  hip. The sweater in matcha-03 ends at the waist. The loose shirt in
  matcha-09 ends at mid-thigh.
- The long hooded pullover is the only cut in the set drawn from a real
  northern coast. The standing figure in r107 wears one to about 0.14 of
  standing height, which is about 0.24 m on a 1.70 m figure. The paddlers
  in r54 and r161 wear the same shape with the hood up and a brimmed visor.
- Capes are short. The one in r13 ends at the elbow and has a fringe. The
  one in r224 ends at the forearm and has a border. The capelet in r49
  ends above the elbow.
- Hats appear often and are large, simple shapes: a soft cap with goggles
  (r13), a tall cap (r139), a wide brim (r49, r224, r290), a peaked cap
  (r198), a flying helmet (r183) and a brimmed visor (r54, r161).
- Many beast-folk wear little or nothing. Some wear only a cap (r198) or
  a top with no trousers (matcha-03, matcha-09). Clothing is a choice the
  artist made for each figure, not a uniform.
- Beast-folk go barefoot. Trousers stop above the paw (r14, r138) or are
  replaced by shorts (r139) or leg wraps (r138). Only humans and armoured
  figures wear boots (r49, r159, r200).
- Tails come out below the hem or through the back of the garment, and
  the garment never covers them (r12, r14, r138, matcha-07, matcha-09).

### Clothing as its own colour layer over fur

- Cloth and fur differ clearly in hue or in lightness. Orange fur wears
  beige (r138). Near-black fur wears orange (r68). Teal fur wears blue-grey
  (r04). Tan and orange fur wears grey-blue (matcha-07). Brown fur wears
  near-black (r12).
- Where cloth and fur are close in colour, the artist adds a line or a
  trim to separate them: a black outline around a black shirt on dark grey
  fur (r11), blue edging on a white robe over white fur (r16).
- Fur shows at the edges of the garment and frames it. A chest ruff
  spills over the collar (r01, r04, r12, r18, matcha-05). Paws come out of
  the cuffs (r13, matcha-07). The tail and feet stay bare (r14, r138).
- Each garment is one flat colour with few fold lines. The simplest sheets
  use one fill and one shadow tone per garment (r138, r139, r14,
  matcha-07).
- A dressed figure has two or three cloth colours. The fox-like traveller
  in r138 has a beige tunic, about `#CBB299` *(sampled)*, brown trousers,
  about `#976B4E` *(sampled)*, and a yellow sash. The rabbit-like one in
  r139 has a pale grey jacket, a tan tunic and violet-grey shorts. The
  seated figure in r13 has an olive cape, dark olive trousers and a brown
  scarf.
- Most cloth is greyed. The jacket in matcha-07 is about `#91A3AA`
  *(sampled)*. The coats in r12 are about `#282522` *(sampled)*. The
  measured swatches for r138 and r139 are beige, clay and off-white
  (`#967a71`, `#c6b9ae`, `#a29077`).
- Expedition and work clothing is one weathered colour from collar to
  ankle: khaki in r35, r273, r276, r281 and r290, black in r287, yellow in
  r293.

### Where the strong colour goes

The references place the strong colour in two different ways.

- **On the whole main garment.** The hooded top in r68 is orange from
  collar to hem. The hooded top in matcha-05 is pink. The suit in r159 is
  red and black. The suit in r293 is yellow and is the only thing that
  shows the figure against the dunes.
- **On one small piece over quiet cloth.** A yellow sash on a beige tunic
  (r138). A yellow stripe on a pale grey jacket (r139). A red scarf on
  white fur (r02). A teal neckerchief (r74). A red sash on a dark blue robe
  (r220). A red capelet and hat over a white dress (r49). A green band at
  the collar of a near-black coat (tanny-04) and green edging on the same
  coat (tanny-02).
- At small size the first way reads and the second does not. The yellow
  suit in r293 and the white coat in r168 show from far off. The small
  figures in r138 keep their tunic colour but lose their sash. The skaters
  in r82 read as three flat blocks: skin, top and trousers.
- In the references a character's identity sits in the body, not the
  clothes. One of the game's own residents wears a pink hooded top
  (matcha-01, matcha-05), a grey sweater (matcha-03), a grey-blue jacket
  (matcha-07) and a teal shirt (matcha-09), and is recognised each time by
  hair, ears and tail. The other keeps one dark coat with green trim
  (tanny-02, tanny-04).

### Collars, cuffs and hems

- Four collar shapes recur: a lapel on an open coat (r01, r04, r12,
  matcha-07), a white shirt collar with points (r04, r49, matcha-07), a
  short dark stand collar on a tunic (r138), and a hood lying on the
  shoulders (r14, r68, r261, matcha-05).
- The collar is often the piece that contrasts most with the garment:
  white inside grey-blue (matcha-07), dark brown on beige (r138), green on
  near-black (tanny-04).
- A collar sits below the chin and below the cheek fur, and the neck fur
  shows above it (r01, r04, r12, r138).
- Cuffs are a band of a second colour or a wider sleeve end: a white shirt
  cuff turned back over the jacket sleeve (matcha-07), a ribbed band (r68),
  a wide square sleeve (r16, r139), a fur cuff (r74).
- Hems are straight and plain. Where a hem is marked, it gets one band:
  ribbing (r68), a scalloped edge (r05, matcha-05), a patterned border
  (r218, r224) or a fringe (r13).
- Open coats hang apart at the front by about a fifth to a third of the
  chest width, and the inner layer shows in that gap (r01, r04, r12,
  matcha-07).

### How much detail

- The simplest sheets allow three or four small marks per figure. The
  fox-like traveller in r138 has three toggles, one stand collar and one
  sash. The rabbit-like traveller in r139 has one stripe and two straps.
  The jacket in matcha-07 has two lines of white piping on the sleeve.
  The coat in tanny-04 has one green line down the front.
- Buttons come in short rows of three to five and only on the front
  opening (r04, r12, r49, r138).
- Stripes are single or in pairs and follow an edge or a seam (r139,
  matcha-07, tanny-04). The scarf in r13 is the only garment striped all
  over. The long pullover in r107 is banded by its own seams.
- Patches are rare. One stitched knee patch and a patchwork tail cover
  appear in r13. Small sewn badges appear in r159.
- Printed words and pictures on shirts appear on modern casual wear only
  (r11, r175, matcha-04, matcha-09).
- A second group is heavily ornamented: jewellery, tassels, patterned
  borders, armour plates and many pouches (r07, r94, r95, r96, r155, r200,
  r218, r224), and full hard suits (r31, r245, r297). This detail is drawn
  for a close portrait and none of it survives on the small figures in
  r82, r138 or r168.
- Wear and weather show as colour, not as extra shapes: faded khaki and
  mud (r276, r281, r290), a muted palette overall (r13, r107).

## Where the preview differs today

The capture [`resident.png`](../resident.png) (also kept as
[`baseline/resident.png`](../baseline/resident.png)) shows one seated
human in a red garment. It was committed a day before the last change to
`figure.rs`, so it may not match the current code exactly. I did not take
a new capture for this pass.

- **One cut for everyone.** `figure.rs::model` builds every torso from the
  same two overlapping ovals. Only the waist width changes with body kind.
  The coat, smock and close wrap that the Cloth lines in CHARACTERS.md
  describe are not drawn as different shapes. In `resident.png` the
  garment reads as a single rounded mass.
- **The cut follows the species.** `model` gives the seal a scarf
  (`Feature::Scarf`) on a bare body and gives every other kind the coat.
  CHARACTERS.md says any resident can wear any cut, and its Cloth lines
  still assign one cut to each kind.
- **No second layer.** The identity colour (`Slot::Coat`) covers the
  torso from neck to hem and both sleeves. No shirt, lining or front
  opening shows. The references always show a second layer under an open
  coat (r04, r12, matcha-07).
- **One length.** The lower torso oval ends about 0.50 m above the sole
  on every clothed kind, a little below mid-thigh. The references range
  from the waist (matcha-03) to mid-calf (r107).
- **No collar, cuff or hem.** `model` has no collar part. The neck is a
  body-coloured oval that sinks into the garment. STYLE-DIRECTION.md asks
  that the collar stay visible against pale and dark fur, and there is no
  collar to check. Sleeves are full-length blocks drawn in `scene.rs`
  (the `Arm` children in `setup`) in the same colour to the wrist.
- **Trousers are one dark colour.** `figure.rs::CLOTH` is `0x4a443d` for
  every resident, and the leg blocks in `scene.rs` run to the sole. The
  references stop trousers above a beast's paw (r14, r138) and vary the
  second colour (r13, r138, r139).
- **No detail at all.** There are no buttons, stripes, sashes or patches.
  The references allow three or four (r138, r139).
- **Some identity colours match fur.** `style.rs::COATS` is used by
  `scene.rs` as `COATS[id % 7]` with no regard to the body tone from
  `figure.rs::palette`. Clay `0x967a71` sits beside the otter's warm flank
  `0x896347` and the lynx's tawny `0xab8059`. Undyed `0xdcd3c0` sits beside
  the pale muzzle tones `0xcdc5b5` and `0xd3b993`. Madder red `0xd9573a` is
  9 degrees of hue from fox russet `0xb65d32`. The test `body_and_clothing`
  in `figure.rs` checks only that no body tone equals a `COATS` value.
- **Seven colours for every resident.** With `COATS[id % 7]`, about one
  resident in seven shares each colour. *(Inferred:)* the colour marks a
  group of residents, not one resident.
- **Hats and worn items are not drawn.** The clothing items under
  `content/items/clothing/` (for example the gut-skin kamleika, the ridge
  windbreak parka, the bentwood hunting visor and the rye-grass sun hat)
  do not change the figure. The references that match them most closely
  are r54, r107 and r161 for the long hooded pullover and visor, and r159
  and r287 for the parka.
- **STYLE-DIRECTION.md and the references agree** on the one clothing
  quality it lists: clothes are their own colour layer, independent of fur
  (r04, r68, r138, matcha-07). That line can lose its "Provisional" mark.

## Targets

Heights are metres above the sole for the 1.70 m figure in `figure.rs`,
before the 1.24 body scale that `scene.rs` applies to beast-folk. The
shoulder line is at 1.45, the elbow at 1.04, the wrist at 0.75, the top
of the leg at 0.71 and the knee at 0.36.

### Cuts

Six cuts, each chosen per resident and not per species. All would be new
part lists in `crates/sim_preview/src/figure.rs` (`model`, with a new cut
argument and new `Feature` values), drawn by the existing part loop in
`crates/sim_preview/src/scene.rs`.

| Cut | Hem | Shape | Second layer that shows | Informed by |
| --- | --- | --- | --- | --- |
| Long coat | 0.42, just above the knee | Open front with a gap 0.10 wide at the chest, widening to 0.16 at the hem | Undyed shirt in the gap from collar to hem | r12, r308, tanny-02 |
| Jacket | 0.74, at the hip | Open front with a gap 0.10 wide | Undyed shirt in the gap, trousers below | r01, r04, matcha-07 |
| Smock | 0.66, upper thigh | Closed front, straight sides, a sash band 0.06 tall at 0.92 | Trousers below, shirt at the neck only | r68, r138, matcha-09 |
| Long hooded pullover | 0.25, mid-calf | One straight tube, no waist, hood as a flattened oval 0.24 wide lying behind the neck at 1.42 | None on the torso; 0.25 of leg below | r54, r107, r161 |
| Cape | 1.02, at the elbow | 1.25 times the chest width, covering both shoulders and the upper arms | An undyed smock underneath with its hem at 0.66 | r13, r49, r224 |
| Scarf | Band 0.10 tall centred at 1.40, one hanging end 0.28 long and 0.09 wide at the front | Wrapped once, wider than the neck by 0.03 on each side | An undyed smock underneath, or bare fur for a resident who wears nothing else | r02, r13, r74 |

- **Tail.** A hem below 0.90 gets a split at the back, 0.20 tall and as
  wide as the tail root, so the tail comes out under the garment and is
  never covered (r12, r138, matcha-07). Change: `figure.rs`.
- **Sleeves.** Long coat, jacket and long pullover have sleeves to 0.80,
  which leaves the wrist and paw bare. The smock has sleeves to 1.04, the
  elbow. Cape and scarf have no sleeves of their own. Change: the `Arm`
  children in `scene.rs`, with the length given by `figure.rs`.
- **Trousers.** On beast-folk they end at 0.22 and leave the paw bare
  (r14, r138). On humans they run to 0.06 above a dark foot *(inferred)*.
  Change: the `Limb` leg block in `scene.rs`.
- **Seal.** The seal can wear any cut. Its current flat scarf stays
  available as the scarf cut. Change: `figure.rs`.
- **Icon bodies** keep their existing garment, as CHARACTERS.md says.

### Collars, cuffs and hems

All in `crates/sim_preview/src/figure.rs` as new parts.

- **Collar.** One piece per garment, 0.06 tall, with its top at 1.44, so
  0.04 or more of neck shows above it under the chin. Long coat and
  jacket get a lapel collar in the garment's own colour and a shirt collar
  in the undyed colour inside it. The smock gets a stand collar in the
  trim colour. The long pullover gets its hood.
- **Collar contrast.** The collar piece that touches the neck must differ
  from the resident's body tone by 0.20 or more in lightness (r138,
  matcha-07, tanny-04). If the undyed shirt collar fails that test, use
  the trim colour.
- **Cuff.** One band 0.05 tall at the sleeve end, in the undyed colour on
  coat and jacket (matcha-07) and in the garment colour elsewhere.
- **Hem.** Straight. No band by default. The smock may carry one band
  0.05 tall in the trim colour as its one stripe (r68, r224).

### Identity colour

**Where it goes.** The identity colour covers the whole outer garment:
the body and sleeves of the long coat, jacket, smock or long pullover, the
whole cape, or the whole scarf. From the preview's raised camera this is
the shoulders, the upper back and the tops of the sleeves, which is the
area the references keep in one flat colour (r68, r138, r293). It never
goes on trousers, shirt, collar lining, cuffs, fur or paws. The scarf is
the small-accent case from the references (r02, r74) and is the weakest
at a distance, so it should be the least common cut *(inferred)*.

**Range.** An identity colour must stay between two of today's values:

- no darker than olive `0x6E6A45` and no lighter than weld yellow
  `0xD9A441`. In Oklab lightness (the scale `style.rs` already uses for
  its colour grade) that is 0.52 to 0.75. Darker would be taken for
  trousers and lighter for pale fur;
- no stronger than madder red `0xD9573A` and no greyer than greyed blue
  `0x7F93A8`.

**List.** These would replace the contents of `COATS` in
`crates/sim_preview/src/style.rs`:

| Name | Hex | Status | Informed by |
| --- | --- | --- | --- |
| Madder red | `0xD9573A` | keep | r49, r159, tanny-04 |
| Weld yellow | `0xD9A441` | keep | r138, r139, r293 |
| Teal | `0x2F8A8A` | keep | r74, matcha-09 |
| Greyed blue | `0x7F93A8` | keep | r04, matcha-07 |
| Olive | `0x6E6A45` | keep | r13, r54 |
| Faded rose | `0xC98078` | new *(by eye)* | r05, matcha-05 |
| Dusk violet | `0x6F6A94` | new *(by eye)* | r139, r95 |

Clay `0x967A71` and undyed `0xDCD3C0` leave the identity list and become
second-layer colours, because clay sits close to five body tones and undyed
is as light as the pale muzzle tones. This changes the split that [palette.md](palette.md) set (three
accents and four bases) to three accents and four mid-strength colours.

**Keeping cloth apart from fur.** When `scene.rs` picks a resident's
identity colour, it should skip to the next entry in the list if the
colour is closer than 0.10 in Oklab distance to that resident's body tone
from `figure.rs::palette`. I worked the distances out from the hex values
and did not try the rule in the preview. By that arithmetic:

- madder red is skipped on a fox (0.07) and on the middle human skin
  tone (0.09);
- weld yellow is skipped on the lightest human skin tone (0.08);
- teal is skipped on a pebble-grey seal (0.08);
- greyed blue is skipped on a grey wolf (0.06) and a pebble-grey seal
  (0.05);
- olive is skipped on a warm-flank otter (0.05), a chestnut bear (0.07)
  and a slate wolf (0.09);
- faded rose is skipped on the middle human skin tone and on a lynx
  (both 0.07);
- dusk violet is never skipped;
- clay, which this pass removes, would be skipped on five body tones.

Every body tone keeps four or more colours. The test
`body_and_clothing` in `figure.rs` should check the same rule.

**Second layer.** Shirt, trousers and smock-under-cape use undyed tones
in place of the single `figure.rs::CLOTH`:

| Use | Hex | Informed by |
| --- | --- | --- |
| Shirt, pale | `0xDCD3C0` | r04, r139, matcha-07 |
| Shirt or trousers, clay | `0x967A71` | r138, r139 |
| Trousers, dark homespun | `0x4A443D` (today's `CLOTH`) | r12, r13 |
| Trim: stand collar, sash, toggles | `0x4A3F36` *(by eye)* | r138 |

Trousers must differ from the outer garment by 0.15 or more in lightness
so the hem shows (r138, r139). Change: `figure.rs`.

### Detail budget

Per resident, all in `crates/sim_preview/src/figure.rs`:

- at most three cloth colours: identity, one undyed tone and trim;
- one collar piece and, on coat and jacket, one pair of cuffs;
- at most one of: a sash, a hem band, or a single stripe 0.04 wide along
  the front edge or down one sleeve (r138, r139, matcha-07, tanny-04);
- at most three toggles or buttons, each 0.04 across, in one row on the
  front opening (r04, r138);
- at most one patch, 0.10 square, on a knee or an elbow, in a second
  undyed tone (r13), on no more than one resident in five *(inferred)*;
- no mark smaller than 0.04 m, no printed words or pictures, no
  jewellery, tassels, pouches or patterned borders;
- nothing on the garment glows, as today.

*(Inferred:)* buttons, stripes and patches should be left out of the
figure when the camera is beyond street distance, as faces.md proposes
for brows and mouths. That choice belongs in
`crates/sim_preview/src/scene.rs`.

### Docs to bring in line (for a later docs job)

- CHARACTERS.md: move the cuts out of the per-species Cloth lines into
  one shared list, and keep in each species only what its body forces
  (the tail split, the neckline below the lynx's cheek points).
- STYLE-DIRECTION.md: remove "Provisional" from the clothes line and
  point its "Clothes" row at `figure.rs`, where garments are now built.

## Open questions for the operator

1. **Whole garment or small accent?** The references do both (r68 and
   r293 against r138 and r02). This pass puts the identity colour on the
   whole outer garment because only that reads from the preview's
   distance. Is a quiet garment with one bright sash or scarf wanted
   instead for some residents?
2. **Does colour identify one resident or a group?** Seven colours across
   every resident means many share one. In the references a character is
   known by body, hair and markings, and changes clothes freely (matcha-01,
   matcha-03, matcha-07). Should the colour stand for a household or a
   trade, or should cut and colour together be spread so that neighbours
   rarely match?
3. **Are faded rose and dusk violet wanted?** Both are my estimates from
   a few images (r05, matcha-05, r139). Without them the identity list has
   five colours.
4. **Should worn items change the cut?** The long hooded pullover and the
   visor in r54, r107 and r161 match clothing items the game already has.
   Should a resident who owns one be drawn in that cut, and only in rain
   or wind, or is the cut fixed per resident?
5. **Hats.** The references use large simple hats often (r13, r49, r139,
   r224). CHARACTERS.md keeps the crown clear so the ears read. Are hats
   wanted, and if so only on kinds whose ears sit at the sides?
6. **Bare beast-folk.** Several references leave a beast unclothed or
   with one garment (r198, matcha-03). This pass keeps every resident
   dressed so the identity colour has somewhere to sit. Is a scarf alone
   acceptable for more than the seal?
7. **Packs and tools.** Backpacks, baskets and shoulder bags are a large
   part of the silhouette in r138, r139 and r168. They are left out here
   as carried goods, not clothing. Should a later pass cover them?
8. **One length scale for every kind?** The hem heights above assume one
   1.70 m figure. The bear's barrel and the otter's long torso may need
   their own hems, and that has not been tried in the preview.
