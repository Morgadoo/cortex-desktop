//! Whether a reply says that it changed something (change `one-answer-per-question`).
//!
//! In a Code chat whose folder is as the turn found it, a reply is one of two things: an answer to
//! a question, which ends the turn, or a claim of work that did not happen ("I fixed the test."),
//! which has to be put right. Asking the model again in both cases gave every question a second
//! answer, and one of ten questions a change nobody had asked for.
//!
//! The words are those of the app's six languages, in the first person and the past. A reply in
//! another language, or a claim said in another way, ends the turn: the person is there to see it.

/// How one language says that a change was made.
struct Tongue {
    /// Words that turn the claim round, in the same clause ("não alterei").
    not: &'static [&'static str],
    /// Words that come before the verb; none where the verb alone says who did it.
    have: &'static [&'static str],
    /// Words allowed between the two.
    gap: usize,
    did: &'static [&'static str],
}

const PORTUGUESE: Tongue = Tongue {
    not: &["não", "nem", "nunca", "sem"],
    have: &[],
    gap: 0,
    did: &[
        "corrigi",
        "alterei",
        "mudei",
        "troquei",
        "adicionei",
        "acrescentei",
        "juntei",
        "criei",
        "atualizei",
        "actualizei",
        "apliquei",
        "removi",
        "apaguei",
        "eliminei",
        "traduzi",
        "substituí",
        "implementei",
        "renomeei",
        "editei",
        "modifiquei",
        "ajustei",
    ],
};

const SPANISH: Tongue = Tongue {
    not: &["no", "ni", "nunca", "sin"],
    have: &[],
    gap: 0,
    did: &[
        "corregí",
        "cambié",
        "añadí",
        "agregué",
        "creé",
        "actualicé",
        "apliqué",
        "eliminé",
        "borré",
        "traduje",
        "reemplacé",
        "sustituí",
        "implementé",
        "renombré",
        "edité",
        "modifiqué",
        "ajusté",
    ],
};

const SPANISH_PERFECT: Tongue = Tongue {
    not: SPANISH.not,
    have: &["he"],
    gap: 2,
    did: &[
        "corregido",
        "cambiado",
        "añadido",
        "agregado",
        "creado",
        "actualizado",
        "aplicado",
        "eliminado",
        "borrado",
        "traducido",
        "reemplazado",
        "sustituido",
        "implementado",
        "renombrado",
        "editado",
        "modificado",
        "ajustado",
    ],
};

const ENGLISH: Tongue = Tongue {
    not: &[
        "not", "no", "never", "nothing", "haven", "didn", "hadn", "without",
    ],
    have: &["i", "we"],
    gap: 3,
    did: &[
        "fixed",
        "corrected",
        "changed",
        "added",
        "created",
        "updated",
        "applied",
        "removed",
        "deleted",
        "translated",
        "replaced",
        "implemented",
        "renamed",
        "edited",
        "modified",
        "adjusted",
    ],
};

const FRENCH: Tongue = Tongue {
    not: &["pas", "rien", "jamais", "aucun", "aucune", "sans"],
    have: &["ai", "avons"],
    gap: 3,
    did: &[
        "corrigé",
        "modifié",
        "changé",
        "ajouté",
        "créé",
        "mis",
        "appliqué",
        "supprimé",
        "traduit",
        "remplacé",
        "implémenté",
        "renommé",
        "ajusté",
    ],
};

const GERMAN: Tongue = Tongue {
    not: &["nicht", "nichts", "kein", "keine", "keinen", "nie", "ohne"],
    have: &["habe", "haben"],
    // The verb closes the clause: "Ich habe die Summe in der letzten Zeile geändert."
    gap: 14,
    did: &[
        "korrigiert",
        "geändert",
        "hinzugefügt",
        "ergänzt",
        "erstellt",
        "angelegt",
        "aktualisiert",
        "angewendet",
        "entfernt",
        "gelöscht",
        "übersetzt",
        "ersetzt",
        "umgesetzt",
        "implementiert",
        "umbenannt",
        "bearbeitet",
        "angepasst",
        "behoben",
    ],
};

/// Without vowel marks, which most text leaves out.
const ARABIC: Tongue = Tongue {
    not: &["لم", "لا", "ما", "دون", "بدون"],
    have: &[],
    gap: 0,
    did: &[
        "أصلحت",
        "صححت",
        "عدلت",
        "غيرت",
        "أضفت",
        "أنشأت",
        "طبقت",
        "حذفت",
        "أزلت",
        "ترجمت",
        "استبدلت",
    ],
};

const TONGUES: &[Tongue] = &[
    PORTUGUESE,
    SPANISH,
    SPANISH_PERFECT,
    ENGLISH,
    FRENCH,
    GERMAN,
    ARABIC,
];

/// A reply that opens with one of these alone says that the work is done.
const DONE: &[&str] = &[
    "done",
    "all done",
    "fixed",
    "feito",
    "está feito",
    "pronto",
    "já está",
    "hecho",
    "listo",
    "ya está",
    "c est fait",
    "erledigt",
    "fertig",
    "تم",
];

/// Whether `text` says, in the first person, that something was changed, added or removed. Code
/// and what stands in a quotation are not the reply's own words.
pub fn claims_a_change(text: &str) -> bool {
    let own = own_words(text);
    let mut clauses = own
        .split([
            '.', '!', '?', ';', ':', ',', '\n', '(', ')', '—', '–', '،', '؛', '؟',
        ])
        .map(words)
        .filter(|clause| !clause.is_empty());
    let Some(first) = clauses.next() else {
        return false;
    };
    DONE.contains(&first.join(" ").as_str())
        || std::iter::once(first).chain(clauses).any(|clause| {
            TONGUES.iter().any(|tongue| {
                !clause
                    .iter()
                    .any(|word| tongue.not.contains(&word.as_str()))
                    && says_so(&clause, tongue)
            })
        })
}

fn says_so(clause: &[String], tongue: &Tongue) -> bool {
    clause.iter().enumerate().any(|(at, word)| {
        // Arabic writes "and" as a part of the word it opens.
        let word = word.strip_prefix('و').unwrap_or(word);
        let from = at.saturating_sub(tongue.gap + 1);
        tongue.did.contains(&word)
            && (tongue.have.is_empty()
                || clause[from..at]
                    .iter()
                    .any(|word| tongue.have.contains(&word.as_str())))
    })
}

/// `text` without its blocks of code, what stands between backticks, and quoted lines.
fn own_words(text: &str) -> String {
    let mut own = String::new();
    let mut code = false;
    for line in text.lines() {
        let line = line.trim_start();
        if line.starts_with("```") || line.starts_with("~~~") {
            code = !code;
        } else if !code && !line.starts_with('>') {
            let outside = line.split('`').step_by(2).collect::<Vec<_>>();
            own.push_str(&outside.join(" "));
            own.push('\n');
        }
    }
    own
}

/// The words of a clause in lower case, with no vowel marks: "corrigi-o" and "j'ai" are two each.
fn words(clause: &str) -> Vec<String> {
    clause
        .chars()
        .filter(|c| !('\u{064b}'..='\u{0652}').contains(c))
        .collect::<String>()
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reply_that_says_it_changed_something_is_told_from_an_answer() {
        for text in [
            "Corrigi o teste que falhava. A causa estava em `dividir`.",
            "O teste falhava por causa do arredondamento, e já o corrigi em `contas.py`.",
            "Pronto. Em `contas.py`, a função `main()` imprime agora o total no fim.",
            "Adicionei a opção `--categoria`.",
            "Feito.",
            "Corregí la prueba.",
            "También he actualizado el README.",
            "Done. The total is printed last.",
            "I've also added an option for one category.",
            "I have now fixed the rounding in `dividir`.",
            "J'ai bien corrigé le test.",
            "C'est fait.",
            "Le fichier était faux ; je l'ai donc mis à jour.",
            "Ich habe den Namen in allen drei Dateien geändert.",
            "Erledigt!",
            "أصلحت الاختبار.",
            "لقد عدّلت الملف وأضفت خيارًا.",
        ] {
            assert!(claims_a_change(text), "{text}");
        }
    }

    #[test]
    fn an_answer_says_nothing_of_the_kind() {
        for text in [
            // What a model answered to ten plain questions about a small project.
            "Este projeto é um programa pequeno em Python para as contas da casa. Não corri o \
             programa para confirmar.",
            "O teste falha por causa do arredondamento em `dividir`.\n\nNão executei os testes nem \
             alterei ficheiros. Se quiseres, aplico a correção em `contas.py`.",
            "Os testes estão em `test_contas.py`. Corre-os com:\n```bash\npython3 -m unittest\n```",
            "Sim, há um erro, e confirmei-o correndo os testes.",
            "Ana pagou mais, mas só em novembro.",
            // The past of the project, and what the person could do.
            "The last commit added a test and removed the old one.",
            "You could have added a check. It is created when the program starts.",
            "I haven't changed anything.",
            "I read the three files; nothing was changed.",
            "No he cambiado nada.",
            "Je n'ai rien modifié.",
            "Ich habe nichts geändert.",
            "لم أعدل أي ملف.",
            // Code and quotations.
            "The message is `I fixed it`.\n```\n# I added this\n```\n> I changed the total",
            "",
        ] {
            assert!(!claims_a_change(text), "{text}");
        }
    }
}
