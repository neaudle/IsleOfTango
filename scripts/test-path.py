"""Print the exact Validation scenario for a Rust test, without building anything.

Validation runs `cargo test -p CRATE <target> TEST -- --exact`, so TEST must be
the full module path cargo prints. A bare function name matches nothing and the
check fails with "0 passed". This script reads the source tree instead:

    python scripts/test-path.py watch_layout_leaves_the_subject_camera_story_and_full_panel_options_unchanged

It prints one `Validation: {...}` line for each target that compiles the test.
A name that already contains `::` is checked against the module path too.

To check a line you already wrote, pass it after `--check`:

    python scripts/test-path.py --check 'Validation: {"scenario":["sim_preview","lib","observer::director::tests::NAME"]}'
    python scripts/test-path.py --check sim_preview bin:sim_preview observer::director::tests::NAME

It exits 0 only when crate, target and full test path all match the source,
and otherwise prints the lines Validation would accept.
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MOD_DECL = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*;")
MOD_OPEN = re.compile(r"^(\s*)(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*\{\s*$")
PATH_ATTR = re.compile(r'^\s*#\[path\s*=\s*"([^"]+)"\]')
TEST_ATTR = re.compile(r"^\s*#\[(?:test|tokio::test)\]")
FN = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?fn\s+(\w+)")


def crate_targets(crate):
    """Yield (target, root file) for the lib, the default bin and integration tests."""
    name = crate.name
    if (crate / "src/lib.rs").exists():
        yield "lib", crate / "src/lib.rs"
    if (crate / "src/main.rs").exists():
        yield f"bin:{name}", crate / "src/main.rs"
    for test in sorted((crate / "tests").glob("*.rs")):
        yield test.stem, test


def module_files(root):
    """Map each source file reachable from a crate root to its module path."""
    found, todo = {}, [(root, [])]
    while todo:
        path, mods = todo.pop()
        if path in found or not path.exists():
            continue
        found[path] = mods
        is_dir_owner = path == root or path.name == "mod.rs"
        base = path.parent if is_dir_owner else path.parent / path.stem
        override = None
        for line in path.read_text(encoding="utf-8").splitlines():
            attr = PATH_ATTR.match(line)
            if attr:
                override = attr.group(1)
                continue
            decl = MOD_DECL.match(line)
            if decl:
                child = decl.group(1)
                if override:
                    todo.append(((path.parent / override).resolve(), mods + [child]))
                else:
                    flat = base / f"{child}.rs"
                    todo.append(((flat if flat.exists() else base / child / "mod.rs").resolve(), mods + [child]))
            if line.strip() and not line.lstrip().startswith(("#", "//")):
                override = None
    return found


def tests_in(path):
    """Yield (module path inside the file, test function name) for each #[test]."""
    stack, pending = [], False
    for line in path.read_text(encoding="utf-8").splitlines():
        if stack and line == stack[-1][0] + "}":
            stack.pop()
            continue
        opened = MOD_OPEN.match(line)
        if opened:
            stack.append((opened.group(1), opened.group(2)))
            pending = False
            continue
        if TEST_ATTR.match(line):
            pending = True
            continue
        fn = FN.match(line)
        if fn:
            if pending:
                yield [m for _, m in stack], fn.group(1)
            pending = False


def scenarios(name, root=ROOT):
    want = name.split("::")
    hits = []
    for crate in sorted((root / "crates").iterdir()):
        if not (crate / "Cargo.toml").exists():
            continue
        for target, entry in crate_targets(crate):
            for path, mods in module_files(entry.resolve()).items():
                for inner, fn in tests_in(path):
                    full = mods + inner + [fn]
                    if full[-len(want):] == want:
                        hits.append([crate.name, target, "::".join(full)])
    return hits


def parse_check(args):
    """Read CRATE TARGET TEST, or one `Validation: {...}` line, into a scenario."""
    if len(args) == 3:
        return list(args)
    if len(args) == 1:
        text = args[0].strip()
        if text.startswith("Validation:"):
            text = text[len("Validation:"):]
        try:
            scenario = json.loads(text)["scenario"]
        except (ValueError, KeyError, TypeError):
            return None
        if isinstance(scenario, list) and len(scenario) == 3 and all(isinstance(f, str) for f in scenario):
            return scenario
    return None


def check(args):
    scenario = parse_check(args)
    if scenario is None:
        print("--check takes CRATE TARGET TEST or one 'Validation: {\"scenario\":[...]}' line.", file=sys.stderr)
        return 2
    hits = scenarios(scenario[2].split("::")[-1])
    if scenario in hits:
        print("Validation: " + json.dumps({"scenario": scenario}))
        return 0
    if not hits:
        print(f"No #[test] named {scenario[2]} under crates/.", file=sys.stderr)
        return 1
    print(f"Validation would not find {' / '.join(scenario)}. Use one of:", file=sys.stderr)
    for hit in hits:
        print("Validation: " + json.dumps({"scenario": hit}), file=sys.stderr)
    return 1


def main(argv):
    if len(argv) >= 2 and argv[1] == "--check":
        return check(argv[2:])
    if len(argv) != 2:
        print(__doc__.strip(), file=sys.stderr)
        return 2
    hits = scenarios(argv[1])
    if not hits:
        print(f"No #[test] named {argv[1]} under crates/.", file=sys.stderr)
        return 1
    for hit in hits:
        print("Validation: " + json.dumps({"scenario": hit}))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
