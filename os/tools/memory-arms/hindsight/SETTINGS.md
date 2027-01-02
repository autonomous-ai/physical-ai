# Hindsight 1.4.1, written before its first run in the comparison of 2 January 2027

An Intel Mac without a container. Its makers say how: the slim package with ONNX models, Python 3.13 or older, the database inside
([Intel Macs](https://github.com/vectorize-io/hindsight/blob/v1.4.1/hindsight-docs/docs/developer/installation.md#intel-macs)).

| what | as it runs here | its makers |
|---|---|---|
| version | `hindsight-api-slim` 1.4.1, all 203 packages by checksum (`requirements.txt`) | the newest |
| embedding | `BAAI/bge-small-en-v1.5`, ONNX, first token, no words in front | the default model. Their Intel page takes `multilingual-e5-small` |
| reranking | `hindsight-ai/hs-rerank-1`, ONNX | the default model. Their Intel page takes FlashRank |
| how a talk is given | one document a talk, `[time] who: words` a row, its start as its time | "acceptable"; they prefer JSON, whose roles know only user and assistant, and here many speak |
| `context` | a sentence for each record, below | "always set it" |
| missions | none | advised for one's own field; left out, as no other system gets a hint of what will be asked |
| search | `recall` as it comes: `mid`, all three kinds, 4,096 tokens, the question's own time | default |
| what it makes of it behind (observations) | on, and waited for before a question | default |
| `cryptography` | 48.0.1 | 50 or newer, for which there is no Intel build. It touches no memory; this runs behind the lock |

**`HINDSIGHT_CONTEXT`**

| record | |
|---|---|
| A, a lamp's week | `One week of a desk robot (lamp): what people said near it or to it, what it answered, and what it noticed and did itself (log). Each row: when, who, the words.` |
| B, the outside test | `Messages from a company's work chat. Each row: when, who wrote it / their role / channel / phase / topic, the words.` |
| C | follows once the record is there |

One run each, nothing tried beforehand but the made-up month with `broker.py --stand-in`, which asks no model.

    ./fetch.sh FOLDER
    HINDSIGHT=FOLDER/venv/bin/hindsight-api HINDSIGHT_MODELS=FOLDER/models SANDBOX=../groupmem/shut.sb \
      BENCH_MODEL_URL=http://127.0.0.1:PORT/hindsight/v1 python3 -B ../bench.py RECORD OUT -- python3 -B ../arms/hindsight.py
