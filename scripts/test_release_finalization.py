import hashlib
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import finalize_release as release


class ReleaseTest(unittest.TestCase):
    version = "2.3.4"
    tag = "v2.3.4"
    commit = "7" * 40

    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name).resolve()

    def test_mac_receipt_binds_files_and_commit_to_original_job(self):
        names, _ = release.expected_assets(self.version)
        build = json.dumps({"id": "test", "commit": self.commit}).encode()
        (self.root / "_build.json").write_bytes(build)
        files = []
        for name in names:
            path = self.root / name
            path.write_bytes(name.encode())
            files.append({"name": name, "sha256": release.sha(path), "size": path.stat().st_size})
        receipt = {"id": "test", "code": 0, "commit": self.commit, "files": files,
                   "control": hashlib.sha256(build).hexdigest()}
        (self.root / "_receipt.json").write_text(json.dumps(receipt))
        release.verify_mac_receipt(self.root, self.commit, self.version)
        with self.assertRaises(ValueError):
            release.verify_mac_receipt(self.root, "8" * 40, self.version)
        path.write_bytes(b"x" * path.stat().st_size)
        with self.assertRaises(ValueError):
            release.verify_mac_receipt(self.root, self.commit, self.version)

    def test_staging_only_resumes_for_matching_bytes(self):
        expected = {"a", "b"}
        path = self.root / "a"
        path.write_bytes(b"pkg")
        uploaded = {"a": {"digest": "sha256:" + release.sha(path), "size": 3}}
        self.assertEqual(release.missing_assets(self.root, expected, {}), expected)
        self.assertEqual(release.missing_assets(self.root, expected, uploaded), {"b"})
        with self.assertRaises(ValueError):
            release.missing_assets(self.root, {"b"}, uploaded)
        path.write_bytes(b"bad")
        with self.assertRaises(ValueError):
            release.missing_assets(self.root, expected, uploaded)

    def test_only_successful_matching_tag_run_can_stage(self):
        workflow = {"path": ".github/workflows/release.yml", "event": "push", "head_branch": self.tag,
                    "head_sha": self.commit, "conclusion": "success"}
        release.check_workflow(workflow, self.tag, self.commit)
        for key, value in [("path", "ci.yml"), ("head_sha", "4" * 40), ("event", "pull_request"),
                           ("head_branch", "main"), ("conclusion", "failure")]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                release.check_workflow({**workflow, key: value}, self.tag, self.commit)

    def test_refuses_published_or_conflicting_draft(self):
        docs = self.root / "docs/releases"
        docs.mkdir(parents=True)
        (docs / f"{self.tag}.md").write_text("# BDL\n\nNotes\n", encoding="utf8")
        draft = {"tag_name": self.tag, "target_commitish": self.commit, "draft": True,
                 "prerelease": False, "body": "Notes"}
        with patch.object(release, "ROOT", self.root):
            release.validate_draft(draft, self.tag, self.commit)
            for key, value in [("draft", False), ("tag_name", "v9.8.7"), ("body", "different"),
                               ("prerelease", True), ("target_commitish", "a" * 40)]:
                with self.subTest(key=key), self.assertRaises(ValueError):
                    release.validate_draft({**draft, key: value}, self.tag, self.commit)

    def test_updater_keeps_installer_formats_and_both_architectures(self):
        local, names = release.expected_assets(self.version)
        self.assertEqual(len(local), 8)
        self.assertEqual(len(names), 25)
        targets = release.updater_targets(self.version)
        for filename in set(targets.values()):
            self.assertIn(filename, names)
            self.assertIn(filename + ".sig", names)
            (self.root / (filename + ".sig")).write_text("sig-" + filename)
        release.generate_manifest(self.root, {"body": "Notes", "created_at": "2026-01-01T00:00:00Z"}, self.version)
        platforms = json.loads((self.root / "latest.json").read_bytes())["platforms"]
        self.assertEqual(set(platforms), {"darwin-x86_64", "darwin-aarch64", "darwin-x86_64-app", "darwin-aarch64-app",
                                          "linux-x86_64", "linux-x86_64-appimage", "linux-x86_64-deb",
                                          "windows-x86_64", "windows-x86_64-nsis", "windows-x86_64-msi"})
        for key, suffix in [("darwin-x86_64", "_x64.app.tar.gz"), ("darwin-aarch64", "_aarch64.app.tar.gz"),
                            ("linux-x86_64-appimage", ".AppImage"), ("linux-x86_64-deb", ".deb"),
                            ("windows-x86_64-nsis", ".exe"), ("windows-x86_64-msi", ".msi")]:
            entry = platforms[key]
            self.assertTrue(entry["url"].endswith(suffix))
            self.assertEqual(entry["signature"], "sig-" + entry["url"].split("/")[-1])


if __name__ == "__main__":
    unittest.main()
