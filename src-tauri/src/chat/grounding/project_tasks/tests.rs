//! The task list's rules: what each operation does and refuses, the next step that only the
//! person sets, proposals that wait, reminders that fire once, and the overview of today.

use chrono::{Duration, NaiveDate, TimeZone};

use super::*;

fn at(hour: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 18, hour, 0, 0).unwrap()
}

fn added(list: &mut List, title: &str) -> String {
    list.add(title, Details::default(), AddedBy::Person, at(9))
        .unwrap()
}

#[test]
fn a_task_is_added_ticked_and_opened_again() {
    let mut list = List::default();
    assert!(list
        .add("  ", Details::default(), AddedBy::Person, at(9))
        .is_err());
    let id = added(&mut list, "Ligar  ao\nRui Silva");
    let task = list.get(&id).unwrap();
    assert_eq!(
        (task.title.as_str(), task.status),
        ("Ligar ao Rui Silva", Status::Open)
    );
    list.set_done(&id, true, at(10)).unwrap();
    let task = list.get(&id).unwrap();
    assert_eq!((task.status, task.done_at), (Status::Done, Some(at(10))));
    assert_eq!(list.open().count(), 0);
    list.set_done(&id, false, at(11)).unwrap();
    let task = list.get(&id).unwrap();
    assert_eq!((task.status, task.done_at), (Status::Open, None));
    assert!(list.set_done("nope", true, at(11)).is_err());
}

#[test]
fn only_the_person_sets_the_next_step_and_done_clears_it() {
    let mut list = List::default();
    let call = added(&mut list, "Ligar ao Rui");
    let send = added(&mut list, "Enviar a proposta");
    // Cortex only suggests: nothing is chosen.
    list.suggest_next(&send).unwrap();
    assert_eq!(list.next_step(), None);
    assert_eq!(list.suggested_next.as_deref(), Some(send.as_str()));
    // The person choosing answers the suggestion, whatever they chose.
    list.set_next(Some(&call)).unwrap();
    assert_eq!(list.next_step().map(|t| t.id.as_str()), Some(call.as_str()));
    assert_eq!(list.suggested_next, None);
    assert!(list.suggest_next(&call).is_err(), "already the next step");
    // Done: the project has no next step.
    list.set_done(&call, true, at(10)).unwrap();
    assert_eq!((list.next.clone(), list.next_step()), (None, None));
    assert!(list.set_next(Some(&call)).is_err(), "a done task");
    assert!(list.suggest_next(&call).is_err(), "a done task");
    // Deleting the next step, or the suggested one, clears it too.
    list.set_next(Some(&send)).unwrap();
    list.remove(&send).unwrap();
    assert_eq!(list.next, None);
    // Clearing is the person's too.
    let third = added(&mut list, "Rever o contrato");
    list.suggest_next(&third).unwrap();
    list.set_next(None).unwrap();
    assert_eq!(
        (list.next.clone(), list.suggested_next.clone()),
        (None, None)
    );
}

#[test]
fn a_proposal_waits_and_a_declined_one_does_not_come_back() {
    let mut list = List::default();
    let open = added(&mut list, "Enviar a proposta");
    assert_eq!(
        list.propose("enviar a PROPOSTA!", Details::default(), None, at(9)),
        None,
        "an open task has that title"
    );
    let a = list
        .propose(
            "Marcar reunião",
            Details::default(),
            Some("m".into()),
            at(9),
        )
        .unwrap();
    let b = list
        .propose("Rever o contrato", Details::default(), None, at(9))
        .unwrap();
    assert_eq!(
        list.propose("Marcar reunião", Details::default(), None, at(9)),
        None
    );
    // A proposal is not in the list, cannot be ticked, edited or made the next step.
    assert_eq!(
        list.open().map(|t| t.id.clone()).collect::<Vec<_>>(),
        vec![open.clone()]
    );
    assert!(list.set_done(&a, true, at(9)).is_err());
    assert!(list.edit(&a, TaskEdit::default(), at(9)).is_err());
    assert!(list.set_next(Some(&a)).is_err());
    assert!(list.suggest_next(&a).is_err());
    list.accept(&a, Some("Marcar reunião com a contabilista"), at(10))
        .unwrap();
    let task = list.get(&a).unwrap();
    assert_eq!(task.status, Status::Open);
    assert_eq!(task.title, "Marcar reunião com a contabilista");
    assert_eq!(
        task.by,
        AddedBy::Cortex {
            model: Some("m".into())
        }
    );
    assert!(list.accept(&a, None, at(10)).is_err(), "not a proposal now");
    list.decline(&b, at(10)).unwrap();
    assert_eq!(list.get(&b).unwrap().status, Status::Declined);
    assert_eq!(
        list.propose("Rever o contrato.", Details::default(), None, at(11)),
        None
    );
    // A task that was done may be proposed again: the work came back.
    list.set_done(&open, true, at(11)).unwrap();
    assert!(list
        .propose("Enviar a proposta", Details::default(), None, at(12))
        .is_some());
}

#[test]
fn proposals_and_declines_are_bounded() {
    let mut list = List::default();
    let ids: Vec<String> = (0..MAX_PROPOSED + 5)
        .filter_map(|n| list.propose(&format!("Tarefa {n}"), Details::default(), None, at(9)))
        .collect();
    assert_eq!(ids.len(), MAX_PROPOSED);
    for round in 0..5 {
        for id in list
            .tasks
            .iter()
            .filter(|t| t.status == Status::Proposed)
            .map(|t| t.id.clone())
            .collect::<Vec<_>>()
        {
            list.decline(&id, at(9)).unwrap();
        }
        for n in 0..MAX_PROPOSED {
            list.propose(
                &format!("Volta {round} n.º {n}"),
                Details::default(),
                None,
                at(9),
            );
        }
    }
    let declined = list
        .tasks
        .iter()
        .filter(|t| t.status == Status::Declined)
        .count();
    assert_eq!(declined, MAX_DECLINED);
}

#[test]
fn editing_changes_what_it_names_and_a_removed_task_comes_back_in_place() {
    let mut list = List::default();
    let first = added(&mut list, "Primeira");
    let id = list
        .add("Segunda", Details::default(), AddedBy::Person, at(10))
        .unwrap();
    let last = list
        .add("Terceira", Details::default(), AddedBy::Person, at(11))
        .unwrap();
    let friday = NaiveDate::from_ymd_opt(2026, 12, 25).unwrap();
    let edit: TaskEdit = serde_json::from_value(
        serde_json::json!({ "due": "2026-12-25", "note": " levar o contrato " }),
    )
    .unwrap();
    assert_eq!((edit.title.clone(), edit.remind_at), (None, None));
    list.edit(&id, edit, at(12)).unwrap();
    let task = list.get(&id).unwrap();
    assert_eq!(
        (task.title.as_str(), task.note.as_str(), task.due),
        ("Segunda", "levar o contrato", Some(friday))
    );
    // `null` clears; an absent field is left alone.
    let clear: TaskEdit = serde_json::from_value(serde_json::json!({ "due": null })).unwrap();
    list.edit(&id, clear, at(12)).unwrap();
    let task = list.get(&id).unwrap().clone();
    assert_eq!((task.due, task.note.as_str()), (None, "levar o contrato"));
    assert!(list
        .edit(
            &id,
            TaskEdit {
                title: Some(" ".into()),
                ..TaskEdit::default()
            },
            at(12)
        )
        .is_err());
    // Undo of a deletion.
    let removed = list.remove(&id).unwrap();
    assert_eq!(removed, task);
    assert!(list.remove(&id).is_err());
    list.restore(removed.clone()).unwrap();
    let order: Vec<&str> = list.tasks.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(order, [first.as_str(), id.as_str(), last.as_str()]);
    assert!(list.restore(removed).is_err(), "already there");
}

#[test]
fn a_reminder_fires_once_and_again_only_when_its_time_changes() {
    let mut list = List::default();
    let details = |hour| Details {
        remind_at: Some(at(hour)),
        ..Details::default()
    };
    let call = list
        .add("Ligar ao Rui", details(12), AddedBy::Person, at(9))
        .unwrap();
    let done = list
        .add("Já feita", details(12), AddedBy::Person, at(9))
        .unwrap();
    list.set_done(&done, true, at(10)).unwrap();
    let proposed = list.propose("Proposta", details(12), None, at(9)).unwrap();
    assert!(list.take_due_reminders(at(11)).is_empty(), "not yet");
    let now = at(12) + Duration::seconds(20);
    let fired = list.take_due_reminders(now);
    assert_eq!(
        fired,
        [Reminder {
            title: "Ligar ao Rui".into(),
            at: at(12),
            late: false
        }]
    );
    assert_eq!(list.get(&call).unwrap().reminded_at, Some(now));
    assert!(list.take_due_reminders(at(13)).is_empty(), "once");
    assert!(list
        .take_due_reminders(at(13) + Duration::days(3))
        .is_empty());
    // The same time again changes nothing; a new time arms it.
    let same = TaskEdit {
        remind_at: Some(Some(at(12))),
        ..TaskEdit::default()
    };
    list.edit(&call, same, at(13)).unwrap();
    assert!(list.take_due_reminders(at(14)).is_empty());
    let later = TaskEdit {
        remind_at: Some(Some(at(15))),
        ..TaskEdit::default()
    };
    list.edit(&call, later, at(13)).unwrap();
    assert!(list.take_due_reminders(at(14)).is_empty());
    assert_eq!(list.take_due_reminders(at(15)).len(), 1);
    // A proposal reminds only once it is the person's; a done task never.
    list.accept(&proposed, None, at(16)).unwrap();
    let fired = list.take_due_reminders(at(16));
    assert_eq!(fired.len(), 1);
    assert!(fired[0].late, "four hours after its time");
    assert_eq!(list.get(&done).unwrap().reminded_at, None);
}

#[test]
fn the_overview_gives_what_is_due_today_and_each_list_s_next_step() {
    let today = NaiveDate::from_ymd_opt(2026, 12, 18).unwrap();
    let due = |d: i64| Details {
        due: Some(today + Duration::days(d)),
        ..Details::default()
    };
    let mut clients = List::default();
    let call = clients
        .add("Ligar ao Rui", due(0), AddedBy::Person, at(9))
        .unwrap();
    let late = clients
        .add("Atrasada", due(-2), AddedBy::Person, at(9))
        .unwrap();
    clients
        .add("Para a semana", due(7), AddedBy::Person, at(9))
        .unwrap();
    let done = clients
        .add("Feita hoje", due(0), AddedBy::Person, at(9))
        .unwrap();
    clients.set_done(&done, true, at(10)).unwrap();
    clients.set_next(Some(&call)).unwrap();
    let mut trip = List {
        state: ProjectState::Paused,
        ..List::default()
    };
    trip.add("Reservar hotel", due(7), AddedBy::Person, at(9))
        .unwrap();
    let mut own = List::default();
    let remind = |hour| Details {
        remind_at: Some(at(hour)),
        ..Details::default()
    };
    let pills = own
        .add("Tomar o comprimido", remind(21), AddedBy::Person, at(9))
        .unwrap();
    own.add(
        "Amanhã",
        Details {
            remind_at: Some(at(9) + Duration::days(1)),
            ..Details::default()
        },
        AddedBy::Person,
        at(9),
    )
    .unwrap();
    let lists = vec![
        ("clients".to_string(), clients),
        ("trip".to_string(), trip),
        (String::new(), own),
    ];
    let view = overview(&lists, today, |at| at.date_naive());
    let ids = |refs: &[TaskRef]| refs.iter().map(|r| r.task.id.clone()).collect::<Vec<_>>();
    assert_eq!(
        ids(&view.due),
        [late, call.clone()],
        "soonest first, open only"
    );
    assert!(view.due.iter().all(|r| r.project_id == "clients"));
    assert_eq!(ids(&view.reminders), [pills]);
    assert_eq!(view.reminders[0].project_id, "");
    let summary: Vec<_> = view
        .lists
        .iter()
        .map(|l| {
            (
                l.project_id.as_str(),
                l.state,
                l.open,
                l.next.as_ref().map(|t| t.id.clone()),
            )
        })
        .collect();
    assert_eq!(
        summary,
        [
            ("clients", ProjectState::Active, 3, Some(call)),
            ("trip", ProjectState::Paused, 1, None),
            ("", ProjectState::Active, 2, None),
        ]
    );
    // Tomorrow: the reminder at 9 tomorrow; undated: nothing, every open task here has a date.
    assert_eq!(view.tomorrow.len(), 1);
    assert_eq!(view.tomorrow[0].task.title, "Amanhã");
    assert!(view.undated.is_empty());
    // The day is the person's: a reminder late tonight in UTC is tomorrow further east.
    let east = overview(&lists, today, |at| (at + Duration::hours(5)).date_naive());
    assert!(east.reminders.is_empty());
}

/// Hoje's "Amanhã" and the open tasks with no date (audit M1): a task due tomorrow and one that
/// reminds tomorrow, each once; undated tasks oldest first; done ones and a later day left out.
#[test]
fn the_overview_gives_tomorrow_and_the_undated_tasks() {
    let today = NaiveDate::from_ymd_opt(2026, 12, 18).unwrap();
    let mut list = List::default();
    let due_tomorrow = Details {
        due: Some(today + Duration::days(1)),
        remind_at: Some(at(8) + Duration::days(1)),
        ..Details::default()
    };
    let both = list
        .add("Pagar a luz", due_tomorrow, AddedBy::Person, at(9))
        .unwrap();
    let later = Details {
        due: Some(today + Duration::days(3)),
        ..Details::default()
    };
    list.add("Mais tarde", later, AddedBy::Person, at(9))
        .unwrap();
    let first = list
        .add(
            "Escolher azulejos",
            Details::default(),
            AddedBy::Person,
            at(9),
        )
        .unwrap();
    let second = list
        .add(
            "Pedir orçamento",
            Details::default(),
            AddedBy::Person,
            at(10),
        )
        .unwrap();
    let done = list
        .add("Já feita", Details::default(), AddedBy::Person, at(9))
        .unwrap();
    list.set_done(&done, true, at(11)).unwrap();
    let view = overview(&[("obras".to_string(), list)], today, |at| at.date_naive());
    let ids = |refs: &[TaskRef]| refs.iter().map(|r| r.task.id.clone()).collect::<Vec<_>>();
    assert_eq!(
        ids(&view.tomorrow),
        [both],
        "once, though due and reminding"
    );
    assert_eq!(
        ids(&view.undated),
        [first, second],
        "oldest first, open only"
    );
}

#[test]
fn every_refusal_has_a_code_the_window_translates() {
    let window = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../webview/pages/app/core/tasks.ts"),
    )
    .expect("core/tasks.ts");
    let mut codes = std::collections::BTreeSet::new();
    for refusal in Refusal::ALL {
        let code = refusal.code();
        assert!(codes.insert(code), "{code} is used twice");
        let said = ChatError::from(refusal).to_string();
        assert!(said.ends_with(&format!("[task:{code}]")), "{said}");
        assert!(
            window.contains(&format!("'{code}':")),
            "core/tasks.ts has no sentence for {code}"
        );
    }
    let given = Refusal::BadDay.given("sexta").to_string();
    assert!(
        given.contains("\"sexta\"") && given.ends_with("[task:bad-day]"),
        "{given}"
    );
}
