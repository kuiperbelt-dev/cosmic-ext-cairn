//! The plot: a canvas that draws grid, axes, labels, curves and the traced point, and turns the pointer into
//! pan and zoom messages. Samples are computed here, when the picture needs them, and kept until it changes.

use std::cell::RefCell;
use std::time::Instant;

use cairn_core::graph::{self, GAP_X, GAP_Y, Graph, Sampled, Size, Trace, View};
use cairn_core::graph_edit::GraphMsg;
use cairn_core::graph_points::{self, kind_name};
use calc_engine::{Angle, Context, Feature, FeatureKind, Options};
use cosmic::Theme;
use cosmic::iced::widget::canvas::{self, Action, Event, Frame, Geometry, Path, Stroke, Text};
use cosmic::iced::{Color, Pixels, Point, Rectangle, Renderer, mouse};

use crate::app::Message;
use crate::fl;

/// The size of axis labels and the readout. libcosmic has no token for text size and draws a canvas label at the
/// size it is given, so this mirrors the caption preset (see `cosmic::widget::text::caption`), as `padview::LINE_H`
/// mirrors the body preset.
const LABEL_SIZE: f32 = 12.0;
/// How close, in pixels, the pointer must be to a curve to trace it.
const TRACE_REACH: f32 = 28.0;
/// How close, in pixels, the pointer must be to a point of interest to pick it.
const POINT_REACH: f64 = 10.0;
/// The most a press may move and still be a click, in pixels.
const CLICK_SLOP: f32 = 4.0;
/// Wheel notches are this much of a zoom step each.
const ZOOM_STEP: f64 = 1.15;
/// Touchpad pixels per wheel notch.
const PIXELS_PER_NOTCH: f64 = 40.0;

/// Line widths and the trace dot, in pixels.
#[derive(Debug, PartialEq)]
struct Strokes {
    axis: f32,
    curve: f32,
    selected: f32,
    dot: f32,
}

impl Strokes {
    /// Scaled from the theme's smallest spacing step, so they follow its density.
    fn of(theme: &Theme) -> Strokes {
        Strokes::from_unit(f32::from(theme.cosmic().spacing.space_xxxs))
    }

    fn from_unit(unit: f32) -> Strokes {
        Strokes {
            axis: unit * 0.375,
            curve: unit * 0.625,
            selected: unit * 0.875,
            dot: unit * 1.375,
        }
    }
}

/// The color of function `i`: the accent first, then the theme's other hues.
pub fn curve_color(theme: &Theme, i: usize) -> Color {
    let c = theme.cosmic();
    let p = &c.palette;
    // The palette's accent hues are bright on a dark theme and deep on a light one.
    match i % 8 {
        0 => c.accent_color().into(),
        1 => p.accent_orange.into(),
        2 => p.accent_purple.into(),
        3 => p.accent_green.into(),
        4 => p.accent_pink.into(),
        5 => p.accent_indigo.into(),
        6 => p.accent_yellow.into(),
        _ => p.accent_red.into(),
    }
}

/// Everything the picture depends on.
#[derive(Clone, PartialEq)]
struct Key {
    curves: Vec<(String, bool)>,
    /// The slider values of each function.
    params: Vec<Vec<f64>>,
    show_points: bool,
    view: View,
    angle: Angle,
    size: (u32, u32),
}

#[derive(Default)]
pub struct PlotState {
    drag: Option<Point>,
    /// Where the button went down, until it comes up.
    press: Option<Point>,
    pointer: Option<Point>,
    /// The point of interest the user clicked, until the picture changes or something else is clicked.
    pinned: Option<Feature>,
    points: RefCell<Vec<Feature>>,
    cache: canvas::Cache,
    key: RefCell<Option<Key>>,
    samples: RefCell<Vec<Sampled>>,
}

pub struct Plot<'a> {
    pub graph: &'a Graph,
    pub angle: Angle,
    pub selected: usize,
    /// The size the application last heard of; the canvas reports a different one.
    pub known_size: Size,
}

impl Plot<'_> {
    fn context(&self) -> Context {
        Context::with_options(Options {
            angle: self.angle,
            ..Options::default()
        })
    }

    fn key(&self, size: Size) -> Key {
        Key {
            curves: self
                .graph
                .curves
                .iter()
                .map(|c| (c.expr.clone(), c.visible))
                .collect(),
            params: self
                .graph
                .curves
                .iter()
                .map(|c| c.params.iter().map(|p| p.value).collect())
                .collect(),
            show_points: self.graph.show_points,
            view: self.graph.view,
            angle: self.angle,
            size: (size.0 as u32, size.1 as u32),
        }
    }

    /// Samples again when anything the picture depends on changed.
    fn refresh(&self, state: &PlotState, size: Size) {
        let key = self.key(size);
        if state.key.borrow().as_ref() == Some(&key) {
            return;
        }
        let started = Instant::now();
        *state.samples.borrow_mut() = self.graph.sample(&self.context(), size);
        let sampled_in = started.elapsed();
        *state.points.borrow_mut() = self.graph.points_of_interest(&self.context(), size);
        *state.key.borrow_mut() = Some(key);
        state.cache.clear();
        if perf_logging() {
            eprintln!(
                "{} plot sampled in {:.3} ms",
                crate::clock(),
                sampled_in.as_secs_f64() * 1000.0
            );
            eprintln!(
                "{} points found in {:.3} ms",
                crate::clock(),
                (started.elapsed() - sampled_in).as_secs_f64() * 1000.0
            );
        }
    }
}

fn perf_logging() -> bool {
    std::env::var_os("CAIRN_PERF").is_some()
}

/// A window position relative to the plot, if it is inside. Positions come from the pointer events themselves:
/// the runtime hands every event of a batch the cursor where the batch's last event left it, so on a busy
/// machine `cursor` puts a press where the drag has already moved to.
fn position_in(position: Point, bounds: Rectangle) -> Option<Point> {
    bounds
        .contains(position)
        .then(|| Point::new(position.x - bounds.x, position.y - bounds.y))
}

fn size_of(bounds: Rectangle) -> Size {
    (f64::from(bounds.width), f64::from(bounds.height))
}

impl canvas::Program<Message, Theme> for Plot<'_> {
    type State = PlotState;

    fn update(
        &self,
        state: &mut PlotState,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Message>> {
        let size = size_of(bounds);
        if (size.0 - self.known_size.0).abs() > 0.5 || (size.1 - self.known_size.1).abs() > 0.5 {
            return Some(Action::publish(Message::Graph(GraphMsg::Size(size))));
        }
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let at = state.pointer.or_else(|| cursor.position_in(bounds))?;
                state.drag = Some(at);
                state.press = Some(at);
                Some(Action::capture())
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                let press = state.press.take();
                state.drag.take()?;
                let at = state.pointer?;
                let clicked = press.is_some_and(|p| {
                    (p.x - at.x).abs() <= CLICK_SLOP && (p.y - at.y).abs() <= CLICK_SLOP
                });
                if !clicked {
                    return Some(Action::capture());
                }
                let points = state.points.borrow();
                let hit = graph_points::nearest(
                    self.graph,
                    &points,
                    size,
                    (f64::from(at.x), f64::from(at.y)),
                    POINT_REACH,
                )
                .map(|i| points[i]);
                drop(points);
                state.pinned = hit;
                Some(match hit {
                    Some(f) => Action::publish(Message::GraphPicked(kind_name(f.kind), f.x, f.y))
                        .and_capture(),
                    None => Action::request_redraw().and_capture(),
                })
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                let at = position_in(*position, bounds);
                state.pointer = at;
                match (state.drag, at) {
                    (Some(from), Some(to)) => {
                        state.drag = Some(to);
                        Some(
                            Action::publish(Message::GraphPan(
                                f64::from(to.x - from.x),
                                f64::from(to.y - from.y),
                            ))
                            .and_capture(),
                        )
                    }
                    _ => Some(Action::request_redraw()),
                }
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                state.pointer = None;
                state.drag = None;
                Some(Action::request_redraw())
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let at = state.pointer.or_else(|| cursor.position_in(bounds))?;
                let notches = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => f64::from(*y),
                    mouse::ScrollDelta::Pixels { y, .. } => f64::from(*y) / PIXELS_PER_NOTCH,
                };
                (notches != 0.0).then(|| {
                    Action::publish(Message::GraphZoom {
                        at: (f64::from(at.x), f64::from(at.y)),
                        size,
                        factor: ZOOM_STEP.powf(notches),
                    })
                    .and_capture()
                })
            }
            _ => None,
        }
    }

    fn mouse_interaction(
        &self,
        state: &PlotState,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if state.drag.is_some() {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(bounds) {
            mouse::Interaction::Grab
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        state: &PlotState,
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let started = Instant::now();
        let size = size_of(bounds);
        self.refresh(state, size);
        let base = state.cache.draw(renderer, bounds.size(), |frame| {
            self.draw_plane(
                frame,
                theme,
                size,
                &state.samples.borrow(),
                &state.points.borrow(),
            );
        });
        let mut top = Frame::new(renderer, bounds.size());
        self.draw_readout(&mut top, theme, size, state);
        if perf_logging() {
            eprintln!(
                "{} plot drawn in {:.3} ms",
                crate::clock(),
                started.elapsed().as_secs_f64() * 1000.0
            );
        }
        vec![base, top.into_geometry()]
    }
}

fn text(content: String, at: Point, color: Color) -> Text {
    Text {
        content,
        position: at,
        color,
        size: Pixels(LABEL_SIZE),
        font: cosmic::font::default(),
        ..Text::default()
    }
}

impl Plot<'_> {
    fn draw_plane(
        &self,
        frame: &mut Frame,
        theme: &Theme,
        size: Size,
        samples: &[Sampled],
        points: &[Feature],
    ) {
        let view = &self.graph.view;
        let c = theme.cosmic();
        let strokes = Strokes::of(theme);
        let grid: Color = c.bg_divider().into();
        let axis: Color = c.palette.neutral_7.into();
        let label: Color = c.palette.neutral_8.into();
        let (x0, x1) = view.x_range(size);
        let (y0, y1) = view.y_range(size);
        let xt = graph::ticks(x0, x1, size.0, GAP_X);
        let yt = graph::ticks(y0, y1, size.1, GAP_Y);
        let line = |a: (f64, f64), b: (f64, f64), color: Color, width: f32| {
            let path = Path::line(
                Point::new(a.0 as f32, a.1 as f32),
                Point::new(b.0 as f32, b.1 as f32),
            );
            (path, Stroke::default().with_color(color).with_width(width))
        };
        for t in &xt {
            let (px, _) = view.to_screen(size, t.value, 0.0);
            let (p, s) = line((px, 0.0), (px, size.1), grid, 1.0);
            frame.stroke(&p, s);
        }
        for t in &yt {
            let (_, py) = view.to_screen(size, 0.0, t.value);
            let (p, s) = line((0.0, py), (size.0, py), grid, 1.0);
            frame.stroke(&p, s);
        }
        // The axes, and labels beside them; when an axis is off the screen its labels stick to the edge.
        let (ox, oy) = view.to_screen(size, 0.0, 0.0);
        let ax = oy.clamp(0.0, size.1);
        let ay = ox.clamp(0.0, size.0);
        if (0.0..=size.1).contains(&oy) {
            let (p, s) = line((0.0, oy), (size.0, oy), axis, strokes.axis);
            frame.stroke(&p, s);
        }
        if (0.0..=size.0).contains(&ox) {
            let (p, s) = line((ox, 0.0), (ox, size.1), axis, strokes.axis);
            frame.stroke(&p, s);
        }
        let below = ax + 4.0 + f64::from(LABEL_SIZE) < size.1;
        for t in xt.iter().filter(|t| t.value != 0.0 || ay != ox) {
            let (px, _) = view.to_screen(size, t.value, 0.0);
            let y = if below {
                ax + 4.0
            } else {
                ax - 4.0 - f64::from(LABEL_SIZE) - 4.0
            };
            let mut tx = text(t.label.clone(), Point::new(px as f32, y as f32), label);
            tx.align_x = cosmic::iced::advanced::text::Alignment::Center;
            frame.fill_text(tx);
        }
        let right_of = ay + 6.0 < size.0 - 30.0;
        for t in yt.iter().filter(|t| t.value != 0.0) {
            let (_, py) = view.to_screen(size, 0.0, t.value);
            let mut tx = if right_of {
                text(
                    t.label.clone(),
                    Point::new((ay + 6.0) as f32, (py - 14.0) as f32),
                    label,
                )
            } else {
                let mut tx = text(
                    t.label.clone(),
                    Point::new((ay - 6.0) as f32, (py - 14.0) as f32),
                    label,
                );
                tx.align_x = cosmic::iced::advanced::text::Alignment::Right;
                tx
            };
            if right_of {
                tx.align_x = cosmic::iced::advanced::text::Alignment::Left;
            }
            frame.fill_text(tx);
        }
        for (i, s) in samples.iter().enumerate() {
            let color = curve_color(theme, i);
            let width = if i == self.selected {
                strokes.selected
            } else {
                strokes.curve
            };
            let path = curve_path(s, view, size);
            frame.stroke(
                &path,
                Stroke::default()
                    .with_color(color)
                    .with_width(width)
                    .with_line_cap(canvas::LineCap::Round)
                    .with_line_join(canvas::LineJoin::Round),
            );
        }
        self.draw_points(frame, theme, size, points);
    }

    fn draw_points(&self, frame: &mut Frame, theme: &Theme, size: Size, points: &[Feature]) {
        let c = theme.cosmic();
        let strokes = Strokes::of(theme);
        let back: Color = c.primary_component_color().into();
        let ink: Color = c.on_bg_color().into();
        for f in points {
            let (sx, sy) = self.graph.view.to_screen(size, f.x, f.y);
            if !(sx.is_finite() && sy.is_finite()) {
                continue;
            }
            let at = Point::new(sx as f32, sy as f32);
            let color = match f.other {
                Some(_) => ink,
                None => curve_color(theme, f.curve),
            };
            // Roots and crossings are solid; extrema are rings.
            frame.fill(&Path::circle(at, strokes.dot + 1.5), back);
            match f.kind {
                FeatureKind::Minimum | FeatureKind::Maximum => frame.stroke(
                    &Path::circle(at, strokes.dot),
                    Stroke::default()
                        .with_color(color)
                        .with_width(strokes.curve),
                ),
                _ => frame.fill(&Path::circle(at, strokes.dot), color),
            }
        }
    }

    /// The point of interest the pointer is over, else the one clicked and still there.
    fn marked(&self, state: &PlotState, size: Size) -> Option<Feature> {
        let points = state.points.borrow();
        if let Some(p) = state.pointer.filter(|_| state.drag.is_none()) {
            let at = (f64::from(p.x), f64::from(p.y));
            if let Some(i) = graph_points::nearest(self.graph, &points, size, at, POINT_REACH) {
                return Some(points[i]);
            }
        }
        let pinned = state.pinned?;
        points
            .iter()
            .find(|f| {
                f.kind == pinned.kind
                    && f.curve == pinned.curve
                    && f.other == pinned.other
                    && (f.x - pinned.x).abs() <= 1e-9 * pinned.x.abs().max(1.0)
            })
            .copied()
    }

    fn draw_readout(&self, frame: &mut Frame, theme: &Theme, size: Size, state: &PlotState) {
        let c = theme.cosmic();
        let strokes = Strokes::of(theme);
        let view = &self.graph.view;
        let Some(p) = state.pointer else {
            return;
        };
        let pointer = (f64::from(p.x), f64::from(p.y));
        let (wx, wy) = view.to_world(size, pointer.0, pointer.1);
        let ppu = view.ppu;
        let ink: Color = c.on_bg_color().into();
        let samples = state.samples.borrow();
        let trace = if state.drag.is_none() {
            self.graph.trace(
                &samples,
                &self.context(),
                size,
                pointer,
                f64::from(TRACE_REACH),
            )
        } else {
            None
        };
        let mut lines = vec![format!(
            "x = {}   y = {}",
            graph::coordinate_text(wx, ppu),
            graph::coordinate_text(wy, ppu)
        )];
        let marked = self.marked(state, size);
        if let Some(f) = &marked {
            lines.insert(0, point_text(f, ppu));
            let (sx, sy) = view.to_screen(size, f.x, f.y);
            frame.stroke(
                &Path::circle(Point::new(sx as f32, sy as f32), strokes.dot + 4.0),
                Stroke::default().with_color(ink).with_width(strokes.curve),
            );
        } else if let Some(t) = &trace {
            lines.insert(0, trace_text(t, ppu));
            let (sx, sy) = view.to_screen(size, t.x, t.y);
            let at = Point::new(sx as f32, sy as f32);
            frame.fill(
                &Path::circle(at, strokes.dot + 2.0),
                Color::from(c.primary_container_color()),
            );
            frame.fill(&Path::circle(at, strokes.dot), curve_color(theme, t.curve));
        }
        let h = LABEL_SIZE * 1.5;
        let pad = 8.0;
        let width =
            lines.iter().map(|l| l.chars().count()).max().unwrap_or(0) as f32 * LABEL_SIZE * 0.62
                + pad * 2.0;
        let height = h * lines.len() as f32 + pad;
        let origin = Point::new(pad, size.1 as f32 - height - pad);
        frame.fill_rectangle(
            origin,
            cosmic::iced::Size::new(width, height),
            Color::from(c.primary_component_color()),
        );
        for (i, l) in lines.into_iter().enumerate() {
            frame.fill_text(text(
                l,
                Point::new(origin.x + pad, origin.y + pad / 2.0 + h * i as f32),
                ink,
            ));
        }
    }
}

fn point_text(f: &Feature, ppu: f64) -> String {
    let what = match f.kind {
        FeatureKind::Root => fl!("graph-point-root"),
        FeatureKind::Minimum => fl!("graph-point-minimum"),
        FeatureKind::Maximum => fl!("graph-point-maximum"),
        FeatureKind::Intersection => fl!("graph-point-intersection"),
    };
    let who = match f.other {
        Some(o) => format!("{} {}", graph::curve_name(f.curve), graph::curve_name(o)),
        None => graph::curve_name(f.curve),
    };
    format!(
        "{who}   {what}   x = {}   y = {}",
        graph::coordinate_text(f.x, ppu),
        graph::coordinate_text(f.y, ppu)
    )
}

fn trace_text(t: &Trace, ppu: f64) -> String {
    format!(
        "{}   x = {}   y = {}",
        graph::curve_name(t.curve),
        graph::coordinate_text(t.x, ppu),
        graph::coordinate_text(t.y, ppu)
    )
}

/// The polyline of a curve in screen pixels. Breaks and undefined points lift the pen; points far off the
/// screen are clamped so a steep line stays a line.
fn curve_path(s: &Sampled, view: &View, size: Size) -> Path {
    let limit = size.1 * 3.0;
    Path::new(|b| {
        let mut pen = false;
        for p in &s.points {
            if !p.y.is_finite() {
                pen = false;
                continue;
            }
            let (sx, sy) = view.to_screen(size, p.x, p.y);
            let at = Point::new(sx as f32, sy.clamp(-limit, size.1 + limit) as f32);
            if pen && !p.break_before {
                b.line_to(at);
            } else {
                b.move_to(at);
            }
            pen = true;
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmic::iced::Size as ISize;

    /// The plot's place in the 1100x720 window.
    fn bounds() -> Rectangle {
        Rectangle::new(Point::new(353.0, 92.0), ISize::new(723.0, 586.0))
    }

    #[test]
    fn strokes_scale_with_the_spacing_step() {
        assert_eq!(
            Strokes::from_unit(4.0),
            Strokes {
                axis: 1.5,
                curve: 2.5,
                selected: 3.5,
                dot: 5.5
            }
        );
        assert_eq!(Strokes::from_unit(8.0).curve, 5.0);
    }

    fn moved(x: f32, y: f32) -> Event {
        Event::Mouse(mouse::Event::CursorMoved {
            position: Point::new(x, y),
        })
    }

    fn press() -> Event {
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
    }

    fn release() -> Event {
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
    }

    /// Feeds each event with the cursor the runtime gives it, and returns the total pan published.
    fn pan_of(events: &[(Event, Point)]) -> (f64, f64) {
        let graph = Graph::default();
        let plot = Plot {
            graph: &graph,
            angle: Angle::Degrees,
            selected: 0,
            known_size: size_of(bounds()),
        };
        let mut state = PlotState::default();
        let mut total = (0.0, 0.0);
        for (e, at) in events {
            let cursor = mouse::Cursor::Available(*at);
            let action = canvas::Program::update(&plot, &mut state, e, bounds(), cursor);
            if let Some((Some(Message::GraphPan(dx, dy)), _, _)) = action.map(Action::into_inner) {
                total.0 += dx;
                total.1 += dy;
            }
        }
        total
    }

    /// Events that arrive together: every one sees the cursor where the last one left it.
    fn batch(events: Vec<Event>, last: Point) -> Vec<(Event, Point)> {
        events.into_iter().map(|e| (e, last)).collect()
    }

    #[test]
    fn a_drag_delivered_in_one_batch_pans_by_the_whole_distance() {
        let events = vec![
            moved(700.0, 400.0),
            press(),
            moved(750.0, 400.0),
            moved(800.0, 430.0),
            release(),
        ];
        assert_eq!(
            pan_of(&batch(events, Point::new(800.0, 430.0))),
            (100.0, 30.0)
        );
    }

    #[test]
    fn a_drag_one_event_at_a_time_pans_by_the_distance() {
        let at = |x| Point::new(x, 400.0);
        let events = [
            (moved(700.0, 400.0), at(700.0)),
            (press(), at(700.0)),
            (moved(740.0, 400.0), at(740.0)),
            (moved(690.0, 400.0), at(690.0)),
        ];
        assert_eq!(pan_of(&events), (-10.0, 0.0));
    }

    #[test]
    fn a_press_outside_the_plot_starts_no_drag() {
        let events = vec![moved(200.0, 400.0), press(), moved(250.0, 400.0)];
        assert_eq!(pan_of(&batch(events, Point::new(250.0, 400.0))), (0.0, 0.0));
    }
}
