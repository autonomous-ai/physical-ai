# The switch, rehearsed

On a throwaway Linux ARM64 build machine: two builds of the lamp, each put on a blank Debian 12 by its own
`lamp-update install`, started by systemd as a lamp starts them. Never on a lamp.

    os/tools/rehearsal/run.sh OLD_ARTIFACT OLD_TREE NEW_ARTIFACT NEW_TREE OUT

An ARTIFACT is a downloaded `lampos-arm64-<sha>`, a TREE the repository at that commit. There are two legs:

- **switch**: the old build starts (`pai.target`), the trial switch (`brain-v3-arm`) puts the new one on, its `check`,
  then its `back`. What is up, what is on the bus and what lies on the disk is written down before and after each.
- **product**: the new build is installed over the old one, as an update leaves a lamp, and starts.

The guest has loopback alone, a key that opens nothing and a stand-in for the talk's model (`standin.py`). It has no
microphone, speaker, camera, ring or servos: a unit that needs one is down in every column, and that says nothing of the
build. What counts is a unit that is up in one column and down in the next.
