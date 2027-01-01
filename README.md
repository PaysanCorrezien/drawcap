# drawcap

A Rust library for capturing a display and rendering annotated regions as WebP, PNG, or JPEG.

The default `capture` feature provides `capture_display_at(x, y)` using `xcap`. To supply your own `image::RgbaImage` instead, disable it:

```toml
drawcap = { git = "https://github.com/PaysanCorrezien/drawcap", tag = "v0.1.0", default-features = false }
```

`render_region` crops an explicit rectangle or infers one from strokes, draws the strokes and an optional corner label, and encodes the result. Coordinates are display-local logical coordinates; the scale converts them to physical pixels. `RenderOpts` controls margins, smoothing, output format, and maximum width. `compute_crop_rect`, `classify_stroke`, and `smooth_points` are also available independently. Quadratic strokes contain a start point followed by control/end point pairs.

On KDE Plasma Wayland, capture through `xcap` may prompt for portal permission.

## License

Licensed under either [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
