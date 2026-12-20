# Places and movement

[Back to the feature list](FEATURES.md). These notes include observations and limits from earlier builds. “The kernel” means the part of the simulation that decides what residents do and keeps the island’s state.

## World and content

- Kettle Reach and Lantern Bay are the two main settlements. Storm Cape Light is reached by trail from Lantern Bay, and Kittiwake Island by its own ferry.
- Seeded sea stacks, skerries, and upland cinder cones with crater floors.
  Terrain also includes sea cliffs, tidal flats, and lava fields, with an
  authored airstrip and former military sites. This is one island, not an
  archipelago generator.
- Wild destinations residents can walk to for open-air hobbies.
- Settlements, rooms, objects, services and resources each have a name, and the content files refer to them by that name.
- Material-processing recipes are also referred to by name. Their inputs must come from the same settlement, and they use the workplace's own storage.
- The content files say which rooms belong together, which room contains which, where the doors, stairs and counters are, and who may go in (anyone, or only some people).
- Each household has its own beds and dining tables, and each resident keeps the same seat.
- Each room is open to staff only, to the household only, to everyone, or closed.
- Content items keep a fixed number (their ordinal, or place in the list), so a replay or a moved save always lines up.
- When an active save is loaded, the game works out again what each resident was doing from the times their actions end. Older development saves cannot be loaded.
- A third, tiny settlement is used only to test layout and loading saves.
- Made-up rosters of residents are used to test how the game scales and to time it.
- Islands, landmarks, climate, housing, jobs and fictional 2410 context.

## Spatial behavior

- Places on the island are measured in metres, and each room keeps a fixed index number from the content files.
- The cost of a walk adds up the distance along the grid (east-west plus north-south, not diagonal) and the climb, over the walking links the content lists.
- Doors, stair landings, aisles between tables and the paths to beds are all placed inside each room.
- Any walk can be made in reverse, and a room holds only a limited number of people.
- A route is checked to see whether the walker may go in: a public place, a household or a staff area.
- A resident does not pick a place they are not allowed to reach. When the best option at a decision has no permitted route from where they stand, they take the next best one instead, and so on. Only the top three options are checked, to keep the cost to about one route search per decision, so a fourth unreachable option in a row can still fail on the way. The option passed over is marked "unroutable" in its reasons, and the option taken names what it was taken over, so `Sim::why` (the readout of why a resident chose what they did) can explain it. Plans already under way, such as a workshop job or the next leg of a walk, are not re-checked.
- Before a storm or in a cold snap, a resident who looks in on a vulnerable neighbour knocks at the neighbour's doorstep (the room the home opens onto). They used to aim at the home itself, which is private to its household, so every such walk failed for lack of a permitted route.
- Ferries cross between settlements on a timetable.
- Ferry seats are shared in both directions. The Bay crossing has 16 seats and takes 36 minutes in clear weather. Kittiwake has eight seats and takes 24 minutes. See [map and movement](SPATIAL_MODEL.md).
- The preview takes paths, positions and who is in each room from the simulation. It does not work them out itself.
- The island's roads are laid out from the shape of the land for the seed (`Sim::network`, `sim_cli --roads`). They include the road in each settlement, tracks to landmarks, and routes that follow the contour lines and join existing roads. They also include bridges with a gentle slope over narrow gaps, shortcut loops where many people would walk, smoothed curves, and places left cut off.
- Homes stand in rows along streets instead of out on the moor. In Kettle Reach the main street runs from the harbour up to the square below the market walk. Two side streets leave that square: one south to the hall yard and one east to the workshop. In Lantern Bay the homes line both sides of the street from the ferry landing up to the pier walk. Each home's door faces its street: a room's optional `face` point (in `content/rooms/`) sets which way its door looks; without one the door faces the parent room. Homes are 8 m apart edge to edge and sit 8 m back from the middle of the street (6 m for the four large annexes), all within about 200 m of the town centre. The test `homes_line_streets` checks road distance, overlap and distance to the centre. Limits: the streets themselves are still the straight civic paths the router lays between buildings. Gardens behind the houses are not drawn. In Lantern Bay the homes' own footpaths join the pier walk beside the ferry road rather than the road itself, because that road belongs to the ferry landing's network. The Holts' house (Tern) opens onto the harbour, where Eva works, so its footpath runs beside the main street down to the quay. No preview capture has been taken of the new layout yet.
