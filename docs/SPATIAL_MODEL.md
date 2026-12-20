# How residents move around the island

## Rooms and routes

The island has a coordinate system in metres anchored by latitude and longitude. X and Y mark horizontal position, and Z marks elevation. Each room has a key and belongs to a settlement. Keep its existing number stable so older saves can still find it.

A resident follows links between rooms. A link can be a doorway, stairs, a path, or a ferry crossing. For each leg the resident reserves a place at the destination and stays assigned to the origin room until arrival. Residents can't accept a conversation while they're on the way. Room access still applies along the route. For example, private homes admit members of the household. The game can reuse a search from the same starting room for people who can enter the same rooms. A change to access or room connections clears those results; it does not rewrite trips already underway. See the [route cache](../crates/sim_core/src/access/cache.rs).

Outlying landmarks with a road connection become outdoor destinations. Their paths follow the mapped roads and their walking times depend on distance and climb. Walkers wear these trails like local streets. The preview can show where a resident is along a trail while the simulation tracks the current leg.

## Ferries

The two crossings have their own settings in the room data. Seats are shared across both directions on each crossing.

| Crossing | Clear-weather time | Seats | Authored fog delay |
| --- | ---: | ---: | ---: |
| Kettle Reach to Lantern Bay | 36 min | 16 | 12 min |
| Kittiwake crossing | 24 min | 8 | 15 min |

Both stop new departures above 48 km/h wind. Travelers turned back by wind can retry at the next three-hour weather sample. The simulation checks conditions at departure and keeps the resulting trip time once the ferry is underway. A lit lighthouse can reduce the fog delay. The Preview shows the crossing; these settings belong to the simulation.

## What the preview draws

Room data tells Preview where to put walls, doors, and some furniture. The island terrain blends flat room and street foundations into the surrounding relief. Trees, rocks, and many props are illustrative.

Indoors, walk paths use fixed links between destinations. A resident can approach a bed from the foot, take the stairs around the loft opening, or follow an aisle to a reserved dining seat. The preview’s path overlay shows the remaining walk and any reserved seat path. These paths do not handle movable obstacles or walkers avoiding each other. Camera position and small visual offsets do not affect simulation choices.

## Source

- [Room access and ferry settings](../crates/sim_core/src/layout.rs) and [trip execution and ferry tests](../crates/sim_core/src/actions.rs)
- [Bay ferry](../content/rooms/bay/0043-bay-ferry.toml) and [Kittiwake ferry](../content/rooms/kittiwake/0075-kitt-ferry.toml)
- [Outlying trails](../crates/sim_core/src/outposts.rs), [terrain](../crates/sim_core/src/geography/ground.rs), and [indoor walk links](../crates/sim_core/src/walk.rs)
