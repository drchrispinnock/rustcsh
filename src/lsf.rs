//! ls-F builtin (tc.func.c dolist, tw.parse.c listing, tw.color.c colors).
use crate::chars::*;
use crate::errors::*;
use crate::glob::*;
use crate::printf::Arg;
use crate::shell::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CV {
    None,
    File,
    Dir,
    Exe,
    Blk,
    Chr,
    Fifo,
    Sock,
    Lnk,
    Orphan,
    LnkDir,
    Door,
    Suid,
    Sgid,
    DirTw,
    DirOw,
    DirSt,
    Hard,
}

#[derive(Clone, Copy)]
pub struct FileType {
    pub suffix: Char,
    pub colorvar: CV,
}

const VDI: usize = 0;
const VLN: usize = 1;
const VFI: usize = 9;
const VNO: usize = 10;
const VLC: usize = 12;
const VRC: usize = 13;
const VEC: usize = 14;

static VARS: &[(CV, &str, &str)] = &[
    (CV::Dir, "di", "01;34"),
    (CV::Lnk, "ln", "01;36"),
    (CV::Orphan, "or", ""),
    (CV::Fifo, "pi", "33"),
    (CV::Sock, "so", "01;35"),
    (CV::Door, "do", "01;35"),
    (CV::Blk, "bd", "01;33"),
    (CV::Chr, "cd", "01;33"),
    (CV::Exe, "ex", "01;32"),
    (CV::None, "fi", "0"),
    (CV::None, "no", "0"),
    (CV::None, "mi", ""),
    (CV::None, "lc", "\x1b["),
    (CV::None, "rc", "m"),
    (CV::None, "ec", ""),
    (CV::Suid, "su", "37;41"),
    (CV::Sgid, "sg", "30;43"),
    (CV::DirTw, "tw", "30;42"),
    (CV::DirOw, "ow", "34;42"),
    (CV::DirSt, "st", "37;44"),
    (CV::None, "rs", "0"),
    (CV::None, "hl", ""),
    (CV::Hard, "mh", ""),
    (CV::None, "ca", ""),
];

// LSCOLORS index -> variable index
static LSCOLORS_TO_VAR: &[usize] = &[0, 1, 4, 3, 8, 6, 7, 15, 16, 17, 18];

#[derive(Clone)]
pub struct Colors {
    pub colors: Vec<Vec<u8>>,
    pub exts: Vec<(Vec<u8>, Vec<u8>)>,
    pub as_referent: bool,
    pub force: bool,
    pub ctx_ls: bool,
    pub ctx_lsmf: bool,
}

impl Default for Colors {
    fn default() -> Self {
        Colors {
            colors: VARS.iter().map(|v| v.2.as_bytes().to_vec()).collect(),
            exts: Vec::new(),
            as_referent: false,
            force: false,
            ctx_ls: false,
            ctx_lsmf: false,
        }
    }
}

impl Colors {
    fn init(&mut self) {
        self.as_referent = false;
        self.colors = VARS.iter().map(|v| v.2.as_bytes().to_vec()).collect();
        self.exts.clear();
    }
}

/// getstring: read up to f or ':', handling escapes. Returns (bytes, stopped_at_f).
fn getstring(sh: &mut Shell, v: &[Char], i: &mut usize, f: Char) -> Option<(Vec<u8>, bool)> {
    let mut out = Vec::new();
    while *i < v.len() && (v[*i] & CHAR) != f && (v[*i] & CHAR) != ':' as Char {
        let sc;
        if (v[*i] & CHAR) == '\\' as Char || (v[*i] & CHAR) == '^' as Char {
            let (r, ni) = crate::dol::parseescape(v, *i, true, sh);
            if r == CHAR_ERR {
                return None;
            }
            sc = r;
            *i = ni + 1;
        } else {
            sc = v[*i] & CHAR;
            *i += 1;
        }
        one_wctomb(&mut out, sc);
    }
    let stopped = *i < v.len() && v[*i] == f;
    Some((out, stopped))
}

fn color_code(x: Char) -> i32 {
    let mut c = 0;
    let mut x = x;
    if is_upper(x) {
        x = to_lower(x);
        c |= 0x80;
    }
    let cc = b"abcdefghx";
    match cc.iter().position(|&b| b as Char == x) {
        Some(p) if x != 0 => (30 + p as i32) | c,
        _ => -1,
    }
}

impl Shell {
    pub fn set_color_context(&mut self) {
        match self.adrof("color") {
            None => {
                self.colors.ctx_ls = false;
                self.colors.ctx_lsmf = false;
            }
            Some(v) => {
                if v.is_empty() || v[0].is_empty() {
                    self.colors.ctx_ls = true;
                    self.colors.ctx_lsmf = true;
                } else {
                    self.colors.ctx_ls = false;
                    self.colors.ctx_lsmf = false;
                    for w in &v {
                        if eq(w, "ls") {
                            self.colors.ctx_ls = true;
                        } else if eq(w, "ls-F") {
                            self.colors.ctx_lsmf = true;
                        }
                    }
                }
            }
        }
        self.color_context_ls = self.colors.ctx_ls;
    }

    pub fn parse_clicolor_force(&mut self, set: bool, _v: &[Char]) {
        self.colors.force = set;
    }

    pub fn parse_lscolors(&mut self, value: &[Char], silent: bool) {
        self.colors.init();
        if value.is_empty() {
            return;
        }
        let len = value.len() / 2;
        let v = value.to_vec();
        let _ = self.catch_reset(|s| {
            let mut k = 0;
            for i in 0..len {
                if i >= LSCOLORS_TO_VAR.len() {
                    break;
                }
                let fgc = v[k];
                k += 1;
                let fg = color_code(fgc);
                if fg == -1 {
                    s.stderror(
                        ERR_BADCOLORVAR | if silent { ERR_SILENT } else { 0 },
                        &[Arg::S(b"LSCOLORS"), Arg::C(fgc as i64), Arg::C('?' as i64)],
                    );
                }
                let bgc = v[k];
                k += 1;
                let bg = color_code(bgc);
                if bg == -1 {
                    s.stderror(
                        ERR_BADCOLORVAR | if silent { ERR_SILENT } else { 0 },
                        &[Arg::S(b"LSCOLORS"), Arg::C('?' as i64), Arg::C(bgc as i64)],
                    );
                }
                let col = if fg & 0x80 != 0 {
                    format!("{:02};{:02};{:02};{:02}", 1, fg & !0x80, (10 + bg) & !0x80, 21)
                } else {
                    format!("{:02};{:02}", fg & !0x80, (10 + bg) & !0x80)
                };
                s.colors.colors[LSCOLORS_TO_VAR[i]] = col.into_bytes();
            }
        });
    }

    pub fn parse_ls_colors(&mut self, value: &[Char], silent: bool) {
        self.colors.init();
        if value.is_empty() {
            return;
        }
        let v = value.to_vec();
        let _ = self.catch_reset(|s| {
            let mut i = 0usize;
            while i < v.len() {
                let c = v[i] & CHAR;
                if c == ':' as Char {
                    i += 1;
                    continue;
                }
                if c == '*' as Char {
                    i += 1;
                    if let Some((ext, stopped)) = getstring(s, &v, &mut i, '=' as Char) {
                        if stopped && !ext.is_empty() {
                            i += 1;
                            let col = getstring(s, &v, &mut i, ':' as Char).map(|x| x.0).unwrap_or_default();
                            s.colors.exts.push((ext, col));
                            continue;
                        }
                    }
                } else if i + 2 < v.len() && (v[i + 2] & CHAR) == '=' as Char {
                    let a = v[i] & CHAR;
                    let b = v[i + 1] & CHAR;
                    match VARS.iter().position(|x| x.1.as_bytes()[0] as Char == a && x.1.as_bytes()[1] as Char == b) {
                        Some(k) => {
                            i += 3;
                            let col = getstring(s, &v, &mut i, ':' as Char).map(|x| x.0).unwrap_or_default();
                            if k == VLN {
                                s.colors.as_referent = col == b"target";
                            }
                            s.colors.colors[k] = col;
                            continue;
                        }
                        None => {
                            s.stderror(
                                ERR_BADCOLORVAR | if silent { ERR_SILENT } else { 0 },
                                &[Arg::S(b"LS_COLORS"), Arg::C(a as i64), Arg::C(b as i64)],
                            );
                        }
                    }
                }
                while i < v.len() && (v[i] & CHAR) != ':' as Char {
                    i += 1;
                }
            }
        });
    }

    fn nostat(&mut self, dir: &[Char]) -> bool {
        match self.adrof("nostat") {
            None => false,
            Some(v) => {
                for w in &v {
                    if eq(w, "*") || gmatch_csh(self, dir, w) {
                        return true;
                    }
                }
                false
            }
        }
    }

    pub fn get_filetype(&mut self, dir: Option<&[Char]>, file: &[Char], use_lstat: bool) -> FileType {
        let ft = |s: char, c: CV| FileType { suffix: s as Char, colorvar: c };
        let dir = match dir {
            None => return ft(' ', CV::File),
            Some(d) => d,
        };
        if self.nostat(dir) {
            return ft(' ', CV::File);
        }
        let path = c2bytes(&spl(dir, file));
        let st = if use_lstat { crate::exp::lstat_path(&path) } else { crate::exp::stat_path(&path) };
        let st = match st {
            None => return ft(' ', CV::File),
            Some(s) => s,
        };
        let fmt = st.st_mode & libc::S_IFMT;
        if fmt == libc::S_IFLNK {
            if self.adrof("listlinks").is_some() {
                return match crate::exp::stat_path(&path) {
                    None => ft('&', CV::Orphan),
                    Some(s) if (s.st_mode & libc::S_IFMT) == libc::S_IFDIR => ft('>', CV::LnkDir),
                    Some(_) => ft('@', CV::Lnk),
                };
            }
            return ft('@', CV::Lnk);
        }
        if fmt == libc::S_IFSOCK {
            return ft('=', CV::Sock);
        }
        if fmt == libc::S_IFIFO {
            return ft('|', CV::Fifo);
        }
        if fmt == libc::S_IFCHR {
            return ft('%', CV::Chr);
        }
        if fmt == libc::S_IFBLK {
            return ft('#', CV::Blk);
        }
        if fmt == libc::S_IFDIR {
            let m = st.st_mode;
            if m & libc::S_ISVTX != 0 && m & libc::S_IWOTH != 0 {
                return ft('/', CV::DirTw);
            }
            if m & libc::S_IWOTH != 0 {
                return ft('/', CV::DirOw);
            }
            if m & libc::S_ISVTX != 0 {
                return ft('/', CV::DirSt);
            }
            return ft('/', CV::Dir);
        }
        if fmt == libc::S_IFREG {
            let isexec = st.st_mode & (libc::S_IXUSR | libc::S_IXGRP | libc::S_IXOTH) != 0;
            let suf = if isexec { '*' } else { ' ' };
            if st.st_mode & libc::S_ISUID != 0 {
                return ft(suf, CV::Suid);
            }
            if st.st_mode & libc::S_ISGID != 0 {
                return ft(suf, CV::Sgid);
            }
            if isexec {
                return ft('*', CV::Exe);
            }
            if st.st_nlink > 1 {
                return ft(' ', CV::Hard);
            }
            return ft(' ', CV::File);
        }
        ft(' ', CV::File)
    }

    fn put_color(&mut self, c: &[u8]) {
        let o = self.output_raw;
        self.output_raw = true;
        for &b in c {
            self.xputchar(b as i32);
        }
        self.output_raw = o;
    }

    fn print_color(&mut self, fname: &[Char], colorvar: CV) {
        let filename = c2bytes(fname);
        let mut colorp = self.colors.colors[VFI].clone();
        if colorvar == CV::LnkDir {
            colorp = self.colors.colors[VDI].clone();
        } else if colorvar == CV::File {
            for (e, c) in &self.colors.exts {
                if filename.len() >= e.len() && filename.ends_with(e) {
                    colorp = c.clone();
                }
            }
        } else if let Some(i) = VARS.iter().position(|v| v.0 == colorvar) {
            colorp = self.colors.colors[i].clone();
        }
        let lc = self.colors.colors[VLC].clone();
        let rc = self.colors.colors[VRC].clone();
        self.put_color(&lc);
        self.put_color(&colorp);
        self.put_color(&rc);
    }

    fn print_with_color(&mut self, dir: Option<&[Char]>, filename: &[Char], ft: FileType) {
        let tty = if self.haderr {
            if self.didfds {
                self.is2atty
            } else {
                self.isdiagatty
            }
        } else if self.didfds {
            self.is1atty
        } else {
            self.isoutatty
        };
        if self.colors.ctx_lsmf && (self.colors.force || tty) {
            if self.colors.as_referent && (ft.colorvar == CV::Lnk || ft.colorvar == CV::LnkDir) {
                let f2 = self.get_filetype(dir, filename, false);
                self.print_color(filename, f2.colorvar);
            } else {
                self.print_color(filename, ft.colorvar);
            }
            self.xprintf("%S", &[Arg::W(filename)]);
            if !self.colors.colors[VEC].is_empty() {
                let ec = self.colors.colors[VEC].clone();
                self.put_color(&ec);
            } else {
                let lc = self.colors.colors[VLC].clone();
                let no = self.colors.colors[VNO].clone();
                let rc = self.colors.colors[VRC].clone();
                self.put_color(&lc);
                self.put_color(&no);
                self.put_color(&rc);
            }
        } else {
            self.xprintf("%S", &[Arg::W(filename)]);
        }
        self.xputwchar(ft.suffix);
    }

    pub fn print_by_column(&mut self, dir: Option<&[Char]>, items: &[Str], no_file_suffix: bool) {
        let olb = self.lbuffed;
        self.lbuffed = false;
        let across = self.varval("listflags").contains(&('x' as Char));
        let mut maxwidth = items.iter().map(|w| nls_width(w)).max().unwrap_or(0);
        maxwidth += if no_file_suffix { 1 } else { 2 };
        let th = self.term_h_editor();
        let mut columns = th / maxwidth.max(1);
        let unit = if self.didfds { 1 } else { self.shout };
        if columns == 0 || unsafe { libc::isatty(unit) } != 1 {
            columns = 1;
        }
        let count = items.len();
        let rows = (count + columns - 1) / columns;
        let mut i: isize = -1;
        for r in 0..rows {
            for c in 0..columns {
                i = if across { i + 1 } else { (c * rows + r) as isize };
                let iu = i as usize;
                if iu < count {
                    let mut wx = 0;
                    let w = &items[iu];
                    if no_file_suffix {
                        let f = *w.last().unwrap_or(&0);
                        let name = &w[..w.len().saturating_sub(1)];
                        let mut ft = self.get_filetype(dir, name, true);
                        ft.suffix = f;
                        self.print_with_color(dir, name, ft);
                    } else {
                        let ft = self.get_filetype(dir, w, true);
                        self.print_with_color(dir, w, ft);
                        wx += 1;
                    }
                    if c < columns - 1 {
                        let mut ww = nls_width(w) + wx;
                        while ww < maxwidth {
                            self.xputchar(' ' as i32);
                            ww += 1;
                        }
                    }
                } else if across {
                    break;
                }
            }
            self.xputchar('\n' as i32);
        }
        self.lbuffed = olb;
    }

    fn term_h_editor(&self) -> usize {
        self.term_h().max(0) as usize
    }

    fn list_dir_items(&mut self, dir: &[Char]) -> Vec<Str> {
        let showdots = {
            let v = self.varval("listflags");
            let mut sd = 0;
            for &c in &v {
                if c == 'a' as Char {
                    sd = 2;
                } else if c == 'A' as Char {
                    sd = 1;
                }
            }
            sd
        };
        let db = c2bytes(dir);
        let names = read_dir_names(&db).unwrap_or_default();
        let mut out: Vec<Str> = Vec::new();
        for n in names {
            if showdots == 1 && (n == b"." || n == b"..") {
                continue;
            }
            if n.first() == Some(&b'.') && showdots == 0 {
                continue;
            }
            out.push(bytes2c(&n));
        }
        out
    }

    /// t_search(LIST) for a directory: print its contents.
    fn list_dir(&mut self, dir: &[Char]) {
        let items = self.list_dir_items(dir);
        let d = if dir.is_empty() { s2c("./") } else { dir.to_vec() };
        let mut withsuf: Vec<Str> = Vec::new();
        for it in items {
            let ft = self.get_filetype(Some(&d), &it, true);
            let mut w = it;
            w.push(ft.suffix);
            withsuf.push(w);
        }
        withsuf.sort_by(|a, b| collate(a, b));
        self.print_by_column(Some(&d), &withsuf, true);
    }

    pub fn dolist(&mut self, v: &[Str]) {
        if v.len() < 2 {
            self.list_dir(&[]);
            return;
        }
        let args = self.glob_all_or_error(&v[1..]);
        if args.iter().any(|a| a.first() == Some(&('-' as Char))) {
            let mut lspath = s2c("ls");
            let mut flag = s2c("-CF");
            if let Some(vp) = self.adrof("listflags") {
                if !vp.is_empty() && !vp[0].is_empty() {
                    if vp.len() > 1 && !vp[1].is_empty() {
                        lspath = vp[1].clone();
                    }
                    for &c in &vp[0] {
                        match char::from_u32(c).unwrap_or('\0') {
                            'x' => flag[1] = 'x' as Char,
                            'a' => {
                                flag.truncate(3);
                                flag.push('a' as Char);
                            }
                            'A' => {
                                flag.truncate(3);
                                flag.push('A' as Char);
                            }
                            _ => {}
                        }
                    }
                }
            }
            self.seterr = None;
            let mut words = vec![lspath, flag];
            if self.colors.ctx_ls {
                words.push(s2c(if self.colors.force { "--color=always" } else { "--color=auto" }));
            }
            for a in &args {
                words.push(quoted(a));
            }
            let n = words.len();
            let mut t = self.syntax(&words, 0, n, 0);
            if self.seterr.is_some() {
                self.stderror(ERR_OLD, &[]);
            }
            let tp = if self.tpgrp > 0 { self.tpgrp } else { -1 };
            self.execute(t.as_deref_mut(), tp, None, None, false);
            return;
        }
        let mut ret = false;
        let mut i = 0;
        let mut k = 0;
        while k < args.len() {
            let mut tmp = self.dnormalize(&args[k], self.symlinks == SYM_IGNORE);
            if tmp.len() > 1 && tmp.last() == Some(&('/' as Char)) {
                tmp.pop();
            }
            match crate::exp::stat_path(&c2bytes(&tmp)) {
                None => {
                    let e = strerror_last();
                    if k != i {
                        if i != 0 {
                            self.xputchar('\n' as i32);
                        }
                        let items: Vec<Str> = args[i..k].to_vec();
                        self.print_by_column(Some(&tmp), &items, false);
                    }
                    self.set_haderr(true);
                    self.xprintf("%S: %s.\n", &[Arg::W(&tmp), Arg::S(e.as_bytes())]);
                    self.set_haderr(false);
                    i = k + 1;
                    ret = true;
                }
                Some(st) if (st.st_mode & libc::S_IFMT) == libc::S_IFDIR => {
                    if k != i {
                        if i != 0 {
                            self.xputchar('\n' as i32);
                        }
                        let items: Vec<Str> = args[i..k].to_vec();
                        self.print_by_column(Some(&tmp), &items, false);
                    }
                    if k != 0 && args.len() > 1 {
                        self.xputchar('\n' as i32);
                    }
                    self.xprintf("%S:\n", &[Arg::W(&tmp)]);
                    let mut dir: Str = tmp.clone();
                    if dir.last() != Some(&('/' as Char)) {
                        dir.push('/' as Char);
                    }
                    self.list_dir(&dir);
                    i = k + 1;
                }
                _ => {}
            }
            k += 1;
        }
        if k != i {
            if i != 0 {
                self.xputchar('\n' as i32);
            }
            let items: Vec<Str> = args[i..k].to_vec();
            self.print_by_column(Some(&[]), &items, false);
        }
        if ret {
            self.stderror(ERR_SILENT, &[]);
        }
    }
}

fn nls_width(w: &[Char]) -> usize {
    extern "C" {
        fn wcwidth(c: libc::wchar_t) -> libc::c_int;
    }
    w.iter().map(|&c| unsafe { wcwidth((c & CHAR) as libc::wchar_t) }.max(1) as usize).sum()
}

pub fn collate(a: &[Char], b: &[Char]) -> std::cmp::Ordering {
    let ca = std::ffi::CString::new(c2bytes(a)).unwrap_or_default();
    let cb = std::ffi::CString::new(c2bytes(b)).unwrap_or_default();
    unsafe { libc::strcoll(ca.as_ptr(), cb.as_ptr()) }.cmp(&0)
}
