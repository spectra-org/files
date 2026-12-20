# Designs

Files' own mockups (the earlier Files boards, FilesApp to NextcloudSkip, are in [the shell's `docs/designs`](https://github.com/spectra-org/shell/tree/master/docs/designs)). `mockups/*.dc.html` are static HTML at real scale (open one in any browser), `mockups/canvas.json` their index (boards, order, pages), as in the shell.

| Page | Boards | What | Decision |
| --- | --- | --- | --- |
| Files | FilesConfirm | The y/n confirm (trash, delete, save over) UI-first: real buttons, the action in error colour when it can't be undone, the default focused, y / n / Enter / Esc still answer; today (key hints), CF1 the card with Cancel and the action (recommended), CF2 a centred dialog, CF3 a danger header, CF4 a bar over the status line; **picked: CF1 with CF2's list** (you, 2026-12-20) | F1 |
| Files | FilesYankMarks | How files marked by `y` (copy) and `x` (cut) show: today yazi's 4 px stripe (it never showed before the row inset fix), YM1 a tinted row with a copy/cut badge (recommended), YM2 a status chip "2 to move · p puts them here", YM3 both with cut names dimmed; **picked: YM1** (you, 2026-12-20) | F2 |
