# The design as data

`brain_design.py` reads [Brain v3](../../docs/brain-v3.md)'s links out of the design's own two tables: the contract's topics and services (`os/docs/brain-v3-contract.md`), and the table of programs in `os/docs/brain-v3.md`. Nothing is typed in by hand, so the docs stay the one place where a link is set.

    python3 -I os/tools/brain-v3-design/brain_design.py          # every topic and ask, as a list
    python3 -I os/tools/brain-v3-design/brain_design.py --json   # as JSON

Each link has a flag:

- `design`: expected now;
- `awaited`: the design itself says "not yet" or "later";
- `today`: how today's code does it, not the design.

A cell it can't read is listed as a `WARNING`, so a change to the docs it doesn't understand is seen, not dropped.

The [live test](../brain-v3-bench/README.md) compares these links with the lamp on every pass. The PM's dashboard, where this script was written, uses the same reading.

Its test is `design-test.py`: the tables' forms on a small design, and that this checkout's own docs are read.
