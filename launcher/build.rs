use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let out = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let icon = root.join("assets/xeis.ico");
    let rc = out.join("xeis.rc");
    let res = out.join("xeis.res");

    println!("cargo:rerun-if-changed=assets/xeis.ico");
    println!("cargo:rerun-if-changed=build.rs");

    let icon_path = icon.display().to_string().replace('\\', "\\\\");
    let version = env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION");
    let mut parts: Vec<u32> = version
        .split('.')
        .map(|part| part.parse().unwrap_or(0))
        .collect();
    parts.resize(4, 0);
    let numeric = format!("{},{},{},{}", parts[0], parts[1], parts[2], parts[3]);
    let resource = format!(
        "1 ICON \"{icon_path}\"\n\
         1 VERSIONINFO\n\
         FILEVERSION {numeric}\n\
         PRODUCTVERSION {numeric}\n\
         FILEFLAGSMASK 0x3fL\n\
         FILEFLAGS 0x0L\n\
         FILEOS 0x40004L\n\
         FILETYPE 0x1L\n\
         FILESUBTYPE 0x0L\n\
         BEGIN\n\
           BLOCK \"StringFileInfo\"\n\
           BEGIN\n\
             BLOCK \"040904b0\"\n\
             BEGIN\n\
               VALUE \"CompanyName\", \"Xeis Port contributors\\0\"\n\
               VALUE \"FileDescription\", \"Xeis Port Launcher\\0\"\n\
               VALUE \"FileVersion\", \"{version}\\0\"\n\
               VALUE \"InternalName\", \"xeis-port-launcher\\0\"\n\
               VALUE \"LegalCopyright\", \"GPL-3.0-or-later; see LICENSE\\0\"\n\
               VALUE \"OriginalFilename\", \"XeisPortLauncher.exe\\0\"\n\
               VALUE \"ProductName\", \"Xeis Port\\0\"\n\
               VALUE \"ProductVersion\", \"{version}\\0\"\n\
             END\n\
           END\n\
           BLOCK \"VarFileInfo\"\n\
           BEGIN\n\
             VALUE \"Translation\", 0x0409, 1200\n\
           END\n\
         END\n"
    );
    std::fs::write(&rc, resource).expect("write resource script");

    let commands: [(&str, &[&str]); 2] = [
        ("llvm-rc", &[]),
        ("windres", &["--output-format=coff"]),
    ];
    let mut last_error = String::new();
    let mut built = false;
    for (tool, extra) in commands {
        let mut command = Command::new(tool);
        if tool == "windres" {
            command.arg("-i").arg(&rc).arg("-o").arg(&res);
            command.args(extra);
        } else {
            command.arg("/fo").arg(&res).arg(&rc);
        }
        match command.output() {
            Ok(output) if output.status.success() => {
                built = true;
                break;
            }
            Ok(output) => {
                last_error = format!(
                    "{tool} failed: {}{}",
                    String::from_utf8_lossy(&output.stderr),
                    String::from_utf8_lossy(&output.stdout)
                );
            }
            Err(error) => last_error = format!("{tool} was not found: {error}"),
        }
    }
    assert!(built, "could not build Windows resources: {last_error}");

    println!("cargo:rustc-link-arg={}", res.display());
}
