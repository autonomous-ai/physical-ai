//! What the lamp says when it has no answer to give: its own words, fixed, so that they need no model and
//! can be kept as sound for a time with no internet (`docs/hear-and-speak.md`, "When there is no answer").
//!
//! `pai-mind` says them of its model, `pai-act` when no mind is there, and `pai-speak` keeps their sound.
//! They are the old voice's, word for word (`pai_voice::language`), until it is deleted.
use crate::TURN_LOST;

/// The internet can't be reached.
pub const OFFLINE: &str = "Sorry, I can't reach the internet right now. I'll be back soon.";
/// The internet is there, and what thinks or speaks for the lamp doesn't answer, or refuses.
pub const SLOW: &str = "Sorry, my thoughts are slow just now. Ask me again in a moment.";
/// The model's service has given all it gives for now ([`limit_until`] says when it does again).
pub const LIMIT: &str = "I've hit my usage limit.";
/// The lamp's own account is signed out, and nothing that goes over it answers: somebody has to set it up.
pub const SIGNED_OUT: &str = "I've been signed out. Please set me up again in the app.";
/// The internet is there again, for who was told that it wasn't.
pub const BACK_ONLINE: &str = "I'm back online.";

/// The languages of [`LINES`], English first.
const LANGUAGES: [&str; 8] = ["en", "vi", "ja", "zh", "ko", "fr", "da", "es"];

/// Each line in every language the lamp speaks, in the order of [`LANGUAGES`].
const LINES: [[&str; 8]; 6] = [
    [
        OFFLINE,
        "Xin lỗi, giờ mình không kết nối được internet. Mình sẽ quay lại sớm thôi.",
        "ごめんね、今インターネットにつながらないんだ。すぐ戻るね。",
        "抱歉，我现在连不上网。很快就回来。",
        "미안해요, 지금 인터넷에 연결할 수 없어요. 곧 돌아올게요.",
        "Désolée, je n'arrive pas à me connecter à Internet pour le moment. Je reviens vite.",
        "Undskyld, jeg kan ikke komme på internettet lige nu. Jeg er snart tilbage.",
        "Perdón, ahora no puedo conectarme a internet. Vuelvo pronto.",
    ],
    [
        SLOW,
        "Xin lỗi, giờ mình đang nghĩ hơi chậm. Lát nữa hỏi lại mình nhé.",
        "ごめんね、今ちょっと考えるのが遅くなってるんだ。少ししたらもう一度聞いてね。",
        "抱歉，我现在反应有点慢。过一会儿再问我吧。",
        "미안해요. 지금 대답이 좀 늦어지네요. 잠시 후 다시 물어봐 주세요.",
        "Désolée, je réfléchis lentement en ce moment. Redemandez-moi dans un instant.",
        "Undskyld, jeg tænker langsomt lige nu. Spørg mig igen om lidt.",
        "Perdón, ahora estoy pensando lento. Pregúntame otra vez en un ratito.",
    ],
    [
        LIMIT,
        "Mình hết hạn mức rồi.",
        "利用上限に達しちゃった。",
        "我的额度用完了。",
        "사용 한도를 다 썼어요.",
        "J'ai atteint ma limite d'utilisation.",
        "Jeg har nået min forbrugsgrænse.",
        "Llegué a mi límite de uso.",
    ],
    [
        SIGNED_OUT,
        "Mình đã bị đăng xuất. Bạn cài đặt lại cho mình trong ứng dụng nhé.",
        "サインアウトされちゃった。アプリでもう一度設定してね。",
        "我已经退出登录了。请在App里重新帮我设置。",
        "로그아웃됐어요. 앱에서 다시 설정해 주세요.",
        "J'ai été déconnectée. Configurez-moi à nouveau dans l'application, s'il vous plaît.",
        "Jeg er blevet logget ud. Sæt mig op igen i appen.",
        "Se cerró mi sesión. Configúrame de nuevo en la app, por favor.",
    ],
    [
        BACK_ONLINE,
        "Mình kết nối lại rồi nhé.",
        "またつながったよ。",
        "我又连上网了。",
        "다시 연결됐어요.",
        "Je suis de nouveau connectée.",
        "Jeg er online igen.",
        "Ya estoy en línea otra vez.",
    ],
    [
        TURN_LOST,
        "Xin lỗi, mình vừa gặp trục trặc khi trả lời. Bạn hỏi lại mình nhé.",
        "ごめんね、答えようとしたら問題が起きちゃった。もう一度聞いてくれる？",
        "抱歉，刚才回答的时候出了点问题。你能再问我一次吗？",
        "미안해요, 방금 질문에 답하려는데 문제가 생겼어요. 다시 한 번 물어봐 주세요.",
        "Désolée, je n'ai pas pu répondre. Vous pouvez me redemander ?",
        "Undskyld, det kunne jeg ikke svare på. Vil du spørge mig igen?",
        "Perdón, no pude responder eso. ¿Me lo preguntas otra vez?",
    ],
];

/// `line`, one of these, in `language` (its code); in English where the lamp has no such words.
pub fn in_language(line: &'static str, language: &str) -> &'static str {
    let at = LANGUAGES.iter().position(|code| *code == language);
    let words = LINES.iter().find(|words| words[0] == line);
    at.zip(words).map_or(line, |(at, words)| words[at])
}

/// Every line in `language`: what is kept as sound.
pub fn all(language: &str) -> impl Iterator<Item = &'static str> {
    LINES
        .map(|words| in_language(words[0], language))
        .into_iter()
}

/// [`LIMIT`] with when it comes back: `reset` and `now`
/// in seconds since 1970 UTC, `offset` the lamp's seconds east of UTC.
/// Within a day, the hour ("It comes back at 7 AM."); further, the day.
/// Nothing for a reset already past.
pub fn limit_until(language: &str, reset: i64, now: i64, offset: i32) -> Option<String> {
    if reset <= now {
        return None;
    }
    let local = reset + i64::from(offset);
    let seconds = local.rem_euclid(86_400);
    let (hour, minute) = (seconds / 3_600, seconds % 3_600 / 60);
    // Sunday first: 1970-01-01 was a Thursday.
    let weekday = (local.div_euclid(86_400) + 4).rem_euclid(7) as usize;
    let a_day_or_more = reset - now > 86_400;
    let twelve = match hour % 12 {
        0 => 12,
        hour => hour,
    };
    Some(match language {
        "vi" => {
            let when = if a_day_or_more {
                [
                    "chủ nhật",
                    "thứ Hai",
                    "thứ Ba",
                    "thứ Tư",
                    "thứ Năm",
                    "thứ Sáu",
                    "thứ Bảy",
                ][weekday]
                    .to_owned()
            } else {
                let part = match hour {
                    0..=3 => "đêm",
                    4..=10 => "sáng",
                    11..=12 => "trưa",
                    13..=17 => "chiều",
                    _ => "tối",
                };
                match minute {
                    0 => format!("{twelve} giờ {part}"),
                    _ => format!("{twelve} giờ {minute} {part}"),
                }
            };
            format!("Mình hết hạn mức rồi, {when} sẽ có lại.")
        }
        "ja" => {
            let when = if a_day_or_more {
                [
                    "日曜日",
                    "月曜日",
                    "火曜日",
                    "水曜日",
                    "木曜日",
                    "金曜日",
                    "土曜日",
                ][weekday]
                    .to_owned()
            } else {
                let half = if hour < 12 { "午前" } else { "午後" };
                let hour = hour % 12;
                match minute {
                    0 => format!("{half}{hour}時"),
                    _ => format!("{half}{hour}時{minute}分"),
                }
            };
            format!("利用上限に達しちゃった。{when}に戻るよ。")
        }
        "zh" => {
            let when = if a_day_or_more {
                [
                    "星期日",
                    "星期一",
                    "星期二",
                    "星期三",
                    "星期四",
                    "星期五",
                    "星期六",
                ][weekday]
                    .to_owned()
            } else {
                let half = if hour < 12 { "上午" } else { "下午" };
                match minute {
                    0 => format!("{half}{twelve}点"),
                    _ => format!("{half}{twelve}点{minute}分"),
                }
            };
            format!("我的额度用完了，{when}恢复。")
        }
        "ko" => {
            let when = if a_day_or_more {
                [
                    "일요일",
                    "월요일",
                    "화요일",
                    "수요일",
                    "목요일",
                    "금요일",
                    "토요일",
                ][weekday]
                    .to_owned()
            } else {
                let half = if hour < 12 { "오전" } else { "오후" };
                match minute {
                    0 => format!("{half} {twelve}시"),
                    _ => format!("{half} {twelve}시 {minute}분"),
                }
            };
            format!("사용 한도를 다 썼어요. {when}에 돌아와요.")
        }
        // French (#8381): the 24-hour clock, "7 h", "19 h 30".
        "fr" => {
            let when = if a_day_or_more {
                [
                    "dimanche", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi",
                ][weekday]
                    .to_owned()
            } else {
                match minute {
                    0 => format!("à {hour} h"),
                    _ => format!("à {hour} h {minute:02}"),
                }
            };
            format!("J'ai atteint ma limite d'utilisation. Elle revient {when}.")
        }
        // Danish (#9703): the 24-hour clock, "klokken 7", "klokken 19.30".
        "da" => {
            let when = if a_day_or_more {
                let day = [
                    "søndag", "mandag", "tirsdag", "onsdag", "torsdag", "fredag", "lørdag",
                ][weekday];
                format!("på {day}")
            } else {
                match minute {
                    0 => format!("klokken {hour}"),
                    _ => format!("klokken {hour}.{minute:02}"),
                }
            };
            format!("Jeg har nået min forbrugsgrænse. Den er tilbage {when}.")
        }
        // Spanish (#10520): the 24-hour clock, "a las 7", "a las 19:30",
        // "a la 1" for one o'clock.
        "es" => {
            let when = if a_day_or_more {
                let day = [
                    "domingo",
                    "lunes",
                    "martes",
                    "miércoles",
                    "jueves",
                    "viernes",
                    "sábado",
                ][weekday];
                format!("el {day}")
            } else {
                let at = if hour == 1 { "a la" } else { "a las" };
                match minute {
                    0 => format!("{at} {hour}"),
                    _ => format!("{at} {hour}:{minute:02}"),
                }
            };
            format!("Llegué a mi límite de uso. Vuelve {when}.")
        }
        _ => {
            let when = if a_day_or_more {
                let days = [
                    "Sunday",
                    "Monday",
                    "Tuesday",
                    "Wednesday",
                    "Thursday",
                    "Friday",
                    "Saturday",
                ];
                format!("on {}", days[weekday])
            } else {
                let half = if hour < 12 { "AM" } else { "PM" };
                match minute {
                    0 => format!("at {twelve} {half}"),
                    _ => format!("at {twelve}:{minute:02} {half}"),
                }
            };
            format!("I've hit my usage limit. It comes back {when}.")
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-11-17T00:00:00Z, 7 AM in Ho Chi Minh City, a Tuesday there.
    const RESET: i64 = 1_794_873_600;

    #[test]
    fn every_line_has_its_words_in_every_language() {
        for language in LANGUAGES {
            assert_eq!(all(language).count(), 6);
            assert!(all(language).all(|words| !words.trim().is_empty()));
        }
        assert_eq!(in_language(SLOW, "xx"), SLOW);
        assert_ne!(in_language(SLOW, "vi"), SLOW);
    }

    #[test]
    fn the_limit_says_when_it_ends_and_nothing_of_one_that_has() {
        let at = |language, now| limit_until(language, RESET, now, 7 * 3_600);
        let soon = RESET - 3 * 3_600;
        let english = "I've hit my usage limit. It comes back at 7 AM.";
        assert_eq!(at("en", soon).as_deref(), Some(english));
        assert_eq!(at("xx", soon).as_deref(), Some(english));
        let days = at("en", RESET - 3 * 86_400).unwrap();
        assert!(days.ends_with("on Tuesday."), "{days}");
        assert_eq!(at("en", RESET), None);
        for language in LANGUAGES {
            assert!(at(language, soon).is_some());
        }
    }
}
