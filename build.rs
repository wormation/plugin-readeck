use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    for file in ["catalog.py", "api.json"] {
        println!("cargo:rerun-if-changed={file}");
    }
    let status = Command::new("python3")
        .args(["-B", "catalog.py"])
        .arg(&out)
        .status()
        .expect("Python 3 is required to generate the Readeck forms");
    assert!(status.success());
    for kind in ["api", "files"] {
        let text = fs::read_to_string(out.join(format!("{kind}.json"))).unwrap();
        assert!(text.len() <= 32768, "{kind} form exceeds the host limit");
        wormation_plugin_sdk::forms::schema(serde_json::from_str(&text).unwrap()).unwrap();
    }
}
