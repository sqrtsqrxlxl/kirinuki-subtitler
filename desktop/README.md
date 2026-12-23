# Subtitler (desktop)

A Windows app for making Chinese-subtitled clips out of Japanese videos:
open a video, mark clips, let it transcribe and translate, fix the lines, export.

This replaces the Python web app in `../subtitler`, which stays as a reference.
The two don't share projects.

## Install

Get `Subtitler-installer` from the newest green run of the
[Desktop app workflow](https://github.com/sqrtsqrxlxl/kirinuki-subtitler/actions/workflows/desktop.yml),
unzip it and run the installer. ffmpeg and the speech program are included.
The speech model (656 MB) downloads the first time you make subtitles.

Translation needs an API key: DeepSeek, OpenAI, Claude, or any other service that
speaks the OpenAI or Anthropic format, including one running on your own PC such as
LM Studio. Enter it under Settings.

## How it is put together

| Part | Where | Notes |
| --- | --- | --- |
| Window | `src/` | Svelte and TypeScript, shown in a Tauri window |
| Document, undo, saving | `src/lib/session.svelte.ts` | the only owner of the open project; `edit.ts` holds the edits |
| Rust side | `src-tauri/src/lib.rs` | every command the window can call |
| Video | `ffmpeg.rs`, `export.rs` | uses the graphics card's encoder when it works |
| Speech | `speech.rs` | the model is the one constant `MODEL`; runs [CrispASR](https://github.com/CrispStrobe/CrispASR) as a separate program |
| Translation | `llm.rs`, `translate.rs` | `llm.rs` picks the service and model; line times always come from the speech model |

Projects, settings (including the API key, as plain text), the speech model and
`log.txt` live in `%LOCALAPPDATA%\io.github.sqrtsqrxlxl.subtitler`.

## Work on it

Needs Node, Rust, and on Windows the Visual Studio C++ build tools.

```
npm install
./scripts/fetch-tools.ps1     # Windows: ffmpeg and crispasr into src-tauri/bin
npm run tauri dev
```

On Linux, put `ffmpeg`, `ffprobe` and `crispasr` on PATH instead.

```
npm test                                  # editing, undo and saving logic
cd src-tauri && cargo test --lib          # Rust units
cargo test --test pipeline -- --ignored   # real video, speech and export
```

`e2e/workflow.mjs` clicks through the whole workflow in the real window (Linux).
