# History

- 2026-12-17 slice 1 "hands at work": Pose.hobby from the kernel; `activity.rs` places workers at
  numbered benches facing them (stable by resident id), arms hang from shoulders and swing by act
  (hammer/rod/book/cup by room trade or pastime domain, walking swing, eating, talking, dancing);
  workrooms get six benches, stock shelves and crates. `--capture-room N` for verification.
  Not asserted by tests: visual only. Limits: room `domain` is unauthored in content so every
  work tool defaults to the hammer; benches are decor, not kernel objects.
- 2026-12-17 slice 2 "smoke": `smoke.rs` puts a chimney on every building and six puffs that rise only when someone is inside and it is under 16 C, or someone is eating or working there; they lean downwind using the kernel's published sea wind name and wind speed. `--capture-town X Z SPAN` shoots the settlement. Limit: puff cycle runs on wall-clock seconds, not sim minutes (decor timing); wind direction is the first landmark's.
- 2026-12-17 review fix (from Teko's note): unnamed work draws no implement, only a plain two-handed gesture at the bench; hammer only for craft/land trades. Front-quarter capture checked.
- 2026-12-17 slice 3 "lit windows": `lights.rs` glows ground-floor window panes after dusk (sun below 8 deg) or in fog while anyone not travelling or asleep is in the room. Smoke now lit so it dims at night. Merged slices 1-2 to main by fast-forward. Limit: upper floors have no glow; no light spill on ground.
- 2026-12-17 slice 4 "circles and pairs": talking pairs (mutual Talk partners in one room) stand a pace apart face to face; three or more residents on a pastime in one room form a ring facing the anchor (seen at the Hall yard 18:00, 12 occupants). Limit: ring radius caps at 4.5 m indoors, positions are order by resident id, not social ties.
- 2026-12-17 slice 5 "lived-in homes": bed rooms gain a rug, table with four stools and a plate, stove with pipe and pot, and a shelf of stuff; smoke hides when the camera is closer than 60 m span. Decor only.
- 2026-12-17 slice 6 "gulls and rain": `ambient.rs`: 14 gulls wheel over harbor/ferry rooms by day (hidden in fog, dark, mostly grounded in rain); 700 rain streaks fall around the camera focus only while kernel `weather.precip` is true, slanted by wind. `--force-rain` previews it dry. Limits: motion on wall-clock, gull count fixed, no puddles/splashes/snow yet.
- 2026-12-17 slice 7 "swaying pines": every pine leans on gusts scaled by kernel wind_kmh (skipped beyond 500 m span). Identified by the shared pine mesh handle (`PineMesh`). Limit: rotates about mesh centre, not the trunk base; not visually verified in motion (static capture only), only that it runs.
- 2026-12-17 slice 8 "carried goods": Pose.tools/meals from the kernel bag by item category; a tool roll on the back and a cream lunch pail on the hip appear only for residents who hold them. At seed 42 minute 5100 only 1 resident carried a meal and none a tool, so the props are rare and NOT visually verified.
- 2026-12-17 slice 9 "readable walkers + jump buttons": figures grow with camera span (up to 7x) so walkers on roads show at island zoom; top bar gets Gathering / Working / Eating buttons that frame the room holding the most residents doing it now. Buttons compile and use the existing focus path but were NOT clicked in a live window.
