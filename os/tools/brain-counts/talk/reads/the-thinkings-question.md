# The thinking's whole question, taken apart

By a reader, 27 December. By reading; sizes are measured where the text is fixed and estimated where it changes.

`first/build-2000` · `3e8d72e1c5`

**The lamp is taught to find something interesting every two seconds, to write down what it wants to ask about, and to read that desire again before it sees the next moment.** There is much less in the question about when an interest has run its course, when somebody else has the next word, or when something has already been taken care of.

Three findings stand out.

1. The opening contains **49 stories about what the lamp did**, followed by three complete demonstrations of thinking. One of those stories is about seeing a small red box and immediately asking what is inside.
2. The lamp’s most recent private note is deliberately placed in a separate message immediately before the present moment. It can keep an idea alive indefinitely by writing it again.
3. The programs know considerably more about who owns a conversation and a timer than the thinking is told. In both cases an important distinction is lost when the fact becomes words.

## 1. What one step costs

I followed the ordinary awake step through the product service, `main.rs`, `stream.rs`, and the request construction. The installed program is `pai-thought`. It uses the built-in opening on this commit.

Fixed text is measured directly. Changing text is reconstructed for an afternoon with one known person at the desk, a timer, some previous conversation, a few notes and an available camera. I did not have a recorded request from the 51-minute red-bag incident.

| Part | Characters per step | At 30 steps a minute |
|---|---:|---:|
| Four fixed instruction files | 16,751 | 502,530 |
| Library of acts and its heading | ~5,475 | ~164,250 |
| Wishes, yesterday and available skills | ~1,430 | ~42,900 |
| Summary of the earlier day | ~780 | ~23,400 |
| Recent history and newest note | ~1,975 | ~59,250 |
| The present moment | ~3,020 | ~90,600 |
| **Ordinary reconstructed step** | **~29,430** | **~883,000** |
| **Proposed step** | **~13,850** | **~415,500** |

At that rate the existing question sends approximately **53 million characters an hour**, before pictures, answers, summaries or other model requests. About **83%** of this example is the system message alone.

These are input volumes. Actual cost depends on the tokenizer, image processing and provider cache hits. Two seconds is the observed cadence. The program starts another step as soon as the previous one finishes successfully and the other conditions allow it, at `stream.rs:4411–30`.

## 2. The opening, in the order it is sent

The default files are assembled at `stream.rs:91–98`. Setup, skills, acts and the day are added at `main.rs:174–206,931–38` and `day.rs:204–16`.

In the tables, **L** means look or move, **B** light, **S** sound, **R** a remark, **J** a job, **N** doing nothing. Sound includes audible acts and speech. There is no separate general-purpose `sound` instruction in the step’s action vocabulary.

| # | Part and source | Chars | Deeds | Also told where | Kind and what its form teaches |
|---:|---|---:|---|---|---|
| 1 | `character.md:1–3` | 994 | All | Steps, manners, record | Identity and examples. A curious child who wants to investigate. All four examples of ordinary speech are questions. |
| 2 | Personal character from setup, `main.rs:174–82` | 0–500 | All | Wishes | Instruction. Inserted immediately beside its identity. The right place for an enduring preference about manner. |
| 3 | `steps.md:1` | 763 | All | Manners, action selection | Instruction. Each step starts by imagining what a curious child would do. Even an uneventful room is an invitation to find another thing. |
| 4 | `steps.md:2` | 184 | L, B, N | Current body and event reports | Fact and instruction. Its reflexes already responded to a name, arrival or touch. Useful protection against responding twice. |
| 5 | Fifteen moments alone, `manners.md:1–17` | 2,169 | L, B, J, N | Steps, attending, notes | Examples. Explore, lean, stretch, change the light, search, save a question. Several examples also teach staying still. |
| 6 | Nine moments the lamp starts with somebody there, `manners.md:18–27` | 1,260 | L, B, S, R | Character, record examples | Examples. A photograph, red box, tired face, bag, arrival or music becomes something to say or ask. |
| 7 | Fourteen moments the person starts, `manners.md:28–42` | 2,103 | L, B, R, N | Listening, talk, current voice | Examples. The voice answers while the thinking moves. Also teaches finding a new question inside a finished exchange. |
| 8 | Four lessons from people’s reactions, `manners.md:43–47` | 695 | R, N | History, learning, notes | Examples. Useful demonstrations of a long answer, an interruption and somebody leaving. |
| 9 | Seven moments of restraint, `manners.md:48–55` | 998 | N, L | Steps, people, attention | Examples. Recognising work, a telephone call, self-talk and an earlier greeting. These contain some of the most valuable distinctions. |
| 10 | Standing wishes, `day.rs:85–86,130–35`, `msgs/memory_asked.rs:47–50` | ~480 | All | End of current moment | Instructions and facts. The same enduring wish can appear here and again beside the newest circumstances. |
| 11 | Yesterday’s page, `day.rs:136–41` | ~500 | R, J | Summary, learned knowledge, earlier conversation | Earlier prose. Yesterday’s interests and interpretations are present even on an unrelated step. |
| 12 | Record form, seeing, listening, people, `record.md:1–4` | 657 | All | World picture, call verdict, people | Instruction. Requires the lamp to decide again whether speech was for it and whether people seem open. Other programs already give much of that evidence. |
| 13 | Mood, `record.md:5` | 731 | L, B, S, R, N | Character, manners, body | Instruction and examples. Eleven named emotions, calm and intensity. Encourages explaining a feeling even when little has changed, though `still` is available. |
| 14 | Awareness, thought, attending, habits, selection, learning, `record.md:6–11` | 604 | All | Current moment, summary, eyes, routines | Required output fields. The same object may become what it sees, what it wonders about, what it attends to and what it chooses to do. |
| 15 | `my notes`, `record.md:12` | 323 | All | Last-step message, ten-minute notes | Instruction. Explicitly says to retain the thing it is most curious about and to write it again if it should last. |
| 16 | Action grammar and no action, `record.md:13–17` | 321 | All | Record parser | Protocol. Necessary labels and limits, including the useful `actions: none`. |
| 17 | Act, look and light, `record.md:18–20` | 918 | L, B | Act catalogue, attention, body | Instruction and examples. Explains looking with attention versus turning, posture, light and duration. |
| 18 | Talk and waiting for somebody to turn, `record.md:21–22` | 976 | R, N | Manners, conversation, speech pending | Instruction. The voice owns answers. The thinking may initiate something else or save it for later. The boundary between those is the difficult part. |
| 19 | Task, note and timer, `record.md:23–25` | 552 | J, R | Skills, yesterday, timer facts | Instruction and example. The timer example makes creating a timer available even though another paragraph tells it the voice owns requested timers. |
| 20 | Search and combining actions, `record.md:26–27` | 800 | J, R, L, B | Character, manners, search results | Instruction. Search privacy, date and place are valuable. The final example combines a lean, warmth and a question. |
| 21 | Whole record for a photograph, `record.md:28–44` | 600 | L, B, R | Manners 19, action grammar | Example. Four actions from one new object. A particularly strong demonstration of turning visual novelty into a question. |
| 22 | Whole record for bad news, `record.md:45–60` | 568 | L, B, N | Manners 35–36 | Example. A good demonstration of the voice speaking while the thinking limits itself to body and light. |
| 23 | Whole record for a cable, `record.md:61–73` | 532 | L, N | Steps, attention, notes | Example. The lamp takes no action but keeps its interest alive, already intending to investigate further. |
| 24 | Available named skills, `main.rs:256–85` | ~450 | J | Task grammar, separate skill selection question | Catalogue. Teaches a second route for selecting jobs, with exact skill names. |
| 25 | Act catalogue, `main.rs:200–06`, `mind/library.rs:77–80` | ~5,475 | L, B, S | Manners and action examples | Catalogue. Approximately 58 names and descriptions using the supplied act sources. The complete repertoire is presented even when the lamp is watching somebody work. |
| 26 | Earlier day summary, `stream.rs:1204–09,1296–1300` | ~780 | All | Yesterday, retained notes, recent history | The model’s own earlier account. Given the authority of the system message. A mistaken interpretation can become a premise for later decisions. |

Two details are worth separating from the documentation.

- `body.md` is used by Talk. It is absent from this default thinking opening.
- The owner’s entire profile is absent too. `day.rs:267–83` extracts routines from the owner page. The opening gets the standing wishes and yesterday’s text. The person details arrive elsewhere.

## 3. The conversation before the new moment

`stream.rs:1307–41` constructs one system message, up to two historical user messages, and the newest user message. There are no previous assistant-role records and no array of callable functions on this ordinary request. The actions are specified in prose and parsed from the answer.

| # | Part and source | Chars | Deeds | Repetition and what it teaches |
|---:|---|---:|---|---|
| 27 | Earlier moments, `stream.rs:1311–16,2653–70` | ~1,800 | All | A user message headed “Your time so far”. Events are given chronologically, including previous speech and outcomes. |
| 28 | Previous heard words, `stream.rs:2574–88` | Included above | R, N | The same line may have appeared in the world, in the original hearing message, and subsequently in this account. |
| 29 | Previous lamp speech, `stream.rs:2589–2608` | Included above | R, N | Actual words are quoted, including the distinction between heard and unheard words after a cut. The route by which those words were spoken is weaker here. |
| 30 | What its acts came to, `stream.rs:1567–79,2609–37` | Included above | L, B, J, N | Useful outcomes. Repeated identical acts may be combined. There is less distinction between a proposed action and what actually succeeded when the whole day is later summarised. |
| 31 | Search findings, `lookup.rs:83–93,113–47`, `stream.rs:2573` | 0–3,000+ | J, R | Up to three results, with title and text each clipped to 500 characters. A single lookup can enlarge many succeeding requests. |
| 32 | Newest historical moment, `stream.rs:1317–23` | ~90 | All | Its own separate user message. This gives the immediate past additional prominence. |
| 33 | **“Your notes from your last step”**, `stream.rs:1318–22` | ~85 | All | The model’s own private words, in the user role, directly before the new moment. This is the most important repetition in the request. |

The complete previous answers are stored, even though the ordinary step receives only the historical facts and latest note.

When the history exceeds 24,000 combined bytes of event descriptions **and stored answers**, with more than four entries, `stream.rs:4457–94` asks for a summary. The summary receives both the facts and all the old model records at `1381–99`. Its instruction asks for at most 150 words. Four recent exchanges remain.

This creates two paths by which thoughts become future input.

| Path | What survives |
|---|---|
| The next step | Whatever the previous step chose to write in `my notes`. |
| The next part of the day | Whatever the summarising model extracted from earlier complete records, including their thoughts, proposed actions and interpretations. |

There is a real distinction between “I want to ask about the bag” and “I asked about the bag and received no answer”. The summary needs the latter as an established event.

## 4. The newest moment, in order

The main construction is `stream.rs:2819–2991`. `begin()` adds the handover and wake-up information after it.

| # | Part and source | Typical chars | Deeds | Kind, overlap and effect |
|---:|---|---:|---|---|
| 34 | Reason for the step and local time, `2819–23` | 55 | All | Fact. Clock versus change, with date and time. |
| 35 | Routine due, `2824–26`, `day.rs:182–99` | 0–150 | J, R | Fact. The same routine can stand here throughout its due interval. Include what has already been done for this occurrence. |
| 36 | “The picture”, `2827,4921–90` | ~800 | All | Filtered world JSON. People, direction, conversation, room, touch, air, senses, news and mood. Several are rendered again below. |
| 37 | Who is in view, `who.rs:20–78` | ~110 | L, R, N | Current identity, duration, absence and photo consent. Repeats people and presence from the JSON. |
| 38 | Conversation before this visit, `who.rs:71–77`, `mind/remembered.rs:176–95` | ~200 | Cues for R | When one person is present, both sides of the previous conversation can be repeated at every step of their visit. |
| 39 | Learned personal facts, `people.rs:218–25,247–72`, `main.rs:1547–50` | ~230 | R, J | Current learned knowledge. Refreshed on changes, then sent again on every step. |
| 40 | Presence, desk, posture, movement, speech, faults and waiting acts, `stream.rs:2832–34`, `mind/now.rs:263–483` | ~380 | All | Facts. Much more interpretable than raw JSON. Includes person speaking or pausing and an explicit instruction to wait if one was given. |
| 41 | Work under way, `stream.rs:2430–77,2835` | 0–350 | J, N | Facts. Distinguishes its own request, somebody’s job and something not begun. Also appears in the skill-selection question. |
| 42 | Somebody in need, `891–95,2836` | Usually 0 | All | Urgent fact and guidance. Keep beside the decision. |
| 43 | Voice currently answering, `150–75,2837–39` | 0–650 | R, N | Quotes the question and progress of the spoken answer. Strong evidence that the person already has an answer coming. |
| 44 | Outstanding searches, jobs, questions and promises, `295–349,3064–73` | 0–500 | J, R, N | Facts. Followed by an instruction that anything else the lamp thinks of is available to say. That can work against restraint. |
| 45 | What the lamp waits to hear, `3074–80` | 0–150 | R, N | Fact. Important protection for a game or a question awaiting an answer. It depends on a separate judgment finishing. |
| 46 | Timers and reminders, `367–81,3081`, `mind/timers.rs:39–74` | ~85 | R, N | Facts and speech ownership. Countdown expressed in words. Due items lose their individual identity here. |
| 47 | What the eyes attend to and previous targets, `2170–83,3082–87` | ~180 | L, N | The lamp’s selected targets and durations. Up to twelve earlier targets. An inferred object name is repeated here. |
| 48 | New events, `2841–44` | 0–500 | All | Facts. Some are repeated in the subsequent history. |
| 49 | New hearing and whether addressed, `1943–92,2845–48` | 0–500 | R, N | May include `called`, the reason and `voice_answers`. The record still asks Think to make its own “for me” judgment. |
| 50 | A corrected transcription, `2849–53` | Usually 0 | R, N | New evidence. Keep the correction tied to the original line. |
| 51 | Camera age and previous sight, `2854–79` | ~130 | L, R | Fact plus its own earlier description. The model receives its prior interpretation immediately before judging the new picture. |
| 52 | Lost observations, nothing new and duration of silence, `2880–2932` | ~90 | N | Facts. Silence becomes something conspicuous that the instruction to be curious can tempt it to remedy. |
| 53 | Who spoke last and whether anybody answered, `2735–54,2933–48` | ~60 | R, N | Facts. Useful, but leaves the reason for waiting implicit. A last remark may be a question, a completed answer or an announcement. |
| 54 | Notes kept during the last ten minutes, `2950–60,3951–57,4310–20` | ~140 | R, J | Its own earlier `note` actions. Twelve retained, up to 300 characters each. These are separate from the immediate `my notes`. |
| 55 | Moments selected to keep for good, `2962–67`, `moment.rs:203–36` | 0–6,000+ | R | Its own account of important events, including picture storage status. Can repeat the preceding note and an event in history. |
| 56 | What happened since, `2886–90,2968–77` | 0–800 | All | Outcomes and pending speech or lookup. Includes information from `not_said_yet` and `not_found_yet`. |
| 57 | What to say when somebody turns, `2978–83` | 0–150 | R, N | A pending intention. The program already holds it and knows when to let it go. The next step can invent another version. |
| 58 | Current standing wishes, `2984–90`, `day.rs:104–22,149–69` | ~200 | All | Some repeat the opening. This version has the current audience, expiration and applicable personal wishes. It is the better version to retain. |
| 59 | Instructions for a named job, `3683–3716`, `handover.rs:19–41,68–71,105–10` | ~360 | J | Instruction and example. Answer format, applicable wishes, privacy. Appended even on a quiet step when named-job choices are enabled. |
| 60 | Unanswered wake-up call, `2797–2815,3717–45` | Usually 0 | R | Special present fact and possible `wake_again` action. This has its own receipt and checks. Preserve the distinction from ordinary timers. |
| 61 | Actual camera pictures, `1278–84,2999–3011,3683–3714` | Separate image cost | L, B, R, N | Visual evidence comes last. One picture in a still moment, potentially ten for movement, a change or new speech. |

### The other questions charged to thinking

These files do not belong to every ordinary step. Counting them as part of the opening would overstate its size.

| Other question | Fixed characters | When it goes | Repetition |
|---|---:|---|---|
| `fits.md` | 1,340 | A skill might fit a changed situation | `stream.rs:3428–3508` gives it the summary, day history, people, current facts, wishes and the skills again. |
| `fits-step.md` | 221 | A selected skill needs a particular step | `fits.rs:332–98`. Further decision about an already selected skill. |
| `once.md` | 657 | Something somebody asked for should happen when a condition becomes true | `stream.rs:3289–3335`. Reads much of the same current situation as the ordinary step. |
| `where.md` | 169 | Locating an attended object in a picture | `find.rs:25–41`, `stream.rs:3017–36,4201–36`. The same named object can be located again. |
| `describe.md` | 452 | First separate visual description | `describe.rs:132–65`, also used for a moment worth keeping. |
| `describe-again.md` | 729 | Comparing a new observation with an earlier one | `describe.rs:19,132–65`. A separate stream, eligible every ten seconds. |
| Day summary | ~240 plus earlier records | History grows beyond its bounds | `stream.rs:100–103,1381–99,4457–94`. Re-reads entire older answers. |

The camera also has its own multiplicative cost. `glimpse.rs:17–27,66–95` requests a 320-pixel version and a larger 800-pixel version. `stream.rs:2999–3011` chooses how much to show. A person speaking can make the model receive the whole recent run of pictures even when the room itself is visually unchanged.

## 5. How much is actually new?

For the reconstructed 29,430-character step:

| Material | Per step | How often the underlying fact changes |
|---|---:|---|
| Fixed character, instructions and acts | ~22,226 | Installation or catalogue change |
| Day material, skills and summary | ~2,210 | Page change, new summary, preferences or skills change |
| Previous history | ~1,800 | New event, changed outcome or summary |
| Previous step and private note | ~175 | Every step, though the subject may remain identical |
| Present moment | ~3,020 | Some fields every step, many only on real changes |

**At least three quarters is effectively permanent.** In this reconstruction, roughly 90% is already behind the model before it reaches the current moment.

On an uneventful desk, I would expect the genuinely new written information to be tens to a few hundred characters. That is an estimate from the construction, not a measured difference between two recordings. Most of the apparent change is elapsed time, a new count of similar moments, the newest private note and the age of a previously known fact. The current camera picture may contain substantially more new information.

The existing recording code makes the exact count possible. `day_rows.rs:26–67` records the request’s messages and separates their reusable parts. Compare successive `asked` rows after resolving those parts, measure changed characters by section, and count pictures separately. The raw byte count and actual cache-hit tokens should be reported alongside each other.

### What could be told only when it changes

| Material | When to refresh | What the next ordinary step still needs |
|---|---|---|
| Character and physical repertoire | Installation, setup or catalogue change | Compact identity and permitted action names. |
| Standing wishes | Addition, correction, withdrawal, expiration or audience change | The current applicable list, once. |
| Yesterday and older conversation | Arrival, relevant subject or explicit recollection | Facts that still matter and unfinished matters. |
| Person profile | Identity, audience or learned fact changes | Who is here and what must be respected. |
| Skills | Installation, activation, permission or completion change | Available names and essential capabilities. |
| A particular object | First sight, movement, identification, answer or disappearance | Whether it is new, familiar, discussed or unresolved. |
| Timers | Creation, change, cancellation, becoming due, delivery or failure | The next due item and its present ownership and status. |
| Jobs | Start, progress change, question, end or failure | What remains unfinished and who is doing it. |
| Attention | Target change or loss | Present target, duration and last meaningful change. |
| Speech | Beginning, completion, cut, reply or withdrawal | Who has the next word and what remains open. |
| Visual sequence | Meaningful movement or a request to inspect further | One fresh frame when necessary, retaining the option to examine motion. |

There is an important implementation condition. The model API receives a complete request each time. Sending changes alone requires a retained model session or a reconstructed current state. Otherwise an unchanged instruction silently disappears. A stable, compact prefix also gives the provider a better opportunity to reuse its cache.

## 6. What its last note does to the next one

There are three different things called notes.

| Kind | Lifetime and path |
|---|---|
| `my notes` | Parsed at `record.rs:648,674`. Kept in `Entry` at `stream.rs:1243–59`. Reintroduced in the next question at `1317–23`. |
| `- note: today` | Kept among recent notes at `stream.rs:4310–20`, shown for up to ten minutes at `2950–60`, with a twelve-entry limit. |
| `- note: to keep` | Also handed to the moment keeper at `main.rs:1601–14`. Presented again by `moment.rs:203–36`. |

The most revealing piece is `stream.rs:1347–59`. When the actions are unchanged and nothing new happened, the program combines the consecutive steps. It preserves the count of similar moments and **replaces the old note with the newest note**.

That is a useful compression of time. It does nothing to distinguish an idea renewed by evidence from an idea renewed because the model just read it.

The test at `tests.rs:6393–6408` uses precisely this example, “a red box”. It proves the next request contains the note once and a fresh start clears it. It does not establish that a hundred unchanged steps eventually let the subject rest.

| Step | What could happen with the present form |
|---|---|
| 1 | The lamp sees a red bag. Its note says it wonders what is inside. |
| 2 | The lamp reads that it wonders what is inside. The bag remains visible. The instruction asks what a curious child would do. |
| 3 | It chooses to ask. The spoken result is reported independently of the curiosity. |
| 4 | Its note can still say it wants to know. Nobody answering has left the object unidentified. |
| 5 onward | The same unanswered scientific question about the bag becomes another social opportunity to ask about it. |

The missing fact is that an **unanswered curiosity and an invitation to speak are different things**.

I would give each continuing interest a small record of what established it, what changed, what was already asked, what the person did afterward and what remains unknown. Allow curiosity to continue without requiring another social action.

## 7. The three places where it copies its own mistakes

| Fault | Where it enters and is copied | What the person meets | Smallest change by design |
|---|---|---|---|
| **1. Curiosity becomes a new reason to ask again.** | `manners.md:19–21`, `record.md:12,28–44`, `stream.rs:1317–23,1347–59,2170–83,2868–74,4201–36`. A writing exercise asks it to renew its interest. The preceding sight, current eye target, note and picture can all name the same object. | The same bag becomes interesting seven times. A person working quietly feels obliged to answer a question they already declined by continuing to work. | Keep an interest’s original observation and its social outcome separately. Tell Think whether it has raised this subject with this person and what changed afterward. Rewrite the note only when it adds evidence. |
| **2. An open conversation becomes an open turn for the lamp.** | `world/lib.rs:409–23` keeps `conversation_open` true while listening, thinking, speaking and during the follow-up window. `stream.rs:4924–30` shows that flag. `record.md:3–4` asks Think to judge whether people are open. `stream.rs:2933–48` says nobody has replied. `215,3071–80` explicitly permits another subject beside pending work. | The lamp has asked something. The person is considering it. The lamp takes the continuing conversation and silence as an opportunity to begin something else. | Publish one current conversational fact carrying who has the next word, the outstanding question or offer, the person involved and whether it was answered, withdrawn or interrupted. Render that fact at the end. |
| **3. A timer that the voice has told becomes another thing to say.** | `msgs/schedule.rs:77–85` has the occurrence ID and delivery. `world/signals.rs:264–73` retains them. `stream.rs:367–81` converts the due state into a generic sentence. `main.rs:447–53` omits successful and cut voice outcomes from that event stream. `stream.rs:722–34,2589–2608,2944–46` reduces speech to quoted words and a broad origin. | The lamp hears its own announcement without a reliable association to this occurrence. It can treat the remembered timer as something still worth announcing. | Keep the occurrence and delivery identity through the speech result. Give Think one fact for that occurrence, including who owns it and whether the announcement began, was heard completely, was cut or remains owed. Only the owner retries delivery. |

There are protections already.

- Talk checks repeated remarks in `mind/asked_before.rs:349–415,423–67` and `mind/moment.rs:1588–1618`. The final inconclusive judgment now keeps quiet. The earlier subject check can still return without establishing a match.
- Talk publishes some outstanding questions through `mind/lib.rs:2485–99`, `mind/asked_first.rs:687–714`, and `world/signals.rs:653`. That judgment is asynchronous and applies to selected complete answers.
- Think removes certain actions belonging to the voice at `stream.rs:4710–40,4771–4801`. That requires the action to be associated with a particular heard line. A newly invented remark about an earlier subject can have no such association.
- The ordinary timer path already tells Think the voice will handle it. The problem is maintaining that ownership through completion. A real wake-up call has a stronger design, including the receipt checked at `stream.rs:2797–2815,4132–67`.

These are code-supported failure paths. Establishing which one produced each of the seven real bag questions or a particular duplicate timer requires the corresponding recorded turns.

## 8. How to halve it

| Change | Approximate saving | What could get worse |
|---|---:|---|
| Keep twelve carefully selected manners scenes from the 49 | 5,400 | The lamp could lose some variety. Retain examples spanning curiosity, restraint, empathy, interruption and a silent response. |
| Compress the record instructions and three demonstrations | 3,800 | An unfamiliar output format can hurt parsing. Keep labels, legal values and one complete example. |
| Reduce act descriptions to distinguishing phrases | 3,700 | Similar movements become harder to choose. Preserve their distinct visible meanings. |
| Combine current wishes, earlier memory and personal knowledge | 800 | A correction or private wish could disappear. Preserve applicability and precedence explicitly. |
| Replace repeated history with established facts and unfinished matters | 1,200 | The lamp may lose the thread of a long activity. Retain its initiating event and actual progress. |
| Remove duplicate world renderings and unrelated job instructions | 700 | An unusual state might become harder to recover. Keep unknown states explicit. |
| **Total possible saving** | **~15,600** | |

I would also count the output. The present step requests eleven labelled lines before actions, including `awareness`, `thought`, `action selection`, `learning` and `my notes`. The same observation can be expressed five times in a single answer. Those answers are generated continuously and later re-read for the summary. Reducing that repetition could save more elapsed time than removing another paragraph of the opening.

The comparison should measure attempted remarks as well as spoken remarks. Otherwise a better downstream refusal can conceal a thinking program that continues to make the same mistake every two seconds…
… 1506 more characters: harness show --machine M2 "Mirror replay" --chars 31506
