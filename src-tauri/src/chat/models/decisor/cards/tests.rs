use super::*;
use crate::chat::decisor::vectors;
use std::time::Instant;

#[test]
fn examples_do_not_collide() {
    let cards = Cards::default();
    let mut max: f64 = 0.;
    for (i, e) in REGISTRY.iter().enumerate() {
        for phrase in e.examples {
            let v = vectors::unit(&cards.vector(&words(phrase)));
            for (j, other) in cards.question.options.iter().enumerate() {
                if i == j {
                    continue;
                }
                let sum = &cards.sums.questions[&cards.question.id][&other.name].sum;
                let similarity = vectors::dot(&v, &vectors::unit(sum));
                max = max.max(similarity);
                assert!(
                    similarity < 0.25,
                    "{:?} vs {}: {similarity}",
                    e.id,
                    other.name
                );
            }
        }
    }
    println!("Maximum cross-option cosine {max:.4}");
}

#[test]
fn incomplete_or_short_has_no_answer() {
    let mut cards = Cards::default();
    assert!(cards.suggest("new note").is_none());
    assert_eq!(cards.suggest("remind me tomorrow at 9").unwrap().0, Routine);
    assert_eq!(
        cards
            .suggest("book a meeting with Ana on Friday at 2pm")
            .unwrap()
            .0,
        Calendar
    );
    assert!(cards.suggest("explain private mode").is_none());
    assert!(cards.suggest("como funciona uma rotina").is_none());
    cards.sums.questions.clear();
    assert!(cards.suggest("open project Delta").is_none());
}

// Synthetic prompts held apart from the examples that build the sums.
const HELD_OUT: &[(Card, &[&str])] = &[
    (
        Routine,
        &[
            "remind me at noon",
            "set a reminder for lunch",
            "please remind me to read",
            "create a daily routine",
            "remind me on Friday",
            "schedule a reminder at six",
            "ping me after work",
            "new routine every Monday",
            "lembra-me de pagar a renda",
            "cria um lembrete para sexta",
            "nova rotina para segunda",
            "recorda-me de ligar amanhã",
            "avisa-me às seis",
            "lembrete para as nove",
            "cria uma rotina semanal",
        ],
    ),
    (
        Project,
        &[
            "open the project North",
            "open project Blue Sky",
            "go to project River",
            "please open my project Sun",
            "switch to project Park",
            "open the Delta project",
            "load project Red",
            "open my project docs",
            "abre o projeto Sol",
            "abrir o projeto Norte",
            "abre projeto Novo Dia",
            "podes abrir o projeto Lua",
            "muda para o projeto Verde",
            "ir para projeto Mar",
            "abra o projeto Azul",
        ],
    ),
    (
        Note,
        &[
            "new note for lunch",
            "take a note on travel",
            "create a note called Plan",
            "save a note in my vault",
            "make a note of this",
            "write a new note",
            "new vault note Ideas",
            "note this down please",
            "nova nota de viagens",
            "cria uma nota chamada Ideias",
            "guarda uma nota no cofre",
            "escreve uma nota sobre livros",
            "adiciona nota de compras",
            "nota nova da viagem",
            "cria nota para amanhã",
        ],
    ),
    (
        Private,
        &[
            "turn on private mode",
            "switch to private please",
            "enable private chat",
            "go private for this",
            "activate private mode",
            "use private mode now",
            "private mode please",
            "switch this to private",
            "ativa o modo privado agora",
            "muda para modo privado",
            "modo privado por favor",
            "passa para privado",
            "ativar modo privado",
            "muda este chat para privado",
            "quero conversar em privado",
        ],
    ),
    (
        Code,
        &[
            "start code task in demo",
            "new coding task in test",
            "start a code task in src",
            "code in folder samples",
            "open code task for docs",
            "fix code in folder demo",
            "new code task here",
            "start coding in repo",
            "nova tarefa de código em app",
            "programa na pasta web",
            "inicia tarefa de código em testes",
            "inicia código na pasta site",
            "cria tarefa de código no core",
            "nova tarefa de código na pasta demo",
            "trabalha no código em src",
        ],
    ),
    (
        Search,
        &[
            "search my chats and notes for apples",
            "find invoices in notes",
            "search notes for dates",
            "search chats about travel",
            "look up coffee in chats",
            "find rain in my chats",
            "search my notes for tea",
            "find in chats and notes costs",
            "pesquisa nas conversas e notas por pão",
            "procura nas notas leite",
            "pesquisar nos chats por ontem",
            "procura nas conversas a viagem",
            "encontra livros nas notas",
            "pesquisa nas notas por sol",
            "procura nos chats café",
        ],
    ),
    (
        Calendar,
        &[
            "book a meeting with Sam",
            "schedule an event on Monday",
            "add calendar event lunch",
            "set up a meeting",
            "book a team meeting",
            "schedule a meeting at ten",
            "new calendar event dinner",
            "plan a meeting tomorrow",
            "marca uma reunião para hoje",
            "agenda um evento na sexta",
            "agendar reunião com a equipa",
            "cria um evento amanhã",
            "marca reunião às onze",
            "agenda reunião para segunda",
            "novo evento no calendário",
        ],
    ),
    (
        None,
        &[
            "tell me a joke",
            "what is private mode?",
            "how do I open a project",
            "explain this code please",
            "write a note for my teacher",
            "what day is tomorrow",
            "why is the sky blue",
            "can you explain reminders",
            "help me debug this",
            "the meeting went well",
            "summarize the project plan",
            "write me a poem",
            "search the web for bikes",
            "create a table please",
            "how are you today",
            "como se faz um bolo",
            "explica o modo privado",
            "o que é uma nota?",
            "conta uma história curta",
            "faz um resumo disto",
            "escreve um poema sobre chuva",
            "explica este código em detalhe",
            "a reunião correu bem",
            "como abrir o projeto",
            "gosto de ler livros",
            "qual é a capital",
            "pesquisa na internet por carros",
            "cria uma tabela simples",
            "amanhã vai chover muito",
            "quanto é dois mais dois",
        ],
    ),
];

#[test]
fn held_out_accuracy_and_latency() {
    let cards = Cards::default();
    let mut correct = 0;
    let mut times = Vec::new();
    for &(id, set) in HELD_OUT {
        let mut hits = 0;
        assert_eq!(set.len(), if id == None { 30 } else { 15 });
        for &text in set {
            let start = Instant::now();
            let got = cards.suggest(text).map_or(None, |r| r.0);
            times.push(start.elapsed());
            hits += usize::from(got == id);
        }
        println!("{id:?}: {hits}");
        correct += hits;
    }
    times.sort();
    let p95 = times[times.len() * 95 / 100];
    println!("Accuracy {correct}/{}; p95 {p95:?}", times.len());
    assert_eq!(times.len(), 135);
    assert!(correct >= 100);
    assert!(p95.as_millis() < 50);
}
