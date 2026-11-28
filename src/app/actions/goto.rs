use super::super::App;
use crate::background_jobs::{job_requests::GotoCommandRequest, job_results::GotoCommandBuild};
use crate::goto_menu::{GotoDestination, GotoMenu, GotoMenuEntry, build_goto_menu};
use anyhow::Result;

impl App {
    pub fn goto_is_open(&self) -> bool {
        self.overlays.goto.is_some()
    }

    pub fn goto_title(&self) -> &str {
        self.overlays
            .goto
            .as_ref()
            .map(|menu| menu.title())
            .unwrap_or("")
    }

    pub fn goto_row_count(&self) -> usize {
        self.overlays
            .goto
            .as_ref()
            .map_or(0, crate::goto_menu::GotoMenu::len)
    }

    pub fn goto_row_label(&self, index: usize) -> &str {
        self.overlays
            .goto
            .as_ref()
            .and_then(|menu| menu.entry(index))
            .map(crate::goto_menu::GotoMenuEntry::label)
            .unwrap_or("")
    }

    pub fn goto_selected_index(&self) -> usize {
        self.overlays
            .goto
            .as_ref()
            .map_or(0, crate::goto_menu::GotoMenu::selected_index)
    }

    pub fn goto_row_shortcut(&self, index: usize) -> Option<char> {
        self.overlays
            .goto
            .as_ref()
            .and_then(|menu| menu.entry(index))
            .map(crate::goto_menu::GotoMenuEntry::shortcut)
    }
}

impl App {
    pub(crate) fn open_goto_overlay(&mut self) {
        self.overlays.help = false;
        self.pending_goto_command = None;
        self.overlays.goto = Some(build_goto_menu(
            &crate::config::goto().entries,
            &self.places.rows,
        ));
        self.status.clear();
    }

    /// Show saved SSH/SFTP servers without mounting anything. Picking one runs
    /// sshfs through the normal Goto background job, so the TUI stays alive.
    pub(crate) fn open_remote_servers(&mut self) {
        self.overlays.help = false;
        self.pending_goto_command = None;
        let remotes = crate::places::remote::servers(&crate::config::places().remotes);
        if remotes.is_empty() {
            self.overlays.goto = None;
            self.status = "Geen servers in [[places.remote]]".to_string();
            return;
        }
        let entries = remotes
            .iter()
            .enumerate()
            .map(|(index, remote)| {
                let mounted =
                    crate::places::remote::is_mounted(&crate::places::remote::mount_dir(remote));
                let marker = if mounted { "●" } else { "○" };
                GotoMenuEntry::new(
                    remote_shortcut(index),
                    remote_label(remote, marker),
                    GotoDestination::Command {
                        title: remote.title.clone(),
                        command: crate::places::remote::mount_command(remote),
                        long_running: true,
                        progress: "verbinden…".to_string(),
                    },
                )
            })
            .collect();
        let sshfs_missing = std::process::Command::new("sshfs")
            .arg("-V")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_err();
        let title = if sshfs_missing {
            "Servers — sshfs ontbreekt"
        } else {
            "Servers"
        };
        self.overlays.goto = Some(GotoMenu::with_title(title, entries));
        self.status.clear();
    }

    /// The mirror of the Servers list: only mounted servers, and picking one
    /// unmounts it. If the current directory is inside that mount, filesquirrel
    /// moves home instead of staying in the now-empty cache directory.
    pub(crate) fn open_disconnect_servers(&mut self) {
        self.overlays.help = false;
        self.pending_goto_command = None;
        let mounted = crate::places::remote::servers(&crate::config::places().remotes)
            .into_iter()
            .filter(|remote| {
                crate::places::remote::is_mounted(&crate::places::remote::mount_dir(remote))
            })
            .collect::<Vec<_>>();
        if mounted.is_empty() {
            self.overlays.goto = None;
            self.status = "Geen gekoppelde servers".to_string();
            return;
        }
        let entries = mounted
            .iter()
            .enumerate()
            .map(|(index, remote)| {
                GotoMenuEntry::new(
                    remote_shortcut(index),
                    remote_label(remote, "●"),
                    GotoDestination::Command {
                        title: remote.title.clone(),
                        command: crate::places::remote::unmount_command(remote),
                        long_running: true,
                        progress: "ontkoppelen…".to_string(),
                    },
                )
            })
            .collect();
        self.overlays.goto = Some(GotoMenu::with_title("Servers — ontkoppelen", entries));
        self.status.clear();
    }

    pub(crate) fn dismiss_goto_overlay(&mut self) {
        self.overlays.goto = None;
        self.pending_goto_command = None;
    }

    pub(crate) fn goto_row_index_for_shortcut(&self, ch: char) -> Option<usize> {
        self.overlays
            .goto
            .as_ref()
            .and_then(|menu| menu.index_for_shortcut(ch))
    }

    pub(crate) fn goto_select_next(&mut self) {
        if let Some(menu) = self.overlays.goto.as_mut() {
            menu.select_next();
        }
    }

    pub(crate) fn goto_select_previous(&mut self) {
        if let Some(menu) = self.overlays.goto.as_mut() {
            menu.select_previous();
        }
    }

    pub(crate) fn confirm_selected_goto_entry(&mut self) -> Result<()> {
        let index = self.goto_selected_index();
        self.confirm_goto_index(index)
    }

    pub(crate) fn confirm_goto_index(&mut self, index: usize) -> Result<()> {
        let Some(destination) = self
            .overlays
            .goto
            .as_ref()
            .and_then(|menu| menu.destination(index))
        else {
            return Ok(());
        };

        match destination {
            GotoDestination::Top => {
                self.dismiss_goto_overlay();
                self.select_index(0);
            }
            GotoDestination::Path(path) => {
                self.dismiss_goto_overlay();
                self.set_dir(path)?;
            }
            GotoDestination::Command {
                title,
                command,
                long_running,
                progress,
            } => {
                self.goto_command_token = self.goto_command_token.wrapping_add(1);
                let token = self.goto_command_token;
                self.pending_goto_command = Some(token);
                let submitted = self.job_scheduler.submit_goto_command(GotoCommandRequest {
                    token,
                    title: title.clone(),
                    command,
                    cwd: self.file_browser.cwd.clone(),
                    long_running,
                });
                if submitted {
                    self.status = format!("{title}: {progress}");
                } else {
                    self.pending_goto_command = None;
                    self.status = format!("{title}: command failed");
                }
            }
            GotoDestination::Missing(status) => {
                self.status = status;
            }
        }

        Ok(())
    }

    pub(crate) fn apply_goto_command_job_result(&mut self, build: GotoCommandBuild) -> bool {
        if self.pending_goto_command != Some(build.token) {
            return false;
        }
        self.pending_goto_command = None;
        match build.result {
            Ok(path) => {
                self.overlays.goto = None;
                if let Err(error) = self.set_dir(path) {
                    self.status = format!("{}: {error}", build.title);
                }
            }
            Err(error) => self.status = format!("{}: {error}", build.title),
        }
        true
    }
}

fn remote_shortcut(index: usize) -> char {
    const DIGITS: [char; 10] = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '0'];
    if index < DIGITS.len() {
        DIGITS[index]
    } else {
        char::from(b'a' + ((index - DIGITS.len()) % 26) as u8)
    }
}

fn remote_label(remote: &crate::config::RemoteSpec, marker: &str) -> String {
    let endpoint = if remote.host == remote.title && remote.path == "/" {
        String::new()
    } else {
        format!("  {}:{}", remote.host, remote.path)
    };
    format!("{marker} {}{endpoint}", remote.title)
}
