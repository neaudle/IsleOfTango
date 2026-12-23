# Objects and everyday chores

To see what residents cook, carry, borrow, and mend, run the chores example from the repository root:

```sh
cargo run --release -p sim_cli --example chores -- 42 14
```

The arguments are the seed, days, and an optional resident count. The report includes event counts, examples of what happened, and household stock at the end.

## Where things go

A broom or a boat keeps its own record as it moves. The record says where it
is, who owns it, how worn it is, and whether someone borrowed it. The lender
still owns it while it's on loan. Meals, groceries, and other goods that don't
need their own records are counted instead.

A thing should be more than a label when its identity or history matters. A particular repaired kettle, a favorite coat, a borrowed chisel or a loaf made by someone can be an object of attachment. Use real ownership, condition, provenance, sensory qualities and recorded experiences to explain why, when available. Show the thing and where it is, not just a stock count; distinguish the facts the island actually knows from a resident's opinion. Do not invent a sentimental biography for every item. A meaningful one can emerge from the same ordinary rules as everything else.

Both kinds take up space in the same container. A resident must be able to
reach the storage and have room to carry what they take. Moving an object
does not, by itself, sell it or return a loan. A return only counts after the
object reaches its destination.

## Follow a chore

- A resident cooking at home checks the household’s ingredients and looks for equipment in their hands, in the room, or in the cupboard. Missing equipment or ingredients can lead to shopping or asking a neighbour. For a doorstep loan, someone has to be home and trust the borrower. A close friend with a spare may give it away. Overdue loans can cost trust.
- A conversation can interrupt a chore. The resident can pick up where they left off in the same room, or abandon the unfinished chore after eight hours. Some chores go faster when another household member joins.
- Finished chores can put goods away, produce a meal, or make a room cleaner. Dirt and dirty dishes build up, and a dirty home makes rest less effective. Tools wear with use, and a spent tool can break. Shops can run out between restocks.

Watch for `lend`, `return`, and `broke` in the object events, and `broken`, `resumed`, and `abandoned` in the chore events. The first shopper to reach the last item gets it. There's no separate event for the two shoppers competing for it.

## Source and tests

- [Chore rules and month-long acceptance test](../crates/sim_core/src/chores.rs), including a save and resume comparison
- [Object movement, loans, and wear](../crates/sim_core/src/objects.rs) and [inventory validation and tests](../crates/sim_core/src/inventory.rs)
- [Shop restocking and workplace recipes](../crates/sim_core/src/production.rs) and [chores example](../crates/sim_cli/examples/chores.rs)
