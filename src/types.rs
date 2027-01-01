use image::RgbaImage;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DrawcapError {
    #[cfg(feature = "capture")]
    #[error("screen capture failed: {0}")]
    Capture(#[from] xcap::XCapError),
    #[error("no strokes or explicit rect provided to determine crop region")]
    EmptyRegion,
    #[error("image dimensions are zero")]
    ZeroImage,
    #[error("image encoding failed: {0}")]
    Encode(#[from] image::ImageError),
    #[error("invalid color string: {0}")]
    InvalidColor(String),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StrokeKind {
    Polyline,
    Quadratic,
    Rect,
    Ellipse,
    Arrow,
}

fn default_color() -> String {
    "#ef4444".to_string()
}

fn default_width() -> f32 {
    3.0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Stroke {
    pub kind: StrokeKind,
    pub points: Vec<Point>,
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default = "default_width")]
    pub width: f32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum OutputFormat {
    #[default]
    Webp,
    Png,
    Jpeg,
}

fn default_jpeg_quality() -> u8 {
    85
}

fn default_max_width() -> u32 {
    1600
}

fn default_margin_ratio() -> f32 {
    0.25
}

fn default_min_margin_logical() -> f32 {
    24.0
}

fn default_smooth() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RenderOpts {
    #[serde(default)]
    pub format: OutputFormat,
    #[serde(default = "default_jpeg_quality")]
    pub jpeg_quality: u8,
    #[serde(default = "default_max_width")]
    pub max_width: u32,
    #[serde(default = "default_margin_ratio")]
    pub margin_ratio: f32,
    #[serde(default = "default_min_margin_logical")]
    pub min_margin_logical: f32,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default = "default_smooth")]
    pub smooth: bool,
}

impl Default for RenderOpts {
    fn default() -> Self {
        Self {
            format: OutputFormat::Webp,
            jpeg_quality: default_jpeg_quality(),
            max_width: default_max_width(),
            margin_ratio: default_margin_ratio(),
            min_margin_logical: default_min_margin_logical(),
            label: None,
            smooth: default_smooth(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct DisplayCapture {
    pub image: RgbaImage,
    pub scale: f32,
    pub x: i32,
    pub y: i32,
}
