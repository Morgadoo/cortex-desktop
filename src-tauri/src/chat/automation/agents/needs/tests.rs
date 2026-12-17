//! Detecting what a described agent needs, in Portuguese and English, and the case of `ux-47`.

use super::*;

fn sure(text: &str) -> Vec<Connection> {
    detect(text, &[]).sure
}

fn daily(time: &str) -> Option<Frequency> {
    Some(Frequency::Daily { time: time.into() })
}

#[test]
fn the_email_agent_of_ux_47_needs_email_and_runs_every_morning() {
    let d = detect(
        "um agente que lê os meus emails todas as manhãs e me resume",
        &[],
    );
    assert_eq!(d.sure, vec![Connection::Email]);
    assert!(d.unclear.is_empty());
    assert_eq!(d.schedule, daily("08:00"));
    // The report's own sentence, from the small online shop.
    let shop = detect(
        "Tenho uma pequena loja online. Todas as manhãs lê os meus emails e diz-me o que é urgente.",
        &[],
    );
    assert!(shop.sure.contains(&Connection::Email));
    assert_eq!(shop.schedule, daily("08:00"));
}

#[test]
fn portuguese_descriptions() {
    assert_eq!(
        sure("Vê a minha agenda e lembra-me das reuniões"),
        vec![Connection::Calendar]
    );
    assert_eq!(
        sure("Resume as notícias de tecnologia"),
        vec![Connection::Web]
    );
    assert_eq!(
        sure("Organiza os ficheiros PDF da pasta Faturas"),
        vec![Connection::Files]
    );
    assert_eq!(
        sure("Lê o correio eletrónico e marca compromissos no calendário"),
        vec![Connection::Email, Connection::Calendar]
    );
    assert!(sure("Ajuda-me a escrever poemas").is_empty());
}

#[test]
fn english_descriptions() {
    assert_eq!(
        sure("Check my inbox and draft replies"),
        vec![Connection::Email]
    );
    assert_eq!(
        sure("Prepare me for tomorrow's meetings"),
        vec![Connection::Calendar]
    );
    assert_eq!(
        sure("Every morning, check what my three competitors shipped"),
        vec![Connection::Web]
    );
    assert_eq!(
        sure("Summarise the CSV files I drop in a folder"),
        vec![Connection::Files]
    );
    assert_eq!(sure("Read my e-mail"), vec![Connection::Email]);
}

#[test]
fn other_languages_are_read_too() {
    assert_eq!(sure("Lee mi correo cada mañana"), vec![Connection::Email]);
    assert_eq!(sure("Lis mes courriels"), vec![Connection::Email]);
    assert_eq!(sure("Prüfe meinen Kalender"), vec![Connection::Calendar]);
}

#[test]
fn false_friends_do_not_match() {
    // "small" holds "mail", "newsletter" holds "news", "pasta" is food here.
    let d = detect("small reports about pasta recipes from the web", &[]);
    assert_eq!(d.sure, vec![Connection::Web]);
    assert!(!d.sure.contains(&Connection::Email));
    assert!(!d.sure.contains(&Connection::Files));
    assert!(sure("a gmailbox emailing smallmail").is_empty());
}

#[test]
fn hints_are_unclear_not_sure() {
    let d = detect("summarise my messages", &[]);
    assert!(d.sure.is_empty());
    assert_eq!(d.unclear, vec![Connection::Email]);
    let d = detect("faz pesquisa sobre preços", &[]);
    assert_eq!(d.unclear, vec![Connection::Web]);
}

#[test]
fn template_tools_name_their_connections() {
    let tools: Vec<String> = [
        "calendar_events",
        "find_contact",
        "web_search",
        "email__send_message",
    ]
    .map(String::from)
    .to_vec();
    let d = detect("Prepares a brief", &tools);
    assert_eq!(
        d.sure,
        vec![Connection::Email, Connection::Calendar, Connection::Web]
    );
    let files = detect("x", &["filesystem".to_string()]);
    assert_eq!(files.sure, vec![Connection::Files]);
}

#[test]
fn schedules_from_the_text() {
    let s = |t: &str| detect(t, &[]).schedule;
    assert_eq!(s("every morning send me the news"), daily("08:00"));
    assert_eq!(s("todas as noites faz um resumo"), daily("19:00"));
    assert_eq!(s("todos os dias"), daily("09:00"));
    assert_eq!(s("daily at 7:30"), daily("07:30"));
    assert_eq!(s("todas as manhãs às 7h"), daily("07:00"));
    assert_eq!(s("every day at 6pm"), daily("18:00"));
    assert_eq!(
        s("nos dias úteis de manhã"),
        Some(Frequency::Weekly {
            days: vec![0, 1, 2, 3, 4],
            time: "08:00".into()
        })
    );
    assert_eq!(
        s("todas as segundas e sextas"),
        Some(Frequency::Weekly {
            days: vec![0, 4],
            time: "09:00".into()
        })
    );
    assert_eq!(
        s("on Mondays"),
        Some(Frequency::Weekly {
            days: vec![0],
            time: "09:00".into()
        })
    );
    assert_eq!(
        s("weekly report"),
        Some(Frequency::Weekly {
            days: vec![0],
            time: "09:00".into()
        })
    );
    assert_eq!(
        s("todos os meses"),
        Some(Frequency::Monthly {
            day: 1,
            time: "09:00".into()
        })
    );
    // No schedule words: only when asked. "segunda" alone is "second", "às 5" is not a time.
    assert_eq!(s("lê a segunda parte do relatório"), None);
    assert_eq!(s("resume as 5 notícias mais importantes"), None);
    assert_eq!(s("help me write"), None);
}

#[tokio::test]
async fn a_hint_stays_a_suggestion_when_no_tier_answers() {
    // No local model is served: the Decisor has nothing to ask, so the hint is unticked.
    let decisor = Decisor::new();
    let out = needs("summarise my messages every evening", &[], Some(&decisor)).await;
    assert_eq!(
        out.needs,
        vec![Need {
            connection: Connection::Email,
            sure: false
        }]
    );
    assert_eq!(out.schedule, daily("19:00"));
    let without = needs("summarise my messages", &[], None).await;
    assert_eq!(
        without.needs,
        vec![Need {
            connection: Connection::Email,
            sure: false
        }]
    );
}

#[tokio::test]
async fn needs_come_in_connection_order() {
    let out = needs("lê os emails e pesquisa", &["filesystem".into()], None).await;
    assert_eq!(
        out.needs,
        vec![
            Need {
                connection: Connection::Email,
                sure: true
            },
            Need {
                connection: Connection::Web,
                sure: false
            },
            Need {
                connection: Connection::Files,
                sure: true
            },
        ]
    );
}
