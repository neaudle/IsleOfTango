# Sample feature intake

This file shows the narrow format `pipeline.py --repo PATH intake` reads. Everything before the first
`## id` line is ignored. The names below are invented: `python pipeline.py demo` runs them
against a throwaway fixture repo with a fake worker.

## sample-tide-label
Title: Show the tide state on the harbor label
Role: presentation
Depends: none
Verify: unit sim_preview tide_label
Brief:
  Add the current tide state (rising, falling, slack) to the harbor label text.
  Read from existing simulation state only; do not change simulation rules.
Acceptance:
- The harbor label shows one of rising, falling or slack.
- No simulation crate is modified.

## sample-tide-tests
Title: Cover tide label wording with a test
Role: verification
Depends: sample-tide-label
Verify: check
Brief:
  Add a focused test that fixes the label wording for each tide state.
Acceptance:
- One test per tide state.
- Tests do not start a window or the full simulation.
