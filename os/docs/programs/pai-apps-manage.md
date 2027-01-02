# `pai-apps-manage`: manages installed Store apps

## What it owns

In `asked` mode systemd hands it a connection. It reads one request line on standard input and writes one reply on standard output. It inspects the installed folders and applies app installation, launch or removal requests. `start-all` handles boot.

## What it never does

App changes require the Store switch. A listing can be requested while changes are off.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

No fixed topic.

## What it writes

No fixed topic.

## Services and actions

No fixed bus service or action provided.

No fixed bus service or action called.

## Its code and tests

- Start in [`os/crates/apps/src/main.rs`](../../../os/crates/apps/src/main.rs).
- **On a lamp:** no unit of its own
- **Tests:** in `os/crates/apps/tests`
- From `os/` run `cargo test --locked -p pai-apps --test it manage::`.
- **Scenes that check a topic it writes:** none

<!-- /facts -->

## Run it alone

The command above tests management requests in the apps package. The full suite also checks peer credentials on Linux.

## Start reading here

`os/crates/apps/src/manage.rs` handles requests. `os/crates/apps/src/main.rs` selects boot or one request.
