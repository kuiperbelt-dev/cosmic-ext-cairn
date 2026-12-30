//! The history: a pane beside the keys, a drawer in a narrow window, and the two-line tape.

use cairn_core::calc::pretty_exponent;
use cairn_core::fit::short_date;
use cairn_core::history::DayLabel;
use cosmic::iced::core::text::Wrapping;
use cosmic::iced::{Alignment, Length};
use cosmic::widget::{self, button, column, container, icon, row, text};
use cosmic::{Element, theme};
use cosmic_ext_parts::empty;

use crate::app::{App, Message};
use crate::fl;
use crate::view::one_line;

/// The height of "No history" in a drawer.
const EMPTY_H: f32 = 240.0;

/// A result as the history writes it: a date in its short form, which leaves the expression room.
fn written(result: &str) -> String {
    short_date(result).unwrap_or_else(|| pretty_exponent(result))
}

fn day_heading(l: DayLabel, month_first: bool) -> String {
    match l {
        DayLabel::Today => fl!("history-today"),
        DayLabel::Yesterday => fl!("history-yesterday"),
        DayLabel::Date(d) => cairn_core::dates::written(d.year, d.month, d.day, month_first),
    }
}

/// The history as a card beside the keys.
pub fn pane(app: &App) -> Element<'_, Message> {
    container(list(app, true))
        .padding(theme::spacing().space_s)
        .width(Length::Fill)
        .height(Length::Fill)
        .class(theme::Container::Card)
        .into()
}

/// A line of the tape is a button, so no lower than 24.
pub(crate) const TAPE_ROW_H: f32 = 24.0;

/// The last two entries, oldest first, for the narrow layout's tape above the display.
pub fn tape(app: &App) -> Element<'_, Message> {
    let sp = theme::spacing();
    let entries = app.calc.history.entries();
    let mut col = column::with_capacity(2).padding([0, sp.space_xxs]);
    for (i, e) in entries
        .iter()
        .enumerate()
        .skip(entries.len().saturating_sub(2))
    {
        col = col.push(
            button::custom(
                row::with_capacity(2)
                    .spacing(sp.space_s)
                    .align_y(Alignment::Center)
                    .height(Length::Fill)
                    .push(one_line(text::caption(e.expr.clone())).width(Length::Fill))
                    .push(text::body(written(&e.result))),
            )
            .padding(0)
            .width(Length::Fill)
            .height(Length::Fixed(TAPE_ROW_H))
            .class(theme::Button::Text)
            .on_press(Message::HistoryUseResult(i)),
        );
    }
    col.into()
}

/// The history list with its search and clear buttons, for the pane and the drawer.
/// `scrolls` is false where the surroundings already scroll, as the drawer does.
pub fn list(app: &App, scrolls: bool) -> Element<'_, Message> {
    let sp = theme::spacing();
    let h = &app.calc.history;
    let head = row::with_capacity(4)
        .spacing(sp.space_xxs)
        .align_y(Alignment::Center)
        .push(text::heading(fl!("history")).width(Length::Fill))
        .push(
            button::icon(icon::from_name("system-search-symbolic"))
                .class(if app.search_open {
                    theme::Button::Suggested
                } else {
                    theme::Button::Standard
                })
                .on_press(Message::HistorySearchToggle)
                .tooltip(fl!("history-search-toggle")),
        )
        .push(
            button::icon(icon::from_name("edit-delete-symbolic"))
                .on_press_maybe((!h.entries().is_empty()).then_some(Message::ClearHistory))
                .tooltip(fl!("history-clear")),
        );
    let mut col = column::with_capacity(4).spacing(sp.space_xs).push(head);
    if app.search_open {
        let mut search = widget::search_input(fl!("history-search"), app.history_query.as_str())
            .id(widget::Id::new("cairn-history-search"))
            .on_input(Message::HistoryQuery);
        if !app.history_query.is_empty() {
            search = search.on_clear(Message::HistoryQuery(String::new()));
        }
        col = col.push(search);
    }
    let now = crate::now();
    let shown = h.search(&app.history_query);
    if h.entries().is_empty() {
        let page = empty::page("document-open-recent-symbolic", fl!("history-empty")).view();
        // A drawer scrolls, so there is no height to fill there.
        let height = if scrolls {
            Length::Fill
        } else {
            Length::Fixed(EMPTY_H)
        };
        return col.push(container(page).height(height)).into();
    }
    let mut list = column::with_capacity(shown.len() + 4).spacing(sp.space_xxs);
    if shown.is_empty() {
        list = list.push(text::body(fl!("no-results")));
    }
    for (label, idxs) in h.groups(&shown, now, &crate::offset_at) {
        list = list.push(
            container(text::caption_heading(day_heading(label, app.month_first))).padding([
                sp.space_xs,
                0,
                0,
                0,
            ]),
        );
        for i in idxs {
            let e = &h.entries()[i];
            list = list.push(
                column::with_capacity(2)
                    .align_x(Alignment::End)
                    .width(Length::Fill)
                    .push(widget::tooltip(
                        button::custom(
                            text::caption(e.expr.clone())
                                .wrapping(Wrapping::WordOrGlyph)
                                .width(Length::Fill)
                                .align_x(Alignment::End),
                        )
                        .width(Length::Fill)
                        .class(theme::Button::Text)
                        .on_press(Message::HistoryUseExpression(i)),
                        text::caption(fl!("history-use-expression")),
                        widget::tooltip::Position::Left,
                    ))
                    .push(widget::tooltip(
                        button::custom(
                            text::title4(written(&e.result))
                                .wrapping(Wrapping::WordOrGlyph)
                                .width(Length::Fill)
                                .align_x(Alignment::End),
                        )
                        .width(Length::Fill)
                        .class(theme::Button::Text)
                        .on_press(Message::HistoryUseResult(i)),
                        text::caption(fl!("history-use-result")),
                        widget::tooltip::Position::Left,
                    )),
            );
        }
    }
    let entries = container(list.width(Length::Fill)).padding([0, sp.space_s, 0, 0]);
    col = if scrolls {
        col.push(widget::scrollable(entries).height(Length::Fill))
    } else {
        col.push(entries)
    };
    col.into()
}
