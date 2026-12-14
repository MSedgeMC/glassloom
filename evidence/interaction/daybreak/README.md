# Daybreak playback

[Example](../../../crates/glassloom/examples/daybreak/scene.rs) · [Recorded inputs](../../../ports/daybreak.steps) · [Pixel and control checks](../../../scripts/verify-daybreak.py)

Daybreak shows a 704 × 304 pt sky above a pair of control rows. A timed track moves the sun and the center vertex of a 3 × 3 mesh. A separate phase track changes the label on a glass surface. The backdrop and buttons use the same strength setting. Two locally generated RGBA images keep the sky visible.

## Reading the recordings

The 36 steps use logical window coordinates. Consecutive holds and reversals are checked against earlier frames within the same run. Periodic playback uses elapsed time, so the paused position may vary by host. The sun center comes from the visible disk. A wrong final position, a changed image after cancellation or an unfinished refresh fails the replay.

| Frames | What to look for |
| --- | --- |
| dawn through dusk | Five independent samples of the sun and center control point at 300 ms intervals. |
| center through returned | Retarget from noon. The three reverse positions reproduce noon, rising and dawn, including the two vertical edges. |
| playing through manual | Pause and hold preserve the position. Playback finishes at dusk. The Reduce setting still allows an explicit seek to noon. |
| coast through retry | The coast remains visible while waiting, after cancellation and after a decode error. A successful retry displays peaks. |
| pending through late | A newer request supersedes a four-second delay. Wait past the old deadline and check that the peaks still appear. |
| press through pulled | A 32 pt pull fills half the bar. Pass 64 pt, reverse and release below threshold. A second pull past threshold replaces peaks with coast. |
| clear and frost | Both the glass label and the controls change while the image stays fixed. |

## Capture conditions

- [Linux](linux/results.json) uses software Vulkan in X11 and Wayland at 1× and 2×. Each of the 144 snapshots preserves enabled states and keyboard focus through AT-SPI. The pointer remains visible in some Wayland drag frames. The artwork check covers the width below the pointer. The sky check includes both vertical edges.
- [Windows](windows/results.json) uses desktop pointer events on Windows Server 2022 at 96 DPI. [Run 49349043823](https://github.com/cloakyard/glassloom/actions/runs/49349043823) recorded the window in the foreground.

## Mesh sampling

[Run 49347704569](https://github.com/cloakyard/glassloom/actions/runs/49347704569) recorded the original Mac and Windows frames. The [earlier pairs](before/) also include the Linux replay before the atlas fix. Compare Noon and Back within each run. The time and artwork match, so even the outermost columns should be identical. The right edge changed on Mac and Linux. Windows had no visible strip. The original Mac capture used macOS 26.7.3 at 1× with Reduce Motion and Reduce Transparency. Its 304 changed pixels are evidence of the defect. The corrected Mac comparison is pending, so its after value is null and it is excluded from coverage. The [measurements](before/results.json) count all pixel changes and separately count differences above 12 in at least one channel.

The [mesh check](../../../scripts/verify-mesh-edges.py) also compares each of the five positions with X11 at 1× in sRGB. It averages 2 × 2 samples at 2×, removes the sun and badge area and includes the edges. A second check samples the predicted moving mesh vertex against its assigned gold. Each check allows a maximum difference of three levels per channel out of 255. On Windows, X11 and Wayland the exposed sky differed by at most one level between displays.

## Reproduction

Use `scripts/compare-studio-linux --daybreak` to record all Linux cases. The desktop workflow runs the Mac probe and Windows example. Run `python3 scripts/verify-daybreak.py` and `python3 scripts/verify-mesh-edges.py` to regrade the stored files. The source PNGs preserve the capture profiles. Grading converts tagged images to sRGB and excludes the Mac title bar.

This study checks sampled positions, button input, progress and final frames. Hardware presentation timing, inertia and scroll handoff, real network providers, assistive speech and full SwiftUI visual parity remain open.
