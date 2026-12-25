//! The keypad: a grid of keys, each a button with its typed equivalent in the corner.

use cairn_core::keys::{Key, Style};
use cairn_core::layout::{KeypadSize, hint_fits, key_radius};
use cosmic::cosmic_theme::Spacing;
use cosmic::iced::{Alignment, Length};
use cosmic::widget::button::Catalog;
use cosmic::widget::{button, column, container, row, text};
use cosmic::{Element, theme};

use crate::app::Message;

/// A button class that looks like `base` but with the theme's medium corner radius, capped for the key height.
pub(crate) fn key_class(base: fn() -> theme::Button, key_h: f32) -> theme::Button {
    let round = move |t: &cosmic::Theme, mut s: button::Style| {
        s.border_radius = [key_radius(t.cosmic().radius_m()[0], key_h); 4].into();
        s
    };
    theme::Button::Custom {
        active: Box::new(move |f, t| round(t, t.active(f, false, &base()))),
        disabled: Box::new(move |t| round(t, t.disabled(&base()))),
        hovered: Box::new(move |f, t| round(t, t.hovered(f, false, &base()))),
        pressed: Box::new(move |f, t| round(t, t.pressed(f, false, &base()))),
    }
}

/// A container that leaves the text in the color of the button around it; the default one sets its own.
pub(crate) fn face<'a>(
    content: impl Into<Element<'a, Message>>,
) -> cosmic::widget::Container<'a, Message, cosmic::Theme> {
    container(content).class(theme::Container::custom(|_| {
        cosmic::iced::widget::container::Style::default()
    }))
}

fn off_text(t: &cosmic::Theme) -> cosmic::iced::widget::text::Style {
    cosmic::iced::widget::text::Style {
        color: Some(t.cosmic().palette.neutral_6.into()),
        ..Default::default()
    }
}

fn key_button<'a>(k: &Key, size: KeypadSize, sp: Spacing) -> Element<'a, Message> {
    let key_w = size.key_w * f32::from(k.span) + size.gap * f32::from(k.span - 1);
    let label = {
        // Small keys take the body size, so a three letter label still fits.
        let t = if size.key_w < LARGE_LABEL_W || size.key_h < LARGE_LABEL_H {
            text::body(k.label)
        } else {
            text::title4(k.label)
        };
        match k.style {
            // A key that is off reads as off.
            _ if !k.enabled => t.class(theme::Text::Custom(off_text)),
            Style::Operator => t.class(theme::Text::Accent),
            _ => t,
        }
    };
    let pad = f32::from(sp.space_xxs);
    let radius = key_radius(theme::active().cosmic().radius_m()[0], size.key_h);
    // The label is centered in the whole key; the typed equivalent is overlaid in the top-right corner, inset from the
    // rounded corner, so it never moves the label.
    let centered = face(label)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .width(Length::Fill)
        .height(Length::Fill);
    let mut layers = cosmic::iced::widget::stack![centered]
        .width(Length::Fill)
        .height(Length::Fill);
    if !k.hint.is_empty() && hint_fits(key_w, size.key_h, k.hint.chars().count(), radius, pad) {
        layers = layers.push(
            face(text::caption(k.hint))
                .align_x(Alignment::End)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding([pad, radius + pad, 0.0, 0.0]),
        );
    }
    let face = layers;
    let class = key_class(
        match k.style {
            Style::Equals => || theme::Button::Suggested,
            Style::Clear => || theme::Button::Destructive,
            _ => || theme::Button::Standard,
        },
        size.key_h,
    );
    button::custom(face)
        .class(class)
        .padding(0)
        .on_press_maybe(k.enabled.then_some(Message::Key(k.action)))
        .width(Length::Fixed(key_w))
        .height(Length::Fixed(size.key_h))
        .into()
}

/// The smallest grid cell that takes the large label.
const LARGE_LABEL_W: f32 = 58.0;
const LARGE_LABEL_H: f32 = 40.0;

/// The grid for a list of rows, laid out at `size` (see `cairn_core::layout::keypad_size`) with the gaps of `sp`.
pub fn grid<'a>(rows: &[Vec<Key>], size: KeypadSize, sp: Spacing) -> Element<'a, Message> {
    let mut col = column::with_capacity(rows.len()).spacing(size.gap);
    for r in rows {
        let mut line = row::with_capacity(r.len()).spacing(size.gap);
        for k in r {
            line = line.push(key_button(k, size, sp));
        }
        col = col.push(line);
    }
    col.into()
}
