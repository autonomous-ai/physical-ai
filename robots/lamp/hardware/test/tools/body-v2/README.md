# The kit's own body v2, for build 21233

A `lamp-body` that holds a v2 arm on its low stand, the head up, and lets the servos go at rest. lampOS's own does both from
23970 on. This one is for lampOS **21233** and no other (`lamp-body.commit`; `install.sh` checks it).

**A factory run puts it on by itself:** `bench/frun.sh ID IP` on a lamp with the v2 arm, whichever its HAT, with nothing to set. The lamp
needs the 21233 card image (release `lamp-v2-image-21233`); which lamps stay on it, and why, is in the kit's README ("Lamp with
a v2 arm"). Its record then says `BODY_V2_STAND=..., held by the kit's own lamp-body`. The run goes on as on any lamp and can
end `PASS`.

**By hand,** on a lamp that has been through its run (a v1 arm is refused, as it can't reach the stand), hands off the arm, in `robots/lamp/hardware/test/bench`:

    PATH=$PWD:$PATH bash ../tools/body-v2/put.sh ID IP on       # or: off (lampOS's own body again), status

Good to know:

- **It stays on when the lamp goes to its customer.** A factory reset keeps it. `off` puts the head to the table again, and
  the reset guard lets no such lamp go to a customer (`tools/lamp-guard.sh`).
- **lampOS's rename takes it over, so it stays on for that too.** The rename knows exactly this drop-in, stand file and binary,
  sets the drop-in aside and writes its stand and `--body v2` into the new `lamp.env` (`migration/host/body_v2.rs`). A HAT v1
  lamp went through that by itself on 24 Dec. So nothing `install.sh` writes is ever changed: one byte of difference, or `off`
  before the rename, and the lamp comes out of it on the v1 stand.
- **A replaced servo, or another v2 arm:** `CALIBRATE=yes bench/frun.sh ID IP`. The run works the stand out again. With a v1 arm
  in it, the run takes this body off.
- **The binary is not in git.** It's an asset of the release `lamp-v2-image-21233`, beside the card image it belongs to
  (`lamp-body-v2-b6ede7c2ec52`). A Mac without it downloads it by itself on its first run, into `~/.factory-lamp/body-v2/`, and
  takes it only when it fits `lamp-body.sha256` (`put.sh file` says where it is). A build elsewhere is another binary, which the rename does not know: copy this one. Its source is
  the branch `hw-first/lamp-body-v2-21233`, on the bench Mac only.
- One agent per lamp. **Never lamp-f76a**: it is with the dev team.
