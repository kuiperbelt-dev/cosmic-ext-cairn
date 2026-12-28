//! The room text takes, asked of the same shaper that draws it, and text that steps down to fit.

use std::cell::RefCell;
use std::collections::HashMap;

use cosmic::Element;
use cosmic::iced::advanced::graphics::text::Paragraph;
use cosmic::iced::advanced::text::{self, Ellipsize, Paragraph as _, Shaping};
use cosmic::iced::widget::text::{LineHeight, Wrapping};
use cosmic::iced::{Font, Pixels, Size};
use cosmic::widget;

use crate::app::Message;

/// The text presets' sizes and line heights, which libcosmic has no token for.
pub const BODY: (f32, f32) = (14.0, 21.0);
pub const CAPTION: (f32, f32) = (12.0, 17.0);
const TITLE1: (f32, f32) = (35.0, 52.0);
const TITLE2: (f32, f32) = (29.0, 43.0);
const TITLE3: (f32, f32) = (24.0, 36.0);
const TITLE4: (f32, f32) = (20.0, 30.0);

/// The height of the converter's answer, a line of the second title size.
pub const NUMBER_H: f32 = TITLE2.1;

/// How many measurements are remembered before starting over.
const REMEMBERED: usize = 4000;

type Key = (String, u32, Font, u32);

thread_local! {
    static MEASURED: RefCell<HashMap<Key, Size>> = RefCell::default();
}

/// The room `content` takes in `width`, wrapped at words and inside a word too long for a line.
fn bounds(content: &str, (size, line): (f32, f32), font: Font, width: f32) -> Size {
    MEASURED.with_borrow_mut(|seen| {
        let key = (content.to_string(), size.to_bits(), font, width.to_bits());
        if let Some(found) = seen.get(&key) {
            return *found;
        }
        let found = Paragraph::with_text(text::Text {
            content,
            bounds: Size::new(width, f32::INFINITY),
            size: Pixels(size),
            line_height: LineHeight::Absolute(Pixels(line)),
            font,
            align_x: text::Alignment::Default,
            align_y: cosmic::iced::alignment::Vertical::Top,
            shaping: Shaping::Advanced,
            wrapping: Wrapping::WordOrGlyph,
            ellipsize: Ellipsize::None,
        })
        .min_bounds();
        if seen.len() >= REMEMBERED {
            seen.clear();
        }
        seen.insert(key, found);
        found
    })
}

/// The width of `content` on one line.
pub fn width(content: &str, preset: (f32, f32), font: Font) -> f32 {
    bounds(content, preset, font, f32::INFINITY).width.ceil()
}

/// The lines `content` takes in `width`, at least one.
pub fn lines(content: &str, preset: (f32, f32), font: Font, width: f32) -> usize {
    (bounds(content, preset, font, width).height / preset.1)
        .round()
        .max(1.0) as usize
}

/// A title text's size.
#[derive(Clone, Copy)]
pub enum Title {
    One,
    Two,
}

/// `content`, at the largest title size up to `top` that keeps it on one line: whole, or else in its `shorter` form.
/// Past the title sizes comes the body size, and past that the whole text wraps.
pub fn title<'a>(
    content: String,
    shorter: Option<String>,
    top: Title,
    align: text::Alignment,
) -> Element<'a, Message> {
    widget::responsive(move |room| {
        let presets = [
            (TITLE1, cosmic::font::semibold()),
            (TITLE2, cosmic::font::semibold()),
            (TITLE3, cosmic::font::bold()),
            (TITLE4, cosmic::font::bold()),
            (BODY, cosmic::font::bold()),
        ];
        let from = match top {
            Title::One => 0,
            Title::Two => 1,
        };
        let forms = [Some(&content), shorter.as_ref()];
        let (shown, (preset, font)) = presets[from..]
            .iter()
            .flat_map(|p| forms.into_iter().flatten().map(move |f| (f, *p)))
            .find(|(f, (preset, font))| width(f, *preset, *font) <= room.width)
            .unwrap_or((&content, presets[presets.len() - 1]));
        cosmic::iced::widget::text(shown.clone())
            .size(preset.0)
            .line_height(LineHeight::Absolute(Pixels(preset.1)))
            .font(font)
            .wrapping(Wrapping::WordOrGlyph)
            .width(cosmic::iced::Length::Fill)
            .height(cosmic::iced::Length::Fill)
            .align_x(align)
            .align_y(cosmic::iced::alignment::Vertical::Bottom)
            .into()
    })
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_wraps_at_words_and_inside_a_long_word() {
        let font = cosmic::font::default();
        let count = |s: &str, w| lines(s, BODY, font, w);
        assert_eq!(count("", 100.0), 1);
        assert_eq!(count("rent * 12", 400.0), 1);
        assert_eq!(count(&"word ".repeat(40), 100.0).min(8), 8);
        assert_eq!(count(&"w".repeat(100), 100.0).min(5), 5);
    }
}
