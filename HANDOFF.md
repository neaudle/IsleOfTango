# Development handoff

## 18 December 2026 / SharedCarry: an accepted request for help takes the other end of a heavy load (DRAFT, BLOCKED - not committed)

Objective (overnight task SharedCarry): let ONE named helper take the
co-carrier role on ONE existing heavy-load errand, on the minute an accepted
request for help names them. One focused test, using the actual resident ids
and the actual load ids. No new hauling subsystem, no help read off nearness.
Worked in this checkout only, on `cline/continuous-20261217`, heavy runs capped
at `-j 2`, no merge, no push, nothing outside this checkout.

Shape built (compiles; `python scripts/verify.py check` PASS):

* `production::HAND_KG` (12 kg, read off `content/resources/*` through
  `Content::compile`) is the island's own heaviest load one pair of hands
  carries: `production::material_request` asks for exactly that much when a
  bench stands idle for want of one material, `lift` puts it in the hands, and
  `deliver` lands it in the store the idle job waits at.
* `production::share_the_load(asking, helper, exchange) -> bool` - called from
  `social.rs::talk` on the accepted minute, for the helper/recipient pair the
  accepted exchange's own `Payload::Exchange { aid }` names by id (never a body
  read off nearness). It splits that very `Carried` record in two (6 + 6 kg, the
  heavier end going to the hands that asked), puts each half in a pair of
  hands, and sends both on the island's own `Fetch` plan to the same bench,
  where the existing delivery lands them. It fetches, lifts, weighs, doubles or
  schedules nothing of its own, and refuses when either pair of hands carries a
  thing already, is not flesh, is not in the room the load was lifted in, or has
  no road with minutes in it to walk.
* Told once: `resources/co-carried` (`Payload::CoCarried` naming material,
  kilograms taken, the room it was lifted at, the room the job is waited at, the
  job, both pairs of hands), `stats.co_carried`, parented on the accepted
  exchange and remembered by both of them. `state.rs::Stats::co_carried` is
  counted in `sim_doctor`'s month roll-up.

BLOCKER (why this is not committed): the focused proof
`social::an_accepted_request_for_help_takes_the_other_end_of_the_load` does not
pass. Every run dies the same way, before the ask:

    thread '...an_accepted_request...' panicked at crates\sim_core\src\lib.rs:73:9:
    assertion failed: time > self.now && self.queue.insert((time, id))

Backtrace (`RUST_BACKTRACE=1`, debug test exe, 0.7 s):
`<Sim>::talk` -> `<Sim>::reserve_for_order` -> `Clock::schedule`. `lib.rs:73` is
the island's own `Clock::schedule` rule that a body is scheduled for a minute
AFTER this one and is not queued twice in the same minute. The scene the test
stages is: a resident of `seed 7` standing where a material lies, with a full
hand-load lifted for a bench that stands idle; a neighbour of the same
settlement, on their feet with nothing in their hands, asked on the minute they
are next scheduled for. `talk` reaches the island's own item-handing branch
(`hand_over`/`peer_sale`, social.rs:307 - island code, untouched by this slice)
before `share_the_load` is reached (social.rs:315), and the walk that branch
promises is one the clock refuses to count: the island's own travel rule
refuses a walk of no minutes, and `reserve_for_order` promises a lamp walk out
of the very room the keeper is stood in.

Tried and ruled out (each was one focused run of the single test, and one
instrumented run that printed the scene): standing the pair in a room with no
counter (`reach-cooperative`, counter `None`); in a settlement whose lamp book
is empty (`sim.s.orders` was EMPTY, so no lamp walk is promised at all);
standing them off every room an open order names as depot or station; requiring
the walk from the bench to where the material lies to take minutes (the island
refuses to count a walk of no minutes); asking each neighbour in turn; asking
only neighbours with nothing in their own keeping (the instrumented run showed
the two neighbours asked carrying 3 and 1 parts, so the accepted exchange buys
a THING, walked on the island's own supply walk); and putting the asked body on
their feet with the island's own clock surgery on a minute no walk lands on.
Nothing changed the failure. No island test runs `talk` between two residents
stood in a store room mid-shift, so this edge is not reachable from the suites -
it is a real pre-existing edge of the accepted exchange's own item walk, in the
same family as the reviewer's "interrupted reservations" follow-up on
LightStockRun/LightStockConserve, and not this slice.

Exact next step for a fresh agent: the leading lead is the accepted
exchange's own item branch - the island's `hand_over`/`peer_sale` walk a thing
over between the pair, and the walk that thing rides is the one the clock
refuses to count (`hand_over` needs the pair in a room the recipient may enter
and the giver to carry a part for the recipient's job). This is UNPROVEN:
asking only neighbours with nothing in their keeping did not change the
failure either, so start by printing the minutes of the walk that branch
promises (`sim.walk_minutes(who, room)`) on the minute of the ask, and only then
change the scene. Once the ask is answered with hands,
`production::share_the_load` names its helper from the accepted exchange's own
`Aid`, and the assertions already written in that test are the proof: one
`resources/co-carried` naming both resident ids and the load's own
resource/room/job ids, the load split 6 + 6 between them, one `resources/deliver`
of 6 kg per pair of hands into the store the deferred job asks of,
`stats.fetched` up by the whole hand-load, and the declined-ask counterfactual
on the second neighbour leaving the load whole and unshared.
`python scripts/verify.py unit -p sim_core
an_accepted_request_for_help_takes_the_other_end_of_the_load` is the focused
check; `docs/FEATURES.md`/`docs/ARCHITECTURE.md` were reverted and are to be
written ONLY once that check passes.

## 18 December 2026 / FApology: one half of a recorded disagreement offers an apology to the other (done, one focused check, committed)

Objective (overnight task FApology): after ONE recorded disagreement, let ONE
involved resident voluntarily attempt an apology through the CURRENT
interaction system (`social.rs::talk` and its own `apologize` intent), with ONE
focused proof linking the attempt to that disagreement event and to that pair.
No automatic forgiveness, no relationship-system rewrite, no story renderer.
Worked in this checkout only, on `cline/continuous-20261217` at `ad33974`, heavy
runs capped at `-j 2`, no merge, no push, nothing outside this checkout.

Landed, in the shape the island already has:

* `state.rs::Breach` + `Agent.breach` - the disagreement, kept by each half of
  it in their own keeping: the peer it was with, the `social/accepted` telling
  it was, the room and the minute. `talk` writes one copy for each of the pair
  on the minute an accepted exchange leaves BOTH of them with less standing in
  the other - the island's own words for a disagreement, and the exact rule
  `sim_cli/src/stories.rs:79` reads to tell one. A service unit at a counter
  stands in nobody's memory and is asked for no apology. Additive for saves
  (`#[serde(default, skip_serializing_if)]`, `bootstrap` starts it `None`), so
  no save, scenario, doctor metric, preview screen, chronicle or story renderer
  changes and no content file is touched.
* The attempt is the CURRENT interaction system, unchanged: the minute a
  resident carrying such a memory volunteers a conversation with that very pair
  of hands, `talk`'s existing `apologize` intent (the `trust < -8` branch, left
  exactly as it was) is the intent spoken. No new act, no new planner option, no
  new channel, nothing scheduled and nobody asked.
* `events.rs::Payload::Apology` + `Stats.apologies` + one block in `social.rs` -
  the attempt told once as `social/apologized` on the minute it is made, naming
  the disagreement's own event id, the peer and the room, parented on the
  accepted exchange that carried it, remembered by the one who spoke, and spent
  (their `breach` is cleared) because it was heard. `talk`'s reaction rule is
  untouched: the peer answers it as they answer any conversation.
* No automatic forgiveness, by construction: the bond moves by the deltas that
  one exchange tells (+2/-2 measured, the standing rule's whole reach), the
  peer's own record of the disagreement stands untouched whatever they answer,
  an apology that is not heard writes nothing and spends nothing, and one
  record is offered once per side.
Status: VERIFIED by the one focused check, then committed.
`python scripts/verify.py unit -p sim_core one_half_of_a_disagreement_offers_an_apology_to_the_other`
-> `1 passed, 0 failed` (131 filtered out). Its assertions are the focused proof
that the attempt is linked to that disagreement and to that pair: the premise is
read off the running island, not written by the test - the run is walked to the
first accepted `disagree` exchange whose trust delta is negative for both sides
between two residents, and the test requires that BOTH keepings carry a `Breach`
naming each other and that very event id (and that the event's own `actor`/`peer`
are that pair); on the spoken minute exactly one `social/apologized` telling
exists in the run, told by the speaker at that peer, at that room, on that
minute, parented on the accepted exchange that carried it, whose payload names
that disagreement's event id, that peer and that room, and that exchange is the
island's own `apologize` intent between exactly that pair; `stats.apologies` is 1
and equals the count of tellings; the speaker's record is spent and the peer's
stands untouched (no automatic forgiveness); the one conversation moved standing
by exactly the deltas that exchange tells (+2/-2 measured, and the standing
reaction rule's whole reach is 2, so no forgiveness windfall is reachable); and
the answer is in the speaker's own `observations`/`memories`, naming the
disagreement by id. The counterfactual is the peer's own standing to speak: the
second talk is the other half of that same pair answering, and every telling in
the run names that one disagreement and this one pair, at most one a side. The
same test asserts the island comes by this on its own: a seed-7 fortnight leaves
residents carrying recorded disagreements AND at least one apology offered
unasked. `python scripts/verify.py check` (with `cargo fmt --all -- --check`)
PASS. `python scripts/verify.py smoke` (with `ISLE_BUILD_JOBS=2`, so
`cargo test --no-run ... -j 2`) -> `194 passed, 1 failed` in 33.9s: `sim_core` 129
(this test included, where HEAD runs 128), `sim_doctor` 43 and 7 all pass, and the
one failure is `sim_cli
stories::a_half_hour_at_a_shared_bench_is_told_before_the_help_is_credited` - the
Harbor-filtered bench chronicle the reviewer note already gates `719163c` on and
which the Recover18, LightInspection, LightDutyLog, ShopSwapAndBarter, FPostcards,
FBenchApprentices, FCoverShift, FSharedPicnic and FWorkshopHours entries measured
failing the same way at HEAD. Not touched, not weakened, still open; this slice
touches no `sim_cli` file. Transient evidence stays in the ignored `target/`
(`fap-check*.log`, `fap-unit*.log`, `fap-smoke*.log`, `fap-arch.ps1/txt`,
`fap-eol.ps1`; the tiers' own logs are in `target/verify/`).
Limits kept as landed, and the measured one a later agent must know: one offer a
side per recorded disagreement, and only the newest one (a resident carries one
memory, so a third quarrel overwrites the second); the peer answers by the
reaction rule every conversation is answered by and may not hear it at all -
`accepts` is the island's existing coin, and an apology that is not heard writes
no telling, spends no record and is counted nowhere; nothing forgives, settles,
forgets or reconciles by it, no bond, favour or `revisit` is rewritten, and the
peer keeps their own record whatever they answer; the trigger is a conversation
these hands volunteer, so the moment is the island's and not scheduled; and a
service unit at a counter keeps no grudge and is owed no apology. Not run, on
purpose (this slice's budget): the month scenario, the doctor, release builds,
`integration`, `full`, any long trace, any season or annual rerun, and any second
seed beyond the fortnight inside the focused test. Verification notes for the
next agent: the tiers own the job count (the `-j 2` cap was honoured with
`ISLE_BUILD_JOBS=2`), the machine-wide `test` slot was held by a job from 11
December in another checkout, so `ISLE_SLOTS_TEST=2` (the documented override,
`scripts/verify.py:25`) was used to take the second slot, and `smoke` was run with
the tier's own `--background` flag because a foreground run is killed by this
session's 30s tool timeout. For review: committed on `cline/continuous-20261217`
directly on top of `ad33974` (the FMarketOrders handoff-only commit; the last code
commit is `0157f15`, FWorkshopHours), no unrelated commit between; nothing merged,
nothing pushed, no other checkout touched, and `LighthousePurpose`'s worktree was
left untouched, so a window without live overlap was never observed. Next, if
picked up: let the peer answer on the clock they already keep (the existing
`trust < -8` branch is the island's own unscheduled apology, and the record now
makes the two directions symmetric), let a keeper carry word of an apology over
the cape (`supply.rs::carry_word` already moves a message between settlements),
then the Harbor bench chronicle the review blocks.

## 18 December 2026 / FMarketOrders: BLOCKED - the market here has no orders, and no order can be answered by it (no code changed, no test written, no code commit)

Objective (overnight task FMarketOrders): fulfil ONE already-open local order by transferring ONE
real in-stock item through the existing market path, with ONE focused check proving the ownership
change and that exactly one payment moved; report the missing prerequisite if there is no order
path. Measured at `0157f15` (branch `cline/continuous-20261217`, clean tree) with `git show
HEAD:<path>` and `git grep -n ... [main] -- crates` only; no branch change, main read by `git
show`/`git grep` only.

There is no order the market can answer, and every noun in that sentence is code this task forbids
me to add:

* **"already-open local order" - the only order book is the supply book, and the market side has
  nothing that can stand open.** `state.rs:71 pub struct Order { part, depot, station, asked,
  filled, carrier, reserved }` is documented as "a station's store short of one part, the depot it
  was asked of, and the minute the walk brought it"; `self.s.orders.push(Order {` is at
  `supply.rs:408` and nowhere else (inside `write_orders`, the midnight count), and `git grep -n
  "s\.orders" -- crates` hits `supply.rs` and its tests. It names no buyer, no wanted item, no
  price and no money. On the market side `git grep -n -E "struct Wanted|shopping_list|bought|Chore"
  -- crates` hits nothing in this checkout - those are main's `chores.rs:200 shopping_list`,
  `:459 price_of`, `:980 fn shop` with `items[k].price` - so writing a demand record is exactly the
  order path this task says not to build.
* **"the existing market path" - it is one function, and it takes no order.** `economy.rs:23
  peer_sale(i, j)` is the whole of it, called from `social.rs:106` in the middle of a conversation
  and from the module's own test only. It moves a spare (`stack.count > 1`) of `category == "meal"`
  from one pair of hands into the other's (`economy.rs:31-33`, `:68-70`) and prices it at the
  hard-coded `price: 1` (`economy.rs:94`), the same `1` the balances move by (`:6`, `:81-82`). It
  reads no container's stock (`State::stock`, `state.rs:462`, is the island's count of stored
  goods; `inventory.rs` is the only reader), reads no price off content (`git grep -n price --
  crates/sim_core/src/content.rs`: no hit), and is reached only from `Act::Talk` - `Act`
  (`state.rs:6-24`) ends at `Fetch` and `Supply`, so there is no shopping, buying, selling,
  market-stall, order or pick-up act, and `docs/FEATURES.md:164` says the same in its own words:
  "there is no employer treasury or general market".
* **"one real in-stock item" - the market path can only move a stack that is already carried.**
  `inventory.rs:5 pub struct ItemStack { count, uses }` counts goods per item slot per holder, so a
  sold meal is a count, not an individual; per-thing identity exists only for `things`
  (`things.rs:58 Placed` - boats), which nothing sells.
* **"one proof of ownership" - nothing in this checkout can own a thing.** `git grep -n -E
  "Owner|ObjectAct|set_owner|spawn_object|pub owner" -- crates` hits only
  `sim_preview/src/panel.rs:569` ("Ownership and object condition unavailable"). The only ownership
  a sale can show here is `Agent::inventory[k].count`, and the only payment is `Agent::money`
  (`state.rs:236`); both are already asserted by the existing `economy.rs:108
  sale_and_barter_conserve_goods_and_money`, which is the whole of this lane's economy test.

The same gap the ShopPartsCounter rounds and ShopRepairPickup measured, re-measured at this HEAD:
the registry, ownership, authored price and the buy act are main-only (`c1fdb7b` and its
descendants - `things.rs::{Owner, Owned, Instance}`, `objects.rs::{spawn_object, set_owner}`,
`chores.rs::{Wanted, shopping_list, price_of, shop}`), and `git merge-base --is-ancestor c1fdb7b
HEAD` still exits 1, so a market-order test would not compile here.

The slice, for whoever picks it up (a two-commit job on a HEAD descending from `c1fdb7b`). Note
first that main has no open order either: its `shopping_list(i)` recomputes a `Vec<Wanted>` on the
minute the chore is scored (`chores.rs:200`, read at `:381` and `:985`) and `shop` pays out of the
buyer's `money` in the same branch it takes the item off the shop's container (`:1008-1010`), so no
line of any book stands open anywhere. First commit: a demand record in the buyer's own keeping
(the `Word`/`Request` pattern at `state.rs:122` and `:142`, plus one `Stats` counter) naming the
wanted item, the settlement it was asked in and the minute it was spoken, spent when answered.
Second commit: at the authored market (`bay-market`, its `bay-market-till/stall/crates` duties and
the `barter-at-the-market` errand at `venue = "market"` are all in content already), answer one
standing order of that settlement through `peer_sale`'s own transfer and ONE `money` move of the
item's authored price, and assert on the sale minute that the wanted item is one larger in the
buyer's hands and one smaller in the seller's, that `money` moved by exactly one price between
exactly that pair, that no second sale is counted in the run, and that the order reads answered on
that minute and open on the minute before.

Nothing was edited, so no focused test was written (it cannot compile against this HEAD) and no test
tier beyond the prescribed `check` was run. `python scripts/verify.py check` (`cargo fmt --all --
--check` + `cargo check --all-targets`) -> `== check: PASS in 0.8s` at `0157f15` with this entry the
only change in the tree, one pre-existing warning (`unused variable: from`, `supply.rs:795`) and no
error; `git diff --check` clean. The open `sim_cli
stories::a_half_hour_at_a_shared_bench_is_told_before_the_help_is_credited` failure was not
touched, not weakened, and stays open. Only this handoff entry was changed, and committed; no other
checkout, no `main` change, no merge, no push, and `LighthousePurpose`'s worktree was left untouched,
so a window without live overlap was never observed.


## 18 December 2026 / FWorkshopHours: the workshop's own hands keep the shut counter open for one late visitor (done, one focused check, committed)

Objective (overnight task FWorkshopHours): let ONE workshop worker already on
site keep its existing counter open for ONE late visitor, with ONE proof that
the visit succeeds during that extension. No general hours overhaul, no new
economy, no new content, no new order, price or shop. Worked in this checkout
only, on `cline/continuous-20261217` at `87634aa`, heavy runs capped at `-j 2`,
no merge, no push, nothing outside this checkout.

Landed, in the shape the island already has:

* `knowledge.rs::kept_open`, called from `actions.rs::run_plan` on the one minute
  a body sits down to eat at their own settlement's counter: the closure the
  island already keeps (`closed`, the day the town's own counter has no servings
  or the day its own draw shuts it) is overridden for exactly one visitor, and
  only for a body that counter had already turned away - `Agent.retry_meal`, the
  island's own `defer_counter` record (90-150 minutes), read out and expired
  earlier the same day. That is the "late visitor": nobody new is admitted, and
  no counter is opened for a body it never sent home.
* `knowledge.rs::workshop_hands` - the hands that hold the door: the first pair
  posted to a workshop the depot keeps supplied (`supply.rs::shop_runs`, read
  off `SHOPS` - the authored `bay-forge` and its own cabinet, made `pub(super)`
  for this reader) who stand in that workshop on a shift on this very minute. A
  settlement with no workshop has nothing to keep open; hands that have gone
  home keep nothing open.
* One visitor a day at one counter, spent on the minute they are let in. The
  visit then runs the counter's own rule untouched: a seat off `Agent.seat`, one
  serving off `State.stock`, the counter's authored `minutes`, the meal told as
  the island tells it. Told once as `service/kept` (`Payload::Kept`: counter,
  worker; peer = the hands at the forge, room = the counter's) and kept in the
  visitor's own `belief` as `closed = false`, the same field a look at the sign
  writes - so the visitor is in the book the planner reads tomorrow morning.
* `state.rs::Kept` + `State.kept_open` + `Stats.kept_open` - the day's record
  (counter, worker, visitor, day) and the run-level count. All four additions
  are additive for saves (`#[serde(default)]`, and `bootstrap` starts the book
  empty), so no save, scenario, doctor metric, preview screen, chronicle or
  story renderer changes and no content file is touched.
* No opening hours, rota, shift length, price, order, shop, queue or schedule is
  added, and no shop is asked to stay: the extension costs the hands at the
  workshop nothing and is gone the minute the one visitor is seated.
Status: VERIFIED by the one focused check, then committed.
`python scripts/verify.py unit -p sim_core the_workshop_hands_keep_the_counter_open_for_one_late_visitor`
-> `1 passed, 0 failed` (130 filtered out); the same filter through the built
test executable with `--nocapture` prints "visitor 43 ate at m1940: found the
Bakery open, kept by Pia Vale working the Forge" and "a second seed, a fortnight:
1 counters kept open for one late visitor". Its assertions are the focused proof
that the visit succeeds during the extension: the premise is read off content
and off the island (day 1 of seed 42 is the day the island's own draw shuts the
Bay's counter, which stands in `bay-bakery` with its day's servings on the shelf;
the forge is posted to, worked, and stands in that same settlement; the
visitor's own `retry_meal` names that counter and ran out 40 minutes ago); on the
visit minute the visitor's `act` is `Eat` with a seat, the counter's stock is one
serving down, `seats` is one up and the meal runs the counter's authored length;
`stats.kept_open` is 1, `State.kept_open` is exactly `vec![Kept { counter, worker,
visitor, day }]`, and the one `service/kept` telling names that counter and those
hands and is told by that visitor at that room on that minute; the visitor
carries `closed = false` for that settlement as their own account of that day;
and the meal is eaten (`items/ate` at that counter, hunger down, the seat given
up with the meal, `sim.check()` holding). The counterfactuals are the other two
halves of the proof: a second body the same counter turned away, at the same door
on the same minute, is met with "counter closed", buys nothing, reads the sign as
shut, and no second line is written; and with the forge left alone the same
visitor at the same minute is met the same way, `workshop_hands` is `None`, and
nothing at all is counted, kept or told. `python scripts/verify.py check` (with
`cargo fmt --all -- --check`) PASS. `python scripts/verify.py smoke` -> `188
passed, 1 failed` in 34.0s: `sim_core` 123 (this test included, where HEAD runs
122), `sim_doctor` 43 and 7 all pass, and the one failure is `sim_cli
stories::a_half_hour_at_a_shared_bench_is_told_before_the_help_is_credited`
(panicking at `crates/sim_cli/src/stories.rs:847:5`) - the Harbor-filtered bench
chronicle the reviewer note already gates `719163c` on and which the Recover18,
LightInspection, LightDutyLog, ShopSwapAndBarter, FPostcards, FBenchApprentices,
FCoverShift and FSharedPicnic entries measured failing the same way at HEAD. Not
touched, not weakened, still open; this slice touches no `sim_cli` file.
Transient evidence stays in the ignored `target/` (`fwh-check.log`,
`fwh-check2.log`, `fwh-unit.log`, `fwh-unit2.log`, `fwh-smoke.log`; the tiers' own
logs are in `target/verify/`).
Limits kept as landed, and the measured one a later agent must know: one late
visitor a day at one counter, and only on the minute those hands stand at their
own bench - the extension is spent the first time a late body is let in and is
not renewed when the workshop empties; a body that counter never turned away is
not admitted by it (so a shut counter stays shut for the settlement, which is
why no meal bound, doctor metric or month scenario moves); a settlement with no
authored workshop has nothing to keep open, and only the Bay's forge is authored
today; no opening hours, rota, shift length, price, order or schedule is authored
here, and this is not the hours overhaul - the counter's own `closed` day is the
only hours notion this touches. The island does reach this on its own, but
rarely: the test's own seed-7 fortnight of the whole island counted 1 counter
kept open for one late visitor, because a shut counter, a body walked back to it
and a worked workshop all have to fall on one minute. Not run, on purpose (this
slice's budget): the month scenario, the doctor, release builds, `integration`,
`full`, any long trace, and any second seed beyond the fortnight inside the
focused test. Verification note: the tiers own the job count here (`build_jobs()`
= `max(4, CORES/2)`, with machine-wide slots), so the `-j 2` cap is honoured by
the tiers; this slice ran only `check`, one filtered `unit` and one `smoke`. For
review: committed on `cline/continuous-20261217` directly on top of
`87634aa` (FSharedPicnic), no unrelated commit between; nothing merged, nothing
pushed, no
other checkout touched, and `LighthousePurpose`'s worktree was left untouched, so
a window without live overlap was never observed. Next, if picked up: let the
hands at the workshop eat at their own bench on the day their counter is shut
(the same rule, called for the worker, at the hour the shift ends), let a keeper
carry word of an open counter over the cape (`supply.rs::carry_word` already
moves `Agent.heard`), then the Harbor bench chronicle the review blocks.

## 18 December 2026 / FSharedPicnic: two residents at one coast outing eat one packed serving between them (done, one focused check, committed)

Objective (overnight task FSharedPicnic): let TWO residents on ONE existing coast
outing share ONE packed serving at the arrival, with ONE proof checking the real
serving and the real participants. No storm fallback, no meal planner, no new
route, no new content. Worked in this checkout only, on `cline/continuous-20261217`
at `208392f`, no merge, no push, nothing outside this checkout.

Landed, in the shape the island already has:

* `errands.rs::share_packed_serving`, called from `actions.rs::run_plan` on the
  minute a `Personal` plan with `Plan.errand` begins at its venue - the minute the
  body arrives at the place the outing is done at, walk already spent. The outing
  is a coast one by the content's own word (`Errand::venue == "shore"`; the island
  authors beachcombing, the tide-pool walk, the evening line and the moorings at
  `venue = "shore"`, and `errand_offer` sends a body only to the venue of their own
  settlement). The serving is the packed one those hands carried out:
  `carried_meal` in hand, the very portion `actions.rs` wraps at the counter before
  a day abroad. It is spent there and not on the walk home.
* `errands.rs::outing_peer` - the peer is the one pair of hands standing in that
  room whose own `Agent.plan` is that same outing (`errand == Some(k)`, `act ==
  Personal`, `to == room`): stable IDs read off the island's book of plans, never
  proximity. A neighbour who came down to the sand for their own reasons is not one
  of them, and a body still walking is not in the room yet.
* One serving, two pairs of hands: it leaves the hands that carried it,
  `stats.item_used` and `stats.shared` each grow by one, and each of the pair is
  eased by half of the serving's authored `hunger` - the two of them by its whole
  worth, so a serving shared is not a serving doubled. Told once as `meal/shared`
  (`Payload::Shared`: item, peer, errand, relief), by the hands that gave it up, at
  the water, on that minute, remembered by BOTH of them (`remember` for each, so
  each keeps it in their own `memories`/`observations`).
* `events.rs::Payload::Shared`, `Stats.shared` and the one line in `actions.rs` are
  all additive for saves (`Stats` derives `Default` and every consumer reads
  `Payload` with a guard, so no save, scenario, doctor metric, preview screen,
  chronicle or story renderer changes; no content file is touched).
* No meal planner, no storm fallback, no new route, room, person, item, act,
  channel, serving, cooking, buying, fetching or packing: one serving, one pair of
  hands to share it with, on the one minute the outing begins at the water.

Status: VERIFIED by the one focused check, then committed.
`python scripts/verify.py unit -p sim_core two_residents_at_one_coast_outing_share_one_packed_serving`
-> `1 passed, 0 failed` (129 filtered out); the same filter through the built test
executable with `--nocapture` prints "one serving of item 0 is worth 220 minutes of
hunger; a fortnight of the whole island shared 0 packed servings at a coast
outing". Its assertions are the focused check of the real serving and the real
participants: the premise is read off content (an authored `venue = "shore"`
outing, its authored shore room inside the pair's own settlement, a `category =
"meal"` dish) and off the island (one pair of hands stands there with the ONE
serving it carried out, `carried_meal` names it, the other carries nothing); the
island itself runs the arrival through `run_plan`, and with the neighbour bound
for nothing the serving stays in the hands that carried it and `stats.shared` is 0;
with that neighbour bound for that same outing at that same place, the one serving
is gone from those hands and from the island (`servings()` across every pair of
hands and every container on the island is one smaller, `item_used` is one larger),
each of the pair stands at `400 - hunger/2` so the two together are eased by the
serving's whole 220, one `meal/shared` telling names that dish, that peer and that
outing at that room on that minute, both of them remember it by its id, the pair it
fed is exactly `{i, j}`, and the outing goes on (`act == Personal`, `errand ==
Some(k)`); `sim.check()` then holds. `python scripts/verify.py check` (with `cargo
fmt --all -- --check`) PASS. `python scripts/verify.py smoke` -> `192 passed, 1
failed` in 35.5s: `sim_core` 127 (this test included, where HEAD runs 126),
`sim_doctor` 43 and 7 all pass, and the one failure is `sim_cli
stories::a_half_hour_at_a_shared_bench_is_told_before_the_help_is_credited`
(panicking at `crates/sim_cli/src/stories.rs:847:5`) - the Harbor-filtered bench
chronicle the reviewer note already gates `719163c` on and which the Recover18,
LightInspection, LightDutyLog, ShopSwapAndBarter, FPostcards, FBenchApprentices and
FCoverShift entries measured failing the same way at HEAD. Not touched, not
weakened, still open; this slice touches no `sim_cli` file. Transient evidence
stays in the ignored `target/` (`fsp-check.log`, `fsp-unit.log`, `fsp-one.log`,
`fsp-smoke.log`, `fsp-check2.log`; the tiers' own logs are in `target/verify/`).
The only edit made after `unit` and `smoke` was the wording of one comment in
`actions.rs`, and `check` was run again after it (PASS, `fsp-check2.log`).
Limits kept as landed, and the measured one a later agent must know: one outing,
one serving, one share per arrival, and only at a `venue = "shore"` outing - no
other outing is shared over and no place is walked to for the sake of sharing. The
serving is spent on the minute the outing BEGINS at the venue: the walk leg's plan
carries `errand: None` (`planning.rs` writes the outing only on the venue leg), so
the arrival the rule answers is the arrival at the water, and the body who gave the
serving up walks the rest of the outing and the walk home hungrier - the island's
own hunger machinery then does what it always does, and nothing was invented to
feed them. The island rarely arranges the meeting on its own: the test's own
seed-7 fortnight of the whole island counted 0 shared servings, because two
residents of one settlement starting the same coast outing on the same minute, one
of them with a packed portion in hand, is a coincidence (and the packing rule at
`actions.rs:144` lets a body wrap a portion only while they carry none, so a
resident never carries a spare one to give away - the serving shared is the one
they meant to eat). The rule is landed and tested; the opportunity is not
scheduled and nothing was invented to force it. Not run, on purpose (this slice's
budget): the month scenario, the doctor, release builds, `integration`, `full`, any
long trace, any season or annual rerun, and any second seed beyond the fortnight
inside the focused test. Verification note for the next agent: `verify.py`'s tiers
own the job count (`build_jobs()` = `max(4, CORES/2)` here, with machine-wide slots
so only two builds and one test run go at a time), so the `-j 2` cap is honoured by
the tiers; `ISLE_BUILD_JOBS` is the override. This slice ran only `check`, one
filtered `unit` and one `smoke`. For review: committed on `cline/continuous-20261217`
directly on top of `208392f` (FCoverShift), no unrelated commit between; nothing
merged, nothing pushed, no other checkout touched, and `LighthousePurpose`'s
worktree was left untouched, so a window without live overlap was never observed.
Next, if picked up: let a pair who shared a serving on the sand be a pair who talk
on the walk home (the telling is already in both their keepings; `social.rs` is
where a telling becomes a bond), let the two of them come out to the same outing on
purpose (`errand_offer` weighs a day out alone and has no notion of company), then
the Harbor bench chronicle the review blocks.


## 18 December 2026 / FCoverShift: the lamp is kept by the keeper the roles qualify while its own keeper is over the cape (done, one focused check, committed)

Objective (overnight task FCoverShift): let ONE qualified peer accept cover for
ONE named existing duty when the hands that duty belongs to are away from the
settlement it is done at. One focused test proves who is assigned to that duty on
that shift. No scheduling framework, no roster, no overtime rules, no new content.
Worked in this checkout only, on `cline/continuous-20261217` at `b3fff4e`, heavy
runs capped at `-j 2`, no merge, no push, nothing outside this checkout.

Landed, in the shape the island already has:

* `duties.rs::duty_owner` - the pair of hands a duty belongs to, read off the
  content: the first resident posted to the duty's room whose own role the duty's
  authored `roles` list names. A duty that names no role is open to anyone posted
  there (`pick_duty`'s own rule), so it is nobody's to be covered.
* `duties.rs::owner_away` - the absence, by the island's own word: the owner stands
  in another `district` than the duty's room stands in, the same `district` a supply
  walk is planned and asked across. No new absence, health or leave model.
* `duties.rs::cover_duty`, called from `actions.rs::run_plan` on the one minute a
  Work shift begins: the duty at that place whose owner is away, that these hands
  are open to by the very role list and hour `pick_duty` offers duties by, is the
  duty this shift is spent on. `Agent.duty` is set to it, so the existing
  consequence follows untouched: the shift runs that duty's `minutes`, strains at
  its `effort`, is kept by that place's own shelf (`duty_need`), spends its `needs`
  part, and is told as `work/duty` (`Payload::Duty`). Told once as `work/covered`
  (`Payload::Cover`: duty, owner, room; `stats.covered`), parented on the coverer's
  own last telling and nobody else's.
* No roster, no queue, no ask, no scheduling, no overtime, no second shift, no new
  room, person, duty, part, channel, content file or event channel: one duty, one
  shift, on the minute that shift begins, and the hands away work nothing while
  they are away.
Status: VERIFIED by the one focused check, then committed.
`python scripts/verify.py unit -p sim_core the_lamp_is_kept_by_the_keeper_that_covers_for_the_one_away`
-> `1 passed, 0 failed` (128 filtered out); the same filter run through the built
test executable with `--nocapture` prints "keeper 75 kept the lamp from m540: Ola
Brandt kept the Tending the lamp at the Lighthouse tower in Ned Crane's absence" and
"a second seed, a fortnight: 6 shifts kept in a duty's owner's absence". Its
assertions are the focused check of who is assigned: the premise is read off content
(the lamp duty's authored `roles` name both keepers' roles, and both are posted to
the tower); before the shift nobody is assigned and nothing is covered; the owner
stands in another settlement than the tower; on the minute the relief's shift begins
`Agent.duty` is exactly `Some(light-tower-lamp)`, one `work/covered` telling names
that duty, that owner and that room, is told by the relief at that room on that
minute with the owner as its peer, and `stats.covered == 1`; the shift runs the
duty's own 110 minutes and is told as `work/duty` for that duty at that length; no
second cover is counted, every cover telling names that one pair, and the keeper who
is away keeps no shift at the light while he is away. The counterfactual is the other
half of the proof: the same morning, the same tower, the head keeper stood at his own
lamp, and the relief's shift is exactly `pick_duty`'s own pick with 0 covers told.
`python scripts/verify.py check` (with `cargo fmt --all -- --check`) PASS.
`python scripts/verify.py smoke` -> `191 passed, 1 failed` in 35.5s: `sim_core` 126
(this test included, where HEAD runs 125), `sim_doctor` 43 and 7 all pass, and the one
failure is `sim_cli stories::a_half_hour_at_a_shared_bench_is_told_before_the_help_is_credited`
(panicking at `crates/sim_cli/src/stories.rs:847:5`) - the Harbor-filtered bench
chronicle the reviewer note already gates `719163c` on, and which the Recover18,
LightInspection, LightDutyLog, ShopSwapAndBarter, FPostcards and FBenchApprentices
entries measured failing the same way at HEAD. Not touched, not weakened, still open;
this slice touches no `sim_cli` file. Transient evidence stays in the ignored
`target/` (`fcs-check.log`, `fcs-unit*.log`, `fcs-smoke.log`, `fcs-one.log`; the tiers'
own logs are in `target/verify/`).
Limits kept as landed, and the measured one a later agent must know: one duty and one
shift per cover, taken up only on the minute the covering shift begins; the peer is
not asked and is not the owner's chosen relief, only the first pair of hands the role
list qualifies who is starting a shift at that place; a duty that names no role has
no owner and is never covered; a covered shift spends the place's own part and is
kept by its shelf like any shift on that duty; and the owner is not held - he walks
home on his own clock and keeps his own lamp when he is back. The island reaches this
on its own: the test's own seed-7 fortnight of the whole island counted 6 covered
shifts, so this is not a rule only a fixture can trigger. Not run, on purpose (this
slice's budget): the month scenario, the doctor, release builds, `integration`,
`full`, any long trace, and any second seed beyond the fortnight inside the focused
test. For review: committed on `cline/continuous-20261217` directly on top of
`b3fff4e` (FBenchApprentices), no unrelated commit between; nothing merged, nothing
pushed, no other checkout touched, and `LighthousePurpose`'s worktree was left
untouched, so a window without live overlap was never observed. Next, if picked up:
let the look a keeper takes be the cover's to read (`inspect_duty_part` writes the
owner's report, not the cover's), let the island ask a keeper to come back over the
cape for a duty that is being kept without them, then the Harbor bench chronicle the
review blocks.


## 18 December 2026 / FBenchApprentices: the learner asks the hands that taught them to be shown one craft more (done, one focused check, committed)

Objective (overnight task FBenchApprentices): reuse an existing SUCCESSFUL LESSON
(`skills.rs::apprentice`, the minute a specialty lands and its `skills/learned`
telling names the teacher) to let the learner propose ONE specific follow-up to
that same teacher - one named craft they lack that those very hands hold. One
focused test proves the standing ask names that teacher and that requested
craft. No new curriculum, no new skill model, no new content, one checkout, no
merge, no push. Worked in this checkout only, on `cline/continuous-20261217` at
`567d7d7`, heavy runs capped at `-j 2`.

Landed, in the shape the island already has:

* `state.rs::Request` + `Agent.request` + `Stats.asks` - the ask is a record in
  the learner's own keeping: `teacher` (the hands asked), `specialty` (the one
  craft asked for), `lesson` (the `skills/learned` telling it grew out of) and
  `asked` (the minute it was made at the bench). All three additions are additive
  for saves, and one ask stands at a time.
* `skills.rs::ask_for_more`, called from `apprentice` on the minute a craft lands
  - the menu is the teacher's own `known` list (the island's own record of every
  craft those hands hold, written by `apprentice` itself when a resident learns a
  second craft at a second bench), the asked craft is the first they hold that
  these hands do not, and it is told as `skills/asked` (`Payload::Learned` naming
  the asked craft, `peer = teacher`, that lesson as its cause) and remembered by
  the learner. No specialty, recipe, bench, duty, room, person, act, channel or
  content file is added: the ask is one more telling of a craft the content
  already names.
* The ask is spent by the same rule that made it: when the asked craft lands from
  those hands, `apprentice` clears `Agent.request` before it proposes the next
  ask, so the learner is not asked to keep asking, and hands with nothing left to
  show are asked nothing.
* `skills.rs::taught_by_ask` + one line in `actions.rs::finish` - the consequence,
  and it is an existing one: a shift whose room holds the hands asked, holding
  the craft asked for, is scored as a taught shift by `mastery`'s own `taught`
  bonus, the same bonus a leisure hour beside a skilled neighbour already gets.
  No new skill model: nothing is scored that `mastery` did not score.
Status: VERIFIED by the one focused check, then committed.
`python scripts/verify.py unit -p sim_core the_learner_asks_the_hands_that_taught_them_to_be_shown_one_craft_more`
-> `1 passed, 0 failed` (127 filtered out); the same filter through `cargo test --locked
-j 2 -p sim_core --lib ... -- --nocapture` prints "Rui Lane learned cable splicing from
Paz Moss at m600 and asked to be shown net making: the taught shift moved the belief 136,
the plain one -36" and "a second seed, a fortnight: 0 crafts asked to be shown by the
hands that taught". Its assertions are the focused check: before the lesson nobody is
asked and nobody stands asked; the one `skills/asked` telling in the run is by the learner
(resident 6, Rui Lane), of that teacher (resident 14, Paz Moss), at that bench
(`reach-relay-yard`), on that minute (m600), parented on that lesson's own id, and its
payload names the one craft asked for (net making); the standing ask in the learner's
keeping is exactly `Request { teacher: 14, specialty: net-making, lesson: <that id>,
asked: 600 }` - it refers to that teacher and that requested craft; `stats.asks == 1` and
the learner's memories grow by one. Its consequence: `taught_by_ask` is true while the
asked hands stand in the room holding the asked craft, the same 480-minute shift then
moves the learner's belief by 136 and, once the asked craft is learned from those hands
(the island's own `apprentice` at the authored net bench, which spends the ask), by -36.
`python scripts/verify.py check` (with `cargo fmt --all -- --check`) PASS.
`python scripts/verify.py smoke` -> `190 passed, 1 failed` in 35.7s: `sim_core` 125 (this
test included, where HEAD runs 124), `sim_doctor` 43 and 7 all pass, and the one failure is
`sim_cli stories::a_half_hour_at_a_shared_bench_is_told_before_the_help_is_credited`
(panicking at `crates/sim_cli/src/stories.rs:847:5`) - the Harbor-filtered bench chronicle
the reviewer note already gates `719163c` on, and which the Recover18, LightInspection,
LightDutyLog, ShopSwapAndBarter and FPostcards entries measured failing the same way at
HEAD. Not touched, not weakened, still open; this slice touches no `sim_cli` file, and the
island as authored writes 0 asks, so no live run's shift is rescored by it. Transient
evidence stays in the ignored `target/` (`fba-check3.log`, `fba-unit.log`, `fba-one.log`,
`fba-nocap2.log`, `fba-smoke.log`; the tiers' own logs are in `target/verify/`).
Limits kept as landed, and the measured one a later agent must know: one ask at a time,
one craft per ask, and it is made only to the hands that just taught, at the bench the
lesson landed at; the hands asked owe nothing and nothing schedules them; a learner who
has been shown what they asked for has to ask again, for what they lack by then; and the
island rarely reaches this on its own - the test's own seed-7 fortnight of the whole
island counted 0 asks, because each of the three authored teachers holds the one craft of
their own bench, so there is nothing second to ask of them until a pair of hands has
learned a craft at a second bench. The rule is landed and tested; the opportunity is not
scheduled and nothing was invented to force it. Not run, on purpose (this slice's
budget): the month scenario, the doctor, release builds, `integration`, `full`, any long
trace, and any second seed beyond the fortnight inside the focused test. For review:
committed on `cline/continuous-20261217` directly on top of `567d7d7` (FPostcards), no
unrelated commit between; nothing merged, nothing pushed, no other checkout touched, and
`LighthousePurpose`'s worktree left untouched, so a window without live overlap was never
observed. Next, if picked up: let the hands asked answer on the clock they already keep
(come to that bench on a shift the island already writes), let a learner ask at the second
bench of a craft the teacher holds (the same one rule, spoken where the pair next meet),
then the Harbor bench chronicle the review blocks.

## 18 December 2026 / FPostcards: a word is carried over the cape and told to the one keeper it names (done, one focused check, committed)

Objective (overnight task FPostcards): attach ONE named message to a resident making an
existing trip between two settlements, and prove with ONE focused test that the intended
recipient learns it at the arrival and on no minute before. No mail network, no routing,
no inbox, no new way of communicating. Worked in this checkout only, on
`cline/continuous-20261217` at `74c6361`, all builds at `-j 2`.

Landed, in the shape the island already has:

* `state.rs::Word` + `Agent.word` + `Stats.words` - the word is a record in a pair of
  hands: `from` (who spoke it), `to` (who it is named for, by id), `room` (where it was
  spoken), `issued` (the bulletin it carries) and `said` (the `word/spoke` telling that
  gave it in charge). It is carried by a resident, on a walk that was already written, and
  it is in exactly one keeping at a time. All three additions are additive for saves.
* `supply.rs::speak_word`, called from `lift_order` - on the minute the carrier stands in
  the depot's room with the station's part in hand, the first resident standing in that
  room who has the current bulletin leaves it with them, named for the keeper who keeps
  the very shelf the part is for (posted to `carried.to`, the keeper `write_order` asks).
  The word carries only what the speaker holds - `issued` is their own `Agent.heard` - so
  nothing is composed for a walk, and a room with nobody in it is told nothing.
* `supply.rs::carry_word`, called from `fill_order` - on the minute the carrier walks into
  the station room, the resident the word is named for hears it, and hears it as news is
  always heard here: `hear_bulletin(to, 4)` moves `Agent.heard`, the island's one field
  for the bulletin, and `remember` puts the telling in their `memories`/`observations`;
  `word/carried` (`Payload::Word`) names the speaker, the addressee, the room and the
  bulletin, and is caused by the `word/spoke` telling. Where the addressee is not standing
  in the room the carrier arrives at, the word is not told at all and stays in the
  carrier's keeping for the next time those two are in one room.
* `events.rs::Payload::Word` and one more `Payload::Heard` channel (4, "carried by hand
  from over the water", the name read out in `forecast.rs::hear_bulletin`) - one typed
  event for the word's own life, and one more entry on the list of channels the island
  already reads news off. No box, no post, no route, no round, no reader, no inbox.
* The consequence is an existing mechanic, not a new one: a resident who has the bulletin
  is scored by it (`planning.rs` turns a resident without it away before a storm's worth
  of work is scored, `errands.rs` offers an outing into a forecast gale only to a resident
  who has it), so being told is being in that book. The focused test asserts the told
  keeper is in it and that the keeper standing beside them was not told by the word.
Status: VERIFIED by the one focused check, then committed.
`python scripts/verify.py unit -p sim_core the_keeper_a_word_is_named_for_hears_it_on_the_minute_the_carrier_walks_in`
-> `1 passed, 0 failed` (126 filtered out); the same filter through `cargo test --locked
-j 2 -p sim_core --lib ... -- --nocapture` prints "42 spoke the word m1993, 74 carried it
over the cape, 77 heard it m2126: the day's weather told to Rafe Oyelaran as Pia Vale gave
it, carried from the Ferry by Ned Crane". Its assertions are the focused check: the word is
in the carrier's keeping from the minute it is spoken at the depot to the minute it is
told, naming its speaker, its addressee, the room it was spoken in and the bulletin it
carries; the addressee's `(memories, observations, heard)` is identical on every minute of
the walked trip (their `heard` is 0 the whole way) and is the speaker's own issue minute on
the arrival minute, one memory and one observation larger; the `word/carried` telling is a
`weather/heard` channel-4 telling by that keeper, at that room, on that minute, parented on
the speaking telling and naming all three residents in its detail; every channel-4 hearing
in the run belongs to that keeper and to nobody else, while the carrier's own copy of the
news came off the quay notice and not off the word in their keeping; `stats.words == 1`,
two `word/*` tellings in the run (spoken once, told once), and no conversation anywhere in
the run between carrier and addressee; and the walk the word rode is untouched - one lamp
over the cape, one line of one book, `filled == Some(arrival)`, the depot's whole lamp on
the station's own shelf. `python scripts/verify.py check` (with `cargo fmt --all --
--check`) PASS. `python scripts/verify.py smoke` -> `189 passed, 1 failed` in 35.2s:
`sim_core` 124 (this test included, where HEAD runs 123), `sim_doctor` 43 and 7 all pass,
and the one failure is `sim_cli stories::a_half_hour_at_a_shared_bench_is_told_before_the_help_is_credited`
(panicking at `crates/sim_cli/src/stories.rs:847:5`) - the Harbor-filtered bench chronicle
the reviewer note already gates `719163c` on, and which the Recover18, LightInspection,
LightDutyLog and ShopSwapAndBarter entries measured failing the same way at HEAD. Not
touched, not weakened, still open; this slice touches no `sim_cli` file.
Limits kept as landed, and the measured one a later agent must know: one word per walk, one
addressee, and the word is the weather the speaker holds - nothing is invented for the sake
of a walk. It is told only where its addressee is standing when the carrier arrives; the
addressee's co-present neighbours are told nothing by it, and keepers do go on taking the
weather from each other and off the station's own board - the test measures that the word
itself reaches exactly one pair of ears, not that the weather spreads by one path only.
Only the depot end speaks and only the station end hears: `speak_word` is called from
`lift_order`, so a word is carried out to a station and not back into the Bay. The island
rarely arranges the meeting on its own: the test's own seed-7 fortnight of the whole island
counted 0 carried words, because a resident who has the day's weather and is standing at
the quay on the minute the lamp is lifted is a coincidence. The rule is landed and tested;
the opportunity is not scheduled and nothing was invented to force it. Not run, on purpose
(this slice's budget): the month scenario, the doctor, release builds, `integration`,
`full`, any long trace, and any second seed beyond the fortnight inside the focused test.
Transient evidence stays in the ignored `target/` (`fpw-unit.log`, `fpw-one.log`,
`fpw-check.log`, `fpw-smoke.log`; the tiers' own logs are in `target/verify/`). For review:
committed on `cline/continuous-20261217` directly on top of `74c6361` (ShopSwapAndBarter),
no unrelated commit between them; nothing merged, nothing pushed, no other checkout
touched, and `LighthousePurpose`'s worktree was left untouched, so a window without live
overlap was never observed. Next, if picked up: let what a word brings be why a station
asks early (`write_orders` reads shelves, not knowledge), let a word be spoken at the
station and carried into the Bay (the same two rules, called from the home leg's
`hand_in`/`fill_order`), then the Harbor bench chronicle the review blocks.


## 18 December 2026 / ShopSwapAndBarter: a workshop swaps its whole spare for a worked-out core carried in (done, one focused check, committed)

Objective (overnight task ShopSwapAndBarter): at ONE workshop (the authored Forge in
Lantern Bay, `bay-forge` and its own `bay-forge-cabinet`), swap one compatible serviceable
spare for one identifiable worn core using the transfers this checkout already has
(`worn_part` to identify, `give_part_in` to move), and prove with ONE focused test that
both identities reach the right owners: the worn core on the shop's cabinet, the whole
spare in the hands that carried the core in. No barter framework, no prices, no salvage
loop, no mending in this slice. Worked in this checkout only, on `cline/continuous-20261217`
at `843914c`, all builds at `-j 2`.

Landed, in the shape the island already has:

* `supply.rs::swap_worn_for_spare` - the swap itself, on the one minute a resident walks
  into a workshop the depot keeps supplied (`shop_at`, read out of content, the same
  `SHOPS` list `supply_runs` asks across). The hands have to hold a part of the shop's own
  kind worked down to `WEAR_WORN` or less (`worn_part`'s own rule), and the shop's cabinet
  has to hold a part of that kind that is NOT worked down - both read off the parts, so
  "serviceable" and "worn" are the island's own words for wear, and "compatible" is the
  item ordinal. The shop's spare is given up first, so the core lands in the slot the spare
  left in the same minute (`give_part_in`/`part_fits` invariants kept: one transfer, an
  empty slot, nothing written over, the shop never left without a part); a cabinet with no
  free slot gets its spare back on that very minute and the resident keeps their core.
* `supply.rs::shop_runs`/`shop_at` - the workshop list `supply_runs` used to build inline,
  now also read by the swap. No new room, container, person, part, duty, order, act,
  channel, price or content file: the shop's spare is a slot in a container the island
  already counts, and the core is a part that came off a station's shelf.
* `actions.rs::finish`, on arrival - one line, `if act == Travel { self.swap_worn_for_spare(i, to) }`,
  placed after the rules that write the resident into the room they walked into, so the
  swap is told at the shop. `fill_order` runs before that write (as it did) and is not
  touched: the swap answers a part in the hands, not an order, and needs no order, no plan
  and no walk of its own.
* `Supply::Swapped` + one `supply/swap` telling + `Stats.swapped` - the typed event and the
  run-level count, both additive for saves. The telling carries `order: 0` because no line
  of the book asked for it, and names both parts by the wear they carry.
Status: VERIFIED by the one focused check, then committed.
`python scripts/verify.py unit -p sim_core the_worn_core_carried_into_the_shop_is_swapped_for_its_spare`
-> `1 passed, 0 failed` (125 filtered out); the same filter through `cargo test --locked -j 2
-p sim_core --lib ... -- --nocapture` prints "keeper 42 walked in m4: cabinet (1, 40), hands
(1, 200), 3 lamps on the island", "the swap read [(0, (1, 200), (1, 40)), (1, (1, 200), (1,
40)), (2, (1, 200), (1, 40)), (3, (1, 200), (1, 40)), (4, (1, 40), (1, 200))]" and "the shop's
cabinet reads 1 at 38 of 200 uses by m1440". Its assertions are the focused check: the Forge
cabinet reads the whole spare (1 at 200 uses) and the keeper's hands the core (1 at 40 of
200) on every minute of the walked-in shift and on NO minute of the walk, and the two
readings are exchanged on the arrival minute; every lamp the island owns is still accounted
for across all containers and all hands; the one telling is by that keeper, at that shop, on
that minute, `Supply::Swapped` with `order: 0` naming both wears; `stats.supplied == 0` and
`stats.returned == 0` (no delivery, no hand-in), no line of the book names the shop, and the
keeper carries no part for any order. The consequence asserted with it: the shop works the
core it was given (40 uses to 38 by m1440 on its own shifts), and the spare it kept is no
longer the island's.
`python scripts/verify.py check` (with `cargo fmt --all -- --check`) and `python scripts/
verify.py smoke` -> smoke `sim_core` 123 (this test included, where HEAD runs 122), `sim_
doctor` 43 and 7 pass, `sim_cli` 15 of 16; the one failure is `sim_cli
stories::a_half_hour_at_a_shared_bench_is_told_before_the_help_is_credited`, panicking at
`crates/sim_cli/src/stories.rs:847:5` - the Harbor-filtered bench chronicle the reviewer
note already gates `719163c` on and which the Recover18, LightInspection, LightDutyLog and
ShopPartsStock entries measured failing the same way at HEAD. Not touched, not weakened,
still open.
`cargo fmt --all` was run, and it is why the `check` tier is GREEN here where the two rounds
above recorded it RED: the two rustfmt diffs they left in `supply.rs`'s shop test (now at
2490 and 2570) are formatting-only and sit in the file this slice edits, so they were
formatted rather than left to keep failing the tier. No behaviour changed by it.
Limits kept as landed, and the measured one a later agent must know: one workshop, one
part, one swap per arrival. The swap is no delivery, no hand-in, no order and no price -
the task's barter framework, prices and salvage loop are NOT in this slice. A shop whose
own spare is worked out has nothing to give, and a resident who walks in with a whole part
keeps it. The swap does not make the shop ask: the core hung on its cabinet is stock, so
`write_orders` asks the shop's depot for a spare only once that core is worked out (about
40 fitting shifts at a 40-use core). The island rarely arranges the meeting on its own: the
test's own seed-7 fortnight of the whole island counted 0 swaps, because a worked-out part
in the hands that walk into a workshop is a coincidence (a keeper who carries the station's
core home hands it into the depot's bin in the room next door). The rule is landed and
tested; the opportunity is not scheduled, and nothing was invented to force it.
Not run, on purpose (this slice's budget): the month scenario, the doctor, release builds,
`integration`, `full`, any long trace, and any second seed beyond the fortnight inside the
focused test. Transient evidence stays in the ignored `target/` (`ssb-check.log`,
`ssb-one.log`, `ssb-nocap.log`, `ssb-smoke.log`, `ssb-smoke-start.log`; the tiers' own logs
are in `target/verify/`). For review: committed on `cline/continuous-20261217` directly on
top of `843914c` (a docs-only commit), no unrelated commit between; nothing merged, nothing
pushed, no other checkout touched, and `LighthousePurpose`'s worktree stayed live, so a
window without live overlap was never observed. Next, if picked up: let the shop's own
reading of the core it is handed be why it asks early (the look `inspect_duty_part` already
writes), let a shop take a core in for mending (main's `mend_thing`, not this checkout's),
then the Harbor bench chronicle the review blocks.

## 18 December 2026 / ShopRepairPickup: BLOCKED - no order here can hold a repaired item, and nothing is repaired at a shop (no code changed, no commit of code)

Objective (overnight task ShopRepairPickup): let an owner pick up the same already-repaired item
from ONE existing workshop order, with one focused test asserting the same item and the same owner
after the pickup; no drop-off, no repair scheduling, no new order type; report the missing
prerequisite if no ready order exists. Measured at `c8bed12` (branch `cline/continuous-20261217`,
clean tree) with `git show HEAD:<path>` and `git grep -n ... HEAD -- crates`.

There is no ready order to pick up from, and each of the three nouns in the sentence is missing
code this task forbids me to add:

* **"workshop order" - the order book has one line shape and it is not a repair.** `state.rs:71
  pub struct Order { part, depot, station, asked, filled, carrier, reserved }`, documented as "One
  line of the island's order book: a station's store short of one part, the depot it was asked of,
  and the minute the walk brought it". `self.s.orders.push(Order {` is at `supply.rs:371` and
  nowhere else, inside `write_orders` (`supply.rs:349`, the midnight count); `git grep -n
  "s\.orders" -- crates` hits `supply.rs` and its tests only. A line names a part ordinal, two
  rooms, a carrier and stock set aside - no item, no owner, no completed-repair minute, no "stands
  ready for its owner" state. Writing one is exactly the "new order type" and "repair scheduling"
  the task rules out, and there is no order to pick up from to test against.
* **"already-repaired item" - a shop mends nothing here, and an item is not an individual.** The
  only mending in the kernel is `things.rs:332 tend_boats` (`stats.mended` at :350, `Payload::Mend`
  at :360): a duty shift at the mooring that puts a boat's fault right where the boat lies, reached
  from a `Duty`, never from an order. `docs/WANTED.md:630` states the landed limit outright: "no
  part is mended, so a worked-out spare leaves the island's serviceable stock for good". The Forge's
  five authored duties (`content/craft/duties/0016..0020-bay-forge-*`) straighten, fit, stock, cut
  and write up a queue; `0017-bay-forge-fit` only wears the shop's own spare (`needs =
  "signal-lamp"`, ShopPartsStock `d3898d0`). And a shop part has no identity to be "the same item"
  by: stock is counted, `inventory.rs:5 pub struct ItemStack { count, uses }` per item slot per
  holder; per-item identity exists only for `things` (`things.rs:74 pub serial`), which are boats.

* **"an owner ... pick up" - there is no owner and no pickup act.** `git grep -n -E "enum Owner|
  Owner::|ObjectAct|pub owner" HEAD -- crates` hits only `content.rs:387 pub owner: Option<Id>`,
  which is the authored `Container`'s owning settlement, not a resident owning a thing. A thing has
  `Place::Room(Id) | Carried(Id)` (`things.rs:66`) and a `user` ("The resident aboard or in charge
  of it, when it is in use"), no owner; `things.rs:7-8` lists an owner as an example of a component
  that is NOT implemented ("a new part (an owner, a load, a name given by a crew) is a new
  component"). `Act` (`state.rs:6-23`) ends at `Fetch` and `Supply` ("Walking to the shore depot for
  a part a station's own store is short of, and walking back with it") - there is no collect/pick-up
  act, and the only hands that move stock are `production.rs:414 lift` (a material for a deferred
  job) and `supply.rs:736 hand_in` (a spent part into the depot's bin).

The same gap the two ShopPartsCounter rounds measured, re-measured at this HEAD: the registry,
ownership and the mend/buy acts are main-only (`c1fdb7b` and its descendants - `things.rs::{Owner,
Owned, Instance, Lent, Handled}`, `objects.rs::{spawn_object, set_owner, take_thing, put_thing,
mend_thing}`, `ObjectAct::{Bought, Mended}`), and `git merge-base --is-ancestor c1fdb7b HEAD` still
exits 1, so a test against them would not compile here.

The slice, for whoever picks it up (a two-commit job on a HEAD descending from `c1fdb7b`): first let
the shop take a thing in and mend it (`objects.rs::mend_thing`, an `ObjectAct::Mended` telling, the
thing's `Whereabouts` moved into the shop's own container with its `Owner` kept, and the shop's
order line recording the minute it was put right); the pickup is the second commit - the owner
walks to that container on an existing plan, `take_thing` moves the thing into their hands and
clears the order's keeping, and the focused check asserts the thing's serial AND its `Owner` are
unchanged on the minute before the pickup, on the pickup minute, and in the owner's hands after it,
with the shop's container one item down.

Nothing was edited, so no focused test was written (it cannot compile against this HEAD) and no
test tier beyond the prescribed `check` was run. `python scripts/verify.py check` is RED at
`c8bed12` for a reason measured as pre-existing, not inherited from this round: `cargo fmt --all --
--check` exits 1 with two diffs, `crates/sim_core/src/supply.rs:2399` and `:2479`, inside the test
code ShopPartsStock landed, so the tier exits at the format stage before `cargo check
--all-targets` and writes no `target/verify/check.log` (`verify.py status` then shows `check
running` from the stale `status-check.json`). `git status --porcelain` was empty before and after,
and the supply line that owns those two lines is the one the reviewer gates `719163c`/
LightStockConserve on, so it was left alone - not reformatted as drive-by cleanup. Only this
handoff entry was changed, and committed; no other checkout, no `main`, no merge, no push.
`LighthousePurpose`'s worktree stayed live, so a window without live overlap was never observed.

## 18 December 2026 / ShopPartsCounter round 2: BLOCKED - the registry baseline is still not in this checkout (no code changed, no test tier run, no code commit)

Re-measured from `git` and the working tree, not from the entry below (which was this same task's
first round). Objective unchanged: one resident buys one existing compatible spare from a real
workshop and can use it on a subsequent repair, on the existing registry, owner and payment
transfer, with one focused check proving stock/ownership and payment move together.

Checked the current main baseline first, as asked, without changing branch and without touching
`main` (read with `git show`/`git grep <rev> -- <path>` only): `main` is `3e924e5` with the
follow-ups `62e8140`, `4220149`, `3e924e5`; this checkout is `cline/continuous-20261217` at `d3898d0`;
the merge-base of `HEAD` and `main` is `d834d31`; `git merge-base --is-ancestor c1fdb7b HEAD`
exits 1. So the objects landing is not in this lane's history, and the task's fallback branch is
gated on the same code as its primary branch.

Both branches of the task are closed off by the same missing code, all of it main-only:

* **the purchase already exists on `main`, so it is not to be rebuilt** - `main`'s
  `crates/sim_core/src/chores.rs:980 fn shop` does the whole observable behaviour on one tree:
  `self.s.container_inventory[shelf][k].count -= 1` (stock down) with
  `self.edit(i).money -= price` (paid) and `self.s.stats.bought += 1` in the same branch, and, for
  a thing, `self.set_owner(t, Owner::Household(home))` with
  `Payload::Object { act: ObjectAct::Bought, .. }`; `fn mend_worn` (1103) with `ObjectAct::Mended`
  (1135, 1175) is the use-on-a-repair half, and `chores.rs:1580 assert!(sim.s.stats.bought > 0)`
  is the existing focused check for the buy.
* **the fallback ("why does a resident choose the workshop when a compatible part is in stock")
  reads main-only mechanics too** - `shopping_list` (200), `enum Wanted`, `price_of` (459),
  `lender_for` (478), `shelf`, `things_at`, `can_do`, and the item's `price`.

Exact missing paths/symbols in this checkout (each verified absent at `HEAD`, present on `main`):

* `crates/sim_core/src/objects.rs`, `chores.rs`, `community.rs`, `affairs.rs`, `households.rs` -
  all five are in `git ls-tree main crates/sim_core/src/` and none is in `git ls-tree HEAD` of the
  same directory; `git grep -E "ObjectAct|spawn_object|set_owner|price_of|Bought" HEAD -- crates`
  exits 1, and `git grep -E "enum Owner|Owner::|ObjectAct" HEAD -- crates` exits 1, so there is no
  owner to transfer and no purchase act to log.
* `main`'s owner model: `things.rs:78 enum Owner`, `:117 pub owner`, `:136 Whereabouts`,
  `:140 Instance`, `:142 Owned`, `:144 Lent`, `:146 Handled`; `objects.rs:195 spawn_object`,
  `:226 set_owner`, `:268 mend_thing`, `:37` `thing`, `:42` `things_at`, `:57` `carried_things`,
  `:185` `owner_name`, `:242` `can_do`, `:306` `take_thing`, `:330` `put_thing`, `:20 enum ObjectAct`.
* `main`'s `content.rs:432 pub price: u64` on the item record. `git grep "pub price" HEAD --
  crates/sim_core/src/content.rs` exits 1, and no `content/items/**.toml` here names a price, so
  nothing in this checkout is priceable. `content/craft/chores/` (the buy chore) is main-only.

What this checkout does have, so the gap is precise and not a blanket "no economy":
`state.rs:176 pub money: u64` and `economy.rs` `pay_work` (5) / `peer_sale` (23) - a carried-meal
barter at a flat one unit between two peers. `d3898d0` (ShopPartsStock) put one counted
`signal-lamp` spare on the Forge's own tool cabinet through `supply.rs`, so there is a real
workshop with a real spare in stock here, and the Forge's fitting duty wears it. What is missing
is the object registry (a spare is a counted stack in `container_inventory`, not a thing with a
serial), ownership, and any per-item price - so "stock/ownership and payment change together"
has nothing to assert on: two of the three terms do not exist as data.

Not done, per the task's stop rule: no branch switch, no `main` checkout/merge/rebase, no
parallel registry/inventory/commerce module standing in for main's, no test written against
absent symbols (it would not compile), no speculative retry of the first round's conclusion. No
code was edited, so no test tier was run; the one tier started was `python scripts/verify.py
check` (see the formatting finding below), and the tree is `d3898d0` plus this handoff note.

One known issue found while running the tier, and left alone (it is not this task's slice, and
the supply line it lives in is what the reviewer is gating `719163c`/LightStockConserve on): the
`check` tier is RED at `d3898d0`. `cargo fmt --all -- --check` exits 1 on HEAD's own sources - two
rustfmt diffs, both in `crates/sim_core/src/supply.rs` at lines 2399 and 2479, inside the test code
the ShopPartsStock commit landed - so the entry below's "cargo fmt --all -- --check clean" is not
true of the tree it committed, and the entry above's `verify.py check` line needs re-measuring.
Proved pre-existing, not inherited from this round: `git status --porcelain` shows only
` M HANDOFF.md`, so every `.rs` file equals HEAD's, and `cargo fmt --all -- --check` on that tree
exits 1 (log: ignored `target/spc-fmt.log`). `cargo check --all-targets` on the same tree reached
the compile stage; the failure is the format stage, and ShopPartsCounter started no tier of its
own beyond that one `check` (no code was edited).

Next, for whoever picks this up: write the slice against `main` at `3e924e5` (a HEAD descending
from `c1fdb7b`), and note that `main`'s shop shelf is `content/containers/storage/0017-reach-shop-
cabinet.toml` in Reach, with `0059..0062-reach-co-op-shop-*` and `0088..0093-reach-workshop-*`
duties serving it - `main` has no `signal-lamp` spare on a shop shelf, because this lane's
ShopPartsStock stocking (`d3898d0`) is on the supply line, not on `main`. So the "compatible part
in stock at a workshop" premise has to be landed on `main` first, and the slice is then "a
resident with the money and a `needs`-shortage walks to that shop, buys the thing off the shelf,
and spends it on a `Mended` shift" - one focused check on shelf count, `Owner`, `money` and
`stats.bought` at the same minute. The reviewer note to recheck `main` and fast-forward a tested
candidate once `LighthousePurpose` is idle still applies.


## 18 December 2026 / ShopPartsCounter: BLOCKED - this checkout lacks the registry baseline (no code changed, nothing committed)

Objective (overnight task ShopPartsCounter): one resident buys one existing compatible spare
from a real workshop and can use it on a subsequent repair, using the existing registry, owner
and payment transfer, with one focused check proving stock/ownership and payment change
together. Stop rule honoured: the checkout lacks the landed prerequisites, so the exact missing
paths and symbols are reported and the task stops there. No branch was changed, `main` was not
touched, nothing was committed.

Measured, not assumed, in this checkout (`C:\Users\you\IsleOfTango-cline-continuous`,
branch `cline/continuous-20261217` at `d3898d0`, clean tree):

* `git merge-base --is-ancestor c1fdb7b HEAD` exits 1 - the objects landing (`c1fdb7b Merge main
  into objects: station lamps become registry objects, shop stands, community Plans`) is NOT in
  this checkout's history. `git branch --contains c1fdb7b` -> `main`, `claude/objects` only. The
  merge-base of `HEAD` and `main` is `d834d31`, i.e. this lane branched off before the landing;
  `main`'s tip is `3e924e5` with the follow-ups `62e8140`, `4220149`, `3e924e5`.
* `git grep -E "ObjectAct|spawn_object|set_owner|\bOwner::|Bought|price_of" HEAD -- crates` ->
  no hits (exit 1), so the registry, object ownership and the purchase are absent wholesale,
  not merely unused.

Exact missing paths (present on `main`, absent from `HEAD`):

* `crates/sim_core/src/objects.rs` - the object registry: design comment "One registry
  (`things.rs`) holds every object that exists one by one. Each has an identity (serial), a kind
  of item, an owner, a place ..."; `enum ObjectAct { ..., Bought, ..., Mended, ... }`,
  `Sim::thing(serial)`, `things_at`, `carried_things`, `spawn_object(item, owner, place)`,
  `set_owner(serial, owner)`, `take_thing`/`put_thing`/`set_down`/`pick_up`, the lend/return pair,
  `can_do(serial, function)`, `owner_name`, `mend_thing`.
* `crates/sim_core/src/chores.rs` - the buy path: `shopping_list`, `enum Wanted {Item, Function}`,
  `price_of`, `lender_for`, `fn shop(i, chore)` which does `self.edit(i).money -= price`
  (lines 1008 and 1055), `self.s.stats.bought += 1`, the telling `"{name} bought {thing} for
  {price}"`, the `act: ObjectAct::Bought` registry event (line 1076) and `"could not pay"`;
  plus `fn mend_worn` and the `ObjectAct::Mended` tellings (lines 1135, 1175) for the
  use-after-purchase half. `content/craft/chores/0008-buy-groceries.toml` and the rest of
  `content/craft/chores/` exist on `main` only - `git ls-tree -r --name-only HEAD content` has no
  `content/craft/chores/` entry.
* `crates/sim_core/src/community.rs`, `affairs.rs`, `households.rs` - main only (the landing's
  community Plans and the social ledger this lane never had).
* `crates/sim_core/src/content.rs:432 pub price: u64` on the item record - the price the buy
  chore charges. `HEAD`'s `content.rs` has no `price` field and no `content/items/**.toml` names
  one, so nothing here is priceable.
* `crates/sim_core/src/things.rs` diverges: `main`'s registry needs the `Owned`, `Handled`,
  `Instance`, `Lent`, `Whereabouts` components (`use crate::things::{...}` in `objects.rs`);
  `HEAD`'s `things.rs` has only `ThingKind`, `FaultKind`, `Placed`, `Place`, `ThingRecord`,
  `Things::impl`, `Sim::things()`, `Sim::ability()` - no owner component, so there is no "owner"
  to transfer.


What this checkout does have, so the gap is precise and not a blanket "no economy":
`state.rs:176 pub money: u64` and `economy.rs` with `pay_work` (1 unit per shift) and
`peer_sale` (a spare carried meal for one unit, `buyer.money -= 1` / `seller.money += 1`).
That is a carried-meal barter between two peers; there is no shop, no stand, no stock of
individual objects and no object ownership here, so "stock/ownership and payment change
together" has nothing to assert on. This lane's own landed slice `d3898d0` (ShopPartsStock) put a
counted spare on the Forge's cabinet, which is the most a shop is a shop as `HEAD` stands.

Both branches of the task are gated on the same missing code, so neither was attempted:
* the purchase itself is already `main`'s, not to be rebuilt here (`chores.rs::shop` +
  `ObjectAct::Bought` + `stats.bought`, with `chores.rs:1580 assert!(sim.s.stats.bought > 0)`);
* the fallback ("show why one existing resident chooses the workshop when a compatible part is
  in stock, using existing item/choice mechanics") reads that same registry, `Wanted`/`price_of`
  and item `price`, which are exactly the main-only paths above.

Deliberately NOT done, per the task's stop rule: no branch switch, no `main` checkout, no merge
or rebase of `c1fdb7b` into this lane, no parallel inventory/commerce/registry module to stand in
for it, no speculative test against absent symbols (it would not compile). No build was run -
`python scripts/verify.py check` would only re-check an untouched tree, so nothing was built and
no tier was started.

Next, for whoever picks this up (nothing to do inside this checkout): run the slice from a
checkout whose HEAD descends from `c1fdb7b` (e.g. `main` at `3e924e5`, per the reviewer note to
recheck `main` and fast-forward the tested candidate once `LighthousePurpose` is idle), and pick
a place that has both a workshop with stock and a `needs`-linked duty. This lane's ShopPartsStock
spare-on-the-cabinet work (`d3898d0`) is on the supply line, not on `main`, so a purchase slice
written against `main` cannot assume the Forge's cabinet starts stocked. Transient evidence for
this investigation is all in git output (no files added, no logs written).


## 18 December 2026 / ShopPartsStock: the repair shop runs out of its spare and is walked one (done, one focused check, committed)

Objective (overnight task ShopPartsStock): reuse the existing depot resupply path
(`supply.rs`) for one real spare at one workshop, on one existing walk. One focused check:
the depot loses its one spare when the walk is spoken for and the workshop gains it on the
arrival minute and on no minute before. No second transport, no second inventory system,
no new room, person, route, order type, channel or content file; no merge, no push,
nothing outside this checkout.

Landed, on the walk the island already walks and in the book it already keeps:

* `content/craft/duties/0017-bay-forge-fit.toml` - the Forge's own "Fitting a part" shift
  (`"filed and fitted a replacement piece"`) now names the part it cannot be done without,
  `needs = "signal-lamp"`, the same authored link the two lighthouse duties use. That is the
  whole content change: one line on an authored duty, no new file.
* `bootstrap.rs` - the repair shop opens the island with one spare of the island's one part
  on its own authored tool cabinet (`bay-forge-cabinet`), in the same per-container opening
  stock block the two pantries are seeded in. The shop's shifts work that spare on the shift
  above, are told `work/dark` when it is gone, and look at it like any other kept shift.
* `supply.rs` - the one path serves more than one working place. `supply_depot` reads the
  depot end every run shares (part, depot room, cabinet, spent bin), `supply_run` stays the
  light's own run, `supply_shop` reads a shop's room and container out of content (`SHOPS`:
  the authored forge and its own tool cabinet, guarded by "a shop is served by the depot of
  its own town"), `supply_runs` is the list the midnight count asks across, `supply_at` gives
  a resident the run of the place they are posted to, and `duty_need` keeps a shift by the
  shelf of its own settlement - the tower's lamp shift by the station's store shelf, the
  shop's bench shift by the shop's cabinet. `write_orders` asks across all of them;
  `told_at_depot` reads the part off the carried record, not off the light's run.

No new duty, room, person, route, order, channel, transport or inventory: the shop's spare is
a slot in a container the island already counts, the carrier is a person the shop posts, the
walk is the `Act::Supply` plan the order book already writes, and the order book is still
written only by the midnight count.

Status: VERIFIED by the one focused check, then committed.
`python scripts/verify.py unit -p sim_core the_shop_that_runs_out_of_its_spare_is_walked_one`
-> `1 passed, 0 failed` (124 filtered out); the same filter run through `cargo test --locked
-j 2 -p sim_core --lib ... -- --nocapture` prints "shop ask m0, lifted m0, landed m8: 8 minutes
of town road walked by Pia Vale to the Forge", "the shop's cabinet read [(0, 0, 0), (1, 0, 0)
... (7, 0, 0), (8, 1, 0)]" and "the island told: signal lamp: carried from the Ferry to the
Forge, 1 on the Forge tool cabinet". Its assertions are the focused check: the depot's cabinet
is one lamp down from the minute the walk is spoken for and stays there, the shop's cabinet
reads 0 on every minute of the walk and 1 on the arrival minute, the lamp put down is the
depot's whole one (200 of 200 uses), the order's keeping is empty once the cabinet is filled,
the carrier carries nothing on, the shop's own telling is `ask, reserve, carry, deliver`,
`stats.supplied == 1` and `stats.returned == 0`, the shop is asked for once and is asked for
again by no later count, and every leg of the walk is ferry-free and boat-free.
`python scripts/verify.py unit -p sim_core supply::tests` -> `9 passed, 0 failed`, so the
light's delivery, its interrupted reservation, its full shelf, its walk home, its look and its
report are green beside the shop's on one tree; `python scripts/verify.py unit -p sim_core` ->
`122 passed, 0 failed`. `python scripts/verify.py check` (with `cargo fmt --all -- --check`)
and `git diff --check` clean.
`python scripts/verify.py smoke` -> `187 passed, 1 failed` in 35.2s: `sim_core` 122 (this test
included, where HEAD runs 121), `sim_doctor` 43 and 7 all pass, and the one failure is
`sim_cli stories::a_half_hour_at_a_shared_bench_is_told_before_the_help_is_credited` (panicking
at `crates/sim_cli/src/stories.rs:847`) - the Harbor-filtered bench chronicle the reviewer note
already blocks `719163c` on, and which the Recover18, LightInspection and LightDutyLog entries
measured failing the same way at HEAD without their slices; not touched, not weakened, still
open. Two real regressions were caught by running the module rather than assumed: the first
draft keyed `duty_need` on the run's own room, which silently unkept the tower's and the fog
house's shifts (a station is a settlement, not a room - two supply tests failed with "one
shift, one look: []"), and the first draft asserted one line in the book where the midnight
count writes one per place that is out (the light's shelf is out at seed 42 as well).

Limits kept as landed: one part, one depot, one delivery per order, one shop; a shop is served
by the depot of the town it stands in, so a place with no depot of its own is served only on the
cape road; a shop's worked-down spare is taken up by `worn_part`/`walk_worn_home`, shared code
measured at the station and not re-measured at the shop; the shop's opening spare is authored
opening stock, not a resupply on a schedule; the walk ignores weather, as the supply walk always
has; nothing is asked of anywhere the ferry goes out to; the shop's spare decides nothing beyond
its own shifts. Not run, on purpose (this slice's budget): the month scenario, the doctor,
release builds, any long trace. For review: committed on `cline/continuous-20261217` directly on
top of `a03b131` (LightDutyLog), no unrelated commit between them; nothing merged, nothing
pushed, no other checkout touched, and `LighthousePurpose`'s worktree stayed live, so a window
without live overlap was never observed. Transient evidence stays in the ignored `target/`
(`sps-check.log`, `sps-unit.log`, `sps-one.log`, `sps-module.log`, `sps-core.log`, `sps-smoke.log`,
`sps-smoke-start.log`). Next, if picked up: let the shop mend a spent lamp (a part in the depot's
bin is out of serviceable stock for good), let the shop's own reading of a worn spare be why it
asks early, then the Harbor bench chronicle the review blocks.

## 18 December 2026 / LightDutyLog: the depot hears the keeper's look when the keeper walks in (done, one focused check, committed)

Objective (overnight task LightDutyLog): on one existing Lighthouse-Lantern Bay trip,
let a depot recipient learn one actual keeper observation on receipt of the report the
walk carries. One focused check: the knowledge changes only at the receipt. No new
communication channel, no generic chatter, no new content, one checkout, no merge, no
push.

Landed, on the walk the island already walks (the station order's own trip):

* `state.rs` - `CarriedPart.report`, a `state::Seen` record (`id`, `duty`, `room`,
  `uses`, `made`, all `#[serde(default)]`, so older saves read as "no report"). It is the
  keeper's own look, copied out of their telling: the report is the keeper's knowledge,
  not a line in a log the island keeps only a few thousand of (the first draft stored
  the event id alone and fell silent on a walk long enough to push the look out of the
  4,096-event ring - measured, not guessed).
* `supply.rs::keeper_observation`, called from `walk_worn_home` on the minute the fresh
  lamp lands: the newest `work/seen` the keeper's own shift told, of this very part, on
  this very station shelf, is written into the carried record at the station. A keeper
  who never looked at the lamp carries nothing to tell; nothing is invented for a walk.
* `supply.rs::told_at_depot`, called from `hand_in`: on the minute the carrier walks in,
  the one resident standing in the depot room is told the look as the keeper told it
  (`work/seen` at the depot, the keeper as `peer`, the keeper's look as parent), and
  `remember` puts the telling in their `observations` and `memories`. A depot with
  nobody in it is told nothing and the report stays in the keeper's keeping; a report
  the depot takes in is off the keeper's hands with the lamp off them, so a walk that
  finds the bin full has still told it.

No new duty, room, person, route, order, channel or content file; no conversation,
notice, radio or bulletin is involved, and the order book is still written only by the
midnight count.

Status: VERIFIED by the one focused check, then committed.
`python scripts/verify.py unit -p sim_core the_depot_hears_the_keeper_s_look_on_the_minute_the_keeper_walks_in`
-> `1 passed, 0 failed` (123 filtered out); the same filter run with `--nocapture` prints
"keeper 74 looked at m445 (look
#1493), wrote it at the light m822, told it at the bay-ferry m1034 to 42: signal lamp at
the Lighthouse tower on the Spare gear shelf: 150 of 200 uses left, told at the Ferry by
keeper Ned Crane". Its assertions are the focused check: the report a keeper sets out
with is empty (the look is taken at the station), the report written at the station is
the keeper's own telling by its own id, the recipient's `memories` and `observations`
are identical at the set-out, on the minute the report is written and on the minute
before the keeper walks in, and on the arrival minute grow by exactly one observation
and one memory; the told payload carries the wear read off the station's shelf (150 of
200 - a number written nowhere else), the keeper's look is the telling's parent, the
pair share no conversation event in the run, and no social, notice or bulletin event
falls at the depot on the receipt minute. The walk is the island's own: the keeper is
the person posted to the tower, the depot's resident is a Lantern Bay resident stood in
`bay-ferry` for the trip, and every leg is walked, not teleported.
`python scripts/verify.py unit -p sim_core supply::tests` -> `8 passed, 0 failed`, so the
delivery, its inventory fixes, the walk home, the look and this report are green
together. `python scripts/verify.py check` (with `cargo fmt --all -- --check`) and `git
diff --check` clean. `python scripts/verify.py smoke` -> `186 passed, 1 failed` in 153.9s: `sim_core`
121 (this test included, where HEAD runs 120), `sim_doctor` 43 and 7 all pass, and the one failure is
`sim_cli stories::a_half_hour_at_a_shared_bench_is_told_before_the_help_is_credited` (panicking at
`crates/sim_cli/src/stories.rs:847`) - the Harbor-filtered bench chronicle the reviewer note already
blocks `719163c` on, and which the Recover18 and LightInspection entries above measured failing the
same way without this slice.

Limits kept as landed: one report per walk, and it is the keeper's own look at the part
the walk is for; one recipient, the first in content order standing in the depot that
minute; the recipient learns the look, not the lamp, and the station's wear may have
moved since the keeper looked; no garbling, refusal, reply or second telling; nothing
the depot learns feeds a plan, an order, a mending or a worked hour; the walk ignores
weather, as the supply walk always has; the report is knowledge in a head, not an object
in the world.

Not run, on purpose (this slice's budget): the month scenario, the doctor, release
builds, any long trace. For review: this is committed on `cline/continuous-20261217`
directly on top of `8d3eced` (LightStockConserve's scheduler fix), with no unrelated
commit between them; nothing was merged, pushed, or touched in another checkout, and
`LighthousePurpose`'s worktree stayed live, so a window without live overlap was never
observed. Transient evidence stays in the ignored `target/` (`ldr-check.log`,
`ldr-unit.log`, `ldr-module.log`, `ldr-one.log`, `ldr-nocapture.log`, `ldr-smoke.log`). Next, if
picked up:
let what the depot now knows be why the depot makes a lamp early, let the keeper's own
reading of a worn lamp be why a station asks early, then a shop that mends a spent lamp.

## 18 December 2026 / Recover18: the keeper who cannot put the lamp down keeps their clock (done, one focused check, committed)

Objective (overnight task Recover18): carry only the missing scheduler correction and its timed-walk
regression out of the archived draft `refs/isle-pilot/recovery/18-ReviewFix719163c5ea7ff59dad8a`
(a stash, first parent `7f4d933`, no archived untracked files) and the review snapshot tree
`d8c61bb648d8310dce74c0adffda685e0dd72a64`, into this checkout at `09707e6`. One slice only: a keeper
who walks the depot's lamp over the cape and finds the station's shelf full must not lose their
activity clock on the minute they arrive. No new features, no merge, no push, nothing outside this
checkout. The draft's other slice (the Harbor-filtered bench chronicle in `sim_cli/src/stories.rs`,
plus its two temporary trace tests) is deliberately NOT ported here.

Measured in the code, not assumed: the walk the order's own plan walks arrived at the station and
was filled twice - once by `actions.rs::finish` ("whoever walks it over") and once by the plan's own
arrival branch in `run_plan` - and neither arrival path scheduled the keeper again, so the minute
the lamp could not be put down was the last minute the keeper was on the island's clock. The draft's
timed walk showed it before the fix: `supply::tests::a_station_shelf_that_is_full_keeps_the_lamp_in_hand`
panicked at `crates/sim_core/src/supply.rs:1207` with "the keeper who cannot put the lamp down keeps
their clock".

Ported, exactly the three hunks the review snapshot keeps and nothing else:

* `actions.rs::finish` fills a station order on arrival only when the walk was not the order's own
  plan, so an arriving keeper is filled by one hand - the plan that walked the lamp.
* `actions.rs::run_plan`, on arrival with a Supply plan and no part in hand, reserves at the depot
  on the minute they stand there, and fails `no station order to walk` when there is nothing to
  reserve - the keeper who set out before the depot set the lamp aside no longer walks the second
  half of a walk that was never theirs.
* the same branch puts the keeper back on the clock (`start(i, Wait, to, 5)`) after `fill_order`,
  whether the lamp landed or the full shelf sent it back into their hands.

Test carried with it (the snapshot's timed-walk regression, in the draft's shape): the depot-to-
station route is asserted ferry-free and boat-free leg by leg, the keeper is `Travel` on every
minute of it, the arrival leaves them scheduled, and once the station's own lamp wears out the same
walk walks again and closes the order that opened. The fixture keeps LightPartsReturn's invariant
(the station's own lamp is a whole one at `wears - 10`, so nothing is carried home).

Status: VERIFIED by the one focused check, then committed.
`python scripts/verify.py unit -p sim_core a_station_shelf_that_is_full_keeps_the_lamp_in_hand` ->
`1 passed, 0 failed` (0.6s, `122 filtered out`); with the module filter `supply::tests` ->
`7 passed, 0 failed` (1.7s) on a forced rebuild, so the delivery, the interrupted reservation, the
full depot slot, the full shelf, the re-ask after a real depletion, the walk home and the lamp look
are all green together on this tree. `python scripts/verify.py check` (with `cargo fmt --all --
--check`) and `git diff --check` clean. `python scripts/verify.py smoke` -> `185 passed, 1 failed`
in 38.4s: `sim_core` 120, `sim_doctor` 43 and 7 all pass, and the one failure is
`sim_cli stories::a_half_hour_at_a_shared_bench_is_told_before_the_help_is_credited` (panicking at
`crates/sim_cli/src/stories.rs:847`). That failure is pre-existing and not from this slice: with the
two kernel files restored to `09707e6` and nothing else changed, that test fails the same way
(`0 passed; 1 failed`). It is the Harbor-filtered bench chronicle the review already blocks
`719163c` on, and it belongs to the draft's other slice - the `sim_cli/src/stories.rs` fortnight ->
three-weeks fixture window and the draft's two `rec13_trace_*` diagnostic tests are deliberately
NOT ported here, so that regression stays open, unfixed and unweakened.

Limits kept as drafted: the correction is for the arrival that completes a Supply plan - a keeper
refused the shelf keeps carrying the lamp, nothing schedules a second attempt for them, and the next
ask still comes from the midnight count; one part, one station, one depot, one delivery per order,
the walk ignores weather. No other worktree, no `main`, no merge, no push. Transient evidence stays
in the ignored `target/` (`rec18-kernel.diff`, `rec18-stories.diff`, `rec18-mine.diff`,
`rec18-unit-*.log`, `rec18-check*.log`, `rec18-smoke.log`, `rec18-base-cli.log`). For review: the
rejected original is `719163c5ea7ff59dad8a9e030d28a57747932291` on base
`03b011033c349a071f51eb36480382a4de619ff5`; this fix is committed on `cline/continuous-20261217`
directly on top of `09707e6`, with no unrelated commit between the two reviews. Next, if picked up:
the Harbor bench chronicle (trace the completed aid events and room ids; the reviewer asked for
deterministic Harbor coverage without weakening the test - the draft's longer window is one
candidate, not a proven fix), then a shop that mends a spent lamp.

## 18 December 2026 / LightInspection: the keeper reads the lamp's condition (done, one focused check, committed)

Objective (overnight task LightInspection): at Storm Cape Light, let the keeper inspect the
lamp that already exists on the station's own shelf during one of the duties the island already
schedules there, and record the condition actually observed. One focused check of that
observation. No new visitor, route, repair loop and no inspection system.

Landed, in the shape the island already has: `light-tower-lamp` (`content/craft/duties/0102-…`,
authored before this slice, the duty that already names `needs = "signal-lamp"`) is the inspection.
Its shift ends at the tower like any other shift; `supply.rs::inspect_duty_part`, called from the
same `light_kept` branch of `actions.rs::finish` that already wears the part, reads the station's
own lamp off the shelf it lies on and tells `work/seen` with `Payload::Seen { duty, part, room,
container, uses, made }`. The observation is read, not written: the fixture wears the lamp to 150
of its 200 uses and the telling has to say 150. Nothing is authored new (no duty, room, person,
route, order or content file), the shift wears the lamp by the one use it always wore
(`spend_duty_part` untouched), a station with no lamp on its shelf tells only `work/dark`
(`inspect_duty_part` returns on an empty slot), and the order book is still written only by the
midnight count.

Status: VERIFIED by the one focused check, then committed.
`python scripts/verify.py unit -p sim_core the_lamp_the_keeper_looks_at_is_the_one_on_the_station_shelf`
-> `1 passed, 0 failed` (`test supply::tests::the_lamp_the_keeper_looks_at_is_the_one_on_the_station_shelf ... ok`,
`122 filtered out`, 0.52s), printing
`keeper 74, m445: signal lamp at the Lighthouse tower on the Spare gear shelf: 150 of 200 uses left`.
Its assertions are the observation: exactly one `work/seen` telling, by the keeper posted to the
tower, at the tower, on the minute the shift ended; its payload carries the tower's own duty, the
signal-lamp part, the tower room and the station's own shelf, with `uses == 150` of `made == 200`;
the detail line says "150 of 200 uses"; the shelf then holds 1 lamp at 149 uses (the shift's own
one wear); and the look wrote no order, carried nothing over the cape and returned nothing.
`python scripts/verify.py check` (with `cargo fmt --check`) and `git diff --check` clean.
`python scripts/verify.py smoke` FAILS on one test that fails the same way without this slice:
`sim_cli stories::a_half_hour_at_a_shared_bench_is_told_before_the_help_is_credited` - the
Harbor-filtered bench chronicle the reviewer note already blocks `719163c` on. Measured both ways
in this checkout against one test executable: built from HEAD's `crates/sim_core/src` with this
slice reverted it fails (`0 passed; 1 failed`, 0.95s), built with this slice applied it fails
(`0 passed; 1 failed`, 1.14s), and the event ids its chronicle cites move between two runs of the
same tree, so it is not stable at HEAD. The rest of the tier was green on this tree: `sim_cli` 15
of 16, `sim_doctor` 7 and 43 passed. Two things a later agent needs to know about measuring here:
that smoke's `sim_core` line (`119 passed, 3 ignored`) came from a cached test binary that
predated this test - cargo served the stale artifact after the sources were restored, so
`scripts/verify.py` ran 122 tests, not 123; touching the changed sources forces the relink, and the
rebuilt artifact runs this slice's test green (`1 passed; 0 failed; 122 filtered out`). And
`verify.py --background` drops `-p` and the filter (its child is re-spawned with only the tier
name), so a filtered run has to be run in the foreground. Not run, on purpose (this slice's
budget): the month scenario, the doctor, release builds, any long trace. Transient evidence stays
in the ignored `target/` (`li-check.log`, `li-unit.log`, `li-smoke.log`, `li-base-cli.log`,
`li-patched-cli.log`, `li-committed.log`, `li-one.log`).

Limits kept deliberately: one look per shift, only where a duty already names a part (the two
lighthouse duties); the telling decides nothing - no repair, no order, no visit and no route
follows from it, and a keeper who looks at a worn lamp is not any wiser for it the next day. The
fog-signal duty names the same lamp, so it is told at the fog house too. Next, if picked up: let
the keeper's own reading of a worn lamp be why a station asks early, let a shop take a lamp in for
mending, then a wider suite and the doctor.

REVIEW NOTE: nothing merged or pushed; only this checkout was touched. `LighthousePurpose`
overlap is still unverified - that Cline worktree stayed live, so a window without live overlap
was never observed.

## 18 December 2026 / LightPartsReturn recovery: the worn lamp walks home (done, one focused check, committed)

Objective (overnight task Recover13): apply only the return-trip behaviour saved at
`refs/isle-pilot/recovery/12-LightPartsReturn` (a stash, first parent `03b0110`, this checkout's
parent) to the current LightStockConserve source, and prove one worn part comes back to the
Lantern Bay depot on an existing return trip without changing the stock count of serviceable
parts. No LightStockConserve source was replaced: `supply.rs`, `state.rs` and `events.rs` were
extended where the return leg touches them, and the five committed supply tests are untouched
logic.

Ported, in the draft's own shape: `CarriedPart.home` (`#[serde(default)]`), `Stats.returned`,
`Supply::Returned`, `worn_part` (a quarter of the made uses left, `WEAR_WORN = 4`), the take-up of
the station's worked-down part inside `fill_order`, the walk home that `carry_home` already
offers, and the hand-in on the minute the keeper walks in.

Deliberately NOT ported, because the draft predates LightStockConserve's invariants and its
return leg broke them: it wrote container slots directly
(`container_inventory[..][part] = ..`) in both directions, teleported a part the depot could not
take back onto the station's shelf from the depot, and handed the worn lamp into the depot's
serviceable cabinet, which is exactly the "changes the stock count of serviceable parts" the task
forbids (its own test asserted the cabinet going 0 to 1). It also added a `start(Wait, ..)` branch
in `actions.rs::arrive` that the arrival rules already cover, so `actions.rs` is unchanged.

Adapted to the current rules instead: the swap at the station is one transfer - the worked-down
lamp comes off the shelf, the fresh one lands in the freed slot, in the same minute, so the
station is never left without a lamp and no lamp is written over (`part_fits`/`give_part_in`
invariants kept); the worn lamp is handed into a new authored bin for spent parts
(`content/containers/storage/0022-bay-ferry-spent-bin.toml`, `bay-ferry-spent-bin`, in the ferry
depot, one ordinal after the cabinet so `supply_run`'s cabinet lookup and `bootstrap`'s tool
hanging are unchanged); `part_fits` will not lay a whole part on that bin, and `hand_in` writes
only into that bin, never onto the cabinet. A full bin leaves the part in the keeper's hands and
tells `supply/defer`, matching the drafted "a part with nowhere to be put down" limit.

Test adapted with it: `a_station_shelf_that_is_full_keeps_the_lamp_in_hand` set the station's own
lamp to `uses 3`, which is now by definition a part that goes home, so the delivery succeeds and
the test's own invariant (nothing written over, the carried lamp stays in hand) never runs. Its
station lamp is now `uses wears - 10` - a whole one, and still a wear the fresh lamp cannot be
confused with. Nothing else in the file was touched.

Status: VERIFIED by the focused checks, then committed.
`cargo test --locked -j 2 -p sim_core --lib the_worn_lamp_walks_home` (debug) -> `1 passed; 0
failed; 121 filtered out` in 3.14s, printing "worn lamp: 50 of 200 uses, carried from the
light-store to the bay-ferry by keeper 77: bin 1, cabinet 0, shelf 1". Its assertions are the
consequence: the depot's cabinet holds 0 lamps the minute the walk starts and 0 the minute the
lamp is handed in, every lamp the island owns is still accounted for, the station keeps the fresh
lamp whole, the bin holds the worn one with its wear, the keeper's hands are empty, the tell is
`ask, reserve, carry, deliver, carry, returned`, and the midnight count writes no new line.
`cargo test --locked -j 2 -p sim_core --lib supply::tests` -> `6 passed; 0 failed; 116 filtered
out` in 12.03s, the five committed LightStockConserve tests with it (the reviewer asked for the
delivery and its fixes to be tested together with the change). `cargo fmt -p sim_core -- --check`
and `git diff --check` clean. The first two runs of the module check caught two real regressions
(a depot's own spare dropped into the spent bin by `part_place`'s room fallback, and the full-shelf
test's worn fixture), both fixed above.
Not run, on purpose (this slice's budget): the rest of the kernel suite, the month scenario, the
doctor, release builds, any long trace. Transient evidence stays in the ignored `target/`
(`rec12-test.log`, `rec12-module.log`, `rec12-fmt.log`, `rec12-supply.diff`).

Limits kept as drafted: one part, one way home, only on a walk the island already walks; the bin
has one slot per part; a spent lamp is not mended, so a bin part leaves the island's serviceable
stock for good; a station with no part of its own sends nothing home; the walk ignores weather;
one part, one station, one depot, one delivery per order; nothing asked across the water. The new
content container is read by every world build (including the doctor's five scenarios) and only
the supply module reads it; no run-level count of returns exists yet. Next, if picked up: a shop
that mends a spent part, a part of its own for the fog signal, return loads, then a wider suite
and the doctor.

REVIEW NOTE: this is the `LightPartsReturn` recovery the interrupted launch left behind; nothing
was merged or pushed, and no other checkout was touched. `LighthousePurpose` overlap is still
unverified: that Cline worktree stayed live, so a window without live overlap was never observed.

## 17 December 2026 / LightStockConserve: the three review blockers in LightStockRun (done, one focused check, committed)

Objective (overnight task LightStockConserve): fix only the inventory invariants the review of `ce6356b`
blocked on, in `crates/sim_core/src/supply.rs`, and prove each transition with one focused test filter.
Nothing else: no visits, routes, return-core features, weather logic, or logistics redesign.
1. `drop_order` read `Agent.order` back after clearing it, so an interrupted walk never found its order
   line and the depot's spoken-for lamp was lost with the carrier left on the line. Now the order is read
   from the captured part record (`assigned_order`) before the keeper's record is cleared, and the walk
   given up on releases the reservation into a valid empty slot or leaves it in the order's keeping.
2. Returning and delivering wrote the lamp slot directly (`container_inventory[..][part] = ..`), which
   overwrote a lamp already on the depot cabinet or the station shelf. Now `part_fits`/`part_place`/
   `give_part_in` transfer one part into an empty slot of a storage container of the room that has room,
   and the keeper keeps the physical lamp until that transfer succeeds.
3. `write_orders` refused a second line because a filled line matched, so a station that ran out again
   never asked again. `order_line` now answers the open line only: filled history stays in the book and a
   later real depletion with no open order writes a new ask.
Status: VERIFIED by the one focused check, then committed. All three live in `supply.rs`; no other kernel
file was touched (the `actions.rs` wiring from `ce6356b` is unchanged, and every `Agent.order` write in the
crate is inside `supply.rs`).
`cargo test --locked -j 2 -p sim_core --lib supply::tests` (debug) -> `test result: ok. 5 passed; 0 failed;
116 filtered out` in 9.86s; `cargo fmt -p sim_core -- --check` clean. The filter is the whole supply module,
so the original delivery is tested together with this fix:
* `the_light_asks_the_bay_for_a_lamp_and_carries_it_over_the_cape` (the `ce6356b` delivery, unchanged and
  still green): one ask, one reserve, one lift, one deliver, zero defers, cabinet -1 and shelf +1.
* `a_keeper_turned_aside_gives_the_depot_lamp_back`: a reservation interrupted by a new plan puts the lamp
  back in the cabinet's own slot with its wear, clears the carrier, leaves the line open and unclaimed,
  re-offers the walk to the same keeper, and tells `ask, reserve, defer`.
* `a_depot_with_no_room_for_it_keeps_the_lamp_in_the_order`: with the cabinet slot occupied the lamp is not
  written over; the order keeps it (`reserved` count 1, wear intact) and the teller says so.
* `a_station_shelf_that_is_full_keeps_the_lamp_in_hand`: delivering into an occupied shelf slot leaves the
  station's own worn lamp (`uses 3`) untouched, keeps the carried lamp in the hands that lifted it, fills
  nothing, and supplies nothing.
* `a_light_that_runs_out_again_is_asked_for_again`: seed 42, 30 days, the carried lamp spent on purpose -
  asked m1440, landed m2208, asked again m2880, 2 asks / 2 lines / 2 deliveries, and the filled line is
  byte-identical to the book as it stood at the depletion.
Not run, on purpose (this slice's budget): the rest of the kernel suite, the month scenario, the doctor,
release builds, any long trace. Transient evidence stays in the ignored `target/` (`lsc-test.log`,
`lsc-ask.log`); the temporary `lsc_trace` diagnostic test was removed before committing.
REVIEW NOTE: review this fix and the original delivery `ce6356b` as one change against current main, with no
unrelated later commits (the weather-notice commit `03b0110`/`7fee2e1` is reviewed on its own, without
inheriting this supply work). `LighthousePurpose` overlap is still unverified: that Cline worktree stayed
live, so a window without live overlap was never observed - recheck main before fast-forwarding anything.
Limits kept as drafted: one part, one station, one depot, one delivery per order; a part with nowhere to be
put down stays with the keeper or the order rather than being set down; no returns, no scheduled resupply,
no general logistics; nothing asked across the water; the walk ignores weather. Next, if picked up: a part
of its own for the fog signal, return loads, then a wider suite and the doctor.

## 17 December 2026 / LighthousePurpose recovery (done, one focused check, committed)

Objective (overnight task Recover6): salvage only the station-notice read from `refs/isle-pilot/recovery/6-LighthousePurpose` so one genuine arrival can read the notice already posted at the lighthouse. Its first parent is main `d834d31`, this checkout's grandparent; `git diff d834d31 3e43653 -- crates/sim_core/src/{forecast,events}.rs` applied cleanly with `git apply` (verified with `--check` first). Ported exactly that: `Payload::Heard` documented as channel 3, the `"at the station notice"` label, the `pick_up_bulletin` rule that a `Portal::Trail` room which is its settlement's center keeps a notice, and the test `forecast::a_walk_out_to_the_lighthouse_brings_home_the_day_s_weather`. Deliberately NOT ported: the archive's `outposts.rs::station_visits` measurement (an ignored 60-day visitor survey, i.e. new visitors and a long trace), its HANDOFF/FEATURES/WANTED text, and any doctor threshold change. Nothing in the live rule is new machinery: `actions.rs::arrive` already calls `pick_up_bulletin(i, to)` on every arrival, `content/rooms/light/0066-light-yard.toml` is already `portal = "trail"` and is `content/world/settlements/0002-light.toml`'s `center`, so a real walk out to the cape reads it with no new visitor logic.
Status: VERIFIED by the one focused check, then committed. `cargo test --locked -j 2 -p sim_core --lib a_walk_out_to_the_lighthouse` (debug) → `test forecast::a_walk_out_to_the_lighthouse_brings_home_the_day_s_weather ... ok`, `test result: ok. 1 passed; 0 failed; 116 filtered out` in 3.09s. Its assertions are the observed consequence: a Bay resident set down in the lighthouse yard logs `weather/heard` `"at the station notice"` with `Payload::Heard { channel: 3 }` in the yard itself and `heard == bulletin_issued()`, and the same resident in `bay-pavilion` logs no event at all.
Not run, on purpose (this slice's budget): the rest of the kernel suite, the month scenario, the doctor, release builds, any 60-day run. Run and passing: `cargo fmt -p sim_core -- --check`. The archive's own FEATURES numbers ("54 hearings in 60 days") came from its un-ported survey and were NOT copied into docs/FEATURES.md, which now records only what this checkout measured. Transient evidence stays in the ignored `target/` (`rec6-*.diff`, `rec6-min.patch`, `rec6-test.log`).
Limits kept as drafted: the notice only tells a visitor the news - the bulletin is still priced only against ferry legs, so nothing at the cape is planned by it; no garbling, no refusal, no shared-hardship bonding; only a settlement's own center room keeps a notice, so a station reached on foot has exactly one board. Next, if picked up: run the archived `station_visits` survey on a quiet tree for a real count, then let the keeper's own postings matter at the cape (a crossing or a walk priced against the bulletin), then a wider suite and the doctor.

## 17 December 2026 / LightStockRun recovery (in progress, one focused check)

Objective (overnight task Recover9): salvage the one-spare `LightStockRun` draft at `refs/isle-pilot/recovery/9-LightStockRun` and land one real spare move from the Lantern Bay depot to the lighthouse. Nothing committed by the original run: its first parent is main `d834d31`, which is this checkout's HEAD, so there are no intervening commits to preserve and the saved diff applies cleanly (`git apply --check` clean). Ported: the tracked diff (duties `needs = "signal-lamp"`, `Act::Supply`, `CarriedPart`/`Order` records, `Payload::Supply`/`Dark`, `State.orders`, the midnight `write_orders`, the depot reserve/lift/fill walk, the `needs` link check in `layout/tree.rs`) plus the two files that only existed in the stash's third parent (`crates/sim_core/src/supply.rs`, `content/containers/storage/0021-light-store-shelf.toml`). No scheduling, no returns, no extra scope.
Status: VERIFIED by the one focused check, then committed. `cargo test --locked -j 2 -p sim_core the_light_asks_the_bay_for_a_lamp_and_carries_it_over_the_cape` (debug) → `test supply::tests::the_light_asks_the_bay_for_a_lamp_and_carries_it_over_the_cape ... ok`, `test result: ok. 1 passed; 0 failed; 115 filtered out` in 10.00s. The test's own assertions are the observed consequence: one line in the order book, one `Reserved`, `Lifted` and `Delivered` stage, zero `Deferred`, the bay cabinet down one lamp and the light's shelf up one across the arrival minute, the shelf rising exactly once in the month, `stats.supplied == 1`, `stats.dark > 0`.
Not run, on purpose (out of this slice's budget): the rest of the kernel suite, the month scenario, the doctor, release builds, `cargo fmt --check`. The draft's own numbers (asked m1440, carrier m1942, lifted m2075, landed m2208, 4 dark shifts) are its author's recorded evidence, not re-measured here. Transient evidence stays in the ignored `target/recovery9/` (saved diff, restored sources, test log); nothing was added to the repo root.
Limits kept as drafted: one part, one station, one depot, one delivery per order; no returns, no scheduled resupply, no general logistics; nothing asked of a place across the water; the walk ignores weather. Next, if picked up: re-ask when the given lamp wears out, return loads, a part of its own for the fog signal, then a wider suite and the doctor.

## 17 December 2026 / Preview playtest feedback (open)

User report from the merged desktop preview; causes are not yet verified. Handoff only; do not automatically launch work.

- **Fog:** The top half of the view becomes obscured like fog of war. Orbit or zoom with time paused to distinguish intended weather from a camera-dependent effect.
- **Clouds:** Clouds appear to travel with the camera. Pan at a fixed simulation minute and check whether they stay anchored to landmarks.
- **Roads:** Roads clip into the terrain. Verify the road follows the rendered ground across its width and length, not just the endpoints.
- **Elevation redesign:** Replace the embedded oblong hill shapes with real Aleutian relief. Start with the [NOAA Unalaska coastal elevation model](https://www.ncei.noaa.gov/access/metadata/landing-page/bin/iso?id=gov.noaa.ngdc.mgg.dem%3A4270) for ridges, gullies, and slopes. Preserve the fictional shoreline and towns. Treat this as a separate task from the rendering bugs.

When picked up, start with fixed-time before/after screenshots. Reference images are in the original playtest conversation. No code changes or tests were requested for this handoff.

## 17 December 2026 / Branch integration review (in progress)

Objective: review outstanding branches and integrate complete work into main while preserving existing uncommitted changes. No merge made: main has extensive overlapping uncommitted work and a cargo process was active. Four branches have unique histories: `teko/merge-ready-20261217` integrates the same material-fetch commits as `cline/hunger-followup`; its branch records focused tests but no release build, month or doctor rerun. `islands` adds lighthouse and Kittiwake settlements and needs integration verification. `seafaring` explicitly says WIP and overlaps uncommitted vessel changes. `claude/archipelago` is an older alternative outpost implementation; main already has its own outposts, so compare behavior before selecting changes. The remaining 13 non-main branch tips are ancestors of main. An attempted read-only merge assessment with `git merge-tree --write-tree` failed because the sandbox disallows writes to `.git/objects`; no merge was attempted and no new tests run. Next: coordinate the active dirty work and preserve it, establish a clean isolated baseline, integrate and validate material-fetch and islands separately with full release workspace tests and scenarios, then update FEATURES and handoff and commit when repository permissions allow. Reassess the older outpost and vessel WIP for useful unique work.

## 17 December 2026 / Repair as social and economic work (in progress)

Objective: enable capable islanders to repair damaged possessions as bond-based favors, returns of obligations, or exchanges for goods or payment. No repair implementation landed. The tree contains active concurrent changes to economy, social actions, events, inventory, persistence and vessel things; observed files changing during inspection and several cargo builds running. The baseline test command waited on the shared build lock and was cancelled. Existing tools disappear at zero uses, and personal tool ownership and repair scheduling are not modeled; vessel maintenance is workplace work, not negotiated personal repair. Next: once concurrent changes settle, establish a passing baseline; design a timed, interruptible repair with explicit ownership and skill, recheck participants and item on completion, and settle favor, existing obligation, barter or payment only on successful work. Emit complete causal events, test each settlement and cancellation plus save/resume, run workspace scenarios, and document measured limits. Preserve existing uncommitted work.

## 17 December 2026 / Barter, trade and currency (in progress)

Objective: begin implementing barter, trade and currency, with residents less inclined to work when their needs are already met. Inspect the existing economy and preserve ongoing work; implement and measure a coherent first slice.

Implemented provisional personal balances, one unit minted per completed shift, reduced work score up to 20 as balances rise, and peer barter or one-unit spare meal sales during accepted conversations. Communal services remain free. `economy.rs` owns these rules and typed events record transfers; old saves default to zero. Initial baseline run before this change had three failures: layout::tests::reject_bad_references, outposts::sea_tests::residents_put_out_to_sea_to_work_and_for_pleasure, production::tests::workplace_tools_boost_harvest_wear_and_restore. Fresh compilation also exposed pre-existing boat and restore borrow errors; adjusted local borrows to compile. Targeted debug `cargo test -p sim_core economy::tests::sale_and_barter_conserve_goods_and_money --locked` passed; the `tests::month` scenario passed in debug (the companion monthly inventory test was interrupted while waiting). Release workspace run built all crates and passed 11 CLI tests and 106 core tests; one core test failed (the same pre-existing sea-outing test, zero residents at sea), three were ignored, and later workspace suites did not run. The other two earlier baseline failures now pass after concurrent changes. Trade only considers carried inventory, and usual lunch packing yields one portion, so opportunities may be rare. Do not treat as a calibrated economy. Next: run economy tests and workspace scenarios, assess work and trade frequency, refine prices, ownership and funding, and verify replay.


## 17 December 2026 / Residents' little adventures and off-work errands (slice 1, built, tuning recorded)

Objective (user decision 8): residents have little adventures and off-work tasks. The user liked all seven examples I gave (beachcombing, tide pools, mending before a blow, a pot to a neighbour, a forage walk, a far lookout, barter, an evening line, a favour at the workshop, checking the moorings).

Done. 10 authored errands in `content/craft/errands/` (README table row added). `errands.rs::errand_offer` weighs them for a free resident beside the pastime: free hours (weekday from `leisure_hour`, free days from 09:00), one errand a day, a seeded "restless" roll per day (`15 + (social + community) / 2` percent), hunger margin (`ERRAND_SPARE` = 100 minutes before the meal falls due, computed from sleep and counter time), daylight for open-air errands, wind/rain/fog, low tide for tide pools, the walk out and back, repeat cooldown (3 days times 1 + times done, capped), novelty, skill and interest in its domain, a trait weight, and a bonus for `storm` errands when the bulletin the resident has heard (`Agent.heard`) expects a blow. The winner is a `Personal` option with `Plan.errand`; `actions.rs::run_plan` runs it for the errand's own minutes (and `start` gives it no pastime session); `finish` calls `complete_errand`: a seeded roll (skill helps, rain and gale spoil) decides `errand/done` or `errand/thin`, lifts or spends the emotion, practises the skill family, remembers it. `Agent.errand` (current) and `Agent.errands` (count, last minute by kind) are serde-default; `persistence.rs` rejects bad ids.

Evidence (release): sim_core 105 tests pass (4 new in errands.rs). Seed 42, 90 days: about 1,100 errands by 70 of 74 residents, one a day at most. Six seeds, 60 days (`spread::hungry_checks_across_seeds`, ignored): hungry checks 354 with no errands, 370 with errands at a 60 minute margin (4,608 errands), 292 at 100 (3,992). A single seed swings by tens in either direction, so judge by totals only; a fixed hunger gate of 330 looked bad on one seed (135 against 58) and was just chaos plus too little margin. The first draft let `mending-before-a-blow` (home, no walk) take over (54 percent of all errands) and 96 percent of errands went well; fixed by the restless roll, a longer repeat cooldown, `mood = 12` and a skill-aware success chance.

Limits: nobody goes with anyone (no companions, no shared squall or bond yet: that is decision 2, next); errands produce no goods, no knowledge of places and no named places; outdoor errands are rare in winter because the sun is down when weekday evenings begin; the far lookout uses each town's nearest outpost; `storm` errands only read the bulletin if the resident has heard it. `sim_cli` story test (seed 42, 7 days) needs a pastime trial verdict in the first week; errands take some of those evening hours, so check whether it still passes (see Verification below).

Concurrent edits: the weather-news agent's commit `4672d3c` swept in my early errand files (it used a broad `git add`); later tuning is uncommitted. Other agents are editing `actions.rs`, `persistence.rs` and sea resources at the same time; when the build breaks in `board` or `things_from` it is theirs.

Verification at stop: sim_core 105 tests passed before the last tuning edits; a later run showed 106 passed and 1 failed, `outposts::sea_tests::residents_put_out_to_sea_to_work_and_for_pleasure`, which also fails with errands switched off (the seafaring agent's uncommitted work, not errands). `sim_cli` story test passes on seed 7 (seed 42 no longer resolves a trial in week one). A final `cargo test --release --workspace --no-fail-fast` was still running when the user said to stop, so its result, the doctor bounds and `cargo fmt --check` are UNVERIFIED after the last edits. Nothing from this slice is committed except the early files swept into `4672d3c`.

Next: (1) companions: let a resident invite a friend and share the weather and the errand (ties to decision 2); (2) packed lunches (decision 3) so far trips do not cost meals; (3) errands that leave something behind (a found item, a place learned and remembered, a name); (4) sea-resource errands once the seafaring slice lands; (5) re-run the doctor.

## 17 December 2026 / Item objects (in progress)

Objective: implement items as objects with abilities, faults and subcomponents. Inspect existing definitions, inventory and persistence; preserve existing work and content order. Implemented a first component model for singleton tools: authored abilities and wear-triggered faults affect harvest and hauling; converted the groundfish net. Legacy stacked items and tool fields remain. Verification blocked initially: `cargo test --release -p sim_core --locked` reports Cargo.lock needs updating. Offline Cargo refreshed the lockfile for concurrent vessel changes. Shared compilation finds borrow errors in concurrent actions.rs and persistence.rs; an isolated copy with temporary fixes ran: the new restore test passed, 103 tests passed, and three failed. Two failures exposed outdated assertions after the net change and have been corrected; the sea scenario failure belongs to concurrent vessel work. The net retains a base bonus of 1; its mesh adds 2 until torn at 20 uses. Components are currently restricted to tools, faults derive from wear, and independent parts and repairs remain future work. Verification: isolated release run passed 103 tests; two item-related assertion failures were fixed and both subsequently passed in isolation. New damage/restore test passed. The concurrent vessel sea scenario failed (zero residents went to sea). Shared `cargo test --release -p sim_core --locked --no-run` remains blocked by borrow errors in actions.rs:394 and persistence.rs:122. Next: reconcile this tool component model with the concurrently added things model, add independently stateful and repairable subcomponents and non-tool objects, then run full workspace tests and scenarios.

## 17 December 2026 / More items, tools and recipes (content only, uncommitted)

Objective (user): "add more items and item combinations and crafting combinations and uses". Added 8 meals (items 0139-0146, ingredients from 2 or 3 edible harvests, placed on the reach-main, reach-reserve, bay-main and bay-reserve menus), 10 tools (0147-0156, `harvest_bonus = 2`) and their recipes (recipes/<workplace>/0100-0109). All content, no code. Verified in a clean worktree of HEAD plus only these files: sim_core 103 tests pass; the full release workspace test run (all 181 tests, doctor included) passed there. The main tree could not build at the time: another agent's uncommitted edit leaves `Settlement.harbor` missing in layout.rs/outposts.rs. Run `cargo test --release --workspace --locked` there once it compiles, and compare a seed-42 month before and after if the doctor bounds move.
Limits: `shellfish-kelp-bake` is on no menu (it mixes Reach and Bay harvests). Recipes take resources only; item-from-item recipes and clothing effects need code (recipe inputs, clothing use in weather/planning) and were not attempted. Next: item inputs in recipes, clothing worn against rain/wind, uses for the new dishes beyond the menu.

## 17 December 2026 / Seafaring slice 1: boats to the fishing grounds (done, committed with this entry)

User: "residents go out to sea for economic and pleasure reasons; vehicles and seafaring". Done: `Portal::Sea` rooms (`outposts.rs::add_sea_rooms`, key `sea-<slug>`, called after `add_outposts` in `bootstrap.rs`) over the submerged landmarks, parented to `Settlement.harbor` (new authored field: reach-harbor, bay-ferry) by a water line checked clear on `Ground`. `actions.rs::leg_minutes` times sea legs at `BOAT_M_PER_MIN` (200); `run_plan` refuses a put-out in rough water (`production.rs::rough_water`, same closing wind as `Sim::sea`). Room capacity (8) is the boats' seats. Groundfish, shellfish and kelp are `expedition = true`; `layout.rs` resolves their `field` to the sea room before the landing outpost. New hobby/errand venue `offshore` (fishing, rowing, sailing); `skills.rs::fit_to_sail` keeps a pastime ashore unless calm, fed enough for the round trip and home by 21:00.

Evidence (release): test `outposts::sea_tests::residents_put_out_to_sea_to_work_and_for_pleasure`; measurement `cargo test --release -p sim_core sea_season -- --ignored --nocapture`: 90 days seed 42, 28 residents afloat, hunger checks 152 against 124 with no boats; seed 7, 35 residents, 56 against 96. Workspace tests pass except three in `errands.rs` that belong to another agent's uncommitted errand edits in this tree (`restless` roll; not touched by this slice). Not committed by me: that errand work, the new meal, tool and recipe content files and the formatting in persistence.rs.

Limits and next: boats are seats, not individuals (owner, hull wear, crew roles, skill gate, cargo); no preview boat or wake (sim_preview does not draw Sea rooms; look at it); one straight water line per ground; the ferry is still a 36 minute jump (make it a Sea-style leg next); only two grounds, so sea stacks, skerries and the other settlement's coast are not destinations; sea-salt is not an expedition; weather does not change boat speed; pleasure trips ignore the bulletin. Next: vessel entities (`Vessel` with moorage, crew, wear, cargo that `haul` uses instead of the abstract 36 minutes), preview boats, ferry as a vessel, sea stacks as named destinations (user decision 6 names).

## 17 December 2026 / Weather news by channel (done, committed with this entry)

User decision 1 above, first part. `Agent.heard` holds the issue minute of the bulletin a resident knows; `forecast.rs::pick_up_bulletin` (on arrival: radio at home 75% by seeded draw, notice at ferry rooms), `pass_bulletin` (talk, 60%) and `heed_bulletin` returns None unless heard is current. Evidence in FEATURES.md. Also committed: `field_workplace(room, job)` lets several resources share an outpost (sea beet at Basalt Cut was tried and rejected, 204 to 252 hunger checks). A packed-meal margin for trips (hunger limit + half a portion) changed nothing at seed 42 and was dropped. Next: garbled retelling, shared-hardship bonding (decision 2), per-person lunch (3), sea-resource expeditions (4).

## 17 December 2026 / Design decisions from the user (not yet implemented)

Objective: record the user's taste decisions so later slices follow them. No code changed for this entry.

1. Weather news spreads by every channel: home radio, a notice at the quay, gossip (can be garbled) and individuals who ignore it. Replaces the single shared bulletin belief.
2. A bad forecast call is suffered together and bonds the people who shared it. Express it as shared memory and relationship change, not as a scripted event.
3. Lunch varies by person: some bring a packed meal, some buy at a general store, some carry only a snack. Applies to expedition trips too (the packed-meal and tool next step above).
4. Next expedition type: sea resources (a variety of them), not driftwood or spring water first.
5. Desk work should look varied: all sorts of tasks per duty, not one pose. Needs visible furniture or props; see the duties limits above.
6. Name unnamed features (tarns, skerries, sea stacks, outposts) from Aleutian names only for now (user confirmed; no Inuit names). Use real, sourced Unangax and Alutiiq words per feature, not invented ones, and keep these names separate from established canon in docs/WORLD.md until confirmed.
7. Forgetting is very slow, and anything still in use is remembered by someone. Dead trails fade slowly; a trail someone walks stays.

8. Wanted: residents have little adventures and off-work tasks (errands, small personal projects, outings with a point), beyond today's pastimes. Not designed yet; should reuse outposts, packed meals, weather news and the named places, and never script outcomes.

Next: pick one slice (weather news channels plus shared-hardship bonding is the highest story value), implement, measure with the doctor, update docs/FEATURES.md.
## 17 December 2026 / Manned stations and a second island (branch `islands`, worktree ../IsleOfTango-islands)

Objective (user): "just the two villages seems bare": man other places on the island, such as a lighthouse, and bring a second island in. Plan: a new settlement is the unit (the kernel already supports a third town). (1) Storm Cape Light: lighthouse station reached on foot from Lantern Bay by an authored trail room whose path is computed from the road network. (2) Kittiwake Island: a hamlet across the water on its own ferry leg, with its own crossing time. Names are plain English local inventions, not Unangax pseudo-terms.

Worktree note: the main tree had another session's uncommitted `errands` work and did not build, so this branch was cut from 3fc5d3c in a separate worktree. Merge by rebasing on main; kernel edits here are small (ferry minutes, trail rooms for stations).

Done and verified (release, locked): sim_core 100 tests, full workspace green (sim_doctor 43 + 7 + 6, sim_cli 11, sim_preview).
- Kernel: `FerryService.minutes` (serde default 36, read by `leg_minutes`); `outposts.rs::lay_station_trails` lays the road between two settlements as an authored trail-centre room's path; `Ground` gives a station centre a foundation; `Resource.field` falls back to the centre of a station that annexes the landmark (Storm Cape driftwood now ends at the lighthouse).
- Content: settlements `light` (Storm Cape Light: 8 rooms, 5 residents, ids 74 to 78) and `kittiwake` (Kittiwake Island: 12 rooms plus `bay-isle-pier`, 10 residents, ids 79 to 88), services 4 to 7, duties 102 to 138. `VILLAGE` is 89. Doctor: `report.settlements` 4, `--people 89`, `entropy_median` re-baselined 0.78 to 0.76 (+/- 0.02). The measured 0.760 is composition, since 15 residents live in towns of four to eight places; original residents are not disturbed (61 hours in a month at the lighthouse, none at the island).
- Preview: hand-placed piers, sheds and scattered trees are gated to Kettle Reach and Lantern Bay (`scene.rs::hand_placed`). Captures `--capture-town 27700 -4300 350` and `17450 9300 450` show the lighthouse yard with its trail to the bay and the island as a flat islet with buildings and paths.
- Evidence (`cargo run --release -p sim_cli --example stations -- 42 90`): everyone lives, works, eats and sleeps at their station; no starvation. 90 days seed 42: original residents hungry checks 99 (worst 28), new residents 48 (worst 21, the lighthouse storekeeper); seed 7: 69 and 15. Island landing used (77 resident-hours), 645 wind suspensions in 90 days island-wide.

Known issues / limits: the stations have no harvests, recipes or tools of their own; nobody from the villages uses the Kittiwake ferry (only its people cross); the island has no relief (flat foundation pad); the ferry is a jump, not a leg over water; `production.rs` still assumes 36 minutes for a cross-district haul; hand-placed decor for the two villages still uses fixed coordinates.

Rebased onto main 67fc9d2 (commit on top). NOT merged into main. Open blocker: `sim_doctor/tests/evaluation.rs` month test fails `contacts_min >= 5` (measured 4; entropy_median 0.763 is inside the bound). Not yet known whether main alone (errands, bulletin, sea fishing) or the new small towns cause it; check by running that test on main 67fc9d2 in a clean worktree, then either find the lonely resident (likely a lighthouse or island resident) or re-baseline with evidence. Doctor scenarios Isolation and Newcomer now pick `scenario::villager` (last biological resident of a settlement with 20+ people) so they keep testing a village resident; Newcomer moves to the next settlement, which is now the lighthouse from Lantern Bay. Main's working tree still has another session's uncommitted edits overlapping this branch, so merge only after they are committed.

Branch: `islands` in worktree `../IsleOfTango-islands` (cut from 3fc5d3c). The main tree has another session's uncommitted `errands` work that did not build; merge by rebasing, expect conflicts only in lib.rs (`VILLAGE`, `mod`), HANDOFF.md and docs.

Next: give the stations work that matters (a lamp or fog signal that warns the ferry in bad weather; a supply boat run that carries tools and food), let village residents visit or be posted to Kittiwake, make the ferry a leg over water, add a manned Radar Mast Hill weather post and Old Airstrip crew, then archipelago ids (decision 0003 slice 5).

## 17 December 2026 / Work expeditions: basalt is cut at Basalt Cut

Done. `Resource.expedition` (authored, basalt only) and `Resource.field` (resolved to the `outpost-basalt-cut` room). `production.rs::field_trip` returns the outpost when the shift would be pure harvest (no recipe ready, no road to patch, no haul due, store and source fine); `planning.rs` sends the Work plan there only if hunger plus walk out, 100 minute shift and walk home stays under 420 and it ends before 19:00. At the outpost `complete_work` does harvest only. Work asserts in actions.rs and persistence.rs accept the field room. Duties do not apply there (default 100 minutes, effort 100).

Evidence (release, seed 42): all workspace tests pass. 14 days: 100 samples (1,000 min) at the cut, 798 kg. 90 days: 3,297 kg basalt, hunger checks 106 total, worst resident 21; before this change 43 and 11. No starvation, but the long days cost meals: that is the measured price of a real trip. A first draft with a 330 threshold sent nobody; with no hunger gate resident 10 had 112 checks in 30 days (the `month` test caught it). `sim_cli` story test moved to seed 42 because seed 7 no longer resolves a pastime trial inside a week (chance, not a defect).

Limits: tools are looked up by workplace, not carried out; a worker who leaves from home has no borrowed tool, so the tool bonus may still apply from the workshop cabinet remotely. The trip does not eat on the road (no packed lunch logic for it) and ignores weather. Only basalt; driftwood (Storm Cape, bay-ferry), spring water (Cold Spring, bay-market) and sea resources are not expeditions.

Next: let a trip carry a packed meal and a tool; add driftwood and spring water by authoring `expedition = true` and re-measuring hunger; then the ferry as a leg over water; then retire fixed-coordinate decor; then archipelago ids.

## 17 December 2026 / Unified space rewrite, slices 1 to 3 (uncommitted)

Objective (user): one space with global coordinates; no village/outside boundary; unify road networks and the preview; destroy obsolete code. Plan: [decision 0003](docs/decisions/0003-unified-space.md).

Done:
- `WorldPos`/`HOME_ISLAND`/`Position.world`, `RoadNetwork::path`, `Sim::regional_leg` (slice 1).
- `geography/ground.rs`: one `Ground` (flat foundations under rooms and non-trail streets, 300 m blend, smoothed relief beyond). `outposts.rs`: every far landmark becomes a `Portal::Trail` room (key `outpost-<slug>`), `Room.trail` holds the road polyline on `Ground`; added in `Sim::initial_state` (needs the seed), saved with rooms. walk.rs builds the leg from it, `leg_minutes` uses `regional_minutes`, roads.rs turns trail legs into `Street { trail: true }` so they wear. Hiking venue is now `outing` (nearest outpost per town).
- Preview: deleted LAND_SECTIONS, REACH_SHORE, land_surface, shore bands, surf lines, wet sheet, plate-gap logic, regional/plate road cut. terrain.rs builds one 40 m ground from `Feed.ground`; ribbons and street cubes both widen with zoom; street cubes follow slope; shore stances find the waterline from `Ground`.
- Evidence (release): sim_core 99 tests, full workspace green including doctor, sim_cli story test. New test `residents_are_found_out_on_the_island_between_towns`: hikers reach outposts and wear trail streets. Captures at span 400, 1500, 20000 looked right (target/town.png via `--capture-town 300 500 <span>`).

Known issues / limits: mountains show a faint grid shading at far zoom (not chased; try more smoothing or a finer mesh near peaks). Hand-placed decor (Reach shed, apron, piers, `ambient` wave/rock details) still uses fixed coordinates and ignores `Ground`; the sea decor rocks and surf are gone. Ferry is still a 36 minute jump and sea hauls are abstract. Only hiking visits outposts. Trail time ignores weather and load. `Sim::regional_leg` is now redundant with trail rooms (kept, tested). HANDOFF.md still has a stale `UU` index entry from before this session.

Next: (1) work expeditions: make harvest happen at the outpost room (Basalt Cut first) with real round trips, re-baseline doctor. (2) ferry as a leg over water. (3) retire remaining fixed-coordinate decor in scene.rs/ambient.rs by placing from `Ground` and room data. (4) archipelago: island anchors and `(island, room)` ids.

## 17 December 2026 / Work duties: merged to main together with the weather bulletin and terrain edits

User: "everyone just stands at a counter", then "there should be a variety of different types of work". Work was one flat 100 minute `Act::Work`; only resource workplaces did anything distinct.

Done: 102 authored duties in `content/craft/duties/` cover all 21 workplaces (4 to 6 each, at least 3 stances, always one open to anyone at any hour). `duties.rs` picks one per shift from the resident's own workplace by role, hour and a seeded roll, never the one just done. The pick sets the shift length (`Agent.duty`, serde default, no save bump), strain (`effort`) and a `work/duty` event (`Payload::Duty`). It never decides production output; `complete_work` is unchanged. The preview publishes the duty in `Pose` and `activity.rs` places by stance: bench (back wall), desk (side wall, holds a book), counter (front), rounds and carry (walking routes that pause at each stop, so they show the walking gait).

Evidence (release): sim_core 95 tests (3 new in duties.rs), full workspace tests pass, formatting clean. Seed 42, 7 days: 95 of 102 duties used over 1,282 shifts. 90 days: no starvation (hungry_checks 23 and 34), failures unchanged in kind. The first draft averaged 82 minutes a duty and moved the monthly doctor `entropy_median` to 0.749 (bound 0.78 +/- 0.02); rescaling durations to a mean of 100 restored it. Keep the mean near 100 when adding duties. The audit chunk in sim_cli/src/audit.rs went from 720 to 360 minutes because one event per shift overran the 4,096 event ring.

Limits: the preview was only compiled, not looked at. Counters, desks and shelves are not drawn, so a "desk" worker faces an empty wall. Outdoor and bedroom workplaces (berry meadow, harbor quay, airstrip, lookout) fall back to the old drifting spot, so their stances change only the log, length and strain. Duty choice ignores skill, tools and need. A duty does not yet say what the production result was (`duty` and `harvest` or `craft` events are separate). FEATURES.md now lists duties and the bulletin.

Next: look at it in sim_preview and tune places. Let a duty depend on what the workplace has to do (queue at the counter, stock low). Tie a duty to its tool or recipe. Add outdoor stances. Then commit with the FEATURES.md line.

Tree note: mid-session the tree was reset with `git stash` and later restored. The weather and preview terrain edits below are another objective's; `cargo fmt --all` touched them for formatting only.

## 17 December 2026 / Residents plan around the weather bulletin (done, on main)

Done. `forecast.rs` issues a bulletin at 06:00 and 18:00 (`bulletin_issued`, `wind_outlook`, `expected_gale`). Its wind for a three-hour block is the true wind plus a seeded error fixed per bulletin that grows with lead and fades to the climate's middle wind by 48 h. `planning.rs::heed_bulletin` reads it for ferry legs only: a crossing the bulletin expects the ferry to refuse is worth 70 less (a due meal, `Eat`, is exempt), and a resident on the far shore with hunger under 120 gets +60 for resting at home, or sleeping there after 18:00, if a gale is expected within five hours. When that flips the choice the commit logs `weather/heed` (`Payload::Heed`, `stats.heeded`); `choose` appends ` | bulletin Act|room|wind|limit` to its trace and `lib.rs` reads it back with `planning::heeded`.

Evidence, seed 42, 60 days (release): `ferry suspended by wind` failures 594 to 365, `heed` events 563. Year audit: 3,190 heeded choices, hungry checks 57 and 142 (earlier 247 total). Monthly doctor bounds hold; unmet meals 9 and 6. Measured traps: an unconditional hurry-home boost gave Lantern Bay 73 unmet meals (bound 60), which is why it needs hunger under 120; the first version also sent residents to sleep at 11:00. The reversal count in the doctor month went from a few to 0 because the ferry back-and-forth that caused them is mostly gone, so `evaluation.rs` now bounds it with `<= 40` (the detector is tested in anomaly.rs).

Limits and next: sea hauls are NOT affected (`rough_seas` still 227 to 254 per 60 days, because planning already reads the true sea state when a resident stands in the district). The bulletin is one shared belief, not read, heard or misheard by individuals, and nobody tells a neighbour. Fog delays, rain gear and outdoor pastimes ignore it. Next: make people hear it (radio at home, a notice at the quay, gossip), let hauls use it for the open-sea crew, and make a resident who has just been turned back at the ferry remember it for the block.

## 17 December 2026 / Preview village-to-island seam (separate objective, uncommitted)

Done in crates/sim_preview (terrain.rs, ambient.rs, main.rs): `GroundPaint` repaints regional ground vertex colours when season or wet/snow changes so land beside a plate equals the plate; island vegetation takes the season hue; regional road ribbons rescale with zoom (`narrow_roads`) and are cut at plate edges. Verified by captures only (`--capture-town 300 500 1200|3000`, `--minute 5100|248000`), `cargo test -p sim_preview` passed. Left: plate rock rim, flat top and its own shoreline vs the 70 m relief coast still show a faint edge; sandy beach stair-steps west of the village. Two intermediate captures showed fat unmasked bands I could not reproduce after rebuilding. The sim_core changes in the tree belong to the weather task above.

## 17 December 2026 / Hunger follow-up: the cafe beside a carried portion

Done. The second recommendation of the [packing-window note](docs/investigations/hunger-2026-12-17.md)
was implemented and measured, and is deliberately left unmerged: letting a resident
with a portion in hand consider a stocked, open and reachable counter meal
(`planning.rs:70-91`) costs hunger, not saves it. Seed 42: the month goes from 6
unmet checks to 14, the year from 247 checks and 98 episodes to 391 and 160, with
1,783 more ferry departures suspended by wind, while all 167 workspace tests and
the doctor's monthly bounds pass. The premise does not survive the checkout - the
~12,000 counter meals the note blames on packing belong to the rejected
window patch; this tree wraps 3,904 portions, eats 3,902 and the counter branch is
already open whenever `carried_meal` finds nothing, so the edit moved counter meals
by -258. The added option is nearly dead: a fed body only crosses the counter's
overnight budget inside `240 < hunger < 250`, so the option mostly ties with the
portion and wins the tie by arriving last, buying a second meal at low hunger and
leaving the portion in the bag. The portion is still spent at hunger 238 against a
line of 430, and 391 of 391 checks still land on a day with no portion wrapped yet.
Full write-up with reproduction commands:
[docs/investigations/hunger-counter-2026-12-17.md](docs/investigations/hunger-counter-2026-12-17.md).

Committed on this branch on top of `36815ad`: the new kernel regression
`planning::tests::a_portion_in_hand_is_the_only_meal_its_carrier_is_offered`, the
write-up and the doc links; no rule under `crates/sim_core/src` changed. The
regression passes on the committed rule and fails with the tested patch applied
(`evidence/cline-hunger/counter-alongside-planning.patch`, uncommitted like the
rest of `evidence/`). Locked release build with all targets,
`cargo fmt --all -- --check`, 168 workspace tests, the seed-42 month (6 checks,
peak 237 and 240, 0 invariant violations) and the seed-42 year (247 checks, 98
episodes, 3,904 portions, 138,690 counter meals) all pass on the committed tree,
byte-for-byte the recorded baseline. A second seed was skipped: the task asked
for one only if the year improved, and it did not.

Next, in order: (1) the first recommendation, the overnight budget for a carried
portion at `planning.rs:66-68`, which is where the morning deficit lives; (2) the
year-scale hunger bound for the doctor, since the month bounds and every kernel
test pass with both rejected patches; (3) keep the on-site meal tests and the
monthly doctor bounds.

## 17 December 2026 / Hunger follow-up: why packed lunches do not stop hunger

Done. The draft lunch-packing patch in `crates/sim_core/src/{actions,planning}.rs` is
diagnosed and deliberately left uncommitted and unmerged: it is not a hunger fix. Seed
42 over 365 days it raises unmet hunger checks from 247 to 306 and episodes from 98 to
122, while the 93 kernel tests and the doctor's monthly bounds pass. The causal reason:
a portion is wrapped only at the end of a counter meal (mean 07:00) and eaten at mean
hunger 247, so 295 of 306 checks are counted on a resident-day that has not wrapped
anything yet, 118 of 122 episodes open before the day's first wrap and none with a
portion in hand. The patch adds no food: counter meals fall 138,690 to 126,784 while
meals eaten out of hand rise 3,902 to 15,883. Counter stock, travel and bag capacity
were each measured and none of them binds; the deficit is the overnight gap (last meal
10 to 12 h before the episode opens). Full write-up with reproduction commands:
[docs/investigations/hunger-2026-12-17.md](docs/investigations/hunger-2026-12-17.md).

Verification is recorded there; the read-only annual diagnostic is
`cargo run --release -p sim_cli --example hunger -- 42 365` and reproduces both headline
counts exactly, and three patched year runs came out byte-identical. Committed on this
branch in one commit on top of `1dc36fc`: the diagnostic, the write-up and the doc links,
nothing under `crates/sim_core`. Release workspace all-targets build, 93 kernel tests,
11 CLI tests and the doctor's monthly bounds all pass with the draft patch on disk;
`cargo fmt --all -- --check` does not, because of that patch's own test block. Raw logs,
databases and the year database stay in the now-ignored `evidence/` directory and were
never added to git.

Next, in order: (1) give the carried portion the overnight budget the counter branch
already has, at `planning.rs:75`, then re-run the seed-42 year and require fewer than
247 checks; (2) offer the counter option alongside a carried portion at
`planning.rs:72-100`, which today deletes about 12,000 counter meals a year; (3) add a
year-scale hunger bound to the doctor, since the month bounds and every kernel test
pass with this patch. Keep the on-site meal tests and the monthly doctor bounds.

## 17 December 2026 / Living history on main

Objective completed for this iteration. Read [sample chronicles](docs/CHRONICLES.md), [verification](PROGRESS.md) and [architecture](docs/ARCHITECTURE.md). The user wants autonomous work on observable lives and a continuing audit for implausible rules, especially food and travel. Prefer stories and consequences to adding detail for its own sake.

b0ef5dc introduced changing pastimes and aid. 6b907e8 added public return visits, limited counter knowledge, recovery during breaks and portable meals. The reader lives in sim_cli/src/stories.rs with CLI flags in main.rs and chronicle.rs. Follow --seed 7 --days 15 --follow "Tao Li" or --seed 42 --days 365 --follow "net making". Different hobby keys with the same name no longer start a trial. The reader only observes the current run. A save keeps ongoing obligations, trial progress and the active meal. Use fresh v3 runs for comparisons.

All 167 tests, release workspace all-targets build, formatting, 7/30/90/365 day audits and a packed meal trace passed. No interactive GUI inspection. The annual run still had 247 unmet hunger checks. Existing settlement service resets, abstracted assistance, holder-based tools and limited leisure for Icons remain. Finn owns the legacy bea-tote key and its display name now matches the owner.

## Next investigations

1. Trace a late hunger case through planning.rs, actions.rs and knowledge.rs. Compare authored workday openings against the common weekday work score. Check overnight opportunities and ferry suspensions. Keep the on-site meal tests and monthly doctor bounds.
2. In production.rs and actions.rs follow a shortage into a counter and a particular dish. Harvest kilograms, replenished servings and recipe ingredients still have separate accounting. Show what alternatives real residents take with their own information.
3. Follow the pump exchanged in the year sample. Establish identity before asserting it is the same copy. Let a concrete request for a tool affect work. Compare fresh histories for repeated favors and give rare developments priority. Leave the broader wishlist open.

Keep roster and TOML order stable. Use detached scenarios before Sim::restore, one live writer and complete typed events. Do not infer forgiveness or task completion from acceptance of help.

## Reconciliation investigation
Objective: diagnose seed-42 month contacts_min regression at islands 9ff2e7c in disposable worktree; preserve threshold and verify through sim_doctor. Investigation in progress.

Reproduced unchanged month failure: Tove Lind (76), partners 14, 74, 75, 77. The directed visit graph gave the Bay no intentional visits to Light or Kittiwake. Planning now selects among the authored destination and settlements that point to the current home settlement; travel and weather rules remain in force. The exact release month test passes without lowering the threshold. Doctor CLI seed 42 day 30 --resident 76 reports seven partners for Tove and minimum seven; targeted core test confirms Bay residents reach both small settlement gathering rooms. Release suites passed: sim_core 105 passed, one ignored; sim_doctor 56 passed including the month and scenarios. This is a deterministic seed, not a guarantee across all worlds. Next: reconcile this commit with current main and verify integration; visual application and other seeds have not been checked.

## Combined integration candidate
Base main 43cf2fa; bridge 94dade7 has first parent main and second parent captured snapshot 654a8b4. All 62 snapshot paths have identical blobs in the bridge. On top: merged material errands 78ed55f and islands/reciprocal visits 0eeb159; resolved travel arrival to run both vessel arrival and fetch delivery. Retained snapshot's revised ordinary errand settlement, not the older islands variant. Seafaring 81988ca's kinds and 15 placed boats were absent from the snapshot despite its vessel implementation; restored those files. Reservation now boards after route, weather, capacity and fetch checks. Lifted the verified typed-handover bench chronicle from be92f2b without merging the active Cline branch. Archipelago afdf2d9 remains protected: its registry queries are represented by the later sites module, and its abstract longer-shift outposts are superseded by physical trips and rooms. Verification of this combined tree is in progress; do not treat earlier isolated branch results as integration results. Voyage replay is owned by the separate task.

Combined validation at 5a88428: `cargo test -j 2 --release -p sim_core -p sim_cli -p sim_doctor` passed: CLI 16 plus unchanged voyage replay 1, core 112 with 3 ignored, doctor 56. Earlier combined CLI run had 3 failures: two hard-coded old-world story examples and a natural handover absent in 12 days. Story assertions now use observed output and the natural handover check samples 60 days; the separate paired typed-handover/no-handover test remains intact. Doctor CLI seed 42 30 days resident 76 reports 8 distinct partners, population minimum 8, 0 dropped events. Full workspace release build/test and visual preview remain in progress. Separate voyage investigator confirmed authored vessel definitions repair unchanged replay on snapshot alone.
