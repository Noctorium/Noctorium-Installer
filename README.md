# Noctorium releases

This is where Noctorium is published: the Windows installer, the Android APK, a disk image for each kind
of Mac, and for Linux a Debian package, an RPM, an Arch package, an AppImage and a Flatpak, with a
`SHA256SUMS.txt` beside them. The applications check here for updates. The player itself is elsewhere —
the desktop is [Noctorium-Desktop](https://github.com/Noctorium/Noctorium-Desktop), the phone is
[Noctorium-Mobile](https://github.com/Noctorium/Noctorium-Mobile), the terminal player is
[Noctorium-cli](https://github.com/Noctorium/Noctorium-cli), and what they share is
[Noctorium-Base](https://github.com/Noctorium/Noctorium-Base).

From 0.21.0 every release also carries **Noctorium Rust**: Noctorium for the desktop written in Rust, from
[Noctorium-Desktop-Rust](https://github.com/Noctorium/Noctorium-Desktop-Rust) — the same player as one
native program, for Windows, Linux and both kinds of Mac, offered by every PC installer beside the rest and
installed the way Noctorium Stats is.

From 0.27.0 every release also carries **Noctorium Song Find**, which says which song is playing — through the
microphone, or from what the computer or phone itself is playing — from
[Noctorium-song-find-desktop-rust](https://github.com/Noctorium/Noctorium-song-find-desktop-rust) for Windows,
Linux and both kinds of Mac, and [Noctorium-song-find-mobile-dart](https://github.com/Noctorium/Noctorium-song-find-mobile-dart)
for Android. Every installer offers it, and it updates itself as the rest do.

From 0.31.0 the Android APK is Noctorium for **Android Auto** and **Android TV** too, from
[Noctorium-Android-Auto](https://github.com/Noctorium/Noctorium-Android-Auto) and
[Noctorium-Android-TV](https://github.com/Noctorium/Noctorium-Android-TV), which Noctorium-Mobile builds in: the car
shows Noctorium's own menu, and a TV lists it on its home screen with pages made for the remote. The Android installer
opens on a TV as well.

On Android, every app here also works with [Obtainium](https://github.com/ImranR98/Obtainium): add this
repository as the source and set *Filter APKs by regular expression* to `^Noctorium-[0-9].*[.]apk$`,
`^Noctorium-Stats-[0-9].*[.]apk$` or `^Noctorium-Song-Find-[0-9].*[.]apk$`. The
[website](https://noctorium.xyz/#obtainium) and the organisation's page have a button for each that
sets this up in one tap.

Every release also carries **Noctorium Stats**, which signs in to your Noctorium account and shows what you
have listened to: songs, artists, hours, the services, the time of day. It is a program of its own, beside
the player rather than part of it — for the computer from
[Noctorium-Stats-Desktop](https://github.com/Noctorium/Noctorium-Stats-Desktop), for Windows, Linux and
both kinds of Mac, and for the phone from
[Noctorium-Stats-Mobile](https://github.com/Noctorium/Noctorium-Stats-Mobile) — and every installer here
offers it beside Noctorium.

What *is* here, besides the release pipeline, is the small installers, and in `packaging/` the sources
of the Linux formats that jpackage does not make by itself.

## The installers

Small programs that do one thing: ask GitHub what the latest release is, fetch the file for the machine
they are on, check it against the checksum published beside it, and hand it to whatever installs software
there. They are what somebody downloads once. Everything after that is the application's own updater.

From a terminal, not even that: one line fetches the terminal installer from the latest release, checks it
against `SHA256SUMS.txt`, and runs it — and the installer says what it found and asks before it changes
anything.

```powershell
irm https://noctorium.xyz/install | iex                # Windows, in PowerShell
```

```bash
curl -fsSL https://noctorium.xyz/install | sh          # Linux and macOS, in a terminal
```

Options for the installer, [listed below](#the-terminal-installer), go after either. `iex` has no way to
pass any on, so on Windows the line becomes a script block:

```powershell
& ([scriptblock]::Create((irm https://noctorium.xyz/install))) --product cli --yes
```

```bash
curl -fsSL https://noctorium.xyz/install | sh -s -- --product cli --yes
```

`NOCTORIUM_PRODUCT` says what `--product` would, which is the way to tell `iex`:

```powershell
$env:NOCTORIUM_PRODUCT = 'desktop,stats'; irm https://noctorium.xyz/install | iex
```

```bash
curl -fsSL https://noctorium.xyz/install | NOCTORIUM_PRODUCT=stats sh
```

If noctorium.xyz is ever down, the same scripts come straight from this repository:

```powershell
irm https://raw.githubusercontent.com/Noctorium/Noctorium-Installer/main/scripts/install.ps1 | iex
```

```bash
curl -fsSL https://raw.githubusercontent.com/Noctorium/Noctorium-Installer/main/scripts/install.sh | sh
```

They are `scripts/install.ps1` and `scripts/install.sh`, served from this repository's main branch. Either
refuses to run a download that does not match its checksum, and hands back the installer's exit status —
in PowerShell as `$LASTEXITCODE`, because it returns rather than calling `exit`, which through `iex` would
close the window. `install.sh` fetches the Linux installer on Linux and the Mac's on a Mac, which is one
file for Apple silicon and Intel alike. `.github/workflows/scripts.yml` runs both against the real latest
release whenever they change.

The scripts are served from main, so they are live the moment it is pushed — and "latest" may then be a
release from before Noctorium Stats, which has none of its files and an installer that has never heard of
it. So when Stats is asked for, each looks in `SHA256SUMS.txt` before it fetches anything: a release with
no Stats for this machine has it left out, with a line saying so, and the rest is asked of the installer
in words it knows (`--product all` becomes `--product both`). Nothing is downloaded for Stats, nothing
fails for want of it, and when Stats was all that was asked for, nothing is installed and the exit status
is 0. `scripts/tests/` tries exactly that, without a network, against a release shaped like 0.12.2 and
one with Stats in it.

| | Where | Built from |
| --- | --- | --- |
| `Noctorium-Installer-windows-x64.exe` | Windows, in a window | `pc/`, in Rust |
| `Noctorium-Installer-x86_64.AppImage`, or the bare `noctorium-installer-linux-x64` | Linux, in a window | `pc/` |
| `noctorium-installer-cli-windows-x64.exe`, `noctorium-installer-cli-linux-x64` | A terminal, on either | `pc/` |
| `noctorium-installer-cli-macos` | A terminal on a Mac, Apple silicon or Intel: one universal file | `pc/` |
| `Noctorium-Installer-android.apk` | Android phones and TVs: Noctorium, or Noctorium Stats | `phone/`, in Dart with Flutter |

None of them installs a package itself. The PC ones hand Windows its `.msi`, or the package to the
distribution's own package manager — `apt`, `dnf`, `zypper` or `pacman` — so dependencies are resolved
rather than merely reported. On Windows that is the line Noctorium's own updater uses:

```
msiexec /i <msi> /passive /norestart MSIFASTINSTALL=7 INSTALLDIR=<folder>
```

a progress bar and nothing to click once Windows has asked for permission, and `INSTALLDIR` only when
Noctorium is installed already — read from its entry in Apps & features — because the `.msi` does not
remember a folder chosen at the first install and would otherwise move it back to Program Files. The
`-setup.exe` is the same `.msi` wrapped up, which it writes out to the temporary folder again before
anything happens: on the machine this was measured on, 21.5 seconds from starting it to its first page,
against 7.5 for the `.msi`. It is only run for a release that has no `.msi`. Whoever wants to choose the
folder still can: `--wizard` in the terminal, or the box under the button in the window, opens the
`.msi`'s own pages instead. What has no package manager, they put in place themselves, for the person
running them and nobody else: an AppImage in `~/Applications` with a menu entry, a Flatpak bundle handed
to `flatpak install --user`, the Noctorium CLI and Noctorium Stats unpacked into folders of their own. On a Mac,
Noctorium.app is copied out of its disk image into `/Applications`, as dragging it there would, and
Noctorium Stats.app out of its zip beside it. The phone one hands the APK — Noctorium's, or Noctorium
Stats' — to Android's own package installer, which shows its own screen and asks again, and the first
time sends you to a settings page to allow it at all. It offers Stats only when the latest release has
it, and says so when it does not.

All of them refuse to install anything they cannot check. A release with no `SHA256SUMS.txt`, or a
download that does not match the checksum published for it, is deleted rather than run. All of them skip
their own files in a release, so an installer never offers to install itself — and each finds a file by
the whole shape of its name, never by its ending alone: a release carries three APKs, Noctorium's,
Noctorium Stats' and the phone installer's, and Stats' archives end the way the Noctorium CLI's do.

All of them read `GITHUB_TOKEN` from the environment if it is set. This repository is public, so none
needs it to see a release; it only raises the rate limit an address shares with everyone else behind it.

The window ones show what they found, wait to be told to go ahead, and draw a progress bar; it is the
first thing anybody sees of Noctorium, usually before they have any reason to trust it, and a console full
of scrolling text is not what somebody who has just downloaded a music player expects. They offer
Noctorium, the Noctorium CLI, Noctorium Stats and Noctorium Rust — a box for each, Noctorium ticked to begin with, each
saying how much it is to download, or that this release does not have it yet — and then a bar for each,
and at the end how to start each one. On Linux the window has one more row, for the format, which starts
on whatever this machine would pick.

Everything chosen downloads at once, a big file in pieces over sixteen connections — GitHub's CDN gives
each connection about 2 MB/s, and on the line this was measured on Noctorium and the CLI of 0.17.1 came
down together in 11 seconds, against 48 over four connections each, and Noctorium alone takes over two
minutes over one — and each is installed as soon as its own download is checked: the Noctorium CLI, a fifth of the
size, is in while Noctorium is still coming down. A download is kept, under `noctorium-installer` in the temporary folder, until it has been
installed. A run that is stopped part of the way carries on from where it got to, with Range requests,
and one whose install was cancelled finds the file whole and uses it, once it has checked it against
`SHA256SUMS.txt` again; nothing half downloaded ever has the file's own name. The window program
still installs in the terminal behind `--cli`, taking every default without asking, and does so by itself
on a machine with no display — over ssh, say, where `DISPLAY` and `WAYLAND_DISPLAY` are both unset. There
is no window one for a Mac: the one-line script and the terminal installer are how a Mac installs.

### The terminal installer

`noctorium-installer-cli` is the same installer for a terminal: cmd, PowerShell and Windows Terminal on
Windows, anything on Linux or a Mac. It says what it found — the machine, the distribution, its package
manager, the release — asks which products and, on Linux, which format, shows the file and the exact
command it is about to run, and asks once more before it downloads anything. Every question has a
default, and `--yes` takes them all, so the same program serves somebody at a prompt and a script
installing Noctorium on a row of machines.

```
  ♫ Noctorium  installer 0.35.0

  System    Ubuntu 24.04.1 LTS · x86-64 · apt, flatpak
  Release   v0.35.0 (the latest)

  What would you like to install?
    1  Noctorium        the music player, in a window, 242.7 MB  recommended
    2  Noctorium CLI    the same player, in a terminal, 63.4 MB
    3  Both             Noctorium and the CLI, 306.1 MB, at once
    4  Noctorium Stats  your listening, in figures, in a window, 7.3 MB
    5  Noctorium Rust   the player, written in Rust, in a window, 9.1 MB
    6  Noctorium Song Find  which song is playing, in a window, 8.4 MB
  Choose 1-6, or several, such as 1 4 [1]
```

| Option | |
| --- | --- |
| `-y`, `--yes` | Ask nothing: take the defaults and install. |
| `--product desktop\|cli\|stats\|rust\|song-find\|both\|all` | Noctorium (the default), the Noctorium CLI, Noctorium Stats, Noctorium Rust, Noctorium Song Find, Noctorium and the CLI, or all five — or several joined by commas, such as `desktop,stats`. `NOCTORIUM_PRODUCT` says the same when there is no `--product`. |
| `--format auto\|deb\|rpm\|arch\|appimage\|flatpak` | Linux only. `auto` is the distribution's own package where there is one, and the AppImage everywhere else. |
| `--wizard` | Windows only. Open the `.msi`'s own pages, to choose the folder, rather than installing with a progress bar and nothing to click. |
| `--version X.Y.Z` | Install release `vX.Y.Z` rather than the latest. |
| `--download-only` | Download and check the files and install nothing. They are kept, and the next run installs them without downloading them again. |
| `--dry-run` | Show what would be downloaded and run, and stop there. |
| `--list` | List the release's files and their sizes, marking the ones for this machine. |
| `--no-color` | Plain text. `NO_COLOR` does the same, and output that is not a terminal is never coloured. |
| `-V`, `--about` | This installer's own version. |
| `-h`, `--help` | The options. |

It exits 0 when it did what was asked, 1 when it did not — including when the answer to "Install?" was
no — and 2 when the options could not be understood, so a script can tell a typo from a failed install.
Asked a question with nothing to answer it — standard input closed, and no `--yes` — it stops with 2
rather than guessing.

```bash
noctorium-installer-cli                                  # ask, then install
noctorium-installer-cli --yes                            # Noctorium, the way this machine prefers
noctorium-installer-cli --product both --yes             # and the Noctorium CLI beside it
noctorium-installer-cli --product desktop,stats --yes    # Noctorium, and Noctorium Stats beside it
noctorium-installer-cli --product rust --yes             # Noctorium Rust, the player written in Rust
noctorium-installer-cli --product all --yes              # all four
noctorium-installer-cli --format appimage                # the AppImage, whatever the distribution
noctorium-installer-cli --wizard                         # Windows: choose the folder in the setup's pages
noctorium-installer-cli --product both --download-only -y    # fetch both now, install them later
noctorium-installer-cli --version 0.6.0 --dry-run        # what installing 0.6.0 would do
curl -fsSLo noctorium-installer-cli https://github.com/Noctorium/Noctorium-Installer/releases/latest/download/noctorium-installer-cli-linux-x64 \
  && chmod +x noctorium-installer-cli && ./noctorium-installer-cli
```

The Linux one is linked statically against musl, so it runs on any distribution however old. In a
terminal it asks for administrator rights with `sudo`, which asks right there; `pkexec` needs a polkit
agent running to ask on its behalf, and over ssh there usually is not one. With nobody at the keyboard it
tries `pkexec` first. Run as root it asks for nothing — and warns, if that root came from `sudo`, that an
AppImage, a Flatpak or the CLI would then be installed for root rather than for you.

The Mac one is a single universal file, and never asks for a password. It asks the kernel which
processor the Mac has rather than trusting which half of itself is running, so an Apple silicon Mac gets
the Apple silicon Noctorium even from a Terminal running under Rosetta. Noctorium.app goes into
`/Applications` when this account can write there, which any administrator can, and otherwise into
`~/Applications`, which the plan says before anything happens. An older copy is replaced whole — the new
one is copied in beside it and swapped in, so a failure leaves the old one as it was — and if Noctorium
is open, it says so and changes nothing. The disk image is opened out of sight and always closed again,
and the quarantine flag is taken off what was installed: the download was checked against the release's
checksum, which answers the question Gatekeeper would otherwise stop to ask.

The **Noctorium CLI** — the player in a terminal, when a release carries it — is installed for you alone:
on Windows into `%LOCALAPPDATA%\Programs\Noctorium CLI`, which is added to your PATH (open a new terminal
afterwards; one already open keeps the old PATH), and on Linux and on a Mac into
`~/.local/share/noctorium-cli`, with `~/.local/bin/noctorium` linked to it. macOS does not put
`~/.local/bin` on PATH by itself, so on a Mac where it is not there already the installer adds one line to
`~/.zprofile`, under `# Added by the Noctorium installer`, once; open a new terminal afterwards. A newer
one replaces an older one whole. A release that does not carry it yet says so, and installs nothing.

**Noctorium Stats** is installed for you alone too, and needs no password anywhere:

| | Where it goes | How it is started | How it is removed |
| --- | --- | --- | --- |
| Windows | `%LOCALAPPDATA%\Programs\Noctorium Stats`, from `noctorium-stats-<version>-windows-x64.zip` | A Start menu shortcut, `Noctorium Stats` | Settings, Apps, Installed apps — it is entered there for this user, under `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\NoctoriumStats`, and uninstalling closes it and takes away the folder, the shortcut and the entry |
| Linux | `~/.local/share/noctorium-stats`, from `noctorium-stats-<version>-linux-x64.tar.gz` | The applications menu, from its own `noctorium-stats.desktop` made to point there, with its icon in `~/.local/share/icons/hicolor`; and `noctorium-stats`, linked from `~/.local/bin` | Delete the folder, the link, `~/.local/share/applications/noctorium-stats.desktop` and the icon |
| macOS | `Noctorium Stats.app` in `/Applications` (or `~/Applications`), from `noctorium-stats-<version>-macos-arm64.zip` or `-macos-x64.zip`, opened with `ditto` | Launchpad or Spotlight | Drag it to the Bin |

Running the installer again updates it, the new copy unpacked beside the old one and swapped in whole, as
the CLI is. On Windows it has to be closed first, and the installer says so before it downloads anything.
Its settings and its sign-in — in the system's own credential store — are its own, and stay through an
update or an uninstall. Asked of a release from before Stats, the installer leaves it out, says so, and
installs whatever else was asked for: `--product all` against 0.12.2 is Noctorium and the CLI and a line
about Stats, and `--product stats` alone installs nothing and exits 0.

**Noctorium Rust** is installed exactly as Noctorium Stats is, from `noctorium-rust-<version>-windows-x64.zip`
(`Noctorium Rust.exe`), `-linux-x64.tar.gz` (`noctorium-rust`, its `.desktop` file and its icon) and
`-macos-arm64.zip` or `-macos-x64.zip` (`Noctorium Rust.app`): into `%LOCALAPPDATA%\Programs\Noctorium Rust`
with a Start menu shortcut and an entry in Installed apps under `...\Uninstall\NoctoriumRust`, into
`~/.local/share/noctorium-rust` with a menu entry and `noctorium-rust` in `~/.local/bin`, or into
Applications. Its own update button runs the terminal installer for it once its window has closed. Asked of
a release from before 0.21.0, the installer leaves it out and says so, as it does Stats.

**Noctorium Song Find** is installed the same way again, from `noctorium-song-find-<version>-windows-x64.zip`
(`Noctorium Song Find.exe`), `-linux-x64.tar.gz` and `-macos-arm64.zip` or `-macos-x64.zip`, under
`...\Uninstall\NoctoriumSongFind` on Windows and as `noctorium-song-find` on Linux; `--product song-find`.
Asked of a release from before 0.27.0, it is left out with a word.

To try the install somewhere it can do no harm, point `LOCALAPPDATA` and `APPDATA` (Windows) or `HOME` at
a folder of your own and set `NOCTORIUM_NO_PATH=1`: the CLI and Noctorium Stats are unpacked in there,
Stats' shortcut goes into that folder's Start menu, and your PATH, a Mac's `~/.zprofile` and Windows' list
of installed apps — which is in the registry, where no variable can point elsewhere — are left exactly as
they were, which the plan says before anything happens.

### Building them

```bash
cd pc    && cargo test && cargo build --release    # both PC installers
cd phone && flutter test && flutter build apk      # the phone installer
sh scripts/tests/products.sh                       # what the one-line scripts ask the installer for
powershell -NoProfile -File scripts/tests/products.ps1

# The terminal installer alone, without the window toolkit, as the release builds it for Linux
cd pc && cargo build --release --no-default-features --bin noctorium-installer-cli --target x86_64-unknown-linux-musl

# And for a Mac, on a Mac with Xcode's command line tools: both processors, joined into one universal file
cd pc && rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo build --release --no-default-features --bin noctorium-installer-cli --target aarch64-apple-darwin
cargo build --release --no-default-features --bin noctorium-installer-cli --target x86_64-apple-darwin
lipo -create -output noctorium-installer-cli-macos \
  target/aarch64-apple-darwin/release/noctorium-installer-cli target/x86_64-apple-darwin/release/noctorium-installer-cli
```

The window toolkit is left out of a Mac build altogether, so `cargo build` and `cargo test` work there
too; the window program it makes is the terminal installer under another name, and is not published.

The window can be looked at without opening one: `cargo test --bin noctorium-installer -- --ignored
the_window_drawn` lays out every stage of it and paints them into PNGs, in the folder
`NOCTORIUM_RENDER_TO` names or in `noctorium-installer-render` in the temporary folder. The phone's screen
the same way: `NOCTORIUM_RENDER_TO=<folder> flutter test test/screen_test.dart` in `phone/`. And
`cargo run --release --example bench` times what the release profile makes fast or slow — hashing,
unpacking, and downloading over one connection or several — as `examples/bench.rs` says.

Building the window one on Linux needs the headers it is drawn with, which a desktop usually has already,
and the static terminal one needs musl's compiler wrapper and the target:

```bash
sudo apt-get install libxkbcommon-dev libwayland-dev libgl1-mesa-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev
sudo apt-get install musl-tools && rustup target add x86_64-unknown-linux-musl
```

## Which file

| Platform | File |
| --- | --- |
| Windows | `Noctorium-<version>-windows-x64.msi`, which the installers and the in-app updater take, or the `-setup.exe` to double click |
| Mac with Apple silicon | `Noctorium-<version>-macos-arm64.dmg` |
| Mac with Intel | `Noctorium-<version>-macos-x64.dmg` |
| Debian, Ubuntu, Mint | `noctorium_<version>_amd64.deb` |
| Fedora, RHEL, openSUSE | `noctorium-<version>.x86_64.rpm` |
| Arch, Manjaro, EndeavourOS | `noctorium-<version>-1-x86_64.pkg.tar.zst` |
| Any Linux | `Noctorium-<version>-x86_64.AppImage` |
| Any Linux with Flatpak | `Noctorium-<version>-x86_64.flatpak` |
| Android, with Android Auto and Android TV | `Noctorium-<version>.apk`, the one APK for phones, cars and TVs from 0.31.0 on |
| The Noctorium CLI | `noctorium-cli-<version>-windows-x64.zip`, `noctorium-cli-<version>-linux-x64.tar.gz`, `noctorium-cli-<version>-macos-arm64.tar.gz`, `noctorium-cli-<version>-macos-x64.tar.gz`, in the releases that carry it |
| Noctorium Stats | `noctorium-stats-<version>-windows-x64.zip` (`Noctorium Stats.exe`), `noctorium-stats-<version>-linux-x64.tar.gz` (`noctorium-stats`, its `.desktop` file and its icon), `noctorium-stats-<version>-macos-arm64.zip` and `-macos-x64.zip` (`Noctorium Stats.app`), and `Noctorium-Stats-<version>.apk`, from 0.13.0 on |
| Noctorium Rust | `noctorium-rust-<version>-windows-x64.zip` (`Noctorium Rust.exe`), `noctorium-rust-<version>-linux-x64.tar.gz` (`noctorium-rust`, its `.desktop` file and its icon), `noctorium-rust-<version>-macos-arm64.zip` and `-macos-x64.zip` (`Noctorium Rust.app`), from 0.21.0 on |
| Noctorium Song Find | `noctorium-song-find-<version>-windows-x64.zip` (`Noctorium Song Find.exe`), `-linux-x64.tar.gz` (`noctorium-song-find`, its `.desktop` file and its icon), `-macos-arm64.zip` and `-macos-x64.zip` (`Noctorium Song Find.app`), and `Noctorium-Song-Find-<version>.apk`, from 0.27.0 on |

A release is thirty-six files: these thirty-five and `SHA256SUMS.txt`. The release job counts them, and
refuses to make a draft that is short of one.

On a Mac, take the disk image for its processor — Apple menu, About This Mac, says Chip for Apple silicon
and Processor for Intel — open it, and drag Noctorium into Applications. The installers do the same and
pick the right one by themselves.

On Linux, **take your distribution's own package when there is one**: the package manager installs what
it needs, knows it is there, and removes it cleanly. The Arch package installs to `/opt/noctorium` like the
others, with `noctorium-desktop` on PATH — `noctorium` is the Noctorium CLI's name, on Arch as everywhere
else; `sudo pacman -U noctorium-<version>-1-x86_64.pkg.tar.zst`.

Anywhere else, the **AppImage** runs as it is: mark it executable and start it, or let the installer put it
in `~/Applications` and add it to the menu. It needs FUSE to mount itself, which most desktops have; where
one does not, `--appimage-extract-and-run` runs it without. To remove it, delete the file and
`~/.local/share/applications/noctorium.desktop`.

The **Flatpak** runs in a sandbox, for one user, and is the one format that needs nothing at all from the
distribution — it brings its own mpv. It is a bundle rather than a Flathub listing, so it is installed
from the file, and its runtime comes from Flathub:

```bash
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak install --user --bundle Noctorium-<version>-x86_64.flatpak
flatpak run app.noctorium.Noctorium
```

Inside it, Noctorium can reach the network, your Music and Downloads folders, the sound server, the
notification and keyring services, and Discord's presence socket — nothing else of your home folder. Its
settings, sign-ins and the unpacked Chromium are kept in `~/.var/app/app.noctorium.Noctorium`, not in
`~/.local/share/noctorium` where the other formats keep them, so moving from one to the other means
signing in again.

The desktop packages carry their own Java runtime and their own Chromium for the sign-in window; the
Windows ones carry mpv and yt-dlp as well, and the Flatpak carries mpv. **Everything else on Linux plays
through the distribution's mpv**: the Arch package depends on it, so pacman brings it, and for the .deb,
the .rpm and the AppImage it is one `sudo apt install mpv`, `sudo dnf install mpv` or the like, which the
installers mention when it is missing. yt-dlp needs nothing: Noctorium fetches its own copy and keeps it
current. **Close Noctorium before installing over it** — the installer cannot replace files the running
program holds open.

## Verifying a download

```
sha256sum --check --ignore-missing SHA256SUMS.txt
```

A Mac has `shasum` rather than `sha256sum`; one file at a time, with its line from the listing:

```
grep -- '-macos-arm64.dmg$' SHA256SUMS.txt | shasum -a 256 -c
```

The APK is signed with Noctorium's release key, and so is Noctorium Stats' — `stats.yml` checks its
certificate against the key before it is published — certificate SHA-256 fingerprint:

```
46:CF:8B:96:C4:37:49:7A:93:AF:76:2B:91:94:AD:11:09:5D:D6:4A:B6:AB:EA:E9:60:C0:A5:98:C5:63:49:ED
```

A debug-signed build already on a phone (from `gradlew installDebug`) has to be uninstalled first; Android
will not replace it with a release-signed one.

## Cutting a release

The same tag goes on every repository the release is built from, applications first:

```bash
for repo in Noctorium-Desktop Noctorium-Mobile Noctorium-cli Noctorium-Stats-Desktop Noctorium-Stats-Mobile Noctorium-Installer; do
  git -C ../$repo tag v1.2.3 && git -C ../$repo push origin v1.2.3
done
```

The one on this repository is what starts the build, so it goes last. The others are what the build
checks out: `.github/workflows/release.yml` takes each of them **at that same tag**, the player's with the
Noctorium-Base commit it pins, runs the tests, packages each platform on its own runner, and opens a
**draft** release with everything attached and the checksums beside it. Noctorium Stats is built by
`.github/workflows/stats.yml`: the desktop program on Windows, Linux and both kinds of Mac, each archive
opened again and checked to be named and shaped as the installers expect, and the APK signed with the same
key as Noctorium's. The steps that build it are the stats repositories' READMEs', marked as such, so a
change to how either is built is one step to change. Noctorium Rust is built by
`.github/workflows/rust.yml` the same way, from Noctorium-Desktop-Rust's `packaging/package.sh`, so
Noctorium-Desktop-Rust has to carry the tag too. Noctorium Song Find is built by
`.github/workflows/song-find.yml`, the desktop as Noctorium Rust is and the APK as Noctorium Stats' is, so
Noctorium-song-find-desktop-rust and Noctorium-song-find-mobile-dart carry the tag as well. It is a draft
on purpose — read it, check the files are the sizes you expect, write the notes, and publish it yourself.

Tagging only this repository fails in the first minute, and the message does not say why: the checkout of
an application looks for a ref that is not there and reports nothing but `git failed with exit code 1`.
This paragraph exists because that is exactly how 0.4.4 began.

To build without releasing, run the workflow by hand from the Actions tab and give it a version, and
optionally a branch or commit of each application. The artifacts are attached to the run for two weeks
and no release is created.

### The Linux formats, and trying them

jpackage makes the .deb and the .rpm, and the application folder inside them — a launcher, the jars, a
Java runtime of its own. The other three formats are that same folder wrapped differently, so
`.github/workflows/linux.yml` keeps it from the first job as an artifact called `stage-linux-app` and
builds the rest from it:

| Format | From | Checked by |
| --- | --- | --- |
| Arch package | `packaging/arch/PKGBUILD`, with makepkg in an `archlinux:base-devel` container | `pacman -Qip`, then installing it for real and running `ldd` over every library in it, Chromium's included |
| AppImage | `packaging/appimage/`, with appimagetool | unpacking it with its own runtime and finding the launcher |
| Flatpak | `packaging/flatpak/app.noctorium.Noctorium.yml`, with flatpak-builder against `org.freedesktop.Platform//24.08` | installing the bundle twice, and having its mpv play a track over https |

The Flatpak's manifest builds mpv 0.41 itself, with libplacebo and libass under it, against the runtime's
own FFmpeg: audio out through PulseAudio, and every video output, script engine and disc reader switched
off. Nothing is compiled for the other formats. `stage-*` artifacts are never attached to a release.

`.github/workflows/packaging.yml` runs all of it — the Linux formats, everything for the Mac, both PC
installers and all of Noctorium Stats — without the tests, the Windows installer, Noctorium's APK or a
release. Push a branch named `packaging/<anything>`, or run it
by hand with a branch or commit of Noctorium-Desktop; the files are attached to the run.

### What the workflow needs

| Secret | What it is |
| --- | --- |
| `ANDROID_KEYSTORE_BASE64` | The release keystore, base64-encoded. |
| `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD` | What opens it. Without these the APKs are signed with the debug key and the log says so. Noctorium Stats' APK is signed with the same four, handed to `stats.yml` with `secrets: inherit`. |

Nothing else. Every application repository is public, so the job's own token checks each of them out along
with the `base/` submodule that pins its core.

While they were private that was impossible — a job's token sees only the repository it runs in, and a
submodule fetch reaches for that same token — and three read-only deploy keys stood in for it. They were
removed the day the repositories went public. If any of them ever goes private again, the keys come back:
one ed25519 pair per repository, public half added as a read-only deploy key, private half stored here as
a secret, and each checkout given `ssh-key:` and an explicit second checkout of the core at
`git rev-parse HEAD:base`. Deploy keys also have to be enabled for the organisation, which they are not by
default.

### A release for every new yt-dlp and NewPipe

yt-dlp is what Noctorium on the computer reads YouTube, YouTube Music and SoundCloud with, and they change their pages
often enough that an old yt-dlp stops playing things. So a new yt-dlp makes a new Noctorium by itself:
[`.github/workflows/upgrades.yml`](.github/workflows/upgrades.yml) asks yt-dlp's releases once a day for the newest, and when
it is newer than [`packaging/yt-dlp.version`](packaging/yt-dlp.version) -- the one the last release was made with -- it
writes the new one down with short notes, tags the next patch here (0.31.0 becomes 0.31.1, then 0.31.2), and runs Release
on that tag with every application repository at the last release's tag, so only the yt-dlp is new. Release builds the
desktop packages with the latest yt-dlp inside, retries the runners' own failures twice, and publishes it with those notes,
so every Noctorium's updater, the installers and Obtainium offer it at once.

The phone, TV and car read the services with NewPipe's extractor, and the same job does the same for it, with
[`packaging/newpipe.version`](packaging/newpipe.version). NewPipe is code the apps are compiled with, so it is tried
before it is released: the phone has to build with it, pass its tests, and search and play no worse than with the one
before. When it does not, the job fails for a person to look at, and a new yt-dlp goes out without it. Every release builds
the Android apps with the version in that file, or with Noctorium-Mobile's own (`newPipe` in its `gradle.properties`)
where that is newer.

It waits while a draft release is open, and can be run by hand from the Actions tab, with *Only say what would be
released* to see what it would do.

## Updating

Noctorium asks GitHub for `/releases/latest` of this repository once at launch and offers what it finds.
That endpoint **ignores drafts and pre-releases**, so nothing is offered to anybody until a draft is
published. Downloads are checked against `SHA256SUMS.txt` from the same release before anything is
installed; a release without one is refused with a link to the page instead.

| Installed as | What happens |
| --- | --- |
| Windows installer | Downloads the `.exe`, checks it, runs it, and closes so its files can be replaced |
| `.deb` / `.rpm` | Downloads the package and hands it to the package manager through a `pkexec` prompt |
| Arch package, AppImage, Flatpak | Told there is an update, and sent to the release page — or run the installer again |
| Android | Downloads the APK and hands it to Android's package installer, which asks again |
| Unzipped folder, or Gradle | Told there is an update, and sent to the release page |
| Noctorium Stats | Run the installer again, which replaces it whole; on a phone, the phone installer's Stats button |
| Noctorium Rust | Settings, About and updates, Install it: the terminal installer runs for it once the window has closed |
| Noctorium Song Find | On Windows it installs itself: the release's zip, checked against GitHub's SHA-256 and swapped in place, ready at the next start. On a Mac and Linux, Install runs the terminal installer once the window has closed. On a phone, Install downloads the APK, checks it, and hands it to Android's installer |

## The three shapes of the version

The tag is the source, but it reaches three places that disagree about what a version may look like.

| Where | From `v1.2.3` | Rule it has to satisfy |
| --- | --- | --- |
| Gradle, and the release page | `1.2.3` | anything |
| `.msi`, `.deb`, `.rpm` | `1.2.3` | rpm refuses a hyphen; msi wants three numeric parts |
| Arch package | `1.2.3` | pacman refuses a hyphen as well, so `v1.2.3-beta.1` becomes `1.2.3beta.1`, which pacman orders before `1.2.3` |
| Android `versionCode` | `10203` | an integer that increases with every release |

So `v1.2.3-beta.1` is a perfectly good tag: the release says `1.2.3-beta.1`, the packages are built as
`1.2.3`, and Android gets `10203`. `versionCode` packs the parts as `major * 10000 + minor * 100 + patch`.

## Notes from earlier releases

`notes/` keeps the release notes of every version so far, including the ones published under the
application's previous name, Spiceity.
