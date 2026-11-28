//! Saved SSH/SFTP servers.
//!
//! A server is not a special filesystem in filesquirrel: it is an sshfs mount
//! made on demand, so the whole browser, preview and copy code keeps working
//! unchanged. Nothing is mounted until the operator picks a server in the
//! Servers list.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::config::RemoteSpec;

use super::places_list::{PlaceItem, PlaceKind};

pub(crate) const DEFAULT_ICON: &str = "󰣀";

pub(crate) fn mount_dir(spec: &RemoteSpec) -> PathBuf {
    let root = dirs::cache_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("filesquirrel/remotes");
    root.join(slug(&spec.title))
}

pub(crate) fn icon(spec: &RemoteSpec) -> &str {
    spec.icon.as_deref().unwrap_or(DEFAULT_ICON)
}

/// Saved servers plus concrete `Host` aliases from `~/.ssh/config`, in that
/// order. An explicit `[[places.remote]]` with the same title wins.
pub(crate) fn servers(configured: &[RemoteSpec]) -> Vec<RemoteSpec> {
    let mut seen: HashSet<String> = configured
        .iter()
        .map(|spec| spec.title.to_ascii_lowercase())
        .collect();
    let mut servers = configured.to_vec();
    for spec in ssh_config_hosts() {
        if seen.insert(spec.title.to_ascii_lowercase()) {
            servers.push(spec);
        }
    }
    servers
}

fn ssh_config_hosts() -> Vec<RemoteSpec> {
    let Some(home) = dirs::home_dir() else {
        return Vec::new();
    };
    let Ok(text) = std::fs::read_to_string(home.join(".ssh/config")) else {
        return Vec::new();
    };
    parse_ssh_config_hosts(&text)
}

fn parse_ssh_config_hosts(text: &str) -> Vec<RemoteSpec> {
    let mut hosts = Vec::new();
    let mut seen = HashSet::new();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        let Some((key, value)) = line.split_once(char::is_whitespace) else {
            continue;
        };
        if !key.eq_ignore_ascii_case("host") {
            continue;
        }
        for alias in value.split_whitespace() {
            if alias.is_empty()
                || alias.contains(['*', '?', '!'])
                || !seen.insert(alias.to_ascii_lowercase())
            {
                continue;
            }
            hosts.push(RemoteSpec {
                title: alias.to_string(),
                host: alias.to_string(),
                path: "/".to_string(),
                port: None,
                icon: None,
            });
        }
    }
    hosts
}

/// The servers that are mounted right now, for the Remote section.
pub(crate) fn mounted_items(specs: &[RemoteSpec]) -> Vec<PlaceItem> {
    specs
        .iter()
        .filter(|spec| is_mounted(&mount_dir(spec)))
        .map(|spec| {
            let path = mount_dir(spec);
            PlaceItem::new(
                PlaceKind::Remote,
                spec.title.clone(),
                icon(spec).to_string(),
                path.clone(),
                path,
            )
        })
        .collect()
}

/// The shell command run by the Goto job for one server: mount it if it is not
/// mounted yet, print the local mount path, and leave the mount in place.
///
/// Goto commands are executed without a shell, so this explicitly wraps the
/// script in `sh -lc`. The script itself uses double quotes only, which keeps
/// the single-quoted outer token intact.
pub(crate) fn mount_command(spec: &RemoteSpec) -> String {
    let dir = double_quote(&mount_dir(spec).to_string_lossy());
    let target = double_quote(&format!("{}:{}", spec.host, spec.path));
    let port = spec
        .port
        .map(|port| format!(" -p {port}"))
        .unwrap_or_default();
    let script = format!(
        "if mountpoint -q {dir} 2>/dev/null; then printf \"%s\\n\" {dir}; \
         else mkdir -p {dir} && sshfs -o BatchMode=yes,ConnectTimeout=10,reconnect,\
         ServerAliveInterval=15,ServerAliveCountMax=3{port} {target} {dir} >/dev/null && \
         mountpoint -q {dir} && printf \"%s\\n\" {dir}; fi"
    );
    format!("sh -lc {}", shell_quote(&script))
}

/// The shell command that unmounts one server. It prints the directory to stay
/// in: the current local directory, or the home directory when the current
/// directory lives inside the mount that is being removed.
pub(crate) fn unmount_command(spec: &RemoteSpec) -> String {
    let dir = double_quote(&mount_dir(spec).to_string_lossy());
    let script = format!(
        "case \"$PWD/\" in {dir}/*) fallback=\"${{HOME:-/}}\"; \
           cd \"$fallback\" || {{ fallback=/; cd /; }} ;; \
         *) fallback=\"$PWD\" ;; esac; \
         if mountpoint -q {dir} 2>/dev/null; then \
           if command -v fusermount3 >/dev/null 2>&1; then \
             fusermount3 -u {dir} || fusermount3 -u -z {dir} || exit 1; \
           else \
             fusermount -u {dir} || fusermount -u -z {dir} || exit 1; \
           fi; \
         fi; \
         mountpoint -q {dir} 2>/dev/null && exit 1; \
         printf \"%s\\n\" \"$fallback\""
    );
    format!("sh -lc {}", shell_quote(&script))
}

pub(crate) fn is_mounted(path: &Path) -> bool {
    #[cfg(target_os = "linux")]
    {
        let Ok(mounts) = std::fs::read_to_string("/proc/self/mounts") else {
            return false;
        };
        let target = path.to_string_lossy();
        return mounts
            .lines()
            .any(|line| line.split_whitespace().nth(1) == Some(target.as_ref()));
    }
    #[cfg(not(target_os = "linux"))]
    {
        std::process::Command::new("mountpoint")
            .arg("-q")
            .arg(path)
            .status()
            .is_ok_and(|status| status.success())
    }
}

fn slug(title: &str) -> String {
    let mut out = String::new();
    for ch in title.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_matches('-').to_string();
    if out.is_empty() {
        "server".to_string()
    } else {
        out
    }
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

fn double_quote(value: &str) -> String {
    let escaped = value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('$', "\\$")
        .replace('`', "\\`");
    format!("\"{escaped}\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slug_is_safe_for_a_directory() {
        assert_eq!(slug("My Server / dev"), "my-server-dev");
        assert_eq!(slug("aur.archlinux.org"), "aur-archlinux-org");
        assert_eq!(slug("  "), "server");
    }

    #[test]
    fn ssh_config_lists_concrete_aliases_only() {
        let hosts = parse_ssh_config_hosts(
            "Host dev\n  HostName example.com\nHost *.internal !bad\nHost madputer cardputer\n",
        );
        assert_eq!(
            hosts
                .iter()
                .map(|host| host.title.as_str())
                .collect::<Vec<_>>(),
            vec!["dev", "madputer", "cardputer"]
        );
    }

    #[test]
    fn the_unmount_command_uses_fusermount_and_leaves_the_mount() {
        let spec = RemoteSpec {
            title: "dev".into(),
            host: "user@example.com".into(),
            path: "/srv".into(),
            port: None,
            icon: None,
        };
        let command = unmount_command(&spec);
        assert!(command.contains("fusermount3 -u"));
        assert!(command.contains("mountpoint -q"));
        assert!(command.contains("$PWD"));
        assert!(command.contains("${HOME:-/}"));
        assert!(
            command.find("cd \"$fallback\"").unwrap() < command.find("fusermount3 -u").unwrap(),
            "the shell must leave the mount before it tries to unmount it"
        );

        let tokens = crate::opening::tokenize_command(&command);
        assert_eq!(tokens.len(), 3, "sh -lc must receive one script token");
        assert_eq!(tokens[0], "sh");
        assert_eq!(tokens[1], "-lc");
        assert!(tokens[2].contains("fusermount3"));
    }

    #[test]
    fn the_command_quotes_the_target_and_prints_the_mount() {
        let spec = RemoteSpec {
            title: "dev".into(),
            host: "user@example.com".into(),
            path: "/srv".into(),
            port: Some(2222),
            icon: None,
        };
        let command = mount_command(&spec);
        assert!(command.contains("sshfs"));
        assert!(command.contains("-p 2222"));
        assert!(command.contains("\"user@example.com:/srv\""));
        assert!(command.contains("printf"));

        let tokens = crate::opening::tokenize_command(&command);
        assert_eq!(tokens.len(), 3, "sh -lc must receive one script token");
        assert_eq!(tokens[0], "sh");
        assert_eq!(tokens[1], "-lc");
        assert!(tokens[2].contains("sshfs"));
    }
}
