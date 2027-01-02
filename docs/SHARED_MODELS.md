# Shared models across Turtlebox apps

CeeVee, Golden and Backer use the same local AI files, so a person downloads them once.
The code is `crates/ceevee-ai/src/shared.rs`. Golden and Backer follow the same rules (copy the
module, or depend on the crate when it moves into `turtlebox-ui`).

## Where models live

`<platform data dir>/studio.turtlebox/models`

| Platform | Path |
| --- | --- |
| macOS | `~/Library/Application Support/studio.turtlebox/models` |
| macOS, App Store build | `Library/Application Support/studio.turtlebox/models` in the App Group `group.X68DUV4W5M.studio.turtlebox` (shared only between our App Store apps) |
| Windows | `%APPDATA%\studio.turtlebox\models` |

Files are named by their catalog file name (`<file>.gguf`). A download in progress is
`<file>.gguf.partial` and is resumed by whichever app continues it.

## Rules

1. **Verify before use.** A file only gets its final name after its SHA-256 matches the catalog
   (`ceevee_ai::download`). A damaged file is discarded and fetched again.
2. **Migrate, don't re-download.** On start, move models from the app's old private folder into the
   shared folder (`shared::migrate_from`). If the shared folder already has the file, keep it.
3. **Register use.** After installing or loading a model, call `shared::register_use(dir, "<app>", files)`.
   This writes `.users/<app>.json`.
4. **Never delete directly.** Removing a model goes through `shared::release`, which drops this app's
   claim and deletes the file only when no other app lists it.
5. **Say "additional components" in the UI**, with the size, and never name the model.
6. **Every download goes through the shared Downloads panel** (see turtlebox-ui `docs/DOWNLOADS.md`).
