//! Where the toast lies and how it looks. It is drawn over something that is already there, so nothing moves when it
//! comes or goes, and never over a key or the line being typed: the foot of the side drawer when one is open, else
//! the foot of the History pane when that is on show, else the part of the mode that shows its readout.

use cosmic::iced::alignment::Vertical;
use cosmic::iced::widget::Stack;
use cosmic::iced::{Alignment, Length};
use cosmic::widget::{self, button, container, icon, row, text};
use cosmic::{Element, theme};

use crate::app::{App, Message};

/// The widest the toast is drawn, so its words and buttons stay together.
const MAX_W: f32 = 340.0;

/// The part of the window the toast lies over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Drawer,
    Pane,
    Readout,
}

pub fn spot(drawer_open: bool, pane_on_show: bool) -> Spot {
    if drawer_open {
        Spot::Drawer
    } else if pane_on_show {
        Spot::Pane
    } else {
        Spot::Readout
    }
}

/// The end of the notepad's page away from the line at `cursor_y`, a distance from the top of what is on show.
pub fn away_from(cursor_y: f32, height: f32) -> Vertical {
    if cursor_y > height / 2.0 {
        Vertical::Top
    } else {
        Vertical::Bottom
    }
}

/// The toast, when there is one.
pub fn toast(app: &App) -> Option<Element<'_, Message>> {
    let (words, action) = app.toast_words.as_ref()?;
    let sp = theme::spacing();
    let mut line = row::with_capacity(3)
        .spacing(sp.space_xxs)
        .align_y(Alignment::Center)
        // A long name wraps rather than pushing the buttons out.
        .push(text::body(words.clone()).width(Length::Fill));
    if let Some(label) = action {
        line = line.push(button::text(label.clone()).on_press(Message::ToastAction));
    }
    line = line
        .push(button::icon(icon::from_name("window-close-symbolic")).on_press(Message::ToastClose));
    Some(
        container(line)
            .padding([sp.space_xxs, sp.space_xs, sp.space_xxs, sp.space_s])
            .max_width(MAX_W)
            .class(theme::Container::Tooltip)
            .into(),
    )
}

/// `base` with the toast over its `end`, when `spot` is where the toast belongs now. The layers are there with or
/// without a toast, so what is in `base` keeps its state.
pub fn over<'a>(
    app: &'a App,
    here: Spot,
    end: Vertical,
    base: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    let around = theme::spacing().space_xxs;
    over_with_margin(app, here, end, around, base)
}

/// `over` with `margin` above and below the toast: none where `base` is no taller than the toast.
pub fn over_with_margin<'a>(
    app: &'a App,
    here: Spot,
    end: Vertical,
    margin: u16,
    base: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    let shown = (app.toast_spot() == here).then(|| toast(app)).flatten();
    let top: Element<'a, Message> = match shown {
        Some(t) => container(t)
            .padding([margin, theme::spacing().space_xxs])
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(end)
            .into(),
        None => widget::Space::new().into(),
    };
    Stack::with_children(vec![base.into(), top]).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drawer_hides_the_pane_and_the_pane_comes_before_the_readout() {
        assert_eq!(spot(true, true), Spot::Drawer);
        assert_eq!(spot(true, false), Spot::Drawer);
        assert_eq!(spot(false, true), Spot::Pane);
        assert_eq!(spot(false, false), Spot::Readout);
    }

    #[test]
    fn the_notepad_toast_keeps_to_the_other_half_from_the_cursor() {
        assert_eq!(away_from(0.0, 400.0), Vertical::Bottom);
        assert_eq!(away_from(199.0, 400.0), Vertical::Bottom);
        assert_eq!(away_from(201.0, 400.0), Vertical::Top);
        assert_eq!(away_from(399.0, 400.0), Vertical::Top);
    }
}
