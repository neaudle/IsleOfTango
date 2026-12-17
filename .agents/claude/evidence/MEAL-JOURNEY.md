# Meal journey: Eva Holt (#0), seed 42 (all frames: `--capture-resident 0 --close --plain`, native PNG)

Kernel trace from `sim_preview 42 --minute 5100 --trace-resident 0 --until 5900` (text, real events):
- #19967 m~5500 leisure "carving at the Tern" (Personal at home, stool at table)
- #19970 m5533 `choose Eat -> 13` (home Tern); parents #19968. Plan scores printed in the event: Eat@home 409 vs Eat@cafe 383.
- #20099 `complete Eat`; bag meals 1 -> 0 at m5558 (#20105 `choose Personal -> 13`, parent #20099).
Earlier the same bag item (1 x groundfish chowder) was packed at the Co-op shop (m5264 Eat, m5250 `choose Eat -> 2`).

Frames:
- meal-seed42-eva-m5530.png  20:10  Personal, pail on hip (bag meals 1), inspector "Packed for home 1 x groundfish chowder"
- meal-seed42-eva-m5545.png  20:25  Eat at the home table (kernel act Eat, bag still 1)
- meal-seed42-eva-m5565.png  20:45  Personal again, pail gone, bag empty, recent events show #20099 complete Eat

Limits: the kernel does not log which item an Eat consumed; the link meals 1 -> 0 is inferred from the
bag count across the Eat act. `--plain` drops survey lighting/rain/labels so the pail and cup read alone.

# Walking together (seed 42, residents 57 Milo Oka and 65, minute 364-366, East Ridge -> Bakery)
Kernel evidence: `sim_preview 42 --minute 0 --scan-social --until 8000` finds 450 minutes with 2+ residents on the
same leg, destination and departure minute ("m364 WALK together [57, 65] from 51 to 41 left m364"). Talk groups of 3+
in one room are several pairs (kernel talk is pairwise: `accepted` event, actor + peer), not true group talk.
Frame: `walk-seed42-r57-r65-m366-later.png` (`--capture-resident 57 --close --plain --sequence`, frame 120, ~06:06):
the two walk abreast 0.9 m apart; before the change their positions were identical so one hid the other.
