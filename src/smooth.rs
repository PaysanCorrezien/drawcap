use crate::types::Point;

pub(crate) fn interpolate(a: Point, b: Point, t: f32) -> Point {
    Point {
        x: a.x + (b.x - a.x) * t,
        y: a.y + (b.y - a.y) * t,
    }
}

pub fn smooth_points(points: &[Point], iterations: usize) -> Vec<Point> {
    if points.len() < 3 || iterations == 0 {
        return points.to_vec();
    }
    let mut current = points.to_vec();
    for _ in 0..iterations {
        let mut next = Vec::with_capacity(current.len() * 2);
        next.push(current[0]);
        for pair in current.windows(2) {
            let p0 = pair[0];
            let p1 = pair[1];
            next.push(Point {
                x: 0.75 * p0.x + 0.25 * p1.x,
                y: 0.75 * p0.y + 0.25 * p1.y,
            });
            next.push(Point {
                x: 0.25 * p0.x + 0.75 * p1.x,
                y: 0.25 * p0.y + 0.75 * p1.y,
            });
        }
        if let Some(&last) = current.last() {
            next.push(last);
        }
        current = next;
    }
    current
}

pub(crate) fn midpoint_path(points: &[Point]) -> Vec<Point> {
    let Some((&start, rest)) = points.split_first() else {
        return Vec::new();
    };
    let mut path = vec![start];
    for pair in points.windows(2) {
        path.extend([pair[0], interpolate(pair[0], pair[1], 0.5)]);
    }
    if let Some(&end) = rest.last() {
        path.extend([end, end]);
    }
    path
}

pub(crate) fn quadratic_segments(
    points: &[Point],
) -> impl Iterator<Item = (Point, Point, Point)> + '_ {
    points.windows(3).step_by(2).map(|p| (p[0], p[1], p[2]))
}

pub(crate) fn sample_quadratic_path(points: &[Point]) -> Vec<Point> {
    let mut sampled = Vec::new();
    sampled.extend(points.first().copied());
    for (start, control, end) in quadratic_segments(points) {
        for t in [0.25, 0.5, 0.75, 1.0] {
            let left = interpolate(start, control, t);
            let right = interpolate(control, end, t);
            sampled.push(interpolate(left, right, t));
        }
    }
    sampled
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quadratic_curve_smooths_a_coarsely_sampled_circle() {
        let points: Vec<_> = (0..=12)
            .map(|i| {
                let angle = i as f32 * std::f32::consts::TAU / 12.0;
                Point {
                    x: 100.0 * angle.cos(),
                    y: 100.0 * angle.sin(),
                }
            })
            .collect();

        let sampled = sample_quadratic_path(&midpoint_path(&points));
        assert_eq!(sampled.first(), points.first());
        assert_eq!(sampled.last(), points.last());
        for triple in sampled.windows(3) {
            let a = (triple[1].x - triple[0].x, triple[1].y - triple[0].y);
            let b = (triple[2].x - triple[1].x, triple[2].y - triple[1].y);
            let angle = (a.0 * b.1 - a.1 * b.0).atan2(a.0 * b.0 + a.1 * b.1);
            assert!(angle.abs().to_degrees() < 12.0, "{angle}");
        }
    }
}
