# Reading a thought record

`pai-thought` parses a complete model reply before releasing any actions. The
nine answer labels are `seeing`, `listening`, `the people`, `the mood`,
`awareness`, `thought`, `habits`, `action selection` and `learning`. An
omitted answer stays empty. At least one answer label is required. The parser
allows unlabelled introductory prose, a fenced record, numbering, bullets,
bold labels and differences in case. It preserves punctuation in the answers.

Only the final `actions` section can request work. An absent or empty section,
`actions: nothing`, `actions: none` and `actions: []` all mean rest. Otherwise
each line gives `- kind: what`, optionally followed by a JSON object. The first
action can share the header line. The seven kinds are `body`, `light`,
`skill`, `talk`, `task`, `note` and `intention`. Each step permits eight
actions total and at most one each for body, light and talk. A `talk` action gives
the intent. `pai-mind` chooses the words. A `voice` action invalidates the record.

The input limit is 32 KiB. Each answer and action text fits in 480 UTF-8
bytes. Long answers are clipped at a character boundary. Oversized actions are refused. An argument object has up to eight code keys and takes at most 1,024
bytes in compact JSON. Unknown kinds, duplicate answers, conflicting rest and
action lines, malformed arguments or exceeded limits refuse the whole record.
The journal gets a fixed reason without the model's words.

The synthetic trial 3 replies exercise the answers only. Even when `action
selection` describes a move or quotes speech, it produces no action.
