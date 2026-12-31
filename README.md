# Daemon IDE

Daemon IDE is a lightweight, native code editor written in Rust. It uses
[egui](https://github.com/emilk/egui) with the Glow renderer and provides a
dark interface with a file explorer, a tabbed editor, and an integrated terminal.

## Features

- Lightweight native interface with GPU rendering
- Folder explorer, including hidden files when requested
- File creation, renaming, deletion, copying, cutting, and pasting
- Opening a folder as a workspace
- Tabbed editor with modification detection
- Opening, creating, saving, and saving as
- Syntax highlighting
- Code completion
- Integrated system terminal
- File, Edit, Selection, View, Terminal, and Help menus
- Support for common shortcuts
- Undo / Redo (grouped by word), unsaved-changes confirmation on tab close and on quit
- Dynamic line numbers, real caret position (Ln/Col), line / character counts
- Go to line, find & replace (plain text or regex), minimap
- Multiple occurrence selection with multi-cursor typing
- Active line and matching bracket highlighting, code folding
- Automatic formatting (JSON, Rust via rustfmt, brace languages re-indent)
- Read-only mode

### Shortcuts

| Action | Shortcut |
| --- | --- |
| New file | `Ctrl+N` |
| Open file | `Ctrl+O` |
| Save | `Ctrl+S` |
| Close tab | `Ctrl+W` |
| Select all | `Ctrl+A` |
| Undo / Redo | `Ctrl+Z` / `Ctrl+Y` (or `Ctrl+Shift+Z`) |
| Find / Replace | `Ctrl+F` / `Ctrl+H` (`F3` / `Shift+F3` next / previous) |
| Go to line | `Ctrl+G` |
| Select next occurrence / all occurrences | `Ctrl+D` / `Ctrl+Shift+L` |
| Format document | `Shift+Alt+F` |
| Toggle fold at cursor | `Ctrl+Shift+F` |
| Toggle minimap | `Ctrl+Shift+M` |
| Toggle read-only | `Ctrl+Shift+R` |
| Show or hide the terminal | <kbd>Ctrl</kbd>+<kbd>`</kbd> |

> On macOS, modifier keys may be adapted by the system and egui.

## Requirements

- Rust and Cargo
- An OpenGL-compatible graphics system
- A Rust build toolchain for the target platform

The included build scripts can also create cross-platform binaries from Linux
or Windows. Cross-compilation may require additional target-specific tools and
libraries.

## Local build

From the project root:

```sh
cargo build --release
```

The binary is created in `target/release/daemonide` on Linux/macOS or
`target/release/daemonide.exe` on Windows.

To launch Daemon IDE directly:

```sh
cargo run --release
```

Pass an optional directory to open it in the explorer; `.` opens the current
terminal directory:

```sh
daemonide /path/to/project
daemonide .
```

## Build and installation

The scripts are organized by host system in the `builds/` directory.

### Linux

Local build:

```sh
./builds/Linux/build-linux.sh
```

Local installation in `~/.local/opt/daemonide`:

```sh
./builds/Linux/install.sh
```

The installation script adds an application entry to
`~/.local/share/applications/` and the icon to
`~/.local/share/icons/hicolor/256x256/apps/`.

### macOS

Build for Apple Silicon:

```sh
./builds/MacOS/build-mac.sh
```

Local installation in `~/Applications/Daemon IDE.app`:

```sh
./builds/MacOS/install.sh
```

### Windows

From Command Prompt or PowerShell, from the project root:

```bat
builds\Windows\build-win.bat
```

Then, in PowerShell:

```powershell
.\builds\Windows\install.ps1
```

The build uses the `x86_64-pc-windows-gnu` target, and the installation script
expects the following file:
`target\x86_64-pc-windows-gnu\release\daemonide.exe`.

The application is installed in
`%LOCALAPPDATA%\Programs\DaemonIDE`, and a shortcut is added to the Start menu.
On Windows, Daemon IDE detects NVIDIA, AMD, and Intel Arc dedicated GPUs and
records in the Windows graphics preferences the GPU to prioritize according to
the power source. This choice takes effect on the next launch.

## Cross-compilation

Build scripts are also provided for each host/target combination supported by
the project:

```text
builds/Linux/     Linux scripts
builds/MacOS/     macOS scripts
builds/Windows/   Windows scripts
```

Before cross-compiling, review the script corresponding to the source platform:
the compiler, system libraries, and Rust target triples must be installed for
the target platform.

## Project structure

```text
src/
├── main.rs                 Application entry point
├── eframe_app/             Native window, events, and eframe loop
├── egui_ui/                Interface, editor, explorer, and terminal
└── gpu_renderer.rs         GPU management and detection

plutonium-engine/           Editing and highlighting engine
builds/                     Build and installation scripts
icons/                      Application icons
```

## Technology stack

- Rust 2021
- egui / eframe
- Glow / OpenGL
- Syntect for syntax highlighting
- Ropey for text buffers
- portable-pty for the integrated terminal
- rfd for system dialogs

## License

Daemon IDE is licensed under the GNU General Public License v3.0.
See [LICENSE](LICENSE) for the full license text.
