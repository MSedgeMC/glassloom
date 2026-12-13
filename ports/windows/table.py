"""Use a real foreground HWND and read the same UI Automation table across a sort."""
import argparse
from contextlib import nullcontext
from pathlib import Path
import sys

import comtypes.client
from appearance import dark_apps
from desktop import desktop

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from table_replay import record, steps


def replay(exe, out):
    ui = comtypes.client.GetModule("UIAutomationCore.dll")
    client = comtypes.client.CreateObject(ui.CUIAutomation, interface=ui.IUIAutomation)
    with desktop(exe, out, arguments=["--study"]) as (capture, key, click, pointer, _):
        hwnd = None
        history = []
        for name, args in steps():
            if len(args) == 1:
                key(hwnd, {"left": 0x25, "right": 0x27, "up": 0x26, "down": 0x28}[args[0]])
            elif len(args) == 2:
                click(hwnd, *map(int, args))
            elif len(args) == 4:
                x, y, u, v = map(int, args)
                pointer(hwnd, x, y, 2)
                try:
                    pointer(hwnd, (x + u) // 2, (y + v) // 2, 0)
                    pointer(hwnd, u, v, 0)
                finally:
                    pointer(hwnd, u, v, 4)
            current = capture(name, "Glass table", 1, witness_pixels=[((8, 8), (56, 143, 163))])
            if hwnd is None:
                hwnd = current
                root = client.ElementFromHandle(hwnd)
                condition = client.CreatePropertyCondition(ui.UIA_NamePropertyId, "Releases")
                table = root.FindFirst(ui.TreeScope_Descendants, condition)
            assert current == hwnd and table
            rows = table.FindAll(ui.TreeScope_Children, client.CreateTrueCondition())
            labels = []
            for index in range(rows.Length):
                node = rows.GetElement(index)
                rect = node.CurrentBoundingRectangle
                labels.append(dict(label=node.CurrentName, width=rect.right - rect.left))
                if name == "next" and node.CurrentName == "Cascade":
                    selected = node
            details = {}
            if name in ("next", "numeric", "reverse", "restored"):
                details["retained"] = [selected.CurrentName,
                                       selected.CurrentBoundingRectangle.top - table.CurrentBoundingRectangle.top]
            record(out, history, name, nodes=labels, role=table.CurrentControlType,
                   focused=bool(table.CurrentHasKeyboardFocus), **details)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    for theme in ("light", "dark"):
        with dark_apps() if theme == "dark" else nullcontext():
            replay(args.exe, args.out / theme)
