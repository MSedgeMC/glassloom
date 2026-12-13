use glassloom::{
    GlassDisclosureTableRow, GlassSurface, GlassTable, GlassTableColumn, GlassTableData,
    GlassTableRow, GlassTableState,
    gpui::{Context, FontWeight, Render, Window, div, prelude::*, px, rgb},
};

fn album(id: usize, title: &'static str, genre: &'static str, tracks: i64) -> GlassTableRow {
    GlassTableRow::new(id)
        .custom("title", title, move |_, _, _| {
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .flex_none()
                        .size(px(12.))
                        .rounded(px(3.))
                        .bg(rgb(0xf22e00 + (id * 16) as u32)),
                )
                .child(title)
        })
        .text("genre", genre)
        .number("tracks", tracks)
}

pub struct Library {
    data: GlassTableData,
    state: GlassTableState,
    study: bool,
}

impl Library {
    pub fn new(study: bool) -> Self {
        let mut state = GlassTableState::default();
        state.sort_by("title", false);
        let folder = GlassDisclosureTableRow::new(
            album(1, "Albums", "Folder", 18),
            [
                album(14, "Blue Hour", "Jazz", 11),
                album(15, "Echo", "Ambient", 7),
            ],
        );
        let data = GlassTableData::new(
            [
                GlassTableColumn::new("title", "Title", px(242.)).min_width(px(154.)),
                GlassTableColumn::new("genre", "Genre", px(172.)).min_width(px(114.)),
                GlassTableColumn::new("tracks", "Tracks", px(109.)).min_width(px(84.)),
            ],
            [
                folder.into(),
                album(2, "Cascade", "Ambient", 12),
                album(3, "Dawn", "Jazz", 8),
                album(4, "Fields", "Acoustic", 15),
                album(5, "Glass", "Ambient", 4),
                album(6, "Harbor", "Folk", 11),
                album(7, "Moss", "Acoustic", 7),
                album(8, "North", "Jazz", 10),
                album(9, "Orbit", "Electronic", 14),
                album(10, "Pine", "Folk", 3),
                album(11, "Rain", "Ambient", 9),
                album(12, "Surf", "Electronic", 6),
                album(13, "Wind", "Jazz", 5),
            ],
        );
        Self { data, state, study }
    }
}

impl Render for Library {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.study {
            let (key, desc) = self.state.sort().unwrap();
            let ids = self.data.visible_rows(&self.state);
            let widths = [("title", 242.), ("genre", 172.), ("tracks", 109.)]
                .map(|(key, initial)| f32::from(self.state.width(key).unwrap_or(px(initial))));
            println!(
                "table {} {key} {desc} {widths:?} {ids:?}",
                self.state.current().unwrap_or(0)
            );
        }
        let view = cx.weak_entity();
        let table = GlassTable::new(
            "music",
            "Releases",
            &self.data,
            &self.state,
            move |state, _, cx| {
                let _ = view.update(cx, |host, cx| {
                    host.state = state;
                    cx.notify();
                });
            },
        )
        .multiple_selection(true);
        let (glass, foreground) =
            GlassSurface::at_strength(0.5, px(20.)).with_adaptive_foreground(window);
        let bar = div()
            .relative()
            .flex_none()
            .w_full()
            .h(px(64.))
            .bg(rgb(0x388fa3))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .absolute()
                    .left(px(396.))
                    .w(px(18.))
                    .h_full()
                    .bg(rgb(0xff9126)),
            )
            .child(
                div()
                    .relative()
                    .w(px(520.))
                    .h(px(40.))
                    .px(px(18.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(13.))
                    .text_color(foreground)
                    .child(glass)
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("Library"))
                    .child("13 releases"),
            );
        div().flex().flex_col().size_full().child(bar).child(table)
    }
}
