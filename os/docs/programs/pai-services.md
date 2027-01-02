# `pai-services`: manages the person’s linked services

## What it owns

It reads the private store and changes from the administration socket, writes link state and exposes tools for linked accounts. Bus callers can ask what is linked, read service information or request a change.

## What it never does

With the service disabled it exits without opening an administration socket.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

No fixed topic.

## What it writes

No fixed topic.

## Services and actions

| It answers | Asked by |
|---|---|
| `services/change` | `pai-control` |
| `services/linked` | `pai-control`, `pai-mind`, `pai-thought` |
| `services/read` | `pai-control` |

No fixed bus service or action called.

## Its code and tests

- Start in [`os/crates/services/src/main.rs`](../../../os/crates/services/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-services.service`
- **Tests:** beside the code and in `os/crates/services/tests/agent_mcp.rs`, `os/crates/services/tests/full_log.rs`, `os/crates/services/tests/pdf_child.rs`
- From `os/` run `cargo test --locked -p pai-services --lib`.
- **Scenes that check a topic it writes:** none

<!-- /facts -->

## Run it alone

Run the package tests. They cover linked accounts without needing a personal account on a lamp.

## Start reading here

`os/crates/services/src/main.rs` opens the store and endpoints. `os/crates/services/src/linked_asked.rs` handles the linked query.
