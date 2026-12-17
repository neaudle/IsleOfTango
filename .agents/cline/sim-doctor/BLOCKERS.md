# Blockers (sim-doctor)

- Hazard, learned the hard way: do not rewrite a source file with PowerShell
  (`Set-Content`, `Out-File`, array indexing, `-replace`). A pipeline that indexed a
  `$null` array wrote an empty string over `compare.rs` and destroyed uncommitted
  work; `Get-Content`/`Set-Content` also add a UTF-8 byte order mark that the Rust
  compiler rejects, and `>` writes UTF-16, which `std::fs::read_to_string` rejects.
  Use the editor tool for every source edit, and `Set-Content -Encoding ASCII` only
  for throwaway data files.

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
