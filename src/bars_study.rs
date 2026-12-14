//! Exercise the example with the same inputs as the other two ports.
#[path = "../crates/glassloom/examples/scroll_bars/scene.rs"]
mod scene;
use gpui::{
    App, Application, Bounds, Keystroke, WindowBounds, WindowOptions, prelude::*, px, size,
};
use std::{path::PathBuf, time::Duration};

pub fn run(dir: PathBuf, dark: bool) {
    Application::new().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(720.), px(400.)), cx);
        let handle = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                |w, cx| {
                    crate::mac::set_capture_appearance(w, dark);
                    cx.new(|cx| scene::Samples::new(w, cx))
                },
            )
            .unwrap();
        cx.activate(true);
        cx.spawn(async move |cx| {
            cx.background_executor()
                .timer(Duration::from_millis(500))
                .await;
            for line in include_str!("../ports/scroll_bars.steps").lines() {
                let mut fields = line.split(':');
                let name = fields.next().unwrap();
                let args: Vec<_> = fields.collect();
                match &args[..] {
                    [] => {}
                    [key] => {
                        gpui::AnyWindowHandle::from(handle)
                            .update(cx, |_, w, app| {
                                w.dispatch_keystroke(Keystroke::parse(key).unwrap(), app);
                            })
                            .unwrap();
                    }
                    [_, _] | [_, _, _, _] => {
                        let mut at = gpui::point(px(0.), px(0.));
                        for (phase, pair) in args.chunks_exact(2).enumerate() {
                            at = gpui::point(
                                px(pair[0].parse().unwrap()),
                                px(pair[1].parse().unwrap()),
                            );
                            handle
                                .update(cx, |_, w, _| {
                                    crate::mac::strength_pointer(w, phase as u8, at)
                                })
                                .unwrap();
                            cx.background_executor()
                                .timer(Duration::from_millis(80))
                                .await;
                        }
                        handle
                            .update(cx, |_, w, _| crate::mac::strength_pointer(w, 2, at))
                            .unwrap();
                    }
                    _ => panic!("unexpected step {line}"),
                }
                cx.background_executor()
                    .timer(Duration::from_millis(400))
                    .await;
                let capture = handle
                    .update(cx, |_, w, _| {
                        crate::mac::capture(w, &dir.join(format!("{name}.png")))
                    })
                    .unwrap();
                assert!(capture.await.unwrap());
                println!("frame {name}");
            }
            cx.update(|cx| cx.quit()).unwrap();
        })
        .detach();
    });
}
