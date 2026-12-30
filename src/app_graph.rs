//! The graph as the window handles it: its messages, the engine context it uses and saving it.

use cairn_core::graph::View;
use cairn_core::store;
use calc_engine::{Context, Options};

use crate::app::{App, Message};

impl App {
    pub(crate) fn on_graph(&mut self, message: Message) {
        match message {
            Message::GraphExpr(i, text) if i < self.graph.curves.len() => {
                let ctx = self.graph_context();
                self.graph.set_expr(i, text, &ctx);
                self.graph_edit.forget_params();
                self.graph_selected = i;
                self.graph_changed();
            }
            Message::GraphToggle(i) => {
                if let Some(c) = self.graph.curves.get_mut(i) {
                    c.visible = !c.visible;
                    self.graph_changed();
                }
            }
            Message::GraphSelect(i) => self.graph_selected = i,
            Message::Graph(m) => {
                let ctx = self.graph_context();
                if self.graph_edit.update(&mut self.graph, &ctx, m) {
                    self.graph_changed();
                }
            }
            Message::GraphPicked(kind, x, y) => trace_pick(kind, x, y),
            Message::GraphPan(dx, dy) => {
                self.graph_edit.view_moved();
                self.graph.view.pan(dx, dy);
                self.graph_dirty = true;
            }
            Message::GraphZoom { at, size, factor } => {
                self.graph_edit.view_moved();
                self.graph.view.zoom_at(size, at.0, at.1, factor);
                self.graph_dirty = true;
            }
            Message::GraphZoomCenter(factor) => {
                // Zooming about the middle leaves the centre alone, whatever the size.
                self.graph_edit.view_moved();
                let size = (2.0, 2.0);
                self.graph.view.zoom_at(size, 1.0, 1.0, factor);
                self.graph_dirty = true;
            }
            Message::GraphReset => {
                self.graph_edit.view_moved();
                self.graph.view = View::default();
                self.graph_dirty = true;
            }
            _ => {}
        }
    }

    pub(crate) fn save_graph(&mut self) {
        match store::save_graph(&self.paths, &self.graph) {
            Ok(()) => {
                self.graph_dirty = false;
                if std::mem::replace(&mut self.graph_save_failed, false) {
                    cosmic_ext_log::info!("graph-saved-again", "The graph is saved again");
                }
            }
            Err(e) => {
                if !std::mem::replace(&mut self.graph_save_failed, true) {
                    cosmic_ext_log::error!(
                        "graph-save-failed",
                        "The graph could not be saved: {:?}",
                        e.kind()
                    );
                }
            }
        }
    }

    /// The engine context the graph uses: the chosen angle unit.
    pub(crate) fn graph_context(&self) -> Context {
        Context::with_options(Options {
            angle: self.calc.settings().graph_angle.engine(),
            ..Options::default()
        })
    }

    /// Gives every function a slider for each free letter in it, as a loaded file may not agree with the text.
    pub(crate) fn sync_graph_params(&mut self) {
        let ctx = self.graph_context();
        for i in 0..self.graph.curves.len() {
            let expr = self.graph.curves[i].expr.clone();
            self.graph.set_expr(i, expr, &ctx);
        }
    }

    /// Looks for functions the engine cannot read.
    pub(crate) fn check_graph(&mut self) {
        let ctx = self.graph_context();
        self.graph_problems = (0..self.graph.curves.len())
            .map(|i| self.graph.problem(i, &ctx))
            .collect();
    }

    pub(crate) fn graph_changed(&mut self) {
        self.check_graph();
        self.graph_dirty = true;
    }
}

/// The point comes from the user's own functions, so it is printed for the checks only, never logged.
fn trace_pick(kind: &str, x: f64, y: f64) {
    if std::env::var_os("CAIRN_PERF").is_some() {
        say!("picked {kind} at x={x:.6} y={y:.6}");
    }
}
