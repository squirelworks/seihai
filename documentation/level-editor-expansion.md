# Level editor expansion notes

Seihai already has a first CLI slice of a level editor (open, list, paint, save) and tracking notes that live in the Graal_analysis repository under `tools/level-editor/`. This file records concrete next steps.

Earlier analysis material and archival test assets are not in this repository. Public notes live in [`squirelworks/Graal_analysis`](https://github.com/squirelworks/Graal_analysis).

## Existing foundation

- CLI editor under `tools/level-editor/` (open / list / paint / save), and a window on it (`level-editor gui`: tile palette, layers 0 to 7, `GOBJSET01` stamps, link / sign / chest / NPC markers, tabs for several open levels, a `.gmap` grid, save).
- Tracking checklist and 2.22 reference: Graal_analysis `tools/level-editor/seihai-tracking.md`, `222-reference.md`, `version-deltas.md`.
- Binary and text level loaders already in `crates/seihai-core/src/assets/level.rs` (GLEVNW01, GR-V1, Z3-V1).
- Tile-type tables (text tiledefs and `arrays.dat`).

## Suggested next slices

1. **Round-trip fixtures**  
   Load a small GLEVNW01 level, paint a few tiles, save, reload, and assert tile identity. Repeat for a small GR-V1 sample. Catches encoder/decoder drift early.

2. **Mask-aware painting**  
   When the user paints a tile, optionally show or enforce the type-0 mask (wall vs floor).

3. **Link and sign editing**  
   The CLI already lists records. Add edit/create for `LINK` rectangles and `SIGN` blocks, using the same arrival rules (`-1` on the free axis, `playerx`/`playery` offsets) already documented in level.rs.

4. **Stamp / object support**  
   The 2×2 object tables already parsed from `arrays.dat` (cut/lift) are the natural next paint mode after single tiles.

5. **Visual preview**  
   Re-use the existing software renderer (or a thin export to PPM/PNG) so the CLI can dump a board image after edits.

6. **Version-gated defaults**  
   Warp-field defaults, save-format-by-extension, and the 9×9 `HEIGHTS` block are already catalogued in Graal_analysis `tools/level-editor/`. Expose the ones the current target version actually writes.

## Boundary

These notes are implementation suggestions only. The Seihai development project decides priority and scope. No new protocol or decompile material is introduced here.

## Related

- Graal_analysis `tools/level-editor/`
- `documentation/level-editor.md` (existing Seihai notes)
- `documentation/assets.md` (link offsets, tile id mapping)
