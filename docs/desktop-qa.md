# Desktop environment QA checklist

CI runs Rust tests and frontend builds on Debian 12, Debian 13, and Ubuntu
24.04, and builds Debian packages for `amd64` and `arm64`. These checks do not
exercise a running desktop session. Complete the relevant manual checks below
on real hardware or disposable virtual machines before a release.

## Test matrix

Run the full desktop-shell pass on `amd64`. Use an `arm64` machine or VM for
the architecture smoke checks where available.

| Distribution | Architecture | GNOME | KDE Plasma | XFCE |
| --- | --- | --- | --- | --- |
| Debian 12 | amd64 | [ ] | [ ] | [ ] |
| Debian 13 | amd64 | [ ] | [ ] | [ ] |
| Ubuntu 24.04 | amd64 | [ ] | [ ] | [ ] |
| Debian 12 | arm64 | [ ] | [ ] | [ ] |
| Ubuntu 24.04 | arm64 | [ ] | [ ] | [ ] |

For arm64, one desktop environment per distribution is the minimum smoke pass;
record which environment was tested. Do not mark untested cells as passed.

## Session and installer smoke checks

Complete these checks for every tested desktop session:

- [ ] Record the distribution release, architecture, desktop environment and
  version, display server (Wayland or X11), and Debin version.
- [ ] Open Debin from the applications menu, then open a `.deb` from the file
  manager and the command line.
- [ ] Confirm the window, file dialogs, scrolling, and light/dark colors render
  cleanly; check that the window can be moved, resized, minimized, and closed.
- [ ] Navigate dialogs with Tab, Shift+Tab, Enter, and Escape.
- [ ] Switch to English and Bahasa Indonesia and check for clipped or missing
  text.
- [ ] Inspect a valid local `.deb`; confirm its source filename, SHA-256,
  architecture, dependency plan, and local-package trust notice are visible.
- [ ] Drag one `.deb` onto Debin. Confirm it is inspected and that dropping an
  unsupported file produces a clear message.
- [ ] Confirm that Finish returns to the file picker without closing Debin.
- [ ] Review a completed or failed operation in history and open its saved log.
- [ ] Export a diagnostic report; verify home-directory paths and URL
  credentials are redacted.

## APT repository version notice

Use a disposable test package and a controlled APT repository or package-list
snapshot. Do not use Debin itself as the test package.

- [ ] When the repository candidate is newer than the local `.deb`, confirm the
  notice names the package and candidate version.
- [ ] When the candidate is equal to or older than the local package, confirm no
  newer-version notice appears.
- [ ] When the candidate is unavailable or `apt-cache` cannot check it, confirm
  the inspection still completes and the local package can still be installed.
- [ ] Confirm the notice does not change the simulated APT plan or select a
  different package automatically.

## Broken-package repair

Run these checks only in a disposable VM or test machine with a restorable
snapshot. Do not create or remove APT/dpkg lock files manually.

- [ ] On a healthy test system, run **Fix broken packages** and confirm the
  operation log shows `dpkg --configure -a` followed by
  `apt-get --fix-broken install`.
- [ ] Confirm the repair plan does not remove packages; the command must retain
  `--no-remove`.
- [ ] In a disposable snapshot, prepare a recoverable interrupted package
  configuration and verify the repair completes or reports an actionable
  failure with logs.
- [ ] If another package operation holds the lock, confirm Debin reports the
  conflict, does not delete the lock, and can be retried after the other
  operation finishes.
- [ ] Cancel PolicyKit authentication and confirm Debin reports cancellation
  without claiming the repair succeeded.

## AppImage integration and drag-and-drop

Use a trusted, small test AppImage stored under the test user's home directory.
Static integration should inspect the embedded filesystem without launching
the AppImage.

- [ ] Drop an executable `.AppImage` onto Debin and confirm a launcher appears
  in the desktop applications menu and **Installed apps**.
- [ ] From **Installed apps**, choose **Add to Applications Menu** for an
  unintegrated AppImage and confirm the same result.
- [ ] Confirm the generated launcher uses the AppImage path and displays its
  embedded icon when one is available.
- [ ] Repeat integration and confirm it does not create duplicate launchers.
- [ ] Test a filename containing spaces and an uppercase `.AppImage` extension.
- [ ] Confirm a non-executable file, unsupported file, or AppImage outside the
  user's home directory produces a clear error and no launcher.
- [ ] If safe for the test image, launch it from the applications menu and
  verify the desktop environment opens it successfully.

## Installed apps and update smoke checks

- [ ] Confirm APT applications appear in **Installed apps**; when Flatpak is
  installed, confirm Flatpak applications appear as well.
- [ ] Uninstall a disposable test application; review the removal plan and
  confirm selected leftovers go to Trash by default.
- [ ] When a newer Debin release is available, verify the prompt shows its
  changelog and **Update** and **Later** choices. Confirm **Later** leaves the
  installed version unchanged.

## Results record

Record one entry per tested session. Attach screenshots for visual issues and
the relevant Debin operation log for functional failures. Redact usernames,
home-directory paths, and credentials before sharing evidence.

```text
Date:
Debin version:
Distribution and release:
Architecture:
Desktop environment and version:
Display server (Wayland/X11):
Checks completed:
Result (pass/fail/blocked):
Failure details and reproduction steps:
Evidence location:
```
