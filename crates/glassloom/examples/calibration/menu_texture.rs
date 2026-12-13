//! Shared by the calibration workbench and the paired SwiftUI/Metal probe.
use glassloom::gpui::{self, App, Div, RenderImage, div, img, prelude::*, px};
use std::{collections::HashMap, path::Path, sync::Arc};

pub const NAMES: [&str; 4] = ["Stripes", "Shift 7 pt", "Coffee", "Text"];

#[derive(Default)]
pub struct Textures(HashMap<&'static str, Arc<RenderImage>>);

impl Textures {
    // Keep one copy of each source even when the user changes scenes repeatedly.
    // The SwiftUI reference uses this same center crop at two pixels per point.
    pub fn card(&mut self, root: &Path, scene: usize, dark: bool, cx: &App) -> Div {
        let file = match scene {
            0 | 1 => "stripes",
            2 => "coffee",
            3 if dark => "page-dark",
            3 => "page-light",
            _ => unreachable!("unknown menu texture"),
        };
        let image = self
            .0
            .entry(file)
            .or_insert_with(|| {
                let path = root.join(format!("reference/groups/{file}.png"));
                let bytes =
                    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                gpui::Image::from_bytes(gpui::ImageFormat::Png, bytes)
                    .to_image_data(cx.svg_renderer())
                    .unwrap()
            })
            .clone();
        let pixels = image.size(0);
        let w = pixels.width.0 as f32 * 0.5;
        let h = pixels.height.0 as f32 * 0.5;
        let shift = if scene == 1 { 7. } else { 0. };
        div()
            .relative()
            .overflow_hidden()
            .w(px(240.))
            .h(px(180.))
            .flex_none()
            .child(
                img(image)
                    .absolute()
                    .left(px(120. - w / 2. - shift))
                    .top(px(90. - h / 2.))
                    .w(px(w))
                    .h(px(h)),
            )
    }
}
