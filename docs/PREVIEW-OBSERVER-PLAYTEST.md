# First-time observer playtest

## Facilitator setup

Use the ordinary Preview executable built from the candidate commit. Record the
exact commit in the session notes. Allow about ten minutes with someone who has
never used Preview.

```sh
sim_preview 42 --minute 800
```

Rehearse on the same build before the session. The source check
`panel::ecosystem::tests::ordinary_workshop_fault_leaves_cafe_cold` uses minute
839 as the normal-service control and minute 840 as the natural fault candidate.
Check those minutes in Preview and confirm that the interruption can be opened
from the island view, the local view explains what changed, and returning
restores the starting tab and camera. The source check expects the workshop
feeder to close and the café cold store to keep running on the priority
generator circuit. Use the cause and consequence shown in the running client
when scoring the session. If the rehearsal can't establish this story on the
candidate, record where it fails before recruiting a participant.

Start a fresh run for the observer. Choose an island tab and ordinary island
zoom during setup and record the starting view. Let the simulation run through
the fault. Keep the rehearsal, service name, navigation route and return control
out of the prompt. If the observer needs a hint, record where they got stuck and
which hint you gave.

## Prompt to read aloud

“Find a service interruption on the island. Tell me what caused it and what
changed at the affected place. When you're done, return to the view where you
started.”

## Session record

- Candidate commit and launch command
- Starting minute, tab, camera position, heading and zoom, or a starting capture
- First clue the observer noticed and what they opened
- Cause and visible local consequence in the observer's own words
- Any hints given and when
- Ending tab and camera view, or an ending capture
- Outcome for each step: discovered independently, explained correctly from
  the local view, returned to the starting tab and camera

The session passes when all three steps succeed without coaching. A facilitator
rehearsal can confirm the build and setup. First-time discoverability requires
the participant session.
