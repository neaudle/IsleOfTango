"""Trim stray scenes from a GLB exported out of a shared Blender session.

Blender's glTF exporter writes every scene of the open .blend file unless
`use_active_scene` is set. The empty ones come out with no `nodes` key, which
glTF allows but gltf-json 1.4 (Bevy 0.18's loader) refuses, so Preview reports
the whole file as unreadable and draws a pink placeholder instead.

This keeps the named authored scene at the index Preview loads it from,
puts one empty scene (with an explicit `nodes: []`) in front of it when that
index is 1, and sets it as the default scene. Meshes, materials, nodes,
animations and the binary chunk are left exactly as exported.

    python scripts/glb-trim-scenes.py FILE.glb [SCENE_NAME] [--index N]

Without SCENE_NAME the file must hold exactly one scene with nodes.
"""

import argparse
import json
import struct
import sys

GLB_MAGIC = 0x46546C67
JSON_CHUNK = 0x4E4F534A


def trim(data: bytes, name: str, index: int) -> bytes:
    magic, version, length = struct.unpack_from("<III", data, 0)
    if magic != GLB_MAGIC or version != 2 or length != len(data):
        raise ValueError("not a complete glTF 2.0 binary")
    json_len, kind = struct.unpack_from("<II", data, 12)
    if kind != JSON_CHUNK:
        raise ValueError("first chunk is not JSON")
    doc = json.loads(data[20 : 20 + json_len])
    rest = data[20 + json_len :]
    authored = [
        s
        for s in doc.get("scenes", [])
        if s.get("nodes") and (name is None or s.get("name") == name)
    ]
    if len(authored) != 1:
        raise ValueError(f"expected one non-empty scene named {name!r}")
    empty = {"name": "unused", "nodes": []}
    doc["scenes"] = [dict(empty) for _ in range(index)] + authored
    doc["scene"] = index
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    out = struct.pack("<II", len(text), JSON_CHUNK) + text + rest
    return struct.pack("<III", GLB_MAGIC, 2, 12 + len(out)) + out


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("glb")
    parser.add_argument("scene", nargs="?")
    parser.add_argument("--index", type=int, default=1)
    args = parser.parse_args()
    with open(args.glb, "rb") as f:
        data = f.read()
    fixed = trim(data, args.scene, args.index)
    with open(args.glb, "wb") as f:
        f.write(fixed)
    print(f"{args.glb}: {len(data)} -> {len(fixed)} bytes, scene {args.scene!r} at {args.index}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
