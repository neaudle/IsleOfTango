# Visual asset provenance

By default the ground is generated from code: the procedural ground detail texture (`terrain.rs::detail_texture`) and the generated ground mesh, as are the sea shader (`water.wgsl`) and primitive meshes. Some third-party CC0 files ship in `crates/sim_preview/assets/`; the full list with licences is `crates/sim_preview/assets/LICENSES.md`. Nothing is downloaded at runtime or build time.

| Asset | Creator | Source | Licence | Modifications | Path |
| --- | --- | --- | --- | --- | --- |
| Aerial grass rock diffuse texture (1k JPG), photo ground detail. **Off by default**; shown only after pressing F9 in the preview (`src/cc0.rs`). | Poly Haven | https://polyhaven.com/a/aerial_grass_rock | CC0 1.0 (https://polyhaven.com/license) | None to the file; when shown, the ground base colour is brightened to keep the overall level. | `crates/sim_preview/assets/textures/aerial_grass_rock_diff_1k.jpg` |

If a licensed asset is added, record its name, creator, URL, licence, required attribution, modifications and local path here and keep the licence text beside the file.
