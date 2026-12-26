# same-words-count

Whether the talk's real model says the same words again to the same line, and whether it still calls the right function,
at each of some temperatures (`REPLY_TEMPERATURE` in `os/crates/mind/src/model.rs`).

`cases.json` has 10 everyday lines, each asked five times, and 20 that need a function, each asked three times. An answer
is another one when a person hears other words: marks, capitals and punctuation don't count. A function is right when
every call is one of those wanted, with their settings.

1. **Make the requests,** from the tree to be counted. No model and no key:

       cd os
       export SAME_WORDS_ASKS=/some/new/file.jsonl
       cargo test -p pai-mind --test program requests_for_the_same_words -- --ignored

2. **Send them,** with the model and base the lamp's door names:

       python3 -I os/tools/same-words-count/count.py "$SAME_WORDS_ASKS" --base URL --key-file FILE --model NAME --out FILE

It sends 330 asks for three temperatures, six at a time. `count-test.py` checks it on loopback.

The moment in the requests is a bare one: nobody known, no world view, and the 17 functions that need no other program.
