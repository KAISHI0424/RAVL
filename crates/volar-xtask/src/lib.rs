//! Build helper for VOLAR (task T132): writes the shell completions and man
//! pages of the `volar` program from its argument definitions
//! ([`volar_cli::cli::Cli`]), so they always match the program.
//!
//! Run `cargo run -p volar-xtask -- assets <dir>` to write them to `<dir>`,
//! or `cargo run -p volar-xtask -- man <dir>` for the man pages only (the
//! snapshot test's `crates/volar-xtask/tests/data/man` is refreshed so).

use std::io;
use std::path::{Path, PathBuf};

use clap::CommandFactory;
use clap_complete::Shell;
use volar_cli::cli::Cli;

/// The shells completions are written for.
pub const SHELLS: [Shell; 4] = [Shell::Bash, Shell::Zsh, Shell::Fish, Shell::PowerShell];

/// The `volar` command as clap builds it.
pub fn command() -> clap::Command {
    Cli::command()
}

/// The completion script of `volar` for `shell`.
pub fn completion(shell: Shell) -> Vec<u8> {
    completion_of(command(), shell)
}

/// The completion script of `cmd` (installed as `volar`) for `shell`.
pub fn completion_of(mut cmd: clap::Command, shell: Shell) -> Vec<u8> {
    let mut out = Vec::new();
    clap_complete::generate(shell, &mut cmd, "volar", &mut out);
    out
}

/// Every subcommand of `cmd` with its long options, in clap's order
/// (task T382): `(name, longs)`, `--help` and `--version` left out. The
/// tests read the command line from here instead of a hand-written list.
pub fn subcommands_of(cmd: &clap::Command) -> Vec<(String, Vec<String>)> {
    cmd.get_subcommands()
        .map(|s| {
            let longs = s
                .get_arguments()
                .filter_map(|a| a.get_long())
                .filter(|l| !matches!(*l, "help" | "version"))
                .map(str::to_string)
                .collect();
            (s.get_name().to_string(), longs)
        })
        .collect()
}

/// The subcommands the table at the top of a command-line page
/// (`docs/cli.md`) leaves out, and the rows it holds for no subcommand of
/// `cmd` (task T1290), each in its order: a subcommand added without
/// regenerating the page is named, not only a diff. Hidden subcommands
/// and `help` have no row.
pub fn subcommand_rows_missing(page: &str, cmd: &clap::Command) -> (Vec<String>, Vec<String>) {
    let rows: Vec<String> = page
        .lines()
        .filter_map(|l| l.strip_prefix("| [`volar "))
        .filter_map(|l| l.split('`').next())
        .map(str::to_string)
        .collect();
    let names: Vec<String> = cmd
        .get_subcommands()
        .filter(|s| s.get_name() != "help" && !s.is_hide_set())
        .map(|s| s.get_name().to_string())
        .collect();
    let missing = names
        .iter()
        .filter(|n| !rows.contains(n))
        .cloned()
        .collect();
    let extra = rows
        .iter()
        .filter(|r| !names.contains(r))
        .cloned()
        .collect();
    (missing, extra)
}

/// Where a command-line page (`docs/cli.md`) and a command-line snapshot
/// ([`command_line_of`]'s text, `tests/data/command-line.txt`) disagree
/// on a subcommand's long options (task T1295), one line each, in the
/// snapshot's order: `volar <sub>: --<long> only in the snapshot`, `...
/// only on the page`, or `volar <sub>: no section on the page`. Empty
/// when they agree. The page's options are the `--` names in the first
/// cell of each section's option table.
pub fn option_differences(page: &str, command_line: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in command_line.lines() {
        let mut words = line.split_whitespace();
        let Some(name) = words.next() else { continue };
        let snap: Vec<&str> = words.map(|w| w.trim_start_matches("--")).collect();
        let head = format!("\n## `volar {name}`\n");
        let Some(start) = page.find(&head) else {
            out.push(format!("volar {name}: no section on the page"));
            continue;
        };
        let rest = &page[start + head.len()..];
        let section = &rest[..rest.find("\n## ").unwrap_or(rest.len())];
        let listed: Vec<&str> = section
            .lines()
            .skip_while(|l| !l.starts_with("| Option |"))
            .skip(2)
            .take_while(|l| l.starts_with('|'))
            .filter_map(|l| l.split('|').nth(1))
            .flat_map(|cell| cell.split('`'))
            .filter_map(|w| w.strip_prefix("--"))
            .collect();
        for long in &snap {
            if !listed.contains(long) {
                out.push(format!("volar {name}: --{long} only in the snapshot"));
            }
        }
        for long in &listed {
            if !snap.contains(long) {
                out.push(format!("volar {name}: --{long} only on the page"));
            }
        }
    }
    out
}

/// The long options a subcommand's man page (`volar-<sub>.1`, as
/// [`man_pages`] writes it) defines, in its order (task T1569): the
/// `\-\-<long>` names of the lines that start an option's entry
/// (`\fB...`), `--help` and `--version` left out, so the page can be
/// checked against `docs/cli.md` with [`option_differences`].
pub fn man_page_options(man: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in man.lines().filter(|l| l.starts_with("\\fB")) {
        // The usage line lists every option in brackets: skip it.
        if line.starts_with("\\fBvolar") {
            continue;
        }
        let line = line.replace("\\-", "-");
        for part in line.split("--").skip(1) {
            let name: String = part
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .collect();
            if !name.is_empty() && name != "help" && name != "version" && !out.contains(&name) {
                out.push(name);
            }
        }
    }
    out
}

/// The long options a completion script ([`completion_of`]) offers for
/// subcommand `name`, in its order, `--help` and `--version` left out
/// (task T1570); `None` when the script has no block for it.
pub fn completion_options(script: &str, shell: Shell, name: &str) -> Option<Vec<String>> {
    let lines: Vec<&str> = script.lines().collect();
    let long_of = |s: &str| -> String {
        s.chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect()
    };
    let mut out: Vec<String> = Vec::new();
    match shell {
        Shell::Bash => {
            let key = format!("volar__subcmd__{})", name.replace('-', "__subcmd__"));
            let at = lines.iter().position(|l| l.trim() == key)?;
            let opts = lines[at..].iter().find_map(|l| {
                l.trim()
                    .strip_prefix("opts=\"")
                    .and_then(|o| o.strip_suffix('"'))
            })?;
            out.extend(
                opts.split_whitespace()
                    .filter_map(|w| w.strip_prefix("--"))
                    .map(long_of),
            );
        }
        Shell::Zsh => {
            let key = format!("({name})");
            let at = lines.iter().position(|l| l.trim() == key)?;
            for l in lines[at + 1..].iter().take_while(|l| l.trim() != ";;") {
                let Some(spec) = l.strip_prefix('\'') else {
                    continue;
                };
                let head = &spec[..spec.find('[').unwrap_or(spec.len())];
                if let Some(k) = head.rfind("--") {
                    out.push(long_of(&head[k + 2..]));
                }
            }
        }
        Shell::Fish => {
            let key = format!("-n \"__fish_volar_using_subcommand {name}\"");
            let mine: Vec<&&str> = lines.iter().filter(|l| l.contains(&key)).collect();
            if mine.is_empty() {
                return None;
            }
            for l in mine {
                if let Some(k) = l.find(" -l ") {
                    out.push(long_of(&l[k + 4..]));
                }
            }
        }
        Shell::PowerShell => {
            let key = format!("'volar;{name}' {{");
            let at = lines.iter().position(|l| l.trim() == key)?;
            for l in lines[at + 1..]
                .iter()
                .take_while(|l| !l.trim().starts_with("break"))
            {
                if let Some(o) = l.trim().strip_prefix("[CompletionResult]::new('--") {
                    out.push(long_of(o));
                }
            }
        }
        _ => return None,
    }
    out.retain(|o| !o.is_empty() && o != "help" && o != "version");
    out.dedup();
    Some(out)
}

/// Where a completion script for `shell` and `cmd`'s long options
/// ([`subcommands_of`]) disagree (task T1570), one line each:
/// `<shell>: volar <sub>: --<long> not offered`, `... --<long> offered but
/// not an option`, or `<shell>: volar <sub>: no block`. Empty when they
/// agree.
pub fn completion_differences(script: &str, shell: Shell, cmd: &clap::Command) -> Vec<String> {
    let mut out = Vec::new();
    for (name, longs) in subcommands_of(cmd) {
        if name == "help" {
            continue;
        }
        let Some(offered) = completion_options(script, shell, &name) else {
            out.push(format!("{shell}: volar {name}: no block"));
            continue;
        };
        for l in &longs {
            if !offered.contains(l) {
                out.push(format!("{shell}: volar {name}: --{l} not offered"));
            }
        }
        for o in &offered {
            if !longs.contains(o) {
                out.push(format!(
                    "{shell}: volar {name}: --{o} offered but not an option"
                ));
            }
        }
    }
    out
}

/// The command line as text, one line per subcommand: its name and its
/// long options (`check --json --controls ...`). The snapshot
/// `tests/data/command-line.txt` holds it for `volar`.
pub fn command_line_of(cmd: &clap::Command) -> String {
    let mut text = String::new();
    for (name, longs) in subcommands_of(cmd) {
        text += &name;
        for long in longs {
            text += " --";
            text += &long;
        }
        text.push('\n');
    }
    text
}

/// The file names [`write_assets`] writes for `cmd`, in its order: the
/// completion scripts, `volar.1`, one `volar-<subcommand>.1` per subcommand
/// and `volar-help.1`.
pub fn asset_names_of(cmd: &clap::Command) -> Vec<String> {
    let mut names: Vec<String> = SHELLS
        .iter()
        .map(|s| completion_file_name(*s).to_string())
        .collect();
    names.extend(man_page_names_of(cmd));
    names
}

/// The man page file names of `cmd`: `volar.1`, one per subcommand, then
/// `volar-help.1` (the help subcommand clap adds when building).
pub fn man_page_names_of(cmd: &clap::Command) -> Vec<String> {
    let mut names = vec!["volar.1".to_string()];
    names.extend(
        cmd.get_subcommands()
            .map(|s| format!("volar-{}.1", s.get_name())),
    );
    if !names.iter().any(|n| n == "volar-help.1") {
        names.push("volar-help.1".to_string());
    }
    names
}

/// The completion script's file name for `shell`, as shells look for it.
pub fn completion_file_name(shell: Shell) -> &'static str {
    match shell {
        Shell::Bash => "volar.bash",
        Shell::Zsh => "_volar",
        Shell::Fish => "volar.fish",
        Shell::PowerShell => "_volar.ps1",
        _ => unreachable!("no completion file for {shell}"),
    }
}

/// The man pages: `volar.1` and one `volar-<subcommand>.1` per subcommand,
/// as (file name, roff text).
pub fn man_pages() -> io::Result<Vec<(String, Vec<u8>)>> {
    man_pages_of(command())
}

/// The man pages of `cmd`, as [`man_pages`] writes them for `volar`.
///
/// # Errors
/// Any error clap_mangen reports while rendering.
pub fn man_pages_of(mut cmd: clap::Command) -> io::Result<Vec<(String, Vec<u8>)>> {
    // Building propagates the version and help flags to the subcommands.
    cmd.build();
    let mut pages = Vec::new();
    let mut page = |name: String, c: clap::Command| -> io::Result<()> {
        // The "Examples:" of `--help` become an EXAMPLES section (T911),
        // one command per entry, instead of clap_mangen's EXTRA section,
        // which would run the lines together.
        let examples = volar_cli::cli::examples(&c);
        let c = if examples.is_empty() {
            c
        } else {
            c.after_help(None::<&str>)
        };
        let mut out = Vec::new();
        clap_mangen::Man::new(c).render(&mut out)?;
        if !examples.is_empty() {
            let mut section = String::from(".SH EXAMPLES\n");
            for (command, what) in &examples {
                section += &format!(".TP\n\\fB{}\\fR\n{}\n", roff_text(command), roff_text(what));
            }
            let text = String::from_utf8(out).expect("clap_mangen writes UTF-8");
            let at = text.find(".SH VERSION").unwrap_or(text.len());
            out = format!("{}{section}{}", &text[..at], &text[at..]).into_bytes();
        }
        pages.push((format!("{name}.1"), out));
        Ok(())
    };
    page("volar".to_string(), cmd.clone())?;
    for sub in cmd.get_subcommands() {
        let name = format!("volar-{}", sub.get_name());
        page(name.clone(), sub.clone().name(name))?;
    }
    Ok(pages)
}

/// `s` as roff text on one line: backslashes and hyphens escaped (as
/// clap_mangen writes them), a leading `.` or `'` guarded.
fn roff_text(s: &str) -> String {
    let t = s.replace('\\', "\\e").replace('-', "\\-");
    if t.starts_with('.') || t.starts_with('\'') {
        format!("\\&{t}")
    } else {
        t
    }
}

/// Writes the man pages into `dir` (created if missing) and returns the
/// files written.
///
/// # Errors
/// Any I/O error creating `dir` or writing a file.
pub fn write_man_pages(dir: &Path) -> io::Result<Vec<PathBuf>> {
    std::fs::create_dir_all(dir)?;
    let mut written = Vec::new();
    for (name, text) in man_pages()? {
        let path = dir.join(name);
        std::fs::write(&path, text)?;
        written.push(path);
    }
    Ok(written)
}

/// Writes every completion script and man page into `dir` (created if
/// missing) and returns the files written, in a fixed order.
///
/// # Errors
/// Any I/O error creating `dir` or writing a file.
pub fn write_assets(dir: &Path) -> io::Result<Vec<PathBuf>> {
    std::fs::create_dir_all(dir)?;
    let mut written = Vec::new();
    for shell in SHELLS {
        let path = dir.join(completion_file_name(shell));
        std::fs::write(&path, completion(shell))?;
        written.push(path);
    }
    written.extend(write_man_pages(dir)?);
    Ok(written)
}

/// Text for a Markdown table cell: `|` escaped, line breaks as blanks.
fn cell(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

/// The command-line reference page `docs/cli.md` (task T631), generated
/// from `cmd` (normally [`command`]): a table of the subcommands, then per
/// subcommand its description, usage, arguments and options with their
/// values, defaults and possible values. `--help` and `--version` are left
/// out (every subcommand has them).
pub fn cli_markdown_of(mut cmd: clap::Command) -> String {
    cmd.build();
    let mut md = String::new();
    md.push_str("# `volar` command-line reference\n\n");
    md.push_str(
        "<!-- Generated from the program's own argument definitions by\n     \
         `cargo run -p volar-xtask -- cli-docs docs/cli.md`; do not edit by hand. -->\n\n",
    );
    if let Some(about) = cmd.get_about() {
        md.push_str(&format!("{about}\n\n"));
    }
    md.push_str(&format!(
        "Usage: `{}`\n\n",
        cmd.render_usage().to_string().trim_start_matches("Usage: ")
    ));
    md.push_str("| Command | What it does |\n|---------|--------------|\n");
    let subs: Vec<&clap::Command> = cmd
        .get_subcommands()
        .filter(|s| s.get_name() != "help" && !s.is_hide_set())
        .collect();
    for s in &subs {
        let about = s.get_about().map(|a| a.to_string()).unwrap_or_default();
        md.push_str(&format!(
            "| [`volar {0}`](#volar-{0}) | {1} |\n",
            s.get_name(),
            cell(&about)
        ));
    }
    // T1518: which commands take -q and what it leaves out.
    let quiet: Vec<String> = subs
        .iter()
        .filter(|s| s.get_arguments().any(|a| a.get_id() == "quiet"))
        .map(|s| format!("`volar {}`", s.get_name()))
        .collect();
    md.push_str(&format!(
        "\n## Warnings and `-q`\n\n\
         These commands print the warnings of the files they read (the \
         `.avl` file and, where they read one, the `.run` file) on stderr, \
         and where they solve with `--polars` (all but `volar polars`, `volar \
         fmt` and `volar stl`) the side file's warnings about polars that \
         would roll and yaw a symmetric airplane: {}. Their `-q, --quiet` \
         leaves out only those warnings. Errors, the solve's own warnings \
         (such as polar lookups past a table's edges) and notes still print, \
         and standard output, text or `--json`, is the same byte for byte \
         with or without `-q`.\n",
        quiet.join(", ")
    ));
    for s in subs {
        // Rendering the usage needs `&mut`.
        let mut s = s.clone();
        md.push_str(&format!("\n## `volar {}`\n\n", s.get_name()));
        if let Some(about) = s.get_long_about().or(s.get_about()) {
            md.push_str(&format!("{about}\n\n"));
        }
        let usage = s.render_usage().to_string();
        let usage = usage.trim_start_matches("Usage: ");
        md.push_str(&format!("Usage: `{usage}`\n\n"));
        let args: Vec<&clap::Arg> = s
            .get_arguments()
            .filter(|a| !a.is_hide_set() && a.get_id() != "help" && a.get_id() != "version")
            .collect();
        let help = |a: &clap::Arg| {
            a.get_long_help()
                .or(a.get_help())
                .map(|h| h.to_string())
                .unwrap_or_default()
        };
        let positional: Vec<&&clap::Arg> = args.iter().filter(|a| a.is_positional()).collect();
        if !positional.is_empty() {
            md.push_str("| Argument | Meaning |\n|----------|---------|\n");
            for a in positional {
                let name = a
                    .get_value_names()
                    .map(|v| {
                        v.iter()
                            .map(|n| format!("<{n}>"))
                            .collect::<Vec<_>>()
                            .join(" ")
                    })
                    .unwrap_or_else(|| format!("<{}>", a.get_id().as_str().to_uppercase()));
                md.push_str(&format!("| `{}` | {} |\n", cell(&name), cell(&help(a))));
            }
            md.push('\n');
        }
        let options: Vec<&&clap::Arg> = args.iter().filter(|a| !a.is_positional()).collect();
        if !options.is_empty() {
            md.push_str(
                "| Option | Value | Default | Meaning |\n|--------|-------|---------|---------|\n",
            );
            for a in options {
                let mut flags = Vec::new();
                if let Some(c) = a.get_short() {
                    flags.push(format!("`-{c}`"));
                }
                if let Some(l) = a.get_long() {
                    flags.push(format!("`--{l}`"));
                }
                let takes_value = a.get_num_args().is_some_and(|n| n.takes_values())
                    && !matches!(a.get_action(), clap::ArgAction::SetTrue);
                let value = if takes_value {
                    let mut v = a
                        .get_value_names()
                        .map(|v| {
                            v.iter()
                                .map(|n| format!("<{n}>"))
                                .collect::<Vec<_>>()
                                .join(" ")
                        })
                        .unwrap_or_else(|| format!("<{}>", a.get_id().as_str().to_uppercase()));
                    let possible: Vec<String> = a
                        .get_possible_values()
                        .iter()
                        .filter(|p| !p.is_hide_set())
                        .map(|p| p.get_name().to_string())
                        .collect();
                    if !possible.is_empty() {
                        v = possible.join(", ");
                    }
                    format!("`{}`", cell(&v))
                } else {
                    String::new()
                };
                let default = if takes_value {
                    let d: Vec<String> = a
                        .get_default_values()
                        .iter()
                        .map(|d| d.to_string_lossy().into_owned())
                        .collect();
                    if d.is_empty() {
                        String::new()
                    } else {
                        format!("`{}`", cell(&d.join(" ")))
                    }
                } else {
                    String::new()
                };
                md.push_str(&format!(
                    "| {} | {value} | {default} | {} |\n",
                    flags.join(", "),
                    cell(&help(a))
                ));
            }
        }
    }
    md
}

/// [`cli_markdown_of`] the `volar` command: the text of `docs/cli.md`.
pub fn cli_markdown() -> String {
    cli_markdown_of(command())
}
