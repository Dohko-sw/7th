//! Windows resources of `7th-launcher.exe`: the 7th icon (`assets/icon/7th.ico`,
//! the round logo, multi-size), the version block and a
//! per-monitor DPI manifest, compiled with `rc.exe` (or `llvm-rc`) and
//! linked into the binary. Without a resource compiler the build goes on
//! without them.
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

const MANIFEST_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0" xmlns:asmv3="urn:schemas-microsoft-com:asm.v3">
  <assemblyIdentity version="1.0.0.0" processorArchitecture="amd64" name="Seventh.Launcher" type="win32"/>
  <description>7th Launcher</description>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <asmv3:application>
    <asmv3:windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2, PerMonitor</dpiAwareness>
    </asmv3:windowsSettings>
  </asmv3:application>
</assembly>
"#;

const RC_SOURCE: &str = r#"1 24 "7th-launcher.manifest"
1 ICON "7th.ico"

1 VERSIONINFO
FILEVERSION 0,9,9,6
PRODUCTVERSION 0,9,9,6
FILEFLAGSMASK 0x3f
FILEFLAGS 0x0
FILEOS 0x40004
FILETYPE 0x1
FILESUBTYPE 0x0
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "FileDescription", "7th Launcher\0"
      VALUE "FileVersion", "0.9.9.8\0"
      VALUE "InternalName", "7th-launcher\0"
      VALUE "OriginalFilename", "7th-launcher.exe\0"
      VALUE "ProductName", "7th\0"
      VALUE "ProductVersion", "0.9.9.8\0"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0409, 1200
  END
END
"#;

fn compile_rc(out_dir: &Path, rc_path: &Path, res_path: &Path) -> Option<PathBuf> {
    for (tool, flags) in resource_compilers() {
        let ok = Command::new(&tool)
            .current_dir(out_dir)
            .args(flags)
            .arg(res_path)
            .arg(rc_path)
            .status()
            .is_ok_and(|s| s.success());
        if ok && res_path.is_file() {
            return Some(res_path.to_path_buf());
        }
    }
    None
}

/// The resource compiler: `rc.exe` of the newest Windows Kit on this
/// machine, else `rc.exe` or `llvm-rc` on the path.
fn resource_compilers() -> Vec<(PathBuf, Vec<&'static str>)> {
    let mut tools: Vec<(PathBuf, Vec<&'static str>)> = Vec::new();
    let kits = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut found: Vec<PathBuf> = std::fs::read_dir(kits)
        .into_iter()
        .flatten()
        .flatten()
        .map(|version| version.path().join("x64").join("rc.exe"))
        .filter(|exe| exe.is_file())
        .collect();
    found.sort();
    if let Some(newest) = found.pop() {
        tools.push((newest, vec!["/nologo", "/fo"]));
    }
    tools.push((PathBuf::from("rc.exe"), vec!["/nologo", "/fo"]));
    tools.push((PathBuf::from("llvm-rc"), vec!["/FO"]));
    tools
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon/7th.ico");
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let Ok(out_dir) = env::var("OUT_DIR").map(PathBuf::from) else {
        return;
    };
    let icon = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/icon/7th.ico");
    let manifest_path = out_dir.join("7th-launcher.manifest");
    let rc_path = out_dir.join("7th-launcher.rc");
    let res_path = out_dir.join("7th-launcher.res");
    let _ = fs::write(&manifest_path, MANIFEST_XML);
    let _ = fs::copy(&icon, out_dir.join("7th.ico"));
    let _ = fs::write(&rc_path, RC_SOURCE);
    if let Some(res) = compile_rc(&out_dir, &rc_path, &res_path) {
        println!("cargo:rustc-link-arg-bins={}", res.display());
    } else {
        println!(
            "cargo:warning=no resource compiler found: 7th-launcher.exe is built without its icon"
        );
    }
}
