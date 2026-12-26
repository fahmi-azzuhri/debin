# Desktop environment QA checklist

The CI workflow checks Rust tests and frontend builds on Debian 12, Debian 13,
and Ubuntu 24.04. It also builds the release package for `amd64` and `arm64`.
Those checks do not exercise a running desktop shell, so complete this checklist
on real or virtual desktop sessions before claiming visual compatibility.

## Test matrix

| Distribution | Architecture | GNOME | KDE Plasma | XFCE |
| --- | --- | --- | --- | --- |
| Debian 12 | amd64 | [ ] | [ ] | [ ] |
| Debian 12 | arm64 | [ ] | [ ] | [ ] |
| Ubuntu 24.04 | amd64 | [ ] | [ ] | [ ] |
| Ubuntu 24.04 | arm64 | [ ] | [ ] | [ ] |

## Checks for each session

- [ ] Open Debin from the applications menu and open a `.deb` from the file manager.
- [ ] Confirm the window, dialogs, scrolling, and light/dark colors render cleanly.
- [ ] Navigate dialogs with Tab, Shift+Tab, Enter, and Escape.
- [ ] Review source filename and SHA-256; confirm the local-package trust notice is clear.
- [ ] Install a test package that provides a `.desktop` launcher, then open it from Debin.
- [ ] Review a completed or failed operation in history and open its saved log.
- [ ] Export a diagnostic report; verify home-directory paths and URL credentials are redacted.
- [ ] Press Finish and confirm Debin returns to its file picker without closing.
