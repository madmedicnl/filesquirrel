//! Commander mode: two independent directory panes, each with its own cwd,
//! selection and history. The active pane is the ordinary `App::file_browser`;
//! the other one is kept beside it and swapped in by Tab. That keeps every
//! existing action pointed at the pane the operator is using without teaching
//! the whole app about a second browser.

use anyhow::Result;

use crate::file_browser::FileBrowserState;
use crate::file_operations::ClipOp;

use super::App;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CommanderSide {
    Left,
    Right,
}

impl CommanderSide {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
        }
    }

    fn flipped(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

pub(crate) struct CommanderState {
    pub(crate) inactive: FileBrowserState,
    pub(crate) side: CommanderSide,
}

impl App {
    pub(crate) fn commander_enabled(&self) -> bool {
        self.commander.is_some()
    }

    pub(crate) fn toggle_commander(&mut self) {
        if self.commander.is_some() {
            self.commander = None;
            self.status = "Commander mode off".to_string();
            return;
        }

        let inactive = self.file_browser.fork_for_commander();
        self.commander = Some(CommanderState {
            inactive,
            side: CommanderSide::Left,
        });
        self.status = "Commander mode — Tab switches panes, F5/F6 copy or move".to_string();
    }

    pub(crate) fn switch_commander_pane(&mut self) -> Result<()> {
        let Some(mut commander) = self.commander.take() else {
            return Ok(());
        };

        let current = std::mem::replace(&mut self.file_browser, commander.inactive);
        commander.inactive = current;
        commander.side = commander.side.flipped();
        let side = commander.side;
        self.commander = Some(commander);

        // The incoming pane had no watcher while it was inactive, and may have
        // missed changes made by the active pane (not least a paste into it).
        self.reset_directory_watch();
        self.reload()?;
        self.status = format!("{} pane", side.label());
        Ok(())
    }

    pub(crate) fn commander_copy(&mut self) -> Result<()> {
        self.commander_transfer(ClipOp::Yank)
    }

    pub(crate) fn commander_move(&mut self) -> Result<()> {
        self.commander_transfer(ClipOp::Cut)
    }

    fn commander_transfer(&mut self, op: ClipOp) -> Result<()> {
        let Some(target) = self
            .commander
            .as_ref()
            .map(|commander| commander.inactive.cwd.clone())
        else {
            self.status = "F5/F6 need commander mode — press F1 first".to_string();
            return Ok(());
        };

        if target == self.file_browser.cwd {
            self.status = "Both panes are in the same directory".to_string();
            return Ok(());
        }

        match op {
            ClipOp::Yank => self.yank(),
            ClipOp::Cut => self.cut(),
        }
        if self.file_operations.clipboard_info().is_none() {
            self.status = "Nothing to copy or move".to_string();
            return Ok(());
        }

        let preparation = self.file_operations.prepare_paste(&target);
        if let Some(request) = preparation.request {
            self.job_scheduler.submit_paste(request);
        }
        self.status = preparation.status.unwrap_or_else(|| {
            let verb = if op == ClipOp::Yank {
                "Copying"
            } else {
                "Moving"
            };
            format!("{verb} to {}", crate::filesystem::display_path(&target))
        });
        Ok(())
    }

    pub(crate) fn edit_selected_in_text_editor(&mut self) -> Result<()> {
        let Some(entry) = self.selected_entry().cloned() else {
            self.status = "Nothing selected".to_string();
            return Ok(());
        };
        if entry.is_dir() {
            self.status = "Directories cannot be edited".to_string();
            return Ok(());
        }

        // Phase one opens the operator's editor. The integrated editor will
        // replace this without changing the F4 binding or the selected file.
        let editor = std::env::var("VISUAL")
            .or_else(|_| std::env::var("EDITOR"))
            .unwrap_or_else(|_| "nano".to_string());
        let mut tokens = crate::opening::tokenize_command(&editor);
        if tokens.is_empty() {
            self.status = "No text editor configured".to_string();
            return Ok(());
        }
        let program = tokens.remove(0);
        tokens.push(entry.path.display().to_string());
        self.pending_terminal_task = Some(crate::app::PendingTerminalTask::Command {
            program,
            args: tokens,
        });
        self.status = format!("Editing {}", entry.name);
        Ok(())
    }

    pub(crate) fn show_help_menu(&mut self) {
        self.overlays.help_scroll = 0;
        self.overlays.help = true;
    }
}
