#!/usr/bin/env python3
"""No lamp build turns on pai-bus's `sim-paths` (#11774).

`sim-paths` lets the virtual lamp name its callers by pai-sim's table of the
parts it started (`os/crates/bus/src/sim_units.rs`, `docs/bus.md`, "On a
developer's machine"). Only the virtual lamp's builds may have it. This asks
cargo which features pai-bus gets in the lamp's release build
(`cargo build --release --workspace --bins --examples`, no `--features`) and
fails if `sim-paths` is one. The build takes examples, which bring the
dev-dependencies' features into the same build as the shipped binaries
(that is how `test-seam` gets there today), so dev edges count too.
`--self-test` shows the check fails when a build does turn it on.
"""
import argparse
import re
import subprocess
import sys
from pathlib import Path

OS = Path(__file__).resolve().parents[2] / "os"
FEATURE = re.compile(r'\bpai-bus feature "sim-paths"')


def tree(*features: str) -> str:
    """pai-bus's features in a workspace build with examples: normal, build
    and dev edges."""
    command = ["cargo", "tree", "--locked", "--workspace", "-e", "features", "-i", "pai-bus"]
    if features:
        command += ["--features", ",".join(features)]
    return subprocess.run(command, cwd=OS, check=True, capture_output=True, text=True).stdout


def enabled(text: str) -> bool:
    return bool(FEATURE.search(text))


def self_test() -> int:
    assert enabled('├── pai-bus feature "sim-paths" (command-line)\n')
    assert not enabled('├── pai-bus feature "default"\n└── pai-bus feature "test-seam"\n')
    # A build that turns it on is caught: the real cargo, the real graph.
    if not enabled(tree("pai-bus/sim-paths")):
        print("no-sim-bus: a build with pai-bus/sim-paths was not caught", file=sys.stderr)
        return 1
    print("no-sim-bus self-test: a build with pai-bus/sim-paths is caught")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    if parser.parse_args().self_test:
        return self_test()
    if enabled(tree()):
        print(
            "no-sim-bus: the lamp's build turns on pai-bus's sim-paths (the virtual "
            "lamp's alone, #11774). Find the crate that asks for it with "
            "`cargo tree -e features -i pai-bus`.",
            file=sys.stderr,
        )
        return 1
    print("no-sim-bus: the lamp's build has no pai-bus sim-paths")
    return 0


if __name__ == "__main__":
    sys.exit(main())
