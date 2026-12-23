//! Read-only Preview story selection and storefront rules, usable without
//! starting the renderer.
//!
//! Only `incidents` and `storefront` (the open, sold-out and shut rule in
//! `storefront_rules.rs`) live in this library target. Every other Preview
//! module, including the binary's own `storefront` drawing module, is
//! compiled into the `sim_preview` binary, so its tests are named with target
//! `bin:sim_preview`, not `lib`. `python scripts/test-path.py NAME` prints the
//! right Validation scenario.
pub mod incidents;
#[path = "storefront_rules.rs"]
pub mod storefront;
