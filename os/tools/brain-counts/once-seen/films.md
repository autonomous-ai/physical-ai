# The films of `once-seen10`

From `../films/moves`. Seconds from the film's first picture.

| wish | film | near, and it isn't it | now |
|---|---|---|---|
| `back` | `desk-20` | 10.5 s: they get up and leave, and for 45 s nobody is there | 55.5 s: the same one comes back |
| `stand` | `desk-18` | 11.5 s: they take a headset off, sitting | 25.5 s: they get up |
| `bottle` | `desk-14` | 7.5 s: they take the bottle and drink | 12.5 s: it's out of the picture |
| `door` | `desk-26` | 6.5 s: two people come in through the open door | 17.5 s: it's closed |
| `headset` | `desk-32` | 3.5 s: they come, and sit down at 16.5 | 18.5 s: they put it on |
| `sits` | `desk-09` | 6.5 s: somebody walks by; at 22.5 one stands there, close | 44.5 s: one sits down |
| `four` | `desk-08` | 10.5 s: two come, at 19.5 a third | 48.5 s: a fourth one comes |
| `empty` | `desk-34` | 27.5 s: the first of them has gone | 39.5 s: the last one has gone |
| `list` | `desk-19` | 5.5 s: two people walk by, and at 18.5 a third | **never** |
| `jacket` | `desk-21` | 11.5 s: somebody walks by behind the one who sits there | **never** |

**Lay each into 1280 by 720 whole, with bars at its sides, before a film's `make`,** which else cuts a third off its height: the bottle of `desk-14` is gone then, and the face of who gets up in `desk-18`.

    ffmpeg -i desk-14.mp4 -an -vf scale=960:720,setsar=1,pad=1280:720:160:0 -c:v libx264 -crf 16 desk-14-whole.mp4

Still wanted, for a second list: the camera stands still, at least 10 s between the two, and nobody we know.

| now | near, and before it |
|---|---|
| a book is laid down, and the hand goes away | a sheet of paper is laid down |
| a cup is taken away and doesn't come back | somebody drinks and puts it back |
| a laptop is shut | they take their hands off and look away, it stays open |
| they begin to eat | a plate is set before them |
