#[path = "assets/art.rs"]
mod art;
#[path = "src/catalog.rs"]
mod catalog;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn build_resources(out: &Path) {
    fs::write(out.join("orbit.ico"), art::ico()).unwrap();
    for name in ["orbit.manifest", "orbit.rc", "NOTICES.txt"] {
        fs::copy(Path::new("assets").join(name), out.join(name)).unwrap();
    }
    let (mut cmd, output) = if env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc" {
        let mut c = Command::new("rc.exe");
        c.args(["/nologo", "/fo", "orbit.res", "orbit.rc"]);
        (c, out.join("orbit.res"))
    } else {
        let mut c = Command::new(
            env::var_os("WINDRES").unwrap_or_else(|| "x86_64-w64-mingw32-windres".into()),
        );
        if let Some(cc) = env::var_os("CC_x86_64_pc_windows_gnu")
            .or_else(|| env::var_os("CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER"))
        {
            c.arg("--preprocessor").arg(cc).args([
                "--preprocessor-arg=-E",
                "--preprocessor-arg=-xc",
                "--preprocessor-arg=-DRC_INVOKED",
            ]);
        }
        c.args(["-i", "orbit.rc", "-O", "coff", "-o", "orbit.o"]);
        (c, out.join("orbit.o"))
    };
    assert!(
        cmd.current_dir(out)
            .status()
            .expect("Windows resource compiler")
            .success(),
        "resource compilation failed"
    );
    println!("cargo:rustc-link-arg={}", output.display());
}

fn main() {
    for name in ["assets", "src/catalog.rs", "payloads"] {
        println!("cargo:rerun-if-changed={name}");
    }
    println!("cargo:rerun-if-env-changed=WINDRES");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("knot.rgba"), art::knot(304)).unwrap();
    let windows = env::var("CARGO_CFG_TARGET_OS").unwrap() == "windows";
    if windows {
        assert_eq!(env::var("CARGO_CFG_TARGET_ARCH").unwrap(), "x86_64");
        build_resources(&out);
    }
    let entries = catalog::parse(include_str!("assets/catalog.tsv")).expect("catalog invalid");
    let required = [
        (
            "OrbitDesk-0.4.0-Setup.exe",
            "d311b92ae2a66e13da152760cee159ccfb5334b87a8f0648e0ab46e7d1c86773",
        ),
        (
            "OrbitVPN-0.3.8-Setup.exe",
            "72340aaccc8548db52723f32de1e7121ef72b6f530d5ea2aa1f8d8e0336bb99a",
        ),
    ];
    assert_eq!(
        entries.len(),
        required.len(),
        "this release supports exactly the two pinned payloads"
    );
    for (p, (filename, hex)) in entries.iter().zip(required) {
        assert_eq!(p.filename, filename, "unapproved payload filename");
        let digest: String = p.digest.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(digest, hex, "unapproved payload checksum");
    }
    let mut output = String::from("static PACKAGES:&[Package]=&[\n");
    for p in entries {
        let path = Path::new("payloads").join(p.filename);
        let bytes = if windows || path.is_file() {
            assert!(
                fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_file()),
                "supply the checked installer: {}",
                p.filename
            );
            let data = fs::read(&path).expect("installer required");
            assert!(
                catalog::matches_payload(&data, &p.digest),
                "SHA-256 or Windows x64 GUI format mismatch: {}",
                p.filename
            );
            format!(
                "include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), {:?}))",
                format!("/payloads/{}", p.filename)
            )
        } else {
            "&[]".into()
        };
        output += &format!(
            "Package{{id:{:?},name:{:?},version:{:?},filename:{:?},digest:{:?},icon:{:?},description:{:?},bytes:{bytes}}},\n",
            p.id, p.name, p.version, p.filename, p.digest, p.icon, p.description
        );
    }
    output += "];";
    fs::write(out.join("packages.rs"), output).unwrap();
}
