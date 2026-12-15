#!/usr/bin/env python3
"""Check keyboard routing, external focus queries, event targets and Orca output."""
from functools import partial
import os

from studio_capture import ROOT, changes_at, load, run, step_list

ARCHIVE = ROOT / "evidence/interaction/preferences-focus"
STEPS = step_list("preferences-focus")
until = partial(changes_at, STEPS)
SWITCH = "Show notification previews on the lock screen"
STEPPER = "Repeat alerts"
GROUP = "Notification sound"
CHOICES = ("Bell", "Drop", "Ping")
SLIDER = "Alert volume"
ROLES = {
    "mac": ("AXCheckBox", "AXIncrementor", "AXRadioGroup", "AXRadioButton", "AXSlider"),
    "windows": ("Button", "Spinner", "Group", "RadioButton", "Slider"),
    "linux": ("toggle button", "spin button", "panel", "radio button", "slider"),
}


def check_values(host, step, controls):
    switch, stepper, group, choice, slider = ROLES[host]
    roles = {SWITCH: switch, STEPPER: stepper, GROUP: group, SLIDER: slider, **dict.fromkeys(CHOICES, choice)}
    enabled = until(step, ("open", True), ("off", False), ("on", True))
    selected = until(step, ("open", "Bell"), ("drop", "Drop"))
    expected = {SWITCH: enabled, STEPPER: until(step, ("open", 1), ("twice", 2)),
                SLIDER: until(step, ("open", 0.5), ("louder", 0.6), ("set-volume", 0.8)),
                **{name: name == selected for name in CHOICES}}
    peers = {c["name"]: c for c in controls if c["role"] != "frame"}
    assert len(peers) == sum(c["role"] != "frame" for c in controls), step
    # AppKit and UIA omit fully clipped peers in the scrolling pane.
    if host == "linux":
        assert set(peers) == set(expected), step
    elif STEPS.index(step) < STEPS.index("pane"):
        assert set(peers) == set(roles), step
    if GROUP in peers:
        assert set(CHOICES) <= peers.keys(), step
        if host == "windows":
            assert peers[GROUP]["selection"] == [selected], step
    for name, peer in peers.items():
        assert peer["enabled"] and peer["role"] == roles[name], (step, peer)
        if name == GROUP:
            continue
        if host == "windows":
            if name == SWITCH:
                value = {"On": True, "Off": False}[peer["toggle"]]
            elif name in CHOICES:
                value = peer["selected"]
            else:
                assert not peer["range"]["readOnly"]
                value = peer["range"]["value"]
        elif host == "linux" and (name == SWITCH or name in CHOICES):
            value = peer["checked"]
        else:
            value = peer["value"]
        assert value == expected[name], (step, peer, expected[name])
    return peers


def check_events(host, step, events, target, moved):
    # A layout pass, a changed value or a commit on the current radio
    # button must not look like a second focus move.
    if host == "mac":
        expected = [("AXFocusedUIElementChanged", target)] if moved else []
        if step == "drop":
            expected.append(("AXSelectedChildrenChanged", GROUP))
        if step in ("off", "on", "twice", "louder", "set-volume", "drop"):
            expected.append(("AXValueChanged", target))
        actual = [(e["event"], e["name"]) for e in events]
    else:
        expected = [("object:state-changed:focused", target, 1)] if moved else []
        if step == "drop":
            expected.extend([("object:state-changed:checked", "Bell", 0),
                             ("object:state-changed:checked", "Drop", 1)])
        elif step in ("on", "off"):
            expected.append(("object:state-changed:pressed", SWITCH, int(step == "on")))
        elif step in ("twice", "louder", "set-volume"):
            expected.append(("object:property-change:accessible-value", target, 0))
        actual = [(e["event"], e["name"], e["detail"]) for e in events]
    assert sorted(actual) == sorted(expected), (step, actual, expected)


def replay(folder, host):
    rows = load(folder/"observations.json")
    if host == "windows":
        rows = rows["states"]
    if host == "mac":
        assert (folder/"keyboard-navigation.txt").read_text().strip() == "on"
    else:
        assert len({r["window"] for r in rows}) == 1
        assert all(r["title"] == "Preferences" and r["windows"] == 1 and not r.get("assisted") for r in rows)
    assert [row["state"] for row in rows] == STEPS
    focus, moves = {}, 0
    previous = None
    for row in rows:
        step = row["state"]
        expected = until(step, ("open", "Preferences"), ("start", SWITCH), ("repeat", STEPPER),
                         ("sound", "Bell"), ("next", "Drop"), ("volume", SLIDER), ("wrap", SWITCH),
                         ("back", SLIDER), ("focus-switch", SWITCH), ("focus-volume", SLIDER),
                         ("first", SWITCH), ("second", STEPPER), ("third", "Drop"), ("fourth", SLIDER),
                         ("reverse", "Drop"), ("previous", STEPPER), ("return", SWITCH))
        snapshot = row.get("automation", row)
        controls = snapshot["controls"]
        peers = check_values(host, step, controls)
        if host != "windows":
            flags = [c["name"] for c in controls if c["focused"]]
            assert flags == ([] if host == "mac" and step == "open" else [expected]), (step, flags)
        if host != "linux":
            focused = snapshot["focused"]
            assert focused["name"] == expected, (step, focused, expected)
            if step != "open":
                assert focused == peers[expected], (step, focused, peers[expected])
            if host == "windows" and STEPS.index(step) >= STEPS.index("pane"):
                assert row["dpi"] == 96 and row["size"] == [640, 536]
                x, y, width, height = focused["rect"]
                assert 0 <= x < x+width <= 640 and 64 <= y < y+height <= until(
                    step, ("pane", 256), ("short", 172)), (step, focused)
        if step != "open":
            moved = expected != previous
            moves += moved
            if host != "windows":
                check_events(host, step, row["events"], expected, moved)
        focus[step] = previous = expected
    print(f"{host} · {len(rows)} snapshots, {moves} focus moves, keyboard and assistive edits passed")
    return dict(focus=focus, moves=moves)


def check_speech(folder, backend):
    speech = load(folder/"utterances.json")["states"]
    assert list(speech) == STEPS
    for step, phrase in {
        "start": SWITCH + " toggle button pressed.", "off": "not pressed", "twice": "2",
        "sound": "Bell selected radio button.", "next": "Drop not selected radio button.",
        "louder": "0.6", "back": "Alert volume horizontal slider 0.6 60 percent.",
        "set-volume": "0.8", "on": "pressed", "second": "Repeat alerts spin button 2.",
        "third": "Drop selected radio button.", "fourth": "Alert volume horizontal slider 0.8 80 percent.",
        "reverse": "Drop selected radio button.",
    }.items():
        assert speech[step].count(phrase) == 1, (backend, step, speech[step])
    committed = "selected" in speech["drop"]
    if backend == "x11":
        assert committed, speech["drop"]
    print(f"Orca · {backend} · immediate selection announcement: {committed}")
    return committed


def verify(folder, host):
    if host != "linux":
        return replay(folder, host)
    data = {}
    for backend in ("x11", "wayland"):
        for scale in (1, 2):
            key = f"{backend}/{scale}"
            path = folder/key
            data[key] = result = replay(path, host)
            if folder == ARCHIVE/"linux" or os.getenv("GLASS_PREFERENCES_ORCA") or (path/"utterances.json").exists():
                result["announcedSelection"] = check_speech(path, backend)
    return data


if __name__ == "__main__":
    run(ARCHIVE, verify)
