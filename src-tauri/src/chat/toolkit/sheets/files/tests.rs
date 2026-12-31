use super::*;
use calamine::{open_workbook_auto_from_rs, Data, Reader};
use std::io::Read;

const BUDGET: &str = "## Sheet: Costs: May\nItem,Quantity,Price,Total\nTiles,3,€20,=B2*C2\n\
    Paint,2,\"€12,50\",=B3*C3\nAll,,=SUM(B2:B3*C2:C3),=SUM(D2:D3)\n\
    Note,,\"=IF(D4>100,\"\"Over\"\",\"\"\"\")\",\"=IFS(D4>80,\"\"Near\"\",TRUE,\"\"Fine\"\")\"\n\n\
    ## Sheet: Summary\nDay,2026-12-31\nNext,=B1+1\nTotal,=SUM('Costs: May'!D2:D3)";

fn exported(content: &str, name: &str) -> Vec<u8> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(name);
    export(content, "Plan", &path).unwrap();
    std::fs::read(path).unwrap()
}

/// Every XML part of the workbook, one after the other.
fn xml(bytes: &[u8]) -> (Vec<String>, String) {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut all = String::new();
    let mut names = Vec::new();
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).unwrap();
        names.push(file.name().unwrap().to_string());
        file.read_to_string(&mut all).unwrap();
    }
    (names, all)
}

#[test]
fn a_workbook_holds_formulas_and_their_results() {
    let bytes = exported(BUDGET, "plan.xlsx");
    let mut book = open_workbook_auto_from_rs(std::io::Cursor::new(bytes)).unwrap();
    // What a program that does not calculate reads.
    let costs = book.worksheet_range("Costs May").unwrap();
    let value = |r: u32, c: u32| costs.get_value((r, c)).cloned();
    assert_eq!(value(1, 3), Some(Data::Float(60.0)));
    assert_eq!(value(2, 3), Some(Data::Float(25.0)));
    assert_eq!(value(3, 2), Some(Data::Float(85.0)));
    assert_eq!(value(3, 3), Some(Data::Float(85.0)));
    assert_eq!(value(4, 3), Some(Data::String("Near".into())));
    // An empty text, and not a 0.
    assert!(
        matches!(value(4, 2), None | Some(Data::Empty))
            || value(4, 2) == Some(Data::String(String::new()))
    );
    // The price is a number that the formulas of the workbook can use.
    assert_eq!(value(2, 2), Some(Data::Float(12.5)));
    let summary = book.worksheet_range("Summary").unwrap();
    assert_eq!(summary.get_value((2, 1)), Some(&Data::Float(85.0)));
    // What a program that calculates reads.
    let formulas = book.worksheet_formula("Costs May").unwrap();
    let formula = |r, c| formulas.get_value((r, c)).cloned().unwrap_or_default();
    assert_eq!(formula(1, 3), "B2*C2");
    assert_eq!(formula(3, 3), "SUM(D2:D3)");
    assert_eq!(formula(4, 3), "_xlfn.IFS(D4>80,\"Near\",TRUE,\"Fine\")");
    let summary = book.worksheet_formula("Summary").unwrap();
    assert_eq!(
        summary.get_value((2, 1)).map(String::as_str),
        Some("SUM('Costs May'!D2:D3)")
    );
}

#[test]
fn a_formula_over_ranges_is_an_array_formula_of_one_cell() {
    let (_, all) = xml(&exported(BUDGET, "plan.xlsx"));
    assert!(all.contains("<f t=\"array\" ref=\"C4\">SUM(B2:B3*C2:C3)</f>"));
    assert!(all.contains("yyyy-mm-dd"));
}

#[test]
fn no_exported_file_reaches_outside_itself() {
    let content = "Item,Value\na,\"=WEBSERVICE(\"\"http://example.com\"\")\"\n\
        b,\"=HYPERLINK(\"\"http://example.com\"\",\"\"x\"\")\"\nc,='[other.xlsx]S'!A1\n\
        d,=cmd|'/c calc'!A1\ne,'=1+1\nf,=1+1\ng,=INDIRECT(\"[o.xlsx]S!A1\")\nh,http://example.com";
    let (names, all) = xml(&exported(content, "plan.xlsx"));
    assert!(!names.iter().any(|n| n.contains("externalLink")));
    assert!(!all.contains("<hyperlink"));
    assert_eq!(all.matches("<f>").count(), 1, "only =1+1 is a formula");
    assert!(all.contains("<f>1+1</f>"));
    // What was refused, and the text that starts with =, stay texts when they are edited.
    assert!(all.contains("quotePrefix=\"1\""));

    let csv = String::from_utf8(exported(content, "plan.csv")).unwrap();
    assert!(csv.contains("a,#NAME?\n"), "{csv}");
    assert!(csv.contains("e,'=1+1\n"), "{csv}");
    assert!(csv.contains("f,2\n"), "{csv}");
    assert!(!csv.contains(",="), "{csv}");
}

#[test]
fn a_csv_holds_the_first_sheet_s_values() {
    let csv = String::from_utf8(exported(BUDGET, "plan.CSV")).unwrap();
    assert_eq!(
        csv,
        "Item,Quantity,Price,Total\nTiles,3,€20,€60\nPaint,2,\"€12,50\",€25\nAll,,€85,€85\nNote,,,Near"
    );
    let csv = String::from_utf8(exported("a,b\n-5,+3\n-,@now()\n=\"=x\",-2+3", "x.csv")).unwrap();
    assert_eq!(csv, "a,b\n-5,+3\n-,'@now()\n'=x,'-2+3");
}

#[test]
fn a_sheet_that_cannot_be_calculated_is_not_saved() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["plan.xlsx", "plan.csv"] {
        let path = dir.path().join(name);
        let error = export("=YEAR(-1E+308)", "Plan", &path).unwrap_err();
        assert!(error.to_string().contains("could not be calculated"));
        assert!(!path.exists());
    }
}

#[test]
fn a_sheet_without_a_name_is_sheet1_to_its_formulas() {
    let bytes = exported("1,=Sheet1!A1+1", "plan.xlsx");
    let mut book = open_workbook_auto_from_rs(std::io::Cursor::new(bytes)).unwrap();
    let formulas = book.worksheet_formula("Plan").unwrap();
    assert_eq!(formulas.get_value((0, 1)).unwrap(), "Plan!A1+1");
    assert_eq!(exported("1,=Sheet1!A1+1", "plan.csv"), b"1,2");
}
