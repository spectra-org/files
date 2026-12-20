# F1 The confirm box with buttons (CF1, CF2's list)
Status: built on `fixes`, not merged (accepted you, 2026-12-20: "I like CF1 best, but the list of files should be more like in CF2") · Source: you + inferred (marked)

**Asked (you, 2026-12-20):** the y/n confirm should feel UI-first: real buttons, the dangerous one in the error colour, the default focused, still y/n/Enter/Esc. Board `docs/designs/mockups/FilesConfirm.dc.html` (CF1–CF4).

**Decision:**
- **CF1's card** (the same overlay, title row with its icon) **and buttons:** Cancel (tonal) and the action, right-aligned, the key that answers each on it (`n`, `y`); the action filled in error colour when `danger`, else primary, and ringed as the default (Enter takes it, as yazi). A click presses that key, so the mouse and the keys give one answer. The key-hint footer is gone for confirms.
- **CF2's list (you):** the files (or lines) in an inset well, surfaceContainer, radiusSmall; file confirms (trash, delete, save over) show a file or folder icon per line, other confirms plain lines.
- **The service names the buttons (inferred):** `confirm` gains `accept` ("Move to trash", "Delete", "Empty trash", "Overwrite", "Save over", "Rename", "Create", "Eject"/"Unmount", "Don't sync"/"Sync again", a host key's first choice) and `cancel` (a host key's second choice); without them "Yes" and "Cancel". The host key's "y: … · n: …" line is dropped (the buttons say it).
- Every confirm kind keeps its confirmation; the pick overlay ("Open with:") is unchanged.

**Flaws:**
- The ring marks the default but keyboard focus stays the window's: Tab or arrows don't move between the buttons (yazi's keys answer).
- Enter on a danger confirm still deletes (the action is the default); CF's open question 2 stays open.
- Labels are English strings from the service, like the titles.

**Open:**
- Enter on a danger confirm: the action or Cancel?
- Tab / Left / Right between the buttons?
