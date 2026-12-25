#!/usr/bin/env python3
"""line-end.py on the journal's own lines (their form is `net/stt.rs`'s tests')."""
import pathlib
import subprocess
import sys

P = "pai-voice second: request "
JOURNAL = f"""{P}7 at the line's end: settled=false, speech_final=false, finals cover none of 1000 ms sent, pending=interim 600 ms after the last final, last final none, 1 words before the wait, sound to 1000 ms, close asked: last words in 850 ms, last final in 850 ms to 1000 ms, the close not waited for at 850 ms, finalize answered in 200 ms to 300 ms, results 3 with words, 1 without, words from=close_stream
{P}7 heard 2 words, the last 1060 ms after the line ended
{P}8 at the line's end: settled=false, speech_final=true, finals cover 600 of 1000 ms sent, pending=none, last final 20 ms before End, finalize answered in 210 ms to 700 ms, results 2 with words, 0 without, words from=finalize, the rest quiet: sound to 700 ms
{P}8 heard 0 words, the last 220 ms after the line ended
{P}9: request 7's answer from the agent was cut before a word of it was heard: kept for this line
{P}9: a line not answered began before request 7's answer from the agent was heard: that answer, read on past it, is said in its place
{P}9: no kept answer of the agent's is said for it: it was begun too long ago
{P}10: no kept answer of the agent's is said for it: some of it was heard
pai-voice: something else, words from=nowhere
"""
told = subprocess.run([sys.executable, "-I", str(pathlib.Path(__file__).with_name("line-end.py"))],
                      input=JOURNAL, capture_output=True, text=True, check=True).stdout
for row in ("| close_stream | 1 | 1 | 1060 | 1060 | 200 | 700 | 850 | 850 |",
            "| finalize | 1 | 0 | 220 | 220 | 210 | 0 | - | - |",
            "- a kept answer begun in a later sound's place: 1",
            "- cut with its sound sent and no word heard, kept for the next line: 1",
            "- let go: begun too long ago: 1",
            "- let go for another reason: 1",
            "- waited for a sound to end: 0"):
    assert row in told, f"{row}\n---\n{told}"
print("OK")
