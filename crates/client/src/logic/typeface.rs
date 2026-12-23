//! Settings -> Access -> Plain typeface: the engine's built-in smooth font in place of the pixel
//! fonts, engine-free. Every size here is chosen so that text takes the room the pixel font takes,
//! in width and in height: the layouts are made for that.

/// What a piece of text is set in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Cut {
    /// Rows, buttons, numbers: the 5x7 font.
    Regular,
    /// Body text, by Settings -> Access -> Text size: 5x7, 7x10, 9x13.
    Body(u8),
    /// Titles: the 5x7 font at twice its size.
    Title,
    /// Numbers and names over pictures: the bold font with a dark line around it.
    Outlined,
}

/// Size in pixels of the 640x360 canvas, and what is taken off the line above and below (the smooth
/// font leaves far more air around its letters).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Setting {
    pub px: i32,
    pub top: i32,
    pub bottom: i32,
}

pub const fn setting(cut: Cut) -> Setting {
    let (px, top, bottom) = match cut {
        Cut::Regular | Cut::Body(0) => (9, -3, -2),
        Cut::Body(1) => (12, -3, -2),
        Cut::Body(_) => (14, -2, -3),
        Cut::Title => (18, -5, -4),
        Cut::Outlined => (9, -2, -1),
    };
    Setting { px, top, bottom }
}

/// The cut for text that asks for the pixel font at `size` (8 and 10 are the same picture, 16 is
/// twice as large).
pub fn cut_of(size: i32, body: bool, text_size: u8) -> Cut {
    if size >= 14 {
        Cut::Title
    } else if body {
        Cut::Body(text_size)
    } else {
        Cut::Regular
    }
}

/// Smallest window (width, height) with the smooth font: below it a letter has too few pixels.
pub const MIN_WINDOW: (f32, f32) = (1280.0, 720.0);

#[cfg(test)]
mod tests {
    use super::*;

    /// Height of the engine's font at a size (Open Sans: 1.069 em up and 0.293 em down, rounded).
    fn line(s: Setting) -> i32 {
        let em = s.px as f32;
        (em * 1.069).round() as i32 + (em * 0.293).round() as i32 + s.top + s.bottom
    }

    #[test]
    fn lines_are_as_high_as_the_pixel_fonts() {
        for (cut, pixel) in [
            (Cut::Regular, 8),
            (Cut::Body(0), 8),
            (Cut::Body(1), 12),
            (Cut::Body(2), 15),
            (Cut::Title, 16),
            (Cut::Outlined, 10),
        ] {
            let h = line(setting(cut));
            assert!((h - pixel).abs() <= 1, "{cut:?}: {h} for {pixel}");
        }
    }

    #[test]
    fn sizes_go_by_what_the_text_is() {
        assert_eq!(cut_of(8, false, 2), Cut::Regular);
        assert_eq!(cut_of(10, false, 0), Cut::Regular);
        assert_eq!(cut_of(8, true, 2), Cut::Body(2));
        assert_eq!(cut_of(16, true, 1), Cut::Title);
        let px = |n| setting(Cut::Body(n)).px;
        assert!(px(0) < px(1) && px(1) < px(2));
    }
}
