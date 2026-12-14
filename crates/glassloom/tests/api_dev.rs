//! Consumer checks for APIs added since the published release.
use glassloom::{GlassMenu, gpui::IntoElement};

fn element(_: impl IntoElement) {}

#[test]
fn nested_menu_commands() {
    fn weight(m: glassloom::GlassMenuItems) -> glassloom::GlassMenuItems {
        m.item("Fine", |_, _| {})
            .disabled_item("Medium")
            .separator()
            .item("Heavy", |_, _| {})
    }
    element(
        GlassMenu::new("layers", "Layers")
            .submenu("Style", |m| m.submenu("Weight", weight))
            .submenu_delay(Some(std::time::Duration::from_millis(170)))
            .opaque_backdrop(glassloom::gpui::rgb(0x388fa3))
            .strength(0.35)
            .opaque(false),
    );
}

#[test]
fn menu_accessories_follow_the_same_saved_appearance_profile() {
    use glassloom::{
        GlassParameter::MenuPanelRadius,
        GlassProfiles,
        gpui::{WindowAppearance::*, rgb},
    };
    let profile: GlassProfiles = "glassloom-calibration-v2\nmenu.panel.radius=7\n\
        light.menu.opaque.closed=0\ndark.menu.opaque.open=1\n"
        .parse()
        .unwrap();
    let saved: GlassProfiles = profile.to_string().parse().unwrap();
    let host = rgb(0x388fa3);
    let defaults = GlassProfiles::default();
    for theme in [Light, VibrantLight, Dark, VibrantDark] {
        assert_eq!(saved.for_appearance(theme).value(MenuPanelRadius), 7.);
        assert_eq!(
            saved.opaque_menu_colors(theme, Some(host)),
            defaults.opaque_menu_colors(theme, Some(host))
        );
        let dark = matches!(theme, Dark | VibrantDark);
        let [fill, foreground] = saved.opaque_menu_trigger_colors(theme, Some(host), dark);
        assert_eq!(fill, if dark { rgb(0xffffff) } else { host });
        assert_eq!(foreground.r, 0.);
        assert_eq!(
            saved.opaque_menu_trigger_colors(theme, Some(host), !dark),
            defaults.opaque_menu_trigger_colors(theme, Some(host), !dark)
        );
    }
}

#[test]
fn share_panel_style_with_a_custom_preview() {
    use glassloom::{
        GlassMenuSurface,
        gpui::{App, Div, Window},
    };
    let panel = GlassMenuSurface::default()
        .strength(0.42)
        .opaque_backdrop(glassloom::gpui::rgb(0x388fa3))
        .opaque(false);
    element(
        GlassMenu::new("preview", "Layers")
            .surface(panel)
            .opaque_trigger_backdrop(glassloom::gpui::rgb(0x252830))
            .item("Layers", |_, _| {}),
    );
    let _: fn(GlassMenuSurface, &Window, &App) -> Div = GlassMenuSurface::element;
    let _: fn(GlassMenuSurface, &Window) -> bool = GlassMenuSurface::is_opaque;
}

#[test]
fn linked_controls_share_decimal_steps_and_a_short_last_interval() {
    use glassloom::{GlassGauge, GlassSlider, GlassStepper, GlassValueRange};

    let range = GlassValueRange::new(0.0..=1.04).step(0.1);
    for i in 0..10 {
        // Decimal input and computed grid values need not have the same binary rounding.
        let midpoint = (i * 10 + 5) as f64 / 100.;
        let stop = f64::from(i + 1) * 0.1;
        assert_eq!(range.snap(midpoint), stop);
        assert_eq!(range.snap(midpoint - 1e-9), f64::from(i) * 0.1);
        assert_eq!(range.snap(stop), stop);
    }
    assert_eq!(range.snap(1.019), 1.);
    assert_eq!(range.snap(1.02), 1.04);
    assert_eq!(range.fraction(1.02), 1.);
    assert_eq!(range.fraction(f64::NAN), 0.);
    let value = 0.15;
    element(
        GlassSlider::new("slider", "Strength", range, value, |_, _, _| {})
            .strength(range.fraction(value)),
    );
    element(GlassStepper::new(
        "stepper",
        "Fine adjustment",
        range,
        value,
        |_, _, _| {},
    ));
    element(GlassGauge::new("gauge", "Current strength", range, value));
}

#[test]
fn table_edits_share_cells_and_keep_moves_scoped_to_their_original_siblings() {
    use glassloom::{
        GlassDisclosureTableRow, GlassTableColumn, GlassTableData, GlassTableMove, GlassTableRow,
        GlassTableState, gpui::px,
    };
    let row = GlassTableRow::new;
    let folder = GlassDisclosureTableRow::new(
        row(1),
        [
            row(2).custom("title", "Zulu", |_, _, _| -> glassloom::gpui::Div {
                panic!("a data edit must not build a view")
            }),
            row(3).text("title", "Alpha"),
        ],
    );
    let original = GlassTableData::new(
        [GlassTableColumn::new("title", "Title", px(250.))],
        [folder.into(), row(4)],
    );
    let mut state = GlassTableState::default();
    state.select(Some(2));
    state.set_expanded(1, true);
    let previous = original.visible_rows(&state);
    let mut edited = original.clone();
    let request = GlassTableMove {
        row: 2,
        parent: Some(1),
        before: None,
    };
    use glassloom::GlassTableMoveDirection::{Down, Up};
    assert_eq!(original.adjacent_move(&state, 2, Down), Some(request));
    assert!(original.adjacent_move(&state, 2, Up).is_none());
    assert!(original.adjacent_move(&state, 3, Down).is_none());
    assert!(original.adjacent_move(&state, 999, Up).is_none());
    assert!(edited.move_row(request));
    assert_eq!(edited.adjacent_move(&state, 2, Up).unwrap().before, Some(3));
    assert!(
        !edited.move_row(request),
        "a replayed append must be a no-op"
    );
    assert!(!edited.move_row(GlassTableMove {
        before: Some(4),
        ..request
    }));
    assert!(!edited.move_row(GlassTableMove {
        parent: None,
        ..request
    }));
    assert!(!edited.move_row(GlassTableMove { row: 99, ..request }));
    assert!(edited.move_to_start(4));
    assert_eq!(*edited.visible_rows(&state), [4, 1, 3, 2]);
    assert_eq!(*previous, [1, 2, 3, 4]);
    assert!(std::rc::Rc::ptr_eq(
        &previous,
        &original.visible_rows(&state)
    ));
    state.sort_by("title", true);
    assert_eq!(*edited.visible_rows(&state), [4, 1, 2, 3]);
    assert!(edited.adjacent_move(&state, 2, Up).is_none());
    state.clear_sort();
    assert_eq!(*edited.visible_rows(&state), [4, 1, 3, 2]);
    assert_eq!(state.current(), Some(2));
}

#[test]
fn table_column_limits_survive_hiding_restoring_and_refitting() {
    use glassloom::{GlassTable, GlassTableColumn, GlassTableData, GlassTableState, gpui::px};
    let data = GlassTableData::new(
        [
            GlassTableColumn::new("title", "Title", px(242.))
                .min_width(px(154.))
                .max_width(px(334.)),
            GlassTableColumn::new("genre", "Genre", px(172.))
                .min_width(px(114.))
                .max_width(px(244.)),
            GlassTableColumn::new("tracks", "Tracks", px(109.))
                .min_width(px(84.))
                .max_width(px(194.)),
        ],
        [],
    );
    let mut s = GlassTableState::default();
    s.set_width("genre", px(161.));
    let widths = |state: &GlassTableState, width| {
        GlassTable::new("table", "Releases", &data, state, |_, _, _| {})
            .size(px(width), px(264.))
            .column_widths()
    };
    assert_eq!(widths(&s, 560.), [px(242.), px(161.), px(120.)]);
    assert!(data.toggle_column(&mut s, "genre", px(560.)));
    assert_eq!(widths(&s, 560.), [px(329.), px(194.)]);
    assert!(data.toggle_column(&mut s, "genre", px(560.)));
    assert_eq!(widths(&s, 560.), [px(248.), px(161.), px(114.)]);
    assert_eq!(widths(&s, 1100.), [px(334.), px(244.), px(194.)]);
    assert_eq!(widths(&s, 200.), [px(154.), px(114.), px(84.)]);
    assert!(data.toggle_column(&mut s, "genre", px(560.)));
    assert!(data.toggle_column(&mut s, "tracks", px(560.)));
    assert!(!data.toggle_column(&mut s, "title", px(560.)));
    assert!(!data.toggle_column(&mut s, "unknown", px(560.)));
    assert_eq!(widths(&s, 560.), [px(334.)]);
}

#[test]
fn toolbar_commands_move_as_a_unit_while_the_host_retains_its_state() {
    use glassloom::{
        GlassControlGroup, GlassToolbar, GlassToolbarAction, GlassToolbarMetrics,
        GlassToolbarSpacer,
        gpui::{div, px},
    };
    use std::{cell::Cell, rc::Rc};

    let index = Rc::new(Cell::new(0_usize));
    let previous = index.clone();
    let history = GlassControlGroup::new("history")
        .overflow_label("History")
        .priority(10)
        .action(
            GlassToolbarAction::new("back", "Back", div(), move |_, _| {
                previous.set(previous.get().saturating_sub(1));
            })
            .disabled(index.get() == 0),
        )
        .action(GlassToolbarAction::new(
            "next",
            "Next",
            div(),
            move |_, _| {
                index.set(index.get() + 1);
            },
        ));
    element(GlassToolbar::titled("title", "Places").leading_inset(px(96.)));
    element(
        GlassToolbar::adaptive("browser", div(), px(120.))
            .metrics(GlassToolbarMetrics {
                diameter: px(32.),
                restore_margin: px(6.),
                live_restore_margin: px(2.),
                ..Default::default()
            })
            .group(history)
            .spacer(GlassToolbarSpacer::Flexible)
            .group(
                GlassControlGroup::new("changes").action(GlassToolbarAction::new(
                    "save",
                    "Save",
                    div(),
                    |_, _| {},
                )),
            )
            .strength(0.65)
            .overflow_label("More actions"),
    );
}

#[test]
fn collapsed_inspector_defers_panel_and_clamps_preferred_width() {
    use glassloom::{
        GlassInspector, GlassSafeAreaBar, GlassScrollEdgeStyle, GlassScrollReader, GlassScrollView,
        gpui::{Div, div, px},
    };
    let narrow = GlassInspector::new().column_width(px(130.), px(80.), px(240.));
    assert_eq!(narrow.preferred_width(), px(130.));
    let wide = GlassInspector::new().column_width(px(130.), px(300.), px(240.));
    assert_eq!(wide.preferred_width(), px(240.));
    let reader = GlassScrollReader::new();
    let page = GlassScrollView::vertical("swatches", &reader, px(250.))
        .start_bar(GlassSafeAreaBar::new(px(40.), div()).edge_style(GlassScrollEdgeStyle::Hard))
        .end_bar(GlassSafeAreaBar::new(px(32.), div()).strength(0.25))
        .content(px(320.), div());
    element(wide.view("inspect", page, || -> Div {
        panic!("collapsed inspector built its controls")
    }));
}

#[test]
fn command_groups_preserve_anchors_and_drop_replaced_shortcuts() {
    use glassloom::{
        GlassCommand, GlassCommandGroup, GlassCommandMenu, GlassCommandPlacement::*, GlassCommands,
        commands::*,
    };
    let entry =
        |id: &'static str| GlassCommandGroup::new(id).item(GlassCommand::new(id, ToggleSidebar));
    let menu = GlassCommandMenu::new("File")
        .group(GlassCommandGroup::new("print").item(GlassCommand::shortcut(
            "Old print",
            ToggleToolbar,
            "cmd-t",
            "ctrl-t",
        )))
        .place("print", After, entry("after"))
        .unwrap()
        .place("print", Replace, entry("save"))
        .unwrap()
        .place("print", Before, entry("before"))
        .unwrap()
        .group(GlassCommandGroup::new("tools").item(GlassCommand::shortcut(
            "Tools",
            ToggleInspector,
            "cmd-t",
            "ctrl-t",
        )));
    let commands = GlassCommands::new([menu]).unwrap();
    assert_eq!(
        commands.menus()[0]
            .commands()
            .map(GlassCommand::title)
            .collect::<Vec<_>>(),
        ["before", "save", "after", "Tools"]
    );
}

#[test]
fn reject_ambiguous_shortcuts_even_across_different_menus() {
    use glassloom::{
        GlassCommand, GlassCommandError, GlassCommandGroup, GlassCommandMenu,
        GlassCommandPlacement::Before, GlassCommands, commands::*,
    };
    let collision = GlassCommandMenu::new("File").group(GlassCommandGroup::new("saved").item(
        GlassCommand::shortcut("Duplicate", ToggleToolbar, "cmd-shift-z", "shift-ctrl-z"),
    ));
    assert!(matches!(
        GlassCommands::new([GlassCommandMenu::edit(), collision]),
        Err(GlassCommandError::DuplicateShortcut(_))
    ));
    assert!(matches!(
        GlassCommandMenu::view().place("missing", Before, GlassCommandGroup::sidebar()),
        Err(GlassCommandError::MissingGroup(_))
    ));
    assert!(matches!(
        GlassCommands::new([GlassCommandMenu::view().group(GlassCommandGroup::sidebar())]),
        Err(GlassCommandError::DuplicateGroup(_))
    ));
}

#[test]
fn compose_a_window_menu_without_the_default_view_menu() {
    use glassloom::{GlassCommand, GlassCommandGroup, GlassCommandMenu, GlassCommands};
    // A host can rearrange the View commands and still install the standard
    // editor bindings alongside them.
    let window = GlassCommandMenu::new("Window")
        .group(GlassCommandGroup::inspector())
        .group(GlassCommandGroup::toolbar())
        .group(GlassCommandGroup::sidebar());
    let commands = GlassCommands::new([GlassCommandMenu::edit(), window]).unwrap();
    let window = &commands.menus()[1];
    assert_eq!(
        window
            .commands()
            .map(GlassCommand::title)
            .collect::<Vec<_>>(),
        [
            "Toggle Inspector",
            "Toggle Toolbar",
            "Customize Toolbar…",
            "Toggle Sidebar"
        ]
    );
    element(window.trigger("window").strength(0.25));
}

#[test]
fn constructing_scene_controls_does_not_allocate_documents_or_open_windows() {
    use glassloom::{GlassAlertScene, GlassDocumentGroup, GlassWindow, gpui::*};

    struct Draft;
    impl Render for Draft {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    let documents = GlassDocumentGroup::new(
        |_: &u64, _| panic!("requested options during render"),
        |_, _, _| -> Entity<Draft> { panic!("created document during render") },
    );
    let tools = GlassWindow::utility(
        |_| panic!("requested utility options during render"),
        |_, _| -> Entity<Draft> { panic!("opened tools during render") },
    );
    let alert = GlassAlertScene::new("Discard?", "Cannot undo.", "Discard", |_, _| {
        panic!("answered before presentation")
    })
    .destructive(true)
    .strength(0.35);
    for _ in 0..2 {
        element(GlassDocumentGroup::new_document_button(
            &documents.clone(),
            "new",
            "New draft",
            |_| panic!("allocated a key before the user clicked"),
        ));
        element(GlassWindow::visibility_toggle(
            &tools.clone(),
            "tools",
            "Tools",
        ));
    }
    assert!(!documents.is_open(&1) && documents.handle(&1).is_none());
    assert!(!tools.is_open() && tools.handle().is_none());
    assert!(!alert.is_open());
}
