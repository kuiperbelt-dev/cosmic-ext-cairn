//! Roots, extrema and intersections of the drawn functions, for the plot to mark.

use calc_engine::{Context, Feature, FeatureKind, features};

use crate::graph::{Graph, Size};

/// How the plot sorts a point's label.
pub fn kind_name(kind: FeatureKind) -> &'static str {
    match kind {
        FeatureKind::Root => "root",
        FeatureKind::Minimum => "minimum",
        FeatureKind::Maximum => "maximum",
        FeatureKind::Intersection => "intersection",
    }
}

impl Graph {
    /// The points of interest of the visible functions over the visible x range. Empty when they are switched off.
    /// Two samples per pixel of width find the crossings a curve makes within a pixel of each other.
    pub fn points_of_interest(&self, ctx: &Context, size: Size) -> Vec<Feature> {
        if !self.show_points {
            return Vec::new();
        }
        let contexts: Vec<Context> = (0..self.curves.len())
            .map(|i| self.curve_context(i, ctx))
            .collect();
        let curves: Vec<(&str, &Context)> = self
            .curves
            .iter()
            .zip(&contexts)
            .map(|(c, ctx)| (if c.visible { c.expr.as_str() } else { "" }, ctx))
            .collect();
        let n = (size.0.round() as usize * 2).clamp(3, 8000);
        features(&curves, self.view.x_range(size), n)
    }
}

/// The point nearest the pointer within `reach` pixels, as an index into `points`.
pub fn nearest(
    graph: &Graph,
    points: &[Feature],
    size: Size,
    pointer: (f64, f64),
    reach: f64,
) -> Option<usize> {
    points
        .iter()
        .enumerate()
        .filter_map(|(i, f)| {
            let (sx, sy) = graph.view.to_screen(size, f.x, f.y);
            let d = (sx - pointer.0).hypot(sy - pointer.1);
            (d <= reach).then_some((i, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::Curve;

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

    const SIZE: Size = (800.0, 400.0);

    fn of_kind(fs: &[Feature], k: FeatureKind) -> Vec<f64> {
        fs.iter().filter(|f| f.kind == k).map(|f| f.x).collect()
    }

    #[test]
    fn a_hidden_function_has_no_points_and_keeps_its_number() {
        let mut g = graph(&["x-3", "x+4"]);
        g.curves[0].visible = false;
        let fs = g.points_of_interest(&Context::new(), SIZE);
        assert_eq!(fs.len(), 1);
        assert_eq!(fs[0].curve, 1);
        assert!((fs[0].x + 4.0).abs() < 1e-9);
    }

    #[test]
    fn a_slider_moves_the_root() {
        let mut g = graph(&["a*x-1"]);
        g.set_expr(0, "a*x-1".into(), &Context::new());
        g.curves[0].params[0].set_value(2.0);
        let fs = g.points_of_interest(&Context::new(), SIZE);
        let roots = of_kind(&fs, FeatureKind::Root);
        assert_eq!(roots.len(), 1);
        assert!((roots[0] - 0.5).abs() < 1e-9);
    }
}
