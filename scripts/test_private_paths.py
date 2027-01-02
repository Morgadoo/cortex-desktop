"""No binary that Git keeps holds the path of a person's home folder: a compiler writes the paths of its
computer into what it makes, and nobody reads that in a review. CI runs this in the job that always
runs, as a picture alone can bring one. It names the file and never the person."""

import pathlib
import re
import subprocess
import unittest

ROOT = pathlib.Path(__file__).resolve().parent.parent
# What follows is a name: `/home/` alone, as a program may say it, is nobody's.
HOME = re.compile(rb"(/home/|/Users/|[A-Za-z]:[\\/]Users[\\/])[^\x00-\x20\x7f/\\\"'<>:|*?{}$%]+")


def homes(data):
    """How many home paths a binary holds, also in the two bytes a letter that Windows uses; 0 for text."""
    if b"\0" not in data:
        return 0
    return max(len(HOME.findall(data)), len(HOME.findall(data.replace(b"\0", b""))))


class PrivatePaths(unittest.TestCase):
    def test_no_binary_in_git_holds_a_home_path(self):
        listed = subprocess.run(["git", "ls-files", "-z"], cwd=ROOT, capture_output=True, check=True).stdout.decode()
        files = [ROOT / name for name in listed.split("\0") if name]
        found = {str(f.relative_to(ROOT)): homes(f.read_bytes()) for f in files if f.is_file() and not f.is_symlink()}
        self.assertIn("src-tauri/crates/cortex-sandbox/wasm/js-runtime.wasm", found)
        held = [f"{name}: {count}" for name, count in found.items() if count]
        self.assertEqual(held, [], "home paths in binaries; for js-runtime.wasm, run scripts/build-js-runtime.sh")

    def test_every_kind_of_home_is_seen_and_nothing_else(self):
        for path in ("/home/ana/x", "/var/home/ana/x", "/Users/ana/x", "C:\\Users\\ana\\x", "C:/Users/ana/x"):
            self.assertEqual(homes(b"\0asm" + path.encode()), 1, path)
            self.assertEqual(homes(path.encode("utf-16-le")), 1, path)
        for path in ("/home/", "/cargo/registry/src", "/rustc/0/library", "/homely/x"):
            self.assertEqual(homes(b"\0asm" + path.encode() + b"\0"), 0, path)


if __name__ == "__main__":
    unittest.main()
