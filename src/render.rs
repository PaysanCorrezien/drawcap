use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType as PngFilterType, PngEncoder};
use image::codecs::webp::WebPEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageEncoder, RgbaImage};
use tiny_skia::{
    Color, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Rect as SkiaRect, Stroke as SkiaStroke,
    Transform,
};

use crate::glyphs::stamp_label;
use crate::region::{arrow_wings, stroke_region};
use crate::smooth::{midpoint_path, quadratic_segments, smooth_points};
use crate::types::{DrawcapError, OutputFormat, Rect, RenderOpts, Stroke, StrokeKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

pub fn compute_crop_rect(
    strokes: &[Stroke],
    explicit_rect: Option<Rect>,
    display_width_px: u32,
    display_height_px: u32,
    scale: f32,
    margin_ratio: f32,
    min_margin_logical: f32,
) -> Result<PhysicalRect, DrawcapError> {
    if display_width_px == 0 || display_height_px == 0 {
        return Err(DrawcapError::ZeroImage);
    }
    let s = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };

    let (min_lx, min_ly, max_lx, max_ly) = match explicit_rect {
        Some(r) if r.width > 0.0 && r.height > 0.0 => (r.x, r.y, r.x + r.width, r.y + r.height),
        _ => {
            let region = strokes
                .iter()
                .filter_map(|stroke| stroke_region(stroke, margin_ratio, min_margin_logical))
                .reduce(|a, b| a.union(b))
                .ok_or(DrawcapError::EmptyRegion)?;
            (region.left, region.top, region.right, region.bottom)
        }
    };

    let px0 = (min_lx * s)
        .floor()
        .clamp(0.0, (display_width_px - 1) as f32) as u32;
    let py0 = (min_ly * s)
        .floor()
        .clamp(0.0, (display_height_px - 1) as f32) as u32;
    let px1 = (max_lx * s)
        .ceil()
        .clamp((px0 + 1) as f32, display_width_px as f32) as u32;
    let py1 = (max_ly * s)
        .ceil()
        .clamp((py0 + 1) as f32, display_height_px as f32) as u32;

    Ok(PhysicalRect {
        x: px0,
        y: py0,
        width: (px1 - px0).max(1),
        height: (py1 - py0).max(1),
    })
}

fn parse_color(hex: &str) -> Result<Color, DrawcapError> {
    let trimmed = hex.trim();
    if let Some(body) = trimmed.strip_prefix('#') {
        if body.len() == 6 {
            let r = u8::from_str_radix(&body[0..2], 16)
                .map_err(|_| DrawcapError::InvalidColor(hex.to_string()))?;
            let g = u8::from_str_radix(&body[2..4], 16)
                .map_err(|_| DrawcapError::InvalidColor(hex.to_string()))?;
            let b = u8::from_str_radix(&body[4..6], 16)
                .map_err(|_| DrawcapError::InvalidColor(hex.to_string()))?;
            return Ok(Color::from_rgba8(r, g, b, 255));
        }
        if body.len() == 8 {
            let r = u8::from_str_radix(&body[0..2], 16)
                .map_err(|_| DrawcapError::InvalidColor(hex.to_string()))?;
            let g = u8::from_str_radix(&body[2..4], 16)
                .map_err(|_| DrawcapError::InvalidColor(hex.to_string()))?;
            let b = u8::from_str_radix(&body[4..6], 16)
                .map_err(|_| DrawcapError::InvalidColor(hex.to_string()))?;
            let a = u8::from_str_radix(&body[6..8], 16)
                .map_err(|_| DrawcapError::InvalidColor(hex.to_string()))?;
            return Ok(Color::from_rgba8(r, g, b, a));
        }
    }
    Err(DrawcapError::InvalidColor(hex.to_string()))
}

fn rgba_to_pixmap(img: &RgbaImage, crop: PhysicalRect) -> Result<Pixmap, DrawcapError> {
    let mut pixmap = Pixmap::new(crop.width, crop.height).ok_or(DrawcapError::ZeroImage)?;
    let dst = pixmap.data_mut();
    for row in 0..crop.height {
        for col in 0..crop.width {
            let px = img.get_pixel(crop.x + col, crop.y + row).0;
            let a = px[3] as u16;
            let idx = ((row * crop.width + col) * 4) as usize;
            if a == 255 {
                dst[idx] = px[0];
                dst[idx + 1] = px[1];
                dst[idx + 2] = px[2];
                dst[idx + 3] = 255;
            } else if a == 0 {
                dst[idx..idx + 4].fill(0);
            } else {
                dst[idx] = ((px[0] as u16 * a + 127) / 255) as u8;
                dst[idx + 1] = ((px[1] as u16 * a + 127) / 255) as u8;
                dst[idx + 2] = ((px[2] as u16 * a + 127) / 255) as u8;
                dst[idx + 3] = px[3];
            }
        }
    }
    Ok(pixmap)
}

fn pixmap_to_rgba(pixmap: &Pixmap) -> RgbaImage {
    let w = pixmap.width();
    let h = pixmap.height();
    let src = pixmap.data();
    let mut out = vec![0u8; (w * h * 4) as usize];
    for (i, chunk) in src.as_chunks::<4>().0.iter().enumerate() {
        let a = chunk[3];
        let dst = &mut out[i * 4..i * 4 + 4];
        if a == 255 || a == 0 {
            dst.copy_from_slice(chunk);
        } else {
            let af = a as f32 / 255.0;
            dst[0] = (chunk[0] as f32 / af).min(255.0) as u8;
            dst[1] = (chunk[1] as f32 / af).min(255.0) as u8;
            dst[2] = (chunk[2] as f32 / af).min(255.0) as u8;
            dst[3] = a;
        }
    }
    RgbaImage::from_raw(w, h, out).expect("pixmap buffer dimensions match")
}

fn draw_stroke(
    pixmap: &mut Pixmap,
    stroke: &Stroke,
    crop: PhysicalRect,
    scale: f32,
    smooth: bool,
) -> Result<(), DrawcapError> {
    if stroke.points.is_empty() {
        return Ok(());
    }
    let color = parse_color(&stroke.color)?;
    let mut paint = Paint::default();
    paint.set_color(color);
    paint.anti_alias = true;

    let stroke_width = (stroke.width * scale).max(1.0);
    let skia_stroke = SkiaStroke {
        width: stroke_width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..SkiaStroke::default()
    };

    let to_px = |p: crate::types::Point| -> (f32, f32) {
        (p.x * scale - crop.x as f32, p.y * scale - crop.y as f32)
    };

    let mut pb = PathBuilder::new();
    match stroke.kind {
        StrokeKind::Polyline | StrokeKind::Quadratic => {
            let (x, y) = to_px(stroke.points[0]);
            pb.move_to(x, y);
            if stroke.points.len() == 1 {
                pb.push_circle(x, y, stroke_width * 0.5);
                if let Some(path) = pb.finish() {
                    pixmap.fill_path(
                        &path,
                        &paint,
                        tiny_skia::FillRule::Winding,
                        Transform::identity(),
                        None,
                    );
                }
                return Ok(());
            }
            if stroke.kind == StrokeKind::Quadratic || smooth {
                let smoothed;
                let path = if stroke.kind == StrokeKind::Quadratic {
                    &stroke.points
                } else {
                    smoothed = midpoint_path(&smooth_points(&stroke.points, 1));
                    &smoothed
                };
                for (_, control, end) in quadratic_segments(path) {
                    let (cx, cy) = to_px(control);
                    let (ex, ey) = to_px(end);
                    pb.quad_to(cx, cy, ex, ey);
                }
            } else {
                for &point in &stroke.points[1..] {
                    let (x, y) = to_px(point);
                    pb.line_to(x, y);
                }
            }
        }
        StrokeKind::Rect => {
            if stroke.points.len() < 2 {
                return Ok(());
            }
            let (x0, y0) = to_px(stroke.points[0]);
            let (x1, y1) = to_px(*stroke.points.last().unwrap());
            let left = x0.min(x1);
            let top = y0.min(y1);
            let w = (x1 - x0).abs().max(scale);
            let h = (y1 - y0).abs().max(scale);
            if let Some(r) = SkiaRect::from_xywh(left, top, w, h) {
                pb.push_rect(r);
            }
        }
        StrokeKind::Ellipse => {
            if stroke.points.len() < 2 {
                return Ok(());
            }
            let (x0, y0) = to_px(stroke.points[0]);
            let (x1, y1) = to_px(*stroke.points.last().unwrap());
            let left = x0.min(x1);
            let top = y0.min(y1);
            let w = (x1 - x0).abs().max(scale);
            let h = (y1 - y0).abs().max(scale);
            if let Some(r) = SkiaRect::from_xywh(left, top, w, h) {
                pb.push_oval(r);
            }
        }
        StrokeKind::Arrow => {
            if stroke.points.len() < 2 {
                return Ok(());
            }
            let start = stroke.points[0];
            let end = *stroke.points.last().unwrap();
            let Some([left, right]) = arrow_wings(start, end, stroke.width) else {
                return Ok(());
            };
            let (x0, y0) = to_px(start);
            let (x1, y1) = to_px(end);
            let (lx, ly) = to_px(left);
            let (rx, ry) = to_px(right);
            pb.move_to(x0, y0);
            pb.line_to(x1, y1);
            pb.move_to(lx, ly);
            pb.line_to(x1, y1);
            pb.line_to(rx, ry);
        }
    }

    if let Some(path) = pb.finish() {
        pixmap.stroke_path(&path, &paint, &skia_stroke, Transform::identity(), None);
    }
    Ok(())
}

pub fn render_region(
    image: &RgbaImage,
    scale: f32,
    rect: Option<Rect>,
    strokes: &[Stroke],
    label: Option<&str>,
    opts: &RenderOpts,
) -> Result<Vec<u8>, DrawcapError> {
    let s = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let crop = compute_crop_rect(
        strokes,
        rect,
        image.width(),
        image.height(),
        s,
        opts.margin_ratio,
        opts.min_margin_logical,
    )?;

    let mut pixmap = rgba_to_pixmap(image, crop)?;
    for stroke in strokes {
        draw_stroke(&mut pixmap, stroke, crop, s, opts.smooth)?;
    }

    let effective_label = label.or(opts.label.as_deref());
    if let Some(lbl) = effective_label {
        if !lbl.trim().is_empty() {
            stamp_label(&mut pixmap, lbl, s);
        }
    }

    let mut rendered = pixmap_to_rgba(&pixmap);
    if opts.max_width > 0 && rendered.width() > opts.max_width {
        let ratio = opts.max_width as f32 / rendered.width() as f32;
        let new_h = ((rendered.height() as f32 * ratio).round() as u32).max(1);
        rendered = image::imageops::resize(&rendered, opts.max_width, new_h, FilterType::Lanczos3);
    }

    let mut out = Vec::new();
    match opts.format {
        OutputFormat::Webp => {
            let encoder = WebPEncoder::new_lossless(Cursor::new(&mut out));
            encoder.encode(
                rendered.as_raw(),
                rendered.width(),
                rendered.height(),
                image::ExtendedColorType::Rgba8,
            )?;
        }
        OutputFormat::Png => {
            let encoder = PngEncoder::new_with_quality(
                Cursor::new(&mut out),
                CompressionType::Best,
                PngFilterType::Adaptive,
            );
            encoder.write_image(
                rendered.as_raw(),
                rendered.width(),
                rendered.height(),
                image::ExtendedColorType::Rgba8,
            )?;
        }
        OutputFormat::Jpeg => {
            let rgb = DynamicImage::ImageRgba8(rendered).to_rgb8();
            let encoder = JpegEncoder::new_with_quality(
                Cursor::new(&mut out),
                opts.jpeg_quality.clamp(1, 100),
            );
            encoder.write_image(
                rgb.as_raw(),
                rgb.width(),
                rgb.height(),
                image::ExtendedColorType::Rgb8,
            )?;
        }
    }
    Ok(out)
}
