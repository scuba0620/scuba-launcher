"""Offline checks for the experimental 2.0.1 profile. No game, SDK or Wine required."""
import hashlib
from pathlib import Path
import runpy
import tempfile
import unittest
from unittest.mock import patch
from zipfile import ZipFile

helper = runpy.run_path(str(Path(__file__).with_name("proton.py")))
profile, install = helper["profile"], helper["install_sdk"]


class Profile(unittest.TestCase):
    def test_scoped(self):
        old = {"DXVK_NVAPI_DRS_SETTINGS": "0x1234=9,0x001abc0f=0", "WINEDLLOVERRIDES": "x,d3dcompiler_47=b"}
        env = profile(old, compiler=True)
        self.assertEqual(env["DXVK_NVAPI_DRS_SETTINGS"], "0x1234=9,0x001ABC0F=0x80000000")
        self.assertEqual(env["WINEDLLOVERRIDES"], "x=b;d3dcompiler_47=n")
        self.assertEqual(old["WINEDLLOVERRIDES"], "x,d3dcompiler_47=b")
        self.assertEqual(profile(env, compiler=True), env)
        self.assertNotIn("DXVK_HDR", env)
        self.assertNotIn("SUSPECT_ALLOW_TREE_TESSELLATION", env)

    def test_hdr_modes(self):
        self.assertEqual(profile({}, wayland=True)["PROTON_ENABLE_WAYLAND"], "1")
        self.assertNotIn("PROTON_ENABLE_HDR", profile({}, wayland=True))
        env = profile({}, legacy_hdr=True, trees=True)
        for key in ["PROTON_ENABLE_WAYLAND", "PROTON_ENABLE_HDR", "DXVK_HDR", "SUSPECT_ALLOW_TREE_TESSELLATION"]:
            self.assertEqual(env[key], "1")

    def test_exact_pins(self):
        self.assertEqual(len(helper["FILES"]), 12)
        self.assertEqual(sum(name.endswith(".dll") for _, name, _, _ in helper["FILES"]), 9)

    def test_install_fails_closed(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / "victory-suspect.exe").touch()
            sdk = root / "sdk.zip"
            pins = [("a", "dlss/a", 1, hashlib.sha256(b"a").hexdigest()),
                    ("b", "streamline/b", 1, hashlib.sha256(b"b").hexdigest())]
            with patch.dict(install.__globals__, FILES=pins):
                for payload in [b"c", b"b"]:
                    with ZipFile(sdk, "w") as archive:
                        archive.writestr("SDK/a", b"a")
                        archive.writestr("SDK/b", payload)
                        archive.writestr("../outside", b"never extracted")
                    if payload == b"c":
                        with self.assertRaises(ValueError):
                            install(sdk, root)
                        self.assertFalse((root / "dlss").exists())
                    else:
                        install(sdk, root)
                        install(sdk, root)
                        self.assertEqual((root / "dlss/a").read_bytes(), b"a")
                        (root / "dlss/a").write_bytes(b"x")
                        with self.assertRaises(ValueError):
                            install(sdk, root)
                        self.assertEqual((root / "dlss/a").read_bytes(), b"x")


if __name__ == "__main__":
    unittest.main()
