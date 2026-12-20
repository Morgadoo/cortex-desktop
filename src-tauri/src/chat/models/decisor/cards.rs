//! Draft-only Decisor question. Never enter the logged pipeline or fall through to a model.
use super::{vectors::Sums, Decision, Opt, Question, Tier};
use serde::Serialize;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Card {
    Routine,
    Project,
    Note,
    Private,
    Code,
    Search,
    Calendar,
    None,
}

struct Entry {
    id: Card,
    description: &'static str,
    cues: &'static str,
    examples: &'static [&'static str],
}
use Card::*;
const REGISTRY: &[Entry] = &[
    Entry {
        id: Routine,
        cues: "remind reminder routine lembra recorda lembrete rotina recuérdame rappelle erinnere",
        description: "Schedule a reminder or routine",
        examples: &[
            "remind me tomorrow",
            "set a reminder",
            "create a routine",
            "lembra-me amanhã",
            "cria um lembrete",
            "nova rotina diária",
            "recorda-me hoje",
            "recuérdame mañana",
            "rappelle-moi demain",
            "erinnere mich morgen",
        ],
    },
    Entry {
        id: Project,
        cues: "project projeto proyecto projet projekt",
        description: "Open a project",
        examples: &[
            "open project",
            "open my project",
            "abre o projeto",
            "abrir projeto",
            "abra o projeto",
            "abre el proyecto",
            "ouvre le projet",
            "öffne das projekt",
        ],
    },
    Entry {
        id: Note,
        cues: "note nota notiz",
        description: "Draft a vault note",
        examples: &[
            "new note about",
            "create a note",
            "take a note",
            "save a note",
            "nova nota sobre",
            "cria uma nota",
            "guarda uma nota",
            "nueva nota sobre",
            "nouvelle note sur",
            "neue notiz zu",
        ],
    },
    Entry {
        id: Private,
        cues: "private privado privé privaten",
        description: "Switch to private mode",
        examples: &[
            "switch to private mode",
            "enable private mode",
            "go private now",
            "ativa o modo privado",
            "muda para privado",
            "activar modo privado",
            "activer le mode privé",
            "privaten modus aktivieren",
        ],
    },
    Entry {
        id: Code,
        cues: "code coding código programa",
        description: "Start a Code task in a folder",
        examples: &[
            "start a code task",
            "new coding task",
            "code in folder",
            "nova tarefa de código",
            "programa na pasta",
            "inicia código na pasta",
            "tarea de código en carpeta",
            "tâche de code dans dossier",
            "code aufgabe im ordner",
        ],
    },
    Entry {
        id: Search,
        cues: "chats notes conversas notas conversations notizen",
        description: "Search chats and notes",
        examples: &[
            "search my chats",
            "find in notes",
            "search my notes",
            "pesquisa nas conversas",
            "procura nas notas",
            "pesquisar nos chats",
            "busca en notas",
            "cherche dans mes conversations",
            "suche in notizen",
        ],
    },
    Entry {
        id: Calendar,
        cues: "meeting event reunião evento reunión réunion termin",
        description: "Schedule a calendar event",
        examples: &[
            "book a meeting",
            "schedule an event",
            "calendar event tomorrow",
            "marca uma reunião",
            "agenda um evento",
            "agendar uma reunião",
            "programa una reunión",
            "planifie une réunion",
            "termin planen morgen",
        ],
    },
    Entry {
        id: None,
        cues: "",
        description: "None, just chat",
        examples: &[
            "what is this",
            "how do I",
            "explain the difference",
            "como se faz",
            "o que significa",
            "explica a diferença",
            "tell me about",
            "write a story",
            "escreve um texto",
        ],
    },
];

// A short prefix reduces noise from the unbounded slot values after an imperative.
fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphabetic())
        .filter(|s| {
            !matches!(
                *s,
                "" | "a"
                    | "an"
                    | "the"
                    | "my"
                    | "me"
                    | "to"
                    | "o"
                    | "uma"
                    | "um"
                    | "de"
                    | "para"
                    | "por"
                    | "please"
                    | "favor"
                    | "can"
                    | "you"
                    | "podes"
                    | "tomorrow"
                    | "amanhã"
                    | "about"
                    | "sobre"
                    | "now"
                    | "hoje"
                    | "mañana"
                    | "morgen"
                    | "demain"
            )
        })
        .take(4)
        .map(str::to_owned)
        .collect()
}

pub(crate) struct Cards {
    question: Question,
    vocabulary: Vec<String>,
    sums: Sums,
}
impl Default for Cards {
    fn default() -> Self {
        let mut vocabulary: Vec<_> = REGISTRY
            .iter()
            .flat_map(|e| e.examples.iter().flat_map(|s| words(s)))
            .collect();
        vocabulary.sort();
        vocabulary.dedup();
        let question = Question {
            id: "composer_card".into(),
            text: "Which action card fits this draft?".into(),
            options: REGISTRY
                .iter()
                .map(|e| Opt {
                    name: format!("{:?}", e.id),
                    description: e.description.into(),
                })
                .collect(),
            threshold: 0.85,
            heuristic: Option::None,
        };
        let mut cards = Self {
            question,
            vocabulary,
            sums: Sums::new("composer-lexical-v1"),
        };
        for (i, entry) in REGISTRY.iter().enumerate() {
            for example in entry.examples {
                let v = cards.vector(example);
                cards
                    .sums
                    .add(&cards.question.id, &cards.question.options[i].name, &v);
            }
        }
        cards
    }
}
impl Cards {
    fn vector(&self, text: &str) -> Vec<f32> {
        let mut v = vec![0.; self.vocabulary.len()];
        for w in words(text) {
            if let Ok(i) = self.vocabulary.binary_search(&w) {
                v[i] = 1.;
            }
        }
        v
    }
    pub(crate) fn suggest(&self, text: &str) -> Option<(Card, f64)> {
        if text.len() > 4096 || text.split_whitespace().take(3).count() < 3 || text.contains('?') {
            return Option::None;
        }
        let v = self.vector(text);
        // Require an intent word near the start. A shared verb like “create” or a
        // preposition on its own can otherwise produce a high softmax score.
        let prefix = words(text);
        if !prefix
            .first()
            .is_some_and(|word| self.vocabulary.binary_search(word).is_ok())
        {
            return Option::None;
        }
        let guess = self.sums.guess(&self.question, &v)?;
        let decision = Decision::new(
            &self.question,
            Tier::Local,
            guess.probabilities.clone(),
            guess.probabilities,
        );
        let card = &REGISTRY[decision.chosen];
        let cue = card
            .cues
            .split_whitespace()
            .any(|c| prefix.iter().any(|w| w == c));
        (cue && decision.confident).then_some((card.id, decision.top()))
    }
}

#[cfg(test)]
mod tests;
