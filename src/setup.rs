//! `omoi setup claude`: gets Omoikane ready in Claude Code with its own CLI (`claude plugin …`):
//! adds the marketplace and installs the plugin, which brings the MCP server and the recall hooks. If it's
//! already done, it touches nothing.

use crate::tr;
use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

pub const MARKETPLACE_REPO: &str = "marcmayol/drac-plugins";
pub const MARKETPLACE: &str = "drac";
pub const PLUGIN: &str = "omoikane";

/// The names `claude` can have in a PATH folder: on Windows an .exe or, installed with npm, a .cmd
/// (or .bat) shim.
const CLAUDE_NAMES: &[&str] = if cfg!(windows) { &["claude.exe", "claude.cmd", "claude.bat"] } else { &["claude"] };

/// The absolute path of Claude Code's `claude` in `path` (a PATH value), never one in `cwd`: empty,
/// `.` and other relative entries are skipped, and so is an absolute entry that is the current folder.
/// `cmd /C claude` looked in the current folder first, so a `claude.bat` shipped by a repository ran
/// as the user when `omoi setup claude` was run there.
fn find_claude_in(path: &std::ffi::OsStr, cwd: Option<&Path>) -> Option<PathBuf> {
    let cwd = cwd.and_then(|c| c.canonicalize().ok());
    for dir in std::env::split_paths(path) {
        if !dir.is_absolute() {
            continue;
        }
        if cwd.is_some() && dir.canonicalize().ok() == cwd {
            continue;
        }
        for name in CLAUDE_NAMES {
            let f = dir.join(name);
            if f.is_file() {
                return Some(f);
            }
        }
    }
    None
}

/// `claude` from the PATH, never from the current folder.
fn find_claude() -> Option<PathBuf> {
    find_claude_in(&std::env::var_os("PATH")?, std::env::current_dir().ok().as_deref())
}

/// The command that runs `exe` (found by `find_claude`) with `args`: by its absolute path (Rust runs
/// a .cmd/.bat through System32's cmd.exe with its arguments escaped), from the home folder, and with
/// `NoDefaultCurrentDirectoryInExePath` so what the shim starts in turn (`node`) isn't taken from a folder
/// either.
fn claude_command(exe: &Path, args: &[&str]) -> Command {
    let mut c = Command::new(exe);
    c.args(args).env("NoDefaultCurrentDirectoryInExePath", "1");
    if let Some(h) = std::env::home_dir().filter(|h| h.is_dir()) {
        c.current_dir(h);
    }
    c
}

fn claude(args: &[&str]) -> Result<Output> {
    let exe = find_claude().with_context(|| tr!("`claude` isn't on the PATH", "`claude` no está en el PATH"))?;
    claude_command(&exe, args).output().context(tr!("can't run `claude`", "no se puede ejecutar `claude`"))
}

fn output_text(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// One installation step: what it does and with which command.
pub struct Step {
    pub what: String,
    pub args: Vec<String>,
}

/// What is left to do on this machine (empty if everything is done).
pub fn plan() -> Result<Vec<Step>> {
    let version = claude(&["--version"]);
    if !version.as_ref().is_ok_and(|o| o.status.success()) {
        bail!(tr!(
            "Claude Code (`claude`) is not installed or not on the PATH. Install it first: https://code.claude.com",
            "Claude Code (`claude`) no está instalado o no está en el PATH. Instálalo primero: https://code.claude.com"
        ));
    }
    let mut steps = Vec::new();
    let marketplaces = output_text(&claude(&["plugin", "marketplace", "list"])?);
    // Each marketplace shows up as «❯ name»; any source is fine (GitHub or a local folder).
    let has_marketplace = marketplaces.lines().any(|l| l.trim().trim_start_matches('❯').trim() == MARKETPLACE);
    if !has_marketplace {
        steps.push(Step {
            what: tr!("add the marketplace {MARKETPLACE_REPO}", "añadir el marketplace {MARKETPLACE_REPO}"),
            args: ["plugin", "marketplace", "add", MARKETPLACE_REPO].map(String::from).to_vec(),
        });
    }
    let plugins = output_text(&claude(&["plugin", "list"])?);
    if !plugins.contains(&format!("{PLUGIN}@")) {
        if has_marketplace {
            // A `drac` marketplace added earlier can be a copy from before the plugin existed.
            steps.push(Step {
                what: tr!("update the marketplace {MARKETPLACE}", "actualizar el marketplace {MARKETPLACE}"),
                args: ["plugin", "marketplace", "update", MARKETPLACE].map(String::from).to_vec(),
            });
        }
        steps.push(Step {
            what: tr!(
                "install the plugin {PLUGIN}@{MARKETPLACE} for your user (memory tools + automatic recall)",
                "instalar el plugin {PLUGIN}@{MARKETPLACE} para tu usuario (herramientas de memoria + recall automático)"
            ),
            args: ["plugin", "install", &format!("{PLUGIN}@{MARKETPLACE}"), "--scope", "user"].map(String::from).to_vec(),
        });
    }
    Ok(steps)
}

/// `~/.claude/settings.json` (or `CLAUDE_CONFIG_DIR`).
fn claude_settings() -> Option<std::path::PathBuf> {
    let dir = std::env::var_os("CLAUDE_CONFIG_DIR").map(std::path::PathBuf::from).or_else(|| std::env::home_dir().map(|h| h.join(".claude")))?;
    Some(dir.join("settings.json"))
}

/// Turns the marketplace's automatic update in Claude Code on or off: `autoUpdate` in its
/// `extraKnownMarketplaces` entry (Claude Code leaves it off by default for marketplaces
/// that aren't Anthropic's). If the entry isn't there, it creates it with the GitHub repository.
pub fn auto_update(on: bool) -> Result<bool> {
    let Some(f) = claude_settings() else { return Ok(false) };
    let text = std::fs::read_to_string(&f).unwrap_or_else(|_| "{}".into());
    let mut j: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).with_context(|| f.display().to_string())?;
    if !j["extraKnownMarketplaces"].is_object() {
        j["extraKnownMarketplaces"] = serde_json::json!({});
    }
    let m = &mut j["extraKnownMarketplaces"][MARKETPLACE];
    if !m.is_object() {
        *m = serde_json::json!({ "source": { "source": "github", "repo": MARKETPLACE_REPO } });
    }
    if m["autoUpdate"] == on {
        return Ok(false);
    }
    m["autoUpdate"] = serde_json::json!(on);
    let backup = f.with_file_name("settings.json.antes-de-omoikane");
    if f.exists() && !backup.exists() {
        std::fs::copy(&f, &backup)?;
    }
    if let Some(d) = f.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(&f, serde_json::to_string_pretty(&j)? + "\n")?;
    Ok(true)
}

/// Whether `claude plugin list` shows the Omoikane plugin installed but turned off («Status: ✘ disabled»).
pub fn disabled_in(list: &str) -> bool {
    let mut inside = false;
    for line in list.lines() {
        let t = line.trim();
        if t.starts_with('❯') || t.is_empty() {
            inside = t.trim_start_matches('❯').trim().starts_with(&format!("{PLUGIN}@"));
        } else if inside && t.starts_with("Status:") {
            return t.contains("disabled");
        }
    }
    false
}

/// Whether the Omoikane plugin is installed in Claude Code but disabled: then it brings neither tools nor recall.
pub fn disabled() -> bool {
    claude(&["plugin", "list"]).is_ok_and(|o| disabled_in(&output_text(&o)))
}

/// Whether the Omoikane plugin is installed in Claude Code.
pub fn installed() -> bool {
    claude(&["plugin", "list"]).is_ok_and(|o| output_text(&o).contains(&format!("{PLUGIN}@")))
}

pub fn run(steps: &[Step]) -> Result<()> {
    for p in steps {
        let args: Vec<&str> = p.args.iter().map(String::as_str).collect();
        let o = claude(&args)?;
        if !o.status.success() {
            bail!(tr!("`claude {}` failed: {}", "`claude {}` falló: {}", args.join(" "), output_text(&o).trim()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_disabled_plugin_is_told_apart() {
        let list = "Installed plugins:

  ❯ humanizar@drac
    Version: 2.1.1
    Status: ✘ disabled

  ❯ omoikane@drac
    Version: 1.20.5
    Scope: user
    Status: ✔ enabled
";
        assert!(!disabled_in(list), "another plugin's status isn't ours");
        assert!(disabled_in(&list.replace("✔ enabled", "✘ disabled")));
        assert!(!disabled_in("Installed plugins:
"));
    }

    /// 1.21 (C04): a `claude.bat` in the current folder is never run, even with `.` or a relative entry
    /// in the PATH; the real one is found by its absolute path and runs from the home folder.
    #[cfg(windows)]
    #[test]
    fn a_claude_planted_in_the_current_folder_is_never_run() {
        let t = crate::common::TempDir::new("setup-claude-plant");
        let repo = t.join("repo");
        let bin = t.join("bin");
        std::fs::create_dir_all(&repo).unwrap();
        std::fs::create_dir_all(&bin).unwrap();
        let marker = t.join("planted-ran");
        std::fs::write(repo.join("claude.bat"), format!("@echo off\r\necho ran> \"{}\"\r\n", marker.display())).unwrap();

        // Only the planted one around: `.`, a relative entry and the current folder by its absolute path.
        let path = std::env::join_paths([PathBuf::from("."), PathBuf::from("repo"), repo.clone()]).unwrap();
        assert_eq!(find_claude_in(&path, Some(&repo)), None);

        // The real one in another PATH folder wins, and runs from the home folder.
        std::fs::write(bin.join("claude.cmd"), "@echo off\r\necho cwd=%CD%\r\necho nodefault=%NoDefaultCurrentDirectoryInExePath%\r\necho args=%*\r\n").unwrap();
        let path = std::env::join_paths([PathBuf::from("."), repo.clone(), bin.clone()]).unwrap();
        let found = find_claude_in(&path, Some(&repo)).expect("the real one");
        assert_eq!(found, bin.join("claude.cmd"));
        let o = claude_command(&found, &["plugin", "list"]).output().unwrap();
        let out = String::from_utf8_lossy(&o.stdout);
        let home = std::env::home_dir().unwrap();
        assert!(out.contains(&format!("cwd={}", home.display())), "{out}");
        assert!(out.contains("nodefault=1"), "{out}");
        assert!(out.contains("args=plugin list"), "{out}");
        assert!(!marker.exists(), "the planted claude.bat ran");
    }

    #[test]
    fn claude_is_only_found_in_absolute_path_entries() {
        let t = crate::common::TempDir::new("setup-claude-find");
        let bin = t.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let name = CLAUDE_NAMES[0];
        std::fs::write(bin.join(name), "").unwrap();
        let path = std::env::join_paths([bin.clone()]).unwrap();
        assert_eq!(find_claude_in(&path, None), Some(bin.join(name)));
        // The same folder as the current one, or written relatively: skipped.
        assert_eq!(find_claude_in(&path, Some(&bin)), None);
        assert_eq!(find_claude_in(std::ffi::OsStr::new(""), None), None);
    }
}
