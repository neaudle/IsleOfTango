# Objects and everyday chores

To see what residents cook, carry, borrow, and mend, run the chores example from the repository root:

```sh
cargo run --release -p sim_cli --example chores -- 42 14
```

The arguments are the seed, days, and an optional resident count. The report includes event counts, examples of what happened, and household stock at the end.

## Where things go

A broom or a boat has its own identity, location, owner, and condition. It can be in a room, in a resident’s hands or work kit, or in a container. A loan records the borrower and due time and leaves ownership with the lender. Meals, groceries, and supplies are counted in stacks. Homes have a larder and cupboard, shops have shelves or a pantry, and workplaces have tool cabinets. Residents can reach storage in rooms they can enter. They can carry two household objects in their hands and three workplace tools in their work kit.

## Follow a chore

- A resident cooking at home checks the household’s ingredients and looks for equipment in their hands, in the room, or in the cupboard. Missing equipment or ingredients can lead to shopping or asking a neighbour. For a doorstep loan, someone has to be home and trust the borrower. A close friend with a spare may give it away. Overdue loans can cost trust.
- A conversation can interrupt a chore. The resident can pick up where they left off in the same room, or abandon the unfinished chore after eight hours. Some chores go faster when another household member joins.
- Finished chores can put goods away, produce a meal, or make a room cleaner. Dirt and dirty dishes build up, and a dirty home makes rest less effective. Tools wear with use, and a spent tool can break. Shops can run out between restocks.

Watch for `lend`, `return`, and `broke` in the object events, and `broken`, `resumed`, and `abandoned` in the chore events. The first shopper to reach the last item gets it. A separate contest event is currently outside the model.

## Source and tests

- [Chore rules and month-long acceptance test](../crates/sim_core/src/chores.rs), including a save and resume comparison
- [Object movement, loans, and wear](../crates/sim_core/src/objects.rs) and [inventory validation and tests](../crates/sim_core/src/inventory.rs)
- [Shop restocking and workplace recipes](../crates/sim_core/src/production.rs) and [chores example](../crates/sim_cli/examples/chores.rs)
