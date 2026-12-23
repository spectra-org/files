# Spectra Files

A file manager for Linux with [yazi](https://github.com/sxyazi/yazi)'s keys and three columns, in a window.

## Features

- yazi's default keymap, or your own `keymap.toml`.
- Copy, move, trash, bulk rename in `$EDITOR`, undo; archives extract with one key.
- Search by name (fd), by content (ripgrep), and jumps with zoxide.
- Drives, phones (KDE Connect), and sftp, smb, WebDAV and ftp servers through GVfs.
- Nextcloud sync states and menu, from [Spectra Nextcloud](https://github.com/spectra-org/nextcloud) or the official desktop client.
- The Open and Save dialog for Firefox, GTK, Qt and Flatpak apps, through the FileChooser portal.

Works with the [Spectra shell](https://github.com/spectra-org/shell), on its own, or on KDE Plasma and GNOME.

## Install

```nix
# flake.nix
inputs.spectra-files.url = "github:spectra-org/files";

# home-manager
imports = [ inputs.spectra-files.homeManagerModules.default ];
programs.spectra.files.enable = true;

# NixOS, for the file dialogs and devices
imports = [ inputs.spectra-files.nixosModules.default ];
programs.spectra.files.portal.enable = true;
services.gvfs.enable = true;
```

## Usage

```sh
spectra-files app
```

Or bind it in Hyprland: `hl.bind("SUPER + E", hl.dsp.exec_cmd("spectra-files app toggle"))`.

## Configuration

Settings go in `programs.spectra.files.settings` or `~/.config/spectra/files.toml`. Every setting: [spectra-org.github.io/apps/files](https://spectra-org.github.io/apps/files). Every key, the CLI, other desktops and how it works: [`docs/details.md`](docs/details.md).

## Development

```sh
nix develop -c cargo test --workspace
nix develop -c tools/gallery/render.sh <outdir> all   # the window off-screen
nix flake check
```

## License

GPL-3.0-only. Shared code comes from the [kit](https://github.com/spectra-org/kit). yazi's default keymap is vendored under its MIT licence (`CREDITS.md`).
