//! T2934: debug and test builds optimise every crate that does faer's
//! arithmetic. Left out, `gemm` alone made the Mac checks take hours.

use std::collections::{BTreeMap, BTreeSet};

/// Crates below faer that only hold types, macros or system calls: nothing
/// that a solve spends time in. `gemm-f16` and `half` hold half
/// precision, which no solve uses.
const NOT_ARITHMETIC: [&str; 44] = [
    "autocfg",
    "bitflags",
    "bytemuck",
    "bytemuck_derive",
    "byteorder",
    "cfg-if",
    "crunchy",
    "defer",
    "dyn-stack",
    "dyn-stack-macros",
    "enum-as-inner",
    "equator",
    "equator-macro",
    "gemm-f16",
    "generativity",
    "half",
    "heck",
    "hermit-abi",
    "interpol",
    "libc",
    "nano-gemm-codegen",
    "num-traits",
    "num_cpus",
    "once_cell",
    "paste",
    "proc-macro2",
    "pulp-wasm-simd-flag",
    "quote",
    "raw-cpuid",
    "reborrow",
    "same-file",
    "seq-macro",
    "syn",
    "sysctl",
    "thiserror",
    "thiserror-impl",
    "unicode-ident",
    "version_check",
    "walkdir",
    "winapi-util",
    "windows-link",
    "windows-sys",
    "zerocopy",
    "zerocopy-derive",
];

/// The crates that make the property tests' inputs: random numbers, and
/// strings of a regular expression.
const PROPERTY_TESTS: [&str; 6] = [
    "chacha20",
    "proptest",
    "rand",
    "rand_core",
    "rand_xorshift",
    "regex-syntax",
];

fn root(file: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(file);
    std::fs::read_to_string(path).unwrap().replace("\r\n", "\n")
}

/// Every package of `Cargo.lock` with what it depends on, versions left out.
fn lock_graph(lock: &str) -> BTreeMap<String, BTreeSet<String>> {
    let mut graph: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for package in lock.split("[[package]]\n").skip(1) {
        let name = package
            .lines()
            .find_map(|l| l.strip_prefix("name = \""))
            .unwrap()
            .trim_end_matches('"');
        let needs = graph.entry(name.to_owned()).or_default();
        for line in package.lines().filter_map(|l| l.strip_prefix(" \"")) {
            let line = line.trim_end_matches("\",");
            needs.insert(line.split(' ').next().unwrap().to_owned());
        }
    }
    graph
}

/// `start` and all that it needs, on any system.
fn below(graph: &BTreeMap<String, BTreeSet<String>>, start: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut left = vec![start.to_owned()];
    while let Some(name) = left.pop() {
        if found.insert(name.clone()) {
            left.extend(graph[&name].iter().cloned());
        }
    }
    found
}

/// The crates that `Cargo.toml` optimises in debug builds.
fn optimised(cargo: &str) -> BTreeSet<String> {
    cargo
        .split("\n[")
        .filter_map(|section| {
            let (head, body) = section.split_once("]\n")?;
            let name = head.strip_prefix("profile.dev.package.")?;
            body.lines()
                .any(|l| l == "opt-level = 2")
                .then(|| name.to_owned())
        })
        .collect()
}

#[test]
fn every_matrix_crate_is_optimised_in_debug_builds() {
    let tree = below(&lock_graph(&root("Cargo.lock")), "faer");
    // The Apple chips' kernels and x86's.
    for name in ["gemm-f64", "nano-gemm-f64", "pulp", "private-gemm-x86"] {
        assert!(tree.contains(name), "{name} in {tree:?}");
    }
    let optimised = optimised(&root("Cargo.toml"));
    for name in &tree {
        assert_ne!(
            optimised.contains(name),
            NOT_ARITHMETIC.contains(&name.as_str()),
            "{name}: either optimised in Cargo.toml or listed here as no arithmetic"
        );
    }
    for name in NOT_ARITHMETIC {
        assert!(tree.contains(name), "{name} is no longer below faer");
    }
    // Nothing on Cargo.toml's list that is neither ours, below faer, nor
    // what makes the property tests' inputs.
    for name in &optimised {
        assert!(
            name.starts_with("volar-")
                || tree.contains(name)
                || PROPERTY_TESTS.contains(&name.as_str()),
            "{name}"
        );
    }
}

/// T2937: `tests/run_write_warnings.rs` of volar-io takes 59 seconds
/// without these, and 3 with them.
#[test]
fn the_crates_that_make_the_property_tests_inputs_are_optimised() {
    let below = below(&lock_graph(&root("Cargo.lock")), "proptest");
    let optimised = optimised(&root("Cargo.toml"));
    for name in PROPERTY_TESTS {
        assert!(below.contains(name), "{name} is no longer below proptest");
        assert!(optimised.contains(name), "{name}");
    }
}

#[test]
fn the_readers_see_what_is_there() {
    let lock = "version = 4\n\n[[package]]\nname = \"a\"\nversion = \"1.0.0\"\n\
        dependencies = [\n \"b\",\n \"c 2.0.0\",\n]\n\n[[package]]\nname = \"b\"\n\n\
        [[package]]\nname = \"c\"\ndependencies = [\n \"a\",\n]\n\n[[package]]\nname = \"d\"\n";
    let tree = below(&lock_graph(lock), "a");
    assert_eq!(tree.iter().collect::<Vec<_>>(), ["a", "b", "c"]);
    let cargo = "[profile.dev.package.\"*\"]\ndebug = false\n[profile.dev.package.x]\nopt-level = 2\n\
        [profile.dev.package.y]\nopt-level = 0\n[profile.dev.package.z]\n# as x\nopt-level = 2\n";
    let found = optimised(cargo);
    assert_eq!(found.iter().collect::<Vec<_>>(), ["x", "z"]);
}
