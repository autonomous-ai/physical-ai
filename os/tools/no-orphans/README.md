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

## Every offered topic and released field has a writer

```sh
python3 -B os/tools/no-orphans/writers.py        # the check
python3 -B -I os/tools/no-orphans/writers-test.py # its tests
```

The check looks at the topics the bridge offers and at the fields of released types on them.
Each needs a program on the lamp that writes it. A topic is looked up by its name, never by its
type. What the check can't see in the code has a row in `writers.tsv`: the file and the piece of
code there, or `-` and one sentence that nobody writes it. Open the code before you add a row, and
have a second one read each `-`. The check doesn't look at the values of an enum, nor whether the
code that writes ever runs.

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

The check looks up `PRODUCT_SKILLS` in the scanned tree's
`os/crates/update/src/install.rs`. Only enabled manifests in that build
contribute their `[permissions] topics`. An optional Store skill or a
parked rule cannot stand in for a reader on the lamp. A page on its own
has no subscriptions. The skills engine supplies `clock/local` internally.

## Read by hand

`by-hand.tsv` lists the topics only a person reads, at the Robot Monitor
(`monitor/`) or to find a fault with `pai-bus record` or `pai-bus tap`:
`NAME`, a tab, and what it shows. A row follows the
same rules as the SDK's: one that excuses no orphan fails the check, and the
list read is the scanned tree's own.

CI (`.github/workflows/lampos-no-orphans.yml`) runs on every pull request
into `first/brain-v3`. It reads the base and the change, and it fails when
the change has an orphan that neither the base nor `awaited.tsv` has, when
a row's end has come, or when an `sdk-read.tsv` or `by-hand.tsv` row is no
longer needed. A change to either catalog or to a built-in skill's
`skill.toml` runs it too. On a push, the report goes
to the run's summary.
