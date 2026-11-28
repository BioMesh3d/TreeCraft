# Handoff

Pictures 85-112 done; the manual link is https://mangoesart.github.io/TreeCraft/ (2026-11-28).

Check 123 (locked file):
- target\debug\TreeCraft.exe was running (the person's open TreeCraft, pid 30552), so cargo couldn't replace it.
- Fixed without closing it: the running file was renamed to TreeCraft.running-20261128-105638.exe (Windows allows renaming a running exe). After that, cargo build and rebuild_check both passed.
- If it happens again, do the same: rename the running exe in target\debug, then rebuild. Don't kill the person's process.
- No code change was needed; 39 tests pass.

Still unverified: mechanics behavior against the original (needs measurement); the spine-walk formulas and radius taper (unk_cb364103d504cff6).
