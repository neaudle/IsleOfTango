# How the simulation runs

## What to simulate

Model the things a computer can track well: who has the spare part, where the
ferry is, how long the land route takes, and who changes their plans when a
sailing is canceled. Simplify things that are costly or hard to model
believably, like continuous engine physics or a full conversation. A short
repair step or a remembered conversation is enough if it keeps the cause and
its consequences intact.

Ask what would change if the detail were removed. If it changes a resident's
choice, what someone else can do, or what a viewer can notice, keep that part
in the shared world. If it only changes the motion, the Preview can show it
without making the island calculate it for everyone. Measure before making a
cheap rule more detailed or spreading it across more threads.

## Finish, choose, start

The clock queues one activity ending for each resident. Sometimes several residents finish in the same minute. The simulation first finishes all of their activities. Then it works out each resident's next plan, with every plan looking at the same world and none able to change it. Then it tries the plans one at a time in resident ID order. A resident who loses a reservation waits and chooses again. Needs change as an activity's time passes, so the values on screen show the last update.

Residents weigh what they can do nearby against the time of day, their needs, preferences, duties and relationships. A plan can include several travel legs before the activity itself. For a conversation, the resident considers a small sample of the people in the same room. An accepted invitation can interrupt work, rest or personal time. The time already spent counts, and both residents finish the shared activity together. Icons follow a service cycle in place of the usual hunger and sleep routines.

## What a resident knows

A resident can find the café closed by reading the sign on arrival, or hear about it during a conversation. They keep a dated belief about the local counter, including where it came from and how sure they are. Trust in the speaker affects confidence. If a new account conflicts with a current one, the resident remembers hearing it and keeps their current belief. A credible local report from today can send them to the shop instead. The plan trace shows the options they weighed. The reroute count is for residents whose choice changed because of the report.

## Help and favors

Someone who owes a favor gives that person more priority when looking for company. In spontaneous help exchanges, a resident with at least 120 strain can ask for help with their task. Otherwise they offer help. If accepted, both spend 30 minutes helping, and the help relieves some of the recipient's strain. It can repay an existing favor or leave the recipient owing one. Repeated help in the same direction still counts as one favor. A refusal leaves the debt as it was. See [Social life](SOCIAL.md) for what can happen when a favor goes unreturned.

## Supplies and weather

Meal counters get stock each day. Edible harvests such as kelp and berries can add to their local counter's stock at one meal per kilogram. Harvesters leave a quarter of an edible source's capacity in place, so a shift can end without a harvest. Other materials go to designated stores with capacity limits.

A workplace recipe can run when its inputs are available above the daily-use reserve and there is room for the result. For example, cable and basalt can become a fishing net. A failed recipe check leaves the ingredients in stock. Residents can use tools from workplace cabinets or carry them, and a worn-out tool can be retired and replaced when materials are available. The rules cover specific supplies, recipes and deliveries. See [Objects and everyday chores](OBJECTS.md) for household storage and shop shelves.

Weather changes with the season, time of day and shorter seeded variations. Temperature affects outdoor comfort. High winds can suspend departures, and fog can lengthen a crossing. A ferry already underway keeps the duration set when it departed.

## Source

Where to read the code for each part above:

- [Clock and plan resolution](../crates/sim_core/src/lib.rs) and [plan scoring](../crates/sim_core/src/decide.rs)
- [Counter beliefs and conversation](../crates/sim_core/src/knowledge.rs) and [help and favors](../crates/sim_core/src/social.rs)
- [Production and harvest](../crates/sim_core/src/production.rs) and [weather](../crates/sim_core/src/weather.rs)

## Test a different way to judge a new hobby

This is a report, not a rule the game uses. Run it to compare the game's
usual scoring with an experimental scoring model on the same completed
hobby trials:

```sh
cargo run --release -p sim_cli -- --seed 42 --days 30 --pastime-shadow --quiet
```

After three practice days, the usual rule compares how much the resident
enjoyed the trial, plus their trust in the friend, with twice the old hobby's
mood value. The experiment looks at that difference, the same trust score,
and how the last practice day went. It weighs a bad last day more heavily.
A score of zero or higher suggests keeping the new hobby.

The report shows the resident, room and event for each comparison. Follow
that resident with `--follow NAME` or inspect the event with `--trace ID`
using the same seed and roster. No completed trials means nothing to compare.
The report can't schedule activities, change a route, or make a resident
keep a hobby. Before changing the game, test whether its suggestions lead to
believable behavior on seeds you haven't used to tune it, and check that
saves and replays still agree.
