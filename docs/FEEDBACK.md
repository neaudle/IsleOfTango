# Preview feedback

Set `ISLE_FEEDBACK_DIR` to an existing, private directory outside a Git
checkout before starting the game preview and Runner. They must see the same
folder for status to come back. Tango does not choose a sync provider,
upload files, or send anything while you play. If the setting is missing,
the Feedback window tells you how to set it and disables Submit.

1. Open **Feedback** in the preview toolbar.
2. Write what you saw. **Capture current view** freezes one screenshot for
   annotation, not the simulation. Click the picture to circle the spots
   you mean. Undo a mark or remove the screenshot if you want.
3. **Submit feedback** writes a private draft. **Sent notes** shows the note and
   its Runner status; submitting does not approve work.

The report records the rendered frame's seed, simulation minute, camera,
and active view selections. A note without a screenshot records the context
when the draft opens. This is enough to locate a moment, not yet a playback or
before/after tool.

The local file protocol is version 1. A report is
`reports/<32 lowercase hex digits>.json`. Its optional screenshot has the
same name ending in `.png`; marks are normalized image coordinates. The PNG
is written first and the JSON is the final signal that the report is ready.
Runner replies in `results/<same id>.json`. These files do not belong in Git.
