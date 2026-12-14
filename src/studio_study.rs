//! Target only the front window. Capture actual title, window ID and count
//! after the event loop settles, independently of the expected destination.
#[path = "../crates/glassloom/examples/studio/scene.rs"]
mod scene;
use gpui::{App, Application, Keystroke, prelude::*, px};
use std::{io::Write, path::PathBuf, time::Duration};

pub fn run(dir: PathBuf) {
    Application::new().run(move |cx: &mut App| {
        scene::install(cx, |w| crate::mac::set_capture_appearance(w, false));
        cx.spawn(async move |cx| {
            let mut log = std::fs::File::create(dir.join("windows.tsv")).unwrap();
            for line in include_str!("../ports/studio.steps").lines() {
                let step = line.split(':').next().unwrap();
                let input = line.rsplit(':').next().unwrap();
                if !input.is_empty() {
                    let handle = cx.update(|cx| cx.active_window().unwrap()).unwrap();
                    if let Some((x, y)) = input.split_once(',') {
                        let at = gpui::point(px(x.parse().unwrap()), px(y.parse().unwrap()));
                        for phase in [0, 2] {
                            handle
                                .update(cx, |_, w, _| crate::mac::strength_pointer(w, phase, at))
                                .unwrap();
                            cx.background_executor()
                                .timer(Duration::from_millis(80))
                                .await;
                        }
                    } else {
                        let key = input.replace("ctrl-", "cmd-");
                        handle
                            .update(cx, |_, w, cx| {
                                w.dispatch_keystroke(Keystroke::parse(&key).unwrap(), cx);
                            })
                            .unwrap();
                    }
                }
                cx.background_executor()
                    .timer(Duration::from_millis(730))
                    .await;
                let (handle, count) = cx
                    .update(|cx| (cx.active_window().unwrap(), cx.windows().len()))
                    .unwrap();
                let (title, capture) = handle
                    .update(cx, |_, w, _| {
                        (
                            w.window_title(),
                            crate::mac::capture(w, &dir.join(format!("{step}.png"))),
                        )
                    })
                    .unwrap();
                writeln!(
                    log,
                    "{step}\t{title}\t{count}\t{}",
                    handle.window_id().as_u64()
                )
                .unwrap();
                println!("{step} {title} {count}");
                assert!(capture.await.unwrap());
            }
            cx.update(|cx| cx.quit()).unwrap();
        })
        .detach();
    });
}
