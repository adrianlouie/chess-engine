//! Basic chess types: Color, Piece, and square helpers.
//!
//! Conventions:
//! - Squares are `u8` numbered a1 = 0, b1 = 1, ... h8 = 63 (sq = rank * 8 + file).
//! - Color: White = 0, Black = 1.
//! - Pieces: Pawn, Knight, Bishop, Rook, Queen, King (indices 0..=5).

/// A square index 0..=63 (a1 = 0, h8 = 63).
pub type Square = u8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Color {
    White = 0,
    Black = 1,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Piece {
    Pawn = 0,
    Knight = 1,
    Bishop = 2,
    Rook = 3,
    Queen = 4,
    King = 5,
}

impl Color {
    /// Return the other color. Handy for "side to move flips" in make_move.
    pub fn opposite(self) -> Color {
        match self {
            Color::White => Color::Black,
            Color::Black => Color::White,
        }
    }
}

/// Build a square from file (0 = a .. 7 = h) and rank (0 = rank 1 .. 7 = rank 8).
pub fn make_square(file: u8, rank: u8) -> Square {
    rank * 8 + file
}

/// File (0..=7) of a square.
pub fn file_of(sq: Square) -> u8 {
    sq & 7 // same as sq % 8, since 8 is a power of two
}

/// Rank (0..=7) of a square.
pub fn rank_of(sq: Square) -> u8 {
    sq >> 3 // same as sq / 8
}

/// Algebraic name of a square, e.g. 0 -> "a1", 63 -> "h8".
pub fn square_to_string(sq: Square) -> String {
    let file = (b'a' + file_of(sq)) as char;
    let rank = (b'1' + rank_of(sq)) as char;
    format!("{file}{rank}")
}

/// Parse "e4" -> Some(28). Return None for anything malformed (used for FEN
/// en passant fields and UCI moves, so be strict about length and ranges).
pub fn square_from_str(s: &str) -> Option<Square> {
    let b = s.as_bytes();
    if b.len() != 2 {
        return None;
    }
    let (file, rank) = (b[0], b[1]);
    if !(b'a'..=b'h').contains(&file) || !(b'1'..=b'8').contains(&rank) {
        return None;
    }
    Some(make_square(file - b'a', rank - b'1'))
}

/// FEN / UCI character for a piece, e.g. (White, Knight) -> 'N', (Black, Knight) -> 'n'.
pub fn piece_to_char(color: Color, piece: Piece) -> char {
    let c = match piece {
        Piece::Pawn => 'p',
        Piece::Knight => 'n',
        Piece::Bishop => 'b',
        Piece::Rook => 'r',
        Piece::Queen => 'q',
        Piece::King => 'k',
    };
    match color {
        Color::White => c.to_ascii_uppercase(),
        Color::Black => c,
    }
}

/// Inverse of `piece_to_char`. Return None for characters that are not pieces.
pub fn piece_from_char(c: char) -> Option<(Color, Piece)> {
    let piece = match c.to_ascii_lowercase() {
        'p' => Piece::Pawn,
        'n' => Piece::Knight,
        'b' => Piece::Bishop,
        'r' => Piece::Rook,
        'q' => Piece::Queen,
        'k' => Piece::King,
        _ => return None,
    };
    let color = if c.is_ascii_uppercase() {
        Color::White
    } else {
        Color::Black
    };
    Some((color, piece))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn square_math() {
        assert_eq!(make_square(0, 0), 0); // a1
        assert_eq!(make_square(7, 7), 63); // h8
        assert_eq!(make_square(4, 3), 28); // e4
        for sq in 0..64 {
            assert_eq!(make_square(file_of(sq), rank_of(sq)), sq);
        }
    }

    #[test]
    fn square_names() {
        assert_eq!(square_to_string(0), "a1");
        assert_eq!(square_to_string(28), "e4");
        assert_eq!(square_to_string(63), "h8");
        for sq in 0..64 {
            assert_eq!(square_from_str(&square_to_string(sq)), Some(sq));
        }
    }

    #[test]
    fn square_parsing_rejects_junk() {
        for bad in ["", "e", "e44", "i1", "a9", "a0", "E4", "4e", "-"] {
            assert_eq!(square_from_str(bad), None, "{bad:?} should not parse");
        }
    }

    #[test]
    fn piece_chars_round_trip() {
        for color in [Color::White, Color::Black] {
            for piece in [
                Piece::Pawn,
                Piece::Knight,
                Piece::Bishop,
                Piece::Rook,
                Piece::Queen,
                Piece::King,
            ] {
                assert_eq!(piece_from_char(piece_to_char(color, piece)), Some((color, piece)));
            }
        }
        assert_eq!(piece_to_char(Color::White, Piece::Knight), 'N');
        assert_eq!(piece_to_char(Color::Black, Piece::Knight), 'n');
        assert_eq!(piece_from_char('x'), None);
        assert_eq!(piece_from_char('1'), None);
    }

    #[test]
    fn opposite_color() {
        assert_eq!(Color::White.opposite(), Color::Black);
        assert_eq!(Color::Black.opposite(), Color::White);
    }
}
