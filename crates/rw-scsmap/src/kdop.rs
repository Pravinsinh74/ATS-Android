//! Item bounding volumes ("k-DOP": ten planes on five axes).
//!
//! The wiki does not name the axes. Stock boxes show them to be X, Y, Z,
//! (X+Z)/2 and (X-Z)/2; `docs/format-notes.md` has the evidence.

use crate::common::{Kdop, Node};

/// World position.
pub type Point = [f64; 3];

/// The five coordinates of a point on the k-DOP axes.
pub fn project(p: Point) -> [f64; 5] {
    [p[0], p[1], p[2], (p[0] + p[2]) / 2.0, (p[0] - p[2]) / 2.0]
}

/// Margin the editor adds around model geometry, in metres.
pub const MARGIN: f32 = 0.125;

/// Grows a box by `margin` and rounds it to the nearest point of the 1/256 m grid that
/// stock boxes use.
pub fn pad(k: Kdop, margin: f32) -> Kdop {
    Kdop {
        minimums: k.minimums.map(|v| ((v - margin) * 256.0).round() / 256.0),
        maximums: k.maximums.map(|v| ((v + margin) * 256.0).round() / 256.0),
    }
}

/// Smallest k-DOP holding all points, or `None` for no points.
pub fn from_points(points: impl IntoIterator<Item = Point>) -> Option<Kdop> {
    let mut min = [f64::INFINITY; 5];
    let mut max = [f64::NEG_INFINITY; 5];
    let mut any = false;
    for p in points {
        any = true;
        for (axis, value) in project(p).into_iter().enumerate() {
            min[axis] = min[axis].min(value);
            max[axis] = max[axis].max(value);
        }
    }
    any.then(|| Kdop {
        minimums: min.map(|v| v as f32),
        maximums: max.map(|v| v as f32),
    })
}

/// Rotates a vector by a quaternion given scalar part first.
pub fn rotate(q: [f32; 4], v: Point) -> Point {
    let [w, x, y, z] = q.map(f64::from);
    let cross = |a: Point, b: Point| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let axis = [x, y, z];
    let t = cross(axis, v).map(|c| 2.0 * c);
    let u = cross(axis, t);
    [0, 1, 2].map(|i| v[i] + w * t[i] + u[i])
}

/// A node's position in metres.
pub fn node_position(node: &Node) -> Point {
    node.position.map(|c| c.to_f64())
}

/// The direction a node faces: its rotation applied to -Z.
pub fn node_forward(node: &Node) -> Point {
    rotate(node.rotation, [0.0, 0.0, -1.0])
}

/// The eight corners of a local box, scaled, rotated and moved into the world.
pub fn box_corners(
    min: [f32; 3],
    max: [f32; 3],
    scale: [f32; 3],
    rotation: [f32; 4],
    origin: Point,
) -> [Point; 8] {
    std::array::from_fn(|corner| {
        let local = [0, 1, 2].map(|i| {
            let side = if corner >> i & 1 == 0 { min } else { max };
            f64::from(side[i]) * f64::from(scale[i])
        });
        let turned = rotate(rotation, local);
        [0, 1, 2].map(|i| origin[i] + turned[i])
    })
}

/// Points along the centre line of a road or terrain item: a cubic Hermite
/// curve through both nodes whose tangents are the node directions scaled by
/// the straight-line distance (the construction ts-map uses for drawing).
pub fn centre_line(start: &Node, end: &Node, steps: usize) -> Vec<(Point, Point)> {
    let p0 = node_position(start);
    let p1 = node_position(end);
    let chord = (0..3).map(|i| (p1[i] - p0[i]).powi(2)).sum::<f64>().sqrt();
    let m0 = node_forward(start).map(|c| c * chord);
    let m1 = node_forward(end).map(|c| c * chord);
    (0..=steps)
        .map(|step| {
            let t = step as f64 / steps as f64;
            let (t2, t3) = (t * t, t * t * t);
            let at = [0, 1, 2].map(|i| {
                (2.0 * t3 - 3.0 * t2 + 1.0) * p0[i]
                    + (t3 - 2.0 * t2 + t) * m0[i]
                    + (-2.0 * t3 + 3.0 * t2) * p1[i]
                    + (t3 - t2) * m1[i]
            });
            let tangent = [0, 1, 2].map(|i| {
                (6.0 * t2 - 6.0 * t) * p0[i]
                    + (3.0 * t2 - 4.0 * t + 1.0) * m0[i]
                    + (-6.0 * t2 + 6.0 * t) * p1[i]
                    + (3.0 * t2 - 2.0 * t) * m1[i]
            });
            (at, tangent)
        })
        .collect()
}

/// Box of a strip along a centre line reaching `left` and `right` metres to
/// either side and from `below` to `above` it.
pub fn ribbon(
    line: &[(Point, Point)],
    left: f64,
    right: f64,
    below: f64,
    above: f64,
) -> Option<Kdop> {
    from_points(line.iter().flat_map(|&(at, tangent)| {
        let length = (tangent[0] * tangent[0] + tangent[2] * tangent[2]).sqrt();
        // Unit vector to the right of travel, level with the ground.
        let side = if length > 0.0 {
            [-tangent[2] / length, 0.0, tangent[0] / length]
        } else {
            [1.0, 0.0, 0.0]
        };
        [-left, right].into_iter().flat_map(move |offset| {
            [-below, above].map(|rise| {
                [
                    at[0] + side[0] * offset,
                    at[1] + rise,
                    at[2] + side[2] * offset,
                ]
            })
        })
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagonals_are_half_sums_and_differences() {
        let k = from_points([[2.0, 1.0, 4.0], [6.0, 3.0, 0.0]]).unwrap();
        assert_eq!(k.minimums, [2.0, 1.0, 0.0, 3.0, -1.0]);
        assert_eq!(k.maximums, [6.0, 3.0, 4.0, 3.0, 3.0]);
    }

    #[test]
    fn quarter_turn_about_y() {
        let half = std::f32::consts::FRAC_1_SQRT_2;
        let v = rotate([half, 0.0, half, 0.0], [0.0, 0.0, -1.0]);
        assert!((v[0] + 1.0).abs() < 1e-6 && v[2].abs() < 1e-6, "{v:?}");
    }
}
