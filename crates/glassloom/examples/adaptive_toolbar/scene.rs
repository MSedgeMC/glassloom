use glassloom::{
    GlassButton, GlassControlGroup, GlassToolbar, GlassToolbarAction, GlassToolbarSpacer,
    gpui::{
        Context, FocusHandle, FontWeight, PathBuilder, Render, Window, WindowAppearance, canvas,
        div, point, prelude::*, px, rgb, rgba,
    },
};

const WIDTHS: [usize; 11] = [640, 560, 540, 520, 440, 400, 360, 320, 280, 240, 200];

pub struct Places {
    root: FocusHandle,
    pane: Option<usize>,
    last: &'static str,
}

impl Places {
    pub fn new(cx: &mut Context<Self>, study: bool) -> Self {
        Self {
            root: cx.focus_handle().tab_stop(false),
            pane: study.then_some(WIDTHS[0]),
            last: "Places",
        }
    }

    fn command(
        &self,
        label: &'static str,
        strokes: &'static [&'static [(i8, i8)]],
        cx: &Context<Self>,
    ) -> GlassToolbarAction {
        let pane = self.pane;
        let icon = canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let c = bounds.center();
                if let Some(width) = pane {
                    println!("icon {width} {label} {} {}", f32::from(c.x), f32::from(c.y));
                }
                let mut path = PathBuilder::stroke(px(1.5));
                for stroke in strokes {
                    for (i, &(x, y)) in stroke.iter().enumerate() {
                        let at = c + point(px(x as f32), px(y as f32));
                        if i == 0 {
                            path.move_to(at);
                        } else {
                            path.line_to(at);
                        }
                    }
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, window.text_style().color);
                }
            },
        )
        .size(px(20.));
        let owner = cx.weak_entity();
        GlassToolbarAction::new(label, label, icon, move |_, cx| {
            let _ = owner.update(cx, |view, cx| {
                if let Some(width) = view.pane {
                    println!("action {width} {label}");
                }
                view.last = label;
                cx.notify();
            });
        })
    }
}

impl Render for Places {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );
        let navigation = GlassControlGroup::new("navigation")
            .action(self.command("Previous", &[&[(3, -6), (-3, 0), (3, 6)]], cx))
            .action(self.command("Next", &[&[(-3, -6), (3, 0), (-3, 6)]], cx));
        let organize = GlassControlGroup::new("organize")
            .action(self.command(
                "Pin",
                &[
                    &[
                        (-5, -8),
                        (5, -8),
                        (3, -5),
                        (3, -2),
                        (6, 1),
                        (6, 3),
                        (-6, 3),
                        (-6, 1),
                        (-3, -2),
                        (-3, -5),
                        (-5, -8),
                    ],
                    &[(0, 3), (0, 8)],
                ],
                cx,
            ))
            .action(
                self.command(
                    "Copy",
                    &[
                        &[(-7, 8), (-7, -4), (0, -4), (4, 0), (4, 8), (-7, 8)],
                        &[(-3, -4), (-3, -8), (3, -8), (7, -4), (7, 4), (4, 4)],
                        &[(0, -4), (0, 0), (4, 0)],
                    ],
                    cx,
                )
                .disabled(true),
            )
            .action(self.command(
                "Share",
                &[
                    &[(-3, -2), (-6, -2), (-6, 8), (6, 8), (6, -2), (3, -2)],
                    &[(0, 3), (0, -8)],
                    &[(-4, -4), (0, -8), (4, -4)],
                ],
                cx,
            ));
        let create = GlassControlGroup::new("create").action(self.command(
            "Add",
            &[&[(-6, 0), (6, 0)], &[(0, -6), (0, 6)]],
            cx,
        ));
        let title = div()
            .font_weight(FontWeight::SEMIBOLD)
            .truncate()
            .child("Places");
        let toolbar = GlassToolbar::adaptive("tools", title, px(232.))
            .trailing()
            .group(navigation)
            .spacer(GlassToolbarSpacer::Flexible)
            .group(organize)
            .spacer(GlassToolbarSpacer::Fixed(px(16.)))
            .group(create);
        let pane = div()
            .w_full()
            .when_some(self.pane, |el, w| el.w(px(w as f32)))
            .border_b_1()
            .border_color(rgba(if dark { 0xffffff25 } else { 0x00000019 }))
            .child(toolbar);
        let mut view = div()
            .size_full()
            .text_size(px(15.))
            .bg(rgb(if dark { 0x242426 } else { 0xffffff }))
            .text_color(rgb(if dark { 0xe0e0e0 } else { 0x404040 }))
            .child(pane)
            .child(
                div()
                    .h(px(122.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(self.last),
            );
        if let Some(width) = self.pane {
            // Drive a real layout change in a fixed client area, even on tiling desktops.
            let mut row = div().flex().justify_center().text_size(px(13.));
            for w in WIDTHS {
                row = row.child(
                    div()
                        .id(w)
                        .flex()
                        .justify_center()
                        .items_center()
                        .w(px(56.))
                        .h(px(36.))
                        .rounded(px(12.))
                        .cursor_pointer()
                        .when(w == width, |el| el.bg(rgba(0x2484ff42)))
                        .child(w.to_string())
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.pane = Some(w);
                            println!("width {w}");
                            cx.notify();
                        })),
                );
            }
            view = view.child(row);
        }
        view.track_focus(&self.root)
            .on_key_down(GlassButton::handle_tab)
    }
}
