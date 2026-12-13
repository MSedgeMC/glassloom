// Feed the production snapshot planner the same bounds and scale as MetalReplay.m.
#[path = "../../.deps/gpui/src/platform/mac/glass_region.rs"]
mod glass_region;

#[unsafe(no_mangle)]
pub extern "C" fn plan_region(w: u32, h: u32, p: &[f32; 28], result: &mut [u32; 4]) {
    let bounds = [p[0] - p[2], p[1] - p[3], 2. * p[2], 2. * p[3]];
    *result = glass_region::region([w, h], bounds, p[5], p[6], p[7]);
}
