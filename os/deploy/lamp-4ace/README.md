# lamp-4ace's own files

The lamp runs the product's units ([`../product/`](../product/README.md)). Its own, from its days as
the October 2026 prototype, were removed on 24 December 2026; git keeps them.

Run `sh tools-test.sh` to check the cloud and body dry runs. On Linux it also
samples a local process with a simulated eyes journal. No lamp is required.

`controls.json` and `controls-pins.json` are the hand controls' settings and
the board's wiring ([controls.md](../../docs/controls.md)). On the lamp they
sit beside the build they were installed with, not in `/etc/pai`, which
only root may read; the controls run as `orangepi`. `lean-first-software.json`
is the first software's body model in the lean check's form, a stand-in
([lean.md](../../docs/lean.md), "lamp-4ace, 14 October").

`fold-and-start.sh` is step 4a of the Sunday sheet, run on the lamp by the
operator with the owner at the arm: it checks the body is stopped and nothing
holds the servo port, reads the arm, waits while the arm is folded by hand,
re-reads it (shoulder and elbow within 80 of `--folded-arm`, torque on), asks
for the elbow and cable check, starts the body through the operator's
`body-integration.sh` and prints `pai-body exit-report`. It never writes to a
servo: the torque off and on for the shoulder and elbow are the operator's
manual steps. Run it with `--dry-run` first to see every command.

`eyes-cost.sh [SECONDS [INTERVAL]]` (default 1200 and 10) is read-only: every
INTERVAL seconds it prints pai-eyes' CPU (% of one core, from
`/proc/<pid>/stat`), the core it last ran on, the hottest thermal zone and the
mesh's runs (the journal's `pai-eyes: mouth open` lines, written only with
`--mouth-diagnostics on`), then a summary. It can be
run without copying it to the lamp: `ssh LAMP 'sh -s 1200 10' < eyes-cost.sh`.
