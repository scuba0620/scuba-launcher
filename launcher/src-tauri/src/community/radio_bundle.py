"""Package our private build without the shared Node runtime. Never run either installer.

Usage: python radio_bundle.py <our setup> <our build/payload.zip> <upstream setup>
The release is pinned in packages.rs. Rebuild and review both pins before upgrading.
"""
import hashlib
import sys
import zipfile
from pathlib import Path


def verified(filename, digest):
    data = Path(filename).read_bytes()
    if hashlib.sha256(data).hexdigest() != digest:
        raise ValueError(f"Unexpected build: {filename}")
    return data


ours = verified(sys.argv[1], "276861e6b08d74280bb5cd5405c5316af8b01f5f622d5eca5a63012848286e4d")
upstream = verified(sys.argv[3], "7be2d41eb5a03fd77779fdb0e3b287ce3f14d21a988234ef5e756f4eb92111fd")
payload = Path(sys.argv[2]).read_bytes()
with zipfile.ZipFile(sys.argv[2]) as archive:
    node = archive.getinfo("node.exe")
    if hashlib.sha256(archive.read(node)).hexdigest() != "833569f1bb586ea2e7547383f02b5f1fc3fb70fd9204399c40625603c3794588":
        raise ValueError("Unexpected Node runtime")
    off = node.header_offset
    data = off + 30 + sum(int.from_bytes(payload[i:i+2], "little") for i in [off+26, off+28])
    start = ours.index(payload) + data
    end = start + node.compress_size
    if (start, upstream.index(ours[start:end]), end-start) != (2857218, 2861295, 39896374):
        raise ValueError("Shared runtime layout changed")
Path(__file__).with_name("radio-suspect.dat").write_bytes(ours[:start] + ours[end:])
