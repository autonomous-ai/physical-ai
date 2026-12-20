# No orphans

Brain v3's step-one check ([brain-v3.md](../../docs/brain-v3.md)): every topic
on the bus has a reader in another program, and every service has a caller.

```sh
python3 -B os/tools/no-orphans/orphans.py --markdown report.md   # the report
python3 -B -I os/tools/no-orphans/orphans-test.py                # its tests
```

The script reads the product's Rust code under `os/crates`, leaving out
tests, and finds every bus call: `publisher*`, `subscribe*`, `latest`,
`Server::bind*`, `Client::new*` and `Calls::new_private_from`. For each, it
works out the topic or service name. The report lists every name with who
puts it out and who takes it in. Then it lists the orphans:

| Orphan | Means |
|---|---|
| `unread` | A topic is published, and no other program reads it or names it. |
| `named-only` | Another program names it in its code (a table, a list, a manifest), but no read or call of it is seen. Each one needs a look. |
| `unpublished` | A topic is read, and no program publishes it. |
| `uncalled` | A service is served, and nobody calls it on the bus. |
| `unserved` | A service is called, and no program serves it. |

A crate stands for its program. Crates that only build development
binaries (`os/deploy/package-binaries.json`) are listed but never count,
since they are never on a lamp. A name passed in a variable is followed
through `let`s, tables, `for` loops, closures, function parameters and
returned tuples. A call that still can't be followed is listed at the end
of the report.

CI (`.github/workflows/lampos-no-orphans.yml`) runs on every pull request
into `first/brain-v3`. It reads the base and the change, and it fails when
the change has an orphan that the base doesn't. On a push, the report goes
to the run's summary.
