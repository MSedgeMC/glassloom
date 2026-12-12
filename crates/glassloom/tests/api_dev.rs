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
