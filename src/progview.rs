//! Programmer mode: the word options, the entry with its value in four bases, the bits and the keypad.

use cairn_core::keys;
use cairn_core::layout::{bits_fit, comfort_height, keypad_size, top_height, widest_aspect};
use cairn_core::{BaseChoice, WordChoice};
use calc_engine::Base;
use cosmic::cosmic_theme::Spacing;
use cosmic::iced::alignment::Vertical;
use cosmic::iced::{Alignment, Length};
use cosmic::widget::{self, button, column, container, row, text};
use cosmic::{Element, theme};

use crate::app::{App, Message};
use crate::toastview::{self, Spot};
use crate::view::{choice, error_text, fitted, sized};
use crate::{fl, keypad};

/// The shortest window that shows the bits above the keys; a shorter or narrow one gives them a page of their own.
const BITS_H: f32 = 660.0;
/// The height of one bit's button.
const BIT_H: f32 = 28.0;
/// The widest a bit is drawn, so a byte does not stretch across a wide window.
const BIT_W: f32 = 24.0;
/// The column of base names.
const NAME_W: f32 = 48.0;

const BASES: [(BaseChoice, Base, &str); 4] = [
    (BaseChoice::Hex, Base::Hex, "HEX"),
    (BaseChoice::Dec, Base::Dec, "DEC"),
    (BaseChoice::Oct, Base::Oct, "OCT"),
    (BaseChoice::Bin, Base::Bin, "BIN"),
];

/// The word options: buttons, or with `compact` one line of lists and a button for the other page.
fn options(app: &App, paged: bool, compact: bool) -> Element<'_, Message> {
    let sp = fitted(app);
    let s = app.calc.settings();
    let sizes = [
        (WordChoice::Byte, fl!("word-byte")),
        (WordChoice::Word, fl!("word-word")),
        (WordChoice::DWord, fl!("word-dword")),
        (WordChoice::QWord, fl!("word-qword")),
    ];
    let line = |items: Vec<Element<'static, Message>>| -> Element<'static, Message> {
        let mut r = row::with_capacity(items.len())
            .spacing(sp.space_xxs)
            .align_y(Alignment::Center);
        for i in items {
            r = r.push(i);
        }
        r.into()
    };
    if compact {
        // One line of lists: a narrow or short window keeps its height for the keys.
        let at = sizes.iter().position(|(w, _)| *w == s.word);
        let mut r = row::with_capacity(5)
            .spacing(sp.space_xxs)
            .align_y(Alignment::Center)
            .push(widget::dropdown(&app.word_labels, at, Message::ProgWordAt))
            .push(widget::dropdown(
                &app.sign_labels,
                Some(usize::from(s.signed)),
                |i| Message::ProgSigned(i == 1),
            ))
            .push(widget::Space::new().width(Length::Fill));
        let other = if app.second_page {
            fl!("page-keys")
        } else {
            fl!("page-bits")
        };
        if paged {
            r = r.push(
                sized(button::standard(other), sp).on_press(Message::SecondPage(!app.second_page)),
            );
        }
        return r.into();
    }
    let mut groups = vec![
        line(
            sizes
                .into_iter()
                .map(|(w, l)| choice(l, s.word == w, Message::ProgWord(w), sp))
                .collect(),
        ),
        line(vec![
            choice(
                fl!("int-unsigned"),
                !s.signed,
                Message::ProgSigned(false),
                sp,
            ),
            choice(fl!("int-signed"), s.signed, Message::ProgSigned(true), sp),
        ]),
    ];
    if paged {
        groups.push(line(vec![
            choice(
                fl!("page-keys"),
                !app.second_page,
                Message::SecondPage(false),
                sp,
            ),
            choice(
                fl!("page-bits"),
                app.second_page,
                Message::SecondPage(true),
                sp,
            ),
        ]));
    }
    widget::flex_row(groups).spacing(sp.space_xs).into()
}

/// Splits grouped binary into lines of at most `per_line` bits.
fn lines(grouped: &str, per_line: usize) -> String {
    let groups: Vec<&str> = grouped.split(' ').collect();
    groups
        .chunks(per_line / 4)
        .map(|c| c.join(" "))
        .collect::<Vec<_>>()
        .join("\n")
}

/// How the four base rows break binary: the lines of BIN at this window width.
fn bin_per_line(app: &App) -> usize {
    if app.narrow() {
        16
    } else if app.content_w() < 900.0 {
        32
    } else {
        64
    }
}

/// The height of the display card, full or compact.
fn display_height(app: &App, sp: Spacing, roomy: bool) -> f32 {
    const ENTRY_LINE: f32 = 23.0;
    const UNDER_LINE: f32 = 16.0;
    const BASE_LINE: f32 = 20.0;
    let bin_lines = (app.prog.word().size.bits() as usize).div_ceil(bin_per_line(app));
    let xxxs = f32::from(sp.space_xxxs);
    let around = if roomy { sp.space_s } else { sp.space_xxs };
    let rows = if roomy {
        11.0 * xxxs
    } else {
        (BASES.len() as u16 * 2 * (sp.space_xxxs / 2)).into()
    };
    2.0 * f32::from(around)
        + ENTRY_LINE
        + 2.0 * f32::from(sp.space_xxs)
        + UNDER_LINE
        + 2.0 * xxxs
        + BASE_LINE * (BASES.len() - 1 + bin_lines) as f32
        + rows
}

fn display(app: &App, roomy: bool) -> Element<'_, Message> {
    let sp = fitted(app);
    let p = &app.prog;
    let entry = widget::text_input(fl!("entry-placeholder"), p.entry())
        .id(app.prog_id.clone())
        .on_input(Message::ProgEntry)
        .on_submit(|_| Message::Key(keys::Action::Equals))
        .width(Length::Fill);
    let mut col = column::with_capacity(7).spacing(sp.space_xxxs).push(entry);
    let under = p
        .error()
        .map_or_else(|| p.committed().unwrap_or(" ").to_string(), str::to_string);
    col = col.push(if p.error().is_some() {
        text::caption(under).class(theme::Text::Custom(error_text))
    } else {
        text::caption(under)
    });
    let chosen = app.calc.settings().base;
    let mut bases =
        column::with_capacity(BASES.len()).spacing(if roomy { sp.space_xxxs } else { 0 });
    for (choice, base, name) in BASES {
        let mut shown = p.word().grouped(p.value(), base, app.locale.group);
        if base == Base::Bin {
            shown = lines(&shown, bin_per_line(app));
        }
        let face = row::with_capacity(2)
            .align_y(Alignment::Center)
            .push(
                text::caption_heading(name)
                    .class(theme::Text::Default)
                    .width(Length::Fixed(NAME_W)),
            )
            .push(
                text::monotext(shown)
                    .class(theme::Text::Default)
                    .width(Length::Fill),
            );
        bases = bases.push(
            button::custom(face)
                // Half a step where the window is short, so that a line is still 24 high.
                .padding([
                    if roomy {
                        sp.space_xxxs
                    } else {
                        sp.space_xxxs / 2
                    },
                    sp.space_xs,
                ])
                .width(Length::Fill)
                .class(if choice == chosen {
                    theme::Button::Standard
                } else {
                    theme::Button::Text
                })
                .on_press(Message::ProgBase(choice)),
        );
    }
    col = col.push(toastview::over(app, Spot::Readout, Vertical::Bottom, bases));
    container(col)
        .padding(if roomy { sp.space_s } else { sp.space_xxs })
        .width(Length::Fill)
        .class(theme::Container::Card)
        .into()
}

fn bit<'a>(app: &App, index: u32) -> Element<'a, Message> {
    let set = app.prog.value() >> index & 1 == 1;
    let class = keypad::key_class(
        if set {
            || theme::Button::Suggested
        } else {
            || theme::Button::Standard
        },
        BIT_H,
    );
    let face = keypad::face(text::body(if set { "1" } else { "0" }))
        .center_x(Length::Fill)
        .center_y(Length::Fill);
    button::custom(face)
        .padding(0)
        .width(Length::Fill)
        .height(Length::Fixed(BIT_H))
        .class(class)
        .on_press(Message::ProgFlip(index))
        .into()
}

/// The bits, highest first, in fours; each four is headed by the number of its highest bit.
fn bits(app: &App) -> Element<'_, Message> {
    let sp = fitted(app);
    let width = app.prog.word().size.bits();
    let per_line = if app.content_w() < 900.0 { 16 } else { 32 }.min(width);
    let gap = f32::from(sp.space_xxxs);
    let mut col = column::with_capacity(6).spacing(sp.space_xxs);
    for line_start in (0..width / per_line).map(|i| width - i * per_line) {
        let mut line = row::with_capacity(8).spacing(sp.space_xs);
        for nibble in 0..per_line / 4 {
            let high = line_start - nibble * 4 - 1;
            let mut four = row::with_capacity(4).spacing(gap);
            for i in 0..4 {
                four = four.push(bit(app, high - i));
            }
            line = line.push(
                column::with_capacity(2)
                    .push(text::caption(high.to_string()))
                    .push(four)
                    .width(Length::Fill),
            );
        }
        let widest =
            (BIT_W + gap) * per_line as f32 + f32::from(sp.space_xs) * (per_line / 4) as f32;
        col = col.push(container(line).max_width(widest));
    }
    let v = app.prog.value();
    let lowest = if v == 0 {
        "\u{2013}".to_string()
    } else {
        v.trailing_zeros().to_string()
    };
    let bytes = app
        .prog
        .word()
        .digits(v, Base::Hex)
        .as_bytes()
        .chunks(2)
        .map(|c| String::from_utf8_lossy(c).into_owned())
        .collect::<Vec<_>>()
        .join(" ");
    let facts = widget::flex_row(vec![
        text::caption(fl!("bits-set", count = v.count_ones().to_string())).into(),
        text::caption(fl!("bits-lowest", index = lowest)).into(),
        text::caption(fl!("bits-bytes", bytes = bytes)).into(),
        text::caption(fl!("bits-flip")).into(),
    ])
    .spacing(sp.space_s);
    container(col.push(facts))
        .padding(sp.space_s)
        .width(Length::Fill)
        .class(theme::Container::Card)
        .into()
}

/// The height the inline bits take.
fn bits_height(app: &App, sp: Spacing) -> f32 {
    const CAPTION: f32 = 16.0;
    let width = app.prog.word().size.bits();
    let lines = (width / if app.content_w() < 900.0 { 16 } else { 32 }).max(1) as f32;
    let line = CAPTION + BIT_H;
    lines * (line + f32::from(sp.space_xxs)) + CAPTION + 2.0 * f32::from(sp.space_s)
}

/// The height the option buttons take, with the gap under them.
fn options_height(width: f32, paged: bool, sp: Spacing) -> f32 {
    // The word sizes and the signs on one line, and the page buttons beside them.
    let one_line = if paged { 700.0 } else { 550.0 };
    let lines = if width < one_line { 2.0 } else { 1.0 };
    lines * f32::from(sp.space_l) + (lines - 1.0) * f32::from(sp.space_xs) + f32::from(sp.space_s)
}

fn pad<'a>(
    rows: Vec<Vec<keys::Key>>,
    (width, height): (f32, f32),
    window_h: f32,
    sp: Spacing,
) -> Element<'a, Message> {
    let cols: usize = rows[0].iter().map(|k| k.span as usize).sum();
    let size = keypad_size(
        width,
        height,
        rows.len(),
        cols,
        f32::from(sp.space_xs),
        widest_aspect(window_h),
    );
    container(keypad::grid(&rows, size, sp))
        .center_x(Length::Fill)
        .into()
}

/// The options, the display, and the bits or the keys, or both, in `bounds`.
fn column_in(app: &App, width: f32, height: f32) -> Element<'_, Message> {
    let sp = fitted(app);
    let base = app.calc.settings().base;
    let gap = f32::from(sp.space_xs);
    let narrow = app.narrow();
    let small_options = f32::from(sp.space_l + sp.space_xxs);
    let six = if narrow {
        keys::programmer_narrow(base).len()
    } else {
        keys::programmer(base).len()
    };
    // The bits sit above the keys where the window is wide and tall enough for both.
    let inline_bits = !narrow && app.height >= BITS_H && {
        let above = options_height(width, false, sp)
            + display_height(app, sp, true)
            + bits_height(app, sp)
            + 2.0 * f32::from(sp.space_s);
        bits_fit(height - above, six, gap)
    };
    let paged = !inline_bits;
    let shown = display_height(app, sp, true) + f32::from(sp.space_s);
    let options_full = if narrow {
        f32::from(sp.space_l + sp.space_s)
    } else {
        options_height(width, paged, sp)
    };
    let compact = small_options + display_height(app, sp, false) + f32::from(sp.space_xxs);
    let full = options_full + shown;
    let top = top_height(height, compact, full, six, gap);
    let roomy = inline_bits || top >= small_options + shown;
    let lists = narrow || (!inline_bits && top < full);
    let spacing = if roomy { sp.space_s } else { sp.space_xxs };
    let mut col = column::with_capacity(4)
        .spacing(spacing)
        .width(Length::Fill)
        .push(options(app, paged, lists))
        .push(display(app, roomy));
    if paged && app.second_page {
        return col
            .push(widget::scrollable(bits(app)).height(Length::Fill))
            .into();
    }
    let above = if inline_bits {
        col = col.push(bits(app));
        options_full + shown + bits_height(app, sp) + f32::from(sp.space_s)
    } else {
        top
    };
    let keys_h = height - above;
    // A narrow window that is also short lays the keys out wide: a row fewer, so each is taller.
    let rows = if narrow && keys_h >= 0.0 && keys_h < comfort_height(six, gap) {
        keys::programmer(base)
    } else if narrow {
        keys::programmer_narrow(base)
    } else {
        keys::programmer(base)
    };
    if inline_bits {
        // The bits' height is an estimate, so the keys measure what is left.
        let window_h = app.height;
        col = col.push(cosmic::iced::widget::responsive(move |b| {
            pad(rows.clone(), (b.width, b.height), window_h, sp)
        }));
    } else {
        col = col.push(pad(rows, (width, keys_h), app.height, sp));
    }
    col.into()
}

pub fn view(app: &App) -> Element<'_, Message> {
    cosmic::iced::widget::responsive(move |b| column_in(app, b.width, b.height)).into()
}

#[cfg(test)]
mod tests {
    use super::lines;

    #[test]
    fn long_binary_breaks_between_groups() {
        assert_eq!(lines("0000 0001 0010 0011", 8), "0000 0001\n0010 0011");
        assert_eq!(lines("0000 0001", 32), "0000 0001");
    }
}
