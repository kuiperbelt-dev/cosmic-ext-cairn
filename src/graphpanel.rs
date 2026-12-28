//! The graphing mode: the list of functions at the left, the plot with its controls at the right.

use cairn_core::graph::{self, MAX_CURVES};
use cairn_core::graph_edit::{GraphMsg, ParamField, RANGE_FIELDS};
use cairn_core::graph_params::{Param, number_text};
use cosmic::iced::alignment::Vertical;
use cosmic::iced::widget::{Stack, canvas};
use cosmic::iced::{Alignment, Length};
use cosmic::widget::{self, button, column, container, icon, row, text};
use cosmic::{Element, theme};

use crate::app::{App, Message};
use crate::fl;
use crate::graphview::{Plot, curve_color};
use crate::toastview::{self, Spot};
use crate::view::{choice, error_text};
use cairn_core::AngleChoice;

/// The function list's width.
const SIDE_W: f32 = 320.0;
/// The narrowest window with the function list beside the plot; below it the list goes under the plot.
const BESIDE_W: f32 = 700.0;
/// The colored dot at the start of a function's row.
const DOT: f32 = 16.0;

fn swatch<'a>(i: usize, visible: bool) -> Element<'a, Message> {
    let dot = container(widget::Space::new())
        .width(Length::Fixed(DOT))
        .height(Length::Fixed(DOT))
        .class(theme::Container::custom(move |t| {
            let color = curve_color(t, i);
            let radius = t.cosmic().corner_radii.radius_xl;
            cosmic::iced::widget::container::Style {
                background: visible.then_some(cosmic::iced::Background::Color(color)),
                border: cosmic::iced::Border {
                    color,
                    width: 2.0,
                    radius: radius.into(),
                },
                ..Default::default()
            }
        }));
    button::custom(dot)
        .class(theme::Button::Text)
        .on_press(Message::GraphToggle(i))
        .into()
}

/// Width of the value beside a slider and of the small number fields under it.
const VALUE_W: f32 = 56.0;
const FIELD_W: f32 = 64.0;

/// A slider for one parameter, with its value, and below it the range and step it uses.
fn param_rows<'a>(app: &'a App, curve: usize, idx: usize, p: &'a Param) -> Element<'a, Message> {
    let sp = theme::spacing();
    let slider = widget::slider(p.min..=p.max, p.value, move |v| {
        Message::Graph(GraphMsg::Param(curve, idx, v))
    })
    .step(p.step)
    .width(Length::Fill);
    let top = row::with_capacity(3)
        .spacing(sp.space_xxs)
        .align_y(Alignment::Center)
        .push(text::caption(p.name.clone()).width(Length::Fixed(DOT)))
        .push(slider)
        .push(text::caption(number_text(p.value)).width(Length::Fixed(VALUE_W)));
    let field = |label: String, f: ParamField| {
        row::with_capacity(2)
            .spacing(sp.space_xxxs)
            .align_y(Alignment::Center)
            .push(text::caption(label))
            .push(
                widget::text_input("", app.graph_edit.param_text(&app.graph, curve, idx, f))
                    .on_input(move |t| Message::Graph(GraphMsg::ParamField(curve, idx, f, t)))
                    .width(Length::Fixed(FIELD_W)),
            )
    };
    let bottom = row::with_capacity(3)
        .spacing(sp.space_xxs)
        .push(field(fl!("graph-param-min"), ParamField::Min))
        .push(field(fl!("graph-param-max"), ParamField::Max))
        .push(field(fl!("graph-param-step"), ParamField::Step));
    column::with_capacity(2)
        .spacing(sp.space_xxxs)
        .push(top)
        .push(bottom)
        .into()
}

fn function_row(app: &App, i: usize) -> Element<'_, Message> {
    let sp = theme::spacing();
    let c = &app.graph.curves[i];
    let input = widget::text_input(fl!("graph-placeholder"), c.expr.as_str())
        .id(widget::Id::new(format!("cairn-fn-{i}")))
        .on_input(move |t| Message::GraphExpr(i, t))
        .width(Length::Fill);
    let line = row::with_capacity(4)
        .spacing(sp.space_xxs)
        .align_y(Alignment::Center)
        .push(swatch(i, c.visible))
        .push(text::caption(graph::curve_name(i)))
        .push(input)
        .push(
            button::icon(icon::from_name("window-close-symbolic"))
                .on_press(Message::GraphRemove(i))
                .tooltip(fl!("graph-remove")),
        );
    let mut col = column::with_capacity(2).spacing(sp.space_xxs).push(line);
    if let Some(Some(p)) = app.graph_problems.get(i) {
        col = col.push(text::caption(p.clone()).class(theme::Text::Custom(error_text)));
    }
    for (idx, p) in c.params.iter().enumerate() {
        col = col.push(param_rows(app, i, idx, p));
    }
    col.into()
}

/// The function list: a card of its own beside the plot, or, under it, part of what scrolls there.
fn side(app: &App, beside: bool) -> Element<'_, Message> {
    let sp = theme::spacing();
    let mut col = column::with_capacity(app.graph.curves.len() + 2).spacing(sp.space_xs);
    for i in 0..app.graph.curves.len() {
        col = col.push(function_row(app, i));
    }
    let full = app.graph.curves.len() >= MAX_CURVES;
    col = col.push(
        button::text(fl!("graph-add"))
            .leading_icon(icon::from_name("list-add-symbolic"))
            .on_press_maybe((!full).then_some(Message::Menu(crate::keymap::MenuAction::New))),
    );
    if full {
        col = col.push(text::caption(fl!("graph-full")));
    }
    if !beside {
        return container(col)
            .padding(sp.space_s)
            .width(Length::Fill)
            .class(theme::Container::Card)
            .into();
    }
    container(widget::scrollable(col))
        .padding(sp.space_s)
        .width(Length::Fixed(SIDE_W))
        .height(Length::Fill)
        .class(theme::Container::Card)
        .into()
}

fn controls<'a>() -> Element<'a, Message> {
    let sp = theme::spacing();
    let b = |name: &'static str, tip: String, m: Message| {
        button::icon(icon::from_name(name)).on_press(m).tooltip(tip)
    };
    container(
        column::with_capacity(3)
            .spacing(sp.space_xxs)
            .push(b(
                "zoom-in-symbolic",
                fl!("graph-zoom-in"),
                Message::GraphZoomCenter(1.5),
            ))
            .push(b(
                "zoom-out-symbolic",
                fl!("graph-zoom-out"),
                Message::GraphZoomCenter(1.0 / 1.5),
            ))
            .push(b(
                "zoom-fit-best-symbolic",
                fl!("graph-reset"),
                Message::GraphReset,
            )),
    )
    .padding(sp.space_xs)
    .into()
}

/// x and y limits as text fields, with Fit and Reset, and the switch for points of interest.
fn range_row(app: &App) -> Element<'_, Message> {
    let sp = theme::spacing();
    let field = |k: usize| {
        widget::text_input("", app.graph_edit.range_text(&app.graph, k))
            .id(widget::Id::new(format!("cairn-range-{k}")))
            .on_input(move |t| Message::Graph(GraphMsg::RangeField(k, t)))
            .on_submit(|_| Message::Graph(GraphMsg::RangeApply))
            .width(Length::Fixed(FIELD_W + 16.0))
    };
    debug_assert_eq!(RANGE_FIELDS, 4);
    let axis = |label: &'static str, lo: usize| {
        row::with_capacity(4)
            .spacing(sp.space_xxs)
            .align_y(Alignment::Center)
            .push(text::body(label))
            .push(field(lo))
            .push(text::caption(fl!("graph-range-to")))
            .push(field(lo + 1))
    };
    let actions = row::with_capacity(3)
        .spacing(sp.space_xs)
        .align_y(Alignment::Center)
        .push(
            button::standard(fl!("graph-range-apply"))
                .on_press(Message::Graph(GraphMsg::RangeApply)),
        )
        .push(button::standard(fl!("graph-fit")).on_press(Message::Graph(GraphMsg::Fit)))
        .push(button::standard(fl!("graph-range-reset")).on_press(Message::GraphReset));
    widget::flex_row(vec![
        axis("x", 0).into(),
        axis("y", 2).into(),
        actions.into(),
    ])
    .spacing(sp.space_xs)
    .align_items(Alignment::Center)
    .into()
}

pub fn view(app: &App) -> Element<'_, Message> {
    let sp = theme::spacing();
    let s = app.calc.settings();
    let plot = canvas::Canvas::new(Plot {
        graph: &app.graph,
        angle: s.graph_angle.engine(),
        selected: app.graph_selected,
        known_size: app.graph_edit.size,
    })
    .width(Length::Fill)
    .height(Length::Fill);
    let stack = Stack::with_children(vec![
        plot.into(),
        container(controls())
            .width(Length::Fill)
            .align_x(Alignment::End)
            .into(),
    ]);
    let angle = |label: String, a: AngleChoice| {
        choice(label, s.graph_angle == a, Message::SetGraphAngle(a), sp)
    };
    let angles = widget::flex_row(vec![
        text::body(fl!("angles")).into(),
        angle(fl!("angle-degrees"), AngleChoice::Degrees),
        angle(fl!("angle-radians"), AngleChoice::Radians),
        angle(fl!("angle-gradians"), AngleChoice::Gradians),
    ])
    .spacing(sp.space_xs)
    .align_items(Alignment::Center);
    let points = widget::toggler(app.graph.show_points)
        .label(fl!("graph-points"))
        .spacing(sp.space_xs)
        .on_toggle(|on| Message::Graph(GraphMsg::Points(on)))
        .width(Length::Shrink);
    let top = widget::flex_row(vec![angles.into(), points.into()])
        .spacing(sp.space_s)
        .align_items(Alignment::Center);
    let plot_card = container(toastview::over(app, Spot::Readout, Vertical::Bottom, stack))
        .width(Length::Fill)
        .height(Length::Fill)
        .class(theme::Container::Card);
    let body: Element<'_, Message> = if app.content_w() < BESIDE_W {
        // The plot first; the functions and the controls scroll under it.
        let under = column::with_capacity(3)
            .spacing(sp.space_xs)
            .push(side(app, false))
            .push(top)
            .push(range_row(app));
        column::with_capacity(2)
            .spacing(sp.space_s)
            .push(container(plot_card).height(Length::FillPortion(1)))
            .push(
                widget::scrollable(under)
                    .width(Length::Fill)
                    .height(Length::FillPortion(1)),
            )
            .into()
    } else {
        let main = column::with_capacity(3)
            .spacing(sp.space_xs)
            .push(top)
            .push(range_row(app))
            .push(plot_card)
            .width(Length::Fill);
        row::with_capacity(2)
            .spacing(sp.space_s)
            .push(side(app, true))
            .push(main)
            .into()
    };
    container(body)
        .padding([0, sp.space_xxs, sp.space_xs, sp.space_xxs])
        .into()
}
