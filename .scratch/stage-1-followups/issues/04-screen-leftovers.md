# Screen leftovers

Status: needs-triage

- When the window stays open after a refused close, a review that the save-all did store can still show a stale "not saved" line.
- After one close warning, a later refused close closes at once until a close succeeds (`warned` never expires).
- Opening the list: `Io` and SQL `DiskFull` errors get the "close other programs" advice; the details name the real cause.
- The daily copy runs before the window shows: about 1 s of the first start of the day with 300 own covers. A cold disk may pass the 2 s target.
