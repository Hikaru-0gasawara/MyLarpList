# Restore edge cases

Status: needs-triage

- Covers of the current list that the restored list does not use stay on disk and go into every later copy (backup.rs `restore`).
- Restore accepts dates like "2026-1-4" from a hand-edited file; they break the string comparisons of the automatic dates.
- If `start()` fails to read right after a successful restore, a settings change already queued is built from the old settings.
