use super::*;

fn child() -> Vec<OsString> {
    [
        "/usr/bin/filesquirrel",
        "--portal-chooser",
        "--socket",
        "/tmp/request.sock",
    ]
    .map(OsString::from)
    .to_vec()
}

#[test]
fn chooser_args_give_portal_windows_a_stable_identity() {
    let cases = [
        (
            TerminalAdapter::Kitty,
            &[
                "--title",
                "filesquirrel File Chooser",
                "--app-id",
                "io.github.filesquirrel_fm.filesquirrel.filechooser",
            ][..],
        ),
        (
            TerminalAdapter::Ghostty,
            &[
                "--title=filesquirrel File Chooser",
                "--class=io.github.filesquirrel_fm.filesquirrel.filechooser",
                "-e",
            ][..],
        ),
        (
            TerminalAdapter::Foot,
            &[
                "--title=filesquirrel File Chooser",
                "--app-id=io.github.filesquirrel_fm.filesquirrel.filechooser",
            ][..],
        ),
        (
            TerminalAdapter::FootClient,
            &[
                "--title=filesquirrel File Chooser",
                "--app-id=io.github.filesquirrel_fm.filesquirrel.filechooser",
            ][..],
        ),
        (
            TerminalAdapter::WezTerm,
            &[
                "start",
                "--class",
                "io.github.filesquirrel_fm.filesquirrel.filechooser",
                "--",
            ][..],
        ),
        (
            TerminalAdapter::Alacritty,
            &[
                "--title",
                "filesquirrel File Chooser",
                "--class",
                "io.github.filesquirrel_fm.filesquirrel.filechooser",
                "--command",
            ][..],
        ),
        (
            TerminalAdapter::Rio,
            &[
                "--title-placeholder",
                "filesquirrel File Chooser",
                "--command",
            ][..],
        ),
        (
            TerminalAdapter::Konsole,
            &["-p", "tabtitle=filesquirrel File Chooser", "-e"][..],
        ),
        (
            TerminalAdapter::Gnome,
            &[
                "--title",
                "filesquirrel File Chooser",
                "--class=io.github.filesquirrel_fm.filesquirrel.filechooser",
                "--",
            ][..],
        ),
        (
            TerminalAdapter::Xterm,
            &[
                "-T",
                "filesquirrel File Chooser",
                "-class",
                "io.github.filesquirrel_fm.filesquirrel.filechooser",
                "-e",
            ][..],
        ),
    ];

    for (terminal, prefix) in cases {
        assert_eq!(
            terminal.chooser_args(&child()),
            prefix
                .iter()
                .copied()
                .chain([
                    "/usr/bin/filesquirrel",
                    "--portal-chooser",
                    "--socket",
                    "/tmp/request.sock"
                ])
                .map(OsString::from)
                .collect::<Vec<_>>(),
        );
    }
}

#[test]
fn supported_config_names_round_trip() {
    for name in [
        "kitty",
        "ghostty",
        "foot",
        "footclient",
        "wezterm",
        "alacritty",
        "rio",
        "konsole",
        "gnome-terminal",
        "xterm",
    ] {
        assert_eq!(TerminalAdapter::from_name(name).unwrap().name(), name);
    }
}
