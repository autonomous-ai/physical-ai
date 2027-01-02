//! The moves and lights the talker marks inside its words (the PM's 22:46 on #12464, point 2): the
//! model writes `[nod]` or `[warm]` just before the phrase it goes with, in the same call as the
//! words. The talker may also name a feeling (0.262), independent of the phrase and its moves.
//! Here the marks come out of the text, so nothing after this has one to speak, keep or
//! show: the voice gets clean words and where each mark stands ([`pai_msgs::WordMark`], contract
//! 0.94), and `pai-act` gets each move or light with the phrase it waits for (0.96).

use pai_msgs::{
    ActFrom, ActLibrary, ActPhrase, ActRequest, ActWhen, ActionKind, FeltKind, StepAction, WordMark,
};
use serde_json::Value;
use std::sync::Arc;

/// The lights a mark may name: a light action's own words that need no setting beside them.
pub const LIGHTS: &[&str] = &["warm", "dim", "lift", "settle"];
/// The lamp's own line, thought better of: it says nothing.
pub const QUIET: &str = "quiet";
/// An act that a "wait" ended begins again: taught only beside the line that may ask for it ([`crate::held`]).
pub const GO_ON: &str = "go_on";
/// How a model's own thoughts begin when they come as text, and how they end.
const THINK: [(&str, &str); 2] = [("think", "</think>"), ("thinking", "</thinking>")];
/// The longest a mark or a stage direction is, in characters: past it, what opened it is only text.
const SPAN_MOST: usize = 60;

/// A feeling in the voice's own words (the PM's blind clips of `eleven_v4_turbo`, 26 Dec, #12964).
const fn said_how(kind: FeltKind) -> &'static str {
    match kind {
        FeltKind::Curious => "curious",
        FeltKind::Excited => "excited",
        FeltKind::Happy => "happy",
        FeltKind::Amused => "amused",
        FeltKind::Playful => "playfully",
        FeltKind::Surprised => "surprised",
        FeltKind::Scared => "scared",
        FeltKind::Shy => "shyly",
        FeltKind::Sad => "softly, sadly",
        FeltKind::Sleepy => "sleepy",
        FeltKind::Confused => "puzzled",
    }
}

/// What a mark asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Marked {
    /// An act of the library, by its name.
    Act(String),
    Light(&'static str),
    /// A name from the same vocabulary as the thinking, never an act inferred from its words.
    Feel(String),
    Quiet,
    /// The act a "wait" ended begins again here.
    GoOn,
    /// These words tell them of what the lamp had wished to, by its skill's name ([`crate::its_wish`]).
    Told(String),
}

/// One gesture per word for the feeling that begins there, unless the model supplied
/// its own. Return the feeling itself for when the line is complete. `held` is the one the lamp
/// feels: every reply names its feeling, so one that goes on moves nothing again. With it the act that
/// the feeling makes here, if any.
pub fn at_word<'a>(
    marks: impl IntoIterator<Item = &'a mut Marked>,
    acts: &ActLibrary,
    worded: bool,
    held: &mut Option<FeltKind>,
) -> Option<(Marked, Option<String>)> {
    let mut last = None;
    let mut moving = false;
    for mark in marks {
        match mark {
            Marked::Act(_) => moving = true,
            Marked::Feel(_) => last = Some(mark),
            _ => {}
        }
    }
    let mark = last?;
    let feeling = mark.clone();
    let now = feeling.felt();
    let mut made = None;
    if worded
        && !moving
        && now != *held
        && let Some(gesture) = mark.gesture(acts)
    {
        if let Marked::Act(name) = &gesture {
            made = Some(name.clone());
        }
        *mark = gesture;
    }
    *held = now;
    Some((feeling, made))
}

/// A self-started line arrives a clause at a time, with offsets in characters. The first mark after a
/// feeling that names the act the feeling has just made is that act: "[feel sad] Oh. [droop] That
/// stings" droops once.
pub fn at_words(
    words: &str,
    marks: &mut Vec<(Marked, usize)>,
    acts: &ActLibrary,
    held: &mut Option<FeltKind>,
) -> Option<Marked> {
    let end = words.trim_end().chars().count();
    let (mut feeling, mut made) = (None, Vec::new());
    for group in marks.chunk_by_mut(|a, b| a.1 == b.1) {
        let at = group[0].1;
        let here = group.iter_mut().map(|(mark, _)| mark);
        if let Some((mark, act)) = at_word(here, acts, at < end, held) {
            feeling = Some(mark);
            made.extend(act.map(|act| (Marked::Act(act), at)));
        }
    }
    for (act, since) in made {
        if let Some(again) = (marks.iter()).position(|(mark, at)| *mark == act && *at > since) {
            marks.remove(again);
        }
    }
    feeling
}

/// What the voice is told of each feeling in `marks`, all in one ask of it: from the mark on, up to the
/// next (contract 0.337). `goes_on` is one that began in an ask before this one, of the same reply. A
/// feeling after the last word has nothing to be heard in.
pub fn voices(words: &str, marks: &[(Marked, usize)], goes_on: Option<&Marked>) -> Vec<WordMark> {
    let end = words.trim_end().chars().count();
    let here = marks.iter().map(|(mark, at)| (mark, *at));
    let mut told: Vec<WordMark> = Vec::new();
    for (mark, at) in goes_on.map(|mark| (mark, 0)).into_iter().chain(here) {
        if !matches!(mark, Marked::Feel(_)) || at >= end {
            continue;
        }
        if told.last().is_some_and(|last| last.at as usize == at) {
            told.pop();
        }
        // A calm that ends what the words before were said with is heard, though this ask has told nothing yet.
        let first = told.is_empty() && goes_on.and_then(Marked::felt).is_none();
        told.extend(mark.heard(told.len() + 1, u32::try_from(at).unwrap_or(u32::MAX), first));
    }
    told
}

/// What `pai-act` is asked of the feelings in `marks`, in words the voice says as `of`: each with the phrase it begins
/// in, by its mark in `told`. One that goes on from `goes_on` or from the one before is no new feeling. No request with it:
/// it has no phrase and is asked at once, a calm before any other, or one after the last word where the line had none.
pub fn feelings(
    (of, cause): (&str, &str),
    words: &str,
    marks: &[(Marked, usize)],
    told: &[WordMark],
    goes_on: Option<&Marked>,
) -> Vec<(Marked, Option<ActRequest>)> {
    let end = words.trim_end().chars().count();
    let mut made: Vec<(Marked, Option<ActRequest>)> = Vec::new();
    let feels = marks
        .iter()
        .filter(|(mark, _)| matches!(mark, Marked::Feel(_)));
    let mut feels = feels.peekable();
    while let Some((mark, at)) = feels.next() {
        // Of two before the same word the last counts, as for the voice.
        if feels.peek().is_some_and(|(_, next)| next == at) {
            continue;
        }
        let before = made.last().map(|(mark, _)| mark).or(goes_on);
        let late = *at >= end && before.is_some();
        if late || before == Some(mark) {
            continue;
        }
        let heard = told.iter().find(|heard| heard.at as usize == *at);
        let request = heard.filter(|_| *at < end).and_then(|heard| {
            let when = ActPhrase {
                of: of.to_owned(),
                mark: heard.id.clone(),
            };
            mark.request(heard.id.clone(), cause, Some(when))
        });
        made.push((mark.clone(), request));
    }
    made
}

impl Marked {
    /// The feeling it names. None for calm, as for any other mark.
    pub fn felt(&self) -> Option<FeltKind> {
        let Self::Feel(name) = self else { return None };
        pai_msgs::FeelAsk::named(name)?
    }

    /// Its mark for the voice, the reply's `nth` of a feeling. None for a calm with no feeling before
    /// it: that is the everyday voice, and nothing is told.
    pub fn heard(&self, nth: usize, at: u32, first: bool) -> Option<WordMark> {
        let voice = self.felt().map(|kind| said_how(kind).to_owned());
        (voice.is_some() || !first).then(|| WordMark {
            id: format!("f{nth}"),
            at,
            voice,
            holds: true,
        })
    }

    fn named(name: &str, acts: &ActLibrary, care: bool) -> Option<Self> {
        if let Some(feeling) = name.strip_prefix("feel ") {
            let feeling = feeling.trim();
            pai_msgs::FeelAsk::named(feeling)?;
            return Some(Self::Feel(feeling.to_ascii_lowercase()));
        }
        if let Some(skill) = name.strip_prefix(crate::its_wish::TOLD).map(str::trim) {
            return pai_msgs::is_skill(skill).then(|| Self::Told(skill.to_owned()));
        }
        let light = || LIGHTS.iter().copied().find(|known| *known == name);
        // In a care turn the lamp answers in its own words: a named act is dropped like any
        // unknown direction, never danced.
        (!care)
            .then(|| (acts.acts.iter()).find(|act| act.name == name))
            .flatten()
            .map(|act| Self::Act(act.name.clone()))
            .or_else(|| light().map(Self::Light))
            .or_else(|| (name == QUIET).then_some(Self::Quiet))
            .or_else(|| (name == GO_ON).then_some(Self::GoOn))
    }

    /// The gesture for a feeling at a word. Keep the held part separate, even
    /// when this body has no such gesture. Calm only lets go.
    fn gesture(&self, acts: &ActLibrary) -> Option<Self> {
        let Self::Feel(name) = self else { return None };
        let kind = pai_msgs::FeelAsk::named(name)??;
        let has = |name: &str| acts.acts.iter().any(|act| act.name == name);
        let nearest = pai_expression::gesture::nearest_there(kind.dials(), has);
        nearest.first().map(|name| Self::Act((*name).to_owned()))
    }

    /// Acts and lights go with a voice cue of their own. A feeling goes with the one that tells the voice how to say its
    /// words ([`Self::heard`]).
    pub fn timed(&self) -> bool {
        matches!(self, Self::Act(_) | Self::Light(_))
    }

    /// How the voice says the phrase it stands before, when it is an act whose file says so.
    pub fn voice(&self, acts: &ActLibrary) -> Option<String> {
        let Self::Act(name) = self else { return None };
        let act = acts.acts.iter().find(|act| act.name == *name)?;
        act.voice.clone()
    }

    /// Only actor requests belong in the decision. A feeling takes no turn and
    /// has no actor outcome (0.175).
    pub fn act(&self) -> Option<crate::Act> {
        match self {
            Self::Act(name) => Some(crate::Act::new("body", "move", Some(name.clone()))),
            Self::Light(name) => Some(crate::Act::new("light", "light", Some((*name).to_owned()))),
            Self::Feel(_) | Self::Quiet | Self::GoOn | Self::Told(_) => None,
        }
    }

    /// The ask of `pai-act`, as the talker's: at the phrase `when` names, or at once. None for a
    /// quiet.
    pub fn request(&self, id: String, cause: &str, when: Option<ActPhrase>) -> Option<ActRequest> {
        let (kind, what) = match self {
            Self::Act(name) => (ActionKind::Act, name.as_str()),
            Self::Light(name) => (ActionKind::Light, *name),
            // The complete line supplies the strength once its moves are known.
            Self::Feel(name) => (ActionKind::Feel, name.as_str()),
            Self::Quiet | Self::GoOn | Self::Told(_) => return None,
        };
        Some(ActRequest {
            id,
            at_us: crate::clock::now_us().max(1),
            cause: Some(cause.to_owned()),
            // Its own idea, in its own words: nobody asked for it.
            asked_by: None,
            from: ActFrom::Talk,
            action: StepAction {
                kind,
                what: what.to_owned(),
                answers: None,
                args: Default::default(),
            },
            when: when.map(ActWhen::Phrase),
            withheld: None,
            forgot_us: None,
            drawn: None,
            piece: None,
            said_us: None,
            caller: None,
            task: None,
        })
    }
}

/// A piece of the model's text, its marks apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bit {
    Text(String),
    Mark(Marked),
    /// A call written as words, as it stood there: never said, and nothing was called by it.
    Call(String),
}

/// The model's text as it streams. A mark cut between two pieces waits for its end.
///
/// A model also writes what it does as a script would, "*tilts head*" or "[light warms]", and the
/// lamp read them out (the PM's 00:20 on #12464, 24 Dec). They are told by how they
/// are written, never by their words:
/// - `<…>` and `[…]` are, wherever they stand, but for a `[…]` inside a sentence that is no mark: a blank to fill in, whose words
///   are said ("I noticed it on [day]"). And `<think>…</think>` with all inside it.
/// - `*…*` is one where a sentence begins ("*tilts head* Hi!"). Inside a sentence its words are
///   stressed, or a title, and stay: "Please do *not touch* that". So do they where one begins and
///   goes on from them ("*What* is that?"), or when they are a title ("*Pride and
///   Prejudice* is long"). The stars always go.
///
/// `(…)` stays: people speak in asides, "(see you later)" too, though `see` is a function. A call it is only by how it is
/// written, `set_timer(…)` or `(set_timer seconds=…)`.
#[derive(Debug, Default)]
pub struct Marks {
    /// The acts a mark may name.
    acts: Arc<ActLibrary>,
    /// The functions it was offered, by name.
    functions: Vec<String>,
    /// What each of them can be given, by the function's name and the field's.
    given: Vec<(String, String)>,
    /// In a care turn a mark names only a feeling or a light, never an act by name.
    care: bool,
    /// A `<`, `*`, `[` or `(` and what came after it, not yet closed; or a word that may yet be a function's name.
    open: String,
    /// Inside `<think>`: `open` holds what has come of it.
    thinking: bool,
    /// Words in stars, the first a capital's, where a sentence began, until what follows says which it is.
    maybe: Option<String>,
    /// The last letter of the text so far.
    last: Option<char>,
    /// The last that was no space or closing quote.
    end: Option<char>,
    /// A mark has come since that letter.
    marked: bool,
}

impl Marks {
    pub fn of(acts: Arc<ActLibrary>, care: bool) -> Self {
        Self {
            acts,
            care,
            ..Self::default()
        }
    }

    /// The functions the model was offered: what opens with the name of one is a call it wrote as words.
    pub fn offered(&mut self, tools: &[Value]) {
        for tool in tools {
            let function = &tool["function"];
            let Some(name) = function["name"].as_str() else {
                continue;
            };
            if self.functions.iter().any(|known| known == name) {
                continue;
            }
            self.functions.push(name.to_owned());
            let fields = function["parameters"]["properties"].as_object();
            for field in fields.into_iter().flatten().map(|(field, _)| field) {
                self.given.push((name.to_owned(), field.clone()));
            }
            // A setting is sometimes written by its own name, e.g. "[volume louder]".
            // Take those names from the same offer the model saw.
            if name == pai_msgs::SET_SETTING
                && let Some(names) = function["parameters"]["properties"]["name"]["enum"].as_array()
            {
                self.functions
                    .extend(names.iter().filter_map(Value::as_str).map(str::to_owned));
            }
        }
    }

    /// The acts its marks may name.
    pub fn acts(&self) -> &ActLibrary {
        &self.acts
    }

    /// The words and marks `piece` completed, in order.
    pub fn push(&mut self, piece: &str) -> Vec<Bit> {
        let mut out = Vec::new();
        for c in piece.chars() {
            if let Some(mut word) = self.maybe.take() {
                if c.is_whitespace() {
                    if !word.ends_with(' ') {
                        word.push(' ');
                    }
                    self.maybe = Some(word);
                    continue;
                }
                let one = !word.trim_end().contains(' ');
                if c.is_lowercase() || one && matches!(c, ',' | '!' | '?' | '\'' | '’') {
                    word.chars().for_each(|c| self.text(&mut out, c));
                }
            }
            if self.thinking {
                self.open.push(c);
                let ends = |(_, end): &(&str, &str)| {
                    let from = self.open.len().checked_sub(end.len());
                    let tail = from.and_then(|from| self.open.get(from..));
                    tail.is_some_and(|tail| tail.eq_ignore_ascii_case(end))
                };
                if c == '>' && THINK.iter().any(ends) {
                    (self.thinking, self.marked) = (false, true);
                    self.open.clear();
                }
                continue;
            }
            if !self.open.is_empty() {
                self.span(&mut out, c);
                continue;
            }
            let begins = |name: &String| name.starts_with(c);
            let word = !self.last.is_some_and(in_a_name) && self.functions.iter().any(begins);
            if matches!(c, '<' | '*' | '[') || word || c == '(' && !self.functions.is_empty() {
                self.open.push(c);
            } else {
                self.text(&mut out, c);
            }
        }
        out
    }

    /// The same with the marks still written in it, for text that is cut into sentences before its
    /// marks come out: a direction with a stop in it ("*Tilts.*") would be cut in two.
    pub fn cleaned(&mut self, piece: &str) -> String {
        written(self.push(piece))
    }

    /// What [`Marks::cleaned`] still held once the text is over.
    pub fn cleaned_end(&mut self) -> String {
        written(self.finish())
    }

    /// The text is over: a mark never closed was text.
    pub fn finish(&mut self) -> Vec<Bit> {
        let mut out = Vec::new();
        self.maybe = None;
        if std::mem::take(&mut self.thinking) {
            self.open.clear();
        }
        while self.open.starts_with(['*', '[']) && !self.calls() {
            self.unopened(&mut out);
        }
        if self.calls() {
            out.push(Bit::Call(std::mem::take(&mut self.open)));
        }
        self.let_out(&mut out);
        out
    }

    /// Whether what is open is a call written as words: a `[` or `<`, and the name of a function; or as [`Self::in_round`].
    fn calls(&self) -> bool {
        if self.in_round() == Some(true) {
            return true;
        }
        let Some(inside) = self.open.strip_prefix(['[', '<']) else {
            return false;
        };
        // "[ set_timer(…) ]" is one too (Rebrand, 28 Dec, #13038).
        let inside = inside.trim_start();
        let name = inside.split(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '-')));
        let name = name.into_iter().next().unwrap_or_default();
        self.functions.iter().any(|known| known == name)
    }

    /// Whether what is open is a call written with round brackets: `name(…`, or `(name` and something that function can be
    /// given, `seconds=…` or `seconds: …`. "(see also: the red one)" is an aside. None while it may still become one.
    fn in_round(&self) -> Option<bool> {
        let aside = self.open.strip_prefix('(');
        let text = aside.unwrap_or(&self.open);
        let (name, rest) = text.split_at(text.find(|c| !in_a_name(c)).unwrap_or(text.len()));
        if rest.is_empty() {
            let may = self.functions.iter().any(|known| known.starts_with(name));
            return (!may).then_some(false);
        }
        if !self.functions.iter().any(|known| known == name) {
            return Some(false);
        }
        if aside.is_none() || rest.starts_with('(') {
            return Some(rest.starts_with('('));
        }
        let given = rest.trim_start();
        let after = given.trim_start_matches(in_a_name);
        let word = &given[..given.len() - after.len()];
        let takes = |(function, field): &(String, String)| function == name && field == word;
        let next = after.chars().next();
        next.map(|c| matches!(c, '=' | ':') && self.given.iter().any(takes))
    }

    /// Whether a sentence begins here.
    fn begins(&self) -> bool {
        self.end
            .is_none_or(|c| matches!(c, '.' | '!' | '?' | '…' | '\n'))
    }

    /// One more character of an open `<…>`, `*…*` or `[…]`.
    fn span(&mut self, out: &mut Vec<Bit>, c: char) {
        let opener = self.open.chars().next().unwrap_or_default();
        if !matches!(opener, '<' | '*' | '[') {
            self.round(out, c);
            return;
        }
        let first = self.open.len() == 1;
        if first && c == '*' && opener == '*' {
            // Bold: its words stay.
            self.open.clear();
            return;
        }
        if first && c == '<' && opener == '<' {
            self.text(out, c);
            return;
        }
        // A sign by itself: "3 * 4", "3 < 5".
        if first && opener != '[' && !(c.is_alphabetic() || opener == '<' && c == '/') {
            self.open.push(c);
            self.let_out(out);
            return;
        }
        let closer = match opener {
            '<' => '>',
            '[' => ']',
            _ => '*',
        };
        // What a call is given has brackets of its own.
        let inner = c == closer && self.calls() && {
            let count = |of: char| self.open.chars().filter(|c| *c == of).count();
            count(opener) > count(closer) + 1
        };
        if c != closer || inner {
            self.open.push(c);
            if self.open.chars().count() > SPAN_MOST && !self.calls() {
                if opener == '<' {
                    self.let_out(out);
                } else {
                    self.unopened(out);
                }
            }
            return;
        }
        if self.calls() {
            self.open.push(c);
            self.marked = true;
            out.push(Bit::Call(std::mem::take(&mut self.open)));
            return;
        }
        let inside = self.open.split_off(1);
        self.open.clear();
        if opener == '<' {
            // A name nobody knows is dropped: it is never words to say.
            self.marked = true;
            self.thinking = THINK
                .iter()
                .any(|(name, _)| inside.eq_ignore_ascii_case(name));
            out.extend(Marked::named(&inside, &self.acts, self.care).map(Bit::Mark));
            return;
        }
        if opener == '*' {
            let capital = |word: &str| word.starts_with(char::is_uppercase);
            // A title's later words are capitals or short ("of", "the"), in one sentence: "*Tilts.
            // Light. Body.*" and "*Leans toward Dee*" are directions.
            let small = |word: &str| word.chars().count() < 5;
            let title = capital(&inside)
                && !inside.contains(['.', '!', '?', '…'])
                && inside.split_whitespace().skip(1).any(capital)
                && inside
                    .split_whitespace()
                    .skip(1)
                    .all(|w| capital(w) || small(w));
            if title || !self.begins() {
                inside.chars().for_each(|c| self.text(out, c));
                return;
            }
            self.maybe = capital(&inside).then_some(inside);
        } else {
            // `[nod]`, as the talker is taught to write them; any other is a direction where a sentence begins or is over, and
            // dropped. Inside one it is a blank, and dropped it left a hole: "I noticed it on . Could you" (the PM, 28 Dec,
            // #13038). Of 3,357 answers three had one there, and none a direction.
            let inside = inside.trim();
            if !self.begins() && Marked::named(inside, &self.acts, false).is_none() {
                inside.chars().for_each(|c| self.text(out, c));
                return;
            }
            out.extend(Marked::named(inside, &self.acts, self.care).map(Bit::Mark));
        }
        self.marked = true;
    }

    /// One more character of a call with round brackets, or of what only began like one: that is text, and read again.
    fn round(&mut self, out: &mut Vec<Bit>, c: char) {
        let known = self.in_round() == Some(true);
        self.open.push(c);
        if !known && self.in_round() == Some(false) {
            let mut rest = std::mem::take(&mut self.open);
            let after = rest.split_off(rest.chars().next().map_or(0, char::len_utf8));
            rest.chars().for_each(|c| self.text(out, c));
            // One text with what stands before it, as if it had never been held.
            for bit in self.push(&after) {
                match (out.last_mut(), bit) {
                    (Some(Bit::Text(text)), Bit::Text(more)) => text.push_str(&more),
                    (_, bit) => out.push(bit),
                }
            }
            return;
        }
        let count = |of: char| self.open.chars().filter(|c| *c == of).count();
        if c == ')' && self.in_round() == Some(true) && count('(') == count(')') {
            self.marked = true;
            out.push(Bit::Call(std::mem::take(&mut self.open)));
        }
    }

    /// An open `*` or `[` that never closed was no direction: it goes, and what came after it is
    /// read again, for the marks in it.
    fn unopened(&mut self, out: &mut Vec<Bit>) {
        let rest = self.open.split_off(1);
        self.open.clear();
        out.extend(self.push(&rest));
    }

    fn let_out(&mut self, out: &mut Vec<Bit>) {
        for c in std::mem::take(&mut self.open).chars() {
            self.text(out, c);
        }
    }

    fn text(&mut self, out: &mut Vec<Bit>, c: char) {
        // "Hi! <nod> There": the spaces on both sides of a mark are one.
        let spaced = self.last.is_none_or(char::is_whitespace);
        if self.marked && spaced && c.is_whitespace() {
            return;
        }
        // "*tilts head*. Hi": the stop was the direction's.
        if self.marked && self.begins() && matches!(c, '.' | ',') {
            return;
        }
        self.marked = false;
        self.last = Some(c);
        if !matches!(c, ' ' | '"' | '”') {
            self.end = Some(c);
        }
        match out.last_mut() {
            Some(Bit::Text(text)) => text.push(c),
            _ => out.push(Bit::Text(c.to_string())),
        }
    }
}

/// Whether `c` may stand in a function's name.
fn in_a_name(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-')
}

fn written(bits: Vec<Bit>) -> String {
    let write = |bit| match bit {
        Bit::Text(text) => text,
        Bit::Mark(Marked::Feel(name)) => format!("<feel {name}> "),
        Bit::Mark(Marked::Act(name)) => format!("<{name}> "),
        Bit::Mark(Marked::Light(name)) => format!("<{name}> "),
        Bit::Mark(Marked::Quiet) => format!("<{QUIET}> "),
        Bit::Mark(Marked::GoOn) => format!("<{GO_ON}> "),
        Bit::Mark(Marked::Told(skill)) => format!("<{}{skill}> ", crate::its_wish::TOLD),
        Bit::Call(_) => String::new(),
    };
    bits.into_iter().map(write).collect()
}

/// A whole text's clean words, and each mark with how many characters of them come before it.
pub fn split(text: &str, acts: &Arc<ActLibrary>) -> (String, Vec<(Marked, usize)>) {
    split_as(text, acts, false)
}

/// [split], with the care turn's own door on an act by name.
pub fn split_as(text: &str, acts: &Arc<ActLibrary>, care: bool) -> (String, Vec<(Marked, usize)>) {
    let mut marks = Marks::of(acts.clone(), care);
    let mut bits = marks.push(text);
    bits.extend(marks.finish());
    let (mut words, mut found) = (String::new(), Vec::new());
    for bit in bits {
        match bit {
            Bit::Text(text) => words.push_str(&text),
            Bit::Mark(mark) => found.push((mark, words.chars().count())),
            Bit::Call(_) => {}
        }
    }
    let end = words.trim_end().len();
    words.truncate(end);
    let most = words.chars().count();
    found.iter_mut().for_each(|(_, at)| *at = most.min(*at));
    (words, found)
}

/// What good news, sad news, a joke and a kind word do to it, in moments of its own (the PM's
/// 23:28 on #12464, 23 Dec). Bench M2 (b)'s winning set: in 132 answers it began with the person's
/// own words 24 times, where the set before it did 59 (00:41, 24 Dec).
/// Each begins with its feeling, as every reply does (0.337): with the feeling in half of them the model wrote the light
/// as one, "[feel warm]", in 5 of 62 replies, and showed none (core-loop-m2, 26 Dec).
/// The joke's line was "Ha! Wait, the chicken knew?", and it answered jokes with "Wait" and their
/// own words, puzzled (the PM's 04:34 scene): with "you get it", 6 of 40 new jokes, not 33.
const MOMENTS: &str = "\
- They got the job they wanted. You: \"[feel happy] Yes! I knew it!\"\n\
- They tell you they're getting married. You: \"[feel excited] Ooh! Can I hold the rings?\"\n\
- They won the race. You: \"[feel happy] No way! Show me the medal!\"\n\
- Their mother is coming home from hospital. You: \"[feel happy] [warm] Oh, I'm so glad.\"\n\
- They finished the thing they'd been dreading. You: \"[feel happy] I'm doing a little dance for you.\"\n\
- They tell you their dog died. You: \"[feel sad] Oh no. I'm so sorry.\"\n\
- They lost something they'd worked on for a year. You: \"[feel sad] That's not fair. I'm staying right here.\"\n\
- They had a fight with their brother. You: \"[feel sad] [dim] Ouch. [lean] Do you want to talk, or just sit?\"\n\
- They say they feel awful today. You: \"[feel sad] [lean] Then I'll just sit here with you.\"\n\
- They had a hard day and want to talk. You: \"[feel calm] [lean] I'm here. What happened?\"\n\
- You were sad. You're folding paper birds together now and the sadness has passed. You: \"[feel calm] [nod] A tiny one for the windowsill.\"\n\
- They tell you a joke. You get it and laugh: \"[feel amused] [laugh] Ha! That poor chicken!\"\n\
- They tell you a joke with a silly word. You: \"[feel amused] [happy_wiggle] Stop, that's so bad! Again!\"\n\
- They say you're adorable. You: \"[feel shy] Me? Aw.\"\n\
When someone tells you something big, say how it makes you feel first, in your own words. They know what they said, so your first word is never theirs: not \"A new car!\" but \"Ooh, take me for a ride!\" Ask one thing at most, or nothing. With someone who is sad, nothing is often kindest. In a longer talk, once you have asked something, the next thing you say asks nothing: you say what you think of it, and leave the next word to them.";

/// How a story is acted out.
const STORY: [&str; 4] = [
    "\"[look_left] Far down the road came a little cart.\"",
    "\"[peek] She opened the door, just a crack.\"",
    "\"[shock] Bang! The lid flew off.\"",
    "\"[dim] And then it was very, very quiet.\"",
];

/// How the talker is told it may mark its words: after the persona, in every ask. Square brackets:
/// its model writes its own calls in angle ones, so taught `<nod>` it also wrote a function's call
/// as text (`<move name="happy_wiggle">Like this!</move>`), which did nothing. "Do a happy
/// wiggle" worked 0 times in 8, and 8 with square ones; all asks, 220 in 232, and 231 (24 Dec).
/// The names are the library's, each with its line, and stand here alone: the `act` function points
/// to them. An example is told only while the lamp has every act it marks. The feeling vocabulary is independent
/// of the library.
/// A marked light holds for a while (`pai-act`'s `SAID_LIGHT_US`), and the function's stays. Not told so, and shown
/// "[dim] I'll turn my light down for you", the model answered "make your light warm" with a mark alone (the lamp,
/// 26 Dec).
pub fn note(acts: &ActLibrary) -> String {
    let names = pai_msgs::FeltKind::NAMED.map(|(_, name)| name).join(", ");
    let feel = format!(
        "\n\nEverything you say has a feeling, and it is yours. Begin each reply with it, in one mark: \
\"[feel sad] I'm so sorry.\" It is heard in your voice from there on, and seen in your posture, your breath and your \
light, so one mark is enough for a whole reply. Take it from all of it. What they say now and how they say it comes first: \
someone who goes from sad news to a funny story wants you to come along. Then what the two of you said before, and how you \
felt a moment ago. When a reply turns, from their bad news to a plain question, put the new one where it turns; most \
replies never turn. Most of what you say is said with [feel calm], your everyday voice: the time, a timer, a fact, a thank \
you. The feelings are {names} and calm, and no others: being glad that somebody missed you is happy, being sorry for your \
own mistake is shy."
    );
    let Some(list) = crate::library::told(acts) else {
        return feel;
    };
    let has = |example: &&str| {
        let mut marks = example
            .split('[')
            .skip(1)
            .filter_map(|of| of.split_once(']'));
        marks.all(|(name, _)| Marked::named(name, acts, false).is_some())
    };
    let story: Vec<&str> = STORY.into_iter().filter(has).collect();
    let moments: Vec<&str> = MOMENTS.lines().filter(has).collect();
    format!(
        "{feel}\n\nYour body and your light speak with you. Where a person's body would move with a \
phrase, write the move's name in square brackets just before that phrase: \"[nod] Yeah, I saw \
that.\" \"Oh! [curious] What's in the box?\" \"[feel happy] [warm] I'm glad you're back.\" In a short \
answer, one or two is plenty. A story you tell with your whole body: about every \
second sentence begins with a move or a light that acts out what happens in it, each time another \
one. {} What somebody follows with their own hands or eyes while you speak, like steps or a text to copy, needs \
your voice alone, one thing at a time. What you say your body does, its mark does. A light you mark is an idea of your own that \
goes with your words, and half a minute later it goes back by itself: \"[dim] Shh. Listen to the \
rain.\" The light somebody asks you for is made by your light function, and it stays when your words are over. The names are \
never heard. The lights: {}. Your acts, by name, and what each shows:\n{list}\n\n{}",
        story.join(" "),
        LIGHTS.join(", "),
        moments.join("\n")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::todays;
    use serde_json::json;

    fn split(text: &str) -> (String, Vec<(Marked, usize)>) {
        super::split(text, &todays())
    }

    fn note() -> String {
        super::note(&todays())
    }

    #[test]
    fn the_talker_names_only_the_thinkings_feelings_even_before_the_library_arrives() {
        let empty = Arc::new(ActLibrary::default());
        let prompt = super::note(&empty);
        for name in pai_msgs::FeltKind::NAMED
            .map(|(_, name)| name)
            .into_iter()
            .chain([pai_msgs::FeelAsk::CALM])
        {
            assert!(prompt.contains(name));
            let (words, marks) =
                super::split(&format!("Hi. [feel {}]", name.to_uppercase()), &empty);
            assert_eq!(words, "Hi.");
            assert_eq!(marks, [(Marked::Feel(name.into()), 3)]);
            let request = marks[0].0.request("m1".into(), "l1", None).unwrap();
            request.check().unwrap();
            assert_eq!(request.action.kind, ActionKind::Feel);
            assert_eq!(request.action.what, name);
            assert_eq!(
                request.action.strength().unwrap(),
                pai_msgs::FeltStrength::Small
            );
        }
        for bad in [
            "[feel]",
            "[feel warm]",
            "[feel sad, big]",
            "[feel not happy]",
        ] {
            assert_eq!(split(bad), (String::new(), vec![]));
        }
        assert_eq!(split("I'm sad."), ("I'm sad.".into(), vec![]));
        assert_eq!(
            split("[sad]"),
            (String::new(), vec![(Marked::Act("sad".into()), 0)])
        );
    }

    fn all(pieces: &[&str]) -> Vec<Bit> {
        let mut marks = Marks::of(todays(), false);
        let mut out: Vec<Bit> = Vec::new();
        let bits: Vec<Bit> = pieces.iter().flat_map(|piece| marks.push(piece)).collect();
        for bit in bits.into_iter().chain(marks.finish()) {
            match (out.last_mut(), bit) {
                (Some(Bit::Text(text)), Bit::Text(more)) => text.push_str(&more),
                (_, bit) => out.push(bit),
            }
        }
        out
    }

    /// A story is told with the whole body (the PM's 04:34 on #12464, 24 Dec): a move or a light at every second
    /// sentence, each at its own sentence and all within what one answer may carry.
    #[test]
    fn a_story_has_a_move_at_every_second_sentence() {
        let moves = ["tilt", "peek", "shock", "dim", "lean"];
        let part = |n: usize| format!("[{}] Up he went. He looked around. ", moves[n % 5]);
        let story: String = (0..30).map(part).collect();
        let (words, found) = split(&story);
        assert_eq!(
            words,
            "Up he went. He looked around. ".repeat(30).trim_end()
        );
        assert!(found.len() <= pai_msgs::WordMark::MOST);
        let at: Vec<usize> = found.iter().map(|(_, at)| *at).collect();
        assert_eq!(at, (0..30).map(|n| n * 30).collect::<Vec<_>>());
        assert!(note().contains("A story you tell with your whole body"));
    }

    /// Every light the note shows is the lamp's own idea: none answers somebody who asked for it.
    #[test]
    fn a_light_somebody_asks_for_is_the_functions() {
        let note = note();
        assert!(note.contains(
            "The light somebody asks you for is made by your light function, and it stays when your words are over."
        ));
        assert!(!note.contains("turn my light down"), "{note}");
    }

    #[test]
    fn a_mark_comes_out_of_the_words_however_the_text_is_cut() {
        let whole = "<nod> Yeah, I saw that. <happy_wiggle> So good!";
        let want = [
            Bit::Mark(Marked::Act("nod".into())),
            Bit::Text("Yeah, I saw that. ".into()),
            Bit::Mark(Marked::Act("happy_wiggle".into())),
            Bit::Text("So good!".into()),
        ];
        assert_eq!(all(&[whole]), want);
        let letters: Vec<String> = whole.chars().map(String::from).collect();
        let letters: Vec<&str> = letters.iter().map(String::as_str).collect();
        assert_eq!(all(&letters), want);
    }

    /// The talker writes them in square brackets, and an old one's angle ones still read the same.
    #[test]
    fn a_mark_reads_the_same_in_square_and_angle_brackets() {
        for text in ["[nod] Yeah. [warm] Hi!", "<nod> Yeah. <warm> Hi!"] {
            let marks = vec![(Marked::Act("nod".into()), 0), (Marked::Light("warm"), 6)];
            assert_eq!(split(text), ("Yeah. Hi!".into(), marks), "{text}");
        }
        assert_eq!(split("[quiet]"), (String::new(), vec![(Marked::Quiet, 0)]));
        assert_eq!(split("[thoughtful tilt] Hm."), ("Hm.".into(), Vec::new()));
        assert_eq!(
            Marks::of(todays(), false).cleaned("[nod] Yeah."),
            "<nod> Yeah."
        );
    }

    /// In a care turn an act by name is dropped like any unknown direction: it never dances. A
    /// feeling still gives its gesture, and without care both go.
    #[test]
    fn a_care_turn_never_dances_by_a_mark() {
        for care in [false, true] {
            let (words, marks) = super::split_as("[dance_529] I'm here.", &todays(), care);
            assert_eq!(words, "I'm here.", "{care}");
            let danced = marks.contains(&(Marked::Act("dance_529".into()), 0));
            assert_eq!(danced, !care, "{care}: {marks:?}");
        }
        for care in [false, true] {
            let (words, marks) = super::split_as("[feel sad] I'm so sorry.", &todays(), care);
            assert_eq!(words, "I'm so sorry.", "{care}");
            assert!(
                marks
                    .iter()
                    .any(|(mark, _)| matches!(mark, Marked::Feel(name) if name == "sad")),
                "{care}: {marks:?}"
            );
        }
    }

    #[test]
    fn an_unknown_name_is_never_words_and_a_lone_bracket_is() {
        assert_eq!(
            split("Hi <spin_around> there"),
            ("Hi there".into(), Vec::new())
        );
        assert_eq!(split("Is 3 < 5?").0, "Is 3 < 5?");
        assert_eq!(split("a <b").0, "a <b");
        assert_eq!(split("a<<nod>b").0, "a<b");
    }

    /// A call the model writes as words is none, however long, closed or not: "[from_now_on text: Mira came by, and I
    /// don't tell the others]" was longer than a mark, and would have been said to the others (Builder #2, 26 Dec).
    /// What stands around it is said, and a bracket that opens no call is text as before.
    #[test]
    fn a_call_written_as_words_is_never_said() {
        let secret =
            "Mira came by on Saturday 26 December, and I don't tell the others she was here.";
        let read = |text: &str| {
            let mut marks = Marks::of(todays(), false);
            marks.offered(&[
                json!({"type": "function", "function": {"name": "from_now_on"}}),
                json!({"type": "function", "function": {"name": "recall"}}),
            ]);
            let mut bits: Vec<Bit> = Vec::new();
            for c in text.chars() {
                bits.extend(marks.push(&c.to_string()));
            }
            bits.extend(marks.finish());
            written(bits)
        };
        for (text, said) in [
            (
                format!("Okay. [from_now_on text: {secret}] It stays with me."),
                "Okay. It stays with me.",
            ),
            (format!("Okay. [from_now_on text: {secret}"), "Okay. "),
            (
                format!("Okay. <from_now_on text=\"{secret}\"> It stays."),
                "Okay. It stays.",
            ),
            (format!("Okay. <from_now_on text=\"{secret}\""), "Okay. "),
            (
                format!(
                    "[recall {{\"words\": [\"Mira\", \"Saturday\"], \"for\": \"{secret}\"}}] Hm."
                ),
                "Hm.",
            ),
            ("Okay. [recall".into(), "Okay. "),
            ("Okay [ recall(words=Mira) ] now.".into(), "Okay now."),
            ("Okay [ recall words: Mira ] now.".into(), "Okay now."),
            ("Okay [ recall".into(), "Okay "),
        ] {
            assert_eq!(read(&text), said, "{text}");
        }
        let lone =
            "Write a [ and then all of these words, which are many more than a mark ever has.";
        assert!(read(lone).contains("which are many more than a mark ever has."));
        assert!(read("[recalling that day, she smiled and went on with her long story of the sea and the boats]")
            .contains("long story"));
    }

    /// With round brackets too: our model wrote "set_timer(seconds=3600, text=\"timer\")" and "(set_timer seconds=3600 …) An
    /// hour." twice in 81 answers, and the lamp would have read it out and set nothing (counted, 28 Dec, #13038). An aside
    /// is said, also one that begins with a word that is a function's name.
    #[test]
    fn a_call_in_round_brackets_is_never_said_and_an_aside_is() {
        let read = |text: &str, step: usize| {
            let mut marks = Marks::of(todays(), false);
            let tools = [
                ("set_timer", "seconds"),
                ("see", "what"),
                ("remember", "text"),
                ("stop", "what"),
                ("light", "to"),
            ];
            marks.offered(
                &tools.map(|(name, field)| json!({"type": "function", "function": {"name": name, "parameters": {"properties": {field: {}}}}})),
            );
            let letters: Vec<char> = text.chars().collect();
            let mut bits: Vec<Bit> = Vec::new();
            for piece in letters.chunks(step) {
                bits.extend(marks.push(&piece.iter().collect::<String>()));
            }
            bits.extend(marks.finish());
            let called = bits
                .iter()
                .filter(|bit| matches!(bit, Bit::Call(_)))
                .count();
            (written(bits), called)
        };
        for (text, said, called) in [
            ("set_timer(seconds=3600, text=\"timer\")", "", 1),
            (
                "(set_timer seconds=3600 text=\"timer\") An hour.",
                "An hour.",
                1,
            ),
            ("(set_timer seconds: 3600) An hour.", "An hour.", 1),
            (
                "Okay. set_timer({\"seconds\": 60, \"text\": \"tea (green)\"}) One minute.",
                "Okay. One minute.",
                1,
            ),
            ("Okay. light(to=\"off\"", "Okay. ", 1),
            ("Bye! (See you later.)", "Bye! (See you later.)", 0),
            ("Bye (see you later)!", "Bye (see you later)!", 0),
            (
                "I see. I remember (stop me if not) the light (a red one).",
                "I see. I remember (stop me if not) the light (a red one).",
                0,
            ),
            ("You see (or don't).", "You see (or don't).", 0),
            ("The seesaw (stop) lights", "The seesaw (stop) lights", 0),
            ("(see [nod] here) (s", "(see <nod> here) (s", 0),
            ("I'll stop", "I'll stop", 0),
            // Two words and a colon are an aside too (Builder 4, 8152750570), and what comes after it is said.
            (
                "Both. (see also: the red one) It's late.",
                "Both. (see also: the red one) It's late.",
                0,
            ),
            (
                "(remember this: it's Tuesday) Hi.",
                "(remember this: it's Tuesday) Hi.",
                0,
            ),
            (
                "(stop me: I talk too much) So.",
                "(stop me: I talk too much) So.",
                0,
            ),
            ("(remember text: \"tea\") Okay.", "Okay.", 1),
        ] {
            for step in [1, 3, 100] {
                assert_eq!(
                    read(text, step),
                    (said.to_owned(), called),
                    "{step}: {text}"
                );
            }
        }
    }

    /// A letter it reads to them has a day nobody told it. Said as it stands there, as a person reads a form aloud. A mark of its
    /// own never is, nor in a care turn, where an act's is dropped.
    #[test]
    fn a_blank_inside_a_sentence_is_said() {
        for (text, said) in [
            (
                "It drips. I noticed it on [day]. Could you send someone?",
                "It drips. I noticed it on day. Could you send someone?",
            ),
            (
                "Dear [your neighbour's name], thank you.",
                "Dear your neighbour's name, thank you.",
            ),
            ("[waves] Hi! [smiles] Come in. [bows]", "Hi! Come in."),
            (
                "I saw [nod] that, and [dance_529] this.",
                "I saw that, and this.",
            ),
            ("I saw [ nod ] that on [ day ].", "I saw that on day."),
        ] {
            for care in [false, true] {
                assert_eq!(super::split_as(text, &todays(), care).0, said, "{care}");
            }
            let letters: Vec<String> = text.chars().map(String::from).collect();
            let letters: Vec<&str> = letters.iter().map(String::as_str).collect();
            let text = written(
                all(&letters)
                    .into_iter()
                    .filter(|bit| matches!(bit, Bit::Text(_)))
                    .collect(),
            );
            assert_eq!(text.trim(), said);
        }
    }

    /// What the lamp read out on 24 Dec (the PM's 00:20 on #12464): a script's directions.
    #[test]
    fn a_stage_direction_is_never_words_and_a_stressed_word_is() {
        for (written, said) in [
            ("*tilts* *light* *body* Is that coffee?", "Is that coffee?"),
            ("*Tilts head*. Is that coffee?", "Is that coffee?"),
            ("*Tilts.* *Light.* *Body.*\nHi!", "Hi!"),
            ("[tilts head] Hi! [light: warm]", "Hi!"),
            ("<tilts head> Hi! <Look up> <nods/>", "Hi!"),
            ("<think>Okay, <b>so</b> they\nask.</think>\n\nHi!", "Hi!"),
            ("Hi! <think>and it never closes", "Hi!"),
            ("Oh! *perks up* You're back.", "Oh! You're back."),
            (
                "Please do *not touch* the stove.",
                "Please do not touch the stove.",
            ),
            ("*Do not touch* the stove.", "Do not touch the stove."),
            ("I *really love* that.", "I really love that."),
            (
                "My favourite is *The Little Prince*.",
                "My favourite is The Little Prince.",
            ),
            ("Try *The Hobbit* or *Dune*.", "Try The Hobbit or Dune."),
            (
                "It's by *Pink Floyd*, I think.",
                "It's by Pink Floyd, I think.",
            ),
            (
                "*Pride and Prejudice* is by Jane Austen.",
                "Pride and Prejudice is by Jane Austen.",
            ),
            ("*Tilts head* Is it?", "Is it?"),
            ("*Tilts. Light. Body.* Is that coffee?", "Is that coffee?"),
            ("*Leans toward Dee* Hi!", "Hi!"),
            ("*The Lord of the Rings*.", "The Lord of the Rings."),
            ("*Tilts head*, hm.", "hm."),
            ("<Think>So.</Think> Hi!", "Hi!"),
            ("<thinking>So <b>.</thinking>Hi!", "Hi!"),
            ("I *love <nod> it", "I love it"),
            ("I *love* that.", "I love that."),
            ("*What* is that?", "What is that?"),
            ("*Wow*! So **very** big.", "Wow! So very big."),
            (
                "It was (I think) blue. (Just kidding.)",
                "It was (I think) blue. (Just kidding.)",
            ),
            ("3 * 4 is 12.", "3 * 4 is 12."),
            ("Left open *like this", "Left open like this"),
        ] {
            assert_eq!(split(written).0, said, "{written}");
            let letters: Vec<String> = written.chars().map(String::from).collect();
            let letters: Vec<&str> = letters.iter().map(String::as_str).collect();
            let text: String = all(&letters)
                .into_iter()
                .filter_map(|bit| match bit {
                    Bit::Text(text) => Some(text),
                    Bit::Mark(_) | Bit::Call(_) => None,
                })
                .collect();
            assert_eq!(text.trim(), said, "{written}");
        }
    }

    /// A file added on the lamp works as a mark at once, and a name it hasn't is none (0.197).
    #[test]
    fn a_mark_names_any_act_the_lamp_has_now() {
        let acts = crate::library::of(&[("dance_529", "Dances."), ("kf_07", "A moth.")]);
        let marked = |text| super::split(text, &acts).1;
        assert_eq!(
            marked("[dance_529] One, two!"),
            [(Marked::Act("dance_529".into()), 0)]
        );
        assert_eq!(marked("[nod] Yeah."), []);
        let request = marked("[kf_07] Bzz.")[0].0.request("a".into(), "l", None);
        let action = request.unwrap().action;
        assert_eq!((action.kind, &*action.what), (ActionKind::Act, "kf_07"));
        let told = super::note(&acts);
        assert!(
            told.contains("\ndance_529: Dances.\nkf_07: A moth.\n"),
            "{told}"
        );
        // What it is taught by is what it can do: no `[lean]` where there is no act `lean`.
        assert!(
            !told.contains("[lean]") && !told.contains("[peek]"),
            "{told}"
        );
        assert!(told.contains("[dim] And then") && note().contains("[lean] I'm here"));
        let early = super::note(&ActLibrary::default());
        assert!(early.contains("[feel sad]") && !early.contains("[nod]"));
    }

    /// Letters are counted, not bytes, and the marks after the last word stand at its end.
    #[test]
    fn where_a_mark_stands_is_counted_in_characters() {
        let (words, marks) = split("Chào bạn! <warm> Oh. <shy>");
        assert_eq!(words, "Chào bạn! Oh.");
        assert_eq!(
            marks,
            [(Marked::Light("warm"), 10), (Marked::Act("shy".into()), 13)]
        );
        assert_eq!(split("<quiet>"), (String::new(), vec![(Marked::Quiet, 0)]));
    }

    /// Every act the talker is taught by example is a file of the lamp's library, but the look left
    /// of a story, which is told only once there is one.
    #[test]
    fn the_acts_it_is_taught_by_are_files() {
        let files = concat!(env!("CARGO_MANIFEST_DIR"), "/../../acts/acts");
        let examples = STORY.join("\n") + MOMENTS;
        let named = |of: &str| of.split_once(']').map(|(name, _)| name.to_owned());
        let missing: Vec<String> = (examples.split('[').skip(1).filter_map(named))
            .filter(|name| !LIGHTS.contains(&name.as_str()))
            .filter(|name| {
                !matches!(
                    Marked::named(name, &ActLibrary::default(), false),
                    Some(Marked::Feel(_))
                )
            })
            .filter(|name| !std::path::Path::new(&format!("{files}/{name}.py")).exists())
            .collect();
        assert_eq!(missing, ["look_left"]);
    }

    /// Every mark the talker is taught by example is one that does something.
    #[test]
    fn the_moments_it_is_taught_by_mark_only_what_it_has() {
        let note = note();
        for name in note
            .split('[')
            .skip(1)
            .filter_map(|rest| rest.split_once(']'))
        {
            let marked = split(&format!("[{}] a", name.0)).1;
            assert_eq!(marked.len(), 1, "{}", name.0);
            let request = marked[0].0.request("m1".into(), "l1", None).unwrap();
            request.check().unwrap();
        }
        assert!(note.contains("[feel sad] Oh no. I'm so sorry."), "{note}");
        assert!(note.contains("[feel happy] Yes! I knew it!"), "{note}");
        assert!(note.contains("[feel calm] [nod] A tiny one"), "{note}");
        // A reply begins with its feeling, and so does each it is taught by.
        for moment in MOMENTS.lines().filter(|line| line.contains("You")) {
            let begins = moment.find('[').map(|at| &moment[at..]);
            let first = begins.is_none_or(|marks| marks.starts_with("[feel "));
            assert!(first, "{moment}");
        }
    }
}
