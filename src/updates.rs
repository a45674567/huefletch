//! Release metadata is untrusted. Construct links from the expected repository
//! and an accepted semantic version. No package is installed or executed.
use eframe::egui;
use huefletch::{VERSION, storage};
use semver::Version;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Read,
    path::Path,
    sync::mpsc::{self, Receiver, TryRecvError},
    time::Duration,
};
const SITE: &str = "https://github.com/a45674567/huefletch/releases";
const FEED: &str = "https://api.github.com/repos/a45674567/huefletch/releases?per_page=30";
const MAX: u64 = 256 * 1024 * 1024;
fn package() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64" | "x86_64") => Some("Huefletch-Rust-Mac-Universal.zip"),
        ("linux", "x86_64") => Some("Huefletch-Rust-Linux-x64.tar.gz"),
        ("windows", "x86_64") => Some("Huefletch-Rust-Windows-x64.zip"),
        _ => None,
    }
}
#[derive(Debug, Clone)]
struct Release {
    version: Version,
    url: String,
    sha: String,
    size: u64,
}
#[derive(Clone, Copy, PartialEq, Default)]
enum Channel {
    #[default]
    Stable,
    Beta,
    Alpha,
}
impl Channel {
    const ALL: [Self; 3] = [Self::Stable, Self::Beta, Self::Alpha];
    fn label(self) -> &'static str {
        match self {
            Self::Stable => "Stable",
            Self::Beta => "Beta",
            Self::Alpha => "Alpha",
        }
    }
    fn from_version(v: &Version) -> Self {
        match v.pre.as_str().split('.').next() {
            Some("alpha") => Self::Alpha,
            Some("beta" | "rc") => Self::Beta,
            _ => Self::Stable,
        }
    }
    fn accepts(self, v: &Version, prerelease: bool) -> bool {
        if v.pre.is_empty() {
            return !prerelease;
        }
        match v.pre.as_str().split('.').next() {
            Some("alpha") => self == Self::Alpha,
            Some("beta" | "rc") => self != Self::Stable,
            _ => false,
        }
    }
}
fn select(
    data: &[u8],
    name: &str,
    current: &Version,
    channel: Channel,
) -> Result<Option<Release>, String> {
    let items: Vec<serde_json::Value> =
        serde_json::from_slice(data).map_err(|_| "Unexpected GitHub release data")?;
    Ok(items
        .iter()
        .filter_map(|item| {
            if item["draft"].as_bool()? {
                return None;
            }
            let tag = item["tag_name"].as_str()?;
            let version = Version::parse(tag.strip_prefix('v')?).ok()?;
            if !version.build.is_empty()
                || version <= *current
                || !channel.accepts(&version, item["prerelease"].as_bool()?)
                || item["html_url"] != format!("{SITE}/tag/{tag}")
            {
                return None;
            }
            let url = format!("{SITE}/download/{tag}/{name}");
            let asset = item["assets"].as_array()?.iter().find(|a| {
                a["name"] == name && a["state"] == "uploaded" && a["browser_download_url"] == url
            })?;
            let size = asset["size"].as_u64()?;
            let sha = asset["digest"].as_str()?.strip_prefix("sha256:")?;
            if !(1..=MAX).contains(&size)
                || sha.len() != 64
                || !sha.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return None;
            }
            Some(Release {
                version,
                url,
                sha: sha.to_ascii_lowercase(),
                size,
            })
        })
        .max_by(|a, b| a.version.cmp(&b.version)))
}
fn feed() -> Result<Vec<u8>, String> {
    let client: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(15)))
        .build()
        .into();
    let mut response = client
        .get(FEED)
        .header("User-Agent", "Huefletch-Rust")
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("GitHub check failed. {e}"))?;
    if response.status().as_u16() != 200 {
        return Err("Unexpected release response".into());
    }
    response
        .body_mut()
        .with_config()
        .limit(4 * 1024 * 1024)
        .read_to_vec()
        .map_err(|_| "Unable to read release feed".into())
}
impl Release {
    fn verify(&self, path: &Path) -> Result<(), String> {
        let meta = fs::symlink_metadata(path).map_err(|_| "Choose a downloaded archive")?;
        if !meta.is_file() || meta.len() != self.size {
            return Err("Archive type or size differs from the release.".into());
        }
        let mut f = fs::File::open(path)
            .map_err(|_| "Cannot read this archive")?
            .take(self.size + 1);
        let mut hash = Sha256::new();
        let mut bytes = [0; 65536];
        loop {
            let n = f.read(&mut bytes).map_err(|_| "Read failed")?;
            if n == 0 {
                break;
            }
            hash.update(&bytes[..n]);
        }
        if format!("{:x}", hash.finalize()) != self.sha {
            return Err("Checksum mismatch. Discard the downloaded file.".into());
        }
        Ok(())
    }
}
enum Reply {
    Feed(Option<Release>),
    Verified,
}
#[derive(Default)]
pub struct Updates {
    channel: Channel,
    auto: bool,
    pending: Option<Receiver<Result<Reply, String>>>,
    release: Option<Release>,
    detail: String,
    path: String,
}
impl Updates {
    pub fn new(offline: bool) -> Self {
        let auto = !offline
            && storage::home()
                .ok()
                .and_then(|p| fs::read_to_string(p.join("update-check")).ok())
                .as_deref()
                == Some("on");
        let channel = storage::home()
            .ok()
            .and_then(|p| fs::read_to_string(p.join("update-channel")).ok())
            .and_then(|text| Channel::ALL.into_iter().find(|c| c.label() == text))
            .unwrap_or_else(|| {
                Channel::from_version(&Version::parse(VERSION).expect("Cargo package version"))
            });
        let mut state = Self {
            channel,
            auto,
            ..Default::default()
        };
        if auto {
            state.check()
        }
        state
    }
    fn background(&mut self, run: impl FnOnce() -> Result<Reply, String> + Send + 'static) {
        if self.pending.is_some() {
            return;
        }
        let (tx, rx) = mpsc::sync_channel(1);
        match std::thread::Builder::new()
            .name("release-check".into())
            .spawn(move || {
                let _ = tx.send(run());
            }) {
            Ok(_) => {
                self.pending = Some(rx);
                self.detail = "Checking…".into();
            }
            Err(e) => self.detail = e.to_string(),
        }
    }
    fn check(&mut self) {
        self.release = None;
        let channel = self.channel;
        self.background(move || {
            let name = package().ok_or("No package available for this architecture")?;
            select(
                &feed()?,
                name,
                &Version::parse(VERSION).map_err(|_| "Unknown build")?,
                channel,
            )
            .map(Reply::Feed)
        })
    }
    pub fn poll(&mut self) -> Option<String> {
        let value = self.pending.as_ref()?.try_recv();
        let mut notice = None;
        self.detail = match value {
            Ok(Ok(Reply::Feed(Some(r)))) => {
                let text = format!(
                    "Huefletch {} available. Open Settings to download.",
                    r.version
                );
                self.release = Some(r);
                notice = Some(text.clone());
                text
            }
            Ok(Ok(Reply::Feed(None))) => {
                "No newer compatible build found in recent releases.".into()
            }
            Ok(Ok(Reply::Verified)) => "Verified. The archive matches the GitHub release.".into(),
            Ok(Err(e)) => e,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => "Update check stopped".into(),
        };
        self.pending = None;
        notice
    }
    pub fn show(&mut self, ui: &mut egui::Ui) {
        ui.strong(format!("Updates   ·   {VERSION}"));
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(self.pending.is_none(), egui::Button::new("Check now"))
                .clicked()
            {
                self.check()
            }
            ui.hyperlink_to("All releases", SITE);
            if ui
                .checkbox(&mut self.auto, "Check GitHub at startup")
                .changed()
                && let Err(e) = storage::home().and_then(|dir| {
                    storage::atomic(
                        &dir.join("update-check"),
                        if self.auto { b"on" } else { b"off" },
                        true,
                    )
                })
            {
                self.auto = !self.auto;
                self.detail = e.to_string();
            }
        });
        ui.add_enabled_ui(self.pending.is_none(), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Update channel");
                for ch in Channel::ALL {
                    if ui
                        .selectable_label(ch == self.channel, ch.label())
                        .clicked()
                        && ch != self.channel
                    {
                        match storage::home().and_then(|dir| {
                            storage::atomic(
                                &dir.join("update-channel"),
                                ch.label().as_bytes(),
                                true,
                            )
                        }) {
                            Ok(()) => {
                                self.channel = ch;
                                self.release = None;
                                self.detail =
                                    "Channel changed. Check again for newer versions.".into();
                                self.path.clear();
                            }
                            Err(e) => self.detail = e.to_string(),
                        }
                    }
                }
            });
        });
        ui.weak("Beta includes release candidates. Alpha includes all channels. Installation is manual.");
        ui.label(&self.detail);
        if let Some(r) = self.release.clone() {
            ui.hyperlink_to(format!("Download {}", r.version), &r.url);
            ui.add(
                egui::TextEdit::singleline(&mut self.path)
                    .hint_text("Full path to the downloaded archive")
                    .desired_width(f32::INFINITY),
            );
            if ui
                .add_enabled(self.pending.is_none(), egui::Button::new("Verify download"))
                .clicked()
            {
                let path = self.path.trim().trim_matches('"').to_owned();
                self.background(move || r.verify(Path::new(&path)).map(|()| Reply::Verified))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn offer(tag: &str) -> serde_json::Value {
        json!({"tag_name":tag,"html_url":format!("{SITE}/tag/{tag}"),"draft":false,"prerelease":true,
               "assets":[{"name":"package.zip","size":4,"digest":format!("sha256:{:x}",Sha256::digest(b"good")),"state":"uploaded","browser_download_url":format!("{SITE}/download/{tag}/package.zip")}]})
    }
    fn choose(items: Vec<serde_json::Value>) -> Option<Release> {
        select(
            &serde_json::to_vec(&items).unwrap(),
            "package.zip",
            &Version::parse("0.10.0-alpha.9").unwrap(),
            Channel::Alpha,
        )
        .unwrap()
    }
    #[test]
    fn selectable_release_channels_only_offer_matching_upgrades() {
        let mut stable = offer("v1.0.0");
        stable["prerelease"] = json!(false);
        let feed = serde_json::to_vec(&[
            stable,
            offer("v1.1.0-beta.1"),
            offer("v1.1.0-rc.1"),
            offer("v1.2.0-alpha.3"),
            offer("v2.0.0-unknown"),
        ])
        .unwrap();
        for (ch, expected) in [
            (Channel::Stable, "1.0.0"),
            (Channel::Beta, "1.1.0-rc.1"),
            (Channel::Alpha, "1.2.0-alpha.3"),
        ] {
            let result = select(&feed, "package.zip", &Version::new(0, 10, 0), ch)
                .unwrap()
                .unwrap();
            assert_eq!(result.version.to_string(), expected);
            assert_eq!(Channel::from_version(&result.version).label(), ch.label());
            assert!(
                select(&feed, "package.zip", &result.version, ch)
                    .unwrap()
                    .is_none()
            );
        }
    }
    #[test]
    fn numeric_order_and_trusted_links_only() {
        let next = offer("v0.10.0-alpha.10");
        assert_eq!(
            choose(vec![next.clone(), offer("v0.10.0-alpha.8")])
                .unwrap()
                .version
                .to_string(),
            "0.10.0-alpha.10"
        );
        for key in ["digest", "name", "size", "state", "browser_download_url"] {
            let mut bad = next.clone();
            bad["assets"][0][key] = json!("https://example.org/");
            assert!(choose(vec![bad]).is_none())
        }
        let mut draft = next;
        draft["draft"] = json!(true);
        assert!(choose(vec![draft, offer("v1.2.3/../../bad")]).is_none());
    }
    #[test]
    fn verify_complete_archive_only() {
        let file = tempfile::NamedTempFile::new().unwrap();
        let r = choose(vec![offer("v0.10.0-alpha.11")]).unwrap();
        for (content, valid) in [("good", true), ("fail", false), ("goodbye", false)] {
            fs::write(file.path(), content).unwrap();
            assert_eq!(r.verify(file.path()).is_ok(), valid)
        }
    }
    #[test]
    fn opt_in_public_feed_smoke() {
        let bytes = if std::env::var_os("HUEFLETCH_TEST_RELEASE_FEED").is_some() {
            feed().unwrap()
        } else {
            let mut release = offer("v0.10.0-alpha.9");
            let assets =
                ["Mac-Universal.zip", "Windows-x64.zip", "Linux-x64.tar.gz"].map(|platform| {
                    let mut asset = release["assets"][0].clone();
                    let name = format!("Huefletch-Rust-{platform}");
                    asset["browser_download_url"] =
                        json!(format!("{SITE}/download/v0.10.0-alpha.9/{name}"));
                    asset["name"] = json!(name);
                    asset
                });
            release["assets"] = json!(assets);
            serde_json::to_vec(&[release]).unwrap()
        };
        for platform in ["Mac-Universal.zip", "Windows-x64.zip", "Linux-x64.tar.gz"] {
            let r = select(
                &bytes,
                &format!("Huefletch-Rust-{platform}"),
                &Version::parse("0.10.0-alpha.8").unwrap(),
                Channel::Alpha,
            )
            .unwrap()
            .unwrap();
            assert!(r.version >= Version::parse("0.10.0-alpha.9").unwrap());
        }
    }
}
