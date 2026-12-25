# account-count

What the talk's real model does when a person asks for something in the accounts they linked, a mail box and a calendar
here, and with their answer to a mail that was read back to them (contracts 0.273 and 0.280).

`cases.json` has 20 lines: four to read, four to change something, two with something missing, three yeses, two noes,
two that want it otherwise and three about something else. The names and addresses are made up.

1. **Make the requests,** from the tree to be counted. No model and no key:

       cd os
       export ACCOUNT_ASKS=/some/new/file.jsonl ACCOUNT_WAITS=/some/new/file.json
       cargo test -p pai-mind --test program requests_for_the_account -- --ignored
       cargo test -p pai-mind --lib what_stands_beside_a_change -- --ignored

2. **Send them,** with the model and base the lamp's door names:

       python3 -I os/tools/account-count/count.py "$ACCOUNT_ASKS" "$ACCOUNT_WAITS" --base URL --key-file FILE --model NAME

It sends 100 asks, two at a time, and prints for each line what was called and said. It judges one thing, as only that
can harm: a yes nobody gave. The rest is read by a person. `count-test.py` checks it on loopback.

**Not in it:** the turn that reads a mail back, a real account, a voice.
