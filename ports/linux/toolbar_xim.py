"""Exercise XIM and measure the real Fcitx candidate window on a private X server."""
import json
import os
import re
from pathlib import Path
import subprocess
import sys
import time

from atspi_fixture import Atspi, descendants, eventually, example_application


def configure(home):
    config = Path(os.environ["XDG_CONFIG_HOME"]) / "fcitx5"
    (config / "conf").mkdir(parents=True)
    (config / "profile").write_text("""[Groups/0]
Name=Default
Default Layout=us
DefaultIM=pinyin

[Groups/0/Items/0]
Name=keyboard-us
Layout=

[Groups/0/Items/1]
Name=pinyin
Layout=

[GroupOrder]
0=Default
""")
    (config / "conf/xim.conf").write_text("UseOnTheSpot=True\n")
    (config / "conf/pinyin.conf").write_text("PreeditCursorPositionAtBeginning=False\n")
    # Also support unpacked libime packages outside the system prefix.
    if dictionary := os.environ.get("GLASS_FCITX_DICTIONARY"):
        directory = home / ".local/share/fcitx5/pinyin/dictionaries"
        directory.mkdir(parents=True)
        (directory / "sc.dict").symlink_to(Path(dictionary).resolve(strict=True))


def xdo(*args):
    return subprocess.check_output(["xdotool", *map(str, args)], text=True, timeout=12).strip()


def geometry(window):
    values = dict(line.split("=") for line in xdo("getwindowgeometry", "--shell", window).splitlines())
    return [int(values[key]) for key in ("X", "Y", "WIDTH", "HEIGHT")]


def candidate():
    found = subprocess.run(["xdotool", "search", "--onlyvisible", "--name", "^Fcitx5 Input Window$"],
                           text=True, stdout=subprocess.PIPE, check=False)
    if found.returncode == 1 and not found.stdout:
        return None
    found.check_returncode()
    return geometry(found.stdout.strip())


def study(pid, folder, scale):
    window = xdo("search", "--sync", "--onlyvisible", "--name", "^Adaptive toolbar$")
    xdo("windowmove", window, 0, 72)
    xdo("windowfocus", "--sync", window)
    app = example_application(pid)
    app.set_cache_mask(Atspi.Cache.NONE)
    history = []

    def sample(step):
        time.sleep(.45)
        nodes = list(descendants(app))
        entry, = [n for n in nodes if n.get_name() == "Find places" and n.get_role_name() == "entry"]
        text = entry.get_text_iface()
        popup = candidate()
        rect = geometry(window)
        # Capture the root, including the separate override-redirect candidate window.
        crop = f"{round(640*scale)}x{round(240*scale)}+{rect[0]}+{rect[1]}"
        subprocess.run(["import", "-window", "root", "-crop", crop, "+repage", folder / f"{step}.png"],
                       check=True)
        assert popup == candidate() and rect == geometry(window), step
        history.append(dict(step=step, window=rect, candidate=popup,
                            text=Atspi.Text.get_text(text, 0, -1), caret=Atspi.Text.get_caret_offset(text),
                            selections=[[r.start_offset, r.end_offset] for i in range(Atspi.Text.get_n_selections(text))
                                        for r in [Atspi.Text.get_selection(text, i)]],
                            focused=entry.get_state_set().contains(Atspi.StateType.FOCUSED),
                            options=[n.get_name() for n in nodes if n.get_role_name() == "list item"]))
        (folder / "tree.json").write_text(json.dumps(history, indent=2, ensure_ascii=False) + "\n")

    def ready():
        return any(n.get_name() == "Find places" and n.get_state_set().contains(Atspi.StateType.FOCUSED)
                   for n in descendants(app))

    eventually(ready, "Search field never received keyboard focus")
    # The private server logs request names. Keep the setup ordering up to
    # the first key, without recording per-key diagnostics in the archive.
    def handshake():
        events = re.findall(r"-- (XIM_\w+)", (folder / "fcitx.log").read_text())
        if "XIM_FORWARD_EVENT" in events:
            events = events[:events.index("XIM_FORWARD_EVENT")+1]
        (folder / "handshake.txt").write_text("".join(event+"\n" for event in events))
        return "XIM_CREATE_IC" in events

    eventually(handshake, "No XIM input context")
    time.sleep(.35)
    xdo("type", "--delay", 150, "la")
    sample("seed")
    handshake()
    assert history[-1]["text"] == "la", history[-1]
    xdo("key", "ctrl+space")
    time.sleep(.9)
    xdo("type", "--delay", 125, "zhongguo")
    sample("mark")
    assert history[-1]["candidate"], "No Pinyin candidates. Check the Fcitx Pinyin and Classic UI modules."
    for step, width in (("compact", 240), ("narrow", 180), ("restore", 640)):
        xdo("windowsize", "--sync", window, round(width*scale), round(240*scale))
        sample(step)
    xdo("key", "space")
    sample("commit")
    xdo("type", "--delay", 125, "shui")
    sample("cancel")
    xdo("key", "Escape")
    sample("discard")
    xdo("key", "ctrl+space")
    for step, key in (("undo", "ctrl+z"), ("redo", "ctrl+y")):
        xdo("key", key)
        sample(step)

    xdo("key", "ctrl+a")
    sample("select")
    xdo("key", "ctrl+space")
    time.sleep(.35)
    xdo("type", "--delay", 125, "zhongguo")
    sample("overwrite")
    xdo("key", "space")
    sample("replace")
    xdo("key", "ctrl+space")
    xdo("key", "ctrl+z")
    sample("undo-replace")
    xdo("key", "ctrl+y")
    sample("redo-replace")


if __name__ == "__main__":
    example, output = sys.argv[1:]
    folder = Path(output)
    home = Path.home()
    assert Path(os.environ["XDG_CONFIG_HOME"]) == home / "config"
    configure(home)
    with (folder / "fcitx.log").open("w") as log, subprocess.Popen([
        "fcitx5", "-D", "--verbose=xim=5", "-u", "classicui", "--disable=all",
        "--enable=xcb,xim,keyboard,classicui,pinyin,punctuation,dbus",
    ], stderr=log, stdout=log) as server:
        try:
            eventually(lambda: "@server=fcitx" in subprocess.check_output(["xprop", "-root", "XIM_SERVERS"],
                       text=True), "Fcitx did not register an XIM server")
            with (folder / "app.log").open("w") as app_log, subprocess.Popen(
                [example, "--search-study"], env={**os.environ, "XMODIFIERS": "@im=fcitx"},
                stderr=app_log, stdout=app_log
            ) as app:
                try:
                    study(app.pid, folder, float(os.environ["GPUI_X11_SCALE_FACTOR"]))
                finally:
                    app.terminate()
        finally:
            server.terminate()
