import importlib.util
import argparse
from pathlib import Path
import plistlib
import tempfile
import types
import unittest
from unittest.mock import patch


SPECIFICATION = importlib.util.spec_from_file_location("build_app", Path(__file__).with_name("build-app.py"))
BUILD = importlib.util.module_from_spec(SPECIFICATION)
SPECIFICATION.loader.exec_module(BUILD)


class PackagingSafety(unittest.TestCase):
    def test_only_the_actual_running_bundle_blocks_replacement(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            bundle = root / "staged.app"
            executable = bundle / "Contents/MacOS/OpenWisperRust"
            executable.parent.mkdir(parents=True)
            executable.write_text("staged fixture")
            other = root / "running-app"
            other.write_text("different fixture")
            with patch.object(BUILD.subprocess, "run", return_value=types.SimpleNamespace(returncode=0, stdout=b"123\n")):
                with patch.object(BUILD, "running_executable", return_value=other):
                    BUILD.ensure_not_running(bundle)
                with patch.object(BUILD, "running_executable", return_value=executable):
                    with self.assertRaises(ValueError):
                        BUILD.ensure_not_running(bundle)
                with patch.object(BUILD, "running_executable", side_effect=ValueError("unknown")):
                    with self.assertRaises(ValueError):
                        BUILD.ensure_not_running(bundle)

    def test_output_name_stays_inside_dist(self):
        self.assertEqual(BUILD.bundle_name("Open Wisper Rust Next.app"), "Open Wisper Rust Next.app")
        for name in ("../foreign.app", "/tmp/foreign.app", "nested/foreign.app", ".app", "foreign", "foreign\\name.app", "foreign\n.app"):
            with self.assertRaises(argparse.ArgumentTypeError):
                BUILD.bundle_name(name)

    def test_process_probe_fails_closed(self):
        for returncode in (0, 2, 3):
            with patch.object(BUILD.subprocess, "run", return_value=types.SimpleNamespace(returncode=returncode)):
                with self.assertRaises(ValueError):
                    BUILD.ensure_not_running()
        with patch.object(BUILD.subprocess, "run", return_value=types.SimpleNamespace(returncode=1)):
            BUILD.ensure_not_running()

    def test_replacement_requires_owned_identity_and_no_symlinks(self):
        with tempfile.TemporaryDirectory() as temporary:
            bundle = Path(temporary) / "test.app"
            resources = bundle / "Contents/Resources"
            resources.mkdir(parents=True)
            marker = resources / ".open-wisper-rust-owned"
            marker.write_text(BUILD.OWNERSHIP)
            info = bundle / "Contents/Info.plist"
            with info.open("wb") as target:
                plistlib.dump({"CFBundleIdentifier": BUILD.IDENTIFIER}, target)
            BUILD.owned_bundle(bundle)
            alias = resources / "alias"
            alias.symlink_to(info)
            with self.assertRaises(ValueError):
                BUILD.owned_bundle(bundle)
            alias.unlink()
            marker.write_text("foreign bundle")
            with self.assertRaises(ValueError):
                BUILD.owned_bundle(bundle)
            marker.write_text(BUILD.OWNERSHIP)
            with info.open("wb") as target:
                plistlib.dump({"CFBundleIdentifier": "different.application"}, target)
            with self.assertRaises(ValueError):
                BUILD.owned_bundle(bundle)


if __name__ == "__main__":
    unittest.main()
