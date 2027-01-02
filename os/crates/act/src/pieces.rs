//! A talk said as it is written (contract 0.153, `pai_msgs::TalkPiece`). Its first piece is the
//! whole talk's ask: it takes the voice's turn like any other act, and how the talk went comes under
//! its id. The later ones are no acts of their own: each goes on behind the first, at once when the
//! voice has it, and with it when it waited.
use pai_msgs::TalkPiece;

/// A later piece on its way: its ask's id, and what it carries.
pub(crate) type Later = (String, TalkPiece);

struct Talk {
    /// The talk's own id, the same on each piece.
    talk: String,
    /// The first piece's ask.
    ask: String,
    /// The pieces behind a first one that still waits for the voice; none once it was sent.
    behind: Option<Vec<Later>>,
    /// Its last words were sent.
    ended: bool,
}

/// What becomes of a later piece.
#[derive(Debug, PartialEq)]
pub(crate) enum Next {
    /// The voice has the pieces before it: this one goes now. The ask is the talk's.
    Goes { ask: String, later: Box<Later> },
    /// It is kept behind the talk's ask, which waits.
    Waits { ask: String },
    /// Nobody will hear more of this talk.
    Cut,
}

/// The talks open now.
#[derive(Default)]
pub(crate) struct Pieces(Vec<Talk>);

impl Pieces {
    /// A talk's first piece, asked under `ask`. False when that talk is open: a piece sent again.
    pub fn first(&mut self, ask: &str, piece: &TalkPiece) -> bool {
        if self.0.iter().any(|open| open.talk == piece.talk) {
            return false;
        }
        self.0.push(Talk {
            talk: piece.talk.clone(),
            ask: ask.to_owned(),
            behind: Some(Vec::new()),
            ended: piece.ended.is_some(),
        });
        true
    }

    /// A later piece, asked under `id`.
    pub fn later(&mut self, id: String, piece: TalkPiece) -> Next {
        let Some(open) = self.0.iter_mut().find(|open| open.talk == piece.talk) else {
            return Next::Cut;
        };
        open.ended |= piece.ended.is_some();
        let ask = open.ask.clone();
        match &mut open.behind {
            Some(behind) => {
                behind.push((id, piece));
                Next::Waits { ask }
            }
            None => Next::Goes {
                ask,
                later: Box::new((id, piece)),
            },
        }
    }

    /// The act `ask` goes to its part. A talk's first piece goes to the voice: what waited behind it goes
    /// after it. The voice says one talk at a time, so one it had all the words of is over by then,
    /// also if its end was never heard. Until then it can be taken back, whoever waits behind it.
    pub fn given(&mut self, ask: &str) -> Vec<Later> {
        let open = self.0.iter_mut().find(|open| open.ask == ask);
        let Some(behind) = open.map(|open| open.behind.take()) else {
            return Vec::new();
        };
        (self.0).retain(|open| open.ask == ask || !open.ended || open.behind.is_some());
        behind.unwrap_or_default()
    }

    /// The talk asked under `ask` is over, or was never begun.
    pub fn over(&mut self, ask: &str) {
        self.0.retain(|open| open.ask != ask);
    }

    /// A person's stop: only the talks whose ask `stays` go on. The asks of the others that the voice has.
    pub fn stop(&mut self, stays: impl Fn(&str) -> bool) -> Vec<String> {
        let (stay, over): (Vec<_>, Vec<_>) = std::mem::take(&mut self.0)
            .into_iter()
            .partition(|open| stays(&open.ask));
        self.0 = stay;
        let sent = over.into_iter().filter(|open| open.behind.is_none());
        sent.map(|open| open.ask).collect()
    }

    /// Whether the talk asked under `ask` has all its words, as one that isn't open here has.
    pub fn is_written(&self, ask: &str) -> bool {
        self.0.iter().all(|open| open.ask != ask || open.ended)
    }

    /// Whether the talk asked under `ask` came in pieces, and is with the voice.
    pub fn sent(&self, ask: &str) -> bool {
        self.0
            .iter()
            .any(|open| open.ask == ask && open.behind.is_none())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(talk: &str, n: u32, ended: bool) -> TalkPiece {
        TalkPiece {
            whole_so_far: false,
            unbroken: false,
            talk: talk.into(),
            n,
            text: "words ".into(),
            marks: Vec::new(),
            ended: ended.then_some(pai_msgs::AnswerEnd::Whole),
            why: None,
            back_at: None,
            withheld: None,
            own: None,
        }
    }

    /// While the first piece waits for the voice, the rest wait behind it, in order; from then on
    /// each goes by itself, until the talk is over.
    #[test]
    fn later_pieces_keep_behind_the_first() {
        let mut pieces = Pieces::default();
        assert_eq!(pieces.later("a2".into(), piece("a", 2, false)), Next::Cut);
        assert!(pieces.first("a1", &piece("a", 1, false)));
        assert!(!pieces.first("a1", &piece("a", 1, false)), "asked again");
        for (id, n) in [("a2", 2), ("a3", 3)] {
            let ask = "a1".to_owned();
            let next = pieces.later(id.into(), piece("a", n, false));
            assert_eq!(next, Next::Waits { ask });
        }
        assert!(!pieces.sent("a1"));
        let behind = pieces.given("a1");
        assert_eq!(behind.iter().map(|(_, p)| p.n).collect::<Vec<_>>(), [2, 3]);
        assert!(pieces.sent("a1") && pieces.given("a1").is_empty());
        let next = pieces.later("a4".into(), piece("a", 4, true));
        assert!(matches!(next, Next::Goes { ask, later } if ask == "a1" && later.0 == "a4"));
        pieces.over("a1");
        assert_eq!(pieces.later("a5".into(), piece("a", 5, false)), Next::Cut);
    }

    /// A talk whose end was never heard is let go as the voice gets the next one, once its last words
    /// went. Not before: a story is written long before it is said, and is taken back for the very line
    /// that has come to wait behind it. A move or a light meanwhile is no talk.
    #[test]
    fn a_talk_with_no_more_to_come_is_let_go() {
        let mut pieces = Pieces::default();
        assert!(pieces.first("a1", &piece("a", 1, true)));
        assert!(pieces.given("a1").is_empty());
        assert!(pieces.first("b1", &piece("b", 1, false)));
        assert!(pieces.given("a-move").is_empty());
        assert!(pieces.sent("a1"), "the voice still says it");
        assert!(pieces.given("b1").is_empty());
        assert!(!pieces.sent("a1") && pieces.sent("b1"));
        assert!(pieces.first("c1", &piece("c", 1, false)));
        assert_eq!(pieces.0.len(), 2);
        // "Stop, what time is it?": the talk that answers the question goes on. The voice has the other one, and is told.
        assert_eq!(pieces.stop(|ask| ask == "c1"), ["b1"]);
        assert_eq!(pieces.later("b2".into(), piece("b", 2, false)), Next::Cut);
        assert!(matches!(
            pieces.later("c2".into(), piece("c", 2, false)),
            Next::Waits { .. }
        ));
        // It never reached the voice, which has nothing to take back.
        assert!(pieces.stop(|_| false).is_empty());
        assert_eq!(pieces.later("c3".into(), piece("c", 3, true)), Next::Cut);
    }

    /// An answer written to its end while the voice still answers somebody else keeps every piece,
    /// though another answer begins behind it.
    #[test]
    fn a_whole_answer_that_waits_keeps_its_words() {
        let mut pieces = Pieces::default();
        assert!(pieces.first("a1", &piece("a", 1, false)));
        let next = pieces.later("a2".into(), piece("a", 2, true));
        assert_eq!(next, Next::Waits { ask: "a1".into() });
        assert!(pieces.first("b1", &piece("b", 1, false)));
        let behind = pieces.given("a1");
        assert_eq!(behind.iter().map(|(_, p)| p.n).collect::<Vec<_>>(), [2]);
    }
}
