# Bench launchers (hw-first)

Mac-side scripts for the factory round (#1700), one lamp at a time, plus a few scripts run on the
lamp itself. They find the kit in `../tools` and `~/.factory-lamp/kit`. Call them from bash (zsh
does not split `$O`). They work on lampOS's old names and on the renamed lampOS alike:
`../tools/lamp-names.sh` goes to the lamp with each of them and says which it has. Every script that writes to a lamp first checks that its hostname is
`lamp-ID`, and stops if it is not; a lamp-side script takes the ID as its first argument for that.
The hands-free runner `autolamp.sh` is in `attic/`: the hardware lead switched it off on 9 Dec.
Scripts no longer run (broken, stale copies, one-off) are in `attic/` too.

## The round

- `fenv.sh ID IP` / `frun.sh ID IP` — factory env, watched to PASS/FAIL (LAMP_VOLUME 70). `LAMP_COLOR=dune frun.sh ID IP` records the lamp's colour. None given: it takes the one the lead said before, or starts nothing and says to ask the lead (`LAMP_COLOR=ask` goes on meanwhile, `color.sh ID IP COLOUR` puts the answer in). `frun.sh` clears the old
  `factory-run.status` before the launch and fails when the run did not start, so a PASS read after it is this run's; when only the
  connection broke it asks the lamp whether its run is on. A run that is gone without a PASS or FAIL (the plug, a stop) ends the wait
  with exit 1 (`run-look.sh`, `run-watch.sh`), and an update of the lamp's own is waited for 17 minutes at most. It makes the
  spoken prompts an older kit did not have, and starts nothing from a copy of the kit outside git;
  `SERVO_STRESS_MIN`, `RETEST`, `CALIBRATE`, `V2_ANY_BUILD` and `STEPS` as its header says. Nothing is said for lamp body v2, which new lamps ship
  with: the run reads the arm itself, and says so at a v1 arm. Without `STEPS` a lamp with the old names
  gets `~/.factory-lamp/kit/steps.sh` and a renamed one its own build's, out of this clone (`../tools/steps-for.sh`; it says
  so when a `git fetch` is needed). It sends the kit's commit (`KIT`) and the
  lamp's end0 address (`END0`): a name that this Mac knows on another board is said and recorded, and only another board
  than the one started for stops the run (`END0=<address> frun.sh ID IP` starts it on that board only)
- `stand.sh ID IP [look]` — a v2 arm onto its own stand (`../tools/arm-stand.sh`), on a lamp that has updated itself since its test and looks at
  the table. Hands off: it folds and stands up again. A lamp that stands right is not moved, and a v1 arm is never given a v2 stand. For a lamp
  that ships, `fenv.sh` once more does it too and gives the PASS
- `uart-test.sh ID IP` — the UART of a lamp pro through its cable: a tmux session (`uart-lamp`, `uart-read.sh`) and keys sent to it. `frun.sh` starts
  it beside the run of a lamp whose colour has `pro` in it; no such lamp is reset without its PASS
- `full.sh ID IP` — `fenv.sh`, and on PASS `finish.sh`
- `burn.sh ID IP` — burn-in --quick, watched to its verdict
- `finish.sh ID IP` — burn-in, its record, then `rst.sh`; stops on anything but a heat-only failure. It counts HAT v1's four USB parts, so it
  always stops on a HAT v2 lamp: that one goes from `fenv.sh` straight to `rst.sh`
- `burnsafe.sh ID IP` — lampOS stopped (`stoplampos.sh ID`, which stops nothing while an update is under way), burn-in, then `rst.sh` only if memory and storage PASS
- `skipoff.sh ID IP` — burn-in recorded SKIPPED (internal-use lamp), then `rst.sh`
- `rec-off.sh ID IP VERDICT PEAK` — a burn-in recorded by hand, then `rst.sh`
- `env50off.sh ID IP` — factory env at acceleration 50 (`frun50.sh`, `steps-acc50.sh`; on a renamed lamp its own build's
  steps at 50, and `pai-body`'s drop-in), then `rst.sh`. Kept only
  because nothing replaces it yet: lamp-body runs at 50 by default now, and `frun50.sh` leaves
  `lamp-body.service.d/zz-acceleration-50.conf` in /etc (updaters 12 and older refuse every build with it; from 13 on it is moved aside)
- `holdsim-run.sh ID IP` — waits for the factory result, then `hold-sim.py ID` with lamp-body held off; `systemctl stop hold-sim` on the
  lamp ends it early, the arm folded and let go

## Resets and power-off

- `rst.sh ID IP` — SEN63C gate (`sengate.sh`, every reset), factory reset, then `rstoff.sh` checks it over the
  hotspot via opidev1 and powers off; `rst-ship.sh` does the same for a lamp with the lead's SHIP_VERDICT. A lamp with no air sensor
  on its I2C bus is a normal lamp (the lead's standing order, 9 Dec): noted (`SEN63C_NOTE`), sent as partial, and it goes on; a
  sensor that answers and gives no reading, or a wrong one, stops the reset, and so does the silence of one that passed on this
  lamp before (`SEN63C_SEEN`). When the reset is done and only the check or the
  power-off failed (opidev1 not reached), `rstoff.sh ID IP` alone finishes it
- `rst-park.sh ID IP` — the lead's "reset and turn it off" for a lamp whose record is not PASS: the SEN63C gate,
  a RESET_OFF note, reset, power off (`rstoff-park.sh`, `park/`); no ship verdict
- every reset goes through `reset-lamp.sh ID IP MODE` (`remote/reset.sh` on the lamp): the right host and the right board (the
  one this Mac last saved results of under that name; `END0=<its end0 address>` in front says another one is meant), the
  results saved, the record (`pass`, `ship` or `any`), nothing in the way (`../tools/lamp-guard.sh`, below), the updater, the path
  unit and every lampOS part stopped first, the servos let go, and the reset unit's launch checked; if one fails, nothing is reset.
  A lamp with no test record is never reset. A reset ends the factory run's hold on the lamp's updates
- `rstoff.sh` (`off/`), `rstoff-ship.sh`, `rstoff-park.sh`, `rstoff-nf.sh` (`offnf/`: no factory PASS needed) — the hotspot
  check and power-off through opidev1. Each exits 1 when the lamp was not reached, its check said `VERDICT: NOT`,
  or it still answers; `rst*.sh` and `finish.sh` then report the failure
- **`../tools/lamp-guard.sh` goes to the lamp with every one of them** (and `lamp-names.sh` with it), `hotchk.sh` and `offhot.sh` too, and no lamp is
  reset or switched off without its `GUARD|ok`: not while an update, the rename, a run, a benchmark or a burn-in is on, not after
  lampOS refused an update for good or a rename left a mark, not with a real file at a moved old name, not with the privacy slide
  closed or read backwards. The ship way (`SHIP_VERDICT`, noted after the last run) also needs the CPU stress, the inputs, the fan
  and the board setup of that run, on this board, and for a v2 arm by the old names the kit's own body v2 (`../tools/body-v2`). A pass needs the whole record, by a kit that says which one it is. What a
  stricter way would refuse is printed. `~/.factory-lamp/kit` is no longer used for the power-off check
- every lamp's results are saved on this Mac and in the backend (`../tools/results.py save ID IP`) by `fenv.sh`,
  `frun50.sh` and `burn.sh` as they end, and before every reset; `../tools/results.py` reads them back

## Over the lamp's hotspot (opidev1)

- `hotchk.sh ID` — `chk/`'s read-only check; the lamp is left on
- `hotnote.sh 09c4` — `note/`'s fixed ship note for lamp-09c4, refused on any other lamp
- `camhot.sh ID` — camera on USB, video node, one frame to `cam/`
- `offhot.sh ID` — power it off, exit 1 when `lamp-guard.sh` says what stands in the way
- `lamp-plainoff-run.sh` — opidev1-side runner: power off without the hotspot check (no script sends it; put
  `../tools/lamp-guard.sh` and `lamp-names.sh` beside it in `/tmp`)

The `lamp-check.sh` these run (in `chk/`, `park/`, `ship/`, `offnf/`; `rstoff.sh` sends `chk/`'s) holds lamp-body
off while it reads the servos: a drop-in `[Unit] ConditionPathExists=!/run/lamp-test/hold-body` in
`/run/systemd/system/lamp-body.service.d/zz-bench-hold.conf` (`pai-body.service.d` on a renamed lamp) plus the hold file (a runtime mask does not keep
lamp-body stopped on these lamps). The hold file goes when the read is done; the drop-in stays until the next boot, as the reload
to be rid of it would start every stopped part of a set-up lamp, lamp-body too.

## Status

- `st.sh ID IP` — read-only status (`lamp-check-ro.sh`), or a hotspot scan if the lamp is not at IP
- `remote/info.sh`, `remote/burnrec.sh` — lamp-side helpers `attic/autolamp.sh` used; nothing in bench/ calls them now

## On the lamp (as root, lamp-body stopped for the servo tools)

`hw-check.sh`, `untester.sh`, `stoplampos.sh`, `foldoff.py` and `hold-sim.py` need `../tools/lamp-names.sh`: in front of the
first two when they are sent over ssh (`cat`), beside the others in the same folder. Without it they change nothing.

- `hw-check.sh ID [--restart-body]` — every hardware part; a silent, dead or busy mic is a FAIL, and any FAIL exits 1.
  lamp-body is held off by the same hold file while the servos are read, and left stopped with the servos let go (a hold that a
  benchmark or the wire test left stays)
- servo reads: `srvstat.py`, `srvread.py`, `readrate.py`, `rawread.py`, `sscan.py`, `temps.py`, `holdread.py`
- torque off: `torqueoff.py ID` (reads torque back), `foldoff.py ID` (folds first), `cool.py ID`, `restread.py ID`.
  The arm is folded before any of them, as before every factory run; each refuses another lamp
- `reg85.py ID [SERVO]` — reads registers 41 and 85; with SERVO it writes that servo's register 85 to 254 (EEPROM)
- pads and buttons: `padwatch.py`, `rstwatch.py` (need the kit's `/home/orangepi/input-check.py`)
- `stoplampos.sh ID`, `untester.sh ID`, `vol70.sh ID`, `vol80.sh ID`, `sdtest.sh ID`, `ts-setup.sh ID`, `dtget.sh`

## Mac

- `sshpass` + `askpass.sh` — stand-in for Macs without sshpass (`PATH=$PWD:$PATH`)

The Device Tests key stays in `~/.factory-lamp/device-tests.key`; never put it here.
