//! The notepad: an editor with each line's result at the right.

use std::ops::Range;
use std::sync::Arc;

use cairn_core::SpanKind;
use cairn_core::fit::{Form, Widths, compact_number, result_column, short_date};
use cosmic::iced::advanced::text::{Highlighter, highlighter::Format};
use cosmic::iced::font::{Style, Weight};
use cosmic::iced::widget::text::{LineHeight, Wrapping};
use cosmic::iced::widget::text_editor::{self, Status};
use cosmic::iced::{Alignment, Font, Length, Pixels};
use cosmic::widget::{self, column, container, mouse_area, row, text};
use cosmic::{Element, Theme, theme};

use crate::app::{App, Message};
use crate::toastview::{self, Spot};
use crate::{fl, measure, sheetview};

/// The height of one line: the body text preset's line height, so the editor and the results stay level.
pub const LINE_H: f32 = 21.0;
/// The narrowest window that shows the list of sheets beside the text.
const SHEETS_W: f32 = 700.0;

type LineSpans = Vec<(Range<usize>, SpanKind)>;

/// The colors of every line, handed to the editor's highlighter.
#[derive(Clone, Default)]
pub struct Spans {
    version: u64,
    rows: Arc<Vec<LineSpans>>,
}

impl Spans {
    pub fn new(version: u64, rows: Vec<LineSpans>) -> Spans {
        Spans {
            version,
            rows: Arc::new(rows),
        }
    }
}

impl PartialEq for Spans {
    fn eq(&self, other: &Self) -> bool {
        self.version == other.version
    }
}

pub struct PadHighlighter {
    spans: Spans,
    current: usize,
}

impl Highlighter for PadHighlighter {
    type Settings = Spans;
    type Highlight = SpanKind;
    type Iterator<'a> = std::vec::IntoIter<(Range<usize>, SpanKind)>;

    fn new(settings: &Spans) -> Self {
        PadHighlighter {
            spans: settings.clone(),
            current: 0,
        }
    }

    fn update(&mut self, settings: &Spans) {
        self.spans = settings.clone();
    }

    fn change_line(&mut self, line: usize) {
        self.current = self.current.min(line);
    }

    fn highlight_line(&mut self, _line: &str) -> Self::Iterator<'_> {
        let spans = self
            .spans
            .rows
            .get(self.current)
            .cloned()
            .unwrap_or_default();
        self.current += 1;
        spans.into_iter()
    }

    fn current_line(&self) -> usize {
        self.current
    }
}

fn font(weight: Weight, style: Style) -> Font {
    Font {
        weight,
        style,
        ..cosmic::font::default()
    }
}

fn format(kind: &SpanKind, theme: &Theme) -> Format<Font> {
    let c = theme.cosmic();
    let dim = Some(c.palette.neutral_8.into());
    let accent = Some(c.accent_text_color().into());
    match kind {
        SpanKind::Normal => Format {
            color: None,
            font: None,
        },
        SpanKind::Dim => Format {
            color: dim,
            font: None,
        },
        SpanKind::Name => Format {
            color: accent,
            font: None,
        },
        SpanKind::Heading => Format {
            color: None,
            font: Some(font(Weight::Bold, Style::Normal)),
        },
        SpanKind::Comment => Format {
            color: dim,
            font: Some(font(Weight::Normal, Style::Italic)),
        },
    }
}

/// No box around the text: the card is the page.
fn editor_style(t: &Theme, _: Status) -> text_editor::Style {
    let c = t.cosmic();
    let mut selection: cosmic::iced::Color = c.accent.base.into();
    selection.a = 0.4;
    text_editor::Style {
        background: cosmic::iced::Background::Color(cosmic::iced::Color::TRANSPARENT),
        border: cosmic::iced::Border::default(),
        placeholder: c.palette.neutral_8.into(),
        value: c.on_bg_color().into(),
        selection,
    }
}

/// A line's result as the column shows it.
struct Shown {
    text: String,
    form: Form,
}

/// The width of the results column in `shared`, the room it shares with the text, and each line's result.
fn results_of(app: &App, shared: f32) -> (f32, Vec<Option<Shown>>) {
    let decimal = app.locale.decimal;
    let group = app.locale.group;
    let forms: Vec<_> = app
        .sheet
        .rows()
        .iter()
        .map(|r| {
            let full = r.result.clone()?;
            let font = if r.is_total {
                cosmic::font::bold()
            } else {
                cosmic::font::default()
            };
            let short = short_date(&full);
            let compact = compact_number(&full, decimal, group);
            let w = |s: &str| measure::width(s, measure::BODY, font);
            let widths = Widths {
                full: w(&full),
                short_date: short.as_deref().map(w),
                compact: compact.as_deref().map(w),
            };
            Some((full, short, compact, widths))
        })
        .collect();
    let widths: Vec<Widths> = forms.iter().flatten().map(|f| f.3).collect();
    let (column, chosen) = result_column(shared, &widths);
    let mut chosen = chosen.into_iter();
    let shown = forms
        .into_iter()
        .map(|f| {
            let (full, short, compact, _) = f?;
            let form = chosen.next()?;
            let text = match form {
                Form::Full => Some(full),
                Form::ShortDate => short,
                Form::Compact => compact,
            }?;
            Some(Shown { text, form })
        })
        .collect();
    (column, shown)
}

/// The font a line is mostly drawn in, which decides where it wraps.
fn line_font(app: &App, line: usize) -> Font {
    let kind = app
        .sheet
        .rows()
        .get(line)
        .and_then(|r| r.spans.first())
        .map(|s| s.1);
    match kind {
        Some(SpanKind::Heading) => font(Weight::Bold, Style::Normal),
        Some(SpanKind::Comment) => font(Weight::Normal, Style::Italic),
        _ => cosmic::font::default(),
    }
}

/// How many rows each line of the text takes in an editor `width` wide.
fn line_rows(app: &App, width: f32) -> Vec<usize> {
    (0..app.content.line_count().max(1))
        .map(|i| {
            app.content.line(i).map_or(1, |l| {
                measure::lines(&l.text, measure::BODY, line_font(app, i), width)
            })
        })
        .collect()
}

/// The row of the sheet the cursor is on, counting wrapped rows, from zero.
pub fn cursor_row(app: &App) -> usize {
    let at = app.content.cursor().position;
    let width = app.pad_widths.get().1;
    let above: usize = line_rows(app, width).iter().take(at.line).sum();
    let typed = app.content.line(at.line).map_or(0, |l| {
        let head = l.text.get(..at.column).unwrap_or(&l.text);
        measure::lines(head, measure::BODY, line_font(app, at.line), width) - 1
    });
    above + typed
}

pub fn view(app: &App) -> Element<'_, Message> {
    let sp = theme::spacing();
    let page = widget::responsive(move |size| {
        let sp = theme::spacing();
        // The row's right padding, the two gaps and the divider.
        let shared = (size.width - f32::from(sp.space_s) * 3.0 - 1.0).max(1.0);
        let (column_w, results_shown) = results_of(app, shared);
        let editor_w = (shared - column_w).max(1.0);
        app.pad_widths.set((shared, editor_w));
        let line_rows = line_rows(app, editor_w);
        let total: usize = line_rows.iter().sum();
        let content_h = (total as f32 + 1.0) * LINE_H;
        let h = content_h.max(size.height - f32::from(sp.space_s) * 2.0);
        let editor = text_editor::TextEditor::new(&app.content)
            .id(app.pad_id.clone())
            .placeholder(fl!("pad-placeholder"))
            .on_action(Message::Pad)
            .wrapping(Wrapping::WordOrGlyph)
            .line_height(LineHeight::Absolute(Pixels(LINE_H)))
            .padding(0)
            .highlight_with::<PadHighlighter>(app.spans.clone(), format)
            .style(editor_style)
            .height(Length::Fixed(h));
        let mut results = column::with_capacity(line_rows.len()).width(Length::Fill);
        for (i, rows) in line_rows.iter().enumerate() {
            let row = app.sheet.rows().get(i);
            let cell: Element<'_, Message> = match results_shown.get(i).and_then(Option::as_ref) {
                Some(shown) => {
                    let t = text::body(shown.text.clone())
                        .wrapping(Wrapping::WordOrGlyph)
                        .width(Length::Fill)
                        .align_x(cosmic::iced::advanced::text::Alignment::Right);
                    let t = if row.is_some_and(|r| r.is_total) {
                        t.font(cosmic::font::bold()).class(theme::Text::Default)
                    } else {
                        t.class(theme::Text::Accent)
                    };
                    mouse_area(t).on_press(Message::CopyLine(i)).into()
                }
                None => widget::Space::new().into(),
            };
            // As tall as the line beside it.
            results = results.push(
                container(cell)
                    .height(Length::Fixed(*rows as f32 * LINE_H))
                    .width(Length::Fill),
            );
        }
        // Room at the right for the scroll bar, which would cover the ends of the results.
        let line = row::with_capacity(3)
            .padding([0, sp.space_s, 0, 0])
            .spacing(sp.space_s)
            .push(container(editor).width(Length::Fixed(editor_w)))
            .push(widget::divider::vertical::default().height(Length::Fixed(h)))
            .push(
                container(results)
                    .width(Length::Fixed(column_w))
                    .height(Length::Fixed(h)),
            );
        let text = widget::scrollable(line)
            .id(app.scroll_id.clone())
            .on_scroll(Message::PadScrolled)
            .height(Length::Fill);
        // The line being typed stays clear of the toast.
        let cursor_y = cursor_row(app) as f32 * LINE_H - app.pad_view.0;
        let end = toastview::away_from(cursor_y, size.height);
        toastview::over(app, Spot::Readout, end, text)
    });
    let rows = app.sheet.rows();
    let cursor = app.content.cursor().position.line;
    let note = match rows.get(cursor).and_then(|r| r.error.clone()) {
        Some(e) => e,
        None if rows.get(cursor).is_some_and(|r| r.rates_date.is_some()) => fl!(
            "rates-from",
            date = rows[cursor].rates_date.clone().unwrap_or_default()
        ),
        None => app.pad_status().unwrap_or_else(|| {
            let saved = if app.pad_saved() {
                fl!("pad-saved")
            } else {
                String::new()
            };
            format!(
                "{} {}",
                fl!("pad-lines", count = (rows.len() as i64)),
                saved
            )
            .trim()
            .to_string()
        }),
    };
    // A narrow window has no room for the list of sheets, which opens as a drawer instead.
    let listed = app.width >= SHEETS_W;
    let mut foot = row::with_capacity(2)
        .spacing(sp.space_xs)
        .align_y(Alignment::Center);
    if !listed {
        foot = foot.push(app.sheets_drawer_button());
    }
    foot = foot.push(text::caption(note).width(Length::Fill));
    // A result too long for its column is written out in full under the sheet while the cursor is on its line.
    let whole = results_of(app, app.pad_widths.get().0)
        .1
        .get(cursor)
        .and_then(Option::as_ref)
        .filter(|r| r.form == Form::Compact)
        .and_then(|_| rows.get(cursor)?.result.clone());
    let mut under = column::with_capacity(2).spacing(sp.space_xxxs);
    if let Some(r) = whole {
        under = under.push(
            text::body(r)
                .class(theme::Text::Accent)
                .wrapping(Wrapping::WordOrGlyph)
                .width(Length::Fill)
                .align_x(cosmic::iced::advanced::text::Alignment::Right),
        );
    }
    under = under.push(foot);
    let main = container(
        column::with_capacity(2)
            .spacing(sp.space_xs)
            .push(
                container(page)
                    .padding(sp.space_s)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .class(theme::Container::Card),
            )
            .push(under),
    )
    .width(Length::Fill);
    let mut line = row::with_capacity(2).spacing(sp.space_s);
    if listed {
        line = line.push(sheetview::view(app, false));
    }
    container(line.push(main))
        .padding([0, sp.space_s, sp.space_xs, sp.space_s])
        .into()
}
