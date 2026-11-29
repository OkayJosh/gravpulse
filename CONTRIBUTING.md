# Contributing to GravPulse

Contributions are welcome! Please keep the codebase aligned with our Domain-Driven Design boundaries and test-first standards.

## Architectural Rules

1. **Keep `src-tauri/src/domain/` pure:** No `tauri`, `rusqlite`, `notify`, or filesystem imports inside `domain/`. All I/O belongs in `infrastructure/` behind traits defined in `domain/repository.rs`.
2. **Keep `src/domain/` pure:** No React hooks, DOM APIs, or Tauri IPC calls inside `src/domain/`.
3. **Preserve the minimalist UI:** The primary canvas stays clutter-free at rest — detailed numbers belong in subtle hover states inside the center core.

## Before Opening a Pull Request

Run the full check suite locally:

```bash
npm test
npm run lint
npm run build
cd src-tauri && cargo test && cargo clippy --all-targets
```
