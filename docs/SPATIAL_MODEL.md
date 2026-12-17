# Space and scale

The model uses an island frame in metres, anchored by latitude and longitude. Room keys and town membership are explicit. In the default fixture Kettle Reach occupies rooms 0 through 39. Lantern Bay occupies rooms 40 through 61, offset 20,000 metres. Room indices persist across saves. X and Y are horizontal, Z is floor elevation. Private homes admit household members, and strategic compounds are closed. Parent links encode undirected paths, doors, stairs or the harbor crossing. Each leg reserves one arrival place. The traveler remains assigned to the origin until completion, and an actor in transit cannot accept a conversation.

Ground floors and upper lofts share coordinates. Vertical movement uses an explicit 4 m connection. Local times use Manhattan distance with an extra vertical cost and integer minutes. A ferry journey takes 36 minutes. Weekend leisure can lead residents to visit the other village. Crossing represents scheduled travel abstractly. Neither ferry seats nor navigation through individual waves are modeled.

World data defines footprints, shoreline offset, room anchors and dimensions. Preview geometry derives walls and doors from these measurements. Dining tables and chairs use shared room-local anchors. Stair landings follow the 8 m run between levels. Other furniture, docks, moored vessels, rocks, trees, terrain contours and windows are illustrative. The atlas is a regional sketch. Unloaded terrain between the two local dioramas is not a detailed terrain mesh. Cameras, facing at rest, body tints, walking cycles and small visual offsets to separate occupants do not feed back into the simulation.

To expand to the archipelago, namespace room references by island, and transform per-island coordinates into a camera-relative frame. Each settlement currently requires two meal services. Entering a room uses its anchor and access graph. The renderer has no authoritative wall collision, acoustic model or line of sight.

## Interior movement

[Walk links](../crates/sim_core/src/walk.rs) are rebuilt with the content index. Each parent edge has a path in each direction. Closed buildings use a local X offset along the front wall, a point 3 m inside, the threshold, and an outside approach. Earlier saves use centered doors. Room yaw rotates local +Y toward the parent except for stacked floors. Stair paths follow the opening and leave via a side aisle on the lower floor. Each table row joins a central aisle. The meal reservation includes up to 30 seconds of walking at each end. Benchmarks can have more reservations than modeled chairs.

The kernel and preview sample by cumulative 3D distance within the existing action time. No change to route costs or the order of events. The Bevy path overlay shows the remaining journey and the reserved seat path. These are fixed links. They do not handle movable obstacles, all decorative props, or avoidance between walkers.
