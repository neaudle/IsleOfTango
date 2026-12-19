# Sol Pike and Dina Yoo take the ferry

Seed 42 puts Sol (resident 9) and Dina (31) on the same departure from Lantern Bay at minute 8551. They arrive at Kettle Reach at 8587. The vessel disappears and both residents continue on foot.

| Minute | Scene |
| --- | --- |
| 8551.89 | [Boarding at Lantern Bay](8551.jpg) |
| 8552 | [Both on deck at the pier](8552.jpg) |
| 8569 | [Halfway across the southern passage](8569.jpg) |
| 8586.115 | [Leaving the boat at Kettle Reach](8586.jpg) |
| 8587.28 | [On foot in the harbour yard](8587.jpg) |

These CPU renders were captured in the first implementation pass. A temporary local rasterizer read the Bevy mesh vertices, materials and world transforms after scene setup, figure animation and ferry updates. It used simple lighting and a water plane in place of the GPU sea shader. The views omit the UI, terrain and surrounding scenery outside the local mesh sample. Fractions show the preview's interpolation within a simulation minute. The seeded replay test verifies these crossing times on the current base. The desktop capture could not start because Bevy found no GPU adapter.

## Watch in the preview

Run `cargo run -p sim_preview -- 42 --minute 8552`. Open **Chart** and follow the 22:31 ferry to Kettle Reach. Click a passenger in the inspector to stay with them on land. Clicking the hull also opens the inspector.

To capture with the desktop renderer and inspector, run the following commands separately. Save each copy of `target/ferry.png` before the next run. The last command writes `target/resident.png`. Survey lighting makes the night crossing visible.

```sh
cargo run -p sim_preview -- 42 --minute 8552 --capture-ferry 9 --plain
cargo run -p sim_preview -- 42 --minute 8569 --capture-ferry 9 --plain
cargo run -p sim_preview -- 42 --minute 8587 --capture-resident 9 --plain
```
