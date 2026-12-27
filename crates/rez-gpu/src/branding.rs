//! Maintainer-requested visible identity. Upstream notices stay unchanged.

pub const WINDOW_TITLE: &str = "GRAND THEFT AUTO 6 - BY REZ";

/// The product name shown to the player (overlay headers, message boxes).
pub const PRODUCT_NAME: &str = "BY REZ 6 PC EDITION";

pub fn window_title_wide() -> &'static [u16] {
    static WORDS: std::sync::OnceLock<Vec<u16>> = std::sync::OnceLock::new();
    WORDS.get_or_init(|| WINDOW_TITLE.encode_utf16().chain([0]).collect())
}

const MARK_SIDE: usize = 64;
const MARK: &[u8; MARK_SIDE * MARK_SIDE * 4] = include_bytes!("../../../launcher/branding/rez-logo.rgba");

/// Composite the launcher mark onto the same opaque RGB canvas as overlay text.
pub(crate) fn paint_mark(pixels: &mut [[u8; 3]], stride: u32, [left, top]: [u32; 2], side: u32) {
    if stride == 0 || side == 0 {
        return;
    }
    let (stride, left, top, side) = (stride as usize, left as usize, top as usize, side as usize);
    let height = pixels.len() / stride;
    for y in 0..side.min(height.saturating_sub(top)) {
        let source_y = ((2 * y + 1) * MARK_SIDE / (2 * side)).min(MARK_SIDE - 1);
        for x in 0..side.min(stride.saturating_sub(left)) {
            let source_x = ((2 * x + 1) * MARK_SIDE / (2 * side)).min(MARK_SIDE - 1);
            let at = (source_y * MARK_SIDE + source_x) * 4;
            let dst = &mut pixels[(top + y) * stride + left + x];
            let alpha = u32::from(MARK[at + 3]);
            for (channel, out) in dst.iter_mut().enumerate() {
                *out = ((u32::from(MARK[at + channel]) * alpha + u32::from(*out) * (255 - alpha) + 127) / 255) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn overlay_mark_preserves_transparent_corners_and_clips_to_canvas() {
        let mut pixels = vec![[8, 6, 16]; 64 * 64];
        super::paint_mark(&mut pixels, 64, [0, 0], 64);
        assert_eq!(pixels[0], [8, 6, 16]);
        assert_ne!(pixels[32 * 64 + 32], [8, 6, 16]);
        super::paint_mark(&mut pixels, 64, [60, 60], 64);
        super::paint_mark(&mut pixels, 64, [80, 80], 64);
    }
}
