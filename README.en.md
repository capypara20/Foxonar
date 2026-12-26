<p align="center">
  <img src="assets/icon.png" width="128" alt="Foxonar icon: a fox looking out of a folder">
</p>

<h1 align="center">Foxonar</h1>

<p align="center">A folder-watching tool that automatically runs jobs on matching items, with a Web UI.</p>

<p align="center"><a href="README.md">日本語</a> | English</p>

## Overview

Foxonar watches the folders you specify and automatically executes predefined jobs when it detects files or folders that match your conditions.
Jobs can copy, move, start any program, and so on, and you can check what was detected and the results in the Web UI.

> [!NOTE]
> **Development has only just started.** So far, it can watch a folder and display changes; jobs are not executed yet. What has been decided is in the [design document](docs/design.md).

## Example

```
cat.jpg arrives in C:\inbox
  │  wait until writing has finished
  ▼
matches the trigger "When a photo arrives" (watched folder inbox, create, *.jpg)
  │
  ├─ job "Thumbnail" ─┐
  └─ job "Backup"    ─┘ execute concurrently
        │
        ▼
the results go to the run log, which you can view in the browser (Web UI)
```

## Planned features

- On Windows and Linux (including servers without a screen), it tells create, modify, delete, rename, and move apart in your folders.
- Jobs start only after a file has finished being written and its contents are complete.
- Jobs can copy, move, and delete, and can start programs.
- Every detected change and every job result is kept in the logs.
- It can show a desktop notification when a file arrives, and when a job succeeds or fails.
- The config can be written in TOML files or in the browser, and is reloaded automatically when it is rewritten.

## Documents

| Document | Contents |
|---|---|
| [Design document](docs/design.md) ([Japanese](docs/design.ja.md)) | How things are done, as decided |
| [Glossary](docs/glossary.md) ([Japanese](docs/glossary.ja.md)) | The meaning of the words used in Foxonar |
| [To-do list](docs/todo.ja.md) (Japanese only) | What is not decided yet, and the proposals |
| [Flow page](docs/flow/flow.html) (Japanese only) | Shows the external design (what users see) and the internal design (how it works inside) as diagrams, with an animated one that follows a change until its runs end. GitHub shows it as HTML source, so clone or download it and open it in a browser |

The Japanese documents are authoritative. If a translation disagrees, follow the Japanese version.

## Development

Foxonar uses Rust 1.98.1 (set in `rust-toolchain.toml`). It is developed mainly in WSL (Ubuntu-24.04), and Windows builds are also made from WSL. See [10.1 Development setup](docs/design.md#101-development-setup) in the design document.

It is designed together with AI agents (Claude Code, etc.). The instructions for AI agents are in [AGENTS.md](AGENTS.md) (Japanese).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <http://opensource.org/licenses/MIT>)

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
