//! How big the keypad is for the room it is given.

/// Widest a key may be in a tall window, as a multiple of its height, once it is wider than `WIDE_KEY_W`.
pub const MAX_ASPECT: f32 = 1.5;
/// The same in a short window, where height is what keys lack.
pub const SHORT_ASPECT: f32 = 2.0;
/// Window heights up to the first are short, from the second tall; the widest key eases from one to the other.
pub const SHORT_WINDOW: f32 = 500.0;
pub const TALL_WINDOW: f32 = 600.0;
/// Narrowest a key may be, as a multiple of its height.
pub const MIN_ASPECT: f32 = 1.0;

/// A key this narrow or narrower is never too wide: where height is short, keys take the width there is.
pub const WIDE_KEY_W: f32 = 60.0;
/// The smallest gap between keys, where the theme's would take too much of a short keypad.
pub const MIN_GAP: f32 = 4.0;
/// The key height the rest of the window gives way for.
pub const COMFORT_KEY_H: f32 = 40.0;
/// The shortest keys the programmer's bits may leave under them.
pub const BITS_KEY_H: f32 = 30.0;

/// The size of one grid cell and of the whole keypad, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeypadSize {
    pub key_w: f32,
    pub key_h: f32,
    pub width: f32,
    pub height: f32,
    pub gap: f32,
}

/// The gap between keys in `avail_h` of height: the theme's `gap`, or a quarter of a row where that is less.
pub fn key_gap(avail_h: f32, rows: usize, gap: f32) -> f32 {
    (avail_h / (rows.max(1) as f32 * 4.0)).clamp(MIN_GAP.min(gap), gap)
}

/// The widest a key may be, as a multiple of its height, in a window `window_h` tall.
pub fn widest_aspect(window_h: f32) -> f32 {
    let tall = ((window_h - SHORT_WINDOW) / (TALL_WINDOW - SHORT_WINDOW)).clamp(0.0, 1.0);
    SHORT_ASPECT + (MAX_ASPECT - SHORT_ASPECT) * tall
}

/// The keypad that fits `avail_w` x `avail_h` with `cols` grid columns and `rows` rows, `gap` apart at most.
/// Keys are never taller than wide, and no wider than `aspect` times their height or `WIDE_KEY_W`, whichever
/// is more: past that the keypad stops growing and leaves the rest unused. A key never gets a negative size.
pub fn keypad_size(
    avail_w: f32,
    avail_h: f32,
    rows: usize,
    cols: usize,
    gap: f32,
    aspect: f32,
) -> KeypadSize {
    let (r, c) = (rows.max(1) as f32, cols.max(1) as f32);
    // Columns under 64 wide take a narrower gap too, so the keys keep the width.
    let narrow = MIN_GAP.min(gap) + (avail_w / c - 40.0).max(0.0) / 2.0;
    let gap = key_gap(avail_h, rows, gap).min(narrow);
    let fit_w = ((avail_w - gap * (c - 1.0)) / c).max(0.0);
    let fit_h = ((avail_h - gap * (r - 1.0)) / r).max(0.0);
    let widest = if fit_h > 0.0 {
        (fit_h * aspect).max(WIDE_KEY_W)
    } else {
        0.0
    };
    let key_w = fit_w.min(widest);
    let key_h = fit_h.min(key_w / MIN_ASPECT);
    KeypadSize {
        key_w,
        key_h,
        width: key_w * c + gap * (c - 1.0),
        height: key_h * r + gap * (r - 1.0),
        gap,
    }
}

/// The height a keypad of `rows` rows needs for keys `key_h` tall.
fn pad_height(key_h: f32, rows: usize, gap: f32) -> f32 {
    let r = rows.max(1) as f32;
    // The gap `key_gap` gives the height this comes to.
    let gap = (r * key_h / (3.0 * r + 1.0)).clamp(MIN_GAP.min(gap), gap);
    key_h * r + gap * (r - 1.0)
}

/// The height a keypad of `rows` rows needs for keys of `COMFORT_KEY_H`.
pub fn comfort_height(rows: usize, gap: f32) -> f32 {
    pad_height(COMFORT_KEY_H, rows, gap)
}

/// The height for what is above the keys, out of `room`. It is `compact` while the keys are short of
/// `COMFORT_KEY_H`, then grows up to `full`, and the keys have the rest: neither shrinks as the window grows.
pub fn top_height(room: f32, compact: f32, full: f32, rows: usize, gap: f32) -> f32 {
    (room - comfort_height(rows, gap)).clamp(compact.min(full), full)
}

/// Whether keys of `BITS_KEY_H` still fit in `avail_h`, so the programmer's bits may sit above them.
pub fn bits_fit(avail_h: f32, rows: usize, gap: f32) -> bool {
    avail_h >= pad_height(BITS_KEY_H, rows, gap)
}

/// Corner radius for a key: the theme's medium radius, but never more than a quarter of the key height, so a key
/// stays a rounded rectangle even where the theme asks for fully round corners.
pub fn key_radius(theme_radius: f32, key_h: f32) -> f32 {
    theme_radius.min(key_h / 4.0).max(0.0)
}

/// Line height of the caption text the corner hint uses.
pub const HINT_LINE: f32 = 16.0;
/// Line height of the key label (title 4 preset).
pub const LABEL_LINE: f32 = 28.0;
/// Average width of one hint character at the caption size.
pub const HINT_CHAR_W: f32 = 7.0;

/// Whether a key has room for its corner hint above its label: the label is centered in the key, so the hint line and
/// the `pad` over it must fit in half of what the label line leaves; and the hint, inset from the right edge by `radius + pad`, fits the width.
pub fn hint_fits(key_w: f32, key_h: f32, hint_chars: usize, radius: f32, pad: f32) -> bool {
    let tall = (key_h - LABEL_LINE) / 2.0 >= HINT_LINE + pad;
    let wide = key_w >= hint_chars as f32 * HINT_CHAR_W + radius + 2.0 * pad;
    tall && wide
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn a_small_window_shrinks_the_keys_and_keeps_them_square_or_wider() {
        // 4x6, gap 4: fit 100 x 58 is too wide, so width is capped at 58 * 1.5 = 87.
        let s = keypad_size(412.0, 362.0, 6, 4, 4.0, MAX_ASPECT);
        assert!(close(s.key_h, 57.0), "{s:?}");
        assert!(close(s.key_w, 85.5), "{s:?}");
        assert!(close(s.width, 4.0 * 85.5 + 12.0));
        assert!(close(s.height, 362.0));
    }

    #[test]
    fn the_default_window_uses_all_the_room_when_it_is_in_range() {
        // 4x6, gap 4: fit_w = (520 - 12) / 4 = 127, fit_h = (580 - 20) / 6 = 93.33; ratio 1.36 is in range.
        let s = keypad_size(520.0, 580.0, 6, 4, 4.0, MAX_ASPECT);
        assert!(close(s.key_w, 127.0), "{s:?}");
        assert!(close(s.key_h, 560.0 / 6.0), "{s:?}");
        assert!(close(s.width, 520.0));
        assert!(close(s.height, 580.0));
    }

    #[test]
    fn a_wide_window_stops_the_keys_at_the_widest_ratio() {
        // 4x6, gap 4: fit 340.75 x 93.33; width is capped at 93.33 * 1.5 = 140.
        let s = keypad_size(1375.0, 580.0, 6, 4, 4.0, MAX_ASPECT);
        assert!(close(s.key_h, 560.0 / 6.0), "{s:?}");
        assert!(close(s.key_w, 140.0), "{s:?}");
        assert!(close(s.width, 4.0 * 140.0 + 12.0));
        assert!(close(s.height, 580.0));
    }

    #[test]
    fn a_tall_window_stops_the_keys_at_square() {
        // 4x6, gap 4: fit 100 x 300; the height drops to the width.
        let s = keypad_size(412.0, 1820.0, 6, 4, 4.0, MAX_ASPECT);
        assert!(close(s.key_w, 100.0), "{s:?}");
        assert!(close(s.key_h, 100.0), "{s:?}");
        assert!(close(s.height, 6.0 * 100.0 + 20.0));
        assert!(close(s.width, 412.0));
    }

    #[test]
    fn the_scientific_grid_of_nine_columns_follows_the_same_rule() {
        // 9x6, gap 4: fit_w = (1100 - 32) / 9 = 118.67, fit_h = (540 - 20) / 6 = 86.67; ratio 1.37 is in range.
        let s = keypad_size(1100.0, 540.0, 6, 9, 4.0, MAX_ASPECT);
        assert!(close(s.key_w, 1068.0 / 9.0), "{s:?}");
        assert!(close(s.key_h, 520.0 / 6.0), "{s:?}");
        // A 1900 wide window caps the width at 86.67 * 1.5 = 130.
        let s = keypad_size(1900.0, 540.0, 6, 9, 4.0, MAX_ASPECT);
        assert!(close(s.key_w, 130.0), "{s:?}");
        assert!(close(s.width, 9.0 * 130.0 + 32.0));
    }

    #[test]
    fn short_keys_take_the_width_there_is_up_to_the_wide_key() {
        // 4x6, gap 12, 200 high: a row is 200 / 6, so the gap is a quarter, 8.33, and the keys (200 - 41.67) / 6.
        let s = keypad_size(600.0, 200.0, 6, 4, 12.0, MAX_ASPECT);
        assert!(close(s.gap, 25.0 / 3.0), "{s:?}");
        assert!(close(s.key_h, 475.0 / 18.0), "{s:?}");
        // 1.5 times the height is 39.6, under the 60 a key may always be.
        assert!(close(s.key_w, 60.0), "{s:?}");
        // With less width than that, the width there is.
        let s = keypad_size(220.0, 200.0, 6, 4, 12.0, MAX_ASPECT);
        assert!(close(s.key_w, 48.75), "{s:?}");
    }

    #[test]
    fn narrow_columns_take_a_narrower_gap() {
        // Eight columns in 336: a column is 42, so the gap is 4 + 1 and the keys (336 - 35) / 8.
        let s = keypad_size(336.0, 400.0, 5, 8, 12.0, MAX_ASPECT);
        assert!(close(s.gap, 5.0), "{s:?}");
        assert!(close(s.key_w, 37.625), "{s:?}");
    }

    #[test]
    fn the_gap_shrinks_with_the_rows_and_stops() {
        // A row of 600 / 6 = 100 takes the theme's gap.
        assert!(close(key_gap(600.0, 6, 12.0), 12.0));
        // A row of 240 / 6 = 40, a quarter of it.
        assert!(close(key_gap(240.0, 6, 12.0), 10.0));
        assert!(close(key_gap(60.0, 6, 12.0), 4.0));
        // A theme gap under the smallest one is kept.
        assert!(close(key_gap(60.0, 6, 2.0), 2.0));
    }

    #[test]
    fn what_is_above_the_keys_gives_way_until_they_are_comfortable() {
        // Six rows of 40 with the theme's gaps are 300.
        assert!(close(comfort_height(6, 12.0), 300.0));
        // Short: the compact height, whatever is left for the keys.
        assert!(close(top_height(400.0, 150.0, 230.0, 6, 12.0), 150.0));
        // Between: the keys stay at 300 and the top has the rest.
        assert!(close(top_height(480.0, 150.0, 230.0, 6, 12.0), 180.0));
        // Tall: the full height, and the keys grow.
        assert!(close(top_height(700.0, 150.0, 230.0, 6, 12.0), 230.0));
    }

    #[test]
    fn the_keys_never_shrink_as_the_window_grows() {
        let mut last = 0.0;
        for room in 300..900 {
            let room = room as f32;
            let top = top_height(room, 150.0, 230.0, 6, 12.0);
            let s = keypad_size(400.0, room - top, 6, 4, 12.0, MAX_ASPECT);
            assert!(s.key_h + 0.001 >= last, "{room}: {s:?} after {last}");
            last = s.key_h;
        }
    }

    #[test]
    fn a_short_window_lets_the_keys_be_wider() {
        assert!(close(widest_aspect(480.0), 2.0));
        assert!(close(widest_aspect(500.0), 2.0));
        assert!(close(widest_aspect(550.0), 1.75));
        assert!(close(widest_aspect(600.0), 1.5));
        assert!(close(widest_aspect(720.0), 1.5));
        // 4x6, 300 high: the gap is 12, the keys 40 high and twice that wide, of the 147 there is.
        let s = keypad_size(624.0, 300.0, 6, 4, 12.0, 2.0);
        assert!(close(s.key_h, 40.0), "{s:?}");
        assert!(close(s.key_w, 80.0), "{s:?}");
    }

    #[test]
    fn the_bits_leave_keys_of_thirty() {
        // Five rows of 30 with gaps of 150 / 16 are 187.5.
        assert!(bits_fit(187.5, 5, 12.0));
        assert!(!bits_fit(187.0, 5, 12.0));
    }

    #[test]
    fn no_room_gives_no_negative_size() {
        let s = keypad_size(5.0, 5.0, 6, 4, 4.0, MAX_ASPECT);
        assert!(s.key_w >= 0.0 && s.key_h >= 0.0 && s.width >= 0.0 && s.height >= 0.0);
    }

    #[test]
    fn a_round_theme_radius_is_capped_at_a_quarter_of_the_key_height() {
        // radius_m 16 on a 40 high key: 40 / 4 = 10.
        assert!(close(key_radius(16.0, 40.0), 10.0));
        // A tall key keeps the theme radius.
        assert!(close(key_radius(16.0, 90.0), 16.0));
        // The square theme's 2 is never raised.
        assert!(close(key_radius(2.0, 90.0), 2.0));
        assert!(close(key_radius(16.0, -5.0), 0.0));
    }

    #[test]
    fn the_hint_needs_a_line_above_the_label_and_room_beside_the_corner() {
        // The label is centered: (68 - 28) / 2 = 20 above it, the hint's 16 and a pad of 4.
        assert!(hint_fits(100.0, 68.0, 3, 8.0, 4.0));
        assert!(!hint_fits(100.0, 67.0, 3, 8.0, 4.0));
        // Width for "Enter" (5 chars): 35 + radius 16 + 8 = 59.
        assert!(hint_fits(59.0, 70.0, 5, 16.0, 4.0));
        assert!(!hint_fits(58.0, 70.0, 5, 16.0, 4.0));
        // A longer hint needs more width.
        assert!(!hint_fits(59.0, 70.0, 6, 16.0, 4.0));
    }
}
