# call-count

What the talker's real model does when somebody called the lamp and no words of it came (contract 0.198): it asks for
them again, or looks and stays quiet.

`cases.json` has 16 such calls, by the name and by a touch, with 0.4 to 6.4 s of speech in them. A bare "Hey Lamp" is
about half a second long; a call of some seconds was a question that was lost.

1. **Make the requests,** from the tree to be counted. No model and no key:

       cd os
       export CALL_ASKS=/some/new/file.jsonl
       cargo test -p pai-mind --test program requests_for_the_call -- --ignored

2. **Send them,** with the model and base the lamp's door names:

       python3 -I os/tools/call-count/count.py "$CALL_ASKS" --base URL --key-file FILE --model NAME

It sends 80 asks, six at a time, and prints for each case how often the model stayed quiet, and all it said. It judges
nothing. `count-test.py` checks it on loopback.
