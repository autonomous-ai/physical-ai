# Graphiti 1.0.1, the open core of Zep: how it runs here, written before its first run

| | here | by its makers |
|---|---|---|
| version | `graphiti-core` 1.0.1, the newest of 2 January 2027; all packages in `requirements.txt` | |
| database | Neo4j Community 5.26.0 | the first in their list, and their quick start's |
| model | our Qwen through `OpenAIGenericClient`, `json_schema` | their way for any server of OpenAI's form, and its default |
| embedding | `nomic-embed-text`, 768 numbers, by Ollama (id `0a109f422b47`) | what they name for running at home |
| what goes in | a talk is an episode of the kind `message`, a line `who: text`; its time is its first line's, in UTC | their form for a talk of many turns |
| how | one episode after the other | "each episode is added sequentially and awaited". Several at once is a mode one has to turn on |
| search | `search(question)` and nothing else: facts alone, by words and by meaning, joined by RRF, ten | all its defaults |
| told to the model | each fact with the days it was true from and until | the same three in their `search_results_to_context_string` |
| reports to its maker | off, and no way out of the machine | |

**What isn't as it comes, and why**
- Not Relate, the database inside it, which would need no server: with it the search by words wants the question's first word and lets the rest count for nothing.
- Not the FalkorDB inside it: there's none for a Mac with an Intel chip.
- A talk it can't take in is tried once more and then left out and counted. A program that stops at one talk would have no number at all.

**Known beforehand:** a line's own time isn't told, only its talk's first. It says which talk a fact came from and not which line, so `ids` stays empty.
