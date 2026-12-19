# Resident outline and proportions

## What the references show

**I recommend 5.5 head heights from sole to crown for an adult**, the
median of four standing figures rounded to one decimal place (r07, r218,
r308, matcha-03). The measured range of 5.0 to 5.8 heads agrees with
[CHARACTERS.md](../CHARACTERS.md), where 1:4 to 1:5.5 means 5 to 6.5
heads in total, and exceeds the provisional 2.5 to 3 in
[STYLE-DIRECTION.md](../STYLE-DIRECTION.md) (r308, r218).

For r07, r218, r308 and matcha-03 I estimated pixel rows from the top
of each image, excluding ears, ornaments and stray hair tips, then divided
crown-to-sole height by crown-to-chin height.

| Standing figure | Crown | Chin | Sole | Head heights |
| --- | ---: | ---: | ---: | ---: |
| r07, left | 120 | 440 | 1850 | 5.4 |
| r218, centre | 110 | 210 | 690 | 5.8 |
| r308, third from left | 990 | 1350 | 2800 | 5.0 |
| matcha-03 | 360 | 800 | 2810 | 5.6 |

The headband in r07 and the hand at the jaw in matcha-03 make those
landmarks approximate. A seated pose folds the legs up in r13, and the
feet fall outside the frame in matcha-07 and matcha-09, so I left those
views out of the height comparison.

The cheek turns into the muzzle in a broad curve in r07, and the sleeves
bulge gently before drawing in at the wrist in matcha-03. The ears can
still come to a point against that soft outline (r14, matcha-03).

At small size I can pick out a head, a clothed trunk and four limbs in
r14 and matcha-03. I infer a useful limit of **six large shapes**, with
a seventh where the tail swings clear of the legs (r14, r308, matcha-03).

## Where the preview differs today

`crates/sim_preview/src/figure.rs` sets the crown at 1.70 m in `model`.
The human head is 0.26 m high (6.5 heads), the bear's is 0.34 m (5.0),
and the other organic heads are 0.28 m (6.1). These are nominal heights
before pose and scale. The uniform scale in `crates/sim_preview/src/scene.rs`
in `setup` preserves those ratios.

`figure.rs` builds the trunk and neck from three overlapping ovals in
`model`. In `scene.rs`, `setup` uses a rounded `ico(1)` sphere for the head
but cuboids for both sleeves and both legs. The long straight edges of
the sleeve stand out on the arm reaching towards the table in
[resident.png](../resident.png). The resident is seated with the feet
hidden, so the capture cannot confirm a standing ratio.

## Targets

These are proposed model dimensions before scaling. The widths preserve
the existing differences between species.

| Preview source | Proposed change for organic adults |
| --- | --- |
| `crates/sim_preview/src/figure.rs` | In `model`, set head height to 309 mm for a 1.70 m figure (5.5 heads). Place the chin at 1.391 m. Keep the ear tips outside the measurement. |
| `crates/sim_preview/src/figure.rs` | In `model`, keep the fox head 0.32 m wide over 0.36 m shoulders and the bear head 0.39 m wide over 0.64 m shoulders. Blend the 3 torso ovals into 1 continuous curve from collar to hip. |
| `crates/sim_preview/src/scene.rs` | In `setup`, round all 4 limbs with capsules. Keep sleeves 0.17 m wide and 0.59 m long and legs 0.70 m long, including the rounded ends. Overlap the hands and feet so each limb reads as 1 shape. |
| `crates/sim_preview/src/figure.rs` and `crates/sim_preview/src/scene.rs` | Check the silhouette in solid colour from the front and at a three-quarter angle. Count 6 large shapes, or 7 with a visible tail. Keep ears and muzzle part of the head outline and hide the neck join inside the collar. |

## Open questions for the operator

Should the bear keep its larger head as a deliberate exception, or is
the extra shoulder width enough to give it weight at street distance?
