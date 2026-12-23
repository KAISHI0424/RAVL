//! T911: each man page of a subcommand with "Examples:" in its `--help`
//! has an EXAMPLES section (before VERSION) with every example, its
//! command line in bold with roff's escaped hyphens; the other pages have
//! none, and no page has clap_mangen's EXTRA section.

use volar_cli::cli::examples;
use volar_xtask::{command, man_pages};

#[test]
fn examples_sections() {
    let pages = man_pages().unwrap();
    let mut with = 0;
    for sub in command().get_subcommands() {
        let file = format!("volar-{}.1", sub.get_name());
        let (_, text) = pages.iter().find(|(n, _)| *n == file).unwrap();
        let text = String::from_utf8(text.clone()).unwrap();
        assert!(!text.contains(".SH EXTRA"), "{file}");
        let list = examples(sub);
        if list.is_empty() {
            assert!(!text.contains(".SH EXAMPLES"), "{file}");
            continue;
        }
        with += 1;
        let at = text.find(".SH EXAMPLES\n").expect(&file);
        let end = text.find(".SH VERSION").unwrap_or(text.len());
        assert!(at < end, "{file}");
        let mut want = String::from(".SH EXAMPLES\n");
        for (line, what) in &list {
            want += &format!(
                ".TP\n\\fB{}\\fR\n{}\n",
                line.replace('-', "\\-"),
                what.replace('-', "\\-")
            );
        }
        assert_eq!(&text[at..end], want, "{file}");
    }
    assert_eq!(with, 5);
}
