"""Reject stale renderings and re-created accessibility peers despite valid host state."""
import json
from pathlib import Path
import runpy
from shutil import copyfile, copytree
from tempfile import TemporaryDirectory
import unittest

table = runpy.run_path(str(Path(__file__).with_name("verify-table.py")))


class TableReplayTests(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.folder = copytree(table["ROOT"] / "x11/1.25", Path(temp.name) / "x11")

    def verify(self):
        table["verify"](self.folder, table["ROOT"] / "mac/light/swiftui", "x11", scale=1.25)

    def test_sort_must_move_the_painted_cells(self):
        copyfile(self.folder / "next.png", self.folder / "numeric.png")
        with self.assertRaisesRegex(AssertionError, "marker"):
            self.verify()

    def test_reordering_cannot_reuse_an_accessible_row_for_a_different_item(self):
        path = self.folder / "states.json"
        data = json.loads(path.read_text())
        sorted_frame = next(row for row in data if row["state"] == "numeric")
        sorted_frame["retained"][0] = "Glass"
        path.write_text(json.dumps(data))
        with self.assertRaisesRegex(AssertionError, "numeric"):
            self.verify()

    def test_collapse_cannot_leave_a_highlight_on_a_different_row(self):
        copyfile(self.folder / "reset.png", self.folder / "close-click.png")
        with self.assertRaisesRegex(AssertionError, "highlight"):
            self.verify()
