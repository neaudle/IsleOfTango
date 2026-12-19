# Visual asset provenance

By default the ground is generated from code: the procedural ground detail texture (`terrain.rs::detail_texture`) and the generated ground mesh, as are the sea shader (`water.wgsl`) and primitive meshes. Some third-party CC0 files ship in `crates/sim_preview/assets/`; the full list with licences is `crates/sim_preview/assets/LICENSES.md`. Nothing is downloaded at runtime or build time.

| Asset | Creator | Source | Licence | Modifications | Path |
| --- | --- | --- | --- | --- | --- |
| Aerial grass rock diffuse texture (1k JPG), photo ground detail. **Off by default**; shown only after pressing F9 in the preview (`src/cc0.rs`). | Poly Haven | https://polyhaven.com/a/aerial_grass_rock | CC0 1.0 (https://polyhaven.com/license) | None to the file; when shown, the ground base colour is brightened to keep the overall level. | `crates/sim_preview/assets/textures/aerial_grass_rock_diff_1k.jpg` |
| Nature Kit 2.1 models drawn by `src/kenney.rs` and `src/flora.rs`: `canoe` (moored at the piers), `plant_bush`, `plant_bushLarge`, `plant_bushSmall`, `plant_bushDetailed`, `rock_largeA`, `rock_largeB`, `rock_smallA`, `rock_smallB`, `rock_tallA`, `stump_old`, `stump_round`, `log`, `log_large`, and the flowers `flower_purpleA`, `flower_yellowA`, `flower_redA` (shown only on days 150-239, `FLOWER_DAYS`). No trees are drawn. | Kenney | https://kenney.nl/assets/nature-kit | CC0 1.0 (https://creativecommons.org/publicdomain/zero/1.0/) | None; GLB files copied unmodified | `crates/sim_preview/assets/models/kenney/nature/<name>.glb` |
| Pirate Kit models drawn by `src/kenney.rs` and `src/boat.rs`: `boat-row-large` (also the sea-leg boat), `boat-row-small`, `barrel`, `crate`. They share the kit colour map. | Kenney | https://kenney.nl/assets/pirate-kit | CC0 1.0 (https://creativecommons.org/publicdomain/zero/1.0/) | None; GLB files copied unmodified | `crates/sim_preview/assets/models/kenney/pirate/<name>.glb`, colour map `crates/sim_preview/assets/models/kenney/pirate/Textures/colormap.png` |

If a licensed asset is added, record its name, creator, URL, licence, required attribution, modifications and local path here and keep the licence text beside the file.

The resident character models in `crates/sim_preview/assets/models/tango/cast/` (`wolf`, `fox`, `lynx`, `dragon`, `tanny`) are original to this project: built from code by `scripts/blender-cast.py`, with no imported, generated or textured parts. See [the cast page](visual/cast/README.md).

The home stove and cafe range models `crates/sim_preview/assets/models/tango/stove.glb` (322 triangles) and `range.glb` (322 triangles) are original, made for this project in Blender from primitives, with no imported, generated or textured parts. Their Blender source is `assets/blend/stove.blend`. Not yet wired; they replace the Stove/Range cuboids in `src/furniture.rs`. Sizes match those cuboids: metres, origin at the floor centre, oven door facing +Z, Y up.
