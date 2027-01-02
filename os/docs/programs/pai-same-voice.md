# `pai-same-voice`: compares short voice samples

## What it owns

In the product’s `whose` mode it takes a sample with a `voices/whose` request, checks the sensing permission and returns evidence about the voice. The separate pairs mode reads named WAV files and writes pairwise similarity scores.

## What it never does

A voice match does not decide whom the speaker addressed.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

| Topic | Kind | Written by |
|---|---|---|
| `gate/senses` | kept | `pai-gate` |

## What it writes

| Topic | Kind | Read by |
|---|---|---|
| `diagnostics` | – | `pai-health`, `pai-selftest` |

## Services and actions

| It answers | Asked by |
|---|---|
| `voices/whose` | `pai-hear` |

No fixed bus service or action called.

## Its code and tests

- Start in [`os/crates/same-voice/src/main.rs`](../../../os/crates/same-voice/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-same-voice.service`
- **Tests:** beside the code and in `os/crates/same-voice/tests/full_log.rs`, `os/crates/same-voice/tests/priority.rs`
- From `os/` run `cargo test --locked -p pai-same-voice`.
- **Scenes that check a topic it writes:** none

<!-- /facts -->

## Run it alone

Use the package tests to check request handling and the permission gate.

## Start reading here

`os/crates/same-voice/src/whose.rs` binds the service. The main program also supports local model comparisons.
