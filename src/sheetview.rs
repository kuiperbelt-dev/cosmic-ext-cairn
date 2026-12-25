//! The notepad's list of sheets: search, pinned and recent sheets, and what can be done to the open one.

use cairn_core::sheets::{self, SheetInfo};
use chrono::TimeZone;
use cosmic::iced::{Alignment, Length};
use cosmic::widget::{self, button, column, container, icon, row, text};
use cosmic::{Element, theme};

use crate::app::{App, Message};
use crate::fl;

/// The sidebar's width.
const WIDTH: f32 = 230.0;

/// "Today 14:05", or "Dec 17".
fn when(secs: u64) -> String {
    let Some(t) = chrono::Local.timestamp_opt(secs as i64, 0).single() else {
        return String::new();
    };
    if t.date_naive() == chrono::Local::now().date_naive() {
        fl!("sheet-updated-today", time = t.format("%H:%M").to_string())
    } else {
        t.format("%b %-d").to_string()
    }
}

fn item<'a>(s: &SheetInfo, open: bool) -> Element<'a, Message> {
    let face = column::with_capacity(2)
        .push(text::body(s.name.clone()))
        .push(text::caption(when(s.modified)));
    button::custom(face)
        .class(if open {
            theme::Button::Standard
        } else {
            theme::Button::Text
        })
        .width(Length::Fill)
        .on_press(Message::SheetOpen(s.name.clone()))
        .into()
}

/// The list as a card beside the text, or, in a drawer, without its own card and scrolling.
pub fn view(app: &App, in_drawer: bool) -> Element<'_, Message> {
    let sp = theme::spacing();
    let current = app.calc.settings().sheet.as_str();
    let pinned_names = &app.calc.settings().pinned;
    let shown = sheets::search(&app.paths.sheets, app.sheet_list.clone(), &app.sheet_query);
    let (top, rest) = sheets::arrange(shown, pinned_names);
    let is_pinned = pinned_names.iter().any(|p| p == current);

    let head = row::with_capacity(2)
        .align_y(Alignment::Center)
        .push(text::heading(fl!("sheets")).width(Length::Fill))
        .push(
            button::icon(icon::from_name("list-add-symbolic"))
                .on_press(Message::SheetNew)
                .tooltip(fl!("sheet-new")),
        );
    let mut list = column::with_capacity(top.len() + rest.len() + 2).spacing(sp.space_xxxs);
    if !top.is_empty() {
        list = list.push(text::caption_heading(fl!("sheet-pinned")));
        for s in &top {
            list = list.push(item(s, s.name == current));
        }
        list = list.push(text::caption_heading(fl!("sheet-recent")));
    }
    for s in &rest {
        list = list.push(item(s, s.name == current));
    }
    if top.is_empty() && rest.is_empty() {
        list = list.push(text::caption(fl!("sheet-none")));
    }
    let actions = row::with_capacity(3)
        .spacing(sp.space_xxs)
        .push(
            button::icon(icon::from_name(if is_pinned {
                "starred-symbolic"
            } else {
                "non-starred-symbolic"
            }))
            .on_press(Message::SheetPin)
            .tooltip(if is_pinned {
                fl!("sheet-unpin")
            } else {
                fl!("sheet-pin")
            }),
        )
        .push(
            button::icon(icon::from_name("edit-symbolic"))
                .on_press(Message::AskRenameSheet)
                .tooltip(fl!("sheet-rename")),
        )
        .push(
            button::icon(icon::from_name("edit-delete-symbolic"))
                .on_press(Message::DeleteSheet)
                .tooltip(fl!("sheet-delete")),
        );
    let mut search = widget::search_input(fl!("sheet-search"), app.sheet_query.as_str())
        .on_input(Message::SheetQuery);
    if !app.sheet_query.is_empty() {
        search = search.on_clear(Message::SheetQuery(String::new()));
    }
    let mut col = column::with_capacity(4)
        .spacing(sp.space_xs)
        .push(head)
        .push(search);
    col = if in_drawer {
        col.push(list)
    } else {
        col.push(widget::scrollable(list).height(Length::Fill))
    };
    let col = col.push(actions);
    if in_drawer {
        return col.into();
    }
    container(col)
        .padding(sp.space_s)
        .width(Length::Fixed(WIDTH))
        .height(Length::Fill)
        .class(theme::Container::Card)
        .into()
}
