"""Check the Windows capture retry decision using a real damaged navigation frame."""
from pathlib import Path
import runpy
import unittest

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
missing_band = runpy.run_path(str(ROOT / "ports/windows/window_pixels.py"))["missing_client_band"]


class WindowReadback(unittest.TestCase):
    def test_incomplete_expansion_retries_without_rejecting_the_restored_sidebar(self):
        # Run 49084518134 lost row 13 and part of row 12 across the selected tab.
        folder = ROOT / "evidence/interaction/navigation/windows"
        with Image.open(folder/"readback/expanded-incomplete.png") as damaged:
            self.assertTrue(missing_band(damaged.convert("RGB")))
        for theme in ("light", "dark"):
            with Image.open(folder/theme/"expanded.png") as restored:
                self.assertFalse(missing_band(restored.convert("RGB")))
