import unittest

from check_plan import check


def table(*rows, header="ID · nome | Entrega"):
    return f"| {header} |\n|---|---|\n" + "".join(f"| {row} | ... |\n" for row in rows)


class PlanTests(unittest.TestCase):
    def test_exact_suffixes_and_other_families(self):
        ids = "R6.20 R6.20a R6.20b V1.3 V1.3L G1 W1 X0".split()
        self.assertEqual(check(table(*(f"{key} `item-{i}`" for i, key in enumerate(ids)))), [])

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


if __name__ == "__main__":
    unittest.main()
