//! A small reader of tables: commas or semicolons, quotes, and line breaks inside them.

/// Rows and letters of a cell past these are of no list of works.
const ROWS: usize = 200_000;
const CELL: usize = 1 << 20;

#[derive(Debug, Default)]
pub struct Table {
    head: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

impl Table {
    /// None: too many rows, or a cell of a megabyte, as of a quote that never closes.
    pub fn read(text: &str) -> Option<Table> {
        let mut rows = records(text)?.into_iter();
        Some(Table { head: rows.next().unwrap_or_default().iter().map(|h| h.trim().to_owned()).collect(), rows: rows.collect() })
    }

    /// Its rows from the one that starts with this name on, which is their header.
    pub fn from(&self, first: &str) -> Option<Table> {
        let at = self.rows.iter().position(|r| r.first().is_some_and(|c| c.trim().eq_ignore_ascii_case(first)))?;
        Some(Table { head: self.rows[at].iter().map(|h| h.trim().to_owned()).collect(), rows: self.rows[at + 1..].to_vec() })
    }

    /// Whether every one of these columns is there.
    pub fn has(&self, names: &[&str]) -> bool {
        names.iter().all(|n| self.place(n).is_some())
    }

    pub fn place(&self, name: &str) -> Option<usize> {
        self.head.iter().position(|h| h.eq_ignore_ascii_case(name))
    }

    /// The name of a column.
    pub fn name(&self, at: usize) -> &str {
        self.head.get(at).map_or("", String::as_str)
    }

    /// The cell of the first column with this name, with no space around. Nothing when the row is short or the column is not there.
    pub fn cell<'a>(&self, row: &'a [String], name: &str) -> &'a str {
        self.place(name).map_or("", |at| cell(row, at))
    }
}

pub fn cell(row: &[String], at: usize) -> &str {
    row.get(at).map_or("", |c| c.trim())
}

/// A spreadsheet in Portuguese saves a table with semicolons.
fn separator(text: &str) -> char {
    let first = text.lines().next().unwrap_or_default();
    if first.matches(';').count() > first.matches(',').count() { ';' } else { ',' }
}

fn records(text: &str) -> Option<Vec<Vec<String>>> {
    let sep = separator(text);
    let (mut rows, mut row, mut cell, mut quoted) = (vec![], vec![], String::new(), false);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                cell.push('"');
            }
            '"' if quoted => quoted = false,
            // Only at the start of a cell: `5" screen` is not quoted.
            '"' if cell.is_empty() => quoted = true,
            c if c == sep && !quoted => row.push(std::mem::take(&mut cell)),
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' | '\r' if !quoted => {
                row.push(std::mem::take(&mut cell));
                push(&mut rows, std::mem::take(&mut row))?;
            }
            '\r' => cell.push('\n'),
            c => cell.push(c),
        }
        if cell.len() > CELL {
            return None;
        }
    }
    row.push(cell);
    push(&mut rows, row)?;
    Some(rows)
}

/// An empty line is no row.
fn push(rows: &mut Vec<Vec<String>>, row: Vec<String>) -> Option<()> {
    if row.iter().any(|c| !c.is_empty()) {
        rows.push(row);
    }
    (rows.len() <= ROWS).then_some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_hold_commas_quotes_and_lines() {
        let t = Table::read("Name,Year,Review\r\n\"Tea, \"\"late\"\"\",2001,\"One.\r\n\r\nTwo\"\r\n\r\nShort\r\n5\" disc,,").unwrap();
        assert!(t.has(&["name", "review"]) && !t.has(&["name", "rating"]));
        assert_eq!(t.rows.len(), 3);
        assert_eq!([t.cell(&t.rows[0], "name"), t.cell(&t.rows[0], "review"), t.cell(&t.rows[1], "year"), t.cell(&t.rows[2], "name")], ["Tea, \"late\"", "One.\n\nTwo", "", "5\" disc"]);
    }

    #[test]
    fn a_table_of_a_spreadsheet_may_have_semicolons() {
        let t = Table::read("Title;My Rating\nA, B;4,5\n").unwrap();
        assert_eq!([t.cell(&t.rows[0], "title"), t.cell(&t.rows[0], "my rating")], ["A, B", "4,5"]);
    }

    #[test]
    fn a_table_inside_a_table_is_found_by_its_first_name() {
        let t = Table::read("A list\nDate,Name\n2024-01-01,Mine\n\nPosition,Name\n1,Heat\n").unwrap();
        let films = t.from("Position").unwrap();
        assert_eq!((films.rows.len(), films.cell(&films.rows[0], "name")), (1, "Heat"));
        assert!(t.from("Nothing").is_none());
    }

    #[test]
    fn what_is_no_table_of_works_is_refused() {
        assert!(Table::read(&format!("a,b\n\"{}", "x".repeat(CELL + 1))).is_none());
        assert!(Table::read(&"a\n".repeat(ROWS + 2)).is_none());
        assert!(Table::read("").unwrap().rows.is_empty());
    }
}
