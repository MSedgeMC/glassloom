// Feed production planning the same lens records as MetalReplay.m.
#[path = "../../.deps/gpui/src/platform/mac/glass_region.rs"]
mod glass_region;

fn lens(p: &[f32; 28]) -> glass_region::Lens {
    glass_region::Lens {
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

// Previous implementation, used for the single-copy-per-quad control.
#[unsafe(no_mangle)]
pub extern "C" fn plan_region(w: u32, h: u32, p: &[f32; 28], result: &mut [u32; 4]) {
    let q = lens(p);
    *result = if q.flags & 3 == 3 {
        [0, 0, w, h]
    } else {
        glass_region::region([w, h], q.bounds, q.scale, q.bend, q.frost)
    };
}

/// # Safety
/// Supply count packed lens records and space for count output records.
/// Each record gives the original lens index, pass size and shared rectangle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plan_passes(
    w: u32,
    h: u32,
    input: *const [f32; 28],
    count: usize,
    output: *mut [u32; 6],
) {
    let lenses = unsafe { std::slice::from_raw_parts(input, count) };
    let mut rows = unsafe { std::slice::from_raw_parts_mut(output, count) }.iter_mut();
    for (window, chunk) in lenses.chunks(glass_region::WINDOW).enumerate() {
        for pass in glass_region::plan([w, h], chunk.iter().map(lens)) {
            let [x, y, width, height] = pass.copy;
            for i in pass.indices() {
                let index = (window * glass_region::WINDOW + i) as u32;
                *rows.next().unwrap() = [index, pass.mask.count_ones(), x, y, width, height];
            }
        }
    }
}
