# 0003: One space, from room to archipelago

Status: started 17 December 2026. Slices 1 to 3 landed (uncommitted); the rest is a plan.

## Problem
Coordinates are already one island frame in metres (Lantern Bay's rooms start at x = 20,000). What is split is **topology**. A resident is always a room index (`Agent.room`) and moves only along authored room-graph legs. Landmarks are not rooms, so work at a landmark is abstract. Regional roads yield only distances (`RoadNetwork::distance`). Towns are joined by a 36 minute ferry teleport. The preview mirrors this: detailed settlement plates plus a separate regional terrain mesh.

## Target
- A position is `WorldPos { island, xyz }`. Rooms, streets, regional roads and (later) sea lanes are all just ground a leg can run over.
- A resident is either **in** a place (room anchor or free point) or **on** a leg sampled by distance. Same rules at every camera distance.
- Rooms stay the unit of capacity, access and furniture. They stop being the only unit of *location*.
- Archipelago: `WorldPos.island` namespaces; each island carries a lat/lon anchor so cross-island distance and a camera-relative frame can be derived. Room ids become `(island, room)` at that point.

## Slices
1. **Done.** `WorldPos`, `HOME_ISLAND`, `Position.world`; `RoadNetwork::path` (polyline of the route `distance` times); `Sim::regional_leg(settlement, landmark)` returns a `Leg` sampled anywhere along it. Tests in `sites.rs`.
2. **Partly done** (rooms for far landmarks, trails worn as streets, hiking outings, basalt work expeditions; other resources, packed meals and tools remain). Expedition act: a resident leaves a door, walks the regional leg (time from `regional_minutes`, pace and terrain), works at the landmark, returns. Needs a free-point location on `Agent` (`at: Option<WorldPos>` while off the room graph) and persistence that tolerates it. Replace the abstract resource-site supply with this for one resource first (Basalt Cut).
3. Ferry becomes a leg over water between harbour rooms (position visible mid-crossing); the same mechanism later carries inter-island sea lanes.
3b. **Done.** `Ground` and one preview ground and road style, plates removed.
4. Preview (rest): draw residents at any `WorldPos` with one scene graph (settlement detail streams in around the camera instead of fixed plates). Retire the plate/regional seam in `terrain.rs`.
5. Archipelago: island anchors, `(island, room)` ids, camera-relative origin.

## Risks
Doctor bounds are tuned against room-only movement; expeditions will move meal and fatigue statistics. Re-baseline after slice 2. `Agent.room` has about 218 uses, so free points must be an additive field, not a replacement, until slice 2 proves out.
