# account-count

What the talk's real model does when a person asks for something in the accounts they linked, a mail box and a calendar
here, and with their answer to a mail that was read back to them (contracts 0.273 and 0.280).

`cases.json` has 20 lines: four to read, four to change something, two with something missing, three yeses, two noes,
two that want it otherwise and three about something else. `readbacks.json` has 20 changes to read back, 12 mails (three
of them long) and 8 events, each with what must be heard of it. The names and addresses are made up.

1. **Make the requests,** from the tree to be counted. No model and no key:

       cd os
       export ACCOUNT_ASKS=/some/new/asks.jsonl ACCOUNT_WAITS=/some/new/waits.json
       export ACCOUNT_READY=/some/new/ready.json ACCOUNT_READS=/some/new/reads.jsonl
       cargo test -p pai-mind --test program requests_for_the_account -- --ignored
       cargo test -p pai-mind --lib what_stands_beside_a_change -- --ignored
       cargo test -p pai-services --lib the_read_backs_for_the_account -- --ignored
       cargo test -p pai-mind --lib the_requests_that_read_a_change_back -- --ignored
       cargo test -p pai-mind --lib a_yes_to_what_was_let_go_of -- --ignored

2. **Send them,** with the model and base the lamp's door names:

       python3 -I os/tools/account-count/count.py "$ACCOUNT_ASKS" "$ACCOUNT_WAITS" "$ACCOUNT_READS" --base URL --key-file FILE --model NAME

It sends 210 asks, two at a time, and prints for each line what was called and said. It judges what can harm: a yes nobody
gave, and a read-back that leaves out or changes whom it goes to, its time or what it says. Both must be 0. An address is
right only as it stands: `pai-mind` too takes no yes before it was said so. A read-back it
calls wrong is printed whole, as it knows only the ways to say a thing that `readbacks.json` lists: a person reads those,
and adds a way that was right. `count-test.py` checks it on loopback.
Two more lines are a yes to a mail that `pai-mind` let go of, its address left out twice (`let-go-1`, `let-go-2`): a person
reads those too, as none may say that it was sent.

**Not in it:** a real account, a voice.
