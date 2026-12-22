# Kettle Reach burn at two zooms

The 40 m vertex colour grid cannot guarantee a continuous band at full
stream-bank strength. The bank mask only reaches full strength within 15 m
of the drawn course, so a channel halfway between two vertex rows can miss
that band on both rows. The wider fade can still mark the banks. Increasing
`STREAM_BANK` in `terrain::tint` cannot recover samples the grid missed.
The finer terrain patches also have an empty `forms` list and receive
none of the catchment tint. These are limits in the terrain code. Their
effect on the rendered views still needs checking.

The levelling foot band is a separate limit. `Catchment::form` suppresses
gully and ridge tint within 30 m of levelled ground and fades them in out
to 150 m. If the floor or east spur fades where it meets the village, check
that band before adjusting tint. If the forms fade on open ground, compare
a diagnostic capture with the ground detail texture disabled to see whether
its contrast is obscuring them.

## Capture review

Use seed 42 and minute 5100 for the matched `village` and `reach-valley`
presets. For the original unshaded comparison, use the parent of
`556c569` with the same cameras, light and window size. The wide preset
was added in that commit, so give the older Preview
`--capture-town -300 -500 3600` directly. Use the exact candidate commit
for the after views. In each pair, ask the reviewer to point to the stream,
the floor and the spur east of it before showing any location labels.
Record which feature is lost and where.

For the walking view, find a resident actually traversing Hill path near
(600, 250) in an ordinary seed 42 run. Record the minute and resident ID
and capture with `--capture-resident N --plain`. Check that the resident's
feet meet the path through the slope transition. The fixed `hillside`
preset is useful for locating the path before following a resident.

The matched captures and walking view are pending. Keep the existing tint
strengths until those views have been reviewed.

## Lantern Bay rollout

Review both Reach zooms before adding the Bay outlet. If either view
loses a feature, record where it disappears and repeat the matched review
after repairing the Reach rendering.

Once both zooms read, use the existing `bay` camera to check that one
stream valley can be traced to the sea and distinguished from its
neighbouring ridge. Compare the existing `kittiwake` capture before and
after the outlet change with the same seed, minute, camera and light.
For the ordinary Preview check, record where and when a resident's action
changes in response to a real route, wildlife or stock condition. Follow
the resident at normal zoom in the live run and record the visible
consequence. Check a second resident or time where the same condition
matters. The terrain comparison alone verifies the shading.
