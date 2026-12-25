//! The graph: functions of x, the window onto the plane, sampling, axis labels and tracing.
//! Everything here is in plain numbers; the window draws it. All math goes through `calc_engine`.

use calc_engine::{Context, Point, free_parameters, sample};
use serde::{Deserialize, Serialize};

use crate::graph_params::{self, Param};

/// Most functions the graph holds.
pub const MAX_CURVES: usize = 8;
/// Pixels per unit on a fresh view.
pub const DEFAULT_PPU: f64 = 40.0;
const PPU_MIN: f64 = 1e-6;
const PPU_MAX: f64 = 1e9;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Curve {
    pub expr: String,
    pub visible: bool,
    /// The letters of `expr` that sliders drive.
    pub params: Vec<Param>,
}

impl Default for Curve {
    fn default() -> Self {
        Curve {
            expr: String::new(),
            visible: true,
            params: Vec::new(),
        }
    }
}

/// Which part of the plane is shown: the point at the middle and the scales. The y scale is the x scale times
/// `yscale`, which is 1 until a typed range or a fit gives the axes different scales.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct View {
    pub cx: f64,
    pub cy: f64,
    /// Pixels per unit along x.
    pub ppu: f64,
    /// Pixels per unit along y, as a multiple of `ppu`.
    pub yscale: f64,
}

impl Default for View {
    fn default() -> Self {
        View {
            cx: 0.0,
            cy: 0.0,
            ppu: DEFAULT_PPU,
            yscale: 1.0,
        }
    }
}

/// A width and height in pixels.
pub type Size = (f64, f64);

impl View {
    /// Pixels per unit along y.
    pub fn ppu_y(&self) -> f64 {
        self.ppu * self.yscale
    }

    /// The view that shows exactly these ranges in a plot of this size. None for a range that is empty,
    /// backwards, not finite or beyond what the scales allow.
    pub fn from_ranges(size: Size, x: (f64, f64), y: (f64, f64)) -> Option<View> {
        let ppu = size.0 / (x.1 - x.0);
        let ppu_y = size.1 / (y.1 - y.0);
        let v = View {
            cx: (x.0 + x.1) / 2.0,
            cy: (y.0 + y.1) / 2.0,
            ppu,
            yscale: ppu_y / ppu,
        };
        (x.0 < x.1 && y.0 < y.1 && v.is_sane()).then_some(v)
    }

    /// The x range on show.
    pub fn x_range(&self, size: Size) -> (f64, f64) {
        let half = size.0 / 2.0 / self.ppu;
        (self.cx - half, self.cx + half)
    }

    /// The y range on show.
    pub fn y_range(&self, size: Size) -> (f64, f64) {
        let half = size.1 / 2.0 / self.ppu_y();
        (self.cy - half, self.cy + half)
    }

    pub fn to_screen(&self, size: Size, x: f64, y: f64) -> (f64, f64) {
        (
            size.0 / 2.0 + (x - self.cx) * self.ppu,
            size.1 / 2.0 - (y - self.cy) * self.ppu_y(),
        )
    }

    pub fn to_world(&self, size: Size, px: f64, py: f64) -> (f64, f64) {
        (
            self.cx + (px - size.0 / 2.0) / self.ppu,
            self.cy - (py - size.1 / 2.0) / self.ppu_y(),
        )
    }

    /// Moves the picture by this many pixels.
    pub fn pan(&mut self, dx: f64, dy: f64) {
        self.cx -= dx / self.ppu;
        self.cy += dy / self.ppu_y();
    }

    /// Scales by `factor` (above 1 zooms in) keeping the point under (px, py) where it is.
    pub fn zoom_at(&mut self, size: Size, px: f64, py: f64, factor: f64) {
        let (wx, wy) = self.to_world(size, px, py);
        self.ppu = (self.ppu * factor).clamp(PPU_MIN, PPU_MAX);
        self.cx = wx - (px - size.0 / 2.0) / self.ppu;
        self.cy = wy + (py - size.1 / 2.0) / self.ppu_y();
    }

    /// Whether every number is usable, so a damaged file cannot break the drawing.
    pub(crate) fn is_sane(&self) -> bool {
        self.cx.is_finite()
            && self.cy.is_finite()
            && self.ppu.is_finite()
            && (PPU_MIN..=PPU_MAX).contains(&self.ppu)
            && self.yscale.is_finite()
            && (PPU_MIN..=PPU_MAX).contains(&self.ppu_y())
    }
}

/// A function's points over the visible x range, or why it has none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sampled {
    pub points: Vec<Point>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Graph {
    pub curves: Vec<Curve>,
    pub view: View,
    /// Whether roots, extrema and intersections are marked.
    pub show_points: bool,
}

impl Default for Graph {
    fn default() -> Self {
        Graph {
            curves: vec![Curve {
                expr: "sin(x)".into(),
                ..Curve::default()
            }],
            view: View::default(),
            show_points: true,
        }
    }
}

/// The point of a curve under the pointer.
#[derive(Clone, Debug, PartialEq)]
pub struct Trace {
    pub curve: usize,
    pub x: f64,
    pub y: f64,
}

impl Graph {
    pub fn try_parse(text: &str) -> Option<Graph> {
        let mut g: Graph = serde_json::from_str(text).ok()?;
        g.curves.truncate(MAX_CURVES);
        for c in &mut g.curves {
            c.params.retain(Param::is_sane);
        }
        if !g.view.is_sane() {
            g.view = View::default();
        }
        Some(g)
    }

    pub fn parse(text: &str) -> Graph {
        Graph::try_parse(text).unwrap_or_default()
    }

    pub fn to_text(&self) -> String {
        serde_json::to_string_pretty(self).expect("a graph is plain data")
    }

    /// Adds an empty function. None when the graph is full.
    pub fn add(&mut self) -> Option<usize> {
        (self.curves.len() < MAX_CURVES).then(|| {
            self.curves.push(Curve::default());
            self.curves.len() - 1
        })
    }

    /// Replaces function `index`'s text and gives it a slider for every free letter in it.
    pub fn set_expr(&mut self, index: usize, text: String, ctx: &Context) {
        let Some(c) = self.curves.get_mut(index) else {
            return;
        };
        c.expr = text;
        graph_params::sync(&mut c.params, &free_parameters(&c.expr, ctx));
    }

    /// `ctx` with function `index`'s parameters defined as the numbers its sliders hold.
    pub fn curve_context(&self, index: usize, ctx: &Context) -> Context {
        let mut ctx = ctx.clone();
        for p in self.curves.get(index).map_or(&[][..], |c| &c.params[..]) {
            // A slider's value is a plain finite number, which always reads.
            let _ = ctx.define(&p.name, &format!("{:?}", p.value));
        }
        ctx
    }

    pub fn remove(&mut self, index: usize) {
        if index < self.curves.len() {
            self.curves.remove(index);
        }
    }

    /// One sample per pixel of width over the visible x range, for every visible, non-empty function.
    pub fn sample(&self, ctx: &Context, size: Size) -> Vec<Sampled> {
        let n = (size.0.round() as usize).clamp(2, 4000);
        let range = self.view.x_range(size);
        self.curves
            .iter()
            .enumerate()
            .map(|(i, c)| {
                if !c.visible || c.expr.trim().is_empty() {
                    return Sampled::default();
                }
                match sample(&c.expr, range, n, &self.curve_context(i, ctx)) {
                    Ok(points) => Sampled {
                        points,
                        error: None,
                    },
                    Err(e) => Sampled {
                        points: Vec::new(),
                        error: Some(e.message),
                    },
                }
            })
            .collect()
    }

    /// The curve closest to the pointer, within `reach` pixels above or below it, and its exact value there.
    pub fn trace(
        &self,
        sampled: &[Sampled],
        ctx: &Context,
        size: Size,
        pointer: (f64, f64),
        reach: f64,
    ) -> Option<Trace> {
        let (x, _) = self.view.to_world(size, pointer.0, pointer.1);
        let (curve, _) = sampled
            .iter()
            .enumerate()
            .filter_map(|(i, s)| {
                let y = value_between(&s.points, x)?;
                let dist = (self.view.to_screen(size, x, y).1 - pointer.1).abs();
                (dist <= reach).then_some((i, dist))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))?;
        let y = self
            .exact(curve, x, ctx)
            .or_else(|| value_between(&sampled[curve].points, x))?;
        Some(Trace { curve, x, y })
    }

    /// The view with the same x range whose y range holds the middle 96 percent of the visible curves' values,
    /// plus a tenth on each side so spikes at poles do not flatten everything else. None when nothing is drawn.
    pub fn fit(&self, sampled: &[Sampled], size: Size) -> Option<View> {
        let mut ys: Vec<f64> = sampled
            .iter()
            .flat_map(|s| s.points.iter().map(|p| p.y))
            .filter(|y| y.is_finite())
            .collect();
        if ys.len() < 2 {
            return None;
        }
        ys.sort_by(f64::total_cmp);
        let at = |q: usize| ys[(ys.len() * q / 100).min(ys.len() - 1)];
        let (mut lo, mut hi) = (at(2), at(98));
        if hi - lo < 1e-9 * (1.0 + lo.abs()) {
            lo -= 1.0;
            hi += 1.0;
        }
        let margin = (hi - lo) / 10.0;
        View::from_ranges(size, self.view.x_range(size), (lo - margin, hi + margin))
    }

    /// Why function `curve` cannot be drawn, when it cannot. An empty function is fine.
    pub fn problem(&self, curve: usize, ctx: &Context) -> Option<String> {
        let c = self.curves.get(curve)?;
        if c.expr.trim().is_empty() {
            return None;
        }
        sample(&c.expr, (0.0, 1.0), 2, &self.curve_context(curve, ctx))
            .err()
            .map(|e| e.message)
    }

    /// The function's value at x, from the engine.
    pub fn exact(&self, curve: usize, x: f64, ctx: &Context) -> Option<f64> {
        let expr = &self.curves.get(curve)?.expr;
        let step = x.abs().max(1.0) * 1e-9;
        let p = sample(expr, (x, x + step), 2, &self.curve_context(curve, ctx)).ok()?;
        p.first().map(|p| p.y).filter(|y| y.is_finite())
    }
}

/// The curve's y at x, read off the line between the two samples around it. None across a break or a gap.
fn value_between(points: &[Point], x: f64) -> Option<f64> {
    let at = points.partition_point(|p| p.x <= x);
    if at == 0 || at >= points.len() {
        return None;
    }
    let (a, b) = (points[at - 1], points[at]);
    if b.break_before || !a.y.is_finite() || !b.y.is_finite() {
        return None;
    }
    let t = (x - a.x) / (b.x - a.x);
    Some(a.y + (b.y - a.y) * t)
}

/// The label of function number `index` (0 based): f with a subscript digit.
pub fn curve_name(index: usize) -> String {
    const SUB: [char; 10] = [
        '\u{2080}', '\u{2081}', '\u{2082}', '\u{2083}', '\u{2084}', '\u{2085}', '\u{2086}',
        '\u{2087}', '\u{2088}', '\u{2089}',
    ];
    let digits: String = (index + 1)
        .to_string()
        .chars()
        .map(|c| SUB[c as usize - '0' as usize])
        .collect();
    format!("f{digits}")
}

/// A coordinate with the decimals the zoom level can show: more pixels per unit, more decimals.
pub fn coordinate_text(value: f64, ppu: f64) -> String {
    if !value.is_finite() {
        return "-".into();
    }
    if value.abs() >= 1e9 || (value != 0.0 && value.abs() < 1e-9) {
        return format!("{value:e}");
    }
    let decimals = (ppu.log10().ceil() + 1.0).clamp(0.0, 12.0) as usize;
    let s = format!("{value:.decimals$}");
    // A value that rounds to zero loses its sign.
    if s.trim_start_matches('-')
        .chars()
        .all(|c| c == '0' || c == '.')
    {
        s.trim_start_matches('-').to_string()
    } else {
        s
    }
}

/// An axis mark and its label.
#[derive(Clone, Debug, PartialEq)]
pub struct Tick {
    pub value: f64,
    pub label: String,
}

/// The distance between marks: 1, 2 or 5 times a power of ten, the smallest that is at least `raw`.
fn nice_step(raw: f64) -> f64 {
    let pow = 10f64.powf(raw.log10().floor());
    [1.0, 2.0, 5.0, 10.0]
        .iter()
        .map(|m| m * pow)
        .find(|s| *s >= raw * (1.0 - 1e-9))
        .unwrap_or(10.0 * pow)
}

/// Marks between `min` and `max` that are at least `gap_px` apart on an axis `length_px` long.
pub fn ticks(min: f64, max: f64, length_px: f64, gap_px: f64) -> Vec<Tick> {
    if !(min.is_finite() && max.is_finite()) || max <= min || length_px <= 0.0 {
        return Vec::new();
    }
    let step = nice_step((max - min) * gap_px / length_px);
    if !step.is_finite() || step <= 0.0 {
        return Vec::new();
    }
    let first = (min / step - 1e-9).ceil() as i64;
    let last = (max / step + 1e-9).floor() as i64;
    (first..=last)
        .map(|k| {
            let value = k as f64 * step;
            Tick {
                value,
                label: tick_label(value, step),
            }
        })
        .collect()
}

/// Minimum pixel distance between marks on the x and y axes.
pub const GAP_X: f64 = 90.0;
pub const GAP_Y: f64 = 56.0;

/// An axis limit for a range field: rounded to two decimals finer than the axis's mark step, so a panned view
/// reads -9.04 and not -9.0375. Very large or small numbers keep exponent form.
pub fn limit_text(value: f64, min: f64, max: f64, length_px: f64, gap_px: f64) -> String {
    let exact = crate::graph_params::number_text(value);
    if !(min.is_finite() && max.is_finite()) || max <= min || length_px <= 0.0 {
        return exact;
    }
    let step = nice_step((max - min) * gap_px / length_px);
    if !step.is_finite() || step <= 0.0 || value == 0.0 || value.abs() >= 1e6 || step < 1e-4 {
        return exact;
    }
    let decimals = ((-step.log10().floor() + 1e-9).max(0.0) as usize + 2).min(12);
    let s = format!("{value:.decimals$}");
    let s = if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    };
    if s == "-0" { "0".into() } else { s }
}

/// A mark's number with just the decimals the step needs; exponent form when very large or small.
pub fn tick_label(value: f64, step: f64) -> String {
    if value == 0.0 {
        return "0".into();
    }
    if value.abs() >= 1e6 || step < 1e-4 {
        let s = format!("{value:e}");
        return s;
    }
    let decimals = (-step.log10().floor() + 1e-9).max(0.0) as usize;
    format!("{value:.decimals$}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size() -> Size {
        (800.0, 400.0)
    }

    fn labels(t: &[Tick]) -> Vec<String> {
        t.iter().map(|t| t.label.clone()).collect()
    }

    #[test]
    fn range_limits_are_rounded_to_the_axis_step() {
        // 18.075 across 900 px at 90 px a mark: step 2, so two decimals.
        assert_eq!(limit_text(-9.0375, -9.0375, 9.0375, 900.0, 90.0), "-9.04");
        assert_eq!(limit_text(9.0375, -9.0375, 9.0375, 900.0, 90.0), "9.04");
        // Step 0.2 gives three decimals.
        assert_eq!(limit_text(1.23456, 1.0, 3.0, 900.0, 90.0), "1.235");
        // Whole numbers lose their trailing zeros.
        assert_eq!(limit_text(-10.0, -10.0, 10.0, 800.0, 80.0), "-10");
        // A value that rounds to nothing reads 0.
        assert_eq!(limit_text(-0.0004, -9.0, 9.0, 900.0, 90.0), "0");
        assert_eq!(limit_text(2e9, 0.0, 3e9, 900.0, 90.0), "2e9");
    }

    #[test]
    fn a_fresh_view_shows_twenty_units_across_800_pixels() {
        let v = View::default();
        assert_eq!(v.x_range(size()), (-10.0, 10.0));
        assert_eq!(v.y_range(size()), (-5.0, 5.0));
    }

    #[test]
    fn screen_and_world_points_convert_both_ways() {
        let v = View {
            cx: 2.0,
            cy: -1.0,
            ppu: 10.0,
            ..View::default()
        };
        // The middle of the picture is the view's centre; up on the screen is up in the plane.
        assert_eq!(v.to_screen(size(), 2.0, -1.0), (400.0, 200.0));
        assert_eq!(v.to_screen(size(), 3.0, 0.0), (410.0, 190.0));
        assert_eq!(v.to_world(size(), 410.0, 190.0), (3.0, 0.0));
    }

    #[test]
    fn dragging_right_and_down_moves_the_picture_with_the_pointer() {
        let mut v = View::default();
        let before = v.to_screen(size(), 1.0, 1.0);
        v.pan(25.0, -10.0);
        let after = v.to_screen(size(), 1.0, 1.0);
        assert_eq!((after.0 - before.0, after.1 - before.1), (25.0, -10.0));
    }

    #[test]
    fn zooming_keeps_the_point_under_the_pointer_in_place() {
        let mut v = View {
            cx: 3.0,
            cy: 1.0,
            ppu: 40.0,
            ..View::default()
        };
        let at = (600.0, 120.0);
        let world = v.to_world(size(), at.0, at.1);
        v.zoom_at(size(), at.0, at.1, 2.0);
        assert_eq!(v.ppu, 80.0);
        let back = v.to_screen(size(), world.0, world.1);
        assert!((back.0 - at.0).abs() < 1e-9 && (back.1 - at.1).abs() < 1e-9);
    }

    #[test]
    fn zoom_stops_at_the_limits() {
        let mut v = View::default();
        for _ in 0..200 {
            v.zoom_at(size(), 0.0, 0.0, 10.0);
        }
        assert_eq!(v.ppu, PPU_MAX);
        for _ in 0..200 {
            v.zoom_at(size(), 0.0, 0.0, 0.1);
        }
        assert_eq!(v.ppu, PPU_MIN);
    }

    #[test]
    fn marks_fall_on_one_two_or_five_times_a_power_of_ten() {
        // 20 units over 800 px with 80 px between labels: a step of 2.
        assert_eq!(
            labels(&ticks(-10.0, 10.0, 800.0, 80.0)),
            ["-10", "-8", "-6", "-4", "-2", "0", "2", "4", "6", "8", "10"]
        );
        // 7 units over 700 px, 100 px apart: raw step 1.
        assert_eq!(labels(&ticks(0.5, 3.5, 300.0, 100.0)), ["1", "2", "3"]);
        // 1 unit over 500 px, 100 px apart: raw step 0.2.
        assert_eq!(
            labels(&ticks(0.0, 1.0, 500.0, 100.0)),
            ["0", "0.2", "0.4", "0.6", "0.8", "1.0"]
        );
        // raw step 3 rounds up to 5.
        assert_eq!(
            labels(&ticks(0.0, 30.0, 300.0, 30.0)),
            ["0", "5", "10", "15", "20", "25", "30"]
        );
    }

    #[test]
    fn marks_do_not_drift_at_small_steps() {
        let t = ticks(0.0, 0.3, 300.0, 30.0);
        assert_eq!(
            labels(&t),
            ["0", "0.05", "0.10", "0.15", "0.20", "0.25", "0.30"]
        );
    }

    #[test]
    fn huge_and_tiny_marks_use_exponents() {
        assert_eq!(tick_label(2_000_000.0, 1_000_000.0), "2e6");
        assert_eq!(tick_label(-1.5e-5, 5e-6), "-1.5e-5");
    }

    #[test]
    fn functions_are_named_f_with_a_subscript() {
        assert_eq!(curve_name(0), "f\u{2081}");
        assert_eq!(curve_name(7), "f\u{2088}");
    }

    #[test]
    fn coordinates_gain_decimals_as_the_view_zooms_in() {
        assert_eq!(coordinate_text(1.6021, 40.0), "1.602");
        assert_eq!(coordinate_text(1.6021, 4.0), "1.60");
        assert_eq!(coordinate_text(1234.6, 0.01), "1235");
        assert_eq!(coordinate_text(0.123456, 4000.0), "0.12346");
        assert_eq!(coordinate_text(-0.0001, 40.0), "0.000");
        assert_eq!(coordinate_text(-2.5, 40.0), "-2.500");
        assert_eq!(coordinate_text(f64::NAN, 40.0), "-");
        assert_eq!(coordinate_text(2e12, 40.0), "2e12");
    }

    #[test]
    fn a_function_that_cannot_be_read_has_a_reason() {
        let g = graph(&["x^2", "", "x +", "sqrt(x)"]);
        let ctx = Context::new();
        assert!(g.problem(0, &ctx).is_none());
        assert!(g.problem(1, &ctx).is_none());
        assert!(g.problem(2, &ctx).is_some());
        assert!(g.problem(3, &ctx).is_none());
    }

    #[test]
    fn marks_need_a_real_range() {
        assert!(ticks(1.0, 1.0, 100.0, 10.0).is_empty());
        assert!(ticks(f64::NAN, 1.0, 100.0, 10.0).is_empty());
        assert!(ticks(0.0, 1.0, 0.0, 10.0).is_empty());
    }

    fn graph(exprs: &[&str]) -> Graph {
        Graph {
            curves: exprs
                .iter()
                .map(|e| Curve {
                    expr: e.to_string(),
                    ..Curve::default()
                })
                .collect(),
            ..Graph::default()
        }
    }

    #[test]
    fn sampling_gives_a_point_per_pixel_across_the_visible_range() {
        let g = graph(&["2*x"]);
        let s = g.sample(&Context::new(), size());
        assert_eq!(s[0].points.len(), 800);
        let (first, last) = (s[0].points[0], s[0].points[799]);
        assert_eq!((first.x, first.y), (-10.0, -20.0));
        assert_eq!((last.x, last.y), (10.0, 20.0));
    }

    #[test]
    fn hidden_empty_and_broken_functions_give_no_points() {
        let mut g = graph(&["x", "", "x", "x +"]);
        g.curves[2].visible = false;
        let s = g.sample(&Context::new(), size());
        assert!(s[0].points.len() > 2 && s[0].error.is_none());
        assert!(s[1].points.is_empty() && s[1].error.is_none());
        assert!(s[2].points.is_empty() && s[2].error.is_none());
        assert!(s[3].points.is_empty() && s[3].error.is_some());
    }

    #[test]
    fn a_pole_is_marked_as_a_break() {
        let g = graph(&["1/x"]);
        let s = g.sample(&Context::new(), size());
        assert!(s[0].points.iter().any(|p| p.break_before));
    }

    #[test]
    fn tracing_finds_the_nearest_curve_and_its_value() {
        let g = graph(&["x^2", "x"]);
        let ctx = Context::new();
        let s = g.sample(&ctx, size());
        // x = 3 sits at pixel 400 + 3 * 40 = 520; y = 9 is 360 px above the middle, off the screen, so use x = 1.
        // At x = 1: x^2 = 1 and x = 1 meet; at x = 2: x^2 = 4 (y px 200 - 160 = 40), x = 2 (y px 120).
        let at = g.view.to_screen(size(), 2.0, 4.0);
        let t = g.trace(&s, &ctx, size(), (at.0, at.1 + 3.0), 20.0).unwrap();
        assert_eq!(t.curve, 0);
        assert!((t.x - 2.0).abs() < 0.1 && (t.y - t.x * t.x).abs() < 1e-6);
        let near = g.view.to_screen(size(), 2.0, 2.0);
        let t = g
            .trace(&s, &ctx, size(), (near.0, near.1 - 5.0), 20.0)
            .unwrap();
        assert_eq!(t.curve, 1);
        assert!((t.y - t.x).abs() < 1e-6);
    }

    #[test]
    fn tracing_far_from_every_curve_finds_nothing() {
        let g = graph(&["x"]);
        let ctx = Context::new();
        let s = g.sample(&ctx, size());
        let at = g.view.to_screen(size(), 0.0, 0.0);
        assert!(
            g.trace(&s, &ctx, size(), (at.0, at.1 - 100.0), 20.0)
                .is_none()
        );
    }

    #[test]
    fn tracing_does_not_cross_a_gap_in_the_function() {
        let g = graph(&["sqrt(x)"]);
        let ctx = Context::new();
        let s = g.sample(&ctx, size());
        let left = g.view.to_screen(size(), -3.0, 0.0);
        assert!(g.trace(&s, &ctx, size(), left, 400.0).is_none());
    }

    #[test]
    fn the_graph_is_kept_as_text_and_comes_back() {
        let mut g = graph(&["x^2", "sin(x)"]);
        g.curves[1].visible = false;
        g.view = View {
            cx: 1.5,
            cy: -2.0,
            ppu: 12.5,
            ..View::default()
        };
        assert_eq!(Graph::parse(&g.to_text()), g);
    }

    #[test]
    fn damaged_text_gives_the_default_and_a_bad_view_is_replaced() {
        assert_eq!(Graph::parse("nonsense"), Graph::default());
        let g = Graph::parse(r#"{"view":{"cx":0,"cy":0,"ppu":0}}"#);
        assert_eq!(g.view, View::default());
        let many = format!(
            r#"{{"curves":[{}]}}"#,
            [r#"{"expr":"x","visible":true}"#; 12].join(",")
        );
        assert_eq!(Graph::parse(&many).curves.len(), MAX_CURVES);
    }

    #[test]
    fn at_most_eight_functions_can_be_added() {
        let mut g = Graph {
            curves: Vec::new(),
            ..Graph::default()
        };
        for i in 0..MAX_CURVES {
            assert_eq!(g.add(), Some(i));
        }
        assert_eq!(g.add(), None);
        g.remove(0);
        assert_eq!(g.curves.len(), MAX_CURVES - 1);
    }

    #[test]
    fn the_angle_mode_reaches_the_samples() {
        let g = graph(&["sin(x)"]);
        let o = calc_engine::Options {
            angle: calc_engine::Angle::Degrees,
            ..calc_engine::Options::default()
        };
        let mut g = g;
        g.view = View {
            cx: 45.0,
            cy: 0.0,
            ppu: 4.0,
            ..View::default()
        };
        let s = g.sample(&Context::with_options(o), (400.0, 100.0));
        let mid = s[0]
            .points
            .iter()
            .min_by(|a, b| (a.x - 45.0).abs().total_cmp(&(b.x - 45.0).abs()))
            .unwrap();
        assert!((mid.y - std::f64::consts::FRAC_1_SQRT_2).abs() < 0.01);
    }

    #[test]
    fn a_typed_range_maps_its_corners_to_the_corners_of_the_plot() {
        let v = View::from_ranges(size(), (-1.0, 3.0), (10.0, 30.0)).unwrap();
        assert_eq!(v.to_screen(size(), -1.0, 30.0), (0.0, 0.0));
        assert_eq!(v.to_screen(size(), 3.0, 10.0), (800.0, 400.0));
        assert_eq!(v.x_range(size()), (-1.0, 3.0));
        assert_eq!(v.y_range(size()), (10.0, 30.0));
        // 800 px over 4 units, 400 px over 20 units.
        assert_eq!((v.ppu, v.ppu_y()), (200.0, 20.0));
    }

    #[test]
    fn a_range_that_is_empty_backwards_or_not_a_number_gives_no_view() {
        let r = |x, y| View::from_ranges(size(), x, y);
        assert!(r((1.0, 1.0), (0.0, 1.0)).is_none());
        assert!(r((2.0, 1.0), (0.0, 1.0)).is_none());
        assert!(r((0.0, 1.0), (5.0, 1.0)).is_none());
        assert!(r((f64::NAN, 1.0), (0.0, 1.0)).is_none());
        assert!(r((0.0, 1e-12), (0.0, 1.0)).is_none());
    }

    #[test]
    fn panning_and_zooming_use_each_axis_scale() {
        let mut v = View::from_ranges(size(), (0.0, 8.0), (0.0, 400.0)).unwrap();
        // 100 px per x unit, 1 px per y unit.
        v.pan(100.0, 50.0);
        assert_eq!((v.cx, v.cy), (3.0, 250.0));
        let at = (600.0, 120.0);
        let world = v.to_world(size(), at.0, at.1);
        v.zoom_at(size(), at.0, at.1, 2.0);
        let back = v.to_screen(size(), world.0, world.1);
        assert!((back.0 - at.0).abs() < 1e-9 && (back.1 - at.1).abs() < 1e-9);
        assert_eq!((v.ppu, v.ppu_y()), (200.0, 2.0));
    }

    #[test]
    fn fitting_keeps_the_x_range_and_frames_the_values_with_a_margin() {
        let g = graph(&["x^2"]);
        let s = g.sample(&Context::new(), size());
        let v = g.fit(&s, size()).unwrap();
        assert_eq!(v.x_range(size()), g.view.x_range(size()));
        // x^2 over -10..10 runs 0 to 100 (trimmed a little at the top): the frame holds nearly all of it.
        let (lo, hi) = v.y_range(size());
        assert!((-12.0..=0.0).contains(&lo), "{lo}");
        assert!((90.0..=115.0).contains(&hi), "{hi}");
    }

    #[test]
    fn fitting_sine_frames_one_and_minus_one() {
        let g = graph(&["sin(x)"]);
        let s = g.sample(&Context::new(), size());
        let (lo, hi) = g.fit(&s, size()).unwrap().y_range(size());
        assert!(
            (-1.3..=-1.0).contains(&lo) && (1.0..=1.3).contains(&hi),
            "{lo} {hi}"
        );
    }

    #[test]
    fn fitting_a_flat_line_gives_it_a_range_and_fitting_nothing_gives_none() {
        let g = graph(&["5"]);
        let s = g.sample(&Context::new(), size());
        let (lo, hi) = g.fit(&s, size()).unwrap().y_range(size());
        assert!(lo < 5.0 && hi > 5.0 && hi - lo < 4.0);
        assert!(graph(&[""]).fit(&[Sampled::default()], size()).is_none());
    }

    #[test]
    fn a_letter_other_than_x_becomes_a_slider_and_drives_the_curve() {
        let ctx = Context::new();
        let mut g = graph(&[]);
        assert_eq!(g.add(), Some(0));
        g.set_expr(0, "a*sin(b*x)".into(), &ctx);
        let names: Vec<_> = g.curves[0].params.iter().map(|p| p.name.clone()).collect();
        assert_eq!(names, ["a", "b"]);
        assert!(g.problem(0, &ctx).is_none());
        g.curves[0].params[0].set_value(3.0);
        g.curves[0].params[1].set_value(0.0);
        // b = 0 flattens it to a * sin(0) = 0 everywhere; with b = 1 the peak is a = 3.
        let flat = g.sample(&ctx, size());
        assert!(flat[0].points.iter().all(|p| p.y == 0.0));
        g.curves[0].params[1].set_value(1.0);
        let top = g.sample(&ctx, size())[0]
            .points
            .iter()
            .map(|p| p.y)
            .fold(f64::MIN, f64::max);
        assert!((top - 3.0).abs() < 1e-3, "{top}");
    }

    #[test]
    fn two_curves_keep_their_own_values_for_the_same_letter() {
        let ctx = Context::new();
        let mut g = graph(&["a*x", "a*x"]);
        g.set_expr(0, "a*x".into(), &ctx);
        g.set_expr(1, "a*x".into(), &ctx);
        g.curves[0].params[0].set_value(2.0);
        g.curves[1].params[0].set_value(5.0);
        let s = g.sample(&ctx, size());
        assert_eq!(s[0].points[799].y, 20.0);
        assert_eq!(s[1].points[799].y, 50.0);
    }

    #[test]
    fn a_name_nothing_defines_is_reported_as_unknown() {
        let g = graph(&["zz*x"]);
        assert!(g.problem(0, &Context::new()).is_some());
    }

    #[test]
    fn sliders_the_range_and_the_switch_are_kept_with_the_graph() {
        let ctx = Context::new();
        let mut g = graph(&["m*x+c"]);
        g.set_expr(0, "m*x+c".into(), &ctx);
        g.curves[0].params[0].set_value(2.5);
        assert!(g.curves[0].params[1].set_range(0.0, 4.0));
        g.view = View::from_ranges(size(), (0.0, 4.0), (-1.0, 9.0)).unwrap();
        g.show_points = false;
        assert_eq!(Graph::parse(&g.to_text()), g);
    }

    #[test]
    fn a_file_from_before_sliders_and_ranges_still_loads() {
        let g = Graph::parse(
            r#"{"curves":[{"expr":"x^2","visible":false}],"view":{"cx":1,"cy":2,"ppu":10}}"#,
        );
        assert_eq!(g.curves[0].expr, "x^2");
        assert!(!g.curves[0].visible && g.curves[0].params.is_empty());
        assert_eq!(
            (g.view.cx, g.view.cy, g.view.ppu, g.view.yscale),
            (1.0, 2.0, 10.0, 1.0)
        );
        assert!(g.show_points);
    }

    #[test]
    fn damaged_slider_and_scale_numbers_are_dropped_or_replaced() {
        let g = Graph::parse(
            r#"{"curves":[{"expr":"a*x","params":[{"name":"a","value":1,"min":5,"max":2,"step":0.1}]}],
                "view":{"cx":0,"cy":0,"ppu":40,"yscale":0}}"#,
        );
        assert!(g.curves[0].params.is_empty());
        assert_eq!(g.view, View::default());
    }
}
