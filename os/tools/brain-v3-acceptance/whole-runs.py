#!/usr/bin/env python3
"""Every flow and every topic over whole runs on the real lamp, judged by what was really said: `chain.py` does it.
  whole-runs.py [--each FLOW] [--topics] OUTDIR…      (each with bus.jsonl, and cases.jsonl: what was played, from when to when)"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import chain

args = sys.argv[1:]
if "--each" in args:
    args[args.index("--each")] = "--flow"
    args.append("--each")
sys.argv[1:] = ["--by-topic" if arg == "--topics" else arg for arg in args]
sys.exit(chain.main())
