# Sing

"Hey Lamp, sing me a song" and the lamp sings, in a sung voice of its own, through its speaker. English only.

| Asked | What it does |
|---|---|
| "sing me a song" | one of its songs, picked at random |
| "sing Jingle Bells", "sing Brother John" | that song, by its title or another name it goes by |
| "sing the chorus of Jingle Bells", "the first two lines of Twinkle Twinkle" | that part alone; a song with no chorus says so |
| "make up a song about my cat", "sing about David" | a short song the model writes on that theme; the tune is made here |
| a song it doesn't have, "sing Amazing Grace" | it asks MusicBrainz first (`names.py`, at most 1.5 s, one request a second, a named client) for the work the name means: its title as written and the latest of its writers' dates (a tune of 1893 with words of 1955 counts as 1955). A work dated 1930 or later (and no traditional song of that name) is not fetched: it says it can't sing that one and offers to make up a song on its theme. Then it looks the song up by that title, else by the name as said, in free sources, four lanes at once, each a tune with English words one syllable a note: English Wikipedia (`wiki.py`, an article's LilyPond `<score>`, taken only when the latest year the article gives the song (its infobox's dates, a category such as "1893 songs") is before 1930, or, with no year there, a sign of age: a category of traditional or nursery songs or of the public domain (a people's folk songs alone are no sign: such songs were still written after 1930), one of a century before the 20th, or MusicBrainz's date before 1930; what a song is about or who it is for, "Songs about loneliness", children's songs, hymns or carols, is no sign of age), then Wikisource and the Wikibooks songbooks, English and German (`sources.sister`, a page with a `<score>` with words; a Wikibooks page only when it shows the song old in the same way, or traditional with no later year); the English article's other editions (`wiki.others`: Simple English, French, Japanese, German... at most 4, a score there with English words); the Open Hymnal Project (`sources.hymnal`, a public-domain hymn's ABC file, read by `abc.py`); John Chambers' ABC collection (`sources.jc`, trillian.mit.edu/~jc/music/abc/, a song file with words found by name in its folders' listings, taken when its writers' (C:) latest year is before 1930, or with no year when MusicBrainz or its C:/O: lines show it traditional). The first song found is taken only if its words carry the name asked (a 1919 "Jingle Bells" of "Santa Claus is coming soon" is left). Tried on 20 popular old songs, 30 Dec: 17 found (not Deck the Halls, Swing Low, Home on the Range: no free source with words under the tune found; Jingle Bells is its own). CPDL, Hymnary.org, folkinfo.org, tunearch.org and musicaviva.com are not used: a bot check; abcnotation.com didn't answer. The whole lookup takes about 9 s at most. It is never a silence: the talk says it is looking ("Let me find that one"), then the app says where it is, once each, as it happens: as the free sources are asked ("Looking through my old songbooks for …"), when the first of them comes back without it ("Not there… still looking."), and once found ("Found it! Let me take a breath.", said while the server readies the song). A stop ends the search too: no stage is sent after it, though a line already sent may still be said. Found songs are kept (see Songs). Not found: it says so, and offers to make one up |
| a touch on the head, "stop" | it stops at once, while it still looks the song up too (looking up, queueing and singing are one task a stop ends whole), and the lines not yet sung are cancelled at the server. The lamp's own stop cuts the line that plays; the app reads that line's end (`done` of its `sound`: `cut_short` or `dropped`) and ends the song rather than starting the next line |
| another song asked for while one is still being found or queued | it sings the newest one asked: the one before is not sung, and if the server had queued it already, it is cancelled there |

## How it works

An app (`docs/apps.md`) with three tools for the model (`tools.json`): `sing` (a song's name and a part), `sing_own`
(up to four lines of words the model wrote, a tune made for them by `compose`: one note a syllable, C major's five-note
scale, a line that rises and falls and ends long) and `stop_singing`.

The song is queued at the singing server whole. Its stream is cut into one clip per line at the exact sample each line
ends (the sung voice keeps exact time), each clip is levelled to the lamp's cap for a file sound
(`pai_msgs::OwnSound::DBFS`, -20 dBFS RMS over 10 ms, peak -12 dBFS), kept on the lamp with `sound.upload` and played
with `sound` while the next line arrives. Tried on a test lamp: the first sound 2.5 s after the call, songs of 14 to
32 s sung whole.

**Not yet:** the relay's key for a lamp at home (see "Where it sings"); the key comes from the unit's environment,
never from this repository. A sung clip is quieter than the lamp's speech under that
cap (asked of its owner, #13196).

## Songs

`src/sing/songs/*.json`, all public domain, written as scores (`songs_gen.py` writes them from a short form):
Twinkle Twinkle Little Star, Row Row Row Your Boat, Happy Birthday, Mary Had a Little Lamb, Jingle Bells (its chorus)
and Are You Sleeping. A line may say `"part": "chorus"`. Songs the owner has the rights to can be put on the lamp
alone, in `/var/lib/pai-apps/sing/mine/` (`SING_MINE`), as the same JSON; they never go in this repository.
Songs found on Wikipedia are kept through restarts as the same JSON (with the names they were asked by, `also`) in
`found/` under the unit's own state folder, which systemd names in `STATE_DIRECTORY` (`StateDirectory=paiapp-sing`,
`/var/lib/paiapp-sing`, deleted when the app is removed): the newest 200. Without that variable, or when it can't be
written, they are kept only while it runs.

## Where it sings

`SING_ROUTE=relay` (the default): the Autonomous AI relay's singing (`SING_RELAY_API`, `SING_RELAY_KEY`, the lamp's own key). `SING_ROUTE=direct`: the singing server itself (`SING_API`, `SING_KEY`), as first tried. `SING_VOICE` names the voice, else the first listed; `SING_STEPS` (32) and `SING_TRANSPOSE` (the server fits the key) tune it.

## Put it on a test lamp

```sh
python3 sdk/apps/sing/pack.py /tmp/sing-app.tgz
```

Its tests (no network; a stand-in lamp, look-up and server): `python3 -I -m unittest discover -s sdk/apps/sing/tests`.

Install it as a Store app is installed (`/opt/pai/apps/sing/<version>/`, its `lamp-apps.json`), with an `entry.env`
of mode 0600 on the lamp holding `ENTRY=sing.app` and `SING_RELAY_KEY` (and `SING_RELAY_API` when not the
default), or `SING_ROUTE=direct` with `SING_API` and `SING_KEY`; `SING_VOICE` if wanted. Then start
`pai-app-net@sing`. Write the undo in the lamp's notes.
