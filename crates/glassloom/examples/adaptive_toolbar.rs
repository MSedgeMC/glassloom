//! Resize the window and try the same commands inline and in More.
#[path = "adaptive_toolbar/scene.rs"]
mod scene;
use glassloom::gpui::{
    App, Application, Bounds, WindowBounds, WindowOptions, prelude::*, px, size,
};

fn main() {
    #[cfg(gpui_accesskit)]
    let app = Application::with_platform(gpui_linux::current_platform(false));
    #[cfg(not(gpui_accesskit))]
    let app = Application::new();
    app.run(|cx: &mut App| {
        let height = 280.;
        let bounds = Bounds::centered(None, size(px(640.), px(height)), cx);
        let opened = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |window, cx| {
                window.set_window_title("Adaptive toolbar");
                cx.new(|cx| {
                    if std::env::args().any(|arg| arg == "--resize-study") {
                        scene::Places::resize_study(window, cx)
                    } else if std::env::args().any(|arg| arg == "--focus-study") {
                        scene::Places::focus_study(window, cx)
                    } else {
                        scene::Places::new(cx, std::env::args().any(|arg| arg == "--study"))
                    }
                })
            },
        );
        #[cfg(gpui_accesskit)]
        opened.detach_and_log_err(cx);
        #[cfg(not(gpui_accesskit))]
        opened.unwrap();
        cx.activate(true);
    });
}
