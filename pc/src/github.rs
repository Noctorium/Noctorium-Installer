//! What GitHub says a release is, and which of its files belongs on this machine.

use serde_json::Value;
use std::fmt;

/// One file attached to a release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
    /// What the file hashes to, as SHA-256 in lower-case hex, when GitHub says: it has for every file
    /// uploaded since 2025, and older ones have none.
    pub digest: Option<String>,
}

impl Asset {
    pub fn megabytes(&self) -> f64 {
        self.size as f64 / 1_048_576.0
    }
}

/// A release, reduced to the two things an installer needs: what it is called and what it carries.
#[derive(Debug, Clone)]
pub struct Release {
    pub tag: String,
    pub assets: Vec<Asset>,
}

/// What can go wrong between asking GitHub and having something installed.
#[derive(Debug)]
pub enum Problem {
    /// The repository answered 404. For a private repository that is what "no release" looks like.
    NotFound,
    /// A particular release was asked for, and there is no release with that tag.
    NoSuchRelease(String),
    /// GitHub refused the request, most often because too many have come from this address.
    Refused(u16),
    /// The network did not carry it.
    Network(String),
    /// The reply was not the shape a release is.
    Unreadable(String),
    /// There is a release, but nothing in it for this machine.
    NothingForThisMachine,
    /// The release lacks the one thing that was asked for, said in full.
    Missing(String),
    /// A file arrived that is not the file the release says it is.
    WrongChecksum { name: String },
    /// The release carries no SHA256SUMS.txt, so nothing can be checked against anything.
    NoChecksums,
    /// Something on this machine refused: no permission, no disk, no package manager.
    Local(String),
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Problem::NotFound => write!(
                f,
                "GitHub has no published release for this repository.\n\
                 If the repository is private, this program cannot see it either: set GITHUB_TOKEN to a \
                 token that can read it, or download the installer from the releases page yourself."
            ),
            Problem::NoSuchRelease(tag) => write!(
                f,
                "There is no published release called {tag}. Drafts cannot be installed from; the releases \
                 page lists every version there is."
            ),
            Problem::Refused(code) => write!(
                f,
                "GitHub refused the request (HTTP {code}). If this is a rate limit, it lifts within the \
                 hour; setting GITHUB_TOKEN raises it immediately."
            ),
            Problem::Network(detail) => write!(f, "Could not reach GitHub: {detail}"),
            Problem::Unreadable(detail) => write!(f, "GitHub's answer could not be read: {detail}"),
            Problem::NothingForThisMachine => write!(
                f,
                "The release carries nothing for this machine. It may have been published for other \
                 platforms only."
            ),
            Problem::Missing(detail) => write!(f, "{detail}"),
            Problem::WrongChecksum { name } => write!(
                f,
                "{name} did not match the checksum published with it, so it has not been run. That is \
                 either a download that went wrong -- try again -- or a file that is not what the \
                 release says it is."
            ),
            Problem::NoChecksums => write!(
                f,
                "The release has no SHA256SUMS.txt, so nothing downloaded from it can be checked. \
                 Refusing to install something unverified."
            ),
            Problem::Local(detail) => write!(f, "{detail}"),
        }
    }
}

/// The processor a file is built for.
///
/// Windows and Linux are published for x86-64 only, but the names already say so -- `amd64` in a .deb,
/// `x86_64` in an rpm, `x64` on Windows -- and matching on that word is what stops an ARM machine, the day
/// there are ARM builds beside these, from earnestly downloading one it cannot run. A Mac has both, `arm64`
/// and `x64`, and the same word is what hands each its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arch {
    X86_64,
    Aarch64,
}

impl Arch {
    /// What this program was built for, which is what it is running on.
    pub fn this_machine() -> Option<Arch> {
        Arch::from_name(std::env::consts::ARCH)
    }

    /// Reads the names Rust, uname and the package formats use.
    pub fn from_name(name: &str) -> Option<Arch> {
        match name {
            "x86_64" | "amd64" | "x64" => Some(Arch::X86_64),
            "aarch64" | "arm64" => Some(Arch::Aarch64),
            _ => None,
        }
    }

    /// As a person says it.
    pub fn describe(self) -> &'static str {
        match self {
            Arch::X86_64 => "x86-64",
            Arch::Aarch64 => "ARM64",
        }
    }

    /// Debian's word.
    fn debian(self) -> &'static str {
        match self {
            Arch::X86_64 => "amd64",
            Arch::Aarch64 => "arm64",
        }
    }

    /// Windows' word, which the Noctorium CLI's archives use on every system and the Mac's disk images
    /// use too.
    fn windows(self) -> &'static str {
        match self {
            Arch::X86_64 => "x64",
            Arch::Aarch64 => "arm64",
        }
    }

    /// The kernel's word, which rpm, pacman, AppImage and Flatpak all use.
    fn kernel(self) -> &'static str {
        match self {
            Arch::X86_64 => "x86_64",
            Arch::Aarch64 => "aarch64",
        }
    }
}

/// Which file of a release this machine wants.
///
/// Windows takes the `.msi`, which goes straight to Windows Installer. The `-setup.exe` beside it is that
/// same .msi wrapped up: started, it writes the whole three hundred megabytes of it out to the temporary
/// folder again before anything else happens -- and an antivirus reads every byte both times -- so it is
/// only the way in for a release that has no .msi. Linux takes whichever format was chosen -- the caller
/// decides that from the distribution and from what the person asked for, rather than this guessing from
/// names. A Mac takes the disk image for its processor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wanted {
    /// `Noctorium-<version>-windows-x64.msi`
    WindowsMsi,
    /// `Noctorium-<version>-windows-x64-setup.exe`
    WindowsSetup,
    /// `Noctorium-<version>-macos-arm64.dmg`, or `-macos-x64.dmg` for an Intel Mac.
    MacDiskImage,
    /// `noctorium_<version>_amd64.deb`
    DebianPackage,
    /// `noctorium-<version>.x86_64.rpm`, for Fedora, RHEL and openSUSE alike.
    RpmPackage,
    /// `noctorium-<version>-1-x86_64.pkg.tar.zst`
    ArchPackage,
    /// `Noctorium-<version>-x86_64.AppImage`
    AppImage,
    /// `Noctorium-<version>-x86_64.flatpak`
    Flatpak,
    /// `noctorium-cli-<version>-windows-x64.zip`, the terminal player.
    CliWindows,
    /// `noctorium-cli-<version>-linux-x64.tar.gz`
    CliLinux,
    /// `noctorium-cli-<version>-macos-arm64.tar.gz`, or `-macos-x64.tar.gz`.
    CliMac,
    /// `noctorium-stats-<version>-windows-x64.zip`, Noctorium Stats: `Noctorium Stats.exe` on its own.
    StatsWindows,
    /// `noctorium-stats-<version>-linux-x64.tar.gz`: the program, its menu entry and its icon.
    StatsLinux,
    /// `noctorium-stats-<version>-macos-arm64.zip`, or `-macos-x64.zip`: `Noctorium Stats.app`.
    StatsMac,
    /// `noctorium-rust-<version>-windows-x64.zip`, Noctorium Rust: `Noctorium Rust.exe` on its own.
    RustWindows,
    /// `noctorium-rust-<version>-linux-x64.tar.gz`: the program, its menu entry and its icon.
    RustLinux,
    /// `noctorium-rust-<version>-macos-arm64.zip`, or `-macos-x64.zip`: `Noctorium Rust.app`.
    RustMac,
    /// `noctorium-song-find-<version>-windows-x64.zip`, Noctorium Song Find: `Noctorium Song Find.exe`.
    SongFindWindows,
    /// `noctorium-song-find-<version>-linux-x64.tar.gz`: the program, its menu entry and its icon.
    SongFindLinux,
    /// `noctorium-song-find-<version>-macos-arm64.zip`, or `-macos-x64.zip`: `Noctorium Song Find.app`.
    SongFindMac,
    /// `noctorium-electron-<version>-windows-x64.zip`, `-linux-x64.tar.gz`, `-macos-arm64.zip` or
    /// `-macos-x64.zip`: Noctorium Electron, with its engine inside. Likewise `noctorium-tauri-`, and, for
    /// Linux alone, `noctorium-gtk-`, and for Windows alone, `noctorium-winui-`.
    ElectronWindows,
    ElectronLinux,
    ElectronMac,
    TauriWindows,
    TauriLinux,
    TauriMac,
    GtkWindows,
    WinuiWindows,
    GtkLinux,
    WinuiLinux,
    GtkMac,
    WinuiMac,
}

impl Wanted {
    /// What comes before the version and what comes after it, lowercased, for this architecture.
    fn shape(self, arch: Arch) -> (&'static str, String) {
        match self {
            Wanted::WindowsMsi => ("noctorium-", format!("-windows-{}.msi", arch.windows())),
            Wanted::WindowsSetup => (
                "noctorium-",
                format!("-windows-{}-setup.exe", arch.windows()),
            ),
            Wanted::MacDiskImage => ("noctorium-", format!("-macos-{}.dmg", arch.windows())),
            Wanted::DebianPackage => ("noctorium_", format!("_{}.deb", arch.debian())),
            Wanted::RpmPackage => ("noctorium-", format!(".{}.rpm", arch.kernel())),
            Wanted::ArchPackage => ("noctorium-", format!("-{}.pkg.tar.zst", arch.kernel())),
            Wanted::AppImage => ("noctorium-", format!("-{}.appimage", arch.kernel())),
            Wanted::Flatpak => ("noctorium-", format!("-{}.flatpak", arch.kernel())),
            Wanted::CliWindows => ("noctorium-cli-", format!("-windows-{}.zip", arch.windows())),
            // The Noctorium CLI says `x64` on Linux too, like its Windows archive, rather than either of
            // the Linux words.
            Wanted::CliLinux => (
                "noctorium-cli-",
                format!("-linux-{}.tar.gz", arch.windows()),
            ),
            Wanted::CliMac => (
                "noctorium-cli-",
                format!("-macos-{}.tar.gz", arch.windows()),
            ),
            // Named the way the Noctorium CLI's are, with Windows' word for the processor everywhere. A
            // Mac's is a .zip rather than a disk image: it is one application and nothing else, with no
            // Applications link beside it to drag it onto, and a zip is what the Finder opens with a
            // double click.
            Wanted::StatsWindows => (
                "noctorium-stats-",
                format!("-windows-{}.zip", arch.windows()),
            ),
            Wanted::StatsLinux => (
                "noctorium-stats-",
                format!("-linux-{}.tar.gz", arch.windows()),
            ),
            Wanted::StatsMac => ("noctorium-stats-", format!("-macos-{}.zip", arch.windows())),
            // Named exactly as Noctorium Stats' are.
            Wanted::RustWindows => (
                "noctorium-rust-",
                format!("-windows-{}.zip", arch.windows()),
            ),
            Wanted::RustLinux => (
                "noctorium-rust-",
                format!("-linux-{}.tar.gz", arch.windows()),
            ),
            Wanted::RustMac => ("noctorium-rust-", format!("-macos-{}.zip", arch.windows())),
            // And Noctorium Song Find's the same way.
            Wanted::SongFindWindows => (
                "noctorium-song-find-",
                format!("-windows-{}.zip", arch.windows()),
            ),
            Wanted::SongFindLinux => (
                "noctorium-song-find-",
                format!("-linux-{}.tar.gz", arch.windows()),
            ),
            Wanted::SongFindMac => (
                "noctorium-song-find-",
                format!("-macos-{}.zip", arch.windows()),
            ),
            // Noctorium Electron, Tauri, GTK and WinUI the same way.
            Wanted::ElectronWindows => (
                "noctorium-electron-",
                format!("-windows-{}.zip", arch.windows()),
            ),
            Wanted::ElectronLinux => (
                "noctorium-electron-",
                format!("-linux-{}.tar.gz", arch.windows()),
            ),
            Wanted::ElectronMac => (
                "noctorium-electron-",
                format!("-macos-{}.zip", arch.windows()),
            ),
            Wanted::TauriWindows => (
                "noctorium-tauri-",
                format!("-windows-{}.zip", arch.windows()),
            ),
            Wanted::TauriLinux => (
                "noctorium-tauri-",
                format!("-linux-{}.tar.gz", arch.windows()),
            ),
            Wanted::TauriMac => ("noctorium-tauri-", format!("-macos-{}.zip", arch.windows())),
            Wanted::GtkWindows => ("noctorium-gtk-", format!("-windows-{}.zip", arch.windows())),
            Wanted::WinuiWindows => (
                "noctorium-winui-",
                format!("-windows-{}.zip", arch.windows()),
            ),
            Wanted::GtkLinux => (
                "noctorium-gtk-",
                format!("-linux-{}.tar.gz", arch.windows()),
            ),
            Wanted::WinuiLinux => (
                "noctorium-winui-",
                format!("-linux-{}.tar.gz", arch.windows()),
            ),
            Wanted::GtkMac => ("noctorium-gtk-", format!("-macos-{}.zip", arch.windows())),
            Wanted::WinuiMac => ("noctorium-winui-", format!("-macos-{}.zip", arch.windows())),
        }
    }

    /// The name this looks for, as somebody reads it: `noctorium_<version>_amd64.deb`.
    pub fn pattern(self, arch: Arch) -> String {
        let (before, after) = self.shape(arch);
        let after = match self {
            // Lowercased to compare; written the way the release writes them.
            Wanted::AppImage => after.replace(".appimage", ".AppImage"),
            // The package release, which is part of what this reads as the version.
            Wanted::ArchPackage => format!("-1{after}"),
            _ => after,
        };
        let before = match self {
            Wanted::WindowsMsi
            | Wanted::WindowsSetup
            | Wanted::MacDiskImage
            | Wanted::AppImage
            | Wanted::Flatpak => "Noctorium-",
            _ => before,
        };
        format!("{before}<version>{after}")
    }

    pub fn matches(self, name: &str, arch: Arch) -> bool {
        let lower = name.to_ascii_lowercase();
        // This program is published to the same release as the application it installs, so anything
        // named after the installer is skipped. Without this, a machine could earnestly download the
        // installer and install it with itself.
        if lower.contains("installer") {
            return false;
        }
        let (before, after) = self.shape(arch);
        let Some(version) = lower
            .strip_prefix(before)
            .and_then(|rest| rest.strip_suffix(after.as_str()))
        else {
            return false;
        };
        // A version starts with a digit. That one rule is what keeps `noctorium-cli-1.0.0-...` and
        // `noctorium-stats-1.0.0-...` from answering for the desktop's `noctorium-<version>-...`, and a
        // signature or a checksum file beside a package from being mistaken for it -- their names do not
        // end where a package's does.
        version.starts_with(|c: char| c.is_ascii_digit()) && !version.contains('/')
    }
}

impl Release {
    /// Reads the release JSON GitHub's API answers with.
    pub fn from_json(body: &str) -> Result<Release, Problem> {
        let root: Value =
            serde_json::from_str(body).map_err(|e| Problem::Unreadable(e.to_string()))?;
        let tag = root
            .get("tag_name")
            .and_then(Value::as_str)
            .ok_or_else(|| Problem::Unreadable("it names no tag".into()))?
            .to_string();
        let assets = root
            .get("assets")
            .and_then(Value::as_array)
            .ok_or_else(|| Problem::Unreadable("it lists no files".into()))?
            .iter()
            .filter_map(|asset| {
                Some(Asset {
                    name: asset.get("name")?.as_str()?.to_string(),
                    url: asset.get("browser_download_url")?.as_str()?.to_string(),
                    size: asset.get("size").and_then(Value::as_u64).unwrap_or(0),
                    digest: asset
                        .get("digest")
                        .and_then(Value::as_str)
                        .and_then(|digest| digest.strip_prefix("sha256:"))
                        .filter(|hex| hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit()))
                        .map(str::to_ascii_lowercase),
                })
            })
            .collect();
        Ok(Release { tag, assets })
    }

    /// The file this machine should install, or nothing if the release has none.
    pub fn asset_for(&self, wanted: Wanted, arch: Arch) -> Option<&Asset> {
        self.assets
            .iter()
            .find(|asset| wanted.matches(&asset.name, arch))
    }

    pub fn checksums(&self) -> Option<&Asset> {
        self.assets
            .iter()
            .find(|asset| asset.name == "SHA256SUMS.txt")
    }

    /// The version as somebody reads it, without the tag's leading v.
    pub fn version(&self) -> &str {
        self.tag.strip_prefix('v').unwrap_or(&self.tag)
    }
}

/// The checksum published for one file, read out of a `sha256sum` listing.
///
/// The format is the one coreutils writes: a hash, two spaces, a name. Anything else on the line is
/// somebody else's file, and a line that does not parse is skipped rather than failing the lot -- the
/// only line that matters is the one naming the file being installed.
pub fn published_checksum(listing: &str, name: &str) -> Option<String> {
    listing.lines().find_map(|line| {
        let (hash, file) = line.split_once("  ")?;
        let hash = hash.trim();
        if file.trim() != name || hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        Some(hash.to_ascii_lowercase())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RELEASE: &str = r#"{
      "tag_name": "v0.7.0",
      "assets": [
        {"name": "Noctorium-0.7.0-windows-x64-setup.exe", "browser_download_url": "https://example.test/setup.exe", "size": 340636160},
        {"name": "Noctorium-0.7.0-windows-x64.msi", "browser_download_url": "https://example.test/x.msi", "size": 339905750},
        {"name": "Noctorium-0.7.0.apk", "browser_download_url": "https://example.test/x.apk", "size": 17600515},
        {"name": "noctorium_0.7.0_amd64.deb", "browser_download_url": "https://example.test/x.deb", "size": 251486386},
        {"name": "noctorium-0.7.0.x86_64.rpm", "browser_download_url": "https://example.test/x.rpm", "size": 264015322},
        {"name": "noctorium-0.7.0-1-x86_64.pkg.tar.zst", "browser_download_url": "https://example.test/x.zst", "size": 250000000},
        {"name": "Noctorium-0.7.0-x86_64.AppImage", "browser_download_url": "https://example.test/x.AppImage", "size": 260000000},
        {"name": "Noctorium-0.7.0-x86_64.flatpak", "browser_download_url": "https://example.test/x.flatpak", "size": 270000000},
        {"name": "noctorium-cli-0.7.0-windows-x64.zip", "browser_download_url": "https://example.test/cli.zip", "size": 60000000},
        {"name": "noctorium-cli-0.7.0-linux-x64.tar.gz", "browser_download_url": "https://example.test/cli.tgz", "size": 61000000},
        {"name": "Noctorium-Installer-windows-x64.exe", "browser_download_url": "u", "size": 1},
        {"name": "noctorium-installer-cli-windows-x64.exe", "browser_download_url": "u", "size": 1},
        {"name": "noctorium-installer-linux-x64", "browser_download_url": "u", "size": 1},
        {"name": "noctorium-installer-cli-linux-x64", "browser_download_url": "u", "size": 1},
        {"name": "Noctorium-Installer-x86_64.AppImage", "browser_download_url": "u", "size": 1},
        {"name": "SHA256SUMS.txt", "browser_download_url": "https://example.test/SHA256SUMS.txt", "size": 473}
      ]
    }"#;

    /// A release with Macs in it: everything 0.7 carried, the disk images and CLI archives for both kinds of
    /// Mac, and the Mac's terminal installer, which is one universal file for both.
    const RELEASE_WITH_MACS: &str = r#"{
      "tag_name": "v0.8.0",
      "assets": [
        {"name": "Noctorium-0.8.0-windows-x64-setup.exe", "browser_download_url": "https://example.test/setup.exe", "size": 340636160},
        {"name": "Noctorium-0.8.0-windows-x64.msi", "browser_download_url": "https://example.test/x.msi", "size": 339905750},
        {"name": "Noctorium-0.8.0.apk", "browser_download_url": "https://example.test/x.apk", "size": 17600515},
        {"name": "noctorium_0.8.0_amd64.deb", "browser_download_url": "https://example.test/x.deb", "size": 251486386},
        {"name": "noctorium-0.8.0.x86_64.rpm", "browser_download_url": "https://example.test/x.rpm", "size": 264015322},
        {"name": "noctorium-0.8.0-1-x86_64.pkg.tar.zst", "browser_download_url": "https://example.test/x.zst", "size": 250000000},
        {"name": "Noctorium-0.8.0-x86_64.AppImage", "browser_download_url": "https://example.test/x.AppImage", "size": 260000000},
        {"name": "Noctorium-0.8.0-x86_64.flatpak", "browser_download_url": "https://example.test/x.flatpak", "size": 270000000},
        {"name": "Noctorium-0.8.0-macos-arm64.dmg", "browser_download_url": "https://example.test/arm64.dmg", "size": 255000000},
        {"name": "Noctorium-0.8.0-macos-x64.dmg", "browser_download_url": "https://example.test/x64.dmg", "size": 258000000},
        {"name": "noctorium-cli-0.8.0-windows-x64.zip", "browser_download_url": "https://example.test/cli.zip", "size": 60000000},
        {"name": "noctorium-cli-0.8.0-linux-x64.tar.gz", "browser_download_url": "https://example.test/cli.tgz", "size": 61000000},
        {"name": "noctorium-cli-0.8.0-macos-arm64.tar.gz", "browser_download_url": "https://example.test/cli-arm64.tgz", "size": 59000000},
        {"name": "noctorium-cli-0.8.0-macos-x64.tar.gz", "browser_download_url": "https://example.test/cli-x64.tgz", "size": 60500000},
        {"name": "Noctorium-Installer-windows-x64.exe", "browser_download_url": "u", "size": 1},
        {"name": "noctorium-installer-cli-windows-x64.exe", "browser_download_url": "u", "size": 1},
        {"name": "noctorium-installer-linux-x64", "browser_download_url": "u", "size": 1},
        {"name": "noctorium-installer-cli-linux-x64", "browser_download_url": "u", "size": 1},
        {"name": "Noctorium-Installer-x86_64.AppImage", "browser_download_url": "u", "size": 1},
        {"name": "noctorium-installer-cli-macos", "browser_download_url": "u", "size": 1},
        {"name": "Noctorium-Installer-android.apk", "browser_download_url": "u", "size": 1},
        {"name": "SHA256SUMS.txt", "browser_download_url": "https://example.test/SHA256SUMS.txt", "size": 1607}
      ]
    }"#;

    /// A release with Noctorium Stats in it: everything 0.8 carried, and the five files of Stats -- an
    /// archive for each of the four computers and an APK -- which makes the twenty-seven a draft has.
    const RELEASE_WITH_STATS: &str = r#"{
      "tag_name": "v0.13.0",
      "assets": [
        {"name": "noctorium-0.13.0-1-x86_64.pkg.tar.zst", "browser_download_url": "https://example.test/x.zst", "size": 250000000},
        {"name": "Noctorium-0.13.0-macos-arm64.dmg", "browser_download_url": "https://example.test/arm64.dmg", "size": 255000000},
        {"name": "Noctorium-0.13.0-macos-x64.dmg", "browser_download_url": "https://example.test/x64.dmg", "size": 258000000},
        {"name": "Noctorium-0.13.0-windows-x64-setup.exe", "browser_download_url": "https://example.test/setup.exe", "size": 340636160},
        {"name": "Noctorium-0.13.0-windows-x64.msi", "browser_download_url": "https://example.test/x.msi", "size": 339905750},
        {"name": "Noctorium-0.13.0-x86_64.AppImage", "browser_download_url": "https://example.test/x.AppImage", "size": 260000000},
        {"name": "Noctorium-0.13.0-x86_64.flatpak", "browser_download_url": "https://example.test/x.flatpak", "size": 270000000},
        {"name": "Noctorium-0.13.0.apk", "browser_download_url": "https://example.test/x.apk", "size": 17600515},
        {"name": "noctorium-0.13.0.x86_64.rpm", "browser_download_url": "https://example.test/x.rpm", "size": 264015322},
        {"name": "noctorium-cli-0.13.0-linux-x64.tar.gz", "browser_download_url": "https://example.test/cli.tgz", "size": 61000000},
        {"name": "noctorium-cli-0.13.0-macos-arm64.tar.gz", "browser_download_url": "https://example.test/cli-arm64.tgz", "size": 59000000},
        {"name": "noctorium-cli-0.13.0-macos-x64.tar.gz", "browser_download_url": "https://example.test/cli-x64.tgz", "size": 60500000},
        {"name": "noctorium-cli-0.13.0-windows-x64.zip", "browser_download_url": "https://example.test/cli.zip", "size": 60000000},
        {"name": "Noctorium-Installer-android.apk", "browser_download_url": "u", "size": 1},
        {"name": "noctorium-installer-cli-linux-x64", "browser_download_url": "u", "size": 1},
        {"name": "noctorium-installer-cli-macos", "browser_download_url": "u", "size": 1},
        {"name": "noctorium-installer-cli-windows-x64.exe", "browser_download_url": "u", "size": 1},
        {"name": "noctorium-installer-linux-x64", "browser_download_url": "u", "size": 1},
        {"name": "Noctorium-Installer-windows-x64.exe", "browser_download_url": "u", "size": 1},
        {"name": "Noctorium-Installer-x86_64.AppImage", "browser_download_url": "u", "size": 1},
        {"name": "noctorium-stats-0.13.0-linux-x64.tar.gz", "browser_download_url": "https://example.test/stats.tgz", "size": 7300000},
        {"name": "noctorium-stats-0.13.0-macos-arm64.zip", "browser_download_url": "https://example.test/stats-arm64.zip", "size": 6900000},
        {"name": "noctorium-stats-0.13.0-macos-x64.zip", "browser_download_url": "https://example.test/stats-x64.zip", "size": 7100000},
        {"name": "noctorium-stats-0.13.0-windows-x64.zip", "browser_download_url": "https://example.test/stats.zip", "size": 6400000},
        {"name": "Noctorium-Stats-0.13.0.apk", "browser_download_url": "https://example.test/stats.apk", "size": 21000000},
        {"name": "noctorium_0.13.0_amd64.deb", "browser_download_url": "https://example.test/x.deb", "size": 251486386},
        {"name": "SHA256SUMS.txt", "browser_download_url": "https://example.test/SHA256SUMS.txt", "size": 2400}
      ]
    }"#;

    /// Every file this ever looks for.
    const EVERY_WANTED: &[Wanted] = &[
        Wanted::WindowsMsi,
        Wanted::WindowsSetup,
        Wanted::MacDiskImage,
        Wanted::DebianPackage,
        Wanted::RpmPackage,
        Wanted::ArchPackage,
        Wanted::AppImage,
        Wanted::Flatpak,
        Wanted::CliWindows,
        Wanted::CliLinux,
        Wanted::CliMac,
        Wanted::StatsWindows,
        Wanted::StatsLinux,
        Wanted::StatsMac,
        Wanted::RustWindows,
        Wanted::RustLinux,
        Wanted::RustMac,
        Wanted::SongFindWindows,
        Wanted::SongFindLinux,
        Wanted::SongFindMac,
        Wanted::ElectronWindows,
        Wanted::ElectronLinux,
        Wanted::ElectronMac,
        Wanted::TauriWindows,
        Wanted::TauriLinux,
        Wanted::TauriMac,
        Wanted::GtkWindows,
        Wanted::WinuiWindows,
        Wanted::GtkLinux,
        Wanted::WinuiLinux,
        Wanted::GtkMac,
        Wanted::WinuiMac,
    ];

    fn picked(release: &Release, wanted: Wanted, arch: Arch) -> Option<&str> {
        release.asset_for(wanted, arch).map(|a| a.name.as_str())
    }

    #[test]
    fn reads_the_hash_github_gives_each_file_when_it_gives_one() {
        let release = Release::from_json(
            r#"{"tag_name": "v1.0.0", "assets": [
              {"name": "a", "browser_download_url": "u", "size": 1,
               "digest": "sha256:C4D82910EF51A6FCF7FD081A290F6B9DAF06BE246FC2BD952A44BACF3DCDEDF3"},
              {"name": "b", "browser_download_url": "u", "size": 1, "digest": null},
              {"name": "c", "browser_download_url": "u", "size": 1, "digest": "md5:0cc175b9c0f1b6a831c399e269772661"},
              {"name": "d", "browser_download_url": "u", "size": 1, "digest": "sha256:not-a-hash"},
              {"name": "e", "browser_download_url": "u", "size": 1}
            ]}"#,
        )
        .expect("should parse");
        let digests: Vec<Option<&str>> =
            release.assets.iter().map(|a| a.digest.as_deref()).collect();
        assert_eq!(
            digests,
            vec![
                Some("c4d82910ef51a6fcf7fd081a290f6b9daf06be246fc2bd952a44bacf3dcdedf3"),
                None,
                None,
                None,
                None
            ]
        );
    }

    #[test]
    fn reads_the_tag_and_every_file() {
        let release = Release::from_json(RELEASE).expect("should parse");
        assert_eq!(release.tag, "v0.7.0");
        assert_eq!(release.version(), "0.7.0");
        assert_eq!(release.assets.len(), 16);
    }

    #[test]
    fn every_format_finds_its_own_file() {
        let release = Release::from_json(RELEASE).expect("should parse");
        let x64 = Arch::X86_64;
        assert_eq!(
            picked(&release, Wanted::WindowsMsi, x64),
            Some("Noctorium-0.7.0-windows-x64.msi")
        );
        assert_eq!(
            picked(&release, Wanted::WindowsSetup, x64),
            Some("Noctorium-0.7.0-windows-x64-setup.exe"),
            "the setup is still found, for a release that has no .msi"
        );
        assert_eq!(
            picked(&release, Wanted::DebianPackage, x64),
            Some("noctorium_0.7.0_amd64.deb")
        );
        assert_eq!(
            picked(&release, Wanted::RpmPackage, x64),
            Some("noctorium-0.7.0.x86_64.rpm")
        );
        assert_eq!(
            picked(&release, Wanted::ArchPackage, x64),
            Some("noctorium-0.7.0-1-x86_64.pkg.tar.zst")
        );
        assert_eq!(
            picked(&release, Wanted::AppImage, x64),
            Some("Noctorium-0.7.0-x86_64.AppImage"),
            "the installer's own AppImage is never the application's"
        );
        assert_eq!(
            picked(&release, Wanted::Flatpak, x64),
            Some("Noctorium-0.7.0-x86_64.flatpak")
        );
        assert_eq!(
            picked(&release, Wanted::CliWindows, x64),
            Some("noctorium-cli-0.7.0-windows-x64.zip")
        );
        assert_eq!(
            picked(&release, Wanted::CliLinux, x64),
            Some("noctorium-cli-0.7.0-linux-x64.tar.gz")
        );
        assert_eq!(
            release.checksums().map(|a| a.name.as_str()),
            Some("SHA256SUMS.txt")
        );
    }

    /// Everything 0.7 published is x86-64. An ARM machine must find nothing rather than something.
    #[test]
    fn an_arm_machine_takes_nothing_built_for_x86() {
        let release = Release::from_json(RELEASE).expect("should parse");
        for &wanted in EVERY_WANTED {
            assert_eq!(
                picked(&release, wanted, Arch::Aarch64),
                None,
                "{wanted:?} picked an x86-64 file for ARM"
            );
        }
    }

    #[test]
    fn each_kind_of_mac_takes_the_files_built_for_it() {
        let release = Release::from_json(RELEASE_WITH_MACS).expect("should parse");
        assert_eq!(release.assets.len(), 22);
        assert_eq!(
            picked(&release, Wanted::MacDiskImage, Arch::Aarch64),
            Some("Noctorium-0.8.0-macos-arm64.dmg")
        );
        assert_eq!(
            picked(&release, Wanted::MacDiskImage, Arch::X86_64),
            Some("Noctorium-0.8.0-macos-x64.dmg")
        );
        assert_eq!(
            picked(&release, Wanted::CliMac, Arch::Aarch64),
            Some("noctorium-cli-0.8.0-macos-arm64.tar.gz")
        );
        assert_eq!(
            picked(&release, Wanted::CliMac, Arch::X86_64),
            Some("noctorium-cli-0.8.0-macos-x64.tar.gz")
        );
    }

    /// The whole table, for a release with every platform in it: each kind of file on each processor is
    /// answered by exactly the one file it should be, or by nothing -- never by an installer, never by
    /// another platform's file, and never by two files at once, since `asset_for` takes the first that
    /// fits and a second would be a coin toss decided by the order GitHub lists them in.
    #[test]
    fn in_a_release_with_every_platform_each_file_answers_only_for_its_own() {
        let release = Release::from_json(RELEASE_WITH_MACS).expect("should parse");
        let expected = |wanted: Wanted, arch: Arch| -> Option<&'static str> {
            match (wanted, arch) {
                (Wanted::MacDiskImage, Arch::Aarch64) => Some("Noctorium-0.8.0-macos-arm64.dmg"),
                (Wanted::CliMac, Arch::Aarch64) => Some("noctorium-cli-0.8.0-macos-arm64.tar.gz"),
                // Nothing else is built for ARM yet.
                (_, Arch::Aarch64) => None,
                (Wanted::WindowsMsi, _) => Some("Noctorium-0.8.0-windows-x64.msi"),
                (Wanted::WindowsSetup, _) => Some("Noctorium-0.8.0-windows-x64-setup.exe"),
                (Wanted::MacDiskImage, _) => Some("Noctorium-0.8.0-macos-x64.dmg"),
                (Wanted::DebianPackage, _) => Some("noctorium_0.8.0_amd64.deb"),
                (Wanted::RpmPackage, _) => Some("noctorium-0.8.0.x86_64.rpm"),
                (Wanted::ArchPackage, _) => Some("noctorium-0.8.0-1-x86_64.pkg.tar.zst"),
                (Wanted::AppImage, _) => Some("Noctorium-0.8.0-x86_64.AppImage"),
                (Wanted::Flatpak, _) => Some("Noctorium-0.8.0-x86_64.flatpak"),
                (Wanted::CliWindows, _) => Some("noctorium-cli-0.8.0-windows-x64.zip"),
                (Wanted::CliLinux, _) => Some("noctorium-cli-0.8.0-linux-x64.tar.gz"),
                (Wanted::CliMac, _) => Some("noctorium-cli-0.8.0-macos-x64.tar.gz"),
                // Noctorium Stats came later.
                (Wanted::StatsWindows | Wanted::StatsLinux | Wanted::StatsMac, _) => None,
                // And Noctorium Rust later still.
                (Wanted::RustWindows | Wanted::RustLinux | Wanted::RustMac, _) => None,
                (
                    Wanted::SongFindWindows
                    | Wanted::ElectronWindows
                    | Wanted::TauriWindows
                    | Wanted::GtkWindows
                    | Wanted::WinuiWindows
                    | Wanted::SongFindLinux
                    | Wanted::ElectronLinux
                    | Wanted::TauriLinux
                    | Wanted::GtkLinux
                    | Wanted::WinuiLinux
                    | Wanted::SongFindMac
                    | Wanted::ElectronMac
                    | Wanted::TauriMac
                    | Wanted::GtkMac
                    | Wanted::WinuiMac,
                    _,
                ) => None,
            }
        };
        for arch in [Arch::X86_64, Arch::Aarch64] {
            for &wanted in EVERY_WANTED {
                let matching: Vec<&str> = release
                    .assets
                    .iter()
                    .filter(|asset| wanted.matches(&asset.name, arch))
                    .map(|asset| asset.name.as_str())
                    .collect();
                let expected: Vec<&str> = expected(wanted, arch).into_iter().collect();
                assert_eq!(matching, expected, "{wanted:?} on {arch:?}");
            }
        }
    }

    /// 0.21.0's shape: everything 0.13 had, and Noctorium Rust's four archives, named as Stats' are.
    #[test]
    fn with_noctorium_rust_beside_it_each_file_still_answers_only_for_its_own() {
        let mut json = RELEASE_WITH_STATS.replace("0.13.0", "0.21.0");
        let rust = [
            "noctorium-rust-0.21.0-windows-x64.zip",
            "noctorium-rust-0.21.0-linux-x64.tar.gz",
            "noctorium-rust-0.21.0-macos-arm64.zip",
            "noctorium-rust-0.21.0-macos-x64.zip",
        ];
        let added: String = rust
            .iter()
            .map(|name| format!(r#"{{"name": "{name}", "browser_download_url": "https://example.test/{name}", "size": 9000000}},"#))
            .collect();
        let at = json.find('[').expect("the assets") + 1;
        json.insert_str(at, &added);
        let release = Release::from_json(&json).expect("should parse");
        assert_eq!(release.assets.len(), 31);
        let x64 = Arch::X86_64;
        let arm = Arch::Aarch64;
        assert_eq!(picked(&release, Wanted::RustWindows, x64), Some(rust[0]));
        assert_eq!(picked(&release, Wanted::RustLinux, x64), Some(rust[1]));
        assert_eq!(picked(&release, Wanted::RustMac, arm), Some(rust[2]));
        assert_eq!(picked(&release, Wanted::RustMac, x64), Some(rust[3]));
        // Nothing else answers for them, nor they for anything else.
        for &wanted in EVERY_WANTED {
            for arch in [x64, arm] {
                if let Some(name) = picked(&release, wanted, arch) {
                    let ours = matches!(
                        wanted,
                        Wanted::RustWindows | Wanted::RustLinux | Wanted::RustMac
                    );
                    assert_eq!(
                        name.starts_with("noctorium-rust-"),
                        ours,
                        "{wanted:?} on {arch:?} took {name}"
                    );
                }
            }
        }
        assert_eq!(
            picked(&release, Wanted::StatsWindows, x64),
            Some("noctorium-stats-0.21.0-windows-x64.zip")
        );
    }

    /// The same, with Noctorium Stats beside everything else: its archives are named like the Noctorium
    /// CLI's, its Mac one is a .zip like the CLI's Windows one, and none of the three may answer for
    /// anything but itself -- nor may anything else answer for them.
    #[test]
    fn with_noctorium_stats_beside_it_each_file_still_answers_only_for_its_own() {
        let release = Release::from_json(RELEASE_WITH_STATS).expect("should parse");
        assert_eq!(release.assets.len(), 27, "what a draft has since Stats");
        let expected = |wanted: Wanted, arch: Arch| -> Option<&'static str> {
            match (wanted, arch) {
                (Wanted::MacDiskImage, Arch::Aarch64) => Some("Noctorium-0.13.0-macos-arm64.dmg"),
                (Wanted::CliMac, Arch::Aarch64) => Some("noctorium-cli-0.13.0-macos-arm64.tar.gz"),
                (Wanted::StatsMac, Arch::Aarch64) => Some("noctorium-stats-0.13.0-macos-arm64.zip"),
                (_, Arch::Aarch64) => None,
                (Wanted::WindowsMsi, _) => Some("Noctorium-0.13.0-windows-x64.msi"),
                (Wanted::WindowsSetup, _) => Some("Noctorium-0.13.0-windows-x64-setup.exe"),
                (Wanted::MacDiskImage, _) => Some("Noctorium-0.13.0-macos-x64.dmg"),
                (Wanted::DebianPackage, _) => Some("noctorium_0.13.0_amd64.deb"),
                (Wanted::RpmPackage, _) => Some("noctorium-0.13.0.x86_64.rpm"),
                (Wanted::ArchPackage, _) => Some("noctorium-0.13.0-1-x86_64.pkg.tar.zst"),
                (Wanted::AppImage, _) => Some("Noctorium-0.13.0-x86_64.AppImage"),
                (Wanted::Flatpak, _) => Some("Noctorium-0.13.0-x86_64.flatpak"),
                (Wanted::CliWindows, _) => Some("noctorium-cli-0.13.0-windows-x64.zip"),
                (Wanted::CliLinux, _) => Some("noctorium-cli-0.13.0-linux-x64.tar.gz"),
                (Wanted::CliMac, _) => Some("noctorium-cli-0.13.0-macos-x64.tar.gz"),
                (Wanted::StatsWindows, _) => Some("noctorium-stats-0.13.0-windows-x64.zip"),
                (Wanted::StatsLinux, _) => Some("noctorium-stats-0.13.0-linux-x64.tar.gz"),
                (Wanted::StatsMac, _) => Some("noctorium-stats-0.13.0-macos-x64.zip"),
                (Wanted::RustWindows | Wanted::RustLinux | Wanted::RustMac, _) => None,
                (
                    Wanted::SongFindWindows
                    | Wanted::ElectronWindows
                    | Wanted::TauriWindows
                    | Wanted::GtkWindows
                    | Wanted::WinuiWindows
                    | Wanted::SongFindLinux
                    | Wanted::ElectronLinux
                    | Wanted::TauriLinux
                    | Wanted::GtkLinux
                    | Wanted::WinuiLinux
                    | Wanted::SongFindMac
                    | Wanted::ElectronMac
                    | Wanted::TauriMac
                    | Wanted::GtkMac
                    | Wanted::WinuiMac,
                    _,
                ) => None,
            }
        };
        for arch in [Arch::X86_64, Arch::Aarch64] {
            for &wanted in EVERY_WANTED {
                let matching: Vec<&str> = release
                    .assets
                    .iter()
                    .filter(|asset| wanted.matches(&asset.name, arch))
                    .map(|asset| asset.name.as_str())
                    .collect();
                let expected: Vec<&str> = expected(wanted, arch).into_iter().collect();
                assert_eq!(matching, expected, "{wanted:?} on {arch:?}");
            }
        }
        // The phone's APK is never anything a computer takes, Noctorium's or Stats'.
        for &wanted in EVERY_WANTED {
            assert!(!wanted.matches("Noctorium-Stats-0.13.0.apk", Arch::X86_64));
        }
    }

    #[test]
    fn noctorium_stats_and_the_others_are_never_confused() {
        let x64 = Arch::X86_64;
        assert!(!Wanted::CliWindows.matches("noctorium-stats-1.0.0-windows-x64.zip", x64));
        assert!(!Wanted::CliLinux.matches("noctorium-stats-1.0.0-linux-x64.tar.gz", x64));
        assert!(!Wanted::CliMac.matches("noctorium-stats-1.0.0-macos-x64.tar.gz", x64));
        assert!(!Wanted::StatsWindows.matches("noctorium-cli-1.0.0-windows-x64.zip", x64));
        assert!(!Wanted::StatsLinux.matches("noctorium-cli-1.0.0-linux-x64.tar.gz", x64));
        assert!(!Wanted::StatsMac.matches("noctorium-1.0.0-macos-x64.zip", x64));
        assert!(
            !Wanted::StatsMac.matches("noctorium-stats-1.0.0-macos-x64.tar.gz", x64),
            "a Mac's Stats is a .zip"
        );
        assert!(
            !Wanted::StatsLinux.matches("noctorium-stats-1.0.0-macos-x64.tar.gz", x64),
            "nor is a Mac's file a Linux one"
        );
        assert!(!Wanted::StatsWindows.matches("noctorium-stats-1.0.0-windows-x64.zip.sha256", x64));
        assert!(
            !Wanted::StatsWindows.matches("noctorium-stats--windows-x64.zip", x64),
            "no version"
        );
        // Its archives say the processor the way the CLI's do.
        let arm = Arch::Aarch64;
        assert!(Wanted::StatsMac.matches("noctorium-stats-1.0.0-macos-arm64.zip", arm));
        assert!(!Wanted::StatsMac.matches("noctorium-stats-1.0.0-macos-arm64.zip", x64));
        assert!(Wanted::StatsLinux.matches("noctorium-stats-1.0.0-linux-arm64.tar.gz", arm));
        assert_eq!(
            Wanted::StatsWindows.pattern(x64),
            "noctorium-stats-<version>-windows-x64.zip"
        );
        assert_eq!(
            Wanted::StatsLinux.pattern(x64),
            "noctorium-stats-<version>-linux-x64.tar.gz"
        );
        assert_eq!(
            Wanted::StatsMac.pattern(arm),
            "noctorium-stats-<version>-macos-arm64.zip"
        );
    }

    /// The Mac's names share their shape with the others' -- `-x64` with Windows, `.tar.gz` with Linux --
    /// and the word for the system is all that tells them apart.
    #[test]
    fn a_mac_file_is_never_taken_for_another_systems_or_the_other_way_round() {
        let x64 = Arch::X86_64;
        assert!(!Wanted::CliLinux.matches("noctorium-cli-1.0.0-macos-x64.tar.gz", x64));
        assert!(!Wanted::CliMac.matches("noctorium-cli-1.0.0-linux-x64.tar.gz", x64));
        assert!(!Wanted::WindowsSetup.matches("Noctorium-1.0.0-macos-x64.dmg", x64));
        assert!(
            !Wanted::MacDiskImage.matches("noctorium-cli-1.0.0-macos-x64.dmg", x64),
            "the terminal player is never the desktop application"
        );
        assert!(!Wanted::MacDiskImage.matches("Noctorium-1.0.0-macos-arm64.dmg", x64));
        assert!(!Wanted::MacDiskImage.matches("Noctorium-1.0.0-macos-x64.dmg.sha256", x64));
        assert!(!Wanted::CliMac.matches("noctorium-cli-1.0.0-macos-x64.tar.gz", Arch::Aarch64));
    }

    #[test]
    fn each_architecture_reads_its_own_word_in_each_format() {
        let arm = Arch::Aarch64;
        assert!(Wanted::DebianPackage.matches("noctorium_1.0.0_arm64.deb", arm));
        assert!(Wanted::RpmPackage.matches("noctorium-1.0.0.aarch64.rpm", arm));
        assert!(Wanted::ArchPackage.matches("noctorium-1.0.0-1-aarch64.pkg.tar.zst", arm));
        assert!(Wanted::AppImage.matches("Noctorium-1.0.0-aarch64.AppImage", arm));
        assert!(Wanted::Flatpak.matches("Noctorium-1.0.0-aarch64.flatpak", arm));
        assert!(Wanted::WindowsSetup.matches("Noctorium-1.0.0-windows-arm64-setup.exe", arm));
        assert!(Wanted::WindowsMsi.matches("Noctorium-1.0.0-windows-arm64.msi", arm));
        assert!(!Wanted::WindowsMsi.matches("Noctorium-1.0.0-windows-arm64.msi", Arch::X86_64));
        assert!(Wanted::CliWindows.matches("noctorium-cli-1.0.0-windows-arm64.zip", arm));
        assert!(Wanted::CliLinux.matches("noctorium-cli-1.0.0-linux-arm64.tar.gz", arm));
        assert!(Wanted::MacDiskImage.matches("Noctorium-1.0.0-macos-arm64.dmg", arm));
        assert!(Wanted::CliMac.matches("noctorium-cli-1.0.0-macos-arm64.tar.gz", arm));

        // And the other way round: an x86-64 machine is not handed an ARM file because the rest of the
        // name fits.
        let x64 = Arch::X86_64;
        assert!(!Wanted::DebianPackage.matches("noctorium_1.0.0_arm64.deb", x64));
        assert!(!Wanted::RpmPackage.matches("noctorium-1.0.0.aarch64.rpm", x64));
        assert!(!Wanted::AppImage.matches("Noctorium-1.0.0-aarch64.AppImage", x64));
        assert!(!Wanted::CliLinux.matches("noctorium-cli-1.0.0-linux-arm64.tar.gz", x64));
    }

    #[test]
    fn architecture_names_are_read_in_every_spelling() {
        assert_eq!(Arch::from_name("x86_64"), Some(Arch::X86_64));
        assert_eq!(Arch::from_name("amd64"), Some(Arch::X86_64));
        assert_eq!(Arch::from_name("x64"), Some(Arch::X86_64));
        assert_eq!(Arch::from_name("aarch64"), Some(Arch::Aarch64));
        assert_eq!(Arch::from_name("arm64"), Some(Arch::Aarch64));
        assert_eq!(Arch::from_name("riscv64"), None);
    }

    /// The desktop's names and the CLI's share a prefix, and neither may answer for the other.
    #[test]
    fn the_desktop_and_the_terminal_player_are_never_confused() {
        let x64 = Arch::X86_64;
        assert!(!Wanted::AppImage.matches("noctorium-cli-1.0.0-x86_64.AppImage", x64));
        assert!(!Wanted::ArchPackage.matches("noctorium-cli-1.0.0-1-x86_64.pkg.tar.zst", x64));
        assert!(!Wanted::RpmPackage.matches("noctorium-cli-1.0.0.x86_64.rpm", x64));
        assert!(!Wanted::CliLinux.matches("noctorium-1.0.0-linux-x64.tar.gz", x64));
    }

    #[test]
    fn files_beside_a_package_are_not_the_package() {
        let x64 = Arch::X86_64;
        assert!(!Wanted::ArchPackage.matches("noctorium-1.0.0-1-x86_64.pkg.tar.zst.sig", x64));
        assert!(!Wanted::AppImage.matches("Noctorium-1.0.0-x86_64.AppImage.zsync", x64));
        assert!(
            !Wanted::DebianPackage.matches("noctorium__amd64.deb", x64),
            "no version"
        );
        assert!(!Wanted::WindowsSetup.matches("Noctorium-1.0.0-windows-x64.msi", x64));
        assert!(!Wanted::WindowsMsi.matches("Noctorium-1.0.0-windows-x64-setup.exe", x64));
        assert!(!Wanted::WindowsMsi.matches("Noctorium-1.0.0-windows-x64.msi.sha256", x64));
        assert!(
            !Wanted::WindowsMsi.matches("noctorium-cli-1.0.0-windows-x64.msi", x64),
            "the terminal player is never the desktop application"
        );
    }

    #[test]
    fn the_patterns_read_the_way_the_release_names_its_files() {
        let x64 = Arch::X86_64;
        assert_eq!(
            Wanted::WindowsMsi.pattern(x64),
            "Noctorium-<version>-windows-x64.msi"
        );
        assert_eq!(
            Wanted::WindowsSetup.pattern(x64),
            "Noctorium-<version>-windows-x64-setup.exe"
        );
        assert_eq!(
            Wanted::DebianPackage.pattern(x64),
            "noctorium_<version>_amd64.deb"
        );
        assert_eq!(
            Wanted::ArchPackage.pattern(x64),
            "noctorium-<version>-1-x86_64.pkg.tar.zst"
        );
        assert_eq!(
            Wanted::AppImage.pattern(x64),
            "Noctorium-<version>-x86_64.AppImage"
        );
        assert_eq!(
            Wanted::CliLinux.pattern(x64),
            "noctorium-cli-<version>-linux-x64.tar.gz"
        );
        assert_eq!(
            Wanted::MacDiskImage.pattern(Arch::Aarch64),
            "Noctorium-<version>-macos-arm64.dmg"
        );
        assert_eq!(
            Wanted::MacDiskImage.pattern(x64),
            "Noctorium-<version>-macos-x64.dmg"
        );
        assert_eq!(
            Wanted::CliMac.pattern(Arch::Aarch64),
            "noctorium-cli-<version>-macos-arm64.tar.gz"
        );
    }

    #[test]
    fn a_release_without_this_platform_says_so_rather_than_installing_the_wrong_thing() {
        let android_only = r#"{"tag_name":"v9","assets":[{"name":"Noctorium-9.apk","browser_download_url":"u","size":1}]}"#;
        let release = Release::from_json(android_only).expect("should parse");
        assert!(release
            .asset_for(Wanted::WindowsMsi, Arch::X86_64)
            .is_none());
        assert!(release
            .asset_for(Wanted::WindowsSetup, Arch::X86_64)
            .is_none());
        assert!(release
            .asset_for(Wanted::DebianPackage, Arch::X86_64)
            .is_none());
        assert!(release.checksums().is_none());
    }

    /// The installer is attached to the same release as the application, so it has to skip itself.
    #[test]
    fn the_installer_never_picks_itself() {
        for name in [
            "Noctorium-Installer-windows-x64.exe",
            "noctorium-installer-cli-windows-x64.exe",
            "noctorium-installer-linux-x64",
            "noctorium-installer-cli-linux-x64",
            "Noctorium-Installer-x86_64.AppImage",
            "Noctorium-Installer-1.0.0-x86_64.AppImage",
            "noctorium-installer-cli-macos",
            // Shaped exactly like what a Mac wants, but for the word in the middle.
            "Noctorium-Installer-1.0.0-macos-arm64.dmg",
            "noctorium-installer-cli-1.0.0-macos-arm64.tar.gz",
        ] {
            for arch in [Arch::X86_64, Arch::Aarch64] {
                for &wanted in EVERY_WANTED {
                    assert!(
                        !wanted.matches(name, arch),
                        "{wanted:?} on {arch:?} matched {name}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_reply_that_is_not_a_release_is_refused() {
        assert!(matches!(
            Release::from_json("not json"),
            Err(Problem::Unreadable(_))
        ));
        assert!(matches!(
            Release::from_json(r#"{"message":"Not Found"}"#),
            Err(Problem::Unreadable(_))
        ));
    }

    #[test]
    fn the_checksum_is_found_by_name_and_nothing_else() {
        let listing = "\
1b6e64b90cdcf2633a69eb5cbca74e1c66b60270fcd57772d0ab205183653d3e  Noctorium-0.4.0-windows-x64-setup.exe
342b82f3ccbeb41e4b2890b0b1df0dae85389f481b4405c3bfb9ed0b5cef8432  Noctorium-0.4.0-windows-x64.msi
";
        assert_eq!(
            published_checksum(listing, "Noctorium-0.4.0-windows-x64-setup.exe").as_deref(),
            Some("1b6e64b90cdcf2633a69eb5cbca74e1c66b60270fcd57772d0ab205183653d3e")
        );
        // The .msi's line must not answer for the .exe, and a file with no line has no checksum.
        assert_eq!(published_checksum(listing, "Noctorium-0.4.0.apk"), None);
    }

    #[test]
    fn a_listing_that_is_not_one_yields_nothing() {
        assert_eq!(published_checksum("", "x"), None);
        assert_eq!(
            published_checksum("garbage  x", "x"),
            None,
            "a hash that is not one is not a hash"
        );
        assert_eq!(
            published_checksum(
                "zzzz64b90cdcf2633a69eb5cbca74e1c66b60270fcd57772d0ab205183653d3e  x",
                "x"
            ),
            None,
            "not every 64-character string is hexadecimal"
        );
    }
}
