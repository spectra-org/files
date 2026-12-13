# Spectra Files

A file manager for Linux that works like [yazi](https://github.com/sxyazi/yazi): its keys, its modes and its three columns, in a window drawn like the rest of Spectra. It is also the file chooser for other apps: with its FileChooser portal the Open and Save dialogs of Firefox, GTK, Qt and Flatpak apps open as a Files window. It works on its own or with the [Spectra shell](https://github.com/spectra-org/shell).

| What | Supported |
| --- | --- |
| Keys | yazi's default keymap, or your own in yazi's `keymap.toml` shape |
| Files | copy, move, links, trash and delete, rename (several at once in `$EDITOR`), undo; a sort per folder |
| Archives | "Extract here" as yazi: zip, 7z, rar, tar and its compressions, …; encrypted ones ask their password |
| Search | names (fd), contents (ripgrep), jumps (zoxide) |
| Devices | drives and phones: mount, unmount, eject, LUKS |
| Phones | through KDE Connect ([Spectra Connect](https://github.com/spectra-org/connect), else kdeconnectd itself): send files (`g s`, the right-click menu), its storage in Places |
| Servers | sftp, smb, WebDAV and ftp through GVfs; root over ssh and sudo |
| Nextcloud | with Spectra's Nextcloud sync service: sync states on the icons, share links, versions, activity, conflicts; your account in Places. Without it, the official Nextcloud desktop client's states and menu, as in Dolphin and Nautilus |
| File dialogs | Open and Save for any app that uses the FileChooser portal |

## Install

```nix
# flake.nix
inputs.spectra-files.url = "github:spectra-org/files";

# home-manager
imports = [ inputs.spectra-files.homeManagerModules.default ];
programs.spectra.files.enable = true;

# NixOS, for the file dialogs
imports = [ inputs.spectra-files.nixosModules.default ];
programs.spectra.files.portal.enable = true;
# devices and servers (Places, g n): GVfs, as for Nautilus
services.gvfs.enable = true;
```

Then `spectra-files app`, or bind it in Hyprland: `hl.bind("SUPER + E", hl.dsp.exec_cmd("spectra-files app toggle"))`.

Settings go under `programs.spectra.files.settings` or in `~/.config/spectra/files.toml`. Every setting: https://spectra-org.github.io/apps/files. Everything it does, the CLI and how it works inside: `docs/details.md`.

## Files on another desktop

Files needs nothing of Spectra's shell. On KDE Plasma (or GNOME) with home-manager, `programs.spectra.files.enable = true;` is all: with the official Nextcloud desktop client running, Files shows its sync states on the icons and its menu under "Nextcloud ▸" (the actions open the client's own windows), as Dolphin and Nautilus do. A branded client: `nextcloud.client = "<its name>"`. With KDE Connect running (Plasma starts kdeconnectd), Files lists the phones in reach in Places (their storage opens there) and sends files to them ("Send to <phone>", `g s`). Spectra's own sync service ([nextcloud](https://github.com/spectra-org/nextcloud)) and [Connect](https://github.com/spectra-org/connect) are optional extras; while one runs, Files uses it instead (Connect adds SMS and its own window).

The window there is the desktop's to place (the kit's AppWindow without Hyprland): it opens where the desktop puts new windows, at the size it was left at, maximized if it was closed maximized (`$XDG_STATE_HOME/spectra/files/window.json`, `"desktop"`); opening it again while it is open brings it to the current virtual desktop. `[window] window` (float, tile, rules) is for Hyprland only.

Its title bar (WC1): on KDE, GNOME and other floating desktops the window asks for none and has its own minimize, maximize and close at the header's right end (close red on hover); the header's empty space moves the window (a double click maximizes), the edges resize, and the path stops at 560 px so that space stays. On Hyprland, sway, niri and river nothing changes. `[window] decorations = "auto" | "app" | "system" | "none"`: auto (default) as said, app always the window's own buttons, system the desktop's title bar, none neither. Without the title bar KWin's window menu is still Alt+F3.

## Licence

GPL-3.0-only (`LICENSE`). Shared code comes from the [kit](https://github.com/spectra-org/kit); yazi's default keymap is vendored under its MIT licence (`CREDITS.md`).
