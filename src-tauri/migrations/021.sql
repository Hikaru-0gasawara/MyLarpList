-- The Folders, which stand among the works of one type, or of everything, and hold the ones the person puts in them.
CREATE TABLE folder (
  id INTEGER PRIMARY KEY AUTOINCREMENT, -- never given twice: Back may still lead to one that was deleted
  media_type TEXT CHECK (media_type IN ('movie','series','anime','manga','book','comic','music','game','podcast','audiobook','board_game','video')), -- none: among everything
  name TEXT NOT NULL CHECK (trim(name) <> ''),
  icon TEXT, -- the name of a drawing of the screen, or a letter or an emoji; none: the one of its type
  color TEXT, -- #rrggbb; none: the one of the theme
  cover TEXT -- the file of a picture of the person; none: drawn from the works in it
);
CREATE TABLE folder_work (
  folder_id INTEGER NOT NULL REFERENCES folder(id) ON DELETE CASCADE,
  work_id INTEGER NOT NULL REFERENCES work(id) ON DELETE CASCADE,
  PRIMARY KEY (folder_id, work_id)
);
CREATE INDEX folder_work_work ON folder_work(work_id);
