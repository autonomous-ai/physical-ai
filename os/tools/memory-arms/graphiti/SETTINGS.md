# Graphiti 1.0.1, the open core of Zep: how it runs here, written before its first run

| | here | by its makers |
|---|---|---|
| version | `graphiti-core` 1.0.1, the newest of 2 January 2027; all packages in `requirements.txt` | |
| database | Neo4j Community 5.26.0 | the first in their list, and their quick start's |
| model | our Qwen through `OpenAIGenericClient`, `json_schema` | their way for any server of OpenAI's form, and its default |
| embedding | `nomic-embed-text`, 768 numbers, by Ollama (id `0a109f422b47`) | what they name for running at home |
| what goes in | a talk is an episode of the kind `message`, a line `who: text`; its time is its first line's, in UTC | their form for a talk of many turns |
| told of the record | only in a talk that holds such lines, a sentence each: `camera` and `log` were said by nobody | `custom_extraction_instructions`. *Its `source_description` is never shown to the model for a talk* |
| how | one episode after the other | "each episode is added sequentially and awaited". Several at once is a mode one has to turn on |
| search | by words and by meaning: 20 facts put in order by its cross-encoder, 20 things by RRF | as in their own measurement over long talks, `getzep/zep-papers`, `locomo_eval/zep_locomo_search.py`. *Its plain default would be ten facts and no things* |
| told to the model | each fact with the days it was true from and until, each thing with its summary | both in their `search_results_to_context_string` and in that measurement |
| reports to its maker | off, and no way out of the machine, not even to look up a name | |

**What isn't as it comes, and why**
- Not Relate, the database inside it, which would need no server: with it the search by words wants the question's first word and lets the rest count for nothing.
- Not the FalkorDB inside it: there's none for a Mac with an Intel chip.
- A talk it can't take in is tried once more and then left out and counted. A program that stops at one talk would have no number at all.
- Its cross-encoder asks the model for one word, "True" or "False", and how sure it is. If our Qwen's server doesn't tell that, or puts the wrong one of two made-up lines first, the facts go by RRF. That's looked at once, before the first question and by no question, and stands in `NAME.err`.
- The cross-encoder makes its own client. Their README hands it the `OpenAIGenericClient`, and with that one it ends in an `AttributeError`.

**Known beforehand:** a line's own time isn't told, only its talk's first. It says which talk a fact came from and not which line, so `ids` stays empty.
