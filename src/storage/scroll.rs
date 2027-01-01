//! Join vertically scrolled captures only when the overlap is unambiguous.
//! Match the raw pixels too. A fingerprint alone must never discard user content.
use crate::domain::Code;
use image::RgbaImage;

const MAX_PIXELS: u64 = 32_000_000;
const MIN_ROWS: usize = 16;

fn rows(image: &RgbaImage) -> impl DoubleEndedIterator<Item = &[u8]> + ExactSizeIterator {
    image.as_raw().chunks_exact(image.width() as usize * 4)
}

fn overlap(top: &RgbaImage, next: &RgbaImage) -> Result<usize, Code> {
    if top.width() == 0 || top.width() != next.width() || next.height() < MIN_ROWS as u32 {
        return Err(Code::InvalidSelection);
    }
    // Prefix function for the rows of the next viewport. Linear even for blank pages.
    let pattern: Vec<_> = rows(next).collect();
    let mut prefix = vec![0; pattern.len()];
    let advance = |mut n: usize, row: &[u8], prefix: &[usize]| {
        while n > 0 && (n == pattern.len() || pattern[n] != row) {
            n = prefix[n - 1];
        }
        n + usize::from(pattern[n] == row)
    };
    for i in 1..pattern.len() {
        prefix[i] = advance(prefix[i - 1], pattern[i], &prefix);
    }
    let mut count = 0;
    for row in rows(top).skip((top.height() as usize).saturating_sub(pattern.len())) {
        count = advance(count, row, &prefix);
    }
    if count < MIN_ROWS
        || count == pattern.len()
        || prefix[count - 1] >= MIN_ROWS
        || pattern[..count].iter().all(|row| *row == pattern[0])
    {
        return Err(Code::InvalidSelection);
    }
    Ok(count)
}

pub(crate) fn join(top: RgbaImage, next: RgbaImage) -> Result<RgbaImage, Code> {
    let count = overlap(&top, &next)?;
    let height = top
        .height()
        .checked_add(next.height() - count as u32)
        .ok_or(Code::InvalidSelection)?;
    let width = top.width();
    if u64::from(width) * u64::from(height) > MAX_PIXELS || height > 32_768 {
        return Err(Code::InvalidSelection);
    }
    let tail = &next.as_raw()[count * width as usize * 4..];
    let mut pixels = top.into_raw();
    pixels
        .try_reserve_exact(tail.len())
        .map_err(|_| Code::StorageFailed)?;
    pixels.extend_from_slice(tail);
    RgbaImage::from_raw(width, height, pixels).ok_or(Code::StorageFailed)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn viewport(first: u32) -> RgbaImage {
        RgbaImage::from_fn(37, 64, |x, y| image::Rgba([x as u8, (first + y) as u8, 3, 255]))
    }

    #[test]
    fn exact_overlap_preserves_every_row_once() {
        let joined = join(join(viewport(0), viewport(42)).unwrap(), viewport(78)).unwrap();
        assert_eq!(joined.dimensions(), (37, 142));
        for (x, y, pixel) in joined.enumerate_pixels() {
            assert_eq!(pixel.0, [x as u8, y as u8, 3, 255]);
        }
    }

    #[test]
    fn refuses_duplicates_wrong_order_short_and_ambiguous_matches() {
        for pair in [(0, 0), (1, 0), (0, 54), (0, 65)] {
            assert!(join(viewport(pair.0), viewport(pair.1)).is_err());
        }
        let mut a = viewport(0);
        let mut b = viewport(0);
        for y in 0..30 {
            for x in 0..37 {
                a.put_pixel(x, 34 + y, image::Rgba([0; 4]));
                b.put_pixel(x, y, image::Rgba([0; 4]));
            }
        }
        assert!(join(a, b).is_err());
    }
}
