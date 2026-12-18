# Physical objects and everyday activities

Owner modules: `things.rs` (registry), `objects.rs` (movement, loans, wear), `households.rs` (generated containers and stock), `chores.rs` (the activity mechanism), `production.rs` (workplace recipes, shop shelves). Content: `content/craft/chores/`, items 0157-0173, shelf recipes `content/recipes/*/0110-0136`.

## Model

- **One authority.** Every individual object (boat, tool, household equipment) is one entity in the `things` ECS world with Serial, Of(kind), Instance(item), Owned(owner), Lent(loan), Handled(handler), Durability, Defects and Whereabouts. Stackable goods (meals, groceries, supplies) stay counted `ItemStack`s in agent or container inventories. Nothing is stored twice; `check()` validates every container and object after every test run.
- **Places.** `Room`, `Carried(resident)`, `Stored(container)`. Two hands for household things (`HANDS`), a work belt of three for workplace tools (`WORK_KIT`).
- **Owners.** `Nobody`, `Person`, `Household(home)`, `Workplace(room)`. A loan keeps the owner and records borrower, due time and chasing.
- **Containers.** Every home has a generated `-larder` and `-cupboard`; each settlement's shop room has a shelf (`-shelf` or the existing `-pantry`). Residents reach only containers in rooms they can enter.
- **Wear.** Tools wear in uses; a spent tool is removed ("broke"). Missing or worn equipment changes which chores succeed.

## Chore mechanism

Offer (`planning.rs`, scored like any option) -> begin (`begin_chore`: equipment from hands, room, home cupboard, then a neighbour's loan; stores consumed; failures write `Agent.lacks`) -> work (a Personal act, `Agent.chore_run`) -> settle (`complete_chore`, put away, products) or break off when a conversation takes the resident (`break_off`, state kept in `Agent.task`), resume later, abandon after 480 minutes. Crew chores halve the time when a household member joins. Chores: cook (3 recipes), sweep, wash up, wash linen, tidy, put away shopping, buy groceries, mend, oil and whet, fetch back left things, borrow, return.

Loans: neighbours lend at the doorstep only when a household member is in and trusts the asker; a good friend with two of a kind gives one away. Loans are chased daily (`chase_loans`: trust drops, "overdue" logged). Workplace tools move through cabinets (`borrow_tool`, `return_tools`, `hand_over`).

Consequences: dirt and unwashed dishes accumulate per home (`State.upkeep`), a dirty home lowers rest, shared meals bond, shelves run out and are restocked by workplace recipes (`SHELF_TARGET`).

## Observation

Events: `Payload::Object { thing, item, from, to, owner, act }` (system `objects`: take, place, set, lend, handover, return, overdue, give, bought, broke, made) and `Payload::Chore { chore, stage, minutes, with }` (system `chores`). Resident inspection shows carried things and lacks. Handover events keep the chronicle's tool-in-help story.

## Acceptance scenarios

Covered by `chores.rs::acceptance::a_village_lives_on_its_objects` (30 days, 89 residents, seed 42, no scripting; includes save/resume at day 10 compared with the uninterrupted run) plus `inventory.rs` tests (authored meals, container validity, tool wear and transfers over a month, restore).

| # | Scenario | Evidence |
| --- | --- | --- |
| 1 | ingredients -> meal -> eat | cook chores, `home_meals`, larder stack changes |
| 2 | borrow, use, return | `lend` and `return` events |
| 3 | missing equipment -> buy or ask | `bought`, `lacks`, neighbour asks |
| 4 | shared storage without loss | `check()` validates containers and objects |
| 5 | workplace transforms resources | shelf recipes, `made` events |
| 6 | transport | `take`/`place`, haul, buy-then-put-away |
| 7 | wear influences later activity | `broke`, mend and maintain chores |
| 8 | interrupted activity persists | `Broken`/`Resumed`/`Abandoned` stages |
| 9 | cooperation | crew chores, shared meals |
| 10 | shortage changes behaviour | `Failed` stages then shopping or asking |
| 11 | save/resume | restored run matches objects and upkeep |
| 12 | multi-day village | the acceptance test and `examples/chores.rs` |

Run the harness: `cargo build --release -p sim_cli --example chores` then `target/release/examples/chores.exe 42 40` (seed, days, residents).

## Known limits

- Competition for a last item is only implicit (first to the shelf wins); no dedicated contest event.
- Small settlements' shelves have fewer recipes and run dry sooner.
- Sweeping does not keep pace with dirt in every home (about 1,500 dirt over 34 tracked homes after 14 days).
- Presentation: events carry the data; no preview pose shows the carried object yet.
