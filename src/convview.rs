//! Converter mode: the categories, the typed line, a card for each side, the amount in related units and, for
//! money, the date of the rates.

use cairn_core::ConvState;
use cairn_core::conv::listed;
use calc_engine::{Context, ErrorKind, Unit};
use cosmic::iced::alignment::Vertical;
use cosmic::iced::{Alignment, Length};
use cosmic::widget::{self, button, column, container, icon, row, text};
use cosmic::{Element, theme};

use crate::app::{App, Message, RatesState};
use crate::fl;
use crate::measure;
use crate::named::alone;
use crate::toastview::{self, Spot};
use crate::view::error_text;

/// The category list's width.
const SIDE_W: f32 = 200.0;
/// The narrowest window with the category list at the side and the two cards beside each other.
const WIDE_W: f32 = 700.0;
/// The height of the amount field and of the result beside it, so both unit lists sit on one line.
const VALUE_H: f32 = 48.0;
/// The column of unit codes in the "also in" list.
const CODE_W: f32 = 80.0;

fn categories<'a>(state: &ConvState) -> Element<'a, Message> {
    let sp = theme::spacing();
    let mut col = column::with_capacity(14).spacing(sp.space_xxxs);
    for c in listed() {
        col = col.push(
            button::custom(text::body(c.name))
                .width(Length::Fill)
                .padding([sp.space_xxs, sp.space_xs])
                .class(if c.id == state.category {
                    theme::Button::Suggested
                } else {
                    theme::Button::Text
                })
                .on_press(Message::ConvCategory(c.id)),
        );
    }
    container(widget::scrollable(
        container(col).padding([0, sp.space_s, 0, 0]),
    ))
    .padding(sp.space_s)
    .width(Length::Fixed(SIDE_W))
    .height(Length::Fill)
    .class(theme::Container::Card)
    .into()
}

fn category_list<'a>(state: &ConvState) -> Element<'a, Message> {
    let all = listed();
    let names: Vec<String> = all.iter().map(|c| c.name.to_string()).collect();
    let at = all.iter().position(|c| c.id == state.category);
    widget::dropdown(names, at, move |i| Message::ConvCategory(all[i].id)).into()
}

fn typed_line<'a>(app: &'a App, ctx: &Context, wide: bool) -> Element<'a, Message> {
    let sp = theme::spacing();
    let state = &app.calc.settings().converter;
    let input = widget::text_input(fl!("conv-placeholder"), state.line.as_str())
        .id(app.conv_id.clone())
        .on_input(Message::ConvLine)
        .on_submit(|_| Message::ConvSubmit)
        .width(Length::Fill);
    // Moves from the line to the column with the first answer, while someone types in it.
    let input = alone(input);
    // Beside the field, or under it where the window is too narrow for both.
    let mut col = column::with_capacity(3).spacing(sp.space_xxs);
    let mut line = row::with_capacity(4)
        .spacing(sp.space_s)
        .align_y(Alignment::Center);
    let outcome = state.line_result(ctx);
    let answered = matches!(outcome, Some(Ok(_)));
    if wide || !answered {
        line = line.push(input);
    } else {
        col = col.push(input);
        line = line.push(widget::Space::new().width(Length::Fill));
    }
    match outcome {
        Some(Ok(v)) => {
            line = line.push(text::title4(v.text)).push(
                button::icon(icon::from_name("edit-copy-symbolic"))
                    .on_press(Message::ConvCopy(v.copy))
                    .tooltip(fl!("copy-tip")),
            );
            col = col.push(line);
        }
        Some(Err(e)) => {
            col = col.push(line);
            if e.kind != ErrorKind::NotMath && e.kind != ErrorKind::NoRates {
                col = col.push(text::caption(e.message).class(theme::Text::Custom(error_text)));
            }
        }
        None => col = col.push(line),
    }
    container(col)
        .padding(sp.space_s)
        .width(Length::Fill)
        .class(theme::Container::Card)
        .into()
}

/// The list of units for one side.
fn unit_list<'a>(
    units: &[&'static Unit],
    chosen: &'static Unit,
    pick: fn(&'static str) -> Message,
) -> Element<'a, Message> {
    let names: Vec<String> = units
        .iter()
        .map(|u| format!("{}  {}", u.code, u.name))
        .collect();
    let codes: Vec<&'static str> = units.iter().map(|u| u.code).collect();
    let at = codes.iter().position(|c| *c == chosen.code);
    widget::dropdown(names, at, move |i| pick(codes[i])).into()
}

fn card<'a>(
    heading: String,
    value: Element<'a, Message>,
    units: Element<'a, Message>,
) -> Element<'a, Message> {
    let sp = theme::spacing();
    container(
        column::with_capacity(3)
            .spacing(sp.space_xs)
            .push(text::caption(heading))
            .push(value)
            .push(units),
    )
    .padding(sp.space_m)
    .width(Length::Fill)
    .class(theme::Container::Card)
    .into()
}

/// A card's value at the height both cards share when they stand beside each other.
fn level<'a>(value: Element<'a, Message>, wide: bool) -> Element<'a, Message> {
    if !wide {
        return value;
    }
    container(value)
        .center_y(Length::Fixed(VALUE_H))
        .width(Length::Fill)
        .into()
}

fn cards<'a>(app: &'a App, ctx: &Context, wide: bool) -> Element<'a, Message> {
    let sp = theme::spacing();
    let state = &app.calc.settings().converter;
    let units = state.units(ctx);
    let amount = widget::text_input(fl!("conv-amount"), state.amount.as_str())
        .on_input(Message::ConvAmount)
        .on_submit(|_| Message::ConvSubmit)
        .width(Length::Fill);
    let from = card(
        fl!("conv-from"),
        level(amount.into(), wide),
        unit_list(&units, state.from_unit(), Message::ConvFrom),
    );
    let number: Element<'a, Message> = match state.result(ctx) {
        Some(Ok(v)) => row::with_capacity(2)
            .align_y(Alignment::Center)
            .push(
                container(measure::title(
                    v.number,
                    None,
                    measure::Title::Two,
                    cosmic::iced::advanced::text::Alignment::Left,
                ))
                .width(Length::Fill)
                .height(Length::Fixed(measure::NUMBER_H)),
            )
            .push(
                button::icon(icon::from_name("edit-copy-symbolic"))
                    .on_press(Message::ConvCopy(v.copy))
                    .tooltip(fl!("copy-tip")),
            )
            .into(),
        Some(Err(e)) if e.kind == ErrorKind::NoRates => text::body(fl!("conv-no-rates")).into(),
        Some(Err(e)) => text::caption(e.message)
            .class(theme::Text::Custom(error_text))
            .into(),
        None => text::body(fl!("conv-empty")).into(),
    };
    let to = card(
        fl!("conv-to"),
        level(number, wide),
        unit_list(&units, state.to_unit(), Message::ConvTo),
    );
    let swap = button::icon(icon::from_name("object-flip-horizontal-symbolic"))
        .class(theme::Button::Suggested)
        .on_press(Message::ConvSwap)
        .tooltip(fl!("menu-swap"));
    if wide {
        row::with_capacity(3)
            .spacing(sp.space_s)
            .align_y(Alignment::Center)
            .push(from)
            .push(swap)
            .push(to)
            .into()
    } else {
        column::with_capacity(3)
            .spacing(sp.space_xxs)
            .align_x(Alignment::Center)
            .push(from)
            .push(swap)
            .push(to)
            .into()
    }
}

fn also_in<'a>(state: &ConvState, ctx: &Context, wide: bool) -> Option<Element<'a, Message>> {
    let sp = theme::spacing();
    let others = state.also_in(ctx);
    if others.is_empty() {
        return None;
    }
    let mut list = column::with_capacity(others.len() * 2).spacing(sp.space_xxs);
    for (i, (unit, value)) in others.into_iter().enumerate() {
        if i > 0 {
            list = list.push(widget::divider::horizontal::default());
        }
        let mut line = row::with_capacity(4)
            .spacing(sp.space_s)
            .align_y(Alignment::Center)
            .push(text::heading(unit.code).width(Length::Fixed(CODE_W)));
        // A narrow window has room for the code and the number only.
        line = if wide {
            line.push(text::body(unit.name).width(Length::Fill))
        } else {
            line.push(widget::Space::new().width(Length::Fill))
        };
        list = list.push(
            line.push(text::title4(value.number)).push(
                button::icon(icon::from_name("edit-copy-symbolic"))
                    .on_press(Message::ConvCopy(value.copy))
                    .tooltip(fl!("copy-tip")),
            ),
        );
    }
    Some(
        column::with_capacity(2)
            .spacing(sp.space_xxs)
            .push(text::heading(fl!("conv-also")))
            .push(
                container(list)
                    .padding(sp.space_s)
                    .width(Length::Fill)
                    .class(theme::Container::Card),
            )
            .into(),
    )
}

/// Where the rates come from and how old they are, with a button to fetch them.
fn rates_line(app: &App) -> Element<'_, Message> {
    let sp = theme::spacing();
    let note = match (&app.rates, app.rates_state) {
        (_, RatesState::Loading) => fl!("rates-loading"),
        (Some(r), RatesState::Failed) => fl!("rates-offline", date = r.date().to_string()),
        (Some(r), RatesState::Idle) => fl!("rates-reference", date = r.date().to_string()),
        (None, RatesState::Failed) => fl!("rates-failed"),
        (None, RatesState::Idle) => fl!("rates-none"),
    };
    let update = button::standard(fl!("rates-update"))
        .on_press_maybe((app.rates_state != RatesState::Loading).then_some(Message::RatesUpdate));
    row::with_capacity(2)
        .spacing(sp.space_s)
        .align_y(Alignment::Center)
        .push(text::caption(note).width(Length::Fill))
        .push(update)
        .into()
}

pub fn view(app: &App) -> Element<'_, Message> {
    let sp = theme::spacing();
    let state = &app.calc.settings().converter;
    let ctx = app.conv_context();
    let wide = app.width >= WIDE_W;
    let mut col = column::with_capacity(5).spacing(sp.space_s);
    if !wide {
        col = col.push(category_list(state));
    }
    col = col
        .push(typed_line(app, &ctx, wide))
        .push(cards(app, &ctx, wide));
    // Money's date and state stay above the list, where a short window still shows them.
    if state.category == "currency" {
        col = col.push(rates_line(app));
    }
    if let Some(a) = also_in(state, &ctx, wide) {
        col = col.push(a);
    }
    let main = widget::scrollable(container(col).padding([0, sp.space_xs, 0, 0]))
        .width(Length::Fill)
        .height(Length::Fill);
    let mut line = row::with_capacity(2).spacing(sp.space_s);
    if wide {
        line = line.push(categories(state));
    }
    container(line.push(toastview::over(app, Spot::Readout, Vertical::Bottom, main)))
        .padding([0, sp.space_s, sp.space_s, sp.space_s])
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Flags;
    use crate::named::screen::Screen;
    use cosmic::Application;
    use cosmic::app::Core;

    #[test]
    fn the_typed_line_keeps_the_keyboard_when_an_answer_comes_and_goes() {
        let home = tempfile::tempdir().unwrap();
        // SAFETY: no other test of this crate reads these.
        unsafe {
            std::env::set_var("HOME", home.path());
            std::env::set_var("XDG_CONFIG_HOME", home.path().join("config"));
            std::env::set_var("XDG_DATA_HOME", home.path().join("data"));
            std::env::set_var("XDG_CACHE_HOME", home.path().join("cache"));
        }
        let mut app = App::init(Core::default(), Flags).0;
        app.change_settings(|s| s.mode = cairn_core::Mode::Converter);
        for width in [380.0, 1000.0] {
            app.width = width;
            app.on_converter(Message::ConvLine(String::new()));
            let mut screen = Screen::new(width, 800.0);
            screen.show(app.view(), Some(&app.conv_id));
            for line in ["5", "5 km in", "5 km in mi", ""] {
                app.on_converter(Message::ConvLine(line.into()));
                let has = screen.show(app.view(), None);
                assert_eq!(has, Some(app.conv_id.clone()), "{width}, {line:?}");
            }
        }
    }
}
