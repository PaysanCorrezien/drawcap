pub mod capture;
mod glyphs;
mod region;
pub mod render;
pub mod smooth;
pub mod types;

pub use capture::capture_display_at;
pub use drawcap_region::{capture_region_at, RegionCapture};
pub use region::{classify_stroke, StrokeIntent};
pub use render::{compute_crop_rect, render_region, PhysicalRect};
pub use smooth::smooth_points;
pub use types::{
    DisplayCapture, DrawcapError, OutputFormat, Point, Rect, RenderOpts, Stroke, StrokeKind,
};

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    fn solid_image(w: u32, h: u32, rgba: [u8; 4]) -> RgbaImage {
        let mut img = RgbaImage::new(w, h);
        for p in img.pixels_mut() {
            *p = Rgba(rgba);
        }
        img
    }

    #[test]
    fn crop_uses_proportional_margin_and_min_logical_margin() {
        let small_stroke = Stroke {
            kind: StrokeKind::Rect,
            points: vec![Point { x: 100.0, y: 100.0 }, Point { x: 120.0, y: 120.0 }],
            color: "#ef4444".into(),
            width: 2.0,
        };
        let crop_small = compute_crop_rect(&[small_stroke], None, 1000, 1000, 1.0, 0.25, 24.0)
            .expect("crop");
        assert_eq!(crop_small.x, 75);
        assert_eq!(crop_small.y, 75);
        assert_eq!(crop_small.width, 70);
        assert_eq!(crop_small.height, 70);

        let large_stroke = Stroke {
            kind: StrokeKind::Rect,
            points: vec![Point { x: 200.0, y: 200.0 }, Point { x: 400.0, y: 400.0 }],
            color: "#ef4444".into(),
            width: 0.0,
        };
        let crop_large = compute_crop_rect(&[large_stroke], None, 1000, 1000, 1.0, 0.25, 24.0)
            .expect("crop");
        assert_eq!(crop_large.x, 150);
        assert_eq!(crop_large.y, 150);
        assert_eq!(crop_large.width, 300);
        assert_eq!(crop_large.height, 300);
    }

    #[test]
    fn crop_clamps_to_display_bounds_and_applies_scale() {
        let stroke = Stroke {
            kind: StrokeKind::Rect,
            points: vec![Point { x: 5.0, y: 5.0 }, Point { x: 105.0, y: 105.0 }],
            color: "#22c55e".into(),
            width: 2.0,
        };
        let crop =
            compute_crop_rect(&[stroke], None, 250, 250, 2.0, 0.25, 24.0).expect("crop");
        assert_eq!(crop.x, 0);
        assert_eq!(crop.y, 0);
        assert_eq!(crop.width, 250);
        assert_eq!(crop.height, 250);
    }

    #[test]
    fn smooth_points_preserves_endpoints_and_increases_resolution() {
        let pts = vec![
            Point { x: 0.0, y: 0.0 },
            Point { x: 50.0, y: 100.0 },
            Point { x: 100.0, y: 0.0 },
        ];
        let smoothed = smooth_points(&pts, 2);
        assert_eq!(smoothed.first().copied(), Some(pts[0]));
        assert_eq!(smoothed.last().copied(), Some(pts[2]));
        assert!(smoothed.len() > pts.len());
    }

    #[test]
    fn quadratic_stroke_renders_the_preview_curve() {
        let img = solid_image(120, 100, [255, 255, 255, 255]);
        let stroke = Stroke {
            kind: StrokeKind::Quadratic,
            points: vec![
                Point { x: 20.0, y: 80.0 },
                Point { x: 60.0, y: 0.0 },
                Point { x: 100.0, y: 80.0 },
            ],
            color: "#ef4444".into(),
            width: 3.0,
        };
        let rect = Rect {
            x: 0.0,
            y: 0.0,
            width: 120.0,
            height: 100.0,
        };
        for smooth in [true, false] {
            let opts = RenderOpts {
                format: OutputFormat::Png,
                smooth,
                ..Default::default()
            };
            let bytes = render_region(&img, 1.0, Some(rect), std::slice::from_ref(&stroke), None, &opts)
                .expect("render quadratic stroke");
            let rendered = image::load_from_memory(&bytes).unwrap().to_rgba8();
            assert_eq!(rendered.get_pixel(60, 40).0, [239, 68, 68, 255]);
            assert_eq!(rendered.get_pixel(60, 80).0, [255, 255, 255, 255]);
        }
    }

    #[test]
    fn label_stamps_top_left_corner_only_when_set() {
        let img = solid_image(400, 400, [240, 240, 240, 255]);
        let stroke = Stroke {
            kind: StrokeKind::Rect,
            points: vec![Point { x: 100.0, y: 100.0 }, Point { x: 200.0, y: 200.0 }],
            color: "#ef4444".into(),
            width: 3.0,
        };
        let opts_no_label = RenderOpts {
            format: OutputFormat::Png,
            ..Default::default()
        };
        let bytes_unlabeled =
            render_region(&img, 1.0, None, std::slice::from_ref(&stroke), None, &opts_no_label)
                .expect("render unlabeled");
        let bytes_labeled =
            render_region(&img, 1.0, None, &[stroke], Some("A"), &opts_no_label)
                .expect("render labeled");

        let img_unlabeled = image::load_from_memory(&bytes_unlabeled)
            .expect("decode unlabeled")
            .to_rgba8();
        let img_labeled = image::load_from_memory(&bytes_labeled)
            .expect("decode labeled")
            .to_rgba8();

        assert_eq!(img_unlabeled.get_pixel(14, 14).0, [240, 240, 240, 255]);
        assert_ne!(img_labeled.get_pixel(14, 14).0, [240, 240, 240, 255]);
    }

    #[test]
    fn encodes_webp_png_jpeg_smaller_than_raw_and_downscales() {
        let img = solid_image(2400, 1200, [30, 60, 90, 255]);
        let strokes = vec![
            Stroke {
                kind: StrokeKind::Polyline,
                points: vec![
                    Point { x: 100.0, y: 100.0 },
                    Point { x: 1000.0, y: 500.0 },
                    Point { x: 2100.0, y: 900.0 },
                ],
                color: "#3b82f6".into(),
                width: 4.0,
            },
            Stroke {
                kind: StrokeKind::Ellipse,
                points: vec![Point { x: 300.0, y: 200.0 }, Point { x: 600.0, y: 400.0 }],
                color: "#f59e0b".into(),
                width: 3.0,
            },
            Stroke {
                kind: StrokeKind::Arrow,
                points: vec![Point { x: 150.0, y: 700.0 }, Point { x: 450.0, y: 550.0 }],
                color: "#10b981".into(),
                width: 3.0,
            },
        ];

        for fmt in [OutputFormat::Webp, OutputFormat::Png, OutputFormat::Jpeg] {
            let opts = RenderOpts {
                format: fmt,
                max_width: 1600,
                label: Some("B".into()),
                ..Default::default()
            };
            let encoded = render_region(&img, 1.0, None, &strokes, None, &opts).expect("encode");
            let decoded = image::load_from_memory(&encoded).expect("decode");
            assert!(decoded.width() <= 1600);
            let raw_len = (decoded.width() * decoded.height() * 4) as usize;
            assert!(encoded.len() < raw_len);
        }
    }

    #[test]
    #[ignore]
    fn live_xcap_capture_smoke() {
        let cap = capture_display_at(0, 0).expect("capture primary display");
        assert!(cap.image.width() > 0);
        assert!(cap.image.height() > 0);
        assert!(cap.scale > 0.0);
    }
}

#[cfg(test)]
mod region_capture_tests {
    use super::*;

    #[test]
    #[ignore]
    fn live_region_matches_display_pixels() {
        let display = capture_display_at(0, 0).unwrap();
        let mut times = Vec::new();
        for _ in 0..30 {
            let shot = capture_region_at(400, 230, 760, 420).unwrap();
            assert_eq!(shot.origin, (20, 20));
            assert_eq!(shot.image.dimensions(), (760, 420));
            assert_eq!(shot.image.get_pixel(10, 10), display.image.get_pixel(30, 30));
            times.push(shot.elapsed.as_micros());
        }
        times.sort_unstable();
        eprintln!("Region capture in microseconds, p50 {} p95 {}", times[14], times[28]);
    }
}
