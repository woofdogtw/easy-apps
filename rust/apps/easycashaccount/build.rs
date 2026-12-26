//! Tells the compiler how this program is known to Google and Microsoft, see `oauth/README.md`, and
//! gives the Windows program its icon and version.

#[path = "../../crates/sync/src/veil.rs"]
#[allow(dead_code, reason = "this only hides, the program reveals")]
mod veil;

use std::{env, fs, io::Write as _, path::Path};

use embed_resource::ParamsIncludeDirs;
use flate2::{Compression, write::GzEncoder};

const FILE: &str = "oauth/clients.env";
const NAMES: [&str; 3] = [
    "SYNC_GOOGLE_CLIENT_ID",
    "SYNC_GOOGLE_CLIENT_SECRET",
    "SYNC_MICROSOFT_CLIENT_ID",
];

fn main() {
    hide_clients();
    add_resources();
    pack_licenses();
}

/// The licenses that About shows, see `../../licenses/README.md`. Packed, they take a twentieth of
/// the room.
fn pack_licenses() {
    const LICENSES: &str = "../../licenses/licenses.json";
    println!("cargo:rerun-if-changed={LICENSES}");
    let json = fs::read(LICENSES).unwrap();
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("licenses.json.gz");
    let mut packed = GzEncoder::new(fs::File::create(out).unwrap(), Compression::best());
    packed.write_all(&json).unwrap();
    packed.finish().unwrap();
}

/// Does nothing when the target is not Windows.
fn add_resources() {
    println!("cargo:rerun-if-changed=windows/app.rc");
    println!("cargo:rerun-if-changed=windows/app.ico");
    // A header rather than macro definitions, because the resource compilers do not agree on how
    // quotes on their command lines are passed on.
    let version = env!("CARGO_PKG_VERSION");
    let out = env::var("OUT_DIR").unwrap();
    let header = format!(
        "#define VERSION_NUMBERS {},0\n#define VERSION_TEXT \"{version}\"\n",
        version.replace('.', ",")
    );
    fs::write(Path::new(&out).join("version.h"), header).unwrap();
    embed_resource::compile("windows/app.rc", ParamsIncludeDirs([&out]))
        .manifest_required()
        .unwrap();
}

fn hide_clients() {
    // The folder, because the file may not exist yet.
    println!("cargo:rerun-if-changed=oauth");
    println!("cargo:rerun-if-changed=../../crates/sync/src/veil.rs");
    let file = fs::read_to_string(FILE).unwrap_or_default();
    for name in NAMES {
        println!("cargo:rerun-if-env-changed={name}");
        let in_file = file
            .lines()
            .filter_map(|line| line.split_once('='))
            .find(|(key, _)| key.trim() == name)
            .map(|(_, value)| value.trim().trim_matches('"').to_owned());
        let value = env::var(name).ok().filter(|v| !v.is_empty()).or(in_file);
        if let Some(value) = value.filter(|v| !v.is_empty()) {
            println!(
                "cargo:rustc-env=HIDDEN_{name}={}",
                veil::hide(veil::tag(name), &value)
            );
        }
    }
}
