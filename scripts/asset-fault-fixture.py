"""Make an isolated Preview asset root with broken model files.

Preview must keep running when an optional model is missing or corrupt, and
draw a pink placeholder of the model's size in its place (see
crates/sim_preview/src/asset_watch.rs). This copies the real asset folder to
a new directory, breaks two harbour models there, and prints the environment
setting that points Preview at the copy. The real files are never touched.

    python scripts/asset-fault-fixture.py OUT_DIR
    BEVY_ASSET_ROOT=OUT_DIR cargo run -p sim_preview -- 42

Expected at the harbour piers: pink boxes the size of the rowing skiffs
(missing) and the deck crates (corrupt), the corner note "Missing art: 2
model files", one log warning per file, and everything else as usual. Copy a
real file back over a broken one while Preview runs and its placeholder goes
within about 15 seconds.
"""

import shutil
import sys
from pathlib import Path

ASSETS = Path(__file__).resolve().parent.parent / "crates" / "sim_preview" / "assets"
MISSING = "models/tango/skiff.glb"
CORRUPT = "models/kenney/pirate/crate.glb"


def main() -> int:
    if len(sys.argv) != 2:
        print(__doc__)
        return 2
    out = Path(sys.argv[1]).resolve()
    if out.exists() and any(out.iterdir()):
        print(f"{out} is not empty; give a new directory.")
        return 2
    target = out / "assets"
    shutil.copytree(ASSETS, target)
    (target / MISSING).unlink()
    corrupt = target / CORRUPT
    # A valid header with the body cut off, as a half-written export leaves it.
    corrupt.write_bytes(corrupt.read_bytes()[:64])
    print(f"missing: {MISSING}\ncorrupt: {CORRUPT}")
    print(f"BEVY_ASSET_ROOT={out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
