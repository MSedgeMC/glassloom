// Installed beside the Metal renderer by scripts/prepare. Keep the calculation
// independent of the device so the native replay uses the same source rectangle.
const ALIGN: u32 = 1 << 4; // GPUI samples levels 0 through 4.
const BUCKET: u32 = 64;

fn axis(extent: u32, start: f32, length: f32, pad: f32) -> (u32, u32) {
    // Odd dimensions change the normalized texel centers at coarse levels.
    // Keep that axis intact, even if the other axis can be cropped.
    if extent % ALIGN != 0 || !start.is_finite() || !(length > 0.) {
        return (0, extent);
    }
    // Include both neighbors of every bilinear tap at the coarsest level.
    // Reserve one extra block so fractional motion can't resize the texture.
    let margin = pad + ALIGN as f32;
    let needed = length + 2. * margin + ALIGN as f32;
    if !needed.is_finite() || needed >= extent as f32 {
        return (0, extent);
    }
    let size = ((needed.ceil() as u32).div_ceil(BUCKET) * BUCKET).min(extent);
    let origin = ((start - margin) as u32 / ALIGN * ALIGN).min(extent - size);
    (origin, size)
}

/// Return the origin and size of a mip-aligned snapshot in device pixels.
pub fn region(viewport: [u32; 2], bounds: [f32; 4], scale: f32, bend: f32, frost: f32) -> [u32; 4] {
    // Bound the whole lens, including any clipped-off portions. The button
    // samples its center and arms, and its outward reflection is capped at
    // bend. Minifying rays can pass half a pixel beyond a 1 px half-size.
    let reach = if bend < 0. { -1.5 * bend } else { bend };
    // Groups use 1.5 times the frost. The local contrast filter reaches 4 pt.
    // The 10 pt exterior shadow uses no backdrop tap beyond this padding.
    let pad = (1. + reach + (1.5 * frost).max(4. * scale)).max(10. * scale);
    let [left, top, width, height] = bounds;
    let (x, w) = axis(viewport[0], left, width, pad);
    let (y, h) = axis(viewport[1], top, height, pad);
    [x, y, w, h]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_region_covers_all_taps_and_preserves_mip_phase() {
        for extent in [1, 17, 640, 1080, 1920, 3840] {
            for pad in [1., 13.25, 115., 275.5] {
                let len = 95.5;
                let width = axis(extent, 0., len, pad).1;
                for step in -95..=extent as i32 {
                    let left = step as f32 + 0.25;
                    let (start, size) = axis(extent, left, len, pad);
                    assert_eq!(size, width);
                    assert!(start + size <= extent);
                    if extent % ALIGN != 0 {
                        assert_eq!((start, size), (0, extent));
                    } else {
                        assert_eq!((start | size) % ALIGN, 0);
                    }
                    assert!(start == 0 || start as f32 <= left - pad - 16.);
                    assert!(
                        start + size == extent || (start + size) as f32 >= left + len + pad + 16.
                    );
                }
            }
        }
    }
}
