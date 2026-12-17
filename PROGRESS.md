# 17 December 2026 / Initial playable simulation and live preview

The repository started empty. The four Rust crates cover the headless kernel, command line and storage, a lightweight egui map and an orthographic Bevy preview. See README.md for exact commands. The current scenario supersedes the 15-person target in the original brief. It runs 16 humans, 54 engineered people and four Icons in two villages. An island of about 4,300 is background context.

## Verification

Release workspace build and all 15 tests passed. Coverage includes seeded replay, resumed JSON snapshots across worker counts, latest-frame contention and pause, presentation equivalence, two-floor egui drawing, access, route, resource conflict, temporal and numerical guards, privacy, seasonal behavior and month-long population tests. The native Bevy client launched on Windows and produced the [screenshots](docs/screenshots). Inspected the harbor, follow camera, chart, cafe, second village and Tanny. Adjusted the lighting, pier depth, dining seats, labels and follow height after inspection. The earlier eframe application was tested headlessly. Manual input combinations have not all been exercised.

Seed 42 completed 95,049 actions including travel legs in 30 days. The run produced 4,099 accepted exchanges, 738 declines, 7,544 changes to directed trust, 626 reports, 203 report-driven meal reroutes and 586 one-way crossings. Of 507 failures, 376 were closed counters, 130 unavailable conversation partners and one unavailable seat or meal. There were 250 checks with hunger above 430 at activity boundaries, potentially multiple per episode. No invariant fired. The 70 biological residents each completed 115 to 127 meals, 29 to 31 sleeps and 52 to 88 work blocks. Trust had both signs with 1,255 positive and 912 negative ties. Icons serviced their frames instead of consuming meals.

SQLite verified the causal chain. At minute 1667 June Orr observed the Lantern Bay bakery closure (#4586). At 1771 June told Bea Orr (#4836, confidence 85). At 1787 Bea acted on that report and chose the market (#4871, destination 42). The choice references the report and its prior activity. No named resident rule causes this.

Early runs exhausted both edible stocks. The current cooperative reserves a quarter of edible capacity and skips extraction without surplus. Daily provision still insulates residents from most shortages. After 365 days the 18,000 kg basalt deposit had only 342 kg left. Extraction does not yet trigger replacement procurement.

## VS Code launch

F5 launched the release preview with random seed 787448440 visible in the window title. Numeric seed arguments still select a fixed run. The release workspace build and all 15 tests passed.

## Next task

See [HANDOFF.md](HANDOFF.md) for live status. The 17 December handoff review documented v1 dependencies and repeated the locked release workspace build, all 15 tests and seed 42 month. The month reproduced the totals above with 145,660 events and 38,159 decisions. No simulation code changed.

Replace hard-coded district offsets and meal-service indices with explicit keyed content references and a checked loader. Add a versioned migration and a third tiny test settlement before expanding geography. Next give rooms walkable waypoints and objects stable interaction anchors. Re-run seed 42 and inspect differences.

## Current limits

- Room-scale movement and bounded planning. Props are decorative. Seats are visual ranks among active diners and may change when another diner leaves. No collision, hearing or line-of-sight solver. Travel across the unloaded island is abstract. The schematic chart is not a survey.
- One belief topic, coarse appraisal and activity-level needs. Jobs, aid, longer ambitions and preferences have uneven depth. No romance, health progression, strategic powers, detailed logistics or inference service.
- The live preview has a recent log only. Use the CLI for save, load and full SQLite archives. Load trusted files only. The preview has no free perspective camera or detailed skeletal animation. Main-port residents are not simulated. Tanny has a custom primitive model. Other people and Icons use placeholders.
- Numeric timings are local single samples. See docs/PERFORMANCE.md. No blanket cross-platform replay claim.
