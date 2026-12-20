# F2 What y and x marked: a tinted row and a badge (YM1)
Status: built on `fixes`, not merged (accepted you, 2026-12-20: YM1) · Source: you + inferred (marked)

**Asked (you, 2026-12-20):** "it doesn't show properly what was marked for extract move and yank copy things". Cause: the mark (yazi's 4 px stripe) never showed, the list put its rows at x 0 and the stripe fell outside the column (fixed first). Board `docs/designs/mockups/FilesYankMarks.dc.html` (YM1–YM3).

**Decision:**
- **YM1:** a yanked row (y) gets a wash of green, a cut row (x) a wash of red (Theme's palette roles, at the state layer's press opacity), and a copy or cut icon at its end; yazi's stripe stays.
- **Precedence (inferred):** a selected row shows only the selection (tertiary container, check, mauve stripe); the cursor's pill covers the wash but keeps the icon; hover and press layer over the wash; a save pick's row keeps its "to save · cut" chip, no icon.
- Gallery page FilesMarks: cut rows with the cursor, a selection and the pointer on them.

**Flaws:**
- The parent and preview columns still show no marks (the service sends them for the current column only).
- Green and red tell copy from cut by colour; the icon is the colour-blind cue.

**Open:**
- Marks in the parent and preview columns, as yazi.
