//! A cut-in over the lamp's answer that was misheard gets the lamp's own
//! "hm?" (#828, the first builder at 05:07 on 19 October).
//!
//! A cut-in heard as nothing the conversation could mean (another script,
//! a number alone, no English word: `crate::not_speech`) is held, and with
//! `PAI_OTHER_LANGUAGE=sorry` the model is asked to say "Sorry?"
//! (`crate::speak_up::ASK_AGAIN_NOTE`). Of the 59 times it was asked since
//! 16 October, the model said it 13 times and went back to its story about
//! 40: its answer to the misheard line, held, is in its context as said,
//! and it goes on with it. With `PAI_MISHEARD_HUM=on` no model turn is
//! made for the misheard line. The lamp hums the head tap's "hm?" with the
//! listening face as soon as the turn is over, as a person or a pet does
//! when they didn't catch you, and the model is told so beside the next
//! request ([`NOTE`]), not asked to answer it. Off unless set.
//!
//! Removed in Brain v3 with `PAI_OTHER_LANGUAGE=sorry`: both were off
//! under `PAI_SIMPLE_CALL`. [`NOTE`] stays for `probe-tools`, which
//! puts it beside a request as the route once did.

/// Beside the first request begun after the misheard cut-in was held, in
/// the form of the lamp's other notes. #1651's cut-in note says its words
/// stopped where the person cut in; this one says too that it didn't catch
/// what was said then. It says nothing of the "hm?": a person who goes on
/// talking takes the turn first, and then no hum plays (the reviewer on
/// #1659).
pub const NOTE: &str = "(For you to know, not to answer: they spoke while you were speaking, and you stopped there, but you did not catch what they said. This is what they say now. Answer it; go back to what you were saying only if they ask you to.)";
