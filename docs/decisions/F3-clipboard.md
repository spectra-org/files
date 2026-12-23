# F3 The system clipboard: Ctrl+C, Ctrl+X, Ctrl+V and `p` paste files, a picture or text
Status: built on `clipboard`, not merged (accepted you, 2026-12-24) · Source: you + inferred (the details)

**Asked (you, 2026-12-24):** "one should be able to paste the clipboard as file, like nautilus can do, i have an image in my clipboard and then i need to have it as file in nautilus i can just do ctrl v and its there … if unobtrusive it could be done with p too … ctrl c x and v should maybe be things that work if they arent already in files."

**Before:** `y`, `x` and `p` worked on Files' own yank only; Ctrl+C closed the tab; the system clipboard was read in input lines only (Quickshell's `clipboardText`, text only).

**Decision:**
- **Ctrl+C / Ctrl+X** (the file list; an input line keeps its text keys) yank or cut as `y` / `x` and also put the files on the system clipboard as Nautilus does: `x-special/gnome-copied-files` (`copy` or `cut` + URIs), `text/uri-list`, `application/x-kde-cutselection` for a cut, and the paths as plain text. `y` and `x` stay inside Files and never touch the clipboard.
- **Ctrl+V** is `paste`, and so is **`p`**: with something yanked by `y` or `x` they paste that (as always); with nothing yanked, or after Ctrl+C / Ctrl+X, they read the system clipboard once, on that key. First match wins: files (`gnome-copied-files`, else `text/uri-list`, from Files or any app; a cut moves and empties the clipboard) copy or move into the folder with the usual conflict names (`P` still replaces); else a picture becomes a new file (`Pasted image 2026-12-24 14-03-12.png`, png if offered, else jpeg, webp, avif, gif, bmp, tiff, svg, else any `image/*`); else text becomes `Pasted text 2026-12-24 14-03-12.txt`. The new file is hovered, a notice names it ("u undoes": it is one undo step); a name never overwrites. If the clipboard is empty or unreadable, what Ctrl+C took still pastes.
- **Written by the service, no tools to install:** the `Clipboard` port (`src/clipboard/`), its Wayland adapter is the `wl-clipboard-rs` library (wlr and ext data-control, several types at once, which `wl-copy` cannot). A copy is served by a thread of the service until another app takes the clipboard.
- **Privacy:** read only when the user pastes, never watched, never logged; a picture or text never leaves the service and the new file.
- **Menus:** Paste is always offered (the New menu, the empty space's menu), since the clipboard can hold something Files cannot see.

**Flaws:**
- The clipboard is served by the service: when it stops (30 s after the last window closes) a copied file is gone from the clipboard unless a clipboard manager keeps it (as with most apps).
- Nautilus names a pasted picture "Pasted image.png"; the time in the name (inferred, your example) keeps screenshots apart. Nautilus pastes no text; the text file is ours (your wish).
- Files on a server or another computer (`smb://`, `sftp://` URIs) are refused ("Only files on this computer can be pasted").
- A compositor without data-control (rare, not Hyprland) cannot use the clipboard; the notice says so.
- Ctrl+C no longer closes the tab (yazi's `close`; `q` still does).

**Open:**
- Paste as a link, paste into a server's folder through GVfs.
