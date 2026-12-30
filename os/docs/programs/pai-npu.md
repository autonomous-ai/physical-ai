# `pai-npu`: runs shared inference on the lamp’s neural processor

## What it owns

The service checks board heat and sensing permission, loads approved models, accepts image data through its private calls and returns inference results to the caller. The app and vision clients use separate endpoints.

## What it never does

In disabled service mode it leaves the processor idle and opens no inference socket.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `board/heat` | – | `pai-health` |
| `camera/image` | – | `pai-eyes` |
| `gate/senses` | kept | `pai-gate` |

## What it writes

No fixed topic.

## Services and actions

| It answers | Asked by |
|---|---|
| `npu/activity` | `pai-eyes` |
| `npu/app` | `pai-control`, `pai-npu` |
| `npu/asd` | `pai-eyes` |
| `npu/body` | `pai-eyes` |
| `npu/look` | `pai-eyes` |

| It asks | Answered by |
|---|---|
| `npu/app` | `pai-npu` |

## Its code and tests

- Start in [`os/crates/npu/src/main.rs`](../../../os/crates/npu/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-npu.service`
- **Tests:** beside the code and in `os/crates/npu/tests/faces.rs`, `os/crates/npu/tests/full_log.rs`, `os/crates/npu/tests/service.rs`
- From `os/` run `cargo test --locked -p pai-npu --lib`.
- **Scenes that check a topic it writes:** none

<!-- /facts -->

## Run it alone

Use the package tests. The service tests supply the clock, model store and processor.

## Start reading here

`os/crates/npu/src/services.rs` defines the bus calls. `os/crates/npu/src/service.rs` checks access and capacity.
