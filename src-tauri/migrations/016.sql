-- How long one time through a work really took, in minutes, when the person says so.
ALTER TABLE pass ADD COLUMN minutes INTEGER CHECK (minutes BETWEEN 1 AND 600000);
-- Two works that the person says belong together, such as a book and its movie. One row says it of both.
CREATE TABLE work_link (
  a INTEGER NOT NULL REFERENCES work(id) ON DELETE CASCADE,
  b INTEGER NOT NULL REFERENCES work(id) ON DELETE CASCADE,
  PRIMARY KEY (a, b),
  CHECK (a < b)
);
CREATE INDEX work_link_b ON work_link(b);
