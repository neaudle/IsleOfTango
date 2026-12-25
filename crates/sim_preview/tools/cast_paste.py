"""Paste a run of assets/blender-cast.py into the preview, from the repo root:

    python3 -I crates/sim_preview/tools/cast_paste.py target/blender-mcp/job-ID

The job folder needs blocks.txt, the generator's printed output for all
fifteen designs. Replaces the Design blocks of cast_data.rs by key, the
backs in cast.rs and the human skull radii in cast/watch_cap.rs. Copy the
GLBs yourself, and repeat the printed skull radii in cast/skin/ears.rs."""
import os, re, sys
root = os.getcwd() + '/'
job = sys.argv[1]
text = open(job + '/blocks.txt').read()
skulls = dict(re.findall(r'// skull (\S+) (\S+)', text))
blocks = {}
backs = {}
for m in re.finditer(r'    Design \{\n        key: "([^"]+)",.*?\n    \},\n', text, re.S):
    blocks[m.group(1)] = m.group(0)
    backs[m.group(1)] = re.search(r'// back (\S+)', m.group(0)).group(1)
assert len(blocks) == 15, len(blocks)

p = root + 'crates/sim_preview/src/cast_data.rs'
s = open(p).read()
for key, block in blocks.items():
    pat = re.compile(r'    Design \{\n        key: "%s",.*?\n    \},\n' % re.escape(key), re.S)
    assert len(pat.findall(s)) == 1, key
    s = pat.sub(lambda _: block, s)
open(p, 'w').write(s)

p = root + 'crates/sim_preview/src/cast.rs'
s = open(p).read()
for key, back in backs.items():
    pat = re.compile(r'(            "%s" => )-[0-9.]+,' % re.escape(key))
    assert len(pat.findall(s)) == 1, key
    s = pat.sub(lambda m: m.group(1) + back + ',', s)
open(p, 'w').write(s)

p = root + 'crates/sim_preview/src/cast/watch_cap.rs'
s = open(p).read()
for key in ('human', 'human-b', 'human-c'):
    pat = re.compile(r'(        "%s" => )[0-9.]+,' % re.escape(key))
    assert len(pat.findall(s)) == 1, key
    s = pat.sub(lambda m: m.group(1) + skulls[key] + ',', s)
open(p, 'w').write(s)
print(skulls)
print('ok')
