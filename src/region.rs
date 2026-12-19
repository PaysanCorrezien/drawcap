use crate::smooth::sample_quadratic_path;
use crate::types::{Point, Stroke, StrokeKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrokeIntent {
    Closed,
    Open,
}

#[derive(Clone, Copy)]
pub(crate) struct Bounds {
    pub(crate) left: f32,
    pub(crate) top: f32,
    pub(crate) right: f32,
    pub(crate) bottom: f32,
}

impl Bounds {
    fn of(points: &[Point]) -> Option<Self> {
        points
            .iter()
            .filter(|p| p.x.is_finite() && p.y.is_finite())
            .map(|p| Self {
                left: p.x,
                top: p.y,
                right: p.x,
                bottom: p.y,
            })
            .reduce(Self::union)
    }

    pub(crate) fn union(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    fn width(self) -> f32 {
        (self.right - self.left).max(1.0)
    }

    fn height(self) -> f32 {
        (self.bottom - self.top).max(1.0)
    }
}

fn difference(a: Point, b: Point) -> Point {
    Point {
        x: a.x - b.x,
        y: a.y - b.y,
    }
}

fn cross(a: Point, b: Point) -> f32 {
    a.x * b.y - a.y * b.x
}

fn distance(a: Point, b: Point) -> f32 {
    (a.x - b.x).hypot(a.y - b.y)
}

fn enclosed_bounds(points: &[Point], bounds: Bounds) -> Option<Bounds> {
    if points.len() < 4 || bounds.width().min(bounds.height()) < 8.0 {
        return None;
    }
    let start = points[0];
    let end = *points.last()?;
    let min_area = (bounds.width() * bounds.height() * 0.08).max(48.0);
    let twice_area = points
        .windows(2)
        .map(|pair| cross(difference(pair[0], start), difference(pair[1], start)))
        .sum::<f32>();
    let close_gap = (0.08 * bounds.width().max(bounds.height())).clamp(7.0, 30.0);
    if distance(start, end) <= close_gap && twice_area.abs() >= 2.0 * min_area {
        return Some(bounds);
    }

    let stride = (points.len() - 1).div_ceil(256);
    let mut samples: Vec<_> = points[..points.len() - 1]
        .iter()
        .step_by(stride)
        .copied()
        .collect();
    samples.push(end);
    let mut area_prefix = vec![0.0];
    for pair in samples.windows(2) {
        area_prefix.push(
            area_prefix.last()? + cross(difference(pair[0], start), difference(pair[1], start)),
        );
    }

    let mut largest_area = 2.0 * min_area;
    let mut largest = None;
    for (i, first) in samples.windows(2).enumerate() {
        for (j, second) in samples.windows(2).enumerate().skip(i + 2) {
            let a = difference(first[1], first[0]);
            let b = difference(second[1], second[0]);
            let delta = difference(second[0], first[0]);
            let divisor = cross(a, b);
            if divisor.abs() <= f32::EPSILON {
                continue;
            }
            let t = cross(delta, b) / divisor;
            let u = cross(delta, a) / divisor;
            if !(0.0..=1.0).contains(&t) || !(0.0..=1.0).contains(&u) {
                continue;
            }

            let intersection = Point {
                x: first[0].x + t * a.x,
                y: first[0].y + t * a.y,
            };
            let local = difference(intersection, start);
            let area = (area_prefix[j] - area_prefix[i + 1]
                + cross(local, difference(first[1], start))
                + cross(difference(second[0], start), local))
            .abs();
            if area > largest_area {
                largest_area = area;
                largest = Some((i, j, intersection));
            }
        }
    }
    let (i, j, intersection) = largest?;
    let from = (i * stride + 1).min(points.len() - 1);
    let to = (j * stride).min(points.len() - 1);
    Some(Bounds::of(&[intersection])?.union(Bounds::of(&points[from..=to])?))
}

pub(crate) fn arrow_wings(start: Point, end: Point, width: f32) -> Option<[Point; 2]> {
    let length = distance(start, end);
    if length <= 1.0 {
        return None;
    }
    let angle = (end.y - start.y).atan2(end.x - start.x);
    let head = (12.0_f32).max(width * 3.5).min(length * 0.6);
    Some([-0.48, 0.48].map(|wing| Point {
        x: end.x - head * (angle + wing).cos(),
        y: end.y - head * (angle + wing).sin(),
    }))
}

fn stroke_bounds(stroke: &Stroke) -> Option<(Bounds, StrokeIntent)> {
    let points;
    let path = match stroke.kind {
        StrokeKind::Quadratic => {
            points = sample_quadratic_path(&stroke.points);
            points.as_slice()
        }
        StrokeKind::Polyline => &stroke.points,
        StrokeKind::Rect | StrokeKind::Ellipse | StrokeKind::Arrow => {
            points = vec![*stroke.points.first()?, *stroke.points.last()?];
            points.as_slice()
        }
    };
    let mut bounds = Bounds::of(path)?;
    match stroke.kind {
        StrokeKind::Rect | StrokeKind::Ellipse if stroke.points.len() >= 2 => {
            Some((bounds, StrokeIntent::Closed))
        }
        StrokeKind::Arrow => {
            if let Some(wings) = arrow_wings(path[0], path[1], stroke.width) {
                bounds = bounds.union(Bounds::of(&wings)?);
            }
            Some((bounds, StrokeIntent::Open))
        }
        StrokeKind::Polyline | StrokeKind::Quadratic => Some(
            enclosed_bounds(path, bounds).map_or((bounds, StrokeIntent::Open), |inner| {
                (inner, StrokeIntent::Closed)
            }),
        ),
        _ => Some((bounds, StrokeIntent::Open)),
    }
}

pub fn classify_stroke(stroke: &Stroke) -> Option<StrokeIntent> {
    stroke_bounds(stroke).map(|(_, intent)| intent)
}

pub(crate) fn stroke_region(stroke: &Stroke, ratio: f32, min_margin: f32) -> Option<Bounds> {
    let (bounds, intent) = stroke_bounds(stroke)?;
    let width = bounds.width();
    let height = bounds.height();
    let pad = (stroke.width * 0.5).max(0.0);
    if intent == StrokeIntent::Closed {
        let horizontal = (width * ratio).max(min_margin) + pad;
        let vertical = (height * ratio).max(min_margin) + pad;
        return Some(Bounds {
            left: bounds.left - horizontal,
            right: bounds.right + horizontal,
            top: bounds.top - vertical,
            bottom: bounds.bottom + vertical,
        });
    }

    let context = (width.max(height) * ratio * 1.8)
        .max(min_margin * 2.0)
        .max(56.0);
    let margin = context + pad;
    let mut region = Bounds {
        left: bounds.left - margin,
        right: bounds.right + margin,
        top: bounds.top - margin,
        bottom: bounds.bottom + margin,
    };
    if stroke.kind == StrokeKind::Arrow {
        let start = *stroke.points.first()?;
        let end = *stroke.points.last()?;
        let length = distance(start, end);
        if length > 1.0 {
            let extra_x = (end.x - start.x) / length * context;
            let extra_y = (end.y - start.y) / length * context;
            region.left += extra_x.min(0.0);
            region.right += extra_x.max(0.0);
            region.top += extra_y.min(0.0);
            region.bottom += extra_y.max(0.0);
        }
    } else if width >= 3.0 * height {
        region.top -= 0.6 * context;
    }
    Some(region)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{compute_crop_rect, PhysicalRect};

    fn stroke(kind: StrokeKind, coordinates: &[(f32, f32)]) -> Stroke {
        Stroke {
            kind,
            points: coordinates.iter().map(|&(x, y)| Point { x, y }).collect(),
            color: "#ef4444".into(),
            width: 0.0,
        }
    }

    fn crop(strokes: &[Stroke]) -> PhysicalRect {
        compute_crop_rect(strokes, None, 1000, 1000, 1.0, 0.25, 24.0).unwrap()
    }

    #[test]
    fn closed_and_nearly_closed_loops_enclose_the_same_region() {
        for end in [(200.0, 200.0), (207.0, 200.0)] {
            let path = stroke(
                StrokeKind::Polyline,
                &[
                    (200.0, 200.0),
                    (200.0, 300.0),
                    (300.0, 300.0),
                    (300.0, 200.0),
                    end,
                ],
            );
            assert_eq!(classify_stroke(&path), Some(StrokeIntent::Closed));
            assert_eq!(
                crop(&[path]),
                PhysicalRect {
                    x: 175,
                    y: 175,
                    width: 150,
                    height: 150
                }
            );
        }
    }

    #[test]
    fn crossing_crops_the_loop_without_its_long_tails() {
        let path = stroke(
            StrokeKind::Polyline,
            &[
                (100.0, 200.0),
                (300.0, 200.0),
                (300.0, 300.0),
                (200.0, 300.0),
                (200.0, 100.0),
            ],
        );
        assert_eq!(classify_stroke(&path), Some(StrokeIntent::Closed));
        assert_eq!(
            crop(&[path]),
            PhysicalRect {
                x: 175,
                y: 175,
                width: 150,
                height: 150
            }
        );
    }

    #[test]
    fn open_line_leaves_extra_context_above_and_backtracking_stays_open() {
        for points in [
            vec![(200.0, 200.0), (400.0, 200.0)],
            vec![
                (200.0, 200.0),
                (400.0, 200.0),
                (380.0, 202.0),
                (200.0, 202.0),
            ],
        ] {
            let line = stroke(StrokeKind::Polyline, &points);
            assert_eq!(classify_stroke(&line), Some(StrokeIntent::Open));
            let region = crop(&[line]);
            assert_eq!(region.width, 380);
            assert!(200 - region.y > region.y + region.height - 202);
        }
    }

    #[test]
    fn arrows_reserve_context_in_the_direction_they_point() {
        for (start, end) in [
            ((200.0, 300.0), (400.0, 300.0)),
            ((400.0, 300.0), (200.0, 300.0)),
        ] {
            let arrow = stroke(StrokeKind::Arrow, &[start, end]);
            assert_eq!(classify_stroke(&arrow), Some(StrokeIntent::Open));
            let region = crop(&[arrow]);
            let left = 200 - region.x;
            let right = region.x + region.width - 400;
            assert_eq!(right > left, end.0 > start.0);
            assert_eq!(left.abs_diff(right), 90);
        }
    }

    #[test]
    fn stroke_regions_are_unioned_and_clamped_to_display() {
        let closed = stroke(StrokeKind::Ellipse, &[(10.0, 20.0), (110.0, 120.0)]);
        let open = stroke(StrokeKind::Polyline, &[(700.0, 870.0), (930.0, 870.0)]);
        assert_eq!(
            crop(&[closed, open]),
            PhysicalRect {
                x: 0,
                y: 0,
                width: 1000,
                height: 974
            }
        );
    }

    #[test]
    fn a_quadratic_loop_is_classified_from_the_drawn_curve() {
        let path = stroke(
            StrokeKind::Quadratic,
            &[
                (300.0, 200.0),
                (400.0, 200.0),
                (400.0, 300.0),
                (400.0, 400.0),
                (300.0, 400.0),
                (200.0, 400.0),
                (200.0, 300.0),
                (200.0, 200.0),
                (300.0, 200.0),
            ],
        );
        assert_eq!(classify_stroke(&path), Some(StrokeIntent::Closed));
        assert_eq!(
            crop(&[path]),
            PhysicalRect {
                x: 150,
                y: 150,
                width: 300,
                height: 300
            }
        );
    }
}
