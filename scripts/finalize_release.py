"""Finish a staged BDL release on the release workstation after collecting the Mac build."""

import argparse
import hashlib
import json
import os
import plistlib
import re
import subprocess
import sys
import tarfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REPO = "Yuelioi/bdl"
DESKTOP = ROOT / "apps/desktop"
CLI_TYPES = {"windows-x64": "zip", "linux-x64": "tar.gz", "macos-arm64": "tar.gz", "macos-x64": "tar.gz"}
MAC_ARCH = {"aarch64": "arm64", "x64": "x86_64"}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def run(*cmd, **kwargs):
    if cmd[0] == "gh":
        # Download failures can contain a temporary redirected URL.
        kwargs["stderr"] = subprocess.PIPE
    return subprocess.run(cmd, cwd=ROOT, check=True, stdin=subprocess.DEVNULL,
                          stdout=subprocess.PIPE, **kwargs).stdout


def api(path, *args):
    return json.loads(run("gh", "api", f"repos/{REPO}/{path}", *args))


def sha(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def save_once(path, data):
    if path.exists():
        require(path.read_bytes() == data, f"Conflicting file {path.name}")
    else:
        with path.open("xb") as f:
            f.write(data)


def updater_targets(version):
    prefix = f"BDL_{version}_"
    return {key: prefix + suffix for suffix, targets in [
        ("x64_en-US.msi", ("windows-x86_64", "windows-x86_64-msi")),
        ("x64-setup.exe", ("windows-x86_64-nsis",)),
        ("amd64.AppImage", ("linux-x86_64", "linux-x86_64-appimage")),
        ("amd64.deb", ("linux-x86_64-deb",)),
        ("aarch64.app.tar.gz", ("darwin-aarch64", "darwin-aarch64-app")),
        ("x64.app.tar.gz", ("darwin-x86_64", "darwin-x86_64-app")),
    ] for key in targets}


def cli_files(version):
    return {f"bdl-cli-{version}-{target}.{ext}" for target, ext in CLI_TYPES.items()}


def expected_assets(version):
    updates = set(updater_targets(version).values())
    cli = cli_files(version)
    local = {f"BDL_{version}_{arch}.{ext}" for arch in MAC_ARCH for ext in ("dmg", "app.tar.gz")}
    local.update(name for name in cli if "-macos-" in name)
    local.update(name + ".sha256" for name in cli if "-macos-" in name)
    android = {f"BDL-v{version}-android-arm64.{ext}" for ext in ("apk", "aab")}
    all_names = local | updates | {n + ".sig" for n in updates} | cli | {n + ".sha256" for n in cli} | android
    return local, all_names | {"latest.json"}


def verify_mac_receipt(directory, commit, version):
    raw = (directory / "_build.json").read_bytes()
    build = json.loads(raw)
    receipt = json.loads((directory / "_receipt.json").read_bytes())
    require(build["commit"] == receipt["commit"] == commit, "Mac build belongs to another commit")
    require(receipt["code"] == 0 and build["id"] == receipt["id"] and
            receipt["control"] == hashlib.sha256(raw).hexdigest(), "Mac receipt does not match its original build")
    expected, _ = expected_assets(version)
    require(len(receipt["files"]) == len(expected) and {f["name"] for f in receipt["files"]} == expected,
            "Expected both Mac applications, disk images, CLIs and checksums")
    for entry in receipt["files"]:
        path = directory / entry["name"]
        require(path.resolve() == path and path.is_file() and path.stat().st_size == entry["size"] > 0
                and sha(path) == entry["sha256"], f"Mac file changed: {path.name}")


def verify_archives(directory, version):
    cpu = {"arm64": b"\x0c", "x86_64": b"\x07"}
    for arch, machine in MAC_ARCH.items():
        with tarfile.open(directory / f"BDL_{version}_{arch}.app.tar.gz") as bundle:
            info = plistlib.loads(bundle.extractfile("BDL.app/Contents/Info.plist").read())
            require(info["CFBundleIdentifier"] == "com.yueli.bdl" and
                    info["CFBundleShortVersionString"] == version, f"Wrong app in {arch} archive")
            binary = bundle.extractfile("BDL.app/Contents/MacOS/bdl-desktop").read(8)
        suffix = "arm64" if arch == "aarch64" else "x64"
        with tarfile.open(directory / f"bdl-cli-{version}-macos-{suffix}.tar.gz") as bundle:
            cli_binary = bundle.extractfile("bdl").read(8)
        require(binary == cli_binary == b"\xcf\xfa\xed\xfe" + cpu[machine] + b"\0\0\x01",
                f"Unexpected Mach-O architecture for {arch}")


def check_workflow(workflow, tag, commit):
    require(workflow["path"] == ".github/workflows/release.yml" and workflow["event"] == "push"
            and workflow["head_branch"] == tag and workflow["head_sha"] == commit
            and workflow["conclusion"] == "success", "Release workflow must have succeeded for this tag")


def check_tag(tag, run_id):
    commit = run("git", "rev-parse", f"{tag}^{{commit}}").decode().strip()
    require(run("git", "rev-parse", "HEAD").decode().strip() == commit
            and not run("git", "status", "--porcelain"), "Use a clean checkout of the exact release tag")
    require(api(f"commits/{tag}")["sha"] == commit, "Remote tag does not match checkout")
    check_workflow(api(f"actions/runs/{run_id}"), tag, commit)
    return commit


def validate_draft(release, tag, commit):
    require(release["draft"] and not release["prerelease"], "Refusing to modify a published or preview release")
    require(release["tag_name"] == tag and release["target_commitish"] == commit, "Draft does not match tag")
    notes = (ROOT / "docs/releases" / f"{tag}.md").read_text(encoding="utf8").split("\n", 1)[1].strip()
    require(notes and release["body"].replace("\r", "").strip() == notes, "Draft release notes changed")


def draft(tag, commit):
    records = api("releases?per_page=100", "--jq", f'[.[] | select(.tag_name=="{tag}")]')
    require(len(records) == 1, "Expected a single staged release")
    release = records[0]
    validate_draft(release, tag, commit)
    return release


def asset_index(release):
    rows = release["assets"]
    by_name = {item["name"]: item for item in rows}
    require(len(by_name) == len(rows), "Duplicate asset names")
    for name, item in by_name.items():
        require(item["state"] == "uploaded" and item["size"] > 0 and
                re.fullmatch(r"sha256:[a-f0-9]{64}", item.get("digest") or ""), f"Incomplete asset: {name}")
    return by_name


def matches(path, asset):
    return path.is_file() and path.stat().st_size == asset["size"] and "sha256:" + sha(path) == asset["digest"]


def fetch_asset(path, asset):
    if not path.exists():
        data = run("gh", "api", f"repos/{REPO}/releases/assets/{asset['id']}",
                   "-H", "Accept: application/octet-stream")
        require(len(data) == asset["size"] and "sha256:" + hashlib.sha256(data).hexdigest() == asset["digest"],
                f"Download verification failed: {path.name}")
        save_once(path, data)
    require(matches(path, asset), f"Local and remote files differ: {path.name}")


def sign_mac(assets, version, key):
    for arch in MAC_ARCH:
        path = assets / f"BDL_{version}_{arch}.app.tar.gz"
        if (assets / (path.name + ".sig")).exists():
            continue
        require(key and key.is_file(), "Pass the updater key file when staging new Mac bundles")
        env = {k: v for k, v in os.environ.items()
               if not k.upper().startswith(("TAURI_SIGNING_", "GH_", "GITHUB_", "NODE_OPTIONS", "NODE_PATH"))}
        env["CI"] = "true"
        run("node", DESKTOP / "node_modules/@tauri-apps/cli/tauri.js", "signer", "sign",
            "--private-key-path", key, "--app-version", version, path, env=env, stderr=subprocess.PIPE)


def verify_packages(assets, version):
    for name in cli_files(version):
        expected = f"{sha(assets / name)}  {name}"
        require((assets / (name + ".sha256")).read_text().strip() == expected, f"CLI checksum mismatch: {name}")
    target = run("node", "scripts/cargo-target.mjs").decode().strip()
    run("cargo", "run", "--locked", "-p", "bdl-cli", "--example", "verify_updates", "--",
        *(assets / name for name in sorted(set(updater_targets(version).values()))),
        env={**os.environ, "CARGO_TARGET_DIR": target})


def generate_manifest(assets, release, version):
    url = f"https://github.com/{REPO}/releases/download/v{version}/"
    document = {"version": version, "notes": release["body"].strip(), "pub_date": release["created_at"],
                "platforms": {k: {"url": url + name, "signature": (assets / (name + ".sig")).read_text().strip()}
                              for k, name in updater_targets(version).items()}}
    save_once(assets / "latest.json", (json.dumps(document, ensure_ascii=False, indent=2) + "\n").encode())


def missing_assets(assets, expected, uploaded):
    require(set(uploaded) <= expected, "Unexpected release assets")
    for name, item in uploaded.items():
        require(matches(assets / name, item), f"Refusing to replace {name}")
    return expected - set(uploaded)


def finalize(args):
    tag = args.tag
    require(re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+", tag), "Expected a stable tag")
    version = tag[1:]
    run("node", "scripts/verify-release-tag.mjs", tag)
    commit = check_tag(tag, args.run)
    release = draft(tag, commit)
    uploaded = asset_index(release)
    local, expected = expected_assets(version)
    workstation = local | {n + ".sig" for n in local if n.endswith(".app.tar.gz")} | {"latest.json"}
    cloud = expected - workstation
    require(cloud <= uploaded.keys() <= expected, "Check cloud packages and signing outputs before finalizing")

    mac = args.mac_dir.resolve(strict=True)
    verify_mac_receipt(mac, commit, version)
    output = args.output.resolve()
    if args.publish:
        require((output / "identity.json").is_file(), "Verify and stage the release first")
    require(not output.is_relative_to(ROOT) and not output.is_relative_to(mac), "Use a separate release directory")
    assets = output / "assets"
    assets.mkdir(parents=True, exist_ok=True)
    identity = dict(repo=REPO, tag=tag, commit=commit, run=args.run, release=release["id"],
                    mac=sha(mac / "_receipt.json"), cloud={n: uploaded[n]["digest"] for n in sorted(cloud)})
    save_once(output / "identity.json", json.dumps(identity, indent=2).encode())
    for name in sorted(cloud):
        fetch_asset(assets / name, uploaded[name])
    for name in sorted(local):
        save_once(assets / name, (mac / name).read_bytes())
    verify_archives(assets, version)
    sign_mac(assets, version, args.key)
    verify_packages(assets, version)
    generate_manifest(assets, release, version)
    print("Verified 4 CLI archives, 6 signed updates and 10 updater targets.", flush=True)

    current = draft(tag, commit)
    require(current["id"] == release["id"], "Release identity changed")
    missing = missing_assets(assets, expected, asset_index(current))
    if args.stage and missing:
        run("gh", "release", "upload", tag, "--repo", REPO, *(assets / n for n in sorted(missing)))
        current = draft(tag, commit)
        require(current["id"] == release["id"], "Release identity changed during upload")
        missing = missing_assets(assets, expected, asset_index(current))
    require(not missing or not (args.stage or args.publish), f"Missing assets: {sorted(missing)}")
    if args.publish:
        require(commit == check_tag(tag, args.run), "Tag changed")
        latest = api("releases/latest")
        require(tuple(map(int, latest["tag_name"][1:].split("."))) < tuple(map(int, version.split("."))),
                "Latest release already at or above this version")
        current = api(f"releases/{release['id']}")
        validate_draft(current, tag, commit)
        require(not missing_assets(assets, expected, asset_index(current)), "Release asset set changed")
        result = api(f"releases/{release['id']}", "-X", "PATCH",
                     "-F", "draft=false", "-F", "prerelease=false", "-f", "make_latest=true")
        require(not result["draft"] and not result["prerelease"] and result["tag_name"] == tag,
                "Check publication status in GitHub")
        current = api("releases/latest")
        require(current["id"] == release["id"] and not missing_assets(assets, expected, asset_index(current)),
                "Published release needs verification")
    print(f"{tag} release {release['id']} draft={current['draft']} assets={len(current['assets'])}/{len(expected)}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tag", required=True)
    parser.add_argument("--run", required=True, type=int, help="Successful Release workflow run ID")
    parser.add_argument("--mac-dir", required=True, type=Path, help="Collected Mac files with original receipts")
    parser.add_argument("--output", required=True, type=Path, help="Dedicated persistent verification directory")
    parser.add_argument("--key", type=Path, help="Local Tauri updater key file for initial signing")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--stage", action="store_true", help="Attach verified files, leave the release in draft")
    mode.add_argument("--publish", action="store_true", help="Publish the previously verified, complete draft")
    args = parser.parse_args()
    try:
        finalize(args)
    except subprocess.CalledProcessError as error:
        sys.exit(f"{error.cmd[0]} failed ({error.returncode}). Check the release state before resuming.")
    except (OSError, KeyError, ValueError, tarfile.TarError) as error:
        sys.exit(f"Release verification failed: {error}")


if __name__ == "__main__":
    main()
