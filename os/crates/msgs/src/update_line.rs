//! What the lamp says as a person's Update now is about to start it again: the updater's own words, in every
//! language the lamp speaks. They are the old voice's, word for word (`pai_voice::language`), until it is deleted.

/// In English.
pub const UPDATING_NOW: &str = "I'm updating now. I'll be back in a minute.";

/// In the others, by their codes.
const WORDS: [(&str, &str); 7] = [
    (
        "vi",
        "Mình cập nhật phần mềm nhé, một phút nữa mình quay lại.",
    ),
    ("ja", "今からソフトウェアを更新します。1分ほどで戻ります。"),
    ("zh", "我现在要更新软件，一分钟后回来。"),
    (
        "ko",
        "지금 소프트웨어를 업데이트할게요. 1분 뒤에 돌아올게요.",
    ),
    ("fr", "Je fais une mise à jour. Je reviens dans une minute."),
    ("da", "Jeg opdaterer nu. Jeg er tilbage om et minut."),
    ("es", "Me estoy actualizando. Vuelvo en un minuto."),
];

/// [`UPDATING_NOW`] in `language` (its code): English where it is none of these.
pub fn updating_now(language: &str) -> &'static str {
    let there = WORDS.iter().find(|(code, _)| *code == language.trim());
    there.map_or(UPDATING_NOW, |(_, words)| words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_said_in_every_language_the_lamp_speaks() {
        for (code, _) in crate::LANGUAGES {
            assert_eq!(updating_now(code) == UPDATING_NOW, code == "en", "{code}");
        }
        assert!(updating_now("vi\n").starts_with("Mình"));
        assert_eq!(updating_now(""), UPDATING_NOW);
    }
}
