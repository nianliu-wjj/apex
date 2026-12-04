//! Compact 12-byte terminal cell representation with sparse side-table support.

const CODEPOINT_MASK: u32 = 0x001F_FFFF;
const WIDTH_SHIFT: u32 = 21;
const WIDTH_MASK: u32 = 0b11 << WIDTH_SHIFT;
const COMBINED_BIT: u32 = 1 << 23;
const FLAGS_SHIFT: u32 = 24;

/// Packed text styling bitflags stored in the upper byte of [`Cell::content`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct CellFlags(u8);

impl CellFlags {
    /// No styling flags.
    pub const NONE: Self = Self(0);
    /// Bold intensity.
    pub const BOLD: Self = Self(1 << 0);
    /// Italic slant.
    pub const ITALIC: Self = Self(1 << 1);
    /// Underline decoration.
    pub const UNDERLINE: Self = Self(1 << 2);
    /// Reverse video (swap fg/bg).
    pub const INVERSE: Self = Self(1 << 3);

    /// Returns the union of two flag masks.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Returns whether all bits in `flag` are set.
    #[must_use]
    pub const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0
    }

    /// Raw packed byte value.
    #[must_use]
    pub const fn bits(self) -> u8 {
        self.0
    }

    /// Reconstructs flags from a raw byte.
    #[must_use]
    pub const fn from_bits(bits: u8) -> Self {
        Self(bits)
    }
}

/// Compact 12-byte terminal cell (零不变量 POD 豁免: fixed 12-byte ABI layout for instanced GPU upload).
///
/// `content` bit layout:
/// - bits `0..=20`: Unicode scalar value (`u21`)
/// - bits `21..=22`: display width (`0`, `1`, or `2` columns)
/// - bit `23`: `1` when extended grapheme/hyperlink data lives in the sparse side table
/// - bits `24..=31`: [`CellFlags`]
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    /// Packed codepoint, display width, combined-table marker, and style flags.
    pub content: u32,
    /// Packed RGBA foreground color (`0xRRGGBBAA`).
    pub fg: u32,
    /// Packed RGBA background color (`0xRRGGBBAA`).
    pub bg: u32,
}

const _: () = assert!(std::mem::size_of::<Cell>() == 12);

impl Default for Cell {
    fn default() -> Self {
        Self::blank(0xE6ED_F3FF, 0x0D11_17FF)
    }
}

impl Cell {
    /// Creates an empty space cell with the specified packed colors.
    #[must_use]
    pub const fn blank(fg: u32, bg: u32) -> Self {
        Self::from_char(' ', 1, CellFlags::NONE, fg, bg)
    }

    /// Packs a Unicode scalar, display width (`0..=2`), style flags, and colors into 12 bytes.
    #[must_use]
    pub const fn from_char(ch: char, width: u8, flags: CellFlags, fg: u32, bg: u32) -> Self {
        let w = if width > 2 { 2 } else { width } as u32;
        let content = ((ch as u32) & CODEPOINT_MASK)
            | ((w << WIDTH_SHIFT) & WIDTH_MASK)
            | ((flags.bits() as u32) << FLAGS_SHIFT);
        Self { content, fg, bg }
    }

    /// Returns the base Unicode character stored in this cell.
    #[must_use]
    pub fn ch(self) -> char {
        char::from_u32(self.content & CODEPOINT_MASK).unwrap_or(' ')
    }

    /// Returns the terminal column width (`0`, `1`, or `2`).
    #[must_use]
    pub const fn width(self) -> u8 {
        ((self.content & WIDTH_MASK) >> WIDTH_SHIFT) as u8
    }

    /// Returns whether this cell has an entry in the sparse extended side table.
    #[must_use]
    pub const fn has_extended(self) -> bool {
        (self.content & COMBINED_BIT) != 0
    }

    /// Marks this cell as referencing sparse extended data.
    #[must_use]
    pub const fn with_extended(mut self) -> Self {
        self.content |= COMBINED_BIT;
        self
    }

    /// Returns the packed [`CellFlags`].
    #[must_use]
    pub const fn flags(self) -> CellFlags {
        CellFlags::from_bits((self.content >> FLAGS_SHIFT) as u8)
    }
}

/// Sparse side-table entry storing combining marks or OSC-8 hyperlink metadata off the hot 12B grid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtendedCell {
    grapheme: String,
    hyperlink: Option<String>,
}

impl ExtendedCell {
    /// Creates a side-table entry for a multi-codepoint grapheme cluster and optional hyperlink.
    #[must_use]
    pub fn new(grapheme: impl Into<String>, hyperlink: Option<String>) -> Self {
        Self {
            grapheme: grapheme.into(),
            hyperlink,
        }
    }

    /// Returns the full grapheme cluster text.
    #[must_use]
    pub fn grapheme(&self) -> &str {
        &self.grapheme
    }

    /// Returns the optional sanitized hyperlink target.
    #[must_use]
    pub fn hyperlink(&self) -> Option<&str> {
        self.hyperlink.as_deref()
    }
}
