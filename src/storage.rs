use crate::controls::{PRESET_FIELDS, Profile};
use directories::BaseDirs;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

fn invalid(s: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, s)
}
pub fn home() -> io::Result<PathBuf> {
    let base = BaseDirs::new().ok_or_else(|| invalid("No home directory"))?;
    Ok(base.config_dir().join(if cfg!(target_os = "linux") {
        "huefletch"
    } else {
        "Huefletch"
    }))
}
pub fn exports() -> io::Result<PathBuf> {
    Ok(home()?.join("Exports"))
}
// The live profile and the one-step rollback are committed by one rename.
// Export and named snapshots serialize Profile alone, never its history.
fn local() -> io::Result<PathBuf> {
    Ok(home()?.join("rust-profile.json"))
}
pub fn profile() -> io::Result<Profile> {
    load_profile(&local()?)
}
pub fn load_profile(file: &Path) -> io::Result<Profile> {
    Ok(read_local(file)?.0)
}
pub fn previous() -> io::Result<Option<Profile>> {
    let path = local()?;
    if !path.try_exists()? {
        return Ok(None);
    }
    Ok(read_local(&path)?.1)
}
fn read_local(file: &Path) -> io::Result<(Profile, Option<Profile>)> {
    decode_profile(&profile_bytes(file)?)
}
fn profile_bytes(file: &Path) -> io::Result<Vec<u8>> {
    use std::io::Read;
    let meta = fs::symlink_metadata(file)?;
    if !meta.is_file() {
        return Err(invalid("Expected a regular profile file"));
    }
    let mut bytes = Vec::new();
    fs::File::open(file)?
        .take(512 * 1024 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > 512 * 1024 {
        return Err(invalid("Profile too large"));
    }
    Ok(bytes)
}
fn decode_profile(bytes: &[u8]) -> io::Result<(Profile, Option<Profile>)> {
    let mut value: serde_json::Value = serde_json::from_slice(bytes)?;
    let previous: Option<Profile> = value
        .as_object_mut()
        .and_then(|v| v.remove("previous_setup"))
        .map(serde_json::from_value)
        .transpose()?;
    let p: Profile = serde_json::from_value(value)?;
    if !p.valid() || previous.as_ref().is_some_and(|p| !p.valid()) {
        return Err(invalid("Invalid profile or duplicate shortcut"));
    }
    Ok((p, previous))
}
fn write_local(path: &Path, p: &Profile, previous: Option<&Profile>) -> io::Result<()> {
    if !p.valid() || previous.is_some_and(|p| !p.valid()) {
        return Err(invalid("Invalid profile"));
    }
    let mut value = serde_json::to_value(p)?;
    if let Some(old) = previous {
        value["previous_setup"] = serde_json::to_value(old)?
    }
    let bytes = serde_json::to_vec_pretty(&value)?;
    if bytes.len() > 512 * 1024 {
        return Err(invalid("Profile too large"));
    }
    // Keep the most recent distinct, validated on-disk profile, including
    // its one-step setup history. Never rotate a damaged file into the backup.
    let backup = path.with_file_name("rust-profile.previous.json");
    match profile_bytes(path) {
        Ok(old) => {
            decode_profile(&old)?;
            if old != bytes {
                atomic(&backup, &old, true)?;
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            if !backup.try_exists()? {
                atomic(&backup, &bytes, false)?
            }
        }
        Err(e) => return Err(e),
    }
    atomic(path, &bytes, true)
}
pub fn previous_save() -> io::Result<Profile> {
    load_profile(&home()?.join("rust-profile.previous.json"))
}
/// Explicit safe-mode recovery. Preserve the current file byte for byte
/// before installing the verified backup, even if the old JSON is broken.
pub fn recover_profile() -> io::Result<PathBuf> {
    recover_at(&local()?)
}
fn recover_at(path: &Path) -> io::Result<PathBuf> {
    let replacement = profile_bytes(&path.with_file_name("rust-profile.previous.json"))?;
    decode_profile(&replacement)?;
    let current = profile_bytes(path)?;
    let archive = path.with_file_name(format!("rust-profile-recovery-{}.json", random_hex::<8>()?));
    atomic(&archive, &current, false)?;
    atomic(path, &replacement, true)?;
    Ok(archive)
}
#[test]
fn recovery_preserves_corrupt_input_and_never_promotes_invalid_json() {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path().join("rust-profile.json");
    let a = Profile::default();
    let b = Profile {
        light: true,
        ..a.clone()
    };
    write_local(&p, &a, None).unwrap();
    write_local(&p, &b, None).unwrap();
    write_local(&p, &b, None).unwrap();
    fs::write(&p, b"partial").unwrap();
    assert!(write_local(&p, &b, None).is_err());
    let saved = recover_at(&p).unwrap();
    assert_eq!(fs::read(saved).unwrap(), b"partial");
    assert!(!load_profile(&p).unwrap().light);
    fs::write(tmp.path().join("rust-profile.previous.json"), b"invalid").unwrap();
    assert!(recover_at(&p).is_err());
    assert!(!load_profile(&p).unwrap().light);
}
pub fn switch(current: &Profile, next: &Profile) -> io::Result<()> {
    write_local(&local()?, next, Some(current))
}
pub fn save(p: &Profile) -> io::Result<()> {
    write_local(&local()?, p, previous()?.as_ref())
}

#[test]
fn atomic_setup_switch_preserves_one_rollback_without_nesting() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("profile.json");
    let mut a = Profile::default();
    a.view.toggle(1);
    let mut b = Profile::default();
    b.view.index = 5;
    b.view.color = 4;
    write_local(&path, &b, Some(&a)).unwrap();
    let (current, old) = read_local(&path).unwrap();
    assert_eq!(current.view.color, 4);
    let old = old.unwrap();
    assert!(old.view.detached(1));
    write_local(&path, &old, Some(&current)).unwrap();
    let saved = fs::read(&path).unwrap();
    assert_eq!(
        String::from_utf8_lossy(&saved)
            .matches("previous_setup")
            .count(),
        1
    );
    a.view.index = usize::MAX;
    assert!(write_local(&path, &a, Some(&b)).is_err());
    assert_eq!(saved, fs::read(&path).unwrap());
}
pub fn atomic(path: &Path, bytes: &[u8], replace: bool) -> io::Result<()> {
    let dir = path.parent().ok_or_else(|| invalid("Missing directory"))?;
    fs::create_dir_all(dir)?;
    let mut f = tempfile::NamedTempFile::new_in(dir)?;
    f.write_all(bytes)?;
    f.as_file().sync_all()?;
    if replace {
        f.persist(path)?;
    } else {
        f.persist_noclobber(path)?;
    }
    Ok(())
}
fn random_hex<const N: usize>() -> io::Result<String> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|_| invalid("System random source unavailable"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}
pub fn token() -> io::Result<String> {
    token_at(&home()?.join("bridge-token"), !cfg!(target_os = "linux"))
}
pub fn session_token(path: &Path) -> io::Result<String> {
    if !path.is_absolute() {
        return Err(invalid("Use the full token file path"));
    }
    token_at(path, false)
}
pub fn installed_adapter() -> io::Result<()> {
    crate::adapter::verified(&modules()?.join("Huefletch.lrplugin")).map(|_| ())
}
fn token_at(file: &Path, create: bool) -> io::Result<String> {
    if !file.try_exists()? && create {
        let secret = random_hex::<32>()?;
        if let Err(e) = atomic(file, secret.as_bytes(), false)
            && e.kind() != io::ErrorKind::AlreadyExists
        {
            return Err(e);
        }
    }
    let meta = fs::symlink_metadata(file)?;
    if !meta.is_file() || meta.len() > 256 {
        return Err(invalid("Invalid token file"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o077 != 0 {
            return Err(invalid("Bridge token must be private (0600)"));
        }
    }
    let s = fs::read_to_string(file)?.trim().to_ascii_lowercase();
    if s.len() != 64 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(invalid("Invalid bridge token"));
    }
    Ok(s)
}

pub fn xmp(name: &str, values: &BTreeMap<String, f64>) -> io::Result<String> {
    let name = name.trim();
    if name.is_empty()
        || name.chars().count() > 80
        || name
            .chars()
            .any(|c| c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}'))
        || values.is_empty()
    {
        return Err(invalid(
            "Enter a preset name and select at least one adjustment",
        ));
    }
    let id = random_hex::<16>()?.to_ascii_uppercase();
    let mut attrs = String::new();
    for (key, &v) in values {
        let exposure = key == "Exposure";
        if !PRESET_FIELDS.contains(&key.as_str())
            || !v.is_finite()
            || if exposure {
                v.abs() > 5.
            } else {
                v.abs() > 100. || v.fract() != 0.
            }
        {
            return Err(invalid("Invalid preset adjustment"));
        }
        let suffix = match key.as_str() {
            "Texture" | "Dehaze" | "Vibrance" | "Saturation" => "",
            _ => "2012",
        };
        let value = if exposure {
            format!("{v:+.2}")
        } else {
            format!("{v:+.0}")
        };
        attrs += &format!(" crs:{key}{suffix}=\"{value}\"");
    }
    let label = name
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    Ok(format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
<rdf:Description rdf:about="" xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/" crs:PresetType="Normal" crs:UUID="{id}" crs:Version="15.0" crs:ProcessVersion="11.0" crs:HasSettings="True" crs:SupportsColor="True" crs:SupportsMonochrome="True"{attrs}>
<crs:Name><rdf:Alt><rdf:li xml:lang="x-default">{label}</rdf:li></rdf:Alt></crs:Name>
<crs:Group><rdf:Alt><rdf:li xml:lang="x-default">Huefletch</rdf:li></rdf:Alt></crs:Group>
</rdf:Description></rdf:RDF></x:xmpmeta>"#
    ))
}
pub fn export(ext: &str, body: &[u8]) -> io::Result<PathBuf> {
    if !matches!(ext, "xmp" | "json") {
        return Err(invalid("Invalid export type"));
    }
    let path = exports()?.join(format!("Huefletch-{}.{}", random_hex::<6>()?, ext));
    atomic(&path, body, false)?;
    Ok(path)
}
pub fn modules() -> io::Result<PathBuf> {
    if cfg!(target_os = "linux") {
        return Err(invalid("Install on the Lightroom host"));
    }
    Ok(home()?
        .parent()
        .ok_or_else(|| invalid("Missing application data folder"))?
        .join("Adobe/Lightroom/Modules"))
}
const PREFIX: &str = "Huefletch.lrplugin.backup-rust-";

#[derive(Clone, Debug)]
pub struct Backup {
    pub name: String,
    pub version: String,
    hash: [u8; 32],
}

fn inspect_backup(backups: &Path, name: &str) -> io::Result<(Backup, BTreeMap<String, Vec<u8>>)> {
    let suffix = name
        .strip_prefix(PREFIX)
        .ok_or_else(|| invalid("Unexpected backup name"))?;
    if suffix.len() != 24 || !suffix.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(invalid("Unexpected backup name"));
    }
    let source = backups.join(name);
    for folder in [backups, source.as_path()] {
        if !fs::symlink_metadata(folder)?.is_dir() {
            return Err(invalid("Linked backup folder"));
        }
    }
    let mut files = BTreeMap::new();
    for entry in fs::read_dir(&source)? {
        let entry = entry?;
        let filename = entry
            .file_name()
            .into_string()
            .map_err(|_| invalid("Check the backup filenames"))?;
        if !filename.ends_with(".lua") {
            continue;
        }
        if files.len() >= 64
            || !filename
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
            || !entry.file_type()?.is_file()
            || entry.metadata()?.len() > 512 * 1024
        {
            return Err(invalid("Unrecognized plug-in file"));
        }
        files.insert(filename, fs::read(entry.path())?);
    }
    for required in [
        "Init.lua",
        "Info.lua",
        "Shutdown.lua",
        "SocketBridge.lua",
        "Develop.lua",
        "Commands.lua",
    ] {
        if files.get(required).is_none_or(Vec::is_empty) {
            return Err(invalid("Incomplete Huefletch backup"));
        }
    }
    let info =
        std::str::from_utf8(&files["Info.lua"]).map_err(|_| invalid("Invalid plug-in metadata"))?;
    if !info.contains(r#"LrToolkitIdentifier = "org.huefletch.classic.lightroom""#) {
        return Err(invalid("Unknown plug-in identifier"));
    }
    let version = info
        .split_once("display = \"")
        .and_then(|(_, r)| r.split_once('"'))
        .map_or("Unknown version", |(v, _)| v)
        .chars()
        .filter(|c| !c.is_control())
        .take(48)
        .collect();
    let mut hash = Sha256::new();
    for (key, data) in &files {
        hash.update(Sha256::digest(key));
        hash.update(Sha256::digest(data));
    }
    Ok((
        Backup {
            name: name.to_owned(),
            version,
            hash: hash.finalize().into(),
        },
        files,
    ))
}

pub fn backups() -> io::Result<Vec<Backup>> {
    let dir = home()?.join("plugin-backups");
    if !dir.try_exists()? {
        return Ok(vec![]);
    }
    let mut result = Vec::new();
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        if let Some(name) = entry.file_name().to_str()
            && let Ok((backup, _)) = inspect_backup(&dir, name)
        {
            result.push((entry.metadata()?.modified()?, backup));
        }
    }
    result.sort_by_key(|item| std::cmp::Reverse(item.0));
    Ok(result.into_iter().map(|(_, b)| b).collect())
}

pub fn restore(
    backup: &Backup,
    closed: impl Fn() -> io::Result<()>,
) -> io::Result<Option<PathBuf>> {
    closed()?;
    restore_at(&modules()?, &home()?.join("plugin-backups"), backup, closed)
}
fn restore_at(
    dir: &Path,
    backups: &Path,
    backup: &Backup,
    check: impl FnOnce() -> io::Result<()>,
) -> io::Result<Option<PathBuf>> {
    let (snapshot, files) = inspect_backup(backups, &backup.name)?;
    if snapshot.hash != backup.hash {
        return Err(invalid(
            "Backup changed since inspection. Check it before refreshing.",
        ));
    }
    stage_files(
        dir,
        backups,
        check,
        files.iter().map(|(k, v)| (k.as_str(), v.as_slice())),
    )
}

pub fn install(source: &Path, closed: impl Fn() -> io::Result<()>) -> io::Result<Option<PathBuf>> {
    closed()?;
    let files = crate::adapter::verified(source)?;
    stage_files(
        &modules()?,
        &home()?.join("plugin-backups"),
        closed,
        files.iter().map(|(n, body)| (n.as_str(), body.as_slice())),
    )
}
#[cfg(test)]
fn stage(
    dir: &Path,
    backups: &Path,
    check: impl FnOnce() -> io::Result<()>,
) -> io::Result<Option<PathBuf>> {
    let info = format!(
        "LrToolkitIdentifier = \"org.huefletch.classic.lightroom\"\ndisplay = \"{}\"",
        crate::PLUGIN_VERSION
    );
    let entries = crate::adapter::MANIFEST.keys().map(|&name| {
        let bytes = if name == "Info.lua" {
            info.as_bytes()
        } else {
            name.as_bytes()
        };
        (name, bytes)
    });
    stage_files(dir, backups, check, entries)
}
fn stage_files<'a>(
    dir: &Path,
    backups: &Path,
    check: impl FnOnce() -> io::Result<()>,
    files: impl Iterator<Item = (&'a str, &'a [u8])>,
) -> io::Result<Option<PathBuf>> {
    fs::create_dir_all(dir)?;
    let dest = dir.join("Huefletch.lrplugin");
    let tmp = tempfile::Builder::new()
        .prefix(".huefletch-stage-")
        .tempdir_in(dir)?;
    for (name, bytes) in files {
        let file = tmp.path().join(name);
        atomic(&file, bytes, false)?;
        if Sha256::digest(fs::read(file)?) != Sha256::digest(bytes) {
            return Err(invalid("Staged plug-in differs from bundle"));
        }
    }
    let old = match fs::symlink_metadata(&dest) {
        Ok(meta) if meta.is_dir() => {
            fs::create_dir_all(backups)?;
            if !fs::symlink_metadata(backups)?.is_dir() {
                return Err(invalid("Linked backup directory"));
            }
            Some(backups.join(format!("{PREFIX}{}", random_hex::<12>()?)))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        _ => {
            return Err(invalid(
                "Refusing to overwrite a linked or unrecognized plug-in path",
            ));
        }
    };
    check()?;
    if let Some(path) = &old {
        fs::rename(&dest, path)?;
    }
    if let Err(e) = fs::rename(tmp.path(), &dest) {
        if let Some(path) = &old
            && fs::rename(path, &dest).is_err()
        {
            return Err(io::Error::other(format!(
                "Restore the saved copy at {}",
                path.display()
            )));
        }
        return Err(e);
    }
    let _ = tmp.keep();
    Ok(old)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn token_is_private_and_retained() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("bridge-token");
        assert!(token_at(&f, false).is_err());
        let a = token_at(&f, true).unwrap();
        assert_eq!(a.len(), 64);
        assert_eq!(token_at(&f, true).unwrap(), a);
        fs::write(&f, b"invalid").unwrap();
        assert!(token_at(&f, true).is_err());
        assert_eq!(fs::read(&f).unwrap(), b"invalid");
    }
    #[test]
    fn xmp_does_not_overwrite() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("a.xmp");
        let values = BTreeMap::from([("Exposure".into(), 0.5), ("Contrast".into(), 0.)]);
        let body = xmp("Sky & <Sea>", &values).unwrap();
        assert!(
            body.contains("Sky &amp; &lt;Sea&gt;")
                && body.contains("Exposure2012=\"+0.50\"")
                && body.contains("Contrast2012=\"+0\"")
        );
        assert!(!body.contains("Shadows2012"));
        atomic(&p, body.as_bytes(), false).unwrap();
        assert!(atomic(&p, b"lost", false).is_err());
        assert_eq!(fs::read_to_string(p).unwrap(), body);
        assert!(xmp("X", &BTreeMap::from([("Exposure".into(), f64::NAN)])).is_err());
    }
    #[test]
    fn rollback_checks_backup_and_keeps_both_copies() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Modules");
        let backups = tmp.path().join("backups");
        let entry = dir.join("Huefletch.lrplugin/Init.lua");
        stage(&dir, &backups, || Ok(())).unwrap();
        fs::write(&entry, b"-- previous version").unwrap();
        let old = stage(&dir, &backups, || Ok(())).unwrap().unwrap();
        let original = fs::read(&entry).unwrap();
        let name = old.file_name().unwrap().to_str().unwrap();
        let (b, _) = inspect_backup(&backups, name).unwrap();
        assert!(inspect_backup(&backups, "../another").is_err());
        assert!(restore_at(&dir, &backups, &b, || Err(invalid("open"))).is_err());
        assert_eq!(fs::read(&entry).unwrap(), original);
        let saved = restore_at(&dir, &backups, &b, || Ok(())).unwrap().unwrap();
        assert_eq!(fs::read(&entry).unwrap(), b"-- previous version");
        assert_eq!(fs::read(saved.join("Init.lua")).unwrap(), original);
        assert!(old.exists());
        fs::write(old.join("Init.lua"), b"-- altered").unwrap();
        assert!(restore_at(&dir, &backups, &b, || Ok(())).is_err());
        fs::write(old.join("Info.lua"), b"-- unrelated").unwrap();
        assert!(inspect_backup(&backups, name).is_err());
        assert_eq!(fs::read(&entry).unwrap(), b"-- previous version");
    }
    #[test]
    fn install_preserves_previous_files_and_rechecks_host() {
        let tmp = tempfile::tempdir().unwrap();
        let modules = tmp.path().join("Modules");
        let backups = tmp.path().join("backups");
        let dest = modules.join("Huefletch.lrplugin");
        assert!(stage(&modules, &backups, || Ok(())).unwrap().is_none());
        fs::write(dest.join("custom"), b"keep").unwrap();
        assert!(stage(&modules, &backups, || Err(invalid("open"))).is_err());
        assert!(dest.join("custom").exists());
        let old = stage(&modules, &backups, || Ok(())).unwrap().unwrap();
        assert!(old.join("custom").exists());
        assert!(!dest.join("custom").exists());
        assert!(
            fs::read_to_string(dest.join("Info.lua"))
                .unwrap()
                .contains(crate::PLUGIN_VERSION)
        );
    }
}
