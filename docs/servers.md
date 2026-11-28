# Remote servers

filesquirrel can browse SSH/SFTP servers as ordinary directories. A server is
mounted on demand with `sshfs`, so the file list, previews, selection, copy and
trash actions keep working through the normal local browser.

Nothing is mounted when filesquirrel starts. You choose a server explicitly,
and you choose when to disconnect it.

Print this guide from the installed program with:

```console
fsq help servers
```

## Requirements

On Linux:

- `sshfs`
- `fusermount3` from `fuse3`
- `mountpoint` from `util-linux`
- `ssh` from `openssh`, with your keys and `~/.ssh/config`

Authentication uses your SSH agent and key files. filesquirrel does not ask
for passwords; the underlying `ssh` process runs with `BatchMode=yes`.
Make sure the server works from a terminal first:

```console
ssh my-server
```

That also accepts a new host key and puts it in `~/.ssh/known_hosts`. If the
host key has changed, filesquirrel refuses the connection in the same way
OpenSSH does; verify the new key before changing `known_hosts`.

## Adding a server

There are two ways to make a server available to the picker.

### Use your SSH config

Concrete `Host` names from `~/.ssh/config` are listed automatically. Host
aliases therefore behave exactly like they do in a shell: `HostName`, `User`,
`Port` and `IdentityFile` are handled by your existing SSH configuration.

```sshconfig
Host my-server
    HostName 203.0.113.10
    User druid
    IdentityFile ~/.ssh/id_ed25519
```

Wildcard blocks such as `Host *` are not listed. A block with several names,
such as `Host dev staging`, creates one entry per name. An explicit
`[[places.remote]]` entry with the same title takes precedence.

### Add an explicit entry

Use `[[places.remote]]` when you want a fixed remote path, a different title,
a port, or an icon:

```toml
[[places.remote]]
title = "dev"
host = "druid@example.com"
path = "/srv/app"
port = 22
icon = "󰣀"
```

The fields are:

| Field | Required | Meaning |
| --- | --- | --- |
| `title` | yes | Name shown in the picker and in Places |
| `host` | yes | `user@host`, or a `Host` alias from `~/.ssh/config` |
| `path` | no | Remote directory to open; defaults to `/` |
| `port` | no | SSH port when it is not already set in SSH config |
| `icon` | no | Sidebar glyph; defaults to a server glyph |

The config file is normally `~/.config/filesquirrel/config.toml`; use
`fsq --config FILE` to load a different one.

## Connecting

Press `Shift+F2` to open the Servers picker.

- `Up` / `Down` moves through the list.
- `Enter` connects to the selected server.
- A number or letter shown before an entry selects it directly.
- `Esc` closes the picker without connecting.
- `○` means not mounted; `●` means already mounted.

filesquirrel mounts the server only after you choose it. Connection progress
appears in the status line. When the mount succeeds, filesquirrel opens the
remote directory and the server appears under **Remote** in Places. It is not
duplicated under **Devices**.

Mounts are made in:

```text
$XDG_CACHE_HOME/filesquirrel/remotes/<title>
```

or `~/.cache/filesquirrel/remotes/<title>` when `XDG_CACHE_HOME` is not set.

The mount stays in place when you quit filesquirrel. This is intentional:
another program can use it, and the next connection can reuse it.

## Disconnecting

Press `Ctrl+F2` to open the disconnection picker. It lists only mounted
servers. Pick one with `Up` / `Down` and `Enter`, or use its shortcut.

If the current directory is inside the mount being removed, filesquirrel first
changes to your home directory and then unmounts it. If the mount is busy,
filesquirrel retries with a lazy unmount. The **Remote** entry disappears from
Places when the mount is gone.

You can also unmount from a shell:

```console
fusermount3 -u ~/.cache/filesquirrel/remotes/my-server
```

Use the actual title-based directory name. For example, a server titled
`aur.archlinux.org` uses `aur-archlinux-org`.

## Authentication and security

- Keys are read from your SSH agent and SSH configuration. Passphrase-protected
  keys must already be unlocked in the agent.
- Password prompts are disabled. A server that only accepts passwords is not
  usable through this feature.
- Host keys are checked through `known_hosts`.
- `places.remote` never contains a private key path or a password; keep those
  in `~/.ssh/config` and your SSH agent.
- An SSH mount is only as private as the remote account and the local mount
  directory. Do not put secrets in the remote path or title.

## Changing the keys

The actions are ordinary filesquirrel key bindings:

```toml
[keys]
remote_servers     = "shift+F2"
disconnect_servers = "ctrl+F2"
```

Set an action to `[]` to unbind it, or use any key syntax supported by
filesquirrel (for example `"ctrl+shift+s"`).

The full key reference is in the in-app help overlay, opened with `?`.

## Troubleshooting

### `Servers — sshfs not found`

Install `sshfs` and make sure it is on `PATH`. On Arch Linux:

```console
sudo pacman -S sshfs
```

### `my-server: command failed`

The mount command failed. Check, in this order:

1. `ssh my-server` works in a terminal.
2. The host key is present in `known_hosts`.
3. The key is unlocked in the agent.
4. The remote path exists and is readable.
5. `sshfs` and `fusermount3` are installed.

The picker stays open after a failure so you can try another server or `Esc`
to close it.

### `Permission denied`

The remote user cannot read the requested path. Try a different `path` in the
explicit entry, or connect with the SSH alias whose `User` is correct.

### `Host key verification failed`

The host is new or its key changed. Verify the fingerprint, then run `ssh` once
to add the key. Never accept a changed key without checking it.

### The mount is busy

filesquirrel changes out of the mount before unmounting it and falls back to a
lazy unmount. A process outside filesquirrel may still be using files in the
mount. Close that process, then unmount again if the server is still listed.

### The connection freezes or drops

The mount uses `ServerAliveInterval=15` and reconnect support. After a long
sleep or network change, disconnect with `Ctrl+F2` and connect again. If a
stale mount is left behind, unmount it with `fusermount3 -u` before
reconnecting.

## Limitations

- This is an `sshfs` mount, not a native SFTP file-operation layer. Operations
  follow FUSE and SSHFS semantics.
- Remote latency and throughput depend on the server and network. Large copies
  and previews can be slower than local files.
- Password authentication is intentionally unsupported.
- Servers are managed through `~/.ssh/config` and `[[places.remote]]`; the
  current picker does not add, edit or delete server definitions.
- Mounts are not removed automatically on exit.
