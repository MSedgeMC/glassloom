#!/usr/bin/env python3
"""Grade disabled settings, interrupted picker previews and focus handoffs."""
from functools import partial
import os

from preferences_access import (CHOICES, GROUP, SLIDER, STEPPER, SWITCH, check_events, check_focus,
                                check_values, observations)
from studio_capture import ROOT, changes_at, load, run, step_list

ARCHIVE = ROOT / "evidence/interaction/preferences-availability"
STEPS = step_list("preferences-availability")
until = partial(changes_at, STEPS)


def replay(folder, host):
    rows = observations(folder, host, STEPS)
    previous = None
    moves = 0
    focus = {}
    commits = {"choose-ping": ("Bell", "Ping"), "choose-drop": ("Ping", "Drop")}
    for row in rows:
        step = row["state"]
        target = until(step, ("open", "Preferences"), ("start", SWITCH), ("lock-previews", STEPPER),
                       ("wrap-back", SLIDER), ("wrap-forward", STEPPER), ("previous", SWITCH),
                       ("sound", "Bell"), ("preview", "Drop"), ("cancel", "Bell"), ("pending", "Drop"),
                       ("remove-drop", "Bell"), ("skip", "Ping"), ("wrap", "Bell"), ("reverse", "Ping"),
                       ("back", "Bell"), ("choose-ping", "Ping"), ("skip-back", "Bell"),
                       ("skip-forward", "Ping"), ("preview-drop", "Drop"),
                       ("unavailable-selection", "Bell"), ("away", "Ping"), ("cancel-away", "Bell"),
                       ("restore-selection", "Drop"), ("lock-sound", SLIDER), ("skip-locked-back", STEPPER),
                       ("skip-locked", SLIDER), ("return", "Drop"), ("section-start", SWITCH),
                       ("section-lock", "Drop"), ("section-back", SLIDER), ("section-forward", "Drop"))
        selected = until(step, ("open", "Bell"), ("choose-ping", "Ping"), ("choose-drop", "Drop"))
        disabled = until(step, ("open", ()), ("lock-previews", (SWITCH,)), ("unlock-previews", ()),
                         ("remove-drop", ("Drop",)), ("restore-drop", ()),
                         ("unavailable-selection", ("Drop",)), ("restore-selection", ()),
                         ("lock-sound", (GROUP, *CHOICES)), ("unlock-sound", ()),
                         ("section-lock", (SWITCH, STEPPER)), ("section-unlock", ()))
        peers = check_values(host, step, row.get("automation", row)["controls"], selected=selected,
                             previews=True, repeats=1, volume=0.5, disabled=disabled)
        check_focus(host, row, peers, target)
        if host == "linux":
            for name in (SWITCH, *CHOICES):
                peer = peers[name]
                assert peer["sensitive"] == ("click" in peer["actions"]) == peer["enabled"], (step, peer)
        if step != "open":
            moved = target != previous
            moves += moved
            if host != "windows":
                check_events(host, step, row["events"], target, moved, selection=commits.get(step))
        focus[step] = previous = target
    print(f"{host} · {len(rows)} states, {moves} focus moves, two commits and both cancellations passed")
    return dict(focus=focus, moves=moves, commits={step: new for step, (_, new) in commits.items()})


def speech(folder):
    states = load(folder/"utterances.json")["states"]
    assert list(states) == STEPS
    for step, phrase in {
        "lock-previews": "Repeat alerts spin button 1.",
        "cancel": "Bell selected radio button.",
        "skip": "Ping not selected radio button.",
        "restore-selection": "Drop selected radio button.",
        "lock-sound": "Alert volume horizontal slider 0.5 50 percent.",
        "section-lock": "Drop selected radio button.",
    }.items():
        assert states[step].count(phrase) == 1, (step, states[step])
        assert "Preferences frame" not in states[step], (step, states[step])
    return "selected" in states["choose-drop"]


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
                result["announcedSelection"] = speech(path)
    return data


if __name__ == "__main__":
    run(ARCHIVE, verify)
