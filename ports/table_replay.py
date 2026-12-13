"""One set of input and state records for the public table example."""
import json
from pathlib import Path
import re

STEPS = Path(__file__).resolve().parents[1] / "reference/interaction/table.steps"


EDITS = Path(__file__).with_name("table_edits.steps")


def steps(source=STEPS):
    for line in source.read_text().splitlines():
        name, *args = line.split(":")
        yield name, args


def read_state(line):
    match = re.fullmatch(r"table (\d+) (\w+) (true|false) (\[.*?\]) (\[.*?\])", line)
    if not match:
        raise ValueError(f"Invalid table callback: {line}")
    row, key, descending, widths, ids = match.groups()
    return dict(selection=int(row), column=key, descending=descending == "true",
                widths=json.loads(widths), ids=json.loads(ids))


def record(out, history, name, *, edit=False, **details):
    lines = (out / "app.log").read_text().splitlines()
    line = next(line for line in reversed(lines) if line.startswith("table "))
    if edit:
        details["moves"] = sum(line.startswith("move ") for line in lines)
    history.append(dict(state=name, **read_state(line), **details))
    (out / ("edits.json" if edit else "states.json")).write_text(json.dumps(history, indent=2) + "\n")


if __name__ == "__main__":
    # The macOS driver runs in-process and inserts boundaries in its own log.
    import sys
    folder = Path(sys.argv[1])
    current = None
    sequence = [name for name, _ in steps()]
    moves = 0
    frames = []
    for line in (folder / "app.log").read_text().splitlines():
        if line.startswith("table "):
            current = read_state(line)
        elif line.startswith("move "):
            moves += 1
        elif line.startswith("frame "):
            frame = dict(state=line.split()[1], **current)
            if len(frames) >= len(sequence):
                frame["moves"] = moves
            frames.append(frame)
    assert [r["state"] for r in frames] == sequence + [name for name, _ in steps(EDITS)]
    edits = frames[len(sequence):]
    frames = frames[:len(sequence)]
    (folder / "edits.json").write_text(json.dumps(edits, indent=2) + "\n")
    (folder / "states.json").write_text(json.dumps(frames, indent=2) + "\n")
