# Game-owned asset request: Reach repair bench vise

This job gives the preview a recognizable working vise to replace the existing
blockout at the Reach repair bench. Assets makes the mesh; the Game job owns the
binding and the final screenshot.

## repair-bench-authored-vise
Title: Put an authored vise on the Reach repair bench
Role: presentation
Verify: check
Size: medium
Evidence: screenshot
Starting: crates/sim_preview/src/furniture.rs, crates/sim_preview/src/interior.rs
AssetRequest: {"mode":"assets","path":"crates/sim_preview/assets/models/tango/workshop/bench_vise.glb","scene":"The existing workbench in the Reach repair room, replacing its primitive vise","work":"Model a low-poly cast-iron bench vise with a visible jaw gap, worn paint and a short screw handle. Match the current roughly 0.65 m vise footprint, orient its jaw toward the aisle, and leave the worktop and all unrelated tools alone."}
Brief:
  Wire the requested model into the actual Reach repair bench, replacing only the
  current box-shaped vise. Keep its scale, orientation, room cutaway visibility,
  work surface, access and resident activity positions. Do not regenerate or
  duplicate the delivered GLB. Keep the existing room and work behavior.
Acceptance:
- The vise is recognizable at normal room zoom; its base sits on the existing bench and the jaws face the aisle.
- The primitive vise is gone, but the bench, tools, repair activity and room visibility still work.
- Capture the actual Reach repair room and the working side of the bench, not a separate model render.
