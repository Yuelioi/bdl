"""Exercise the publication contract without a workstation, credentials or network."""

import importlib.util
import unittest
from pathlib import Path
from unittest.mock import MagicMock, Mock, patch

from release_channels import CHANNELS, public_sources


spec = importlib.util.spec_from_file_location("sync", Path(__file__).with_name("sync-software-site.py"))
sync = importlib.util.module_from_spec(spec)
spec.loader.exec_module(sync)


def source(kind, url=None, *, mode="file", gated=False):
    return {"kind": kind, "delivery": {"mode": mode, "authenticationRequired": gated, "url": url}}


class PublicationTests(unittest.TestCase):
    def setUp(self):
        self.path = "Yuelioi/bdl/releases/download/v1.0.0/BDL.exe"
        self.official = "https://github.com/" + self.path
        self.proxy = "https://gh-proxy.com/" + self.official
        self.slot = {"platform": "windows", "architecture": "amd64", "primary": "BDL.exe",
                     "sha256": "a" * 64, "size": 128, "github_url": self.official}
        self.release = {"tag_name": "v1.0.0", "draft": False, "prerelease": False, "id": 1,
                        "body": "First\nSecond", "assets": []}
        self.sources = [source("github", self.official), source("hosted", mode="session", gated=True),
                        source("external_link", self.proxy)]
        self.site = {"release": {"version": "1.0.0", "fileName": "BDL.exe", "sizeBytes": 128,
                                 "sha256": self.slot["sha256"]},
                     "releaseNotes": "First\r\nSecond", "sources": self.sources}
        self.publisher = Mock(REPO="Yuelioi/bdl", DISTRIBUTION_ORIGIN="https://site.test")
        self.publisher.render_slots.return_value = [self.slot]
        self.publisher.request_json.return_value = self.site

    def matches(self):
        return sync.site_matches(self.publisher, [self.slot], self.release)

    def test_probes_cover_exactly_the_public_file_sources(self):
        self.assertEqual({base + self.path for base in CHANNELS.values()}, {self.official, self.proxy})
        self.assertEqual(public_sources(self.official), {("github", self.official), ("external_link", self.proxy)})
        self.assertTrue(self.matches())
        with self.assertRaises(ValueError):
            public_sources("https://github.com/other/app/releases/download/v1.0.0/BDL.exe")

    def test_omitted_extra_or_gated_routes_do_not_count_as_synchronized(self):
        for sources in [
            self.sources[:-1], self.sources[1:], self.sources[::2],
            self.sources + [source("cloud_drive", "https://drive.test/share", mode="browser")],
            self.sources + [source("external_link", "https://retired.test/" + self.official)],
            self.sources + [self.sources[0]],
            self.sources[:-1] + [source("external_link", self.proxy, gated=True)],
            self.sources[:-1] + [source("external_link", self.proxy, mode="browser")],
        ]:
            with self.subTest(sources=sources):
                self.site["sources"] = sources
                self.assertFalse(self.matches())

    def test_protects_newer_versions_and_same_version_bytes(self):
        self.site["releaseNotes"] = "Older notes"
        self.assertFalse(self.matches())
        self.site["release"]["version"] = "1.0.1"
        with self.assertRaises(ValueError):
            self.matches()
        self.site["release"].update(version="1.0.0", sha256="b" * 64)
        with self.assertRaises(ValueError):
            self.matches()

    def test_current_release_needs_no_secrets_or_writes(self):
        self.publisher.request_json.side_effect = [self.release, self.site]
        sync.sync(self.publisher, None, True, "v1.0.0")
        self.publisher.load_env.assert_not_called()
        self.publisher.publish_packages.assert_not_called()

    def test_verification_failure_or_changed_release_blocks_publication(self):
        self.publisher.load_env.return_value = {"DISTRIBUTION_TOKEN": None}
        self.site["release"]["version"] = "0.9.0"
        for error in [OSError("unreachable"), None]:
            with self.subTest(error=error), patch.object(sync.subprocess, "run", side_effect=error) as verify:
                self.publisher.request_json.side_effect = [
                    self.release, self.site, {**self.release, "body": "changed during verification"},
                ]
                with self.assertRaises(OSError if error else ValueError):
                    sync.sync(self.publisher, MagicMock(spec=Path), True, "v1.0.0")
                verify.assert_called_once()
                self.publisher.publish_packages.assert_not_called()

    def test_publish_only_after_verification_then_recheck_sources(self):
        old = {"release": {"version": "0.9.0"}}
        self.publisher.request_json.side_effect = [self.release, old, self.release, old, self.site]
        self.publisher.load_env.return_value = {"DISTRIBUTION_TOKEN": None}
        folder = MagicMock(spec=Path)
        with patch.object(sync.subprocess, "run") as verify:
            sync.sync(self.publisher, folder, True, "v1.0.0")
            verify.assert_called_once()
        self.publisher.publish_packages.assert_called_once_with(
            "1.0.0", self.release, [self.slot], folder / "1.0.0", self.publisher.DEFAULT_SECRETS,
        )
        self.assertEqual(self.publisher.request_json.call_count, 5)


if __name__ == "__main__":
    unittest.main()
