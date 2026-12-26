# No orphans

Brain v3's step-one check ([brain-v3.md](../../docs/brain-v3.md)): every topic
on the bus has a reader in another program, and every service has a caller.

```sh
python3 -B os/tools/no-orphans/orphans.py --markdown report.md   # the report
python3 -B -I os/tools/no-orphans/orphans-test.py                # its tests
```

The script reads the product's Rust code under `os/crates`, leaving out
tests, and finds every bus call: `publisher*`, `subscribe*`, `latest`,
`Server::bind*`, `Client::new*`, `Calls::new_private_from` and pai-ipc's `private_call::client` and `private_call::ask`. For each, it
works out the topic or service name. The report lists every name with who
puts it out and who takes it in. Then it lists the orphans:

| Orphan | Means |
|---|---|
| `unread` | A topic is published, and no other program reads it or names it. |
| `named-only` | Another program names it in its code (a table, a list, a manifest), but no read or call of it is seen. Each one needs a look. |
| `unpublished` | A topic is read, and no program publishes it. |
| `uncalled` | A service is served, and nobody calls it on the bus. |
| `unserved` | A service is called, and no program serves it. |
| `never-kept` | A program looks up (`latest`) the last value of a topic declared an event. The bus keeps none, so it always finds nothing. Subscribe to the topic instead. |

A crate stands for its program. Crates that only build development
binaries (`os/deploy/package-binaries.json`) are listed but never count,
since they are never on a lamp. A name passed in a variable is followed
through `let`s, tables, `for` loops, closures, function parameters,
returned tuples and `Self::` (the type whose `impl` the call is in). A call that still can't be followed is listed at the end
of the report.

## Promised ends

`awaited.tsv` lists the ends that the contract
([brain-v3-contract.md](../../docs/brain-v3-contract.md)) promises but that
aren't built yet. Each row is a name, the awaited end (`publisher`, `reader`,
`server` or `caller`) and the piece that brings it. The check passes an
orphan whose missing end is on the list. It fails on a row whose end has come,
so the draft that brings the end takes its line out, and the list only
shrinks. A name with neither end built has a row for each end. When one end
lands, that row goes and the other keeps the new orphan excused. The list is
empty before anything of Brain v3 goes to main.

## Read by the SDK's apps

Developers' programs read topics through the bridge, which subscribes by
the name a client asks for, so no program's code names them. `sdk-read.tsv`
lists the topics the SDK's apps read and no lamp program does: `NAME`, a tab,
and the kit's entries for it. The check counts the SDK's apps as their
reader. A row must be a topic that both of the kit's catalogs carry
(`sdk/python/src/pai/catalog.json`, `sdk/js/src/catalog.json`), or the
script refuses the list. A row that excuses no orphan, because a program reads
the topic or nothing publishes it, fails the check, so the draft that brings
a program's reader takes the line out. Being in the catalogs is not enough by
itself: an unread topic the catalogs carry is still an orphan until somebody
decides, so each row is a decision. The script reads the list of the tree it
scans (`--root`): CI's read of the base takes the base's list and checks it
against the base's catalogs, so a draft that adds a topic, its catalog entries
and its row together passes.

## Read by the built-in skills

pai-skills subscribes to the topics its skills name, so its code names none
of them. The check reads them from each built-in skill's
`[permissions] topics` (`skills/*/skill.toml`) and counts pai-skills as their
reader. There is no list to keep.

## Read by hand

`by-hand.tsv` lists the topics only a person reads, to find a fault, with
`pai-bus record` or `pai-bus tap`: `NAME`, a tab, and what it shows. Today it
holds the slow brain's copies (`brain/turn` and the rest), which the PM keeps
until the mind has replaced the voice's own deciding code. A row follows the
same rules as the SDK's: one that excuses no orphan fails the check, and the
list read is the scanned tree's own.

## Checking the seven topics during the voice change

A service can have two processes. A reader can also be a skill, an SDK
client or a local test. Check those paths before removing a publisher.
The following paths are relative to the repository root.

| Topic | Where the data goes | What to check when retiring `pai-voice` |
| --- | --- | --- |
| `setup/place` | `pai-setup` keeps the place. In `os/crates/mind/src/bus_door.rs`, `BusSenses::area` uses `self.kept::<SetupPlace>(…)` to read it for a local search. | Keep both ends. Run `the_set_area_is_read_from_the_bus_until_it_is_cleared` in `pai-mind` to check setting and clearing. |
| `memory/rules` | `skills/light-out/skill.toml` reads `keep_light_on`. A missing rule lets the light go out. | Before removing the voice's writer, preserve the room's preference through a replacement writer or migrate the skill. Check `stays-on-when-asked-to-keep-the-light-on` as well as the normal timeout. |
| `thought/step` | A private diagnostic trace. The live check and the virtual scenes in `os/tools/brain-v3-acceptance` use it. The mind gets the state it needs from `mind/state`. | Keep the trace local. A skill's list of topics it must never read is no evidence of a subscription. |
| `apps/said` | The voice coordinator tells its other process when an app's exact line played to the end. See `played` and `start_said` in `os/crates/voice/src/app_context.rs`. The SDK also exposes the event. | Retire both internal ends together. Check the completed-line semantics before moving clients to `voice/said`. |
| `room/state` | The voice uses its own kept room reading to decide what can be spoken around other people. See `os/crates/voice/src/said_scope.rs`. | Preserve that privacy check while this path runs. The SDK bridge owns compatibility with the old name from `world/state`. |
| `voice/camera_permit` | The old voice emits a legacy grant. The eyes use the gate's `gate/senses` directly. | Retire the old grant with the old writer. Keep the gate's sender and freshness checks. |
| `voice/stt` | The legacy split scenes in `os/tools/brain-v3-acceptance/check.py` check which speech recognizer opened. | Retire this diagnostic with the old voice. The legacy split tests depend on that same writer. |

CI (`.github/workflows/lampos-no-orphans.yml`) runs on every pull request
into `first/brain-v3`. It reads the base and the change, and it fails when
the change has an orphan that neither the base nor `awaited.tsv` has, when
a row's end has come, or when an `sdk-read.tsv` or `by-hand.tsv` row is no
longer needed. A change to either catalog or to a built-in skill's
`skill.toml` runs it too. On a push, the report goes
to the run's summary.
