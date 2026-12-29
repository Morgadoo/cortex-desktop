//! Turning free text into safe names for ids, files and folders.
//!
//! Validation stays with each kind of name, because the rules differ on purpose (a skill name, an
//! environment variable, an emoji's code points); what is shared is making a name from text.

/// `name` as lowercase ASCII letters and digits joined by single hyphens, at most `max`
/// characters, with no hyphen at either end. Latin letters with accents become their plain
/// letter (`função` → `funcao`, `Straße` → `strasse`), so a branch named from Portuguese or
/// French words keeps them whole; other scripts separate words. Empty when `name` has no letters
/// or digits.
pub fn slug(name: &str, max: usize) -> String {
    let mut out = String::new();
    for c in name.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if let Some(plain) = plain_latin(c) {
            out.push_str(plain);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let cut: String = crate::support::text::clip(&out, max);
    cut.trim_matches('-').to_string()
}

/// `text` in lower case and without accents, to compare names: what a person types is often
/// neither as the file has it. An accent kept as a character of its own (macOS) goes too.
pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        match plain_latin(c) {
            Some(plain) => out.push_str(plain),
            None if ('\u{300}'..='\u{36F}').contains(&c) => {}
            None => out.push(c),
        }
    }
    out
}

/// The plain ASCII letters for a lowercase Latin letter with an accent or a ligature; `None`
/// for anything else. Covers Latin-1 and Latin Extended-A, the letters of the interface's
/// European languages and their neighbours.
fn plain_latin(c: char) -> Option<&'static str> {
    Some(match c {
        'à'..='å' | 'ā' | 'ă' | 'ą' => "a",
        'æ' => "ae",
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => "c",
        'ď' | 'đ' | 'ð' => "d",
        'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => "e",
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => "g",
        'ĥ' | 'ħ' => "h",
        'ì'..='ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => "i",
        'ĳ' => "ij",
        'ĵ' => "j",
        'ķ' => "k",
        'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => "l",
        'ñ' | 'ń' | 'ņ' | 'ň' => "n",
        'ò'..='ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => "o",
        'œ' => "oe",
        'ŕ' | 'ŗ' | 'ř' => "r",
        'ś' | 'ŝ' | 'ş' | 'š' => "s",
        'ß' => "ss",
        'ţ' | 'ť' | 'ŧ' => "t",
        'þ' => "th",
        'ù'..='ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => "u",
        'ŵ' => "w",
        'ý' | 'ÿ' | 'ŷ' => "y",
        'ź' | 'ż' | 'ž' => "z",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::{plain, slug};

    #[test]
    fn names_compare_without_case_or_accents() {
        assert_eq!(plain("Orçamento COZINHA.txt"), "orcamento cozinha.txt");
        assert_eq!(plain("orc\u{327}amento"), "orcamento");
        assert_eq!(plain("日本 2.txt"), "日本 2.txt");
    }

    #[test]
    fn slugs_are_lowercase_words_joined_by_single_hyphens() {
        assert_eq!(slug("Security Reviewer!", 60), "security-reviewer");
        assert_eq!(slug("  Weather & Notes!  ", 60), "weather-notes");
        assert_eq!(
            slug("Café — Menu", 60),
            "cafe-menu",
            "accented letters lose their accent"
        );
        assert_eq!(slug("日本 語", 60), "", "other scripts only separate words");
        assert_eq!(slug("!!!", 60), "");
    }

    #[test]
    fn accented_latin_letters_become_plain_letters() {
        assert_eq!(
            slug("Adicionar função de IVA com teste", 48),
            "adicionar-funcao-de-iva-com-teste"
        );
        assert_eq!(
            slug("Documentar o módulo do carrinho", 48),
            "documentar-o-modulo-do-carrinho"
        );
        assert_eq!(slug("Traduzir à ÇÃO", 48), "traduzir-a-cao");
        assert_eq!(slug("Straße Œuvre Łódź", 48), "strasse-oeuvre-lodz");
        assert_eq!(slug("Ñandú", 48), "nandu");
    }

    #[test]
    fn a_cut_never_ends_in_a_hyphen() {
        assert_eq!(slug("abc def", 4), "abc");
        assert_eq!(slug("abcdef", 3), "abc");
    }
}
