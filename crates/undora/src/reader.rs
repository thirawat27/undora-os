//! Text in a picture that mixes a language of its own letters with English. Asked for both at
//! once, Tesseract reads เปิดไฟล์ as "Walwa"; so each language reads alone, and of two readings of
//! the same place the surer one counts.

/// A piece of text at its place in the picture: a word, or a letter in languages without spaces.
#[derive(Clone, Debug)]
struct Piece {
    /// Block, paragraph and line.
    line: [u32; 3],
    left: i32,
    right: i32,
    /// How sure it is, from 0 to 100.
    sure: f32,
    text: String,
    english: bool,
    /// Whether a space is before it.
    space: bool,
}

/// Reads what `tesseract … txt tsv` prints: a table of the pieces, and the text, of which only
/// the spaces are needed.
fn pieces(printed: &str, english: bool) -> Vec<Piece> {
    let (table, text): (Vec<&str>, Vec<&str>) =
        printed.lines().partition(|line| line.matches('\t').count() == 11);
    let text = text.join("\n");
    let mut rest = text.chars();
    let mut pieces: Vec<Piece> = table.into_iter().filter_map(|row| piece(row, english)).collect();
    for piece in &mut pieces {
        let mut started = false;
        for wanted in piece.text.chars() {
            for letter in rest.by_ref() {
                piece.space |= letter.is_whitespace() && !started;
                if letter == wanted {
                    started = true;
                    break;
                }
            }
        }
    }
    pieces
}

fn piece(row: &str, english: bool) -> Option<Piece> {
    let cells: Vec<&str> = row.split('\t').collect();
    let number = |index: usize| cells.get(index)?.parse::<i32>().ok();
    let text = cells.get(11)?.trim();
    if number(0)? != 5 || text.is_empty() {
        return None;
    }
    let left = number(6)?;
    Some(Piece {
        line: [2, 3, 4].map(|index| number(index).unwrap_or_default().unsigned_abs()),
        left,
        right: left + number(8)?,
        sure: cells[10].parse().ok()?,
        text: text.to_string(),
        english,
        space: false,
    })
}

/// Joins what the language of the person and English have read.
pub fn merge(own: &str, english: &str) -> String {
    let mut found = pieces(own, false);
    for mut word in pieces(english, true) {
        let same = |piece: &Piece| {
            let middle = (piece.left + piece.right) / 2;
            piece.line == word.line && (word.left..=word.right).contains(&middle)
        };
        let surest = found.iter().filter(|piece| same(piece)).map(|piece| piece.sure).reduce(f32::min);
        // What only English sees has to be clear; it is a line or a picture otherwise.
        if word.sure <= surest.unwrap_or(60.0) {
            continue;
        }
        let after = |piece: &Piece| (piece.line, piece.left) > (word.line, word.left);
        let place = found.iter().position(same).or_else(|| found.iter().position(after));
        let place = place.unwrap_or(found.len());
        word.space = found.get(place).filter(|piece| same(piece)).is_none_or(|piece| piece.space);
        let mut index = 0;
        let gone: Vec<bool> = found.iter().map(same).collect();
        found.retain(|_| {
            index += 1;
            !gone[index - 1]
        });
        found.insert(place, word);
    }
    let mut text = String::new();
    let mut before: Option<&Piece> = None;
    for piece in &found {
        text.push_str(match before {
            Some(last) if last.line[..2] != piece.line[..2] => "\n\n",
            Some(last) if last.line != piece.line => "\n",
            Some(last) if piece.space || (last.english && piece.english) => " ",
            _ => "",
        });
        text.push_str(&piece.text);
        before = Some(piece);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::merge;

    /// What Tesseract 5 printed for one picture.
    const THAI: &str = include_str!("../tests/reader/tha.txt");
    const ENGLISH: &str = include_str!("../tests/reader/eng.txt");

    #[test]
    fn the_surer_reading_counts() {
        assert_eq!(
            merge(THAI, ENGLISH),
            "สวัสดี Undora เปิดไฟล์ report.pdf แล้วกด Save\nError 404: ไม่พบหน้านี้ (not found)"
        );
        assert_eq!(merge("", ""), "");
        assert!(merge("", ENGLISH).starts_with("Undora Walwa report.pdf Save\nError 404:"));
    }
}
