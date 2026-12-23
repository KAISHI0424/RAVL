//! T122: the theory pages in `docs/theory/` (Phase 8b).
//!
//! - Every page has the sections of `docs/theory/template.md`, in the same
//!   order, and a `# ` title on its first line.
//! - Every relative link in every page points to a file that exists.
//! - The index (`README.md`) links every page.
//! - The Fortran and documentation lines that a page cites hold the text the
//!   page says they hold, so a citation cannot silently go stale.

use std::fs;
use std::path::{Path, PathBuf};

use volar_testdata::workspace_root;

fn theory_dir() -> PathBuf {
    workspace_root().join("docs").join("theory")
}

fn read(path: &Path) -> String {
    fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
        .replace("\r\n", "\n")
}

/// The theory pages: every `.md` file except the index and the template.
fn pages() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = fs::read_dir(theory_dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "md"))
        .filter(|p| {
            let name = p.file_name().unwrap();
            name != "README.md" && name != "template.md"
        })
        .collect();
    out.sort();
    out
}

/// The `## ` section headings of a page, in order, outside fenced code blocks.
fn sections(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_fence = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if !in_fence && let Some(h) = line.strip_prefix("## ") {
            out.push(h.trim().to_string());
        }
    }
    out
}

/// The targets of the Markdown links `[text](target)` in a page, outside
/// fenced code blocks and inline code.
fn links(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_fence = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        // Drop inline code spans so `a](b)` inside backticks is not a link.
        let mut plain = String::new();
        let mut in_code = false;
        for c in line.chars() {
            if c == '`' {
                in_code = !in_code;
            } else if !in_code {
                plain.push(c);
            }
        }
        let mut rest = plain.as_str();
        while let Some(i) = rest.find("](") {
            let after = &rest[i + 2..];
            match after.find(')') {
                Some(j) => {
                    out.push(after[..j].to_string());
                    rest = &after[j + 1..];
                }
                None => {
                    out.push(after.to_string());
                    break;
                }
            }
        }
    }
    out
}

/// Problems with the relative links of the page at `page`.
fn broken_links(page: &Path, text: &str) -> Vec<String> {
    let dir = page.parent().unwrap();
    let mut bad = Vec::new();
    for target in links(text) {
        if target.starts_with("https://") || target.starts_with("http://") {
            continue;
        }
        if target.is_empty() || target.contains(' ') {
            bad.push(format!("malformed link target {target:?}"));
            continue;
        }
        let path = target.split('#').next().unwrap();
        if path.is_empty() {
            continue; // an anchor in the same page
        }
        if !dir.join(path).is_file() {
            bad.push(format!("link to missing file {target}"));
        }
    }
    bad
}

#[test]
fn template_has_the_expected_sections() {
    let template = read(&theory_dir().join("template.md"));
    assert_eq!(
        sections(&template),
        [
            "In short",
            "Theory",
            "How AVL does it",
            "In VOLAR",
            "Checks",
            "Differences found",
            "References"
        ]
    );
}

#[test]
fn every_page_follows_the_template() {
    let wanted = sections(&read(&theory_dir().join("template.md")));
    let pages = pages();
    assert!(!pages.is_empty(), "no theory pages found");
    for page in pages {
        let text = read(&page);
        assert!(
            text.starts_with("# "),
            "{}: first line must be a `# ` title",
            page.display()
        );
        assert_eq!(sections(&text), wanted, "{}: sections", page.display());
    }
}

#[test]
fn every_relative_link_resolves() {
    let dir = theory_dir();
    let mut files = pages();
    files.push(dir.join("README.md"));
    files.push(dir.join("template.md"));
    let mut bad = Vec::new();
    for f in &files {
        for b in broken_links(f, &read(f)) {
            bad.push(format!("{}: {b}", f.display()));
        }
    }
    assert!(bad.is_empty(), "broken links:\n{}", bad.join("\n"));
}

#[test]
fn index_links_every_page() {
    let index = links(&read(&theory_dir().join("README.md")));
    for page in pages() {
        let name = page.file_name().unwrap().to_str().unwrap().to_string();
        assert!(
            index.contains(&name),
            "README.md does not link {name}; add it to the page table"
        );
    }
    assert!(index.contains(&"template.md".to_string()));
}

/// A line that a page cites: the page, the file (relative to the workspace),
/// the 1-based line number the page names, and text that line must contain.
const CITATIONS: &[(&str, &str, usize, &str)] = &[
    // (page, file, line, text)
    (
        "input-files-and-units.md",
        "reference/avl-3.52/avl_doc-AVL350-04242025.txt",
        255,
        "Coordinate system",
    ),
    (
        "input-files-and-units.md",
        "reference/avl-3.52/avl_doc-AVL350-04242025.txt",
        266,
        "Lunit",
    ),
    (
        "input-files-and-units.md",
        "reference/avl-3.52/avl_doc-AVL350-04242025.txt",
        300,
        "Sref  = reference area",
    ),
    (
        "input-files-and-units.md",
        "reference/avl-3.52/avl_doc-AVL350-04242025.txt",
        321,
        "Sref and Bref are assumed to correspond to the total geometry",
    ),
    (
        "input-files-and-units.md",
        "reference/avl-3.52/avl_doc-AVL350-04242025.txt",
        1227,
        "Ixx     Iyy    Izz     Ixy   Ixz   Iyz",
    ),
    (
        "input-files-and-units.md",
        "reference/avl-3.52/avl_doc-AVL350-04242025.txt",
        1248,
        "Units",
    ),
    (
        "input-files-and-units.md",
        "reference/avl-3.52/avl_doc-AVL350-04242025.txt",
        1290,
        "Ixz  =  int  x y  dm",
    ),
    (
        "input-files-and-units.md",
        "reference/avl-3.52/avl_doc-AVL350-04242025.txt",
        1291,
        "Iyz  =  int  x y  dm",
    ),
    (
        "input-files-and-units.md",
        "reference/avl-3.52/avl_doc-AVL350-04242025.txt",
        1323,
        "Ixx    Iyy    Izz    Ixz    Ixy    Iyz",
    ),
    (
        "input-files-and-units.md",
        "reference/avl-3.52/avl_doc-AVL350-04242025.txt",
        1672,
        "Stability axes x,y,z, are tilted up by the angle alpha",
    ),
    (
        "input-files-and-units.md",
        "reference/avl-3.52/avl_doc-AVL350-04242025.txt",
        1679,
        "Q = 0.5 rho V^2",
    ),
    (
        "input-files-and-units.md",
        "reference/avl-3.52/avl_doc-AVL350-04242025.txt",
        1694,
        "Body axes     Stability axes",
    ),
    (
        "input-files-and-units.md",
        "reference/avl-3.52/avl_doc-AVL350-04242025.txt",
        1751,
        "A = Bref / Sref",
    ),
    (
        "input-files-and-units.md",
        "reference/avl-3.52/src/atpforc.f",
        348,
        "AR = BREF**2 / SREF",
    ),
    (
        "input-files-and-units.md",
        "reference/avl-3.52/src/atpforc.f",
        365,
        "SPANEF = (CLFF**2 + CYFF**2)/ (PI * AR * CDFF)",
    ),
    (
        "input-files-and-units.md",
        "reference/avl-3.52/src/amass.f",
        244,
        "Ixyi = FAC(8)*RINP(8)",
    ),
    (
        "input-files-and-units.md",
        "reference/avl-3.52/src/amass.f",
        237,
        "mi = FAC(1)*RINP(1)",
    ),
    (
        "input-files-and-units.md",
        "reference/avl-3.52/src/amass.f",
        246,
        "Iyzi = FAC(10)*RINP(10)",
    ),
    (
        "input-files-and-units.md",
        "reference/avl-3.52/src/amass.f",
        291,
        "RMASS0 = mass * UNITM",
    ),
    (
        "input-files-and-units.md",
        "reference/avl-3.52/src/amass.f",
        307,
        "XYZMASS0(3) = zcg * UNITL",
    ),
    (
        "input-files-and-units.md",
        "reference/avl-3.52/avl_doc-AVL350-04242025.txt",
        1687,
        "Cn = M_z / (Q Sref Bref)",
    ),
    (
        "input-files-and-units.md",
        "reference/avl-3.52/src/amode.f",
        877,
        "SREFD = SREF*UNITL**2",
    ),
    (
        "input-files-and-units.md",
        "reference/avl-3.52/src/amode.f",
        879,
        "CREFD = CREF*UNITL",
    ),
    (
        "input-files-and-units.md",
        "reference/avl-3.52/src/amode.f",
        480,
        "WROT(1) = PARVAL(IPROTX,IR)*2.0/BREF",
    ),
    (
        "input-files-and-units.md",
        "reference/avl-3.52/src/aoper.f",
        1053,
        "WROT(1) = CONVAL(ICROTX,IR)*2./BREF",
    ),
    (
        "horseshoe-vortex.md",
        "reference/avl-3.52/src/aic.f",
        508,
        "SUBROUTINE VORVELC",
    ),
    (
        "horseshoe-vortex.md",
        "reference/avl-3.52/src/aic.f",
        511,
        "Same as VORVEL, with finite core radius",
    ),
    (
        "horseshoe-vortex.md",
        "reference/avl-3.52/src/aic.f",
        516,
        "Vtan = Gam/2*pi . r/sqrt(r^4 +rcore^4)",
    ),
    (
        "horseshoe-vortex.md",
        "reference/avl-3.52/src/aic.f",
        523,
        "DATA PI4INV  / 0.079577472 /",
    ),
    (
        "horseshoe-vortex.md",
        "reference/avl-3.52/src/aic.f",
        526,
        "A(1) = (X1 - X)/BETA",
    ),
    (
        "horseshoe-vortex.md",
        "reference/avl-3.52/src/aic.f",
        548,
        "IF (LBOUND  .AND.  AMAG*BMAG .NE. 0.0) THEN",
    ),
    (
        "horseshoe-vortex.md",
        "reference/avl-3.52/src/aic.f",
        565,
        "T = (  (BSQ-ADB)/SQRT(SQRT(BSQ**2+RCORE4))",
    ),
    (
        "horseshoe-vortex.md",
        "reference/avl-3.52/src/aic.f",
        584,
        "T = - (1.0 - ADX/AMAG) / SQRT(RSQ**2 + RCORE4)",
    ),
    (
        "horseshoe-vortex.md",
        "reference/avl-3.52/src/aic.f",
        599,
        "T =   (1.0 - BDX/BMAG) / SQRT(RSQ**2 + RCORE4)",
    ),
    (
        "horseshoe-vortex.md",
        "reference/avl-3.52/src/aic.f",
        605,
        "U = U*PI4INV / BETA",
    ),
    (
        "horseshoe-vortex.md",
        "reference/avl-3.52/src/aic.f",
        22,
        "SUBROUTINE VVOR(",
    ),
    (
        "horseshoe-vortex.md",
        "reference/avl-3.52/src/aic.f",
        99,
        "RCORE = 0.0001*DSYZ",
    ),
    (
        "horseshoe-vortex.md",
        "reference/avl-3.52/src/aic.f",
        103,
        "RCORE = MAX( VRCOREC*CHORDV(J) , VRCOREW*DSYZ )",
    ),
    (
        "horseshoe-vortex.md",
        "reference/avl-3.52/src/aic.f",
        138,
        "CALL VORVELC(X,Y,Z,LBOUND,",
    ),
    (
        "horseshoe-vortex.md",
        "reference/avl-3.52/src/aic.f",
        140,
        "RV1(1,J),YOFF-RV1(2,J),RV1(3,J),",
    ),
    (
        "horseshoe-vortex.md",
        "reference/avl-3.52/avl_doc-AVL350-04242025.txt",
        341,
        "VRCOREW = vortex core scaling factor based on strip width (default 2.0)",
    ),
    (
        "cdcl-drag-polar.md",
        "reference/avl-3.52/src/cdcl.f",
        21,
        "subroutine cdcl(cdclpol,cl,cd,cd_cl)",
    ),
    (
        "cdcl-drag-polar.md",
        "reference/avl-3.52/src/cdcl.f",
        59,
        "data  clinc, cdinc / 0.2, 0.0500 /",
    ),
    (
        "cdcl-drag-polar.md",
        "reference/avl-3.52/src/cdcl.f",
        76,
        "make the slopes smooth at the stall joins",
    ),
    (
        "cdcl-drag-polar.md",
        "reference/avl-3.52/src/cdcl.f",
        77,
        "cdx1 =  2.0*(cdmin-cd0)*(clmin-cl0)/(clmin-cl0)**2",
    ),
    (
        "cdcl-drag-polar.md",
        "reference/avl-3.52/src/cdcl.f",
        78,
        "cdx2 =  2.0*(cdmax-cd0)*(clmax-cl0)/(clmax-cl0)**2",
    ),
    (
        "cdcl-drag-polar.md",
        "reference/avl-3.52/src/cdcl.f",
        88,
        "- cdx1                /(clmin-cl0)",
    ),
    (
        "cdcl-drag-polar.md",
        "reference/avl-3.52/src/cdcl.f",
        93,
        "cd = cd0",
    ),
    (
        "cdcl-drag-polar.md",
        "reference/avl-3.52/src/cdcl.f",
        100,
        "cd = cd0",
    ),
    (
        "cdcl-drag-polar.md",
        "reference/avl-3.52/src/cdcl.f",
        111,
        "+ cdx2                /(clmax-cl0)",
    ),
    (
        "cdcl-drag-polar.md",
        "reference/avl-3.52/avl_doc-AVL350-04242025.txt",
        612,
        "CDCL                         |  (keyword)",
    ),
    (
        "cdcl-drag-polar.md",
        "reference/avl-3.52/avl_doc-AVL350-04242025.txt",
        618,
        "The function is parabolic between CL1..CL2 and",
    ),
    (
        "cdcl-drag-polar.md",
        "reference/avl-3.52/avl_doc-AVL350-04242025.txt",
        619,
        "with rapid increases in CD below CL1 and above CL3",
    ),
    (
        "cdcl-drag-polar.md",
        "reference/avl-3.52/avl_doc-AVL350-04242025.txt",
        1005,
        "the CDCL declaration on any surface",
    ),
];

#[test]
fn cited_lines_hold_the_cited_text() {
    let root = workspace_root();
    let mut bad = Vec::new();
    for (page, file, line, want) in CITATIONS {
        // The page must still cite this line number.
        let page_text = read(&theory_dir().join(page));
        assert!(
            page_text.contains(&line.to_string()),
            "{page} no longer cites line {line}; update CITATIONS"
        );
        let text = read(&root.join(file));
        let got = text.lines().nth(line - 1).unwrap_or("");
        if !got.contains(want) {
            bad.push(format!("{file}:{line}: want {want:?}, got {got:?}"));
        }
    }
    assert!(bad.is_empty(), "stale citations:\n{}", bad.join("\n"));
}

// The checkers themselves must catch bad input.

#[test]
fn links_are_found_outside_code_only() {
    let text =
        "See [a](a.md) and [b](../b.md#x).\n`[c](c.md)`\n```\n[d](d.md)\n```\n[e](https://x.org)";
    assert_eq!(links(text), ["a.md", "../b.md#x", "https://x.org"]);
}

#[test]
fn broken_links_are_reported() {
    let page = theory_dir().join("input-files-and-units.md");
    let text = "[ok](template.md) [anchor](#theory) [web](https://x.org) \
                [gone](no-such-page.md) [gone2](../../nope/x.rs#L3) [sp](a b.md) [empty]()";
    assert_eq!(
        broken_links(&page, text),
        [
            "link to missing file no-such-page.md",
            "link to missing file ../../nope/x.rs#L3",
            "malformed link target \"a b.md\"",
            "malformed link target \"\"",
        ]
    );
}

#[test]
fn sections_ignore_fenced_code() {
    let text = "# T\n## One\n```\n## Not a section\n```\n## Two\n### Sub\n";
    assert_eq!(sections(text), ["One", "Two"]);
}

#[test]
fn a_page_with_sections_out_of_order_is_caught() {
    let wanted = sections(&read(&theory_dir().join("template.md")));
    let mut swapped = wanted.clone();
    swapped.swap(0, 1);
    let text: String = swapped.iter().map(|s| format!("## {s}\n")).collect();
    assert_ne!(sections(&text), wanted);
}
