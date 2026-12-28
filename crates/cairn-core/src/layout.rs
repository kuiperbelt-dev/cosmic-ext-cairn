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

    #[test]
    fn the_keypad_stays_inside_the_room_at_any_size() {
        for room in [5.0, 200.0, 362.0, 580.0, 1800.0] {
            let s = keypad_size(room, room, 6, 4, 12.0, MAX_ASPECT);
            assert!(s.key_w >= 0.0 && s.key_h >= 0.0, "{room}: {s:?}");
            assert!(
                s.width <= room + 0.01 && s.height <= room + 0.01 || room < 100.0,
                "{room}: {s:?}"
            );
        }
    }
}
