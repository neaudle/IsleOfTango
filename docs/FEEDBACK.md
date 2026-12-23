# Preview feedback

Before starting Preview and Runner, set `ISLE_FEEDBACK_DIR` to the same
existing private folder for both. Keep it outside any Git checkout. Preview
writes the note there, and Runner writes back its status. Tango doesn't
choose a sync service or upload anything. If the folder isn't set, Feedback
shows what to set and leaves Submit disabled.

1. Open **Feedback** in the preview toolbar.
2. Write what you saw. **Capture current view** freezes one screenshot for
   annotation, not the simulation. Click the picture to circle the spots
   you mean. Undo a mark or remove the screenshot if you want.
3. **Submit feedback** writes a private draft. **Sent notes** shows the note and
   its Runner status; submitting does not approve work.

A screenshot records which island, time, camera and view you were looking
at. Without a screenshot, the note records where you were when you opened
the draft. This helps someone find the moment; it doesn't replay it.

The local file protocol is version 1. A report is
`reports/<32 lowercase hex digits>.json`. Its optional screenshot has the
same name ending in `.png`; marks are normalized image coordinates. The PNG
is written first and the JSON is the final signal that the report is ready.
Runner replies in `results/<same id>.json`. These files do not belong in Git.

To check the whole round trip on one commit without clicking, run
`python scripts/feedback-round-trip.py` (see [Testing](TESTING.md)). It uses
the same buttons through a playtest session and a scratch Runner queue.
