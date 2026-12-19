# World, travel and services

[Requested feature index](README.md) · Program IDs below match the live Runner.

## A working coast

Program: `working-coast`. Harbors meet open water and give residents and boats real reasons to use the coast.

- Build Lantern Bay out into the sea (`coast-berths-meet-open-water`); depends on `fable-implement-harbor-shore-style`.
- Size harbor basins for the work they do (`coast-size-harbors-by-traffic`); depends on `coast-berths-meet-open-water`.
- Put fishing and service boats to work (`coast-boats-have-real-work`); depends on `coast-berths-meet-open-water`, `real-ferry-boat-and-passengers`.
- Let residents swim and occasionally need rescue (`coast-swimming-and-rescue`); depends on `coast-berths-meet-open-water`, `resilience-neighborhood-clinic`.

## The ferry and the long way round

Program: `land-and-ferry-mobility`. A large working ferry can go out of service and a believable land route matters.

- Give the existing ferry a larger working vessel (`ferry-larger-vessel-real-decks`); depends on `real-ferry-boat-and-passengers`, `coast-berths-meet-open-water`.
- Give the ferry serviceable parts and rare downtime (`ferry-serviceable-subcomponents`); depends on `ferry-larger-vessel-real-decks`, `components-first-real-workshop-assembly`.
- Build trail networks that look like people made them (`trails-built-around-terrain-and-use`); depends on `travel-across-open-ground-with-real-barriers`.
- Let ferry downtime send residents around the inlet (`ferry-outage-take-the-long-way`); depends on `ferry-serviceable-subcomponents`, `trails-built-around-terrain-and-use`, `foundation-one-world-access-query`, `foundation-shared-service-availability`.
- Design roads that fit terrain and real traffic uses (`roads-civil-alignment-and-crossings`); depends on `foundation-one-world-access-query`, `freight-first-working-land-vehicle`.
- Put a little actual traffic on the roads (`roads-light-traffic-yields-and-passes`); depends on `roads-civil-alignment-and-crossings`, `road-owner-atvs-and-motorcycles`.
- Move tagged cargo through a scarce ferry connection (`freight-tagged-cargo-through-ferry-connection`); depends on `foundation-shared-reserve-transfer-release`, `freight-first-working-land-vehicle`, `real-ferry-boat-and-passengers`.

## An airstrip that serves the island

Program: `island-air-service`. Visible flights create useful connections and rare incidents create meaningful recovery.

- Reopen the existing airstrip and run a real flight (`airstrip-first-scheduled-flight`).
- Give flights weather delays and a rare accident response (`airstrip-weather-and-rare-incident`); depends on `airstrip-first-scheduled-flight`, `resilience-neighborhood-clinic`.

## Road freight with stakes

Program: `road-freight-with-stakes`. Watch named drivers move real goods to shops and see missed loads change what people can do.

- Watch a small truck deliver a real shop order (`freight-first-working-land-vehicle`); depends on `reconcile-draft-shop-depot-stock`.
- Make a missed road delivery cost someone a shift (`freight-missed-load-changes-next-shift`); depends on `freight-first-working-land-vehicle`.
- Give nearby shops competing routes and a shared vehicle (`freight-operate-two-road-routes`); depends on `freight-missed-load-changes-next-shift`.

## Road vehicles and recovery

Program: `road-vehicles-and-recovery`. Owned vehicles and road disruptions visibly change plans.

- Let a loaded truck break down and get recovered (`road-truck-breakdown-and-tow`); depends on `freight-first-working-land-vehicle`.
- Give residents ATVs and motorcycles they actually use (`road-owner-atvs-and-motorcycles`); depends on `freight-first-working-land-vehicle`.
- Let a rare rider accident call out help (`road-rider-accident-and-rescue`); depends on `road-owner-atvs-and-motorcycles`, `resilience-neighborhood-clinic`.
- Save a stranded food delivery or turn it into a cookout (`road-rescue-perishables-or-cookout`); depends on `road-truck-breakdown-and-tow`, `food-stock-spoil-and-restock`, `food-outage-neighbor-cookout`, `foundation-causal-links-one-history`.

## Settlements with distinct jobs and buildings

Program: `settlement-network-character`. More small settlements form a network rather than extra dots on the map.

- Add more distinctive settlements beyond the first two (`settlements-expand-distinct-outposts`); depends on `settlement-grow-living-hamlets`, `trails-built-around-terrain-and-use`.

## Settlements with a purpose

Program: `settlements-with-a-purpose`. Build recognizable small settlements with different services, trips worth taking, and homes that work differently.

- Open three small shops with different reasons to visit (`settlement-specialty-shops-first`); depends on `reconcile-draft-shop-depot-stock`.
- Add two small settlements that earn their place (`settlement-grow-living-hamlets`); depends on `settlement-specialty-shops-first`.
- Give island homes visible variety without losing readable layouts (`settlement-houses-tell-you-who-lives-there`); depends on `settlement-grow-living-hamlets`.

## Settlements build and rebuild themselves

Program: `settlements-build-and-rebuild`. Housing and facility demand create physical projects worked by actual construction crews.

- Give construction real projects, parts and crew time (`build-projects-with-stages-and-materials`); depends on `foundation-shared-reserve-transfer-release`, `components-first-real-workshop-assembly`, `places-workrooms-with-a-real-purpose`.
- Let builders repair or rebuild after actual damage (`build-repair-or-rebuild-a-damaged-building`); depends on `build-projects-with-stages-and-materials`, `weather-rare-storms-damage-homes`.
- Let housing pressure create a real house project (`build-houses-when-households-need-them`); depends on `build-projects-with-stages-and-materials`, `homes-residents-choose-real-rooms`.
- Let neighborhoods build one needed small facility (`build-facilities-for-observed-demand`); depends on `build-houses-when-households-need-them`, `settlement-grow-living-hamlets`.

## The living wild island

Program: `living-wild-island`. See seasonal animals, finite local stocks and residents' different routes and outings as part of the same landscape.

- Let people see the island's existing wildlife (`wild-visible-seasonal-fauna`).
- Add a limited seasonal hunting outing with an ecological consequence (`wild-hunting-uses-real-stocks`); depends on `wild-visible-seasonal-fauna`.
- Let residents choose safe off-trail routes and learn new paths (`travel-across-open-ground-with-real-barriers`); depends on `trail-tread-lifecycle`.
- Let the tide open and close a real crossing (`coast-tide-gates-a-real-crossing`); depends on `foundation-one-world-access-query`.

## Winter that sticks and storms that matter

Program: `snow-and-weather-damage`. Weather changes what residents see and whether their homes and routes work.

- Make accumulated snow visible and persistent (`winter-snow-builds-and-melts`).
- Let deep snow change trips and work (`winter-snow-changes-the-day`); depends on `winter-snow-builds-and-melts`.
- Make a rare severe storm leave real house damage (`weather-rare-storms-damage-homes`); depends on `resilience-surge-breaks-shared-infrastructure`, `maintenance-care-for-buildings`.

## Keeping the town working

Program: `town-maintenance-and-water`. Follow building wear, clogged gutters, water and sewage service, breakdowns and the work that restores daily life.

- Let residents spot and clear a clogged gutter (`maintenance-gutter-before-overflow`).
- Give residents a routine for keeping buildings usable (`maintenance-care-for-buildings`); depends on `maintenance-gutter-before-overflow`.
- Give one settlement visible water storage and real outages (`utilities-water-supply-and-interruptions`).
- Make wastewater stoppages visibly close part of a settlement (`utilities-wastewater-and-flooded-rooms`); depends on `utilities-water-supply-and-interruptions`, `maintenance-care-for-buildings`.

## When the lights go out

Program: `island-power-and-outages`. Players can follow power supply, visible service interruptions, repairs, and how heat and appliance availability change residents’ lives.

- Give the island a real generator and dependent buildings (`power-first-generator-and-dependent-buildings`).
- Let a power failure change the village until crews fix it (`power-outage-repair-restores-real-work`); depends on `power-first-generator-and-dependent-buildings`.
- Distinguish brownouts from blackouts in the world and map (`power-brownouts-and-blackouts`); depends on `power-first-generator-and-dependent-buildings`, `power-outage-repair-restores-real-work`.
- Give homes powered appliances that people really use (`power-home-appliances-have-actual-load`); depends on `power-brownouts-and-blackouts`, `homes-residents-choose-real-rooms`.
- Simulate room heat and HVAC without a tile-by-tile island tax (`thermal-room-zones-and-local-warmth`); depends on `power-home-appliances-have-actual-load`.
- Let residents gather by warmth or step outside to cool off (`thermal-residents-follow-comfort`); depends on `thermal-room-zones-and-local-warmth`.

## When the island breaks

Program: `island-recovery`. See how natural hazards and ordinary breakage disrupt services, how residents help or seek care, and what it takes to recover.

- Make one storm damage something people rely on (`resilience-surge-breaks-shared-infrastructure`); depends on `lantern-bay-surge-prep`.
- Let neighbors bring parts and reopen what broke (`resilience-neighbors-restore-a-service`); depends on `resilience-surge-breaks-shared-infrastructure`.
- Give a local clinic real patients, staff, and capacity (`resilience-neighborhood-clinic`); depends on `resilience-surge-breaks-shared-infrastructure`.
- Give service vehicles real reasons to differ (`resilience-transport-roles-are-distinct`); depends on `freight-operate-two-road-routes`, `resilience-neighborhood-clinic`.
