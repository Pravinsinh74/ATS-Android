//! A sphere swept along a segment against triangles (chase-camera.md section 6.1): how far the
//! sphere's centre travels before the sphere first touches. Both faces count. No allocation.

use glam::Vec3;

/// The distance at which a sphere of radius `r`, its centre starting at `o` and moving along the unit
/// vector `d`, first touches the triangle, within `max`. 0 when it touches at the start.
pub fn sphere_triangle(o: Vec3, d: Vec3, max: f32, r: f32, tri: [Vec3; 3]) -> Option<f32> {
    let [a, b, c] = tri;
    if closest(o, tri).distance_squared(o) <= r * r {
        return Some(0.0);
    }
    let mut best = f32::INFINITY;
    // The face: the centre reaches the plane `r` away on its own side, above the triangle.
    let n = (b - a).cross(c - a).normalize_or_zero();
    if n != Vec3::ZERO {
        let side = (o - a).dot(n);
        let n = if side < 0.0 { -n } else { n };
        let closing = -d.dot(n);
        if closing > 1e-9 {
            let t = (side.abs() - r) / closing;
            let foot = o + d * t - n * r;
            if t >= 0.0 && closest(foot, tri).distance_squared(foot) <= 1e-6 {
                best = t;
            }
        }
    }
    for (p, q) in [(a, b), (b, c), (c, a)] {
        // The corner: a ray against a sphere.
        if let Some(t) = smaller_root(1.0, (o - p).dot(d), (o - p).length_squared() - r * r) {
            best = best.min(t);
        }
        // The edge: a ray against the cylinder around it, between its ends.
        let e = q - p;
        let ee = e.length_squared();
        if ee < 1e-12 {
            continue;
        }
        let (w, de) = (o - p, d.dot(e));
        let we = w.dot(e);
        if let Some(t) = smaller_root(ee - de * de, ee * w.dot(d) - we * de, ee * (w.length_squared() - r * r) - we * we) {
            let along = (we + t * de) / ee;
            if (0.0..=1.0).contains(&along) {
                best = best.min(t);
            }
        }
    }
    (best <= max).then_some(best)
}

/// The smaller root of `a t^2 + 2 b t + c`, when it is real and not behind the start.
fn smaller_root(a: f32, b: f32, c: f32) -> Option<f32> {
    let disc = b * b - a * c;
    if a < 1e-9 || disc < 0.0 {
        return None;
    }
    let t = (-b - disc.sqrt()) / a;
    (t >= 0.0).then_some(t)
}

/// The point of the triangle nearest to `p` (Ericson, Real-Time Collision Detection 5.1.5).
fn closest(p: Vec3, [a, b, c]: [Vec3; 3]) -> Vec3 {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3));
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let denom = 1.0 / (va + vb + vc);
    a + ab * (vb * denom) + ac * (vc * denom)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRI: [Vec3; 3] = [Vec3::new(-1.0, -1.0, 5.0), Vec3::new(1.0, -1.0, 5.0), Vec3::new(0.0, 1.0, 5.0)];

    #[test]
    fn face_edge_miss_and_start_overlap() {
        // Head on: the centre stops one radius short, from either side.
        assert!((sphere_triangle(Vec3::ZERO, Vec3::Z, 10.0, 0.3, TRI).unwrap() - 4.7).abs() < 1e-5);
        assert!((sphere_triangle(Vec3::new(0.0, 0.0, 9.0), Vec3::NEG_Z, 10.0, 0.3, TRI).unwrap() - 3.7).abs() < 1e-5);
        // 0.18 m below the bottom edge: a ray misses, the sphere clips the edge at z = 5 - 0.24.
        let low = Vec3::new(0.0, -1.18, 0.0);
        assert!((sphere_triangle(low, Vec3::Z, 10.0, 0.3, TRI).unwrap() - 4.76).abs() < 1e-5);
        assert!(sphere_triangle(Vec3::new(0.0, -1.4, 0.0), Vec3::Z, 10.0, 0.3, TRI).is_none());
        assert!(sphere_triangle(Vec3::ZERO, Vec3::Z, 4.6, 0.3, TRI).is_none());
        assert_eq!(sphere_triangle(Vec3::new(0.0, 0.0, 5.1), Vec3::Z, 10.0, 0.3, TRI), Some(0.0));
    }

    /// Against a march of the nearest-point distance, which knows nothing of faces, edges or corners.
    #[test]
    fn agrees_with_a_march() {
        let mut seed = 0x2545_f491_u32;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed % 20_001) as f32 / 10_000.0 - 1.0
        };
        let mut hits = 0;
        for case in 0..400 {
            let mut v = || Vec3::new(next(), next(), next()) * 2.0;
            let tri = [v(), v(), v()];
            let o = v() * 2.0;
            let d = (v() * 0.4 - o).normalize();
            let (r, step) = (0.3, 0.0005);
            let march = (0..24_000).map(|i| i as f32 * step).find(|&t| closest(o + d * t, tri).distance(o + d * t) <= r);
            let got = sphere_triangle(o, d, 12.0, r, tri);
            match (march, got) {
                (Some(m), Some(g)) => {
                    assert!((m - g).abs() < 0.01, "case {case}: march {m}, sweep {g}");
                    hits += 1;
                }
                (None, None) => {}
                // A graze thinner than the march can see.
                (None, Some(g)) => assert!(closest(o + d * g, tri).distance(o + d * g) <= r + 1e-3, "case {case}: sweep {g}"),
                (Some(m), None) => panic!("case {case}: march {m}, sweep missed"),
            }
        }
        assert!(hits > 100, "{hits}");
    }
}
