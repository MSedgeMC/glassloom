// Installed beside both the Metal and Direct3D 11 renderers by scripts/prepare.
// Plan in drawable pixels, independent of the device and its texture API.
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

/// Only plan consecutive glass quads within a single GPUI primitive batch.
/// Limit lookahead and keep the dependency set in a single word.
pub const WINDOW: usize = u32::BITS as usize;

#[derive(Clone, Copy)]
pub struct Lens {
    pub bounds: [f32; 4],
    pub scale: f32,
    pub bend: f32,
    pub frost: f32,
    pub strength: f32,
    pub radius: f32,
    pub flags: u8,
    pub single: bool,
    pub active: bool,
    pub shadow: bool,
}

type Rect = [u32; 4];

#[derive(Clone, Copy, Default)]
struct Footprint {
    copy: Rect,
    read: [f32; 4],
    write: [f32; 4],
}

// Shared wire layout of the portable shader, D3D11 and Metal replay.
impl From<&[f32; 28]> for Lens {
    fn from(p: &[f32; 28]) -> Self {
        Self {
            bounds: [p[0] - p[2], p[1] - p[3], 2. * p[2], 2. * p[3]],
            scale: p[5],
            bend: p[6],
            frost: p[7],
            strength: p[8],
            radius: p[4],
            flags: u8::from(p[19] != 0.) | (u8::from(p[20] != 0.) << 1),
            single: p[15] == 1. && p[13] == 0. && p[16] == 0.,
            active: p[10] == 0. && p[11] == 0.,
            shadow: p[27] != 0.,
        }
    }
}

impl Lens {
    fn footprint(self, viewport: [u32; 2]) -> Footprint {
        let [x, y, w, h] = self.bounds;
        // In glass_fragment a Regular capsule bends inward by at most one
        // radius. Its normal has the sign of the local coordinate on each
        // axis, so no displaced center can cross the opposite edge. Exclude
        // reflections, joins, custom centers and uncapped activation states.
        let inward = self.single
            && self.active
            && self.flags == 0
            && self.strength == 0.5
            && self.bend > 0.
            && self.radius >= 0.5 * w.min(h);
        // quad_vertex expands the raster bounds for the keyline or halo.
        let edge = (self.scale * if self.shadow { 10. } else { 1. }).ceil() + 1.;
        let write = [x - edge, y - edge, x + w + edge, y + h + edge];
        let pad = edge + self.frost.max(4. * self.scale);
        let copy = if self.flags & 3 == 3 {
            // A custom vertical button transposes its contrast probes.
            [0, 0, viewport[0], viewport[1]]
        } else if inward {
            let (left, width) = axis(viewport[0], x, w, pad);
            let (top, height) = axis(viewport[1], y, h, pad);
            [left, top, width, height]
        } else {
            region(viewport, self.bounds, self.scale, self.bend, self.frost)
        };
        let [left, top, width, height] = copy;
        let mut read = [
            left as f32,
            top as f32,
            (left + width) as f32,
            (top + height) as f32,
        ];
        // At 1080p the final mip halves 135 rows to 67. Copy that axis
        // intact for exact UVs, but only nearby rows can feed a lookup.
        // Allow three texels for downsampling and linear filtering at the
        // coarsest sampled level. A 1x Regular lens stops at level 3, since
        // the area taps use log2(frost) and its detail sample uses LOD 0.5.
        if inward {
            let block = if self.frost <= 8. { 8 } else { ALIGN };
            for i in 0..2 {
                if viewport[i] >= 16 * block && viewport[i] % block == block / 2 {
                    let reach = pad + 3. * block as f32;
                    read[i] = self.bounds[i] - reach;
                    read[i + 2] = self.bounds[i] + self.bounds[i + 2] + reach;
                }
            }
        }
        Footprint { copy, read, write }
    }
}

fn intersects(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

fn union(a: Rect, b: Rect) -> Rect {
    let x = a[0].min(b[0]);
    let y = a[1].min(b[1]);
    [
        x,
        y,
        (a[0] + a[2]).max(b[0] + b[2]) - x,
        (a[1] + a[3]).max(b[1] + b[3]) - y,
    ]
}

fn area(rect: Rect) -> u64 {
    u64::from(rect[2]) * u64::from(rect[3])
}

pub struct Pass {
    pub copy: Rect,
    pub mask: u32,
}

impl Pass {
    pub fn indices(&self) -> impl Iterator<Item = usize> {
        let mut mask = self.mask;
        std::iter::from_fn(move || {
            if mask == 0 {
                return None;
            }
            let i = mask.trailing_zeros();
            mask &= mask - 1;
            Some(i as usize)
        })
    }
}

/// Schedule only lenses independent of every earlier, still pending lens.
/// A later write must not change an earlier read, even when the earlier
/// lens could not fit this pass. A pass never copies more than separate draws.
pub fn plan(viewport: [u32; 2], lenses: impl Iterator<Item = Lens>) -> impl Iterator<Item = Pass> {
    let mut inputs = [Footprint::default(); WINDOW];
    let mut len = 0;
    for lens in lenses {
        inputs[len] = lens.footprint(viewport);
        len += 1;
    }
    let mut blocked = [0_u32; WINDOW];
    for (i, next) in inputs[..len].iter().enumerate() {
        for (j, prev) in inputs[..i].iter().enumerate() {
            if intersects(next.read, prev.write)
                || intersects(prev.read, next.write)
                || intersects(next.write, prev.write)
            {
                blocked[i] |= 1 << j;
            }
        }
    }
    let mut pending = ((1_u64 << len) - 1) as u32;
    std::iter::from_fn(move || {
        if pending == 0 {
            return None;
        }
        let first = pending.trailing_zeros() as usize;
        let mut pass = Pass {
            copy: inputs[first].copy,
            mask: 1 << first,
        };
        for (i, input) in inputs[..len].iter().enumerate().skip(first + 1) {
            if pending & (1 << i) == 0 || blocked[i] & pending != 0 {
                continue;
            }
            let combined = union(pass.copy, input.copy);
            if area(combined) <= area(pass.copy) + area(input.copy) {
                pass.copy = combined;
                pass.mask |= 1 << i;
            }
        }
        pending &= !pass.mask;
        Some(pass)
    })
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

    fn circle(x: f32, y: f32) -> Lens {
        Lens {
            bounds: [x, y, 96., 96.],
            scale: 2.,
            bend: 90.,
            frost: 16.,
            strength: 0.5,
            radius: 48.,
            flags: 0,
            single: true,
            active: true,
            shadow: false,
        }
    }

    #[test]
    fn frame_study_keeps_neighbors_in_order_and_shares_across_rows() {
        for viewport in [[1920, 1080], [3840, 2160]] {
            let grid = (0..24).map(|i| {
                circle(
                    viewport[0] as f32 / 2. - 440. + (i % 8) as f32 * 112.,
                    viewport[1] as f32 / 2. - 216. + (i / 8) as f32 * 168.,
                )
            });
            let passes: Vec<_> = plan(viewport, grid).collect();
            assert_eq!(passes.len(), 8);
            for (col, pass) in passes.iter().enumerate() {
                assert_eq!(pass.indices().collect::<Vec<_>>(), [col, col + 8, col + 16]);
            }
        }
    }

    #[test]
    fn cannot_overtake_a_pending_reflection_or_shadow() {
        let viewport = [1920, 1080];
        let a = circle(400., 100.);
        let b = circle(400., 268.);
        let mut reflective = b;
        reflective.flags = 2;
        let shadow = Lens {
            shadow: true,
            single: false,
            ..b
        };
        for barrier in [
            reflective,
            shadow,
            Lens { active: false, ..b },
            Lens { bend: -40., ..b },
        ] {
            // Only the first and third circles can share, but the second
            // must sample the first and be sampled by the third.
            for run in [[a, barrier, b], [b, barrier, a]] {
                let masks: Vec<_> = plan(viewport, run.into_iter()).map(|p| p.mask).collect();
                assert_eq!(masks, [1, 2, 4]);
            }
        }
        // No shortcut when both axes have fractional mip phase.
        assert_eq!(plan([1919, 1079], [a, b].into_iter()).count(), 2);
    }

    #[test]
    fn full_window_keeps_every_draw_once_and_bounds_the_copy_cost() {
        let viewport = [3840, 2160];
        let inputs = std::array::from_fn::<_, WINDOW, _>(|i| {
            let mut lens = circle((i % 4) as f32 * 640. + 16.5, (i / 4) as f32 * 176. + 32.25);
            if i % 7 == 0 {
                lens.flags = 2;
            }
            lens
        });
        let mut drawn = 0;
        for pass in plan(viewport, inputs.into_iter()) {
            assert_eq!(pass.mask & drawn, 0);
            drawn |= pass.mask;
            let mut cost = 0;
            for i in pass.indices() {
                let copy = inputs[i].footprint(viewport).copy;
                assert_eq!(union(pass.copy, copy), pass.copy);
                cost += area(copy);
            }
            assert!(area(pass.copy) <= cost);
        }
        assert_eq!(drawn, u32::MAX);
    }
}
