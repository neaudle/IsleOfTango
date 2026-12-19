# Everyday life, work and goods

[Requested feature index](README.md) · Program IDs below match the live Runner.

## Homes with private lives

Program: `homes-with-private-lives`. Rooms, weather and relationships change what residents do at home.

- Give homes real layouts and residents real room choices (`homes-residents-choose-real-rooms`); depends on `reconcile-draft-cottage-rooms-v2`.
- Let households settle in together during snowstorms (`homes-cozy-up-in-a-snowstorm`); depends on `homes-residents-choose-real-rooms`, `winter-snow-builds-and-melts`.
- Let mutual romances develop and change routines (`homes-mutual-romance-has-a-life`); depends on `homes-residents-choose-real-rooms`.

## Clean homes, laundry and baths

Program: `daily-work-at-home`. Dirt, water and hygiene change real household work, social choices and bathing trips.

- Wash and dry dirty clothing, with real social effects (`domestic-wash-and-dry-with-real-water`); depends on `homes-residents-choose-real-rooms`, `utilities-water-supply-and-interruptions`, `clothes-own-and-wear-real-garments`.
- Let households get dirty and give residents a reason to clean (`domestic-rooms-get-dirty-and-cleaned`); depends on `homes-residents-choose-real-rooms`, `utilities-water-supply-and-interruptions`.
- Give residents private showers, baths and real choices (`domestic-private-shower-or-bath`); depends on `homes-residents-choose-real-rooms`, `utilities-water-supply-and-interruptions`, `thermal-room-zones-and-local-warmth`.
- Give the island a warm communal bathhouse (`domestic-communal-bathhouse`); depends on `domestic-private-shower-or-bath`, `power-home-appliances-have-actual-load`.

## The café at human scale

Program: `cafe-life-at-human-scale`. Residents share room space without clipping and do visibly different things, including choosing and reading real books.

- Stop residents from occupying the same spot (`occupancy-residents-dont-stack`).
- Let residents choose a book and be visibly reading it (`leisure-residents-read-real-books`); depends on `occupancy-residents-dont-stack`.
- Make the café visibly busy with different activities (`cafe-watch-four-different-things`); depends on `occupancy-residents-dont-stack`, `leisure-residents-read-real-books`.

## Clothes with a life

Program: `clothes-with-a-life`. Garments are owned, chosen, worn out, mended and visibly replaced.

- Give residents real wardrobes and outfit choices (`clothes-own-and-wear-real-garments`); depends on `figures-fur-and-clothing`.
- Wear out, mend and replace real clothing (`clothes-wear-repair-and-replace`); depends on `clothes-own-and-wear-real-garments`, `cash-real-shop-purchase`.
- Give clothes real fit and residents individual style (`clothes-fit-different-builds-and-tastes`); depends on `clothes-own-and-wear-real-garments`.
- Give clothing shops brands, sizes and real purchases (`clothes-shops-taste-and-stock`); depends on `clothes-fit-different-builds-and-tastes`, `cash-real-shop-purchase`, `settlement-specialty-shops-first`.

## Pockets, bags and borrowed gear

Program: `pockets-bags-and-borrowed-gear`. Real carrying limits change what residents pack, buy, borrow and rent.

- Give worn containers real pockets and fit limits (`carry-fit-by-length-weight-volume`); depends on `clothes-own-and-wear-real-garments`, `foundation-identity-object-custody`.
- Give residents starter bags and useful packing choices (`carry-starting-bags-and-packing`); depends on `carry-fit-by-length-weight-volume`.
- Let straps and bags wear out and get repaired (`carry-wear-mend-and-empty-bags`); depends on `carry-starting-bags-and-packing`, `clothes-wear-repair-and-replace`.
- Give a bagmaker a workshop, real stock and customers (`carry-bagmakers-make-and-sell-bags`); depends on `carry-wear-mend-and-empty-bags`, `cash-real-shop-purchase`.
- Have residents borrow or rent a cart for heavy work (`carry-borrow-or-rent-a-real-cart`); depends on `carry-fit-by-length-weight-volume`, `cash-real-shop-purchase`, `foundation-shared-reserve-transfer-release`.
- Let the resident inspector unfold their pockets (`carry-inspector-show-where-things-are`); depends on `carry-starting-bags-and-packing`.
- Make overloaded trips visibly tiring without trapping residents (`carry-heavy-load-tires-residents`); depends on `carry-fit-by-length-weight-volume`.

## Food, power and neighbors

Program: `food-cold-chain-and-neighbors`. Food stocks, favorites and shared meals change what neighbors do for each other.

- Let food age, spoil and make residents restock (`food-stock-spoil-and-restock`); depends on `salvage-food-counter-ledger`.
- Make fridges and backup generators preserve real food (`food-refrigeration-and-backup-power`); depends on `food-stock-spoil-and-restock`, `power-first-generator-and-dependent-buildings`, `power-outage-repair-restores-real-work`.
- Turn an outage into a neighborhood cookout (`food-outage-neighbor-cookout`); depends on `food-refrigeration-and-backup-power`, `occasion-first-watchable-cookout`.
- Give a beer hall real tables, stock and social nights (`food-beer-hall-social-nights`); depends on `settlement-specialty-shops-first`, `occupancy-residents-dont-stack`.
- Give residents favorite foods they actually choose (`food-favorite-meals-change-real-choices`); depends on `food-stock-spoil-and-restock`.
- Let shared favorite foods bring residents together (`food-shared-favorites-build-friendship`); depends on `food-favorite-meals-change-real-choices`, `occasion-first-watchable-cookout`.
- Let a cook invent a dish and teach another resident to make it (`food-cooks-invent-and-share-recipes`); depends on `food-favorite-meals-change-real-choices`.
- Preserve food to get through a lean week (`food-preserve-a-surplus-for-the-lean-week`); depends on `food-stock-spoil-and-restock`.

## Hydroponic gardens and greenhouses

Program: `hydroponics-from-seed-to-market`. Hobby growers and working farms raise real plants and deliver actual food.

- Grow and serve greens from one hydroponic bed in a seeded scenario (`reconcile-draft-hydroponics-v2`).
- Give hydroponic crops realistic visible growth stages (`hydro-crop-stages-and-growing-conditions`); depends on `reconcile-draft-hydroponics-v2`.
- Let interested residents keep small hydroponic gardens (`hydro-hobbyists-tend-real-home-gardens`); depends on `hydro-crop-stages-and-growing-conditions`, `homes-residents-choose-real-rooms`.
- Make greenhouse growing a real paid profession (`hydro-professional-greenhouse-and-shifts`); depends on `hydro-crop-stages-and-growing-conditions`, `settlement-specialty-shops-first`.
- Let greenhouse failures alter a real harvest and order (`hydro-greenhouse-responds-to-outages`); depends on `hydro-professional-greenhouse-and-shifts`, `power-brownouts-and-blackouts`, `utilities-water-supply-and-interruptions`.

## Household economy with a floor

Program: `household-economy-with-a-floor`. Cash, barter and solidarity change household choices without creating permanent destitution.

- Watch real money and goods change hands in shops (`cash-real-shop-purchase`); depends on `reconcile-draft-shop-depot-stock`.
- Let scarce cash make barter more useful (`cash-tight-households-choose-barter`); depends on `cash-real-shop-purchase`.
- Let Icons help neighbors with practical needs (`icons-practical-help-for-tight-households`); depends on `cash-tight-households-choose-barter`, `icons-do-a-job-no-one-else-can`.

## Places with a job

Program: `places-with-a-job`. Identify distinctive work sites, professions and everyday destinations from real services, props, motions and decisions.

- Give three island work sites distinct reasons to exist (`places-workrooms-with-a-real-purpose`).
- Make trades readable from what people handle at work (`professions-props-that-people-use`); depends on `places-workrooms-with-a-real-purpose`.
- Make everyday destinations worth walking to (`places-small-destinations-worth-the-walk`); depends on `places-workrooms-with-a-real-purpose`.

## From component to finished thing

Program: `components-to-use`. Watch components move through suppliers, trucks, workstations and installation; missing inputs change choices and the observer can follow why.

- Assemble a real object from parts on two workstations (`components-first-real-workshop-assembly`); depends on `salvage-repairable-tool-part`.
- Link suppliers, carriers, and a workshop around a real order (`components-follow-the-order-across-town`); depends on `components-first-real-workshop-assembly`, `freight-first-working-land-vehicle`.
- Let the observer follow one incident from cause to recovery (`incidents-follow-visible-causes`); depends on `resilience-neighbors-restore-a-service`, `components-follow-the-order-across-town`.

## A cargo trip with a reason

Program: `lamp-in-fog`. Follow the same lamp part from pickup to installation and see it help a crew in fog; compare an unstocked run.

- Follow one real cargo trip from need to delivery (`playtest-follow-the-purpose-of-a-trip`).
- Show what a delivered lamp changes in fog (`follow-095f85c8064e-show-what-a-delivered-lamp`); depends on `playtest-follow-the-purpose-of-a-trip`.

## Icons at work

Program: `icons-at-work`. The island's named mech residents use different capabilities to do real civic work with visible dependencies and limits.

- Give Tanny or Jetty a visible, uniquely Icon task (`icons-do-a-job-no-one-else-can`); depends on `resilience-neighbors-restore-a-service`.
- Show different Icon bodies doing different everyday work (`icons-distinct-platforms-in-use`); depends on `icons-do-a-job-no-one-else-can`.
- Make Icons manage charge, work and docking (`icons-charge-use-reserve-and-docking`); depends on `icons-do-a-job-no-one-else-can`, `power-first-generator-and-dependent-buildings`.
- Let the observer optionally dispatch an Icon to a real incident (`icons-optional-emergency-rush-dispatch`); depends on `icons-charge-use-reserve-and-docking`, `foundation-causal-links-one-history`, `resilience-neighbors-restore-a-service`.
