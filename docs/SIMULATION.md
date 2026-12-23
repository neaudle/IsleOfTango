# How residents spend their day

A resident finishes a shift, checks what is nearby, and decides what to do next. They might grab supper, meet a friend, or head straight home. Their needs, the time of day, and what they know all matter. A plan can take several trips to finish. Icons have a service cycle instead of the usual hunger and sleep routines.

## When two people want the same thing

If several activities end in the same minute, the island finishes them all before anyone makes a new plan. Everyone chooses from the same state of the world. The game then checks and starts plans in resident ID order. If two people want the last seat, one gets it; the other waits and makes a new plan. Hunger and other needs catch up when an activity ends, so what you see on screen is the last recorded value.

Residents looking for company consider a few of the people in the room. An invitation can interrupt work, rest, or personal time. Time already spent on that activity still counts, and both residents finish the shared activity together.

<a id="what-to-simulate"></a>

## What the island keeps track of

A broken ferry changes somebody's day. The island can keep track of the fault, the spare part, the canceled sailing, and who takes the long way home. It might track the compression of each cylinder if that affects a mechanic's diagnosis, the power available, or someone's decision; it need not simulate the entire combustion cycle to do so. Likewise, a conversation can change what someone knows without spelling out what was said.

A computer is good at keeping track of facts like these and applying the same rules every time. Keep that detail where it changes somebody's choices, what someone else can do, or what a viewer can notice. For the rest, use a simpler rule or let Preview show the motion without making it part of the simulation.

Physical detail and emotional detail should reinforce each other. A worn tool, a favorite scarf or a slightly burned meal becomes more interesting when its real history affects an ordinary choice. Give residents interests, contradictory preferences and room for harmless eccentricity. A system should allow surprising combinations of existing rules: attempts at unusual projects, awkward mishaps, improvisation, a failed plan somebody remembers, or the unremarkable kindness that changes it. Don't author a victory, friendship or catastrophe just to create a story. Make the consequence visible and the causes discoverable. An expensive simulation that only produces numbers is less valuable than a simple one that produces something worth following.

## What a resident knows

A resident can find the café closed by reading the sign on arrival, or hear about it during a conversation. They keep a dated belief about the local counter, including where it came from and how sure they are. Trust in the speaker affects confidence. If a new account conflicts with a current one, the resident remembers hearing it and keeps their current belief. A credible local report from today can send them to the shop instead. The plan trace shows the options they weighed. The reroute count is for residents whose choice changed because of the report.

## Help and favors

Someone who owes a favor gives that person more priority when looking for company. In spontaneous help exchanges, a resident with at least 120 strain can ask for help with their task. Otherwise they offer help. If accepted, both spend 30 minutes helping, and the help relieves some of the recipient's strain. It can repay an existing favor or leave the recipient owing one. Repeated help in the same direction still counts as one favor. A refusal leaves the debt as it was. See [Social life](SOCIAL.md) for what can happen when a favor goes unreturned.

## Supplies and weather

Meal counters get stock each day. Edible harvests such as kelp and berries can add to their local counter's stock at one meal per kilogram. Harvesters leave a quarter of an edible source's capacity in place, so a shift can end without a harvest. Other materials go to designated stores with capacity limits.

A workplace recipe can run when its inputs are available above the daily-use reserve and there is room for the result. For example, cable and basalt can become a fishing net. A failed recipe check leaves the ingredients in stock. Residents can use tools from workplace cabinets or carry them, and a worn-out tool can be retired and replaced when materials are available. The rules cover specific supplies, recipes and deliveries. See [Objects and everyday chores](OBJECTS.md) for household storage and shop shelves.

Weather changes with the season, time of day and shorter seeded variations. Temperature affects outdoor comfort. High winds can suspend departures, and fog can lengthen a crossing. A ferry already underway keeps the duration set when it departed.

## Find it in the code

- [Clock and plan resolution](../crates/sim_core/src/lib.rs) and [plan scoring](../crates/sim_core/src/decide.rs)
- [Counter beliefs and conversation](../crates/sim_core/src/knowledge.rs) and [help and favors](../crates/sim_core/src/social.rs)
- [Production and harvest](../crates/sim_core/src/production.rs) and [weather](../crates/sim_core/src/weather.rs)

## Try a different rule for choosing hobbies

This experiment produces a report. It doesn't change what residents do. Run it to compare the game's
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

The test `pastimes::pastime_shadow_held_out_seeds` in `sim_core` does that
check. It runs seed 42 and four held-out seeds, prints every completed trial
with both verdicts, and checks that a world restored from a save reaches the
same verdicts. For each disagreement it starts two copies from one save, gives
one copy the other hobby right after the verdict, and prints two weeks of that
resident's leisure sessions, mood and later hobby trials in each copy. It also
times the scorer. The live rule stays the utility rule unless those forks show
a clearly more believable outcome.
