//! Drops the runner image's Microsoft apt source before any `apt-get` in CI.
//!
//! `ci apt-sources` (needs sudo, which the runner has, unless run as root).
//!
//! GitHub's ubuntu runner images ship a source for packages.microsoft.com. When that repository
//! answers `403 Forbidden` or "is no longer signed", `apt-get update` exits 100 and kills every
//! step that runs apt: the desktop bundle's libraries and Playwright's `install --with-deps`.
//! This repository installs nothing from that source, so the root-cause fix is to remove it,
//! here, in one place. Every step that runs apt calls this job first.
//!
//! Only that source goes. Any other apt error still fails the step.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::util::Cmd;

const DIR: &str = "/etc/apt/sources.list.d";
const MAIN: &str = "/etc/apt/sources.list";
const NEEDLE: &str = "packages.microsoft.com";

/// True for a source file that points at the Microsoft package repository.
pub fn names_microsoft(text: &str) -> bool {
    text.contains(NEEDLE)
}

/// The text without its lines that name the Microsoft package repository.
pub fn strip_microsoft(text: &str) -> String {
    text.split_inclusive('\n')
        .filter(|line| !line.contains(NEEDLE))
        .collect()
}

/// The one-line (`*.list`) then the Deb822 (`*.sources`) files of a directory, each group sorted.
fn source_files(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut lists = Vec::new();
    let mut sources = Vec::new();
    for entry in std::fs::read_dir(dir).with_context(|| format!("read {}", dir.display()))? {
        let path = entry?.path();
        if !path.is_file() {
            continue;
        }
        match path.extension().and_then(|e| e.to_str()) {
            Some("list") => lists.push(path),
            Some("sources") => sources.push(path),
            _ => {}
        }
    }
    lists.sort();
    sources.sort();
    lists.extend(sources);
    Ok(lists)
}

fn sudo(args: &[&str], path: &Path) -> Result<()> {
    let code = Cmd::new("sudo").args(args).arg(path).status()?;
    if code != 0 {
        bail!(
            "sudo {} {} failed (exit {code})",
            args.join(" "),
            path.display()
        );
    }
    Ok(())
}

/// Removes the Microsoft source from `dir` and from the main file `main`, elevating with sudo
/// when `elevate` is set. Returns what it removed, for the tests.
pub fn clean(dir: &Path, main: &Path, elevate: bool) -> Result<Vec<PathBuf>> {
    let mut removed = Vec::new();
    if !dir.is_dir() {
        return Ok(removed);
    }
    for file in source_files(dir)? {
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        if !names_microsoft(&text) {
            continue;
        }
        println!("apt-sources: removing {} ({NEEDLE})", file.display());
        if elevate {
            sudo(&["rm", "-f", "--"], &file)?;
        } else {
            std::fs::remove_file(&file).with_context(|| format!("remove {}", file.display()))?;
        }
        removed.push(file);
    }
    // The main file may name it too; strip only the matching lines.
    if let Ok(text) = std::fs::read_to_string(main)
        && names_microsoft(&text)
    {
        println!(
            "apt-sources: removing {NEEDLE} lines from {}",
            main.display()
        );
        if elevate {
            sudo(
                &["sed", "-i", &format!("/{}/d", NEEDLE.replace('.', "\\."))],
                main,
            )?;
        } else {
            std::fs::write(main, strip_microsoft(&text))
                .with_context(|| format!("write {}", main.display()))?;
        }
    }
    Ok(removed)
}

pub fn run() -> Result<()> {
    let (_, uid) = Cmd::new("id").arg("-u").output_code()?;
    clean(Path::new(DIR), Path::new(MAIN), uid.trim() != "0")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::scratch;

    #[test]
    fn a_microsoft_source_is_recognised_in_both_formats() {
        assert!(names_microsoft(
            "deb [arch=amd64] https://packages.microsoft.com/ubuntu/24.04/prod noble main\n"
        ));
        assert!(names_microsoft(
            "Types: deb\nURIs: https://packages.microsoft.com/repos/azure-cli/\nSuites: noble\n"
        ));
        assert!(!names_microsoft(
            "deb http://archive.ubuntu.com/ubuntu noble main\n"
        ));
    }

    #[test]
    fn only_the_matching_lines_leave_the_main_file() {
        let text = "deb http://archive.ubuntu.com/ubuntu noble main\n\
                    deb https://packages.microsoft.com/prod noble main\n\
                    deb http://security.ubuntu.com/ubuntu noble-security main";
        assert_eq!(
            strip_microsoft(text),
            "deb http://archive.ubuntu.com/ubuntu noble main\n\
             deb http://security.ubuntu.com/ubuntu noble-security main"
        );
        assert_eq!(strip_microsoft("a\nb\n"), "a\nb\n");
    }

    #[test]
    fn only_microsoft_files_are_removed() {
        let dir = scratch("apt-sources");
        let list = dir.join("sources.list.d");
        std::fs::create_dir_all(&list).expect("mkdir");
        let write = |name: &str, text: &str| std::fs::write(list.join(name), text).expect("write");
        write(
            "microsoft-prod.list",
            "deb https://packages.microsoft.com/x noble main\n",
        );
        write("azure.sources", "URIs: https://packages.microsoft.com/y\n");
        write("ubuntu.sources", "URIs: http://archive.ubuntu.com/ubuntu\n");
        write("notes.txt", "packages.microsoft.com is mentioned here\n");
        let main = dir.join("sources.list");
        std::fs::write(
            &main,
            "deb http://archive.ubuntu.com/ubuntu noble main\ndeb https://packages.microsoft.com/z noble main\n",
        )
        .expect("write");

        let removed = clean(&list, &main, false).expect("clean");
        let names: Vec<_> = removed
            .iter()
            .map(|p| p.file_name().and_then(|n| n.to_str()).unwrap_or(""))
            .collect();
        assert_eq!(names, ["microsoft-prod.list", "azure.sources"]);
        assert!(list.join("ubuntu.sources").is_file());
        assert!(list.join("notes.txt").is_file());
        assert_eq!(
            std::fs::read_to_string(&main).expect("read"),
            "deb http://archive.ubuntu.com/ubuntu noble main\n"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_directory_is_not_an_error() {
        let dir = scratch("apt-sources-missing");
        let removed = clean(&dir.join("nope"), &dir.join("nope.list"), false).expect("clean");
        assert!(removed.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
