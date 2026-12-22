//! Read-only Preview story selection, usable without starting the renderer.
//!
//! Only `incidents` lives in this library target. Every other Preview module
//! is compiled into the `sim_preview` binary, so its tests are named with
//! target `bin:sim_preview`, not `lib`. `python scripts/test-path.py NAME`
//! prints the right Validation scenario.
pub mod incidents;
