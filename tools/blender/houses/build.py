# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Build Saltgrass's modelled houses and everything they are furnished with, and export
# them to the game's models: house-gable.glb, house-door.glb, house-quonset.glb, house-store.glb and a
# prop-*.glb for each piece of furniture. See docs/MODELS.md, "Edit a house".
#
#   blender --background --python tools/blender/houses/build.py
#   blender --background --python tools/blender/houses/build.py -- target/preview
#
# The second puts them where TANGO_MODELS=target/preview looks, to try before keeping.
# Run from Blender's own Text Editor instead and the scenes stay to look at and edit.
import bpy, os, subprocess, sys

DIR = os.path.dirname(os.path.abspath(__file__)) + os.sep
LIB = DIR + "houselib.py"
args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
OUT = os.path.abspath(args[0] if args else os.path.join(DIR, "../../../crates/tango_game/assets/models")) + os.sep
os.makedirs(OUT, exist_ok=True)

def run(name):
    exec(open(DIR + name).read(), {"LIB": LIB, "__name__": name})

ns = {"LIB": LIB}
exec(open(DIR + "props.py").read(), ns)
# The houses first, so that their old furniture is out of the way, then the props,
# then the houses again to show the props in them.
run("gable.py"); run("quonset.py")
props = ns["build_all"]()
run("gable.py"); run("quonset.py"); run("store.py")

exec(open(DIR + "export.py").read(), ns)
export = ns["export"]
export("house-gable", OUT + "house-gable.glb", keep=lambda o: o.name != "DoorLeaf")
export("house-gable", OUT + "house-door.glb", keep=lambda o: o.name == "DoorLeaf")
export("house-quonset", OUT + "house-quonset.glb")
export("house-store", OUT + "house-store.glb")
for name in props:
    export(name, OUT + name + ".glb")
print("built", 4 + len(props), "models in", OUT)
# Preview exports leave the game's layouts alone.
if not args:
    subprocess.run(["cargo", "run", "--locked", "-p", "house_import", "--", "update"],
                   cwd=os.path.join(DIR, "../../.."), check=True)
