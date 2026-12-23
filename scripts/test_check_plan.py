import unittest

from check_plan import check, check_progress, check_totals, recount


def table(*rows, header="ID · nome | Entrega"):
    return f"| {header} |\n|---|---|\n" + "".join(f"| {row} | ... |\n" for row in rows)


class PlanTests(unittest.TestCase):
    def test_exact_suffixes_and_other_families(self):
        ids = "R6.20 R6.20a R6.20b V1.3 V1.3L G1 W1 X0".split()
        self.assertEqual(check(table(*(f"{key} `item-{i}`" for i, key in enumerate(ids)))), [])

    def test_a_package_split_again_is_read(self):
        self.assertEqual(check(table("R13.8a `one`", "R13.8a2 `two`", "R13.8a2 `three`")),
                         ["5: duplicate ID R13.8a2 (first line 4)"])

    def test_independent_collisions_across_tables(self):
        plan = table("R8.40 `video`", "R8.46 `recipe`") + "\n" + table(
            "R8.40 `protocol`", "R8.47 `recipe`"
        )
        self.assertEqual(check(plan), [
            "8: duplicate ID R8.40 (first line 3)",
            "9: duplicate slug recipe (first line 4)",
        ])

    def test_detached_rows_still_collide(self):
        plan = table("R1.12 `index`") + "\n\n" + "| R1.12 `index` | ... |\n" * 2
        self.assertEqual(check(plan), [
            f"{line}: {issue}" for line in (6, 7) for issue in (
                "detached row R1.12 `index`", "duplicate ID R1.12 (first line 3)",
                "duplicate slug index (first line 3)",
            )
        ])

    def test_ignore_summary_history_and_prose(self):
        row = "R1.1 `first`"
        plan = table(row, header="Fase | S") + table(row) + f"\nSee {row}\n"
        self.assertEqual(check(plan + table(row, row, header="Data | Pacote")), [])

    def test_preparation_has_no_slug(self):
        self.assertEqual(check(table("P1", "P2", "P1", header="ID | O quê")),
                         ["5: duplicate ID P1 (first line 3)"])

    def test_missing_detail_tables(self):
        self.assertEqual(check(table("R1.1 `one`", header="Data | Pacote")),
                         ["no detail rows found"])


PLAN = """| Fase | Objetivo numa linha | Depende de | Pacotes | Estado |
|---|---|---|---|---|
| Prep. | Início | — | 9 | `[ ]` |
| R1 Base | Um | — | 9 | `[ ]` |
| V1 Versão | Dois | — | 9 | `[ ]` |

**Contagem (1/1):** 0 pacotes e 0 linhas de preparação. Das 0 linhas, 0 por fazer. Ver o quadro.

| ID | O quê | Est. |
|---|---|---|
| P1 | Medir | `[x]` |

| ID · nome | Entrega | Tam. | Est. |
|---|---|---|---|
| R1.1 `one` | A \\| B | S | `[x]` depois de `[ ]` |
| R1.2 `two` | C | M | `[~]` #1 |
| V1.3L `three` | D | L | `[!]` |
| G2 `later` | E | S | `[ ]` |

| Fase | S | M | L | Feitas | Em curso | Bloqueadas | Por fazer | Total |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| R1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Total | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
"""


class TotalsTests(unittest.TestCase):
    def test_totals_come_from_the_rows(self):
        plan = recount(PLAN)
        for line in (
            "| Prep. | Início | — | 1 | `[x]` 1 de 1 |",
            "| R1 Base | Um | — | 2 | `[~]` 1 de 2; 1 em curso |",
            "| V1 Versão | Dois | — | 1 | `[!]` 0 de 1; 1 bloqueada |",
            "| R1 | 1 | 1 | 0 | 1 | 1 | 0 | 0 | 2 |",
            "| Total | 1 | 1 | 1 | 2 | 1 | 1 | 0 | 4 |",
            "**Contagem (1/1):** 3 pacotes e 1 linhas de preparação. Das 4 linhas, 2 feitas, "
            "1 em curso, 1 bloqueadas e 0 por fazer. Ver o quadro.",
        ):
            self.assertIn(line, plan.split("\n"))
        self.assertEqual(check_totals(plan), [])

    def test_a_wrong_total_and_a_missing_state_are_reported(self):
        plan = recount(PLAN).replace("| 1 | 1 | 0 | 1 | 1 |", "| 1 | 1 | 0 | 2 | 0 |")
        self.assertEqual(len(check_totals(plan)), 1)
        self.assertIn("R1: 1 rows without a state", check_totals(PLAN.replace("`[~]` #1", "#1")))


class ProgressTests(unittest.TestCase):
    def test_an_entry_done_and_open_is_reported(self):
        done, old = "- **Fix `cards`** `[x]`: merged.", "- **Fix `cards`** `[~]`: to merge."
        self.assertEqual(check_progress(f"# Log\n{done}\n{old}"), [
            "3: Fix `cards` is done in line 2, remove this older line",
        ])
        self.assertEqual(check_progress(f"{done}\n- **Fix `lists`** `[~]`: to merge."), [])


if __name__ == "__main__":
    unittest.main()
