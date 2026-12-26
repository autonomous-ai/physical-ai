//! What set-up says when there may be no internet: fixed words in every language the lamp speaks, so that `pai-speak` can
//! keep their sound (`docs/hear-and-speak.md`). They are the old voice's, word for word (`pai_voice::language`), until it
//! is deleted.
use crate::{GOING_TO_SLEEP, RESET_STARTING, SETUP_OPENED};

/// No Wi-Fi can be reached, and what to do if its name or password was changed.
pub const WIFI_LOST: &str = "I can't reach any Wi-Fi. If you changed your Wi-Fi's name or password, push a paperclip into the hole marked reset on the back of my base and hold it for five seconds. That erases me and starts setup again.";
/// The lamp's own Wi-Fi can't be reached, and set-up is open for it.
pub const WIFI_RECOVERING: &str = "I can't reach my Wi-Fi, so I've opened setup. I'll keep trying it, or set my Wi-Fi again in the app.";

/// The languages of [`LINES`], English first.
const LANGUAGES: [&str; 8] = ["en", "vi", "ja", "zh", "ko", "fr", "da", "es"];

/// Each line in the order of [`LANGUAGES`].
const LINES: [[&str; 8]; 5] = [
    [
        GOING_TO_SLEEP,
        "Mình đi ngủ đây. Khi đèn chuyển sang màu xanh lá thì rút điện cho mình nhé.",
        "おやすみなさい。ライトが緑になったら、プラグを抜いてね。",
        "我要睡觉了。等灯变绿了，就可以拔掉电源了。",
        "이제 잘게요. 불이 초록색으로 바뀌면 플러그를 뽑아 주세요.",
        "Je vais dormir. Débranchez-moi quand ma lumière deviendra verte.",
        "Nu sover jeg. Tag stikket ud, når mit lys bliver grønt.",
        "Me voy a dormir. Desenchúfame cuando mi luz se ponga verde.",
    ],
    [
        RESET_STARTING,
        "Bắt đầu khôi phục cài đặt gốc.",
        "初期化を始めます。",
        "开始恢复出厂设置。",
        "공장 초기화를 시작합니다.",
        "Réinitialisation aux paramètres d'usine.",
        "Fabriksnulstillingen starter.",
        "Empieza el restablecimiento de fábrica.",
    ],
    [
        SETUP_OPENED,
        "Mình đã mở chế độ cài đặt. Bạn cài lại Wi-Fi cho mình trong ứng dụng nhé.",
        "セットアップを開いたよ。アプリでWi-Fiを設定し直してね。",
        "我已经打开设置了。请在应用里重新设置我的 Wi-Fi。",
        "설정을 열었어요. 앱에서 제 Wi-Fi를 다시 설정해 주세요.",
        "La configuration est ouverte. Reconfigurez mon Wi-Fi dans l'application.",
        "Opsætningen er åben. Indstil mit Wi-Fi igen i appen.",
        "Abrí la configuración. Vuelve a configurar mi Wi-Fi en la app.",
    ],
    [
        WIFI_LOST,
        "Mình không kết nối được Wi-Fi nào cả. Nếu bạn đã đổi tên hoặc mật khẩu Wi-Fi, hãy dùng kẹp giấy ấn vào lỗ có chữ reset ở mặt sau đế đèn và giữ năm giây. Mình sẽ được đưa về cài đặt ban đầu để bạn cài lại từ đầu.",
        "Wi-Fiにつながらないよ。Wi-Fiの名前かパスワードを変えたなら、台座の裏にある「reset」の穴にクリップを差し込んで、5秒間押し続けてね。データが消えて、最初から設定し直せるよ。",
        "我连不上任何Wi-Fi。如果你改了Wi-Fi的名称或密码，请用回形针按住我底座背面标着reset的小孔五秒钟。这样会清除我的数据，重新开始设置。",
        "와이파이에 연결할 수 없어요. 와이파이 이름이나 비밀번호를 바꿨다면, 받침대 뒷면에 '리셋'이라고 적힌 구멍을 클립으로 5초 동안 누르고 계세요. 그러면 제가 초기화되고 설정이 처음부터 다시 시작돼요.",
        "Je ne trouve aucun Wi-Fi. Si vous avez changé le nom ou le mot de passe de votre Wi-Fi, enfoncez un trombone dans le trou marqué reset, à l'arrière de mon socle, et maintenez-le cinq secondes. Cela m'efface et relance la configuration.",
        "Jeg kan ikke finde noget Wi-Fi. Hvis du har skiftet navn eller adgangskode på dit Wi-Fi, så stik en papirclips ind i hullet mærket reset bag på min fod, og hold den inde i fem sekunder. Så bliver jeg slettet, og opsætningen starter forfra.",
        "No encuentro ninguna red Wi-Fi. Si cambiaste el nombre o la contraseña de tu Wi-Fi, mete un clip en el orificio que dice reset, en la parte de atrás de mi base, y mantenlo presionado cinco segundos. Eso me borra y la configuración empieza de nuevo.",
    ],
    [
        WIFI_RECOVERING,
        "Mình không kết nối được Wi-Fi nên đã mở chế độ cài đặt. Mình sẽ tự thử lại, hoặc bạn cài lại Wi-Fi cho mình trong ứng dụng nhé.",
        "Wi-Fiにつながらないから、設定モードにしたよ。自分でもつなぎ直してみるけど、アプリでWi-Fiをもう一度設定してもいいよ。",
        "我连不上Wi-Fi，已经打开了设置。我会自己继续尝试，你也可以在App里重新帮我设置Wi-Fi。",
        "와이파이에 연결할 수 없어서 설정 모드를 열었어요. 계속 다시 연결해 볼게요. 앱에서 와이파이를 다시 설정해 주셔도 돼요.",
        "Je n'arrive pas à joindre mon Wi-Fi, alors j'ai ouvert la configuration. Je vais continuer d'essayer, ou reconfigurez mon Wi-Fi dans l'application.",
        "Jeg kan ikke nå mit Wi-Fi, så jeg har åbnet opsætningen. Jeg bliver ved med at prøve, eller du kan indstille mit Wi-Fi igen i appen.",
        "No puedo conectarme a mi Wi-Fi, así que abrí la configuración. Voy a seguir intentando, o puedes volver a configurar mi Wi-Fi en la app.",
    ],
];

/// `line` in `language` (its code): itself where it is none of these, or the lamp has no such words.
pub fn in_language<'a>(line: &'a str, language: &str) -> &'a str {
    let at = LANGUAGES.iter().position(|code| *code == language.trim());
    let words = LINES.iter().find(|words| words[0] == line);
    at.zip(words).map_or(line, |(at, words)| words[at])
}

/// Every line in `language`: what is kept as sound.
pub fn all(language: &str) -> impl Iterator<Item = &'static str> {
    LINES
        .map(|words| in_language(words[0], language))
        .into_iter()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_in_the_lamps_language_and_any_other_stays_as_it_is() {
        assert!(in_language(RESET_STARTING, "vi\n").starts_with("Bắt đầu"));
        for language in ["en", "", "xx"] {
            assert_eq!(in_language(RESET_STARTING, language), RESET_STARTING);
        }
        assert_eq!(in_language("I'm here.", "vi"), "I'm here.");
        assert_eq!(all("vi").filter(|line| line.is_ascii()).count(), 0);
        let fits = |line: &str| line.len() <= crate::TalkPiece::MOST_BYTES;
        assert!(LANGUAGES.iter().all(|code| all(code).all(fits)));
    }
}
