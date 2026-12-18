# The island in five runs

The entries below are unedited selections from the release CLI. Each heading dates the latest event. Day zero is the first day. Open plans and debts describe the state at the end of that run. Reproduce a section with `cargo run --release -p sim_cli -- --seed 7 --days 7 --stories --limit 500`, changing the seed and duration shown. Use `--trace` with the number after a hash to inspect its history.

## A week in the villages | Seed 7, seven days

**Day 1 | After a disagreement**  On day 0 at Co-op shop, Kettle Reach, Sol Pike and Dina Yoo disagreed. Each lost some trust in the other. Under strain at Co-op shop, Kettle Reach, Sol Pike asked Dina Yoo for help. Dina Yoo agreed. Sol Pike still owes a favor.  (#2332, #9991)

**Day 1 | Word of mouth**  At Buoy, Kettle Reach, Len Wu told Sana Wu the cafe was closed. Later, Sana Wu chose Co-op shop for a meal, taking that report into account.  (#6925, #11366)

**Day 3 | Still owed**  Under strain at Office, Kettle Reach, Ira Pike asked Kim Yoo for help. Kim Yoo agreed. Ira Pike still owes a favor.  (#21336)

**Day 3 | Favors**  On day 2 at Hall yard, Kettle Reach, Tanny offered Tao Li a hand. Tao Li had to hone tools. On day 3, Tao Li went back and found Tanny available. Tao Li returned the favor there. This time the job was to review coastal coverage.  (#12986, #23322, #23323)

**Day 4 | After hours**  On day 2, Sol Pike suggested rowing to Neve Rice at Hall yard, Kettle Reach. Neve Rice tried it at North point, Kettle Reach on day 2. After three days of practice, Neve Rice chose rowing over cycling.  (#15761, #16671, #22813, #28834)

**Day 5 | A favor that sent them walking**  On day 2 at Hall yard, Kettle Reach, Hal Rice offered Kim Yoo a hand. On day 5 at Co-op shop, Kettle Reach, Kim Yoo chose to walk to Hall yard, Kettle Reach in search of Hal Rice: the room the help was done in, and not the room they chose in.  (#17953, #36412)

**Day 6 | Packed lunch**  At 13:16, Eva Holt packed beet green frittata at Cafe, Kettle Reach. At 17:17, Eva Holt ate it at Pavilion, Lantern Bay.  (#39349, #40604)

**Day 6 | Open plans**  On day 5, Kit Snow suggested fiddling to Tao Li at Pavilion, Lantern Bay. The first practice was there that same day. The choice between chess and fiddling is still open (2 of 3 days).  (#34327, #35267, #41129)

**Day 6 | Unfinished business**  On day 0, Cam Day helped Min Wu. Min Wu went back to Hall yard, Kettle Reach to repay Cam Day. Cam Day was unavailable.  (#865, #41504)

### What became of the fiddle?

The same seed, extended to 15 days with `--follow "Tao Li"`, picks up the open thread from day 6.

**Day 8 | After hours**  On day 5, Kit Snow suggested fiddling to Tao Li at Pavilion, Lantern Bay. The first practice was there that same day. After three days of practice, Tao Li chose fiddling over chess.  (#34327, #35267, #41129, #53291)

## Who took whose advice? | Seed 42, 30 days

**Day 2 | Favors**  On day 1 at Hall yard, Kettle Reach, Spindle offered Mica a hand. Mica had to balance relay loads. On day 2, Mica went back and found Spindle available. Mica returned the favor there. This time the job was to check moorings. Spindle came away more trusting, Mica less so.  (#6019, #16484, #16485)

**Day 4 | After hours**  On day 2, Eva Holt suggested carving to Sky Jain at Cafe, Kettle Reach. The first practice was there that same day. After three days of practice, Sky Jain chose carving over calligraphy.  (#17212, #17677, #23974, #28736)

**Day 10 | After hours**  On day 0, Bea Orr suggested chess to Leo Orr at Mist, Lantern Bay. Ten days passed without three practice days. Leo Orr returned to knitting.  (#3754, #64041)

**Day 16 | After hours**  On day 6, Mica suggested writing poetry to May Rook at Hall yard, Kettle Reach. May Rook tried it at Hall yard, Kettle Reach on day 8. Ten days passed without three practice days. May Rook returned to sketching.  (#36279, #52534, #96158)

**Day 27 | After hours**  On day 23, Milo Oka suggested rowing to Bea Orr at Pavilion, Lantern Bay. Bea Orr tried it at Lantern strand, Lantern Bay on day 25. After three days of practice, Bea Orr chose rowing over chess.  (#139817, #149090, #154866, #160833)

## A second meeting | Seed 91, 90 days

**Day 12 | After a disagreement**  On day 6 at Pavilion, Lantern Bay, Pete Kwon and Ali Kwon disagreed. Each lost some trust in the other. On day 8 at Pavilion, Lantern Bay, Pete Kwon offered Ali Kwon a hand. Ali Kwon had to review cases. On day 9, Ali Kwon went back looking for Pete Kwon, without success. At Pavilion, Lantern Bay, Ali Kwon returned the favor on day 12. This time the job was to clean tools.  (#38714, #49485, #59302, #74169)

**Day 27 | Packed lunch**  At 20:40 on day 26, Finn Holt packed berry compote on toast at Market, Lantern Bay. At 07:31, Finn Holt ate it at Tern, Kettle Reach.  (#160352, #162550)

**Day 89 | After a disagreement**  On day 19 at Hall yard, Kettle Reach, Jetty and Sol Pike disagreed. Each lost some trust in the other. On day 76 at Hall yard, Kettle Reach, Jetty offered Sol Pike a hand. Sol Pike had to mark essays. On day 84, Sol Pike went back looking for Jetty, without success. At Hall yard, Kettle Reach, Sol Pike returned the favor on day 89. This time the job was to inspect landing approaches.  (#114683, #451295, #500379, #526257)

**Day 89 | Open plans**  On day 84, Lin Oka suggested painting to Oren Vale at Market, Lantern Bay. Oren Vale tried it at Cafe, Kettle Reach on day 84. The choice between hiking and painting is still open (2 of 3 days).  (#497689, #500720, #528152)

## Tools and teachers | Seed 42, 365 days

**Day 87 | Apprentices**  Bo Vale learned toolsmithing from Tao Li at Workshop, Kettle Reach.  (#510784)

**Day 94 | Apprentices**  On day 91, Ash Dunn learned toolsmithing from Kit Snow at Workshop, Kettle Reach. By day 94, Ash Dunn had passed it on to Gus Roy at Workshop, Kettle Reach.  (#535621, #550548)

**Day 191 | Changing hands**  At Market, Lantern Bay, Lin Oka passed the Aranda spring-lift pump to Jen Hsu.  (#1110214)

**Day 296 | Changing hands**  At Market, Lantern Bay, Jen Hsu passed the Aranda spring-lift pump to Lin Oka.  (#1715871)

**Day 323 | Apprentices**  On day 322, Ari Fox learned net making from Len Wu at Cooperative, Kettle Reach. By day 323, Ari Fox had passed it on to Finn Holt at Cooperative, Kettle Reach.  (#1866971, #1873349)

**Day 331 | Apprentices**  On day 323, Finn Holt learned net making from Ari Fox at Cooperative, Kettle Reach. By day 331, Finn Holt had passed it on to Eli Watt at Cooperative, Kettle Reach.  (#1873349, #1918579)

**Day 339 | Apprentices**  On day 323, Finn Holt learned net making from Ari Fox at Cooperative, Kettle Reach. By day 339, Finn Holt had passed it on to Noor Aras at Cooperative, Kettle Reach.  (#1873349, #1965619)

**Day 363 | Changing hands**  At Pavilion, Lantern Bay, Jen Hsu passed the water cart to Lin Oka.  (#2105122)

## Why the smith walked | Seed 42, three days

Read from `cargo run -p sim_cli -- --seed 42 --days 3 --stories --limit 500`. This one was read from a debug build of that command, which writes the same events as the release build.

**Day 2 | On errand**  Rin Cho carried 8 kg of reclaimed steel from Market to Forge, which could not work the anvil-stand without it. At 16:20 on day 2, at Forge, Sue Ware worked the bellows with 2 kg of it, and the bellows went to the Forge tool cabinet.  (#8406, #16424)

## Reading the evidence

Watch the direction of the pump handovers. The same two people exchanged the same kind of equipment 105 days apart. The inventory cannot prove it was the identical pump. The teaching chain is firmer. The lesson numbered 1873349 appears twice because Finn learned from Ari before passing the skill to two other residents.

The strongest short thread is the missed visit after the Kwons disagreed. The record shows a return and a repayment. It cannot establish that either person forgave the other. Many other weeks repeat the same favor pattern. The world still has far more routes to a small debt than to a lasting change at work.

The walk for the forge's steel is the shortest complete thread here: a material named, a load lifted, a load put in a store and a bench that spent it. The record shows the Forge took that steel out of its own store after the load arrived. It cannot show that the bellows would not have been worked anyway.

The favor that sent Kim Yoo walking is the clearest short thread of a choice: `--trace 36412` on the same seed and span, run from the debug profile at this tree, ends at #17953, the accepted offer of help three days and one village street earlier, and the choice's own line lists the option it took - `Personal, to: 8, peer: Some(23), score: 105` - one point over the plain evening out at the same room. The chronicle tells the choice and the later visit as two stories from one chain: it can say the choice named that help, and that Kim Yoo arrived to find nobody in. It cannot say the walk was taken for the favor alone.
