//! tc.printf.c: the shell's own printf engine.
use crate::chars::*;

#[derive(Clone, Debug)]
pub enum Arg<'a> {
    I(i64),
    U(u64),
    C(i64),
    /// char* string (bytes, may carry quote bit 0x80 only in non-wide builds)
    S(&'a [u8]),
    /// Char* string
    W(&'a [Char]),
    Null,
}

impl<'a> From<&'a str> for Arg<'a> {
    fn from(s: &'a str) -> Self {
        Arg::S(s.as_bytes())
    }
}
impl<'a> From<&'a String> for Arg<'a> {
    fn from(s: &'a String) -> Self {
        Arg::S(s.as_bytes())
    }
}
impl<'a> From<&'a [Char]> for Arg<'a> {
    fn from(s: &'a [Char]) -> Self {
        Arg::W(s)
    }
}
impl<'a> From<&'a Vec<Char>> for Arg<'a> {
    fn from(s: &'a Vec<Char>) -> Self {
        Arg::W(s)
    }
}
impl<'a> From<i32> for Arg<'a> {
    fn from(v: i32) -> Self {
        Arg::I(v as i64)
    }
}
impl<'a> From<i64> for Arg<'a> {
    fn from(v: i64) -> Self {
        Arg::I(v)
    }
}
impl<'a> From<usize> for Arg<'a> {
    fn from(v: usize) -> Self {
        Arg::U(v as u64)
    }
}
impl<'a> From<u64> for Arg<'a> {
    fn from(v: u64) -> Self {
        Arg::U(v)
    }
}

const INF: i64 = i32::MAX as i64;

fn arg_int(a: Option<&Arg>) -> i64 {
    match a {
        Some(Arg::I(v)) | Some(Arg::C(v)) => *v,
        Some(Arg::U(v)) => *v as i64,
        _ => 0,
    }
}
fn arg_uint(a: Option<&Arg>) -> u64 {
    match a {
        Some(Arg::I(v)) | Some(Arg::C(v)) => *v as u64,
        Some(Arg::U(v)) => *v,
        _ => 0,
    }
}

/// Format according to `fmt`, calling `addchar` for every output byte
/// (with attribute bits or'd in). Returns the number of bytes produced.
pub fn doprnt(addchar: &mut dyn FnMut(i32), fmt: &[u8], args: &[Arg]) -> usize {
    let mut ai = 0usize;
    let mut next = || {
        let a = args.get(ai).cloned();
        ai += 1;
        a
    };
    let mut count = 0usize;
    let mut attributes: i32 = 0;
    let mut i = 0usize;
    let f = fmt;
    while i < f.len() {
        if f[i] != b'%' {
            addchar(f[i] as i32 | attributes);
            count += 1;
            i += 1;
            continue;
        }
        i += 1;
        let mut flush_left = false;
        let mut pad = b' ';
        let mut f_width: i64 = 0;
        let mut prec: i64 = INF;
        let mut hash = false;
        let mut do_long = 0;
        if i < f.len() && f[i] == b'-' {
            flush_left = true;
            i += 1;
        }
        if i < f.len() && (f[i] == b'0' || f[i] == b'.') {
            pad = b'0';
            i += 1;
        }
        if i < f.len() && f[i] == b'*' {
            f_width = arg_int(next().as_ref());
            i += 1;
        } else if i < f.len() && f[i].is_ascii_digit() {
            let mut n = 0i64;
            while i < f.len() && f[i].is_ascii_digit() {
                n = n * 10 + (f[i] - b'0') as i64;
                i += 1;
            }
            f_width = n;
        }
        if i < f.len() && f[i] == b'.' {
            i += 1;
            if i < f.len() && f[i] == b'*' {
                prec = arg_int(next().as_ref());
                i += 1;
            } else if i < f.len() && f[i].is_ascii_digit() {
                let mut n = 0i64;
                while i < f.len() && f[i].is_ascii_digit() {
                    n = n * 10 + (f[i] - b'0') as i64;
                    i += 1;
                }
                prec = n;
            }
        }
        if i < f.len() && f[i] == b'#' {
            hash = true;
            i += 1;
        }
        while i < f.len() && (f[i] == b'l' || f[i] == b'z' || f[i] == b't' || f[i] == b'j') {
            do_long += 1;
            i += 1;
        }
        let _ = do_long;
        if i >= f.len() {
            break;
        }
        let mut fmtc = f[i];
        if fmtc != b'S' && fmtc != b'Q' && fmtc.is_ascii_uppercase() {
            fmtc = fmtc.to_ascii_lowercase();
        }
        let mut buf: Vec<u8> = Vec::new();
        match fmtc {
            b'd' | b'i' => {
                let mut l = arg_int(next().as_ref());
                let sign = l < 0;
                let mut ul: u64 = if sign { (l as i128).unsigned_abs() as u64 } else { l as u64 };
                loop {
                    buf.push((ul % 10) as u8 + b'0');
                    ul /= 10;
                    if ul == 0 {
                        break;
                    }
                }
                l = 0;
                let _ = l;
                if sign {
                    buf.push(b'-');
                }
                f_width -= buf.len() as i64;
                if !flush_left {
                    while f_width > 0 {
                        addchar(pad as i32 | attributes);
                        count += 1;
                        f_width -= 1;
                    }
                }
                for &b in buf.iter().rev() {
                    addchar(b as i32 | attributes);
                    count += 1;
                }
                if flush_left {
                    while f_width > 0 {
                        addchar(b' ' as i32 | attributes);
                        count += 1;
                        f_width -= 1;
                    }
                }
            }
            b'p' | b'o' | b'x' | b'u' => {
                if fmtc == b'p' {
                    hash = true;
                    fmtc = b'x';
                }
                let mut u = arg_uint(next().as_ref());
                match fmtc {
                    b'u' => loop {
                        buf.push((u % 10) as u8 + b'0');
                        u /= 10;
                        if u == 0 {
                            break;
                        }
                    },
                    b'o' => {
                        loop {
                            buf.push((u % 8) as u8 + b'0');
                            u /= 8;
                            if u == 0 {
                                break;
                            }
                        }
                        if hash {
                            buf.push(b'0');
                        }
                    }
                    _ => {
                        loop {
                            let d = (u % 16) as u8;
                            buf.push(if d < 10 { d + b'0' } else { d - 10 + b'a' });
                            u /= 16;
                            if u == 0 {
                                break;
                            }
                        }
                        if hash {
                            buf.push(b'x');
                            buf.push(b'0');
                        }
                    }
                }
                let mut w = f_width - buf.len() as i64;
                if !flush_left {
                    while w > 0 {
                        addchar(pad as i32 | attributes);
                        count += 1;
                        w -= 1;
                    }
                }
                for &b in buf.iter().rev() {
                    addchar(b as i32 | attributes);
                }
                if flush_left {
                    while w > 0 {
                        addchar(b' ' as i32 | attributes);
                        count += 1;
                        w -= 1;
                    }
                }
            }
            b'c' => {
                let c = arg_int(next().as_ref());
                addchar(c as i32 | attributes);
                count += 1;
            }
            b'S' | b'Q' | b's' | b'q' => {
                let a = next();
                match a {
                    Some(Arg::W(bp)) => {
                        let len = bp.iter().position(|&c| c == 0).unwrap_or(bp.len());
                        let bp = &bp[..len];
                        f_width -= bp.len() as i64;
                        if !flush_left {
                            while f_width > 0 {
                                addchar(pad as i32 | attributes);
                                count += 1;
                                f_width -= 1;
                            }
                        }
                        let mut k = 0i64;
                        for &c in bp {
                            if k >= prec {
                                break;
                            }
                            if (fmtc == b'Q' || fmtc == b'q') && c & QUOTE != 0 {
                                addchar(b'\\' as i32 | attributes);
                                count += 1;
                            }
                            let mut mb = Vec::new();
                            one_wctomb(&mut mb, c & TRIM);
                            for b in mb {
                                addchar(b as i32 | attributes);
                                count += 1;
                            }
                            k += 1;
                        }
                        if flush_left {
                            while f_width > 0 {
                                addchar(b' ' as i32 | attributes);
                                count += 1;
                                f_width -= 1;
                            }
                        }
                    }
                    other => {
                        let bytes: &[u8] = match other {
                            Some(Arg::S(b)) => b,
                            _ => b"(nil)",
                        };
                        let len = bytes.iter().position(|&c| c == 0).unwrap_or(bytes.len());
                        let bytes = &bytes[..len];
                        f_width -= bytes.len() as i64;
                        if !flush_left {
                            while f_width > 0 {
                                addchar(pad as i32 | attributes);
                                count += 1;
                                f_width -= 1;
                            }
                        }
                        let mut k = 0i64;
                        for &b in bytes {
                            if k >= prec {
                                break;
                            }
                            addchar(b as i32 | attributes);
                            count += 1;
                            k += 1;
                        }
                        if flush_left {
                            while f_width > 0 {
                                addchar(b' ' as i32 | attributes);
                                count += 1;
                                f_width -= 1;
                            }
                        }
                    }
                }
            }
            b'a' => {
                attributes = arg_int(next().as_ref()) as i32;
            }
            b'%' => {
                addchar(b'%' as i32 | attributes);
                count += 1;
            }
            _ => {}
        }
        i += 1;
    }
    count
}

/// Format into a byte vector (xasprintf).
pub fn sprintf(fmt: &str, args: &[Arg]) -> Vec<u8> {
    let mut out = Vec::new();
    doprnt(&mut |c| out.push(c as u8), fmt.as_bytes(), args);
    out
}

pub fn sprintf_s(fmt: &str, args: &[Arg]) -> String {
    String::from_utf8_lossy(&sprintf(fmt, args)).into_owned()
}
