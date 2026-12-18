# Social life: quarrels, news, friendships

Owner: [`affairs.rs`](../crates/sim_core/src/affairs.rs) (rules) with hooks in `social.rs` (`talk`, `contact`) and `errands.rs` (gifts). Observer: [`social.rs`](../crates/sim_cli/src/social.rs), run with `--social` (optionally `--follow "Name"`, `--limit N`). The kernel records every step as a typed event with parent ids; the observer only reads them.

## Rules

- **Temperament** is the four authored traits, never species: `social` (how readily news is passed on), `community` (how quickly a falling-out is let go and how easily words turn sharp), `duty` (who takes the fault on themself), `trust` (how readily news is believed).
- **Falling out** (`social/quarrel`, `Payload::Quarrel`): a `disagree` or `complain` exchange can turn sharp (clashing likes/dislikes, a sour bond and low community raise it; a friendship lowers it), and a favor left unreturned for a week sours the creditor (`Over::Unpaid`). Each side keeps its own version of who was in the wrong (`Rift`). Trust falls 5 each; a friendship does not survive until it is mended.
- **A rift is a memory that steers choices.** A resident does not pick someone they have fallen out with in `contact()`, no help or talk passes between them, and an approach is declined as "keep away". Once a side has cooled (2 to 7 days by community, two more for the one who feels wronged) they seek the other out first, and may apologize ("make amends"). The other accepts or turns them away (which restarts the waiting).
- **Making it up** (`social/amends`): trust +8 each, the quarrel closes everywhere the news of it had not already outrun. A friend of both who has heard of it and meets one of them may urge them (`social/urged`), which shortens the waiting by two days.
- **Friendship** (`social/friends`): both sides trust at least 10 and have met 8 times, no open rift. Authored friendships that start that way are marked from the start (event 0). Friends are sought out in `contact()` and offer help a little more often.
- **News** (`Agent.tidings`, at most 10, dropped after 21 days): the two it happened to and a few (35% each, at most four) who were in the room know it first-hand. In an accepted conversation each side may pass on one fresh (six-day) piece the other has not heard and that concerns someone the listener knows; at most three tellings of first-hand news and one of second-hand news per holder. Confidence drops with every retelling and rises with the listener's trust in the teller; a distrusting listener may not believe it (`social/told`, `Payload::Tell { believed }`). A retold quarrel can have its blame turned round (25%). A believed telling shifts the listener's trust in the people in it (`moved` on the event), and a friend of the wronged party takes their side.

## Measured (seed 42, 30 days, 74 residents with schedules)

- 77 falling-outs, 38 made up, 27 new friendships (rising across the weeks: 5, 9, 13 per ten days), about 1,270 tellings, 57 retellings turned the blame round, 22 doubted.
- Passing on news by `social` quarter: about 5 tidings per resident in the least sociable quarter against 22 in the most. Falling-outs per resident by `community` quarter: 2.0 in the least community-minded against 1.9 in the most (this one is weak: opportunities decide more than temper); days to make up: 10.9 for stubborn pairs against 7.6 for community-minded pairs.
- A quarrel is held by a median of 15 residents at its peak (first-hand witnesses, and those who were told), never more than about 40% of the island.
- 35 quarrels were talked about and then made up; 3 had a peacemaker.
- Replay: 1 worker and 4 workers, and a day-12 save resumed with 4 workers, give byte-identical saves after 30 days. A pre-change save resumes.

## Evidence in tests

| Criterion | Test |
| --- | --- |
| 1 temperament makes a difference | `affairs::tests::temperament_shapes_who_tells_and_who_forgives` |
| 2 past dealings decide whom one seeks out | `affairs::tests::past_dealings_decide_who_is_sought_out` |
| 3 news spreads without everyone knowing | `affairs::tests::news_spreads_by_mouth_without_everyone_knowing` |
| 4 lasting conflict, reconciliation | `affairs::tests::a_quarrel_keeps_two_apart_until_it_is_made_up` |
| 5 friendships over weeks | `affairs::tests::friendships_form_across_the_month` |
| 6 connected developments in a month | `affairs::tests::a_month_has_connected_social_developments` |
| 7 narrative matches events and state | `sim_cli social::tests::the_ledger_says_only_what_the_kernel_recorded` |
| 8 save, resume, replay | `affairs::tests::social_state_survives_save_and_resume`, `sim_cli social::tests::a_saved_month_resumes_into_the_same_social_life`, the `full` tier replay check |

## Sample

`cargo run --release -p sim_cli -- --seed 42 --days 30 --social --limit 2`

```text
== Social ledger: 77 falling-outs, 38 made up, 27 friendships, 1274 tidings passed on ==
-- Falling-outs --
day 15 08:41: Ari Fox and Luz Dunn fell out at Hall yard, Kettle Reach after a disagreement (#116133).
    Ari Fox blamed Luz Dunn; Luz Dunn blamed Ari Fox.
    day 15 12:35: Lou Day told Sana Wu: first-hand, 66% sure; Sana Wu's opinion of Ari Fox fell by 1, Sana Wu's opinion of Luz Dunn fell by 1.
    day 15 14:51: Paz Moss told Uma Bell: first-hand, 65% sure; Uma Bell's opinion of Ari Fox fell by 1, Uma Bell's opinion of Luz Dunn fell by 1.
    day 15 15:01: Lou Day told Cam Day: first-hand, 73% sure; Cam Day's opinion of Ari Fox fell by 1, Cam Day's opinion of Luz Dunn fell by 1.
    day 15 18:00: Luz Dunn told Min Wu, saying Ari Fox was in the wrong: first-hand, 94% sure; Min Wu's opinion of Ari Fox fell by 3.
    day 15 19:05: Yuri Li told Ash Dunn: first-hand, 66% sure; Ash Dunn's opinion of Ari Fox fell by 1, Ash Dunn's opinion of Luz Dunn fell by 1.
    day 15 21:03: Min Wu told Ray Watt, saying Ari Fox was in the wrong: second-hand, 83% sure; Ray Watt's opinion of Ari Fox fell by 3.
    ... and 20 more tellings.
    day 26 07:47: Ari Fox and Luz Dunn made it up after 10 days. They now trust each other -1 and 0.
day 13 08:31: Jen Hsu and Lee Kwon fell out at Pavilion, Lantern Bay after a complaint turned sharp (#100604).
    Jen Hsu blamed Lee Kwon; Lee Kwon took the fault on themself.
    day 13 10:22: Zoe Hill told El Hsu: first-hand, 67% sure; El Hsu's opinion of Jen Hsu fell by 1, El Hsu's opinion of Lee Kwon fell by 1.
    day 13 20:12: Milo Oka told Sam Lim: first-hand, 69% sure; Sam Lim's opinion of Jen Hsu fell by 1, Sam Lim's opinion of Lee Kwon fell by 1.
```

## Limits

- Falling-outs come from conversation intents and unpaid favors only; nothing yet makes a shared quarrel over work, a tool or a place.
- News is about people (help, gifts, friendship, quarrels, amends). Weather and meal-closure news keep their own channels.
- Nobody goes out of their way to visit a friend yet; friends are only favored when they meet. Circles are an observer's reading of friend ties, not a kernel object, and do not yet change what a group does.
- A quarrel is rarely prevented by a peacemaker (about three a month); a mediator must have heard of it and meet one of the two while they are still holding out.
- Quarrel and gossip rates are tuned by eye against the doctor's monthly bounds, not calibrated to any real community.
