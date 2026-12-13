# Generated from Spectra's Rust config types (107). Do not edit by hand:
# run spectra-org/shell/tools/nix-options/gen (the test spectra-org/shell/crates/spectra/tests/nix_options.rs
# fails while this file and the Rust types differ).
{ lib, o }:
let
  t = lib.types;
  d.Bookmark = t.submodule { options = {
    name = o.opt { type = t.str; description = "Shown instead of the folder's name."; rust = ""; };
    path = o.req { type = t.str; description = "`~/…` or an absolute path."; };
  }; };
  d.Close = t.enum [ "hide" "quit" ];
  d.Decorations = t.enum [ "auto" "app" "system" "none" ];
  d.Emblems = t.enum [ "all" "problems" "off" ];
  d.FolderSort = t.submodule { options = {
    by = o.opt { type = d.SortBy; description = "How the list is sorted (yazi's `sort_by`)."; rust = null; };
    dir_first = o.opt { type = t.bool; description = "Folders before files (inside each date group when grouped)."; rust = null; };
    groups = o.opt { type = d.Groups; description = "Date groups (`date`) while sorted by a time."; rust = null; };
    linemode = o.opt { type = d.Linemode; description = "What a row shows at its end (yazi's `linemode`)."; rust = null; };
    path = o.req { type = t.str; description = "An XDG user dir's name (`download`, `documents`, `pictures`,\n`music`, `videos`, `desktop`), `~/…` or an absolute path."; };
    reverse = o.opt { type = t.bool; description = "The other way round (`true` with a time: newest first)."; rust = null; };
    subfolders = o.opt { type = t.bool; description = "The rule holds in the folder's subfolders too."; rust = false; };
  }; };
  d.Groups = t.enum [ "off" "date" ];
  d.KeyEntry = t.submodule { options = {
    desc = o.opt { type = t.str; description = "Shown in help and in the which popup."; rust = ""; };
    on = o.req { type = (t.listOf t.str); description = "The keys in yazi's notation (`g`, `<C-a>`, `<S-Enter>`, `<Space>`); a\nlist is a sequence."; };
    run = o.req { type = (t.listOf t.str); description = "The commands, as yazi's (`arrow next`, `cd ~/Projects`); `noop`\nunbinds a default."; };
  }; };
  d.KeymapConfig = t.submodule { options = {
    cmp = o.opt { type = d.LayerKeys; description = "One layer's changes."; rust = { append_keymap = [ ]; keymap = null; prepend_keymap = [ ]; }; };
    confirm = o.opt { type = d.LayerKeys; description = "One layer's changes."; rust = { append_keymap = [ ]; keymap = null; prepend_keymap = [ ]; }; };
    help = o.opt { type = d.LayerKeys; description = "One layer's changes."; rust = { append_keymap = [ ]; keymap = null; prepend_keymap = [ ]; }; };
    input = o.opt { type = d.LayerKeys; description = "One layer's changes."; rust = { append_keymap = [ ]; keymap = null; prepend_keymap = [ ]; }; };
    list = o.opt { type = d.LayerKeys; description = "Files' own: how every list overlay (help, tasks, pick, confirm, the\nwhich popup) moves, on top of its yazi layer, which wins."; rust = { append_keymap = [ ]; keymap = null; prepend_keymap = [ ]; }; };
    mgr = o.opt { type = d.LayerKeys; description = "One layer's changes."; rust = { append_keymap = [ ]; keymap = null; prepend_keymap = [ ]; }; };
    pick = o.opt { type = d.LayerKeys; description = "One layer's changes."; rust = { append_keymap = [ ]; keymap = null; prepend_keymap = [ ]; }; };
    spot = o.opt { type = d.LayerKeys; description = "One layer's changes."; rust = { append_keymap = [ ]; keymap = null; prepend_keymap = [ ]; }; };
    tasks = o.opt { type = d.LayerKeys; description = "One layer's changes."; rust = { append_keymap = [ ]; keymap = null; prepend_keymap = [ ]; }; };
  }; };
  d.LayerKeys = t.submodule { options = {
    append_keymap = o.opt { type = (t.listOf d.KeyEntry); description = "After the defaults."; rust = [ ]; };
    keymap = o.opt { type = (t.listOf d.KeyEntry); description = "Replaces the layer's defaults."; rust = null; };
    prepend_keymap = o.opt { type = (t.listOf d.KeyEntry); description = "Before the defaults: these win."; rust = [ ]; };
  }; };
  d.Linemode = t.enum [ "none" "size" "btime" "mtime" "permissions" "owner" ];
  d.Mgr = t.submodule { options = {
    groups = o.opt { type = d.Groups; description = "Date groups where no folder sort says (`[[sort.folder]]`)."; rust = "off"; };
    linemode = o.opt { type = d.Linemode; description = "What a row shows at its end (yazi's `linemode`)."; rust = "none"; };
    ratio = o.opt { type = (t.listOf t.ints.u32); description = "The widths of the parent, current and preview columns."; rust = [ 1 4 3 ]; };
    scrolloff = o.opt { type = (t.ints.between 0 50); description = "Rows kept between the cursor and the list's edge."; rust = 5; };
    show_hidden = o.opt { type = t.bool; description = "Show dotfiles."; rust = false; };
    show_symlink = o.opt { type = t.bool; description = "Show a link's target in the status line."; rust = true; };
    sort_by = o.opt { type = d.SortBy; description = "How the list is sorted (yazi's `sort_by`)."; rust = "alphabetical"; };
    sort_dir_first = o.opt { type = t.bool; description = "Folders before files."; rust = true; };
    sort_reverse = o.opt { type = t.bool; description = "The other way round."; rust = false; };
    sort_sensitive = o.opt { type = t.bool; description = "Upper and lower case sort apart."; rust = false; };
  }; };
  d.Modes = t.submodule { options = {
    sharing = o.opt { type = d.Sharing; description = "What a screen share shows of the window: everything but the\npreview pane's content (not rendered at all), or all."; rust = "hide"; };
  }; };
  d.Nextcloud = t.submodule { options = {
    client = o.opt { type = t.str; description = "The official Nextcloud desktop client's name, used while Spectra's\nsync service does not answer: its socket is\n`$XDG_RUNTIME_DIR/<client>/socket` (a branded client has its own\nname). Read when Files' service starts."; rust = "Nextcloud"; };
    emblems = o.opt { type = d.Emblems; description = "Which files in a synced folder carry a badge on their icon.\n\n- `all`: Every file in a synced folder, synced ones with a check (Nautilus).\n- `problems`: Only what needs you (syncing, pending, conflict, error) and shared\nfiles.\n- `off`: None (the menu and the details stay)."; rust = "all"; };
  }; };
  d.Notify = t.submodule { options = {
    failed = o.opt { type = t.bool; description = "A task, mount or connection failed."; rust = true; };
    mounted = o.opt { type = t.bool; description = "A drive or phone was mounted."; rust = true; };
    safe_to_remove = o.opt { type = t.bool; description = "A drive was ejected or unmounted: safe to remove."; rust = true; };
    servers = o.opt { type = t.bool; description = "A server went away, and came back."; rust = true; };
    task_secs = o.opt { type = (t.ints.between 0 3600); description = "How long a task must have run to be told (seconds)."; rust = 5; };
    tasks = o.opt { type = t.bool; description = "A copy, move or delete finished that took `task_secs` or longer,\nwhile the window was hidden or not focused."; rust = true; };
    tasks_focused = o.opt { type = t.bool; description = "Also when the window is focused."; rust = false; };
  }; };
  d.OpenConfig = t.submodule { options = {
    append_rules = o.opt { type = (t.listOf d.OpenRule); description = "Tried after the defaults."; rust = [ ]; };
    prepend_rules = o.opt { type = (t.listOf d.OpenRule); description = "Tried before the defaults."; rust = [ ]; };
    rules = o.opt { type = (t.listOf d.OpenRule); description = "Replaces the default rules."; rust = null; };
  }; };
  d.OpenRule = t.submodule { options = {
    mime = o.opt { type = t.str; description = "A mime glob (`text/*`, `{audio,video}/*`); folders are `folder/*`."; rust = null; };
    url = o.opt { type = t.str; description = "A file name glob (`*.md`, `*` for every file)."; rust = null; };
    use = o.req { type = (t.listOf t.str); description = "Opener names, in order."; };
  }; };
  d.Opener = t.submodule { options = {
    block = o.opt { type = t.bool; description = "Needs a terminal: runs in `terminal` (yazi takes over its own)."; rust = false; };
    desc = o.opt { type = t.str; description = "Shown in \"Open with\" (`O`)."; rust = ""; };
    for = o.opt { type = t.str; description = "Only on this OS (`unix`, `linux`, …); others are skipped."; rust = null; };
    orphan = o.opt { type = t.bool; description = "Started on its own, not watched as a task."; rust = false; };
    run = o.req { type = t.str; description = "The command, split like a shell line (`$VAR` and `\${VAR:-x}` filled\nfrom the environment); `%s`, `%s1`, `%d`, `%d1` as above."; };
  }; };
  d.PickRemember = t.enum [ "app" "shared" "off" ];
  d.Picker = t.submodule { options = {
    remember = o.opt { type = d.PickRemember; description = "Where a picker opens when the app names no folder: the folder you\nlast picked in from the same app (`app`: its portal id, else its\nwindow class; an app seen first opens where any app last picked),\nfrom any app (`shared`), or home (`off`). Kept in Files' state\n(`picks.json`)."; rust = "app"; };
  }; };
  d.Places = t.submodule { options = {
    bookmarks = o.opt { type = (t.listOf d.Bookmark); rust = [ ]; };
    nextcloud = o.opt { type = t.bool; description = "The NEXTCLOUD section (174): the shared Nextcloud account to browse\nover WebDAV and the synced folders, while the Nextcloud sync service\nruns."; rust = true; };
    recent_max = o.opt { type = (t.ints.between 0 50); description = "How many recent servers Network lists (`g n` suggests them all)."; rust = 5; };
    servers = o.opt { type = (t.listOf d.Server); description = "Your servers: pinned first under Network."; rust = [ ]; };
    ssh_hosts = o.opt { type = d.SshHosts; description = "`Host` entries of `~/.ssh/config` (read only, `Include` followed).\n\n- `suggest`: In Connect to server's suggestions (`g n`) only.\n- `places`: Also listed under Network in Places.\n- `off`: Not read."; rust = "suggest"; };
  }; };
  d.Remember = t.enum [ "state" "session" ];
  d.Remote = t.submodule { options = {
    poll_secs = o.opt { type = (t.ints.between 1 600); description = "How often a remote folder on screen is read again (no change\nevents come from a server)."; rust = 5; };
    preview_max = o.opt { type = t.ints.unsigned; description = "The largest remote file previewed (bytes); bigger ones only open."; rust = 67108864; };
    reconnect_tries = o.opt { type = (t.ints.between 0 50); description = "How often a lost server is connected again before giving up (`R`\ntries once more)."; rust = 5; };
  }; };
  d.Server = t.submodule { options = {
    name = o.opt { type = t.str; rust = ""; };
    sftp_server = o.opt { type = t.str; description = "As root only: the server's sftp-server program (`sudo` runs it),\nwhen it is not found by itself (`command -v`, the usual places,\nsshd_config's `Subsystem sftp`), e.g. a NAS's own path."; rust = ""; };
    uri = o.req { type = t.str; description = "A GVfs location: `sftp://host/path`, `smb://nas/share`,\n`davs://host/dav`, `ftp://host`; no password in it. As root:\n`sftp+sudo://admin@nas/` (your ssh keys, then sudo on the server)."; };
  }; };
  d.Sharing = t.enum [ "hide" "shown" ];
  d.Sort = t.submodule { options = {
    folder = o.opt { type = (t.listOf d.FolderSort); description = "Sorts per folder, the first that matches wins; setting the list\nreplaces the default (Downloads newest first by when its files\narrived, grouped by date)."; rust = [ { by = "btime"; dir_first = false; groups = "date"; linemode = "btime"; path = "download"; reverse = true; subfolders = false; } ]; };
    remember = o.opt { type = d.Remember; description = "Where a sort you change with `,` (or the View menu) is kept for its\nfolder: Files' state (`sort.json`, kept across restarts) or this\nrun only. \"Back to this folder's default\" drops it."; rust = "state"; };
  }; };
  d.SortBy = t.enum [ "none" "mtime" "btime" "extension" "alphabetical" "natural" "size" "random" ];
  d.SshHosts = t.enum [ "suggest" "places" "off" ];
  d.Tasks = t.submodule { options = {
    file_workers = o.opt { type = (t.ints.between 1 16); rust = 3; };
  }; };
  d.WindowConfig = t.submodule { options = {
    close = o.opt { type = d.Close; description = "Closing hides the window (the process stays) or ends the app."; rust = "hide"; };
    decorations = o.opt { type = d.Decorations; description = "The window's title bar and buttons (179 WC1): `auto` draws the\nwindow's own minimize, maximize and close in its header on a\nfloating desktop (KDE, GNOME) and nothing on a tiling one (Hyprland,\nsway, niri, river); `app` always the window's own buttons (no\ndesktop title bar); `system` the desktop's title bar; `none`\nneither (the header still moves the window, the edges resize)."; rust = "auto"; };
    window = o.opt { type = d.WindowPlace; description = "How the window is placed: opened at its size so Hyprland floats and\ncentres it, left to Hyprland (tiled), or to the user's rules."; rust = "float"; };
  }; };
  d.WindowPlace = t.enum [ "float" "tile" "rules" ];
  d.YaziConfig = t.enum [ "off" ];
  d.Zoxide = t.submodule { options = {
    update_db = o.opt { type = t.bool; description = "Every folder you enter is added to zoxide's list (`zoxide add`),\nso `Z` and your shell's `z` learn from Files too."; rust = true; };
  }; };
in
{
  enable = o.opt { type = t.bool; description = "Use the files app (on where it is installed unless set)."; rust = true; };
  icons = o.opt { type = (t.attrsOf t.str); description = "Folder icons of your own: a folder name (`vendor`) or path\n(`~/Notes`) → a Material Symbols name (`inventory_2`, `edit_note`)."; rust = { }; };
  keymap = o.opt { type = d.KeymapConfig; description = "Every layer of yazi's keymap."; rust = { cmp = { append_keymap = [ ]; keymap = null; prepend_keymap = [ ]; }; confirm = { append_keymap = [ ]; keymap = null; prepend_keymap = [ ]; }; help = { append_keymap = [ ]; keymap = null; prepend_keymap = [ ]; }; input = { append_keymap = [ ]; keymap = null; prepend_keymap = [ ]; }; list = { append_keymap = [ ]; keymap = null; prepend_keymap = [ ]; }; mgr = { append_keymap = [ ]; keymap = null; prepend_keymap = [ ]; }; pick = { append_keymap = [ ]; keymap = null; prepend_keymap = [ ]; }; spot = { append_keymap = [ ]; keymap = null; prepend_keymap = [ ]; }; tasks = { append_keymap = [ ]; keymap = null; prepend_keymap = [ ]; }; }; };
  mgr = o.opt { type = d.Mgr; description = "`[mgr]`: the list, as yazi's section of the same name."; rust = { groups = "off"; linemode = "none"; ratio = [ 1 4 3 ]; scrolloff = 5; show_hidden = false; show_symlink = true; sort_by = "alphabetical"; sort_dir_first = true; sort_reverse = false; sort_sensitive = false; }; };
  modes = o.opt { type = d.Modes; description = "`[modes]`: what a screen share shows."; rust = { sharing = "hide"; }; };
  nextcloud = o.opt { type = d.Nextcloud; rust = { client = "Nextcloud"; emblems = "all"; }; };
  notify = o.opt { type = d.Notify; rust = { failed = true; mounted = true; safe_to_remove = true; servers = true; task_secs = 5; tasks = true; tasks_focused = false; }; };
  open = o.opt { type = d.OpenConfig; description = "`[open]`: `rules` replaces the defaults; `prepend_rules` and\n`append_rules` go around them."; rust = { append_rules = [ ]; prepend_rules = [ ]; rules = null; }; };
  opener = o.opt { type = (t.attrsOf (t.listOf d.Opener)); description = "Named openers, yazi's `[opener]` (`edit`, `open`, `reveal`, `play`,\n`extract`); a name set here replaces the default's list."; rust = { }; };
  picker = o.opt { type = d.Picker; description = "`[picker]`: the file chooser for other apps (Open and Save dialogs)."; rust = { remember = "app"; }; };
  places = o.opt { type = d.Places; rust = { bookmarks = [ ]; nextcloud = true; recent_max = 5; servers = [ ]; ssh_hosts = "suggest"; }; };
  remote = o.opt { type = d.Remote; description = "`[remote]`: a folder on a server (a GVfs mount, read through its FUSE path)."; rust = { poll_secs = 5; preview_max = 67108864; reconnect_tries = 5; }; };
  sort = o.opt { type = d.Sort; description = "`[sort]`: sorts per folder; a folder without one sorts as `[mgr]` says."; rust = { folder = [ { by = "btime"; dir_first = false; groups = "date"; linemode = "btime"; path = "download"; reverse = true; subfolders = false; } ]; remember = "state"; }; };
  tasks = o.opt { type = d.Tasks; description = "`[tasks]`: how many file operations run at once (yazi's `file_workers`)."; rust = { file_workers = 3; }; };
  terminal = o.opt { type = (t.listOf t.str); description = "The terminal that runs blocking openers (`block = true`, e.g.\n`$EDITOR`): its argv, the command follows."; rust = [ "xdg-terminal-exec" ]; };
  window = o.opt { type = d.WindowConfig; description = "`[window]`: the window, its own Quickshell process like the music app."; rust = { close = "hide"; decorations = "auto"; window = "float"; }; };
  yazi_config = o.opt { type = d.YaziConfig; description = "Whether yazi's own config (`~/.config/yazi`) is read too: `off`\nonly so far (`read` comes later)."; rust = "off"; };
  zoxide = o.opt { type = d.Zoxide; description = "`[zoxide]`: yazi's zoxide plugin's setup (`Z` reads zoxide's list)."; rust = { update_db = true; }; };
}
