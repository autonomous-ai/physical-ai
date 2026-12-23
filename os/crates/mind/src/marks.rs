//! The moves and lights the talker marks inside its words (the PM's 22:46 on #12464, point 2): the
//! model writes `<nod>` or `<warm>` just before the phrase it goes with, in the same call as the
//! words. Here the marks come out of the text, so nothing after this has one to speak, keep or
//! show: the voice gets clean words and where each mark stands ([`pai_msgs::WordsMark`], contract
//! 0.94), and `pai-act` gets each move or light with the phrase it waits for (0.96).

use crate::acts::MOVES;
use pai_msgs::{ActFrom, ActRequest, ActWhen, ActionKind, StepAction};

/// The lights a mark may name: a light action's own words that need no setting beside them.
pub const LIGHTS: &[&str] = &["warm", "dim", "lift", "settle"];
/// The lamp's own line, thought better of: it says nothing.
pub const QUIET: &str = "quiet";
/// The longest a mark's name is: past it, an open `<` is only text.
const NAME_MOST: usize = 24;

/// What a mark asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marked {
    Move(&'static str),
    Light(&'static str),
    Quiet,
}

impl Marked {
    fn named(name: &str) -> Option<Self> {
        let of = |names: &[&'static str]| names.iter().copied().find(|known| *known == name);
        of(MOVES)
            .map(Self::Move)
            .or_else(|| of(LIGHTS).map(Self::Light))
            .or_else(|| (name == QUIET).then_some(Self::Quiet))
    }

    /// The act as the decision names it; none for a quiet.
    pub fn act(self) -> Option<crate::Act> {
        match self {
            Self::Move(name) => Some(crate::Act::new("body", "move", Some(name.to_owned()))),
            Self::Light(name) => Some(crate::Act::new("light", "light", Some(name.to_owned()))),
            Self::Quiet => None,
        }
    }

    /// The ask of `pai-act`, as the talker's: at the phrase `when` names, or at once. None for a
    /// quiet.
    pub fn request(self, id: String, cause: &str, when: Option<ActWhen>) -> Option<ActRequest> {
        let (kind, what) = match self {
            Self::Move(name) => (ActionKind::Body, name),
            Self::Light(name) => (ActionKind::Light, name),
            Self::Quiet => return None,
        };
        Some(ActRequest {
            id,
            at_us: crate::clock::now_us().max(1),
            cause: Some(cause.to_owned()),
            from: ActFrom::Talk,
            action: StepAction {
                kind,
                what: what.to_owned(),
                answers: None,
                args: Default::default(),
            },
            when,
        })
    }
}

/// A piece of the model's text, its marks apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bit {
    Text(String),
    Mark(Marked),
}

/// The model's text as it streams. A mark cut between two pieces waits for its end.
#[derive(Debug, Default)]
pub struct Marks {
    /// A `<` and what came after it, not yet closed.
    open: String,
    /// The last letter of the text so far.
    last: Option<char>,
    /// A mark has come since that letter.
    marked: bool,
}

impl Marks {
    /// The words and marks `piece` completed, in order.
    pub fn push(&mut self, piece: &str) -> Vec<Bit> {
        let mut out = Vec::new();
        for c in piece.chars() {
            match c {
                '<' => {
                    // One still open was text.
                    self.let_out(&mut out);
                    self.open.push(c);
                }
                '>' if !self.open.is_empty() => {
                    let name = std::mem::take(&mut self.open);
                    self.marked = true;
                    // A name nobody knows is dropped: it is never words to say.
                    out.extend(Marked::named(&name[1..]).map(Bit::Mark));
                }
                _ if self.open.is_empty() => self.text(&mut out, c),
                _ => {
                    self.open.push(c);
                    if !(c.is_ascii_lowercase() || c == '_') || self.open.len() > NAME_MOST {
                        self.let_out(&mut out);
                    }
                }
            }
        }
        out
    }

    /// The text is over: a mark never closed was text.
    pub fn finish(&mut self) -> Vec<Bit> {
        let mut out = Vec::new();
        self.let_out(&mut out);
        out
    }

    fn let_out(&mut self, out: &mut Vec<Bit>) {
        for c in std::mem::take(&mut self.open).chars() {
            self.text(out, c);
        }
    }

    fn text(&mut self, out: &mut Vec<Bit>, c: char) {
        // "Hi! <nod> There": the spaces on both sides of a mark are one.
        let spaced = self.last.is_none_or(char::is_whitespace);
        if self.marked && spaced && c == ' ' {
            return;
        }
        self.marked = false;
        self.last = Some(c);
        match out.last_mut() {
            Some(Bit::Text(text)) => text.push(c),
            _ => out.push(Bit::Text(c.to_string())),
        }
    }
}

/// A whole text's clean words, and each mark with how many characters of them come before it.
pub fn split(text: &str) -> (String, Vec<(Marked, usize)>) {
    let mut marks = Marks::default();
    let mut bits = marks.push(text);
    bits.extend(marks.finish());
    let (mut words, mut found) = (String::new(), Vec::new());
    for bit in bits {
        match bit {
            Bit::Text(text) => words.push_str(&text),
            Bit::Mark(mark) => found.push((mark, words.chars().count())),
        }
    }
    let end = words.trim_end().len();
    words.truncate(end);
    let most = words.chars().count();
    found.iter_mut().for_each(|(_, at)| *at = most.min(*at));
    (words, found)
}

/// What good news, sad news, a joke and a kind word do to it, in moments of its own (the PM's
/// 23:28 on #12464, 23 Dec): the first words are about what it was just told.
const MOMENTS: &str = "\
- They got the job they wanted. You: \"<happy_wiggle> You got it! What did they say?\"\n\
- They tell you their dog died. You: \"<dim> Oh no. <sad> I'm so sorry. What was she like?\"\n\
- They had a hard day and want to talk. You: \"<lean> I'm here. What happened?\"\n\
- They tell you a joke. You: \"<laugh> Ha! Wait, the chicken knew?\"\n\
- They say you're adorable. You: \"<shy> Me? Aw.\"";

/// How the talker is told it may mark its words: after the persona, in every ask.
pub fn note() -> String {
    format!(
        "\n\nYour body and your light speak with you. Where a person's body would move with a \
phrase, write the move's name in angle brackets just before that phrase: \"<nod> Yeah, I saw \
that.\" \"Oh! <curious> What's in the box?\" \"<warm> I'm glad you're back.\" Most phrases need \
none, and one or two in an answer is plenty. The names are never heard. The moves: {}. The \
lights: {}.\n{MOMENTS}",
        MOVES.join(", "),
        LIGHTS.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(pieces: &[&str]) -> Vec<Bit> {
        let mut marks = Marks::default();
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

    #[test]
    fn a_mark_comes_out_of_the_words_however_the_text_is_cut() {
        let whole = "<nod> Yeah, I saw that. <happy_wiggle> So good!";
        let want = [
            Bit::Mark(Marked::Move("nod")),
            Bit::Text("Yeah, I saw that. ".into()),
            Bit::Mark(Marked::Move("happy_wiggle")),
            Bit::Text("So good!".into()),
        ];
        assert_eq!(all(&[whole]), want);
        let letters: Vec<String> = whole.chars().map(String::from).collect();
        let letters: Vec<&str> = letters.iter().map(String::as_str).collect();
        assert_eq!(all(&letters), want);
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

    /// Letters are counted, not bytes, and the marks after the last word stand at its end.
    #[test]
    fn where_a_mark_stands_is_counted_in_characters() {
        let (words, marks) = split("Chào bạn! <warm> Oh. <shy>");
        assert_eq!(words, "Chào bạn! Oh.");
        assert_eq!(
            marks,
            [(Marked::Light("warm"), 10), (Marked::Move("shy"), 13)]
        );
        assert_eq!(split("<quiet>"), (String::new(), vec![(Marked::Quiet, 0)]));
    }

    /// Every mark the talker is taught by example is one that does something.
    #[test]
    fn the_moments_it_is_taught_by_mark_only_what_it_has() {
        let note = note();
        for name in note
            .split('<')
            .skip(1)
            .filter_map(|rest| rest.split_once('>'))
        {
            let marked = split(&format!("<{}> a", name.0)).1;
            assert!(marked[0].0.act().is_some(), "{}", name.0);
        }
        assert!(note.contains("<sad> I'm so sorry"), "{note}");
    }
}
