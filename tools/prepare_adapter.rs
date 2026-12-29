//! Packaging-only tool. Reads a separate checkout of the protocol 5 adapter.
//! Never downloads, executes or installs host code.
use huefletch::adapter::{MANIFEST, verified};
use std::{env, fs, io, path::Path};
fn prepare(source: &Path, out: &Path) -> io::Result<()> {
    if out.try_exists()? {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "Choose an unused output directory",
        ));
    }
    let tmp = tempfile::tempdir_in(
        out.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new(".")),
    )?;
    for &name in MANIFEST.keys() {
        let mut body = fs::read_to_string(source.join(name))?.replace("\r\n", "\n");
        let format_error = || io::Error::other(format!("Incompatible SDK file {name}"));
        // Classic loads a single bridge. Leave launching and menu registration
        // out of the adapter. Only the Windows data location helper is used.
        match name {
            "Init.lua" => {
                body = body
                    .split_inclusive('\n')
                    .filter(|line| {
                        !line.contains("launchWithLightroom") && !line.contains("Huefletch follows")
                    })
                    .collect()
            }
            "Info.lua" => {
                body.truncate(
                    body.find("    LrExportMenuItems")
                        .ok_or_else(format_error)?,
                );
                body.push_str("}\n");
            }
            "OpenApp.lua" => {
                let end = body
                    .find("    return folders\nend")
                    .ok_or_else(format_error)?;
                let footer = body
                    .lines()
                    .rev()
                    .find(|l| l.starts_with("return OpenApp"))
                    .ok_or_else(format_error)?;
                let lines = body[..end + "    return folders\nend".len()]
                    .lines()
                    .filter(|l| {
                        !l.starts_with("--")
                            && !l.is_empty()
                            && !l.starts_with("local Lr")
                            && !l.contains("linkFileName")
                    });
                body = lines.chain([footer, ""]).collect::<Vec<_>>().join("\n");
            }
            _ => {}
        }
        fs::write(tmp.path().join(name), body)?;
    }
    verified(tmp.path())?;
    fs::rename(tmp.path(), out)?;
    println!(
        "Verified {} adapter files in {}",
        MANIFEST.len(),
        out.display()
    );
    Ok(())
}
fn main() -> io::Result<()> {
    let args = env::args_os().skip(1).collect::<Vec<_>>();
    match args.as_slice() {
        [src, out] => prepare(Path::new(src), Path::new(out)),
        [dir] => {
            let files = verified(Path::new(dir))?;
            println!("Verified {} files", files.len());
            Ok(())
        }
        _ => Err(io::Error::other(
            "Usage: prepare-adapter [INPUT.lrplugin] OUTPUT",
        )),
    }
}
