//! Shell character type, classification (sh.char.[ch]) and Char-string
//! helpers (tc.str.c).
#![allow(dead_code)]

pub type Char = u32;
pub type Str = Vec<Char>;

/// Quote bit: a character that was quoted and must not be special.
pub const QUOTE: Char = 0x8000_0000;
/// Mask to strip the quote bit.
pub const TRIM: Char = 0x7FFF_FFFF;
/// Character bits (wide strings).
pub const CHAR: Char = 0x00FF_FFFF;
pub const ATTRIBUTES: Char = 0x0F00_0000;
pub const LITERAL: Char = 0x0100_0000;
/// Marker for an invalid input byte (byte value in low 8 bits).
pub const INVALID_BYTE: Char = 0xF000_0000;
/// Error / EOF marker returned by readers (WEOF).
pub const CHAR_ERR: Char = 0xFFFF_FFFF;

pub const _QF: u16 = 0x0001;
pub const _QB: u16 = 0x0002;
pub const _SP: u16 = 0x0004;
pub const _NL: u16 = 0x0008;
pub const _META: u16 = 0x0010;
pub const _GLOB: u16 = 0x0020;
pub const _ESC: u16 = 0x0040;
pub const _DOL: u16 = 0x0080;
pub const _DIG: u16 = 0x0100;
pub const _LET: u16 = 0x0200;
pub const _UP: u16 = 0x0400;
pub const _DOW: u16 = 0x0800;
pub const _XD: u16 = 0x1000;
pub const _CMD: u16 = 0x2000;
pub const _CTR: u16 = 0x4000;
pub const _PUN: u16 = 0x8000;

include!("cmap_table.rs");

#[inline]
pub fn cmap(c: Char, bits: u16) -> bool {
    if c & QUOTE != 0 || c >= 0x80 {
        false
    } else {
        CMAP[c as usize] & bits != 0
    }
}

#[allow(non_camel_case_types)]
pub type wint_t = i32;

extern "C" {
    pub fn mbtowc(pwc: *mut libc::wchar_t, s: *const libc::c_char, n: libc::size_t) -> libc::c_int;
    pub fn wctomb(s: *mut libc::c_char, wc: libc::wchar_t) -> libc::c_int;
    fn iswalpha(c: wint_t) -> libc::c_int;
    fn iswalnum(c: wint_t) -> libc::c_int;
    fn iswdigit(c: wint_t) -> libc::c_int;
    fn iswspace(c: wint_t) -> libc::c_int;
    fn iswupper(c: wint_t) -> libc::c_int;
    fn iswlower(c: wint_t) -> libc::c_int;
    fn iswprint(c: wint_t) -> libc::c_int;
    fn iswcntrl(c: wint_t) -> libc::c_int;
    fn iswpunct(c: wint_t) -> libc::c_int;
    fn iswxdigit(c: wint_t) -> libc::c_int;
    fn towlower(c: wint_t) -> wint_t;
    fn towupper(c: wint_t) -> wint_t;
}

#[inline]
pub fn letter(c: Char) -> bool {
    c & QUOTE == 0 && (unsafe { iswalpha(c as _) } != 0 || c == '_' as Char)
}
#[inline]
pub fn alnum(c: Char) -> bool {
    c & QUOTE == 0 && (unsafe { iswalnum(c as _) } != 0 || c == '_' as Char)
}
#[inline]
pub fn is_digit(c: Char) -> bool {
    c & QUOTE == 0 && unsafe { iswdigit(c as _) } != 0
}
#[inline]
pub fn is_space(c: Char) -> bool {
    c & QUOTE == 0 && unsafe { iswspace(c as _) } != 0
}
#[inline]
pub fn is_alpha(c: Char) -> bool {
    c & QUOTE == 0 && unsafe { iswalpha(c as _) } != 0
}
#[inline]
pub fn is_alnum(c: Char) -> bool {
    c & QUOTE == 0 && unsafe { iswalnum(c as _) } != 0
}
#[inline]
pub fn is_upper(c: Char) -> bool {
    c & QUOTE == 0 && unsafe { iswupper(c as _) } != 0
}
#[inline]
pub fn is_lower(c: Char) -> bool {
    c & QUOTE == 0 && unsafe { iswlower(c as _) } != 0
}
#[inline]
pub fn is_print(c: Char) -> bool {
    c & QUOTE == 0 && unsafe { iswprint(c as _) } != 0
}
#[inline]
pub fn is_cntrl(c: Char) -> bool {
    c & QUOTE == 0 && unsafe { iswcntrl(c as _) } != 0
}
#[inline]
pub fn is_punct(c: Char) -> bool {
    c & QUOTE == 0 && unsafe { iswpunct(c as _) } != 0
}
#[inline]
pub fn is_xdigit(c: Char) -> bool {
    c & QUOTE == 0 && unsafe { iswxdigit(c as _) } != 0
}
#[inline]
pub fn to_lower(c: Char) -> Char {
    if c & QUOTE != 0 { c } else { unsafe { towlower(c as _) as Char } }
}
#[inline]
pub fn to_upper(c: Char) -> Char {
    if c & QUOTE != 0 { c } else { unsafe { towupper(c as _) as Char } }
}
#[inline]
pub fn isglob(c: Char) -> bool {
    cmap(c, _GLOB)
}
#[inline]
pub fn isspc(c: Char) -> bool {
    cmap(c, _SP)
}
#[inline]
pub fn ismeta(c: Char) -> bool {
    cmap(c, _META)
}
#[inline]
pub fn iscmdmeta(c: Char) -> bool {
    cmap(c, _CMD)
}

/// Does `s` (an ASCII byte string) contain character `c`?
#[inline]
pub fn any(s: &str, c: Char) -> bool {
    c < 0x80 && s.as_bytes().contains(&(c as u8))
}

/// Convert an ASCII/UTF-8 &str to a Char string (str2short).
pub fn s2c(s: &str) -> Str {
    s.chars().map(|c| c as Char).collect()
}

/// Build a Char string from raw bytes using the current locale (str2short).
pub fn bytes2c(b: &[u8]) -> Str {
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    unsafe { crate::chars::mbtowc(std::ptr::null_mut(), std::ptr::null(), 0) };
    while i < b.len() {
        let mut wc: libc::wchar_t = 0;
        let n = unsafe {
            crate::chars::mbtowc(&mut wc, b.as_ptr().add(i) as *const libc::c_char, b.len() - i)
        };
        if n <= 0 {
            unsafe { crate::chars::mbtowc(std::ptr::null_mut(), std::ptr::null(), 0) };
            out.push(b[i] as Char | INVALID_BYTE);
            i += 1;
        } else {
            out.push(wc as Char);
            i += n as usize;
        }
    }
    out
}

/// Encode a single character into multibyte form (one_wctomb).
pub fn one_wctomb(out: &mut Vec<u8>, c: Char) {
    if c & INVALID_BYTE == INVALID_BYTE {
        out.push((c & 0xFF) as u8);
        return;
    }
    let mut buf = [0 as libc::c_char; 16];
    let n = unsafe { crate::chars::wctomb(buf.as_mut_ptr(), (c & TRIM) as libc::wchar_t) };
    if n <= 0 {
        out.push((c & 0xFF) as u8);
    } else {
        for b in &buf[..n as usize] {
            out.push(*b as u8);
        }
    }
}

/// Convert a Char string to bytes, stripping quote bits (short2str).
pub fn c2bytes(s: &[Char]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    for &c in s {
        if c == 0 {
            break;
        }
        one_wctomb(&mut out, c & TRIM);
    }
    out
}

/// Convert a Char string to a Rust String (lossy), for paths/messages.
pub fn c2s(s: &[Char]) -> String {
    String::from_utf8_lossy(&c2bytes(s)).into_owned()
}

pub fn c2cstring(s: &[Char]) -> std::ffi::CString {
    let mut b = c2bytes(s);
    b.retain(|&x| x != 0);
    std::ffi::CString::new(b).unwrap()
}

/// Strip quote bits in place.
pub fn strip(s: &mut [Char]) {
    for c in s.iter_mut() {
        *c &= TRIM;
    }
}
pub fn stripped(s: &[Char]) -> Str {
    s.iter().map(|&c| c & TRIM).collect()
}
/// Set quote bits on all characters.
pub fn quote(s: &mut [Char]) {
    for c in s.iter_mut() {
        *c |= QUOTE;
    }
}
pub fn quoted(s: &[Char]) -> Str {
    s.iter().map(|&c| c | QUOTE).collect()
}

pub fn eq(a: &[Char], b: &str) -> bool {
    let bb = b.as_bytes();
    a.len() == bb.len() && a.iter().zip(bb).all(|(&x, &y)| x == y as Char)
}

pub fn starts_with(a: &[Char], b: &str) -> bool {
    let bb = b.as_bytes();
    a.len() >= bb.len() && a.iter().zip(bb).all(|(&x, &y)| x == y as Char)
}

pub fn strchr(s: &[Char], c: char) -> Option<usize> {
    s.iter().position(|&x| x == c as Char)
}
pub fn strrchr(s: &[Char], c: char) -> Option<usize> {
    s.iter().rposition(|&x| x == c as Char)
}

/// Compare as C Strcmp does: by (unsigned) code values.
pub fn strcmp(a: &[Char], b: &[Char]) -> std::cmp::Ordering {
    a.cmp(b)
}

/// Does the string have any glob characters (unquoted)?
pub fn has_glob(s: &[Char]) -> bool {
    s.iter().any(|&c| isglob(c))
}

pub fn spl(a: &[Char], b: &[Char]) -> Str {
    let mut v = Vec::with_capacity(a.len() + b.len());
    v.extend_from_slice(a);
    v.extend_from_slice(b);
    v
}

pub fn words(v: &[&str]) -> Vec<Str> {
    v.iter().map(|s| s2c(s)).collect()
}
