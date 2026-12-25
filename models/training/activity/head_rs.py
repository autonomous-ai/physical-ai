"""Writes os/crates/eyes/src/doing_now/head.rs from fit.py's JSON: head_rs.py models/activity/NAME.json"""
import hashlib, json, sys
from pathlib import Path

at = Path(sys.argv[1]).resolve()
j, sha = json.loads(at.read_text()), hashlib.sha256(at.read_bytes()).hexdigest()
t = j["trained_on"]
six = sum(n for c, n in t.items() if c != "none")
out = f"""//! The activity read's linear head (#10529, #12964), over Perception Encoder
//! Core B16's image embedding made of length one (768 numbers): the read is
//! `W x + b` and a softmax ([`super::shares`]).
//!
//! Made by `models/training/activity/head_rs.py` from
//! `models/activity/{at.name}`; do not edit by hand.
//! That file's SHA-256: `{sha}`.
//!
//! The head before it (17 Dec, 3,764 clips and stills with the class prompts
//! folded in), fitted on from where it stood, on {six + t['none']:,} photos of people: {six:,} doing
//! one of the six and {t['none']:,} doing none of them, which the head before it had
//! hardly seen. What it was made from, and what it reads right on photos and
//! clips it never saw: `models/activity/SOURCE.md`.

// Trained numbers, not constants: one may fall near pi / 4 or another.
#![allow(clippy::approx_constant)]

/// The head's source file and the start of its SHA-256, as the eyes'
/// journal names it when the activity read starts.
pub const SOURCE: &str = "{at.name} {sha[:16]}";

/// The classes, in the head's order (`pai_msgs::DoingNow`'s).
pub const CLASSES: [&str; 7] = [
""" + "".join(f'    "{c}",\n' for c in j["classes"]) + """];

/// One row of 768 weights for each class, in [`CLASSES`]' order.
#[rustfmt::skip]
pub static WEIGHTS: [[f32; 768]; 7] = [
"""
def number(v):
    return repr(float(v)) if v == int(v) else f"{v:.6f}".rstrip("0")
for c, row in zip(j["classes"], j["weights"]):
    out += f"    // {c}\n    [\n" + "".join("        " + " ".join(number(v) + "," for v in row[i:i + 8]) + "\n" for i in range(0, 768, 8)) + "    ],\n"
out += "];\n\n/// Each class's bias, in [`CLASSES`]' order.\n#[rustfmt::skip]\npub const BIAS: [f32; 7] = [\n    " + " ".join(number(v) + "," for v in j["bias"]) + "\n];\n"
(Path(__file__).resolve().parents[3] / "os/crates/eyes/src/doing_now/head.rs").write_text(out)
