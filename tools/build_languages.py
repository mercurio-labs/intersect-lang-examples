#!/usr/bin/env python3
"""Check the language folders, and assemble them into dist/languages.

A language folder is what a page needs to offer one language, in a fixed
layout:

    languages/<id>/language.json   display text, and source extensions when
                                   the language has no host
    languages/<id>/host.wasm       the language's host, when it has one
    languages/<id>/starter/        the files of its starter project
    languages/<id>/tool.js         its tool, when it has one: mount(place, context)

The layout is defined in Intersect Views, docs/language-folder.md.

Each folder is built from web/languages/<id>/: language.json and tool.js are
copied, and build.json says where the starter's files are and which crate is
the host. A tool may use files beside the languages folder in the same site.

    python -B tools/build_languages.py --check   check the sources, build nothing
    python -B tools/build_languages.py           check, build the hosts, assemble
"""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "web" / "languages"
TEXT = ("name", "language", "description", "starter")


def fail(message):
    raise SystemExit(f"Language folders: {message}")


def read(path):
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        fail(f"cannot read {path.relative_to(ROOT)}: {error}")


def languages():
    """Every language's checked sources, by id."""
    found = {}
    for folder in sorted(p for p in SOURCE.iterdir() if p.is_dir()):
        where = folder.relative_to(ROOT)
        manifest = read(folder / "language.json")
        build = read(folder / "build.json")
        if manifest.get("schema") != 1:
            fail(f"{where}/language.json must have schema 1")
        for key in TEXT:
            if not isinstance(manifest.get(key), str) or not manifest[key].strip():
                fail(f"{where}/language.json needs text for {key!r}")
        unknown = set(manifest) - {"schema", "extensions", "view", "tool", *TEXT}
        if unknown:
            fail(f"{where}/language.json has unknown keys {sorted(unknown)}")
        if set(build) - {"host", "starter"}:
            fail(f"{where}/build.json may only have host and starter")
        host = build.get("host")
        extensions = manifest.get("extensions")
        # A host says which files are its sources; without one the folder does.
        if host is None:
            if (not isinstance(extensions, list) or not extensions
                    or not all(isinstance(e, str) and e.isalnum() for e in extensions)):
                fail(f"{where}/language.json needs extensions, as it has no host")
        elif extensions is not None:
            fail(f"{where}/language.json must leave extensions to its host")
        elif not (ROOT / host / "Cargo.toml").is_file():
            fail(f"{where}/build.json names a host with no Cargo.toml: {host}")
        # The manifest names the tool, so a page knows of it before loading it.
        for key in ("view", "tool"):
            if key in manifest and not (isinstance(manifest[key], str) and manifest[key].strip()):
                fail(f"{where}/language.json needs text for {key!r}, or none")
        if ("tool" in manifest) != (folder / "tool.js").is_file():
            fail(f"{where} must have both a tool.js and a name for it, or neither")
        if "view" in manifest and host is None:
            fail(f"{where}/language.json names a view, and has no host to draw it")
        starter = [ROOT / path for path in build.get("starter", [])]
        if not starter:
            fail(f"{where}/build.json lists no starter files")
        for path in starter:
            if not path.is_file():
                fail(f"{where}/build.json names a missing starter file: {path.relative_to(ROOT)}")
        if len({path.name for path in starter}) != len(starter):
            fail(f"{where}/build.json names two starter files with one name")
        found[folder.name] = dict(folder=folder, host=host, starter=starter)
    if not found:
        fail("none found under web/languages")
    return found


def build_host(crate):
    """Build a host crate for the browser and say where its module is."""
    directory = ROOT / crate
    name = tomllib.loads((directory / "Cargo.toml").read_text(encoding="utf-8"))["package"]["name"]
    subprocess.run(["cargo", "fetch", "--locked"], cwd=directory, check=True)
    subprocess.run([
        sys.executable, "-B", "tools/compiler_build.py", "--", "build", "--lib", "--locked",
        "--offline", "--release", "--target", "wasm32-unknown-unknown",
    ], cwd=directory, check=True)
    target = Path(os.environ.get("CARGO_TARGET_DIR", directory / "target"))
    return target / "wasm32-unknown-unknown" / "release" / f"{name.replace('-', '_')}.wasm"


def assemble(dist):
    """Write every language's folder under `dist`/languages."""
    output = dist / "languages"
    shutil.rmtree(output, ignore_errors=True)
    output.mkdir(parents=True)
    for shared in SOURCE.iterdir():
        if shared.suffix in {".js", ".css"}:
            shutil.copy2(shared, output / shared.name)
    for name, language in languages().items():
        folder = output / name
        (folder / "starter").mkdir(parents=True)
        shutil.copy2(language["folder"] / "language.json", folder / "language.json")
        tool = language["folder"] / "tool.js"
        if tool.is_file():
            shutil.copy2(tool, folder / "tool.js")
        for path in language["starter"]:
            shutil.copy2(path, folder / "starter" / path.name)
        if language["host"]:
            shutil.copy2(build_host(language["host"]), folder / "host.wasm")
    return output


def main():
    if sys.argv[1:] == ["--check"]:
        print(f"Language folders: {', '.join(languages())} are in order.")
    elif not sys.argv[1:]:
        print(f"Built {assemble(ROOT / 'dist').relative_to(ROOT)}.")
    else:
        fail("usage: build_languages.py [--check]")


if __name__ == "__main__":
    main()
