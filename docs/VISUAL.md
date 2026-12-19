# Preview reference and style guide

The Bevy preview displays the simulation. Start with the reference images for the [island](visual/island.png), [street](visual/street.png), [house](visual/house.png), and [night lighting](visual/night.png). For the Bay quay, see the [before](visual/preview-shore/harbor-before.png) and [after](visual/preview-shore/harbor-after.png) captures.

## Reproduce a reference scene

With a built preview and Pillow installed, run this from the repository root:

```sh
python scripts/capture-visual.py --out target/visual-review harbor house
```

The script uses seed 42 and a fixed minute and camera for each scene. With no scene names it captures all presets. It defaults to `target/debug/sim_preview.exe`. Use `--exe` for another build. The script flags a panic or nonzero exit, a missing screenshot, or a nearly uniform image. Open the PNGs to check appearance. A debug build can take several minutes per scene (the script waits up to 600 seconds, 1200 for `autumn`, and the previewer itself stops 240 seconds after its first frame) because it must simulate up to the requested minute and then load the wide views. See the [build guide](BUILD.md) and [capture script](../scripts/capture-visual.py).

## Style guide (short)

Use a muted, weathered palette. See the [preview style direction](visual/STYLE-DIRECTION.md)
for resident proportions, colour choices and how to draw them.

- **Palette:** muted maritime. Sea: pale teal shallows (0x335f5f) to slate (0x09202b). Land: olive moss (0x56733f–0x7d8a45), ochre dead grass (0x9c8b52), dark peat (0x4a4a34), basalt (0x4b4b4e–0x6b665d), dark shingle beaches (0x5d5a52), snow (0xe4edf0). Painted buildings in weathered brick red, ochre, teal, grey-blue and cream (`scene.rs::PAINT`) against dark slate or rust roofs.
- **Materials:** matte (roughness 0.87–0.95), no photoreal textures. One tileable procedural detail texture on the ground (`terrain.rs::detail_texture`, generated at start-up from fixed noise parameters, nothing to download); the sea is a custom shader (`water.wgsl`).
- **Model complexity:** low-poly, cuboid and cone/ico primitives or small generated meshes; no model over a few hundred triangles except terrain.
- **Scale:** characters ~1.7 m, doors 2 m, house wall 3.8 m, terrain mesh 40 m cells (2.5 m near harbours), road 5-6 m wide.
- **Light:** warm low winter sun, blue ambient, fog tinted by the sky; windows glow when a room is occupied after dark.
- **Naming/organisation:** shaders as `*.wgsl` beside their Rust module (embedded at build time, no runtime asset directory). Third-party assets: none so far; if one is added it goes in [ASSETS.md](ASSETS.md) with source, licence and modifications.

## Where to work

- Terrain colour and ground detail live in `terrain.rs`. Water and surf use `water.rs` and `water.wgsl`, with wind from simulation weather.
- `scene.rs` builds the exterior kit and pictogram signs. `props.rs` places quay equipment such as bollards, crates, nets, and floats. `infra.rs` adds utility poles and street lighting.
- The [feature inventory](FEATURES.md) lists implemented preview behavior. The [handoff](../HANDOFF.md) tracks current visual issues. The original visual audit, requirements ledger, and debug timings are preserved in `git show 3e55142:docs/VISUAL.md`.
