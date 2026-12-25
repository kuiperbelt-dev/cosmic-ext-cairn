//! What the graph's slider and range fields do. Fields keep the text being typed until it is a number that can
//! be used, so a half-typed "-" or "0." is not replaced under the cursor.

use std::collections::HashMap;

use calc_engine::Context;

use crate::graph::{GAP_X, GAP_Y, Graph, Size, View, limit_text};
use crate::graph_params::{number_text, parse_number};

/// Which of a slider's numbers a field holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ParamField {
    Min,
    Max,
    Step,
}

/// The four range fields, in the order they are drawn.
pub const RANGE_FIELDS: usize = 4;

#[derive(Clone, Debug, PartialEq)]
pub enum GraphMsg {
    /// A slider moved: function, which parameter, new value.
    Param(usize, usize, f64),
    ParamField(usize, usize, ParamField, String),
    /// Range field 0 to 3: x min, x max, y min, y max.
    RangeField(usize, String),
    RangeApply,
    Fit,
    /// The plot's size in pixels, as the canvas reports it.
    Size(Size),
    Points(bool),
}

#[derive(Debug)]
pub struct GraphEdit {
    pub size: Size,
    /// The range fields while they are being edited; None shows the view's own range.
    range_draft: Option<[String; RANGE_FIELDS]>,
    drafts: HashMap<(usize, usize, ParamField), String>,
}

impl Default for GraphEdit {
    fn default() -> Self {
        GraphEdit {
            // A plot's size in the default window, until the canvas says.
            size: (720.0, 560.0),
            range_draft: None,
            drafts: HashMap::new(),
        }
    }
}

impl GraphEdit {
    /// The text of range field `i`: what is being typed, else the view's range.
    pub fn range_text(&self, graph: &Graph, i: usize) -> String {
        if let Some(d) = &self.range_draft {
            return d[i].clone();
        }
        let (x, y) = (graph.view.x_range(self.size), graph.view.y_range(self.size));
        let (v, lo, hi, len, gap) = match i {
            0 => (x.0, x.0, x.1, self.size.0, GAP_X),
            1 => (x.1, x.0, x.1, self.size.0, GAP_X),
            2 => (y.0, y.0, y.1, self.size.1, GAP_Y),
            _ => (y.1, y.0, y.1, self.size.1, GAP_Y),
        };
        limit_text(v, lo, hi, len, gap)
    }

    /// The text of a slider's field.
    pub fn param_text(&self, graph: &Graph, curve: usize, idx: usize, field: ParamField) -> String {
        if let Some(t) = self.drafts.get(&(curve, idx, field)) {
            return t.clone();
        }
        let Some(p) = graph.curves.get(curve).and_then(|c| c.params.get(idx)) else {
            return String::new();
        };
        number_text(match field {
            ParamField::Min => p.min,
            ParamField::Max => p.max,
            ParamField::Step => p.step,
        })
    }

    /// The view changed some other way: the fields show it again.
    pub fn view_moved(&mut self) {
        self.range_draft = None;
    }

    /// A function's text or the function list changed: its slider fields start from the numbers again.
    pub fn forget_params(&mut self) {
        self.drafts.clear();
    }

    /// Applies a message. Returns whether the graph changed and needs saving.
    pub fn update(&mut self, graph: &mut Graph, ctx: &Context, msg: GraphMsg) -> bool {
        match msg {
            GraphMsg::Param(c, i, v) => {
                let Some(p) = graph.curves.get_mut(c).and_then(|c| c.params.get_mut(i)) else {
                    return false;
                };
                p.set_value(v);
                true
            }
            GraphMsg::ParamField(c, i, field, text) => {
                self.drafts.insert((c, i, field), text.clone());
                let Some(p) = graph.curves.get_mut(c).and_then(|c| c.params.get_mut(i)) else {
                    return false;
                };
                let Some(v) = parse_number(&text) else {
                    return false;
                };
                match field {
                    ParamField::Min => p.set_range(v, p.max),
                    ParamField::Max => p.set_range(p.min, v),
                    ParamField::Step => p.set_step(v),
                }
            }
            GraphMsg::RangeField(i, text) => {
                let mut d = self
                    .range_draft
                    .take()
                    .unwrap_or_else(|| std::array::from_fn(|k| self.range_text(graph, k)));
                if let Some(slot) = d.get_mut(i) {
                    *slot = text;
                }
                self.range_draft = Some(d);
                false
            }
            GraphMsg::RangeApply => {
                let Some(d) = &self.range_draft else {
                    return false;
                };
                let n: Vec<Option<f64>> = d.iter().map(|t| parse_number(t)).collect();
                let [Some(x0), Some(x1), Some(y0), Some(y1)] = n[..] else {
                    return false;
                };
                let Some(v) = View::from_ranges(self.size, (x0, x1), (y0, y1)) else {
                    return false;
                };
                graph.view = v;
                self.range_draft = None;
                true
            }
            GraphMsg::Fit => {
                let sampled = graph.sample(ctx, self.size);
                let Some(v) = graph.fit(&sampled, self.size) else {
                    return false;
                };
                graph.view = v;
                self.range_draft = None;
                true
            }
            GraphMsg::Size(s) => {
                self.size = s;
                // The fields show the range of the new size.
                self.range_draft = None;
                false
            }
            GraphMsg::Points(on) => {
                graph.show_points = on;
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::Curve;

    fn setup() -> (GraphEdit, Graph, Context) {
        let ctx = Context::new();
        let mut g = Graph {
            curves: vec![Curve::default()],
            ..Graph::default()
        };
        g.set_expr(0, "a*x".into(), &ctx);
        let e = GraphEdit {
            size: (800.0, 400.0),
            ..GraphEdit::default()
        };
        (e, g, ctx)
    }

    fn typed(e: &mut GraphEdit, g: &mut Graph, ctx: &Context, r: [&str; 4]) -> bool {
        for (i, t) in r.iter().enumerate() {
            e.update(g, ctx, GraphMsg::RangeField(i, t.to_string()));
        }
        e.update(g, ctx, GraphMsg::RangeApply)
    }

    #[test]
    fn the_range_fields_start_with_the_range_on_show() {
        let (e, g, _) = setup();
        let t: Vec<_> = (0..4).map(|i| e.range_text(&g, i)).collect();
        assert_eq!(t, ["-10", "10", "-5", "5"]);
    }

    #[test]
    fn a_typed_range_becomes_the_view() {
        let (mut e, mut g, ctx) = setup();
        assert!(typed(&mut e, &mut g, &ctx, ["0", "4", "-1", "9"]));
        assert_eq!(g.view.x_range(e.size), (0.0, 4.0));
        assert_eq!(g.view.y_range(e.size), (-1.0, 9.0));
        let t: Vec<_> = (0..4).map(|i| e.range_text(&g, i)).collect();
        assert_eq!(t, ["0", "4", "-1", "9"]);
    }

    #[test]
    fn a_half_typed_range_is_kept_in_the_fields_and_changes_nothing() {
        let (mut e, mut g, ctx) = setup();
        let before = g.view;
        assert!(!e.update(&mut g, &ctx, GraphMsg::RangeField(0, "-".into())));
        assert_eq!(e.range_text(&g, 0), "-");
        assert_eq!(e.range_text(&g, 1), "10");
        assert!(!e.update(&mut g, &ctx, GraphMsg::RangeApply));
        assert_eq!(g.view, before);
        assert_eq!(e.range_text(&g, 0), "-");
    }

    #[test]
    fn a_backwards_range_is_refused() {
        let (mut e, mut g, ctx) = setup();
        let before = g.view;
        assert!(!typed(&mut e, &mut g, &ctx, ["5", "1", "0", "1"]));
        assert_eq!(g.view, before);
    }

    #[test]
    fn panning_replaces_what_was_typed_with_the_new_range() {
        let (mut e, mut g, ctx) = setup();
        e.update(&mut g, &ctx, GraphMsg::RangeField(0, "-".into()));
        g.view.pan(80.0, 0.0);
        e.view_moved();
        assert_eq!(e.range_text(&g, 0), "-12");
    }

    #[test]
    fn fit_frames_the_curves_and_the_fields_follow() {
        let (mut e, mut g, ctx) = setup();
        g.set_expr(0, "x^2".into(), &ctx);
        assert!(e.update(&mut g, &ctx, GraphMsg::Fit));
        let (lo, hi) = g.view.y_range(e.size);
        assert!(
            lo < 0.0 && lo > -12.0 && hi > 90.0 && hi < 115.0,
            "{lo} {hi}"
        );
        assert_eq!(e.range_text(&g, 0), "-10");
    }

    #[test]
    fn fit_with_nothing_drawn_changes_nothing() {
        let (mut e, mut g, ctx) = setup();
        g.set_expr(0, "".into(), &ctx);
        let before = g.view;
        assert!(!e.update(&mut g, &ctx, GraphMsg::Fit));
        assert_eq!(g.view, before);
    }

    #[test]
    fn a_slider_sets_its_parameter_inside_the_range() {
        let (mut e, mut g, ctx) = setup();
        assert!(e.update(&mut g, &ctx, GraphMsg::Param(0, 0, 2.5)));
        assert_eq!(g.curves[0].params[0].value, 2.5);
        e.update(&mut g, &ctx, GraphMsg::Param(0, 0, 99.0));
        assert_eq!(g.curves[0].params[0].value, 10.0);
        assert!(!e.update(&mut g, &ctx, GraphMsg::Param(0, 3, 1.0)));
        assert!(!e.update(&mut g, &ctx, GraphMsg::Param(4, 0, 1.0)));
    }

    #[test]
    fn typing_a_slider_range_and_step_applies_once_it_is_a_number() {
        let (mut e, mut g, ctx) = setup();
        let f = |field, t: &str| GraphMsg::ParamField(0, 0, field, t.into());
        assert!(!e.update(&mut g, &ctx, f(ParamField::Min, "-")));
        assert_eq!(e.param_text(&g, 0, 0, ParamField::Min), "-");
        assert_eq!(g.curves[0].params[0].min, -10.0);
        assert!(e.update(&mut g, &ctx, f(ParamField::Min, "-2")));
        assert!(e.update(&mut g, &ctx, f(ParamField::Max, "3,5")));
        assert!(e.update(&mut g, &ctx, f(ParamField::Step, "0.5")));
        let p = &g.curves[0].params[0];
        assert_eq!((p.min, p.max, p.step), (-2.0, 3.5, 0.5));
        // A step of zero and a minimum above the maximum are kept as typed but not applied.
        assert!(!e.update(&mut g, &ctx, f(ParamField::Step, "0")));
        assert!(!e.update(&mut g, &ctx, f(ParamField::Min, "9")));
        let p = &g.curves[0].params[0];
        assert_eq!((p.min, p.step), (-2.0, 0.5));
    }

    #[test]
    fn the_points_switch_is_a_graph_setting() {
        let (mut e, mut g, ctx) = setup();
        assert!(e.update(&mut g, &ctx, GraphMsg::Points(false)));
        assert!(!g.show_points);
    }
}
