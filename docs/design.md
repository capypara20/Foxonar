# Design document

> **Note:** This is an English translation of [design.ja.md](design.ja.md).
> The Japanese version is authoritative. If the two disagree, follow the Japanese version.
> Last synced: 2026-12-24.
> Terms follow the [glossary](glossary.md). See its translation notes ("watched folder", and when the verb "run" is avoided).

Foxonar is an app that automatically starts the work you have set up when a file arrives in a folder. It logs what arrived, when, and what was executed. When something was not executed, you can find out why.

This document contains only what has been decided. Anything decided provisionally is marked "provisional". What is not decided yet is in the [to-do list](todo.ja.md) (Japanese only). The "Reasons" box at the end of a section holds only the reasons that someone might overturn a decision without knowing.

The meanings of the words are in the [glossary](glossary.md). To follow the flow on a diagram, open the [flow page](flow/flow.html) in a browser (Japanese only).

## Summary of decisions

| Chapter | In a sentence |
|---|---|
| 1. Purpose and scope | Watches folders and starts jobs when something changes. Works on Windows and Linux |
| 2. Overall structure | A "core" without a screen stays resident, and the screen opens in a browser |
| 3. Web UI | Opens only from the same PC. A token is always required |
| 4. Config file | Two TOML files. Reloaded automatically when they are rewritten |
| 5. Watching and detection | Merges the many small reports from the OS into one change |
| 6. Firing | Starts jobs from a change that matched a trigger, after writing has finished |
| 7. Executing runs | Jobs are concurrent; the steps in a job are sequential. After a failure, the rest is not executed |
| 8. Logs | What arrived (detection log), what was executed (run log), and what Foxonar itself did (app log) |
| 9. Desktop notifications | Choose which of arrived, succeeded, and failed to be told about |
| 10. How it is built | Rust and tokio. Built in four parts, starting from the "minimal flow" |

## 1. Purpose and scope

This chapter decides what Foxonar does and does not do.

### 1.1 What Foxonar does

Foxonar watches the watched folders, detects changes, and starts jobs when a change matches a trigger. Even without any jobs, the detection log shows what files arrived.

It works on Windows and Linux, including Linux servers without a screen. There are two main ways to use it.

| Use | How it starts | How to open the Web UI | Desktop notifications |
|---|---|---|---|
| On a desktop | At login | A browser on the same PC | Available |
| As a server | As a service | Your own browser, through an SSH tunnel | Not available |

### 1.2 What it does not do

Foxonar does not execute commands through a shell. External programs are started directly by an exec step.

Connections from other PCs and smartphones are left out at first and will be added later.

> **Reasons**
>
> No shell is used, so that a file name is never executed as a command. If a file with a name like `$(touch pwned).jpg` arrives, even quoting does not prevent it.

### 1.3 License

The license is MIT OR Apache-2.0, and users can choose either one. The texts are in `LICENSE-MIT` and `LICENSE-APACHE`. The copyright notice is `Copyright (c) 2026 capypara20`.

Contributions are also published under the same two licenses unless the contributor states otherwise.

## 2. Overall structure

This chapter decides what parts Foxonar is made of, how it starts, and how it stops.

### 2.1 Parts

```mermaid
flowchart LR
  subgraph pc["PC where Foxonar runs"]
    subgraph coreBox["core (resident, no screen)"]
      watch["watching and detection"]
      run["firing and runs"]
      web["web server"]
    end
    conf[("config files")]
    logs[("detection log, run log, app log")]
    cli["CLI"]
    toast["desktop notification"]
  end
  browser["browser (Web UI)"]
  browser -->|token required| web
  cli -. operates .-> coreBox
  coreBox -->|reads and writes| conf
  coreBox -->|writes| logs
  coreBox -->|shows| toast
```

The core has no screen and keeps running even when the Web UI is closed.

> **Reasons**
>
> The screen is a web page rather than a native GUI so that it can also be used on servers without a screen. In exchange, the web server needs protection ([3.1 Connection and protection](#31-connection-and-protection)).

### 2.2 Flow

```mermaid
flowchart TD
  os["os event"] -->|received| narrow["narrowed by the folder conditions"]
  narrow --> deb["debounce"]
  deb --> change["change"]
  scan["rescan<br>at startup, after an overflow, when a folder comes in"] -->|differences from the known state| narrow
  memo["known state"] -->|when a folder disappears, creates deletes for the paths inside| narrow
  change -->|recorded| dlog[("detection log")]
  change --> match{"matches a trigger?"}
  match -->|no| stop["ends here"]
  match -->|yes| pending["pending table<br>waits for writing to finish, and for any firing on the same path to finish"]
  pending --> firing["firing"]
  match -.->|even if not, when the pending table has a row for that path| pending
  pending -.->|when it did not fire (ignore)| rlog
  firing -->|one per job| run["run"]
  run -->|recorded| rlog[("run log")]
  run -.->|only when chosen| toast["desktop notification"]
  change -.->|when detected (only when chosen)| toast
  match -.->|even if it matches, a change made by Foxonar itself (the original trigger) or a delete made by a run| rlog
```

Changes come from three sources: os events, differences found by a rescan, and items created from the known state. They all take the same route, so those for the same path are merged into one change. Changes that did not match any trigger are still recorded in the detection log.

Nothing writes to the logs or desktop notifications directly. The core emits "notices", and each of them receives those.

### 2.3 How it starts

You can choose between starting at login (for desktops) and starting as an OS service (for servers). A service can also be given the user it runs as.

Windows services come with these cautions.

- They run in "session 0", so they can show neither a screen nor desktop notifications.
- By default they run with strong privileges (LocalSystem), and so do the programs they start.
- They cannot see drive letters such as `Z:`. Write shared folders in the form `\\server\share`.

### 2.4 Preventing double start

Only one core can run with the same `foxonar.toml`. With different config files, any number can run, for example to separate user privileges.

Foxonar does not notice when separate cores watch the same folder, and the jobs of both are executed. For example, if core 1 moves a file, core 2, which was about to upload the same file, fails with "file not found". This is the user's responsibility, and will be described in the user guide.

Preventing double start is different from the "lock" in the glossary, which is a mark meaning "a firing is in progress on this path".

### 2.5 Stopping the core

When a signal to stop arrives (from the Web UI, the CLI, stopping the service, restarting the PC, and so on), each state is handled as follows.

| State at that time | What happens |
|---|---|
| A run that is executing | Waits for it to finish, but only for a set grace period. After that, stops it and records the result as "interrupted" |
| A run that has fired but not started | Not started during the grace period, even if the concurrency limit has room or its dependencies succeed. Continues at the next start |
| A path waiting in the pending table | Not fired. Continues waiting at the next start |

Anything that has not started is written to SQLite immediately, when it enters the pending table and when it fires. It therefore remains even if the core crashes. The contents of the jobs at the time of firing are also kept in SQLite, so that after the next start they execute with the config they were fired with.

Each job can choose whether an interrupted run is retried automatically ([7.6 Retrying](#76-retrying)). How to stop is described in [7.5 How steps are stopped](#75-how-steps-are-stopped).

> **Reasons**
>
> The grace period is limited because the OS waits only for a limited time when the PC restarts. Windows services usually get a few seconds to 20 seconds, and systemd on Linux waits 90 seconds by default.
>
> Waiting items are not thrown away, because their jobs would then never be executed. The known state is already updated when a change is detected, so a rescan would not find them either.

## 3. Web UI

This chapter decides how to connect to the screen that opens in a browser, and what it can do.

### 3.1 Connection and protection

The Web UI is served by the web server inside the core. By default it accepts connections only from the same PC (`127.0.0.1`). A token is always required, even from the same PC.

HTTP is allowed when listening on `127.0.0.1`. On any other address, only HTTPS is used.

On a server without a screen, use an SSH tunnel, such as `ssh -L 8400:localhost:8400 user@server` (the port number is tentative). To the core, it looks like a connection from `127.0.0.1`.

> **Reasons**
>
> A token is required even on the same PC because anyone who can change the config can execute any program. Other users of the same PC, and malicious sites opened in a browser, can also connect to localhost.
>
> HTTP is allowed on `127.0.0.1` because the traffic does not leave the PC. An SSH tunnel is already encrypted. HTTPS would only add the trouble of certificate warnings.

### 3.2 What it can do

The Web UI can view and change the config. It also shows the detection log, the run log, and the app log, and lets you follow changes and runs in both directions ([8.2 Columns and IDs](#82-columns-and-ids)).

Logs are normally viewed in the Web UI. Opening the log files directly is only for when something goes wrong.

## 4. Config file

This chapter decides what to write in the config files, how, and when they are loaded.

### 4.1 Format and who writes it

The format is TOML. The config is normally written from the Web UI, but people may also edit it directly. It is split into the following two files in the same folder. How to write them is in [4.5 Shape of the config files](#45-shape-of-the-config-files).

| File | What to write |
|---|---|
| `foxonar.toml` | Global settings, watched folders |
| `hooks.toml` | Triggers, jobs |

If either config file has been rewritten after it was opened in the Web UI, the Web UI does not save, and says that it was rewritten after it was opened, and to reload it and make the change again. The same applies when it is open in two tabs.

Saving from the Web UI can remove comments and the ordering that people wrote.

> **Reasons**
>
> The config is split in two because triggers and jobs are often added together, while watched folders rarely change. It also separates what differs between PCs (the folder paths).

### 4.2 Reloading

When either config file is rewritten, the core automatically reloads both, and writes to the app log that it did so. There is no pause button.

The new config is used from the next firing. Runs that have already fired, including those that follow by dependency, execute to the end with the config they were fired with. Paths waiting in the pending table have not fired yet, so they are checked again with the new config when they are about to fire. If they no longer match, they are [ignored](#6-firing).

When the config cannot be loaded, the following happens.

| When | What happens |
|---|---|
| While running | Keeps running with the previous config. The app log and the Web UI tell what is wrong and on which line |
| At startup | Does not start. Writes the reason to the app log and exits |

Loading fails when there is a TOML mistake, a required item is missing, an ID that does not exist is referenced, there is an unknown key, and so on. For example, it fails if `hooks.toml` has `target_folder_id = "scans"` but `foxonar.toml` does not have `scans` yet. Once `scans` is written and saved, the new config takes effect. It is not a failure when only the watched folder itself is missing ([5.8 When a watched folder is lost](#58-when-a-watched-folder-is-lost)).

If the core is stopped without fixing a failure that happened while running, it does not start the next time. The Web UI cannot be opened either, so the config file has to be fixed directly.

### 4.3 How the config parts connect

```mermaid
flowchart TD
  trigger["trigger<br>ID, name, kinds of change, match target and depth, filter, dependencies"] -->|"points to one by ID"| folder["watched folder<br>ID, path, watch depth, folder conditions"]
  trigger -->|"points to one or more by ID (jobs can be reused)"| job["job<br>ID, name, per-job limit"]
  job -->|"contains one or more, in order"| step["step<br>copy, move, delete, exec"]
```

The diagram shows only the main items. The following can also be written.

| Where | Items |
|---|---|
| Watched folder | Debounce time, interval for checking whether writing has finished, [what to do about what happened while stopped](#57-while-stopped-and-the-known-state), [what to do when there is no known state](#57-while-stopped-and-the-known-state) |
| Job | Time limit, whether to retry an interrupted run automatically |
| Step | Time limit, whether to overwrite (copy and move), exit codes that count as success (exec) |

#### IDs and names

Watched folders, triggers, and jobs each have an ID. The user writes it with letters, digits, `-`, and `_` (e.g. `inbox`), and it only has to be unique within the same kind. Changing the ID of a watched folder makes it a different watched folder.

Apart from the ID, a readable name (e.g. "Inbox") can be written. It is for display on the screen and in the logs, and can be changed at any time. Without it, the ID is shown.

#### Triggers

One trigger watches only one watched folder. To use the same job for another watched folder, write a separate trigger that points to the same job. A trigger can list any number of kinds of change and jobs.

You can also choose the match target (files, folders, or both) and the match depth. Without a match depth, it reacts all the way down to the watch depth.

A watched folder may have no trigger. In that case only the detection log is kept.

#### Watch depth

The watch depth is a number that must be written for each watched folder. The items directly inside count as level 1, and 0 means no limit. Changes deeper than this are not detected.

#### Filter

A filter is applied only to the name of a file or folder. The rest of the path is not looked at.

It is written either as a glob (`*.jpg`, `{*.jpg,*.png}`, `scan_??.pdf`) or as a regular expression (`^IMG_\d{4}`). A glob must match the whole name, while a regular expression may match part of the name.

Upper and lower case are not distinguished on Windows, but are on Linux. The same config can therefore give different results depending on the OS.

> **Reasons**
>
> IDs and names are separate because, if the name were the ID, just changing the name would make it a different watched folder. Jobs could then be executed again for every file inside.

### 4.4 Steps

| Step | Rules |
|---|---|
| Copy, move | Each step chooses whether to overwrite when the destination already has the same name. If it does not overwrite, it fails. "Create the destination folder if it does not exist" can also be written. Renaming within the same folder is done with move |
| Delete | Deletes immediately, without using the recycle bin. To keep the file, move it somewhere else instead |
| Exec | The program is written as a full path or as a name looked up in PATH. The path can contain environment variables |

`.bat` and `.cmd` files can be started as they are. For `.ps1`, write `powershell` (or `pwsh`) as the program and `-File script ${path}` as the arguments.

The PATH of the resident core can differ from the PATH in a terminal. "It works in the terminal but not when resident" is therefore a common problem.

#### Placeholders

Where `${path}` or the like is written, it is replaced with a value for each run. The following table shows the values when the watched folder is `C:\in`, the file that arrived is `C:\in\photos\cat.jpg`, and it was detected at 2026-10-25 23:59:10.

| Placeholder | Value | Example of use |
|---|---|---|
| `${path}` | `C:\in\photos\cat.jpg` | Pass the target path to a program |
| `${dir}` | `C:\in\photos` | Write to the same folder with a different extension (`${dir}\${stem}.webp`) |
| `${name}` | `cat.jpg` | Report only the name |
| `${stem}` | `cat` | Write out with another extension (`${stem}.webp`) |
| `${ext}` | `jpg` (without the dot; empty if there is no extension) | Write to different places by extension |
| `${rel}` | `photos\cat.jpg` (relative to the watched folder) | Copy while keeping the subfolder structure |
| `${old_path}` | The old path (only for renames and moves) | Delete what had the old name |
| `${date}` | `2026-10-25` | Move into a folder for each day of arrival (`D:\archive\${date}\${name}`) |
| `${time}` | `23-59-10` (`-` instead of `:`, which Windows does not allow) | Add the time to a name to keep it unique |
| `${env:NAME}` | The value of the environment variable `NAME` | `${env:USERPROFILE}`, etc. |

`${date}` and `${time}` are when the change was detected (local clock), not when the run started. Even if it waits and executes the next day, they keep the day of arrival. When changes were merged in the pending table, the date and time of the last change is used.

> **Reasons**
>
> The recycle bin is not used because, on a network location, the crate for it returned "success" while actually deleting the file (experiment on 2026-10-21).
>
> `.bat` is allowed because Rust's standard library protects against it by returning an error for dangerous arguments (since 1.77.2). If it were forbidden, users would write `cmd /C`, which is not protected.

### 4.5 Shape of the config files

At startup, `foxonar.toml` is specified. `hooks.toml` is read from the same folder.

```toml
# foxonar.toml
[[folder]]
id = "inbox"
name = "Inbox"
path = 'C:\in'
max_depth = 0      # 0 means no limit
```

```toml
# hooks.toml
[[trigger]]
id = "photos"
name = "When a photo arrives"
target_folder_id = "inbox"    # a watched folder in foxonar.toml
changes = ["create", "rename"]
filter = { glob = "*.jpg" }
jobs = ["thumbnail"]          # jobs below in this file

[[job]]
id = "thumbnail"
name = "Thumbnail"
steps = [
  { exec = "magick", args = ['${path}', '-resize', '200x200', 'C:\thumbs\${name}'] },
]
```

Create the output folder `C:\thumbs` beforehand, outside the watched folder. If `*.jpg` files are written inside the watched folder, they match the same trigger, and the job executes over and over ([6.2 Changes made by Foxonar itself](#62-changes-made-by-foxonar-itself)).

The minimal flow reads the following keys. The other keys will be decided when their features are built.

| Where | Key | Contents | If not written |
|---|---|---|---|
| `[[folder]]` | `id`, `path` | ID, path of the watched folder | Failure |
| | `max_depth` | Watch depth. 0 means no limit (the minimal flow only reads it and does not use it) | Failure |
| `[[trigger]]` | `id`, `target_folder_id` | ID, ID of the watched folder | Failure |
| | `changes` | Kinds of change. One or more of `create`, `modify`, `delete`, `rename`, and `move` | Failure |
| | `jobs` | Job IDs. One or more | Failure |
| | `filter` | Either `{ glob = "…" }` or `{ regex = "…" }` | No filter |
| `[[job]]` | `id`, `steps` | ID, steps in order | Failure |
| Step | `exec` | The program to start (the kind of step is the key itself) | Failure |
| | `args` | Array of arguments | No arguments |
| Watched folder, trigger, job | `name` | Readable name | The ID is shown |

- The order written is the definition order. Writing the same ID twice for the same kind is a loading failure.
- An unknown key is a loading failure, and Foxonar reports which key it is and on which line. This prevents jobs from being executed for every file because `filter` was mistyped as `fliter`.
- `hooks.toml` may have no triggers and no jobs.
- On Windows, a path in `'…'` (single quotes) can contain `\` as it is.
- TOML 1.1 syntax is used, so line breaks are allowed inside `{ }`. Editors that do not support it may mark them.

## 5. Watching and detection

This chapter covers everything from receiving os events to detecting them as changes and recording them in the detection log. What happens after a change matches a trigger is in [6. Firing](#6-firing).

### 5.1 How os events are received

os events are received with the notify crate. However, with the API that notify uses on Windows (ReadDirectoryChangesW), neither overflows nor moves can be noticed. So notify is forked and changed to use the newer API (ReadDirectoryChangesExW).

The minimal flow uses notify from crates.io as it is, and switches to the fork when Windows overflows and moves are built.

```toml
# Minimal flow
notify = "8.2"
# From when the Windows fixes are built
notify = { git = "https://github.com/capypara20/notify", branch = "foxonar" }
```

The fork makes the following four changes. They will be sent upstream (notify-rs/notify), and Foxonar will return to upstream once they are merged.

1. Switch to ReadDirectoryChangesExW.
2. Pass the file ID and attributes of each os event to Foxonar. When a Deleted and a Created with the same file ID follow each other, they are paired up as a move. The attributes are used to tell whether a file is hidden.
3. When the number of bytes received is 0, report it as an overflow.
4. Do not silently stop watching when a watched folder disappears.

Where the newer API cannot be used, such as on network locations, it falls back to the older API. Moves become "delete and create" there, so the app log and the Web UI say so when watching starts.

On Linux, notify is used as it is. A Renamed across folders is treated as a move.

> **Reasons**
>
> The need for the fork was confirmed by experiments on 2026-10-20 and 21. With notify as it is, only about 5,000 of 20,000 files were reported on Windows, with neither an overflow sign nor an error. With ReadDirectoryChangesExW, the Deleted and Created of a move had the same file ID (on local NTFS).
>
> Real SMB shares and USB sticks (FAT32) have not been checked yet. Whether the number of bytes becomes 0 when the newer API overflows has not been checked either.

### 5.2 Folder conditions

What is detected can be narrowed down for each watched folder. The conditions include whether to include hidden files, whether to look at files or folders, and name patterns.

A trigger's filter can also narrow things down, but what is left out is treated differently.

| Where it is narrowed | What is left out |
|---|---|
| Folder conditions | Not detected. Not recorded in the detection log either |
| Trigger filter | Recorded in the detection log, but does not fire |

When a folder is left out by the folder conditions, everything inside it is left out too, all the way down. For example, leaving out `.git` means that `.git\index` is not detected either.

#### Hidden files

A hidden file is one with the hidden attribute on Windows, and one whose name starts with `.` on Linux.

In a watched folder that does not include hidden files, their deletion is not detected either. For example, `~$report.docx`, which exists only while a file is open in Word, does not appear in the detection log when it disappears. If a file later gets the hidden attribute, it is treated as a delete; if the attribute is removed, as a create.

On Windows, whether a file that disappeared was hidden is told from the attributes that come with the Deleted os event. These attributes do not come [where the older API is used](#51-how-os-events-are-received). There, it is detected if the file is in the known state or is being debounced, and otherwise discarded.

A file that disappeared right after it was created, before its attributes could be checked, is assumed not to be hidden and is detected.

### 5.3 How debounce merges

Even saving a file once produces several os events. Debounce waits a little and merges them into one change.

When merging, it looks only at **whether the file existed at the start and at the end**, for the same path. What happened in between is not looked at.

| Start | End | Merged result | Example |
|---|---|---|---|
| Absent | Present | Create | Copying a large file |
| Present | Present | Modify | Saving over a file; a save that deletes and recreates |
| Present | Absent | Delete | Deleting; recreating and deleting right away |
| Absent | Absent | Two changes, a create and a delete | A temporary file that came and disappeared right away |

Only the last row keeps two changes, so that the detection log shows that the file was there, if only for a moment. No job is executed ([6.3 What waits in the pending table](#63-what-waits-in-the-pending-table)).

The debounce time is counted again from the last os event. Foxonar keeps waiting while writing continues, so copying a large file also becomes a single create. A gap longer than that makes a separate change. The debounce time can be set for each watched folder, and 0 means no merging.

Renames and moves are not merged here ([5.4 How renames and moves are merged](#54-how-renames-and-moves-are-merged)).

The kinds of os event are written Created, Changed, Deleted, and Renamed, so that they are not confused with the kinds of change.

The automated tests check the following seven cases, to confirm that the result is the same however many times the file switches in between.

| Start | Number of switches | End | Result |
|---|---|---|---|
| Present | 0 | Present | Modify |
| Present | 1 | Absent | Delete |
| Present | 2 | Present | Modify |
| Present | 3 | Absent | Delete |
| Absent | 1 | Present | Create |
| Absent | 2 | Absent | Create and delete |
| Absent | 3 | Present | Create |

> **Reasons**
>
> Without debounce, saving in Word can look like "delete and create" and set off a delete trigger. On Linux, copying 1 GB produces about 9,000 os events (experiment on 2026-10-20).

### 5.4 How renames and moves are merged

Renames and moves are not merged with anything else and are kept as one change. They act as a boundary, and what comes before and after is debounced separately.

However, when only one side, before or after, is left out by the folder conditions, it is not regarded as a rename. From outside to inside, it is treated as if a Created had arrived; from inside to outside, a Deleted. It is then merged with the other os events by debounce.

When both the name and the containing folder change, it is one change that is "both a rename and a move". Both rename triggers and move triggers react to it.

Narrowing by the folder conditions happens before debounce. The result therefore depends on whether temporary files are left out by the conditions.

| What happened | Temporary files not left out | Temporary files (`*.tmp`, `~*`, etc.) left out |
|---|---|---|
| Renamed | Rename | Same |
| Renamed, then written to right away | Rename and modify | Same |
| Renamed twice in a row | Two renames | Same |
| Moved to another subfolder | Move | Same |
| Renamed and moved to another subfolder | One rename/move | Same |
| Written as `scan_01.tmp`, then changed to `scan_01.pdf` | Create of `scan_01.tmp`, and a rename | Create of `scan_01.pdf` |
| Saved in Word and the like (swapped with a temporary file) | Create of the temporary file, two renames, delete of the temporary file | Modify of the original file |

There is no setting for whether to tell moves apart. Write "move" in the triggers that should react.

As a guide, write the following kinds of change in a trigger.

| What you want to do | Not left out | Left out |
|---|---|---|
| Wait for downloads and scans to arrive | Create and rename | Create |
| Catch saves | Modify and rename | Modify |

> **Reasons**
>
> A move is not treated as "delete and create", because just tidying up folders would then set off create and delete triggers.

### 5.5 Moves to and from outside the watched folder

What comes in from outside the watched folder is treated as a create, and what goes out as a delete. The same applies to moves to and from places deeper than the watch depth. Moving something from watched folder A to B is therefore a delete in A and a create in B.

Moving something to another folder within the same watched folder is a "move".

### 5.6 Folder changes

| What happened | Changes detected |
|---|---|
| A whole folder came in | A create for the folder and for each path inside it (found by rescanning the inside) |
| A whole folder disappeared | A delete for the folder and for each path inside it (created from the known state) |
| A folder was renamed or moved | Only one rename or move, for the folder. For the paths inside, the known state is rewritten and no changes are produced |
| Something changed inside a folder | No "modify" for the folder itself (the Changed that Windows sends is used only to see whether the hidden attribute changed) |

The paths inside are detected down to the watch depth. What to react to is chosen with the trigger's match target and match depth. For example, when `hoge\` comes in with its contents, in a watched folder with no limit on the watch depth, the result is as follows.

| Change detected | Trigger F: folder, create, depth 1 | Trigger T: file, create, `*.txt` |
|---|---|---|
| Create of `hoge\` (level 1) | Reacts | |
| Create of `hoge\test.txt` (level 2) | | Reacts |
| Create of `hoge\sub\` (level 2) | | |
| Create of `hoge\sub\a.txt` (level 3) | | Reacts |

If there are many files inside, a large number of runs can be started at once. The concurrency limits keep this down.

Windows can watch either only the items directly inside or every depth. Foxonar discards the os events from places deeper than the watch depth.

> **Reasons**
>
> Changes are expanded to the paths inside so that the same jobs are executed however the folder was brought in. The OS says nothing about the paths inside when a whole folder is moved, but reports them one by one when it is copied.

### 5.7 While stopped, and the known state

Foxonar remembers in SQLite what is in each watched folder. This is the "known state", and it remains after the core stops. It holds the path, whether it is a file or a folder, the size, and the modification time, and is updated each time something is detected.

A rescan compares the known state with the current state. For folders, only whether they exist is compared. Two things cannot be found by comparing.

- A rename or move while stopped looks like a delete and a create.
- A file whose contents changed while its size and modification time stayed the same is not found.

#### What the user chooses

The following two make a big difference to whether jobs are executed, so they must be written for each watched folder. If they are not written, loading fails.

| When | Choices |
|---|---|
| What happened while the core was stopped | **Rescan**: treat the differences as changes<br>**Remember only**: just remember the current state again, without making changes |
| When there is no known state (a new watched folder, etc.) | **Treat everything as created**: jobs may be executed for the files that are already there<br>**Remember only**: just remember what is there now, without firing |

#### When the settings of a watched folder change

When the path, the watch depth, or the conditions change, only the part where the watched range changed is handled again. A part that newly comes into view is treated the same as when there is no known state. A part that goes out of view is just forgotten and does not become deletes. It works the same whether the change is made while running or while stopped.

For example, changing the path from `C:\in` to `D:\in` does not produce deletes for the files in `C:\in`. Delete triggers such as "also delete from the cloud" therefore do not fire.

#### After an overflow

After an overflow, a row saying "something was missed here" is left in the detection log, and the whole watched folder is rescanned to recover. The differences found are treated as changes. This rescan is done even if "remember only" is chosen for what happened while stopped.

A rescan is heavy, so it is done only once, after no os events have arrived for a while. For example, even if there are three overflows while copying 20,000 files, there is only one rescan, after the copying has settled down. If things never settle down, it is done once when a set time has passed since the first overflow.

On Linux, it is not known which watched folder overflowed, so all of them are rescanned.

> **Reasons**
>
> Only the size and the modification time are compared because the other ways have problems. On USB sticks and some network drives, file IDs change every time. Reading the contents would make startup slow.

### 5.8 When a watched folder is lost

This section decides what happens when the watched folder itself is gone, because a USB stick was removed, the network was disconnected, the folder was renamed, and so on.

#### How it is noticed

Every few seconds, Foxonar checks whether the watched folder still exists and whether it is the same folder as before. It tells this from the number the OS gives to the folder (the file ID on Windows, the inode on Linux). It does not read the inside, so this is light. On Linux, it can also be noticed when the OS reports it.

#### When it is lost

Watching of that watched folder stops, and the others continue. The files inside do not become deletes, and the known state is kept.

Rows in the pending table and runs that have not started are [ignored](#6-firing), with the reason "the watched folder was lost". Runs that are executing are not stopped.

A "lost" row is left in the detection log, and the app log and the Web UI report it.

#### When it appears again

Watching starts again automatically, even if it has been replaced by a different folder.

At that point the current contents are just remembered again, and the differences do not become changes. Files that were added or deleted while it was lost therefore do not show up as changes.

An "appeared again" row is left in the detection log, and the app log and the Web UI report it.

#### At startup

| State at startup | What happens |
|---|---|
| The watched folder does not exist | Starts with it as lost. The other watched folders are watched as usual |
| The same folder as before exists | Follows the user's choice for [what happened while stopped](#57-while-stopped-and-the-known-state) |
| The path in the config is the same, but it has been replaced by a different folder | The same as "When it appears again" |
| The path in the config was changed | Handled as in [When the settings of a watched folder change](#when-the-settings-of-a-watched-folder-change) |
| A new watched folder appears later | Follows the user's choice for [when there is no known state](#57-while-stopped-and-the-known-state) |

For example, even if the USB stick is swapped while the core is stopped, the files on the previous stick do not become deletes. The "also delete from the cloud" trigger therefore does not fire.

#### Things to know

If a person deletes the watched folder and the OS reports Deleted for the files inside, those become delete changes.

When a watched folder is renamed, for the few seconds until it is noticed, what happens at the new location arrives as os events for the original path. Most runs fired from these are ignored because "the target path does not exist".

> **Reasons**
>
> Foxonar goes and checks the watched folder because Windows reports nothing when it is renamed (experiment on 2026-10-21).
>
> A lost folder does not produce deletes, because otherwise just removing a USB stick would set off delete triggers for every file on it.

## 6. Firing

This chapter covers everything from checking a detected change against the triggers to firing.

"Ignored" here means that nothing fires, or that a run that has already fired is not started, and that the reason is recorded in the run log. When nothing fired, one row is written for each job that would have been executed. After firing, the result in the row of that run is changed to "ignored". This way, the run log always shows why a job was not executed. The list of reasons is in [8.2 Columns and IDs](#82-columns-and-ids).

### 6.1 Renames, moves, and filters

A trigger's filter, match target, and match depth are applied to the new path. For example, a trigger with depth 1 does not react when `inbox\a.pdf` is moved to `inbox\done\a.pdf` (level 2).

When a name changes from outside the folder conditions to inside, it is treated as a create; from inside to outside, as a delete. The same applies to moves. For example, if `*.crdownload` is left out, then when a download finishes and `photo.jpg.crdownload` becomes `photo.jpg`, it is a create of `photo.jpg`. If other os events have arrived for the same path, they are merged together ([5.4 How renames and moves are merged](#54-how-renames-and-moves-are-merged)).

### 6.2 Changes made by Foxonar itself

When a job moves a file, that is also detected as a change. To keep a job from calling itself forever, the following is decided.

| Change made by a run | The original trigger | Other triggers |
|---|---|---|
| Create, modify, rename, move | Ignored ("a change made by Foxonar itself") | May fire |
| Delete (including a move to outside, or a rename to outside the conditions) | Ignored ("a delete made by a run") | Ignored (same reason) |

For example, suppose a job for `inbox` moves cat.jpg to the watched folder `work`. In `inbox` this is a delete, so the "also delete from the cloud" trigger does not fire. In `work` it is a create, so the jobs for `work` carry on from there.

Only changes made by built-in steps (copy, move, delete) can be told apart. The OS does not say who made a change, so changes made by programs that were started are treated as ordinary changes. If this makes the same job execute over and over, it is the user's responsibility.

Changes that do not fire are still recorded in the detection log as usual. However, changes to Foxonar's own files (the app log, SQLite, and so on) are not detected.

Loops that go around between triggers (X → Y → X) are the user's responsibility.

> **Reasons**
>
> A delete made by a run does not set off any trigger. Otherwise, just moving a file away after uploading it would also delete it from the cloud.

### 6.3 What waits in the pending table

A path that matched a trigger does not fire right away. It is placed in the "pending table" and waits for the following two things.

1. Writing to the path finishes (settle)
2. Any firing in progress on the same path finishes (lock)

```mermaid
flowchart TD
  change["change (recorded in the detection log)"] --> row{"does the pending table have a row for that path?"}
  row -->|yes (even if no trigger matches)| pending
  row -->|no| pair{"did it come and disappear right away (a pair of create and delete)?"}
  pair -->|yes| pairign["does not fire (ignored if a trigger matched)"]
  pair -->|no| match{"matches a trigger?"}
  match -->|no| stop["ends here"]
  match -->|yes, but a change made by Foxonar itself (the original trigger) or a delete made by a run| selfign["ignored"]
  match -->|yes| pending["pending table (one row per path)"]
  pending -->|both are done| check{"does the merged result still match the trigger?"}
  check -->|yes| firing["firing"]
  check -->|no longer matches, or it disappeared| ignore["ignored"]
  firing -.->|when finished, on to the next row for the same path| pending
```

#### Waiting for writing to finish

The interval for checking whether writing has finished can be set for each watched folder.

For the create of a folder, Foxonar waits until no new changes arrive inside it and all the files inside have finished being written. For example, when a folder of 500 photos is copied, the job that zips it is executed after all 500 are there.

Only paths that matched a trigger wait. This is provisional, and will be decided again after it is built and the load is checked.

#### When the same path changes again while waiting

The new change is not thrown away but merged into the same row of the pending table. However many times it changes, the jobs are executed only once next. For example, if `report.xlsx` is saved twice while it is being uploaded, the latest one is uploaded once more after that finishes.

Merging uses the same "start and end" as debounce. Changes that match no trigger are merged too, so that the row does not drift from the real state.

Just before firing, Foxonar checks again whether the merged result matches the trigger. Triggers that no longer match are ignored, with the reason "after merging again, it no longer matched the trigger". For example, if `report.xlsx` is deleted and immediately restored from the recycle bin, the merged result is "modify". The upload is therefore executed, and "also delete from the cloud" is not.

The detection ID written for the run is that of the last change.

#### Files that came and disappeared right away

If the merged result is "absent → absent", neither the create nor the delete fires, and it is ignored with the reason "created and then deleted". This applies both to what became a pair in debounce before entering the pending table and to what disappeared while waiting.

For example, when a copy is cancelled right away, the detection log keeps a create and a delete. However, neither the upload nor "also delete from the cloud" is executed.

#### Renames and moves

Renames and moves are boundaries in the pending table too. Changes that arrive after them go into a separate row, and the rows fire in order. For example, if something is appended right after a rename to `scan_01.pdf`, the run for the modify is executed after the run for the rename finishes.

Renames and moves go into the row for the new path. A row that was waiting under the original path remains, but the file is no longer there when it fires, so its run is ignored ([7.2 Pre-start check](#72-pre-start-check)).

> **Reasons**
>
> A file that came and disappeared right away is cancelled out as a pair. If the create and the delete were looked at separately, only the delete might match a trigger, and Foxonar would go and delete a file that is not in the cloud.
>
> How to tell that writing has finished was tested on 2026-10-20. On Linux, the OS reports when a file opened for writing is closed. On Windows, there is no such report. An unchanging size could not be relied on, but "can it be opened exclusively?" could tell.

### 6.4 When writing does not finish

Foxonar keeps waiting until writing finishes. The same applies when writing continues during debouncing, and when waiting for the contents of a folder to be complete. Starting in the middle would use a half-written file.

After a set time, the app log and the Web UI report that it is still waiting. No worker is used while waiting, so runs for other paths are not held up.

## 7. Executing runs

This chapter decides in what order the runs created by a firing are executed, and how they end.

### 7.1 Failures and dependencies

When a trigger matches, one run is created for each job written in it. Runs execute concurrently, and the steps inside a job execute one at a time, in order.

Things that use the previous result, such as uploading and then deleting, therefore go in the steps of one job. Things that are unrelated, such as a thumbnail and a backup, go in separate jobs.

When several triggers match the same path, their firings are started one at a time, in the order written in the config.

#### On failure

When a step fails, the remaining steps are not executed and the run fails. This prevents, for example, deleting the original file in the next step after the copy failed.

When the run of a dependency did not succeed, whether it failed, was ignored, or was interrupted (and is not redone automatically), the later job is not started and is ignored, with the reason "a dependency did not succeed". When dependencies continue as A → B → C, C is not started either. A job can have several dependencies, and starts when all of them have succeeded.

#### Concurrency

There are two concurrency limits, a global one and a per-job one. When a limit is reached, runs wait, and start when there is room. A run is never ignored because it had to wait for a limit.

The per-job limit is for jobs that cause trouble when two of them execute at once, such as jobs that append to the same CSV.

#### Warning

If a job with a built-in move or delete is concurrent with other jobs without a dependency, Foxonar warns when it loads the config, because a file might disappear while it is being used.

> **Reasons**
>
> Dependencies are written in the trigger rather than in the job. Jobs are reused, so the jobs they execute together with differ for each trigger.

### 7.2 Pre-start check

Just before starting a run, Foxonar checks that the target path exists. If it does not, the run is ignored with the reason "the target path does not exist". This happens, for example, when another job fired at the same time has already moved the file.

The following runs are started without checking.

- Runs fired by a delete. It is normal for the target path not to exist.
- Runs with dependencies. For example, a job that reports to Slack can be executed after a job that moves the file to `done\`. `${path}` is still the path before the move.

If the target path disappears during execution, it is a failure of that step.

### 7.3 Step success and failure

| Step | When it fails |
|---|---|
| Copy, move, delete | When the OS returned an error (no permission, not enough space, etc.). When the destination already has the same name and overwriting is off |
| Exec | When the exit code is not 0. When it could not be started. When it was stopped from outside Foxonar. When it exceeded the time limit |

The exit codes that count as success can be changed for each step. For robocopy, for example, 0 to 7 mean success. Output to standard error does not count as a failure, because some programs, such as ffmpeg, write their progress there. In PowerShell, `Write-Error` alone leaves the exit code at 0, so write `exit 1` to make it fail. This will be described in the user guide.

What did not finish because the core was stopped or crashed is not a failure but "interrupted".

When the program that was started ends, the step ends. Things that the program started detached, such as notepad in `cmd /c start "" notepad.exe`, are not watched.

### 7.4 Time limits

A time limit can be written for each step and for each job. If it is not written, there is no limit. Time is counted from when the step started or from when the run started, and waiting time is not included.

When the limit is exceeded, the step that is executing is stopped and the run fails, with the reason "the time limit was exceeded".

If a job without a limit never ends, that is the user's responsibility. Scripts that wait for input (`Read-Host` in PowerShell, `pause` in bat) never end, because nobody can type anything. This will be described in the user guide.

### 7.5 How steps are stopped

The step that is executing is stopped when the time limit is exceeded and when the grace period for stopping the core has passed. In both cases, the remaining steps are not executed. So even if a job that "converts and then deletes the original file" is stopped halfway, the original file is not deleted.

#### Exec

1. First, ask it to finish (a signal on Linux, Ctrl+Break on Windows). ffmpeg, for example, closes the file it is writing in a readable form.
2. If it does not finish within a set time, stop it by force.

| | Who is asked | Who is stopped by force |
|---|---|---|
| Linux | The program that was started, and whatever it started | The same |
| Windows | The same | Only the program that was started |

Things that were started detached (notepad, etc.) are not stopped on either OS.

On Windows, something like ffmpeg started from a bat file can stay running if it does not finish when asked. This will be described in the user guide.

#### Copy and move

The half-written destination file is deleted before stopping. The original file remains.

> **Reasons**
>
> On Windows, only the program that was started is stopped. The mechanism for stopping everything together (job objects) also stopped things that were detached (experiment on 2026-10-21).

### 7.6 Retrying

There will be no feature for retrying failed or interrupted runs by hand. To execute the jobs again, cause the change again, for example by putting the file there again. Runs fired by a delete cannot be retried.

Each job can choose whether an interrupted run is retried automatically at the next start. Retry jobs that give the same result however many times they are executed, such as conversions. Do not retry jobs that cause trouble when executed twice, such as sending or appending.

A retry is a new run that starts from the first step with the config it was fired with. The reason column says "retry of run 45", and the original run stays interrupted. Without a retry, the run stays interrupted, and the jobs that depend on it are not started either.

## 8. Logs

This chapter decides what is kept in which log, and how to follow it.

### 8.1 The three logs and how they are stored

| Log | What it keeps | Form |
|---|---|---|
| Detection log | Detected changes, including those that matched no trigger | SQLite |
| Run log | Results of executing jobs, or the reason when they were not executed | SQLite |
| App log | What Foxonar itself does (starting, stopping, loading the config, errors, etc.) | Text |

Overflows, a watched folder being lost, and a watched folder appearing again are also kept in the detection log, one row each, so that the detection log alone shows that something was missed. The kind-of-change column says "overflow", "lost", or "appeared again", and the path is the watched folder. The app log and the Web UI report the same things.

#### Output file

For each run that started, one file with a detailed record is created, and can be reached from the run log. It is created even for runs that only copy or move.

| What is written | On success | On failure or interruption |
|---|---|---|
| Start time, end time, and result (exit code or OS error) of each step | Written | Written |
| Standard error | Not written | The last 1 MB. If the beginning was dropped, that is noted too |
| Standard output | Not written | The last 50 lines (provisional; can be changed in the config) |

On failure, the output of the steps that succeeded is kept too, because the cause may be in an earlier step.

During execution, the OS writes standard output and standard error of each step to separate temporary files. When the run ends, Foxonar looks at the result, puts them together into one file, and deletes the temporary files.

> **Reasons**
>
> Standard output is kept too, because some programs, such as robocopy, write errors to standard output.
>
> The OS does the writing, rather than Foxonar receiving the output, so that a crash of Foxonar does not take the executing program down with it.

### 8.2 Columns and IDs

The detection log and the run log are connected by the detection ID. In the Web UI, you can follow from a change to the runs it started, and from a run to the change it came from. The core assigns detection IDs and run IDs. The IDs of watched folders, triggers, and jobs are those written in the config.

#### Example of the detection log

| Detection ID | Date and time | Watched folder ID | File or folder | Kind of change | Path | Old path | How found |
|---|---|---|---|---|---|---|---|
| 100 | 09:00:03 | inbox | file | create | `C:\in\dog.jpg` | | rescan (at startup) |
| 101 | 10:01:05 | inbox | file | create | `C:\in\photos\cat.jpg` | | |
| 102 | 10:03:12 | inbox | file | rename | `C:\in\memo.txt` | `C:\in\memo_old.txt` | |
| 103 | 10:05:40 | inbox | folder | delete | `C:\in\tmp\` | | |
| 104 | 10:10:00 | inbox | | overflow | `C:\in\` | | |

"How found" is written only for what a rescan found, as one of "at startup", "after an overflow", or "when a folder came in". The date and time is when it was found, so even a file that arrived during the night has a morning time. "How found" makes this clear. It is empty for what was merged with os events.

A change that is both a rename and a move is written as "rename/move". Nothing about firings or runs is written in the detection log.

#### Example of the run log

| Run ID | Detection ID | Trigger ID | Trigger name | Job ID | Job name | Start time | End time | Result | Step where it stopped | Exit code | Reason / error details |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 42 | 101 | photos | When a photo arrives | thumbnail | Thumbnail | 10:01:06 | 10:01:08 | succeeded | | 0 | |
| 43 | 101 | photos | When a photo arrives | backup | Backup | 10:01:06 | 10:01:09 | failed | 2nd (exec robocopy) | 16 | ERROR 5 (0x00000005) D:\backup\ Access is denied. |
| 44 | 101 | photos | When a photo arrives | upload | Upload | 10:01:09 | | ignored | | | a dependency did not succeed (run 43) |
| 45 | 101 | photos | When a photo arrives | convert | Convert | 10:01:06 | 10:01:40 | interrupted | 1st (exec ffmpeg) | | because the core was stopped |

- Names are written as they were at that time, so that old rows stay readable after names are changed or deleted.
- The exit code is that of the step where it stopped. On success, it is that of the last exec step executed.
- "Reason / error details" holds, for a failure, the OS error or the last few lines of standard error. If standard error is empty, it holds the last few lines of standard output. For an ignore or an interruption, it holds the reason.
- In an ignored row, the time it was ignored is written as the "start time", and the "end time" is left empty.
- The config it was executed with is not written. The times when the config was reloaded are in the app log.

#### How the result changes

```mermaid
stateDiagram-v2
  [*] --> waiting: fired
  waiting --> executing: started
  waiting --> ignored: a dependency did not succeed, the target path does not exist, or the watched folder was lost
  executing --> succeeded
  executing --> failed
  executing --> interrupted: the core was stopped or crashed
  [*] --> ignored: matched a trigger but did not fire
```

A run log row is written when it fires, and its result is rewritten as it goes. The Web UI can therefore also show the runs that are executing and waiting now. "Waiting" here means waiting to start after firing, which is different from the pending table, where paths wait before firing. A row left as "executing" because the core crashed is changed to "interrupted" at the next start.

#### Reasons for an ignore

| Reason | When |
|---|---|
| a change made by Foxonar itself (run 42) | The same trigger matched a file that a job made |
| a delete made by a run (run 42) | A delete trigger matched a file that a job moved or deleted |
| created and then deleted (detections 109–110) | It came and disappeared right away |
| after merging again, it no longer matched the trigger (detections 302–303) | It changed again while waiting |
| after reloading the config, the trigger was gone (or no longer matched) | The config changed while waiting in the pending table |
| the watched folder was lost | A USB stick was removed while waiting, etc. |
| the target path does not exist | The file was gone just before starting |
| a dependency did not succeed (run 43) | A job that should be executed first failed, etc. |

## 9. Desktop notifications

This chapter decides what desktop notifications report, and when.

A desktop notification is one that the OS shows in a corner of the screen. The user chooses what to be told about from the following three.

| Choice | Example | Where it is written in the config |
|---|---|---|
| When a change is detected | "report.pdf arrived in inbox" | Watched folder |
| When a run succeeds | "Thumbnail: cat.jpg succeeded" | [To be decided](todo.ja.md) |
| When a run does not succeed (failed or interrupted) | "Backup: cat.jpg failed (Access is denied.)" | [To be decided](todo.ja.md) |

When many arrive in a row, only the first is shown right away, and the rest are put together into one after things settle down. Detections in the same watched folder are put together, and so are the same results of the same job. For example, when 500 photos arrive, "cat.jpg arrived in inbox" is followed by "499 more arrived in inbox".

Foxonar's own troubles, such as an overflow, a config that cannot be loaded, writing that does not finish, and a lost watched folder, are not shown as desktop notifications. The app log and the Web UI report them.

Desktop notifications cannot be shown from a Windows service or on a server without a screen.

## 10. How it is built

This chapter decides with what tools, and how, the behavior in chapters 1 to 9 is built.

### 10.1 Development setup

Development is mainly done in Ubuntu-24.04 on WSL, and the program is also executed on Windows to check it. The repository is cloned in two places, which are kept in step through GitHub.

| Place | Path | Use |
|---|---|---|
| WSL | `~/developer/foxonar` | Write code and execute it on Linux |
| Windows | `C:\Users\capypara20\Developer\02_App\foxonar` | Design documents, working notes, Claude Code. cargo can also be used |

Checks on Windows are also done from WSL. An .exe built for Windows and started from WSL runs as a Windows program.

```bash
cargo test                                   # on Linux
cargo test --target x86_64-pc-windows-gnu    # on Windows
```

The Rust version is set in `rust-toolchain.toml`. rustup uses this version in both clones.

```toml
[toolchain]
channel = "1.98.1"
components = ["rustfmt", "clippy"]
targets = ["x86_64-pc-windows-gnu"]
```

On every push and PR, GitHub Actions executes fmt, clippy, and the tests on both Linux and Windows. On Windows, Actions uses its default MSVC build of Rust. Together with the gnu build used locally, both kinds are checked.

Line endings are left to each git config. The contents of the repository are LF.

By default, rust-analyzer shows Windows-only code (`#[cfg(windows)]`) dimmed. When writing such code, change the target setting to Windows.

#### One-time setup

On WSL, execute `sudo apt install mingw-w64`, and set the git name and email to the same as on Windows. Logging in to GitHub uses the Git Credential Manager on Windows.

```bash
git config --global user.name capypara20
git config --global user.email (same as on Windows)
git config --global credential.helper "/mnt/c/ProgramData/scoop/apps/git/current/mingw64/bin/git-credential-manager.exe"
```

On Windows, execute `rustup set default-host x86_64-pc-windows-gnu`. The default MSVC build cannot link without Visual Studio Build Tools.

> **Reasons**
>
> Files under `/mnt/c` are not touched directly from WSL because it is slow, and because os events do not arrive when they are changed on the Windows side (experiment on 2026-10-21).

### 10.2 How the program is put together

There is one package. `main.rs` only starts the program, and the contents go under `lib.rs` so that they can be called from `tests/`.

The most important point is to **separate the rules (`logic/`) from the parts that touch the OS (`sys/`)**. `logic/` touches neither the OS nor the clock, and is given the time from outside. It can therefore be tested without real folders or waiting, and the tables in chapters 5 and 6 become automated tests as they are. If `logic/` uses `sys/`, something is wrong.

```
src/
  main.rs         startup
  lib.rs
  conf.rs         reads and checks the config
  logic/          rules: touches neither the OS nor the clock
    debounce.rs     debounce
    known_state.rs  known state
    trigger.rs      whether a trigger matches
    pending.rs      pending table and lock. Also decides when to check writing
  sys/            parts that touch the OS (thin)
    watch.rs        receives os events and rewrites of the config files
    scan.rs         reads folders (rescan)
    settle.rs       checks whether writing has finished
    lost.rs         checks whether the watched folder still exists
    exec.rs         starts and stops processes
    fs_ops.rs       copy, move, delete
  core_loop.rs    core loop
  worker.rs       worker: executes steps in order
  notice.rs       emits and subscribes to notices
  log/            log writers: SQLite and the app log
```

- The file names are a guide. They follow the code as written, and this list is updated when they change.
- The core loop is called `core_loop`, because `core` collides with a name built into Rust.
- `mod.rs` is not used. Files are laid out like `src/sys.rs` and `src/sys/watch.rs`.
- Only where Windows and Linux differ, a part is split with `#[cfg(windows)]` and `#[cfg(unix)]`. If it grows, `windows.rs` and `unix.rs` are placed under it.

#### Core loop

Concurrency is built with async (tokio). The state (what is being debounced, the known state, the pending table, the locks) is held only by the one "core loop". It talks to the other parts through channels, which carry messages.

```
[receiver] ─os events→  ┐
[clock]    ─time→       ├→ [core loop] (the state is only here)
[worker]   ─run result→ ┘     │
                              ├─asks for a run→ [worker × N]
                              └─emits notices→  [log writer] → SQLite
```

Everything that reaches the loop is put into one enum and received through one channel. The order of arrival is then unique, and tests can reproduce the same order.

```rust
enum Message {
    OsEvents(…),                 // from the receiver
    ScanDone { … },              // result of a rescan
    Settled { path, done },      // result of checking writing
    Lost { folder, … },          // result of checking for a lost folder
    RunFinished { run_id, result },
    ConfigChanged(…),            // config reload
    Stop,                        // signal to stop
}
```

Nothing heavy is done inside the loop. Reading folders, starting programs, and writing to SQLite are left to the parts outside, and the results are received as messages. Parts that are not async (notify, SQLite) run on their own threads.

For example, when `report.xlsx` is in the pending table, the loop asks `settle.rs` to check it. If the answer is "still open", it asks again after the interval decided by `pending.rs`.

The loop sleeps until the next deadline. It asks `logic/` for the deadlines, such as when a debounce time ends. If there is no deadline, it sleeps until something arrives.

```rust
loop {
    select! {
        msg = rx.recv() => { /* handle what arrived */ }
        _ = sleep_until(next_deadline) => { /* give the current time to logic */ }
    }
}
```

> **Reasons**
>
> The state is held in only one place to avoid the bugs that come from competing for locks (Mutex).
>
> tokio is used because there are many things to wait for, and it has the tools for time limits and stop signals. The tools for the Web UI that will be added later (axum, etc.) need it too.

### 10.3 SQLite and IDs

There is one SQLite file, `foxonar.db`. It has the following tables.

| Table | Contents |
|---|---|
| `detection_log` | [Detection log](#82-columns-and-ids) |
| `run_log` | [Run log](#82-columns-and-ids), and columns for continuing after a restart |
| `pending` | Pending table |
| `known_state` | Known state |
| `folders` | For each watched folder, the settings when it was last watched |
| A small table | The last detection ID and run ID assigned |

Writes that span two tables are put into one transaction. For example, when firing, deleting the row from `pending` and adding a row to `run_log` are written together. Even if it crashes in the middle, it never ends up with only one of them.

#### `known_state` (known state)

| Watched folder ID | Path | File or folder | Size | Modification time |
|---|---|---|---|---|
| inbox | `C:\in\cat.jpg` | file | 52 KB | 10:01 |
| inbox | `C:\in\photos\` | folder | | 09:00 |
| hidden-ok | `C:\in\.secret` | file | 1 KB | 08:00 |

Rows are identified by the pair of watched folder ID and full path. Even if two watched folders with different conditions look at the same place, they are remembered separately.

#### `folders` (settings when last watched)

This keeps the path, watch depth, and conditions of each watched folder, and the number the OS gives to the folder. At startup, they are compared with the current state to notice the following two things.

- The settings changed while stopped ([5.7 While stopped, and the known state](#57-while-stopped-and-the-known-state))
- It was replaced by a different folder ([5.8 When a watched folder is lost](#58-when-a-watched-folder-is-lost))

#### `pending` (pending table)

| Column | Contents |
|---|---|
| Row number | The order of entering the pending table. When there are several rows for the same path, they fire in this order |
| Watched folder ID, path | The target path |
| Old path | Only for rename and move rows |
| Start, end | "Absent" or "present" |
| Boundary | Whether it is a rename or move row |
| First and last detection ID | The range of changes that were merged |
| Matched triggers | Triggers that matched any of the merged changes. Used for writing an ignored row when they no longer match after merging again |

#### Columns added only to `run_log`

The following columns are used to continue runs that have not started, at the next start, with the config they were fired with. They are not shown on the screen.

| Column | Contents |
|---|---|
| Firing group | The same number for the runs created by the same firing |
| Dependencies | The runs in the same group that this run waits for |
| Copy of the job | The contents of the job when it fired (steps, time limits, etc.) |

#### How IDs are assigned

The core loop assigns detection IDs and run IDs as serial numbers: 1, 2, 3, and so on. This way it does not have to wait for an answer from SQLite.

The last number assigned is remembered, and numbering continues from there at startup. Numbers are not reused even when old rows are deleted. If the core crashes before writing, numbers can be skipped, but they never overlap.

### 10.4 Crates used

They are not all added at the beginning, but one at a time when the code needs them.

| Crate | Used for |
|---|---|
| tokio | Concurrency |
| notify 8.2 | Receiving os events |
| serde and toml | Reading the config files |
| globset and regex | Globs and regular expressions in filters |
| rusqlite | Detection log and run log. `bundled` builds SQLite in |
| clap | Command arguments |
| tracing | App log |
| thiserror | Writing the kinds of error |

> **Reasons**
>
> confy is not used for reading the config files because, when a file does not exist, it writes out an empty config on its own and starts. It also does not show which line has a mistake (checked with 2.0.0).

### 10.5 How the implementation proceeds

It is built in four parts, in this order.

| Order | Name | What is built |
|---|---|---|
| 1 | Minimal flow | With one watched folder, one trigger, and one exec: receive os events → debounce → detection log → run → run log. Works on both Windows and Linux |
| 2 | Waiting | Pending table, lock, settle |
| 3 | Continuing after a stop | Known state, rescan, stopping |
| 4 | Screen and service | Web UI, CLI, desktop notifications, service |

The details from part 2 on, such as where to put dependencies and built-in steps, will be decided after the minimal flow is finished.

The minimal flow is finished when the following three are in place.

1. The script for manual testing passes on both Linux and Windows. For example, when `cat.jpg` is put in `inbox`, rows appear in the detection log and the run log, and a reduced `cat.jpg` is created in the output folder outside the watched folder.
2. The automated debounce tests (the table of seven cases in [5.3 How debounce merges](#53-how-debounce-merges)) pass on both Linux and Windows.
3. fmt, clippy, and the tests pass in GitHub Actions.
