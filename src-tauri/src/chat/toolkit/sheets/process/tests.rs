use super::*;
use crate::chat::toolkit::sheets::cells::{shown, Kind};
use crate::chat::toolkit::sheets::engine::Value;
use crate::chat::toolkit::sheets::parse_csv;
use crate::chat::toolkit::sheets::rules::FormulaIssue;

pub(super) const CHILD: &str = "chat::toolkit::sheets::process::tests::the_process_that_calculates";
pub(super) const CHILD_VAR: &str = "CORTEX_TEST_CALCULATE_SHEET";

/// Not a test of its own: the process that the other tests start.
#[test]
fn the_process_that_calculates() {
    if let Ok(argument) = std::env::var(CHILD_VAR) {
        // Where Cortex itself would start.
        std::process::exit(answer(&argument).unwrap_or(99));
    }
}

fn one(csv: &str) -> Vec<Rows> {
    vec![("Sheet1".into(), parse_csv(csv))]
}

/// The result of the only sheet's cell `a1`, as the grid shows it.
fn at(formulas: &[Formula], a1: &str) -> String {
    let column = (a1.as_bytes()[0] - b'A') as usize;
    let row = a1[1..].parse::<usize>().unwrap() - 1;
    let found = formulas.iter().find(|f| (f.row, f.column) == (row, column));
    match &found.unwrap_or_else(|| panic!("no formula in {a1}")).value {
        Value::Number(n, kind) => shown(*n, *kind),
        Value::Text(t) | Value::Error(t) => t.clone(),
        Value::Bool(b) => b.to_string(),
    }
}

const BUDGET: &str = "Room,Task,Planned,Real,Difference\n\
    Kitchen,Cupboards,€300,€350,=D2-C2\n\
    Kitchen,Pipes,1200,1450,=D3-C3\n\
    Living room,Paint,800,0,=D4-C4\n\
    Total,,=SUM(C2:C4),=SUM(D2:D4),=SUM(E2:E4)\n\
    Kitchen,,\"=SUMIF(A2:A4,A6,C2:C4)\",\"=SUMIF(A2:A4,A6,D2:D4)\",\"=IF(D6>C6,\"\"Over\"\",\"\"Within\"\")\"";

#[test]
fn a_budget_with_totals_per_room_and_a_warning() {
    let found = calculate(&one(BUDGET)).unwrap();
    for (cell, value) in [
        ("E2", "€50"),
        ("C5", "€2300"),
        ("D5", "€1800"),
        ("E5", "-€500"),
        ("C6", "€1500"),
        ("D6", "€1800"),
        ("E6", "Over"),
    ] {
        assert_eq!(at(&found, cell), value, "{cell}");
    }
    let changed = calculate(&one(&BUDGET.replace("1450", "1000"))).unwrap();
    assert_eq!(at(&changed, "D6"), "€1350");
    assert_eq!(at(&changed, "E6"), "Within");
}

#[test]
fn a_sheet_without_formulas_starts_nothing() {
    // No process could answer in no time.
    assert_eq!(within(&one("a,b\n1,2"), &[], Duration::ZERO), Ok(vec![]));
}

#[test]
fn values_keep_what_their_cells_mean() {
    let csv = "\"12,50\",\"7,50\",\"=SUM(A1:B1)\"\n\
        2026-12-31,=A2+1,=B2-A2\n\
        12%,200,=A3*B3\n\
        €10,=A4/3,=A4/A4\n\
        '=SUM(A1),=LEN(A5),=A5\n\
        5/3/2026,=ISTEXT(A6),=EDATE(A2;1)";
    let found = calculate(&one(csv)).unwrap();
    for (cell, value) in [
        ("C1", "20"),
        ("B2", "2027-01-01"),
        ("C2", "1"),
        ("C3", "24"),
        ("B4", "€3.33"),
        ("C4", "1"),
        ("B5", "8"),
        ("C5", "=SUM(A1)"),
        ("B6", "true"),
        ("C6", "#ERROR!"),
    ] {
        assert_eq!(at(&found, cell), value, "{cell}");
    }
}

#[test]
fn sheets_read_one_another_by_their_own_names() {
    let sheets = vec![
        ("Costs: May".to_string(), parse_csv("Rent,1200\nFood,350")),
        (
            "Summary".to_string(),
            parse_csv("Total,=SUM('Costs: May'!B1:B2)"),
        ),
    ];
    let found = calculate(&sheets).unwrap();
    assert_eq!(found[0].sheet, 1);
    assert_eq!(found[0].value, Value::Number(1550.0, Kind::Plain));
    // As the workbook calls them.
    assert_eq!(found[0].excel.as_deref(), Some("SUM('Costs May'!B1:B2)"));
}

#[test]
fn an_error_is_told_from_what_it_causes() {
    let csv = "=1/0,=A1+1,=SUM(A1:B1)\n=SOMA(A5:A6),\"=IFERROR(A2,7)\",=SUM(A1,B1)";
    let found = calculate(&one(csv)).unwrap();
    let find = |r, c| found.iter().find(|f| (f.row, f.column) == (r, c)).unwrap();
    assert_eq!(at(&found, "A1"), "#DIV/0!");
    assert!(!find(0, 0).follows);
    assert!(find(0, 1).follows && find(0, 2).follows);
    assert_eq!(at(&found, "A2"), "#NAME?");
    assert_eq!(
        find(1, 0).issue,
        Some(FormulaIssue::Function("SOMA".into()))
    );
    assert_eq!(find(1, 0).excel, None);
    assert_eq!(at(&found, "B2"), "7");
    // A formula that the CSV cut at its comma is an error, never another sum.
    assert_eq!(find(1, 2).issue, Some(FormulaIssue::Unclosed));
    let circle = calculate(&one("=B1,=A1,=1+1")).unwrap();
    assert_eq!(at(&circle, "A1"), "#CIRC!");
    assert!(circle.iter().all(|f| !f.follows));
    assert_eq!(at(&circle, "C1"), "2");
}

#[test]
fn a_formula_writes_only_its_own_cell() {
    let found = calculate(&one(
        "1,=INDEX(A1:A3;0),0\n2,\"=INDEX(A1:A3,C1)\"\n3,,=SUM(B2:B3)\n,\"=SUM(A1:A3*A1:A3)\"",
    ))
    .unwrap();
    assert_eq!(at(&found, "B2"), "1");
    assert_eq!(at(&found, "C3"), "1");
    assert_eq!(at(&found, "B4"), "14");
    assert!(found.iter().any(|f| f.array));
}

#[test]
fn a_formula_that_ends_the_process_leaves_cortex_running() {
    assert_eq!(
        calculate(&one("=YEAR(-1E+308)")),
        Err(NotCalculated::Failed)
    );
    assert_eq!(at(&calculate(&one("=1+1")).unwrap(), "A1"), "2");
}

#[test]
fn a_calculation_that_does_not_end_is_stopped() {
    // Every formula counts all the pairs of a long column.
    let row = "1,\"=SUMPRODUCT(COUNTIF(A$1:A$9000,A1:A9000))\"\n";
    let begun = std::time::Instant::now();
    assert_eq!(
        within(
            &one(&row.repeat(9_000)),
            &["Sheet1".into()],
            Duration::from_secs(1)
        ),
        Err(NotCalculated::TooSlow)
    );
    assert!(begun.elapsed() < Duration::from_secs(20));
}

#[test]
fn a_sheet_over_the_limits_is_not_calculated() {
    let formulas = "=1\n".repeat(MAX_FORMULAS + 1);
    assert_eq!(calculate(&one(&formulas)), Err(NotCalculated::TooLarge));
    let cells = "1\n".repeat(MAX_CELLS) + "=1";
    assert_eq!(calculate(&one(&cells)), Err(NotCalculated::TooLarge));
}

#[test]
fn a_chain_as_long_as_the_limit_is_calculated() {
    let mut csv = String::from("€1\n");
    for row in 1..MAX_FORMULAS {
        csv.push_str(&format!("=A{row}+1\n"));
    }
    let found = within(&one(&csv), &["Sheet1".into()], Duration::from_secs(60)).unwrap();
    let last = found.last().unwrap();
    let euros = Kind::Money('€', true);
    assert_eq!(last.value, Value::Number(MAX_FORMULAS as f64, euros));
}

#[test]
fn what_changes_by_itself_is_told() {
    let found = calculate(&one("=TODAY(),=A1+1,=SUM(A1:B1),=1+1,=D1*2")).unwrap();
    let changes: Vec<bool> = found.iter().map(|f| f.changes).collect();
    assert_eq!(changes, [true, true, true, false, false]);
}

/// The exit code of `child`, which must end within some seconds.
fn ends(mut child: Child) -> Option<i32> {
    let begun = std::time::Instant::now();
    while begun.elapsed() < Duration::from_secs(20) {
        if let Some(status) = child.try_wait().unwrap() {
            return status.code();
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = child.kill();
    let _ = child.wait();
    panic!("the process stayed");
}

#[cfg(target_os = "linux")]
#[test]
fn the_process_gets_no_key_folder_or_open_file_and_little_memory() {
    use std::os::fd::AsRawFd as _;
    let file = tempfile::NamedTempFile::new().unwrap();
    // As a library opens one: every program that is started gets it.
    // SAFETY: the file is open, and the call changes only its flags.
    unsafe { libc::fcntl(file.as_raw_fd(), libc::F_SETFD, 0) };
    let mut child = start(READ).unwrap();
    // It waits for its input.
    let open = std::fs::read_dir(format!("/proc/{}/fd", child.id())).unwrap();
    let open = open
        .flatten()
        .filter_map(|fd| std::fs::read_link(fd.path()).ok());
    assert!(!open.into_iter().any(|path| path == file.path()));
    let about = |what: &str| std::fs::read(format!("/proc/{}/{what}", child.id())).unwrap();
    // Empty until the system has started the program.
    let environment = (0..500)
        .map(|_| {
            std::thread::sleep(Duration::from_millis(10));
            about("environ")
        })
        .find(|environment| !environment.is_empty())
        .expect("its environment");
    let limits = String::from_utf8(about("limits")).unwrap();
    let memory = limits.lines().find(|l| l.starts_with("Max data size"));
    assert!(memory.unwrap().contains(&(2u64 << 30).to_string()));
    for variable in String::from_utf8_lossy(&environment).split_terminator('\0') {
        let name = variable.split('=').next().unwrap();
        assert!(KEPT.contains(&name) || name == tests::CHILD_VAR, "{name}");
    }
    assert!(std::env::var_os("HOME").is_some(), "the app has more");
    drop(child.stdin.take());
    assert_eq!(ends(child), Some(1));
}

#[test]
fn the_process_ends_with_the_app() {
    // In the middle of its input: it must not go on, which would start Cortex.
    let mut child = start(READ).unwrap();
    let mut pipe = child.stdin.take().unwrap();
    pipe.write_all(&100u64.to_le_bytes()).unwrap();
    pipe.write_all(b"ten bytes.").unwrap();
    drop(pipe);
    assert_eq!(ends(child), Some(1));
    // In the middle of its work, which would take minutes.
    let row = "1,\"=SUMPRODUCT(COUNTIF(A$1:A$9000,A1:A9000))\"\n";
    let input = serde_json::to_vec(&(one(&row.repeat(9_000)), ["Sheet1"])).unwrap();
    let mut child = start(ARGUMENT).unwrap();
    let mut pipe = child.stdin.take().unwrap();
    pipe.write_all(&(input.len() as u64).to_le_bytes()).unwrap();
    pipe.write_all(&input).unwrap();
    std::thread::sleep(Duration::from_millis(500));
    assert!(child.try_wait().unwrap().is_none(), "it still works");
    drop(pipe);
    assert_eq!(ends(child), Some(1));
}

#[test]
fn an_answer_that_is_cut_short_too_long_or_of_another_kind_is_refused() {
    let whole = [MARK, b"[[\"A\",\"1\"]]"].concat();
    type Sheets = Vec<(String, String)>;
    assert_eq!(said::<Sheets>(&whole).unwrap().len(), 1);
    for wrong in [&whole[..whole.len() - 1], &whole[2..], b"", MARK] {
        assert_eq!(said::<Sheets>(wrong), Err(NotCalculated::Failed));
    }
    assert_eq!(said::<Vec<u32>>(&whole), Err(NotCalculated::Failed));
    let mut long = whole;
    long.resize(ANSWER as usize, b' ');
    assert_eq!(said::<Sheets>(&long), Err(NotCalculated::TooLarge));
}

/// A workbook in the old binary form of a ZIP, whose list of texts says nothing: calamine panics.
fn panics() -> Vec<u8> {
    crate::support::archive::zip_of(&[
        ("xl/workbook.bin", b""),
        ("xl/sharedStrings.bin", &[0x9F, 0x01, 0x00]),
    ])
}

/// 600 bytes that repeat one cell over 6,000 rows of 16,384 columns: more than 2 GiB.
#[cfg(target_os = "linux")]
fn fills_the_memory() -> Vec<u8> {
    let content = "<office:document-content><office:body><office:spreadsheet><table:table table:name=\"A\">\
        <table:table-row table:number-rows-repeated=\"6000\"><table:table-cell table:number-columns-repeated=\"16384\" \
        office:value-type=\"float\" office:value=\"1\"/></table:table-row></table:table></office:spreadsheet></office:body>\
        </office:document-content>";
    crate::support::archive::zip_of(&[
        (
            "mimetype",
            b"application/vnd.oasis.opendocument.spreadsheet",
        ),
        ("META-INF/manifest.xml", b"<manifest:manifest/>"),
        ("content.xml", content.as_bytes()),
    ])
}

#[test]
fn a_workbook_that_ends_its_reader_gives_a_sentence_and_the_next_one_opens() {
    let readers = Readers::default();
    let said =
        |bytes: &[u8]| String::from(super::super::read_workbook(&readers, bytes).unwrap_err());
    let sentence = "The file is too large or damaged.";
    assert_eq!(said(&panics()), sentence);
    #[cfg(target_os = "linux")]
    assert_eq!(said(&fills_the_memory()), sentence);
    let mut workbook = rust_xlsxwriter::Workbook::new();
    workbook.add_worksheet().write_number(0, 0, 7).unwrap();
    let workbook = workbook.save_to_buffer().unwrap();
    let sheets = super::super::read_workbook(&readers, &workbook).unwrap();
    assert_eq!(sheets, [("Sheet1".to_string(), "7".to_string(), None)]);
}

#[test]
fn two_workbooks_are_read_together_and_a_third_waits() {
    let readers = std::sync::Arc::new(Readers::default());
    let read = || {
        let (readers, (done, ended)) = (readers.clone(), mpsc::channel());
        std::thread::spawn(move || {
            let _ = done.send(super::super::read_workbook(&readers, &panics()).is_err());
        });
        ended
    };
    let first = readers.0[0].lock().unwrap();
    assert!(read().recv_timeout(Duration::from_secs(20)).unwrap());
    let second = readers.0[1].lock().unwrap();
    let third = read();
    assert!(third.recv_timeout(Duration::from_secs(1)).is_err());
    drop((first, second));
    assert!(third.recv_timeout(Duration::from_secs(20)).unwrap());
}
