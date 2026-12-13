//! One action definition drives the inline button and overflow command.
use crate::{
    GlassButton, GlassGeometryReader, GlassMenu, GlassMenuItems, GlassToolbarGroup,
    button::PressAction, menu::ToolbarMenu,
};
use gpui::{
    AnyElement, App, ElementId, FocusHandle, Pixels, SharedString, Window, div, prelude::*, px,
};
use std::{collections::HashMap, rc::Rc};

/// A toolbar command with a stable ID, an accessible menu label and an inline icon.
/// Use distinct command IDs across the entire toolbar, including hidden groups.
pub struct GlassToolbarAction {
    id: ElementId,
    label: SharedString,
    icon: AnyElement,
    press: PressAction,
    focus: Option<FocusHandle>,
    disabled: bool,
}

impl GlassToolbarAction {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        icon: impl IntoElement,
        action: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: icon.into_any_element(),
            press: Rc::new(action),
            focus: None,
            disabled: false,
        }
    }

    /// Use a stable host handle for programmatic focus while the button is inline.
    /// The overflow menu owns keyboard input while the command is hidden.
    pub fn track_focus(mut self, handle: &FocusHandle) -> Self {
        self.focus = Some(handle.clone());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    fn button(self, focus: Option<&FocusHandle>) -> GlassButton {
        let invoke = self.press;
        let button = GlassButton::new(self.id, self.label, move |w, cx| invoke(w, cx))
            .content(self.icon)
            .disabled(self.disabled);
        if let Some(focus) = focus.or(self.focus.as_ref()) {
            button.track_focus(focus)
        } else {
            button
        }
    }

    fn append(menu: GlassMenuItems, action: Self) -> GlassMenuItems {
        if action.disabled {
            menu.disabled_item(action.label)
        } else {
            let invoke = action.press;
            menu.item(action.label, move |w, cx| invoke(w, cx))
        }
    }
}

/// A group of independently operable icons that shares one glass capsule.
/// The whole group moves together when placed in an adaptive toolbar.
#[derive(IntoElement)]
pub struct GlassControlGroup {
    id: ElementId,
    actions: Vec<GlassToolbarAction>,
    priority: i32,
    label: Option<SharedString>,
    strength: f32,
    opaque: bool,
}

impl GlassControlGroup {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            actions: vec![],
            priority: 0,
            label: None,
            strength: 0.5,
            opaque: false,
        }
    }

    pub fn action(mut self, action: GlassToolbarAction) -> Self {
        assert!(
            self.actions.len() < u8::MAX as usize,
            "too many control group actions"
        );
        self.actions.push(action);
        self
    }

    /// Override the overflow submenu title. By default the command labels
    /// are joined with " / ". A single command always appears at the top level.
    pub fn overflow_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    fn append(self, menu: GlassMenuItems) -> GlassMenuItems {
        if self.actions.len() == 1 {
            return self
                .actions
                .into_iter()
                .fold(menu, GlassToolbarAction::append);
        }
        let label = self.label.unwrap_or_else(|| {
            self.actions
                .iter()
                .map(|a| a.label.as_ref())
                .collect::<Vec<&str>>()
                .join(" / ")
                .into()
        });
        menu.submenu(label, |items| {
            self.actions
                .into_iter()
                .fold(items, GlassToolbarAction::append)
        })
    }

    /// Higher priorities stay visible longer. Ties keep the earlier group.
    pub fn priority(mut self, priority: i32) -> Self {
        self.priority = priority;
        self
    }

    pub fn strength(mut self, strength: f32) -> Self {
        self.strength = strength;
        self
    }

    pub fn opaque(mut self, opaque: bool) -> Self {
        self.opaque = opaque;
        self
    }

    fn inline(self, handles: &HashMap<ElementId, FocusHandle>) -> GlassToolbarGroup {
        let mut group = GlassToolbarGroup::new(self.id, px(DIAMETER))
            .capsule(px(DIAMETER))
            .gap(px(GAP))
            .toolbar_highlight(true)
            .strength(self.strength)
            .opaque(self.opaque);
        for action in self.actions {
            let focus = handles.get(&action.id);
            group = group.button(action.button(focus));
        }
        group
    }
}

const DIAMETER: f32 = 36.;
const GAP: f32 = 9.;
const SEPARATION: f32 = 16.;

impl RenderOnce for GlassControlGroup {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.inline(&HashMap::new())
    }
}

/// Space between successive toolbar groups. Flexible spacers share excess
/// width equally. Leading, trailing and orphaned spacers take no space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GlassToolbarSpacer {
    Fixed(Pixels),
    Flexible,
}

impl GlassToolbarSpacer {
    fn minimum(self) -> Pixels {
        match self {
            Self::Fixed(width) => width,
            Self::Flexible => px(SEPARATION),
        }
    }
}

struct Slot {
    before: GlassToolbarSpacer,
    group: GlassControlGroup,
}

impl Slot {
    fn width(&self) -> Pixels {
        let count = self.group.actions.len() as f32;
        px((DIAMETER + GAP) * count - GAP)
    }
}

struct Layout {
    visible: Vec<bool>,
    leading: Pixels,
    extra: Pixels,
    overflow_gap: Option<Pixels>,
}

// Reserve the overflow trigger as soon as anything is displaced. Taking an
// item off the end may save less width than the trigger itself occupies.
fn arrange(slots: &[Slot], available: Pixels, title: Pixels, trailing: bool) -> Layout {
    let mut visible = vec![true; slots.len()];
    let mut removal: Vec<_> = (0..slots.len()).rev().collect();
    removal.sort_by_key(|&i| slots[i].group.priority);
    let mut removal = removal.into_iter();
    let mut overflow = false;
    loop {
        let mut width = px(0.);
        let mut flex = 0;
        let mut last = None;
        for (i, slot) in slots.iter().enumerate() {
            if !visible[i] {
                continue;
            }
            if width > px(0.) {
                width += slot.before.minimum();
                if !trailing && slot.before == GlassToolbarSpacer::Flexible {
                    flex += 1;
                }
            }
            last = Some(i);
            width += slot.width();
        }
        // A flexible gap before the first displaced trailing group now
        // separates the last inline group from the overflow control.
        let stretch = overflow
            && last.is_some_and(|i| {
                slots
                    .get(i + 1)
                    .is_some_and(|s| s.before == GlassToolbarSpacer::Flexible)
            });
        let gap = if last.is_some() {
            px(SEPARATION)
        } else {
            px(0.)
        };
        if overflow {
            width += gap + px(DIAMETER);
            flex += i32::from(stretch);
        }
        if width + title <= available || last.is_none() {
            let rest = (available - width).max(px(0.));
            let leading = if flex == 0 { rest } else { title };
            let share = (rest - leading) / flex.max(1) as f32;
            return Layout {
                visible,
                leading,
                extra: if trailing { px(0.) } else { share },
                overflow_gap: overflow.then_some(if stretch { gap + share } else { gap }),
            };
        }
        let index = removal.next().expect("remaining group");
        visible[index] = false;
        overflow = true;
    }
}

/// A resizable 52 pt content toolbar. Render inside a bounded parent.
/// The leading slot gets its requested width before groups are admitted.
/// On very small windows it yields to the overflow control.
#[derive(IntoElement)]
pub struct GlassAdaptiveToolbar {
    id: ElementId,
    leading: AnyElement,
    title_width: Pixels,
    slots: Vec<Slot>,
    next: Option<GlassToolbarSpacer>,
    trailing: bool,
    more: SharedString,
    strength: Option<f32>,
    opaque: bool,
}

impl super::GlassToolbar {
    pub fn adaptive(
        id: impl Into<ElementId>,
        leading: impl IntoElement,
        title_width: Pixels,
    ) -> GlassAdaptiveToolbar {
        assert!(f32::from(title_width).is_finite() && title_width >= px(0.));
        GlassAdaptiveToolbar {
            id: id.into(),
            leading: leading.into_any_element(),
            title_width,
            slots: Vec::new(),
            next: None,
            trailing: false,
            more: "More".into(),
            strength: None,
            opaque: false,
        }
    }
}

impl GlassAdaptiveToolbar {
    pub fn group(mut self, group: GlassControlGroup) -> Self {
        if !group.actions.is_empty() {
            self.slots.push(Slot {
                before: self
                    .next
                    .take()
                    .unwrap_or(GlassToolbarSpacer::Fixed(px(SEPARATION))),
                group,
            });
        }
        self
    }

    /// Set the space before the next nonempty group. The last request wins.
    pub fn spacer(mut self, spacer: GlassToolbarSpacer) -> Self {
        if let GlassToolbarSpacer::Fixed(w) = spacer {
            assert!(f32::from(w).is_finite() && w >= px(0.));
        }
        self.next = Some(spacer);
        self
    }

    /// Keep primary actions together at the trailing edge. A flexible spacer
    /// still expands when its following group moves into the overflow menu.
    pub fn trailing(mut self) -> Self {
        self.trailing = true;
        self
    }

    pub fn overflow_label(mut self, label: impl Into<SharedString>) -> Self {
        self.more = label.into();
        self
    }

    /// Override all inline surfaces, the overflow trigger and its menu.
    pub fn strength(mut self, strength: f32) -> Self {
        self.strength = Some(strength);
        self
    }

    pub fn opaque(mut self, opaque: bool) -> Self {
        self.opaque = opaque;
        self
    }
}

impl RenderOnce for GlassAdaptiveToolbar {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let bar = div().id(self.id.clone()).w_full().h(px(52.)).flex_none();
        #[cfg(gpui_accesskit)]
        let bar = bar.role(gpui::Role::Toolbar);
        bar.child(GlassGeometryReader::new(move |bounds| {
            Resolved(self, bounds.frame.size.width)
        }))
    }
}

#[derive(IntoElement)]
struct Resolved(GlassAdaptiveToolbar, Pixels);

struct Focus {
    inline: HashMap<ElementId, FocusHandle>,
    more: FocusHandle,
    displaced: Vec<Vec<ElementId>>,
    origin: Option<ElementId>,
}

impl RenderOnce for Resolved {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self(bar, width) = self;
        let inset = (width - px(DIAMETER)).clamp(px(0.), px(32.));
        let layout = arrange(&bar.slots, width - inset, bar.title_width, bar.trailing);
        let focus = window.use_keyed_state("adaptive-toolbar-focus", cx, |_, cx| Focus {
            more: cx.focus_handle(),
            inline: HashMap::new(),
            displaced: Vec::new(),
            origin: None,
        });
        let mut tools = div().relative().flex_none().flex().items_center();
        #[cfg(target_os = "macos")]
        if !bar.slots.is_empty() {
            tools = tools.child(super::titlebar::area());
        }
        let mut commands = GlassMenuItems::default();
        let displaced: Vec<Vec<_>> = bar
            .slots
            .iter()
            .zip(&layout.visible)
            .filter(|(_, show)| !**show)
            .map(|(slot, _)| slot.group.actions.iter().map(|a| a.id.clone()).collect())
            .collect();
        let mut have_group = false;
        let mut restore = None;
        let mut inline = HashMap::new();
        let state = focus.read(cx);
        let more = state.more.clone();
        let mut origin = state.origin.clone().filter(|_| more.is_focused(window));
        let menu = ToolbarMenu::new(&more, window, cx);
        // Resolve indices against the previous groups. A branch header is
        // not a command, so it leaves the original inline target intact.
        if displaced != focus.read(cx).displaced
            && let Some((row, child)) = menu.dismiss(window, cx)
            && more.is_focused(window)
            && let Some(group) = focus.read(cx).displaced.get(row)
            && let Some(id) = match child {
                Some(index) => group.get(index),
                None if group.len() == 1 => group.first(),
                None => None,
            }
        {
            origin = Some(id.clone());
        }
        let state = focus.read(cx);
        let mut move_to_menu = false;
        for (slot, show) in bar.slots.into_iter().zip(layout.visible) {
            let mut group = slot.group;
            if show {
                for action in &group.actions {
                    let handle = action
                        .focus
                        .clone()
                        .or_else(|| state.inline.get(&action.id).cloned())
                        .unwrap_or_else(|| cx.focus_handle());
                    if !action.disabled
                        && (origin.as_ref() == Some(&action.id)
                            || (layout.overflow_gap.is_none()
                                && restore.is_none()
                                && state.displaced.iter().flatten().any(|id| id == &action.id)))
                    {
                        restore = Some(handle.clone());
                    }
                    inline.insert(action.id.clone(), handle);
                }
                if have_group {
                    let space = slot.before.minimum()
                        + if slot.before == GlassToolbarSpacer::Flexible {
                            layout.extra
                        } else {
                            px(0.)
                        };
                    tools = tools.child(div().flex_none().w(space));
                }
                if let Some(strength) = bar.strength {
                    group.strength = strength;
                }
                group.opaque |= bar.opaque;
                tools = tools.child(group.inline(&inline));
                have_group = true;
            } else {
                for action in &group.actions {
                    if state
                        .inline
                        .get(&action.id)
                        .is_some_and(|h| h.is_focused(window))
                    {
                        origin = Some(action.id.clone());
                        move_to_menu = true;
                    }
                }
                commands = group.append(commands);
            }
        }
        let return_to_row = more.is_focused(window);
        if let Some(gap) = layout.overflow_gap {
            if have_group {
                tools = tools.child(div().flex_none().w(gap));
            }
            tools = tools.child(
                GlassMenu::new("adaptive-toolbar-more", bar.more)
                    .strength(bar.strength.unwrap_or(0.5))
                    .opaque(bar.opaque)
                    .toolbar_trigger(px(DIAMETER), menu, commands),
            );
        }
        if !move_to_menu {
            // Actual removal is different from hiding in More. Reuse the
            // button traversal policy, including stops outside the toolbar.
            if let Some((_, handle)) = state
                .inline
                .iter()
                .find(|(id, handle)| handle.is_focused(window) && !inline.contains_key(*id))
            {
                GlassButton::prepare_removal(handle, window);
            } else if return_to_row && layout.overflow_gap.is_none() && restore.is_none() {
                GlassButton::prepare_removal(&more, window);
            }
        }
        focus.update(cx, |state, _| {
            state.inline = inline;
            state.displaced = displaced;
            state.origin = origin;
        });
        if move_to_menu {
            crate::focus::focus(&more, window, cx);
        } else if return_to_row && let Some(target) = restore {
            crate::focus::focus(&target, window, cx);
        }
        div()
            .size_full()
            .flex()
            .items_center()
            .pl(inset * 0.375)
            .pr(inset * 0.25)
            .gap(inset * 0.375)
            .child(
                div()
                    .flex_none()
                    .w(layout.leading)
                    .overflow_hidden()
                    .child(bar.leading),
            )
            .child(tools)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(id: usize, count: usize) -> GlassControlGroup {
        (0..count).fold(GlassControlGroup::new(id), |group, n| {
            group.action(GlassToolbarAction::new(
                id * 10 + n,
                "Tool",
                div(),
                |_, _| {},
            ))
        })
    }

    #[test]
    fn a_single_action_cannot_pay_for_its_own_overflow_button() {
        let toolbar = super::super::GlassToolbar::adaptive("tools", div(), px(232.))
            .trailing()
            .group(group(0, 2))
            .spacer(GlassToolbarSpacer::Flexible)
            .group(group(1, 3))
            .group(group(2, 1));
        let layout =
            |width: f32| arrange(&toolbar.slots, px(width - 32.), toolbar.title_width, true);
        // The last command is exactly as wide as More. At the first shortage,
        // the entire second group must also move to the menu.
        assert_eq!(layout(539.).visible, [true, true, true]);
        assert_eq!(layout(538.5).visible, [true, false, false]);
        assert_eq!(layout(520.).overflow_gap, Some(px(139.)));
        assert_eq!(layout(397.).overflow_gap, Some(px(16.)));
        assert_eq!(layout(396.5).visible, [false; 3]);
        assert_eq!(layout(200.).leading, px(132.));
        assert_eq!(layout(640.).overflow_gap, None);
    }

    #[test]
    fn priority_preserves_source_order_without_orphaned_space() {
        let toolbar = super::super::GlassToolbar::adaptive("tools", div(), px(0.))
            .group(group(0, 1).priority(5))
            .spacer(GlassToolbarSpacer::Fixed(px(100.)))
            .group(group(1, 2).priority(-1))
            .spacer(GlassToolbarSpacer::Fixed(px(7.)))
            .group(group(2, 0))
            .group(group(3, 1).priority(8));
        let layout = |width| arrange(&toolbar.slots, px(width), px(0.), false);
        assert_eq!(layout(131.).visible, [true, false, true]);
        assert_eq!(layout(131.).leading, px(0.));
        assert_eq!(layout(130.).visible, [false, false, true]);
        assert_eq!(layout(88.).leading, px(0.));
        assert_eq!(layout(87.).visible, [false; 3]);
    }

    #[test]
    fn multiple_flexible_gaps_split_fractional_space_and_keep_the_trailing_edge() {
        let toolbar = super::super::GlassToolbar::adaptive("tools", div(), px(24.))
            .group(group(0, 2))
            .spacer(GlassToolbarSpacer::Flexible)
            .group(group(1, 2))
            .spacer(GlassToolbarSpacer::Flexible)
            .group(group(2, 2));
        let layout = |width| arrange(&toolbar.slots, px(width), px(24.), false);
        assert_eq!(layout(320.5).extra, px(10.75));
        let reduced = layout(270.5);
        assert_eq!(reduced.visible, [true, true, false]);
        assert_eq!(reduced.extra, px(8.25));
        assert_eq!(reduced.overflow_gap, Some(px(24.25)));
    }
}
