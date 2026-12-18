//! Compiles a minimal FBInk (with draw and built-in bitmap font support for
//! the refusal screen on unsupported devices; we draw everything else
//! ourselves) from the submodule, for the platform the `kindle` or `kobo`
//! feature names, with `FBINK_FIXES` applied to a copy. The Kobo build also compiles i2c-tools' `smbus.c`,
//! which FBInk's accelerometer code calls. Only meaningful for e-reader (ARM)
//! targets.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    if target_arch != "arm" {
        // Nothing to build for desktop targets; the crate is empty there.
        return;
    }

    // Build-script binaries can survive a repository move in target/.
    // Cargo supplies the current location when running the script.
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let root = manifest.join("../../third_party/FBInk");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let kobo = env::var_os("CARGO_FEATURE_KOBO").is_some();
    match (env::var_os("CARGO_FEATURE_KINDLE").is_some(), kobo) {
        (true, false) | (false, true) => {}
        _ => panic!("fbink-sys: enable exactly one of the `kindle` and `kobo` features"),
    }
    let platform = if kobo { "FBINK_FOR_KOBO" } else { "FBINK_FOR_KINDLE" };
    println!("cargo:rerun-if-env-changed=VERSO_NATIVE_CACHE");
    for f in ["fbink.c", DEVICE_ID, "fbink.h", "cutef8/utf8.c", "cutef8/dfa.c", "font8x8/font8x8_basic.h", I2C_SMBUS] {
        println!("cargo:rerun-if-changed={}", root.join(f).display());
    }
    if !root.join("font8x8/font8x8_basic.h").is_file() {
        panic!(
            "third_party/FBInk/font8x8 is missing (required by FBINK_WITH_BITMAP for the refusal screen); \
             run `git -C third_party/FBInk submodule update --init --depth=1 font8x8`"
        );
    }
    if kobo && !root.join(I2C_SMBUS).is_file() {
        panic!(
            "third_party/FBInk/i2c-tools is missing (FBInk's Kobo build calls i2c_smbus_read_byte_data); \
             run `git -C third_party/FBInk submodule update --init --depth=1 i2c-tools`"
        );
    }

    let version = Command::new("git")
        .args(["-C", root.to_str().unwrap(), "describe", "--tags", "--always"])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "unknown".into());

    let cache_entry = native_cache_entry(&manifest, &root, &version, platform);
    if let Some(ref entry) = cache_entry
        && restore_cached_lib(entry, &out, "fbink")
    {
        println!("cargo:rustc-link-search=native={}", out.display());
        println!("cargo:rustc-link-lib=static=fbink");
        return;
    }

    let mut build = cc::Build::new();
    build.files([patched_fbink(&root, &out), root.join("cutef8/utf8.c"), root.join("cutef8/dfa.c")]).include(&root);
    if kobo {
        build.file(root.join(I2C_SMBUS)).include(root.join("i2c-tools/include"));
    }
    build
        .define("NDEBUG", None)
        .define("_REENTRANT", "1")
        .define("_GNU_SOURCE", None)
        .define(platform, None)
        .define("FBINK_MINIMAL", None)
        .define("FBINK_WITH_DRAW", None)
        .define("FBINK_WITH_BITMAP", None)
        .define("FBINK_VERSION", format!("\"{version}\"").as_str())
        .flag_if_supported("-mcpu=cortex-a9")
        .warnings(false)
        .opt_level(2)
        .compile("fbink");

    if let Some(ref entry) = cache_entry {
        save_cached_lib(entry, &out, "fbink");
    }
}

fn native_cache_entry(manifest: &Path, fbink: &Path, version: &str, platform: &str) -> Option<PathBuf> {
    let root = env::var_os("VERSO_NATIVE_CACHE").filter(|v| !v.is_empty())?;
    let target = env::var("TARGET").ok()?;
    let opt = env::var("OPT_LEVEL").ok()?;
    let debug = env::var("DEBUG").ok()?;

    let mut h = Fnv128::new();
    h.field(b"fbink-sys-v2");
    h.field(target.as_bytes());
    h.field(opt.as_bytes());
    h.field(debug.as_bytes());
    h.field(env::var("PROFILE").unwrap_or_default().as_bytes());
    h.field(version.as_bytes());
    h.field(platform.as_bytes());
    for var in ["CFLAGS", "TARGET_CFLAGS", "ZIG_VERSION"] {
        h.field(var.as_bytes());
        h.field(env::var(var).unwrap_or_default().as_bytes());
    }
    let compiler = cc::Build::new().get_compiler();
    if let Some(name) = compiler.path().file_name() {
        h.field(name.to_string_lossy().as_bytes());
    }
    let ver = compiler.to_command().arg("--version").output().ok()?;
    if !ver.status.success() {
        return None;
    }
    h.field(&ver.stdout);
    h.field(&ver.stderr);
    if let Ok(out) = Command::new("zig").arg("version").output() {
        h.field(&out.stdout);
    }
    let head = Command::new("git").args(["-C", fbink.to_str()?, "rev-parse", "HEAD"]).output().ok()?;
    if !head.status.success() {
        return None;
    }
    h.field(&head.stdout);
    h.field(&fs::read(manifest.join("build.rs")).ok()?);
    Some(PathBuf::from(root).join("fbink-sys").join(format!("{target}-{platform}-O{opt}-d{debug}-{}", h.finish_hex())))
}

const DEVICE_ID: &str = "fbink_device_id.c";

/// Copies `fbink.c` and the model table it includes into `out` and applies
/// `FBINK_FIXES` there, so the submodule stays untouched. The include finds
/// the copy next to it; everything else comes from the include path. Returns
/// the `fbink.c` to compile.
fn patched_fbink(root: &Path, out: &Path) -> PathBuf {
    let dir = out.join("fbink-src");
    fs::create_dir_all(&dir).unwrap();
    let mut table = fs::read_to_string(root.join(DEVICE_ID)).unwrap();
    for (before, added) in FBINK_FIXES {
        assert_eq!(table.matches(before).count(), 1, "FBInk fix no longer applies to {DEVICE_ID}: {before:?}");
        table = table.replace(before, &format!("{added}{before}"));
    }
    fs::write(dir.join(DEVICE_ID), table).unwrap();
    let main = dir.join("fbink.c");
    fs::write(&main, fs::read(root.join("fbink.c")).unwrap()).unwrap();
    main
}

/// Kindles our FBInk doesn't know: (line of `is_kindle_device_new`, cases to
/// put before it). Without its id a MediaTek Kindle gets the i.MX refresh
/// ioctl, which fails every time. Once the submodule has a model, the
/// duplicate `case` stops the build: drop it here.
const FBINK_FIXES: &[(&str, &str)] = &[
    // Paperwhite 7 (2026), not in FBInk as of bab62e96. Ids from KindleTool
    // and its issue 34 (65P is 0x18B7). Same MT8113 as the Paperwhite 6, so
    // the same quirks.
    (
        "\t\tcase 0xFA0u:    // KS2\n",
        r#"		case 0x1720u:    // PW7
		case 0x1721u:
		case 0x1722u:
		case 0x1723u:
		case 0x1724u:
		case 0x1725u:
		case 0x18B6u:
		case 0x18B7u:
		case 0x18B8u:
			deviceQuirks.isMTK              = true;
			deviceQuirks.isKindleBellatrix4 = true;
			deviceQuirks.hasEclipseWfm      = true;
			deviceQuirks.screenDPI          = 300U;
			strtcpy(deviceQuirks.deviceName, "PaperWhite 7", sizeof(deviceQuirks.deviceName));
			strtcpy(deviceQuirks.deviceCodename, "Amaro", sizeof(deviceQuirks.deviceCodename));
			strtcpy(deviceQuirks.devicePlatform, "Amaro5", sizeof(deviceQuirks.devicePlatform));
			return true;
"#,
    ),
    // Colorsoft 2 (2026), as in FBInk ded92fa5.
    (
        "\t\tcase 0x146Cu:    // ??\n",
        r#"		case 0x1726u:    // ColorSoft 2
		case 0x1727u:
		case 0x1728u:
		case 0x1729u:
		case 0x172Au:
		case 0x172Bu:
		case 0x18B9u:
		case 0x18BAu:
		case 0x18BBu:
			deviceQuirks.isMTK              = true;
			deviceQuirks.isKindleBellatrix4 = true;
			deviceQuirks.hasEclipseWfm      = true;
			deviceQuirks.screenDPI          = 300U;
			deviceQuirks.hasColorPanel      = true;
			strtcpy(deviceQuirks.deviceName, "ColorSoft 2", sizeof(deviceQuirks.deviceName));
			strtcpy(deviceQuirks.deviceCodename, "Julep", sizeof(deviceQuirks.deviceCodename));
			strtcpy(deviceQuirks.devicePlatform, "Platjp5", sizeof(deviceQuirks.devicePlatform));
			return true;
"#,
    ),
];

/// i2c-tools' SMBus helpers, in the nested submodule.
const I2C_SMBUS: &str = "i2c-tools/lib/smbus.c";

fn restore_cached_lib(entry: &Path, out: &Path, lib: &str) -> bool {
    let name = format!("lib{lib}.a");
    let src = entry.join(&name);
    if !entry.join(".complete").is_file() || !src.is_file() {
        return false;
    }
    let dst = out.join(&name);
    let _ = fs::remove_file(&dst);
    fs::hard_link(&src, &dst).is_ok() || fs::copy(&src, &dst).is_ok()
}

fn save_cached_lib(entry: &Path, out: &Path, lib: &str) {
    if fs::create_dir_all(entry).is_err() {
        return;
    }
    let pid = std::process::id();
    let name = format!("lib{lib}.a");
    let tmp = entry.join(format!("{name}.tmp.{pid}"));
    let dst = entry.join(&name);
    if fs::copy(out.join(&name), &tmp).is_err() || fs::rename(&tmp, &dst).is_err() {
        let _ = fs::remove_file(&tmp);
        return;
    }
    let tmp = entry.join(format!(".complete.tmp.{pid}"));
    if fs::write(&tmp, b"ok\n").is_ok() {
        if fs::rename(&tmp, entry.join(".complete")).is_ok() {
            prune_stale_entries(entry);
        } else {
            let _ = fs::remove_file(&tmp);
        }
    }
}

/// Keeps at most one cached entry per `(target, platform, opt, debug)` under `entry`'s
/// parent so fallback cache restores in CI don't accumulate dead archives.
fn prune_stale_entries(entry: &Path) {
    let Some(name) = entry.file_name().and_then(|n| n.to_str()) else {
        return;
    };
    let Some(parent) = entry.parent() else {
        return;
    };
    let Some(dash) = name.rfind('-') else {
        return;
    };
    let prefix = &name[..=dash];
    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };
    for sibling in entries.flatten() {
        let sib_name = sibling.file_name();
        if let Some(s) = sib_name.to_str()
            && s != name
            && s.starts_with(prefix)
        {
            let _ = fs::remove_dir_all(sibling.path());
        }
    }
}

struct Fnv128(u128);

impl Fnv128 {
    fn new() -> Self {
        Self(0x6c62272e07bb014262b821756295c58d)
    }

    fn field(&mut self, bytes: &[u8]) {
        self.update(&(bytes.len() as u64).to_le_bytes());
        self.update(bytes);
    }

    fn update(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 ^= u128::from(b);
            self.0 = self.0.wrapping_mul(0x0000000001000000000000000000013b);
        }
    }

    fn finish_hex(&self) -> String {
        format!("{:032x}", self.0)
    }
}
