//! Antialiased Segoe UI Bold numbers, fitted proportionally to each tray slot.

pub const SIZE: u32 = 32;
const MASK_SIZE: usize = (SIZE * SIZE) as usize;
// 0..=100 followed by --. Regenerate with scripts/generate-tray-font.py.
const MASKS: &[u8; MASK_SIZE * 102] = include_bytes!("../icons/tray-percent-alpha.bin");
const BACKGROUND: [u8; 3] = [15, 23, 42];
const PRIMARY: [u8; 3] = [125, 211, 252];
const SECONDARY: [u8; 3] = [110, 231, 183];
const UNKNOWN: [u8; 3] = [148, 163, 184];

#[derive(Clone, Copy)]
pub enum QuotaWindow {
    FiveHours,
    SevenDays,
}

impl QuotaWindow {
    pub fn label(self) -> &'static str {
        match self {
            Self::FiveHours => "5h",
            Self::SevenDays => "7d",
        }
    }
}

fn mask_index(value: Option<f64>) -> usize {
    value
        .filter(|value| value.is_finite())
        .map(|value| value.clamp(0.0, 100.0).round() as usize)
        .unwrap_or(101)
}

pub fn render(value: Option<f64>, window: QuotaWindow) -> Vec<u8> {
    let index = mask_index(value);
    let color = if index == 101 {
        UNKNOWN
    } else {
        match window {
            QuotaWindow::FiveHours => PRIMARY,
            QuotaWindow::SevenDays => SECONDARY,
        }
    };
    let mut pixels = Vec::with_capacity(MASK_SIZE * 4);
    for &coverage in &MASKS[index * MASK_SIZE..(index + 1) * MASK_SIZE] {
        let alpha = u32::from(coverage);
        for channel in 0..3 {
            pixels.push(
                ((u32::from(color[channel]) * alpha
                    + u32::from(BACKGROUND[channel]) * (255 - alpha)
                    + 127)
                    / 255) as u8,
            );
        }
        pixels.push(255);
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentages_are_bounded_and_missing_values_are_not_zero() {
        for value in [None, Some(f64::NAN), Some(f64::INFINITY)] {
            assert_eq!(mask_index(value), 101);
        }
        assert_eq!(mask_index(Some(0.0)), 0);
        assert_eq!(mask_index(Some(-10.0)), 0);
        assert_eq!(mask_index(Some(75.6)), 76);
        assert_eq!(mask_index(Some(100.0)), 100);
        assert_eq!(mask_index(Some(120.0)), 100);
    }

    #[test]
    fn every_label_has_visible_antialiased_ink_within_the_icon() {
        for (index, mask) in MASKS.chunks_exact(MASK_SIZE).enumerate() {
            assert!(mask.iter().any(|&v| v > 200), "empty label {index}");
            assert!(
                mask.iter().any(|&v| v > 0 && v < 255),
                "aliased label {index}"
            );
            // Tiny Lanczos ringing is allowed, but actual strokes must not be clipped.
            for position in 0..SIZE as usize {
                assert!(mask[position] < 32, "top clipped: {index}");
                assert!(
                    mask[MASK_SIZE - SIZE as usize + position] < 32,
                    "bottom clipped: {index}"
                );
                assert!(mask[position * SIZE as usize] < 32, "left clipped: {index}");
                assert!(
                    mask[(position + 1) * SIZE as usize - 1] < 32,
                    "right clipped: {index}"
                );
            }
        }
    }

    #[test]
    fn window_colors_and_unknown_values_are_distinct() {
        let primary = render(Some(75.0), QuotaWindow::FiveHours);
        let secondary = render(Some(75.0), QuotaWindow::SevenDays);
        assert_ne!(primary, secondary);
        assert_eq!(primary.len(), MASK_SIZE * 4);
        assert_ne!(
            render(None, QuotaWindow::FiveHours),
            render(Some(0.0), QuotaWindow::FiveHours)
        );
    }
}
