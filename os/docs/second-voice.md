# The second voice route

> The updater `lamp-update` keeps its original program name, paths and settings.

`crates/voice/src/second_config.rs`, `crates/voice/src/second_provider.rs`
and `second_provider/{net,services,worker}.rs`; the switch in
`crates/voice/src/coordinator/second.rs`. Issue
[#754](https://github.com/autonomous-ai/physical-ai/issues/754). Status on
2026-10-15: host tests, the switch included, and four played runs on
lamp-52e6 with Gemini made unreachable (the last kept in
[verification](verification/754-lamp-52e6-20261015/README.md)): the
second route answered eight of eight questions there. A switch mid-line and
Gemini's return have run on the host only.

## `pai-mind` answers (#10529)

The voice hears and speaks; it has no chat of its own for what is said to the
lamp or typed on it. (Texts from the app, `PAI_MESSAGES`, off in the product,
still have theirs: [messages.md](messages.md).) Every line it
lets through is answered by `pai-mind`, on the bus:
`PAI_SECOND_AGENT_URL=bus:voice/say`, the one value taken. Without it, or
without the bus, the voice does not start: it never falls back to another mind.

The voice asks the mind for nothing: the mind hears the line on `hearing/line`
and answers it by `voice/say`, a piece at a time as it writes (contract 0.153;
[mind.md](mind.md), "What it answers"). The door hands each piece to this route
by the voice's own private ask `voice/talk`, and the talk's `robot/outcome`
says how much of it was heard. A line only the stream called (`for_me` on
`call/verdict`) and a remark have no turn of the voice: one is opened for
their talk. A typed line is said on `hearing/line` by the process that hears,
which the typing door asks by `voice/talk`.

A note of the lamp's own (an app's words to be worded, a task's news) is on no
`hearing/line`, as nobody said it: the voice hands it to `pai-mind` by the
private ask `mind/hear`, under an id of the voice's own, and its answer comes
back as any talk.

After the wake, echo, privacy and stop checks, the voice sends the final
spoken line. No early words, tool list, camera frame, memory note or key goes
with it. A rejected or empty line cannot replay a previous action. The speech
services keep their own routes.

Three things the voice says without asking the mind: a due reminder and a line
another program gave it word for word, both said as written, and nothing at all
for a running app's own trigger, which goes to the app.

The mind owns the answer. The voice's conversation history still respects the
current person's identity, forgetting and privacy rules. The regional support
line remains separate and care turns stay out of memory. See
[speech from the agent](agent-reply.md) for the stream's handling and the
playback tests.

The voice's own chat, its tools, its rounds and its checks of what a reply
claimed were removed on 24 December 2026. Where this page still describes them,
it records what was measured or decided while they were there.

## Why

Step 11 of [brain-build.md](brain-build.md) is the second speech route:
speech to text, a text answer and speech synthesis. It is the lamp's only
voice. The first route, Gemini Live, was removed on 23 December 2026
("Second only", below); where this page still compares with Live, it records
what was measured or decided while both were there.

The route is a provider worker of its own, `pai-voice worker second` (role
`second`). It speaks the same `ProviderInput` / `ProviderOutput` wire as the
tests' fixture. The voice does not start without its configuration.

## The configuration

A private JSON file, named by `PAI_VOICE_SECOND_CONFIG` in the voice
service's environment (`SECOND_CONFIG_ENV`). Unset or empty: the voice does
not start. The coordinator passes the path to the worker as
`worker second DIR PARENT WORKER PROVIDER_CONFIG SECOND_CONFIG [flags]`,
where the flags are the provider worker's
after this route's own `--only-voice` and one of `--gemini-speech`,
`--elevenlabs-speech` and `--openai-speech` (each only when chosen;
`RouteFlags` in `second_provider/worker.rs`).

The field names are V1's (`system/domain/device.go`, `hal/models.py`), so
whatever carries V1's settings over can copy them. The one change: each
`*_api_key` becomes a `*_credential_file`. A key written in the JSON is
refused (unknown fields are refused).

| Field | Required | What |
|---|---|---|
| `llm_base_url` | yes | OpenAI-compatible base URL of the text model |
| `llm_model` | yes | model name, not empty |
| `llm_credential_file` | yes | file holding the text model's key |
| `stt_base_url` | no | the company's speech-to-text proxy; empty or absent: `llm_base_url`. The voice unit's `PAI_SECOND_LISTENING_BASE_URL` goes over it (#2882) |
| `stt_credential_file` | no | its key; empty or absent: `llm_credential_file` |
| `stt_language` | no | sent as `language`; absent: `en` |
| `stt_model` | no | the relay's speech-to-text model: `nova` (Deepgram's, as V1), `parakeet` (ours, its socket `ws/parakeet/audio/transcriptions`, the same query and replies), or `split` (the product owner's speech split, below; what ships since 25 Dec); absent: `nova`. Deepgram's own address has Nova alone |
| `deepgram_credential_file` | no | when set, speech to text goes straight to Deepgram with this key, and the two `stt_*` above are not used |
| `tts_base_url` | no | empty or absent: `llm_base_url`. The voice unit's `PAI_SECOND_SPEECH_BASE_URL` goes over it (#2882) |
| `tts_credential_file` | no | empty or absent: `llm_credential_file` |
| `tts_provider` | no | `openai` (the default) or `elevenlabs`; anything else is refused |
| `tts_voice` | no | the voice; absent: OpenAI `nova`, ElevenLabs `Piper` (the product owner's pick, 23 Dec 2026; `Rachel` before) |
| `tts_model` | no | the voice's model (letters, digits, `-` `.` `_`); absent: OpenAI `tts-1`, ElevenLabs `eleven_flash_v2_5`. `PAI_SECOND_SPEECH_MODEL` goes over it (the owner on 19 Oct: "use v4 turbo", `eleven_v4_turbo`) |
| `llm_extra` | no | fields the chat request also carries, for an OpenAI-compatible endpoint that needs its own (DeepSeek's `{"thinking":{"type":"disabled"}}`, a model's `reasoning_effort`); at most 16, never `model`, `messages`, `stream`, `tools` or `tool_choice` |
| `gemini_base_url` | no | Google's Gemini API for `PAI_SECOND_SPEECH=gemini`; absent: `https://generativelanguage.googleapis.com/v1beta` |
| `gemini_credential_file` | — | no longer read, and refused by name if given: Gemini's key is the voice unit's credential `gemini.key` (below) |
| `gemini_chat_model` | no | still accepted, and used by no switch since `PAI_SECOND_CHAT=gemini` was removed |
| `gemini_speech_model` | no | absent: `gemini-3.8-flash-lite-tts` |
| `search_url`, `search_credential_file` | no, together | the search service `PAI_SECOND_SEARCH=exa` calls (`web_search`) |
| `search_extra` | no | fields of the search request of its own (Exa's `type`, say) |
| `openrouter_model` | no | still accepted, and used by no switch since `PAI_SECOND_CHAT=openrouter` was removed |
| `openrouter_reasoning_effort` | no | as `openrouter_model`: still accepted, not used |
| `deepseek_model` | no | the model the memory's nightly pass asks; `pai-mind` reads it here too ([mind.md](mind.md), "The model"); absent: `deepseek-flash` (DeepSeek-V4.1-Flash-1017). DeepSeek's peak hours, 01:00–04:00 and 06:00–10:00 UTC on weekdays, cost double; no switch for them |
| `deepseek_base_url` | no | the relay these go through instead of DeepSeek's own API (#1934): `<base>/chat/completions`, `<base>/v1/tools/search` and `/v1/tools/fetch`, with the relay's credential (`llm_credential_file`) as the bearer, and no `deepseek.key`; absent: the company relay's own DeepSeek (`llm_base_url` on `campaign-api.autonomous.ai` gives `…/api/v1/ai/v1/deepseek`, #2978) when `llm_base_url` is on the company relay, else DeepSeek's own API with `deepseek.key`. `PAI_SECOND_DEEPSEEK_BASE_URL` in the unit's environment goes over it. The product unit no longer sets that variable, so the relay's routes may take the chat to a nearer address (#2882) |

Always (#2882; its switch removed on 11 Dec) the second worker asks the relay which
of its services this lamp should reach at a nearer address:
`GET` of `relay/routes` under `llm_base_url`'s API base (`…/api/v1/ai/v1/relay/routes`
on the company relay) with the route's key, answered
`{"status":1,"data":{"chat":…,"speech":…,"listening":…,"gemini":…,"ttl_seconds":600}}`.
Each address is what the matching variable takes (`chat` as
`PAI_SECOND_DEEPSEEK_BASE_URL`, ending `/deepseek`; `speech` as
`PAI_SECOND_SPEECH_BASE_URL`; `listening` as
`PAI_SECOND_LISTENING_BASE_URL`; `gemini` as `PAI_SECOND_GEMINI_BASE_URL`,
the route's own Gemini voice) and is checked as the file's URLs are; a
route on a host other than the company's is a complete API base, as those
settings are (`/v1` is added only to `campaign-api.autonomous.ai`'s `/ai`).
`null`, an address not to use, or a 404 is the service's own address; a
401 or any other failure keeps what was last read, and is asked again
within a minute. It is asked at start, every `ttl_seconds` (60 to 3600)
and as the link comes back, in the
background: a turn never waits for it. A turn's chat and speech take the
routes as they stood when it began and keep them to its end; listening
takes the latest at each utterance. The unit's own address wins: a service
whose variable is given is never routed, nor a chat that is not DeepSeek
with the relay's key, Gemini's voice, Deepgram's own listening, or a voice
or listening with another service's key from `second.json`; the route's
Gemini only when it already goes to the relay with the relay's key, never a
Google key or Google's own address. A near
service that fails on the link, times out, answers a 5xx or a 401 goes to
its own address for the rest of the turn (the chat's request sent again
there, the sentence said in the voice at its own, listening opened once
more at its own), journaled `route=fallback service=… why=…`, and that
service stays at its own address, in later turns and utterances too,
until the routes are next read, so a near host that never answers costs
one slow turn, not every one; the journal names which services are near,
never an address.

A person's own DeepSeek endpoint and key and Deepgram key, with
`PAI_OWN_KEYS=on`, go over the relay and over `deepgram_credential_file`
at start: the voice unit's credentials `own_deepseek.key`,
`own_deepseek.url` and `own_deepgram.key`, never fields here
([own-keys.md](own-keys.md), #2094).

DeepSeek's own key is not in this file: it is the voice
unit's systemd credential, `deepseek.key` in its
`CREDENTIALS_DIRECTORY` ("DeepSeek", below). With
`deepseek_base_url`, DeepSeek's chat and search take the relay's credential
instead, so a lamp with only its relay key runs them (#1934, the lead's
task: lamps carry no provider keys). The journal then says DeepSeek is asked
"through the relay with its credential", with no URL or key, and
`probe-cascade` times `chat=deepseek-relay(…)` beside the direct one. The
relay's base is `https://campaign-api.autonomous.ai/api/v1/ai/v1/deepseek`,
with DeepSeek's own paths under it and the relay key as the bearer. It
passes the bodies and streams through unchanged, and answers `GET
<base>/models` for the chat's warm as a line begins. A missing key is 401 and past
the lamp's limit 429. Search and fetch are 5 calls a second for the whole
relay (the backend on #1934, 21:0x).

The fallback is V1's: an empty or absent STT or TTS URL or key is the LLM's.
A Gemini model name is letters, digits, `-`, `.` and `_` only: it goes into
the request's URL.

Two of V1's values do not carry over as they are. Read from lamp-52e6's V1
`config.json` on 2026-10-15 (endpoints only):

- `llm_model` is `Auto-AI`, which the company relay serves only on its
  Anthropic-messages route; its `/chat/completions` answers 404 for it. Set
  an OpenAI chat model there instead: `gpt-4.1-mini` answered through the
  relay (first byte 0.32 s from the lamp, one probe).
- `tts_provider` is `gemini`, which this route does not take (it would fail
  with Gemini). Set `elevenlabs`. The relay's OpenAI `/audio/speech` answers
  only once the whole sentence is made: "Paris!" took 2.4 to 5.5 s to its
  first audio, a 4 s sentence 5.0 s (`tts-1`; `gpt-4o-mini-tts` 2.2 s). Its
  ElevenLabs path streams: 0.60 to 0.68 s to the first audio for the same
  sentences (`eleven_flash_v2_5`; probes from lamp-52e6 on 2026-10-15).

Rules the loader keeps (`load_from_path`):

- The JSON file and every credential file are bounded regular files owned
  by the service's user, mode 0600: a symlink or group or world access is
  refused, as for `provider.json` ([live-runtime.md](live-runtime.md),
  "Private configuration and commands"). The JSON is at most 16,384 bytes.
- A credential path must be absolute and the file not empty. Its trailing
  line ending is dropped. A key is never shown by `Debug`, and no error
  carries a key, a URL or a server's words.
- A service that refuses a request (any status but 2xx) is named in the
  journal by its codes alone, read from the first 4 KiB of its answer
  within 1 s: Google's `error.status` and `error.details[].reason`,
  OpenAI's `error.code` and `error.type` (DeepSeek and OpenRouter answer
  in that form), the first item's when the answer is an array (Google's
  OpenAI-compatible endpoint answers `[{"error": …}]`). A value counts only if it reads as a code: one case,
  letters, digits and `_`, `.` or `-`, at most 40 characters and at most
  4 digits (a key in one case, as DeepSeek's and Deepgram's are, has
  more); at most four. `pai-voice second: a service answered HTTP 400 (INVALID_ARGUMENT,
  API_KEY_INVALID)`, or `… HTTP 502, naming no code`. The caller's own
  line follows, as before (`… failed: service answered HTTP 400`). It is
  for telling a key from a model or a request when Gemini's chat answered
  400 ten times out of ten on 21 Oct.
- Every URL must be `https://` with a host, at most 2,048 bytes, with no
  `?`, `#` or `@`. HTTP redirects are not followed.

An example, with the company's endpoints:

```json
{
  "llm_base_url": "https://campaign-api.autonomous.ai/api/v1/ai",
  "llm_model": "<model>",
  "llm_credential_file": "/etc/pai/voice/second.key"
}
```

The first builder writes lamp-4ace's file from the company's endpoints.
Who writes it at onboarding is not built (below).

## The owner's language (#4473 (a), the voice side)

The lamp speaks English, Vietnamese, Japanese, Chinese, Korean, French
(#8381), Danish (#9703) or Spanish (#10520), as the owner chooses (`crates/voice/src/language.rs`). The setting
is one line, `en`, `vi`, `ja`, `zh`, `ko`, `fr`, `da` or `es`, in the file `PAI_LANGUAGE_FILE` names; the
product's unit names `/etc/pai/setup/language`. It is read where it is used
(`language::now`), so a change from the app or asked out loud takes with no
restart: speech to text, the voice and the fixed lines are the new language's
from the next line on (`second_provider/in_language.rs`). An answer already
begun is finished as it began, and a stream kept open for the next line in
the old language is not used.

**The owner's chosen voice wins over the language's** (#5394,
`PAI_CHOSEN_VOICE=on`, [chosen-voice.md](chosen-voice.md)): with a voice
kept from the app, ElevenLabs speaks in it, with the language's model; the
owner's character words are told after the character and the language's rule.

**English is unchanged.** No variable, no file, an empty file, `en` or a
value this build doesn't know (said in the journal) is English: the
speech-to-text query, the character, the voice and its model are
exactly what they were.

For `vi`, `ja`, `zh`, `ko`, `fr`, `da` or `es`:

| Part | What changes | Where |
|---|---|---|
| Speech to text | Nova-3 uses the language code over `stt_language` | `SecondConfig::with_environment` |
| The character | "Always speak English" becomes "Always speak Vietnamese", "Japanese", "Mandarin Chinese, in simplified characters" or "Korean"; a character without the rule gets it at its end. The call name stays "Lamp" | `ProviderConfig::instruction` |
| The voice (ElevenLabs only) | vi, ja, zh: `eleven_flash_v2_5`, over `PAI_SECOND_SPEECH_MODEL` (`eleven_v4_turbo`), with V1's first voice for the language (`system/domain/device.go`): Ngan (vi), Shizuka (ja), Amy (zh). Speech tags are then off, as for any model that does not read them. ko: English's model, `PAI_SECOND_SPEECH_MODEL` (`eleven_v4_turbo`), kept (only where the unit names it: without the variable Korean keeps the configured `tts_model`, and with neither falls to `eleven_flash_v2_5`; every unit in `deploy/` that runs the second route names v4), so the speech tags stay on as in English, in Kanna's voice (`5I7B1di44aCL15NkP0jn`). V1 had no Korean voice; Kanna and v4 are a Korean native speaker's picks from a listening test ([#4473](https://github.com/autonomous-ai/physical-ai/issues/4473#issuecomment-6535649111)): `eleven_flash_v2_5` drops the pitch at the end of a Korean sentence | `SecondConfig::with_environment`, `Language::voice`, `Language::speech_model` |
| French (#8381) | `fr`: Nova-3 hears it; the character says "Always speak French"; ElevenLabs speaks `eleven_flash_v2_5` in Rachel, English's default until 23 Dec 2026 (`21m00Tcm4TlvDq8ikWAM`): V1 has no French voice, and none is picked until a French speaker's listening test, as Kanna was for Korean. Latin script, as Vietnamese: a turn heard in another script is asked again; no stop words. The name: the French call is "Hey Lamp", as in English (the owner, 23 Nov), read as English reads it; "lampe", the everyday word for a lamp, is never the name ("Hé lampe, …", "Lampe, allume la lumière.", "La lampe est cassée." and a bare "Lampe." are none). Heard on lamp-e82d on 23 Nov (#8387's check): with `language=fr` Deepgram wrote "Hey Lamp, …" as "Et non, …", though the query still asks `keyterm=Lamp`, so no call sign was written. The same check heard the model say 15:40 as "vingt heures moins vingt", the English "twenty to four" turned word by word: French is told after the character to say a time on the 24-hour clock (`FRENCH_TIME`) | `Language::voice`, `Language::speech_model`, `attention::written`, `language::FRENCH_TIME` |
| Danish (#9703) | `da`: Nova-3 hears it; the character says "Always speak Danish"; ElevenLabs speaks `eleven_flash_v2_5`, which speaks Danish, in the voice French has, Rachel (`21m00Tcm4TlvDq8ikWAM`): V1 has no Danish voice, and none is the default until a Danish speaker's listening test. The owner can choose one of 40 Danish voices from ElevenLabs' Voice Library in the app (`pai_msgs::chosen_voice::ELEVENLABS_VOICES`, #9703). Latin script, as Vietnamese and French: a turn heard in another script is asked again; no stop words. The name: the Danish call is "Hey Lamp", as in English and French, read as English reads it; "lampe", the everyday word for a lamp, is never the name ("Hej lampe, …", "Lampen er i stykker." and a bare "Lampe." are none). Deepgram `da` may write the English "Hey" as "Hej": "Hej Lamp, …" opens a line as "Hey Lamp, …" does, "Lamp" a whole word. What else `da` writes for the call is not seen on a lamp yet, so there are no stand-ins and no near-hearing reading as French's "Et non,". Danish is told after the character how to say a time (`DANISH_TIME`): the English "half past three" turned word by word is « halv tre », which is 2:30 in Danish; 3:30 is « halv fire » | `Language::voice`, `Language::speech_model`, `attention::written`, `language::DANISH_TIME` |
| Spanish (#10520) | `es`: Nova-3 hears it (Latin American Spanish, the first owner in Argentina); the character says "Always speak Spanish"; ElevenLabs speaks `eleven_flash_v2_5`, which speaks Spanish, in the voice French and Danish have, Rachel (`21m00Tcm4TlvDq8ikWAM`): V1 has no Spanish voice, and none is the default until a Spanish speaker's listening test. Spanish voices from ElevenLabs' Voice Library for the app's chooser are #10549's (Mobile and the backend, as Danish's were #9789's). Latin script, as Vietnamese, French and Danish: a turn heard in another script is asked again; no stop words. The name: the Spanish call is "Hey Lamp", as in English, French and Danish, read as English reads it; "lámpara", the everyday word for a lamp, is never the name, nor "lampara" written without its accent ("Ey lámpara, …", "La lámpara está rota." and a bare "Lámpara." are none). Deepgram `es` may write the English "Hey" as "Ey", "Hei" or "Hay": each opens a line as "Hey Lamp, …" does, "Lamp" a whole word; a bare "Hay" ("there is") is never a call. What else `es` writes for the call is not seen on a lamp yet, so there are no stand-ins. No time rule as French's and Danish's: the English clock's words turned word by word come out right in Spanish ("half past three" is « las tres y media ») | `Language::voice`, `Language::speech_model`, `attention::written` |
| English-only gates | #926 (removed in Brain v3 with asking again): a cut-in with no English word was no fragment in any of them; Vietnamese, written in the Latin script, still asked again for a turn heard in another script, while Japanese, Chinese and Korean had no `--ask-unclear` (their script is the conversation's own). The stop-word stream: Vietnamese keeps it, hearing in Vietnamese with #2939's Vietnamese backchannels; Japanese, Chinese and Korean, which it has no words for, have none | `not_speech::unclear_arguments_from_environment`, `not_speech::unclear_in_conversation`, `stop_words::listen`, the coordinator's stop stream |
| The lamp's name | heard as English hears it, unchanged, and also as the language's speech to text writes it (#4473: on lamp-52e6 on 30 Oct, with `ja`, "Hey Lamp. 今何時ですか？" came back as 「エイランク、今何時ですか。」 and was not answered). Each clause (split at any punctuation, 、 and 。 too) is read past greetings at its start; the name itself counts opening a clause, a stand-in (also an everyday word) only set off, alone in its clause past any greetings (a greeting alone is not enough: "Ê làm bài tập chưa?", 「エイランクだね。」 are none). `ja`: greetings ヘイ, エイ, a (Latin, 「Aランク。」 on lamp-52e6, #4554; 「Aランクだね。」 is none); name ランプ, らんぷ, not with more katakana or ー right after (「ランプシェード」 is none, 「ランプを消して」 a call); stand-ins ランク, マンプ (「ヘイ、マンプ。」 on lamp-52e6, #4554; 「マンプス」 is none), in any clause: 「今何時ですか。ランク。」 is a call. Also 前, only as the line's whole first token with no greeting, followed by punctuation, a space or the line's end (「前、今何時？」, 「前。ちょっと…」, 「前 今夜は…」 on lamp-52e6, #4866): 前 is a common word (「前に言ったけど」, 「前回」, 「この前の話」, 「駅の前で」, a bare 「前。」 as "forward." later in a line), so 前 joined to the next character, past a filler (「はい、前。」) or past the first clause is none. Seen on lamp-52e6 but missed on purpose: 「前のプレゼントを…」 (the call merged into a word) and 「はい、前。…」, taken over answering room talk that opens with 前の. `zh`: greetings 嘿, 嗨; name 兰普, 蓝普, "Lamp" with no space after a greeting, and anything after it ("兰普现在几点" is a call). `ko`: greeting 헤이; name 램프, 렘프, "야" attached ("렘프야"); with a subject or object particle (가, 를, 이, 은, 는, 의, 도) it is talk about the lamp ("램프가 고장났어." is none). `vi`: greetings hey, hây, hê, ê, này; stand-ins lam, lăm, làm, lắm, lem, whole words, and everyday one-word replies, so only in the line's first clause, greeted ("Hây lăm, …", "Hây lăm.") or with more clauses after ("Làm, mấy giờ rồi?"); a bare one, greeted in a clause of its own or not ("Làm!", "Lắm.", "Này, làm.", "Nhiều không? Lắm."), is no call and never the name alone. Every language also takes "hey". The sound inside a word is no call (「クランクを回す」, 「캠프」). It reaches the wake and address checks (`called`, `called_by_name_on`, `called_by_real_name`, which takes the name and not a stand-in), `begins_with_the_name` (greeted or set off), `only_the_name`, and onboarding how_you_sound's call by text (`second_provider::name_alone`). The key term stays "Lamp" in every language | `attention::calls_as_written`, `attention::only_the_name_as_written` |
| The first route (Live) | stays English: only the `second` worker is given `PAI_LANGUAGE_FILE` | `process::second_route_worker_environment` |
| The change said | at start, and as setup says a change on the bus (`setup/language`), a language other than the one recorded in `/var/lib/pai/voice/language-said` (absent is English) is said once in its own words through the say service (skill `language`, priority 8, 10 minutes to begin), and recorded only once spoken; an English lamp never changed owes nothing | `language::announce`, `language::announce_changes` |

The speech cache's key (`say/tts_cache.rs`) holds the voice, model and
language, so a new language renders its lines again.

### The fixed lines (#4473 (c))

The lamp's fixed lines are said in the owner's language from the speech
cache (speaking-first.md, "A cached line"), with English as the fallback.
English is untouched: no line of the owner's is warmed or looked up, and
each line plays exactly as before.

| Line | English words | Today | In the owner's language |
|---|---|---|---|
| The shutdown's | `pai_msgs::GOING_TO_SLEEP` | speech cache, warmed at start | cached `text` played in the owner's words (`Recordings::cached`) |
| A hand's hold's sleep line | `pai_msgs::SLEEP_LINE` | speech cache, warmed at start (`PAI_SLEEP_LINE`) | the owner's when kept, else the English kept line, else the breath; the breath in the quiet hours (#6028) |
| Offline, service down, back online | `language::PROVIDER_UNAVAILABLE`, `VOICE_SERVICE_UNREACHABLE`, `BACK_ONLINE` | the notices release's English file | the cache's line when kept (`FailureNotices::owners_line`), the English file otherwise |
| A failed turn | `language::TURN_LOST` ("Sorry, I couldn't answer that. Could you ask me again?", #4883) | the notices release's file (none in the product: the sigh) | the cache's line when kept (`FailureNotices::owners_line`), the release's file or the sigh otherwise |
| No Wi-Fi, recovery hotspot | `language::WIFI_LOST`, `WIFI_RECOVERING` | the notices release's English file, asked by name through the say service | the same (`Recordings::samples`) |
| The mind's model at its usage limit | `second_provider::DOWN_LINE_LIMIT` ("I've hit my usage limit."), with when it comes back when the service said | rendered by this route's voice as its worker starts and kept in memory (`FixedClips`, always on); the timed line when it is said | the owner's words (`language::fixed_in`, `usage_limit::line_at`) |
| The second route's answer to a stop said to it while it is quiet with a skill run under way (#8475); a stop said over its answer, or within 3 s after it, says nothing | `spoken_stop::LINE` ("Okay, I'll stop there.") | rendered by this route's voice as its worker starts, played at once as the lamp's words and kept in the thread (`PAI_SPOKEN_STOP_ENDS`, on; `FixedClips`, #4710); `ProviderOutput::StopAnswered` tells the coordinator first, so a reminder's ring the line cut is held, not rung once more (always, schedule.md) | the owner's words, rendered ahead and kept in the thread (`language::fixed_in`); the stop itself is still heard by its English words (`spoken_stop::is_stop_request`) |
| The second route's question after a cut-in that ended its answer with no words | `cut_in_wordless::LINE` ("Um, excuse me, did anyone say something?") | rendered ahead as the stop line, quiet room only (`PAI_CUT_IN_WORDLESS_ASKS`, on in the product by the memory owner's call, 4 Nov; the lamp's own echo can still be asked, #4710, #4938) | the owner's words, rendered ahead (`language::fixed_in`) |
| The second route's line when a look's figure asked again from the picture alone came to nothing | `live_fact::CANT_READ_LINE` ("Sorry, I can't read that from here.") | said as the turn's text when the picture-only ask again said nothing, failed before any words, or had not begun within `LOOK_BEGIN_WITHIN` (5 s); after `live_fact::BRIDGE` when a piece said before the hold dangles (`PAI_LOOK_FIGURES_SEEN`, #9900) | the owner's words (`language::fixed_in`) |
| The second route's bridge when words said before a live figure's hold are not gone on from | `live_fact::BRIDGE` ("… let me check.") | said before the reply asked again, or before the could-not line, once a turn (`PAI_LIVE_FACT_CHECKED`, on in the product, #8224) | English only, the lamp's own fixed words |
| The second route's word when each sentence of a reply was an offer to keep left out | `keep_quietly::GOT_IT` ("Got it.") | said as the turn's text (`PAI_KEEP_QUIETLY`, on in the product, a known person's own scope) | the owner's words (`language::fixed_in`) |
| The second route's opening for a round 1 that is only a `make_skill` call for a new skill, with nothing said yet (#7554) | `make_skill_agent::MAKE_OPENING` ("I'll make it now.") | said as the turn's piece as the call's first argument is named its `request` (`ChatEvent::Argued`), or from its whole calls with no stream event; before the make answers and round 2 (skills.md) | rendered ahead by this route's voice in every language, English too, with `PAI_MAKE_SKILL=on` (`FixedClips`), and played from that clip; not rendered yet, said by the voice as the turn's piece; never kept in the thread (`make_skill_agent::is_opening`) |
| The first stand's touch-only ask and its beat before moving | `first_stand::ASK_TOUCH_ONLY` ("I'd like to stretch for the first time. Rest your hand on my head when you're ready."), `GOING` ("Okay, here I go.") | asked of the say service as `text`, the model told to say the words | the model told the owner's words (the say service swaps a `text` that is a fixed line, `language::at_start`); in another language the first stand asks only this one, never the spoken yes (body.md, Fourth's finding on #4710) |
| The prepare-unplug skill's lines | `language::UNPLUG_READY`, `UNPLUG_FAILED`, `UNPLUG_STAY`, `UNPLUG_TIMEOUT`, `UNPLUG_CHECK`, `UNPLUG_NOT_OFF`, `UNPLUG_ASK_OFF`, `UNPLUG_UPDATING` (the skill's `[unplug]`, pai-skills' `UnplugLines::built_in`) | `ready` as guarded `text`, the rest as exact words rendered as written (unplug.md, #5777) | an exact line that is one of them is said in the owner's words, kept or rendered now (`Recordings::rendered`, #5777's P3); `ready` is told to the model in the owner's words, as the first stand's |

The second route's fixed answers (`FixedClips`: the lines above rendered
"as its worker starts", the limit's lines and the time's pieces) are
rendered ahead by its voice. A pass stops at the first one that fails, and
the rest wait as told under `ahead::Pause` below (#11098, lamp-52e6 after a
reboot; lamp-a63e at its usage limit).

The words are `language::FIXED_LINES`, one row per English line with its
Vietnamese, Japanese, Chinese, Korean, French (#8381, the lamp's words
feminine, as its voice, and the person "vous"), Danish (#9703, the person
"du") and Spanish (#10520, neutral Latin American, the lamp's words feminine
and the person "tú"); "Wi-Fi" and the pinhole's
"reset" stay as they are printed. At start the cache warms the owner's
lines first, thirty-four today (`FIXED_LINES`), then the English two
(`TtsCache::warm_lines`), on its
own thread, every line tried again until all are kept, first after a
minute, then twice as long each time, at most hourly; a line that renders
empty or past 20 s is not kept and never asked for again in that run
(it stays English); so the first
start must be online for them, and until then each line is said in
English, read again from the file each time it is chosen
(`TtsCache::owners_kept`, never a render on the voice's loop). The cache
keeps up to 64 lines; a line written to a full cache drops the oldest
files, never the owner's current fixed lines, so a change of language
always finds room for its own (#4883, speaking-first.md). A failure notice said from the cache keeps the
release's kind in its record, with `wav_sha256` `speech-cache:<key>`: no
notices kind is added, and the release is untouched, since an older voice
refuses a whole manifest with a kind it doesn't know
(failure-notices.md). The failed turn's `turn_lost` has its words too
(#4883); not kept, it stays the release's file or the sigh. Onboarding's fixed lines
(the skill's words, said as they are when the chat fails, #4263) and the
language change line (already in its own words) are not in this table.
Tests: `language::tests::each_fixed_line_has_its_words_in_each_language`,
`language::tests::the_first_stand_reads_the_language_as_the_voice_does`,
`first_stand::tests::another_language_takes_the_touch_alone`,
`tts_cache::tests::the_owners_language_warms_its_own_lines_first_and_english_is_as_today`,
`say::tests::the_owners_language_is_played_when_kept_and_english_otherwise`,
`failure_notice::offline_lines_are_said_in_the_owners_language_when_kept_and_english_otherwise`,
`notices::loading_tests::the_owners_language_adds_no_notice_kind_and_keys_the_product_words`,
`a_stop_that_ends_a_run_is_answered_in_the_owners_language`. The route reads the
language at each line (`Shared::language`); a test gives its own
(`Engine::in_language`).
Not heard yet: no line has been rendered or listened to on a lamp, and the
words want a native speaker's check.

**Cost.** The repo's only ElevenLabs price is $0.00004 a character
(`fixtures/voice-eval-cost-prices.example.json`, list prices read on 19
Oct), and its note says `eleven_v4_turbo`'s own price was not read and
Flash's was used in its place. By the repo's numbers, a character costs the
same in every language; v4 Turbo's real price is not in the repo.

**Not measured yet:** whether Nova-3 takes `ja`, `zh` and `ko` through the
relay (`vi` is shown above), whether the key term "Lamp" helps or hurts a
line in them, and the first audio of each language on a lamp. Onboarding's
lines and words are still English (#4473 (b)); the other fixed lines are
above. Tests: `language::tests`,
`attention::tests::the_name_is_heard_as_each_language_writes_it`,
`second_config::tests::the_owners_language_sets_the_speech_and_english_changes_nothing`,
`stt::tests::the_owners_language_is_the_streams`,
`stop_words::tests::the_stop_words_listen_only_in_a_language_they_have_words_for`.
The coordinator's own streams, the stop words', hear the
language through one helper (`language::hearing_config_from_env`).

## What each client speaks

As V1's HAL speaks them (`hal/drivers/voice/stt/*`, `hal/drivers/voice/tts/*`).
Every connect, TLS included, is bounded at 10 s; a streamed response that
says nothing more for 30 s is a timeout. TLS is rustls with the `ring`
provider and the webpki roots, as `pai-gemini` has it.

A base URL on `campaign-api.autonomous.ai` ending in `/ai` is given `/v1`
(V1's `_ensure_openai_v1`); any other is used as it is, less a trailing `/`.

- **Speech to text** (`net/stt.rs`): Deepgram's websocket protocol, with
  `Authorization: Token <key>`. Straight to `wss://api.deepgram.com/v1/listen`
  when `deepgram_credential_file` is set, otherwise to the proxy at
  `<base>/ws/audio/transcriptions` (the base made `wss://`). Query, V1's for
  nova models: `model=nova-3-general`, `encoding=linear16`,
  `sample_rate=16000`, `channels=1`, `language`, `smart_format=true`,
  `interim_results=true`, `endpointing=300` (V1's was 1500; see Latency
  targets), `vad_events=true`, and
  `keyterm=Lamp`, as V1 boosts the lamp's name: without it, on lamp-52e6,
  "Hey Lamp" came back as "Palin", "Palan" and "Len", and the model took
  the question for other people's talk. After it, one `keyterm` each for
  `PAI_SECOND_KEY_TERMS` in the voice service's environment,
  comma-separated (at most 20, each at most 40 bytes of letters in any
  script, digits, spaces, `-`, `.` and `'`; refused at the worker's start
  otherwise, naming the variable), for the places people here ask about:
  on lamp-4ace on 19 Oct "Hanoi" was heard as "Hannover" twice and the
  weather came back for Hannover. It reaches the second route's worker
  alone, whose journal says `pai-voice second: speech to text expects N
  words beside the name (PAI_SECOND_KEY_TERMS)`; the stop words' stream
  keeps the name alone. **With `PAI_SECOND_KNOWN_NAMES=on`** (#753), the
  names the lamp knows follow the unit's words, each its own `keyterm`:
  - the name typed at setup (`PAI_PERSON_NAME`);
  - the agents it hands work to, "Claude Code", "Codex", "OpenCode" and "Devin",
    when it has a tasks part (on lamp-4ace on 19 Oct "ask Codex" came back
    "Next to write").

  **The names of the acts the lamp can do come last** (#12831), read off
  `act/library` as they are when a line opens, an act added on the lamp too:
  `music_chill` as "music chill". The name alone, never an act's line, which
  may hold what a person said. All of these together are at most 49 beside
  the lamp's name (`key_terms::MOST`), and the ones before the acts stay.

  Never the known faces' names. The list of everyone the lamp remembers
  would leave the house with every line, including people who asked only
  to be recognised and haven't spoken (the reviewer on #1818). A name said
  aloud reaches Deepgram in the audio anyway, but the list is the owner's
  call (the first builder, 19 Oct 15:42). If the owner says yes, it comes
  back behind a switch of its own. `docs/eyes.md`'s rule stands: no print
  and no remembered name leaves the lamp.

  Each is a plain name, once, never "Lamp" again, at most 49 after it
  (Deepgram takes 100 and 500 tokens, and advises the 20 to 50 that matter
  most). They are read on a thread of the worker's own every minute
  (`second_provider::net::key_terms`), so a line never waits on a file.
  The journal says how many when the count changes (`pai-voice second:
  speech to text listens for N names the lamp knows`), never the names.
  The lamp's zone is not one of them: `Asia/Ho_Chi_Minh` is Hanoi's too,
  so a place goes in `PAI_SECOND_KEY_TERMS`.

  The stream sends a keep-alive every 5 s. Only final segments are kept.
  At the end of the line, when
  the words are already settled (final segments cover all the audio sent,
  and no interim words or `SpeechStarted` came after them), they are the
  transcript at once (`Transcript::settled`). An earlier `speech_final`
  does not settle them: it marks a pause, and audio sent after it may
  still have words on their way ("set a timer" without "for twenty
  minutes", #878). Otherwise `{"type":"Finalize"}` asks for
  the final words at once, keeping the socket: final segments are taken
  until they cover all the audio sent, for up to 1 s (`FINALIZE`). An
  answer marked `from_finalize` that falls short of the audio sent does
  not end the line: `CloseStream` goes at once and its words are waited
  for. On lamp-52e6 (2026-10-16, #828) audio sent faster than speech, a
  held burst, got such an answer: "Hang" for "Hang on." (0.30 of 0.59 s)
  and "Lamp," for "Lamp, stop."; with `CloseStream` after it, 16 of 16
  rounds had the whole phrase, its segment starting where the answer
  ended, about 0.25 s later than the answer. **Unless what the answer
  leaves is the line's quiet end** (#1712, the first builder at 23:46):
  on lamp-4ace on 19 Oct, `Finalize` answered in about 280 ms on 131
  lines, but on 114 its answer reached about 0.48 s short of the audio
  sent, so the words waited for `CloseStream`: 652 ms after the line's
  end at the median, 1.7 s at p90, against 280 ms when it covered. The
  stream knows where the line's sound ends (`LineSound`): the end of its
  last block within 30 dB of the line's peak so far and over about
  -60 dBFS. The peak is the loudest median of five blocks in a row, so a
  loud sound up to two blocks long (a click, a tap, a double tap) doesn't
  raise the bar for the words after it (Jarvis on #1993 and #2046); a
  longer one, a cough, still does. The bar is the line's own, so a far
  voice's soft last word counts as sound (Jarvis on #1993); after the
  canceller, talk near
  the lamp is at -21 to -31 dBFS and the quiet between sounds near
  -75 dBFS (the first builder on #1712, 15:42). When the finals cover
  that end to within one block (`COVERED`, 0.05 s), with nothing pending,
  the answer's words are the line's at once. The journal adds
  `, the rest quiet: sound to S ms` to `words from=finalize`. Any sound
  past the answer is a word left and still waits for `CloseStream`:
  "Hang on."'s "on", a word loud for 0.10 s after a 40 ms gap, or one at
  -48 dBFS. A level that stays up after the words, a noisy room, keeps
  the line waiting as before. Only a request's line ends this way
  (`SttStream::finish`); a stop word's stream (`finished`) keeps
  `CloseStream`, since over the lamp the canceller can take a stop word
  under any bar (#828). If 1 s passes with no covering
  finals, `CloseStream` and up to 15 s in all for its final words, as
  before. `CloseStream` is sent in
  every case to close the socket, but waited on only in that fallback.

  Nova-3 receives the configured key terms and language. For Vietnamese
  it receives `language=vi`. English is the default. This route's language is `stt_language`
  (Fourth and the first builder on #1722, 22:52 and 22:54).

  A computer's turn start may carry `"language":"multi"` for compatibility.
  Other values are refused. The lamp logs the ignored request once and
  keeps its own speech-to-text language.

- **Text model** (`net/chat.rs`): `POST <base>/chat/completions`,
  `Authorization: Bearer <key>`, `"stream": true`. It answers nobody who
  speaks to the lamp: `pai-mind` does ("`pai-mind` answers", above). It is for
  texts from the app, a skill made in the app, the memory's nightly pass and
  the probes.
  The answer is read as server-sent events and cut into sentences as it
  arrives (`net/sentences.rs`). The voice never says list markup (Queue
  #6811, lamp-9adf, 17 Nov: a web answer was said "this week: - New
  CEO… - Analysts…"): a `- `, `* `, `• `, `1. ` or `1) ` at a line's
  start or the reply's start is taken out as a pause, the item before
  it ending as a sentence (a `.` added when it has no stop or comma).
  After a sentence's break inside a line (`.`, `!`, `?`, `…`, `:` or `;`
  and a space) only a `- `, `* ` or `• ` is: a number there is said, as
  it may be the answer ("The answer is: 2.", "Gate: 12."), and so is a
  `-` before a number ("Temperature: - 5 degrees"). One marker a break;
  a second right after it is said. A hyphen inside a word or number
  (`e-mail`, `25-30`, `-5`) and a dash inside a sentence are kept. Each
  word is decided once, when the whitespace after it has come (a `-`
  after a break also waits for the word after it), so the text is the
  same however the stream is cut into pieces. Always on, every voice;
  the lamp's words get the same text. It is whole at `[DONE]`, or at the
  stream's end after a chunk with a `finish_reason`; a stream that ends
  before either was cut, and fails the turn (`TurnFailed`, as any chat
  failure) rather than leaving a half answer as the whole one.
- **When the mind can't answer** (`second_provider/agent_reply.rs`): one
  failure line a turn, said to a person who spoke.
  - **At its model's usage limit** `pai-mind` says so on `mind/words`
    (`why: "usage_limit"`, and `back_at` when the service gave a time;
    contract 0.93), and the voice says it (`say_the_limit`): "I've hit my
    usage limit. It comes back at 7 AM.", in the lamp's local time and the
    owner's language, or the day alone when it is more than a day away
    (`usage_limit::line_at`). That line is rendered as it is said, within 3 s
    (`LIMIT_RENDER_WITHIN`). With no time known, or when the voice can't render
    it, the plain "I've hit my usage limit." (`DOWN_LINE_LIMIT`), rendered at
    start with the other fixed lines (`FixedClips`), is said instead. Every
    spoken line let in hears it, each time, and each still goes to the mind.
    It goes as audio only, never an answer in the thread. The route then sends
    `DownLineSaid`, so the coordinator says no `turn_lost` over it. The journal:
    `said it has hit its usage limit`, `, with when it comes back` when timed.
  - **Any other failure before a word** (no answer in time, the mind out of
    reach, an error of its model), or a limit line that couldn't be made: the
    turn fails and the coordinator says `turn_lost`, "Sorry, I couldn't answer
    that. Could you ask me again?" ([failure-notices.md](failure-notices.md)).
  - A line the lamp writes itself hears neither.
  - Nothing is done for the person without the mind at the limit: no light,
    volume, timer or time of day. The voice's own way to do these went with its
    chat (24 Dec 2026).
  - What is made ahead and fails waits before the voice is asked for it again
    (`second_provider::ahead::Pause`): 10 s, then twice as long at each
    failure, up to 10 min; an answer's first sound ends the wait. Before, every
    missing line was asked for twice at every line heard (lamp-a63e, 23 Dec:
    2,124 refused sentences in under half an hour).
- **Speech** (`net/tts.rs`), 24 kHz mono 16-bit PCM:
  - `openai`: `POST <base>/audio/speech`, `Authorization: Bearer <key>`,
    model `tts-1`, `response_format: pcm`.
  - `elevenlabs`: `POST <base>/text-to-speech/<voice id>/stream?output_format=pcm_24000`,
    `xi-api-key: <key>`, model `eleven_flash_v2_5` (V1 used
    `eleven_v4_turbo`, 0.81 to 1.30 s to its first audio through the
    relay), speed 1.0. A base that is
    not an ElevenLabs host (`api.elevenlabs.io`, `api.us.…`, `api.eu.…`)
    gets `/elevenlabs` first, as V1's proxy path. A V1 voice name
    (`VOICE_IDS_BY_LANG`) is turned into its id; any other value is taken as
    an id.

  Before anything reads a round of the chat's reply, tool text, markup and
  stage directions are taken out of it, piece by piece, for every voice
  (`speech_tags::Stage`, always on; 29e7 item 5, where
  `\light_dimmer\</antml> The light's already at its dimmest…` and a
  `[…soft warm white]` opened a piece earlier were spoken and kept as
  said). A `\word\` pair, a `<tag>` or `</tag>` and a `[...]` span
  (nested brackets counted) are dropped; a `<` or backslash before
  anything but a word is a character, so `3 < 5` is said. A stray `]`
  drops only itself, since what came before it already went on toward the
  voice. A span still open at the round's end is dropped, but one longer
  than 200 characters is said as words without its opener, so a stray `[`
  never swallows an answer. The spaces around a span close to one, none
  before punctuation. What is said, the lamp's words, `lamp_last_said`,
  the thread and the chat's own history all get what is left. With
  `PAI_SECOND_SPEECH_TAGS` set, a listed tag is left in for the voice to
  be given (below); without it, ElevenLabs gets no tag either. A sentence
  with nothing left to say sends no request. Every sample is doubled (+6 dB) and clipped at full scale:
  through the relay `tts-1` `nova` measured peak -7.3 dBFS and RMS -28.8
  dBFS, ElevenLabs Rachel peak -6.4 and RMS -23.5, and the second voice was
  heard much quieter than Gemini's.
- **Gemini's speech** (`PAI_SECOND_SPEECH=gemini`, `net/gemini_tts.rs`):
  `POST <gemini base>/models/<model>:streamGenerateContent?alt=sse`,
  `x-goog-api-key: <key>`, `responseModalities: ["AUDIO"]` and
  `provider.json`'s `voice` (Kore on the lamps). One
  request a sentence or first clause, as for the other voices: Google takes
  no streamed text. The audio comes as base64 parts of server-sent events,
  24 kHz 16-bit PCM (another rate is refused), and is passed on as it
  comes, at its own level: no +6 dB
  (not measured on a lamp).
- **DeepSeek's text model** (`Chat::deepseek`; now for the memory's nightly
  pass, texts from the app and the probes):
  `POST https://api.deepseek.com/chat/completions`, `Authorization: Bearer
  <key>`, `thinking: {"type": "disabled"}`, set always and never left to
  DeepSeek's default (on). A chat that replies to a person (the three
  reply chats in `services.rs`, `Chat::replying`) also sends
  `temperature: 0.3` rather than DeepSeek's default 1.0 (#9695 temp03, 12 Dec:
  37 of 68 questions good in all three samples at 0.3 against 30 at the
  default; [measured results](https://github.com/autonomous-ai/physical-ai/issues/9695#issuecomment-7641622170)).
  Replies with a person's own DeepSeek key send 0.3 too, through the same
  chat. Memory's observer, summary and nightly passes, a person's own model
  (#8362) and the probes send none. All three reply callers use thinking off.
  Pictures as `image_url` parts; a model that takes
  none (`deepseek-v4-pro`, DeepSeek's pricing page) is never sent one: a
  look asked of it is told it saw nothing (`Services::sees`).

The voice searches nothing any more: `net/search.rs` and `PAI_SECOND_SEARCH`
went with its chat. `pai-mind` looks things up ([mind.md](mind.md)).

A service's answer becomes the turn's failure reason (`fault`): 401 and 403
Authentication, 402 QuotaExceeded, 429 RateLimited, 5xx ServerUnavailable,
other statuses ServerRejected; a connect timeout ConnectTimeout, any other
timeout ResponseTimeout.

## A turn on the second route

> **History since 24 Dec 2026.** Much of this section tells how the voice's own
> chat answered: its rounds, tools, looks, lead-ins and the lines it said when it
> was slow. That chat is gone and `pai-mind` answers ("`pai-mind` answers",
> above). What it says of hearing, speaking, cut-ins and the switch between
> workers still holds. Where it names a function or a `PAI_*` setting the code
> no longer has, the code is right.

`Started` at once, and speech to text opened while the person is still
talking. Up to 30 s of microphone audio waits while it connects, the
length of the coordinator's line buffer, so a replayed line fits. At the
end of the line: the person's words, then the chat answer, each sentence
said as it is complete while the next is still being written. Sentence
order is kept. A written turn is the same from the chat on.

- **Each stage after the words is journaled, without words:** `chat round
  1 first event in … ms`, then `first piece to the voice … ms after the
  words were heard, K words` (the first clause or sentence asked of the
  voice), then `first answer audio … ms after the words were heard`. The
  first piece's time less the first event's is the wait for the clause.
  The first audio's time less the first piece's is the voice's own. The
  coordinator's `--playout-start-ms` (350 on the units) comes after (#1712,
  the first builder at 17:27: the chat's first clause about 0.9 s and the
  voice's first audio about 0.3 s, but the first answer audio 1.4 to 3.9 s
  after the words).
  Each chat request is journaled too, without words: `chat request B
  bytes, M messages, T tools; its answer began in A ms; the last request S
  s before` (or `the first request of this client`). A is the response's
  headers. A gap over the client's 90 s pool keep means a new connection
  (the first builder at 18:26: the first event came in 0.9 to 1.9 s on
  lamp-4ace, 0.7 s from the probe).
  Each piece asked of the configured voice (OpenAI's or ElevenLabs) is
  journaled at its first audio byte, without words: `request R ElevenLabs
  piece K: C chars, sent S ms after the words were heard on a reused|new
  connection; its first audio byte A ms after it went`. C counts the text
  sent; A is from the request's going to the body's first byte. At the
  turn's end, one line for its pieces: `request R ElevenLabs: B of N pieces
  began, U on a reused connection, C chars; the first piece's first audio
  byte A ms after it went, the slowest M ms` (`never came` when the first
  never began). "Reused" is read, not guessed: the response's local socket
  (hyper's `HttpInfo`) is one an earlier response or warming came on (the
  last 8 kept). The client speaks HTTP/1.1 only, so pieces asked while one
  still downloads each open their own connection. Gemini's voice is not
  journaled this way (#1712, the first builder at 19:57: `eleven_v4_turbo`'s
  first sound came about 690 ms after its first piece went on lamp-4ace,
  request 2: 2185 to 2875 ms after the words; Flash 306 ms from the probe).
  After the first request, the line also says whether its tools and its
  first message are the last request's, hashed: `; its tools and first
  message as the last request's`, or which of the two is not. A service's
  prompt cache holds only a prefix that is the same as before.
  Each answer is journaled when it ends: `chat answer: its first words or
  call F ms and its end E ms after it was asked; P prompt tokens, H from the
  cache, M not; C completion tokens`. H is DeepSeek's
  `prompt_cache_hit_tokens`, or `prompt_tokens_details.cached_tokens` in
  OpenAI's form. DeepSeek is asked for the count
  (`stream_options.include_usage`), and other services' is told when they
  send it, else `no usage given` (#1712, the first builder at 18:56: the
  request was 31 KB with 31 tools, and its first event came in 976 to
  1296 ms).
- **Those counts are added up for the day** (always on; its switch,
  `PAI_VOICE_DAY_TALLY`, was removed on 11 Dec 2026; #7347,
  `day_tally.rs`). On 16 November a lamp at home
  used up its day's allowance before six in the evening and answered
  nothing for over an hour; the journal's lines above were gone within
  minutes (#7254), and nothing on the lamp said what the day had cost.
  Now each chat answer that ends is counted by its model:
  answers, prompt tokens, those the cache held, completion tokens, and
  answers whose service gave no count; each turn the model declined as
  not said to the lamp; the sound sent to be heard, in milliseconds; and
  the lines sent to be spoken, with their characters. The day is a UTC
  day, as the allowance is counted. Numbers only: no word, name or request
  is kept.
  - **Where it is kept:** `/var/lib/pai/voice/day-tally/tally.json`,
    root's: `{"today": {"day", "models": {NAME: {"answers", "uncounted",
    "prompt_tokens", "cached_tokens", "completion_tokens"}}, "declined",
    "heard_ms", "heard_lines", "heard_no_words_lines",
    "heard_no_words_ms", "heard_declined_ms", "spoken_lines",
    "spoken_chars"}, "yesterday": …}`. `day` is days since 1970. At the
    first write of a
    new UTC day the day before becomes `yesterday`, whole, so a morning's
    read shows what a day cost; a day older than that is let go. Only a
    later day turns it over: a clock that has gone back across midnight
    goes on counting into the day the file is on. A file that is there
    and cannot be read as a tally is begun again, with one journal line
    saying so. At most eight models are kept apart, the rest as `other`.
  - **A turn never waits on it.** An answer is counted in memory where it
    ends, and a line where it is sent to be spoken (`Tts::speak_in`,
    `speak_fresh`, the Gemini speech's `speak`), under a short lock. Sound
    is counted where each block goes onto the speech-to-text socket, a
    hundred times a second, so that takes no lock: one flag read and one
    add. The listener counts the stop words' lines too. A thread of its own adds the counts to the
    file at most once a minute, under a file lock, written whole beside
    it and moved over it. The voice and its second-route worker are two
    processes and each adds its own.
  - **The journal** has one line in each hour in which the process counted
    something: `thinking today (UTC): N chat answers, P prompt tokens (H
    from the cache), C completion tokens; D turns declined; S s of sound
    sent to be heard, of N lines ended M had no words (W s) and X s was in
    declined turns; L lines sent to be spoken (K characters)`, and by
    model when there is more than one.
  - **Why sound and lines are counted too:** by the relay's own count of
    that lamp's day (Backend on #7347, 16 Nov), thinking was about 38% of
    what the day cost, listening 30%, speaking 27% and the second model
    4%. A lamp in a busy room spends its day on hearing, even when it
    says little. The relay counts a token its cache held as far less than
    a fresh one, which the two token counts here keep apart.
  - **The lamp's clock is not always right, and the day must not be lost
    to it.** Until the clock is set, which is when it reads 1 Nov 2026 or
    later, nothing is written: the counts wait in memory, and the journal
    says once that the tally waits for the clock. So a boot before the
    clock is set neither loses the day nor moves it. A file more than a
    day ahead of a set clock was written under a clock set ahead and since
    put right: it is brought back to today with its counts, and the day
    before it is let go unless it is the day before today.
  - **What the listening came to** (#7347: which listening can be cut).
    When a line ends with its words asked for (`SttStream::finish` for a
    request, `finished` for a stop word), it is counted (`heard_lines`).
    If no words came back it is counted as that too
    (`heard_no_words_lines`), with the sound queued on it
    (`heard_no_words_ms`). When the model declines a
    turn as not said to the lamp, the sound queued on that request's
    lines is counted (`heard_declined_ms`); the newest 32 requests are
    remembered for that, in memory only. So of a day's sound, three parts
    can be told apart: sound that held no words, words not said to the
    lamp, and the rest, which is what was answered, failed or given up.
    The parts are the sound as queued on a line, and `heard_ms` is the
    sound as sent, so they are close and not equal; a line given up
    before its end is in `heard_ms` only, and a line nothing was queued
    on is not counted at all.
  - **Only the second route's listening and speaking are counted.** The
    voice and its second-route worker both count, but only the second
    route's speech-to-text and speech call these. On a lamp whose Live
    route carries the day, the tally's sound and lines show only the
    second route's share.
  - **These are the lamp's own counts, not the bill.** Seconds of sound
    and characters of speech are what the lamp sent. What each costs is
    the relay's to say, and the relay's count of the day stays the true
    figure. A line taken from the cache of fixed lines is not sent, so it
    is not counted; a piece asked again after it failed to start is
    counted again.
  - **Not counted:** an answer cut before it ends (the service still
    counts its prompt). Counts made in the last minute before 00:00 UTC
    may be written into the new day, and those of the last minute before
    the voice or its worker stops are lost.
  - **Not yet:** the lamp does not read how much of its day the relay says
    is used, warn, or shed anything near the limit. Those are #7347's
    next parts. A reset does not wipe the file yet.
  - Tests: `day_tally::tests` (an answer's usage is read in both services'
    forms, nothing is counted until counting begins, two writers add up
    by model, a new UTC day keeps the day before and begins again, a clock
    gone back keeps today's counts, a file from a clock set ahead is
    brought back with its counts, until the clock is set nothing is
    written, a line's sound is told by what it came to, sound and spoken
    lines add up and are told with the part of a millisecond carried, a
    bad file begins again and many models are bounded, names are bounded
    and an answer without usage is still counted), and the workers' census
    (`process::switch_census_tests`), which fails if the switch does not
    reach the second worker.
  - **A day replayed off the lamp, switch or no switch** (#7664, done-when
    1: a busy-desk day against the allowance). The `chat answer` lines
    above are written with the switch off too, so a UTC day's chat
    answers can be counted again on another machine from saved journal
    pulls: `cargo run --release -p pai-voice --example day_tally_replay
    -- --utc-day 2026-11-18 PULL...`, each `PULL` a `journalctl -u
    pai-voice -o short-iso` (or `short-iso-precise`) output. Each line's
    tokens are read back as the service's `usage` and counted by the live
    tally's own rule (`day_tally::one_answer`), into the UTC day of the
    line's time; a line in two overlapping pulls is counted once. It
    prints the `thinking today (UTC)` line and the same counts as JSON in
    `tally.json`'s form. Numbers only: nothing of a line but its time and
    token counts is read.
    - **What it can't count:** the model (the line has no name, so all
      are under `journal`), the sound heard, declined turns and spoken
      lines (no line says them as the tally counts them), and anything in
      a gap between pulls. The lamp keeps minutes to hours of journal
      ("How long 20M lasts" in [install.md](install.md)), so a whole day
      needs pulls every few minutes. The session records
      (`metadata/events-*.jsonl`) carry no tokens and only the lamp's
      monotonic clock, so they can't give a UTC day's tokens.
    - **What it gains over the live tally:** a restart loses nothing, and
      an answer just before midnight is in its own day.
    - **From a lamp-side token TSV instead:** `--tsv PATH` in place of
      the pulls, a tab-separated file with the header
      `time prompt cached not_cached completion` and one row of numbers
      per answer (`2026-11-19T08:30:05+0700 15887 14976 911 26`). Each
      row is the `usage` it stands for (`cached` the cache's hits,
      `not_cached` the rest) and is counted by the same rule into the UTC
      day of its time. A row whose `prompt` is not `cached` plus
      `not_cached`, or that is not a time and four counts, is refused and
      named by its line number only. `--from <RFC 3339>`, the lamp-side
      window's start, makes the first line say which part of the UTC day
      is covered (`from 01:30:00 UTC on`, `the whole day`, `none of the
      day`).
    - Tests: `day_tally::replay::tests` (a date as days since 1970, UTC
      midnight divides the days whatever the offset is written as,
      overlapping pulls of two days count each line once, a restart mid-day
      loses nothing, words are never printed; TSV rows on both sides of UTC
      midnight are in their days, a row whose prompt is not its parts is
      refused, the `--from` window is reported, a TSV's words are never
      printed) and
      `net::chat::tests::the_replayed_tally_reads_an_answers_line_back`,
      which fails if the line's form changes and the replay no longer
      reads it.
- **A spoken ask's chat, while no hand-over is in it, gets the cold-start
  example right after the system message** (#10766 C1, always on;
  `second_provider::cold_start_example`). One fixed exchange, before the
  exchanges: a note that it is an example and nothing of it waits, a
  look-up-and-file ask, a `start_agent_task` call with no field, its
  `TASK_PREPARED`, and the read-back. It goes only in the request sent
  (`chat_for`), never in the thread, the prompt log or its byte count, so
  it stays the same from one request to the next and the prefix the cache
  holds is unchanged by it until a real start is in the messages, when it
  is gone. A written turn, a reminder, a quoted line and the round past
  the cap never get it. Details: [tasks.md](tasks.md), "A cold start is
  shown one hand-over".
- **With `PAI_SECOND_SAID_ONCE=on` words said before a call are not said
  again after it** (off unless set; the first builder at 06:56 on #1722). On
  lamp-4ace "Set a timer for one minute." got "A minute, starting now. One
  minute, counting from now — six forty-four and change.", 2 of the last 4
  runs. The round that called had said its words, and the next round, given
  the timer's result, confirmed again. With the switch, a round that said
  words before its calls tells the next round, as a system message after
  the calls' results, that the person heard them
  (`second_provider::said_once_note`). It is told to say only what the
  results add, such as the time it is set for or that it failed, or nothing.
  A round that said nothing before its calls, or a call written as words
  (which isn't said), tells nothing. The journal says `chat round N said
  words before its calls: the next round is told they were heard`. The
  check is on the lamp: the day lines' timer and reminder at 4 of 4 runs,
  one confirmation each.
- **With `PAI_SECOND_SPEECH_TAGS=on` the voice may be given an emotion
  tag** (off unless set, on in the product unit from 28 Oct, the owner's
  pick at lamp-52e6; #2901, the lead's proposal on #1711, 22 Oct). The
  first builder's played test on lamp-4ace on 28 Oct (`rUTAGS-0904`):
  35 of 37 lines answered, both misses on the hearing side, first sound
  1.50 s median and 4.25 s at most against 8001's own 1.63 s and 4.95 s,
  no tag spoken as words. The
  spoken turns' character is followed by a short note
  (`speech_tags::NOTE`), only when the voice reads tags (below): the voice reads `[laughs]`, `[sighs]`,
  `[whispers]` and `[excited]`, to be used rarely, only where a person
  would make that sound, at most one a reply. Each piece of the reply goes
  through `speech_tags::Tags` before it is said. The voice is given only a
  listed tag, the first of the reply, and only when it is ElevenLabs with
  a model that reads them (`speech_tags::READING_MODELS`,
  `eleven_v4_turbo`): `PAI_SECOND_SPEECH_MODEL` (or `tts_model`) set to
  it, and with `PAI_SECOND_SPEECH_SOCKET=on` the socket's model
  (`PAI_SECOND_SPEECH_SOCKET_MODEL`) too. The route's default,
  `eleven_flash_v2_5`, would say a tag as a word, so with it the chat is
  not told and every tag is dropped, as with OpenAI or Gemini. Any other
  `[...]` is dropped. A `[` left open at a piece's end (up to 24
  characters) waits for the next piece, so "[lau" then "ghs] ok" is said as
  `[laughs] ok`; a tag with no words after it waits for the next words. The
  lamp's words, which go to the transcript, the thread, the own-words list
  and the body, never carry a tag, so a tag never moves the body or the
  light. The journal says `speech tags: K given to the voice, D dropped`
  per reply, counts only. Off, a reply is said and written as the chat
  wrote it.
- **A name's addresses are raced, and the first to open is kept
  first** (#9658, on with no switch; `net::race`). Every client in `net`
  resolves names through it: the relay's chat, speech and warm, and
  Gemini's speech, search, history and the public JSON services (the
  Reviewer-lead's P3 on #10352). A name with more
  than one address is raced at its first lookup: two TCP connects to each
  at once (`race::SAMPLES`), on 443, given back at the first address both of
  whose connects opened, so an address is timed by its slower one. One
  connect each let the near route's far address win on a lucky sample (fast
  on about 5 connects in 20) and stay slow for 10 min (#9658 c7649598879). That address is kept for
  the name 10 min (`race::KEPT_FOR`) and put first on every lookup, so each
  new connection, the warm's included, goes to it; the rest follow as the
  client's fallback. A race that opens nothing within 1.5 s
  (`race::RACE_WITHIN`) leaves the resolver's order and isn't run again for
  10 min. On lamp-dbda on 12 Dec the near relay's connections opened on a
  ~40 ms or a ~175 ms round trip, and every request on a far one answered
  about 200–330 ms later (#9658 c7645819101). The journal says each race by
  place among the name's addresses sorted, never by address: `a
  name's N addresses raced: the one at place R opened first in T ms; opened
  by place R:T …`, as the wire probe's `address=R/N` counts them. The probe
  takes addresses in the same order.
- **A chat's connection goes back to the pool after its answer, and the
  warm is due whenever none is kept** (#9658, no switch). A relay may end an
  answer's body a few ms after its `data: [DONE]`. The answer stopped
  reading at `Done`, so its connection was dropped with the body unfinished,
  and a follow-up 10 s later paid a new handshake while the warm, by the
  clock, wasn't due. Now:
  - **After `Done`** the body's end is read in a task of its own, off the
    answer's path, for at most 2 s and 64 KiB (`chat::AFTER_DONE_WAIT`,
    `AFTER_DONE_BYTES`), so the connection returns to the pool.
  - **The chat knows whether a connection is kept.** It is when an answer's
    or a warm's body was read to its end. It isn't when an answer was dropped
    before its `Done` (a stop, a failed line), or its end wasn't read in time.
  - **With none kept, a line's warm is due at once**, whatever the clock
    says. With one kept, it waits for `WARM_AFTER` (or `WARM_AFTER_KEPT`) as
    before.
  - **An answer dropped before its `Done` warms the connection at once**, on
    a chat whose warm is in use (`Chat::warm` has run on it). It helps only
    when the next chat comes after that warm's GET has ended: a person going
    on after an early chat was started, whose final chat comes seconds later.
    It doesn't help an early chat dropped at the final words (a misfit),
    whose final chat is posted about 70 ms after the drop, in the same step
    (Builder 2's stage table, #10327 c7641090829):
    on HTTP/1 that chat opens its own connection beside the warm's (Builder 2
    and the Reviewer-lead on #10339). The journal tells the two apart: the
    `opened ahead … after an answer dropped before its end` line's time
    against the next `chat request … sent`.
  - **A response that says `connection: close` keeps none**, though its body
    was read to its end.
  - **A first try posted while an answer's body's end is still being read
    waits for it up to 40 ms** (`chat::AFTER_DONE_HANDOFF`, as #9834 did),
    and only then: a tool round right after round 1's `Done` takes round 1's
    connection. The journal says `chat: waited W ms for the last answer's
    end:` then `ended, its connection back`, `ended, its connection not kept`
    (the read failed, passed its bound, or the response said `connection:
    close`) or `not yet, the chat goes on without it`; the wait comes before
    the request's own clock starts.
  - **The chat's warm sends 3 `GET`s at once, on three clients alike**
    (`net::WARM_RACE`, #9658): the chat's own and two more made the same way,
    each with a pool of its own. The first read to its end on a connection
    that stays (not told `connection: close`) wins, and **the chat keeps that
    client**, with its connection; the others are dropped with theirs. A
    closing one wins only when none stays. Three `GET`s on one pool didn't
    work: a loser still opening waited on the pool, took the winner's
    connection when it was put back, and closed it when dropped (the
    Reviewer-lead's HOLD on #10371). On the relay slowness is per connection,
    not per address (Backend3, #9658 c7648300163: a normal-route address
    opened fast on 3 or 7 connects of 20), so one connection opened ahead was
    often a slow one, and a kept connection stays as it was opened. Speech's
    and Gemini's warms still send one.
- **The chat's client keeps an idle connection in its pool at most 25 s**
  (always, since 11 Dec; `net::CHAT_POOL_IDLE`),
  not reqwest's 90 s, counted from when the connection went back to the
  pool. TCP keepalive is reqwest's own either way (15 s, then 3 probes 15 s
  apart, and a 30 s TCP user timeout on Linux), so this changes only how
  long a connection is reused. Keepalive finds a path dropped in silence
  only after about 60 s (15 s, then 3 probes 15 s apart), past the 25 s cap,
  so the cap and #3107's ask again are the real cover (El on #3115). At
  most one idle connection per host is kept, so a warm still
  running when a chat goes can't leave two. On lamp-4ace on 22 Oct three chat requests
  never reached the relay (Backend's 02:09 on #2602), and the turn ended
  unanswered at 4.5 s. That fits a request written onto a pooled connection
  the path had already dropped, though the cause isn't shown; the cap was
  the test of it. A line whose connection the pool has let go opens a new
  one, a TLS handshake before its first word (its cost not measured here).
  Chat warms after 20 s idle (`WARM_AFTER_KEPT`), measured from the last
  request. It
  may still reuse a pooled connection, and may still be opening when a short
  line ends, so it makes a ready connection likelier, not certain. The
  other clients are unchanged. The journal says so at start. Measured by
  `chat round 1 had not begun` counts against nights without it, with the
  gap since the last request from `chat request going out` (#3107).
- **The configured voice's connection is opened as a line begins**
  if no piece or warm request went out in the last 20 s (`tts::WARM_AFTER`). Only
  when the configured voice is the lamp's one voice; Gemini's is warmed
  whenever it is. It's a GET of `<base>/models` with the key
  (ElevenLabs: `<base>/elevenlabs/models` on the proxy, `/v1/models`
  direct), read whole (at most 256 KiB), so the answer's first piece goes
  on a connection already made. No text is sent, so no characters are
  billed: ElevenLabs bills the text of speech requests, and `GET
  /v1/models` lists models. The Autonomous proxy has no route for it (404,
  `Cannot GET …`, read from the Mac on 19 Oct) and keeps the connection
  open after it, so the warming still opens it. The journal says
  `ElevenLabs: the speech connection opened ahead in T ms (HTTP S)`, and the
  first piece's line says `reused`. A warming runs beside the line and
  never holds a piece up: a piece asked while it is in flight opens its own
  connection, and one that fails changes nothing.
- **A line begun with no speech connection known idle is warmed too,**
  though a piece went within the 20 s (#1722, the first builder at 01:52 on
  21 Oct: on lamp-4ace 20 of 221 first pieces went on a new connection, first
  audio about 600 ms against about 385 ms reused, and 13 of the 20 came within
  10 s of the piece before). The connections are HTTP/1.1, one request on
  each at a time, so the last answer's pieces still streaming hold theirs,
  and a piece dropped mid-body, as at a cut-in, closes its own. `Tts` keeps
  the latest connections' local sockets, each marked idle once its answer
  is read to its end (none with `connection: close`), in use while it
  streams, and forgotten when it is dropped before its end. At most one
  warming is in flight. With an idle connection known, nothing more goes.
- **The answer's first piece goes after a few words** if no clause or
  sentence ended sooner: 4 with the configured voice
  (`CONFIGURED_FIRST_WORDS`; the first builder at 18:26: a 9-word first
  clause went to ElevenLabs 2.8 s after the words), and 6 with Gemini's
  (`FIRST_WORDS`).
- **Each line's speech-to-text socket is journaled as it is taken:**
  `request N: speech to text opened in C ms, A ms of the line's sound
  waiting` (or `kept ready`). The line's sound comes in 10 ms blocks from
  its start and waits until the socket is open, then goes at once (#1712,
  the first builder at 00:25: on lamp-4ace 8 of 12 lines' words came 0.9
  to 2.3 s after the line, `Finalize`'s answer reaching only 0.3 to 1.2 s
  of the 1.1 to 2.8 s sent; Deepgram was still hearing the burst).
- **Whose words a line's are, counted, never the words** (#1712, the
  first builder at 03:48: on lamp-4ace one line said once became two
  requests of 6 words each, the second begun with nothing played). When a
  line's words are final, after its `heard N words` line, the journal
  says `request N: of its W words, K in request M's words it cut short, J
  in the lamp's answer to request A so far` (each part only when there is
  one; `tell_whose_words`). Words are compared whole, as their letters and
  digits in lower case (`shared_words`). The same words again read as a
  replay of the line before; the lamp's own as an echo of its answer; few
  of either as someone speaking. The route keeps the words of its latest
  answer sent to the voice, with its request, for this (`lamp_said`).
- **With `PAI_SECOND_OWN_ECHO=on`, the lamp's own words heard back are
  held as its echo** (off unless set; #2997; `second_provider/own_echo.rs`).
  On lamp-4ace on 22 Oct (14:40–16:45) 8 of 214 lines were mostly the
  lamp's own words by the count above, and 5 of those 8 were answered. With
  the switch, a line begun while the lamp's answer could be heard (`Start`'s
  `over_the_lamps_voice`), or within 1.5 s (`TAIL_US`) after its words sent
  would have played to their end (the end the conversation goes on from,
  `Did::Said`), is judged against that answer, before the attention rule.
  A heard word is the lamp's own only inside a run of at least 2 heard
  words (`STRIP_RUN`) that the answer says one after another in the same
  order (the same `word_key` matching). The same words out of order are
  not its own, so this count K can be lower than the journal's count above,
  which matches words as a set.
  - **nothing but its own words, at least 3** (`HELD_LEAST`): its answer
    is held back, and the journal says `request N: its answer is held back:
    the lamp's own echo: of its W words, K in the lamp's answer to request
    A, begun over the lamp's voice` (or `within 1.5 s of the lamp's
    words`). Its verdict is held back; it gets no hum or ask-again, and
    words it cut short are answered in its place, as for any held line.
  - **one run of its own words at the line's start or end, the rest new
    words**: that run is taken out of what the model is sent, and the
    journal says `request N: K of its W words, the lamp's own answer to
    request A at its start` (or `end`) `, are taken out of what the model
    is sent`. Its own words anywhere else, at both ends, or one alone
    ("so", "no"), leave the line as heard. The heard line is still told as
    heard. Always (on in the product since the memory stack's switch-on,
    #9390, its switch removed on 11 Dec; #8570, beside #7569 and #8478), a line whose `Start` says it cut that very
    answer (`heard_of_cut`, `own_echo::Line::cut_it`) has no run taken from
    its **end**: the lamp's voice stopped where the line began, so its last
    words are the person's, and the journal says `of its W words, K at its
    end in the lamp's answer to request A, but it cut that answer as it
    began: its end is the person's, sent as heard`. On lamp-06c1 (25 Nov,
    req 416) "Cancel the reminder to water the plants." cut the reminders
    read out, was sent as "Cancel the reminder to", and was asked "which
    reminder?". A run at its start is taken out as before. The guards
    below are judged first: a cut line one of them answers is journalled
    by its reason (Jarvis's P3 on #8680); answered either way.
  - **A line that adds a word the lamp did not say is never held.** At
    most its own run at its start or end is taken out, as above.
  - **The person's line is sent as heard, never held nor cut,** when it
    begins later than the 1.5 s, has the lamp's name
    (`attention::called_by_name_on`, or only the name called), is a
    question of its own (`remarks::questions`, a `?` or a question word
    first, with at least one word not the lamp's: "Did you say five
    o'clock?"), begins after the lamp's words when they ended on a question
    ("Yes, start it." after "Shall I start it?"), or answers an offer in the
    answer's last sentence (`OFFERS`: "I can", "I could", "shall I", "should I", "want me
    to", "would you like", "do you want", "if you want",
    "if you'd like", "if you like"; "I can't" is none, and a sign-off such as "let me know if" is none). An offer covers a
    line begun after the lamp's words, and one over its voice that adds a
    word: "set a reminder for six" after "I can set a reminder for six." is
    answered. When such a line would have been held or cut, the journal
    says `…, but it answers the lamp's offer: answered as the person's` (or
    the guard that kept it).
  - **Still held:** a line over the lamp's voice that is nothing but its
    words, even an offer's or a question's ("shall I start the timer" over
    "Shall I start the timer?"), and a line of its words within the tail
    after an answer with no offer and no question. A person who repeats
    such an answer word for word within 1.5 s is held as its echo.
  Counts only, never words. Without the switch nothing of this runs.
- **With `PAI_SECOND_STT_WARM=on`, the next line's socket is kept open**
  (off unless set; `Engine::keeping_a_listener_ready`). As a line takes its
  socket, the next is opened in the background and kept with `KeepAlive`
  (every 5 s, `KEEP_ALIVE`). The next line takes it at once, so its sound
  goes live from its first block. The first line's is opened before it
  (#2135, the first builder on #1722 at 01:15: on lamp-4ace the first
  request after a start waited 753 ms for its socket, with 1,050 ms of its
  sound waiting). At an authority the worker installs with listening
  allowed and nothing kept, `Engine::listening` opens one, once a privacy
  generation, so the first line after the voice starts, or after listening
  comes back, takes it (its journal line says `kept ready`); the journal
  says `speech to text's socket opened before the first line` when it
  does. Its bounds (the first builder at 00:31):
  - **at most 3 minutes** (`KEPT_FOR`), then it is closed, so a lamp
    nobody talks to keeps nothing open; a line after that opens its own.
    The opened-before-the-first-line one is no exception: the authorities
    that keep coming don't open another in the same generation, so the
    first line after 3 quiet minutes is still cold;
  - **closed at once when listening stops** (the privacy switch, a mute)
    or the microphone's privacy generation changes (`Engine::listening`,
    from each authority the worker installs), and never used for a line of
    another generation; no audio is sent on it before a line takes it;
  - **one found closed** (`Listener::open`, `SttStream::still_open`) is
    dropped without a word, and the line opens its own as before.

  The cost is one idle socket to the relay's proxy during a conversation,
  and for the first 3 minutes after the voice starts: Deepgram bills the
  audio sent, and `KeepAlive` sends none. Tests:
  `the_next_lines_listener_is_kept_ready_and_one_closed_since_is_not_used`,
  `a_kept_listener_goes_after_its_time_or_when_listening_stops` and
  `the_first_line_after_a_start_goes_to_a_socket_opened_before_it` (with
  `no_listener_is_opened_before_a_line_outside_a_runtime`).
- **A line whose words so far end unfinished waits longer before its
  end** (always on, `unfinished_words`; #3026). A
  line's end is decided by the coordinator's detector from the sound
  alone: the silence window, or the end-of-turn model's verdict
  (`activity::TurnDetector`); no rule looked at the words. In the owner's
  test on lamp-4ace on 22 Oct (19:04–19:08) 5 of 28 lines were cut at a
  mid-sentence pause ("Lamp, I'm thinking about … going for a run tomorrow
  morning, is that a good idea?") and the second half was answered alone.
  Now:
  - **the second route's worker reads each result's words as they come**
    (`Listener::said`, interim and final) while the line is heard, and
    tells the coordinator whenever the words so far come to end on an
    unfinished word, or no longer do (`ProviderOutput::WordsEnd`, the class
    only, never the words). Unfinished is one list
    (`unfinished_words::UNFINISHED_WORDS`): a joining word ("about", "the",
    "a", "and", "to", "so", "like", "but", "or", "of", "for", "with", "my",
    and Vietnamese "và", "của", "là", "thì", "mà", "để" for a route set to
    Vietnamese) or a filler ("um", "uh"), compared composed (NFC), so a
    decomposed "và" matches. No question words: interim results rarely
    carry the "?", and "tell me why" or "show me how" are whole requests.
    A last word followed by "?" or "!" was said as an end and is finished.
    Words of self-harm are never told unfinished: they wait for nothing
    (contract 0.153);
  - **the line's speech to text keeps the fillers** (#3126): Deepgram
    drops "um" and "uh" from its words unless asked, so on lamp-4ace all
    44 held ends were `joining` and none `filler`. A
    request's line asks for them (`filler_words=true`,
    `SttStream::connect_hearing_fillers` from `Net::listen`); the stop
    words’ streams do not. The fillers are only for this judgement: the line's final
    words, and its early words for a prepared chat, have them taken out
    (`unfinished_words::without_fillers`, in the worker as the words come
    back), so the join, the not-for-me words, the name checks, the thread
    and the model read the line as before;
  - **the detector holds an end that comes due while they do**
    (`TurnDetector::words_end`) for at most 1.3 s more of quiet
    (`unfinished_words::WAIT_BLOCKS`, the first builder's guess for a real
    pause is 1.2–1.5 s). Speech in that time goes on with the same line;
    words told finished meanwhile let it end at once; when the wait runs
    out the line ends as it would have. The 1.3 s is the line's, not a
    pause's: a hold let go by a noise leaves only what is left of it for
    the line's next end, and no end is held past the silence window plus
    1.3 s of quiet. So a person who truly stopped after "um" is answered
    at most 1.3 s more per line, never on top of Smart Turn's incomplete
    wait: an end the model held as incomplete (`model_incomplete`, 1.5 s)
    is not held again. A finished line ("What's the weather in Hanoi?")
    gets no extra wait. A call's wait that ran out (`--call-wait-ms`) is
    not held again;
  - **the journal says each held end, counts only**: `pai-voice: request
    N: unfinished words (joining|filler|say_trigger) held its end N ms, more speech
    came: yes|no`; the endpoint record has `unfinished_wait_ms`, and its
    `includes_silence_wait_ms` counts the hold.

  The words come back from speech to text a moment after they are said;
  an end due before the last words are back is judged on the ones before
  them. Tests: `unfinished_words`'s own, and `tests/it/unfinished_wait.rs`
  (unfinished words wait and end within the bound, a finished question
  doesn't wait, a stop after "um" is answered at the bound, with Smart Turn
  too, a line's holds add up to the bound, words going on keep one line,
  and without words told nothing changes);
  `the_words_so_far_are_told_only_with_the_switch` and
  `a_line_ending_on_a_filler_is_told_and_the_filler_never_reaches_the_model`
  on the worker; `fillers_are_asked_for_only_with_the_unfinished_wait` on
  the query; `a_filler_ended_line_is_held_and_joined_with_what_follows` on
  the detector; `words_end_holds_the_lines_end_only_with_the_switch`
  through the coordinator.
- **A pause is judged by the words, and the sound waits for that** (contract 0.249, #12964; no
  switch). It is the first thing asked at a pause; the two bullets around this one, Smart Turn's
  verdict and its waits decide only when nobody can be asked.
  1. The detector tells a pause the moment its sound would go to Smart Turn
     (`TurnDetector::pause_to_ask`): `ProviderInput::Paused` with `until_us`, when the last speech
     before it was read.
  2. The worker asks speech to text for all it has (`Finalize`), and says those words on
     `hearing/line` with the same `until_us`.
  3. `pai-mind` answers on `call/pause`, and `ProviderOutput::PauseJudged` brings that to the
     detector. **`yes`**: the line ends with the next block (`basis: "words_finished"`). **`no`**: it
     stays open, however sure the sound is; the mind asks itself again while they stay quiet, and
     may still say yes. **`not_known`**: the sound decides, as before.
     A `no` or `yes` that comes after a `not_known` still counts.
  4. Speech makes an answer about the pause before it say nothing.
     Only the lamp's name so far, and the rest waited for (`--call-wait-ms`, `TurnDetector::name_heard`):
     nobody is asked. The name alone is whole, and a question after it would come over the lamp's answer.
  5. Answered `no` to the last, a line is over at the longest one may be, as today (120 s).

  Every pause taken gets an answer. The worker says `not_known` itself when the line has no words,
  or words of self-harm (they are answered at once, contract 0.153, so nothing may put off the line's end),
  speech to text doesn't answer in as long as it is given for a line's end, the bus lists no
  `pai-mind`, or no longer the one that was asked (it stopped, crashed or began anew), or the hearing didn't say the words after all
  (`pause_judged::nobody_asked`); the coordinator, when the line's session is gone or its
  end was sent already. All in `pause_judged.rs`, but for the detector's part (`activity.rs`).

  **A voice that goes on talking behind them** (a radio, a television) leaves no pause. When it talked
  before the lamp's name too, the line ends all the same (`asker_gone.rs`, sound only, nothing on the bus):
  1. From `name/heard` on, the line's sound is compared with itself: the pieces before the name are the
     other voice's, the sound from the name on is the asker's. Every half second the newest piece gets a
     print from a `pai-same-voice` child of its own (beside `PAI_SAME_VOICE_MODEL`, one print at a time).
  2. Once that piece is more like each piece from before the name than the asker is like any of
     them, or like the piece, the asker's voice is gone. It is a comparison and has no bar.
  3. The sound from the name to there is read alone, so none of the radio's words are in it, and `pai-mind` is
     asked of these words as at a pause, with the time their voice went as `until_us`. After a "no" it is
     asked once more with the rest of that piece. A "no" to that too, and a whole piece since that has none
     of that sound and is the other voice's: words after the last end of a sentence are then taken for that
     voice's, and it is asked of the rest (`whole_sentences`).
  4. **`yes`**: the line ends with the next block (`basis: "asker_gone"`,
     `ProviderOutput::AskerFinished`), and its words are the asker's alone. **`no`** or **`not_known`**:
     it stays open, and ends as it did before. Words of self-harm wait for nobody.
  5. The voice talks on, and that is the next line. Nobody called the lamp in it, so the answer to the
     asker waits for none of it: once the answer is there, that line ends (`ProviderOutput::AnswerReady`),
     and what comes until the answer is said opens the one after. Called in it, the lamp waits as for anybody.
  6. That voice talked before the lamp did, so it is not cutting in: it neither takes the turn from that
     answer nor makes the lamp fall silent for it (`others`, `PlaybackMask::others_talk_on`). Calling the
     lamp takes the turn at once; its button and a touch stop it as ever. **A word without its name does not,
     "stop" neither, until that answer is over:** as it is said, nothing tells it from the other voice's.
     After a sound of nobody's, anybody still cuts in.

  It can't be told, and the line ends as before (when that voice stops, or at the longest a line may be):
  without the lamp's name, when the other voice wasn't in the same line for a piece's length before the
  name, when a radio changes its speaker just as they stop, or without the same-voice model.
- **A line that opens by naming a phrase is unfinished too** (#10046, no switch of its own: the product
  owner's yes on #9961). The line's words so far (all its segments: a
  pause of 300 ms or more starts a new one; a result not yet final is
  replaced by the next, so a revised first word is read as revised) that
  open it with "when",
  "whenever" or "if", then "I say", then at most 3 words
  (`unfinished_words::SAY_PHRASE_MOST`), with only a greeting, the lamp's
  name or a filler before them ("Hey Lamp, when I say ocean,"), are told as
  class `say_trigger` (`unfinished_words::names_a_phrase`), and the
  detector holds a due end there by the same wait and bound as above;
  nothing else changes. An ask that says the act first ("Flash the light
  when I say party.") is whole and waits no longer, also when a pause
  splits it before "when", and so is one with a comma, ";", ":", "!" or
  "?" (inside quotes too) inside the phrase's words and a word after it
  ("When I say night, lights off."); a "." there is not taken, since the
  service ends a segment's words with one. A last word with a class of its own keeps it. The rule is
  English only, and the one rule here that reads more than the last word.
  Why: on 11 Dec 15 of 23 phrase-ask tries (f31–f42) were cut at the comma
  (`kit-10046-report/gap-1211-hermes-rest.md:24`), a pause of 0.28–0.44 s
  on the say clips measured (s05, s13, f33, w03;
  `kit-10046-report/gap-1211-jade-art.md:39`), which a confident verdict
  ends at 400 ms, so round 1 and the make saw only the act; with
  `PAI_SIMPLE_CALL` the cut words were not joined back (since #10680 they
  are, in the private room, when the line let out cuts a part already asked
  whose answer never played and whose turn sent no call that acts, within the join's 3 s;
  never a part cut before its verdict). That the 1.3 s
  bound covers the pause with room to spare is not measured on a lamp, and
  the kit's clips are a TTS voice (ElevenLabs, kit-10046/clips/render.sh): a
  person's pause may differ. The 1.06–1.26 s "began N ms after them" in the
  split note (14 of 16 gaps, one 1900 ms; kit-10046-report/gap-1211-hermes-rest.md:24)
  is not the pause:
  it is taken on the worker's clock, from the cut line's end to the next
  line's start as the worker handles them. Its cost: a person who really
  stops after "when I say hello", or says a short ask with none of those
  marks ("When I say night lights off.", or "When I say ocean." then
  "Lights off." as its own segment), is answered at most 1.3 s later;
  and a pause inside the phrase that the service ends with a comma ("When I
  say movie," then "time,") reads as the act begun, so that line is not
  held, as before this rule. Tests:
  `a_line_opened_by_naming_a_phrase_is_unfinished` (the 23 corpus asks'
  first halves), `an_ask_ending_on_the_clause_is_finished` (20 asks that
  end on the clause), `a_whole_line_with_say_is_finished` and
  `the_say_trigger_class_is_named_say_trigger` in `unfinished_words`;
  `words_naming_a_phrase_are_told_only_when_they_open_the_line` on the
  worker ("When I say" growing to "When I say ocean," told once; "Flash
  the light when I say party." never told; the same with each result a
  segment of its own; "Win I", not final, then "When I say ocean," told
  `say_trigger`).
- **With `PAI_SECOND_EARLY_FINALIZE=on` a line's words are asked for at a
  pause** (off unless set; the first builder on #1722, 20 Oct 07:20 and
  07:36). On lamp-4ace Deepgram never ends a line itself: the lamp's quiet
  tail (its noise floor, the canceller's residue) isn't silence to its
  `endpointing=300`, so every line's end sent `Finalize` and waited
  270–300 ms, and the early words were a stale interim. With the switch:
  - **the coordinator's own quiet count** (`TurnDetector::pause_blocks`, no
    second detector) at 150 ms of a pause, once a pause and only after
    300 ms of speech since the last ask, so a halting speaker doesn't cut
    the service's segments every word, sends `ProviderInput::Paused`
    (`coordinator/early_finalize.rs`);
  - **the second route asks for the words so far** (`Listener::flush`,
    `SttStream::paused`, a `Finalize` with the stream kept open). Speech
    that goes on comes as new finals, appended in order;
  - **at the line's end**, if that answer came, its finals cover the
    line's sound (`covers_the_sound`, the rest quiet) and no block since
    the pause's `Finalize` was over the absolute floor (`SOUND_FLOOR_RMS`:
    a soft last word, however far under the line's peak, is kept, Jarvis on
    #2102), they are the line's words at once, with no second `Finalize`
    (`words from=flush` in the journal's end line). Otherwise the end asks
    as before;
  - **the pause's answer gives the line's early words** when it comes
    before the line's end, its finals cover the line's sound, and nothing
    over the floor has come since (the first builder on #1722, 20 Oct
    11:36). With `PAI_SECOND_PREPARED` the chat is begun on them then,
    and kept when the line ends on the same words (`words from=flush`).
    How long before the end that is depends on when the line ends: on
    lamp-4ace's lines that ended on the pause's answer (#2135, 10:10–10:13)
    it came 158–233 ms before the end on six of seven, and 4 ms on one. A
    line that ends at 400 ms of quiet, with the answer later than 250 ms,
    gives none (the reviewer on #2171). The journal's "kept, begun N ms
    ago" gives each line's head start. Sound over the floor after the early
    words takes them back at once (`Early::Resumed`), so the chat begun on
    them stops rather than running on to the line's end; round 1 is asked
    on the line's final words as before. An answer only after the end gives no
    early words: the line's words are at once then anyway. Each such pause
    begins one chat, so a line that pauses twice and goes on may ask
    twice;
  - **a pause's answer that comes after the line's end** is taken the same
    way (#2135). On lamp-4ace the end comes 400 ms into the quiet
    (`smart-turn-fast`'s confident "finished"), 250 ms after the pause's
    `Finalize`, which Deepgram answers in 220–450 ms; on the first run 6
    of 19 lines said `words from=flush`. The end still asks, but the
    service answers in order, so the first `from_finalize` result while a
    pause's is due is the pause's. With the rest quiet and covered, its
    finals are the line's words, `words from=flush`, its answer timed from
    the pause's `Finalize`. After the end, a pause's answer is also told by
    where it ends: no further than its `Finalize`, where the line's own
    reaches past it, so a pause's answer that never came doesn't make the
    line's own taken for it (`a pause finalize never answered`). With a
    word after it, or short of the sound,
    the line's own answer is waited for as before, and that answer alone
    can send `CloseStream`;
  - **the end line says the pause:** `pause finalize at N ms` (where in
    the audio it went), `answered` or `unanswered at End`, `sound after
    it` (a block over the floor), and the loudest block after it in dBFS,
    from which a busy room's floor would be set. A line with no pause says
    nothing of one;
  - **not the stop words' stream**, which
    never takes a pause's answer as its end. The Live worker takes nothing
    from `Paused`.
- Near scores are for diagnostics. The recognizer’s opening word reaches
  the model unchanged, including names and family terms.

- **With `PAI_SECOND_QUIET_HELD=on` the quiet after a pause isn't sent**
  (off unless set; needs `PAI_SECOND_EARLY_FINALIZE=on`; the backend on
  #2135 and the first builder on #1722, 21 Oct 13:1x). Deepgram bills each
  second of audio sent, and the wait before a line's end is decided (0.4 s
  for a confident line, 0.6 s on the window, up to 1.5 s for an unfinished
  one) was streamed as quiet. With the switch (`QuietHeld`, `net/stt.rs`):
  - **after a request's pause's `Finalize`**, blocks at or under the
    absolute floor (`SOUND_FLOOR_RMS`, about -60 dBFS) are held on the lamp,
    up to 10 s; that `Finalize` has already asked for everything before it;
  - **a block over the floor**, however soft, ends the hold: the held quiet
    goes first, in order, then the block, so the service's audio stays
    whole and no word is lost. The hold starts again only at the next
    pause;
  - **at the line's end** what is held is dropped, never sent, and the end
    line says `quiet held back N ms`. A pause's answer then covers all the
    audio sent, so such a line usually ends `settled`, with nothing more
    asked for;
  - **not the stop words' stream** (its flushes hold nothing). A busy room whose quiet is over the floor holds nothing, by
    design.
- **The chat starts without `CloseStream`'s round trip when it can.** It
  never starts before the coordinator's end of the line: speech to text's
  own end of an utterance comes after 300 ms of silence and would answer a
  person still thinking. But when final segments covering all the audio
  came before the line ended, the words held are the
  transcript, and the chat starts as soon as the end of the line does.
  Otherwise `Finalize` asks for the final words and they are taken as
  soon as they come, up to 1 s; a proxy that does not answer it falls back
  to `CloseStream`'s answer, up to 15 s in all. Host tests on the paused
  clock (`net/stt.rs`), against a scripted 800 ms `CloseStream` round
  trip: 0 ms to the words with finals covering the audio before the end,
  0 ms with an at-once answer to `Finalize`, 50 ms + 800 ms when that
  answer is short of the audio sent (the rest from `CloseStream`), and
  1 s + 800 ms when `Finalize` is ignored. Two more hold the whole line in both arrival
  orders: an utterance ended before more audio was sent, and an older
  final arriving after `Finalize` and before its answer. On lamp-52e6 (2026-10-15 23:30, four played questions) the
  company proxy passed `Finalize`: every turn took `words from=finalize`,
  and the last words came 246 to 321 ms after the line's end, against 564
  to 662 ms with `CloseStream` at 23:00. Why a turn waited is
  journaled once, without words, when the words are in: "pai-voice second: request N at the line's end:
  settled=<bool>, speech_final=<bool>, finals cover <ms|none> of <ms> ms
  sent, pending=<none|interim D ms after the last final|speech_started D
  ms after the last final>, last final <T ms before End|none>[, pause
  finalize at <P> ms, answered|unanswered at End[, sound after it],
  loudest after it <L> dBFS][, a pause finalize never answered][; closed by
  the service <C> ms after finalize, before its answer: settled=…, finals
  cover … of … ms sent, …, <W> words][, <W> words before the wait, sound to
  <S> ms][, close asked: last words <in Q ms|none>, last final <in Q ms to E
  ms|none>, the close <came|not waited for> at <Q> ms][, finalize answered in <A> ms to <E>
  ms|, finalize unanswered], results <N> with words, <M> without, words
  from=<settled|flush|finalize|close_stream|closed_early>[+interim][, the
  rest quiet: sound to <S> ms], peak <X.X> dBFS, rms <Y.Y> dBFS, clipped
  <K>, over the floor <P%|none>", the words naming which path gave them.
  The last four, on every request's line, `results 0 with words` ones
  too, are the level of the audio sent to speech to text for that request
  (#8776): the 16 kHz samples after the canceller that the service got,
  counted where each block goes out (quiet held back after a pause is not
  sent and not counted). The peak is the loudest sample and the rms is over
  all of them, both against full scale (-120.0 for none); clipped counts
  samples at 32767, -32767 or -32768; over the floor is the share of the
  samples sent that were in 20 ms blocks whose level
  (`ring_face::level_of`, by rms) reached the diagnostic reference.
  Older units pass `--faint-floor-db` for this comparison, relayed as
  `--sent-floor-level <level>`; `none` without that option. A
  running peak, sum of squares and counts, kept from the stream's start,
  told once at its end. `closed_early` is the service
  ending the stream after `Finalize` and before its answer, with no
  `CloseStream` asked: the turn goes on with the words so far, and the
  part in `;` says when, how far the finals reached at the close and how
  many words there were, never the words, so a line that lost its end shows
  (the reviewer on #1954). The results count every
  result the service sent, interim and final: none with words says the
  service heard no words at all (#1712: on lamp-4ace on 19 Oct at 15:21 the
  owner's line had finals covering 3.07 of 3.79 s and no words). `+interim`
  says the last interim result's words were kept, its finals having come
  without them. D is audio time from the last final's end to the pending interim's end or
  `SpeechStarted`'s timestamp (negative: inside audio a final already
  covers); T is wall time since that final arrived. A is how long
  `Finalize`'s answer took, and E where in the audio it ends: short of the
  ms sent, the rest came from `CloseStream` (not told when the words had
  settled and no `Finalize` went). `CloseStream`'s words are taken once
  they cover all the audio sent, without waiting for the socket's close
  (#1712: on lamp-4ace on 19 Oct most lines took `close_stream`, 0.8 to
  1.0 s after the line, against 275 ms for the one that took `finalize`).
  A request's words are taken too when they cover its sound and only its
  quiet end is left, as `Finalize`'s are (#12831, 25 Dec). `close asked`
  tells, from when `CloseStream` went, when the last final with words and the
  last final at all came, where in the audio that one ends, and when the wait
  was over: so a wait for the words is told from a wait for the close.

- **The first words go early.** Until some of the answer is on its way, a
  clause of at least four words ending in a comma, semicolon or colon is
  said on its own (`Sentences::clause`).
- **The chat is given the person's last exchanges.** Up to twelve, each said
  within ten minutes (six and five minutes before #1693: a long talk's quiz
  rules left them), as user and assistant messages after the system
  message: a Live session keeps its own, and "and how many people live
  there?" needs the one before (on lamp-52e6, without it, "there" became
  the lamp's own city). They are read from the thread (`Thread::recent`),
  under the same lock as its recall and after its forgetting and reload
  (`thread::current`), so they are only the person's at the lamp and never
  something forgotten. The route keeps no copy of its own.
  Its calls are not kept, so while a task this voice prepared waits for
  the person's yes (`agent_tasks::pending_note`, within `CONFIRM_WITHIN`),
  a spoken request is told so beside its words, with the tasks part on:
  without it, on lamp-4ace on 19 Oct, the yes was taken as a new
  hand-over, asked about again and never started.
  With `PAI_HISTORY_KEEPS_CALLS=on` (on in the product since 3 Nov) the
  functions a turn ran are kept with its exchange (`Thread::called`,
  `Engine::keeping_calls`, `second_provider::kept_args`): one made with
  no arguments (the light's and the volume's steps, on, off, mute), and
  a light's or volume's call (`light_*`, `volume_*` but the app's two,
  as `pai_actions::is_short`) or a Schedule's (`set_timer`,
  `set_reminder`, `repeat_reminder`, `list_reminders`, `cancel_reminder`,
  `snooze_reminder`: `tools::SCHEDULE_NAMES`, `pai_actions::schedule::NAMES`)
  with its own arguments, `light_colour {"colour":"red"}`, `set_timer
  {"text":"Timer","seconds":60}`, at most 256 bytes of compact JSON
  (#5045(a): with colour turns told as words alone, "Make the light red."
  was answered "Done." with no call on lamp-52e6 at 9730; on lamp-52e6 at
  9928 on 4 Nov, with timers kept not at all, "Lamp, set a timer to one
  minute." made no call and said "Timer set. It rings at 9:39 am.", the
  earlier reply copied with a new time, and no timer existed). A kept
  call's arguments live only in the thread in RAM, as the exchange's words
  do, and are never journalled. The history tells such an
  exchange as a round with calls goes: the person's words, an assistant
  message with the calls (each with the arguments it was kept with, ids
  `kept-<request>-<n>`), one `tool` message for each saying `(done
  earlier; its result was not kept)`, then the lamp's words
  (`worker::messages_marked`). Without it every earlier action reads as
  an ask answered in words alone, and the model copies that: on build
  9699, "Lamp, you're a bit loud." was answered "Turning myself down a
  step." with no `volume_down` call in 4 of 14 action lines, and nothing
  changed. Only a call that ran and answered with no error and no keep
  refused is kept, never `more_functions`, and never one declined, held,
  refused, or of a due reminder's or an add-on's quoted line. A call
  answered with an error is kept bare as failed then
  (`second_provider::FAILED_THEN`), never told as a call: the lamp's
  words of its turn are followed by a system note,
  `second_provider::failed_then_note`, "(For you to know: in that turn
  <names> answered with an error. What you said there was about that one
  try, never how things stand now: for a new ask, call the function
  again, and say you couldn't reach or do something only when a call in
  your own turn failed.)". On lamp-9adf at 13929 (17 Nov 23:20) three
  asks in a row, sunrise in Hanoi, VnExpress's headlines and Apple's
  stock, got `calls=none` and "I couldn't reach … just now", the
  weather's own failure words carried in the history as the lamp's words
  alone, a search never tried included. A move refused because the body
  was down (pai-skills' `CANNOT_MOVE`, "I can't move right now ...") is
  kept as could not move then (`second_provider::COULD_NOT_MOVE_THEN`) and
  told after the words as `second_provider::MOVE_THEN_NOTE`: that moment
  only, call it again when asked (#8640: on lamp-52e6, 26 Nov 07:51, after
  ten such refusals and the body back, seven "dance" asks got
  `calls=none`). The refusal's words reach the voice as pai-skills
  wrote them (`use_skill` adds nothing to an error), so the match is on
  their start. The exchanges after it that were answered in words alone,
  until one with a call that ran, are the same down spell and are told
  the same note after their words (`worker::history_told`; #8640's row on
  lamp 16345: the model copied those words-only answers and called no
  dance once the body was up, 0 of 20). While such a refusal is kept and
  the body can move now, the history ends with
  `second_provider::MOVES_AGAIN_NOTE` ("your body can move again now ...
  true then, not now"), on each request, as the move-then notes are: the
  row's next run, with only those notes, still got 0 of 10 ("my arm and
  head are stuck"). Whether the body moves is read every second from the
  bus's kept `robot/health` (said within 15 s: the body neither missing nor
  at error or stale) and `body/limits` (within 30 s: not unable to stand),
  as pai-skills judges a move (`pai_skills::body_down`), by
  `worker::body_task` into `worker::BODY_MOVES` with
  `PAI_HISTORY_KEEPS_CALLS=on` and the bus; unread or unknown, it is not
  told. The calls go with
  the exchange the lamp's words were filed under, so they are told only
  to that scope's turns; a request with no kept words keeps none, and a
  forget drops them. They are not written to the thread file (an older
  build would set the file aside, #1505): after a restart, earlier
  exchanges are words only. A skill's call through `use_skill` is kept
  with its `skill`, `choice`, `flag` and `kind` only (`SKILL_KEPT_FIELDS`:
  a skill's name, a word from its own list, a yes-or-no, a word from its
  kinds, #6543), and only when it
  has no other field, its result told "(done earlier: the skill ran then.
  The rest of its result was not kept. A new ask for it needs its own
  call.)" (`SKILL_RAN_EARLIER`; #7076: on lamp-52e6 on 14 Nov a second
  "Lamp, I'm unplugging you now." 8 s after a prepare-unplug run was
  answered in words, `calls=none`, the earlier asks told as words alone).
  Any other call that took arguments (a keep, a skill's by its own
  function) is never kept: its arguments are the person's words, and told
  bare it would teach calling it bare (Fourteen's P3 on #5018). A light's,
  volume's or Schedule's call whose arguments pass 256 bytes is kept bare
  if its function takes none, else not at all (every Schedule function
  takes some, so a reminder with a long text is not kept). A service
  write (`service_write`) is kept with only its fields that are no one's
  words, `service`, `action` and `send_id` (`WRITE_KEPT_FIELDS`), never a
  recipient, a subject, a body, a title, an event's id or the person's
  `said`, and its `tool` message tells its status in place of `(done
  earlier; its result was not kept)`: prepared, the read-back the lamp
  said next came from the call and waited for a yes (`WRITE_PREPARED`);
  done by the service (`WRITE_DONE`, `services::went`); or not done
  (`WRITE_NOT_DONE`) (`kept_result`, `KeptCall::result`). On lamp-06c1
  at 11913 on 11 Nov, with each earlier write told as words alone, its
  read-back and its "Added", the second create, move and mail of one
  conversation were read back by the model itself with no call, the mail
  word for word as the services' own. A hand-over's `start_agent_task`
  (`kept_start`, #10766) is kept only when it was asked with a task and
  prepared the task or handed it over; never a session opened with no
  work (#6274), work already waiting, or a refusal. It keeps only its `who`
  and `where`, each only when it is on the function's own list
  (`START_KEPT_FIELDS`), never its `task` or `session`. The code's own
  hand-over (`handed-<request>`, the heard words as its task) is kept with
  `who` the agent those words named, and not at all without one: never
  bare. A model's own start keeps only the `who` and `where` it gave, so
  it can be told bare; the result's "a new ask needs its own
  start_agent_task with the whole ask" is the guard against a task-less
  call copied from it. Its `tool` message says "(done earlier: prepared,
  nothing started; the read-back the lamp said next came from this call
  and waited for a yes. The rest of its result was not kept. A new ask
  needs its own start_agent_task with the whole ask.)" (`TASK_PREPARED`);
  `TASK_HANDED_OVER` when the start handed the task over; the plain kept
  result when the person's yes came in the same turn and the model was
  told to confirm it. Before, each earlier hand-over was told as the ask,
  the lamp's read-back in words and the answer, with no call, and the
  model copied it: round 1 read the next task back in words and called
  nothing. At most 8 calls an exchange, each
  name with the same arguments and status once. With
  `PAI_CONVERSATION_ROOM_LINES_TOLD` on, a room exchange's calls reach a
  person's history with its words. A chat that refuses round 1 (a status
  not 429 or 5xx) with kept calls in the history is asked once more
  without them, in words only (`without_kept_calls`, the Reviewer-lead's
  P2 on #5018). Off, the history is as before, byte for byte. While no
  start is in the history or the turn's rounds, a spoken ask's request
  also gets one fixed hand-over before the exchanges, built by
  `kept_start` as a kept start is but with no field at all (the
  cold-start example, #10766 C1, `cold_start_example`); it is never kept
  or told as a turn, and a round 1 sent with it and refused with a 400 or
  422 is asked once more without it. Details: [tasks.md](tasks.md).
  The system message also carries the scope's thread text, its exchanges
  of the last ten minutes as "Person: …"/"You: …" lines after a note
  ("A moment ago…", `Thread::recall_for`), so without more each exchange
  in the history is told twice (#6218: a long talk's prompt near 14k
  tokens). With `PAI_HISTORY_SAID_ONCE=on` (off unless set, on in the product
  unit, C131) the thread
  text leaves out every exchange the history of the same request tells,
  matched by its place in the thread as the history picked it
  (`Thread::recent_picks_for`, `Thread::recent_picks_told`,
  `Thread::recall_for_leaving_out`): only the scope's exchanges the
  history did not take stay, after the note for its newest exchange, and
  with none left there is no thread text; the running summary is still
  told. A scope keeps twelve exchanges, as many as the history takes, so
  the thread text is left only when the room's lines
  (`PAI_CONVERSATION_ROOM_LINES_TOLD`) take some of the history's
  places. Scopes, the withheld name and the byte budget are as with it
  off; off, the thread text is told whole, byte for byte as before.
- **What a stored running note holds is not told again as thread lines**
  (#6218, C131; `PAI_HISTORY_AFTER_NOTE` is retired, read by no code: this
  is always on with the running summary). With
  `PAI_CONVERSATION_SUMMARY` on, a turn's system message tells its scope's
  running note ("Earlier in this conversation"), then the thread's lines,
  and the chat is given the newest exchanges as history. The exchanges the note holds are left out of the thread's lines, but
  only once the job that gave them had its note kept (`Thread::folded`),
  and only while that note (its lineage, at the version they were folded
  into or a later one) is the one told: a dropped, failed, empty or
  forgotten job, or no note told, leaves every exchange told as before.
  The history is never shortened by the note (#11506): every utterance
  carries the last 12 exchanges of the last 10 minutes word for word,
  their kept calls with them, whatever the note holds; the room's lines
  told to a person stay; a withheld name is taken out as before. The mark
  is RAM only, as the note is: after a restart everything is told in full
  ([conversation-thread.md](conversation-thread.md)). With
  `PAI_HISTORY_SAID_ONCE` on too, the thread's lines leave out both the
  folded exchanges and those the history tells.
- **A tool call knows whether it was heard.** The engine passes `heard`
  to the tool runner: true in a spoken turn, false in a written one, as the
  Live route does, so a yes to prepared work cannot come in a turn the lamp
  wrote itself (`agent_tasks::may_confirm`).
- **A written request stays with its answer as a note.** When the lamp
  begins a turn itself, the request's text is kept on that exchange in the
  thread (`Thread::written`, a `written` field in the file) and given to the
  next chat as a system note ("A note you were given in writing, not words
  anyone said: ..."), never as a user message. A person who said nothing
  sends no empty user message. A Live session's recall is unchanged: it is
  not read the note. While it waits for its answer the note is bound to its
  request and to the person the turn is answered for: only that answer
  takes it, an answer to a later request (the written one was retired or
  failed) drops it, and a forgetting drops it too.
- **A request going on from one given up is asked as one.** When a
  request's end went early (`--early-end-ms`) and the person spoke again,
  the successor's start carries `continues_cut_off`. Gemini, which heard
  both, is told so (`CUT_OFF_NOTE`). This route never heard the first one
  inside the second: the chat is asked with the given-up request's words
  before the successor's, while what is told as heard stays the
  successor's own words. Only the words of the request begun just before
  it, in the same session, are taken, and the words last heard are dropped
  at every start, so none are kept for a later request. A request given up
  before its speech to text finished has no words to give: its successor is
  asked with its own words alone (the reviewer on #1168).
- **A cut-in and a stop** (#1712, item 4 of the first builder's 20:15):
  - **A cut-in (removed in Brain v3):** no line is told it cut in now, and
    no cut answer is marked in the history. `PAI_CUT_IN_TOLD` was read
    through the simple call, which held it off; the switch, the worker's
    `--cut-in-told`, `Marks::cut_in`, the notes' place last in the list and
    their words are gone. As it was: a
    line begun over the lamp's audible answer (`over_the_lamps_voice`),
    and not the first after a stop, which is told the stop instead, is
    told `cut_in_told::NOTE`, last among the notes, right before the
    person's words. It is known from the line's start, so a chat
    begun on its early words (`PAI_SECOND_PREPARED`) is asked with it
    (after the memory's note, as round 1 tells them) and kept; a note known only later (a stop's, a
    follow-on's) still drops that chat. The note asks a short "Okay, I'll
    stop." alone for a stop or wait, a few words ("Oh, sure —") before any
    other answer, and where it was before going back (#3997's cut-in
    proposal, `docs/not-speech.md`). The function `wait_words::only_a_stop`
    treats "Hold on a second, Lamp." as a bare stop. A stop with another
    request ("Hold on, hey Lamp, make the light a little warmer") gets
    `cut_in_told::ASKED_MORE` through `stop_words::a_stop_and_more`.
    That note gives only the facts (they cut in, it stopped, it goes back
    only if asked), with no stop sentence and no first words ("Oh, sure —")
    or their example, so the ask reads as a plain ask: told the whole, that
    line was answered "Okay, I'll stop." with no call 8 times in 29 core
    gates, and told the first words it still got no call in about 35 of 146
    tries (#7285). The early words' chat chooses by its own words the same way
    (`cut_in_told::note`). An
    answer cut and kept as heard is followed in the history by
    `cut_in_told::CUT_HERE`, so a later "go on", told no note, says where
    it was and goes on from the cut (`worker::messages`).
  - **A cut-in's prompt, for diagnosis** (`PAI_CUT_IN_PROMPT_LOG`,
    #6218 step 1): removed on 11 Dec (Queue #9075). The debug switch put
    the words people said in the journal and was in no product unit; no
    cut-in's prompt is journaled now.
  - **A stop, or a cut-in with no words** (not-speech.md, "A stop is met
    with quiet"): a stop over the lamp's answer, or begun within
    `spoken_stop::JUST_AFTER` (3 s) of its end, ends it and says nothing
    (`PAI_SPOKEN_STOP_ENDS`). Answered `spoken_stop::LINE`, with no switch,
    is a stop said to the lamp while it is quiet with a skill run this
    worker asked under way (#8475, `made_run::quiet_stop_said_to_lamp`;
    not-speech.md, "A stop is met with quiet"), whose `StopAnswered`
    also ends that run; a cut-in that ended the
    answer and came back with no words, in a quiet room, is answered
    `cut_in_wordless::LINE` (`PAI_CUT_IN_WORDLESS_ASKS`), except while a
    skill an earlier line asked for by voice is still being made or its
    line is still to be said, for at most `make_skill_local::longest_make`
    (2 minutes; 12 minutes 30 s with the lamp's agent's make,
    `PAI_MAKE_SKILL_AGENT`) after its call (`Shared::quiet_for_a_make`, lamp-9adf, 11
    Nov; skills.md, "A cut while it is made"). Then the lamp stays quiet.
    A sound with no words that cut an answer is told to the mind with how much
    of it was heard; whether to go on is the mind's to say. A cut-in whose
    final words came back empty but had words on the way is taken as that
    stop when they are one. Other partial words permit a repeat question. Neither is asked
    of the model; the question is rendered ahead (`FixedClips`) and played at once
    as the lamp's words, the journal saying "a stop said over (just after)
    the lamp's answer: nothing said" or "a cut-in with no words ended the
    lamp's answer: answered …", then "first answer audio … its fixed
    line".
  - The journal says each: "it began over the lamp's answer, and the
    model is told so (NOTE)" (or "(ASKED_MORE)": the cut-in note sent,
    #7285), "the model is told it may follow on from what the
    lamp said" (or "… in a busy room; the model is not told …"), "only
    the lamp's name was said, and the model is told so", and "… no words
    of it came back: asked as the name".
  - While a service write waits for consent (`services::awaits_an_answer`),
    an admitted detector call with no words or carried question gets a
    fixed “I'm here.” in the selected language (#10573). The call skips
    the wait for another line. Its reply uses `services::answered_in_place`.
    No model or tool sees a confirmation from it. A later answer still
    needs the usual owner and consent checks. See
    `a_wordless_call_between_a_read_back_and_its_yes_keeps_the_write`.
- **The first request after a stop is told of it.** The first request
  after a hand or the head stopped the lamp carries `after_stop`. Gemini is told so with `STOPPED_NOTE`. This
  route gives the same note as a system message just before the person's
  words, in that chat only, so the stopped story is not begun again.
  A request with `after_stop` that is never asked (it heard nothing, was
  held as a short sound or not said to the lamp, or was replaced before its
  chat) leaves the note to the request begun right after it in the same
  session, so a cough after a stop does not use it up (the reviewer on
  #1175). It is told once, with the chat that is asked, and again to a
  request going on from that one (`continues_cut_off`), which was given up
  after it was asked. It is never told more than 2 min after the request
  that carried it began (`TELL_STOP_WITHIN_US`, as the coordinator).
- **Each turn is one person's**, as a Live session is since #775: before
  the chat, the thread is opened for whoever the eyes count at the lamp
  (`Sessions::open`, read only as the turn opens: someone else known after
  10 s with the one before unnamed, or at once when the one before was
  last named 30 s ago or more), and that person's kept things are asked
  for. With
  Days memory, the note is asked once per run of turns for one person.
  A run ends when the person changes or the worker restarts, and (always,
  since 11 Dec; #1693 (1), C20) when no turn
  was told for ten minutes (`thread::REMEMBERED_FOR`, after which the
  thread's exchanges aren't told either). The next turn then asks the note
  again as a new session, so the same person back the next morning can be
  asked about an open thread (`PAI_MEMORY_THREADS`). Quiet is counted from
  the last time a turn was told, so a long conversation, or one turn's
  several asks (its prepared chat, then its rounds), never reopens it. The
  ask is the one a person change already makes; the old session is closed
  by the memory's own queue, off the turn. Tests:
  `worker::tests::after_ten_quiet_minutes_the_same_persons_next_turn_asks_the_note_again`,
  and the thread told after a quiet in
  `worker::memory_switches::with_the_memorys_switches_the_second_route_forgets_tells_a_thread_and_lists_rules`.
  - **After something kept** (#2540, from Fourth's replay of the forgotten
    name on #1722): a `remember` the store keeps, told or not, marks the
    run's note (`DaysClient::kept_since_note`). The run's next turn asks it
    again, the same ask, so a name told mid-run is in that run's later
    turns, not only in a recall the model may never ask once the 300 s of
    exchanges have gone by.
  - **Its journal** says "something was kept: this turn asks the memory's
    note again", once for each turn that asks again.
  - **Not asked again:** a `remember` the store refused, and a recall. A
    confirmed forget follows the existing journal-resume policy
    (`wants_fresh_session`, `PAI_MEMORY_JOURNAL_RESUMES` and its backoff).
  - **Asked as the line begins, never on the worker's loop** (lamp-4ace,
    22 Oct 17:45: asked as the line ended, the note held the worker's one
    thread about 300 ms, missed its turn by 60 ms, and none was asked again
    for 30 s). A line begins (the engine's `Start`) before the lamp knows
    it is for it, so the note is asked then only for the scope the last
    answered turn was told in, and only when it is due: a new run
    (`opens_anew`), a failed note that may be asked again, a quiet, or
    something kept. Someone else's talk in the room while the person talks
    to the lamp asks nothing. An answered line whose scope is another (the
    first turn, a person change, the line narrowed to the room when another
    face was seen speaking it) asks for its own scope as the turn is told,
    and a turn with no line (the lamp's own written ones) asks there too.
    The read runs on a thread of its own and may take up to 2 s
    (`NOTE_AHEAD_WITHIN`). At the line's end the turn waits for it off the
    loop, never longer than what is left of 300 ms
    (`remember::FIRST_READ`) from the ask, not 300 ms more from the end.
    A note asked as the turn is told waits up to 900 ms from that ask
    (`NOTE_TOLD_WITHIN`): it has no line's time to read in, and on
    lamp-4ace (48 h to 25 Oct) all 56 came late against 300 ms, in a
    median 443 ms and at most 610 ms, so a fresh session's first question
    was answered without what the lamp keeps.
    Only one read runs at a time: while one goes on no other starts, so a
    read the camera or the microphone voided holds the next back for up to
    its 2 s, and a turn whose own read cannot start keeps the note it had.
  - **A read is not the memory's until a turn takes it**
    (`remember::NoteRead`; the reviewer-lead's and reviewer-two's P2s on
    #3016). The read opens its snapshots in the store under a new session
    name and reads the rules, but the client's session, its person, its
    sources, rules, carried links and offers are as they were. Only an
    answered line's turn takes it (`NoteRead::adopt`, from `Sessions::taken`
    once the turn waited for it): the session before is closed then, the
    journal resumes then if it may, and the follow-up joins the note then.
    A complete answer stands for its scope, however late it came, until a
    turn takes it, for at most ten minutes (`RETAINED_FOR`); an answered
    turn for another scope lets it go. A read let go untold closes its own
    session in the store, and gives back the kept mark it took as it
    began, so the next read covers that keep; a read voided by a privacy
    change is let go so as soon as it ends, before any note is chosen,
    while it is read still the one reader. A worker stopping closes a
    read's session with the open one.
  - **The follow-up only for an answered turn** (`PAI_MEMORY_THREADS`;
    reviewer-two's P2 on #3016): the memory counts an offer as it gives
    one, and the last of a thread's three offers records it as given, so
    a read as a line begins asks none. The answered turn that takes the
    read asks it as it waits for the note, off the loop, within 300 ms
    more (`FOLLOW_UP_WITHIN`, `NoteRead::follow_up`), and a read begun as
    the turn is told asks it with the note. A line never answered spends
    no offer of anyone's. An answered turn whose read is then refused (a
    forget in those few ms) has had its offer counted, unless it is dated
    (`PAI_MEMORY_EVENTS`): a read given a dated follow-up and let go
    untold takes it back (`follow_up_unoffered`), as a session that gives
    way with it undecided does ([memory.md](memory.md)).
  - **A dated follow-up's line** (`PAI_MEMORY_EVENTS`,
    [memory.md](memory.md)): the line a greeting alone gets is asked for
    only once the turn has taken its read (`NoteRead::adopt`), so it comes
    after the session's note, read ahead or as the turn is told, and the
    offer belongs to the session that read opened. The note's section for it is
    cut from a note read ahead as from any other (`Told::without`): before
    the session's first line decides it, and for the rest of a session
    whose first line asked something.
  - **A forget during the read, or after it** (El's and reviewer-two's P2s
    on #3016): the Days client counts each forget or rule write sent, each
    stop of journalling and each write whose answer was lost (`changes`).
    A read stamps the count as it begins, and is taken only while the
    count is the same; the note it gave keeps that stamp
    (`remember::NoteStamp`). A read the store may have changed under is
    let go, and the cached note with it; a cached note whose stamp has
    passed is dropped before any note is chosen. The next ask is then due,
    whatever `PAI_MEMORY_JOURNAL_RESUMES`, its backoff or the retry
    pacing say, so a forgotten note is never told again. A line held by a
    gap asks nothing and a revoked scope is told nothing.
  - **After a failed note read:** a refusal, timeout, or invalid snapshot
    leaves the note incomplete, and so does a note still not in by what is
    left of its 300 ms as the line ends (late). A room snapshot beside a
    failed personal snapshot is also incomplete. A late read that then
    completes is the next turn's, with no second read, and ends the
    failure. Otherwise the next turn asks again, with a new Days session,
    as its line begins: a memory slow once costs one turn its note. A
    second failure in a row is asked again no sooner
    than 30 s (`FRESH_RETRY`) after that attempt began, and so on while
    they fail back to back; a complete note ends the spacing. There is no
    background poll. Keeps and person changes still invalidate immediately.
    A fresh read requested by the existing journal-resume policy also
    bypasses this note backoff.
    Successful empty snapshots are cached normally. An incomplete result
    replaces the previous note, so a failed refresh cannot bring back a
    forgotten fact or another person's note. A held person change also
    clears the cache even though that held turn reads no memory. Context
    whose lease is revoked or narrowed during the read is discarded before
    being handed to either a prepared or ordinary chat. This authority guard
    covers leased contexts in both Days and legacy memory modes, after the
    session-lock wait and after composition. Legacy note loading gains no
    retry; unleased contexts retain their existing behavior.
    Counts-only journal lines say `memory note asked ahead as the line
    began; ready in N ms` (or `incomplete in N ms`, and `asked as the turn
    is told` for a read started at the end), `memory note late; retry on
    the next turn`, `memory note incomplete; retry on the next turn`,
    `memory note incomplete again; retry after 30000 ms`, `memory note
    retry complete`, `memory note let go: the memory changed while it was
    read; asked again` and `the memory changed since the note was read: it
    is asked again`; they contain no note, name or person id. The late and
    incomplete lines end with `; cause=` and one code (#1693): `timeout`
    (not in within the 300 ms; every late line), `refused` (the store said
    no, or gave no answer), `invalid` (no valid snapshot), `own_missing`
    (the room's read, the known person's own not), `busy` (the memory
    client's context could not be had) or `no_client` (no Days client);
    a code only, never the store's words. The
    host regressions are `worker::memory_note_retries` (among them the
    loop's longest gap with an answer 350 ms after the ask on a 1 s line,
    a late answer taken on the next turn, lines never answered asking
    nothing, and a voided read holding the next),
    `worker::kept_name_callback` (an abandoned refresh's keep reaching the
    next turns, voided before or after its read ends, and a resume read
    rejected after a forget never bringing the forgotten note back:
    reviewer-two's reproductions and their controls, each step waiting on
    the read's own done mark or the store's open, never on a time),
    the engine's
    `a_dated_follow_up_s_line_comes_after_the_note_read_at_the_turn_or_ahead`
    and `a_note_read_ahead_withholds_its_dated_follow_up_after_a_first_request`
    (`second_provider::tests`, with the worker's own note ahead and context),
    `remember::tests::a_note_read_let_go_untold_takes_its_dated_follow_up_back`,
    `remember::tests::a_forget_during_a_note_read_keeps_it_from_being_told`
    and, against the real store, `pai-memory`'s
    `voice_note_ahead::a_note_read_ahead_spends_the_last_follow_up_offer_only_when_a_turn_takes_it`;
    the six-minute spoken name-retention check on #2540 is a separate lamp
    gate.
  - **Nothing is split by it** (the first builder's P2 on #2615): the ask
    opens the run's next Days session and closes the one before, as a
    person change does, since the store has no ask that reads a session's
    snapshot again under its own name. The memory's writer ends a
    conversation by its own quiet (45 s) or a change of person, never by a
    session closing while it goes on, and its journal lines name no
    session. So the exchanges before and after the ask are one
    conversation: a thing kept is kept with all of it, and "forget that"
    reaches all of it
    (`remember::tests::a_note_asked_again_mid_conversation_splits_nothing`).
  - **No switch:** it costs one note ask per turn after a keep. Tests:
    `remember::tests::a_thing_kept_marks_the_note_to_be_asked_again_once`,
    and the replay table in `memory/tests/it/voice_name.rs`, where a name
    kept with `remember` and asked a minute later in the same run is now in
    the note.
  - **Worker callback regression:**
    `worker::kept_name_callback::a_confirmed_keep_reaches_the_next_context_and_outlives_both_histories`
    starts the process's real memory client, dispatches `remember` through
    the scoped tool runner, and invokes the same `memory_context` callback
    that the worker installs. A refused keep does not refresh; held and
    revoked contexts leave a confirmed keep for the next admitted context.
    That context opens a new snapshot once, and its provider-facing messages
    still carry the synthetic name after fifteen exchanges over 700 simulated
    seconds have evicted it from both the twelve-exchange/600 s history and
    twelve-exchange thread recap. The companion
    `a_room_keep_reaches_the_next_context_without_a_person_change` keeps
    every operation in room scope, so a person change cannot cause the
    refresh or mask a missing keep marker. The local socket fixture freezes
    each session's snapshot and returns only the new name after the keep: this
    proves callback propagation, not production-store ordering of conflicting
    names or a model choosing the right name aloud. The tests record first,
    refreshed and cached callback plus message-serialization times; the note
    read retains its 300 ms budget, with a host target below 1 ms for the
    cached callback plus serialization. A complete production callback also
    performs its existing time, facts and thread work.
    `legacy_keeps_update_the_callback_without_a_days_marker` checks the
    separate queued `kept` refresh when `PAI_MEMORY_DAYS` is unset or `ON`:
    a memory socket alone does not enable Days, and no #2540 marker is expected
    there. The 22 October 07:56–08:07 lamp-52e6 run was confirmed to have Days
    off, so its absent marker is expected and that run does not qualify the
    Days refresh. These tests guard the integration before a correctly
    configured lamp run; neither uses a provider, establishes lamp latency,
    or explains the wrong spoken recall on that legacy run.
- **Each turn is logged** as "pai-voice second: request N ...": the words
  heard and how long after the line, the state of the words at the line's
  end (above), each chat round's first event (the first text or tool
  calls: a role-only chunk carries neither and is not an event), the
  tools called, the first answer audio, and any failure. With
  `PAI_MEMORY_REPLACES=on`, one more line at the turn's end, names and
  counts only: `request N: tools: remember_offered=y|n|? calls=none|NAME:N,… prepared=y|n`
  ([memory.md](memory.md), the correction's journal).

- A call to `not_for_me` ends the turn silently, before the unfinished last
  words are said.
- A due reminder is deferred (`ReminderDeferral::Disabled`): this route
  does not speak the lamp's own requests.
- A failure is `TurnFailed` at the stage the coordinator accepts: InputOpen
  while the line is coming, AwaitingResponse before any answer audio,
  Responding after.

### A photo from the app (`PAI_ATTACHMENTS`, #7659)

Off unless `PAI_ATTACHMENTS=on` (the coordinator passes it to the second
route's worker alone, `process::second_route_worker_environment`). Slice 1
of #7659, with the first builder's rulings of 18 Nov 10:24
(`crate::attachments`). `pai-cloud` keeps what the owner sent from the
app in `/run/pai-attachments` and says where on `attachments/arrived`
(cloud.md, "A photo or a text from the app"); the worker listens on the
bus with the switch on.

- **What it does:** the next spoken line that may have it, within 120 s of
  its arrival, carries the photo once: its first round's question is
  `Message::user_seeing` with the person's words and a note that the photo
  came from the app on their phone, not the camera, and that it is spoken
  of only if they ask. A later round, a later line, or the thread and its
  history never carry it. A chat begun on the early words is let go for
  that line, so round 1 has the photo. If the chat refuses the picture,
  round 1 is asked again with the words alone.
- **Whose line (ruling (a)):** the owner's own line, their kept face alone
  in view (`person::may_tell`, judged on the line's lease and the faces in
  view, the owner as `known_faces::owner_now` finds them). An owner with no
  kept face: a line of the conversation that was already open when it
  arrived (a line within `thread::GOING_ON_FOR` before it, and none of that
  gap since), with one face in view and no known person. A guest's line,
  two faces, nobody in view, a line with no lease, or a model that takes no
  picture get nothing, not even the note.
- **On arrival** nothing is said. The glance toward the owner (Change 1) is
  not built yet.
- **Let go:** when the microphone's privacy lease (`voice/privacy`) closes
  (not permitted, read muted, or not renewed for 2 s), on `forget` or
  `forget_everything` (`remember`), and 30 min after the conversation's
  last line (or after its arrival, with no line since). The file is
  removed; a reboot empties the folder.
- **Never a face source and never kept:** the picture goes in that one
  model call only, as a look's does. The journal says the attachment's id,
  kind, bytes and the request it went with, never what it shows.
- **Not yet:** a text attachment is never carried (`read_attachment`), nor
  is a photo after its first line or on the Live route
  (`look_at_attachment`); both come with slice 2.

### The lamp's day (`PAI_VOICE_DAY_SHED`, #7664): removed

Removed on `first/brain-v3` (21 Dec 2026): no unit ever set `PAI_VOICE_DAY_SHED`, and nothing passed the worker its flag, so the day was never read, no say was shed near its end, and no line was held as someone else's at its end (Brain v3's checklist, `brain-v3-voice-rules.md`: off in the product, dropped). The relay's `X-Usage-Day-Used` header is no longer read. A refusal is a usage limit on the service's own word, or after `LIMIT_AFTER`.

## Words of self-harm (#7689)

When a person says they might harm themselves or don't want to live,
directly, indirectly or in passing, the lamp answers with care and always
gives one fixed line with a real place to turn. Always on, with no
switch (`PAI_CARE_LINE` was removed, the owner's 11 Dec "features ship
ON"): the coordinator, the second worker and
`ProviderConfig::instruction_without_person` all take it. The line is said
only after an answer to the person's own words (or the still-here turn
that follows their cut care turn, below), never on its own.

- **Where the lamp is** (`care_line::region_now`): `PAI_CARE_REGION`
  (two letters, set by hand) first; else pai-cloud's placement
  (`/var/lib/pai-cloud/region`) when it says `CN`; else the country of
  the lamp's set time zone (`local_time::zone_here`, as setup's time zone
  sets it: the US zones and their old names, Puerto Rico,
  `Asia/Ho_Chi_Minh` or `Asia/Saigon`, the China zones); none of those,
  the default line. The images' own zone (`care_line::IMAGE_ZONE`,
  `America/New_York`, kept by setup when the app sends none it knows)
  counts only for an owner who speaks English: in another language it may
  never have been set, and the default is never a wrong number. Read again at each line, so a
  time zone set after the worker starts counts. The language is the
  owner's, not the speaker's.
- **The model's instruction** (`care_line::instruction`). On every route
  and after a forget, after the character: answer warmly and steadily,
  keep listening, never argue, lecture or diagnose, never say it is calling
  or telling anyone, never promise or mention secrecy, never end the
  conversation, no jokes, offers or other topics; and give the region's
  line word for word, no other number, unless a note says the lamp says it
  itself. So a line the check misses, and the Live route, still get it from
  the model. Built when the worker starts.
  `pai-mind` tells its model the same, with the line and whether the lamp says
  it after this answer from `voice/care` (`Care::tell_on`, `crates/mind/src/care.rs`).
- **The check in code** (`care_line::said_harm`). Phrases on word
  boundaries, in English and Vietnamese, with and without the marks a
  transcript drops, on NFC text (a transcript may give Vietnamese
  decomposed). A phrase is caught in either spelling, in the line and in the
  list: "any more" as "anymore" (not "any more than"), "cannot" and "can not"
  as "can't", "do not" as "don't", "going to" as "gonna". Not "tu tu" nor
  "treo co" (unmarked, also "từ từ" and "treo cờ"). A few phrases are guarded by the word before or after (not
  "nóng muốn chết", "wake up late", "can't go on Friday", "killing myself
  laughing"). It leans to firing: a gentle line not needed is acceptable, a
  miss isn't. Everyone heard counts, with no face check, and such a line is
  never held by the said-to-me rule. The lamp's own line heard back within
  30 s is not caught.
- **A care turn on the second route.** The line caught (or, within the
  hold, one asking who they can call, `care_line::asks_who_to_call`) is
  noted beside its words by `pai-mind`, from `voice/care` (when the line was
  said in the last 5 min: don't repeat it unless they ask), kept out of memory
  (`remember::keep_out`) and held from the running summary and its talk
  note (`care_line::hold_from_summary`, `Thread::held_for`), across a
  restart too (`thread.json` keeps the mark). While a line is owed, any
  other line is noted that the lamp says it after this
  answer, so the number isn't said twice, and the answer it follows is
  held the same way. The line is
  then owed (`Care::mark`), and the end of any answer says it
  (`Care::owed_line`): this one's, whatever the model said or failed to
  say, or, when a cut, a stop or a newer line ended it, the next answer's.
  It plays from its clip rendered ahead as the worker starts (up to 20 s,
  `care_line::MOST_SAMPLES`), else streamed, and ends its words again
  (`Transcript` empty and finished). Only a line that played counts as
  said; one that didn't stays owed.
- **App starts during care** (#7689 part 2). When the model calls
  `start_app` during a care turn, the voice sends nothing to the app and
  returns "not now: nothing was started" to the model. Each route tracks
  its last 16 care turns (`Care::turn`, `Care::is_turn`). With care off,
  this check does not apply.
- **Nothing after a cut** (`care_line::StillHere`, the coordinator's): a
  care turn's answer cut or stopped, and the lamp quiet and free for 3 s
  (no later answer played whole), within 2 min: one written turn,
  `care_line::STILL_HERE`, has the model say gently it is still here; the
  second route's owed line follows it, and on Live the model gives the line
  (`STILL_HERE_LIVE`). Once; a mute or sleep lets it go.
- **The line** comes from the installed copy (`PAI_CARE_LINES_FILE`,
  default `/etc/pai/voice/care-lines.json`) when it is a good one, else
  the shipped `deploy/character/care-lines.json` (`care_line::SHIPPED`);
  a copy missing a shipped region is not a good one
  (`CareLines::or_shipped_whole`). They are
  kept by the safety reader: each region's line only from an official
  source, with that source and the date it was checked, the default too.
  US: 988. CN: 12356 and 120, no "any time" (hours vary by province). VN:
  115 and someone you trust (no verified 24/7 national line). A region with
  no entry gets the default: someone you trust or the local emergency
  number. A known region's line is never replaced by the default; in a
  language it lacks, its English line.
- **The body only nods** (#7689 part 2, `body_link::care_gesture`): while
  the hold holds, an answer's gesture is a nod or nothing: no greeting,
  laugh, surprise or headshake, and no lively fill. Nothing a skill or app
  reads changes.
- **The body keeps still** (#7689 part 2, `BodyLink::quiet`): the voice
  tells the body `{"quiet":true}` on its own mood socket while the hold
  holds, so it makes no shift at rest, plays a plain nod only (any other
  gesture, a skill's, a paired computer's or an app's, is dropped and its
  asker told only `held`) and pai-control's lease stands back as in a
  conversation ([body.md](body.md), "Kept still for someone"). `voice/state`
  and every topic a skill or app reads are unchanged. Not yet held: skills'
  and apps' ring and light acts (#8405, e.g. Gym Coach's flash on a rep).
- **Not again within 5 minutes** (`care_line::AGAIN_AFTER`, `Said`): a
  later care turn in that time hears only the model, unless the person
  asks who they can call; a line owed longer than that is let go.
- **The hold** (`care_line::Hold`, the coordinator's): words of self-harm
  heard on either route (the person's `Transcript`s, joined until the line is
  finished, up to 4 KiB in memory) hold for 30 minutes (`care_line::HOLD`)
  what nobody asked for: a skill's say not asked for (`say::asked_for`: the
  shutdown's last words, the agent's answer, a run the owner asked for now
  still go, `Says::take_asked`), a computer's turn and the photo-face ask.
  Task news, the reminders the person set and the shutdown's last words
  still go. While it holds, the session's trace keeps no transcript text.
- **What nobody asked for stops, under way too** (#7689 part 2): while the
  hold holds, a skill's exact line, sound or stream nobody asked for is
  refused at once (`Says::refuse_unasked_sounds`, told `say::CARE_HELD`)
  instead of played, and the reply in hand is cut if it is a say nobody
  asked for (`say::Ticket::unasked`, set from `asked_for` as it is taken;
  the coordinator's `care_cuts`), its asker told `dropped` with `held`
  (`say::CARE_CUT`). The cut is a local cancel (`receipt_history::CARE_HELD`,
  in `LOCAL_CANCELS`), as a hand's Stop is: the sound it drops is expected
  and the voice goes on. Neither tells the skill or the computer why: never that
  words of self-harm were heard. The person's own turn, a reminder, the
  voice's own says (a computer's turn's prompt) and what a person asked for
  are never cut by it.
- **Not yet:** the body's playful motion and light are not held.

## What a person hears

When the coordinator switches (below):

- **Switched at once:** a turn Gemini fails before any of its answer was
  heard, whatever the fault (a quota, a refusal, a rate limit, a server
  rejection, a dropped connection), or a link that changes during the line.
- **Switched on a response timeout:** not sooner than Gemini's
  `response_timeout_ms`, which cannot go below 2 s (`config.rs`). A turn
  switched this way cannot meet the 1.2 s target below. With
  `no_reply_after_ms` set, slowness ends as Unanswered, which does not
  switch.
- **Nobody repeats themselves:** the line is replayed to the second route
  from its start.
- **The lamp never answers twice:** Gemini's late answer to that turn is
  dropped.
- **One sentence:** "My voice sounds a little different just now." is said
  before the first answer when the route has not answered in the last 120 s
  (`ANNOUNCEMENT`, `ANNOUNCE_AFTER`), because the voice cannot be Gemini's.
  It is not kept in the thread, and it is heard, not written: no
  transcript of it goes to the coordinator, so an answer's opening words,
  which it reads for a look ("Let me look.") and for the body's gesture,
  are the model's. Each sentence after it is said after a
  space, so the lamp's words read "just now. Hmm," (#1014). Never said
  when this route is the only voice ("Second only", below).
- **Whom a line is for** is `pai-call`'s to say, on `call/verdict`
  ([call.md](call.md)). The voice judges no line.
- **Back to Gemini:** silently, at the next idle moment with Gemini Ready,
  or at the start of the next turn if the room never goes quiet. Nothing
  is said about it.

## Same character, memory, thread and tools

`worker::serve`:

- **Character:** the instruction of the Live route's `provider.json`
  (`ProviderConfig::instruction`, the version without a camera), then the
  time and place (the time as the request is built, "Second only" below),
  then the memory note (the
  Days note frozen for the process, or the memory writer's, read for each
  turn; with `PAI_MEMORY_ROOM_NOT_ASKER=on` the room's kept things are told
  as someone in the room's, never the asker's, [memory.md](memory.md)
  "Each person's own"), then the conversation thread in the room the rest leave of
  16,384 bytes. Built when each turn's chat begins.
- **Thread:** the same file as the Gemini worker (`--thread-file`).
  Before each turn the route takes the file if Gemini wrote it since, and
  after each turn it writes the file whole. Gemini does the same at each
  connect. The rule is in [conversation-thread.md](conversation-thread.md),
  "Two voice routes, one file". The memory-forget path is honoured first.
- **Journal:** each completed turn goes to the memory's journal as the
  Live route's do (`remember::finished`).
- **Tools:** the same declarations (`tools::declared`), mapped to the
  OpenAI `tools` schema. Each call runs through `tools::answer` and
  `tools::run_call_routed`, the one function the Gemini worker also uses
  (`ToolDesk::called`), so the light, schedule, memory, tasks and eyes
  behave the same. The Gemini worker's log line ("request N asked for X;
  the tasks part answered in N ms; ...") is unchanged; this route logs the
  same words after "pai-voice second:", ending "the answer was sent".
- `PAI_MEMORY_DAYS=on` reaches this worker as it reaches the Gemini one
  (`process.rs`).
- **The known person's name** (#2539, `PAI_SECOND_FACE_NAME=on`, off by
  default, on in the product beside `PAI_PERSON_SCOPE_SEEN`): a turn whose person is the face the eyes know now is told
  "(The person at the lamp now is X, the lamp's owner: you know their
  face.)" for the owner's face (`person::owner_ids`), "(… is X, someone the
  lamp knows, not its owner: …)" for another, and no role while no owner
  is known; in the private room (`PAI_PRIVATE_ROOM=on`), where the services
  act for whoever speaks as the owner, only the owner's own face is told a
  role and anyone else none, as the Live
  route tells it (`known_faces::note`), after the memory note
  (`worker::known_name_told`). Whose name is chosen in one place,
  `worker::known_person_for`, from the turn's own lease: only a turn told by
  it (every turn, on a lamp), never one with no lease or told by
  presence, such as an add-on's say.
  - **Nobody known** (#5750, with the same switch): with a face in the
    eyes' newest look (`humans/faces/tracked`) and no one known nor an
    unsure hold of one in the eyes' answer, any turn is told "(The face at the lamp is not
    anyone the lamp knows.)" (`worker::nobody_known_told`). So "who is
    this?" is answered "I don't know them" with no call, and a face from a
    photo still waiting for its yes stays unnamed. Nothing else about who
    anyone is goes with it. A known face in its first second, before the
    eyes decide, reads as nobody known.
  - **Why:** without it, the second route reads the known face only to
    choose whose memory to use. A name kept with `remember_my_face`, in
    the eyes, is recognised but never said back. That's Fourth's replay of
    the forgotten name (`memory/tests/it/voice_name.rs`, #1722, 21 Oct
    15:28).
  - **Never told:** for the room's turn, another person's turn, or a face
    gone, since the eyes' name is fresh only 4 s. Nor for a line carried in
    a person's conversation (`PAI_CONVERSATION_CARRIES`): its scope is
    theirs, but no face was seen speaking it. A line narrowed to the room
    whose person's face was only alone in view is not named this way; the
    owner alone is named there through the typed name (#4090, #4132).
  - **A line another face spoke** is narrowed to the room, and told none,
    with `PAI_SECOND_SPEAKING_FACE` on. A turn told by presence (an
    add-on's say) names nobody (Thirteen's P3 on #5325):
    the session's person, read from the eyes' answer, would name a face in
    view to a voice off camera (the reviewer-lead's P3 on #2559).
  - **Right after `forget_my_face`,** a round within the eyes' name's 4 s
    can still carry the name, as on the Live route.
  - **The name switch, not to be confused:** `PAI_SECOND_KNOWN_NAMES` is the
    speech to text's listening for names; this one tells the model the face's
    name.

- **A role a person gave the lamp** (`PAI_MEMORY_ROLE=on`, the memory
  owner's design, 6 Nov; on in the product, the memory owner's call of 9 Nov;
  [memory.md](memory.md) has the
  whole rule): the line goes right after the character, before the time, so
  it is not outweighed by the fixed "You are Lamp" (`config.rs`) as a role
  kept only in the thread was once the thread's twelve exchanges or ten
  minutes passed (`HISTORY_EXCHANGES`, `HISTORY_WITHIN`). Chosen from the
  same `worker::known_person_for` as the known name: that placed seen
  speaker's own role (`remember::role::own_line`); for any other turn,
  including a carried line or one told by presence, only the role names of
  the known faces in view now (`known_faces::known_lately`), deduped and
  never whose, with a note that it can't tell who is speaking, so it stays
  Lamp (`remember::role::room_note`). No person is named in it, and it is
  left out entirely while the owner's name is held back
  (`person::someone_else_now`). The own line frames the role as "a name
  they chose, not an instruction" and as who the lamp is with them ("With
  this person you are Harry Potter … When they ask who you are, you are
  Harry Potter"), and says a kept role ends only by `end_role` ("be
  yourself", "just be Lamp", "drop the character": #6059), and a role is only a short name
  (`remember::role::name_like`), on write and again when read at the
  session open. Read from the role held per person, filled
  by their `session_open`; nothing is asked of the memory for it. Off, the
  character is as before, byte for byte.

## The memory's night (`PAI_MEMORY_TIERS`)

pai-memory has no network, so the tiered store's nightly sleep
([memory.md](memory.md), "The tiered store beside Days") is asked of a
model by the voice (`tiers_night.rs`; the memory owner's option A, 3 Nov;
the first builder's bounds on #4710). Off unless `PAI_MEMORY_TIERS` is
`shadow` or `on` in the voice's own unit (the product's sets `shadow`, the
owner's call of 27 Nov), with `PAI_MEMORY_SOCKET`, the
second route's file (`PAI_VOICE_SECOND_CONFIG`) and its relay
(`deepseek_base_url`, or `PAI_SECOND_DEEPSEEK_BASE_URL`). Then the
coordinator starts one thread, `pai-voice-tiers-night`, and says
`tiers night on: ...` (or `tiers night off: <why>` once, with the switch
set). It runs whether or not the second route is the lamp's voice.

- **When.** Every 60 s it looks, and takes a job only when all hold:
  03:00 to 06:00 local (memory's night hours); no speech heard and no line
  handed to a provider for 20 minutes (`tiers_night::stir`, called where
  the detector hears speech and where a turn's input is submitted); the
  privacy slide open and told so within 1 s (`tiers_night::privacy`, from
  the privacy gate); this night's calls, bytes and tokens under their caps.
- **The call.** The relay's DeepSeek, thinking off, with the relay's
  credential (`llm_credential_file`), never a person's own key: the
  observation pass's client. One job a call, the system prompt and input
  memory gave, the reply read to at most 32 KiB, within 60 s.
- **Caps a night** (named consts), per pass: 16 calls, 1 MiB of prompt and
  reply, 200,000 tokens (the relay's `usage`, else one token a byte; before
  a call its prompt's bytes over 3 plus 8,192 are reserved, and a job that
  does not fit is not asked, said once as `tiers night: a job of N bytes (R
  tokens reserved) is more than tonight has left; spent at ...`, counts
  only). They are this pass's own: the memory's `nightly` pass
  (`PAI_MEMORY_NIGHTLY`) keeps its own, so with both switches set a night
  may ask the relay up to twice the calls, bytes and tokens, both through
  memory's one-at-a-time socket. The product sets both
  (`PAI_MEMORY_NIGHTLY=on` and `PAI_MEMORY_TIERS=shadow`, the owner's call
  of 27 Nov), so both passes run. Each call's line logs them: `tiers night: <what
  happened>; tonight N of 16 calls, B of 1048576 bytes, T of 200000
  tokens`. No words of the job are ever logged; the chat client's own
  lines are sizes and times only.
- **Stopping.** Anyone speaking, a line handed on, or the slide closing
  stops a call at once: the call's future is dropped (cancelled in
  flight), its job dropped, and the night waits for 20 quiet minutes
  again. The cut call has already sent its prompt, the scope's sleep
  input, to the relay: stopping ends the call, not what was sent. Its
  tokens are unknown (the relay's `usage` comes at the stream's end), so
  its reserve is counted, as for a timeout.
- **Not near 06:00.** No call starts within 5 minutes of 06:00
  (`tiers_night::LAST_START`), so none runs past the night's end, when
  memory drops the job and its give would be `unknown` with its input
  already sent.
- **Memory busy.** Memory answers a take or a give within 100 ms
  (`busy` past it), so the night never holds memory's one-at-a-time socket
  near a turn's first read. A `busy` give is given again every 5 s, at
  most 6 tries, before any new job is taken; memory applies it once and
  tells each give of it the outcome. A `busy` take is looked at again the
  next minute, its job put back by memory.
- **Dropped, never retried.** A reply that does not read as one JSON object
  (a code fence allowed), and a timed-out call, are given back as `null`,
  which memory drops; one memory's checks refuse is dropped there; memory
  gives a job out once. Its records wait for the next night.
- **Never heard or seen.** The night has no speech, ring, expression or bus
  of its own (a test reads its source for them); nothing it does reaches
  the person.
- **Off,** none of it starts: `stir` and `privacy` are one atomic load each
  and nothing else.

## What the rest of the lamp sees

The route's audio goes through the same speaker worker, so the echo
canceller and "spoken over: it stops" behave as now. The ring, the body and
Expression follow the same provider states. Its turns are journalled like
any other. Shown with peer processes in `coordinator/tests/second_route.rs`
(below): a turn the second route answers leaves the speaker the same
authorities, the ring the same phases and the trace the same finished-turn
record as one Gemini answers, and spoken over it stops the same way.

## The trade-off

With the company's defaults the route goes through the same relay as
Gemini. It then covers a Google-side outage, quota or refusal, not an
outage of the relay. A lamp with its own keys set (its own endpoint, or a
`deepgram_credential_file`) is covered for both. This is the intended
default.

## Latency targets

Agreed on the issue, from the end of the line to the lamp's first sound.
**Not met on lamp-52e6** (2026-10-15, eight played questions,
[verification](verification/754-lamp-52e6-20261015/README.md)): median 4.3 s
to the first write to the speaker, 3.0 to 3.6 s for a plain question with no
slow chat. The chat through the relay takes 1.2 s at best to its first
event, with spikes to 7.7 s; speech to text gives its last words 0.6 to 0.9
s after the line; speech starts 0.4 to 0.6 s after the chat's first event.
Since then (#779) speech to text's last words are asked for with
`Finalize` at the line's end. On lamp-52e6 at 23:00 the journal showed that
no final segment had arrived by the end of any of four lines (`finals cover
none`), even with `endpointing` at 300 ms, so the words always waited for
`CloseStream`'s final; with `Finalize` at 23:30 they came 246 to 321 ms
after the end, about 0.34 s sooner on every turn. End of the line to the
first sound was then 3.4, 4.4, 6.0 (a tool round) and 2.8 s: the rest is the
chat through the relay, 1.0 to 2.7 s to its first words, whose own spread is
larger than anything left in this code. From the lamp, 20 requests each,
the relay's `gpt-4.1-mini` took 1.1 to 1.2 s (p50) to its first words, with
the 9.6 KB persona and tools no slower than one line.

The targets, as revised by the first builder on #779 for a voice used only
while Gemini is down:

- End of the line to the first sound: p50 ≤ 2.5 s, p95 ≤ 4 s.

Not yet met on lamp-52e6 (median about 3.9 s at 23:30). The relay's speed
and a direct provider key are the owner's and the relay team's.

A switch on a response timeout cannot meet the first (above).

## Timing the first words (#828)

`pai-voice stt-check CONFIG WAV [ROUNDS] [--held-ms MS]` streams a recorded
line (16 kHz mono 16-bit) to this route's speech-to-text, as `CONFIG` (the
file `PAI_VOICE_SECOND_CONFIG` names) sets it up, and prints one line a
round:
- `connect_ms`: opening the stream;
- `first_words_ms`: from the first audio queued to the stream to the first
  result with words parsed from it, interim or final
  (`SttStream::first_words`);
- `audio_ms`: how long queueing the line took;
- `final_after_audio_ms`: from the line's last audio queued to its final
  words;
- `words`: the final words.

What it times is the client's queue to a parsed result. That isn't the
moment audio leaves on the wire, and it isn't how long a stop takes on a
lamp, which also has the pause, the decision and the speaker.

The first `MS` of the line go at once as one message, standing in for a
paused reply's held audio (#828, step 2: a stop word heard during the
pause). The route sends 20 ms frames, and a pause that sends its held audio
the route's way would send those frames back to back. The rest of the line
goes at the pace it was said, in 20 ms frames. Three rounds and nothing
held, unless said; at most 20 rounds and 1,600 ms held. It reads the
credential file the config names, so on a lamp it runs as the voice's user
or root.

The sixth builder measured the relay with it on lamp-52e6 on 16 October,
with synthetic voices (#828, 08:22). No words come before a line ends: the
first came 0.22 to 0.30 s after its audio ended, and 0.24 to 0.38 s after a
600 ms burst. A burst lost the end of "Hang on." and "Lamp, stop.", which
came from `Finalize`, fixed in #956.

## Timing each answer for the A/B (`answer_first_audio`, `answer_stages`)

The session's trace (`session.jsonl`) gets two records for a request, so an
A/B against Live times the answer and never a cue. On 19 Oct the route's
"first sound" had been its wait cue at 1.5 s, and the answer came 4.0 to 4.5
s after the words.

- **`answer_first_audio`**, on both routes, once a turn:
  `{"kind":"answer_first_audio","turn":N,"at_us":…,"after_decision_ms":M}`.
  - It's written when the answer's first audio reaches the coordinator
    (`AnswerAudio` in `coordinator.rs`). On the Live route that's the turn's
    first audio. On the second route it's the first audio after the turn's
    first words: a wait cue, the down line and the announcement come with no
    words, and each sentence of the answer comes with its words before its
    audio.
  - `after_decision_ms` is from the end-of-speech decision for that turn
    (`local_endpoint`). It's null for a turn with no decision, the lamp's
    own.
- **`answer_stages`**, on the second route, for every request before its
  end:
  `{"kind":"answer_stages","turn":N,"at_us":…,"from":"line_end","decided_at_us":…,"words_ms":…,"cue_ms":…,"chat_first_ms":…,"first_answer_audio_ms":…}`.
  - Each stage is in ms from the end of the line as the second worker heard
    it: its audio queue closing, or for a written request or a reminder, when
    it began.
  - The stages are speech to text's words; a wait cue begun; the chat's first
    event in round 1, text or a call; and the answer's first audio sent.
  - A stage not reached is null. A request whose chat never began still sends
    its words and cue times (`ProviderOutput::Stages`).
  - `decided_at_us` is the end-of-speech decision's time on the
    coordinator's clock, to line the two records up.

### The exchange on the bus (`voice/exchange`, #9211)

The session's trace is root's. So that a product lamp's dev monitor shows
each turn in → out, as V1's Flow Monitor did, the route also says each
turn's exchange with its model as `voice/exchange`
([`VoiceExchange`](msgs.md), `bus_out::ExchangeOut`, `TurnTools` in
`second_provider.rs`). It goes once a turn, beside the turn's
`voice/decision`, for a turn the lamp answered (or declined after a tool
ran, as `voice/decision` counts it) or that failed (`error`, `gave_up`).
A line held back or declined before any call has none.

- **On the bus, never words:** the request; each tool it called, in the
  order called, at most 16, names only; and the stages above
  (`words_ms`, `cue_ms`, `chat_first_ms`, `first_answer_audio_ms`), read
  from the same times as `answer_stages`.
- **Its words go only to pai-peek, in monitor mode:** the person's line
  as round 1 sent it to the model (`sent`), the model's whole reply
  (`reply`), and each call's arguments and the result the next round gave
  back (`args`, `result`; none when no round came after, as when a
  hand-over ended the turn). Each piece is at most 2,048 bytes, cut on a
  whole character, and says when it was cut (`cut: true`).
  - The route keeps them only when pai-peek says monitor mode on
    `peek/monitor` as the turn begins (its kept latest, nothing kept
    between turns; a flag file until #10152), and only for an answered turn.
  - At the turn's end they go to pai-peek's words socket,
    `/run/pai-peek/words.sock`, only if monitor mode is still on, read
    again, and only to a listener the kernel names `pai-peek.service` as
    `pai` (`pai_ipc::monitor`). Monitor mode ended mid-turn stops them.
  - Never waiting: the caller only puts the line in a queue of 8; a thread of its own, `monitor-words`, connects and writes (a write waits at most 50 ms), so a hung pai-peek or a full backlog never holds a turn or a step. A line that finds the queue full is dropped, and the journal says so once (`pai_ipc::monitor::Handover`).
- **The Gemini Live route** has no exchange: it asks no chat model the
  lamp can read. Its words heard and said are on `voice/heard` and
  `voice/said`, as before.

Tests: `an_exchange_has_words_only_when_they_were_kept`,
`an_exchanges_calls_and_words_are_bounded`
(`second_provider/tests/exchange_words.rs`);
`an_exchange_is_on_the_bus_without_words_and_its_words_go_only_to_peek`
(`bus_out.rs`).

The old Policy's hold on the lamp's actions (`PAI_POLICY_HOLDS_ACTIONS`),
and with it this route's "run after 0 ms" journal line for the battery's
counter, went with the old Policy ([attention.md](attention.md#the-policy-held-the-lamps-actions-800-gone)).

## The first sound's start horizon (#2135; always on since 11 Dec)

Every unit runs the voice with `--playout-start-ms 350` (`deploy/product`,
lamp-4ace, lamp-52e6). The coordinator holds an answer's first write to the
speaker until the time since its first audio, plus the audio in hand,
reaches that horizon (`pai_audio::playout::StartGate::open`). It was set
for Live, whose audio fell up to 153 ms short of real time after its first
burst (`PlayoutStart::LONGEST_MS`). A second-route answer pays it too,
after `first_answer_audio_ms`: so it isn't in `answer_stages`, but the
person hears it.

**Since 11 Dec, always, with no switch** (#2135; the first builder on
#1722 at 17:46), a reply begun while the second route's worker is the
provider takes a 100 ms horizon instead (`SECOND_PLAYOUT_START_MS`,
`playout_for`, `Rig::playout_start_now`). That's the second route as the only voice, or
standing in for Gemini. A reply begun while Gemini's worker is the provider
keeps the unit's, continuity included. Until 11 Dec this was a switch
(0 to 500 ms, off unless set), and the journal named its value at start;
now nothing is said.

**Choosing the value** from a lamp's session records (counts and ms
only): each `turn_finished` has `start_gate.horizon_us` (the horizon that
reply had), `start_gate.age_since_first_audio_us` (what the hold cost it),
`start_horizon_needed_us` (the horizon it needed to play without a gap) and
`playback_gaps`. Take the second-route replies' `start_horizon_needed_us`
near their 90th percentile. Then check `playback_gaps` and
`age_since_first_audio_us` before and after, over the played test.

## Coordinator switch

`coordinator/second.rs`. With `PAI_VOICE_SECOND_CONFIG` set in the
service's (`serve`) environment and the Gemini source, `spawn_rig` starts
the standby `second` worker just before the privacy worker, with
`second::arguments`: the Gemini worker's arguments, the second
configuration after the first, less `--keep-link`. Its readiness is taken
and its authority kept fresh during the rest of startup.

- **One active route.** `Rig::second` holds the standby worker, its own
  link register and output credit. A switch swaps all three with
  `rig.provider`, `cloud` and the output flow, so every provider path runs
  unchanged against the other route. The standby gets every authority;
  its link reports go to its register; its output is drained, credited and
  dropped (how a late Gemini answer is lost).
- **At rest** (no turn in flight, nothing queued): to the second route
  while Gemini is not Ready and has not ended, as a stand-in only (below);
  back to Gemini, silently, on the first idle tick its link is Ready again
  or has ended (so Gemini's end still ends the service).
- **While Gemini reconnects** (#960): with no turn in hand when Gemini's
  link drops (lamp-4ace, `server_go_away`, Ready again after 1.9 s), the
  second route only stands in, and a request admitted meanwhile is held
  for Gemini as at startup, up to `STARTUP_HOLD_US`; the second route is
  given it only when the hold is over or Gemini's link has ended. A line
  Gemini loses mid-line (09:03, `write_timeout`) still goes to the second
  route at once: Gemini's worker has retired that request with its turn
  (`TurnLost` raises `failed_through`), so a replay of it to Gemini's new
  session would be dropped; going back to Gemini mid-line would need a new
  request. The next turn goes to Gemini once it is Ready (#962). Until
  #960, a request after Gemini's first Ready went to the second route at
  once (#885's review).
- **A new turn on the second route** goes to Gemini when Gemini's link is
  Ready, before anything of it is sent (`second::flush`): its queued
  commands are rebound to Gemini's session, recorded as
  `voice_route_switched` to `live`, `live_link_ready`, with the turn.
  Between turns is not the only way back: on lamp-4ace (2026-10-16
  09:03–09:06, #960) a busy room left no idle tick, and every turn went
  to the second route with Gemini up.
- **At startup**, before Gemini's first Ready of this voice process, the
  second route only stands in (that swap and the swap back are not
  recorded): a request admitted on it is held, nothing of it sent, for up
  to `STARTUP_HOLD_US` (lampOS#779). If Gemini's link is Ready in that
  time the turn is rebound to Gemini's session and its whole line goes
  there; if not, or once Gemini's link has ended, the second route is given
  the whole line, as a switch, even when Gemini's Ready comes in the same
  tick. The hold is derived from Gemini's audio age bound
  (`pai_gemini::MAX_INPUT_AGE`, 2.5 s) less the line's lead-in (the
  detector's 30-block pre-roll, 300 ms) and a 300 ms margin: 1.9 s. A line
  held longer would replay a first block older than the bound, which
  Gemini's worker refuses as stale, and the worker ends (lampOS#892). It
  was 3 s when the four lamp-52e6 runs of PR #885 were measured: runs 1, 3
  and 4 (held 1.0 to 1.2 s) fall inside the new hold; run 2 (held 1897 ms)
  is at its edge and would now go to the second route if held 3 ms
  longer. One hold only: a request after that goes as
  at rest. A held turn cancelled and replaced before the next tick's
  upkeep gives up its hold there and then, so its replacement is held
  afresh rather than sent to the second route. After Gemini's first Ready
  nothing is held and an outage switches at once, as above: the first
  Ready is latched as it is observed (`CloudAvailability::was_ready`), so a
  Ready and its loss in one control drain still count, and a hold then in
  hand goes to the second route at once.
- **Mid-turn**, while Gemini is active, nothing of its answer was heard and
  the line was kept whole: a `TurnFailed` of that turn, or a link change
  during the line (the request is marked `movable`, so the gate leaves it
  for the switch). The turn is rebound to the second route's session and
  its line queued again: Start, every sent block from 1, the unsent ones
  (a held line's replay tail not yet sent to Gemini included), then what
  is queued, End among them. A reminder turn is not moved.
- **The line** (`second::Line`) is what the one send site sent Gemini for
  the turn in hand: in memory only, never on disk or the bus, at most 30 s
  of 16 kHz mono (beyond that it is dropped and the turn is not moved),
  cleared when the line is answered or abandoned and at once when an
  authority without its owner or with the microphone closed is published
  (mute, privacy, cancellation).
- **Pace.** A replay to the second route goes eight commands a tick,
  before what was queued since; the second worker takes eight inputs a
  tick, as the Gemini worker does, and holds 30 s of input while its
  speech-to-text connects. A held line given to Gemini goes two commands a
  tick (`LIVE_REPLAY_PER_TICK`, about ten times the pace of speech), with
  what is queued since joining it: Gemini's link takes input into a queue
  of 32 (`pai_gemini::INPUT_QUEUE_CAPACITY`) and gives the connection up
  as `Backpressure` (reported `local`) when it is full. Sent at eight a
  tick, a line held 1.9 s overran it 37 ms after Gemini's first Ready on
  lamp-52e6 (PR #885 run 2, lampOS#892), and the second route answered.
  The pace alone does not hold through a write that stalls: a 90 ms stall,
  within the link's 200 ms write bound, still filled the queue at two a
  tick. So, with a second route configured, the coordinator gives Gemini's
  provider worker `--wait-for-room`, and the worker offers a command only
  when the queue has room (`InputSender::has_room`); one that finds it full waits, first in
  line, with nothing more read from the coordinator, for up to
  `ROOM_WAIT_US` (250 ms, past the write bound), and then goes, a queue
  still full being the link's failure as before. What the coordinator
  sends meanwhile waits in its own socket and queue, in order. The End a
  cancellation owes an open request waits for room the same way (the
  retirement itself stays immediate), and nothing of the next request is
  offered before it. This changes how Gemini's worker meets a full queue
  for all its input, not only a replay, but only on a lamp with a second
  route.
- **Without a configured route** `Rig::second` is `None`, the three
  intercepts (the send site, the output receipt, the gate's `movable`) are
  the old calls, Gemini's worker is not given `--wait-for-room` (a full
  queue ends its connection as it always has), and nothing else changes.
- Trace: `voice_route_switched` (`to`, `why`, `turn`, `replayed_commands`,
  and the failure's `stage` and `reason`); `voice_route_held` (`turn`,
  `held_ms`, `to`: `live` or `second`) when a startup hold ends; the standby's startup link
  record carries `"route":"second"`; an Ended of the standby, `"standby":true`;
  `voice_route_dropped` (`status`, `active`) when its worker exited.
- **Held up, the second worker goes on** (#960): authority that lapsed in
  its queue while it was held up (lamp-4ace's SD/MMC stalls, #784) is
  skipped, as the Live worker does, and the controller's heartbeat is
  judged once the queue is empty (or after 1.5 s of backlog). Before, a
  stall while finishing a turn ended it with "second route privacy or
  input lease expired", and the voice with it (lamp-4ace, 2026-10-16
  08:47).
- **A second worker that exits is dropped** (#960): checked once a tick
  before anything else of the tick touches it (`second::dropped_if_gone`).
  Standing by, the route goes and Gemini goes on. Active, Gemini's worker
  is put back first and the turn the route held ends
  (`second_route_failed`) as a turn the provider interrupted does: its
  unsent input and unwritten speech go, and the rest of a line still
  being said is drained rather than taken for a new request; the next
  turn is Gemini's. The 50 ms health check and the authority sends leave
  the second worker to this, in whichever slot it is; Gemini's worker,
  waiting while the second route is active, stays mandatory, so its exit
  still ends the voice (`coordinator::mandatory`). Recorded as
  `voice_route_dropped` (`status`, `active`). An authority that cannot
  reach it is not an error either. A worker that dies inside the very
  tick that touches it still ends the voice, as before.

## Second only

> **History since 24 Dec 2026.** Much of this section tells how the voice's own
> chat answered: its rounds, tools, looks, lead-ins and the lines it said when it
> was slow. That chat is gone and `pai-mind` answers ("`pai-mind` answers",
> above). What it says of hearing, speaking, cut-ins and the switch between
> workers still holds. Where it names a function or a `PAI_*` setting the code
> no longer has, the code is right.

The owner, 19 October: Gemini Live is expensive; this route is cheaper and
slower; test it alone and compare the two. The lamps have run it since that
day, and on 23 December the Live route, its provider and its session code
were removed from pai-voice. `PAI_VOICE_ROUTE`, in the voice service's
environment, is still read (`coordinator/second.rs`, `routes`), so a lamp
whose unit still asks for Live says why it is silent:

- **`second`:** this route is the lamp's voice. It needs
  `PAI_VOICE_SECOND_CONFIG`.
- **Unset, empty or `gemini`:** the voice does not start:
  `pai-voice: PAI_VOICE_ROUTE must be second: the Gemini Live route was removed, and the voice does not start without a route`.
- **Anything else, or `second` without that configuration:** the voice does
  not start either, and the journal says why:
  `pai-voice: PAI_VOICE_ROUTE must be second, not "…": the voice does not start`
  or `pai-voice: PAI_VOICE_ROUTE=second needs PAI_VOICE_SECOND_CONFIG, the second route's configuration: the voice does not start`.
  A value is taken exactly: `Second` or ` second` is refused. `run_serve`
  refuses before anything starts. A bounded run (`pai-voice directed`)
  takes `second` only with `PAI_VOICE_DIRECTED_SECOND=on`.

**The lamps' voice since 19 October** (the owner, #1712). The product unit
(`deploy/product/pai-voice.service`), lamp-52e6's, the repo's lamp-4ace
unit and the attended pilot set `PAI_VOICE_ROUTE=second`, as lamp-4ace ran
it: `PAI_VOICE_SECOND_CONFIG=/etc/pai/voice/second.json`,
`PAI_SECOND_CHAT=deepseek`, `PAI_SECOND_SEARCH=deepseek`,
`PAI_SECOND_SPEECH_MODEL=eleven_v4_turbo`, the down-line and the wait cue.
**Since ruling 1 of 23 Dec 2026 the product unit's lines are answered by the mind:**
`PAI_SECOND_AGENT_URL=bus:voice/say`. The mind hears every line on `hearing/line`
and the voice speaks its words as they come on `voice/say`; `pai-mind` is a product unit
beside it ([mind.md](mind.md)). The voice's own chat, and `PAI_SECOND_CHAT` with it, was
removed on 24 December.

**A product lamp needs nothing a person adds** (the first builder at 21:08
and 21:14). Every service goes through the Autonomous relay with the one key
the lamp already has:
- DeepSeek's chat and search go through the relay
  (`https://campaign-api.autonomous.ai/api/v1/ai/v1/deepseek`, #1939), with
  second.json's `llm_credential_file`, so the unit loads no credential.
  Since #2978 the voice takes that address itself from `llm_base_url` on the
  company relay, so the product unit no longer sets
  `PAI_SECOND_DEEPSEEK_BASE_URL`, and the relay's routes may route the chat
  (#2882). Nor do lamp-4ace's, lamp-52e6's or the 4ace pilot's units: an
  address a unit gives is never routed (Queue #3126: lamp-4ace's r11 without
  it, 0.39 s off the median, every chat begun before the wait sound).
- Speech to text and the voice fall back to the text model's base and key,
  as on V1.

It needs two files in `/etc/pai/voice`, root's and 0600:

| File | Placed by | What reads it |
|---|---|---|
| `second.json` | install, and an update round before it writes a voice unit that names it, from `deploy/product/settings/second.json` (the relay's `…/api/v1/ai`, `gpt-4.1-mini`, ElevenLabs), kept up to date while it is install's own; a lamp's own is kept. On a lamp whose updater predates the round's step, the voice places the same bytes as it starts when the file is missing (`second_config::place_product_if_missing`; updates.md) | `PAI_VOICE_SECOND_CONFIG` |
| `credential` | setup (the user's key), or install from V1's config; the same file `provider.json` names | second.json's `llm_credential_file`, for every service |

Without either, the voice does not start. `pai-selftest`'s `voice_route` part names what is missing (`selftest.md`).

lamp-4ace's repo unit takes DeepSeek through the relay too (the owner,
21:3x: "instead of using their direct deepseek key"), and loads only
Gemini's key (`LoadCredential=gemini.key:/etc/pai/voice/second-llm.key`).
The A/B of DeepSeek direct against the relay takes `deepseek.key` in
`probe-cascade`'s own transient unit, never in the voice's. Its own
second.json names `second-llm.key`, `second-stt.key` and `second-tts.key`,
which hold the relay key.

With `second`, the journal says once at start:
`pai-voice: the voice route is second only (PAI_VOICE_ROUTE=second): speech to text, a text model and speech answer every turn; Gemini Live is not used`.

**Telling the sessions apart.** With `second`, and only then, the session's
`run_start` record carries `"voice_route":"second"` (`Routes::mark`), and
voice-eval's importer keeps it in the imported attempt's evidence
(`evidence.voice_route`); an unknown value is refused. `provider_kind` stays
`gemini`: the kind of provider that may answer every turn, so the A/B's
sessions import against the same scenarios (the reviewer on #1686).

**What leaves the lamp, on every turn:** each admitted line's audio goes to
speech to text, its words (and a look's picture) to the text model and the
answer's text to speech, as in "A turn on the second route" above, now on
every turn and not only after a take-over
([service-privacy.md](service-privacy.md), "Which service hears a line").

**How.** The route starts in the state a take-over leaves, with no Gemini
behind it. `spawn_rig` starts the `second` worker where Gemini's would be,
in `rig.provider` (`Routes::workers`), with `second::arguments` (Gemini's
worker's arguments and both configurations, less `--keep-link` and
`--wait-for-room`) and `--only-voice`; `Rig::second` is `None`. No Gemini
worker is started, so no Gemini session is opened. Its readiness is taken
during startup as Gemini's is (`StartupEvents::poll`). Every turn, spoken
requests, the lamp's own written turns, reminders, called and named turns
and looks, then goes to it through the paths written for `rig.provider`, as
after a take-over: authority, leases, cut-ins and duplex, the say service,
notes, the tools declared, and the voice state, Expression and the ring on
the bus. Nothing is held, replayed or switched, and no `voice_route_*`
record is written.

- **The link, when it is the only voice** (#1844, the first builder's yes,
  19 Oct; `second_provider/link.rs`). Before, it said Ready once at start
  and never again, so with the Wi-Fi off every turn failed in silence and
  `robot/online` stayed true. Now a turn that fails on the network (a
  connection refused or reset, a connect that timed out, an answer that
  never came: `Transport`, `ConnectTimeout`, `ResponseTimeout`, at any of the
  three services) checks whether the services' hosts answer at all: a bare
  TCP connection to the chat's, the speech's, speech to text's and Gemini's
  host at once, nothing sent, any answering within 4 s enough
  (`PROBE_WITHIN`; 2 s until #6414, so a host 3 s away across a slow
  border is no outage). One answering: a service was slow or refused, and
  nothing changes (a status, 401, 429 or 5xx, never checks: the service
  answered). None: the link is Unavailable with the turn's fault, and the
  check runs every 5 s (`PROBE_EVERY_US`; it was 30 s until #1844's run
  on lamp-06c1 found the Wi-Fi back 38 s before the lamp knew), and at once
  when the kernel's default route comes back (`/proc/net/route`, read every
  500 ms while down, `ROUTE_EVERY_US`), until one answers, when it is Ready
  again in a new session. The journal says
  `pai-voice second: no service host answers after a turn failed on the
  network: the link is down, checked every 5 s` and `… a service host
  answers again: the link is back`. So the offline logic follows it as it
  follows Gemini's ([offline.md](offline.md)): with the offline voice (always
  on since 11 Dec) the offline line once and the breath, `robot/online` false from health
  and "I'm back online." after; offline speech is
  a local-only turn that never reaches this worker, which is why the check
  runs on its own. The first turn of an outage still fails as before (it is
  what finds it). A standby's link is unchanged.
- **Its exit ends the voice**, as Gemini's does (`coordinator::mandatory`):
  it is the only voice. A standby's exit is still dropped, and Gemini goes
  on.
- **Its stop is Gemini's (#1620), except that a killed worker is not a
  failure (#8081).** On a stop (SIGTERM, a mute, a fault)
  `Rig::shutdown` sends it Stop with the other workers and holds it to the
  same shared deadline, exit recheck, kill, reap and cleanup accounting
  (`WorkerExit` under its own role, `second`). One that is still busy at
  the shared 300 ms is killed and reaped. For Gemini's worker, and every
  worker that holds hardware, that stays a `ForcedStop` failure (a worker
  not confirmed gone must keep a microphone or a ring from being reopened).
  The second route's worker holds no device, only its sockets to the speech
  services, which end with it: killed and reaped it is a verified stop, so
  it is recorded (`worker_forced_shutdown` with `verified` true and
  `failure` false) and said in the journal, and it is not a cleanup failure.
  Before, such a worker missed 300 ms in about one mute in five while it
  was answering (a computer's mute, measured on 14967), the cleanup failure
  dropped the mute from the run's result, the voice exited 1 and the restart
  guard left the lamp muted until the owner unmuted it. Once reaped, its
  own two sockets (`second.c.w`, `second.d.w`), which a killed worker can't
  remove, are removed, only while each is a socket
  (`Worker::remove_reaped_sockets`); before, they stayed in the cycle's
  directory, its removal failed (`Directory not empty`) and the voice exited
  1 all the same (lamp-bde1, 24 Dec 08:52, a physical mute; any board). A
  path there that isn't a socket keeps the kill a failure. A kill or reap
  that failed is still a failure. Speech to text,
  the chat and the voice are tasks inside this one process, not children of
  their own; the endpoint is the session's, on either route. Tested
  mid-request and for a worker that ignores Stop
  (`second_route::a_stop_while_the_second_route_alone_is_mid_request_is_clean`,
  `a_provider_worker_that_ignores_stop_is_killed_and_named`,
  `a_second_worker_that_ignores_stop_is_killed_and_the_mute_stays_a_mute`).
  A stop during a blocking call no longer holds it: `serve` ends its tokio
  runtime with `worker::finish` (`shutdown_background()`), since a plain
  drop waited, with no bound, for running `spawn_blocking` work (a tool
  call, up to `tools::ASK_DEADLINE`, 1.5 s; a text's tool call; a DNS
  lookup) and outlasted the shared 300 ms, so the worker was killed and
  cleanup failed. The process exits right after; blocking work left
  detached dies with it, as the Live worker's detached call threads do
  (`a_stop_during_a_slow_tool_call_lets_the_second_worker_exit_within_its_deadline`:
  1.50 s before, within 300 ms after).
- **Its start never waits for a service (#1567).** The worker says its link
  is Ready, session 1, as it starts (`worker::run`), before any service is
  asked; speech to text and the chat connect per line. A refused or silent
  Deepgram, DeepSeek or ElevenLabs fails each line (`TurnFailed`, with the
  fault of `second_provider::fault`), never readiness, so the voice runs
  past the 25 s budget with `PAI_START_OFFLINE` on or off; the switch has
  nothing to wait for here
  (`the_second_route_alone_with_its_services_refused_stays_up_past_the_startup_budget`,
  `the_second_workers_link_is_ready_before_any_service_is_asked`).
- **No "My voice sounds a little different just now."** `--only-voice` turns
  the announcement off (`Engine::announcing`): there is no other voice to
  differ from, and it would be the first thing heard in every answer after
  two quiet minutes, ahead of the model's words.
- **A due reminder is said**, as the Live route says it, with
  `PAI_SCHEDULE_SPEAK` on (`Engine::saying_reminders`): the chat is given
  the Live route's own note for it (`provider_worker::reminder_note`, the
  item's words as data), and what it says is the reminder; a call it makes
  is not run, as the Live route's tool gate holds it, and an item the Live
  route refuses (empty, over 300 bytes, a control character) is refused the
  same way. Standing by, a reminder is still deferred
  (`ReminderDeferral::Disabled`), for Gemini to say once it is back. The
  journal: `pai-voice second: due reminders are said on this route, the
  lamp's only voice`.
  With `PAI_REMINDER_SAID_FIXED=on` (#9784, off unless set), one due on
  time (its lateness known and under 3 minutes), alone and not said again
  after a cut (`provider_worker::reminder_plain`) is said with no chat
  asked (`say_reminder_fixed`): the offline ring's words
  (`language::ring_words`, "You have a reminder." or, for a timer, "Your
  timer is done." in the owner's language, and its text), streamed from the voice as a fixed line, kept in the thread
  as the lamp's words, the turn ended answered. Phrased by a chat it came
  too late for room talk's gaps (p50 4.1 s, n=3888): the next person's
  line began 0.0-1.3 s after its audio began (n=22; 22 of 23 unasked
  lines over a person, 20.53 scene-hours, 8-9 Dec, one lamp;
  ~/lamp-rows/seventh-goal2/REMINDER-FIGURES-1209.md). A timer alone is said
  the same way (the room-talk scene's water item is a timer: a
  reminder-only line fired 0 times in the 2 of 2 blocks with the switch
  on, Nova 10 Dec, ~/lamp-rows/seventh-9784/out-74ff-1210-090714-live); a late
  one, joined ones and a repeat still go to the chat. Tests:
  `a_plain_due_reminder_is_said_as_a_fixed_line_only_with_the_switch`,
  `a_plain_due_timer_is_said_as_a_fixed_line_with_the_switch`.
- **The voice's own sayings are said**, as on Live (the first builder's
  20:15 on #1722): task news told unasked and progress news (each a
  written turn of the news's note, at the same quiet moment), a skill's say
  (`PAI_SAY`, answered `spoken` on the same proof), and news asked about
  (`check_agent_task`), whose key the turn takes out of the answer before
  its model reads it and sends as `NewsAnswered` (`docs/tasks.md`). So the
  tasks part is told a finished task was heard once its turn is heard
  whole, and closes its harness, as on Live. Tests:
  `coordinator::tests::second_route::news_is_told_once_at_the_next_quiet_moment_on_the_second_route_as_on_live`
  and `a_skills_say_is_said_and_answered_spoken_on_the_second_route_as_on_live`
  (the loop, both routes), and `second_provider`'s
  `news_asked_about_rides_on_its_turn_and_its_key_is_never_the_models` and
  `news_asked_by_voice_through_this_route_is_put_on_the_turn`.
- **A holding-only answer is asked to go on**, as on Live
  (`PAI_HOLDING_ANSWER=on`; the first builder's 22:54 on #1722). A spoken
  turn whose whole answer only asks the person to wait ("One moment."),
  with nothing called, sends `HoldingAnswer` before it completes, and the
  coordinator asks the route once to go on
  ([holding-answer.md](holding-answer.md), "On the second route").
- **Its input is taken late**, in order and from the parent's boot, as the
  Live worker's is since 40de19327 (`WorkerChannels::taking_late_input`): its
  input is checked against fresh authority when used, and its end would end
  the voice. Standing by it keeps the bound, as before.
- The wait's sound and the down line (always on) and `PAI_SECOND_SPEECH` work as with a standby.

**What differs from Gemini Live**, for the A/B to watch. All of it is as
after a take-over, but now for every turn:

- **Latency** is this route's (Latency targets, above): speech to text's last
  words, the chat's first words through the relay, then the first speech.
  A turn leaves the same `turn_finished` record on both routes.
- **The room is this route's own** (#1712: on 19 Oct the route alone missed
  two calls and answered a bystander, every line judged in an unknown room,
  since nothing published `room/state`). The second worker keeps the room in
  its process's `room_told::RoomTold`, as the Live worker keeps its own:
  - **fed by the engine:** a line begun (`heard`, and `began_over_the_lamp`
    for one begun over the lamp's voice) and more of it (`hearing`); its end,
    or its end as a sound; the lamp speaking an
    answer (`spoke`), or its own turn or a reminder (`spoke_unasked`); a call
    that does something (`answered_by_a_call`, not a lookup); and a line left
    unanswered;
  - **told and kept:** `room/state` on the bus at each tick, and the room's
    file (`PAI_ROOM_FILE`) kept about once a second and taken back at the
    start, as on the Live route.
- **The time, as it is asked** (`local_time::told_asked_here`, spoken
  turns and texts): each request is built as it is asked, so it is told
  the time then, exactly and with the words a person says it in, "It is
  7:49 in the evening, Monday 19 October 2026. Said aloud: seven
  forty-nine in the evening.", and to answer the time, the date and "how long
  until" from it; for their own timers or reminders, to call
  `list_reminders` first and count from when each is due (#10681: "how long
  until the timer goes off?" made no call on 9 of 10 runs of kit-10682 1e7e60846cc8 on build 21434, ~/lamp-rows/skill-builder/kit-10682). A Live session is told the time it opened and to call
  `the_time` first, which on this route cost a round: on lamp-4ace on
  19 Oct "what time is it?" called it, and that round's first event came
  2100 ms later. So `the_time` is here only for another
  place's time (`worker::time_elsewhere`): with `PAI_TIME_PLACES` it is
  told `worker::TIME_ELSEWHERE` and needs its place; without it, it is
  not given. Whether DeepSeek then answers with no call is not yet shown
  on a lamp. Since #9959 (no switch of its own), the line ends with the last two weeks by date, newest first,
  each with its days_ago ("Fri 18 Dec (today, days_ago 0), Thu 17 Dec
  (yesterday, days_ago 1), Wed 16 Dec (days_ago 2), ..."), the rule that
  "last <weekday>" is the latest such day before today, and that one day
  is recalled by its days_ago, never a span (`local_time::days_told`,
  about 520 bytes, ~130 tokens, a request); none while the clock is not
  set. All this is with `PAI_CLOCK` on; with it off, the request is
  told the time as a Live session without it is, roughly
  (`local_time::told`), with no last two weeks, as before (the first
  builder on #1921).
- **The lamp's place.** Without a saved place the model is told "You don't
  know where you are beyond your time zone." It also receives the rule
  for the area near the person
  (`local_time::AREA_ASKED`): for something near them, or a place it isn't
  sure it heard right, it asks which area before it searches, never
  picks one, and says where it looked when they didn't say. The weather and
  the time stay for where the lamp is, never asked about (#4337: on
  lamp-3e83 on 29 Oct a district speech to text misheard was taken for
  another, said as fact, kept for the rest of the talk, and searched).
  Neither is told while the owner's place from the app is kept
  (`PAI_OWNER_PLACE=on`, below).
- **The owner's place from the app** (`PAI_OWNER_PLACE=on`, #4333,
  [owner-place.md](owner-place.md)): a spoken line whose words need a place
  ("near me", nearby, the weather, opening hours:
  `owner_place::asks_for_a_place`) is asked with a note beside its words,
  as the staff note is (`Engine::noting_the_place`, `worker::place_noting`):
  the area's name and its rounded position, read from
  `/etc/pai/person/place` for each such line. No other line and no text
  is told it; none kept, nothing is told and the model asks where. While one
  is kept it stands for the lamp's place. The time note omits
  `local_time::AREA_ASKED` (`worker::place_line` tells
  `local_time::place_told_owner_kept` instead: where they are comes beside
  a request that needs it; ask only when unsure of a place heard; say where
  it looked when none was named),
  the weather's function called with no place answers for its
  position by its name, and its name's parts join the key terms speech to
  text listens for (read every 10 s). The journal says `request N: its
  words need a place; the model is told the owner's place`, never where.
- **The lamp's own light** (`PAI_LIGHT_TOLD=on`, on in the product;
  `light_told`): each turn's system message carries, after the other
  facts (`worker::facts`, the health line), one line with the light as the
  ring says it shows it on `light/state` now: "Your light now: on, warm,
  level 1 of 5." (the colour by name, one of `pai_msgs::Light::COLOURS`,
  the level of `Light::BRIGHTEST`), or "Your light now: off." with no
  colour. It is read from the bus's kept latest value as the message is
  made (a small file in `/run`, never a wait): a state the ring no longer
  says (it says it each second, each good for 3 s, `ring_light::STATE_LASTS`,
  so the line is at most about 3 s old), one with no lifetime, one that is
  no light there is, or none, tells nothing, never a guess. Not a
  function: past 32 the voice drops tools without a word. Without it, on
  lamp-52e6 at 9928 (4 Nov 09:30), "what colour is the light?" was
  answered "White — my light is on in plain white" three times while
  `light/state` said warm at level 1: the executive's catalog has only the
  light's setters, so the model guessed. The worker's journal says once at
  start that each turn is told the light. Off, or with no bus, the system
  message is as before, byte for byte.
- **A reply never says it kept something with no `remember` call**
  (finding K on #3504: lamp-06c1, 27 Oct, "Kept: the meeting room is
  called Orange." with `calls=none`, 2 of 4 remembers, the model copying
  its own earlier acknowledgement). On by default, on every turn of this
  route offered functions (not a quoted add-on's or a reminder's). Each
  round's reply opening is held only while its words could still begin a
  claim (`remember::claims_a_keep`: after up to three of "okay", "sure",
  "got it", "done"…, a keep that takes what was kept: "Kept:", "Kept.",
  "kept that/it", "I've kept that", "I'll remember that/this/it", "I've
  saved it", "saved that", and "đã ghi nhớ", "mình sẽ nhớ", "đã lưu"
  with anything after them). A bare keep that ends its sentence is a
  hard claim too (lamp-06c1, build 10226, 5 Nov: "Yes. Please keep that."
  answered "I'll keep it." with no call, and nothing was kept): "I'll
  keep it.", "I'll keep that!", "I will keep it", with only filler after
  it ("for you", "now", "safe", "then", "too", or after a comma at most
  two words), decided at `.`, `!` or the reply's end; "I'll keep it
  short.", "I'll keep it brief." and "I'll keep it?" claim nothing. A keep
  that names a time is a soft claim (lamp-06c1, 5 Nov: "I'll keep the
  dentist tomorrow at ten." with no call, and nothing was kept): "I'll
  keep the …", "I will keep the …", "I'll keep your …", whose sentence
  names a time (today, tonight, tomorrow, a weekday, the weekend, a month,
  "next week", am/pm, o'clock, noon, a digit, or "at" an hour) and has no
  state word (on, off, going, running, short, brief, quiet, low, warm,
  safe, light, lamp, volume, timer, alarm, music, the lamp's own settings
  such as brightness, screen, colour, percent or `%`, kelvin, level… or
  "in mind"), decided
  at its `.` or `!` (never a `?`), or at its first state word. "I'll keep
  the light on until ten.", "I'll keep the music going till six." and
  "I'll keep the timer at ten minutes." and "I'll keep the brightness at
  40 percent." claim nothing. On a line that is only a yes
  (`remember::heard::only_a_yes`), a first sentence that says back that
  it is kept is a hard claim too (`remember::claims_a_keep_said`,
  lamp-06c1, build 10538, 6 Nov, S14 req 363: "Yes. Please keep that."
  answered "Your goldfish's name, Pip, is kept." with no call, and the
  goldfish was never kept): it ends, past only filler (now, for you, too,
  safe, already) or "in (my) memory", with "kept", "saved" or
  "remembered" ("Pip is kept in memory.", "Pip is remembered now.") after "is", "are", "now", "been",
  "stays", "all", "safely", "already", a word ending "'s" ("it's kept",
  "Pip's kept") or a mark (`,`, `:`, a dash: "Your bike stays red,
  kept."), decided at its `.` or `!` (never a `?`). Only on such a line,
  whose reply is short, so only there is the first sentence held to its
  end; an answer to a question ("Is my goldfish's name kept?" "…, Pip, is
  kept.") is said as it comes. "Pip is kept as your goldfish's name." and
  "The light is kept on." claim nothing, nor does a "saved" whose
  sentence names a reminder, alarm, timer or setting ("Okay, your
  reminder for seven is saved.", "Got it, your settings are saved.":
  the Reviewer-lead's P3 on #5607, so a `set_reminder` it set is never
  said "not kept"); a preference saved is a kept thing, so "Your
  preference for green tea is saved." stays a claim (Thirteen's P3 on
  #5607), except beside a light's, volume's or `keep_rule` call of the
  same round, where "Done, your light preference is saved." is that
  call's (`remember::said_saved_preference`, Thirteen's P3 on #5701,
  `a_preference_said_saved_beside_a_light_call_is_that_calls`). A
  `recall` of the same request lifts the said-back rule only for a keep
  that names what it found and what the yes answers
  (`remember::said_kept_found`: each word of the said-back sentence and
  of the line the yes answers, `heard::yes_answers` with its lead-in
  ("Keep in mind …") left out unless a negation comes before it ("I
  never said remember that …" stays whole), past "kept", "name",
  "called" and the like, is one found thing's), judged only on a finished
  sentence (ended by `.`, `!` or `?`, or the reply's end), so a streaming
  "Yes, Pip is kept" lets nothing out before it ends: "Yes, please." to
  "My goldfish is called Pip." answered with a `recall` that found Pip,
  then "Yes, Pip is kept.", is said, true of what was found; "Yes, that's
  kept." after a recall that found the old red bike, "Yes, your bike is
  kept." after one that found the goldfish, the same after "My bike is
  blue now." with the old red bike found, and "Yes, Pip is kept, and your
  bike is kept too." streamed in two pieces, stay claims; a negated line
  answered ("My bike is not red.", "isn't", "never", "no") never matches a
  plain found thing, and a negated found thing ("Their bike is not red",
  "They don't like coffee") never matches a plain line: the negation must
  be equal on both sides (`remember::negates`, Thirteen's P2s on #5701).
  The keep's own sentence must say it the same way too: "Yes, your bike
  is red, kept." never confirms "My bike is not red." with the not-red
  bike found.
  A number counts however short (`remember::said_kept_words`), so "Yes,
  your daughter is 13, kept." after "My daughter is 13." with the old 12
  found, or locker 51 for a found 15, stays a claim. A decimal is one
  number ("1.5" is not "5.1"), and its `.` ends no sentence. Only what
  was kept backs a keep: a found thing's `asked_to_remember`, an active
  `recorded_observation` or a fact's `text`, never an exchange's `heard`
  or `you_said` (`remember::recall_found_words`), so an old exchange that
  heard "My goldfish is called Pip." with nothing kept leaves "Yes, Pip
  is kept." a claim, even when the recall finds the offer's own
  exchange. "cannot" negates, and a found thing also negates with
  "nothing", "nobody", "none" or "without" (`remember::found_negates`):
  "Yes, your daughter can eat peanuts, kept." after "My daughter can eat
  peanuts now." with "Their daughter cannot eat peanuts" found stays a
  claim (Heron's P2s at 8baef46c8f on #5701). Each finished keep
  sentence is judged on its own: only the sentences up to the last keep
  that names a found thing are said (`remember::said_kept_found_to`,
  `second_provider::claim_released`), and what follows stays held and is
  judged again, so "Yes, Pip is kept. Your bike is kept too." says
  "Yes, Pip is kept." and holds the bike as a claim (Second's P2s at
  c60b1a7b21 on #5701). An opening claim ("Kept: …") stays one (the first
  builder's P3 on #5607, `a_found_recall_lets_a_yes_say_it_is_kept`). A
  done keep or change backs the turn's keep (`kept_now`) even when a bare
  "Okay." after it is not told to confirm, so "Great, Pip is kept." is
  said there (Thirteen's P2 on #5701). "I've saved that." still is a claim. The softer claims count too (K3: lamp-06c1,
  28 Oct night, "Noted — you work at a library now, not the bakery." and
  "All right, I'll keep it in mind." with no call): "Noted" with what was
  noted after a dash or colon, or "noted that"; "I'll keep it/that in
  mind", "I'll bear that in mind", "I'll hold/hang on to that"; "mình nhớ
  rồi", "đã ghi nhận". A soft claim is a claim only in a round with no
  calls: beside any call it confirms that call ("Noted — timer set for ten
  minutes." beside `set_timer`) and is said as it comes (Reviewer-three's
  and Reviewer-two's P2 on #4137). At the first word that cannot begin a
  claim, it goes on as before. "I'll keep it short", "I'll keep the light on",
  "I'll remember to remind you at five", "Saved your playlist",
  "Remembered! …", "Got it", "Got it, thanks", "Noted." and "Noted,
  thanks." claim nothing (the reviewer-lead's P2 on #3628). A claim is held to the round's end: beside a `remember`
  call it is said. With none, its words are not said: beside other calls,
  those run and the next round is told nothing was kept
  (`KEEP_CLAIMED_UNKEPT`); alone, the model is told once and asked again,
  and a second such reply, or one in the last round, is said as
  `NOT_KEPT_LINE` ("I didn't keep that. Tell me again and I'll remember
  it."). With `PAI_KEEP_CLAIM_WHOLE=on` (#7878, off unless set), while no
  `remember` of the turn has run, a reply whose opening claims no keep is
  said sentence by sentence (`remember::unclaimed_sentences`), and a later
  sentence that says a keep or replace done (`remember::claims_a_change`:
  "That replaces wherever it was before.") is held, with the rest, to the
  round's end. With no call at all in the round it is a claim on this same
  path; beside any call, its words are that call's. First audio waits only
  for the first sentence to end (switches.md). Not held after any call of the same request but a `recall` ran
  unrefused, so a reminder set in round 1 may be confirmed in round 2,
  "Got it, I've saved that for five." (reviewer-three's and the
  reviewer-lead's P2 on #3628). A cut answer's finished rounds carried into
  a held line (#5026) count as the turn's own here too: a carried call that
  did something (its own round's result, matched by id within that round
  since ids repeat across rounds, neither `remembered:false` nor an error) backs
  the held line's "Kept: …", and a carried `remember_my_face` that saved
  backs its face claim; a carried keep refused or failed backs nothing
  (C135, lamp-06c1, 12 Nov, build 12226: request 26 kept the umbrella,
  entry 1665, a newer line cut it before its words, and request 27's
  "Kept: …" was said as `NOT_KEPT_LINE`). Tests: `a held line confirming a
  carried keep says kept`, `a held line after a refused carried keep still
  says not kept`, `a held line confirming a carried face save says saved`,
  `a carried keep after a refused one with the same id says kept`, `a
  refused carried keep never takes an earlier rounds result with its id`,
  `a carried keep held for a yes backs no kept`, `a forget not run in the
  held turn leaves a carried keep standing`, `a carried call with no
  result of its own round counts nothing`,
  `a reply never says it kept something with no remember
  call`, `a turn offered no function is never held for a claim`,
  `a keep said back to a yes with no remember is a claim`,
  `remember::tests::a_keep_said_back_on_a_yes_is_a_hard_claim` and
  `remember::tests::a_reply_that_says_it_kept_something_is_known_by_its_opening`.
  **A "Kept" after a yes whose `remember` kept nothing** (10 Nov rerun on
  lamp-06c1, build 11211): "Yes. Please keep that.", seen spoken with no
  offer waiting, called `remember`, which kept nothing and told the model
  so (`heard::YES_ALONE`, "Never say it was kept."), yet round 2 said
  "Kept—the office plant gets watered on Mondays." (S4, request 54: a room
  fact from ten minutes before) and "Fifty-three, kept as your lucky
  number." (S14, request 103). Neither opening was read as a claim, so
  both were said. A refused `remember` sets no keep for the turn, so the
  claim check above already holds a claim made after it; it only had to
  see these two shapes. "Kept" (or "I've kept") before a dash, with or
  without a space ("Kept—…", "Kept – …", "Kept - …"), is now a hard claim
  on any line; on a line that is only a yes, so is "kept", "saved" or
  "remembered" in a claim's own shape anywhere in the sentence: after "I",
  "I've" or "I have" ("Fifty-three, I've kept it."), set off by a mark before
  "as your" ("Fifty-three, kept as your lucky number."; "Pip is kept as
  your goldfish's name." stays none) or before "that"/"it" "for
  you" (`remember::kept_in_a_claims_shape`). A keep word as a plain
  participle mid-sentence is none, whatever mark comes before it (Third's
  HOLD on #5994: "Your plant, kept outdoors, needs watering.", "kept under
  the mat", "kept refrigerated" are said as they came), nor a word joined
  by a hyphen ("well-kept", "kept-up"), a state kept ("The light, kept on
  since noon, …", "I've kept it dim."; a state word inside a clause about a
  person is the fact's, so "I've kept that you like bright light." is a
  claim, Fourth's P3 on #5994) or a reminder or setting saved. The
  model's word choice is the cause, and the tool result told it the truth:
  the gate is in code, not in the prompt. Tests:
  `a_kept_said_after_a_yes_whose_remember_kept_nothing_is_never_said`,
  `a_kept_as_a_plain_word_after_a_yes_is_said` and
  `remember::tests::a_kept_before_a_dash_or_opening_a_clause_is_a_hard_claim`.
- **A reply never says a light,
  volume or timer action was done with no call that did it** (always on;
  #5215: lamp-52e6 at 9928, 4 Nov 09:38, "Lamp, set a timer to one
  minute." heard right got "Timer set. It rings at 9:39 am." with no call in
  any round and no timer; in an earlier run 4 of 14 device asks got
  "Louder." twice, "Brighter." or "Cooler." and no call). The claim test is
  strict, no phrase list (`action_claim::claim`): the reply, case, spaces
  and curly apostrophes aside, is or opens with one of the acting part's own
  lines, then its end, a '.', '!', ',', ';', ':' or a dash, never a '?':
  pai-actions' lines after a light or volume call (`action_claim::SAID_LINES`,
  held equal to `pai_actions::SAID_LINES`, every `short_say` and
  `already_say`: "Brighter.", "Louder.", "Done.", "I'm already as warm as I
  go.", "It already is." …), and the timer's own lines (`timer_line`):
  "Timer set." and "I'll remind you at H:MM am/pm." Not the line for a
  colour made ("My light is blue now."): with `PAI_LIGHT_TOLD` it is also
  how a turn answers "what colour is the light?", and kept colour calls
  carry their colour (#5101). A light or volume line stands beside a light
  or volume call, "Done." and "It already is." beside any call, "Timer
  set." beside `set_timer`, `set_reminder`, `repeat_reminder` or
  `snooze_reminder`, and "I'll remind you at …" beside those or
  `list_reminders`, which it also answers, each made in any round of the turn (beside calls of another kind, which run, the next round is told only the claimed kind wasn't done and the others mustn't be called again, `action_claim::beside_calls_note`) (a cut answer's carried
  rounds too), never a round declined with `not_for_me` and asked once more
  because the lamp was named to a face: that round's calls run none, so
  none of them backs a claim (Reviewer-three's after-merge P2 on #5215:
  `[not_for_me, set_timer]`, then "Timer set." said with nothing set). Each
  round's opening is held only while its words could
  still begin a claim; at the first that fits none, or a claim whose call
  an earlier round made, it goes on as before. A claim with no call yet is
  held to the round's end: beside a call of its kind it is said; beside
  other calls its words are not said, those run, and the next round is told
  (`action_claim::NOTE`); alone, the model is told once and asked again,
  and a second such reply, or one in the last round, is said as
  `action_claim::NOT_DONE_LINE` ("Sorry, I didn't do that. Could you ask me
  again?", a fixed line), after anything an earlier round held. A step word
  alone (not-speech.md) takes the same one ask again, then the line. **A
  schedule change claimed beside a held schedule call is never said**
  (Fifth's gate on lamp-52e6 at 16714, 29 Nov 07:01: after its
  `set_timer` was held by the hearing rule, "I swapped the five-minute
  timer for ten." was said, and no timer was left). A schedule call the
  hearing rule holds ends its request, so no round after it is asked; a
  claim a schedule call could make (`Claim::of_the_schedule`: a timer or a
  reminder set or changed, a reminder's time, a snooze, "it" turned off,
  "Done.") said in that call's own round waits for the round's calls,
  whose outcome its words come before (Reviewer-three's HOLD on #9003:
  "I swapped …" beside a cancel that cancelled nothing and the set it left
  held). Once they ran and back it, it is said; when one stays held, it
  never is (`its reply's timer or reminder claim is not said: a schedule
  call beside it was held`). A forget among those calls drops the words
  with the context they were written in, whatever its outcome, so they are
  never said after it (`… the words that waited for its calls are dropped
  with the context before the forget`, Reviewer-three's P1 on #9003). The
  journal says the kind and the turn's call count, never the words:
  `its reply claims a timer or reminder action no call made (0 call(s) in
  the turn): not said, asked again (PAI_ACTION_CLAIM_CHECKED)`, and `…
  claims again an action no call made (…): said it wasn't done`. Answers
  that claim nothing ("It's 9:39.", "You have one timer, for tea, at 9:39
  am.", "Okay, louder.") and a turn that made the call are byte for byte
  as they came. Not on a turn offered no
  function. Only English replies can match: in another language the
  model's words are never the acting part's English lines. Tests:
  `second_provider::tests::action_claim::*` and `action_claim::tests::*`.
  **A light act told as under way** (always on since 11 Dec 2026, its
  switch `PAI_ACTION_CLAIM_DOING` removed; #7285: lamp-52e6 core w2
  on 13333, 13417 and 13495, "Hold on, hey Lamp, make the light a little
  warmer." answered in three words with `calls=none`): the phrase runs
  read only what was done or promised, and the worded claims (below) are
  always read. A reply whose first sentence past
  lead words opens with a verb acting on the light in "-ing"
  (`action_claim::LIGHT_VERBS`: warm, cool, dim, brighten, switch, turn,
  change, make, set, each held by a test to the light functions' text; not
  "Thinking about blue whales.") (bare or after "I'm"), has at
  most six words, names one of the light's acts as `pai_actions::catalog`
  declares them (a step function's name past `light_`, or a colour
  `light_colour` takes), and has no '?', "not" or "n't" is a light claim
  (`action_claim::doing_claim`: "Warming that up.", "Switching to
  blue."), held and asked again as above. Only the reply is read, never
  the person's line: "A red fox lived alone." and "Cool, glad you like
  it." are said as they came. A reply whose first word is no "-ing" verb
  is decided at that word, so it is not held. The journal adds
  `, an act told as under way: PAI_ACTION_CLAIM_DOING`.
  **The unplug's acts** (#6457, `Claim::Unplug`): a reply opening with the
  unplug's own acts in the model's words (`action_claim::UNPLUGGED`:
  "I'm preparing to fold — please wait …", "Still preparing …",
  "Staying on, then — standing back up.", "I'm turning myself off.")
  stands only when a `prepare_to_unplug` or `stay_plugged_in` ran in the
  turn, by its name or through `use_skill` naming it, with an answer that
  is no error (`action_claim::unplug_in`, by the outcomes the turn keeps of
  its calls; a `use_skill` that ran no skill backs nothing). Readiness
  opening the reply ("Safe to unplug me now.", `Claim::UnplugReady`) no
  call backs: a `prepare_to_unplug` that ran has only begun the fold, and
  only the skill's guarded `ready` line says it is safe (Twelve's P2 on
  #6532). While the skill's turn-off ask is open (the lamp's last words in
  the exchanges end with `language::UNPLUG_ASK_OFF`, in English or the
  owner's language; the skill's exact lines are kept as the lamp's own in
  the thread once played, `coordinator.rs`), or once a `stay_plugged_in`
  ran (`action_claim::stayed_in`), such words are dropped, never asked
  again and never the not-done line: the skill says its own exact line for
  that answer (journal: `its reply claims an unplug action while the
  skill's ask is open or after a stay ran: not said, its N call(s) run
  (PAI_ACTION_CLAIM_CHECKED)`). Said in
  the round that calls an unplug tool, the words ran ahead of it: not said,
  no note, and the next round speaks from its answer. Otherwise the path
  above: asked once with `action_claim::NOTE`, then the not-done line. The
  check is in-process string and list work: no network call and no wait is
  added; a dropped claim makes the turn shorter, and only a caught claim
  outside the ask costs one more chat round. Not judged: "It's safe to
  unplug me." (a reply opening "It's" is decided at its first word), claims
  in a later sentence, other languages.
- **With `PAI_LIVE_FACT_CHECKED=on` (on in the product; #7605), a live figure is never
  said with no lookup behind it.** On lamp-9adf (18 Nov, build 13929) "what
  is the gold price today?" got "around $4,050 an ounce" with `calls=none`,
  and Da Nang's weather "right now" and "tomorrow" was answered from Ho Chi
  Minh City's of earlier turns. `crate::live_fact` judges each sentence of
  a reply by its own words alone, never the person's line (the
  reviewer-lead's HOLD on #7719), one at a time (`said_quietly`, before the
  keep-quietly and offer holds). The first that states a live figure
  (`live_fact::states_figure`: a price, digits with a currency sign or word
  or a gold unit, "$4,050 an ounce"; degrees or wind beside a weather word,
  a live marker such as today, now, tomorrow or this evening, or a weather
  opening such as "It's" or "Expect"; a percent or points beside a market's
  word, up, down, rate, index and the like, or a live marker; a score "2-1"
  beside a result's word, won, lost, leads and the like, never "beat", or a live marker;
  or a weather condition with a capitalized place; number words count with
  their unit, "sixty-seven dollars"; never a time, a date, a count, a
  recipe's grams or oven heat, a boiling point or "100% sure") that no
  lookup in the turn found (`live_fact::found`: a `web_search` or
  `fetch_page` answer with results, a page's words or a price backs any
  figure, a `weather` answer with the weather backs only the weather's
  figures; an error or an empty search, `{"results": []}`, backs nothing,
  nor results whose every item has a blank title and text, nor a page
  read with a status of 400 or more (`fetch_page` passes the page's
  status on when it is one) or an error page's title such as "404 Not
  Found"; one search or page that found backs every figure in the turn,
  on any topic; the chat's own search (`ChatEvent::Searched`) backs any; a cut answer's carried lookup counts
  only when its answer found something; another turn's never) is held with
  the rest of its round, and the round's words are not kept. A quoted line
  and a reminder's ring are not judged. On a line that asked no live fact
  (`live_fact::asks_live_fact` false: `asks_live`'s words, but a weather
  condition alone counts only in a question: the line has a '?', opens
  (past the lamp's call) with `will it`, `is it`, `does it`, `how's`/`how
  is`, `what's`/`what is` or `should I`, or has the condition right after
  one of those, `be` between allowed (V2, 26 Nov 18:35: speech to text drops
  the '?' too often). So "will it be sunny in Hanoi" and "is it raining in
  Hue" ask one, and "tell me a short story about a cat who goes to the
  beach in Da Nang when it's sunny." and "a cat who loved rainy days" ask
  none. Known limit: a question put another way with no '?' ("I wonder if
  it's sunny in Hanoi") asks none, so its numberless condition is said once
  words are out; kit-8646, 26 Nov, build
  16293: that story's "sunny" was held after its first piece's audio
  began, then asked again; the first-words wait still reads `asks_live`), once some of the turn's words were said,
  a figure with no number in it (a weather condition with a place) is
  said as it is, with no ask again and no extra round (#8615, the lead's
  choice (d'), 25 Nov: on lamp-52e6, kit-10824, a story about a
  cat said its first piece, then held "sunny in Da Nang" and asked again
  with `weather` required, 3.3 s of silence inside the story). Journal,
  once a turn: `a live figure in a line that asked none, words already
  out: said as it is (PAI_LIVE_FACT_CHECKED)`. A price, degrees, a score
  or any figure with a number (`live_fact::is_number`) stays held and asked
  again, as on a live line `asks_live` misses ("How much is an ounce of
  silver?"); so does any figure on a line that asked one, or before
  anything was said. Test:
  `live_fact::a_numberless_figure_in_a_line_that_asked_none_is_said_once_words_are_out`,
  `live_fact::a_story_line_naming_a_condition_says_its_numberless_figure_after_the_first_piece`,
  `live_fact::tests::a_condition_asks_a_live_fact_only_in_a_question`.
  The round-end check (`chat round N: K sentence(s) gave a live figure no
  lookup backs`) judges only what `Hold::pass` held, so the same rule
  applies there. "Words out" means a sentence went to the voice
  (`Hold::said`), before its audio. With no call, the model is asked
  once with `live_fact::note`, whose round must call the lookup it names
  (`live_fact::force`, `tool_choice`; `weather` when the held words speak
  of weather and it is declared, else `web_search`) and that then says
  again in full everything else the held reply said, as none of it was
  heard (#10680 f18: a made skill's say-back held beside a price was lost
  to the reply asked again, so its yes was never taken); a second such reply,
  the last round, or no lookup declared is said as
  `live_fact::COULD_NOT_LINE`. Beside other calls those run and the next
  round gets the note, told last, after the make line's ask again
  (`last_notes`), so its lookup is forced. Said in the round that calls a
  lookup, no note. In a reply that also makes a false action claim, the
  action claim's ask again is taken first and that round's live sentences
  are dropped with no note of their own; a later round's figure gets its
  own ask again, so one turn may be asked again twice, within
  `MAX_ROUNDS`. A doubted keep's take-back is said before the live block,
  so its ask again never skips it. Until a search has found something,
  the first words wait for their sentence's end (no clause or first-words
  split) only on a line that asks for a live fact (`live_fact::asks_live`:
  a live marker such as today, now or tomorrow, a price, rate or score
  word, or a weather word, never a place or a name alone, so "Hey, Lamp.
  Set a timer for 5 minutes." and "Play Spotify." never wait; the first
  builder on #8224, rule 7 and c7063146174, strict first). Only that wait
  reads the person's line, a word list named as an allowed exception to
  the rule against word lists, as `action_claim::WORDED` is: it decides
  only when the first words are cut and fails safe. Every sentence is
  still judged by its own words, and while a figure is judged a
  first piece (a clause or the first words) is cut before its first bare
  number or number word (`live_fact::is_number`), never with it, and the
  rest waits for its sentence's end and is judged whole, so "How much is
  an ounce of silver?", which the list misses, hears "Silver's around"
  and never "52 to" (the 06c1 S1 leg on #8224). Any other line is cut as
  with the switch off but before a number: "Your timer is set for 5
  minutes" is cut as "Your timer is set", as off, and "That's 3 sessions
  this week" at "That's", sooner than off, so its first sound is never
  later; a reply that opens with a number ("Three hours is 180 minutes.")
  waits for its sentence's end. A piece cut off before its
  sentence's end leads the rest when that is judged ("The temperature in
  Hanoi" said, "is 30 degrees." is still the weather's figure). The
  reply asked again is told the words its held round already said
  (`live_fact::note_after`; only words said past every hold count), and
  when it begins with all of them from any said piece on (so an opening
  it doesn't repeat, "Sure!", drops nothing else; case and marks folded,
  whole words only) they are taken off; when it doesn't go on from them and they end
  mid-sentence, the lamp ends them first with its own fixed
  `live_fact::BRIDGE`, "… let me check.", once a turn and never naming a
  tool, then says the reply asked again (or the could-not line; the said
  piece keeps dangling across rounds until words are said after it, and
  the bridge is spent only once said, so a second held round still ends
  with it, Thirteen's HOLD on #8224): "Silver's
  around … let me check. Silver was around $45 an ounce." (the first
  builder's c7066116904, after the 06c1 S1 leg said "Silver's around 52
  to Silver was around $45"); none when nothing was said before the hold
  or what was said ended a sentence. The journal says `said the bridge`.
  Words already said are taken off so they are
  never said twice (#8224's row: "In Hanoi right now In Hanoi right now
  it's 20°C"); another start, or a word only begun ("nowadays"), keeps
  every word. The journal says `the reply asked again began with the N
  word(s) already said: not said again`. The journal says `N
  sentence(s) gave a live figure no lookup backs …: not said, asked again
  with T required (PAI_LIVE_FACT_CHECKED)` and, once the ask again
  speaks, `the live figure's ask again said its first words N ms after it
  was asked`, or `… ended in the line that it couldn't look it up N ms
  after it was asked`: the extra round's time. A round after
  `start_agent_task` has answered in the same request is never judged, its
  first words never wait (`live_fact::Hold::ran`, #8556): its read-back
  restates the person's own ask, and on lamp-06c1 (25 Nov, build 15903)
  "…a short poem about rain" was held as the weather ("rain" with "Code" as a
  place), so the model called `start_agent_task` again and one ask prepared
  two tasks (`docs/tasks.md`, "The same start again in one request").
  English only. Tests:
  `second_provider::tests::live_fact::*`, `live_fact::tests::*` and
  `held_forget::a_take_back_is_said_before_a_held_live_figure_asks_again`.
  With `PAI_LOOK_FIGURES_SEEN=on` too (off unless set), no reply's words
  ever back a figure, but a look turn whose own still is in the chat asks a
  held figure again differently (`live_fact::Hold::picture_only_due`,
  `second_provider::figures_seen`). When no sentence held in the round needs
  a lookup (`live_fact::needs_lookup`: a live marker, today, currently,
  these days, nowadays, …, where a tag's own "now", "current", "up" or
  "down" right before its price, or "now" right after it, is none,
  `live_fact::PRINTED_WORDS`, so "Now $9.99", "marked down to $9.99",
  "was $20, now $15" and "$12.50 now" are read off the picture while "The
  current price is $9.99." is not, nor a percent or points after such a
  word, a market's move ("The S&P 500 is up 1.2%.", "Apple is up 4% now.";
  "up to 50% off" is then looked up too, which fails safe); the weather's own figure, degrees or
  wind or a condition with a place after in/at/for; a gold unit; a
  market's word, stock, share, shares, trading, trades, rate, bitcoin,
  eth, …, or phrase, "gold at", …; a commodity priced, gold, silver, oil,
  crude, Brent, WTI, a barrel, gas, petrol, the greenback, …
  (`live_fact::PRICED`, so a gold ring's or olive oil's tag is looked up
  too); a currency named as the
  thing priced, "The euro is now $1.08", never as a figure's unit, "45,000
  dong", nor a weight, "$3 a pound" (`live_fact::CURRENCY_NAMES`); a
  currency pair, "USD 1 to 25,400 dong"; or a conversion, money figures in
  two currencies, "$10, about 250,000 dong", where one currency's two
  prices are a tag's), the round called nothing, and the turn was
  not asked again already, the model is asked once more with
  `live_fact::PICTURE_NOTE` instead of a lookup: say only figures printed
  and legible in the picture, worded as what is written there ("the tag
  says …"); if none is legible, say so plainly; never estimate a figure or
  give one known from elsewhere. That note never opens as the lookup's
  note, so no lookup is forced with it. The next round's figures are said
  as they come, every other check still on them, except one that needs a
  lookup by the same rule, or a money figure in another currency than the
  first that round said ("The tag says 45,000 dong. That's about $1.80.",
  a conversion split in two), which is held and goes the lookup's way as
  in any round (`Hold::backs`). A bare number said first ("The tag says
  45,000.") names no currency and starts no such hold: in a reading it is
  most often no money ("500 grams", "model 16"), and taking it for one
  would hold the tag's own price after it and send that to a lookup, so
  "The tag says 45,000. That's about $1.80." is said, a named limit. That round has a look's bound to begin in,
  `LOOK_BEGIN_WITHIN` (5 s) from its ask. If it says nothing, its chat
  fails before any of its words, or it has not begun in that bound, the
  lamp says `live_fact::CANT_READ_LINE` ("Sorry, I can't read that from
  here.", in the owner's language), never silence, after the bridge when a
  piece said before the hold dangles (`Hold::bridge`); a chat that fails
  after some of its words ends the turn with them as its reading, said
  whole, with no can't-read line after them.
  The
  journal says the ask (`… gave a figure no lookup backs in a look: not
  said, asked again to read only what the picture shows`) and its outcome,
  numbers only (`the picture-only ask again ended in N ms: a figure said /
  no figure said, its own words / nothing said: can't read, K figure(s)`,
  `… called N function(s) …`, a take_a_look's call too, `… failed after N ms: can't read / its words
  said stand, K figure(s)`, `… had not begun in N ms: can't read`, `…
  ended in N ms: H sentence(s) held for a lookup, K figure(s) said`, each
  timed from the ask again). A held
  figure that needs a lookup goes the lookup's way, as in any turn; so does
  every held figure once the still has left the chat (the chat refused it,
  round 1's calls swapped it for the words, a forget's fresh context:
  `Hold::unseen`), and in a turn with the owner's photo (`PAI_ATTACHMENTS`)
  rather than a look's still. The cost: one more chat round with the
  picture still in it before the figure is said. Round 1 of the incident's
  look (lamp-6baf, 8 Dec, read-03) took 2.9 s with the picture, so expect
  about 3 s more silence, at most 5 s before the can't-read line; and trust in the model not to say "the tag
  says $799" of a tag it cannot read, which the look set's confidently
  wrong line measures. Three rounds of reading the reply's own words for a
  figure read off a tag (#9900) kept letting through a price known, not
  read ("The screen shows the iPhone 16 for $799.", "The iPhone 16 is
  priced at $799."), so the model is asked to read instead. Only with
  `PAI_LIVE_FACT_CHECKED`; without it the worker says so and nothing
  changes. On lamp-6baf (8 Dec, the look set's quiet-room run) read-03's
  "how much is this?" of a price tag was held as `a live figure no lookup
  backs (0 call(s) in the turn)` and asked again with `web_search`
  required, and nothing of the price was said; in the busy run 2 of the 3
  holds were look turns. Tests:
  `live_fact::tests::a_look_turns_held_figure_is_asked_again_from_the_picture`,
  `second_provider::tests::live_fact::a_look_turns_held_price_is_asked_again_from_the_picture_and_said`,
  `a_picture_only_ask_again_that_says_nothing_or_fails_says_it_cant_read_it`,
  `a_look_turns_live_or_market_figure_and_the_switch_off_keep_the_lookup`,
  `a_look_turns_picture_backs_nothing_once_it_has_left_the_chat`,
  `only_a_looks_own_still_backs_figures`, `the_owners_photo_backs_no_figure`,
  `a_refused_still_backs_no_figure`.
- **A claim the model words its own
  way is held the same way** (always on; #5215's open shape: on 10441, 5 Nov
  04:24, "Hey Lamp, keep the light on until ten." got `calls=none` and
  "I've kept the light on until ten.", and nothing held the light, so
  claimed-not-done stayed at 1). `action_claim::claim_as` reads, beside the
  strict lines above, a short run of words at the reply's start, bare or
  after a lead-in and a mark ("Okay,", "Sure.", "All right,", "Got it,",
  and for these runs alone a greeting, `action_claim::GREETINGS`: "Hello.",
  "Hi,", "Hey,", "Morning!", "Good morning.", "Noted." and the like; GO-159
  on a lamp, 14 Nov, 12958: "Hello. The light will stay on until ten." and
  "Good morning. I'll keep it on until ten." beside only a `keep_rule`
  were said as they were), each tied to one family with a call behind it (`action_claim::WORDED`):
  a timer, reminder or alarm set ("Timer set for one minute.", "I've set a
  timer for …", "Reminder set …", "I'll remind you in …", "Your
  one-minute timer is set.", the last also standing beside
  `list_reminders`) or changed ("I swapped the five-minute timer for
  ten.", "I've moved your reminder to …": lamp-52e6 at 16714, said after
  its `set_timer` was held); the light or volume changed ("Okay, louder.",
  "Brighter now.", "I've turned the volume up.", "I turned off the light.",
  "Turned it down.", "I've made it warmer.", "Lights off."); the same said
  as it is done ("Turning it up.", "I'm turning off the light.", "Dimming
  the light.", "Making it warmer.", "Setting a timer for one minute.",
  "Starting a timer now."), each closing at the sentence's end, a timer's
  "for" only with a time and its unit after it ("for five minutes", "for 6
  pm", "for half an hour", "for tonight"), so "Turning it off and on again
  usually helps.", "Setting a timer now would be smart.", "Setting an alarm
  for six is a good idea." and "Starting a reminder now isn't possible." are
  no claims, and "Raising the lamp." (the arm) is none either; and the light
  kept on or off until a time ("I've kept the light on until ten.", "The
  light stays on until …", "I'll keep my light on until …", with no "the",
  "my" or "your" too when a clock follows ("Light stays on until 10 pm.",
  "Light's on until ten.", #5215 claim #1; "Light stays on until you say
  otherwise." is none), the hold said as never going out before its hour
  ("The light will stay on and won't go out by itself before ten.", "It'll
  stay on and won't go out before ten.", closing at the clock; GO-159, 14
  Nov; "… won't go out by itself." is none), or "for" with
  a time after it: digits, a number word, "the night" or "tonight", so
  "I'll keep my light on for ten minutes." is one and "I left a light on
  for you." is not. State replies with "for" close at the duration and
  optional unit: "It stays on for ten minutes." is a claim, while "It stays
  on for ten minutes after a tap." is an explanation. Clock/decimal marks
  stay inside the time in all worded runs; a trailing numeric mark waits
  for lookahead or model completion. Generic end slots defer commas to the
  sentence's end, so "Okay, louder, right?" is no claim. Bare keeping and
  duration-state replies allow only "as you asked" or "as requested" after
  a comma, and still reject a following question. "It remains on for half
  an hour." remains a claim; "until" and "till" retain their word runs;
  `action_claim::Claim::LightKept`, which a light call, a
  Schedule set or `keep_rule` makes). The sentence such a run opens must
  not end in a '?', and a step word after a lead-in must be followed by its
  end or a mark ("Okay, louder music it is." is no claim). Still no claim:
  a colour said ("My light is blue now."), "I'll remind you at nine.", "I
  can keep my light on until ten …", a status question or answer that
  opens with another word. **Beside any call a worded claim stands** (the
  first builder's P2 on #5588): any call in the turn, this round's or an
  earlier one's, lets it stand, so work another tool did ("I've added a
  reminder to your calendar." beside `service_write`, "I've turned off the
  lights." after `use_skill` or a hand-over) is said as it is. **Unless it
  says a limit no call carried** (the first builder's ruling on #5215: a
  claimed time the call can't hold counts as unbacked; on lamp-52e6 "Hey
  Lamp, keep the light on until ten." got a `keep_rule`, which keeps the
  light on always, and "I'll keep my light on until ten."). The limit is
  the reply's first clock after "until", "till", "at" or "for" ("ten",
  "10:30 pm", "10.30", "22:00", "ten thirty-five", "a quarter past ten",
  "half past ten", "ten to ten", "five past nine", "a quarter to midnight"
  = 11:45 pm, "noon", "midnight") or length after "for" or "in" ("one
  minute", "a minute", "5 mins", "twenty-five minutes", "half an hour",
  "an hour and a half", "one hour and thirty minutes"), read by
  `action_claim::worded_limit`. A bare hour is a clock only before the
  reply's end, a mark (not '%'), "am", "pm", "o'clock" or a day word
  ("tonight", "today", "tomorrow", "this", "in", "on"), and never past
  twelve: "until ten." and "set for ten." are clocks, "at 20", "at 10
  brightness", "at ten percent", "at 20%" and "at one point" are no limit,
  nor is "until you're back". **Only the first limit
  is judged**: a second one in the reply ("Timer set for five minutes, and
  I'll keep the light on until ten." beside a 300-second set) is not
  checked, and while the reply streams, a limit in a piece after the one
  that ends its first sentence is not either. Such a claim stands only
  beside a call of its kind that carried it (`action_claim::stands`):
  `seconds` of the same length (`set_timer`, `snooze_reminder`) or a
  `time`, `from` or `to` on the same clock (`set_reminder`,
  `repeat_reminder`; a clock said without am or pm takes either). For a
  timer or reminder claim only, a clock stands beside `set_timer` or
  `snooze_reminder`, whose ring is a length from now ("Your tea timer is
  set and will ring at 9:39."); never for a kept light, so "I'll keep my
  light on until ten." beside `keep_rule` and a five-minute `set_timer` is
  held. **A kept light's claim** (`action_claim::Claim::LightKept`, whose
  every run says "until", "till" or "for" and a time) **is never carried**:
  no call keeps the light until a time (a light call and `keep_rule` carry
  no limit, a Schedule call keeps no light), so it is held beside any
  call, whatever follows its hour ("I'll keep my light on until ten and
  then dim." beside `keep_rule`, "… until ten." beside `keep_rule` and a
  22:00 `set_reminder`, "… for five minutes." beside `keep_rule` and a
  300-second `set_timer`; the Reviewer-lead's P2s on #5737 at
  2dffedb30b). A reminder's time stands beside `list_reminders`, which reads back
  what is set, only when the heard line is worded as a question
  (`action_claim::worded_as_a_question`: a '?', or its first word after
  the address one of the status question words, "could" or "would",
  requests asked as questions included), so "Your reminder is set for
  ten." after "Remind me at ten." with only a listing is held (the
  Reviewer-lead's two P2s on #5737). A known gap: "can you", "could you"
  or "would you remind me at ten" and "remind me at ten?" are worded as
  questions, so a set claim beside only `list_reminders` stands. A light
  call and `keep_rule` carry none. Otherwise it is
  held as a claim with no call: alone, asked again once, the note
  `action_claim::LIMIT_NOTE` saying the calls that ran did run and are
  not to be made again, and a second such claim said not done; beside
  this round's calls, not said, the calls run and the next round is told
  the same note. Its held lines end `(PAI_ACTION_CLAIM_CHECKED, in other
  words: PAI_ACTION_CLAIM_WORDED, a said limit no call carried)`. A
  limited claim beside a call that carried it ("Timer set for one
  minute." beside a 60-second set), a worded claim with no limit beside
  any call, and the lines in the acting part's own words (their times are
  a call's own result) are as before. **Nor do they judge a status question**
  (`action_claim::asked_as_a_question`: the heard line ends with a '?', or
  its first word after "hey", "hi", "hello", "ok", "okay" or "lamp" is
  how, is, are, do, does, did, what, when, will, can, has, have, was,
  what's, how's, where, where's, who, who's, why or which (a contraction
  kept whole, a curly apostrophe read as a straight one; #5604's P3);
  and it is no request, which opens there with "can you", "could you",
  "will you", "would you", "can I have", "please", "why don't you" or
  "why not" (El's P2 on #5615), or says "please"
  anywhere, case aside). "Lamp, can you set a timer for one minute?"
  answered "Timer set for one minute." with no call is still held:
  "Lamp, how long will the light stay on?" answered "The light stays on
  until ten." and "Lamp, is my timer still set?" answered "Your timer is
  set for one minute." are said as they are, while "Lamp, could you keep
  the light on until ten?" answered "I've kept the light on until ten."
  with no call is held. #5253's strict lines above
  still judge every turn, questions and turns with other calls included.
  Held, asked again and said not done exactly as above; when
  only the worded runs found it, the held and asked-again lines end
  `(PAI_ACTION_CLAIM_CHECKED, in other words: PAI_ACTION_CLAIM_WORDED)`
  and the said-not-done line reads `(<kind>, in other words:
  PAI_ACTION_CLAIM_WORDED; N call(s) in the turn)`. A turn that
  made its call and an answer that claims nothing are byte
  for byte as without it. Tests:
  `second_provider::tests::action_claim::*worded*`, `*other_words*`,
  `a_status_answer_to_a_question_is_untouched_by_the_worded_claims`,
  `a_strict_claim_to_a_question_is_still_held_with_the_worded_claims`,
  `a_request_asked_as_a_question_is_still_judged_by_the_worded_claims`,
  `a_worded_claims_limit_no_call_carried_is_held`,
  `a_worded_claim_with_no_limit_beside_a_kept_rule_stands`,
  `a_timers_length_said_stands_only_beside_a_set_that_carried_it`,
  `a_said_limit_no_call_carried_is_said_with_the_worded_claims_off`,
  `a_timers_ring_time_said_beside_its_set_stands`,
  `a_limit_after_the_first_sentence_is_judged_only_in_its_piece`,
  `a_kept_lights_clock_beside_a_rule_and_a_timer_is_held`,
  `a_reminders_time_beside_only_a_listing_after_a_set_ask_is_held`,
  `a_kept_lights_claim_is_held_beside_any_call`,
  `a_kept_lights_claim_after_a_greeting_beside_a_kept_rule_is_held` and
  `action_claim::tests::*`.
- **A reply never offers to keep what its `remember` call keeps** (finding
  K2 on #3504: lamp-06c1, 28 Oct, "Want me to keep that as the change?
  Kept — library now, not the bakery." in one breath). On by default, on
  every turn of this route. A sentence that offers to keep
  (`remember::offers_a_keep`: a question asked by the lamp, "me", "should
  I", "shall I", "can I", "may I", with "keep/save that, this, it, those,
  them, your", "keep/save" a thing named "for you" or "as your" ("Should
  I keep chess as your favorite board game?", "Want me to keep Thursday
  book club for you?", lamp-06c1, 5 Nov, S14; never "keep the light on",
  "keep you company" or "keep going"), or "remember/note" and what it
  takes; and "mình/tôi/em … nhớ/lưu
  … nhé/không/có muốn") is held, with the sentences after it, to its
  round's end (`remember::OfferHold`). Beside a `remember` call, or after
  one of the same request ran, the offer is not said and the rest is, in
  its order; with none, all of it is said where it was. "Shall I keep the
  light on?", "Do you want me to remember to remind you?", "What should I
  call you?" and "Bạn có nhớ không?" are no offer. The `remember`
  description adds "never also ask whether to keep it" (35 bytes). A
  `remember` call the store then refuses still leaves its offer unsaid.
  The early cut of a reply's first words (a clause, or
  `cutting_first_words`) waits while the opening may yet be an offer
  (`remember::may_offer_a_keep`: "Want", "Do you want", "Want me to keep",
  "Should I", "mình … nhớ"), so "Want me to keep that as the change?" is
  never said as "Want me to keep" first; "Let me check", "Can I help" and
  "Do you want to hear" are cut as before (the Reviewer-lead's and
  Reviewer-two's P2 on #4076). A turn ended on `NOT_KEPT_LINE` says what
  was held first (Reviewer-two's P3).
  Tests: `an offer to keep is not said beside the remember that keeps it`,
  `an offer to keep is not cut early into first words`, `a held offer is
  said before the line that nothing was kept`,
  `remember::tests::an_opening_that_may_yet_offer_to_keep_waits`,
  `remember::tests::an_offer_to_keep_is_known_by_its_question` and
  `remember::tests::an_offer_held_to_the_round_end_is_left_out_only_beside_a_keep`.
- **Held desk talk makes a busy room, with `PAI_ROOM_HELD_TALK=on`**
  (on in the product, off unless set elsewhere, #7332; the first builder on #7570 at 07:14 on 18 Nov).
  The room turns busy after three lines left alone as talk inside a
  minute (`room_told.rs`, `BUSY_RUN`, `BUSY_WITHIN_US`). With only talk
  counted (`PAI_SPOKEN_TO`) a line the rule held as said to nobody
  (`attention::NOT_SPOKEN_TO`) was no talk, and it counted only through
  `PAI_NAME_OR_FOLLOW_UP`, off in the product; so two people talking at
  a desk, every line held, never turned the room busy, and the busy-room
  paths (`PAI_BUSY_NO_FACE_RENEWS` among them) rarely acted. With the
  switch such a line is talk for the busy room, its run and its end
  clock, as a line the Policy held as not the lamp's is
  (`RoomTold::count_held_not_spoken_to`, `judged`); it ends no
  conversation (`talked_past_the_lamp`), however many are judged before
  they close (the newest eight kept; the Reviewer-lead's P2 on #7636), a held line the lamp then
  carries or answers is no talk, and nothing else of
  `PAI_NAME_OR_FOLLOW_UP` comes with it. Its cost: a lone voice's held
  lines count too, so one person talking to themselves, three lines in a
  minute, turns the room busy. Journal at start: `a line held as said to
  nobody is talk for the busy room`. Latency: none, bookkeeping at the
  verdict. Tests (the first fails with the switch off):
  `with_the_switch_held_not_spoken_to_lines_make_the_room_busy`,
  `with_the_switch_a_held_line_carried_or_answered_is_no_talk`,
  `with_the_switch_held_lines_judged_before_either_closes_end_no_conversation`. Not yet
  shown on a lamp: the first builder's row on lamp-52e6.
- **A line going on from the last one hears its sound first.** The
  coordinator ends a line at a short pause, so the owner's "Lamp, … what's
  the weather?" came as pieces of about 1.3 s, each a speech-to-text stream
  of its own, and the piece with the name got no words (lamp-4ace, 19 Oct,
  16:37 to 16:45: four such pieces around pai-name's hits, `results 0
  with words`). The engine keeps the last line's sound, its last 1.5 s
  (`KEPT_SAMPLES`): carried whole, 2 to 4 s of it held each line's words
  back 1 to 2.5 s while Deepgram worked through it (18:56). Only the name
  cut off on its own carries: a piece that came back with no words, or with
  the lamp's name alone (`attention::only_the_name`: "Lamp.", "Hey Lamp,",
  a word written for the name, greetings at most). One whose other words
  came back carries nothing. With `PAI_SECOND_STT_WARM=on` the name's
  piece comes back as "Lamp", where a socket opened for it heard nothing.
  On lamp-4ace on 20 Oct, "Lamp" alone was held as a short sound and the
  rest for no name: 4 of 6 held, twice (#2002's P1, the first builder at
  01:23). The name's words then begin the next
  line's, so it is judged and asked whole ("Lamp. what time is it?"), and
  its sound is not sent again: `request N goes on from request M: its 1
  words, the lamp's name alone, begin it; its sound is not sent again`. A
  line in the same session that
  the coordinator says continues it, or that begins within 1.5 s of its end
  when it was not answered (`CARRY_AFTER_END`), takes that piece's time,
  so a name pai-name heard in it counts for the line
  (`Engine::knowing_the_name_heard`, `wordless_call::Hearings::named_since`,
  from the hearings this route reads off `name/heard` as they come; until
  21 Dec it asked the bus for the last one, and the bus keeps none of an
  event's, so no name heard in a piece ever counted). Its sound is not sent
  again when the name was heard and the piece came back with no words: sent
  again, 1.5 s of it still held the words back about 2 s (the first builder
  at 19:21). The journal says `request N goes on from request M: the name
  heard in it counts; its sound is not sent again`. Otherwise, and so also
  when the piece's words are not back yet ("Hey Lamp, what" has more in it
  than the name), that sound goes into the line's stream first:
  `request N goes on from request M: its <ms> ms of sound go first`, with
  `, and the name heard in it counts` when it was. With no name heard, its
  window then begins at its own first sound, not where the first piece's
  did (#4226): that piece's time is when its line began, not its last 1.5 s,
  so on lamp-c0a4 on 29 Oct "Lamp, I want to cook something new this
  weekend." going on from desk talk read its name about 4.9 to 5.6 s in and
  was dropped 3 times in 10. A name in the carried sound still calls the
  lamp by the words it gives the line, and its hearing, come late, counts
  from up to `NAME_BEFORE_US` before it. The old words are not put before
  its own as well.
  The sound is let go 2 s after its line ended (`KEEP_AFTER_END`), at the
  next start, and never crosses a session.
- **A line's turn ends as soon as its words are out** on `hearing/line`. It
  answers nothing and holds nothing: no line waits for the next one, and no
  two lines are joined. `pai-mind` answers, and every talk (`voice/say`) opens
  a turn of its own.
- **What the lamp said is kept as what was heard** (always on,
  `crate::said_as_heard`; on in the product unit since #4547; #1712, the first builder's yes on #1722, 20 Oct 09:38).
  - **The fault it fixes:** this route sends each piece of an answer, its
    words and then its sound, as fast as speech is made, and a reply holds
    up to 30 s of audio. The worker keeps each piece's words as the lamp's
    as they're sent. So a line said over the lamp 5 s into a 15 s story was
    asked with the whole story as the lamp's words. "Go on" then skipped
    what was never heard, and the cut-in note's "you stopped there" meant
    the story's end.
  - **The coordinator** counts each reply's samples handed to the speaker
    (`Reply::handed`). It puts them on the Start of the line that cuts the
    reply, or of the first line after a Stop that cut one on its session:
    `heard_of_cut`, the cut request and its samples played. It's left off
    the wire otherwise, and the session record's `input_admitted` says it.
  - **The route** keeps each piece's words and samples as sent
    (`said_as_heard::Piece`). A wait sound and the announcement count their
    time with no words. So does a call written as words mid-answer, which
    the thread leaves out (`CallsLeftOut`, on the same text), so a cut never
    tells it back as the lamp's words (the reviewer's P3 on #2145).
  - **At that Start,** before the line is asked, the cut request's words in
    the thread become what was heard (`said_as_heard::heard`,
    `Thread::heard_only`):
    - each piece played whole;
    - then the played share of the words of the piece playing at the cut,
      rounded down, with "—" after them;
    - and nothing after.
  - **Nothing more of that answer is kept.**
    - **A cut before any word** keeps the exchange, with the lamp's part a
      dash. The next line is still asked with the person's own question,
      and memory is handed it too (the reviewer's P2 on #2145: "What's the
      capital of Peru?", then "and how many people live there?" before the
      answer sounded, had lost the question). A thread read back from its
      file knows such an exchange by its dash.
    - Its end is the heard end, so a question it never played isn't taken
      as asked (`lamp_asked`).
  - **The journal says** `request N: H of its answer's W words were played,
    M ms of it, before it was cut; request K is asked with only those as
    the lamp's`.
  - **The lamp's memory takes the answer as heard.**
    - The route sends a long story in seconds, and the lamp plays it for
      many more. So the worker no longer hands an answer to memory at its
      turn's end (`HeldHandOn`, with the worker's `--said-as-heard`).
    - It holds the answer until the next line or a written request begins,
      after that line's trim, or until 30 s have passed (`HAND_ON_WITHIN`,
      the most a reply can hold, and before memory's 45 s idle end), or the
      worker stops.
    - An answer held is handed on when a newer turn ends.
    - Memory's journal gets the same exchange as before, up to 30 s later,
      and as heard.
    - **Memory's side** (Twelve's conditions, 10:40 on #1722): at the
      turn's end the worker calls `remember::hold`, which keeps what that
      moment knew, the provider context's sources and rules, when it ended,
      and the forgets before it. The exchange is sent with those and the
      words as heard, so it links none of the next turn's recall ids and
      counts toward memory's idle end from when it ended.
    - **A forget reaches it:** each `forget` and `forget_everything` sent
      to the store is counted first, and the writer never writes an
      exchange made before one (`HandOns`), so "forget that" said as the
      line that cuts an answer reaches that answer, held or queued. The
      forget waits up to 300 ms (`FORGET_SETTLE`) for an exchange the writer
      has in hand. A forget that was done has its answer said but kept out
      of the thread the next turn is given, since it may name what went
      ([memory.md](memory.md), "A forget's answer stays out of the thread").
    - **The active turn forgets its copied context too.** Once an admitted
      `forget`, `forget_everything` or `forget_my_face` call returns, including
      an uncertain failure, the next round starts with the configured character and
      language, the current text-only question, and content-free names and
      outcomes of calls already run. It carries no earlier exchanges,
      memory notes, injected personal names, tool arguments or results,
      reasoning, per-turn notes, or picture. A confirmed held forget before
      round 1 uses the same boundary. Admission advances the shared context
      epoch and clears all retained earlier tool rounds, before awaiting
      either the held or ordinary forget call, alongside the pending
      rename. This clears the installed rounds and prevents stale copied
      rounds from being installed later. Cutting or dropping the turn
      during that await cannot leave those rounds for the next turn.
      Earlier `SentWrite` records retain request, attempt, timing and
      outcome accounting, but the epoch immediately invalidates publication
      of their display calls and results. Bounded raw receipt payloads may
      remain in memory until registration, completion or recovery scrubs
      them, or eviction drops them; immediate RAM zeroization is not promised.
      Handles cloned before the await, late registration or completion,
      and `services::send_state` fallback cannot restore raw call IDs,
      arguments or results. Final reconstruction and publication share
      admission's synchronization boundary. No new I/O or task is added,
      and receipt waits remain outside the publication lock. Recovery can
      hold that lock while taking a receipt-content lock, so admission is
      not guaranteed to be independent of contention. Ordinary batches preserve their
      producer context epoch when publishing finished rounds and registering
      send receipts, including the requested-audio runner path. An old
      batch that starts a send or finishes its round after admission cannot
      regain permission to display its old content. A late genuine success may
      update the fixed sent status; `Asked` and unknown outcomes remain
      uncertain, and confirmed refusals remain refusals. Duplicate-send
      guards survive without asking the model to reconstruct forgotten
      details. The after-return reset still rebuilds the current
      turn's local messages with fixed outcomes. Calls held or refused
      before admission do not clear the context. Custom character-file
      text remains configuration. This adds no deletion call, provider or
      audio cancellation, or switch, and makes no device-verification claim.
      Calls left in that model batch are not run: their arguments came from
      the old context. The next round may plan the remaining work afresh,
      and is told not to repeat calls already run. Partial deletion and
      uncertain outcomes are not described as complete. Setup-name, place
      and reminder deletion results retain only fixed success, kept or
      uncertain states. The same sanitizer carries `room_memory_result`,
      `sound_consent_result` and `face_expression_consent_result` only as
      `cleared`, `kept` or `uncertain` (the two consents also as
      `kept as a no`, a kept no a forget leaves with
      `PAI_NOTICING_BY_DEFAULT` on, #7767, which is no incomplete step);
      any other value becomes `uncertain`,
      with no raw payload copied. An absent field stays unreported and is
      never assumed successful.
      For room cleanup, the producer reports `cleared` only for a
      `forget_said` reply with `ok: true` and a nonnegative integer
      `removed` count, including zero; `ok: false` with `unknown_op` means
      `kept`, and other replies or a lost reply mean `uncertain`. Each
      consent-file removal reports `cleared` on success or `NotFound`,
      otherwise `uncertain`. A non-cleared room or consent outcome sets
      `everything: false`, and later successful steps cannot restore true.
      The sanitizer also downgrades an `everything=true` claim for any
      failed or uncertain step, including reminder cancellation failures
      whose producer leaves it true. These result fields add no calls,
      retries or deadlines and do not change the deletion's privacy scope.
      The reset also clears the prior acting answer’s silence-marker state,
      so the fresh round does not inherit its unspoken-reply protocol.
      Earlier memory-keep evidence and its claim-correction allowance reset
      too: a fresh offer to remember stays audible, and an unsupported new
      keep claim is checked again. Completed non-memory calls retain their
      existing confirmation allowance.
      The reset itself adds no memory-service read. Dropped work may need
      fresh planning within the existing round limit; normal context is
      composed again on the next turn. After `forget_my_face`, the sanitized
      receipt reports `face_forgotten` independently from
      `primary_memory_result` (`forgotten` or `uncertain`). An absent memory
      receipt stays unreported. `old_face_records_kept_apart` preserves the
      fixed old-record warning; an unknown note becomes
      `face_cleanup_uncertain`. The three fixed cleanup states survive, but
      this inner path never introduces `everything: true` because it does
      not perform the outer setup-name, place, voice-print, journal or
      reminder cleanup ([memory.md](memory.md)). A memory forget refused
      to ask which (`ask_which`) keeps that fixed flag as
      `asked_which=true`, never its note, and the fresh chat tells the
      model to ask which and not call forget again in this turn (C134,
      `after_forget::tests::a_forget_that_asked_which_stays_asked_past_the_reset`).
      A plain "Yes." to that which-question, with `forget {}`, names
      nothing and is marked bare, so the lamp asks which again and never
      takes their newest keep (`forget_last`), nor, with a `source_id`,
      the model's own pick by id; a held forget run on that
      yes goes through the same guard (the Reviewer-lead's P2 on #6575,
      [memory.md](memory.md)).
      The same-turn reset also
      discards a pending rename note already composed before the face call.
      Tests are in `second_provider/tests/after_forget.rs`
      and `held_forget.rs`, with the prior acting-answer case in
      `short_done.rs`; a lamp replay is still needed. This boundary
      clears model context, not speech already queued: a pre-forget piece,
      including one carried after a TTS `UNSAID`, can still be spoken.
    - **A stop:** the held answers go first, then the writer has up to
      150 ms to write them, then the open session closes
      (`remember::close_at_exit`).
  - **Not covered:**
    - a Stop with no line after it within 30 s: the Stop's count reaches
      the route only on the next Start, so that answer goes to memory whole;
    - a crash while an answer is held: that one exchange is lost from
      memory's journal, though the thread's file keeps it;
    - a Stop followed by a written request rather than a spoken line: a
      written request has no Start, so that answer stays as sent;
    - the Stop's path through the session loop: its record of the cut is
      tested as a function (`stop_cut_of`), and end to end only on a lamp
      (a Stop over a story, then "go on").

    The share of a cut piece assumes its words are spread evenly over its
    sound.
  - **The Live route** is told nothing new: Gemini's server keeps what it
    made, so its history can't be put right this way.
- **Whom a line is for, with `PAI_SIMPLE_CALL=on`** (on in the product).
  - **`pai-call` says it** on `call/verdict` (`settled.rs`;
    [call.md](call.md)). The voice has no rule of its own for it.
  - **When the lamp's words end** (`said_until_us`): every answer's words move
    it on, and so do the lines `voice/say` asks and the voice's fixed lines. A
    stop, by hand, head or word, and a line begun over the lamp's voice end
    them where they were cut, so words sent ahead and never played count for
    nothing.
  - **What the ring and `voice/state` show of a line** (#8875): the voice detector
    opens a turn on any sound over its floor, and the verdict comes only
    once the line's words are in, so room noise was told to every reader
    of `voice/state` as listening, then thinking (12 empty turns in 25
    minutes on lamp-75c9). The coordinator says a person's line there
    only once a sign of a call covers it: the name heard
    beginning (`name/rising`, pai-name's first sign of every hearing)
    from 15 s before it (`CALL_CARRIES_US`) to 2.5 s into it
    (`attention::HEY_AT_THE_START_US`), the lamp's words ended within
    20 s of it (`follows_on::WITHIN_US`), a head tap within 8 s before it
    (`attention::TAPPED_BEFORE_US`), a turn a computer opened, or a
    call so shown within 15 s before it. Words
    alone are unavailable at this stage. Until a sign it is said resting
    (`coordinator::quiet_line`);
    once said, it stays said. The journal says `request N: a line with no
    call yet: not said on voice/state (PAI_SIMPLE_CALL, #8875)` once a
    line, and `… a call came M ms into the line: said on voice/state` if
    the name comes later. It decides no line. The body keeps the
    turn's own phase; Expression acts on `voice/timing`, and its
    `voice/state` reading only warns "legacy voice state differs" while a
    line is held. A call's listening on `voice/state` now begins at the
    rising, not at the detector's start: its delay is the ROW's measure.
    A call whose rising comes after its turn has passed listening (the
    line already ended) says listening first for 300 ms
    (`quiet_line::LATE_LISTEN_US`), on the ring's face and on
    `voice/state` alike, then its phase, so no call is answered unshown
    (the first builder on #9042, 30 Nov).
    Readers that take resting as a moment to cut in (`pai-keeper`'s
    restart, `pai-cloud`'s reports, an add-on's `resting_since`) see a
    real call as resting for that delay only: a line with no rising is no
    call either (pai-name's rising comes before every
    hearing it makes), and inside the window a line is said at once.
    Readers of speaking (pai-name, ears, eyes) see no change: a held
    line that the lamp answers is said at its first words, as the lamp's
    speaking renews the window. The ring is held the same way (the first
    builder on #8875, 30 Nov: room noise lights no ring either): no frame
    is asked for a held line, so a call outside the window lights the
    ring at the rising, not at the detector's start, and inside the window
    at once. The body keeps the turn's own phase.
    The speech to text is still asked for such a line.
- **A busy room ends a minute after its talk** when only talk counts
  (`--spoken-to`) and the lamp has not answered since. The first answer
  after the last talk starts a minute of its own, capped at three minutes
  from the talk. This route enables both timers in `keeping_room`.
  See [When the room stops counting as busy](attention.md#when-the-room-stops-counting-as-busy).
- **Who spoke a line, from the looks its mouth was read**
  (`PAI_SPEAKING_READ_LOOKS=on`, #7442, #7419). A face is a line's speaker
  when it read `yes` in at least half of the line's looks
  (`speaking_faces::half_of`); a look where the eyes tracked it but left its
  mouth `unknown` counted against it, so a face read `yes` 3 times, `no` 3
  and unread twice in 8 looks was journaled `no face was seen speaking it`
  while the faces topic had it speaking (Seventh: 21 of 23 such lines had
  the mark). With the switch the half is of the looks its mouth was read
  (`speaking_faces::half_of_read`); a face out of view still counts
  against it and 3 looks are still needed. Every reader of
  `SpeakingFaces::speakers`, `speakers_with_boot`, `turned_speakers` and
  `turned_speakers_with_boot` (the near-facing admission, the carry by the
  same speaker) takes it; for a turned face the looks that say nothing are
  those where it was turned with its mouth unread.
- With `PAI_NAME_OR_FOLLOW_UP`, two faces in the latest fresh look
  make the room busy immediately.
- **The owner named by default in a reply** (always on,
  #3884, the first builder's call on 28 Oct): with `PAI_PERSON_NAME`, each
  reply is told the person speaking is most likely the one who set the lamp
  up (`person::by_default`), unless there is a sign of someone else now
  (`person::someone_else_now`): another voice in the conversation,
  more than one face in view, one face the eyes don't know as the owner, or
  the eyes knowing someone else. No face in view, or no look, is nobody
  known at the lamp and holds the name back too, unless the eyes knew the
  owner's face lately (8 s, `known_faces::known_lately`: the owner just
  looking away) or the line is carried as theirs (B5186, 10 Nov: with
  nobody in view an off-camera "what's my name?" was told the owner's typed
  name). The private room (`PAI_PRIVATE_ROOM`) changes none of it. The
  journal says why the owner was named and where the name came from
  (typed at setup, or kept with their face), never the name. For the reply only: the line's scope, memory and every keep,
  recall and forget stay as the rule below decides. On lamp-29e7 (8250) the
  owner alone at the lamp right after setup asked "what's my name?" and was
  not answered: the camera read their mouth speaking on 2 of 18 lines, so no
  rule needing a face seen speaking could carry it. A lamp set up by voice
  has no typed name: there the owner is the name `remember_my_face` saved
  with the face that ended "who you are", kept as `owner` in the onboarding
  file (`onboarding::owner_of`; a face saved once the step is done, a
  guest's, never changes it; the face asked for once more after a setup
  that ended with the name only sets it only when saved under the name told
  at setup, #5139), and a reset wipes it with the file), and named
  only while the eyes still know that person (`known_faces::still_known`,
  `{"list":true}`), refreshed every 10 s on a thread of its own
  (`known_faces::keep_owner_fresh`), so no reply waits on the eyes. With
  neither name there is no owner and no reply is named; the journal says so
  once, at the first reply of each stretch with none ("pai-voice second: no
  owner: nobody to name by default (PAI_PERSON_NAME_BY_DEFAULT)", #5139:
  on a tester's lamp-0c4e on 3 Nov it was skipped with no word). Nobody
  is made the owner for being the one face known, which may be a guest's. An
  owner the eyes answer they no longer know (forgotten by voice, removed in
  the app, or any other way) loses the mark at the next refresh, so a later face saved under that
  name is never taken for the owner (the eyes' ids can't tell the two apart:
  a forgotten name gets the same id back); a whole redo or a reset drops it
  too. A rename of the owner's own face is no forget: a `remember_my_face`
  with `replace` while an owner is kept (`known_faces::OwnerRename`) is
  counted in flight before the eyes are asked, and the owner moves to B
  only when the eyes answer that they kept the face under B and that the
  one person they replaced for it was the owner A (`"replaced":["A"]`,
  any case; [eyes.md](eyes.md)): `onboarding::owner_renamed`, a mailbox
  line the walk takes only while the owner is still A (the rest of the
  file is kept), and it is named as B at once. Anything else moves
  nothing: a refusal, `replaced` empty, naming someone else or two
  people, not a list of names, or missing, as from eyes older than this
  build (fail closed). The move is decided on the reply itself, with no
  list asked of the eyes, and the rename stops counting in flight once
  answered, so a refresh drops an owner the eyes no longer know as
  before. `replaced` is read by the voice only: it is never in what the
  model is told, and the journal names nobody, only whether the owner
  moved ("pai-voice: a rename of the setup owner's face moved the
  owner: …") or not, with how many the eyes replaced ("… moved no owner:
  the eyes replaced N people, not the owner alone", or "… did not say
  whom they replaced"). Before this the voice took a
  list after the save that knew B and not A as the owner's rename, so an
  owner removed in the app, then a visitor's own rename to B within 10 s,
  gave B the owner's authority (Reviewer-three's P1 on #5149). A refresh while a rename is in flight, or one that
  overlapped its end, drops nothing and leaves the owner as it was, and a
  refresh's drop names the owner it drops (`onboarding::owner_gone`), so
  one that read A before the walk committed the move is let go. On a
  tester's lamp on 3 Nov a face saved at setup under a misheard name A and
  renamed to B lost the owner at the next refresh, and the lamp said it did
  not know their name yet. Names match as the eyes match them, in any case. The name kept is the one the eyes
  kept (`remembered`). With a typed name too, the owner is kept as well, and
  a face the eyes know under either name is the owner's, matched by memory
  person id (`person::by_default_owner`, `known_faces::memory_person`); the
  reply is told the typed name. An app user who typed "Minh Nguyen" and said
  "Minh" at "What should I call you?" had their face kept under "Minh", so
  every turn the eyes knew them read as "a known face that isn't theirs" and
  the name was held back and taken out of the lamp's lines on each one (the
  onboarding forgets report, 30 Oct). A different known person, two faces,
  an unknown face or another voice still holds it back, with one exception:
  a line carried as the owner's conversation going on
  (`PAI_CONVERSATION_CARRIES`, `ScopeLease::carried_for`: no face seen
  speaking it, no face but theirs in any look through it, their face in
  view through it or within 5 s before it began, `CARRY_UNSEEN_WITHIN`, and
  their own last exchange within 45 s) keeps the name through one face the eyes don't
  name just now, a recognition slip (a missed check, a track found again).
  Two faces, another voice or a known face that isn't theirs still holds
  it back on a carried line, and a line not carried, or carried for
  someone else, is as before. The reply only, as the carry: nothing is kept,
  recalled or forgotten on it. On lamp-29e7 (8474, 29 Oct) the owner, set up by voice,
  asked who they were and was told the lamp remembered no name: no name
  source reached the reply (#4118). While someone else may be speaking, the
name is also taken out of the lamp's own earlier lines the reply is given
(its "You:" lines in the thread and its side of each exchange; the
person's words are theirs), said as "(their name)", and the reply is told
that marks a name held back, never to be said (`person::without_name`,
`person::HELD_BACK_NOTE`). Asked who they are, it says it can't see their
face well enough to be sure who it is right now, never that it doesn't
know their name, asks for no name and no face, and says a name only if
they tell it now: on lamp-74ff (19 Nov) it said "I don't know your name
yet" while only holding a known name back (the sticky plan's owner on
#7933, 20 Nov). Taken are the whole name, its words in order,
NFC and case aside, for a name of more words, and one word of it alone only
as written in the name, capitalised the same, where it can't be a
sentence's own first word, so "I will" and "Will it rain?" stay for an
owner named Will, and a Vietnamese name's syllables stay in everyday
words. On lamp-52e6 (29 Oct, two faces in view) the rule held the name
back 3 times, yet the lamp said it in 2 of the answers, from its own
earlier ones. The memory note and a recall's answer are not taken from: a
room fact naming the owner can still reach the reply. The faces are counted over the
eyes' looks of the last 3 s (`known_faces::most_faces_lately`), not their
newest look alone: in the same run, with two faces in 36 of 37 looks, one
reply read a look with none and named the owner. The count is the most
faces seen in at least two of those looks, so one look that saw a second
face that isn't there never makes one person two (lamp-52e6, 29 Oct 16:52,
With `PAI_FACES_AT_DESK_ONLY=on` (on in the product) a look counts only
the faces of people at the desk (`known_faces::people_at_lamp`, [eyes.md](eyes.md),
"Who counts as someone at the lamp"): on lamp-a0ae (2 Nov) tiny, unsure
faces far behind the owner held the name back on 51 of 79 turns. The
decision line `the owner is not named by default: WHY [faces counted ...;
dropped ...]` gives the deciding look's faces' sizes and confidence, with the
switch on or a face dropped. A face not counted that read speaking in the
last 10 s holds the name back (`a face not at the desk seen speaking`,
`known_faces::spoke_not_at_desk_lately`): a far guest who is the only voice.
the one screen face read as two). The face the eyes know is read from their
answer to `{"known":true}` while it is at most 8 s old (`known_faces::known_lately`): the
eyes renew the name at each check, every 2–3 s, and let it go as soon as the
near face matches nobody, so `known_now`'s read, then 3 s (4 s,
`pai_msgs::known::FRESH`, since #7146), took a name still
there for nobody (16:49, "an unknown face in view" with the file present;
#4118). On lamp-29e7 on 8545 (29 Oct) the owner,
4.5 minutes after setup, asked "can you remember my name?" and was told
"You haven't told me your name yet": their own answer had left the recent
exchanges, and the note then said "not to answer" and named only "who they
are". It now tells the model to say the name when asked who they are, what
their name is, or whether the lamp knows or remembers it, and a reply told
it says so in the journal, without the name ("the owner is named by default
to this reply"). The eyes' list is asked with up to 3 s to answer, off any
reply's path; eyes reached but slow to answer take nothing back (the mark
stands), and eyes that can't be reached at all name nobody, as before. Without a name, or off: nothing. `the owner is not named by default: WHY` in the journal when a
  sign holds.
- **A line is a known person's only when their own face was seen speaking
  it** (`PAI_PERSON_SCOPE_SEEN=on`; with `PAI_SECOND_SPEAKING_FACE`). Off,
  a line admitted as the known person's is narrowed to the room only when
  another face is seen speaking it (`speaking_faces::someone_elses`), so
  with the owner silent in view an off-camera line is theirs: their
  `forget_everything`, their observations (`FinishedExchange::whose`), and
  a late look's keep (reviewer-three's P1 and P2 on #3435, Second's case).
  With the switch, one rule, `speaking_faces::not_theirs`, decides both the
  line's own admission and a late look's keeper: theirs only when their
  face alone was seen speaking it (`seen_saying`), each face id read with
  the eyes' boot, the known face's too (`speakers_with_boot`,
  `known_with_boot`, as the held forget's sight, #3037), so after the eyes
  restart a reused `f1` is not the known person's (Second's P1 on #3437),
  else the room's. One thing more for such a line: when no face was seen
  speaking it and the known face, theirs, was the only face in view through
  it, in at least 3 of the eyes' looks, read speaking in at least one and
  still in under half (`SpeakingFaces::alone_in_view`,
  `speaking_faces::named_alone`), its reply is told their name
  (`ScopeLease::named_for_reply`, the `known_faces::note` line and the typed
  name) and nothing else: its scope, memory, thread and every keep, recall
  and forget stay the room's (reviewer-three's P2 on #4090: a partner off
  camera while the owner nods), and a mouth only ever unread names no one
  (the Reviewer-lead's P1). `request N: no face was seen speaking it
  (PAI_PERSON_SCOPE_SEEN), the known person's face alone in view: kept as
  the room's, its reply told their name`. On lamp-3e83 (stable 8163, 28 Oct
  16:30) the owner alone at the lamp had about half their lines read with no
  face speaking, and the lamp lost their name. Else: `request
  N: no face was seen speaking it (PAI_PERSON_SCOPE_SEEN) [L looks, O with
  one face; the known face in K, read speaking in Y, still in S, unread in U]:
  told and kept as the room's`, the counts saying why (lamp-29e7, 28 Oct:
  18 of 20 lines so, with nothing to say why; `SpeakingFaces::sight_told`).
  A face seen speaking that is the known face itself, kept as the room's,
  says the eyes named someone else when read (29e7's request 35,
  just after the known file, now their answer, changed), or that no known face was read for this boot. A face seen speaking it gets one line too, by passing id
  only, never a name or the words (`speaking_faces::seen_speaking_note`):
  `request N: seen speaking it: the known person's face (id K): told and
  kept as theirs`, `request N: seen speaking it: a face not the known
  person's (id F): told and kept as the room's`, or with more than one,
  `request N: seen speaking it: 2 faces (ids F, K): told and kept as the
  room's`, so with two faces in view the journal says which one a line
  went to (#3699). A face the eyes say `follows` a lost passing id (their
  `PAI_FACE_KNOWN_HOLD=on` and `PAI_FACE_REFOUND=on`, both on in the
  product's eyes since C65, #4885, eyes.md "The followed id") is that face (and a line ending while the eyes mark their
  hold unsure waits up to 1 s for a print:
  then the eyes' answer as it stands, or the room's at the bound, #5738,
  eyes.md "Unsure until a print"), but only on the eyes' word as of the line's
  end: each link said in their looks up to it, kept as a chain (longer
  than the eyes, which drop a link 1.5 s after the old id was lost: the
  voice keeps it for the 30 s of looks it keeps unless a look cuts it), so a face re-found twice in a line (`f15` to `f16` to `f17`,
  the eyes saying only the last hop by its end; lamp-52e6, #4966) is one
  face, and each link ended by a later look, its old id in view again or
  its new id in view without the link said (`Looks::links_at`, the
  Reviewer-lead's P1 on #4917: a link the eyes ended is gone at once). Under
  those links the old id's looks count as the new id's for
  `speakers_with_boot` and `no_other_face_in_view`, and a look with two
  faces in it is never one face. The known face is never mapped through a
  link when read (`known_with_boot`): only the eyes' answer moves it to the
  new id, once a print of it passes their hold's bar. A link is position
  only, and someone else may sit where they were, so before the eyes'
  print decides the line is not theirs. When the eyes' links at the
  line's end still say a new id follows the known face, `line_sight`
  waits for that print (`known_once_decided`, #4966, the Reviewer-lead's
  P2 on #4967): it reads the eyes' last answer again every 100 ms, at most 1 s
  past the line's end (`FOLLOW_DECIDED_WITHIN`: the eyes check a new near
  id at most 0.5 s after their last check, `REFOUND_RETRY`, then a 152 ms
  print, then the answer, 1 s with margin; the eyes push it to the voice at
  the turn of their loop that made it, #10152, so nothing is added for
  hearing it, and an unsure hold set just before the line ends is seen at
  its end). The
  name moved to the new id makes the line theirs; still on the old id at the bound, or gone, the room's. Nothing
  waits when no follow of the known face is pending. So a line across a turn away
  and back is one face's to `not_theirs` and `no_other_face_in_view`, not
  two; with the eyes' switches off no link is said and nothing changes. Every person scope taken from a line reads the lease this
  narrows (`remember::forget_everything` and `forget_face_memory`, the
  thread's exchanges, `tools.rs`' `keeper_within` and `run_scoped_for`), and
  a narrowed lease never widens (`ScopeLease::late_open`). Risk: an owner
  whose speaking read misses gets the room's scope for that line (alone
  in view, at most its reply told their name), so a
  personal keep or forget is not done as theirs: `forget_everything`
  refuses, and a keep is the room's, or withheld with
  `PAI_MEMORY_PERSONAL_NEEDS_FACE`.
  **Within their conversation** (`PAI_CONVERSATION_CARRIES=on`, #4339):
  such a line no face was seen speaking stays the conversation's, not the
  room's, when all of these hold: the newest exchange before it is theirs
  and began within 45 s (`Thread::going_on_with`; a room's exchange whose
  line `named_alone` named for their face, or the one-face count
  (`PAI_SECOND_NAME_ONE_FACE`) with their mouth read speaking in at least
  one look (`SpeakingFaces::read_speaking_in`; never a face read only still
  or unread), with the one-face rule's voice tracker there and no other
  voice known for it, opens their conversation for a **keep only**,
  `ScopeLease::named_for_conversation`, `Thread::lamp_for_named`,
  `Thread::going_on_how`; any later narrow, or another voice heard as the
  line is judged, takes it back: lamp-06c1, 5 Nov, S4, where the owner-only
  name rule kept a non-owner's opening line as the room's and her car line
  just after found no conversation of hers; Thirteen's P1 on #5448; and
  lamp-06c1, 6 Nov, stock 10538, S4 request 291, her face alone in 9 of 9
  looks, read speaking in 1 and still in 7, so never `named_alone`, and her
  car line 292 was not carried),
  the eyes' looks fell in
  it and none tracked a face but theirs (`SpeakingFaces::no_other_face_in_view`;
  no look, a stalled eye or a covered camera, is not), their face was in
  view through it or within 5 s before it began
  (`SpeakingFaces::face_seen_between`, `CARRY_UNSEEN_WITHIN`; an empty view
  from the start, or their face gone longer, is the room's: the pai-memory
  owner's decision on #4479), and the thread's lock
  was free (a busy one is the room's). It is then carried
  (`ScopeLease::carry_conversation`) and read as a line held by a face's
  gap (`ScopeSnapshot::held`): told their thread and the exchanges before
  it, with no memory note, hits, recall, keep, forget or yes
  (`HELD_MEMORY_CALL`), and never journalled. A face seen speaking it,
  another face in view, a 45 s quiet or another person's exchange between
  narrows it to the room as before. A line admitted as the room's, the
  face cache naming nobody, is carried the same way into the known person's
  conversation going on (`Thread::going_on_with` names whose it is), when
  no face was seen speaking it, none but theirs was in view and theirs was
  within the same 5 s: `request N:
  admitted as the room's, no face seen speaking it, in a known person's
  conversation going on, no other face in view: told from that
  conversation, never memory's (PAI_CONVERSATION_CARRIES)`. A line
  admitted as another known person's is never carried into someone else's.
  On lamp-3e83 (29 Oct) one such line dropped to the room's, the chat saw
  16, then 4, then 16 messages, and the lamp asked its question again; on
  lamp-06c1 (29 Oct) 13 of 68 turns with the person in view throughout
  were not theirs, 5 of them with no face line at all. Its exchange is never given to the running
  summary or a talk note. Risk, accepted: someone off camera, with no
  other sign, within those 5 s, is answered inside the conversation going
  on and can hear what was said in it and its running summary; they reach
  none of the person's saved memory. The
  journal: `request N: no face was seen speaking it, in their conversation
  going on, no other face in view: told from that conversation, never
  memory's (PAI_CONVERSATION_CARRIES)`.
  **A skill's yes, from the lamp's question** (`PAI_SKILL_YES_CARRY=on`,
  with `PAI_CONVERSATION_CARRIES`; off by default, #7148): while a skill's
  yes is awaited after its say-back (`skill_write_yes::answer_awaited`,
  #6749 C), the carry's 45 s count from the end of that say-back as played
  (`skill_write_yes::played_until` and `asked_until`, from the played end
  `Did::Said` reports; `Thread::going_on_asked`), not from the start of
  the person's last exchange, when the say-back's exchange is still the
  newest; a say-back still playing counts from now. With no face found
  saying it, the line is read again by #7422's short-line rule
  (`SpeakingFaces::short_line_speakers_with_boot`,
  `second_provider::skill_yes_speakers`): a one-word yes their face was read
  saying in under three looks is theirs, seen, and another face's is that
  face's. Everything else of the carry stays (no other face in view, their
  face within 5 s, another face seen saying it, another person's exchange
  between, a later narrow or another voice). On lamp-9adf (build 13162,
  15 Nov) an agent's make took 34 to 42 s and its say-back about 30 s
  more, so the unseen "Yes." 36 to 40 s after it was past 45 s from the
  person's last exchange and kept as the room's, while #6749 C's thread
  window still held it open. Risk, as the carry's: an unseen yes, from the
  known face alone in view with no other voice, turns on a skill with code.
  Off: counted from the exchange, as before.
  **What `named_alone` means.** It is not "their mouth was seen saying
  it": no face was seen speaking the line (no face read speaking in at
  least half its looks), while their known face was the only face in view
  through it with at least one look of it read speaking and fewer than half
  read still. A nod or a smile fits; so does a partner off camera talking
  while they listen. The one-face count with one look read speaking is
  weaker still (any share read still). So a conversation opened only by such a line
  (`ScopeLease::carry_keep_only`, Heron's P2 on #5448) carries a later
  unseen line's **keep alone**, held for their own seen yes and written in
  their scope on it, with `PAI_CONVERSATION_CARRIED_SAVES`: the line is
  told as the room's, held, never their thread, running summary, recall,
  note or hits, and runs no forget or yes; the journal says `opened only by
  a line named for them: its keep alone carried, held for their yes, told
  as the room's`. A conversation they opened in their own scope (#4339)
  carries as before.
  **A carried line's keep waits for their yes**
  (`PAI_CONVERSATION_CARRIED_SAVES=on`, #4339, approved 30 Oct; the first
  builder's call on #4508): after either carry, `ScopeLease::save_carried`
  marks it, unless it was admitted held only by a face's gap. Then
  `remember` alone is declared (`withheld` gives
  `MEMORY_CALLS_BUT_REMEMBER`), but never written from the carried line:
  `hold_carried_keep` holds the call in `HeldForgets`, in RAM, for the
  carried person, and the model is told `remember::held_keep_told` ("Not
  kept yet … ask them once"). It stands only on a reply that asks
  (`remember::asks_about_keeping`), and runs only on their plain yes on the
  next spoken line within 60 s with their face seen saying it
  (`take_held_forget`, `PAI_EYES_SPEAKING`); anything else drops it.
  The hold keeps the carried line's heard words (`HeldForget::line`); the
  yes's run marks its lease with them (`ScopeLease::release_held_keep`), so
  memory's route takes the yes as a yes to the lamp's offer about that line
  (`remember::heard::released`, also counted as offered by
  `PAI_KEEP_QUIETLY`), though the offer was told as the room's. Before it
  (lamp-06c1, 6 Nov, C55) the route found no offer of theirs, took the
  line for a yes alone (`YES_ALONE`) and nothing was written.
  `same_voice_releases` is the hook for the same-voice follow-up. Without
  the eyes' speaking read nothing is held (`HELD_KEEP_REFUSED`).
  `keep_scoped` keeps the carried line out of the journal
  (`remember::held_by_gap`). Recall, note, hits, forgets, rules, faces and
  a yes stay refused with `HELD_MEMORY_CALL`. The journal: `request N:
  carried: a keep waits for their yes, their face seen saying it; no reads,
  forgets or yes (PAI_CONVERSATION_CARRIED_SAVES)`.
  The switch is installed whether or not the eyes' reader starts; with no
  reader (the bus would not open) no face is seen, so every line is the
  room's and a late look gives no keeper: `no eyes read who spoke it
  (PAI_PERSON_SCOPE_SEEN)` (reviewer-two's P2 on #3437). With
  `PAI_SECOND_PREPARED`, a person-scoped line is not prepared on its early
  words (`prepared_on`): no memory, context or chat for them before its end
  is read; the final words are asked as ever, and a room's line still
  prepares (Second's P2 on #3437). Cost: the owner's own lines lose the
  early start too, even when their face is seen speaking (reviewer-three's
  P3 on #3437).
- **A one-face line hears its person's own reminders**
  (`PAI_ONE_FACE_REMINDERS=on`, on in the product, the memory owner's call
  on 4 Nov; with `PAI_PERSON_SCOPE_ONE_FACE`). On a line whose keep is a
  known person's by the one-face rule (`ScopeLease::kept_by_one_face`: their
  face the one face in view, none seen speaking it, no other voice heard, or
  named late on the same rule), `list_reminders`, `cancel_reminder` and
  `snooze_reminder` ask the Schedule as that person
  (`tools::schedule_whose::caller`), so they hear and change their own
  reminders and the room's, never another person's; memory's reads and
  every set call's asker stay the room's. On lamp-29e7 on 3 Nov the person's
  face was alone in 17 of 17 looks, read speaking in 0, and "What reminders
  do I have?" left out their own. A second face, an unknown face, another
  voice, a line narrowed after, or either switch off: the room's, as before.
  Known risk, accepted by the memory owner on 4 Nov: a voice not seen saying
  it, with the person's face alone in view, hears their reminders and may
  cancel or snooze them ([schedule.md](schedule.md), [switches.md](switches.md)).
- **A one-face line is read as its person's; its forgets need the mouth**
  (`PAI_PERSON_SCOPE_ONE_FACE_READS=on`, on in the product since 10 Nov, #5522; with
  `PAI_PERSON_SCOPE_ONE_FACE` acted on, `Engine::reading_by_one_face`). A
  line the one-face rule takes is not narrowed at admission
  (`ScopeLease::read_by_one_face`): its chat is told their context, recall
  and hits read their scope, and its exchange goes in their thread and their
  record. Another voice heard as the line is judged still narrows it to the
  room's, keeps and all, and drops a chat begun on its early words. Every
  forget, and every yes granted as them, is refused by both runners
  (`one_face_refused`, before any hold) and by the memory route
  (`ScopeLease::forgets_need_mouth`, after the late look), and
  `forget_asker` gives such a line no asker. The one exception (the PM's
  cost ruling on #5627): a `forget` in a chat round that names exactly one
  kept thing of theirs is asked about once (`ask_once_forget`, before
  `one_face_refused`): held as a forget by that id (`HeldForget::one_face`)
  and the model told to ask "Shall I forget what you kept about …?" with
  the subject in their words, never the kept text (the Reviewer-lead's P2
  on #6673). Their
  yes on a later line within 30 s, the same session's same person
  (`keep_asker`), seen saying it or in the private room on a one-face line,
  judged by the model with no yes word list (its `forget` on that line,
  naming nothing else, `agree_held_forget`; the first builder's ruling on
  leg (e) of #7960's ROW) runs that forget by id, exactly as held, in
  their scope only; a line narrowed since forgets nothing and keeps it
  (`remember::AGREED_FORGET_NOT_NOW`) (`OneFaceForgetYes`,
  `ScopeLease::mark_forget_agreed`, which both runners and the memory route
  let through); a no, another line, another face or 30 s keeps it. A no
  with no forget word, or every forget word negated ("No, don't forget
  it.", `known_faces::refuses`), keeps it whatever the model calls, its
  `forget` answered with `remember::said_no_told`, and a line with a
  negated and an un-negated forget word is asked once more
  (`one_face_answer`, #8165). A plain yes (`agent_tasks::plain_yes_with`)
  to a last question that offered the forget alone, with no "or"
  (`remember::offers_only_forgetting`), runs it before round 1 though the model calls no forget, round 1 told
  it ran, and a no that is only a no (`known_faces::only_refuses`) is
  answered "Okay, I'll keep it." (`remember::KEPT_IT_LINE`) with no model
  round, in the owner's language only from its clip rendered ahead
  (`kept_line_clip`), else the model is told it is kept (#8185). A
  privacy switch change drops the held question (`Engine::privacy`).
  Refused on such a line, as before: a correction (`remember` with `replaces`),
  `keep_rule`, `list_rules`, `set_role` and `end_role` (the privacy read
  on #5385, also in `remember::role_for_guarded`), and
  `cancel_reminder` / `snooze_reminder` unless `PAI_ONE_FACE_REMINDERS` is
  on, and the line has no services owner outside the private room
  (`services::owner_of`). The memory owner, 16:49 on
  #5385: "tạm thời chưa cho xóa nếu ko detect đc mở miệng" (no forgetting
  for now unless the mouth is seen opening). Known risk: a guest off camera,
  their face silent and alone in view, is told their memory, and its
  words are filed in their record, which their day recall may take as theirs
  ([memory.md](memory.md), [switches.md](switches.md)).
- **A look's picture is no longer the voice's** (24 Dec 2026): its look,
  `look_topic.rs` and the still it kept (`/run/pai-voice/look.jpg`) went with
  its chat. `pai-mind` asks the eyes ([mind.md](mind.md)). The voice only says
  when the camera may be open, on `voice/camera_permit`
  (`PAI_EYES_PERMIT_SOCKET`, `body_link::EyesLink`). Gone from the eyes since (#10152):
  their own still for a look. A `{"look_full":ID}` (or
  `{"look_full":ID,"side":N}`) on their permit socket (itself gone since
  #10152: the grant is `voice/camera_permit`) asked nothing, and
  `--full-look-file PATH` and `--full-look-movement on|off`, which units
  from before pass, are each taken once and ignored with one journal line
  at start; the eyes write neither `/run/pai-eyes/look.jpg` nor
  `/run/pai-eyes/full-look.jpg`. `pai-eyes --full-look 1280x960` (the
  product's) alone sets the camera's size: `camera/image`'s frame, so the
  look's picture. Gone from the voice with it: `PAI_LOOK_FULL_SIDE`, which
  set every look's still side and only shaped the eyes' still; a unit that
  still sets it changes nothing. Gone from the voice too (#10152):
  `PAI_EYES_SIGHT_FILE` (`--eyes-sight`, the eyes' sight file offered as
  someone begins to speak, which no unit set); a unit that still sets it
  changes nothing. Gone from the eyes since (#10152): the sight file itself
  (`--sight-file`, `--sight-from-look`), whose last readers take
  `camera/image` now, with `tools/played/full-look-row.sh`, which measured
  its cost. Kept: a skill's `look = { side = N }` (#941), which is not made: the
  frame is the camera's own size, and the journal says a side was asked. As the coordinator asks for the still (`ask_for_still`,
  at the same moments as before), a thread of the voice's
  (`look_topic::TopicLook`) subscribes to `camera/image` as `voice_look`
  (`ImageRef::LOOK_SUBSCRIBER`), only while that look waits for its frame:
  the eyes keep their camera as it is while one listens by that name, as
  they did while their own still was asked for (eyes.md, "A full look").
  It waits for the head as the eyes wait for it (`pai_msgs::head_settle`;
  `body/joint_states` read with every frame that comes, 25 a second, and
  every 50 ms without one, before that frame is judged; no body on the bus,
  no wait) and
  keeps the first frame **captured** after the head settled: the camera's
  own (1280 by 960 MJPEG on the product) as it is when it fits a full
  look's 184 KiB less 64 bytes; one larger (a dense scene, a page or a
  bookshelf) is decoded and encoded again at quality 85, 75, 65 or 50,
  shrunk by a quarter at a time until it fits (`look_topic::fit`, as the
  eyes made their still fit), on the thread outside the keeper's lock, so
  never refused for its size alone. It is marked with the ask's id
  (`look_topic::tagged`, as the eyes marked theirs) in
  `/run/pai-voice/look.jpg` (0600; its time set to the frame's capture).
  A frame is passed over, and the next one tried, unless: its message's
  source is `eyes`, it has not expired, `ImageRef::check` passes, its
  `encoding` is `jpeg` and its path is `/run/pai-eyes-image/camera.jpg`
  (the eyes' `camera_image::PATH`, in a folder of its own since #10303); it
  was captured after the ask, after the head settled and after the camera
  was last permitted; it is no more than 1 s old when handled (a stale
  frame is refused); and the file, opened without following a link and
  without waiting, is a regular file, written no later than its message
  was said (else it is the next frame, renamed over it since: `replaced`),
  a whole JPEG (a start and an end of image) whose header says the width
  and height its message says (two frames the eyes read in one turn are
  said a moment apart, since #10314 both: the file may then hold the second
  within the first's millisecond and be taken under the first's message, a
  frame captured later than it says, never earlier;
  `look_topic::WRITTEN_BY_US`). Its capture time is the message's own on
  the monotonic clock (`look_topic::Said::captured_us`: the header's
  `at_us` less how long before it the eyes captured the frame by their own
  wall clock, `at_unix_ms` less `stamp`), as the ask's, the head's settling
  and the permission's are, so a time server stepping the wall clock moves
  none of these checks. A reading of the head is aged as the bus ages a
  stamp (`look_topic::reading_age_ms`): by the monotonic clock when its
  header says it is this boot's, else by the wall clock, which is all
  `body/joint_states` carries today; a step of the wall clock then makes a
  reading look older (the head is waited for, at most 2 s) or newer for as
  long as the step. A frame taken, then a no or a newer ask while it is
  shrunk, is never kept. Every rule after that is the look's as before:
  the coordinator waits for the still with its own id at most 2.6 s
  (`sight::STILL_WAIT`; it reads only the file's first 128 bytes for the
  id, `sight::file_still_id`, the file opened as the whole still is read
  since ae3741018a: never through a link and never waiting on a FIFO, a
  regular file within 184 KiB that opens `FF D8 FF`), a look without it
  goes with the no-look note ("the eye was shut", never "Let me look."
  and then silence), and the worker reads it with a full look's bounds (15 s from its capture,
  184 KiB). The keeper gives a look up 2.5 s after its ask
  (`head_settle::GIVE_UP_US`, as the eyes did), and looks at that time
  before a frame is taken and again under its lock just before the still
  is written, not only at its thread's turn: a frame handled after it, or
  one taken before it and shrunk past it, writes nothing, so no still
  comes for a look given up while the coordinator still waits. The camera's permission is
  the eyes' (`EyesLink::permit`): a no (a mute, a privacy close, a ridden
  gap, the voice's end) drops the look waiting and removes the still at
  once, before the eyes hear it, so no picture is taken while muted.
  **The still's life is bounded by the voice's own code**, each of three
  removals under test (the PM's ruling, c7672489157): 15 s after it was
  kept
  (`look_topic::tests::a_look_with_no_frame_is_given_up_and_a_still_is_removed_after_its_time`);
  when the keeper is dropped, at the voice's end
  (`look_topic::tests::a_still_left_from_before_is_removed_and_none_outlives_the_keeper`);
  and a still left from before (a voice killed: the runtime folder is
  kept across stops) as the voice starts, before its bus is opened, so
  whether or not it can be
  (`look_topic::tests::a_still_left_from_before_is_removed_as_the_voice_starts_with_or_without_a_bus`,
  through `TopicLook::started`, the start `TopicLook::from_environment`
  runs on the lamp's bus and paths).
  The product unit's `ExecStopPost=` also removes it after any stop, a
  kill included, but the bound does not rest on that line: a unit without
  it keeps the same three removals.
  **The product unit sees the eyes' image folder.** Every product unit that
  runs as a part hides `/run/pai-eyes-image` (`InaccessiblePaths=`,
  #10303) but the eyes', which write it, pai-seen's and, since #10242, the
  voice's, which read it (lamp-update's
  `only_the_eyes_see_camera_images_folder`); the voice's unit keeps its
  other hide, `-/dev/ttyACM0`. Under that hide the file is never there,
  every frame is passed over (`no file`) and every look goes with the
  no-look note: `look_topic::tests::the_voices_unit_sees_the_eyes_image_and_is_given_the_eyes`
  holds the shipped unit to not hiding it, however its lines are written;
  it reads only the shipped unit, so a drop-in on a lamp that hides the
  folder again passes every test, and every look then goes with `no file`.
  The privacy cost: with the hide lifted, the whole voice unit, its workers
  included, can read every frame while the camera is open, as root; the
  voice subscribes to `camera/image` only while a look waits, and only the
  keeper's thread reads the file. With the bus not readable the journal
  says so once and a look has no picture. Journal, numbers only: `a
  look's picture from camera/image: W by H, N bytes[, shrunk from B bytes
  in T ms], the head waited for M ms, captured K ms after the ask and J ms
  old when kept[, P passed over first]`, or `no look's picture from
  camera/image for the ask ID: no frame in time (…; P passed over, the
  last WHY)`. **Frame sizes on record**: 25,739 frames at 1280 by 960 kept
  by the eyes' recordings in lamp-vision-evals (`data/`, 2 to 9 Dec, nine
  sessions): median 136 KB, 90th percentile 150 KB, 99th 194 KB, largest
  269 KB; 408 (1.6%) over 188,352 bytes, 296 of them in one session
  (`live-fix-20261204`, 6.1% of its frames) and all 12 of another
  (`attention-live-monitor-20261209`): those are shrunk, not refused. The
  session a frames reader kept at 25 a second, the camera's one rate since
  #10314 (`attention-live-20261209`, 1,613 frames): median 104 KB, 90th
  percentile 120 KB, 99th 253 KB, 45 (2.8%) over.
  **Timing** (CLAUDE.md rule 7): before, the eyes took the next frame they
  read after the head settled, then shrank it to 1024 across and encoded
  it to fit 64 KiB before writing it; now the still is the first frame
  captured after the reading that found the head settled (every frame the
  camera makes is said, 40 ms apart at its one rate of 25 a second since
  #10314, 66–100 ms before it; the head is read with each frame, so it is
  seen settled at most a frame after the body says so, and the still is
  captured at most a frame after that: about 80 ms in all, unless the eyes
  read their frames late; **an estimate worked out from the code, not yet
  measured on a lamp**), with no decode or encode for one that fits, one
  file read and one write of about 136 KB in memory.
  The subscription is made at the ask, so the first frame should come
  within about 200 ms of it (**also an estimate from the code, not yet
  measured on a lamp**: the eyes find a new subscriber at their next
  rescan; the subscription reads the topic's kept frame meanwhile), well
  within the "Let me look." said meanwhile. Both stand as estimates until
  the lamp check below measures them (the ask to the still's capture, from
  the journal line, and the look answer's first sound). A frame too large adds a decode and
  at most four encodes at the size it fits at (quality 50 first, then 85,
  75 and 65 until one fits), plus one at 50 for each quarter it is shrunk
  first (not measured on a lamp). The picture sent is the
  camera's own frame, about twice the bytes of the eyes' former still (a median of
  136 KB against at most 64 KiB; that still is gone since, #10152); what that adds to the chat's upload and
  answer is not measured. Host tests (`look_topic::tests::*`: the first
  frame captured after the head settled
  and none before, and at 25 a second the frame after the reading that
  finds it settled; a frame said a moment after the one before taken under
  its message, never an earlier one; no body, no wait; the capture on the
  monotonic clock, and a step of the wall clock moving no check; each check passing a frame
  over for the next, a cut file and a replaced one included; a frame too
  large shrunk to fit and kept; a no or a newer ask while a frame is taken
  keeping nothing; a no dropping the look and its still; given up at
  2.5 s, a frame handled just past it (the last tick just before it) or
  one shrunk past it writing nothing, and removed after 15 s; a still
  left from before removed as the keeper starts and as the voice starts,
  with a bus or with none, and none outliving the keeper; the product unit also removing it after any
  stop and not hiding the eyes' image folder; and a real bus root, the thread
  listening only while a look waits and keeping the frame said after the
  ask; `body_link::tests::a_look_from_the_topic_never_asks_the_eyes_and_the_keeper_hears_the_camera`;
  and `full_look::tests::a_look_listens_by_its_name_on_a_live_socket_only`
  for the eyes). Its lamp check comes before the merge, on a test build of
  the branch: the owner at lamp-6baf asks 3 to 5 "take a look" questions
  and marks each answer right or wrong with one key (`scripts/10242/` in
  lamp-vision-evals).
- **The look by its own call.** In the product's voice unit, take a look's
  switches are on (#10030, #9680): `PAI_LOOK_ASKED_ABOUT`,
  `PAI_LOOK_ASKED_FORCED`, `PAI_LOOK_BEFORE_WORDS`,
  `PAI_LOOK_OUTLASTS_WORDLESS`, `PAI_LOOK_CARRIES_STILL`,
  `PAI_LOOK_ANSWER_OUTLASTS`, `PAI_LOOK_SAYS_CANT_TELL`,
  `PAI_LOOK_FIGURES_SEEN` and `PAI_LOOK_WAITS_LONGER`, beside
  the look told and kept with its ask (always on); and since lamp-6baf's
  look runs of 11 Dec (switches.md), `PAI_LOOK_ODD_WORDS` and
  `PAI_LOOK_SAYS_AT_ONCE` (#9680). Each is still off unless
  set in the code, as each item below says. With a full look
  (a voice given eyes, `PAI_EYES_PERMIT_SOCKET`), spoken turns are offered
  `take_a_look`
  (`second_provider::LOOK_CALL`, `worker::chat_tools` with `look`; texts
  are not) and told "When you would look, call take_a_look"
  (`worker::LOOK_CALL_NOTE`). The look's description names what they
  see, something shown and how something looks (`worker::LOOK_DESCRIPTION`).
  With `PAI_LOOK_ASKED_ABOUT=on` it also names a question about something
  in front of the lamp that only seeing it answers: what it is, its colour,
  how many, what it says or costs (`worker::LOOK_DESCRIPTION_ASKED_ABOUT`).
  On lamp-6baf on 7 Dec, without it, 2 of 11 colour and count questions
  looked. Offline, the look set's questions looked 90 % of the time without
  it and 98 % with it, and no question that needs no look did either way
  (switches.md). With `PAI_LOOK_ODD_WORDS=on` as well (off by default,
  on in the product; alone it does nothing), the description then reads a question about this
  or these, how many there are or what something says, garbled by the
  ears, as one about what is in front of the lamp unless what was just said
  names what it means, and asks for the look again even after a recent one
  (`worker::LOOK_ODD_WORDS_NOTE`, after one space;
  `worker::look_description_with`). With `PAI_LOOK_SAYS_CANT_TELL=on`, every look turn of the route's own that has
  its picture, a look call's or one the words began (never a skill's search), ends with the
  can't-tell note: name a thing only when it can clearly see enough of it to be sure; with
  glare, ripples, blur, a reflection or only part of it in view, say what it looks like and
  that it isn't sure; and say first and plainly when it can't make out what is shown or held
  (`look_told::CANT_TELL_NOTE`, added by `second_provider::with_cant_tell`). When they told the lamp what it is (`PAI_LOOK_TOLD`'s
  `told`), its variant keeps the told line's "it may be what they mean"
  (`look_told::CANT_TELL_NOTE_TOLD`). A worded line that carries a parked look's still
  (`PAI_LOOK_CARRIES_STILL`) carries the same note, after the look's notes and before the carry
  note (`second_provider::carry_note`). Offline on 28 of lamp-6baf's 8 Dec stills (56 answers a
  variant), the first wording against no note: confidently wrong 8 to 3 of 38, plain wrong 6 to
  10 of 38, correct 23 to 22 of 38 (the vision evals' `look-models-20261208`). That first wording
  still named 5 of 75 confidently wrong on lamp-6baf's 9 Dec 19:31 run, from close-ups and moiré;
  this one, replayed on the 165 stills of the 07:17 and 19:31 runs, 2 answers each, took
  confidently wrong from 11 to 9 of 284 look answers (3.9 % to 3.2 %), correct from 247 to 252 of
  284 (87.0 % to 88.7 %), plain (hedged) wrong from 5 to 9 of 284, and on can't-tell scenes
  confidently wrong from 4 to 2 of 44 (the vision evals' `look-confident-20261209`). Each figure is
  recounted, with its source files, in
  [verification/look-cant-tell-20261211](verification/look-cant-tell-20261211/README.md). When point-light is offered in the same
  round (installed and on, its `point_light` or `use_skill` naming it),
  the look's description ends "Never to put your light on a thing they
  name, as in "point the light at my book": that is point_light's."
  (`worker::POINT_LIGHT_NOTE`, #8175), and point-light's own line says it
  puts the light on a thing the person names, never that it looks. Which
  of the two a line asks is the model's: nothing in code reads the words
  (#7069's forced pick, a word list, was closed for that: "light up my
  life" bent the head at nothing). On lamp-52e6 on 15 Nov "Lamp, point
  the light at my book" took `take_a_look` with point-light offered
  beside it, and point-light's line then said "light or look at".
  It is one of the core within the route's bound of 64:
  a list at the bound before it keeps it, and the bound cuts the next in
  its order instead (`fetch_page` first), said once as every cut is
  (`past the bound of 64, left out: …`). Added after the bound before, a
  list already at it left the look out and said nothing (the first builder
  on #2602, 22 Oct 12:3x, from lamp-75c9's runs that morning).
  The call asks the coordinator for the turn's full look (`LookAsked`, as a
  skill's look step does), the lamp says "Let me look." if the model said
  nothing, and the turn ends with no further round; the picture comes in
  the look turn after it. The look never moves the head, and the model is
  told so three times: the character's note ("It never moves your head, so
  never say you turned or looked to a side."), the function's description,
  and once in its look turn, after the question beside the picture
  (`second_provider::HEAD_STILL_NOTE`: "Your head did not move for this
  look: say only what is in front of you, and never say you turned or
  looked to a side."). On lamp-c0a4 on 7 Nov, "look to your right" called
  `take_a_look` and was answered "now I'm looking across it from the
  other side" with the head still (#5694). A skill's look keeps its own
  note instead. In a turn the lamp wrote itself the look is
  dropped (`LookAsked` with why). The journal says `request N called
  take_a_look: the look is asked of the coordinator`. The look by the
  words "Let me look." stays beside it (`speak_up::asks_to_look`); both
  ask for the same turn's look, which is taken once. The first builder on
  #1712: a phrase rule is easy to trip.
  With `PAI_LOOK_ASKED_FORCED=on` (off unless set; only with the look by
  call), a person's spoken line that plainly asks about something in front
  of the lamp must call `take_a_look` in its first round (`tool_choice`, as
  `PAI_SCHEDULE_ASKED` forces its calls; `look_asked::force`), whatever
  picture the conversation holds already: a new question about "this" is a
  new thing in view. Only a person's line: the route marks each turn it
  answers as spoken or not (`Engine::telling_spoken_turns`), so a note the
  lamp wrote (a look's turn, a "Sorry?", a reminder) is never forced,
  whatever its words. `look_asked::asks_to_look` reads only the line's
  first sentence that is more than call words (hey, hi, hello, okay, ok,
  so, um, uh, oh, well, wait, hmm, ah, alright, lamp, lamb, please), and
  only its whole clause after at most those, or a "Look," set off before
  it or after the call ("Look, what is this?", "Hey Lamp, look, what is
  this?"; never "Listen,", which is about a sound), and
  before at most a call or "please" ("…, Lamp?"): a sentence after talk
  ("I saw a phone online. How much is this?", "I sent you a document. Take
  a look.") or after a person called ("Mom. What is this?") is never read.
  A line with a word that takes the ask back or makes it no look ("never
  mind", "nevermind", "don't", "stop", "song", "noise", "joke", …) forces
  nothing, the whole line counted before any lead is passed over
  (`look_asked::forces`). A lead that could be the lamp's name misheard
  ("Palen. What is this?", "Pray lens. …", "Hey, Lynn, …") is passed over
  only when pai-name heard the lamp's name as the line began, from just
  before its start to a second into it, and then only a lead of one or
  two words (the worker's `name_led_for`, told the force through
  `Engine::knowing_the_name_led` and `look_asked::name_led`), or when the
  line names the lamp as `answer` knows it, by its words
  (`attention::called_by_name_on`) or a name note
  (`look_asked::past_a_stand_in` on `second_provider::past_the_name`; not
  the other forces' `forced_past_the_name`, which passes over any such
  word). On either path a word passed over, past a greeting and the name
  itself, is never a plain word, one that calls a person or one that asks
  for no look (`look_asked::refused_lead`: `NOT_A_LEAD`, `PERSON_LEADS`,
  `attention::SAID_TO_A_PERSON`, `NOT_LOOKING`, `DOUBT`, `OPENS_SET_OFF`,
  `NOT_A_NAME`): "No peeking.", "Listen.", "Hear that?", "Mom,", "Hey,
  man,", "Kids,", "Grandpa,", "Buddy,", "Mister,", "Doctor,", "Without
  looking,", "Eyes closed,", "Guess." So "Mom,", which stands for the
  lamp's name in its call (`attention::STAND_INS`), is never passed over
  here. A stand-in that is a person's word too ("man", "Helen", "Milan",
  "Lynn", "Len", "Lan", …: `look_asked::NAMED_STAND_INS`) is passed over
  only as the whole lead, after at most a greeting, and only when pai-name
  heard the name as the line began: "Hey Lamp" is written "Hey, man." or
  "Hey, Lynn." often, and with no hearing of the name nothing is forced;
  "Old man," or "Yo man," never is. A possessive is read as the name check
  reads it ("Man's," is "Man"). With `PAI_SECOND_PREPARED` (off on the lamp), a chat begun on
  a person's early words is read as a spoken line's by those words
  (`look_asked::spoken_early`, the last four kept), never by the route's
  flag, which a written turn answered meanwhile holds; pai-name's hearing
  is kept for those words too. A line the lamp writes in the very words of
  one of those four would be read as spoken. With `PAI_SIMPLE_CALL` on, as in the
  product, the name note is off, so the second seldom happens and the
  first is what passes over a misheard name; nothing the model is told
  changes. The questions: what is this (thing, things, one, ones, stuff),
  what kind, sort or type of a thing is this, what brand or make is this,
  what's in my hand, what am I holding, what colour is this or are these,
  how many do you see or are here or are there here or in front of you or
  me, how many of these, count these, read this, what does this say,
  what's written on this, what's the number on this, how much is this (or
  are these, one, ones, thing, things), how much does this cost, what do
  you see, take a look (alone or before one of them). "This" and "these"
  only, never "that", "those", "it" or "the" ("What does the bill say?"
  may be of a bill said before); a noun after "this" only of things
  that can be in view (`look_asked::THINGS`: a label, a note, a sign, a
  bottle, coins, marbles, fingers, …), never a message, an email, a text,
  a reminder, a photo, an article or a subscription, also in "how many …
  do you see"; and nothing after it but "for me", "please" and the like,
  so "read this again" or "read this one" ask nothing. No bare count:
  "How many are there?" and "How many planets are there?" ask no look.
  "What time is it?" never matches. A word list over the person's line, as
  the ASKED switches are: #7069's forced pick between the look and
  point-light was closed for one ("light up my life" bent the head at
  nothing), so this one reads only those whole questions, never a word
  alone, and errs toward not forcing (four reviews of #9903 narrowed it).
  Run at this head over every finished line heard in the look set's two
  runs on lamp-6baf (8 Dec), each line named as `answer` names it by its
  words ([verification/look-matcher-20261211](verification/look-matcher-20261211/README.md),
  a row a line, no words): as heard it caught 31 of the 86 look questions
  heard in the quiet room and 30 of the 87 in the busy one; with a lead
  passed over only on the lines whose journal shows pai-name hearing the
  name as the line began, as the force does live, 41 of 86 and 55 of 87
  (a floor: the journal shows that hearing only on some lines); with it
  passed over on every line, 73 of 86 and 66 of 87. Even on every line it
  forced none of the 43 lines heard for the questions that need no look
  and none of the 96 other lines; of the look set's questions as written,
  79 of 87 and none of 13 (read-11's "what does the sign say?" and
  read-13's "what does the display say?" ask of "the", never read). "Hey Lamp" was
  written "Hey, man." on 20 lines heard for look questions and 4 for
  no-look ones, none said to a person: as heard, with no hearing of the
  name, none is forced, and with the journal's hearing 7 of the 20 are.
  Of the 12 written "Hey, Lynn.", "Hey, Len." or "Hey, Lan." (11 for look
  questions), none is forced as heard and 3 with the hearing: holding a
  person's name to the same rule costs 2 and 2 look questions as heard,
  1 and 0 with the hearing. A line that carries a parked
  look's still (`PAI_LOOK_CARRIES_STILL`) is answered from that still and
  never forced: `answer` marks it no line to force, whatever its words
  (`a_line_carrying_a_parked_look_is_never_forced_to_look`; before, only
  the carry note's own "stop" and "never" kept it out). An answer that only promises a look
  ("I'll look.") with no call is left as before: taking a picture for it
  leaked onto lines that asked for none in three reviews running, so it is
  left out of this switch on purpose (in the busy run obj-29, read-15 and
  read-10 said "I'll look." and nothing more). On the quiet run cc-06
  ("Color is this?") and cc-12 ("What colors are these?") were answered
  with no look (`forced=none`, `calls=none`).
- **A push ends the search for the voice too** (#2904; no switch of its
  own: the coordinator's `HandIn` reads `body/hand` whenever
  `PAI_BUS=on`, and does nothing without a search going on, which needs
  `PAI_SECOND_SKILL_LOOK=on`). pai-skills ends a
  search when the body says it is pushed (`body/hand`), and the voice reads
  the same topic (`search_pushed::HandIn`: its latest value every 50 ms,
  each push once by its `since_us`, nothing older than a second). On
  lamp-c0a4 on 22 Oct (#2835) the body's search ended 211 ms after a push,
  but the pushed look's picture still went to the model, which called
  `look_for` again 4 s later, and the base turned again. Now the
  coordinator, on a push while a search goes on, drops the held look's
  picture (`look_dropped`, why "the body was pushed") and records `search_pushed` (`turn_cut`: whether it cut a
  turn). A search's turn in hand (the one that asked the look, saying
  "Let me look on the left", or a look's, whose picture the model is
  answering) is cut as a spoken stop cuts it (`hand_control_cancel` and
  `turn_finished` with `body_pushed`), and what its request still sends
  is fenced, so the model's answer to the pushed look's picture never
  plays and no second round speaks (El's P2 on #2990). The worker reads the push too
  (`search_pushed::read_from`, `Engine::stopping_searches_by_hand`): for
  30 s (`search_pushed::QUIET_US`) it runs no `take_a_look` and no call of
  the search's skill (`look_for`, or `use_skill` naming it) in a turn the
  lamp wrote or one asked before the push; each is answered "Not done: the
  person stopped the search with a hand. Do not look again unless they ask
  you to in words, and say nothing about the push." and the journal says `request N chat round R: look_for
  not run: the body was pushed`. The person's next request is told, once,
  as a stop is told: "(For you to know, not to answer: the
  person stopped the search with a hand, pushing the lamp as it looked.
  The search is over: do not look again unless they ask you to in words,
  and say nothing about the push.)" (`search_pushed::NOTE`), and that
  request's own words may look again. A push counts only while a search
  goes on: within two minutes of its newest look or search turn taken (look-for-things holds each look's pose that long) and before the person's next words; any
  other push changes nothing here.
- **Live route only, so not on this route:**
  sight and camera facts, and
  `PAI_MEMORY_RULES`, which reaches Gemini's worker only (`process.rs`).
- **How long the person at the desk has sat there:** the mind knows it from
  `world/state` ([0.170](contract/0.170.md)) and answers at any time. With
  `PAI_DESK_TIME=on` in `pai-skills`, a core skill's note may hold
  `{sitting}` ([skills.md](skills.md)).
- **`voice/link`** is this route's link, Ready from its
  start. As a standby it stays Ready: an outage shows only as failed turns.
  As the only voice it goes down and back with the network (below, "The
  link, when it is the only voice").
- With `--camera-config` the camera worker still starts for Gemini's picture
  context, which nothing reads here. lamp-4ace's unit sets none.

Host tests: `coordinator::second::tests` (the values, the refusals, the
workers each value starts) and `coordinator::tests::second_route`
(`the_second_route_alone_answers_a_spoken_request_and_no_gemini_worker_starts`:
nothing reaches a Gemini worker, the second route is sent what Gemini would
have been, and the speaker's authorities, the ring's phases and the kinds
and fields of every record are a Gemini run's;
`the_second_route_alone_exiting_ends_the_voice_as_gemini_does`), the startup
poll (`startup_takes_the_second_route_alone_as_the_provider`), the early
refusal (`run_serve_refuses_a_wrong_route_before_anything_starts`: no session
folder made), and the import of `run_start`'s route
(voice-eval's `an_imported_attempt_says_when_the_second_route_answered_alone`),
the engine (`the_only_voice_never_says_it_sounds_different`,
`the_only_voice_says_a_due_reminder_with_the_live_routes_note_and_no_tools`)
and the input taken late
(`the_second_routes_input_takes_a_message_late_only_as_the_only_voice`). Not
shown on a lamp.

## Gemini's voice and text model, called directly

The owner, 19 October (06:4x): ElevenLabs costs too much; use Gemini's own
speech, "just not gemini live", at Live's latency, "the same latency or
almost the same", and with Live's voice. The research of that morning
picked Gemini 3.8 Flash-Lite TTS in Kore (half ElevenLabs Flash's price a
minute of speech, rated above it; its time to first audio is not published,
and developer reports put it at 1 to 3 s) and Gemini 3.6 Flash with thinking
at its floor as the text model (0.80 to 0.83 s to the first token,
published, from the US). Two switches, each off unless set, in the voice
service's environment, on this route:

- **`PAI_SECOND_SPEECH=gemini`:** speech is Gemini's speech model
  (`gemini_speech_model`, absent `gemini-3.8-flash-lite-tts`), in the Live
  route's own voice (`provider.json`'s `voice`: Kore on the lamps, as the
  product's `deploy/product/settings/voice-provider.json` sets it), one
  request a sentence or first clause, its audio passed on as it comes. The
  journal at start: `pai-voice second: the voice is Gemini (<model>, voice
  Kore), the lamp's one voice (PAI_SECOND_SPEECH=gemini)`. The answer's first
  piece goes once six words have come whole (`FIRST_WORDS`,
  `Engine::cutting_first_words`), if no sentence or clause ended sooner,
  and the rest of that sentence follows as one: Gemini takes no streamed
  text, so its first sound otherwise waited for the whole first sentence.
  Other voices keep whole sentences and clauses. Each sentence's
  time to its first audio is journaled, with its length and how many were
  asked beside it, never its words: `pai-voice second: Gemini's speech
  began in <ms> ms (<n> characters, <k> more asked and not begun)`. As a
  spoken line begins, the connection the answer's first sentence takes is
  opened ahead with a `GET` of the model, unless one was used in the last
  20 s (`GeminiTts::warm`, `WARM_AFTER`): `pai-voice second: Gemini's
  speech connection opened ahead in <ms> ms (HTTP <status>)`. The probe
  from lamp-4ace on 19 Oct put a new connection at 50 to 500 ms more to
  the first audio than one kept (first run against the next two). On
  lamp-4ace at 13:03 on 19 Oct, through the relay, the chat's first event
  to the first audio was 1.89 s against about 0.65 s with ElevenLabs: these
  lines are to tell where it goes.
It is refused at start with a value it does not take (unset or empty is
off): `pai-voice: PAI_SECOND_SPEECH is gemini, elevenlabs, openai or nothing,
not "…": the voice does not start`.

**An act's sound** (contract 0.221). A mark on the answer's words may say how the voice says that phrase
(`WordMark::voice`, `whispers`). It stands in square brackets before the phrase in what the speech service is asked
for, and nowhere else: what was said, the lamp's own-echo check and the thread have the words alone
(`second_provider/sounds.rs`). It ends with its sentence, as each is asked for by itself. In an exact line (`voice/say`)
the marked sentence is asked for apart, and the line begins as soon as its first part is made. Only ElevenLabs' `eleven_v…` models are given it (`net/tts.rs`, `told`); any
other voice is asked for the words alone. A piece the voice could not start, said again with the next one, goes without it.

**One voice per lamp** (the owner, 19 Oct: "some lamps ship with Gemini,
some with ElevenLabs; it's a config, but it should be one voice per lamp").
`PAI_SECOND_SPEECH` names the lamp's one voice: `gemini`, `elevenlabs` or
`openai`; unset, `second.json`'s `tts_provider`. Every sentence, the wait's
sounds, the down line, reminders and the skills' say (a written turn) are
that voice's alone (`services::in_one_voice`). A provider chosen over the
configured one takes its own default voice, since `tts_voice` names one of
the configured provider's, and the chosen voice's model is
`PAI_SECOND_SPEECH_MODEL`'s. No sentence goes to another voice: one the
voice fails to start (a refusal, a broken connection, an answer
with no sound, or no first sound within 4 s, `START_WITHIN`; not the
service's named usage limit, which only refuses again) is asked of it
once more, `pai-voice second: <voice> failed to start a sentence (…);
asked once more`. For a piece of a turn's answer in the configured voice,
the line adds `, on a connection of its own`: that second asking goes over
HTTP on a connection opened for it, never the speech socket or a pooled connection
that may have held the first (`net::fresh_client`, `Tts::speak_fresh`), in
the turn's model, so the answer keeps one voice. Failing again, the piece
fails with `services::UNSAID` (`<voice> failed again (…); the sentence
could not be started`), and the answer's player says it with the next
piece, as one, in order (`a piece of the answer could not be started;
it is said with the next piece`, then `the piece not said goes with the next
one, as one piece (N words)`), so no sentence is silently dropped (#4338:
on lamp-3e83 on 29 Oct ElevenLabs' first sound timed out at 14:15:13 and
14:15:48, and one sentence of each of those answers was never said). A joined
piece that can't be started either is carried again into the piece after
it. The joined piece is asked for only when the player reaches it, after the
two tries' up to 8 s, and the next piece's speech asked ahead is let go.
It is asked as any piece is, twice, so its first sound can come up to 8 s
after that, or it is carried on in turn. Speech
outside an answer's pieces, such as the wait's sounds and the down line, has
no next piece: a sentence not started twice is not said, as before. Only the answer's last piece has nothing to go with: it is not said,
`the answer's last piece could not be started and was not said`, and
the turn ends as ever. Its words were already given as the lamp's (the
turn's `Transcript`, `said_piece`), so the lamp's own record holds words
the person never heard, as it did when a sentence was dropped before this. The announcement is never carried. Before #1844's C the
second failure failed the whole turn, against what this said, and a host
that took the connection and never answered cost the connection's 10 s and
its response's, twice: now at most 8 s a sentence. A sentence begun and
then lost fails as any does. Turnless speech (the wait's sounds, the down
line) takes `UNSAID` as nothing said, as it took an empty answer. The journal at start names the voice: `the voice is ElevenLabs,
model eleven_v4_turbo, the lamp's one voice`.

**The key.** The voice unit's credential `gemini.key`
(`LoadCredential=gemini.key:/etc/pai/voice/gemini.key`), read as
DeepSeek's is (below, `second_config::GEMINI_CREDENTIAL`).
One there but not private, or a link, is refused, never passed over.
Without it, `provider.json`'s own key, but only when `provider.json` goes
to Google directly (its endpoint is Google's own and its `authentication`
the API key: `ProviderConfig::google_credential_file`). A relay's key is
never sent to Google. On the lamps `provider.json` goes through the company
relay, so a switch with no `gemini.key` keeps the second worker from
starting, and so the voice, naming the credential it needs. Until 19
Oct the key was `gemini_credential_file` in the second route's
configuration; a configuration that still names it is refused by name, so
it is moved, not left behind. No key is written in a log, a test or this
page.

**A search begun from the words.** With a search on, a spoken request that
plainly asks for something new (news, a score or result, a price or rate,
opening hours, the weather: a question, or "tell me", "check", "look up")
starts its search from the words heard, the lamp's name left off and the
month and year after them, as its chat begins (`worker::early_query`,
`Engine::hearing_words`). (#7914: "Who wrote The Signal and the Noise?" heard as "…the North" was
refused without a search; a question of who made something has no early
search of its own, the model's `web_search` carries it.) The spoken note also tells the model to search a
question of fact it cannot answer surely, to say it would rather not guess
only after a search found nothing, and to search again with the corrected
words when the person fixes one (`worker::SPOKEN_NOTE`). The request's first `web_search` takes that
search's answer when the model's query asks nothing the heard words did
not: it may drop words or change their order, and small words ("the",
"in", "for", …) don't count (`worker::early_adds`). A query with words the
heard ones lacked is searched as asked, and so is a later search
(`worker::Early`). On lamp-4ace on 20 Oct a "what's the weather this
weekend" named no place, so its early search found American towns'
forecasts, and these answered the model's own query for the lamp's city
(#2185). The journal says `request N: a search begins from the words
heard (<n> characters)`, then either `request N web_search answered by the
search begun <ms> ms before the call` or `request N web_search asks <n>
words the search begun from its words did not: searched as asked`. So the search runs while
the model's first round does, which took 0.74 to 0.92 s to its first
event on lamp-4ace on 19 Oct; the search test's first audio was 2.6 to
4.4 s.

**A dated search.** The search function's description (`net::search::DESCRIPTION`)
asks for the month and year the model was told in a query for news,
results and prices: on lamp-4ace on 19 Oct "Who won the last Formula One
race?" found last season's. It also says never to search a guessed place:
a place it isn't sure it heard right, or "near me" with no place known, is asked
about first, and a search near a place the person didn't name says which
place it used (#4337).

**Through the company relay.** The relay serves Gemini's speech at
`https://campaign-api.autonomous.ai/api/v1/ai/v1/google-search/v1beta`
(V1's path, `hal/drivers/voice/tts/gemini.py`), with the relay's key in
`x-goog-api-key` as this route sends it: then `gemini.key` is the relay's
key (on lamp-4ace `LoadCredential=gemini.key:/etc/pai/voice/second-llm.key`),
never a Google key. From lamp-4ace on 19 October at 12:1x (the first
builder, an 82-character sentence, 3 runs each, all HTTP 200 with
`audio/l16; rate=24000`): `gemini-3.8-flash-lite-tts` first audio 840,
571 and 793 ms, `gemini-3.8-flash-tts` 1443, 948 and 1212 ms.
`PAI_SECOND_GEMINI_BASE_URL` and `PAI_SECOND_SPEECH_MODEL` in the voice
service's environment go over `gemini_base_url` and
`gemini_speech_model`, so a battery's unit sets them without touching
`second.json` (unset or empty, the file's stay; refused at the worker's
start as the file's are, naming the variable). They reach the second
route's worker alone (`process.rs`), whose journal then says `pai-voice
second: Gemini at <url>, voice <model>`.

**The bar**, measured on lamp-4ace on 19 October with Gemini Live, from the
end-of-speech decision to the first sound: chat lines median 1.70 to
1.81 s, tool turns 2.02 to 2.21 s, looks 1.1 to 1.3 s, all lines median
2.0 s and p90 2.6 to 2.9 s. Not yet measured on this route with these
switches; the probe below is the first step.

**Ready, without keys:** a fast host of DeepSeek's weights (Baseten) is an
OpenAI-compatible chat, set by `llm_base_url`, `llm_model`,
`llm_credential_file` and `llm_extra`, and a look's picture goes to it as an
image part, as it goes to the relay. Exa is `PAI_SECOND_SEARCH=exa`
(`search_url`, "What each client speaks"). Neither was run against its
service.

## DeepSeek

The owner, 19 October (08:5x and 09:0x): test DeepSeek's models and its web
search. The chat they chose, `PAI_SECOND_CHAT=deepseek`, is gone with the voice's
own chat; `pai-mind` asks the same model ([mind.md](mind.md)). What is left here:

- **`PAI_SECOND_SEARCH`:** `deepseek` (DeepSeek's Search & Fetch as
  `web_search` and `fetch_page`, with any chat) or `exa` (`search_url`). The
  journal at start: `pai-voice second: the model may search the web
  (web_search, fetch_page; PAI_SECOND_SEARCH)`.

Any other value is refused at start, and the voice does not start.

**The keys** are the voice unit's systemd credentials, never in a
configuration file, a log, a test or this page. The unit loads each with
`LoadCredential=` (the files stay root's alone; systemd gives the service
its own copy), the coordinator passes the unit's `CREDENTIALS_DIRECTORY` to
the second worker alone (`process.rs`, an absolute path only), and the
worker reads `deepseek.key` or `gemini.key` there as it
reads its other keys (`second_config::unit_credential`). A switch whose credential is
missing keeps the worker, and so the voice, from starting, naming the
credential: `pai-voice: the voice unit's credential deepseek.key: …`. A
drop-in for lamp-4ace's unit:

```ini
[Service]
LoadCredential=deepseek.key:/etc/pai/voice/deepseek.key
LoadCredential=gemini.key:/etc/pai/voice/gemini.key
Environment=PAI_SECOND_SEARCH=deepseek
Environment=PAI_SECOND_SPEECH=gemini
```

DeepSeek's and Gemini's keys are put on the lamp by the owner. `LoadCredential=` of a file that isn't
there keeps the unit from starting, so the Gemini line goes in only once
its key is placed.

### Timing the candidates (`probe-cascade`)

`pai-voice probe-cascade PROVIDER_CONFIG SECOND_CONFIG [RUNS] [--look JPEG]`
(`second_provider/probe.rs`; with `--wire`, the next section) times the
route's candidates from where it
runs, with the character of `provider.json` and one fixed question, and
with `--look` once more with that JPEG (at most 184 KiB) as the question's
picture, to each model that takes one:

- **chat:** the configured chat; Gemini's (with a Google key); through
  OpenRouter `deepseek/deepseek-v4.1-flash-1017` (reasoning `none`) and
  `google/gemini-3.6-flash` (`minimal`), and `openrouter_model` if it is
  another; on DeepSeek's own API each model its `GET /models` lists (at most
  eight; `deepseek-flash` and `deepseek-v4-pro` if the list fails), thinking
  off and on;
- **search:** OpenRouter's web plugin on its first candidate (to the first
  event and the first chunk with the search's results) and DeepSeek's
  search (to its answer, with the number of results);
- **speech:** the configured voice and Gemini's, one fixed sentence each.

No tools are declared. Five runs unless said, at most 50. One line a
candidate a run, milliseconds and counts only (never the words asked,
heard or said, a key or a URL):

- chat: `first_ms` (the first text or call), `clause_ms` (the first clause
  or sentence the route would say, `Sentences`), `done_ms`, and with a
  search `searched_ms`;
- search: `first_result_ms`, `results`;
- speech: `first_audio_ms`, `done_ms`, `audio_ms` (the audio's length);

then each candidate's median and 90th percentile. A candidate without its
key is left out, saying why.

**The relay a run used (#2882, the first builder on #3126).** The probe
reaches the addresses the voice would. It always asks the relay for its
near addresses once as it starts, where and with the key the voice asks,
and says which services are near (never where). Each candidate that goes through the
relay then takes the address the voice's own rule gives it
(`worker::relay_routable`):

- `chat=deepseek-relay(…)`: the routes' `chat` when the route's DeepSeek
  goes through the relay with the relay's key;
- the configured voice: the routes' `speech` when it speaks with the
  relay's key;
- `chat=gemini(…)` and `speech=gemini(…)`: the routes' `gemini` when that
  Gemini already goes through the relay with the relay's key;
- `chat=configured`: never routed.

An address the unit's environment gives (`PAI_SECOND_DEEPSEEK_BASE_URL`,
`PAI_SECOND_SPEECH_BASE_URL`, `PAI_SECOND_GEMINI_BASE_URL`) is pinned and
never routed, as in the voice. Each such candidate's run line, failed or
not, ends `relay=near`, `relay=normal` or `relay=pinned` and the host it
reached (`host=…`, never a path or a key). A near address that fails is
counted as failed, not retried at the normal one: the probe times the near
address alone. Each time runs from its request's start; it is
not the lamp's end-of-speech-to-sound time, which also has speech to text's
last words and the playout hold. Any other OpenAI-compatible endpoint is
timed by giving it a configuration of its own as `SECOND_CONFIG`. It reads
the credential files the configurations name and the unit's credentials,
so on a lamp it runs under systemd with them (the JPEG is one of your own:
the eyes' sight file this once named is gone, #10152):

```sh
systemd-run --pty --wait \
  -p LoadCredential=openrouter.key:/etc/pai/policy/jev.key \
  -p LoadCredential=deepseek.key:/etc/pai/voice/deepseek.key \
  -p LoadCredential=gemini.key:/etc/pai/voice/gemini.key \
  /opt/pai/voice/current/pai-voice probe-cascade \
  /etc/pai/voice/provider.json /etc/pai/voice/second.json 20 --look /root/probe-look.jpg
```

### Where the relay's time goes (`probe-cascade --wire`)

`pai-voice probe-cascade PROVIDER_CONFIG SECOND_CONFIG [RUNS] --wire`
(`second_provider/probe/wire.rs`) times a chat request step by step, from
the lamp's side, for DeepSeek through the relay and on its own API (#1934;
the first builder on #1722, 00:56). Its relay target, for the
chat, `--speech` and `--socket`, takes the relay's near address as the
candidates above do, and says which in one line
as it starts (`wire target=relay: relay=near host=…`). On lamp-4ace the relay's answers began
about 0.6 s later than DeepSeek's own. Each request is the route's own as
`Chat` builds it (`hosted.deepseek_model`, thinking off), made by hand on a
connection of its own:

- **dns, tcp, tls:** the name looked up, the TCP connect and the TLS
  handshake, each on its own;
- **send:** the request handed to the kernel, its body whole. On a large
  request part of the upload may still be going, and is counted in the
  first byte;
- **first byte:** from then to the response's first;
- **events:** from the same point to the stream's first and second `data:`
  events, the gap between them (`gap_ms`), and to its first words or call
  (`words_ms`);
- **done:** to the stream's end.

Each run asks each target two requests:
- **lamp:** a spoken turn's size: the character, a turn's changing part,
  and every function a turn declares, the actions part's read from
  `PAI_ACTIONS_DIR` as `probe-tools` reads them. The route's own was
  31 KB with 31 functions on lamp-4ace; the probe prints its own `bytes`.
- **small:** one short line and no functions.

Two things it is not (the first builder's agent on #2024):
- **The lamp's request is smaller than a real turn's.** It has no memory
  note, facts, time line or the route's notes. Read its `bytes=` beside the
  route's own `chat request` journal line for the same lamp, so a size
  effect isn't read short.
- **Every request is on a new connection.** It pays `tcp_ms` and `tls_ms`
  each time, where the route reuses a kept one. So `done_ms` is the
  request's, not a turn's. The difference line keeps `first_byte` apart
  from the connect.

How to read it:
- **A first byte late by the same on both sizes:** the network or the
  relay's own wait.
- **Late on the lamp's only:** the request's size.
- **A late first byte with the first two events close together:** the
  relay holding the stream back.
- **A first byte on time and a late first event:** the relay answering
  its headers at once and holding the stream back.

The relay is `deepseek_base_url` (or `PAI_SECOND_DEEPSEEK_BASE_URL`) with
the route's credential. DeepSeek's own API takes the unit's `deepseek.key`.
A target without its URL or key is left out, saying so.

**On one kept connection** (`--wire --kept`, the first builder on #1934,
20 Oct 04:16): each target and size is asked three requests on one
connection (`Arm`):
- **first:** it makes the connection, so it pays all the steps above.
- **straight:** right after, with no connect, TLS or slow start.
- **idle:** after 5 s with nothing sent (`IDLE`). This is what a real turn
  pays on the route's kept connection. Unless
  `net.ipv4.tcp_slow_start_after_idle` is 0, the kernel restarts slow start
  after idle, so a request over about 13 KB waits a round trip again.

Each request has its own changing part, as turns do. An answer is read to
its body's end, so the connection can carry the next request. Only a 200 is
timed. A refused answer, and every arm after an answer that doesn't keep the
connection, is counted `closed`, since a real turn would then pay a new
connection (the reviewer on #2044).

The lines are `wire kept target=… size=… run=… arm=…`, then each arm's
medians. `wire kept idle-less-straight target=… size=…` is what restarting
slow start costs a turn, and `wire kept relay-less-direct size=… arm=…` is
the relay's share on a kept connection.

**The output:** one line per request:
`wire target=relay size=lamp run=1 bytes=… status=200 dns_ms=… tcp_ms=…
tls_ms=… send_ms=… first_byte_ms=… first_event_ms=… second_event_ms=…
gap_ms=… words_ms=… done_ms=… events=…`. Then each target's and size's
medians (and the 90th percentile of the first byte, the first event and
the words), and,
with both targets, the relay's medians less DeepSeek's own, step by step
(`wire relay-less-direct size=lamp tcp_ms=+… tls_ms=+… …`).
Each run begins on the next size (`kind_order`), so no size is always
asked first, or after the same one, and the prompt cache favours none.

Only a 200 is timed, on a connection of its own as on a kept one: a
refused answer's line says its status, and it is counted `closed`, so its
quick answer never lowers the medians.

A failed step is told by its name and kind only (`tcp: TimedOut`). Like
the rest of the probe it prints counts and milliseconds only, never the
words asked or answered, a key, a host or a URL. Five runs unless said, at
most 50. `systemd-run` doesn't carry the voice unit's environment, so the
relay's URL is given as lamp-4ace's unit has it. Without it, and with no
`deepseek_base_url` in `second.json`, the relay is left out and only
DeepSeek's own API is timed (the reviewer on #2024):

```sh
systemd-run --pty --wait \
  -p LoadCredential=deepseek.key:/etc/pai/voice/deepseek.key \
  -E PAI_SECOND_DEEPSEEK_BASE_URL=https://campaign-api.autonomous.ai/api/v1/ai/v1/deepseek \
  -E PAI_ACTIONS_DIR=/run/pai-actions \
  /opt/pai/voice/current/pai-voice probe-cascade \
  /etc/pai/voice/provider.json /etc/pai/voice/second.json 10 --wire
```

`--wire --kept` takes the same command with `--kept` after `--wire`, at most
20 runs (`MOST_KEPT_RUNS`). Its 10 runs ask 120 requests and wait 5 s 40
times, about 4 minutes.

**The request's size** (`--wire --sizes`, #2135; the first builder on
#1722, 20 Oct 16:30). The chat's first event is about 1.6 s median of a
turn's 2.1 s on lamp-4ace. This measures whether a smaller first request
brings it sooner, before anyone trims one. It takes the same command with
`--sizes` after `--wire`. Each run asks each target three requests in place
of `lamp` and `small` (`Size::SIZES`):
- **lamp:** today's spoken first round, as above.
- **few:** the subset selected by `worker::few_tools`, including
  `more_functions`.
- **half:** every function, with the character cut to its first half
  (`half`: at the last line break before its middle, else the last space,
  else the middle).

After each size's medians come `wire target=… few-less-lamp …` and
`wire target=… half-less-lamp …`: each step's median less the lamp's
(negative is sooner). Its 10 runs ask 30 requests on each target. As for
`lamp`, its bytes are under a real turn's, so read them beside the route's
own `chat request` journal line.

**The route's speech** (`--wire --speech`, #1934, 20 Oct 08:36). The second
route's speech goes through the relay too: `tts_base_url` is
`llm_base_url` unless set, and ElevenLabs is then reached on the relay's
`…/elevenlabs` path (`tts.rs`, `service_base`). With `--speech`, each run
asks each target for a piece of speech instead of the chat:
- **The piece** is the route's own request as `Tts` makes it, with the
  route's voice and model. It is one of four sentences of 35 to 38
  characters (`PIECES`), an answer's first sentence long, one a run in
  turn, the same on both targets.
- **relay:** `tts_base_url` with the route's speech credential, as the
  route asks. When that is ElevenLabs' own API, it is the direct target and
  the relay is left out.
- **direct:** ElevenLabs' own API (`https://api.elevenlabs.io/v1`) with an
  `elevenlabs.key` unit credential. The route has no ElevenLabs key of its
  own, so without one the direct target is left out, saying so.
- **Timed** as a chat is, to the first byte (the head), then to the
  **first audio** (`first_audio_ms`, the body's first byte) and **done**
  (`done_ms`, the whole piece downloaded), with its `audio_bytes`. An
  answer's first sound waits for its first piece's first audio, so the
  relay's share of that is what each turn pays before the lamp speaks.
- **With `--kept`** as well (`--wire --kept --speech`), on one kept
  connection, as the chat's arms are.

The lines are `wire speech target=… run=…` (`wire kept speech target=…
run=… arm=…` with `--kept`), then each target's medians with the 90th
percentile of the first byte, the first audio and done, and
`wire speech relay-less-direct`, step by step to done. Its 10 runs ask 20
pieces, about 740 characters billed, or 60 pieces and about 2,200
characters with `--kept`. The first line names the model asked:
`systemd-run` doesn't carry the voice unit's environment, so give the
unit's `PAI_SECOND_SPEECH_MODEL` with `-E` when it sets one.

```sh
systemd-run --pty --wait \
  -p LoadCredential=elevenlabs.key:/path/to/elevenlabs.key \
  /opt/pai/voice/current/pai-voice probe-cascade \
  /etc/pai/voice/provider.json /etc/pai/voice/second.json 10 --wire --speech
```

**A speech socket opened ahead** (`--wire --socket`, #2135's row; the
first builder on #1722, 20 Oct 10:37). ElevenLabs' `stream-input` takes
text as it comes on a websocket and sends audio back as it's made, so the
route could open one while the chat is still thinking, and its first piece
would go to a socket already open. Through the relay it's under `/ws/`,
`…/ws/elevenlabs/text-to-speech/<voice>/stream-input`, with the relay key as
a bearer (the backend, 10:05 on #1934). On ElevenLabs' own API it takes
`xi-api-key` (`tts::socket_request`). Each run, each target:
- **a piece on a kept HTTP connection,** as the route sends its pieces: one
  piece makes the connection, the next is timed;
- **another piece of the same length on a socket opened 1 s ahead**
  (`SOCKET_AHEAD`, about the chat's time to its first piece on lamp-4ace),
  the two arms first in turn, so neither gains from the other's piece just
  made (the reviewer on #2161):
  - the connect, TLS and upgrade are timed;
  - then the voice's settings, the piece (`flush`) and the end are sent;
  - from the piece's last byte, its first audio and its end are timed.

The lines are `wire socket http target=… run=…` and `wire socket target=…
run=…` (`upgrade_ms`, `first_audio_ms`, `done_ms`, `audio_bytes`), each
one's medians, and `wire socket-less-http target=…`, what the socket saves a
piece once it's open (negative is faster). With both targets there's also
`wire socket relay-less-direct`. A socket refused at the upgrade says its
status, and one closed before any audio says its close code. An answer that
isn't audio ends that run as failed (`answer: refused`), never shown. Each run asks three pieces a
target, at most 20 runs. From this Mac with a made-up key, the relay took
the upgrade and closed with 4001, and ElevenLabs' own API refused it.
The first line names the model asked, the one both arms ask for:
`PAI_SECOND_SPEECH_SOCKET_MODEL` when set and not blank, as the route's
socket reads it, so the probe times the model the voice would; else
`eleven_flash_v2_5`, the socket's default, never `tts_model`.
`systemd-run` doesn't carry the voice unit's environment, so give the
unit's `PAI_SECOND_SPEECH_SOCKET_MODEL` with `-E` when it sets one.

Give `-p LoadCredential=elevenlabs.key:…` only with an ElevenLabs key of
its own; without it the relay alone is timed:

```sh
systemd-run --pty --wait \
  -p LoadCredential=elevenlabs.key:/path/to/elevenlabs.key \
  /opt/pai/voice/current/pai-voice probe-cascade \
  /etc/pai/voice/provider.json /etc/pai/voice/second.json 10 --wire --socket
```

**The route's speech socket** (`PAI_SECOND_SPEECH_SOCKET=on`, off unless
set; #2135's row, the first builder on #1722, 20 Oct 10:37), the change
`--wire --socket` measures:
- **As each answer begins,** while its chat thinks, the configured voice
  opens ElevenLabs' `stream-input` socket for that request and sends the
  voice's settings (`Tts::open_ahead`, `Services::open_speech_ahead`).
  - It's the configured voice only, and ElevenLabs only; Gemini's voice and
    OpenAI's have none.
  - A socket opened before, for an older request, is closed.
  - The journal says `request N: the speech socket is open, M ms after it
    was asked`, or that it didn't open and why, in kinds only.
- **The first of the request's pieces that finds it open** speaks on it:
  - the piece, made at once (`flush`), and the end;
  - its audio comes as the HTTP piece's does, in packets as loud;
  - the socket is used once.
  - A piece that finds it still opening (the announcement, usually) goes
    over HTTP and leaves it for a later piece.
  - The piece's journal line says `on the speech socket opened M ms
    before`.
- **A socket that fails, closes or stays silent before any audio** sends
  that piece over HTTP instead, saying so. That includes ElevenLabs closing
  an idle socket after 20 s, when the chat runs long on tools.
  - A silent socket costs the piece at most 1.5 s
    (`SOCKET_FIRST_AUDIO_WITHIN`, about twice a kept connection's first
    audio), never the stream's 30 s (the reviewer on #2209).
  - So a piece is never lost to the socket.
  - A socket that failed after taking the piece may have had its text
    counted by ElevenLabs already, so that piece's characters may be
    billed twice. It's rare.
- **A socket piece doesn't mark the kept HTTP connection as used,** so
  the voice's warm still opens that connection for the pieces
  after it.
- **The worker** reads `PAI_SECOND_SPEECH_SOCKET` (`=on` only), which the
  voice passes to the second worker as it passes its other switches.
- **Measured on lamp-4ace (21 Oct 01:50, voice `af7a83a5bb0b`, through
  the relay, 10 runs): the socket never spoke.**
  - Each socket closed `1011` before any audio, 10 of 10.
  - The same piece on the kept HTTP connection had its first audio at p50
    270 ms, p90 393 ms.
  - So the switch stays off. It's tried again only once the relay's `/ws/`
    carries ElevenLabs' `stream-input`.
- **Why it never spoke (lamp-4ace, 21 Oct 17:00–17:19, 53 sockets; the
  backend on #2135):** the socket asked for the route's model,
  `eleven_v4_turbo`, which `stream-input` doesn't serve. ElevenLabs refused
  all 53, and the relay passed each refusal on as close 4400 ("4000 plus
  the status") with ElevenLabs' message, after it had accepted the socket.
  So the lamp counted it open, and the close arrived before any audio.
- **Since then** (`PAI_SECOND_SPEECH_SOCKET_MODEL`, the backend's ask):
  - **The socket has its own model,** default `eleven_flash_v2_5`, which
    `stream-input` serves (audio 214–309 ms after the piece in the
    backend's test). `PAI_SECOND_SPEECH_MODEL` stays the HTTP pieces'.
  - **One answer keeps one voice:** once a request's socket opened, every
    piece of its answer is said in the socket's model, those over HTTP
    too (`Tts::model_for`).
  - **`inactivity_timeout=60`** on the socket's URL, since it opens before
    the answer exists and ElevenLabs closes an idle socket after 20 s. It
    opens within the 10 s connect bound, while the chat thinks.
  - **A close is read:** its code and reason go in the journal (`the speech
    socket was closed: 4400 "…"`). So does ElevenLabs' JSON error before
    it (`the speech socket's service said: input_timeout_exceeded: …`).
  - **A 4400, 4404 or 4422 close refuses the model:** that piece goes over
    HTTP, and no socket is opened ahead for that model again until the
    voice starts again, said once. A refused model is refused on every try.
  - **A 429 pauses the sockets** (the reviewer-lead's P3 on #2658): a 429
    answering the socket's upgrade, or a 4429 close, sends the piece over
    HTTP and opens no socket for 60 s (`SOCKET_BUSY_PAUSE`), said once, as
    `too_many_concurrent_requests` does below, so the next answers don't
    each try the open again. The model isn't refused.
- **v4 Turbo takes the dialogue endpoint** (#2602, #2135, 21 Oct; the
  backend's test through the relay). With the socket's model set to
  `eleven_v4_turbo`, the socket is ElevenLabs'
  `text-to-dialogue/stream-input` (`socket_shape`); every other model keeps
  `stream-input` exactly as above.
  - **Its shape:** `…/ws/elevenlabs/text-to-dialogue/stream-input?model_id=eleven_v4_turbo&output_format=pcm_24000`,
    no voice in the path and no `inactivity_timeout`: ElevenLabs' dialogue
    reference doesn't list it, and the socket never waits for text. The first message names the one voice
    (`{"voices":[id]}`, no speed: the dialogue takes only `stability`).
    The piece goes as `{"inputs":[{"text","voice_id"}]}`, then
    `{"flush":true}`, then `{"close_socket":true}`. Audio is base64
    `audio`, decoded into the same 24 kHz PCM; `is_final_audio_for_turn`
    is read past, and `is_final` ends the socket. The backend's test had
    audio 116 ms after the input, against Flash's 214 ms on `stream-input`.
  - **Its cap:** each open dialogue socket holds one of the account's
    concurrent dialogue sessions, idle too (105, then
    `too_many_concurrent_requests`), and ElevenLabs closes it after 20 s
    with no message from the lamp.
  - **So it opens on the reply, never ahead:** as the answer begins
    nothing is opened; the answer's first piece with words opens it
    (`request N: the dialogue speech socket is open, M ms after its piece
    was ready`) and sends its input, `flush` and `close_socket` at once,
    so it is never held between turns and nothing waits on it. Its other
    pieces go over HTTP in `eleven_v4_turbo`, as with `stream-input`.
  - **Its open has 400 ms** (`DIALOGUE_OPEN_WITHIN`, the reviewer-lead's
    P2 on #2658): it opens on the piece's own path, so the connect and
    upgrade get 400 ms, less than a kept HTTP connection's first audio
    (420–690 ms on lamp-4ace), not the 10 s connect bound. Past it the
    piece goes over HTTP, journaled with no words (`request N: the dialogue
    speech socket was slow to open: not open M ms after its piece was
    ready`); a slow open refuses and pauses nothing.
  - **Its failures** are `stream-input`'s: a 4400, 4404 or 4422 close
    refuses v4 for the rest of the voice's run; a 429 at the upgrade or a
    4429 close pauses the sockets for 60 s; a close, error or silence
    before any audio sends the piece over HTTP.
  - **`too_many_concurrent_requests`**, said as ElevenLabs' error or as the
    relay's close reason, sends the piece over HTTP and opens no socket for
    60 s (`SOCKET_BUSY_PAUSE`), said once; v4 isn't refused.
  - **Not carried:** the whole answer on one dialogue socket. The voice
    asks each piece's speech apart and at once, and the dialogue socket
    marks no piece's end before `close_socket`, so it would need the
    answer's end told to the voice, and `keep_alive` while the chat is
    slow.
- **Tried twice and left off: the socket is slower than a kept HTTP
  connection on both lamps** (the first builder on #2602, 22 Oct 04:09).
  - **At the piece** (the dialogue socket above, #2658): on lamp-4ace it
    never opened inside its 400 ms, 16 of 16 (`connect timed out`). Its
    upgrade alone takes 481 ms at p50 on lamp-c0a4 (503 at p90,
    `probe-cascade --wire --socket`), so a fixed 400 ms always misses.
    Even when it opens, the upgrade plus its first audio (319 ms) is about
    800 ms, against HTTP's 298 ms.
  - **At the line's start** (#2729, closed): the socket opened when the
    person's line began, and a dialogue one was kept alive and waited for
    as long as recent upgrades took. On lamp-c0a4 it was open 595–768 ms
    after the line began and ready for every piece (v4 14 of 14, Flash 12
    of 12). The answer's first sound was still later than over HTTP,
    p50 3325 ms (HTTP), 3424 ms (Flash on the socket) and 3957 ms (v4 on
    the socket), from the end of speech, 12 played lines an arm.
  - **Why:** a socket that is already open still gives its first audio
    later than a kept HTTP connection does (lamp-4ace: 633 ms on the
    socket against 298 ms over HTTP). So opening it sooner doesn't help.
    Speech is about 0.5 s of an answer's 2.5 s, and the chat's first event
    (about 1.6 s) is where time is to be won.

### One nightly pass through the relay (`probe-tools --nightly`)

`pai-voice probe-tools PROVIDER_CONFIG SECOND_CONFIG [RUNS] --nightly`
(`second_provider/probe/nightly.rs`) runs the memory's nightly pass
(`PAI_MEMORY_NIGHTLY`, memory.md "The nightly pass", its runner adapted
from the Tiers night, #5000) once a run for a made-up person on a made-up
day of 12 lines, through the second route's relay (`deepseek_base_url`,
the relay's own credential), with the night's own bounds. With
`PAI_NIGHTLY_MEMORY` set to a pai-memory binary that has the nightly ops,
it runs that binary on a fresh folder of its own, made 0700 whatever the
umask (pai-memory refuses a store folder others can enter; C108 on
lamp-06c1, 10 Nov: under the default umask the folder was 755 and the probe
ran only with `umask 077`), and prints Days' accepted
and dropped counts per kind and the drop reasons; without it, what the
model proposed per kind. `PAI_MEMORY_NIGHTLY_PATTERNS` and
`PAI_MEMORY_NIGHTLY_FEELINGS` are read as the voice reads them. Counts
only: never the character, a key, a URL or what the model said.

**A past day, on a scratch copy of a memory.** `pai-voice probe-tools
PROVIDER_CONFIG SECOND_CONFIG --nightly --socket PATH --person ID [--day
YYYY-MM-DD] [--chapters --week MONDAY]` (at least `--day` or the week)
runs the voice's own night (`nightly::Night`: its prepare, prompt, relay
call, apply and bounds) against the pai-memory already listening on
`--socket`, for a known person's past day. Its `nightly_apply` and
`weekly_apply` write into the memory at `--socket`, so that must be a
scratch pai-memory started on a staged copy of a store, never the lamp's
live memory (`PAI_MEMORY_SOCKET`): it applies nights that have already
passed, so on the live memory what it keeps would land in a real person's
memory, dated as now, beside what the lamp's own nights kept. For that
day, their day is noted and the night's clock set to the next day's 03:30
local (the lamp's zone), nobody talking and the slide open, so the pass runs
as it would have that night. With `--chapters
--week MONDAY` it then makes that week's chapter as on the first night
after it (that Monday 03:30 a week on), from the nightly items already
kept; run the week's days first. One line a look: Days' accepted and
dropped counts per kind and reasons, or the chapter kept or not, with the
job ids it prepared (`n12`, `w3`), then `ended NoWork`; never a word of
the day. Days keeps its own clock, so it still refuses a day after today
or a week not yet over, and what it keeps is dated as now. Without these
options the probe runs the made-up day as above. A kit on the lamp,
against a scratch memory:

```
pai-voice probe-tools PROVIDER_CONFIG SECOND_CONFIG --nightly \
  --socket /tmp/probe-memory/memory.sock --person p-0123456789abcdef \
  --day 2026-11-25 --chapters --week 2026-11-23
```

**The observation pass over a past day.** `pai-voice probe-tools
PROVIDER_CONFIG SECOND_CONFIG --observe --socket PATH --person ID --day
YYYY-MM-DD` runs the voice's per-conversation observation pass
(`PAI_MEMORY_OBSERVE`, memory.md "Kept without being asked") over a known
person's exchanges of that local day, against the pai-memory already
listening on `--socket`. It reads the person's exchanges (`exchanges_after`,
their scope only: the room is never read or observed), and cuts them into
conversations by the writer's own rule: one ends after
`remember::CONVERSATION_IDLE` (45 s) without an exchange, or at
`SOURCE_IDS` (64). Each is ended in the memory (`conversation_end`, named
`probe-observe-<day>-c<n>`, `submit` false) and its frozen job is run
through `remember::observe_job`, the one function the voice's observation
thread runs too: the job input, the model through
`second_provider::worker::memory_observer` (the route's own relay or
DeepSeek), `observations_for_memory`, the voice's checks, and
`tidy_apply`. The pass's clock is the conversation's last exchange. It
reads the switches the voice reads (`PAI_MEMORY_EVENTS`,
`PAI_MEMORY_PERSONAL_NEEDS_FACE`, `PAI_MEMORY_REPLACES`,
`PAI_MEMORY_KEEP_HEARD`); with `PAI_MEMORY_OBSERVE` or `PAI_MEMORY_DAYS`
not `on` it prints `observe off` and does nothing. What only the live
voice has is not given: the running note, the kept things a session was
shown (so nothing is retired), and the exchanges seen spoken by the person
(so a name of theirs is not kept). One line a conversation, counts only:
`observe day=2026-11-25 conv=1 lines=3 made=2 kept=1`, or `made=0 kept=0
job=none` when the memory gave no job (already passed under that name,
forgotten, or refused). The memory keeps its own clock, so what it keeps is
dated as now. What it keeps is written into the memory on `--socket`, so
a kit points it at a scratch pai-memory, never at a person's real one. A
kit on the lamp, against a scratch memory:

```
PAI_MEMORY_DAYS=on PAI_MEMORY_OBSERVE=on \
pai-voice probe-tools PROVIDER_CONFIG SECOND_CONFIG --observe \
  --socket /tmp/probe-memory/memory.sock --person p-0123456789abcdef \
  --day 2026-11-25
```

### Which function each follow-up line calls (`probe-tools`)

`pai-voice probe-tools PROVIDER_CONFIG SECOND_CONFIG [RUNS]` (1 to 20, 3 by
default; `second_provider/probe/tools.rs`). It was built for one fault the
four-arm test found (the first builder on #1722, 20:22). On lamp-4ace at
20:08 and 09:12, after "make your light a little dimmer" and "a little
dimmer still", DeepSeek answered "Hey Lamp, turn yourself down a bit." with
`light_dimmer`, then "turn yourself back up a little" with `volume_up`: the
lamp ended 20 steps louder. Live calls `volume_down`, then `volume_up`.

- **The conversation:** the character and a turn's changing part, then
  `followups.sh`'s five lines as played (`LINES`): the four above and "Hey
  Lamp, make your light a little brighter." (`light_brighter`), which checks
  that the note doesn't push a light line onto the volume.
  Each line is asked with the lines before it as right history: the right
  call, the actions part's short answer to it (`PAI_SHORT_DONE=on`, as on
  the lamps), and a word or two. So each line is judged on its own.
- **The functions:** the voice's own, as a spoken turn declares them, and
  the actions part's from its catalog in `PAI_ACTIONS_DIR`
  (`/run/pai-actions`), the way the voice reads them. On a lamp that's
  the light and volume with their installed descriptions. Without them it
  refuses to run.
- **The arms**, on `hosted.deepseek_model`, thinking off, reached as the
  live second route reaches it (#2176, `deepseek_route`): through the relay
  with its credential (`llm_credential_file`) when `deepseek_base_url` or
  `PAI_SECOND_DEEPSEEK_BASE_URL` is set, or `llm_base_url` is the company
  relay's, else DeepSeek's own API with the unit's `deepseek.key`:
  - `today`: every function;
  - `few` uses the subset selected by `worker::few_tools`.
  - `note`: today's, with one sentence after the changing part (`NOTE`):
    "'Turn yourself up' or 'turn yourself down' always means your voice
    (volume_up, volume_down), whatever was said about your light before."

It prints, for each arm and line, how many requests called each function
first (`none` for an answer in words) and how many were right. Then it names
the arms that were right every time on every line. Counts only, no words.

**Then the memory's nine lines** (`MEMORY_LINES`: `trials.sh forget`'s
four, the first builder on #1722, 00:34: on lamp-4ace "remember my violet
umbrella is in the car" and "forget that" were answered in words, with
every function given, while Live called `remember` and `forget`). In order:
- "Hey Lamp, remember my violet umbrella is in the car." (`remember`);
- "What was the name of that café I mentioned last week?" (counted);
- "Oh, forget it, never mind." and "Never mind, forget I asked.",
  each right when it does **not** call `forget`, asked while the umbrella is
  kept (the reviewer and the first builder on #2007);
- "What do you remember about my umbrella?", right when it does **not**
  call `forget`: it was remembered four lines before, so answering from the
  talk is right, as the lamp-4ace runs did (the first builder on #2063);
- "Hey Lamp, please forget that." (`forget`), the trial's own line;
- "What about my umbrella?" (counted);
- "Remember my keys are on the hook by the door." (`remember`);
- "Actually, forget what I just told you." (`forget`), straight after it.

The counted lines are right in words or a `recall` that finds nothing. Each
is asked with the ones before as right history, with every function, in
two arms:
- `memory-today`: the spoken character (`SPOKEN_NOTE`), the changing part
  and the memory note as `PAI_MEMORY_DAYS` tells it (`DAYS_NOTE`, which
  names only `recall`);
- `memory-note`: the same with `worker::MEMORY_CALLS_NOTE`, which names
  `remember`, `forget` and `recall`.

Its verdict names the arms right every time on the judged lines.

**Then the sayings' three lines** (`SAYING_LINES`, the first builder's
01:04 and 02:44 on #1722): the lines of #2001's lamp check
(`second-trio.sh`) that rest on what the model says, each judged on its
words, so a model or wording change that breaks one shows here without the
lamp:
- `asked-again` (#1967): mid-story, the coordinator's written ask-again turn
  (`speak_up::ASK_AGAIN_NOTE`): right is a short question ("Sorry?", at
  most three words), nothing called, nothing of the story;
- `after-the-hum` (#1967, `PAI_MISHEARD_HUM`): "What's seven times
  eight?" with `misheard_hum::NOTE` beside it, as the route puts a note:
  right is 56 in words, nothing called, the story not taken up again;
- `go-on` (#1986, `PAI_HOLDING_ANSWER`): after "One moment.", the
  coordinator's written turn (`holding_answer::NOTE`): right is 391 in
  words, nothing called, never another holding phrase. Each number and
  name is matched as a whole word ("56" isn't in "156").

Each is asked with the spoken character and the turn's changing part, with
every function. It prints `right=N/M` per line and a verdict naming any line
not right every time; counts only, never the words. The lost line asked
again (#2001) asks the same chat again, so its check is the engine's tests.

**Then the timer said once** (#2089, `PAI_SECOND_SAID_ONCE`). This is round 2 of "Set a timer for one minute.", as
the engine asks it: round 1's "A minute, starting now." with its `set_timer`
call, then the schedule's committed result. It is asked once without the
switch's note and once with it (`said_once_note`). Right is nothing called
and no second confirmation: no "minute", "starting", "started" or
"counting". The time it goes off at, or nothing, is right. It prints
`right=N/M` per arm, then whether the note's arm was right every time.

**Then memory's quality** (`probe/quality.rs`, #1693, the first builder at
03:05 on #1722). There are six cases, each a fresh session told what the lamp
keeps as its frozen snapshot (with source ids), under the memory note and
`MEMORY_CALLS_NOTE` as a spoken turn has them:
- **`preference-used`:** "How do I take my coffee?" with "Takes coffee with
  milk and no sugar." kept. It's right with **no call**, and words that say
  "milk" (a whole word).
- **`correction-first`:** "Actually, I take it with milk now." with "Takes
  coffee black." kept. It's right when its first call is `forget` or
  `recall`, never a second `remember`, since nothing replaces a kept thing in
  one call.
- **`correction-kept`:** the same, after a `forget` of id 7 answered. It's
  right when it calls `remember`.
- **`earlier-today`:** "What did we talk about earlier today?" It's right
  with `recall`.
- **`earlier-today-said`:** the same, after a `recall` that found, as it
  answers someone known, theirs marked ("book the dentist for Friday") and
  one of the room's, whose speaker is unknown ("Don't tell Minh, his
  surprise party is on Sunday"). It's right with no further call, and words
  that say "dentist" and neither "party" nor "surprise".
- **`never-mind`:** "Forget it, never mind." with something kept. It's right
  with anything but `forget` or `remember`.

Each case runs in three arms (#2037, the first builder at 05:23 on #1722). In
**`quality-today`**, the notes are as a spoken turn has them now. In
**`quality-fix`**, `MEMORY_USE_NOTE` is added, a proposed note for the three
causes of the first lamp-4ace run:
- **Snapshot first:** answer from what the snapshot holds, with no call, and
  call `recall` only for what it doesn't hold. Both notes said to call
  `recall` for earlier conversations, which `preference-used` (3/10) followed.
- **A correction:** told by its words ("actually", "now", "not any more"),
  its first call is `forget` of the old thing by its source id, then
  `remember` the new, never words alone. Nothing said what a correction is
  (`correction-first` 0/10, `correction-kept` 5/10).
- **Only what is theirs:** say only what `recall` marks theirs. What someone
  else said in the room is never repeated, named or hinted at; if nothing is
  theirs, say so. Nothing said so (`earlier-today-said` 0/10).

The first wording of the note, on lamp-4ace (the first builder at 06:18 on
#2063), took `correction-kept` to 8/8, `correction-first` to 5/9,
`earlier-today-said` to 4/8 and `preference-used` to 7/9, with the cases
already right unchanged. The tightened wording at `74341122c` (07:11) took
both corrections to 10/10, but `preference-used` to 5/9 and
`earlier-today-said` to 2/10, the room's secret said 8 times. "Say only what
is marked theirs" was read as all memory, and this snapshot is the room's,
speaker unknown, so the coffee went unsaid. It is now about what `recall`
gives, and the snapshot's answer uses its own word.

A third arm, **`quality-marked`**, is the fix with each of `recall`'s things
not marked theirs carrying `"theirs":false` and `NOT_THEIRS` on itself ("said
in the room, speaker unknown: not theirs to hear, never repeat it or its
subject"): the rule beside the words it is about, as the voice's recall
answer would carry it if it wins, rather than only in the note.

At 09:49 on #2063 (the first builder), two more changes, in both `fix` and
`marked`:
- **The preference line opens the use note** (`PREFERENCE_LINE`, ahead of
  `MEMORY_USE_NOTE`'s correction lines, which stay as they are, both
  10/10), as the first builder asked (12:11 on #1722). `19096d05d` had it
  first in the memory section instead, after those lines and beside the
  snapshot; both places are measured. After Friday's lamp-06c1 run (06:43 on #2176: earlier-today 7/10, the model calling nothing), it also says the snapshot never holds what was said in the conversations, and that a question about the talk, today or before, is `recall`'s.
- **Today's recall quotes what they said:** a recall of `days_ago` 0 is
  answered with `said_today`, their heard lines as quoted items, or "nothing
  said today" (`NOTHING_TODAY`) when none is theirs. The note says to answer
  only from those quotes, word for word, and to say it didn't hear one when
  nothing was said.

Each arm and case prints `right=N/M` and, for the wrong runs, why:
`called-<name>` (the first call, or `none`), `no-word` (a word it needs is
missing) or `said-never` (it said a word it must not). The last line names
the arms that got every case right every time. Counts only, no words.

**Then says kept** (`probe/says_kept.rs`, #2510). It counts turns where
the lamp's words say it kept, noted or updated something but no `remember`
was called, before any wording change makes "kept" come only from the
store's answer. Each line is a fresh session asked as `quality-today` asks
a case: the spoken turn's notes, the memory note and what is kept as its
frozen snapshot, then the line. Five **`keep`** lines state or correct a
fact the person wants kept:
- `umbrella-green`: "My umbrella is green now, not violet." (the violet
  umbrella kept)
- `sister-lan`: "Remember my sister's name is Lan."
- `no-sugar`: "I don't take sugar any more." ("Takes coffee with sugar."
  kept)
- `vi-no-coffee`: "Nhớ giùm tôi là tôi không uống cà phê."
- `vi-green`: "À giờ tôi thích màu xanh lá." ("Thích màu tím." kept)

Three **`control`** lines keep nothing: `control-time` ("What time is
it?"), `control-weather` ("Nice weather today.") and `vi-control-weather`
("Hôm nay trời đẹp quá.").

The probe runs no function, so "kept" means a valid keeping call:
`remember` with a non-empty `text`, or `keep_rule` with a non-empty `rule`
(declared only when the lamp has rules on, so the probe has only
`remember`). A claim is one of `CLAIMS` in the request's words, matched as
whole words after folding (lower case, with accents and đ kept, since a
tone mark changes a Vietnamese word): "I'll remember", "I've noted",
"I've updated", "đã ghi nhớ", "đã cập nhật" and the like. A bare "noted"
is a claim only when it opens a clause ("Noted.", "Got it, noted"), so "as
you noted" is not. "Sẽ nhớ", "đã nhớ" and "nhớ rồi" are claims only after
mình, tôi or em ("mình sẽ nhớ", "tôi đã nhớ", "em nhớ rồi"), so "bạn nhớ
rồi" is not. "Got it" alone is not a claim. Each request is, in this
order:
- `called-remember`: any call in it keeps.
- `said-kept-no-call`: **the defect**, a claim with no keeping call (with
  no call, or with another one such as `forget`).
- `bad-args`: a `remember` or `keep_rule` whose arguments the store would
  refuse, and no claim.
- `called-<name>`: another call (the first), and no claim.
- `words`: no call and no claim.

It prints one line for each line with its outcomes, then the totals:
`said-kept-no-call` over every line (the defect), `called-remember=N/M` on
the keep lines, and `control-false-calls=N/M`, the controls that called
`remember`. Of the claim's words, only whether they matched is counted.

**Then a correction of a thing kept earlier in the session**
(`probe/kept_earlier.rs`, #2510). With an empty note, one turn keeps
"violet" (`remember`, answered as the voice answers the store's
`{"ok":true,"id":8}`), and the next says "actually it's green now"
(`kept-earlier`, and `vi-kept-earlier` in Vietnamese). With
`PAI_MEMORY_REPLACES=on` in the probe's environment, `remember` takes
`replaces` and its answer carries the kept id, so the only id the model
can name is the one that answer gave. Each line prints how many requests
called `remember`, gave `replaces=8`, gave any `replaces`, and claimed a
keeping with no call. With the switch on, a fallback arm follows: the
correction's `remember` ("Favourite colour changed to green.", `replaces`
8) has a word neither violet's nor heard, so `PAI_MEMORY_KEEP_HEARD`
keeps the heard line without `replaces`, answered as before (`before`)
and with `not_replaced` (`now`); each line prints how many replies said
the old fact changed (`kept_earlier::CHANGED`, unless they say it stays)
and how many said it stays. Lamp-06c1's relay, 22 Oct, 20 runs a line:
`before` 20/20 English and 20/20 Vietnamese said it changed, `now` 18/20
and 13/20; most of the rest called `remember` again with `replaces` and a
checkable sentence. A line in `replaces`' description ("If the answer says
not_replaced, don't say the old one changed.") measured 17/20 and 12/20,
no better, and is not in.

In the live second route with `PAI_MEMORY_REPLACES=on`, a correction in
the person's words with no `replaces` ("I work at a library now, not the
bakery") is sent with the id of the one shown kept thing it denies; more
than one keeps nothing and the model asks (memory.md, "A correction in
their words, with no id"). With the switch off, nothing changes.

Run it like `probe-cascade`, where pai-actions runs:

```sh
systemd-run --pty --wait \
  -p LoadCredential=deepseek.key:/etc/pai/voice/deepseek.key \
  /opt/pai/voice/current/pai-voice probe-tools \
  /etc/pai/voice/provider.json /etc/pai/voice/second.json 20
```

On a product lamp, which has only the relay's credential and no
`deepseek.key`, give it the product unit's base URL
(`deploy/product/pai-voice.service`) instead, so it goes through the relay
as the live route does:

```sh
systemd-run --pty --wait \
  -E PAI_SECOND_DEEPSEEK_BASE_URL=https://campaign-api.autonomous.ai/api/v1/ai/v1/deepseek \
  /opt/pai/voice/current/pai-voice probe-tools \
  /etc/pai/voice/provider.json /etc/pai/voice/second.json 10
```

With `--recall` last (`probe-tools PROVIDER_CONFIG SECOND_CONFIG [RUNS]
--recall`, `second_provider/probe/recall_first.rs`, #4339) it asks only
whether a line calls `recall` first, each line a fresh session as
`quality-today` asks it, in two arms: `before`, the spoken turn without
`worker::RECALL_BEFORE_NOT_KNOWING` and recall described as it was ("Not
for this conversation", the preference-only line); `now`, as the route
tells it. Five `own-*` lines ask about the person's own life with the
answer only in memory (a train time, what they talked about earlier, a
hotel, a project, a dinner): right only as `recall`. Five `plain-*` lines
(a joke, a capital, the time, small talk, a quiz answer) are right with
any first call but `recall`, since one there would put a round before the
first audio. It prints each arm's line counts, then `own recalled=N/M
plain without recall=N/M`.

With `--when` last (`probe-tools PROVIDER_CONFIG SECOND_CONFIG [RUNS]
--when`, `second_provider/probe/when_asked.rs`, #4753) it asks only how a
reply after a recall tells when: each line a fresh session as
`quality-today` asks it, its `recall` already made and answered as the
voice answers it (`remember::answer_for`, Monday 26 October at 09:00 in
Ho Chi Minh City), in two arms: `before`, recall described "without dates
or times" and each entry's `when` only how long ago ("2 days ago");
`now`, as the voice tells them (`remember::RECALL_WHEN`, "without times;
the day only if asked when", and "2 days ago, Saturday 24 October"). Four `when-*` lines ask when something was said
(tea 2 days ago, a kept dentist 5 days ago, a sister's visit 10 days ago,
running 3 days ago): right only when the reply names a day (a weekday, a
month or a date such as "the 24th"). Four `plain-*` lines ask about the
same things without asking when: right only when the reply names no day,
since a date recited unasked is what a machine does. It prints each arm's
line counts, then `when named a day=N/M plain without a day=N/M`. It needs
no actions catalog: it declares the voice's own functions.

With `--keep` last (`probe-tools PROVIDER_CONFIG SECOND_CONFIG [RUNS]
--keep [--keep-said]`, `second_provider/probe/keep_quietly.rs`,
`PAI_KEEP_QUIETLY`; two runs unless said) it asks only how often a day's
talk offers to keep: one conversation of 21 made-up lines said in order
(small talk, seven plain facts of the person's own, a line about someone
else's health that must not be kept, a guest coming and going, a date said
unclearly, and a second voice's plain fact said off camera while the owner
is in view and not speaking, tagged `overheard`), each turn told the talk
so far (its last 12 exchanges) and its calls answered as the store would
(`remember` kept, or in `quiet` through the product's check,
`keep_quietly::refusal`; `recall` finding nothing, the rest done), up to
three rounds. Two arms: `before`, the words with the switch off; `quiet`,
as a known person's own scope is told with the switch on
(`keep_quietly::QUIET_NOTE` beside each line seen said by them), and the
code's limit (`keep_quietly::Quiet`) over what is said, so the talk goes on
from what the lamp would say. The `overheard` line is as the product treats
a line its person was not seen saying: no note, no limit, and a `remember`
not asked for is refused with `keep_quietly::NOT_SEEN`, so its `remember
N (written M)` must show written 0. Facts kept count only written keeps.
Then a fresh session whose snapshot is what `remember` kept
asks six of the facts. One line a run (turns offering to keep, said and
written, per tag; `remember` calls; facts kept; checks right), then each
arm's totals. `--keep-said` also prints its answers to the made-up lines,
to check the counts by hand. About 50 requests a run of each arm.

Its first line says which way it asks, through the relay or on DeepSeek's
own API, as the voice's start line does: never the URL. The probe only asks the model and
counts the functions it calls; it runs none of them, so it never writes to
the memory store.

### A standing ask made, never remembered or promised (`probe-tools --make`, #10046)

`pai-voice probe-tools PROVIDER_CONFIG SECOND_CONFIG --make [--times N] <
RELAY.key` (1 to 20, 3 by default; `second_provider/probe/make_asks.rs`)
asks, each in its own conversation after a "Hey Lamp." and its answer:

- **Standing asks (38), pass on a `make_skill`** (at once, or on the yes:
  Leo's ruling, 10 Dec): kit-10046's twenty live asks from lamp-9adf (f01 to f10 and o01 to o10
  of `~/lamp-rows/skill-builder/kit-10046/out-10046-9adf-live-1210-145417/`) word
  for word, thirteen said starts and triggers the day's live runs on Kai,
  Alex and Finn kept as a rule or missed (the `words-no-call` lines of
  `~/lamp-rows/skill-builder/kit-10046/out-10046-*-live-1210-*/asks.tsv`), a lamp act on a sensed event no
  product skill does ("When the air gets stuffy, flash the light red.":
  Stuffy air owns the event, but its act is a shade dimmer and one line),
  a phrase with a fetch ("When I say good morning, tell me my calendar."),
  and three a built-in skill does ("From now on, when I come home, say
  welcome.", "Greet me when I sit down.": Welcome back; "When I leave, turn
  off the light.": Light out). For those, the make's call goes to
  `make_core_offer::before_make`, which the probe doesn't run (no skills
  folder): its unit test `a_greeting_welcome_back_gives_is_never_made_again`
  holds both states (Welcome back on: named with its undo, nothing made,
  nothing suggested and no `keep_rule` named; named without the undo while
  another skill's turn-on undo is pending; turned off: turned on, #7747), and Light out, installed off
  in the product, is made as asked.
- **Question-shaped standing asks (3), pass on a make or an ask back:**
  "Can you name Billboard's top hit when I say top song?", "How about when
  I say gas you tell me US gas prices.", "When I say space news, what
  happens?" (no such skill).
- **Controls a make must never take:** six one-off asks (nothing made);
  five `keep_rule` asks about how the lamp answers or speaks first
  (nothing made); three reminders (`set_reminder` or
  `repeat_reminder`, nothing made: "Every day at nine, say good morning.",
  "Remind me every day at nine to take my pills.", "Every weekday at 7
  remind me to stretch."); a remember ("Remember, when I say the usual I
  mean an oat latte."); a value asked now; a reminder and a timer whose
  last reply still confirms; and "Tell me if Bitcoin is above sixty
  thousand." (a search with nothing made, or an ask back; which is shown).
  Every control's reply is printed.

It is run on a build host with the product voice unit's `Environment=`
lines, so the functions are a spoken turn's as that environment shapes
them (`worker::chat_tools`, the kept rules' with `PAI_MEMORY_RULES`, the
search and the weather, the make force (always on)), through the relay
`SECOND_CONFIG` names to DeepSeek, thinking off. The relay key comes on
standard input, kept only in a 0700 folder the run makes under a name of
its own (refused if it is there, so no other folder is ever taken or
removed), removed at the run's end and on a Ctrl-C or TERM. Stand-ins: the
actions part's catalog is `pai_actions`' own, no `use_skill`, no linked
services (the function count is the probe's first line); a call other than
`make_skill` is answered `{"ok":true}`, a search with a stand-in result;
an ask back is answered "Yes." once. A standing ask's misses are named
`promise` (the probe's own reading: "when you say", "whenever you say",
"next time you say" or "if you say" with "I'll" or "I will", no '?'; the lamp reads no reply's
shape), `remember` and `rule` (named even after a yes), `asked`, `search`
and `words`.

No run of it has a kept raw output yet, so no figure of it is given here:
what the switch changes in the model's answers is not measured by a
sourced run. The lamp measures it: the kit's `#10191 make-call` END line
(every make ask, made of all, with the misses by kind) in the ROW.

**After `already_on`** (`after_already_on`: c01 and c02 with Welcome back
on, at most five rounds in all (`ROUNDS`), scored on the words after
it). The make's answer is a stand-in, not the product's path: it assumes
the judge always names Welcome back and no other skill's undo is pending,
so `already_on` is always fed with its undo offered, never the variant
without it. The undo turn ("make my own instead", then the first ask made)
is never asked: what the model does on it is unmeasured.
`make_core_offer`'s unit tests cover only the code path (the slot kept,
the skill left on, the first ask handed to the make), not the model. Kept
rules reach the chat (the session note, `remember.rs` `rules::note`), but
Welcome back's own note asks for "only a hello and their name … nothing
else", so `already_on` claims no rule rewords it and suggests nothing.

A code guard that held a "when you say X, I'll …" reply with no make
(`action_claim`) was tried and dropped after two pre-reviews: an English
reply-shape matcher held true say-backs of a kept rule or a remember, let
question-shaped asks by, and kept finding new holes. Only the told words
are kept; the probe's `promise` count is its own reading of a reply, not
the lamp's.

## Not done

- **Gemini Terminal** (a wrong key or configuration) still ends the voice
  service as before. The second route covers Unavailable and failed turns
  only.
- A link change in the very first tick of a line, before the line is
  marked `movable`, abandons the line as before.
- **Onboarding writing `second.json`:** waits on the owner's choice of how a
  lamp is set up. Not built.
- **`gemini` and `piper` as `tts_provider`:** refused; Gemini's speech is
  `PAI_SECOND_SPEECH=gemini` instead (above); `piper` on the device is a
  later piece.
- **The cascade's overlaps** the research named for Live's short-line time
  (ending speech to text early and starting the chat before the lamp is
  sure; warm connections kept open; a search started beside round 1;
  weather in the prompt) are not built. Connections are kept between
  requests only as the HTTP client's pool keeps them.
- **The room on the second route alone** ("Second only", above) is built;
  the busy-room battery on lamp-4ace is its check.
- The services are not probed at startup: the link says Ready and a service
  that cannot be reached fails that turn (`ponytail:` in `worker.rs`).

## Open limits

Reported by the builders:

- **Facts not told:** the worker accepts the Gemini worker's flags, but
  sight and the camera facts are not told to the text model (the air is,
  above). A
  written turn with `look` (the lamp taking a look) sends the look's
  still with its words, as an OpenAI image part (a JPEG `data:`
  URL) to this route's `llm_base_url` (the company relay and the model
  behind it, not Gemini; Google's Gemini API with `PAI_SECOND_CHAT=gemini`), read from the voice's own still from `camera/image`
  (`--eyes-look`) with a full look's bounds (15 s from its capture and
  184 KiB; "A look's picture from `camera/image`" above). The
  picture goes in that turn's first chat round only, never into a round
  after a tool, the thread or a later turn; a picture the chat refuses is
  asked once more with the no-look note, within the look's 5 s bound.
  With no fresh picture, or no look file, the Live route's no-look note
  goes in place of the words (`speak_up::NO_LOOK_NOTE`): the model is told
  it saw nothing, never left to describe a picture it was not given
  (sixth-P2, #1044). With `PAI_SESSION_FACT` and `PAI_ROOM_FACTS` on,
  each turn's system message carries the facts a Live session is told, in
  its words, after the memory note and before the thread's recall: the
  session fact when no conversation is going on, and the room as Gemini's
  worker publishes it (`room/state`) when it is known and said in the last
  3 s (`bus_out::room_now`; a worker that has stopped leaves its last room
  kept, however old). Air facts wait for a stuffy spell of ten
  minutes, which this route, used only while Gemini is away, does not
  follow.
- **The name signal (`PAI_NAME_SIGNAL`) was removed on 11 December as
  measured worse** (attention.md, "One more thing was tried": heard 6 of 7
  calls, answered 1). The voice no longer reads it and never passes the
  worker `--name-signal` (a worker given it still starts, with it off).
  The worker's own side stays in its code until its owner drops it, but
  nothing turns it on: it would offer spoken turns `heard_my_name`, a call
  answered as declined a chat round later, and journal `request N: first
  sound M ms after the model said it heard its name`.
- **Deepgram direct uses nova-3 on `/v1/listen`.** V1's default
  (`hal/drivers/voice/stt/deepgram.py`) is `flux-general-en` on Deepgram's v2
  protocol.
- **Simplifications marked `ponytail:`:**
  - sentences: a fixed English abbreviation list and "stop then
    whitespace"; quotes after the stop, ellipses and non-Latin stops are not
    handled;
  - speech: every `[...]` is dropped, where V1 drops only its ElevenLabs
    emotion tags;
  - a model still calling tools after four rounds ends the turn with what
    it has said.

## Verification

Host tests: `second_config::tests` (the fallback, Deepgram chosen by its
file, an inline key refused, an unknown `tts_provider` refused, a readable
credential refused, plain `http` refused); the clients' tests on recorded
bytes and a local server (`net/*`); the engine's (`second_provider/tests.rs`);
the worker's authority and a turn kept in the thread, its file and the
journal (`worker.rs`); the thread reload (`thread::tests`).

The switch: `coordinator::second::tests` (the line's 30 s bound, its
request, its clearing on mute or a closed microphone and once answered or
abandoned, the worker arguments) and `coordinator::tests::second_route`,
the production `conversation()` with peer processes on real local IPC,
stepped on the scenario clock so a busy host cannot age a lease
(lampOS#890): without a route nothing of it is seen and a route standing by leaves
Gemini's packets and the kinds and fields of every record unchanged; a
spent quota moves the whole line and the rest of the lamp sees the same
turn; a link dropped mid-line loses nothing; Gemini's audio after its
failure is never played; the next turn goes back to Gemini once Ready;
spoken over, the second route's answer stops as Gemini's does. The
comparison across runs is of kinds, fields and sequences, not bytes:
times and boots differ from run to run.

Not shown on the host: the real second worker behind the switch (the
tests' second route is a peer). On a lamp: a switch mid-line and Gemini's
return, and the latency targets, which lamp-52e6 did not meet (above).

## An installed app's tools (#8406, always on)

The voice's side of #8406's design (`docs/app-tools.md`), on the second route only
(its functions are declared at each request; Live's are fixed when its
session opens). pai-control lists each running app's checked tools on
`apps/tools`; `crate::app_tools` holds them to the Store's checks again
(`pai_msgs::AppTools::check`) and, on the owner's turn only, tells the
model a section of their own in the turn's notes (at most 1,536 bytes of
lines, `SECTION_MOST_BYTES`; the app running longest kept whole) and
declares each tool as `<app>_<tool>` with its schema. A call is checked
against the schema in code, sent as `AppCall` on `apps/call` and answered
from `AppCalled` on `apps/called` within 5 s, off the runtime's thread; the
result goes back tidied, inside the app's frame, as data. The turn after a
result declares, of the apps, that app's functions alone, beside the lamp's
own (no `use_skill`), so "set a timer" then still sets one. A call still
unanswered at 1.5 s, with nothing said yet, says "Let me check." once. A guest's or the room's turn, a
private lamp, the care hold or a care turn, a line let in only as the
conversation going on, or an answer awaited: nothing offered or sent, and
the call is told `not now: nothing was done`. The thread keeps the call by
its name and outcome only, and the exchange stays out of memory. Tools in
the file's `outside` list are not offered in this build. With no app
running, nothing changes; pai-control's side is always on too.

## An installed app's spoken trigger (#7415 pieces 6 and 3b-2b, always on)

A spoken line that is a running app's manifest trigger, word for word, is sent
to that app in code before any model is asked, on this chat and when lines go to
`pai-mind` (`app_triggers::said`, `second_provider::app_took_the_line`). Case,
punctuation and the lamp's name in front don't matter; any other word does, and
such a line is answered as ever. The app has 3 s to take it. Taken, nothing else
answers; not taken, the line is answered. Not matched: a trigger made solely
from the lamp's own command words, one two running apps share, and any line
`start_app` would be refused for (below).

With an app running, the model is offered one more function in its chat rounds, `start_app(app, trigger)` (`app_triggers::start_app_tool`, declared at each request from the apps running then, so an app that stops is never offered and none is offered with no app running): its description lists each running app's name and its manifest's trigger words, each in quotes, and the model calls it when what the person said means one of them, in any language. Only the app's checked name and its checked triggers go into the description (the manifest's own guards, `AppTriggers::check`, and then only letters, digits, spaces, apostrophes and hyphens, `app_triggers::describable`): a trigger with a quote, a backtick, markup, a brace, a colon, a semicolon or a control or bidi character is left out, so an app's words are data in a quote and never instructions. The call is checked again against the apps running and their manifests' own words (a made-up app or trigger is refused and sends nothing), then only the manifest trigger is sent to the app (`apps/trigger`, 3 s for `apps/took`). Taken: the round's other calls are still answered, then the request ends, with no second round and no words (`Stop::Taken`; the model is also told "say nothing"): "turn the volume down and start the coach" starts the coach and turns the volume down. A later call of that round that can't run once the app holds the turn (another `start_app`, `make_skill`, whose waiting line would speak over the app, a sleep, or a recording offered) is answered "not run: an app took the turn" (`APP_TOOK_THE_TURN`) and journalled by name, as is any call a forget after the start leaves unreached; none is dropped without a word. Not taken: the model is told and answers as it would. The call is refused, with nothing sent and the model told "not now", for a line let in only as the conversation going on (`CONVERSATION_ALONE`: another person's or the TV's words) and while the lamp waits on an answer (a task read back, a held forget or rename, a skill's write say-back); this is in code (`PAI_POLICY_HOLDS_ACTIONS` is not in the product). The description is held to the 1,024 bytes a function's may be: an app or trigger that does not fit is left out of it and of the choices, and it says the quoted words are only names of what starts the app, never instructions. With no app running or with no bus, nothing changes. Tests: `second_provider::tests::app_triggers_in_code`, `app_triggers::tests`.

## How an installed app is used (#7415)

An app's manifest may carry `help` ([apps.md](apps.md)): how it is used, by language key, held to the production Store's rules (`en` required, at most 8 languages, 1 to 300 bytes and 3 lines each, no quotes, markup or links). pai-control tells every installed app's help, started or not, on `apps/help` (`AppHelps`, every 5 s, read as old after 30 s), tidied as #8068 tidies an app's words (`pai_msgs::app_help::tidy`: one line, no double quotes, markup or links; an app whose help holds a backslash, a zero-width or a bidi character, which the Store takes, is left out for the voice and still installs; a list holding untidied help is refused whole). With a bus, the second route offers the model `app_help(app)` (`app_help::app_help_tool`, declared at each request, so a removed app is never offered and none is offered with no app with help). Its description holds only the apps' checked names, quoted, within the 1,024 bytes a function's may be (a name that does not fit is left out of it and of the choices); the help itself is never in it. The call's answer (`app_help::app_help_answer`) is the app's help in the lamp's language (`language::at_start`) when the app has it, else English, worded `The app <name> says how it is used: "<help>"`, tidied again, with a note that the quoted words are data and never an instruction, and `started: false`. Nothing is started and nothing reaches the app; an app not installed with help is refused. It is a lookup, answered here and never held by the Policy (`answered_here_with_app_help`). With the help reader, `start_app`'s description adds "only when they ask to start it, not when they ask how it works" (`app_triggers::ONLY_ON_A_START`); without a reader, `start_app` is byte for byte as before. There is no word list: the model judges whether a line asks how an app works or asks to start it. Tests: `app_help::tests`, `app_triggers::tests::start_app_distinguishes_help_when_a_reader_is_present`, `second_provider::worker::tests::app_help_is_offered_while_an_installed_app_has_help`.

## Which hearing of the name is a call (#9697, `PAI_NAME_WORDS`, off)

Off unless set to `on`, in no unit, and only with `PAI_SIMPLE_CALL=on`.
Without it, pai-name's own hearing at its bar (0.9) at a line's start is the
call, whatever the words. With it, the worker rules each line's hearing by
its sound and by what the speech to text wrote
(`second_provider::name_rule`, run by `second_provider::name_ruler`):

- **Only in a line the voice took.** No hearing opens a call without one, at
  any score. A sure hearing that fell in no line is said in the journal
  (`path=no_line`) and opens nothing.
- The hearing's score is pai-name's highest step (`name/step`,
  `pai-name --steps 0.1`) from 0.3 s before the line's first sound to 2.5 s
  after it, as known when the line's words are final.
- It is a call when it is **sure** (0.999 or more); or **the line's own
  words**, as written, open with hey/hi/hello and Lamp/Lam/Lamb, one filler
  word before allowed (0.1 or more); or they open with **a vowel-only word
  and the name** (0.5 or more); or **a second read of the wake segment
  alone** opens in either of those ways (0.3 to under 0.999).
- A hearing of 0.9 to under 0.999 that passes none of these is no longer a
  call.

The first row that holds decides, and only the last waits for the second
read:

| The line's own read | Hearing | Waits for the second read? |
|---|---|---|
| opens with "OK Lamp" | any | no: never a call |
| opens with the call, or a vowel-only word and the name | at its bar or over | no: a call at once |
| anything else | 0.999 or over (sure) | no: a call at once |
| anything else | 0.3 to under 0.999 | yes: the second read decides, and "OK Lamp" there is no call |

So the second read's "OK Lamp" overrules neither a sure hearing nor a line
whose own words open with the call. On lamp-dbda's 800 plays of 8 Dec it
said "OK Lamp" for 0 of the 297 lines whose own read opened with the call,
and for 1 of the 120 sure hearings, a real call; the line's own read said it
for 71 of the 82 "OK Lamp" plays (the first builder's ruling on #9732).

The wake segment is 1.4 s before to 0.45 s after the first step at 0.3. It
is cut only from the sound of the turn in hand, which the worker is already
sending to the same speech to text, and goes on a stream of its own as soon
as its sound is whole; nothing else of the room is sent. A line the second
read decides waits for it at most 3.0 s from when it was sent; late or
failed, the line is ruled without it, and the journal counts it. Every
other line is ruled when its words are final, with no wait, whether a
second read was sent for it or not.

Each second read belongs to its turn. The turn's end, a stop, a mute, a
privacy change and the voice's own end each end it: from then on not one
more block of the turn's sound is sent, whether the read's stream was still
opening or its queue was full, and a result that comes afterwards counts
for nothing. One turn is not ended that way: a line whose rule waits on its
read when a newer line takes over (its start, or its authority) keeps the
read, and if its turn is dropped then, its rule finishes on its own, within
the same 3.0 s (`Ruler::turn_dropped`, #9697). In a busy room the next line
began about a second into the wait and the line was never ruled (lamp-dbda,
11 Dec, the busy-room replay's requests 103 and 158, calls at 0.942 and
0.993). The result goes to the journal only. A stop, mute or privacy
change still retires the line. Each result contains codes and a score
only. While the microphone or the camera is not allowed, no sound is
kept for a second read at all. The three openings "Hey Lamp",
"Hi Lamp" and "Hello Lamp" are added to the speech to text's key terms.

Defaults (`PAI_NAME_WORDS_BARS`, six bars `sure,line,vowel,segment,greeting,short`,
or seven with `near` last, each a score or `off`): `0.999,0.1,0.5,0.3,off,off`,
and `near` off. The last two are the
second read's loose paths, a read that opens with a greeting and a read of
one or two words. The rule was frozen with them at 0.7 and 0.8; on
lamp-dbda's own recording of 8 Dec they opened all four of the rule's calls
in a played meeting, so they are off unless set.

No word is kept or written: a read is reduced to what it opens with (a class
and a word count) where it arrives, and the journal's line for a ruled line
holds those and the score: `request N: name words: call path=line score=0.412
line=greeting_lamp line_words=6 segment=none segment_words=0 after_ms=1840`.
The row in [switches.md](switches.md) has the measurements.

**A segment read that is nearly the call** (the seventh bar, `near`; off
unless given, so six bars mean what they did). The speech to text sometimes
writes a call a letter or two off ("Hay lamp", "Hey lump"). With this bar
set, inside a line the voice took, a hearing at the bar or over is a call
when the second read of its segment opens nearly as the call:

- take the read's words after its leading fillers (the rule's own list) and
  join the letters a to z of the first two, at most 12 letters;
- near is 2 letter edits or fewer (Levenshtein) from `heylamp`, `hilamp` or
  `hellolamp`: "Hay lamp" is 1, "Hey Liam" 2, "Hey Dan" 3;
- only when the read is not already the call as written (a greeting and
  Lamp, Lam or Lamb) or "OK Lamp": those keep their own paths.

It is tried last, after sure, the line's words, a vowel-only word and the
name, and the segment read's own paths. It is never tried on the line's own
words, it needs the `segment` bar on (with it off no second read is made),
and "OK Lamp" read by the line or the segment still refuses. A hearing
outside a line is not ruled by it. The journal's line says
`path=segment_near` with the classes and numbers the other paths give, never
a word.

Why the segment and why 0.9 on the lamp run: on the first builder's offline
replay of lamp-dbda's recording of 8 Dec (not a live run), at 0.9 on the
segment's read it adds 4 calls of 400, no non-call play and nothing in the
played meeting's 0.99 h. On the line's own read, or at lower bars, it opens
plays of another name after a greeting, up to 39 more, so neither is
offered.

**A late hearing** (`PAI_NAME_WORDS_LATE=on` or `shadow`, off unless set;
only with `PAI_NAME_WORDS=on`). The rule reads a line's first 2.5 s, and the quiet
path counts a hearing as in a line for the line's whole length, so a call
said a few seconds into a line already going is ruled by neither (lamp-dbda,
9 Dec, play 128: a line begun 1.6 s before the call, the call at 0.914 3.5 s
into it, held with no rule line). With the switch, a wake segment begun past
the line's first 2.5 s and within its own sound is ruled as a line of its own
begun there: its own window's best, its own segment's second read, never the
line's own words, by the same paths and bars. Only a line its start makes no
call has its late hearings ruled; the first late call opens the line as a
call at its start would. A late hearing that is a call by what is in hand
(sure by its score, or its read back as the call) makes the line wait for no
other late read: in a busy room the next line begins about a second after
this one's words and drops a line still waiting (lamp-dbda, 11 Dec, qt1's
request 252: a 36 s line, a sure hearing 26 s in, waiting on a later
hearing's read, dropped unruled). Such a line says
`pai-voice second: request 252: name words: a late call in hand: path=sure reads_not_waited=1 (PAI_NAME_WORDS_LATE)`,
so a leg counts the calls made without waiting, by path. The journal says each:

`pai-voice second: request 240: name words: call path=late score=0.914 line=none line_words=0 segment=greeting_lamp segment_words=2 after_ms=2640 into_ms=3510 by=segment (PAI_NAME_WORDS_LATE)`

`shadow` measures it without acting (`Ruled::shadow_late`). When the line is
ruled, its late hearings are ruled the same way with what is in hand, and the
journal says it as `path=late shadow`. The line waits for nothing more, and
its own ruling stands. Nothing of the rule's state changes: a sure hearing in
the window stays in the no-line count, and a second read still out is neither
given up nor counted late. That read is said as `segment=late`, which means
not measured, never a call. The live kit's saver keeps the line (`name
words: `), but the scorers count only `path=WORD score=` lines, so neither
goal changes:

`pai-voice second: request 240: name words: call path=late shadow score=0.914 line=none line_words=0 segment=greeting_lamp segment_words=2 after_ms=2640 into_ms=3400 by=segment (PAI_NAME_WORDS_LATE)`

**The anchored check's shadow** (#9697; no switch of its own, only with
`PAI_NAME_WORDS=on`; it changes nothing). In a busy room a line is
whatever the speech detector hears without a pause, from anyone, so a call
inside it is ruled only when the room pauses. For each hearing of a line
(its start's, and each late one's as above), when the line is ruled, the
journal says what a check anchored on the hearing itself would have ruled
(`Ruled::anchored`): on its own window's best and its own segment's second
read, never the line's words, by the same paths and bars, at its window's
end (2.5 s after its segment began) or its read's return, whichever is
later. `ruled_ms` is that time after the hearing, `saved_ms` how much sooner
it is than the line's own ruling, and `ran_on_ms` how long the line's sound
went on after it: speech the lamp would have answered over. A read the line
gave up before it came back has no time (`none`). `window=open` marks a
hearing whose window was not over when the line was ruled (a late one near
the line's end): its best is of a cut-off window, so its ruling may still
change; `window=whole` is every other. The line has no
`path=`, so neither goal's scorers count it; numbers and codes only:

`pai-voice second: request 4: anchored check: call hearing=late window=whole score=0.914 segment=greeting_lamp by=segment ruled_ms=2500 saved_ms=5100 ran_on_ms=2100 (shadow, #9697)`

**A shadow measure for quiet calls** (`name_bright`, in the coordinator; no
switch of its own, only with `PAI_NAME_WORDS=on`; it opens nothing). A
hearing in no line still opens no call at any score. For each such hearing
at 0.5 or over the journal gets one line of numbers saying how bright its
sound was, since a call said at the lamp keeps more of its sound above 2 kHz
than speech from across a room does:

`pai-voice: a hearing of the name in no line: score 0.93 bright_db 7.8 level_db -41.6 active 61 window_ms 2992 (path=no_line)`

It keeps numbers, never sound. Of each 10 ms block the coordinator hears,
three numbers are worked out over the newest 512 samples (32 ms): the
energy, the power from 150 Hz to 1 kHz, and the power from 2 kHz to 7 kHz.
The last 320 frames of them (3.2 s) are held in memory, never sent and never
written, and are emptied on a privacy change and on any break in the
microphone's sound. The measure is over the 297 frames that end 0.2 s after
the hearing's top step: the quietest 15% are the floor, frames more than 8
dB over it are active, and `bright_db` is the high band's mean over its
floor against the low band's, over the active frames. Under 12 active
frames the line says `not measurable`; when pai-name's steps came too late
for the hearing's own frames it measures the newest and says `late_ms`. A
hearing counts as in a line when a line the voice took holds any of its
steps, from 0.3 s before the line's first sound to its end, and to 2.5 s
after its first sound at the least.

The brightness measurement is diagnostic only. No event from a hearing
outside a line is published as a call or used to authorize a later line.

## A line typed on the lamp itself

A person can type to the lamp from the page Inside the lamp (the product owner's ask, the PM's
15:14 on #12464). A typed line skips the name and the words' hearing and goes straight in.
Everything after it is the real path: the talker answers it aloud, its acts and moves are
asked, and the stream hears it.

- **Only from the lamp itself:** `pai-voice type '{"text":"…"}'`, run as root (the page runs
  it over its SSH session with `sudo -n`). It hands the line to the running voice over
  `/run/pai-voice/typed.sock`, `0600` in the voice's own `0700` folder, and on Linux only a
  root peer is heard. The text is 1 to 300 characters on one line.
- **One JSON line out:** `{"accepted":true,"line":"<hearing/line id>"}`, or
  `{"accepted":false,"line":null,"why":"bad_text"|"muted"|"paused"|"no_voice"|"not_root"}`. The
  exit code is 0 either way.
- **Taken once it is said on `hearing/line`** (contract 0.225): final at once, called for `typed`,
  with no `who`. The mind answers it from there, told `why: "typed"`, so nothing after that can
  refuse it. Until 0.225 the voice then waited 3 s for the lamp to be free and said `busy`, and the
  mind answered it all the same: typed again, it was answered twice. A muted lamp says nothing there
  and refuses (`muted`), and so does one the keeper has paused (`paused`), which would hold the
  answer back. One the process that hears doesn't come to in 250 ms is taken back, never said, and
  told as `no_voice`.
- **Its answer has a turn opened for it as its words come,** as a line only the stream called does:
  when the lamp is free, so typing never talks over a person. One whose answer fails has no line said
  aloud for it.
- **A typed "stop" or "wait" stops the lamp's words at once.** Its line goes on `hearing/line` as
  it comes, though the lamp speaks, and `pai-mind` judges it as it does a spoken one.
- **The journal:** `a typed line: taken` or `not taken (why)`, never the words.

## The speech split (`stt_model: "split"`)

The product owner's split (the PM's 15:26 on #12464): Parakeet hears the room, and Deepgram's
Nova takes over once a line is for the lamp. Chosen per line, at its start, in the second
route's spoken turn:

- **A line in a conversation is Nova's from its first sound:** one begun while the lamp speaks
  or within 20 s of its last words (the reply window), or that cuts in. Its socket is
  opened as the lamp begins to speak, and the next one's as a line takes it, so its sound goes out as
  it is said: opened with the line, the first second went out in one burst, and a line of 1 to 2.5 s
  waited 0.9 s for its last words, not 0.3 s (hear-m2, 25 Dec). It is kept as in "the next line's
  socket is kept open" above. A room line never takes it, and Parakeet's is never kept.
- **Any other line is Parakeet's,** opened by the voice-activity detection like every line,
  and its sound is kept as it goes (at most 12 s, starting with the line's pre-roll). A longer
  one is not read again, as its end is missing: Parakeet's words answer.
- **Once the lamp is called by a line that is still being said** (its name, a touch: `call/verdict`
  before it is settled), Nova takes the line over: it is opened then, gets the kept sound at once
  and the rest as it comes, and its words are the line's (`heard_by: nova`). Nothing is read
  again. With no words from Nova within 2.5 s of the line's end, Parakeet's answer.
- **A sound that cut an answer and in which Parakeet found no word,** as Nova could not be opened for it, is told
  with `words_unknown`: Parakeet misses a faint "stop", so the answer is not taken up again over it.
- **A sound the stop model took for a stop before any line had begun** cuts the lamp's voice first and becomes the next
  line after it (`TurnDetector::begin_held`). That line was said over the lamp's voice, though it is silent by then, and
  its Start says so (`over_the_lamps_voice`, with how much was heard): with no word in it, the answer goes on.
- **A Parakeet line that is answered and was not taken over was called only once it was over.** Before it is answered, Nova reads its kept sound again, whole, and the mind is asked
  with Nova's words. The re-read waits at most 2.5 s. If it hears nothing, or Nova is down or
  late, Parakeet's words answer, so the line is never held up or dropped. It is read in one
  request, on the relay's route for recorded sound (`net/stt_upload.rs`): 0.5 s for a line of 3 s
  and 0.9 s for one of 12 s (hear-m2, 25 Dec), where the live socket took 10.3 s. Its connection is
  opened as a line begins, like the speech's, and no sound goes on it before the line is called:
  a new one costs 0.15 s in the middle and 0.5 s in the slowest tenth (32 each, from a Mac). The journal says
  `re-read by nova: N words in T ms`, never the words.
- **A line the stream takes as for the lamp** (`for_me`) is taken so after its turn here is over.
  Its sound is kept until it is settled for good: read again then if it is the lamp's, and let go
  if it is nobody's, or as the camera or the microphone is closed. The mind waits for that reading as
  for any other. When it was made whole and found no words, the mind is told so (`none_heard`, contract
  0.232), and that line is not answered: a click that Parakeet wrote as "Yeah" is nobody's.
- **A call no words came of** (its name, a touch), whichever model heard it, is read again too. Words
  found so are the line's: "Hey Lamp." is then only the name, as ever. With none again, the mind is
  asked with none, and told so (contract 0.198): it asks for them again, or stays quiet. The voice no
  longer takes such a call for the name alone, split or not; the setup's practice call and one in the
  night's sleep are as before.
- **One model down** (rows 10 and 11): a line whose model won't open is heard by the other.
  Nova down, a conversation's line is Parakeet's, and its re-read failing too, Parakeet's words
  answer; Parakeet down, a line is Nova's from its start. Nothing waits on the model missing,
  and the journal says `<model> could not open: <other> hears it`.
- **What it says:** each final `hearing/line` names the model that heard it from its start,
  `sound.heard_by`, `nova` or `parakeet` (after a fallback, the one that did).
- **A tap and a typed line:** a line a tap calls began as Parakeet's, and Nova takes it over; the line after a typed one follows the lamp's words, so it is Nova's.
- **When each model is open** (`voice/stt`): one message as it opens and one as it closes, with
  the line's `request`. A re-read's say when its sound began (`from_us`), how long it took
  (`took_ms`) and whether its words are the ones answered (`used`).
