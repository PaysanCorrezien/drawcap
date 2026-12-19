# drawcap

Small Rust library for capturing a display at a point via `xcap` and rendering anti-aliased annotation strokes and corner labels onto cropped regions.

## API

- `capture_display_at(x, y) -> Result<DisplayCapture, DrawcapError>`: uses `xcap::Monitor::from_point` to capture the display containing `(x, y)` and returns its image and scale factor.
- `classify_stroke(stroke) -> Option<StrokeIntent>`: detects an enclosed area from a shape tool, a nearly closed freehand path, or a loop formed where the path crosses itself.
- `compute_crop_rect(strokes, explicit_rect, display_width_px, display_height_px, scale, margin_ratio, min_margin_logical)`: computes the union of per-stroke regions and clamps it to the display. Enclosed areas receive a proportional margin (default 25%, minimum 24 logical px). Open strokes receive wider context, with extra room past an arrow tip or above a horizontal underline.
- `render_region(image, scale, rect, strokes, label, opts) -> Result<Vec<u8>, DrawcapError>`: crops to an explicit or inferred region, draws anti-aliased strokes with `tiny-skia`, optionally stamps a corner label (`A`, `B`, ...), downscales to `opts.max_width` (default 1600 px), and encodes as lossless WebP (default), PNG, or JPEG.
- `smooth_points(points, iterations) -> Vec<Point>`: Chaikin corner-cutting smoothing helper.
- Serde types: `Point`, `Rect`, `Stroke`, `StrokeKind`, `RenderOpts`, `OutputFormat`.

A `quadratic` stroke accepts the preview's path in display-local logical coordinates. Its points contain the starting point followed by pairs of quadratic control points and endpoints. The renderer draws those segments directly. A single point draws a round dot.

## KDE Wayland Caveat

On KDE Plasma Wayland, `xcap` captures the screen through `xdg-desktop-portal` (`org.freedesktop.portal.ScreenCast`). Depending on portal permissions and desktop configuration, the first capture in a session may trigger a portal confirmation prompt if permission is not persisted.

## License

Dual-licensed under `MIT OR Apache-2.0`.
