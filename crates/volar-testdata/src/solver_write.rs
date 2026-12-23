//! Writer for the solver dumps (T838): [`write_solver`] prints a
//! [`SolverDump`] in the format `tools/solverdump/solverdump.f` writes,
//! so `write_solver(&parse_solver(text)?) == text` byte for byte shows
//! that the parser keeps every value (and every comment and AVL message,
//! in place).

use std::fmt::Write as _;

use crate::solver::{
    DerivRow, FarFieldRow, FlightState, ForceRow, SolverDump, SpanRow, TotalRow, solver_rows,
};

/// A number as Fortran's `ES25.16E3` edit descriptor writes it: 17
/// significant digits, a three-digit exponent, right-justified in 25
/// columns (`  1.0000000000000000E+000`).
#[must_use]
pub fn es25_16e3(v: f64) -> String {
    if v.is_nan() {
        return format!("{:>25}", "NaN");
    }
    if v.is_infinite() {
        return format!("{:>25}", if v > 0.0 { "Infinity" } else { "-Infinity" });
    }
    let s = format!("{v:.16e}");
    let (mant, exp) = s.split_once('e').expect("Rust's exponent format");
    let e: i32 = exp.parse().expect("an integer exponent");
    let sign = if e < 0 { '-' } else { '+' };
    format!("{:>25}", format!("{mant}E{sign}{:03}", e.abs()))
}

/// The lines of a dump, with the comments and messages put back after the
/// number of rows they followed.
struct Out<'a> {
    text: String,
    rows: usize,
    other: &'a [(usize, String)],
    next: usize,
}

impl Out<'_> {
    fn flush(&mut self) {
        while let Some((at, line)) = self.other.get(self.next) {
            if *at > self.rows {
                break;
            }
            self.text.push_str(line);
            self.text.push('\n');
            self.next += 1;
        }
    }

    /// `KEY i j ... x y ...` as `(A,n(1X,I0),mES25.16E3)` writes it.
    fn row(&mut self, key: &str, ints: &[usize], reals: &[f64]) {
        self.flush();
        self.text.push_str(key);
        for i in ints {
            let _ = write!(self.text, " {i}");
        }
        for &x in reals {
            self.text.push_str(&es25_16e3(x));
        }
        self.text.push('\n');
        self.rows += 1;
    }
}

fn force(r: &ForceRow) -> Vec<f64> {
    let mut v = Vec::with_capacity(9);
    v.extend(r.cf);
    v.extend(r.cm);
    v.extend([r.cl, r.cd, r.cy]);
    v
}

fn total(r: &TotalRow) -> Vec<f64> {
    let mut v = force(&r.force);
    v.push(r.cdv);
    v
}

fn deriv(r: &DerivRow) -> Vec<f64> {
    let mut v = force(&r.force);
    v.push(r.cnc);
    v
}

fn span(r: &SpanRow) -> [f64; 9] {
    [
        r.cnc, r.cl, r.cd, r.cm_c4, r.ca, r.cn, r.cl_perp, r.cl_local, r.cm_le,
    ]
}

fn state(s: &FlightState) -> Vec<f64> {
    let mut v = vec![s.alpha, s.beta];
    v.extend(s.vinf);
    v.extend(s.wrot);
    v
}

fn far(r: &FarFieldRow) -> [f64; 4] {
    [r.cl, r.cy, r.cd, r.spanef]
}

fn with(first: f64, rest: &[f64]) -> Vec<f64> {
    let mut v = vec![first];
    v.extend_from_slice(rest);
    v
}

fn pair(a: [f64; 3], b: [f64; 3]) -> Vec<f64> {
    a.into_iter().chain(b).collect()
}

/// Every `(n, j)` row of a table indexed `table[n][j]`, 1-based.
fn table<T>(o: &mut Out, key: &str, t: &[Vec<T>], vals: impl Fn(&T) -> Vec<f64>) {
    for (n, rows) in t.iter().enumerate() {
        for (j, r) in rows.iter().enumerate() {
            o.row(key, &[n + 1, j + 1], &vals(r));
        }
    }
}

/// Every row of a list, numbered from 1.
fn list<T>(o: &mut Out, key: &str, t: &[T], vals: impl Fn(&T) -> Vec<f64>) {
    for (j, r) in t.iter().enumerate() {
        o.row(key, &[j + 1], &vals(r));
    }
}

/// The dump `d` as `tools/solverdump/solverdump.f` writes it.
#[must_use]
pub fn write_solver(d: &SolverDump) -> String {
    let mut o = Out {
        text: String::new(),
        rows: 0,
        other: &d.other_lines,
        next: 0,
    };
    let sampled = solver_rows(d.nvor);
    // SOLVER: the error flag is I1, the counts I0.
    o.flush();
    let _ = write!(
        o.text,
        "SOLVER 0 {} {} {} {} {}",
        d.nvor,
        d.nbody,
        sampled.len(),
        d.ncontrol,
        d.ndesign
    );
    for x in [d.mach, d.betm, d.xyzref[0], d.xyzref[1], d.xyzref[2]] {
        o.text.push_str(&es25_16e3(x));
    }
    o.text.push('\n');
    o.rows += 1;
    for (i, &f) in d.lvnc.iter().enumerate() {
        o.flush();
        let _ = writeln!(o.text, "LVNC {} {}", i + 1, if f { 'T' } else { 'F' });
        o.rows += 1;
    }
    for (i, (s, a)) in d.row_sums.iter().zip(&d.diagonal).enumerate() {
        o.row("AICS", &[i + 1], &[*s, *a]);
    }
    for (i, cols) in &d.rows {
        for (j, &a) in cols.iter().enumerate() {
            o.row("AIC", &[*i, j + 1], &[a]);
        }
    }
    list(&mut o, "GAM", &d.gam, |g| g.to_vec());
    table(&mut o, "GAMD", &d.gam_d, |g| g.to_vec());
    table(&mut o, "GAMG", &d.gam_g, |g| g.to_vec());
    if let Some(s) = &d.state {
        o.row("STATE", &[], &state(s));
    }
    list(&mut o, "DELCON", &d.delcon, |&x| vec![x]);
    list(&mut o, "GAMS", &d.gam_state, |(g, u)| with(*g, u));
    table(&mut o, "GAMSD", &d.gam_d_state, |&x| vec![x]);
    list(&mut o, "DELDES", &d.deldes, |&x| vec![x]);
    table(&mut o, "GAMSG", &d.gam_g_state, |&x| vec![x]);
    list(&mut o, "SRC", &d.src, |(s, b)| with(*s, b));
    list(&mut o, "VEL", &d.vel, |(c, v)| pair(*c, *v));
    list(&mut o, "VSRD", &d.vel_bodies, |(c, v)| pair(*c, *v));
    for (key, t) in [("VELU", &d.vel_u), ("VELD", &d.vel_d), ("VELG", &d.vel_g)] {
        for (n, rows) in t.iter().enumerate() {
            for (i, c, v) in rows {
                o.row(key, &[n + 1, *i], &pair(*c, *v));
            }
        }
    }
    for (k, g) in d.gdcalc.iter().enumerate() {
        o.row("GDSTATE", &[k + 1], &state(&g.state));
        for (key, t) in [("GDD", &g.gam_d), ("GDG", &g.gam_g)] {
            for (n, col) in t.iter().enumerate() {
                for (i, &x) in col.iter().enumerate() {
                    o.row(key, &[k + 1, n + 1, i + 1], &[x]);
                }
            }
        }
    }
    list(&mut o, "FSTRIP", &d.strip_forces, force);
    list(&mut o, "FSPAN", &d.strip_span, |r| span(r).to_vec());
    list(&mut o, "FSURF", &d.surface_forces, force);
    list(&mut o, "FSURFL", &d.surface_local, |r| {
        let mut v = pair(r.cf, r.cm);
        v.extend([r.cl, r.cd]);
        v
    });
    for (i, x, u) in &d.dcp {
        o.row("DCP", &[*i], &with(*x, u));
    }
    for (key, t) in [("DCPD", &d.dcp_d), ("DCPG", &d.dcp_g)] {
        for (n, rows) in t.iter().enumerate() {
            for (i, x) in rows {
                o.row(key, &[n + 1, *i], &[*x]);
            }
        }
    }
    table(&mut o, "FSTRU", &d.strip_u, deriv);
    table(&mut o, "FSTRD", &d.strip_d, deriv);
    table(&mut o, "FSTRG", &d.strip_g, deriv);
    table(&mut o, "FSURU", &d.surface_u, force);
    table(&mut o, "FSURD", &d.surface_d, force);
    table(&mut o, "FSURG", &d.surface_g, force);
    list(&mut o, "FBODY", &d.body_forces, force);
    for (j, l, v) in &d.body_dcp {
        o.row("DCPB", &[*j, *l], v);
    }
    if let Some(t) = &d.total {
        o.row("FTOT", &[], &total(t));
    }
    list(&mut o, "FTOTU", &d.total_u, force);
    list(&mut o, "FTOTD", &d.total_d, force);
    list(&mut o, "FTOTG", &d.total_g, force);
    list(&mut o, "BTOTU", &d.body_total_u, force);
    list(&mut o, "TPRT", &d.trefftz_trace, |r| {
        let mut v = pair(r.rt1, r.rt2);
        v.extend(r.rtc);
        v.extend([r.ny, r.nz]);
        v
    });
    for (j, r) in d.trefftz_vel.iter().enumerate() {
        o.row("TPV", &[j + 1], &[r.gams, r.vy, r.vz, r.dwwake]);
        let mut u = r.gams_u.to_vec();
        u.extend(r.vy_u);
        u.extend(r.vz_u);
        o.row("TPVU", &[j + 1], &u);
    }
    if let Some(f) = &d.far_field {
        o.row("TPFF", &[], &far(f));
    }
    list(&mut o, "TPFFU", &d.far_field_u, |r| far(r).to_vec());
    list(&mut o, "TPFFD", &d.far_field_d, |r| far(r).to_vec());
    list(&mut o, "TPFFG", &d.far_field_g, |r| far(r).to_vec());
    list(&mut o, "HINGE", &d.hinge, |(h, u)| with(*h, u));
    table(&mut o, "HINGED", &d.hinge_d, |&x| vec![x]);
    table(&mut o, "HINGEG", &d.hinge_g, |&x| vec![x]);
    for (i, x, u) in &d.dcp_near {
        o.row("DCPN", &[*i], &with(*x, u));
    }
    if let Some(s) = &d.second {
        o.row("S2STATE", &[], &state(&s.state));
        list(&mut o, "S2STRIP", &s.strips, force);
        if let Some(t) = &s.total {
            o.row("S2TOT", &[], &total(t));
        }
        list(&mut o, "S2TOTU", &s.total_u, force);
        for (i, x, u) in &s.dcp {
            o.row("S2DCP", &[*i], &with(*x, u));
        }
        list(&mut o, "S2HINGE", &s.hinge, |(h, u)| with(*h, u));
        if let Some(f) = &s.far_field {
            o.row("S2TPFF", &[], &far(f));
        }
        list(&mut o, "S2TOTD", &s.total_d, force);
        list(&mut o, "S2TOTG", &s.total_g, force);
        list(&mut o, "S2FBODY", &s.bodies, force);
        list(&mut o, "S2SURF", &s.surfaces, force);
        list(&mut o, "S2SPAN", &s.span, |r| span(r).to_vec());
        list(&mut o, "S2CDV", &s.strip_cdv, |&x| vec![x]);
        list(&mut o, "S2CDVS", &s.surface_cdv, |&x| vec![x]);
        if let Some(t) = &s.cdref_total {
            o.row("S3TOT", &[], &total(t));
        }
        list(&mut o, "S3TOTU", &s.cdref_total_u, force);
        if let Some(t) = &s.third_total {
            o.row("S4TOT", &[], &total(t));
        }
        list(&mut o, "S4TOTU", &s.third_total_u, force);
    }
    // Messages after the last row.
    o.rows = usize::MAX;
    o.flush();
    o.text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn es_fields_are_fortrans() {
        assert_eq!(es25_16e3(1.0), "  1.0000000000000000E+000");
        assert_eq!(es25_16e3(-0.5), " -5.0000000000000000E-001");
        assert_eq!(es25_16e3(0.0), "  0.0000000000000000E+000");
        assert_eq!(es25_16e3(-0.0), " -0.0000000000000000E+000");
        assert_eq!(es25_16e3(0.1), "  1.0000000000000001E-001");
        assert_eq!(es25_16e3(f64::MAX), "  1.7976931348623157E+308");
        assert_eq!(es25_16e3(f64::NAN).trim(), "NaN");
        assert_eq!(es25_16e3(f64::NEG_INFINITY).trim(), "-Infinity");
        for s in [es25_16e3(1.0), es25_16e3(-1e-300)] {
            assert_eq!(s.len(), 25);
        }
    }
}
