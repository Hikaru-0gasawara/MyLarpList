# Small code cleanups

Status: needs-triage

- works.rs: the `FromSqlConversionFailure` column index is hard-coded to 0 (only the detail text of an error).
- topics.rs re-reads the topic table once per name.
- No test for the library order by `changed_at`.
- settings.rs `save()` unwraps serde_json on a non-UTF-8 backup path.
- Structurally bad tiers in the stored JSON reset every setting, not only the tiers.
- The `whole_sentence` test helper is repeated in five Rust modules.
- The four dialog commands have no automated test (native Windows dialogs).
