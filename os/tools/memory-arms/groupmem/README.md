# GroupMemBench where the key is

One Mac searches and may ask no model; another one has the key and asks. What goes between them are ids, checksums and the
model's replies. No line, question or answer of the data is in this folder.

The data: [GroupMemBench](https://github.com/UCSB-NLP-Chang/GroupMemBench) by UCSB-NLP-Chang, CC BY 4.0, commit
`461f00c3e8a1a4a3a2ed5814b729014502c4702f`; `../groupmem.py` turns it into a record, and `data.sha256` says whether it came out the same.

```sh
export BENCH_RELAY_FILE=…                      # the relay's file; neither its words nor its path are printed
./run.sh prepare FOLDER                        # public data and Mastra's packages by their lock file; asks no model
./run.sh ours FOLDER                           # then FOLDER/replies-1.jsonl goes back
./run.sh mastra FOLDER                         # then FOLDER/run-*-mastra/found.jsonl go to the judge
```

- `gate.py` lets one call at a time through, from 0:45 to 7:00 in Viet Nam, and none while `FOLDER/STOP` is there. An arm that
  waits is kept waiting. A call the server fails on (429, 5xx) is asked again after 30 s, 40 times at the most.
- Mastra asks for streams. The broker reads each one to its end (`BENCH_WHOLE=1`) and hands on only a whole one; of a broken one Mastra sees nothing and
  the gate asks again. Before, one broken answer threw a whole part away.
- `ONLY="Healthcare Manufacturing" ./run.sh mastra FOLDER` takes only these parts, in this order.
- `ours` and `mastra` can't run at the same time: the second says that the port is taken.
- `ours` goes on where it stopped. Mastra keeps its notes in the running program: a part that broke off begins anew, once; one that is through isn't
  begun again. So let it wait at the gate by day, and don't stop it.
- "Ours" looks twice. `questions-1.jsonl` are the first looks of all questions. The second ones depend on the replies: they
  come as `questions-2.jsonl`, and the same command asks only those.
- `noted.py` is the other half: it stands where the model stands while `../arms/ask_again.py` searches, unchanged, and notes
  what it would have asked. `looks.py` puts each question together again from the data and asks nothing unless every checksum is right.
