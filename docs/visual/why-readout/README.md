# Why readout

The preview's inspector explains a selected resident's last decision in words: what they chose, the options it beat and by how much, the need behind it, and, when the wind bulletin changed the choice, what they gave up. A gold caption under the selected resident gives the choice in the world.

| Before | After |
| --- | --- |
| ![before](before.png) | ![after](after.png) |

Seed 42, minute 5100, `sim_preview 42 --minute 5100 --capture-resident 0`, same camera. Before: a collapsed "Decisions" foldout with a debug dump and `Plan None`. After: Eva Holt chose to rest at home (64) over passing the time at home (56), sleeping (26) and eating at the Cafe (0), with strain 171 behind it.

![changed plans](changed-plans.png)

Seed 42, minute 2530, `--capture-resident 65`. At 17:36 the bulletin forecast 50 km/h against the ferry's 48, so Mona Lim went home to rest (100) instead of spending the evening at the Harbor (97). The event trace for the same run:

```
#13385 day 1 17:36 Mona Lim [utility/choose] Rest -> 58 | ...
#13386 day 1 17:36 Mona Lim [weather/heed] bulletin gives 50 km/h against the ferry's 48: Personal at Harbor gives way to Rest at Cloud
#13880 day 1 18:42 Mona Lim [weather/heard] on the radio
#13886 day 1 18:42 Mona Lim [utility/choose] Personal -> 3 | ...
```

After the 18:42 radio bulletin she sets out for the Harbor after all. The follow camera lags a walking resident, so the caption can sit at the frame edge (seen here); that framing issue predates this change.
