"""Offline release checks. Run after sh build.sh."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import tomllib

import catalog
from cases import cases
from project_api import snapshot


manifest = tomllib.loads(Path("manifest.toml").read_text())
if Path("openapi-spec.json").exists():
    assert snapshot() == catalog.API, "Review the schema changes and regenerate api.json"
    print("Local OpenAPI schema matches the tracked projection.")
compiled = catalog.compile_all()
assert len(catalog.API) == 43 and len(catalog.PROTECTED) == 4
assert len({k.split()[1] for k in catalog.API}) == 31
assert manifest["version"] == tomllib.loads(Path("Cargo.toml").read_text())["package"]["version"]
assert manifest["hosts_from_credentials"] and not manifest["hosts"]
assert manifest["credential_bindings"][0]["required"]
assert manifest["credential_types"][0]["service_url"]["path"]
for kind in manifest["kinds"]:
    form = compiled[kind.split(".")[1]]
    fields = form["fields"]
    assert [f["name"] for f in fields[:2]] == ["resource", "operation"]
    assert "default" not in fields[1] and fields[1]["dependsOn"] == "resource"
    assert not {f["name"] for f in fields} & {"credential", "token", "password", "client_secret"}
    policy = manifest["execution"][kind]
    assert not policy["automatic_retry"]
    assert {v[8:] for v in policy["requires"] if v.startswith("choices:")} == form["lookups"].keys()
    if kind == "readeck.api":
        assert {o["value"] for o in fields[1]["options"]} == {
            c["config"]["operation"] for c in cases if c["http"] and "items" in c["expect"]
        }
print(f"43 OpenAPI operations: 39 supported, 4 require protected profiles. {len(cases)} API scenarios.")
subprocess.run(["cargo", "test", "--locked"], check=True)
cli = os.environ.get("WORMATION_SERVER", "wormation-server")
with tempfile.TemporaryDirectory(dir="target") as tmp:
    directory = Path(tmp)
    items, config = directory / "items.json", directory / "config.json"
    bundle = directory / "check.wormation-plugin"
    items.write_text("[{}]")
    pack = [cli, "plugin", "pack", "--component", "plugin.wasm", "--output", bundle, "--manifest"]
    subprocess.run([*pack, "manifest.toml"], check=True)
    for kind, resource, action in [("readeck.api", "instance", "profile"), ("readeck.files", "export", "epub")]:
        config.write_text(json.dumps({"resource": resource, "operation": action}))
        for component in ("plugin.wasm", bundle):
            test = subprocess.run([cli, "plugin", "test", component, "--kind", kind, "--items", items,
                                   "--config", config], capture_output=True, text=True)
            assert test.returncode and "Select a Readeck credential" in test.stderr, test.stderr
    print("Both kinds reject a missing connection in the component and the bundle.")
    broken = directory / "missing-grant.toml"
    # Keep the icon relative to the test manifest, just like a real package.
    (directory / "assets").mkdir()
    (directory / "assets/readeck.svg").write_bytes(Path("assets/readeck.svg").read_bytes())
    broken.write_text(Path("manifest.toml").read_text().replace('"choices:syncIds",', ""))
    bundle.unlink()
    mismatch = subprocess.run([*pack, broken], text=True, capture_output=True)
    assert mismatch.returncode and "execution policies must match" in mismatch.stderr, mismatch.stderr
    print("Packer rejected an undeclared sync lookup.")
