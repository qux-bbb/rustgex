use anyhow::{Context as _, Result, anyhow};
use gpui_kit::RenderImage;
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use std::sync::{Arc, OnceLock};

static SYSTEM_FONTS: OnceLock<Arc<resvg::usvg::fontdb::Database>> = OnceLock::new();

fn fonts() -> Arc<resvg::usvg::fontdb::Database> {
    SYSTEM_FONTS
        .get_or_init(|| {
            let mut db = resvg::usvg::fontdb::Database::new();
            db.load_system_fonts();
            Arc::new(db)
        })
        .clone()
}

/// Rasterize diagram SVG for GPUI's `img(...)` element. Rendering at 2x keeps
/// boxes and text sharp on high-DPI displays; extreme patterns are capped so
/// they can never allocate an unbounded bitmap.
pub fn rasterize(
    svg: &str,
    width: f32,
    height: f32,
    wanted_scale: f32,
) -> Result<Arc<RenderImage>> {
    let options = resvg::usvg::Options {
        fontdb: fonts(),
        ..Default::default()
    };
    let tree = resvg::usvg::Tree::from_str(svg, &options)
        .context("resvg could not parse the generated SVG")?;
    let scale = wanted_scale
        .max(0.25)
        .min(8192.0 / width.max(1.0))
        .min(8192.0 / height.max(1.0));
    let px_w = (width * scale).ceil().max(1.0) as u32;
    let px_h = (height * scale).ceil().max(1.0) as u32;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(px_w, px_h)
        .ok_or_else(|| anyhow!("could not allocate a {px_w}×{px_h} diagram bitmap"))?;
    pixmap.fill(resvg::tiny_skia::Color::WHITE);
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(
            px_w as f32 / width.max(1.0),
            px_h as f32 / height.max(1.0),
        ),
        &mut pixmap.as_mut(),
    );
    // RenderImage's backing frames are consumed by GPUI's renderer as BGRA
    // bytes. resvg hands us RGBA, so swap the red and blue channels here;
    // otherwise warm literal boxes turn blue and group colours permute.
    let mut bytes = pixmap.take();
    for pixel in bytes.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let image = RgbaImage::from_raw(px_w, px_h, bytes)
        .ok_or_else(|| anyhow!("resvg returned an unexpected pixel buffer size"))?;
    Ok(Arc::new(RenderImage::new(SmallVec::from_buf([
        Frame::new(image),
    ]))))
}
