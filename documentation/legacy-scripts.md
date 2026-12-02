# Legacy Classic Scripting Corpus

Earlier analysis material on Classic Graal NPC scripts is not in this repository. Public notes live in [`squirelworks/Graal_analysis`](https://github.com/squirelworks/Graal_analysis).

## Relevance to Seihaiscript

The current engine in `crates/seihai-core/src/scripting/engine/` already implements a practical GS1 subset with version gating, timeout scheduling, and host effects. Outside notes supply concrete real-world patterns for the open items listed in `documentation/seihaiscript.md` and the roadmap (layer 4):

- **Image ID management** — Classic HUDs and shops fight over the ~300+ band; runtime notes document the bands and collision patterns.
- **`toweapons` / weapon-bar persistence** and `weaponfired` input — inventory and shop scripts are the clearest examples.
- **`board[]` / `tiles[]` reads** — many props and triggers depend on them. Done: `board-reads.md`.
- **Timeout-driven AI and growth** — typical rates (0.05 for AI/projectiles, 0.1–0.2 for menus, 0.5–1.0 for idle).
- **Client-authority patterns** — `client.*`, `save[]`, and local-only state are heavily used; useful for deciding what the offline host should simulate.

Suggested next steps for the engine (for review by the Seihai development project):

1. Wire `board`/`tiles` reads to the loaded level. (Done: `board-reads.md`.)
2. Improve `showimg`/`hideimg`/`setimg` with reserved ID bands or a simple manager.
3. Add a basic weapon-bar / hotbar host path so `toweapons` and `weaponfired` can drive inventory UIs offline.
4. Use documented Classic scripts as a regression corpus.

## Boundary

Clean-room. No decompiled client code. Outside notes are reference material for expanding the host effects and command surface; they are not intended to be dropped in as runnable code.
