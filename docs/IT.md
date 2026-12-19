# Linewright for IT and security teams

There is one Linewright installer for every computer. A computer without a policy has every
feature. On a managed computer, an administrator sets a policy that turns features off.

## Install and remove

| System | File | Notes |
|---|---|---|
| Windows | `linewright_x.y.z_x64-setup.exe` | Installs for all users into Program Files and needs administrator rights. Add `/S` for a silent install. Remove it from Installed apps. |
| macOS | `Linewright_x.y.z_aarch64.dmg` | Apple silicon. |
| Linux | `linewright_x.y.z_amd64.deb` or the `.AppImage` | |

**The installers are not code-signed yet.** Windows SmartScreen and macOS will warn. Check the
file against the SHA-256 in the release notes, and allow it by hash in AppLocker, WDAC or your
endpoint protection. A hash rule has to be updated for each new version.

## The policy

| Windows value | macOS/Linux key | Allows |
|---|---|---|
| `Managed` | `managed` | `1` or `true` turns off all three below unless they are allowed |
| `AllowUpdates` | `allow_updates` | Checking GitHub for new versions, and installing them |
| `AllowCommands` | `allow_commands` | Starting other programs: Run, build systems and Code Diagnostics |
| `AllowPackages` | `allow_packages` | Installing packages, and loading any that are not built in |

**Windows:** `REG_DWORD` values under `HKLM\SOFTWARE\Policies\Linewright`, set with Group Policy
Preferences, Intune or [linewright-managed.reg](../packaging/policy/linewright-managed.reg).

**macOS:** `/Library/Application Support/Linewright/policy.json`
**Linux:** `/etc/linewright/policy.json`
A sample is in [policy.json](../packaging/policy/policy.json). Only root may write the file.

* A policy that cannot be read or understood turns everything off.
* A policy is read when Linewright starts.
* A managed computer shows **Managed** in the status bar, and **Help > About** lists what is off.
* To try the locked-down editor without a policy, start it with the environment variable
  `LINEWRIGHT_MANAGED=1`. The variable can only restrict.

The policy controls what Linewright does. It is not a sandbox: it does not replace application
control or endpoint protection, and a user can still save a script and run it some other way.

## Network

* At startup and from Help > Check for Updates: one HTTPS request to `api.github.com` for the
  latest release. GitHub sees the IP address and the Linewright version. No file contents or
  names are sent.
* When a user chooses Install update (Windows): a download from
  `github.com/RogueAssassin/Linewright/releases`, run only if its SHA-256 matches the one GitHub
  lists. This is a checksum, not a signature.
* No telemetry, accounts or licence checks. With `AllowUpdates` off, Linewright makes no request.
* Links, such as the GitHub link in About, open in the default browser.

## Programs it starts

| Program | When | With a managed policy |
|---|---|---|
| `explorer`, `open` or `xdg-open` | Opening a packages folder | Still used |
| `cmd /C` or `sh -c`, and whatever a build system names | A user chooses Run or Build | Off |
| `pwsh` or `powershell` (`-ExecutionPolicy RemoteSigned`) | Code Diagnostics, including when a PowerShell file is saved | Off |
| The downloaded installer | A user chooses Install update | Off |

Opening a file or a folder never runs anything from it. Build systems come only from installed
packages.

## Files it writes

* The files a user saves.
* `%APPDATA%\Linewright` (macOS `~/Library/Application Support/Linewright`, Linux
  `~/.config/linewright`): settings, the session (**including unsaved text**, unless Settings >
  Remember Unsaved Work is off), packages, and a cache of the built-in packages with their
  PowerShell scripts.
* A downloaded update, in a `linewright-update-*` folder under the temporary folder.

Linewright installs no service, driver, scheduled task or startup entry. On Windows the installer
adds the "Open with Linewright" right-click entry.

## Source and reporting

The source is public under the MIT licence at <https://github.com/RogueAssassin/Linewright>, and
releases are built from it by GitHub Actions. Report a security problem through the repository's
issues, without sensitive details, or ask there for a private contact.
