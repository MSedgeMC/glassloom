"""One set of input and state records for the public table example."""
import json
from pathlib import Path
import re

STEPS = Path(__file__).resolve().parents[1] / "reference/interaction/table.steps"


def steps():
    for line in STEPS.read_text().splitlines():
        name, *args = line.split(":")
        yield name, args


def read_state(line):
    match = re.fullmatch(r"table (\d+) (\w+) (true|false) (\[.*?\]) (\[.*?\])", line)
    if not match:
        raise ValueError(f"Invalid table callback: {line}")
    row, key, descending, widths, ids = match.groups()
    return dict(selection=int(row), column=key, descending=descending == "true",
                widths=json.loads(widths), ids=json.loads(ids))


def record(out, history, name, **details):
    line = next(line for line in reversed((out / "app.log").read_text().splitlines()) if line.startswith("table "))
    history.append(dict(state=name, **read_state(line), **details))
    (out / "states.json").write_text(json.dumps(history, indent=2) + "\n")


if __name__ == "__main__":
    # The macOS driver runs in-process and inserts boundaries in its own log.
    import sys
    folder = Path(sys.argv[1])
    current = None
    frames = []
    for line in (folder / "app.log").read_text().splitlines():
        if line.startswith("table "):
            current = read_state(line)
        elif line.startswith("frame "):
            frames.append(dict(state=line.split()[1], **current))
    assert [r["state"] for r in frames] == [name for name, _ in steps()]
    (folder / "states.json").write_text(json.dumps(frames, indent=2) + "\n")
