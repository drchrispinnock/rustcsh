//! Terminal capabilities (ed.screen.c: GetTermCaps, EchoTC, SetTC, TellTC)
//! and tty mode control (ed.term.c: dosetty).
use crate::chars::*;
use crate::errors::*;
use crate::gen::termcaps::TSTR;
use crate::gen::ttymodes::{MODELIST, TTYLIST};
use crate::printf::Arg;
use crate::shell::*;
use std::cell::RefCell;
use std::ffi::{CStr, CString};

#[link(name = "ncurses")]
extern "C" {
    fn tgetent(bp: *mut libc::c_char, name: *const libc::c_char) -> libc::c_int;
    fn tgetstr(id: *const libc::c_char, area: *mut *mut libc::c_char) -> *mut libc::c_char;
    fn tgetnum(id: *const libc::c_char) -> libc::c_int;
    fn tgetflag(id: *const libc::c_char) -> libc::c_int;
    fn tgoto(cap: *const libc::c_char, col: libc::c_int, row: libc::c_int) -> *mut libc::c_char;
    fn tputs(s: *const libc::c_char, affcnt: libc::c_int, putc: extern "C" fn(libc::c_int) -> libc::c_int) -> libc::c_int;
}

thread_local! {
    static OUTBUF: RefCell<Vec<u8>> = RefCell::new(Vec::new());
}

extern "C" fn outc(c: libc::c_int) -> libc::c_int {
    OUTBUF.with(|b| b.borrow_mut().push(c as u8));
    c
}

pub const EX_IO: usize = 0;
pub const ED_IO: usize = 1;
pub const QU_IO: usize = 2;

/// Control characters Rawmode() disables (`#ifdef VDSUSP` in ed.term.c; the
/// delayed-suspend character exists only in the BSD termios).
#[cfg(target_vendor = "apple")]
const ED_CHARS: &[usize] = &[libc::VSTART, libc::VSTOP, libc::VDSUSP, libc::VLNEXT, libc::VDISCARD, libc::VREPRINT, libc::VWERASE];
#[cfg(not(target_vendor = "apple"))]
const ED_CHARS: &[usize] = &[libc::VSTART, libc::VSTOP, libc::VLNEXT, libc::VDISCARD, libc::VREPRINT, libc::VWERASE];

pub struct TermState {
    pub got: bool,
    pub strs: Vec<Option<Vec<u8>>>,
    pub co: i32,
    pub li: i32,
    pub pt: bool,
    pub km: bool,
    pub am: bool,
    pub xn: bool,
    /// (setmask, clrmask) per mode set and flag group
    pub modes: [[(u64, u64); 5]; 3],
}

impl Default for TermState {
    fn default() -> Self {
        let mut modes = [[(0u64, 0u64); 5]; 3];
        for (z, row) in TTYLIST.iter().enumerate() {
            for (k, e) in row.iter().enumerate() {
                modes[z][k] = (e.1, e.2);
            }
        }
        TermState { got: false, strs: vec![None; TSTR.len()], co: 80, li: 24, pt: false, km: false, am: false, xn: false, modes }
    }
}

fn cstr(s: &str) -> CString {
    CString::new(s).unwrap()
}

fn yesno(b: bool) -> &'static [u8] {
    if b {
        b"yes"
    } else {
        b"no"
    }
}

impl Shell {
    pub fn get_term_caps(&mut self) {
        self.term.got = true;
        self.setname("gettermcaps");
        let mut term = self.tgetenv(&s2c("TERM")).map(|t| c2s(&t)).unwrap_or_default();
        if term.is_empty() || term == "wm" || term == "dmx" {
            term = "dumb".to_string();
        }
        let mut bp = vec![0 as libc::c_char; 4096];
        let ct = cstr(&term);
        let i = unsafe { tgetent(bp.as_mut_ptr(), ct.as_ptr()) };
        if i <= 0 {
            let pn = self.progname.clone();
            if i == -1 {
                self.xprintf("%s: The terminal database could not be opened.\n", &[Arg::S(pn.as_bytes())]);
            } else {
                let t = self.tgetenv(&s2c("TERM")).unwrap_or_default();
                self.xprintf("%s: No entry for terminal type \"%S\"\n", &[Arg::S(pn.as_bytes()), Arg::W(&t)]);
            }
            self.xprintf("%s: using dumb terminal settings.\n", &[Arg::S(pn.as_bytes())]);
            self.term.co = 80;
            self.term.pt = false;
            self.term.km = false;
            self.term.li = 0;
            for s in self.term.strs.iter_mut() {
                *s = None;
            }
        } else {
            unsafe {
                self.term.pt = tgetflag(cstr("pt").as_ptr()) != 0 && tgetflag(cstr("xt").as_ptr()) == 0;
                self.term.km = tgetflag(cstr("km").as_ptr()) != 0 || tgetflag(cstr("MT").as_ptr()) != 0;
                self.term.am = tgetflag(cstr("am").as_ptr()) != 0;
                self.term.xn = tgetflag(cstr("xn").as_ptr()) != 0;
                self.term.co = tgetnum(cstr("co").as_ptr());
                self.term.li = tgetnum(cstr("li").as_ptr());
            }
            for (k, (name, _)) in TSTR.iter().enumerate() {
                self.term.strs[k] = get_str(name);
            }
        }
        if self.term.co < 2 {
            self.term.co = 80;
        }
        if self.term.li < 1 {
            self.term.li = 24;
        }
        // GetSize: use the real window size when we can
        unsafe {
            let mut ws: libc::winsize = std::mem::zeroed();
            if libc::ioctl(self.shout, libc::TIOCGWINSZ, &mut ws) == 0 {
                if ws.ws_col > 0 {
                    self.term.co = ws.ws_col as i32;
                }
                if ws.ws_row > 0 {
                    self.term.li = ws.ws_row as i32;
                }
            }
        }
        self.term_h_val = self.term.co;
    }

    fn ensure_termcaps(&mut self) {
        if !self.term.got {
            self.get_term_caps();
        }
    }

    pub fn dotelltc(&mut self, _v: &[Str]) {
        self.ensure_termcaps();
        self.xprintf("%s", &[Arg::S(b"\n\tTcsh thinks your terminal has the\n")]);
        self.xprintf("%s", &[Arg::S(b"\tfollowing characteristics:\n\n")]);
        let (co, li) = (self.term.co, self.term.li);
        self.xprintf("\tIt has %d columns and %d lines\n", &[Arg::I(co as i64), Arg::I(li as i64)]);
        let m: &[u8] = if self.term.km { b"a" } else { b"no" };
        self.xprintf("\tIt has %s meta key\n", &[Arg::S(m)]);
        let t: &[u8] = if self.term.pt { b"" } else { b" not" };
        self.xprintf("\tIt can%s use tabs\n", &[Arg::S(t)]);
        let a: &[u8] = if self.term.am { b"has" } else { b"does not have" };
        self.xprintf("\tIt %s automatic margins\n", &[Arg::S(a)]);
        if self.term.am {
            let x: &[u8] = if self.term.xn { b"has" } else { b"does not have" };
            self.xprintf("\tIt %s magic margins\n", &[Arg::S(x)]);
        }
        for (k, (name, long)) in TSTR.iter().enumerate() {
            let v = match &self.term.strs[k] {
                Some(s) if !s.is_empty() => s.clone(),
                _ => b"(empty)".to_vec(),
            };
            self.xprintf("\t%36s (%s) == %s\n", &[Arg::S(long.as_bytes()), Arg::S(name.as_bytes()), Arg::S(&v)]);
        }
        self.xputchar('\n' as i32);
    }

    pub fn dosettc(&mut self, v: &[Str]) {
        self.ensure_termcaps();
        let what = c2s(&v[1]);
        let how = c2s(&v[2]);
        self.setname("settc");
        if let Some(k) = TSTR.iter().position(|(n, _)| *n == what) {
            self.term.strs[k] = if how.is_empty() { None } else { Some(how.into_bytes()) };
            return;
        }
        match what.as_str() {
            "pt" | "km" | "am" | "xn" => {
                let val = match how.as_str() {
                    "yes" => true,
                    "no" => false,
                    _ => self.stderror(ERR_SETTCUS, &[Arg::S(what.as_bytes())]),
                };
                match what.as_str() {
                    "pt" => self.term.pt = val,
                    "km" => self.term.km = val,
                    "am" => self.term.am = val,
                    _ => self.term.xn = val,
                }
            }
            "li" | "co" => {
                let n = crate::proc::atoi(&how);
                if what == "co" {
                    self.term.co = n;
                    self.term_h_val = n;
                } else {
                    self.term.li = n;
                }
            }
            _ => self.stderror(ERR_NAME | ERR_TCCAP, &[Arg::S(what.as_bytes())]),
        }
    }

    pub fn doechotc(&mut self, v: &[Str]) {
        self.ensure_termcaps();
        self.setname("echotc");
        let g = self.glob_all_or_error(&v[1..]);
        let mut i = 0;
        let mut verbose = false;
        let mut silent = false;
        if g.is_empty() || g[0].is_empty() {
            return;
        }
        if g[0][0] == '-' as Char {
            match g[0].get(1).map(|&c| char::from_u32(c).unwrap_or('\0')) {
                Some('v') => verbose = true,
                Some('s') => silent = true,
                _ => self.stderror(ERR_NAME | ERR_TCUSAGE, &[]),
            }
            i += 1;
        }
        if i >= g.len() || g[i].is_empty() {
            return;
        }
        let cv = c2s(&g[i]);
        match cv.as_str() {
            "tabs" => {
                self.xprintf("%s\n", &[Arg::S(yesno(self.term.pt))]);
                self.flush();
                return;
            }
            "meta" => {
                self.xprintf("%s\n", &[Arg::S(yesno(self.term.km))]);
                self.flush();
                return;
            }
            "xn" => {
                self.xprintf("%s\n", &[Arg::S(yesno(self.term.xn))]);
                self.flush();
                return;
            }
            "am" => {
                self.xprintf("%s\n", &[Arg::S(yesno(self.term.am))]);
                self.flush();
                return;
            }
            "baud" => {
                let sp = unsafe {
                    let mut t: libc::termios = std::mem::zeroed();
                    if libc::tcgetattr(self.shout, &mut t) == 0 {
                        libc::cfgetospeed(&t) as i64
                    } else {
                        0
                    }
                };
                self.xprintf("%d\n", &[Arg::I(sp)]);
                self.flush();
                return;
            }
            "rows" | "lines" | "li" => {
                self.xprintf("%d\n", &[Arg::I(self.term.li as i64)]);
                self.flush();
                return;
            }
            "cols" | "co" => {
                self.xprintf("%d\n", &[Arg::I(self.term.co as i64)]);
                self.flush();
                return;
            }
            _ => {}
        }
        let scap: Option<Vec<u8>> = match TSTR.iter().position(|(n, _)| *n == cv) {
            Some(k) => self.term.strs[k].clone(),
            None => get_str(&cv),
        };
        let scap = match scap {
            Some(s) if !s.is_empty() => s,
            _ => {
                if unsafe { tgetflag(cstr(&cv).as_ptr()) } != 0 {
                    self.xprintf("%s", &[Arg::S(b"yes\n")]);
                    return;
                }
                if silent {
                    return;
                }
                self.stderror(ERR_NAME | ERR_TCCAP, &[Arg::S(cv.as_bytes())]);
            }
        };
        let mut arg_need = 0;
        let mut k = 0;
        while k < scap.len() {
            if scap[k] == b'%' {
                k += 1;
                match scap.get(k).copied().unwrap_or(0) {
                    b'd' | b'2' | b'3' | b'.' | b'+' => arg_need += 1,
                    b'%' | b'>' | b'i' | b'r' | b'n' | b'B' | b'D' => {}
                    c => {
                        if verbose {
                            self.stderror(ERR_NAME | ERR_TCPARM, &[Arg::C(c as i64)]);
                        }
                    }
                }
            }
            k += 1;
        }
        let rest: Vec<Str> = g[i + 1..].iter().filter(|w| !w.is_empty()).cloned().collect();
        let cs = CString::new(scap.clone()).unwrap_or_default();
        let out: Vec<u8>;
        match arg_need {
            0 => {
                if !rest.is_empty() {
                    if silent {
                        return;
                    }
                    self.stderror(ERR_NAME | ERR_TCARGS, &[Arg::S(cv.as_bytes()), Arg::I(arg_need)]);
                }
                out = run_tputs(cs.as_ptr(), 1);
            }
            1 => {
                if rest.is_empty() {
                    self.stderror(ERR_NAME | ERR_TCNARGS, &[Arg::S(cv.as_bytes()), Arg::I(1)]);
                }
                let rows = crate::proc::atoi(&c2s(&rest[0]));
                if rest.len() > 1 {
                    if silent {
                        return;
                    }
                    self.stderror(ERR_NAME | ERR_TCARGS, &[Arg::S(cv.as_bytes()), Arg::I(arg_need)]);
                }
                let p = unsafe { tgoto(cs.as_ptr(), 0, rows) };
                out = run_tputs(p, 1);
            }
            _ => {
                if arg_need > 2 && verbose {
                    self.stderror(ERR_NAME | ERR_TCARGS, &[Arg::S(cv.as_bytes()), Arg::I(arg_need)]);
                }
                if rest.len() < 2 {
                    if silent {
                        return;
                    }
                    self.stderror(ERR_NAME | ERR_TCNARGS, &[Arg::S(cv.as_bytes()), Arg::I(2)]);
                }
                let cols = crate::proc::atoi(&c2s(&rest[0]));
                let rows = crate::proc::atoi(&c2s(&rest[1]));
                if rest.len() > 2 {
                    if silent {
                        return;
                    }
                    self.stderror(ERR_NAME | ERR_TCARGS, &[Arg::S(cv.as_bytes()), Arg::I(arg_need)]);
                }
                let p = unsafe { tgoto(cs.as_ptr(), cols, rows) };
                out = run_tputs(p, rows);
            }
        }
        for b in out {
            self.putraw(b as i32);
        }
        self.flush();
    }

    pub fn dosetty(&mut self, v: &[Str]) {
        let cmdname = c2s(&v[0]);
        self.setname(&cmdname);
        let mut aflag = false;
        let mut z = EX_IO;
        let mut i = 1;
        while i < v.len() && v[i].len() == 2 && v[i][0] == '-' as Char {
            match char::from_u32(v[i][1]).unwrap_or('\0') {
                'a' => aflag = true,
                'd' => z = ED_IO,
                'x' => z = EX_IO,
                'q' => z = QU_IO,
                _ => {
                    let b = c2bytes(&v[i]);
                    self.stderror(ERR_NAME | ERR_SYSTEM, &[Arg::S(&b), Arg::S(b"Unknown switch")]);
                }
            }
            i += 1;
        }
        if i >= v.len() {
            let th = self.term_h() as usize;
            let mut cur: Option<usize> = None;
            let mut len = 0usize;
            let mut st = 0usize;
            for (name, value, ty) in MODELIST {
                if cur != Some(*ty) {
                    let tn = TTYLIST[z][*ty].0;
                    let nl: &[u8] = if cur.is_some() { b"\n" } else { b"" };
                    self.xprintf("%s%s", &[Arg::S(nl), Arg::S(tn.as_bytes())]);
                    cur = Some(*ty);
                    st = tn.len();
                    len = st;
                }
                let (set, clr) = self.term.modes[z][*ty];
                let mut x = if set & value != 0 { '+' } else { '\0' };
                if clr & value != 0 {
                    x = '-';
                }
                if x != '\0' || aflag {
                    let cu = name.len() + (x != '\0') as usize + 1;
                    if len + cu >= th {
                        self.xprintf("\n%*s", &[Arg::I(st as i64), Arg::S(b"")]);
                        len = st + cu;
                    } else {
                        len += cu;
                    }
                    if x != '\0' {
                        self.xprintf("%c%s ", &[Arg::C(x as i64), Arg::S(name.as_bytes())]);
                    } else {
                        self.xprintf("%s ", &[Arg::S(name.as_bytes())]);
                    }
                }
            }
            self.xputchar('\n' as i32);
            return;
        }
        while i < v.len() {
            let mut s = v[i].clone();
            i += 1;
            let x = match s.first().copied() {
                Some(c) if c == '+' as Char || c == '-' as Char => {
                    s.remove(0);
                    c
                }
                _ => 0,
            };
            let d = c2s(&s);
            let m = match MODELIST.iter().find(|(n, _, _)| *n == d) {
                None => self.stderror(ERR_NAME | ERR_SYSTEM, &[Arg::S(d.as_bytes()), Arg::S(b"Invalid argument")]),
                Some(m) => m,
            };
            let e = &mut self.term.modes[z][m.2];
            if x == '+' as Char {
                e.0 |= m.1;
                e.1 &= !m.1;
            } else if x == '-' as Char {
                e.0 &= !m.1;
                e.1 |= m.1;
            } else {
                e.0 &= !m.1;
                e.1 &= !m.1;
            }
        }
    }

    /// Apply the edit-mode (ED_IO) masks to a termios (Rawmode).
    pub fn apply_ed_modes(&self, t: &mut libc::termios) {
        let m = &self.term.modes[ED_IO];
        t.c_iflag = (t.c_iflag & !(m[0].1 as libc::tcflag_t)) | m[0].0 as libc::tcflag_t;
        t.c_oflag = (t.c_oflag & !(m[1].1 as libc::tcflag_t)) | m[1].0 as libc::tcflag_t;
        t.c_cflag = (t.c_cflag & !(m[2].1 as libc::tcflag_t)) | m[2].0 as libc::tcflag_t;
        t.c_lflag = (t.c_lflag & !(m[3].1 as libc::tcflag_t)) | m[3].0 as libc::tcflag_t;
        // characters the editor handles itself
        for &cc in ED_CHARS {
            t.c_cc[cc] = libc::_POSIX_VDISABLE;
        }
        t.c_cc[libc::VMIN] = 1;
        t.c_cc[libc::VTIME] = 0;
    }
}

fn get_str(name: &str) -> Option<Vec<u8>> {
    let mut buf = vec![0 as libc::c_char; 2048];
    let mut area = buf.as_mut_ptr();
    let p = unsafe { tgetstr(cstr(name).as_ptr(), &mut area) };
    if p.is_null() {
        None
    } else {
        Some(unsafe { CStr::from_ptr(p) }.to_bytes().to_vec())
    }
}

fn run_tputs(p: *const libc::c_char, aff: i32) -> Vec<u8> {
    OUTBUF.with(|b| b.borrow_mut().clear());
    if !p.is_null() {
        unsafe { tputs(p, aff, outc) };
    }
    OUTBUF.with(|b| std::mem::take(&mut *b.borrow_mut()))
}
