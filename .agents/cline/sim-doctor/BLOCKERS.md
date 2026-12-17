# Blockers (sim-doctor)

- Resolved 2026-12-17: scenario packs that change content avoid the private
  `Content::resolve` by rebuilding through `Sim::restore`, which revalidates and
  rebuilds every derived lookup. A content round trip through TOML is not a usable
  rebuild path: `Person.machine` and `Room.restricted` are optional fields without a
  serialise skip, and `toml` cannot write a `None` value.
- External, not mine to fix: two kernel tests are red in the shared working tree
  from in-flight work by other agents
  (`sim_core tests::authored_meals_and_carried_items_persist_and_restore`,
  `sim_cli tests::audit_folds_every_event_without_touching_the_kernel`). My crate
  compiles and tests green against that tree; the workspace suite cannot be
  reported green until they finish.
- Not fixable in the harness: the kernel exposes no public room lookup by key and no
  public content revalidation, so scenario packs use `Sim::restore` to revalidate.
  If the kernel ever needs authored content edits that do not survive a restore,
  the pack that relocates a resident is the one that would break first.
- Measurement limit, documented in `docs/DOCTOR.md`: the kernel keeps only the last
  4,096 events, so a coarse sample grid silently loses events at a large roster.
  The report publishes `dropped events`; seed 42 with 74 residents loses none at a
  15 minute grid.
