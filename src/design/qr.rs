//! QR codes, written after ISO/IEC 18004: bytes, error correction level M, versions 1 to 15.

use super::shape::{self, Path, Seg};

/// Words for error correction per block, and the blocks: (count, data words each).
const BLOCKS: [(usize, [(usize, usize); 2]); 15] = [
    (10, [(1, 16), (0, 0)]),
    (16, [(1, 28), (0, 0)]),
    (26, [(1, 44), (0, 0)]),
    (18, [(2, 32), (0, 0)]),
    (24, [(2, 43), (0, 0)]),
    (16, [(4, 27), (0, 0)]),
    (18, [(4, 31), (0, 0)]),
    (22, [(2, 38), (2, 39)]),
    (22, [(3, 36), (2, 37)]),
    (26, [(4, 43), (1, 44)]),
    (30, [(1, 50), (4, 51)]),
    (22, [(6, 36), (2, 37)]),
    (22, [(8, 37), (1, 38)]),
    (24, [(4, 40), (5, 41)]),
    (24, [(5, 41), (5, 42)]),
];
/// Middles of the small squares, for each version.
const MARKS: [&[usize]; 15] = [&[], &[6, 18], &[6, 22], &[6, 26], &[6, 30], &[6, 34], &[6, 22, 38], &[6, 24, 42], &[6, 26, 46], &[6, 28, 50], &[6, 30, 54], &[6, 32, 58], &[6, 34, 62], &[6, 26, 46, 66], &[6, 26, 48, 70]];

fn times(a: u8, b: u8) -> u8 {
    let (mut a, mut b, mut out) = (a as u16, b, 0u16);
    while b > 0 {
        if b & 1 == 1 {
            out ^= a;
        }
        a <<= 1;
        if a & 0x100 != 0 {
            a ^= 0x11d;
        }
        b >>= 1;
    }
    out as u8
}

/// Remainder of the data divided by the generator of this degree.
fn correction(data: &[u8], degree: usize) -> Vec<u8> {
    let mut generator = vec![1u8];
    let mut root = 1u8;
    for _ in 0..degree {
        let mut next = vec![0; generator.len() + 1];
        for (i, g) in generator.iter().enumerate() {
            next[i] ^= g;
            next[i + 1] ^= times(*g, root);
        }
        generator = next;
        root = times(root, 2);
    }
    let mut rest = data.to_vec();
    rest.resize(data.len() + degree, 0);
    for i in 0..data.len() {
        let lead = rest[i];
        for (k, g) in generator.iter().enumerate() {
            rest[i + k] ^= times(*g, lead);
        }
    }
    rest.split_off(data.len())
}

fn check_bits(value: u32, generator: u32, degree: u32) -> u32 {
    let mut rest = value << degree;
    for i in (0..32 - degree).rev() {
        if rest >> (i + degree) & 1 == 1 {
            rest ^= generator << i;
        }
    }
    value << degree | rest
}

pub struct Code {
    pub size: usize,
    dark: Vec<bool>,
}

fn flips(mask: usize, r: usize, c: usize) -> bool {
    match mask {
        0 => (r + c) % 2 == 0,
        1 => r % 2 == 0,
        2 => c % 3 == 0,
        3 => (r + c) % 3 == 0,
        4 => (r / 2 + c / 3) % 2 == 0,
        5 => r * c % 2 + r * c % 3 == 0,
        6 => (r * c % 2 + r * c % 3) % 2 == 0,
        _ => ((r + c) % 2 + r * c % 3) % 2 == 0,
    }
}

impl Code {
    pub fn at(&self, r: usize, c: usize) -> bool {
        self.dark[r * self.size + c]
    }

    /// How hard a code is to read; the lowest one is used.
    fn penalty(&self) -> usize {
        let n = self.size;
        let mut out = 0;
        for turned in [false, true] {
            let get = |a: usize, b: usize| if turned { self.at(b, a) } else { self.at(a, b) };
            for a in 0..n {
                let mut run = 1;
                for b in 1..=n {
                    if b < n && get(a, b) == get(a, b - 1) {
                        run += 1;
                    } else {
                        if run >= 5 {
                            out += run - 2;
                        }
                        run = 1;
                    }
                }
                for b in 0..n - 10 {
                    let word = (0..11).fold(0, |w, i| w << 1 | get(a, b + i) as u32);
                    if word == 0b10111010000 || word == 0b00001011101 {
                        out += 40;
                    }
                }
            }
        }
        for r in 0..n - 1 {
            for c in 0..n - 1 {
                let k = self.at(r, c);
                if k == self.at(r, c + 1) && k == self.at(r + 1, c) && k == self.at(r + 1, c + 1) {
                    out += 3;
                }
            }
        }
        let dark = self.dark.iter().filter(|d| **d).count();
        out + (dark * 20 / (n * n)).abs_diff(10) * 10
    }

    /// The code as one shape in a box of 1 × 1, without a margin. `round` draws dots.
    pub fn path(&self, round: bool) -> Path {
        let n = self.size;
        let k = 1.0 / n as f32;
        let mut out = Path::new();
        let corner = |r: usize, c: usize| (r < 7 && (c < 7 || c >= n - 7)) || (r >= n - 7 && c < 7);
        for r in 0..n {
            let mut c = 0;
            while c < n {
                if !self.at(r, c) || (round && corner(r, c)) {
                    c += 1;
                    continue;
                }
                let (x, y) = (c as f32 * k, r as f32 * k);
                if round {
                    out.extend(shape::ellipse(x + 0.04 * k, y + 0.04 * k, k * 0.92, k * 0.92, false));
                    c += 1;
                    continue;
                }
                let mut wide = 1;
                while c + wide < n && self.at(r, c + wide) {
                    wide += 1;
                }
                // A hair of overlap closes the seams between the rows.
                let (w, h) = (wide as f32 * k, k * if r + 1 < n { 1.02 } else { 1.0 });
                out.extend([Seg::Move([x, y]), Seg::Line([x + w, y]), Seg::Line([x + w, y + h]), Seg::Line([x, y + h]), Seg::Close]);
                c += wide;
            }
        }
        if round {
            for (r, c) in [(0, 0), (0, n - 7), (n - 7, 0)] {
                let (x, y) = (c as f32 * k, r as f32 * k);
                out.extend(shape::round_rect(x, y, 7.0 * k, 7.0 * k, 2.0 * k));
                // The opening runs the other way round, so that it stays empty.
                out.extend(shape::map(&shape::round_rect(x + k, y + k, 5.0 * k, 5.0 * k, 1.3 * k), |p| [2.0 * x + 7.0 * k - p[0], p[1]]));
                out.extend(shape::round_rect(x + 2.0 * k, y + 2.0 * k, 3.0 * k, 3.0 * k, 0.9 * k));
            }
        }
        out
    }
}

/// The smallest code that holds a text; none when it is too long.
pub fn encode(text: &str) -> Option<Code> {
    let bytes = text.as_bytes();
    let room = |v: usize| BLOCKS[v].1.iter().map(|b| b.0 * b.1).sum::<usize>();
    let version = (0..15).find(|v| (4 + if *v < 9 { 8 } else { 16 } + bytes.len() * 8).div_ceil(8) <= room(*v))?;
    let (degree, blocks) = BLOCKS[version];
    let mut bits: Vec<bool> = Vec::new();
    let mut push = |value: usize, n: usize| bits.extend((0..n).rev().map(|i| value >> i & 1 == 1));
    push(4, 4);
    push(bytes.len(), if version < 9 { 8 } else { 16 });
    bytes.iter().for_each(|b| push(*b as usize, 8));
    let all = room(version) * 8;
    bits.resize((bits.len() + 4).min(all).next_multiple_of(8).min(all), false);
    let mut words: Vec<u8> = bits.chunks(8).map(|c| c.iter().fold(0, |w, b| w << 1 | *b as u8)).collect();
    for fill in [0xec, 0x11].into_iter().cycle().take(room(version) - words.len()) {
        words.push(fill);
    }
    let mut parts: Vec<(&[u8], Vec<u8>)> = Vec::new();
    let mut rest = &words[..];
    for (count, len) in blocks {
        for _ in 0..count {
            let (part, more) = rest.split_at(len);
            parts.push((part, correction(part, degree)));
            rest = more;
        }
    }
    let longest = parts.iter().map(|p| p.0.len()).max()?;
    let mut stream: Vec<u8> = (0..longest).flat_map(|i| parts.iter().filter_map(move |p| p.0.get(i).copied())).collect();
    stream.extend((0..degree).flat_map(|i| parts.iter().map(move |p| p.1[i])));
    let n = 21 + version * 4;
    let mut fixed = vec![false; n * n];
    let mut base = Code { size: n, dark: vec![false; n * n] };
    let mut set = |r: usize, c: usize, on: bool| {
        fixed[r * n + c] = true;
        base.dark[r * n + c] = on;
    };
    for i in 0..n {
        set(6, i, i % 2 == 0);
        set(i, 6, i % 2 == 0);
    }
    for (r, c) in [(3i32, 3i32), (3, n as i32 - 4), (n as i32 - 4, 3)] {
        for y in -4..=4 {
            for x in -4..=4 {
                let (a, b) = (r + y, c + x);
                if (0..n as i32).contains(&a) && (0..n as i32).contains(&b) {
                    let d = y.abs().max(x.abs());
                    set(a as usize, b as usize, d != 2 && d != 4);
                }
            }
        }
    }
    let marks = MARKS[version];
    for &r in marks {
        for &c in marks {
            let last = n - 7;
            if (r == 6 && (c == 6 || c == last)) || (r == last && c == 6) {
                continue;
            }
            for y in 0..5 {
                for x in 0..5 {
                    set(r + y - 2, c + x - 2, y.abs_diff(2).max(x.abs_diff(2)) != 1);
                }
            }
        }
    }
    // Room for the format, the version and the one module that is always dark.
    for i in 0..9 {
        set(8, i, i == 6);
        set(i, 8, i == 6);
    }
    for i in 0..8 {
        set(8, n - 1 - i, false);
        set(n - 1 - i, 8, i == 7);
    }
    if version >= 6 {
        let word = check_bits(version as u32 + 1, 0x1f25, 12);
        for i in 0..18 {
            let on = word >> i & 1 == 1;
            set(i / 3, n - 11 + i % 3, on);
            set(n - 11 + i % 3, i / 3, on);
        }
    }
    let mut next = stream.iter().flat_map(|w| (0..8).rev().map(move |i| w >> i & 1 == 1));
    let mut right = n as i32 - 1;
    let mut up = true;
    while right > 0 {
        if right == 6 {
            right = 5;
        }
        for i in 0..n {
            let r = if up { n - 1 - i } else { i };
            for c in [right as usize, right as usize - 1] {
                if !fixed[r * n + c] {
                    base.dark[r * n + c] = next.next().unwrap_or(false);
                }
            }
        }
        up = !up;
        right -= 2;
    }
    (0..8)
        .map(|mask| {
            let mut code = Code { size: n, dark: base.dark.clone() };
            for r in 0..n {
                for c in 0..n {
                    if !fixed[r * n + c] && flips(mask, r, c) {
                        code.dark[r * n + c] ^= true;
                    }
                }
            }
            // Level M has the number 0.
            let word = check_bits(mask as u32, 0x537, 10) ^ 0x5412;
            for i in 0..15 {
                let on = word >> i & 1 == 1;
                let (r, c) = match i {
                    0..=5 => (i, 8),
                    6 | 7 => (i + 1, 8),
                    8 => (8, 7),
                    _ => (8, 14 - i),
                };
                code.dark[r * n + c] = on;
                let (r, c) = if i < 8 { (8, n - 1 - i) } else { (n - 15 + i, 8) };
                code.dark[r * n + c] = on;
            }
            code
        })
        .min_by_key(Code::penalty)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads a code the way a scanner does, sharing nothing with the writer but the tables.
    fn read(code: &Code) -> Option<String> {
        let n = code.size;
        let version = (n - 21) / 4;
        let mut word = 0;
        for i in 0..15 {
            let (r, c) = match i {
                0..=5 => (i, 8),
                6 | 7 => (i + 1, 8),
                8 => (8, 7),
                _ => (8, 14 - i),
            };
            word |= (code.at(r, c) as u32) << i;
        }
        let word = word ^ 0x5412;
        // The format must be one of the 32 valid words.
        let mask = (0..32u32).find(|f| check_bits(*f, 0x537, 10) == word)?;
        assert_eq!(mask >> 3, 0, "level M");
        let mark = |r: usize, c: usize| {
            let m = MARKS[version];
            let last = n - 7;
            m.iter().any(|a| m.iter().any(|b| !((*a == 6 && (*b == 6 || *b == last)) || (*a == last && *b == 6)) && r.abs_diff(*a) <= 2 && c.abs_diff(*b) <= 2))
        };
        let taken = |r: usize, c: usize| (r < 9 && (c < 9 || c >= n - 8)) || (r >= n - 8 && c < 9) || r == 6 || c == 6 || mark(r, c) || (version >= 6 && ((r < 6 && c >= n - 11) || (c < 6 && r >= n - 11)));
        let mut bits = Vec::new();
        let columns: Vec<usize> = (0..n).rev().filter(|c| *c != 6).collect();
        for (i, pair) in columns.chunks(2).enumerate() {
            for k in 0..n {
                let r = if i % 2 == 0 { n - 1 - k } else { k };
                for c in pair {
                    if !taken(r, *c) {
                        bits.push(code.at(r, *c) ^ flips(mask as usize, r, *c));
                    }
                }
            }
        }
        let words: Vec<u8> = bits.chunks_exact(8).map(|c| c.iter().fold(0, |w, b| w << 1 | *b as u8)).collect();
        let (degree, blocks) = BLOCKS[version];
        let sizes: Vec<usize> = blocks.iter().flat_map(|b| vec![b.1; b.0]).collect();
        let mut parts = vec![Vec::new(); sizes.len()];
        let mut at = 0;
        for i in 0..*sizes.iter().max()? {
            for (p, size) in parts.iter_mut().zip(&sizes) {
                if i < *size {
                    p.push(words[at]);
                    at += 1;
                }
            }
        }
        let mut data: Vec<u8> = Vec::new();
        for (p, size) in parts.iter_mut().zip(&sizes) {
            data.extend(&p[..*size]);
        }
        for _ in 0..degree {
            for p in &mut parts {
                p.push(words[at]);
                at += 1;
            }
        }
        // Every block is a multiple of the generator: it is zero at all its roots.
        for p in &parts {
            let mut root = 1;
            for _ in 0..degree {
                assert_eq!(p.iter().fold(0, |s, w| times(s, root) ^ w), 0);
                root = times(root, 2);
            }
        }
        let bit = |i: usize| data[i / 8] >> (7 - i % 8) & 1;
        let number = |from: usize, n: usize| (from..from + n).fold(0usize, |v, i| v << 1 | bit(i) as usize);
        assert_eq!(number(0, 4), 4);
        let wide = if version < 9 { 8 } else { 16 };
        let len = number(4, wide);
        String::from_utf8((0..len).map(|i| number(4 + wide + i * 8, 8) as u8).collect()).ok()
    }

    #[test]
    fn known_values_of_the_standard() {
        // The worked example "HELLO WORLD", version 1-M.
        let data = [32, 91, 11, 120, 209, 114, 220, 77, 67, 64, 236, 17, 236, 17, 236, 17];
        assert_eq!(correction(&data, 10), [196, 35, 39, 119, 235, 215, 231, 226, 93, 23]);
        assert_eq!(check_bits(0, 0x537, 10) ^ 0x5412, 0b101010000010010);
        assert_eq!(check_bits(7, 0x1f25, 12), 0b000111110010010100);
    }

    #[test]
    fn codes_can_be_read_again() {
        for n in [1, 14, 15, 26, 40, 60, 84, 100, 120, 150, 178, 180, 212, 250, 285, 330, 360, 400] {
            let text: String = "https://example.com/żółć?q=".chars().chain("abcdefghij0123456789".chars().cycle()).take(n).collect();
            let code = encode(&text).unwrap();
            assert_eq!(read(&code).as_deref(), Some(text.as_str()), "{n} letters, size {}", code.size);
        }
        assert!(encode(&"x".repeat(2000)).is_none());
    }
}
