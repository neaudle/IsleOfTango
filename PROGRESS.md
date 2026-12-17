# 17 December 2026 / Initial playable simulation and live preview

The repository started empty. The four Rust crates cover the headless kernel, command line and storage, a lightweight egui map and an orthographic Bevy preview. See README.md for exact commands. The current scenario supersedes the 15-person target in the original brief. It runs 16 humans, 54 engineered people and four Icons in two villages. An island of about 4,300 is background context.

## Verification

Release workspace build and all 15 tests passed. Coverage includes seeded replay, resumed JSON snapshots across worker counts, latest-frame contention and pause, presentation equivalence, two-floor egui drawing, access, route, resource conflict, temporal and numerical guards, privacy, seasonal behavior and month-long population tests. The native Bevy client launched on Windows and produced the [screenshots](docs/screenshots). Inspected the harbor, follow camera, chart, cafe, second village and Tanny. Adjusted the lighting, pier depth, dining seats, labels and follow height after inspection. The earlier eframe application was tested headlessly. Manual input combinations have not all been exercised.

Seed 42 completed 95,049 actions including travel legs in 30 days. The run produced 4,099 accepted exchanges, 738 declines, 7,544 changes to directed trust, 626 reports, 203 report-driven meal reroutes and 586 one-way crossings. Of 507 failures, 376 were closed counters, 130 unavailable conversation partners and one unavailable seat or meal. There were 250 checks with hunger above 430 at activity boundaries, potentially multiple per episode. No invariant fired. The 70 biological residents each completed 115 to 127 meals, 29 to 31 sleeps and 52 to 88 work blocks. Trust had both signs with 1,255 positive and 912 negative ties. Icons serviced their frames instead of consuming meals.

SQLite verified the causal chain. At minute 1667 June Orr observed the Lantern Bay bakery closure (#4586). At 1771 June told Bea Orr (#4836, confidence 85). At 1787 Bea acted on that report and chose the market (#4871, destination 42). The choice references the report and its prior activity. No named resident rule causes this.

Early runs exhausted both edible stocks. The current cooperative reserves a quarter of edible capacity and skips extraction without surplus. Daily provision still insulates residents from most shortages. After 365 days the 18,000 kg basalt deposit had only 342 kg left. Extraction does not yet trigger replacement procurement.

## VS Code launch

F5 launched the release preview with random seed 787448440 visible in the window title. Numeric seed arguments still select a fixed run. The release workspace build and all 15 tests passed.

## Keyed settlements and v1 migration, 17 December 2026

Locked release workspace build and 18 tests passed. The third-town test interleaves room ownership, shuffles counters and exercises dining, beliefs and restore. Seed 42 v1 snapshots saved before development at minutes 12,345 (three travelers and one diner) and 43,200 both yielded the identical v2 month as a fresh run. SHA-256 was 46A1726A365A96DC018D476B95747E78364F91A1BFF0CCF1F5FBF81A07A01964. Month totals above unchanged. No new visual check.

## Stable dining seats, 17 December 2026

Release workspace build and all 19 tests passed, including another diner leaving and a restore during a meal. Fresh seed 42 and v1 minute 12,345 continuation produced identical month saves (SHA-256 A979240F8A2C326C0C21412F9486895F83E7135D1F4A8CB6C4E4AA9021A843F9). Removing the new tables and seat fields matched the entire previous v2 snapshot. One-day benchmark completed for 15 to 1,000 residents with one and four workers. Bevy seed 42 capture showed six seated diners at the cafe and the inspector showed six distinct seat numbers.

## Door, stair and dining paths, 17 December 2026

Release build and 22 tests passed. Covered reversible traversal, aligned door openings, stair landings, seat facing, blocked aisles and invalid geometry. Fresh and resumed seed 42 month saves matched byte for byte. Fresh and v1 continuation matched the previous month after excluding only door_x. Legacy doors remain centered, four new meal rooms have offset openings. The year reached 525,600 minutes, 1,165,166 completions and 7,720 crossings. One-day benchmark completed through 1,000 residents. Bevy --capture produced six frames. Cafe frame 235 showed the aisle, a traveler and six seated diners.

## Entry rules, 17 December 2026

Locked release build and 25 tests passed. New tests cover workplace and household admission, blocked routes, conflicting authoring and invalid reservations. Seed 42 month matched the preceding checkpoint after excluding two staff-only entry fields. The prior v2 save from minute 12,345 still reproduced its original month byte for byte. One-day benchmark ran through 1,000 residents. Bevy cafe capture showed public access and the selected resident's admission. Non-public cases verified by tests.

## Current limits

- Room-scale movement and bounded planning. Dining seats persist for a meal. Other props are decorative. No collision, hearing or line-of-sight solver. Travel across the unloaded island is abstract. The schematic chart is not a survey.
- One belief topic, coarse appraisal and activity-level needs. Jobs, aid, longer ambitions and preferences have uneven depth. No romance, health progression, strategic powers, detailed logistics or inference service.
- The live preview has a recent log only. Use the CLI for save, load and full SQLite archives. Load trusted files only. The preview has no free perspective camera or detailed skeletal animation. Main-port residents are not simulated. Tanny has a custom primitive model. Other people and Icons use placeholders.
- Numeric timings are local single samples. See docs/PERFORMANCE.md. No blanket cross-platform replay claim.
