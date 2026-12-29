//! Optional Lightroom host resource. A desktop build never reads SDK source.
//! Verify the precise bytes that will be installed, including the metadata.
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    sync::LazyLock,
};

pub static MANIFEST: LazyLock<BTreeMap<&'static str, &'static str>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../Shared/adapter.json")).expect("SDK file manifest")
});
const LIMIT: u64 = 512 * 1024;
pub fn location(exe: &Path) -> io::Result<PathBuf> {
    let parent = exe
        .parent()
        .ok_or_else(|| io::Error::other("Missing application folder"))?;
    let dir = if parent.ends_with("Contents/MacOS") {
        parent.with_file_name("Resources")
    } else {
        parent.to_owned()
    };
    Ok(dir.join("LightroomAdapter"))
}
fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "Missing or damaged Lightroom adapter. Restore the complete Mac or Windows package.",
    )
}
pub fn verified(dir: &Path) -> io::Result<BTreeMap<String, Vec<u8>>> {
    load(dir, &MANIFEST)
}
fn load(dir: &Path, manifest: &BTreeMap<&str, &str>) -> io::Result<BTreeMap<String, Vec<u8>>> {
    if !fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir()) {
        return Err(invalid());
    }
    let mut files = BTreeMap::new();
    for (name, digest) in manifest {
        let path = dir.join(name);
        if !fs::symlink_metadata(&path).is_ok_and(|m| m.is_file() && m.len() <= LIMIT) {
            return Err(invalid());
        }
        let mut bytes = Vec::new();
        fs::File::open(path)?
            .take(LIMIT + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() > LIMIT as usize || format!("{:x}", Sha256::digest(&bytes)) != *digest {
            return Err(invalid());
        }
        files.insert(name.to_string(), bytes);
    }
    // Directory contents outside the manifest are never installed.
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resolves_both_resource_layouts() {
        assert_eq!(
            location(Path::new("A.app/Contents/MacOS/huefletch")).unwrap(),
            Path::new("A.app/Contents/Resources/LightroomAdapter")
        );
        assert_eq!(
            location(Path::new("folder/Huefletch.exe")).unwrap(),
            Path::new("folder/LightroomAdapter")
        );
        assert_eq!(MANIFEST.len(), 17);
    }
    #[test]
    fn adapter_rejects_modified_or_missing_files_and_ignores_extras() {
        let tmp = tempfile::tempdir().unwrap();
        let hash = format!("{:x}", Sha256::digest(b"original"));
        let expected = BTreeMap::from([("Init.lua", hash.as_str())]);
        let p = tmp.path().join("Init.lua");
        assert!(load(tmp.path(), &expected).is_err());
        fs::write(&p, b"original").unwrap();
        fs::write(tmp.path().join("other.lua"), b"ignored").unwrap();
        let files = load(tmp.path(), &expected).unwrap();
        fs::write(&p, b"modified").unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files["Init.lua"], b"original");
        assert!(load(tmp.path(), &expected).is_err());
    }
}
