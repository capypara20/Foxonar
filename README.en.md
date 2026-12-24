<p align="center">
  <img src="assets/icon.png" width="128" alt="Foxonar icon">
</p>

<h1 align="center">Foxonar</h1>

<p align="center"><a href="README.md">日本語</a> | English</p>

Foxonar is an app that automatically starts the work you have set up (copy, move, starting a program, and so on) when a file arrives in a folder. It logs what arrived, when, and what was executed, and when something was not executed, you can find out why. It is written in Rust.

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

- It works on Windows and Linux (including servers without a screen) and watches folders. For each watched folder, you can choose how deep to watch and whether to include hidden files.
- It tells create, modify, delete, rename, and move apart. When copying a large file or saving in Word, the OS sends many small reports, but they are merged into one change.
- Jobs start after writing has finished. When a whole folder is copied in, Foxonar waits until its contents are complete.
- Jobs can copy, move, and delete, and can start programs (exec). No shell is involved, so a file name is never executed as a command.
- Every detected change is kept in the detection log, and every job result in the run log. Even without jobs, you can check what files arrived. When a job was not executed, the run log tells you why.
- You can choose which to be told about by desktop notification: when a file arrives, when a job succeeds, and when it fails.
- The config is written in TOML files. It can also be edited from the browser, and is reloaded automatically when it is rewritten.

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
