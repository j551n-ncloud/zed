# zed (terax branch)

[Zed](https://github.com/zed-industries/zed) `v1.31.0` with a few patches that make it work like
[Terax](https://terax.app), a terminal-first editor: the file tree follows the terminal, a clickable
path, agent notifications, a background picture and ssh hosts as remote projects.

![Patched Zed: file tree on the left, terminal in front, search and notification bell at the top, clickable path at the bottom](terax/cover.png)

_The patched Zed with the Terax Glass theme. Zed's own README is in [`terax/UPSTREAM_README.md`](terax/UPSTREAM_README.md)._

| Patch | Where | Code |
|---|---|---|
| Terminal as a center tab in new windows | terminal | `crates/terminal_view/src/terminal_view.rs` (`open_terminal_in_empty_center`) |
| Terax themes (Dark, Light, Glass) | themes | `assets/themes/terax/terax.json` |
| File tree follows `cd` | terminal | `crates/terminal_view/src/terminal_view.rs` (`follow_terminal_cwd`) |
| Open ssh host in Zed, remote tree follows `cd` (OSC 7) | terminal | `crates/terminal_view/src/terminal_view.rs` (`open_ssh_host_bar`), `crates/recent_projects/src/recent_projects.rs`, `vendor/vte` |
| Clickable path | status bar | `crates/terminal_view/src/cwd_breadcrumb.rs` |
| Search field, notification bell | title bar | `crates/title_bar/src/title_bar.rs`, `crates/terminal_view/src/bell_center.rs` |
| Agent notifications (OSC 777 / OSC 9) | terminal | `vendor/vte`, `vendor/alacritty_terminal`, `crates/terminal/src/terminal.rs` |
| Background picture | whole window, Settings | `crates/workspace/src/background_image.rs`, `crates/settings_ui/src/page_data.rs` |
| Rendered / Raw switch | Markdown | `crates/zed/src/zed/markdown_mode_toggle.rs` |
| No "Partial file index" message | status bar | `crates/activity_indicator/src/activity_indicator.rs` |
| Builds with Command Line Tools | build | `crates/gpui_apple/Cargo.toml` |

## Terminal and file tree

- **Terminal in the center.** A window that opens without tabs gets a terminal tab in the center,
  like Terax: a new window, a folder opened for the first time, or an ssh host. Windows that restore
  their own tabs get none. The terminal panel then no longer opens on startup, even with
  `starts_open`; it still works when you open it. To turn this off, set
  `"terminal": { "starts_in_center": false }`.
- **Tree follows the terminal.** `cd` in a focused terminal and that folder becomes the only folder
  in the file tree. A `cd` that stays inside the root's git repository only reveals the folder, so
  the language servers keep running. Switching to another terminal shows that terminal's folder.
  Not on the folder a terminal starts in, and not for `/`. The same rule applies on ssh hosts: there
  the repositories come from Zed's git store, not from the local disk.
- **ssh hosts.** While an interactive `ssh host` runs in a local terminal, a bar above the terminal
  asks **Open in Zed** or **Stay**. **Open in Zed** opens the host as a remote project in a new
  window: remote file tree, remote files, remote language servers, and the server terminal as a tab.
  It opens the folder the remote shell reported (OSC 7), otherwise the home folder. **Stay** hides
  the bar until that ssh session ends. There is no bar for `ssh host command`, `-N` or `-t`.
  - Your local window does not change. Its `ssh` session keeps running.
  - In the remote window, Cmd+T opens a terminal on the host. In the local window, it opens a
    local terminal.
  - Close the last server terminal (for example with `exit`) to close the remote window.
  - To open the host in the current window instead, set
    `"terminal": { "ssh_open_in_new_window": false }`. Then the last `exit` opens the local
    folders from before **Open in Zed** again in that window.
- **Remote tree follows `cd`.** The terminal understands OSC 7 (`7;file://host/path`), so a remote
  shell that reports its folder moves the tree. The first host that reports a folder stays the host
  for that session. Reports from a nested `ssh` or `docker exec` do not move the tree.
  - Remote project: nothing to set up. Zed starts bash and zsh on the host with a small startup
    file in `~/.cache/zed/shell-integration` (`crates/project/src/terminals.rs`). It loads your own
    configuration first and adds the OSC 7 hook last, so a `PROMPT_COMMAND` from `~/.bashrc` does
    not replace it. bash then runs as a non-login shell that reads the login files itself.
    Other shells (fish, ...) and a `terminal.shell` setting start as before.
  - A plain `ssh host` in a local terminal (optional): Zed does not start that shell, so it cannot
    add the hook. Without it, **Open in Zed** opens the server's home folder instead of the folder
    you are in. After that the tree follows `cd` as usual. To open the current folder, add this hook
    to the server's `~/.zshrc` or `~/.bashrc`:

    ```sh
    # zsh
    _osc7() { printf '\033]7;file://%s%s\033\\' "$HOST" "${PWD// /%20}"; }
    precmd_functions+=(_osc7)
    # bash
    PROMPT_COMMAND='printf "\033]7;file://%s%s\033\\" "$HOSTNAME" "${PWD// /%20}"'
    ```

- **Clickable path** at the bottom left: `Home › Documents › … › project`. A click switches the tree
  and types `cd` into the terminal, like Terax. Skipped while a program other than the shell runs in
  front (vim, ssh, claude).
- **No "Partial file index" message.** Outside a git repo Zed scans `file_scan_depth` levels
  (default 5) and loads deeper folders when you open them. Upstream says so in the status bar each
  time, which with a tree that follows `cd` meant on almost every `cd`. Like Terax, which reads each
  folder only when it is opened, this build stays quiet. Search and the file finder still skip
  folders deeper than that until they are opened; raise `file_scan_depth` if you need them.
- **Prompt.** The terminal shows your own shell prompt (for example oh-my-zsh
  `➜  repo git:(main) ✗`). Terax hides it in block mode and draws its own input bar; Zed has no
  block mode, so nothing is replaced.
- Each new folder goes through Zed's trust check. Trust a parent once, for example `~/Documents/Code`,
  and everything below it is trusted.

## Themes

**Terax Dark**, **Terax Light** and **Terax Glass** are built in. Terax Glass has partly transparent
backgrounds and goes well with a [background picture](#background-picture):

```jsonc
"theme": { "mode": "dark", "dark": "Terax Glass", "light": "Terax Light" }
```

If you had the theme file in `~/.config/zed/themes/`, you can delete it.

## Notifications

- **Bell** in the title bar with a count. It lists terminals that want attention while you look
  elsewhere: `edge-ciq · needs your input`, `edge-ciq · finished`. A click jumps to that terminal,
  looking at a terminal clears its entry.
- **Native Terax notifications.** The terminal understands OSC 777 (`777;notify;title;body`) and
  OSC 9. Terax's Claude Code hooks send `working`, `attention` and `finished`, pi sends
  `pi;finished`; set `"terminal": { "env": { "TERAX_TERMINAL": "1" } }` and they work in Zed
  unchanged.
- **Sound:** `Ping` when an agent needs you, `Glass` when it is done.
- **Popup** when Zed is not in front: a Zed-styled window in the top-right corner,
  `opencode finished` / `Claude needs your input` with the project below. **Show** brings Zed
  forward and jumps to that terminal, it closes itself after 8 seconds.
- A plain terminal bell (`\a`) shows up too, without sound.

## Background picture

Settings → Appearance → **Background Image**, or in `settings.json`:

```jsonc
"background_image": {
  "path": "~/Pictures/wallpaper.png",
  "opacity": 1.0,        // picture, 0 to 1
  "blur": 0,             // pixels, applied once and cached
  "panel_opacity": 0.55  // editor, terminal and panels, 0 (see-through) to 1 (solid)
}
```

Without `opacity` and `blur`, the picture shows at 0.5 and sharp. Without `panel_opacity`, the theme
keeps its own colors. In the Settings page the steppers move by 0.1 between 0 and 1 (blur by 1 pixel).

Commands: `workspace: select background image`, `workspace: clear background image`. Menus and
popovers stay solid.

## Markdown

`.md` files get a **Rendered | Raw** switch at the top right. Raw swaps the preview for the editor in
the same place. With `"markdown_preview": { "open_markdown_files_in_preview": true }` a click in the
tree opens them rendered.

## Download

[Releases](https://github.com/j551n-ncloud/zed/releases): `Zed-<version>-terax.<n>-arm64.zip` for
Apple Silicon, `Zed-<version>-terax.<n>-x86_64.zip` for Intel Macs (from `v1.31.0-terax.7` on).
It is signed ad hoc, not notarized, so after unzipping run once:

```sh
xattr -dr com.apple.quarantine Zed.app && mv Zed.app /Applications/
```

`Zed-<version>-terax.<n>-windows-x86_64.zip` for Windows (x64), from `v1.31.0-terax.3` on. It is a
portable folder, not an installer, and it is not code signed:

1. Unzip it, for example to `%LOCALAPPDATA%\Programs\Zed`.
2. Start `Zed.exe`. If SmartScreen warns, select **More info**, then **Run anyway**.
3. For the `zed` command in a terminal, add the `bin` folder to your `PATH`.

The Windows build is made by CI only and is not tested on a real Windows machine. The macOS
notification sounds are not available on Windows.

Releases are built by [`.github/workflows/terax.yml`](.github/workflows/terax.yml) on GitHub
macOS and Windows runners: push a tag like `v1.31.0-terax.8`, or start the workflow by hand for a test build.
Zed's own workflows are removed on this branch.

| Release | Changes |
|---|---|
| `v1.31.0-terax.8` | ssh: **Open in Zed** opens the host in a new window, and the last `exit` closes it (`terminal.ssh_open_in_new_window`, default on) |
| `v1.31.0-terax.7` | First build for Intel Macs (`x86_64`). Same code as `terax.6` |
| `v1.31.0-terax.6` | ssh: closing the last server terminal (`exit`) goes back to the local folders from before **Open in Zed**, and Cmd+T opens a local terminal again |
| `v1.31.0-terax.5` | Bug fixes for `terax.3` (`terax.4` was withdrawn). New windows open the terminal as a center tab (`terminal.starts_in_center`), Terax themes built in. ssh: the tree follows `cd` with bash and zsh without setup on the server, the same rules as local, no jumps to folders of nested hosts; **Open in Zed** asks first, opens in the same window with the server terminal as a tab, and the terminal panel no longer reopens itself and takes the focus. Settings: the background picture fields no longer show huge numbers |
| `v1.31.0-terax.3` | Rebased on Zed 1.31.0. First Windows build. Open ssh host in Zed, OSC 7, remote tree follows `cd`; tree follows terminal focus and `cd ~`; a `cd` inside a repo keeps the root and language servers; no more "window not found" errors from the popups |
| `v1.26.2-terax.3` | Zed popup instead of the macOS banner (Show jumps to the terminal), pi notifications |
| `v1.26.2-terax.2` | No "Partial file index" message, release workflow |
| `v1.26.2-terax.1` | First release: tree follows `cd`, clickable path, bell and OSC 777 notifications, background picture, Markdown switch |

## Build (macOS)

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
brew install cmake

git clone -b terax https://github.com/j551n-ncloud/zed.git
cd zed
CARGO_PROFILE_RELEASE_FAST_DEBUG=0 cargo build --profile release-fast -p zed -p cli
terax/bundle.sh   # -> target/release-fast/bundle/Zed.app and a zip
```

The first build takes about 30 minutes on an M2 and needs around 10 GB in `target/`. Name it
`target.noindex` (with a `target` link to it) so Spotlight does not index the build. Metal shaders
compile at runtime, so the Command Line Tools are enough; no full Xcode.

## License

Same as upstream Zed: see the `LICENSE-*` files. `vendor/vte` and `vendor/alacritty_terminal` keep
their own licenses (MIT / Apache-2.0).
