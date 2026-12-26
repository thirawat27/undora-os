//! Shapes as distances: how far a point is from the edge, negative inside. That makes round
//! corners, an outline of the same width everywhere, and smooth edges at every size.

pub type Point = (f32, f32);

fn sub(a: Point, b: Point) -> Point {
    (a.0 - b.0, a.1 - b.1)
}

fn dot(a: Point, b: Point) -> f32 {
    a.0 * b.0 + a.1 * b.1
}

pub fn length(a: Point) -> f32 {
    a.0.hypot(a.1)
}

/// The point turned around the middle of the picture, clockwise in degrees.
pub fn turned(at: Point, degrees: f32) -> Point {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (x, y) = sub(at, (16.0, 16.0));
    (x * cos - y * sin + 16.0, x * sin + y * cos + 16.0)
}

fn to_line(at: Point, a: Point, b: Point) -> f32 {
    let (from, line) = (sub(at, a), sub(b, a));
    let part = (dot(from, line) / dot(line, line).max(1e-6)).clamp(0.0, 1.0);
    length(sub(from, (line.0 * part, line.1 * part)))
}

#[derive(Clone)]
pub enum Shape {
    /// From one point to another, with round ends.
    Line(Point, Point, f32),
    /// The corners, and how round they are.
    Corners(Vec<Point>, f32),
    /// The middle, half of the size, and how round the corners are.
    Block(Point, Point, f32),
    /// The middle, the radius, and half of the width of the line.
    Ring(Point, f32, f32),
    /// Like a ring, but only so many degrees, from this one on, clockwise from the top.
    Arc(Point, f32, f32, f32, f32),
}

impl Shape {
    pub fn distance(&self, at: Point) -> f32 {
        match self {
            Self::Line(a, b, radius) => to_line(at, *a, *b) - radius,
            Self::Corners(corners, round) => {
                let mut nearest = f32::MAX;
                let mut inside = false;
                for (index, &a) in corners.iter().enumerate() {
                    let b = corners[(index + 1) % corners.len()];
                    nearest = nearest.min(to_line(at, a, b));
                    if (a.1 > at.1) != (b.1 > at.1) && at.0 < (b.0 - a.0) * (at.1 - a.1) / (b.1 - a.1) + a.0 {
                        inside = !inside;
                    }
                }
                if inside { -nearest - round } else { nearest - round }
            }
            Self::Block(middle, half, round) => {
                let (x, y) = sub(at, *middle);
                let (x, y) = (x.abs() - half.0 + round, y.abs() - half.1 + round);
                length((x.max(0.0), y.max(0.0))) + x.max(y).min(0.0) - round
            }
            Self::Ring(middle, radius, half) => (length(sub(at, *middle)) - radius).abs() - half,
            Self::Arc(middle, radius, half, from, degrees) => {
                let (x, y) = sub(at, *middle);
                let angle = (x.atan2(-y).to_degrees() - from).rem_euclid(360.0);
                if angle <= *degrees {
                    return (length((x, y)) - radius).abs() - half;
                }
                let end = |angle: f32| {
                    let (sin, cos) = angle.to_radians().sin_cos();
                    length(sub((x, y), (radius * sin, -radius * cos)))
                };
                end(*from).min(end(from + degrees)) - half
            }
        }
    }
}
