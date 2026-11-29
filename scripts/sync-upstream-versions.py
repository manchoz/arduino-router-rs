#!/usr/bin/env python3
"""Sync and verify pinned Arduino upstream versions across manifest, sketches, and docs."""

from __future__ import annotations

import argparse
import difflib
import json
import re
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
DEFAULT_MANIFEST = REPO_ROOT / ".github" / "upstream-versions.json"
SKETCH_DIR = REPO_ROOT / "examples" / "arduino"
INTEROP_DOC = REPO_ROOT / "docs" / "arduino-q-interop.md"

SKETCH_YAML_TEMPLATE = """profiles:
  unoq:
    fqbn: arduino:zephyr:unoq
    platforms:
      - platform: arduino:zephyr ({zephyr})
    libraries:
      - Arduino_RouterBridge ({bridge})
      - Arduino_RPClite ({rpclite})
      - MsgPack ({msgpack})
      - DebugLog ({debuglog})
      - ArxTypeTraits ({arx_type_traits})
      - ArxContainer ({arx_container})

  ventunoq:
    fqbn: arduino:zephyr:ventunoq
    platforms:
      - platform: arduino:zephyr ({zephyr})
    libraries:
      - Arduino_RouterBridge ({bridge})
      - Arduino_RPClite ({rpclite})
      - MsgPack ({msgpack})
      - DebugLog ({debuglog})
      - ArxTypeTraits ({arx_type_traits})
      - ArxContainer ({arx_container})

default_profile: unoq
"""


def strip_v(version_or_tag: str) -> str:
    return version_or_tag.lstrip("v")


def with_v(version_or_tag: str) -> str:
    clean = strip_v(version_or_tag)
    return f"v{clean}"


def render_sketch_yaml(manifest: dict) -> str:
    libs = manifest["sketch_libraries"]
    return SKETCH_YAML_TEMPLATE.format(
        zephyr=manifest["arduino_zephyr"]["version"],
        bridge=manifest["arduino_router_bridge"]["version"],
        rpclite=manifest["arduino_rpclite"]["version"],
        msgpack=libs["MsgPack"]["version"],
        debuglog=libs["DebugLog"]["version"],
        arx_type_traits=libs["ArxTypeTraits"]["version"],
        arx_container=libs["ArxContainer"]["version"],
    )


def render_verified_line(manifest: dict) -> str:
    return (
        "Verified against "
        f"`arduino-router` `{manifest['arduino_router']['version']}`, "
        f"`arduino:zephyr` `{manifest['arduino_zephyr']['version']}`, "
        f"`Arduino_RouterBridge` `{manifest['arduino_router_bridge']['version']}`, "
        f"`Arduino_RPClite` `{manifest['arduino_rpclite']['version']}`, and "
        f"`MsgPack` `{manifest['sketch_libraries']['MsgPack']['version']}`."
    )


def update_manifest_from_args(manifest: dict, args: argparse.Namespace) -> dict:
    if args.arduino_router:
        ver = strip_v(args.arduino_router)
        manifest["arduino_router"]["version"] = ver
        manifest["arduino_router"]["tag"] = with_v(ver)
    if args.arduino_router_bridge:
        ver = strip_v(args.arduino_router_bridge)
        manifest["arduino_router_bridge"]["version"] = ver
        manifest["arduino_router_bridge"]["tag"] = ver
    if args.arduino_rpclite:
        ver = strip_v(args.arduino_rpclite)
        manifest["arduino_rpclite"]["version"] = ver
        manifest["arduino_rpclite"]["tag"] = ver
    if args.arduino_zephyr:
        manifest["arduino_zephyr"]["version"] = strip_v(args.arduino_zephyr)

    lib_overrides = {
        "MsgPack": args.msgpack,
        "DebugLog": args.debuglog,
        "ArxTypeTraits": args.arx_type_traits,
        "ArxContainer": args.arx_container,
    }
    for name, override in lib_overrides.items():
        if override:
            ver = strip_v(override)
            manifest["sketch_libraries"][name]["version"] = ver
            manifest["sketch_libraries"][name]["tag"] = with_v(ver)
    return manifest


def apply_changes(manifest_path: Path, manifest: dict) -> None:
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")

    expected_sketch = render_sketch_yaml(manifest)
    for sketch_yaml in sorted(SKETCH_DIR.glob("*/sketch.yaml")):
        sketch_yaml.write_text(expected_sketch, encoding="utf-8")

    doc_text = INTEROP_DOC.read_text(encoding="utf-8")
    verified_line = render_verified_line(manifest)
    new_doc_text, count = re.subn(
        r"^Verified against .+$",
        verified_line,
        doc_text,
        count=1,
        flags=re.MULTILINE,
    )
    if count != 1:
        raise RuntimeError(f"Could not locate 'Verified against ...' line in {INTEROP_DOC}")
    INTEROP_DOC.write_text(new_doc_text, encoding="utf-8")


def check_sync(manifest: dict) -> int:
    errors: list[str] = []
    expected_sketch = render_sketch_yaml(manifest)
    sketch_files = sorted(SKETCH_DIR.glob("*/sketch.yaml"))
    if not sketch_files:
        errors.append(f"No sketch.yaml files found under {SKETCH_DIR}")

    for sketch_yaml in sketch_files:
        actual = sketch_yaml.read_text(encoding="utf-8")
        if actual != expected_sketch:
            diff = "".join(
                difflib.unified_diff(
                    actual.splitlines(keepends=True),
                    expected_sketch.splitlines(keepends=True),
                    fromfile=str(sketch_yaml.relative_to(REPO_ROOT)),
                    tofile="expected",
                )
            )
            errors.append(diff)

    doc_text = INTEROP_DOC.read_text(encoding="utf-8")
    expected_line = render_verified_line(manifest)
    match = re.search(r"^Verified against .+$", doc_text, flags=re.MULTILINE)
    if not match:
        errors.append(f"Missing 'Verified against ...' line in {INTEROP_DOC.relative_to(REPO_ROOT)}")
    elif match.group(0) != expected_line:
        errors.append(
            f"{INTEROP_DOC.relative_to(REPO_ROOT)} mismatch:\n"
            f"- {match.group(0)}\n"
            f"+ {expected_line}"
        )

    if errors:
        print("Upstream version drift detected:\n" + "\n".join(errors), file=sys.stderr)
        return 1

    print(f"All {len(sketch_files)} sketch.yaml files and {INTEROP_DOC.relative_to(REPO_ROOT)} match manifest.")
    return 0


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--manifest",
        type=Path,
        default=DEFAULT_MANIFEST,
        help="Path to upstream-versions.json",
    )
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--check", action="store_true", help="Verify repo files match manifest")
    mode.add_argument("--apply", action="store_true", help="Write manifest versions to sketches and docs")

    parser.add_argument("--arduino-router", help="Override arduino-router version/tag")
    parser.add_argument("--arduino-router-bridge", help="Override Arduino_RouterBridge version/tag")
    parser.add_argument("--arduino-rpclite", help="Override Arduino_RPClite version/tag")
    parser.add_argument("--arduino-zephyr", help="Override arduino:zephyr version")
    parser.add_argument("--msgpack", help="Override MsgPack version/tag")
    parser.add_argument("--debuglog", help="Override DebugLog version/tag")
    parser.add_argument("--arx-type-traits", help="Override ArxTypeTraits version/tag")
    parser.add_argument("--arx-container", help="Override ArxContainer version/tag")
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    manifest = json.loads(args.manifest.read_text(encoding="utf-8"))

    if args.apply:
        manifest = update_manifest_from_args(manifest, args)
        apply_changes(args.manifest, manifest)
        return check_sync(manifest)

    return check_sync(manifest)


if __name__ == "__main__":
    raise SystemExit(main())
