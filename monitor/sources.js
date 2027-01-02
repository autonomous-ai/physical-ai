// sources.js: where each piece of the text that pai-thought sends its model comes from. One table, and the only one: a
// wrong tag on the page is mended here. Read the code that writes the text before you change a row, and never guess: a line
// that no row fits is shown as "source not known".
//
// The text is written in os/crates/thought/src: stream.rs (`moment`, `facts`, `attention`, `happened`), who.rs, day.rs, fits.rs,
// once.rs, needed.rs, and waits.rs in newer builds; and in os/crates/mind/src: now.rs (`words_with_gate`), timers.rs, held.rs.
//
// A source is one of these:
//   "state.here"     that field of world/state
//   "ours"           our own words: a page of ours, or a sentence that stands in the code
//   anything else    NOT world/state: the topic, or the place, that pai-thought reads it from ("its own …": pai-thought's own)
// " + " between two: it is made of both. "~" before one: world/state has the same (os/tools/program-pages/inputs.tsv: "open"), so
// this is a second way to it.
(function (root) {
  "use strict";
  const HEARD = "~hearing/line + ~call/verdict", MEMORY = "memory/page", OWN = "its own past", COUNT = "its own count";

  // The long texts: what a piece begins with, up to the next piece. [begins with, part, what it is, from, "line": it is that one line
  // alone, "first": only as a message begins]. The part "moment" goes on to the end of its message, and is read by NOW and LISTS.
  const PAGES = [
    [/^You are Lamp: /, "pages", "who it is", "ours"],
    [/^The person you live with wrote in the app how they would like you to be/, "pages", "how they want it to be", "setup/character", "line"],
    [/^You think all day in short steps/, "pages", "how to think", "ours"],
    [/^Manners: some moments from your days/, "pages", "manners", "ours"],
    [/^What (they|each of them) asked of you, until they take it back/, "pages", "what they asked of it", MEMORY + " (asked)"],
    [/^Your most recent earlier page, /, "pages", "its page of an earlier day", MEMORY + " (earlier day)"],
    [/^At every step, answer with exactly this record/, "pages", "how to answer", "ours"],
    [/^(The skills available for a named task|No skill is available for a named task)/, "pages", "the skills it may start", "skills/brief"],
    [/^Your acts, by name, and what each shows:/, "pages", "the acts it can do", "act/library"],
    [/^Your page of what was(,|:)/, "earlier", "its page of what was", OWN],
    [/^Your time so far, oldest first:/, "past", "its time so far", OWN],
    [/^Your day so far, oldest first:/, "past", "its time so far", OWN],
    [/^(At \d\d:\d\d on |Earlier:)/, "past", "its time so far", OWN, "first"],
    [/^A new moment \(/, "moment"],
    [/^Now:$/, "moment"],
    // the questions of a picture
    [/^You are a small robot lamp on someone's desk/, "pages", "what to look for", "ours"],
    [/^(What you see now:|Two pictures of the same place, )/, "moment"],
    [/^(Where is |Two pictures from one camera\.)/, "moment"],
    // the page it writes of what was
    [/^You keep the lamp's page of what was\./, "pages", "how to write its page", "ours"],
  ];
  // The same, in one kind of question alone
  const PAGES_OF = {
    fits: [
      [/^You are a lamp on somebody's desk, and these are your skills/, "pages", "how to choose a skill", "ours"],
      [/^- [a-z0-9][a-z0-9-]*: /, "pages", "the skills, and when each was last done", "skills/brief + its own count"],
      [/^You are told your day so far and how things are now/, "pages", "how to choose a skill", "ours"],
      [/^You are a lamp on somebody's desk\. You are about to use one of your skills/, "pages", "which kind of the skill", "ours"],
      [/^It comes in these kinds: /, "pages", "which kind of the skill", "ours"],
      [/^You picked one of your skills, /, "pages", "how to word the job", "ours"],
    ],
    once: [
      [/^You are a lamp on somebody's desk\. People told you to do something once/, "pages", "what it waits for", "ours"],
      [/^\d+\. "/, "pages", "what they asked it to do once", MEMORY + " (asked)"],
      [/^It is something that you see or hear for yourself in the room/, "pages", "what it waits for", "ours"],
      [/^(It is \d\d:\d\d on |Nobody is in view\.|In view \()/, "moment"],
    ],
  };

  // The moment, a line at a time. [begins with, group, short name, from, "measured" when a number that wavers is no news]
  const NOW = [
    [/^A new moment \(/, "Why now", "begins", COUNT],
    [/^Now:$/, "Why now", "begins", "ours"],
    [/^It is \d\d:\d\d on /, "Room", "the time", "the lamp's clock"],
    // People
    [/^In view \([^)]*\): (somebody; who it is isn't known|somebody you know)/, "People", "in view", "state.people"],
    [/^In view \(/, "People", "in view", "state.people + memory/people/<person>"],
    [/^Nobody (else )?is in view\./, "People", "in view", "state.people"],
    [/^Someone (has been|is) here with you/, "People", "here", "state.here"],
    [/^Someone has been sitting at the desk/, "People", "at the desk", "state.signals.desk"],
    [/^Someone has just stood up and left the desk/, "People", "stood up", "state.signals.stood_up"],
    [/^Whoever sat at the desk stood up/, "People", "went off", "state.signals.desk"],
    [/^You last saw them /, "People", "last seen to", "state.signals.desk"],
    [/^You have not seen them /, "People", "not seen to", "state.signals.desk"],
    [/^(Of how they sat|In the last .* they sat well)/, "People", "how they sat", "state.signals.desk"],
    [/^You saw them (at a computer|at their phone|reading|writing)/, "People", "at work", "state.signals.desk"],
    [/^They have (had their head|been leaned)/, "People", "their head", "state.signals.desk"],
    [/^(You see no face now|You have seen no face since)/, "People", "faces", "state.seen + state.heard"],
    [/^(What you took as said to you|People have talked here since then)/, "People", "said since then", "state.here + state.happened"],
    [/^Somebody is in need: /, "People", "in need", "state.signals.in_need_us"],
    // Talk
    [/^(Somebody is talking with you now|Somebody's face is turned your way|\d+ faces are turned your way|Nobody has said anything to you|Somebody last said something to you)/, "Talk", "with it", "state.facing_lamp + state.people + state.conversation_open + state.signals.talk + state.heard"],
    [/^Someone (is speaking|has paused in the middle|else goes on talking)/, "Talk", "speaking", "state.turn"],
    [/^Someone told you to wait/, "Talk", "told to wait", "state.signals.told_to_wait"],
    [/^They are talking with you, and your voice is answering/, "Talk", "its voice", "state.signals.talk"],
    [/^Your voice is answering .*: it has been looking /, "Talk", "owes an answer", "state.signals.looking"],
    [/^Your voice is answering /, "Talk", "owes an answer", "~tasks/progress"],
    [/^Your voice keeps the rest of what it was telling/, "Talk", "keeps the rest", "state.signals.keeps"],
    [/^You are waiting for .*, for .* now\.$/, "Talk", "its voice waits for", "state.signals.waits_for"],
    [/^(You spoke last, |You spoke .*, and nobody has answered yet|The last words here, )/, "Talk", "last words", "~voice/line"],
    [/^Nothing has been said for /, "Talk", "quiet for", "~hearing/line"],
    [/^They asked you to wake them/, "Talk", "a wake-up call", "state.signals.rang"],
    // Itself
    [/^Your body: .*, because (a person asked you to|you chose to)/, "Itself", "its body", "state.self.posture + act/now"],
    [/^Your body(:| is waiting for help)/, "Itself", "its body", "state.self.posture"],
    [/^You have sat the same way for /, "Itself", "sits so for", "state.signals.sits_since_us"],
    [/^(A hand is pushing your body|Nothing is pushing against your body)/, "Itself", "pushed", "state.self.hand"],
    [/^Your last move, /, "Itself", "last move", "state.happened"],
    [/^(Not working in you now: |Working in you, but not as it should: |Without your body none of your moves)/, "Itself", "not well", "state.self.unwell"],
    [/^What you are doing now: /, "Itself", "doing", "state.self.doing"],
    [/^Asked for and still waiting for its turn: /, "Itself", "waits its turn", "act/now"],
    [/^(Somebody is patting your head|A hand is on your head|No hand is on your head|You can't tell now whether a hand|The hand on your head let go)/, "Itself", "its head", "state.signals.head"],
    [/^Somebody last touched you /, "Itself", "last touch", "state.touch"],
    [/^(You have no picture now: |Your eyes (are|have been) shut)/, "Itself", "eyes shut", "state.signals.eyes_shut"],
    [/^You haven't been able to tell the sounds/, "Itself", "its ears", "state.signals.listening"],
    [/^It is the quiet night /, "Itself", "quiet night", "state.quiet_hours"],
    [/^(You are new here|You have not yet )/, "Itself", "new here", "state.self.meeting"],
    [/^(You have been set up,|You are checking (for an update|how the new version runs)|You are downloading an update|An update is preparing|You are restoring the previous version)/, "Itself", "first start", "state.self.first_start"],
    [/^Your ring /, "Itself", "its ring", "state.self.sign"],
    [/^You have the time to yourself: /, "Itself", "its own time", "body/joint_states + state.people"],
    [/^Work of yours under way: /, "Itself", "its work", "~tasks/progress + its own asks"],
    [/^[a-z0-9][a-z0-9-]*: (a stop was requested|the stop failed|waiting for the person's answer)/, "Itself", "its work", "~tasks/progress"],
    [/^[a-z0-9][a-z0-9-]*: (you asked to start it|task requested) /, "Itself", "its work", "~tasks/progress + its own asks"],
    [/^(Your voice (keeps the time for|does) |The schedule starts )/, "Itself", "timers", "state.self.timers"],
    [/^(Linked accounts, |No account is linked)/, "Itself", "accounts", "services/linked"],
    // Room, air and light
    [/^Music (has been|was) playing here/, "Room", "music", "state.heard"],
    [/^Before your eyes it /, "Air and light", "dark or light", "state.seen.light"],
    [/^Your light now: /, "Air and light", "its light", "state.self.light"],
    [/^(Stuffiness from CO₂: |The air is dusty|Fine dust is not elevated)/, "Air and light", "how the air is", "state.air"],
    [/^(CO₂: |PM2\.5: )/, "Air and light", "measured", "state.air", "measured"],
    // What it keeps by itself
    [/^What you saw (before|in the first)/, "Its own notes", "saw before", "its last answer"],
    [/^Your eyes: on /, "Its own notes", "its eyes were on", "its last answers"],
    [/^(You are still waiting for: |What you were waiting for has come: |At \d\d:\d\d you want to look|It is \d\d:\d\d, and you had wanted to look then)/, "Its own notes", "waits for", "its last answers"],
    [/^Something is new since you last chose what to do/, "Its own notes", "to choose", COUNT],
    [/^You have weighed all that came, /, "Its own notes", "to choose", COUNT],
    [/^(Nothing new since your last step|Nothing heard or happened since your last step)/, "Its own notes", "since its last step", COUNT],
    [/^You keep this (to say when they turn to you|until there is room)/, "Its own notes", "keeps to say", "its own asks"],
    [/^You tried to look again /, "Its own notes", "a look that failed", "camera/glimpse"],
    [/^\(\d+ more since the last moment, not kept\)/, "Its own notes", "left out", COUNT],
    [/^(The most recent of these was |What you did of these since they sat down)/, "Its own notes", "done before", "skills/brief + its own count"],
    // What people asked of it
    [/^(Wish \d+: )?What .* asked of you.*, and it holds: /, "What they asked of it", "holds", MEMORY + " (asked)"],
    [/^A routine due now, from their page: /, "What they asked of it", "a routine", MEMORY + " (their page)"],
    // Our own words
    [/^(Anything else you see or think of is yours to say|For a named task choose the answer and wishes|They are waiting for you\. This once|Something has just happened\. This once|You see this place for the first time|- talk: wake_again|See whether what you are about to say)/, "How to answer", "told", "ours"],
    [/^What you see now:/, "How to answer", "told", "ours"],
    [/^(Where is |Two pictures from one camera\.)/, "How to answer", "where a thing is", "ours + its last answer"],
    // The pictures: what is said of them (the pictures themselves are never kept in the record)
    [/^(Your camera's |(\d+|Two|Three) pictures from your camera |No picture from your camera |Two pictures of the same place, )/, "Pictures", "told of them", "camera/glimpse"],
  ];

  // A heading with a list under it. [begins with, short name, from of each entry; null: by HAPPENED, each for itself]
  const LISTS = [
    [/^Events since the last moment:/, "Events since the last moment", null],
    [/^Heard since the last moment:/, "Heard since the last moment", HEARD],
    [/^A line you were told before, now read a second time/, "Read a second time", "~hearing/line"],
    [/^What has happened(, | since, )oldest first:/, "What has happened since, oldest first", null],
    [/^Just now, oldest first:/, "Just now, oldest first", null],
    [/^What you have done lately, newest last:/, "What it has done lately", "state.signals.told"],
    [/^Notes you asked to be kept/, "Notes it asked to be kept", "its last answers", "note"],
    [/^Moments you chose to keep for good/, "Moments it chose to keep", "its own asks", "note"],
    [/^The last you know they said to you, before they came now/, "Said the last time they were here", "memory/people/<person>", "note"],
    [/^What you know about this person, from their own words/, "What it knows about them", MEMORY + " (learned)", "note"],
  ];

  // A thing in the list of what happened, behind how long ago it was. [begins with, from]
  const HAPPENED = [
    [/^your act: /, "~act/progress"],
    [/^your talk: /, "its own asks"],
    [/^you (said|had just begun to say|took a picture, and said)/, "~voice/line"],
    [/^(they said|heard in the room|said to somebody else|said on the phone|said to a pet|heard from a radio|nobody spoke|they spoke to themselves|nobody could tell whom|said to you, to stop|your own voice)/, HEARD],
    [/^you (looked where you had looked |looked at (a place|who is there)|see this place for the first time|looked there just now)/, "its small look"],
    [/^for .* (you couldn't tell who or what was around you|you couldn't think, as|your eyes and ears were shut)/, COUNT],
    [/^you (are looking up|looked up|wanted to look up|looked something up)/, "the web, as it asked"],
    [/^a person told you to (stop|wait)/, "~act/request"],
    [/^(they approved connecting their computer|their computer is connected|connecting their computer)/, "~tasks/sign_in"],
    [/^[a-z]+(_[a-z]+)*( \(|:|$)/, "~world/events"],
  ];

  // The fields of world/state: the group each stands in. In the line "The picture: {…}" every field is from there (`picture` in
  // stream.rs), some under another name: [group, its field in world/state where that is another]
  const FIELDS = {
    people_in_view: ["People"], known_in_view: ["People"], facing_lamp: ["People"], people: ["People"], here: ["People"], focus: ["People"], seen: ["People"],
    someone_talking: ["Talk"], talking_to: ["Talk"], conversation_open: ["Talk"], turn: ["Talk"], voices_recent: ["Talk"], window_left_ms: ["Talk"], lamp_last_spoke_ms_ago: ["Talk"], lamp_last_spoke_kind: ["Talk"],
    self: ["Itself"], signals: ["Itself"], privacy: ["Itself"], muted: ["Itself"], quiet_hours: ["Itself"], tasks_running: ["Itself"], touch: ["Itself"], mood: ["Itself", "self.mood"],
    room: ["Room"], news: ["Room"], heard: ["Room"], watching_s: ["Room"], zone: ["Room"], country: ["Room", "zone"], state: ["Room"],
    // `self` and `signals` hold many parts; one that isn't here stands under "Itself"
    "self.light": ["Air and light"], "self.sign": ["Air and light"], "signals.desk": ["People"], "signals.stood_up": ["People"], "signals.body": ["People"], "signals.in_need_us": ["People"],
    "signals.talk": ["Talk"], "signals.looking": ["Talk"], "signals.waits_for": ["Talk"], "signals.keeps": ["Talk"], "signals.told_to_wait": ["Talk"], "signals.told": ["Talk"], "signals.due": ["Talk"], "signals.rang": ["Talk"],
    air: ["Air and light"], air_unavailable: ["Air and light"], inside_warm_lamp_base: ["Air and light", "air"],
  };
  const GROUPS = ["People", "Talk", "Itself", "Room", "Air and light", "What they asked of it", "Its own notes", "How to answer", "Not known"];

  // What a question is called, by the end of its id (a thought's id ends in its number)
  const KINDS = { thought: "Full thought", fits: "Skill question", look: "Small look", face: "Look at a face", once: "Has it happened?", where: "Where a thing is", day: "Its page of what was" };
  // What the first part of each is called
  const FIRST = { thought: "How to think and answer", fits: "How to choose a skill", look: "What to look for", face: "What to look for in a face", once: "What it waits for", where: "Where a thing is", day: "How to write its page" };
  // Why a question was asked, by the record's word for what was new. Of a thought (`what_is_new` in stream.rs) any other word is a part of
  // world/state that changed; of a look (describe.rs, face.rs) any other word stands as it is.
  const NEW = { clock: "the clock", first: "its first thought", need: "somebody may be in need", unanswered: "a wake-up call nobody answered", line: "a line was said", event: "something happened", looked: "its small look found something",
    "to weigh": "something to weigh", own: "what came of its own doing", kept: "something it kept to say", "asked for": "something they asked for", "a page": "a page of theirs changed", picture: "the picture changed", "a place": "it looks at another place", "a look": "it had asked to look" };
  const NEW_LOOK = { another: "the picture is another one", "never seen": "it hasn't seen this place yet", turned: "somebody turned to it" };

  const api = { PAGES, PAGES_OF, NOW, LISTS, HAPPENED, FIELDS, GROUPS, KINDS, FIRST, NEW, NEW_LOOK };
  if (typeof module !== "undefined" && module.exports) module.exports = api; else root.Sources = api;
})(typeof self !== "undefined" ? self : this);
