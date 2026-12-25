//! Overlap check between the solids of a case (task T660).
//!
//! CFD meshers want separate solids either apart or merged: a wing that
//! runs through a fuselage leaves two surfaces crossing inside each other.
//! [`solid_contacts`] lists every pair of solids whose triangles meet:
//!
//! - [`Contact::Overlap`]: their insides overlap. Either an edge of one
//!   solid's triangle passes strictly through the inside of a triangle of
//!   the other (both ends strictly on opposite sides of its plane, the
//!   crossing strictly inside it), or a sample point of one solid (a
//!   corner, or a triangle's centroid) is strictly inside the other: not on
//!   any of its triangles, with a winding number above 3/4. The second
//!   test finds solids that share faces while overlapping (two boxes
//!   shifted along one axis) and solids wholly inside others.
//! - [`Contact::Touch`]: no overlap, but triangles share a point: an edge
//!   meets a triangle on its boundary or end, or, in a common plane, a
//!   corner lies in or on the other triangle or two edges meet. A surface
//!   and its image that share the `YDUPLICATE` plane touch.
//!
//! Zero-area triangles (which closed solids don't have) meet nothing.
//! Signs come from `f64` orientation determinants. They are exact for the
//! contacts that matter here, where the touching points share a coordinate
//! plane (the `YDUPLICATE` cap, generated boxes); a centroid is computed
//! as `a + ((b - a) + (c - a)) / 3`, so it stays exactly on such a plane.
//!
//! Triangle pairs are pruned by bounding boxes: solids whose boxes are
//! apart are skipped, and within a pair only triangles whose boxes meet are
//! compared (a sweep along x).

use crate::solids::NamedSolid;
use volar_io::stl::Triangle;
use volar_math::Portable;

type P = [f64; 3];

/// How two triangles, or two solids, meet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Contact {
    /// They share points, but neither crosses the other.
    Touch,
    /// One passes through the other.
    Overlap,
}

/// Two solids that meet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SolidPair {
    /// The first solid (index into the list), the smaller index.
    pub first: usize,
    /// The second solid.
    pub second: usize,
    /// How they meet.
    pub contact: Contact,
    /// What shows it.
    pub witness: Witness,
}

/// What shows a contact.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Witness {
    /// The first triangle pair (first solid's, second's) with the contact:
    /// in the first list's order, then the second's.
    Triangles(usize, usize),
    /// No triangle pair crosses, but this point of a triangle of one solid
    /// is strictly inside the other.
    Inside {
        /// The point belongs to the first solid (else the second).
        of_first: bool,
        /// Its triangle in that solid.
        triangle: usize,
        /// The point.
        point: [f64; 3],
    },
}

fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: P, b: P) -> P {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Sign of `(b - a) x (c - a) . (d - a)`: positive when `d` is on the side
/// of plane `abc` that its right-hand normal points to.
pub fn orient3d(a: P, b: P, c: P, d: P) -> i8 {
    sign(dot(cross(sub(b, a), sub(c, a)), sub(d, a)))
}

fn sign(x: f64) -> i8 {
    if x > 0.0 {
        1
    } else if x < 0.0 {
        -1
    } else {
        0
    }
}

/// The edge `p q` against triangle `t`: `Some(Overlap)` when it passes
/// strictly through the triangle's inside, `Some(Touch)` when it meets it
/// otherwise (not in its plane), `None` when apart or in its plane.
fn edge_through(p: P, q: P, t: &[P; 3]) -> Option<Contact> {
    let [a, b, c] = *t;
    let (sp, sq) = (orient3d(a, b, c, p), orient3d(a, b, c, q));
    if sp * sq > 0 || (sp == 0 && sq == 0) {
        return None;
    }
    let s = [
        orient3d(p, q, a, b),
        orient3d(p, q, b, c),
        orient3d(p, q, c, a),
    ];
    let all_pos = s.iter().all(|&x| x >= 0);
    let all_neg = s.iter().all(|&x| x <= 0);
    if !(all_pos || all_neg) || s == [0, 0, 0] {
        return None;
    }
    if sp * sq < 0 && s.iter().all(|&x| x != 0) {
        Some(Contact::Overlap)
    } else {
        Some(Contact::Touch)
    }
}

fn orient2d(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> i8 {
    sign((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]))
}

fn on_segment2d(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> bool {
    p[0] >= a[0].min(b[0])
        && p[0] <= a[0].max(b[0])
        && p[1] >= a[1].min(b[1])
        && p[1] <= a[1].max(b[1])
}

fn segments_meet2d(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    let (o1, o2) = (orient2d(a, b, c), orient2d(a, b, d));
    let (o3, o4) = (orient2d(c, d, a), orient2d(c, d, b));
    if o1 * o2 < 0 && o3 * o4 < 0 {
        return true;
    }
    (o1 == 0 && on_segment2d(c, a, b))
        || (o2 == 0 && on_segment2d(d, a, b))
        || (o3 == 0 && on_segment2d(a, c, d))
        || (o4 == 0 && on_segment2d(b, c, d))
}

fn in_triangle2d(p: [f64; 2], t: &[[f64; 2]; 3]) -> bool {
    let s = [
        orient2d(t[0], t[1], p),
        orient2d(t[1], t[2], p),
        orient2d(t[2], t[0], p),
    ];
    (s.iter().all(|&x| x >= 0) || s.iter().all(|&x| x <= 0)) && s != [0, 0, 0]
}

/// Whether two triangles in one plane share a point.
fn coplanar_meet(u: &[P; 3], v: &[P; 3]) -> bool {
    let n = cross(sub(u[1], u[0]), sub(u[2], u[0]));
    // Drop the axis the normal leans on most.
    let drop = (0..3)
        .max_by(|&i, &j| n[i].abs().total_cmp(&n[j].abs()))
        .unwrap_or(2);
    let keep: Vec<usize> = (0..3).filter(|&i| i != drop).collect();
    let flat = |p: P| [p[keep[0]], p[keep[1]]];
    let (u2, v2) = (u.map(flat), v.map(flat));
    if u2.iter().any(|&p| in_triangle2d(p, &v2)) || v2.iter().any(|&p| in_triangle2d(p, &u2)) {
        return true;
    }
    (0..3).any(|i| (0..3).any(|j| segments_meet2d(u2[i], u2[(i + 1) % 3], v2[j], v2[(j + 1) % 3])))
}

/// How triangles `u` and `v` meet (see the module help), `None` when apart.
pub fn triangle_contact(u: &Triangle, v: &Triangle) -> Option<Contact> {
    let (a, b) = (&u.vertices, &v.vertices);
    if u.normal() == [0.0; 3] || v.normal() == [0.0; 3] {
        return None;
    }
    let mut best = None;
    for (s, t) in [(a, b), (b, a)] {
        for i in 0..3 {
            match edge_through(s[i], s[(i + 1) % 3], t) {
                Some(Contact::Overlap) => return Some(Contact::Overlap),
                Some(Contact::Touch) => best = Some(Contact::Touch),
                None => {}
            }
        }
    }
    if best.is_none() {
        let coplanar = b.iter().all(|&p| orient3d(a[0], a[1], a[2], p) == 0);
        if coplanar && coplanar_meet(a, b) {
            best = Some(Contact::Touch);
        }
    }
    best
}

type Bbox = [[f64; 3]; 2];

fn bbox(t: &Triangle) -> Bbox {
    let mut lo = t.vertices[0];
    let mut hi = t.vertices[0];
    for p in &t.vertices[1..] {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    [lo, hi]
}

fn boxes_meet(a: &Bbox, b: &Bbox) -> bool {
    (0..3).all(|k| a[0][k] <= b[1][k] && b[0][k] <= a[1][k])
}

fn union(boxes: &[Bbox]) -> Option<Bbox> {
    let mut it = boxes.iter();
    let mut u = *it.next()?;
    for b in it {
        for k in 0..3 {
            u[0][k] = u[0][k].min(b[0][k]);
            u[1][k] = u[1][k].max(b[1][k]);
        }
    }
    Some(u)
}

/// How triangle lists `s` and `t` meet: the strongest contact of any
/// triangle pair and the first pair (in `s`'s order, then `t`'s) with it.
pub fn triangles_contact(s: &[Triangle], t: &[Triangle]) -> Option<(Contact, (usize, usize))> {
    let sb: Vec<Bbox> = s.iter().map(bbox).collect();
    let tb: Vec<Bbox> = t.iter().map(bbox).collect();
    let (Some(su), Some(tu)) = (union(&sb), union(&tb)) else {
        return None;
    };
    if !boxes_meet(&su, &tu) {
        return None;
    }
    // t's triangles by their smallest x.
    let mut order: Vec<usize> = (0..t.len()).collect();
    order.sort_by(|&i, &j| tb[i][0][0].total_cmp(&tb[j][0][0]));
    let mut best: Option<(Contact, (usize, usize))> = None;
    for (i, b) in sb.iter().enumerate() {
        if !boxes_meet(b, &tu) {
            continue;
        }
        for &j in &order {
            if tb[j][0][0] > b[1][0] {
                break;
            }
            if !boxes_meet(b, &tb[j]) {
                continue;
            }
            if let Some(c) = triangle_contact(&s[i], &t[j]) {
                let better = match best {
                    None => true,
                    Some((bc, (bi, bj))) => c > bc || (c == bc && (i, j) < (bi, bj)),
                };
                if better {
                    best = Some((c, (i, j)));
                }
            }
        }
        // An overlap in row i beats every later row.
        if matches!(best, Some((Contact::Overlap, _))) {
            break;
        }
    }
    best
}

/// The solid angle of triangle `t` seen from `p`, over 4 pi (Van Oosterom
/// and Strackee): positive when `p` is behind the triangle's right-hand
/// normal, so a closed outward solid's parts add to 1 inside.
fn winding_part(p: P, t: &[P; 3]) -> f64 {
    let [a, b, c] = t.map(|v| sub(v, p));
    let (la, lb, lc) = (dot(a, a).sqrt(), dot(b, b).sqrt(), dot(c, c).sqrt());
    let num = dot(a, cross(b, c));
    let den = la * lb * lc + dot(a, b) * lc + dot(b, c) * la + dot(c, a) * lb;
    // Seen from inside, an outward triangle's corners run clockwise
    // (`num > 0`): it counts positive then.
    2.0 * num.patan2(den) / (4.0 * std::f64::consts::PI)
}

/// Whether `p` lies on triangle `t` (in its plane, inside or on its
/// boundary).
fn on_triangle(p: P, t: &[P; 3]) -> bool {
    if orient3d(t[0], t[1], t[2], p) != 0 {
        return false;
    }
    let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
    let drop = (0..3)
        .max_by(|&i, &j| n[i].abs().total_cmp(&n[j].abs()))
        .unwrap_or(2);
    let keep: Vec<usize> = (0..3).filter(|&i| i != drop).collect();
    let flat = |q: P| [q[keep[0]], q[keep[1]]];
    let s = [
        orient2d(flat(t[0]), flat(t[1]), flat(p)),
        orient2d(flat(t[1]), flat(t[2]), flat(p)),
        orient2d(flat(t[2]), flat(t[0]), flat(p)),
    ];
    s.iter().all(|&x| x >= 0) || s.iter().all(|&x| x <= 0)
}

/// Whether `p` is strictly inside the closed, outward triangles `t`: on
/// none of them, with a winding number above 3/4.
pub fn strictly_inside(p: [f64; 3], t: &[Triangle]) -> bool {
    if t.iter()
        .any(|tri| tri.normal() != [0.0; 3] && on_triangle(p, &tri.vertices))
    {
        return false;
    }
    let w: f64 = t.iter().map(|tri| winding_part(p, &tri.vertices)).sum();
    w > 0.75
}

/// A triangle's corners and centroid `a + ((b - a) + (c - a)) / 3`.
fn sample_points(t: &Triangle) -> [P; 4] {
    let [a, b, c] = t.vertices;
    let g = std::array::from_fn(|k| a[k] + ((b[k] - a[k]) + (c[k] - a[k])) / 3.0);
    [a, b, c, g]
}

/// The first sample point of `s` (by triangle, then corners and centroid)
/// strictly inside `t`, with its triangle.
fn first_inside(s: &[Triangle], t: &[Triangle]) -> Option<(usize, P)> {
    let tu = union(&t.iter().map(bbox).collect::<Vec<_>>())?;
    for (i, tri) in s.iter().enumerate() {
        for p in sample_points(tri) {
            if (0..3).all(|k| tu[0][k] < p[k] && p[k] < tu[1][k]) && strictly_inside(p, t) {
                return Some((i, p));
            }
        }
    }
    None
}

/// How two closed solids' triangles `s` and `t` meet (see the module help)
/// and what shows it.
pub fn solids_contact(s: &[Triangle], t: &[Triangle]) -> Option<(Contact, Witness)> {
    let pair = triangles_contact(s, t);
    if let Some((Contact::Overlap, (i, j))) = pair {
        return Some((Contact::Overlap, Witness::Triangles(i, j)));
    }
    if pair.is_some() || boxes_meet_all(s, t) {
        if let Some((triangle, point)) = first_inside(s, t) {
            let w = Witness::Inside {
                of_first: true,
                triangle,
                point,
            };
            return Some((Contact::Overlap, w));
        }
        if let Some((triangle, point)) = first_inside(t, s) {
            let w = Witness::Inside {
                of_first: false,
                triangle,
                point,
            };
            return Some((Contact::Overlap, w));
        }
    }
    pair.map(|(c, (i, j))| (c, Witness::Triangles(i, j)))
}

fn boxes_meet_all(s: &[Triangle], t: &[Triangle]) -> bool {
    let su = union(&s.iter().map(bbox).collect::<Vec<_>>());
    let tu = union(&t.iter().map(bbox).collect::<Vec<_>>());
    matches!((su, tu), (Some(a), Some(b)) if boxes_meet(&a, &b))
}

/// Every pair of `solids` that meets, in index order.
pub fn solid_contacts(solids: &[NamedSolid]) -> Vec<SolidPair> {
    let mut out = Vec::new();
    for i in 0..solids.len() {
        for j in i + 1..solids.len() {
            if let Some((contact, witness)) =
                solids_contact(&solids[i].triangles, &solids[j].triangles)
            {
                out.push(SolidPair {
                    first: i,
                    second: j,
                    contact,
                    witness,
                });
            }
        }
    }
    out
}
