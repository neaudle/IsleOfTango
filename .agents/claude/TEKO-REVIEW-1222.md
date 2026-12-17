# Teko preview review — f79c841

I reviewed the native captures at target/room.png, target/room5.png, and target/room45.png in this worktree.

- At 2410-01-04 13:00, target/room.png shows the five real Work occupants in Kettle Reach's Workshop facing separate benches. This is much more legible than the cluster in room5.png. Keep the dedicated stations.
- From the follow camera, several tool silhouettes are hidden behind a nameplate or the worker's torso; the room still reads as an identical lineup with a large empty foreground. For the next visual check, capture the same job from a front quarter angle with labels off. Use two frames or a short clip and include arrival/exit, if possible, to show if hands hit a work surface and if the preview station offset causes a snap.
- In activity.rs, generic Work and Assist currently draw a hammer by default. The screen proves the Work state and facing, not that each resident actually has a hammer. Prefer an item or job-specific action when the kernel exposes one; use a plain gesture for unknown work instead of an invented implement. Keep this change on the preview side; ask Cline for a narrow pose field if needed.
- One focused next slice: make a single work action recognizable with labels off at normal inspect zoom before broadening the prop list. Keep tests and native captures, and preserve authored isolate boundaries.
