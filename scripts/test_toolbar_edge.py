"""A late native draw can leave all toolbar capsules empty on mouse-up."""
from pathlib import Path
import runpy
import shutil
import tempfile
import unittest


EDGE = runpy.run_path(str(Path(__file__).with_name("verify-toolbar-edge.py")))


class ToolbarRelease(unittest.TestCase):
    def test_empty_icons_are_recorded_on_release_but_fail_after_settling(self):
        source = EDGE["ROOT"] / "timing/swiftui/edge"
        frames = EDGE["native"](source)
        self.assertEqual(frames["release-2"]["centers"], [])
        self.assertEqual(len(frames["settled-2"]["centers"]), 6)
        # Same client width and installed commands. Only the image changes.
        with tempfile.TemporaryDirectory() as tmp:
            run = shutil.copytree(source, Path(tmp) / "edge")
            shutil.copyfile(run / "release-2.png", run / "settled-2.png")
            with self.assertRaisesRegex(AssertionError, "settled-2"):
                EDGE["native"](run)
