# Preview, News and audio

[Requested feature index](README.md) · Program IDs below match the live Runner.

## See the island as one ecosystem

Program: `island-ecosystem-observer`. Explore live island flows and recent history in the main view, from individual people to the entire island.

- Make an island-wide ecosystem view (`ecosystem-map-island-at-a-glance`).
- Follow island supplies, outages and detours (`ecosystem-inspect-flows-outages-and-stocks`); depends on `ecosystem-map-island-at-a-glance`, `food-refrigeration-and-backup-power`, `ferry-outage-take-the-long-way`.
- Make important island events inspectable after they happen (`ecosystem-replay-things-you-missed`); depends on `ecosystem-map-island-at-a-glance`, `food-outage-neighbor-cookout`, `foundation-causal-links-one-history`.
- Integrate island layers into the main Preview camera (`ecosystem-main-view-context-and-zoom`); depends on `ecosystem-map-island-at-a-glance`.
- Put clickable data views in the map, News and inspectors (`ecosystem-charts-where-you-need-them`); depends on `ecosystem-main-view-context-and-zoom`.
- Show the favor behind a resident's new route (`preview-show-why-a-favor-changes-a-trip`); builds on the social-story work that has already landed.
- Show the cottage room graph in the existing cutaway (`preview-cottage-doors-and-real-room-use`); depends on `reconcile-draft-cottage-rooms-v2`.
- Follow hydroponic greens from their bed to a real meal (`preview-hydroponic-bed-to-dinner`); depends on `reconcile-draft-hydroponics-v2`.
- See water, wastewater and power interruptions in the main view (`preview-district-services-and-room-closures`); depends on `utilities-water-supply-and-interruptions`, `power-outage-repair-restores-real-work`.
- Follow an interrupted trip from the main camera (`preview-local-travel-and-incident-focus`); depends on `airstrip-first-scheduled-flight`.

## An island you can hear

Program: `island-soundscape`. Hear real weather, places and selected everyday actions without losing the quiet.

- Give the coast and rooms a grounded soundscape (`sound-real-coast-and-room-ambience`).
- Make selected doors, footsteps and work audible (`sound-visible-actions-have-a-sound`); depends on `sound-real-coast-and-room-ambience`.

## News worth watching

Program: `news-editorial-and-original-events`. Readable stories in an optional live island broadcast with retained causal detail.

- Watch actual News output and keep only stories worth showing (`news-editorial-pass-watch-real-output`).
- Turn real News gaps into distinctive island events (`news-editorial-pass-create-distinctive-stories`); depends on `news-editorial-pass-watch-real-output`.
- Give News a live island broadcast and a detailed incident log (`news-island-live-broadcast`); depends on `playtest-news-follow-at-max`, `ecosystem-replay-things-you-missed`.

## Standalone requested work

- Land and try the private in-game feedback panel (`private-playtest-feedback-first-pass`).
- Diagnose ground fishing and incorrect café activity labels (`fix-ground-fishing-and-cafe-label`).
