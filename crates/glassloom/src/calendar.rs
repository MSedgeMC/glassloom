//! Date-only selection with one glass backplate, independent paging and
//! one tab stop for the entire grid. Store the selected value in the host.
mod date;
use crate::{GlassButton, GlassLayoutDirection, GlassSurface, focus};
pub use date::{GlassDate, GlassDateRange};
use gpui::{App, ElementId, Entity, FocusHandle, KeyDownEvent, Window, div, prelude::*, px, rgb};
use std::{collections::BTreeSet, rc::Rc};

/// Supply translated labels in Gregorian order. Weekdays begin with Sunday
/// even when the first displayed column is another day.
#[derive(Clone, Copy)]
pub struct GlassCalendarLabels {
    pub months: [&'static str; 12],
    pub weekdays: [&'static str; 7],
    pub previous: &'static str,
    pub next: &'static str,
}

impl Default for GlassCalendarLabels {
    fn default() -> Self {
        Self {
            months: [
                "January",
                "February",
                "March",
                "April",
                "May",
                "June",
                "July",
                "August",
                "September",
                "October",
                "November",
                "December",
            ],
            weekdays: ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"],
            previous: "Previous month",
            next: "Next month",
        }
    }
}

struct State {
    // Preserve the preferred day across Jan 31 → Feb 28 → Mar 31.
    preferred: u8,
    date: GlassDate,
    seed: GlassDate,
    handles: [FocusHandle; 31],
}

impl State {
    fn handle(&self, d: GlassDate) -> &FocusHandle {
        &self.handles[d.day() as usize - 1]
    }
    fn focused(&self, w: &Window) -> Option<GlassDate> {
        self.handles
            .iter()
            .position(|h| h.is_focused(w))
            .map(|i| self.date.at(i as u8 + 1))
            .filter(|d| d.day() <= d.days_in_month())
    }
}

fn navigate(state: &Entity<State>, to: GlassDate, paging: bool, w: &mut Window, cx: &mut App) {
    let handle = state.update(cx, |s, cx| {
        s.date = to;
        if !paging {
            s.preferred = to.day();
        }
        cx.notify();
        s.handle(to).clone()
    });
    focus::focus(&handle, w, cx);
}

type Choose = Rc<dyn Fn(GlassDate, &mut Window, &mut App)>;

/// A 308 × 328 pt date grid. Use [GlassDatePicker] for a required date
/// or [GlassMultiDatePicker] for a set. Keep the ID stable across renders.
#[derive(IntoElement)]
pub struct GlassCalendarPicker<S: 'static> {
    id: ElementId,
    seed: GlassDate,
    selection: Rc<S>,
    selected: fn(&S, GlassDate) -> bool,
    choose: Choose,
    range: GlassDateRange,
    first: u8,
    direction: GlassLayoutDirection,
    labels: GlassCalendarLabels,
    strength: f32,
    opaque: bool,
    disabled: bool,
    today: Option<GlassDate>,
}

/// Selecting another day replaces the date. Paging alone never commits.
pub type GlassDatePicker = GlassCalendarPicker<GlassDate>;
/// Selecting a day toggles its membership, including across month boundaries.
pub type GlassMultiDatePicker = GlassCalendarPicker<BTreeSet<GlassDate>>;

impl GlassDatePicker {
    pub fn new(
        id: impl Into<ElementId>,
        selection: GlassDate,
        change: impl Fn(GlassDate, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self::build(
            id,
            selection,
            Rc::new(selection),
            |v, d| *v == d,
            Rc::new(move |d, w, cx| {
                if d != selection {
                    change(d, w, cx)
                }
            }),
        )
    }
}

impl GlassMultiDatePicker {
    /// A change to `initial` reveals that day. Keep it fixed to retain
    /// the current page while the selection changes.
    pub fn new(
        id: impl Into<ElementId>,
        initial: GlassDate,
        dates: BTreeSet<GlassDate>,
        change: impl Fn(BTreeSet<GlassDate>, &mut Window, &mut App) + 'static,
    ) -> Self {
        let dates = Rc::new(dates);
        Self::build(
            id,
            initial,
            dates.clone(),
            |v, d| v.contains(&d),
            Rc::new(move |d, w, cx| {
                let mut next = (*dates).clone();
                if !next.remove(&d) {
                    next.insert(d);
                }
                change(next, w, cx)
            }),
        )
    }
}

impl<S> GlassCalendarPicker<S> {
    fn build(
        id: impl Into<ElementId>,
        seed: GlassDate,
        selection: Rc<S>,
        selected: fn(&S, GlassDate) -> bool,
        choose: Choose,
    ) -> Self {
        Self {
            id: id.into(),
            seed,
            selection,
            selected,
            choose,
            range: Default::default(),
            first: 0,
            direction: Default::default(),
            labels: Default::default(),
            strength: 0.5,
            opaque: false,
            disabled: false,
            today: None,
        }
    }
    pub fn range(mut self, value: GlassDateRange) -> Self {
        self.range = value;
        self
    }
    /// The first logical weekday, with 0 for Sunday and 1 for Monday.
    pub fn first_weekday(mut self, value: u8) -> Self {
        self.first = value % 7;
        self
    }
    pub fn labels(mut self, labels: GlassCalendarLabels) -> Self {
        self.labels = labels;
        self
    }
    pub fn layout_direction(mut self, direction: GlassLayoutDirection) -> Self {
        self.direction = direction;
        self
    }
    /// The host chooses the local day. No implicit time zone conversion.
    pub fn today(mut self, date: GlassDate) -> Self {
        self.today = Some(date);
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
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl<S> RenderOnce for GlassCalendarPicker<S> {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = w.use_keyed_state(self.id.clone(), cx, |_, cx| State {
            date: self.seed,
            seed: self.seed,
            preferred: self.seed.day(),
            handles: std::array::from_fn(|_| cx.focus_handle()),
        });
        let range = Rc::new(self.range);
        let seed_changed = state.read(cx).seed != self.seed;
        let wanted = if seed_changed {
            self.seed
        } else {
            state.read(cx).date
        };
        let active = range.initial(wanted);
        let date = active.unwrap_or(wanted);
        let disabled = self.disabled || active.is_none();
        let prior = state
            .read(cx)
            .handles
            .iter()
            .find(|h| h.is_focused(w))
            .cloned();
        if seed_changed || date != state.read(cx).date {
            state.update(cx, |s, _| {
                s.seed = self.seed;
                s.date = date;
                s.preferred = date.day();
            });
            if !disabled && prior.is_some() {
                let active = state.read(cx).handle(date).clone();
                focus::focus(&active, w, cx);
            }
        }
        if disabled && let Some(f) = prior {
            focus::leave_disabled(&f, w, cx);
        }
        let rtl = self.direction.is_rtl();
        let (glass, ink) = GlassSurface::at_strength(self.strength, px(22.))
            .opaque(self.opaque)
            .with_adaptive_foreground(w);
        let month = self.labels.months[date.month() as usize - 1];
        let arrow = |forward: bool| {
            let target = if disabled {
                None
            } else {
                range.page(date, state.read(cx).preferred, if forward { 1 } else { -1 })
            };
            let state = state.clone();
            let (id, description) = if forward {
                ("next", self.labels.next)
            } else {
                ("previous", self.labels.previous)
            };
            GlassButton::new(id, description, move |w, cx| {
                if let Some(to) = target {
                    navigate(&state, to, true, w, cx);
                }
            })
            .disabled(target.is_none())
            .on_shared_circle(px(32.))
            .content(
                div()
                    .text_size(px(23.))
                    .text_color(ink)
                    .when(target.is_none(), |d| d.opacity(0.3))
                    .child(if forward != rtl { "›" } else { "‹" }),
            )
        };
        let row = || {
            div()
                .flex_none()
                .w_full()
                .flex()
                .items_center()
                .when(rtl, |d| d.flex_row_reverse())
        };
        let mut face = div()
            .id(self.id)
            .relative()
            .flex_none()
            .w(px(308.))
            .h(px(328.))
            .flex()
            .flex_col()
            .p(px(14.))
            .text_color(ink)
            .child(glass)
            .child(
                row()
                    .h(px(42.))
                    .child(
                        div()
                            .px(px(6.))
                            .flex_1()
                            .text_size(px(17.))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .when(rtl, |d| d.text_right())
                            .child(format!("{month} {}", date.year())),
                    )
                    .child(arrow(false))
                    .child(arrow(true)),
            )
            .child(
                row()
                    .h(px(30.))
                    .text_size(px(12.))
                    .opacity(0.72)
                    .children((0..7).map(|i| {
                        div()
                            .w(px(40.))
                            .text_center()
                            .child(self.labels.weekdays[(self.first as usize + i) % 7])
                    })),
            );
        let offset = (7 + date.at(1).weekday() - self.first) % 7;
        let choose = self.choose;
        let mut grid = div().flex().flex_col();
        for week in 0..6 {
            let mut line = row().h(px(38.));
            for i in 0..7 {
                let mut cell = div().w(px(40.)).flex_none().flex().justify_center();
                let n = week * 7 + i + 1;
                if n > offset && n - offset <= date.days_in_month() {
                    let d = date.at(n - offset);
                    let selected = (self.selected)(&self.selection, d);
                    let available = !disabled && range.contains(d);
                    let handle = state.read(cx).handle(d).clone();
                    let s = state.clone();
                    let act = choose.clone();
                    let label = format!("{month} {}, {}", d.day(), d.year());
                    let text = div()
                        .text_size(px(14.))
                        .text_color(if selected { rgb(0xffffff) } else { ink })
                        .when(!available, |v| v.opacity(0.4))
                        .child(d.day().to_string());
                    cell = cell.child(
                        GlassButton::toggle(
                            ("day", d.day() as usize),
                            label,
                            selected,
                            move |_, w, cx| {
                                navigate(&s, d, false, w, cx);
                                act(d, w, cx)
                            },
                        )
                        .track_focus(&handle)
                        .grid_stop(d == date)
                        .on_shared_circle(px(30.))
                        .disabled(!available)
                        .content(
                            div()
                                .size(px(30.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded_full()
                                .when(self.today == Some(d), |v| {
                                    v.border_1().border_color(if selected {
                                        rgb(0xffffff)
                                    } else {
                                        ink
                                    })
                                })
                                .child(text),
                        ),
                    );
                }
                line = line.child(cell);
            }
            grid = grid.child(line);
        }
        if !disabled {
            grid = grid.on_key_down(move |e: &KeyDownEvent, w, cx| {
                let key = &e.keystroke;
                let mut mods = key.modifiers;
                let shift = mods.shift;
                mods.shift = false;
                let paging = matches!(key.key.as_str(), "pageup" | "pagedown");
                if mods != Default::default() || shift && !paging {
                    return;
                }
                let Some(from) = state.read(cx).focused(w) else {
                    return;
                };
                let offset = if rtl { -1 } else { 1 };
                let step = |by| from.checked_add_days(by).and_then(|d| range.next(d, by));
                let next = match key.key.as_str() {
                    "left" => step(-offset),
                    "right" => step(offset),
                    "up" => step(-7),
                    "down" => step(7),
                    "home" => range.month_edge(from, false),
                    "end" => range.month_edge(from, true),
                    "pageup" | "pagedown" => {
                        let delta = if key.key == "pageup" { -1 } else { 1 };
                        range.page(
                            from,
                            state.read(cx).preferred,
                            if shift { 12 * delta } else { delta },
                        )
                    }
                    "enter" => {
                        if !e.is_held && range.contains(from) {
                            navigate(&state, from, false, w, cx);
                            choose(from, w, cx);
                        }
                        None
                    }
                    _ => return,
                };
                if let Some(to) = next {
                    navigate(&state, to, paging, w, cx);
                }
                w.prevent_default();
                cx.stop_propagation();
            });
        }
        face = face.child(grid);
        face
    }
}
