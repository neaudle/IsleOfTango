// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#[path = "../registration.rs"]
mod registration;

fn main() {
    let mut tests = String::from("#[macro_export]\nmacro_rules! discover { () => {\n");
    for (name, file) in registration::modules("../tango_core/tests") {
        if name != "all" {
            tests += &format!("#[path = {file:?}] mod {name};\n");
        }
    }
    tests += "}; }\n";
    registration::write("tests", tests);
}
