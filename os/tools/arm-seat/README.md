# A protective seat while the room or voice is busy

Run these ignored tests on the count branch from `os/`. The second test replays the reports that the first one wrote to a temporary directory.

```sh
export SEAT_COUNT="$(mktemp -d)"
cargo test --locked -p pai-body --lib count_virtual_seats -- --ignored --nocapture &&
cargo test --locked -p pai-mind --lib count_seats_heard -- --ignored --nocapture
```

Each recovery runs ten times. The second overload starts at successive seconds from 80 to 89. The body runs its guard against in-memory motors and a virtual clock and records the actual `body/now` changes and heartbeats in `body.json`. For heat the arm either stands on cooling or has automatic recovery disabled and waits for a head-pad hold. For strain it waits for a hold. Every run must return to full height.

The second test feeds the reports through World, then supplies the listener and the competing voice turn. In half the runs the room starts empty. In the other half a prior talk holds the voice in `pai_act::turns::Turns`. After three reports somebody is present and the voice is free. The first grant expires with no words played. The next must tell the cause, joint and remedy to the wording model. A completed outcome must prevent another telling through every remaining report.

Mind and the turn scheduler run in process. The model and voice are test doubles, and the expiry and completion are injected. This tests delivery decisions. It cannot establish acoustic quality or whether a person understood the result.
