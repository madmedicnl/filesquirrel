use super::{
    arguments::{self, Action},
    help_output,
    options::Options,
    portal, shell_commands,
};
use anyhow::Result;
use std::{env, process::ExitCode};

pub(crate) fn run() -> Result<ExitCode> {
    dispatch(arguments::parse(env::args().skip(1))?)
}

fn dispatch(action: Action) -> Result<ExitCode> {
    match action {
        Action::Run(options) => execute_filesquirrel(options),
        Action::Help(topic) => {
            help_output::print_help(topic);
            Ok(ExitCode::SUCCESS)
        }
        Action::Version => {
            println!("fsq {}", env!("CARGO_PKG_VERSION"));
            Ok(ExitCode::SUCCESS)
        }
        Action::ShellIntegration(command) => {
            shell_commands::execute(command)?;
            Ok(ExitCode::SUCCESS)
        }
        Action::Portal(command) => portal::execute(command).map(|()| ExitCode::SUCCESS),
        Action::PortalChooser(socket) => {
            filesquirrel::run_portal_chooser(socket).map(|()| ExitCode::SUCCESS)
        }
        Action::PortalService => filesquirrel::run_portal_service().map(|()| ExitCode::SUCCESS),
        Action::UserFsHelper => filesquirrel::run_user_fs_helper().map(|()| ExitCode::SUCCESS),
    }
}

fn execute_filesquirrel(options: Options) -> Result<ExitCode> {
    let Options {
        start_dir,
        start_focus,
        reveal_hidden_start_focus,
        cwd_file,
        chooser_file,
        save_as,
        save_as_path,
        config_file,
        theme_file,
    } = options;

    filesquirrel::run_with_startup_options(
        filesquirrel::RunOptions {
            start_dir,
            cwd_file,
        },
        start_focus,
        reveal_hidden_start_focus,
        chooser_file,
        if save_as { Some(save_as_path) } else { None },
        config_file,
        theme_file,
    )
    .map(exit_code)
}

fn exit_code(outcome: filesquirrel::RunOutcome) -> ExitCode {
    match outcome {
        filesquirrel::RunOutcome::Success => ExitCode::SUCCESS,
        filesquirrel::RunOutcome::Cancelled => ExitCode::FAILURE,
    }
}
