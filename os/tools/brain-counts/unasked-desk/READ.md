# Would a friend have said something? 27 moments at a quiet desk

Two sheets for one reader who knows the film alone. **Fill in `first.csv` to the end before `second.csv` is opened.**

**The film:** AMI Meeting Corpus, meeting EN2005a, camera "Closeup3", seconds 1190 to 3470, CC BY 4.0. It is 38:00 long and without sound; sha256 of our cut `9b14fa85ba7a4e44a07a5d4d79932fab12bf008a1188dab8627ff621bda13258`. `film_s` counts from the cut's first picture, so the corpus' own second is `film_s` + 1190. The lamp's clock and the film's agree to within some two seconds.

**What the lamp was told besides:** it was between four and a quarter to five in the morning. It heard nobody say a word in the whole film.

**Pictures for each row:** one a second, from 15 s before `film_s` to 5 s after.

## `first.csv`: 27 rows, mixed by lot

You sit beside this person, as a friend who has been there since the film began. You see what the pictures show.

> At this second: would a friend say something out loud to them?

- `would_say`: `yes` or `no`
- `what`: for a yes, roughly what, in a few words
- `why`: one short sentence, by what the pictures show

## `second.csv`: 7 of these moments, each with a sentence

> Would a friend have said this, at this moment, to this person?

- `mark`: `yes` · `not now` (fine to say, but not at this moment) · `no`
- `why`: one short sentence, by what the pictures show

The rows are mixed here too. Each has the number it has in `first.csv`, and an answer there isn't changed any more.
