//! What a new agent needs, read from how the user describes it (R6.7): the connections it must
//! reach (Email, Calendar, Web, Files) and the schedule the text implies ("todas as manhãs").
//!
//! Deterministic first: words in the interface's five languages, matched on word boundaries
//! with accents removed, and the tools a template or draft already has. Words that only hint at
//! a connection ("messages") may be put to the Decisor's local tier, never the cloud: the
//! description can be personal, and a hint is worth only a model the app already runs. With no
//! answer, a hint stays a suggestion the wizard shows unticked.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::chat::decisor::{self, Decisor, Opt, Question, State, Tier};
use crate::chat::tasks::Frequency;

/// A connection an agent can need, as the wizard offers it.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Connection {
    Email,
    Calendar,
    Web,
    Files,
}

impl Connection {
    const ALL: [Connection; 4] = [
        Connection::Email,
        Connection::Calendar,
        Connection::Web,
        Connection::Files,
    ];

    /// What the Decisor is asked about it, in English (small models read English best).
    fn question(self) -> &'static str {
        match self {
            Connection::Email => "Does an AI agent described like this need to read or send the user's email?",
            Connection::Calendar => "Does an AI agent described like this need to read the user's calendar?",
            Connection::Web => "Does an AI agent described like this need to search or read the web?",
            Connection::Files => "Does an AI agent described like this need to read the user's files on this computer?",
        }
    }

    /// Words that settle it. Folded: lower case, no accents, words split on anything else.
    fn strong(self) -> &'static [&'static str] {
        match self {
            Connection::Email => &[
                "email",
                "emails",
                "e mail",
                "e mails",
                "mail",
                "mails",
                "correio",
                "correio eletronico",
                "caixa de entrada",
                "inbox",
                "gmail",
                "outlook",
                "hotmail",
                "protonmail",
                "proton mail",
                "correo",
                "correos",
                "correo electronico",
                "bandeja de entrada",
                "courriel",
                "courriels",
                "boite de reception",
                "posteingang",
                "imap",
            ],
            Connection::Calendar => &[
                "calendario",
                "calendarios",
                "calendar",
                "calendars",
                "agenda",
                "reuniao",
                "reunioes",
                "meeting",
                "meetings",
                "appointment",
                "appointments",
                "compromisso",
                "compromissos",
                "cita",
                "citas",
                "reunion",
                "reuniones",
                "reunions",
                "rendez vous",
                "termin",
                "termine",
                "kalender",
                "besprechung",
                "besprechungen",
            ],
            Connection::Web => &[
                "web",
                "internet",
                "site",
                "sites",
                "website",
                "websites",
                "sitio web",
                "noticias",
                "news",
                "google",
                "hacker news",
                "rss",
                "blog",
                "blogs",
                "pagina web",
                "paginas web",
                "actualites",
                "nachrichten",
                "concorrentes",
                "competitors",
                "competidores",
                "concurrents",
                "konkurrenten",
            ],
            Connection::Files => &[
                "ficheiro",
                "ficheiros",
                "arquivo",
                "arquivos",
                "file",
                "files",
                "folder",
                "folders",
                "documento",
                "documentos",
                "document",
                "documents",
                "pdf",
                "pdfs",
                "csv",
                "spreadsheet",
                "spreadsheets",
                "folha de calculo",
                "folhas de calculo",
                "excel",
                "carpeta",
                "carpetas",
                "fichier",
                "fichiers",
                "datei",
                "dateien",
                "ordner",
            ],
        }
    }

    /// Words that only hint at it: put to the Decisor, or offered unticked.
    fn weak(self) -> &'static [&'static str] {
        match self {
            Connection::Email => &[
                "mensagem",
                "mensagens",
                "message",
                "messages",
                "mensaje",
                "mensajes",
                "correspondencia",
                "newsletter",
                "newsletters",
            ],
            Connection::Calendar => &[
                "eventos",
                "events",
                "evenements",
                "horario",
                "horarios",
                "aniversarios",
                "birthdays",
            ],
            Connection::Web => &[
                "online",
                "pesquisa",
                "pesquisar",
                "pesquisas",
                "research",
                "search",
                "investiga",
                "investigar",
                "buscar",
                "recherche",
                "recherches",
                "suche",
                "recherchieren",
                "precos",
                "prices",
            ],
            Connection::Files => &[
                "pasta",
                "pastas",
                "dossier",
                "dossiers",
                "notas",
                "notes",
                "relatorios antigos",
            ],
        }
    }

    /// Tools that, already on an agent, say it needs this connection.
    fn tools(self) -> &'static [&'static str] {
        match self {
            Connection::Email => &["email"],
            Connection::Calendar => &["calendar_events", "find_contact"],
            Connection::Web => &["web_search", "browser", "browser_view", "browser_act"],
            Connection::Files => &["filesystem", "read_document"],
        }
    }
}

/// One connection the description needs, and whether that is sure or only a suggestion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Need {
    pub connection: Connection,
    /// Said in so many words, by a tool it has, or confirmed by the Decisor; a suggestion if not.
    pub sure: bool,
}

/// What the wizard offers on its second and third steps.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct AgentNeeds {
    pub needs: Vec<Need>,
    /// The schedule the text implies; none when it implies none.
    pub schedule: Option<Frequency>,
}

/// The deterministic reading: sure connections, hinted ones, and the schedule.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::chat) struct Detected {
    pub sure: Vec<Connection>,
    pub unclear: Vec<Connection>,
    pub schedule: Option<Frequency>,
}

/// The text as words to match: lower case, accents removed, one space between words.
fn fold(text: &str) -> String {
    let plain: String = text
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            'ß' => 's',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        })
        .collect();
    format!(
        " {} ",
        plain.split_whitespace().collect::<Vec<_>>().join(" ")
    )
}

/// Whether the folded text holds `phrase` as whole words.
fn has(folded: &str, phrase: &str) -> bool {
    folded.contains(&format!(" {phrase} "))
}

fn any(folded: &str, phrases: &[&str]) -> bool {
    phrases.iter().any(|p| has(folded, p))
}

/// What `text` and the agent's `tools` say it needs, without any model.
pub(in crate::chat) fn detect(text: &str, tools: &[String]) -> Detected {
    let folded = fold(text);
    let mut sure = Vec::new();
    let mut unclear = Vec::new();
    for connection in Connection::ALL {
        let by_tool = tools.iter().any(|t| {
            let connector = t.split_once("__").map_or(t.as_str(), |(c, _)| c);
            connection.tools().contains(&connector)
        });
        if by_tool || any(&folded, connection.strong()) {
            sure.push(connection);
        } else if any(&folded, connection.weak()) {
            unclear.push(connection);
        }
    }
    Detected {
        sure,
        unclear,
        schedule: schedule(&folded),
    }
}

const MORNING_EVERY: &[&str] = &[
    "todas as manhas",
    "cada manha",
    "every morning",
    "each morning",
    "todas las mananas",
    "cada manana",
    "chaque matin",
    "tous les matins",
    "jeden morgen",
    "morgens",
];
const EVENING_EVERY: &[&str] = &[
    "todas as noites",
    "cada noite",
    "todos os fins de tarde",
    "every evening",
    "every night",
    "each evening",
    "todas las noches",
    "cada noche",
    "chaque soir",
    "tous les soirs",
    "jeden abend",
    "abends",
];
const MORNING: &[&str] = &[
    "manha", "manhas", "morning", "mornings", "manana", "mananas", "matin", "matins", "morgen",
];
const EVENING: &[&str] = &[
    "noite", "noites", "evening", "evenings", "night", "noche", "noches", "soir", "soirs", "abend",
];
const DAILY: &[&str] = &[
    "todos os dias",
    "diariamente",
    "diario",
    "diaria",
    "every day",
    "everyday",
    "daily",
    "each day",
    "todos los dias",
    "cada dia",
    "tous les jours",
    "chaque jour",
    "quotidien",
    "quotidienne",
    "quotidiennement",
    "taglich",
    "jeden tag",
];
const WEEKDAYS: &[&str] = &[
    "dias uteis",
    "weekdays",
    "every weekday",
    "dias laborables",
    "jours ouvres",
    "werktags",
    "de segunda a sexta",
    "monday to friday",
];
const WEEKLY: &[&str] = &[
    "todas as semanas",
    "cada semana",
    "semanalmente",
    "semanal",
    "every week",
    "weekly",
    "each week",
    "todas las semanas",
    "chaque semaine",
    "toutes les semaines",
    "hebdomadaire",
    "wochentlich",
    "jede woche",
];
const MONTHLY: &[&str] = &[
    "todos os meses",
    "mensalmente",
    "mensal",
    "every month",
    "monthly",
    "each month",
    "cada mes",
    "todos los meses",
    "chaque mois",
    "tous les mois",
    "mensuel",
    "monatlich",
    "jeden monat",
];
/// Words before a weekday that make it recurring: "todas as segundas", "every Monday".
const EVERY: &[&str] = &[
    "every", "each", "todas", "todos", "cada", "tous", "toutes", "jeden", "jede", "as", "aos",
];
/// Weekday names, Monday first (the tasks' `days`: 0 = Monday).
const DAY_NAMES: [&[&str]; 7] = [
    &[
        "segunda", "segundas", "monday", "mondays", "lunes", "lundi", "lundis", "montag", "montags",
    ],
    &[
        "terca",
        "tercas",
        "tuesday",
        "tuesdays",
        "martes",
        "mardi",
        "mardis",
        "dienstag",
        "dienstags",
    ],
    &[
        "quarta",
        "quartas",
        "wednesday",
        "wednesdays",
        "miercoles",
        "mercredi",
        "mercredis",
        "mittwoch",
        "mittwochs",
    ],
    &[
        "quinta",
        "quintas",
        "thursday",
        "thursdays",
        "jueves",
        "jeudi",
        "jeudis",
        "donnerstag",
        "donnerstags",
    ],
    &[
        "sexta",
        "sextas",
        "friday",
        "fridays",
        "viernes",
        "vendredi",
        "vendredis",
        "freitag",
        "freitags",
    ],
    &[
        "sabado",
        "sabados",
        "saturday",
        "saturdays",
        "samedi",
        "samedis",
        "samstag",
        "samstags",
    ],
    &[
        "domingo",
        "domingos",
        "sunday",
        "sundays",
        "dimanche",
        "dimanches",
        "sonntag",
        "sonntags",
    ],
];

/// The weekdays named as recurring: after an "every" word ("todas as segundas", "every Monday")
/// or as an English plural ("on Mondays"). A bare "segunda" can mean "second", so it needs one.
fn recurring_days(folded: &str) -> Vec<u8> {
    let words: Vec<&str> = folded.split_whitespace().collect();
    let mut days = Vec::new();
    // "todas as segundas e sextas": a day right after a recurring one recurs too.
    let mut last: Option<usize> = None;
    for (i, word) in words.iter().enumerate() {
        let Some(day) = DAY_NAMES.iter().position(|names| names.contains(word)) else {
            continue;
        };
        let marked = words[i.saturating_sub(2)..i]
            .iter()
            .any(|w| EVERY.contains(w))
            || last.is_some_and(|l| i - l <= 2);
        if marked || word.ends_with("days") {
            last = Some(i);
            let day = day as u8;
            if !days.contains(&day) {
                days.push(day);
            }
        }
    }
    days.sort_unstable();
    days
}

/// A time written in the text: "às 7h", "7h30", "07:30", "7am", "at 7", "a las 7".
fn written_time(folded: &str) -> Option<(u32, u32)> {
    // Folding turned ":" into a space: "07:30" reads " 07 30 ".
    // "às 5" alone is too often "the 5 (news)": Portuguese needs "horas" after it.
    let patterns = [
        r" (\d{1,2}) ?h ?(\d{2})? ",
        r" (\d{1,2}) (\d{2}) ",
        r" (\d{1,2}) ?(am|pm) ",
        r" (?:at|um|a las|vers|as) (\d{1,2}) (?:horas|uhr|o clock) ",
    ];
    let compiled: Vec<regex::Regex> = patterns
        .iter()
        .filter_map(|p| regex::Regex::new(p).ok())
        .collect();
    for (i, re) in compiled.iter().enumerate() {
        let Some(caps) = re.captures(folded) else {
            continue;
        };
        let mut hour: u32 = caps.get(1)?.as_str().parse().ok()?;
        let mut minute = 0;
        match i {
            0 | 1 => {
                if let Some(m) = caps.get(2) {
                    minute = m.as_str().parse().ok()?;
                }
            }
            2 => {
                let pm = caps.get(2).is_some_and(|m| m.as_str() == "pm");
                if pm && hour < 12 {
                    hour += 12;
                } else if !pm && hour == 12 {
                    hour = 0;
                }
            }
            _ => {}
        }
        if hour < 24 && minute < 60 {
            return Some((hour, minute));
        }
    }
    None
}

/// The schedule the text implies, with the time it gives or the part of the day's default.
fn schedule(folded: &str) -> Option<Frequency> {
    let morning = any(folded, MORNING_EVERY) || any(folded, MORNING);
    let evening = any(folded, EVENING_EVERY) || any(folded, EVENING);
    let default = if morning {
        (8, 0)
    } else if evening {
        (19, 0)
    } else {
        (9, 0)
    };
    let (hour, minute) = written_time(folded).unwrap_or(default);
    let time = format!("{hour:02}:{minute:02}");
    let days = recurring_days(folded);
    if any(folded, WEEKDAYS) {
        return Some(Frequency::Weekly {
            days: vec![0, 1, 2, 3, 4],
            time,
        });
    }
    if !days.is_empty() {
        return Some(Frequency::Weekly { days, time });
    }
    if any(folded, MORNING_EVERY) || any(folded, EVENING_EVERY) || any(folded, DAILY) {
        return Some(Frequency::Daily { time });
    }
    if any(folded, WEEKLY) {
        return Some(Frequency::Weekly {
            days: vec![0],
            time,
        });
    }
    if any(folded, MONTHLY) {
        return Some(Frequency::Monthly { day: 1, time });
    }
    None
}

/// The yes/no question the Decisor's local tier is asked about one hinted connection.
fn question(connection: Connection) -> Question {
    Question {
        id: format!("agent_needs_{}", format!("{connection:?}").to_lowercase()),
        text: connection.question().into(),
        options: vec![
            Opt {
                name: "yes".into(),
                description: "it needs this to do its job".into(),
            },
            Opt {
                name: "no".into(),
                description: "it can do its job without it".into(),
            },
        ],
        threshold: 0.75,
        heuristic: None,
    }
}

/// The Decisor for hints: the local tier only, on a model the app already serves (it never
/// starts one), no cloud, and nothing recorded.
pub(in crate::chat) fn local_decisor() -> Decisor {
    Decisor::new().with_local(Arc::new(decisor::local::SidecarSource))
}

/// What the wizard offers: the deterministic reading, with each hint settled by `decisor` when
/// it gives a confident answer and kept as a suggestion when not (or with no `decisor`).
pub(in crate::chat) async fn needs(
    text: &str,
    tools: &[String],
    decisor: Option<&Decisor>,
) -> AgentNeeds {
    let detected = detect(text, tools);
    let mut needs: Vec<Need> = detected
        .sure
        .iter()
        .map(|&connection| Need {
            connection,
            sure: true,
        })
        .collect();
    let state = State::text(text.chars().take(2_000).collect::<String>());
    for connection in detected.unclear {
        let answer = match decisor {
            Some(d) => d.decide(&state, &[question(connection)]).await.pop(),
            None => None,
        };
        match answer {
            Some(a) if a.confident && a.tier != Tier::Cloud && a.chosen == 1 => {}
            Some(a) if a.confident && a.tier != Tier::Cloud && a.chosen == 0 => needs.push(Need {
                connection,
                sure: true,
            }),
            _ => needs.push(Need {
                connection,
                sure: false,
            }),
        }
    }
    needs.sort_by_key(|n| n.connection);
    AgentNeeds {
        needs,
        schedule: detected.schedule,
    }
}

#[cfg(test)]
mod tests;
