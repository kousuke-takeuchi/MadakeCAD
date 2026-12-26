# Session file state (engine design section 6) and autosave gaps (section 7)

Spec: `docs/superpowers/specs/2026-12-25-engine-build-design.md`, sections 6 and 7.

## Rules

- `SharedDoc` owns `path`, the saved mark (revision, content hash, sheet/entity counts) and `recovery_id` (new per open document).
- Every replacement goes through `SharedDoc::replace_document`; every save through `SharedDoc::save_file`.
- The path is bound to the engine's drawing revision. A replacement that bypasses the session yields "no path", never the previous path.
- New, startup: no path, saved. Open: the file's path, saved. Import (any entry): no path, unsaved. Restore: original path, unsaved. Save: the written path, saved, only if the same document is still open.
- `unsaved` is computed only when asked: same revision as saved = false; different sheet or entity counts = true; otherwise hash a copy outside the engine lock and cache by revision.
- The webview mirrors `doc:file` and sends `recovery_id` with a save, so a stale path cannot be written over a drawing that replaced its owner.
- Opening, importing, replacing and saving (chat history included) run one at a time per document (`SharedDoc::lock_files`). Lock order: files, chat history, engine, session.
- `unsaved` is answered for the revision at the time of the answer; if edits outrun the comparison it is true.
- Saving under `.kicad_sch` or `.dxf` is refused.
- An MCP import detaches the previous chat history file. Outside clients are refused while a turn runs; the in-app agent keeps only its running conversations.
- The path is never given to the in-app agent, including the command-line agents on `/mcp` (instance header). The Link API and `/mcp` accept only loopback `Host` values.

## Steps (test first)

1. `madake_core::io::content_hash`; session module in `madake-mcp`; all entry points.
2. Link API `GET /api/v1` `file`, MCP `get_status`, `madake status`.
3. Tauri: `file_state` command, `doc:file` watcher, `save_project` expectation, autosave path from the session.
4. Webview: `projectFile` mirrors the state; close confirmation asks for it.
5. Autosave gaps: write after 50 edits, remove after a save from outside the window or undo back to saved, parent directory sync, application version in the meta file.
6. Docs, manual, test cases, specification.

## Not in this stage

- Autosave timer stays in the webview (built earlier); "open the saved file" button in the recovery dialog needs a design.
