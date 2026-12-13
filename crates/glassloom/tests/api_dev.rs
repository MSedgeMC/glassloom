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
