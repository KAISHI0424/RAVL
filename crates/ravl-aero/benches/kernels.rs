//! Benchmarks of RAVL's numerical kernels (T047): run with `cargo bench -p ravl-aero`.
//!
//! The lattices and matrices are fixed pseudo-random data (Park-Miller, as the
//! Fortran probes), so runs are comparable over time.

use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use ravl_aero::{
    BodyLine, CoreSize, FieldPoint, Horseshoe, ImagePlanes, Lu, UNIT_COMPONENTS, cdcl, srdset,
    vinfab, vorvelc, vsrd, vsrd_par, vvor, vvor_par,
};
use ravl_geom::Vec3;

/// Park-Miller generator, values in (-1, 1).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 = self.0 * 48271 % 2_147_483_647;
        2.0 * self.0 as f64 / 2_147_483_647.0 - 1.0
    }
}

/// A wing-like lattice: `n` horseshoes in spanwise strips of 8 chordwise
/// vortices, with control points at 3/4 of each panel.
fn lattice(n: usize) -> (Vec<Horseshoe>, Vec<FieldPoint>) {
    let nstrip = n.div_ceil(8);
    let width = 5.0 / nstrip as f64;
    let mut vortices = Vec::with_capacity(n);
    let mut points = Vec::with_capacity(n);
    for k in 0..n {
        let (strip, row) = ((k / 8) as f64, (k % 8) as f64);
        let x = 0.125 * row + 0.03125;
        let a = Vec3::new(x, strip * width, 0.0);
        let b = Vec3::new(x, (strip + 1.0) * width, 0.0);
        vortices.push(Horseshoe {
            a,
            b,
            component: 1,
            chord: 1.0,
        });
        let r = Vec3::new(x + 0.09375, (strip + 0.5) * width, 0.0);
        points.push(FieldPoint { r, component: 1 });
    }
    (vortices, points)
}

/// A diagonally dominant `n` x `n` matrix, row by row, and a right-hand side.
fn system(n: usize) -> (Vec<f64>, Vec<f64>) {
    let mut rng = Rng(1_414_213);
    let mut a: Vec<f64> = (0..n * n).map(|_| rng.next()).collect();
    for i in 0..n {
        a[i * n + i] += n as f64;
    }
    let b = (0..n).map(|_| rng.next()).collect();
    (a, b)
}

fn bench_point_kernels(c: &mut Criterion) {
    let p = Vec3::new(0.3, 0.2, 0.1);
    let (a, b) = (Vec3::new(0.0, -0.5, 0.0), Vec3::new(0.05, 0.5, 0.02));
    c.bench_function("vorvelc/bound", |bch| {
        bch.iter(|| vorvelc(black_box(p), true, black_box(a), black_box(b), 0.8, 1e-4))
    });
    c.bench_function("vorvelc/trailing_only", |bch| {
        bch.iter(|| vorvelc(black_box(p), false, black_box(a), black_box(b), 0.8, 1e-4))
    });
    c.bench_function("vinfab", |bch| {
        bch.iter(|| vinfab(black_box(0.1), black_box(-0.05)))
    });
    let polar = [-0.6, 0.012, 0.3, 0.008, 1.4, 0.02];
    c.bench_function("cdcl", |bch| {
        bch.iter(|| cdcl(black_box(&polar), black_box(0.7)))
    });
}

fn bench_vvor(c: &mut Criterion) {
    let planes = ImagePlanes {
        iysym: 1,
        ysym: 0.0,
        izsym: 0,
        zsym: 0.0,
    };
    let core = CoreSize {
        chord_fraction: 0.0,
        width_fraction: 2.0,
    };
    let mut group = c.benchmark_group("vvor");
    group.sample_size(10);
    for n in [96, 480] {
        let (v, p) = lattice(n);
        // Fixture check: every influence is finite and the parallel result
        // equals the serial one.
        let ser = vvor(0.9, &planes, &core, &v, &p, true);
        assert!(
            ser.iter().all(|w| w.is_finite()),
            "lattice {n} gives a non-finite influence"
        );
        assert_eq!(ser, vvor_par(0.9, &planes, &core, &v, &p, true));
        group.bench_with_input(BenchmarkId::new("serial", n), &n, |bch, _| {
            bch.iter(|| vvor(0.9, &planes, &core, black_box(&v), black_box(&p), true))
        });
        group.bench_with_input(BenchmarkId::new("parallel", n), &n, |bch, _| {
            bch.iter(|| vvor_par(0.9, &planes, &core, black_box(&v), black_box(&p), true))
        });
    }
    group.finish();
}

/// Two fuselage-like bodies of `nodes` nodes each (a pod on the centre line
/// and one off it), with SRDSET strengths, and `npoints` field points around
/// them.
fn bodies(nodes: usize, npoints: usize) -> (Vec<BodyLine>, Vec<Vec3>) {
    let mut lines: Vec<BodyLine> = [0.0, 1.5]
        .iter()
        .map(|&y| {
            let x: Vec<f64> = (0..nodes)
                .map(|i| 4.0 * i as f64 / (nodes - 1) as f64)
                .collect();
            BodyLine {
                nodes: x.iter().map(|&x| Vec3::new(x, y, 0.0)).collect(),
                radii: x
                    .iter()
                    .map(|&x| 0.3 * (x * (4.0 - x) / 4.0).sqrt())
                    .collect(),
                strengths: Vec::new(),
            }
        })
        .collect();
    srdset(0.9, Vec3::new(1.0, 0.0, 0.0), 1, &mut lines);
    let mut rng = Rng(7);
    let points = (0..npoints)
        .map(|_| Vec3::new(3.0 * rng.next() + 2.0, 3.0 * rng.next(), rng.next()))
        .collect();
    (lines, points)
}

fn bench_vsrd(c: &mut Criterion) {
    let planes = ImagePlanes {
        iysym: 1,
        ysym: 0.0,
        izsym: 0,
        zsym: 0.0,
    };
    let mut group = c.benchmark_group("vsrd");
    group.sample_size(10);
    for npoints in [100, 1000] {
        let (lines, p) = bodies(40, npoints);
        // Fixture check: every velocity is finite and the parallel result
        // equals the serial one.
        let ser = vsrd(0.9, &planes, 0.25, &lines, &p, UNIT_COMPONENTS);
        assert!(ser.iter().all(|w| w.is_finite()), "{npoints} points");
        assert_eq!(
            ser,
            vsrd_par(0.9, &planes, 0.25, &lines, &p, UNIT_COMPONENTS)
        );
        group.bench_with_input(BenchmarkId::new("serial", npoints), &npoints, |bch, _| {
            bch.iter(|| vsrd(0.9, &planes, 0.25, black_box(&lines), black_box(&p), 6))
        });
        group.bench_with_input(BenchmarkId::new("parallel", npoints), &npoints, |bch, _| {
            bch.iter(|| vsrd_par(0.9, &planes, 0.25, black_box(&lines), black_box(&p), 6))
        });
    }
    group.finish();
}

fn bench_lu(c: &mut Criterion) {
    let mut group = c.benchmark_group("lu");
    group.sample_size(10);
    for n in [100, 500, 1000] {
        let (a, b) = system(n);
        group.bench_with_input(BenchmarkId::new("factor", n), &n, |bch, &n| {
            bch.iter(|| Lu::from_rows(n, black_box(&a)).unwrap())
        });
        let lu = Lu::from_rows(n, &a).unwrap();
        // Fixture check: the solution satisfies the system to rounding.
        let x = lu.solve(&b).unwrap();
        for (row, bi) in a.chunks(n).zip(&b) {
            let ax: f64 = row.iter().zip(&x).map(|(a, x)| a * x).sum();
            assert!(
                (ax - bi).abs() <= 1e-12 * n as f64,
                "residual {} at n = {n}",
                ax - bi
            );
        }
        group.bench_with_input(BenchmarkId::new("solve", n), &n, |bch, _| {
            bch.iter(|| lu.solve(black_box(&b)).unwrap())
        });
    }
    group.finish();
}

criterion_group!(
    kernels,
    bench_point_kernels,
    bench_vvor,
    bench_vsrd,
    bench_lu
);
criterion_main!(kernels);
