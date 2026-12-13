//! The numeric domain shared by editable controls and capacity indicators.
use gpui::{App, Window};
use std::{ops::RangeInclusive, rc::Rc};

/// A finite, increasing interval with optional steps measured from the lower bound.
///
/// Pass the same range to a [slider](crate::GlassSlider), a [stepper](crate::GlassStepper)
/// and a [gauge](crate::GlassGauge). They share value rounding but keep their own
/// focus and interaction state. The host still owns the current value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassValueRange {
    pub(crate) min: f64,
    pub(crate) max: f64,
    step: Option<f64>,
}

impl From<RangeInclusive<f64>> for GlassValueRange {
    fn from(range: RangeInclusive<f64>) -> Self {
        Self::new(range)
    }
}

impl GlassValueRange {
    /// Start with continuous values. Panics on a nonpositive or nonfinite span.
    #[track_caller]
    pub fn new(range: RangeInclusive<f64>) -> Self {
        let (min, max) = range.into_inner();
        assert!(
            max > min && (max - min).is_finite(),
            "expected a finite increasing range"
        );
        Self {
            min,
            max,
            step: None,
        }
    }

    /// Both endpoints stay reachable, including a shorter final interval.
    /// Panics for a nonpositive or nonfinite step or an unrepresentable step count.
    #[track_caller]
    pub fn step(mut self, step: f64) -> Self {
        assert!(
            step.is_finite() && step > 0. && (self.span() / step).is_finite(),
            "step must be finite and positive with a finite step count"
        );
        self.step = Some(step.min(self.span()));
        self
    }

    /// The original inclusive endpoints, independent of the step size.
    pub fn bounds(self) -> RangeInclusive<f64> {
        self.min..=self.max
    }

    /// The effective step, capped to the span. Continuous ranges return `None`.
    pub fn step_size(self) -> Option<f64> {
        self.step
    }

    pub(crate) fn span(self) -> f64 {
        self.max - self.min
    }

    // Treat floating point noise at an exact multiple as a complete step.
    pub(crate) fn intervals(self, step: f64) -> f64 {
        let n = self.span() / step;
        if (n - n.round()).abs() <= 4. * f64::EPSILON * n {
            n.round()
        } else {
            n.ceil()
        }
    }

    /// Clamp to the interval and snap to the closest stop. Ties go up.
    /// NaN maps to the lower endpoint.
    pub fn snap(self, value: f64) -> f64 {
        if value.is_nan() || value <= self.min {
            return self.min;
        }
        if value >= self.max {
            return self.max;
        }
        let Some(step) = self.step else { return value };
        let index = ((value - self.min) / step).floor();
        let low = self.min + index * step;
        let high = if index + 1. >= self.intervals(step) {
            self.max
        } else {
            self.min + (index + 1.) * step
        };
        // Adjacent decimal stops can put a mathematical midpoint one ulp
        // below half. Bound the tolerance by the actual interval, including
        // a short last step. Construct both stops from their index to keep
        // a snapped value bit-identical across controls and repeated redraws.
        let magnitude = self.min.abs().max(low.abs()).max(high.abs());
        let tolerance = (4. * f64::EPSILON * magnitude).min((high - low) * 1e-9);
        let snapped = if value - low + tolerance >= high - value {
            high
        } else {
            low
        };
        snapped.clamp(self.min, self.max)
    }

    /// Normalize the snapped value to 0 through 1, e.g. for a surface strength.
    pub fn fraction(self, value: f64) -> f32 {
        ((self.snap(value) - self.min) / self.span()) as f32
    }

    pub(crate) fn increment(self) -> f64 {
        self.step.unwrap_or(self.span() / 100.)
    }

    pub(crate) fn key(self, value: f64, key: &str) -> Option<f64> {
        let by = match key {
            "left" | "down" => -1.,
            "right" | "up" => 1.,
            "pageup" => 10.,
            "pagedown" => -10.,
            "home" => return Some(self.min),
            "end" => return Some(self.max),
            _ => return None,
        };
        if let Some(step) = self.step {
            let index = if value >= self.max {
                self.intervals(step)
            } else {
                ((value - self.min) / step).round()
            };
            Some(self.snap(self.min + (index + by) * step))
        } else {
            Some(self.snap(value + by * self.increment()))
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Input {
    Pointer(f64),
    Drag(f64),
    Set(f64),
    Key(&'static str),
}

impl Input {
    pub(crate) fn resolve(
        self,
        scale: GlassValueRange,
        old: f64,
        last_pointer: &mut Option<f64>,
    ) -> Option<f64> {
        let next = match self {
            // macOS repeats a stationary drag. The host may have rounded the
            // last continuous request before rendering it back to us.
            Self::Pointer(n) | Self::Drag(n) => {
                if last_pointer.replace(n) == Some(n) {
                    return None;
                }
                n
            }
            Self::Key(key) => scale.key(old, key)?,
            Self::Set(n) => scale.snap(n),
        };
        if next == old {
            return None;
        }
        if !matches!(self, Self::Pointer(_) | Self::Drag(_)) {
            *last_pointer = None;
        }
        Some(next)
    }
}

pub(crate) type Adjust = Rc<dyn Fn(Input, &mut Window, &mut App)>;
