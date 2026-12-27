# Four voices at a table

From `os/` on a Mac with the five named system voices and the pinned CAM++ file from
`deploy/product/models.json`, run the following at `0ddd8b4381` for the old matcher and at the
branch head for the candidate.

```sh
python3 tools/brain-counts/voices/table.py /path/to/3dspeaker_speech_campplus_sv_en_voxceleb_16k.onnx
```

The Mac renders 70 clips per set to a temporary directory. The example adds 300 ms
of silence and uses the first 1.8 seconds at 16 kHz with the product’s encoder and
`Lately::number`. No room, microphone, identification of people or live timing was tested.
Each table has 58 lines over 45 simulated minutes. The same speakers read the same texts.
The second set changes the text, with the same voices. These are repeated trials on the
same clips, not independent listeners.

In **4**, Daniel and Samantha each have four lines before the other two join.
In **0**, all four take turns from the start. Each cell counts tables passing out of 30
in the file order and 29 independent shuffles of the sentences per speaker.
The first voice given a number owns it. Missing numbers and numbers belonging to others
are misses. A second distinct number of one's own fails the whole table.
Daniel and Samantha need at least 33 of their 34 lines together. The other two
each need 8 of 10 from their third line on.

| Earlier lines each | Last two voices | First set, old → new | Second set, old → new |
|---|---|---|---|
| 4 | Karen, Rishi | 0 → 26 | 0 → 18 |
| 4 | Karen, Moira | 0 → 25 | 0 → 18 |
| 4 | Rishi, Moira | 24 → 30 | 28 → 30 |
| 0 | Karen, Rishi | 0 → 17 | 0 → 8 |
| 0 | Karen, Moira | 0 → 14 | 0 → 8 |
| 0 | Rishi, Moira | 26 → 27 | 27 → 30 |

No second number of a voice’s own in either version. With four earlier lines each,
Daniel and Samantha kept 34/34 throughout. In the file order Karen went from 0/10 to
10/10 in both sets. Across all such orders she got 868/1,200, still short of 80%.
With no earlier lines, her first print can clear the match bar against Samantha’s only
print. There is no uncertain print to support, and the two can stay merged.

On the first set in file order after four earlier lines each, Karen’s first two prints
scored 0.436 and 0.454 against Samantha and 0.668 against one another. The old code
discarded the first and added the second to Samantha. The candidate gives the second
line its own number. The first stays unanswered.
