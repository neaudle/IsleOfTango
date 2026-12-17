# 0002 / State ownership and consistent detail

Accepted 2026-12-17. Updates [0001](0001-kernel.md).

- The kernel used Bevy ECS for a single component retrieved through an ordinal-to-entity table. A private ordered roster removes a redundant identity and makes the serialized roster directly usable. Rendering keeps its own ECS.
- A resident's action end is authoritative. Rebuild the queue from those times and derive the day from the clock. This also removes the unreachable comparison of the current day against itself.
- Store count and wear together at the holder. A spent tool disappears even when carried. Tools of a given kind have no independent serial number. A future need to track individual provenance would change this decision.
- Record payloads at append time. Editing the most recent event after another operation had caused a tool handover to lose its own payload.
- Index authored places once. Removed the unused resolution enum and duplicate road construction. A resource marker conveys activity, without changing how the site is simulated. Require a measured bottleneck before introducing different simulation rules by distance.
- Keep content v2 and use save v3. Retired the fixed-layout v1 importer and old save layouts. Rebuild development scenarios from their seed and current content.
