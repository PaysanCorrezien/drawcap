# drawcap

Small Rust library for capturing a display at a point via `xcap` and rendering anti-aliased annotation strokes and corner labels onto cropped regions.

## API

- `capture_display_at(x, y) -> Result<DisplayCapture, DrawcapError>`: uses `xcap::Monitor::from_point` to capture the display containing `(x, y)` and returns its image and scale factor.
- `render_region(image, scale, rect, strokes, label, opts) -> Result<Vec<u8>, DrawcapError>`: crops to `rect` or the strokes' bounding box plus a proportional margin (default 25%, minimum 24 logical px, clamped to display bounds), draws anti-aliased `polyline`, `rect`, `ellipse`, and `arrow` strokes with `tiny-skia`, optionally stamps a corner label (`A`, `B`, ...), downscales to `opts.max_width` (default 1600 px), and encodes as lossless WebP (default), PNG, or JPEG.
- `smooth_points(points, iterations) -> Vec<Point>`: Chaikin corner-cutting smoothing helper.
- Serde types: `Point`, `Rect`, `Stroke`, `StrokeKind`, `RenderOpts`, `OutputFormat`.

## KDE Wayland Caveat

On KDE Plasma Wayland, `xcap` captures the screen through `xdg-desktop-portal` (`org.freedesktop.portal.ScreenCast`). Depending on portal permissions and desktop configuration, the first capture in a session may trigger a portal confirmation prompt if permission is not persisted.

## License

Dual-licensed under `MIT OR Apache-2.0`.
