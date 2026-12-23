# Subtitler (desktop)

A Windows app for making Chinese-subtitled clips out of Japanese videos:
open a video, mark clips, let it transcribe and translate, fix the lines, export.

It replaced an earlier Python web app, whose projects it can't open.

## Install

Get `Subtitler-installer` from the newest green run of the
[Desktop app workflow](https://github.com/sqrtsqrxlxl/kirinuki-subtitler/actions/workflows/desktop.yml),
unzip it and run the installer. ffmpeg and the speech program are included.
The speech model (656 MB) downloads the first time you make subtitles.

Translation needs an API key: DeepSeek, OpenAI, Claude, or any other service that
speaks the OpenAI or Anthropic format, including one running on your own PC such as
LM Studio. Enter it under Settings.

Or choose "This computer" there: a free translation model, downloaded on first use.
[Hy-MT3 7B](https://huggingface.co/tencent/Hy-MT3-7B-GGUF) (5.1 GB) is the smallest,
[Gemma 4 12B](https://huggingface.co/unsloth/gemma-4-12B-it-qat-GGUF) (6.7 GB) suits an 8 GB graphics card, and
[Hy-MT3 30B](https://huggingface.co/tencent/Hy-MT3-30B-A3B-GGUF) (19.5 GB) needs 32 GB of memory.

## Run it without installing

Double-click `Start Subtitler.bat` in the top folder. The first time it downloads the
helper programs and builds the app; after that it just starts it. After changing the
code, run `scripts\build.ps1`. It brings its own Node and Rust versions and leaves the
PC's defaults alone, but needs rustup and the Visual Studio C++ build tools.

## How it is put together

| Part | Where | Notes |
| --- | --- | --- |
| Window | `src/` | Svelte and TypeScript, shown in a Tauri window |
| Document, undo, saving | `src/lib/session.svelte.ts` | the only owner of the open project; `edit.ts` holds the edits |
| Timeline | `src/ui/Timeline.svelte` | drawn on a canvas; `lib/sound.ts` fetches spectrogram and sound in tiles |
| Several subtitles at once | `src/lib/layout.ts` | same stacking rule as libass, so the preview matches the export |
| Rust side | `src-tauri/src/lib.rs` | every command the window can call |
| Video | `ffmpeg.rs`, `export.rs` | uses the graphics card's encoder when it works |
| Speech | `speech.rs` | the model is the one constant `MODEL`; runs [CrispASR](https://github.com/CrispStrobe/CrispASR) as a separate program |
| Translation | `llm.rs`, `translate.rs` | `llm.rs` picks the service and model; line times always come from the speech model |
| Translation on this computer | `local.rs` | runs [llama.cpp](https://github.com/ggml-org/llama.cpp)'s server only while translating; `Skill` in `llm.rs` says how much each model can do, and rules in `translate.rs` do the rest |
| Model downloads | `download.rs` | fixed address and checksum, continues after an interruption |

A project is a `.subtitler` file (JSON) wherever the user saved it. The app keeps a working
folder for each in its data folder, with a `link.json` that points to the file. Projects from
before 0.5 have a `project.json` there instead and still open; "Save as" turns them into files.

Working folders, settings (including the API key, as plain text), the models and
`log.txt` live in `%LOCALAPPDATA%\io.github.sqrtsqrxlxl.subtitler`.

## Work on it

Needs Node, Rust, and on Windows the Visual Studio C++ build tools.

```
npm install
./scripts/fetch-tools.ps1     # Windows: ffmpeg, crispasr and llama.cpp into src-tauri/bin
npm run tauri dev
```

On Linux, put `ffmpeg`, `ffprobe` and `crispasr` on PATH instead, and `llama-server` for local translation.

```
npm test                                  # editing, undo and saving logic
cd src-tauri && cargo test --lib          # Rust units
cargo test --test pipeline -- --ignored   # real video, speech and export
cargo test --test local -- --ignored      # real local translation, downloads 5.1 GB
```

`e2e/workflow.mjs` clicks through the whole workflow in the real window (Linux).
