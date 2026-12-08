#!/usr/bin/env python3
"""Give a Torii app the Tauri files it needs (idempotent): Cargo.toml deps, build.rs, tauri.conf.json, capabilities, icon.
   tools/dev/tauri-scaffold.py storii Storii "app store" 1180 760 '["/var/lib/swcatalog/icons/**"]' [extra deps as toml lines]"""
import json, subprocess, sys
from pathlib import Path
name, title, desc, w, hgt = sys.argv[1:6]
scope = json.loads(sys.argv[6]) if len(sys.argv) > 6 else []
extra = sys.argv[7] if len(sys.argv) > 7 else ''
root = Path(__file__).resolve().parents[2]
app = root / 'apps' / name
old = (app / 'Cargo.toml').read_text() if (app / 'Cargo.toml').exists() else ''
ver = next((l.split('"')[1] for l in old.splitlines() if l.startswith('version')), '0.1.0')
(app / 'Cargo.toml').write_text(f'''[package]
name = "{name}"
version = "{ver}"
edition = "2021"
rust-version = "1.85"      # Debian 13's rustc: the build compiles with Debian's toolchain
description = "Torii's {desc}"
license = "MIT"

[build-dependencies]
tauri-build = {{ version = "2", features = [] }}

[dependencies]
tauri = {{ version = "2", features = ["custom-protocol", "protocol-asset"] }}   # WebKitGTK window
torii-web = {{ path = "../webkit" }}   # the shared shell: window, one `call` command, kit.css/kit.js
serde_json = "1"
{extra}''')
(app / 'build.rs').write_text('''// The shared look and page helpers are copied in from apps/webkit/web before Tauri embeds web/.
fn main() {
    for f in ["kit.css", "kit.js"] {
        let src = format!("../webkit/web/{f}");
        println!("cargo:rerun-if-changed={src}");
        std::fs::copy(&src, format!("web/{f}")).expect("copy the Torii kit");
    }
    tauri_build::build()
}
''')
conf = {"productName": title, "version": ver, "identifier": f"org.torii.{title}", "build": {"frontendDist": "web"},
        "app": {"withGlobalTauri": True,
                "windows": [{"label": "main", "title": title, "width": int(w), "height": int(hgt), "minWidth": 760, "minHeight": 520,
                             "transparent": True, "decorations": False, "center": True}],
                "security": {"csp": None, "assetProtocol": {"enable": bool(scope), "scope": {"allow": scope, "requireLiteralLeadingDot": False}}}},
        "bundle": {"active": False}}
(app / 'tauri.conf.json').write_text(json.dumps(conf, indent=2) + '\n')
(app / 'capabilities').mkdir(exist_ok=True)
(app / 'capabilities/default.json').write_text('{ "identifier": "default", "windows": ["main"], "permissions": ["core:default", "core:window:allow-start-dragging"] }\n')
(app / 'icons').mkdir(exist_ok=True)
(app / 'web').mkdir(exist_ok=True)
svg = root / f'overlay/usr/share/icons/hicolor/scalable/apps/{name}.svg'
subprocess.run(['magick', '-background', 'none', '-density', '96', str(svg), '-resize', '256x256', f'PNG32:{app}/icons/icon.png'], check=True)
(app / 'web/icon.svg').write_bytes(svg.read_bytes())
print(f'scaffolded {name}')
