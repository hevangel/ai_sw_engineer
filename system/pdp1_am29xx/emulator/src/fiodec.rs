//! FIO-DEC, the PDP-1 typewriter and paper-tape character code.
//!
//! Six-bit codes; 072 shifts to lower case and 074 to upper case, so a
//! character's meaning depends on the case last shifted to. The tables are
//! SIMH's (`PDP1/pdp1_stddev.c`, X11-style licence, Robert M Supnik), used
//! so that text typed on this emulator, on SIMH and on the RTL bench in
//! ai_hw_engineer produces the same codes.
//! ASSUMPTION (emulator A4): SIMH's tables and ASCII stand-ins.

/// Lower case shift.
pub const LC: u8 = 0o72;
/// Upper case shift.
pub const UC: u8 = 0o74;
/// Carriage return.
pub const CR: u8 = 0o77;
/// Black ribbon.
pub const BLACK: u8 = 0o34;
/// Red ribbon.
pub const RED: u8 = 0o35;

const U: u16 = 0o100; // upper case only
const B: u16 = 0o200; // either case

/// ASCII to FIO-DEC: low six bits are the code, `U` marks an upper-case
/// character, `B` one that prints in either case, 0 no key.
#[rustfmt::skip]
const ASCII_TO_FIODEC: [u16; 128] = [
    0, 0, 0, 0, 0, 0, 0, 0,
    B + 0o75, B + 0o36, B + 0o77, 0, B + 0o13, B + 0o77, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0,
    B, U + 0o05, U + 0o01, U + 0o04, 0, 0, U + 0o06, U + 0o02,
    0o57, 0o55, U + 0o73, U + 0o54, 0o33, 0o54, 0o73, 0o21,
    0o20, 0o01, 0o02, 0o03, 0o04, 0o05, 0o06, 0o07,
    0o10, 0o11, 0, 0, U + 0o07, U + 0o33, U + 0o10, U + 0o21,
    0o40, U + 0o61, U + 0o62, U + 0o63, U + 0o64, U + 0o65, U + 0o66, U + 0o67,
    U + 0o70, U + 0o71, U + 0o41, U + 0o42, U + 0o43, U + 0o44, U + 0o45, U + 0o46,
    U + 0o47, U + 0o50, U + 0o51, U + 0o22, U + 0o23, U + 0o24, U + 0o25, U + 0o26,
    U + 0o27, U + 0o30, U + 0o31, U + 0o57, 0o56, U + 0o55, U + 0o11, U + 0o40,
    U + 0o20, 0o61, 0o62, 0o63, 0o64, 0o65, 0o66, 0o67,
    0o70, 0o71, 0o41, 0o42, 0o43, 0o44, 0o45, 0o46,
    0o47, 0o50, 0o51, 0o22, 0o23, 0o24, 0o25, 0o26,
    0o27, 0o30, 0o31, 0, U + 0o56, 0, U + 0o03, B + 0o75,
];

/// FIO-DEC to ASCII: index `code | 0o100` in upper case; 0 = no character.
#[rustfmt::skip]
const FIODEC_TO_ASCII: [u8; 128] = [
    b' ', b'1', b'2', b'3', b'4', b'5', b'6', b'7',
    b'8', b'9', 0x00, 0x0c, 0x00, 0x00, 0x00, 0x00,
    b'0', b'/', b's', b't', b'u', b'v', b'w', b'x',
    b'y', b'z', 0x00, b',', 0x00, 0x00, 0x09, 0x00,
    b'@', b'j', b'k', b'l', b'm', b'n', b'o', b'p',
    b'q', b'r', 0x00, 0x00, b'-', b')', b'\\', b'(',
    0x00, b'a', b'b', b'c', b'd', b'e', b'f', b'g',
    b'h', b'i', 0x00, b'.', 0x00, 0x08, 0x00, 0x0a,
    b' ', b'"', b'\'', b'~', b'#', b'!', b'&', b'<',
    b'>', b'^', 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    b'`', b'?', b'S', b'T', b'U', b'V', b'W', b'X',
    b'Y', b'Z', 0x00, b'=', 0x00, 0x00, 0x09, 0x00,
    b'_', b'J', b'K', b'L', b'M', b'N', b'O', b'P',
    b'Q', b'R', 0x00, 0x00, b'+', b']', b'|', b'[',
    0x00, b'A', b'B', b'C', b'D', b'E', b'F', b'G',
    b'H', b'I', 0x00, b'*', 0x00, 0x08, 0x00, 0x0a,
];

/// Translates typed ASCII to the FIO-DEC codes the keyboard sends, with a
/// case shift before any key in the other case, as SIMH's `tti_svc` does.
/// Rubout types as backspace. Keys with no FIO-DEC code are dropped.
#[derive(Clone, Debug, Default)]
pub struct Keyboard {
    upper: bool,
}

impl Keyboard {
    pub fn new() -> Self {
        Self::default()
    }

    /// Codes for one typed character (zero, one or two codes).
    pub fn key(&mut self, ch: u8) -> Vec<u8> {
        let ch = if ch & 0x7f == 0x7f {
            b'\x08'
        } else {
            ch & 0x7f
        };
        let t = ASCII_TO_FIODEC[ch as usize];
        if t == 0 {
            return Vec::new();
        }
        let code = (t & 0o77) as u8;
        let upper = t & U != 0;
        if t & B != 0 || upper == self.upper {
            vec![code]
        } else {
            self.upper = upper;
            vec![if upper { UC } else { LC }, code]
        }
    }

    /// Codes for a string.
    pub fn text(&mut self, s: &[u8]) -> Vec<u8> {
        s.iter().flat_map(|&c| self.key(c)).collect()
    }
}

/// Prints FIO-DEC codes as ASCII text, holding case and ribbon state as the
/// typewriter does. Carriage return prints as CR LF, as on SIMH.
#[derive(Clone, Debug, Default)]
pub struct Printer {
    upper: bool,
}

impl Printer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn code(&mut self, code: u8, out: &mut Vec<u8>) {
        match code & 0o77 {
            UC => self.upper = true,
            LC => self.upper = false,
            BLACK | RED => {}
            CR => out.extend_from_slice(b"\r\n"),
            c => {
                let a = FIODEC_TO_ASCII[(c | if self.upper { 0o100 } else { 0 }) as usize];
                if a != 0 {
                    out.push(a);
                }
            }
        }
    }

    pub fn codes(&mut self, codes: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        for &c in codes {
            self.code(c, &mut out);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_with_case_shifts() {
        // `;` has no FIO-DEC code in SIMH's table; it is dropped.
        let text = b"Hello, World 123 (a+b)=c x|y";
        let codes = Keyboard::new().text(text);
        assert_eq!(&codes[..3], &[UC, 0o70, LC]);
        assert_eq!(Printer::new().codes(&codes), text.to_vec());
    }

    #[test]
    fn carriage_return_and_rubout() {
        let mut k = Keyboard::new();
        assert_eq!(k.key(b'\r'), vec![CR]);
        assert_eq!(k.key(0x7f), vec![0o75]);
        assert!(k.key(b'{').is_empty());
        assert!(k.key(b';').is_empty());
        assert_eq!(Printer::new().codes(&[CR]), b"\r\n".to_vec());
    }
}
