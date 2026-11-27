//! The command line editor (ed.init.c, ed.inputl.c, ed.chared.c,
//! ed.refresh.c, ed.xmap.c, tc.bind.c) and completion (tw.parse.c).
//!
//! The display code drives the terminal with ANSI/VT100 sequences.
use crate::chars::*;
use crate::errors::*;
use crate::gen::keymaps::*;
use crate::printf::Arg;
use crate::shell::*;

#[derive(Clone, Debug)]
pub enum Binding {
    Func(u8),
    Str(Str),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CC {
    Norm,
    ArgHack,
    Refresh,
    NewLine,
    Eof,
    Complete,
    ListChoices,
    ListGlob,
    ExpandGlob,
    ExpandVars,
    NormalizePath,
    NormalizeCommand,
    Which,
    Correct,
    CorrectL,
    Error,
}

#[derive(Clone, Debug)]
enum Looking {
    Zero,
    Command,
    PathCommand,
    File,
    PathFile,
    Directory,
    PathDirectory,
    Text,
    PathText,
    EnvVar,
    ShellVar,
    Variable,
    Alias,
    User,
    Group,
    Job,
    Limit,
    Signal,
    Binding,
    Completion,
    NoneL,
    Explain,
    WordList(Vec<Str>),
    VarList(Str),
}

pub struct Ed {
    pub buf: Str,
    pub cursor: usize,
    pub mark: usize,
    pub killbuf: Str,
    pub killring: Vec<Str>,
    pub argument: i32,
    pub doing_arg: bool,
    pub hist_num: usize,
    pub saved_line: Str,
    pub map: Vec<u8>,
    pub vi: bool,
    pub vi_cmd: bool,
    pub xmap: Vec<(Str, Binding)>,
    pub macros: Vec<(Str, usize)>,
    pub last_cmd: u8,
    pub raw: bool,
    pub cooked: Option<libc::termios>,
    pub cur_row: usize,
    pub search: Str,
    pub pushback: Vec<Char>,
    pub inited: bool,
    pub overwrite: bool,
    pub undo: Option<(Str, usize)>,
    pub last_char_search: Option<(Char, bool, bool)>,
}

impl Default for Ed {
    fn default() -> Self {
        Ed {
            buf: Vec::new(),
            cursor: 0,
            mark: 0,
            killbuf: Vec::new(),
            killring: Vec::new(),
            argument: 1,
            doing_arg: false,
            hist_num: 0,
            saved_line: Vec::new(),
            map: EMACS_MAP.to_vec(),
            vi: false,
            vi_cmd: false,
            xmap: Vec::new(),
            macros: Vec::new(),
            last_cmd: 0,
            raw: false,
            cooked: None,
            cur_row: 0,
            search: Vec::new(),
            pushback: Vec::new(),
            inited: false,
            overwrite: false,
            undo: None,
            last_char_search: None,
        }
    }
}

pub fn ed_setup(sh: &mut Shell) {
    unsafe {
        let mut t: libc::termios = std::mem::zeroed();
        if libc::tcgetattr(sh.shin, &mut t) == 0 {
            sh.ed.cooked = Some(t);
        }
    }
    sh.ed.inited = true;
    default_arrow_keys(&mut sh.ed);
}

pub fn ed_init(sh: &mut Shell) {
    sh.get_term_caps();
    if !sh.ed.inited {
        ed_setup(sh);
    }
}

pub fn restore_tty(sh: &mut Shell) {
    cooked_mode(sh);
}

pub fn cooked_mode(sh: &mut Shell) {
    if sh.ed.raw {
        if let Some(t) = sh.ed.cooked {
            unsafe { libc::tcsetattr(sh.shin, libc::TCSADRAIN, &t) };
        }
        sh.ed.raw = false;
    }
}

fn raw_mode(sh: &mut Shell) -> bool {
    unsafe {
        let mut t: libc::termios = std::mem::zeroed();
        if libc::tcgetattr(sh.shin, &mut t) != 0 {
            return false;
        }
        sh.ed.cooked = Some(t);
        let mut r = t;
        sh.apply_ed_modes(&mut r);
        if libc::tcsetattr(sh.shin, libc::TCSADRAIN, &r) != 0 {
            return false;
        }
    }
    sh.ed.raw = true;
    true
}

fn default_arrow_keys(ed: &mut Ed) {
    let arrows: &[(&str, u8)] = &[
        ("\x1b[A", F_UP_HIST),
        ("\x1b[B", F_DOWN_HIST),
        ("\x1b[C", F_CHARFWD),
        ("\x1b[D", F_CHARBACK),
        ("\x1bOA", F_UP_HIST),
        ("\x1bOB", F_DOWN_HIST),
        ("\x1bOC", F_CHARFWD),
        ("\x1bOD", F_CHARBACK),
        ("\x1b[H", F_TOBEG),
        ("\x1b[F", F_TOEND),
        ("\x1bOH", F_TOBEG),
        ("\x1bOF", F_TOEND),
        ("\x1b[3~", F_DELNEXT),
    ];
    for (s, f) in arrows {
        let k = s2c(s);
        if !ed.xmap.iter().any(|(x, _)| *x == k) {
            ed.xmap.push((k, Binding::Func(*f)));
        }
    }
}

fn char_width(c: Char) -> usize {
    extern "C" {
        fn wcwidth(c: libc::wchar_t) -> libc::c_int;
    }
    let c = c & CHAR;
    if c < 0x20 || c == 0x7f {
        return 2;
    }
    let w = unsafe { wcwidth(c as libc::wchar_t) };
    if w < 0 {
        4
    } else {
        w as usize
    }
}

fn is_word_char(sh: &Shell, c: Char) -> bool {
    let wc = sh.varval("wordchars");
    let wc = if wc.is_empty() { s2c("*?_-.[]~=") } else { wc };
    is_alnum(c) || wc.contains(&c)
}

impl Shell {
    // ---------------------------------------------------------------
    // Display
    // ---------------------------------------------------------------
    fn ed_write(&mut self, b: &[u8]) {
        self.flush();
        let fd = self.shout;
        let mut off = 0;
        while off < b.len() {
            let r = unsafe { libc::write(fd, b[off..].as_ptr() as *const libc::c_void, b.len() - off) };
            if r <= 0 {
                if r < 0 && unsafe { *libc::__error() } == libc::EINTR {
                    continue;
                }
                break;
            }
            off += r as usize;
        }
    }

    fn render_char(out: &mut Vec<u8>, c: Char) {
        let ch = c & CHAR;
        if ch < 0x20 || ch == 0x7f {
            out.push(b'^');
            out.push(if ch == 0x7f { b'?' } else { (ch as u8) | 0x40 });
        } else {
            one_wctomb(out, ch);
        }
    }

    /// Redraw prompt and buffer, leaving the cursor in place.
    pub fn ed_refresh(&mut self) {
        let w = self.term_h().max(1) as usize;
        let mut out: Vec<u8> = Vec::new();
        out.push(b'\r');
        if self.ed.cur_row > 0 {
            out.extend_from_slice(format!("\x1b[{}A", self.ed.cur_row).as_bytes());
        }
        out.extend_from_slice(b"\x1b[J");
        let mut col = 0usize;
        let mut row = 0usize;
        let mut attrs: Char = 0;
        let prompt = self.prompt_str.clone();
        let advance = |col: &mut usize, row: &mut usize, n: usize, out: &mut Vec<u8>| {
            *col += n;
            if *col >= w {
                *row += *col / w;
                *col %= w;
                if *col == 0 {
                    out.extend_from_slice(b" \r");
                }
            }
        };
        for &c in &prompt {
            let a = c & 0x0E00_0000;
            if a != attrs {
                out.extend_from_slice(b"\x1b[0m");
                if a & 0x0200_0000 != 0 {
                    out.extend_from_slice(b"\x1b[7m");
                }
                if a & 0x0400_0000 != 0 {
                    out.extend_from_slice(b"\x1b[1m");
                }
                if a & 0x0800_0000 != 0 {
                    out.extend_from_slice(b"\x1b[4m");
                }
                attrs = a;
            }
            if c & LITERAL != 0 {
                one_wctomb(&mut out, c & CHAR);
                continue;
            }
            let ch = c & CHAR;
            if ch == '\n' as Char {
                out.extend_from_slice(b"\r\n");
                row += 1;
                col = 0;
                continue;
            }
            Self::render_char(&mut out, c);
            advance(&mut col, &mut row, char_width(c), &mut out);
        }
        if attrs != 0 {
            out.extend_from_slice(b"\x1b[0m");
        }
        let mut cpos = (row, col);
        let buf = self.ed.buf.clone();
        for (i, &c) in buf.iter().enumerate() {
            if i == self.ed.cursor {
                cpos = (row, col);
            }
            Self::render_char(&mut out, c);
            advance(&mut col, &mut row, char_width(c), &mut out);
        }
        if self.ed.cursor >= buf.len() {
            cpos = (row, col);
        }
        if row > cpos.0 {
            out.extend_from_slice(format!("\x1b[{}A", row - cpos.0).as_bytes());
        }
        out.push(b'\r');
        if cpos.1 > 0 {
            out.extend_from_slice(format!("\x1b[{}C", cpos.1).as_bytes());
        }
        self.ed.cur_row = cpos.0;
        self.ed_write(&out);
    }

    /// Move the cursor below the input line (PastBottom).
    fn past_bottom(&mut self) {
        self.ed.cursor = self.ed.buf.len();
        self.ed_refresh();
        self.ed_write(b"\r\n");
        self.ed.cur_row = 0;
    }

    fn beep(&mut self) {
        if self.adrof("nobeep").is_some() {
            return;
        }
        if self.aliases.contains_key(&s2c("beepcmd")) {
            self.beep_cmd();
            return;
        }
        if self.adrof("visiblebell").is_some() {
            return;
        }
        self.ed_write(b"\x07");
    }

    // ---------------------------------------------------------------
    // Input
    // ---------------------------------------------------------------
    fn get_next_char(&mut self) -> Option<Char> {
        if let Some(c) = self.ed.pushback.pop() {
            return Some(c);
        }
        while let Some((m, i)) = self.ed.macros.last_mut() {
            if *i < m.len() {
                let c = m[*i];
                *i += 1;
                return Some(c);
            }
            self.ed.macros.pop();
        }
        let mut bytes: Vec<u8> = Vec::new();
        loop {
            let mut b = [0u8; 1];
            let r = unsafe { libc::read(self.shin, b.as_mut_ptr() as *mut libc::c_void, 1) };
            if r < 0 {
                if unsafe { *libc::__error() } == libc::EINTR {
                    self.handle_pending_signals();
                    if self.term_h_val > 0 {
                        self.term_h_val = self.query_term_width();
                    }
                    continue;
                }
                return None;
            }
            if r == 0 {
                return None;
            }
            bytes.push(b[0]);
            if bytes.len() == 1 && b[0] < 0x80 {
                return Some(b[0] as Char);
            }
            let mut wc: libc::wchar_t = 0;
            unsafe { mbtowc(std::ptr::null_mut(), std::ptr::null(), 0) };
            let n = unsafe { mbtowc(&mut wc, bytes.as_ptr() as *const libc::c_char, bytes.len()) };
            if n > 0 {
                return Some(wc as Char);
            }
            if bytes.len() >= 4 || mb_cur_max() == 1 {
                return Some(bytes[0] as Char | INVALID_BYTE);
            }
        }
    }

    /// GetNextCommand: read keys and resolve to a function.
    fn get_next_command(&mut self) -> Option<(u8, Char)> {
        loop {
            let c = self.get_next_char()?;
            let code = c & CHAR;
            if self.ed.xmap.iter().any(|(k, _)| k.len() > 1 && k[0] == code) {
                let mut seq: Str = vec![code];
                let mut handled = false;
                loop {
                    if let Some((_, b)) = self.ed.xmap.iter().find(|(k, _)| *k == seq).cloned() {
                        match b {
                            Binding::Func(f) => return Some((f, *seq.last().unwrap())),
                            Binding::Str(s) => {
                                self.ed.macros.push((s, 0));
                                handled = true;
                                break;
                            }
                        }
                    }
                    let has_prefix = self.ed.xmap.iter().any(|(k, _)| k.len() > seq.len() && k.starts_with(&seq));
                    if !has_prefix {
                        break;
                    }
                    let n = self.get_next_char()?;
                    seq.push(n & CHAR);
                }
                if handled {
                    continue;
                }
                // no sequence matched: re-interpret the keys one by one
                for &x in seq[1..].iter().rev() {
                    self.ed.pushback.push(x);
                }
                let f = self.lookup_map(code);
                if f == F_METANEXT {
                    return self.meta_next();
                }
                return Some((f, code));
            }
            if let Some((_, b)) = self.ed.xmap.iter().find(|(k, _)| k.len() == 1 && k[0] == code).cloned() {
                match b {
                    Binding::Func(f) => return Some((f, code)),
                    Binding::Str(s) => {
                        self.ed.macros.push((s, 0));
                        continue;
                    }
                }
            }
            let f = self.lookup_map(code);
            if f == F_METANEXT {
                return self.meta_next();
            }
            return Some((f, code));
        }
    }

    fn meta_next(&mut self) -> Option<(u8, Char)> {
        let n = self.get_next_char()?;
        let nc = n & CHAR;
        if nc < 0x80 {
            let mf = self.ed.map[(nc | 0x80) as usize];
            return Some((mf, nc | 0x80));
        }
        Some((F_INSERT, nc))
    }

    fn lookup_map(&self, code: Char) -> u8 {
        if code < 256 {
            self.ed.map[code as usize]
        } else {
            F_INSERT
        }
    }

    /// Inputl: read one edited line. Returns None at EOF.
    pub fn inputl(&mut self) -> Option<Str> {
        if !self.ed.inited {
            ed_setup(self);
        }
        if self.term_h_val == 0 {
            self.term_h_val = self.query_term_width();
        }
        if !raw_mode(self) {
            // C: if (Rawmode() < 0) return 0;
            return None;
        }
        self.ed.buf.clear();
        self.ed.cursor = 0;
        self.ed.mark = 0;
        self.ed.hist_num = 0;
        self.ed.argument = 1;
        self.ed.doing_arg = false;
        self.ed.cur_row = 0;
        self.ed.overwrite = false;
        if let Some(v) = self.adrof("inputmode") {
            if let Some(m) = v.first() {
                self.ed.overwrite = eq(m, "overwrite");
            }
        }
        if self.ed.vi {
            self.ed.vi_cmd = false;
            self.ed.map = VI_MAP.to_vec();
        }
        self.ed_refresh();
        let r = self.catch_reset(|s| s.inputl_loop());
        cooked_mode(self);
        match r {
            Ok(v) => v,
            Err(e) => std::panic::resume_unwind(e),
        }
    }

    fn inputl_cooked(&mut self) -> Option<Str> {
        let p = self.prompt_str.clone();
        let mut out = Vec::new();
        for c in p {
            one_wctomb(&mut out, c & CHAR);
        }
        self.ed_write(&out);
        let mut bytes: Vec<u8> = Vec::new();
        loop {
            let mut b = [0u8; 1];
            let r = unsafe { libc::read(self.shin, b.as_mut_ptr() as *mut libc::c_void, 1) };
            if r < 0 {
                if unsafe { *libc::__error() } == libc::EINTR {
                    self.handle_pending_signals();
                    continue;
                }
                break;
            }
            if r == 0 {
                break;
            }
            bytes.push(b[0]);
            if b[0] == b'\n' {
                break;
            }
        }
        if bytes.is_empty() {
            return None;
        }
        let l = bytes2c(&bytes);
        self.inputbuf = l.iter().copied().filter(|&c| c != '\n' as Char).collect();
        Some(l)
    }

    fn inputl_loop(&mut self) -> Option<Str> {
        loop {
            let (cmd, ch) = match self.get_next_command() {
                None => {
                    self.past_bottom();
                    return None;
                }
                Some(x) => x,
            };
            let rv = self.dispatch(cmd, ch);
            self.ed.last_cmd = cmd;
            match rv {
                CC::Refresh => {
                    self.ed_refresh();
                    self.ed.argument = 1;
                    self.ed.doing_arg = false;
                }
                CC::Norm => {
                    self.ed.argument = 1;
                    self.ed.doing_arg = false;
                }
                CC::ArgHack => {}
                CC::Eof => {
                    self.past_bottom();
                    return None;
                }
                CC::Which => {
                    self.past_bottom();
                    let mut lex = self.line_words();
                    if lex.len() > 1 {
                        let _ = self.catch_reset(|s| {
                            s.tellmewhat(&mut lex, false);
                        });
                    }
                    self.flush();
                    self.ed_refresh();
                }
                CC::NewLine => {
                    let crct = if self.inheredoc { Vec::new() } else { self.varval("correct") };
                    if eq(&crct, "cmd") || eq(&crct, "all") {
                        let origin = self.ed.buf.clone();
                        self.past_bottom();
                        if self.spell_line(eq(&crct, "cmd")) == 1 {
                            let change = self.ed.buf.clone();
                            self.beep();
                            // C's Refresh leaves a blank line here
                            self.ed_write(b"\r\n");
                            let cs = c2s(&change);
                            self.printprompt(2, Some(&cs));
                            let saved = std::mem::take(&mut self.ed.buf);
                            self.ed.cursor = 0;
                            self.ed_refresh();
                            self.ed.buf = saved;
                            let ch = self.get_next_char().unwrap_or('n' as Char);
                            if ch == 'y' as Char || ch == ' ' as Char {
                                self.ed_write(b"yes\r\n");
                                self.ed.cur_row = 0;
                            } else {
                                self.ed.buf = origin;
                                if ch == 'e' as Char {
                                    self.ed_write(b"edit\r\n");
                                    self.ed.cur_row = 0;
                                    self.ed.cursor = self.ed.buf.len();
                                    self.printprompt(3, None);
                                    self.ed_refresh();
                                    continue;
                                } else if ch == 'a' as Char {
                                    self.ed_write(b"abort\r\n");
                                    self.ed.cur_row = 0;
                                    self.ed.buf.clear();
                                    self.ed.cursor = 0;
                                    self.printprompt(0, None);
                                    self.ed_refresh();
                                    continue;
                                }
                                self.ed_write(b"no\r\n");
                                self.ed.cur_row = 0;
                            }
                        }
                        let mut l = self.ed.buf.clone();
                        self.inputbuf = l.clone();
                        self.ed.hist_num = 0;
                        l.push('\n' as Char);
                        self.printprompt(1, None);
                        return Some(l);
                    } else if eq(&crct, "complete") {
                        let r = self.complete_line();
                        if r != 1 {
                            self.past_bottom();
                            if r == 0 {
                                self.ed_write(b"No matching command\r\n");
                            } else {
                                self.ed_write(b"Ambiguous command\r\n");
                            }
                            self.ed.cur_row = 0;
                            self.ed_refresh();
                            continue;
                        }
                    }
                    self.past_bottom();
                    let mut l = self.ed.buf.clone();
                    self.inputbuf = l.clone();
                    self.ed.hist_num = 0;
                    l.push('\n' as Char);
                    self.printprompt(1, None);
                    return Some(l);
                }
                CC::Complete => {
                    if self.adrof("autocorrect").is_some() {
                        self.spell_current_word(self.ed.cursor);
                    }
                    let r = self.tenematch_recognize();
                    let matchbeep = self.varval("matchbeep");
                    match r {
                        1 => {}
                        0 => {
                            if matchbeep.is_empty() || eq(&matchbeep, "nomatch") || eq(&matchbeep, "ambiguous") || eq(&matchbeep, "notunique") {
                                self.beep();
                            }
                        }
                        _ => {
                            if matchbeep.is_empty() || eq(&matchbeep, "ambiguous") || eq(&matchbeep, "notunique") {
                                self.beep();
                            }
                            if let Some(al) = self.adrof("autolist") {
                                let amb = al.first().map(|w| eq(w, "ambiguous")).unwrap_or(false);
                                if !amb || r == 3 {
                                    self.past_bottom();
                                    self.tenematch_list();
                                }
                            }
                        }
                    }
                    self.ed_refresh();
                    self.ed.argument = 1;
                    self.ed.doing_arg = false;
                }
                CC::ListChoices => {
                    self.past_bottom();
                    if !self.tenematch_list() {
                        self.beep();
                    }
                    self.ed_refresh();
                    self.ed.argument = 1;
                    self.ed.doing_arg = false;
                }
                CC::ExpandGlob | CC::ListGlob | CC::ExpandVars | CC::NormalizePath | CC::NormalizeCommand => {
                    if !self.expand_word(rv) {
                        self.beep();
                    }
                    self.ed_refresh();
                }
                CC::Correct => {
                    if self.spell_current_word(self.ed.cursor) < 0 {
                        self.beep();
                    }
                    self.ed_refresh();
                }
                CC::CorrectL => {
                    if self.spell_line(false) < 0 {
                        self.beep();
                    }
                    self.ed_refresh();
                }
                CC::Error => {
                    self.ed.doing_arg = false;
                    self.ed.argument = 1;
                    self.beep();
                }
            }
        }
    }

    fn line_words(&self) -> Vec<Str> {
        let mut v: Vec<Str> = Vec::new();
        for w in self.ed.buf.split(|&c| c == ' ' as Char || c == '\t' as Char) {
            if !w.is_empty() {
                v.push(w.to_vec());
            }
        }
        v.push(s2c("\n"));
        v
    }

    // ---------------------------------------------------------------
    // Editor functions (ed.chared.c)
    // ---------------------------------------------------------------
    fn save_undo(&mut self) {
        self.ed.undo = Some((self.ed.buf.clone(), self.ed.cursor));
    }

    fn insert_str(&mut self, s: &[Char]) {
        let n = self.ed.argument.max(1) as usize;
        for _ in 0..n {
            for &c in s {
                if self.ed.overwrite && self.ed.cursor < self.ed.buf.len() {
                    self.ed.buf[self.ed.cursor] = c;
                } else {
                    self.ed.buf.insert(self.ed.cursor, c);
                }
                self.ed.cursor += 1;
            }
        }
    }

    fn kill(&mut self, from: usize, to: usize) {
        let (a, b) = if from < to { (from, to) } else { (to, from) };
        if a == b {
            return;
        }
        let k: Str = self.ed.buf.drain(a..b).collect();
        self.ed.killbuf = k.clone();
        self.ed.killring.insert(0, k);
        let max = c2s(&self.varval("killring")).parse::<usize>().unwrap_or(30);
        self.ed.killring.truncate(max.max(1));
        self.ed.cursor = a;
        if self.ed.mark > self.ed.buf.len() {
            self.ed.mark = self.ed.buf.len();
        }
    }

    fn word_back(&self, mut p: usize) -> usize {
        while p > 0 && !is_word_char(self, self.ed.buf[p - 1]) {
            p -= 1;
        }
        while p > 0 && is_word_char(self, self.ed.buf[p - 1]) {
            p -= 1;
        }
        p
    }

    fn word_fwd(&self, mut p: usize) -> usize {
        let n = self.ed.buf.len();
        while p < n && !is_word_char(self, self.ed.buf[p]) {
            p += 1;
        }
        while p < n && is_word_char(self, self.ed.buf[p]) {
            p += 1;
        }
        p
    }

    fn hist_entry(&self, n: usize) -> Option<crate::hist::Hist> {
        self.histlist.iter().filter(|h| h.hnum >= 0 && h.href >= 0).nth(n.checked_sub(1)?).cloned()
    }

    fn hist_text(&self, h: &crate::hist::Hist) -> Str {
        let mut line = if self.hist_lit && h.histline.is_some() {
            h.histline.clone().unwrap()
        } else {
            crate::hist::sprlex(&h.hlex)
        };
        line.retain(|&c| c != '\n' as Char);
        line.iter().map(|&c| c & TRIM).collect()
    }

    fn get_hist_line(&mut self) {
        let n = self.ed.hist_num;
        if n == 0 {
            self.ed.buf = self.ed.saved_line.clone();
        } else if let Some(h) = self.hist_entry(n) {
            self.ed.buf = self.hist_text(&h);
        }
        self.ed.cursor = self.ed.buf.len();
    }

    fn hist_count(&self) -> usize {
        self.histlist.iter().filter(|h| h.hnum >= 0 && h.href >= 0).count()
    }

    fn hist_search(&mut self, up: bool) -> CC {
        if self.ed.last_cmd != F_UP_SEARCH_HIST && self.ed.last_cmd != F_DOWN_SEARCH_HIST {
            self.ed.search = self.ed.buf[..self.ed.cursor].to_vec();
        }
        if self.ed.hist_num == 0 {
            self.ed.saved_line = self.ed.buf.clone();
        }
        let pat = self.ed.search.clone();
        let total = self.hist_count();
        let mut n = self.ed.hist_num;
        loop {
            if up {
                if n >= total {
                    return CC::Error;
                }
                n += 1;
            } else {
                if n <= 1 {
                    if n == 1 {
                        self.ed.hist_num = 0;
                        self.get_hist_line();
                        return CC::Refresh;
                    }
                    return CC::Error;
                }
                n -= 1;
            }
            if let Some(h) = self.hist_entry(n) {
                let line = self.hist_text(&h);
                let matches = if pat.iter().any(|&c| isglob(c)) {
                    let mut p = pat.clone();
                    p.push('*' as Char);
                    crate::glob::gmatch_csh(self, &line, &p)
                } else {
                    line.starts_with(&pat)
                };
                if matches && line != self.ed.buf {
                    self.ed.hist_num = n;
                    self.get_hist_line();
                    return CC::Refresh;
                }
            }
        }
    }

    fn to_insert_mode(&mut self) {
        self.ed.vi_cmd = false;
        self.ed.map = VI_MAP.to_vec();
    }

    fn dispatch(&mut self, cmd: u8, ch: Char) -> CC {
        let n = self.ed.argument.max(1) as usize;
        let len = self.ed.buf.len();
        match cmd {
            F_INSERT => {
                self.insert_str(&[ch]);
                if self.ed.cursor == self.ed.buf.len()
                    && (0x20..0x7f).contains(&ch)
                    && self.ed.argument == 1
                    && !self.ed.overwrite
                    && self.term_h() > 0
                {
                    let w = self.term_h() as usize;
                    let plen: usize = self.prompt_str.iter().filter(|&&c| c & LITERAL == 0).map(|&c| char_width(c)).sum();
                    let total: usize = plen + self.ed.buf.iter().map(|&c| char_width(c)).sum::<usize>();
                    if total % w != 0 && !self.prompt_str.contains(&('\n' as Char)) {
                        self.ed_write(&[ch as u8]);
                        return CC::Norm;
                    }
                }
                CC::Refresh
            }
            F_DIGIT => {
                if self.ed.doing_arg {
                    let d = (ch & 0x7f) as i32 - '0' as i32;
                    self.ed.argument = self.ed.argument.saturating_mul(10).saturating_add(d);
                    return CC::ArgHack;
                }
                self.insert_str(&[ch]);
                CC::Refresh
            }
            F_ARGDIGIT => {
                let d = (ch & 0x7f) as i32 - '0' as i32;
                if self.ed.doing_arg {
                    self.ed.argument = self.ed.argument.saturating_mul(10).saturating_add(d);
                } else {
                    self.ed.argument = d;
                    self.ed.doing_arg = true;
                }
                CC::ArgHack
            }
            F_ARGFOUR => {
                self.ed.argument = if self.ed.doing_arg { self.ed.argument * 4 } else { 4 };
                self.ed.doing_arg = true;
                CC::ArgHack
            }
            F_NEWLINE => CC::NewLine,
            F_DELPREV => {
                if self.ed.cursor == 0 {
                    return CC::Error;
                }
                let a = self.ed.cursor.saturating_sub(n);
                self.ed.buf.drain(a..self.ed.cursor);
                self.ed.cursor = a;
                CC::Refresh
            }
            F_DELNEXT => {
                if self.ed.cursor >= len {
                    return CC::Error;
                }
                let b = (self.ed.cursor + n).min(len);
                self.ed.buf.drain(self.ed.cursor..b);
                CC::Refresh
            }
            F_DELNEXT_EOF | F_DELNEXT_LIST_EOF | F_DELNEXT_LIST | F_LIST_EOF => {
                if len == 0 && cmd != F_DELNEXT_LIST {
                    return CC::Eof;
                }
                if self.ed.cursor >= len {
                    if cmd == F_DELNEXT_EOF {
                        return CC::Error;
                    }
                    return CC::ListChoices;
                }
                if cmd == F_LIST_EOF {
                    return CC::ListChoices;
                }
                let b = (self.ed.cursor + n).min(len);
                self.ed.buf.drain(self.ed.cursor..b);
                CC::Refresh
            }
            F_SEND_EOF => CC::Eof,
            F_TOEND => {
                self.ed.cursor = len;
                CC::Refresh
            }
            F_TOBEG => {
                self.ed.cursor = 0;
                CC::Refresh
            }
            F_CHARBACK => {
                if self.ed.cursor == 0 {
                    return CC::Error;
                }
                self.ed.cursor = self.ed.cursor.saturating_sub(n);
                CC::Refresh
            }
            F_CHARFWD => {
                if self.ed.cursor >= len {
                    return CC::Error;
                }
                self.ed.cursor = (self.ed.cursor + n).min(len);
                CC::Refresh
            }
            F_QUOTE => match self.get_next_char() {
                None => CC::Eof,
                Some(c) => {
                    self.insert_str(&[c]);
                    CC::Refresh
                }
            },
            F_STARTOVER => {
                self.ed.buf.clear();
                self.ed.cursor = 0;
                CC::Refresh
            }
            F_REDISP => {
                self.ed_write(b"\r\n");
                self.ed.cur_row = 0;
                CC::Refresh
            }
            F_CLEARDISP => {
                self.ed_write(b"\x1b[H\x1b[2J");
                self.ed.cur_row = 0;
                CC::Refresh
            }
            F_KILLEND => {
                let c = self.ed.cursor;
                self.kill(c, len);
                CC::Refresh
            }
            F_KILLBEG => {
                let c = self.ed.cursor;
                self.kill(0, c);
                CC::Refresh
            }
            F_KILLALL => {
                self.kill(0, len);
                CC::Refresh
            }
            F_KILLREGION => {
                let (c, m) = (self.ed.cursor, self.ed.mark.min(len));
                self.kill(c, m);
                CC::Refresh
            }
            F_COPYREGION => {
                let (c, m) = (self.ed.cursor, self.ed.mark.min(len));
                let (a, b) = if c < m { (c, m) } else { (m, c) };
                let k = self.ed.buf[a..b].to_vec();
                self.ed.killbuf = k.clone();
                self.ed.killring.insert(0, k);
                CC::Norm
            }
            F_YANK_KILL => {
                let k = self.ed.killbuf.clone();
                self.ed.mark = self.ed.cursor;
                self.insert_str(&k);
                CC::Refresh
            }
            F_YANK_POP => {
                if (self.ed.last_cmd != F_YANK_KILL && self.ed.last_cmd != F_YANK_POP) || self.ed.killring.is_empty() {
                    return CC::Error;
                }
                let cur = self.ed.killbuf.clone();
                let start = self.ed.cursor.saturating_sub(cur.len());
                self.ed.buf.drain(start..self.ed.cursor);
                self.ed.cursor = start;
                let k = self.ed.killring.remove(0);
                self.ed.killring.push(k);
                self.ed.killbuf = self.ed.killring[0].clone();
                let kb = self.ed.killbuf.clone();
                self.insert_str(&kb);
                CC::Refresh
            }
            F_SET_MARK => {
                self.ed.mark = self.ed.cursor;
                CC::Norm
            }
            F_EXCHANGE_MARK => {
                let m = self.ed.mark.min(len);
                self.ed.mark = self.ed.cursor;
                self.ed.cursor = m;
                CC::Refresh
            }
            F_UP_HIST => {
                if self.ed.hist_num == 0 {
                    self.ed.saved_line = self.ed.buf.clone();
                }
                let total = self.hist_count();
                if self.ed.hist_num + n > total {
                    return CC::Error;
                }
                self.ed.hist_num += n;
                self.get_hist_line();
                if self.ed.vi {
                    self.ed.cursor = 0;
                }
                CC::Refresh
            }
            F_DOWN_HIST => {
                if self.ed.hist_num == 0 {
                    return CC::Error;
                }
                self.ed.hist_num = self.ed.hist_num.saturating_sub(n);
                self.get_hist_line();
                CC::Refresh
            }
            F_UP_SEARCH_HIST => self.hist_search(true),
            F_DOWN_SEARCH_HIST => self.hist_search(false),
            F_CHARSWITCH => {
                let mut c = self.ed.cursor;
                if c == len && c > 0 {
                    c -= 1;
                }
                if c == 0 || len < 2 {
                    return CC::Error;
                }
                self.ed.buf.swap(c - 1, c);
                self.ed.cursor = (c + 1).min(len);
                CC::Refresh
            }
            F_GCHARSWITCH => {
                let c = self.ed.cursor;
                if c < 2 {
                    return CC::Error;
                }
                self.ed.buf.swap(c - 2, c - 1);
                CC::Refresh
            }
            F_WORDBACK => {
                for _ in 0..n {
                    self.ed.cursor = self.word_back(self.ed.cursor);
                }
                CC::Refresh
            }
            F_WORDFWD => {
                for _ in 0..n {
                    self.ed.cursor = self.word_fwd(self.ed.cursor);
                }
                CC::Refresh
            }
            F_DELWORDPREV => {
                let mut p = self.ed.cursor;
                for _ in 0..n {
                    p = self.word_back(p);
                }
                let c = self.ed.cursor;
                self.kill(p, c);
                CC::Refresh
            }
            F_DELWORDNEXT => {
                let mut p = self.ed.cursor;
                for _ in 0..n {
                    p = self.word_fwd(p);
                }
                let c = self.ed.cursor;
                self.kill(c, p);
                CC::Refresh
            }
            F_CASEUPPER | F_CASELOWER | F_CASECAPITAL => {
                for _ in 0..n {
                    let mut p = self.ed.cursor;
                    while p < self.ed.buf.len() && !is_word_char(self, self.ed.buf[p]) {
                        p += 1;
                    }
                    let mut first = true;
                    while p < self.ed.buf.len() && is_word_char(self, self.ed.buf[p]) {
                        let c = self.ed.buf[p];
                        self.ed.buf[p] = match cmd {
                            F_CASEUPPER => to_upper(c),
                            F_CASELOWER => to_lower(c),
                            _ => {
                                if first {
                                    to_upper(c)
                                } else {
                                    to_lower(c)
                                }
                            }
                        };
                        first = false;
                        p += 1;
                    }
                    self.ed.cursor = p;
                }
                CC::Refresh
            }
            F_COPYPREV => {
                let s = self.word_back(self.ed.cursor);
                let w = self.ed.buf[s..self.ed.cursor].to_vec();
                self.insert_str(&w);
                CC::Refresh
            }
            F_LAST_ITEM => {
                if let Some(h) = self.histlist.first() {
                    let ws = h.words_nonl();
                    if let Some(w) = ws.last() {
                        let w: Str = w.iter().map(|&c| c & TRIM).collect();
                        self.insert_str(&w);
                        return CC::Refresh;
                    }
                }
                CC::Error
            }
            F_TOGGLE_HIST => {
                self.hist_lit = !self.hist_lit;
                if self.ed.hist_num > 0 {
                    self.get_hist_line();
                }
                CC::Refresh
            }
            F_COMPLETE | F_COMPLETE_ALL | F_COMPLETE_FWD | F_COMPLETE_BACK => CC::Complete,
            F_LIST_CHOICES | F_LIST_ALL => CC::ListChoices,
            F_LIST_GLOB => CC::ListGlob,
            F_EXPAND_GLOB => CC::ExpandGlob,
            F_EXPAND_VARS => CC::ExpandVars,
            F_PATH_NORM => CC::NormalizePath,
            F_COMMAND_NORM => CC::NormalizeCommand,
            F_WHICH => CC::Which,
            F_CORRECT => CC::Correct,
            F_CORRECT_L => CC::CorrectL,
            F_EXPAND_HISTORY => {
                if self.expand_history_line() {
                    CC::Refresh
                } else {
                    CC::Error
                }
            }
            F_MAGIC_SPACE => {
                self.expand_history_line();
                self.insert_str(&[' ' as Char]);
                CC::Refresh
            }
            F_TTY_INT => {
                unsafe { libc::kill(0, libc::SIGINT) };
                CC::Norm
            }
            F_TTY_QUIT | F_TTY_TSUSP | F_TTY_DSUSP | F_TTY_FLUSHO | F_TTY_STARTO | F_TTY_STOPO => CC::Norm,
            F_INC_BACK | F_INC_FWD => self.isearch(),
            F_RUN_FG_EDITOR => {
                let pp = self.procs.iter().find(|p| p.flags & crate::proc::PSTOPPED != 0 && p.uid == p.job).map(|p| p.uid);
                if let Some(pp) = pp {
                    self.past_bottom();
                    cooked_mode(self);
                    let _ = self.catch_reset(|s| {
                        if s.pstart(pp, true) {
                            s.pjwait(pp);
                        }
                    });
                    raw_mode(self);
                    return CC::Refresh;
                }
                CC::Error
            }
            // ---------------- vi
            V_CMD_MODE => {
                self.ed.vi_cmd = true;
                self.ed.overwrite = false;
                self.ed.map = VICMD_MAP.to_vec();
                if self.ed.cursor > 0 {
                    self.ed.cursor -= 1;
                }
                CC::Refresh
            }
            V_INSERT | V_INSBEG | V_ADD | V_ADDEND => {
                match cmd {
                    V_INSBEG => self.ed.cursor = 0,
                    V_ADD => {
                        if self.ed.cursor < len {
                            self.ed.cursor += 1;
                        }
                    }
                    V_ADDEND => self.ed.cursor = len,
                    _ => {}
                }
                self.save_undo();
                self.to_insert_mode();
                CC::Refresh
            }
            V_ZERO => {
                if self.ed.doing_arg {
                    self.ed.argument = self.ed.argument.saturating_mul(10);
                    return CC::ArgHack;
                }
                self.ed.cursor = 0;
                CC::Refresh
            }
            V_DELPREV => {
                if self.ed.cursor == 0 {
                    return CC::Error;
                }
                self.ed.cursor -= 1;
                self.ed.buf.remove(self.ed.cursor);
                CC::Refresh
            }
            V_WORDFWD | V_WORDBEGNEXT => {
                for _ in 0..n {
                    let mut p = self.ed.cursor;
                    let l = self.ed.buf.len();
                    if p < l {
                        let w = is_word_char(self, self.ed.buf[p]);
                        while p < l && !is_space(self.ed.buf[p]) && is_word_char(self, self.ed.buf[p]) == w {
                            p += 1;
                        }
                        while p < l && is_space(self.ed.buf[p]) {
                            p += 1;
                        }
                    }
                    self.ed.cursor = p;
                }
                CC::Refresh
            }
            V_WORDBACK => {
                for _ in 0..n {
                    self.ed.cursor = self.word_back(self.ed.cursor);
                }
                CC::Refresh
            }
            V_ENDWORD | V_EWORD => {
                for _ in 0..n {
                    let l = self.ed.buf.len();
                    let mut p = self.ed.cursor + 1;
                    while p < l && is_space(self.ed.buf[p]) {
                        p += 1;
                    }
                    while p + 1 < l && !is_space(self.ed.buf[p + 1]) {
                        p += 1;
                    }
                    self.ed.cursor = p.min(l.saturating_sub(1));
                }
                CC::Refresh
            }
            V_REPLONE => {
                if let Some(c) = self.get_next_char() {
                    if self.ed.cursor < len {
                        self.save_undo();
                        self.ed.buf[self.ed.cursor] = c;
                    }
                }
                CC::Refresh
            }
            V_REPLMODE => {
                self.save_undo();
                self.to_insert_mode();
                self.ed.overwrite = true;
                CC::Refresh
            }
            V_SUBSTCHAR => {
                self.save_undo();
                if self.ed.cursor < len {
                    self.ed.buf.remove(self.ed.cursor);
                }
                self.to_insert_mode();
                CC::Refresh
            }
            V_SUBSTLINE => {
                self.save_undo();
                self.kill(0, len);
                self.to_insert_mode();
                CC::Refresh
            }
            V_CHGTOEND => {
                self.save_undo();
                let c = self.ed.cursor;
                self.kill(c, len);
                self.to_insert_mode();
                CC::Refresh
            }
            V_DELMETA | V_CHGMETA => self.vi_meta(cmd == V_CHGMETA),
            V_UNDO => {
                if let Some((b, c)) = self.ed.undo.take() {
                    let cur = (self.ed.buf.clone(), self.ed.cursor);
                    self.ed.buf = b;
                    self.ed.cursor = c.min(self.ed.buf.len());
                    self.ed.undo = Some(cur);
                    return CC::Refresh;
                }
                CC::Error
            }
            V_CHAR_FWD | V_CHAR_BACK | V_CHARTO_FWD | V_CHARTO_BACK | V_RCHAR_FWD | V_RCHAR_BACK => {
                let (c, fwd, to) = match cmd {
                    V_RCHAR_FWD | V_RCHAR_BACK => match self.ed.last_char_search {
                        None => return CC::Error,
                        Some((c, f, t)) => {
                            if cmd == V_RCHAR_FWD {
                                (c, f, t)
                            } else {
                                (c, !f, t)
                            }
                        }
                    },
                    _ => {
                        let c = match self.get_next_char() {
                            None => return CC::Eof,
                            Some(c) => c,
                        };
                        let fwd = cmd == V_CHAR_FWD || cmd == V_CHARTO_FWD;
                        let to = cmd == V_CHARTO_FWD || cmd == V_CHARTO_BACK;
                        self.ed.last_char_search = Some((c, fwd, to));
                        (c, fwd, to)
                    }
                };
                let p = self.ed.cursor;
                let np = if fwd {
                    let mut q = p + 1;
                    while q < len && self.ed.buf[q] != c {
                        q += 1;
                    }
                    if q >= len {
                        return CC::Error;
                    }
                    if to {
                        q - 1
                    } else {
                        q
                    }
                } else {
                    let mut q = p as isize - 1;
                    while q >= 0 && self.ed.buf[q as usize] != c {
                        q -= 1;
                    }
                    if q < 0 {
                        return CC::Error;
                    }
                    if to {
                        q as usize + 1
                    } else {
                        q as usize
                    }
                };
                self.ed.cursor = np;
                CC::Refresh
            }
            V_USH_META | V_DSH_META | V_RSRCH_FWD | V_RSRCH_BACK => {
                let up = cmd == V_USH_META || cmd == V_RSRCH_BACK;
                if cmd == V_USH_META || cmd == V_DSH_META {
                    let lead = if up { '?' as Char } else { '/' as Char };
                    let mut pat: Str = Vec::new();
                    loop {
                        self.ed.buf = vec![lead];
                        self.ed.buf.extend_from_slice(&pat);
                        self.ed.cursor = self.ed.buf.len();
                        self.ed_refresh();
                        match self.get_next_char() {
                            None => return CC::Eof,
                            Some(c) if c == '\r' as Char || c == '\n' as Char => break,
                            Some(c) if c == 0x7f || c == 8 => {
                                pat.pop();
                            }
                            Some(c) => pat.push(c),
                        }
                    }
                    let mut p = vec!['*' as Char];
                    p.extend(pat);
                    self.ed.search = p;
                }
                self.ed.buf.clear();
                self.ed.cursor = 0;
                let lc = self.ed.last_cmd;
                self.ed.last_cmd = if up { F_UP_SEARCH_HIST } else { F_DOWN_SEARCH_HIST };
                let r = self.hist_search(up);
                self.ed.last_cmd = lc;
                r
            }
            V_CM_COMPLETE => {
                if self.ed.cursor < len {
                    self.ed.cursor += 1;
                }
                CC::Complete
            }
            _ => CC::Error,
        }
    }

    fn vi_meta(&mut self, change: bool) -> CC {
        let c = match self.get_next_char() {
            None => return CC::Eof,
            Some(c) => c,
        };
        self.save_undo();
        let len = self.ed.buf.len();
        let cur = self.ed.cursor;
        let target = match char::from_u32(c).unwrap_or('\0') {
            'd' | 'c' => {
                self.kill(0, len);
                if change {
                    self.to_insert_mode();
                }
                return CC::Refresh;
            }
            'w' | 'e' => {
                let mut p = cur;
                while p < len && !is_space(self.ed.buf[p]) {
                    p += 1;
                }
                if c == 'w' as Char && !change {
                    while p < len && is_space(self.ed.buf[p]) {
                        p += 1;
                    }
                }
                p
            }
            'b' => self.word_back(cur),
            '$' => len,
            '0' | '^' => 0,
            'h' => cur.saturating_sub(1),
            'l' | ' ' => (cur + 1).min(len),
            _ => return CC::Error,
        };
        self.kill(cur, target);
        if change {
            self.to_insert_mode();
        } else if self.ed.cursor >= self.ed.buf.len() && self.ed.cursor > 0 {
            self.ed.cursor -= 1;
        }
        CC::Refresh
    }

    fn isearch(&mut self) -> CC {
        let saved = (self.ed.buf.clone(), self.ed.cursor, self.ed.hist_num);
        if self.ed.hist_num == 0 {
            self.ed.saved_line = self.ed.buf.clone();
        }
        let mut pat: Str = Vec::new();
        loop {
            let mut disp = s2c("bck-i-search: ");
            disp.extend_from_slice(&pat);
            disp.push('_' as Char);
            disp.push(' ' as Char);
            let savedp = std::mem::replace(&mut self.prompt_str, disp);
            self.ed_refresh();
            self.prompt_str = savedp;
            let c = match self.get_next_char() {
                None => return CC::Eof,
                Some(c) => c,
            };
            let again = c == 0x12 || c == 0x13;
            if c == 0x7f || c == 8 {
                pat.pop();
            } else if again {
            } else if c == 0x07 {
                self.ed.buf = saved.0;
                self.ed.cursor = saved.1;
                self.ed.hist_num = saved.2;
                return CC::Refresh;
            } else if c < 0x20 || c == 0x1b {
                if c != 0x1b {
                    self.ed.pushback.push(c);
                }
                return CC::Refresh;
            } else {
                pat.push(c);
            }
            let total = self.hist_count();
            let start = if again { self.ed.hist_num + 1 } else { self.ed.hist_num.max(1) };
            let mut found = false;
            for k in start..=total {
                if let Some(h) = self.hist_entry(k) {
                    let line = self.hist_text(&h);
                    if let Some(pos) = (0..line.len()).find(|&i| line[i..].starts_with(&pat)) {
                        self.ed.hist_num = k;
                        self.ed.buf = line;
                        self.ed.cursor = pos;
                        found = true;
                        break;
                    }
                }
            }
            if !found {
                self.beep();
            }
        }
    }

    /// Expand history references (!...) in the line being edited.
    fn expand_history_line(&mut self) -> bool {
        if self.hist == 0 || !self.ed.buf.contains(&self.hist) {
            return false;
        }
        let mut line = self.ed.buf.clone();
        line.push('\n' as Char);
        let saved_ar = (self.arginp.take(), self.arginp_done);
        self.arginp = Some((line, 0));
        self.arginp_done = false;
        let r = self.catch_reset(|s| s.lex(false));
        self.arginp = saved_ar.0;
        self.arginp_done = saved_ar.1;
        self.seterr = None;
        match r {
            Ok((words, true)) => {
                let mut nb: Str = Vec::new();
                for (i, w) in words.iter().enumerate() {
                    if w.first() == Some(&('\n' as Char)) {
                        break;
                    }
                    if i > 0 {
                        nb.push(' ' as Char);
                    }
                    nb.extend(w.iter().map(|&c| c & TRIM));
                }
                self.ed.buf = nb;
                self.ed.cursor = self.ed.buf.len();
                true
            }
            _ => false,
        }
    }

    // ---------------------------------------------------------------
    // Completion (tw.parse.c, simplified)
    // ---------------------------------------------------------------

    /// The word under the cursor: (start index, unquoted word, open quote,
    /// whether it is in command position).
    fn current_word(&self) -> (usize, Str, Char, bool) {
        let buf = &self.ed.buf[..self.ed.cursor];
        let mut start = 0usize;
        let mut qu: Char = 0;
        let mut word: Str = Vec::new();
        let mut i = 0;
        while i < buf.len() {
            let c = buf[i];
            if qu == 0 && c == '\\' as Char && i + 1 < buf.len() {
                word.push(buf[i + 1]);
                i += 2;
                continue;
            }
            if c == '\'' as Char || c == '"' as Char {
                if qu == 0 {
                    qu = c;
                    i += 1;
                    continue;
                } else if qu == c {
                    qu = 0;
                    i += 1;
                    continue;
                }
            }
            if qu == 0 && (c == ' ' as Char || c == '\t' as Char || any(";&|()<>`", c)) {
                start = i + 1;
                word.clear();
                i += 1;
                continue;
            }
            word.push(c);
            i += 1;
        }
        let mut k = start as isize - 1;
        let mut cmdpos = true;
        while k >= 0 {
            let c = self.ed.buf[k as usize];
            if c == ' ' as Char || c == '\t' as Char {
                k -= 1;
                continue;
            }
            cmdpos = any(";&|(`", c);
            break;
        }
        (start, word, qu, cmdpos)
    }

    /// Candidate completions: (names with is_dir, typed directory part,
    /// suffix override). Consults `complete` rules first (tw_complete).
    fn complete_items(&mut self, word: &[Char], cmdpos: bool) -> (Vec<(Str, bool)>, Str) {
        let (v, d, suf, _) = self.complete_items_x(word, cmdpos);
        self.comp_suffix = suf;
        (v, d)
    }

    fn complete_items_x(&mut self, word: &[Char], cmdpos: bool) -> (Vec<(Str, bool)>, Str, Option<Option<Char>>, usize) {
        let mut looking = if cmdpos { Looking::Command } else { Looking::Zero };
        let mut pat: Option<Str> = None;
        let mut suffix: Option<Option<Char>> = None;
        let mut word: Str = word.to_vec();
        let mut skip = 0usize;
        if let Some((l, p, sfx, n)) = self.tw_complete(&word, cmdpos) {
            looking = l;
            pat = p;
            suffix = sfx;
            skip = n;
            word = word[n..].to_vec();
        }
        let (mut items, mut dirpart) = self.collect(looking.clone(), &word, pat.as_deref());
        if skip > 0 {
            // the 'c' pattern prefix stays in front of the word
            let mut d: Str = Vec::new();
            d.extend_from_slice(&self.comp_prefix_skip(skip));
            d.extend(dirpart);
            dirpart = d;
        }
        if let Some(p) = &pat {
            if !matches!(looking, Looking::WordList(_) | Looking::VarList(_) | Looking::PathFile | Looking::PathDirectory | Looking::PathText | Looking::PathCommand) {
                let p = p.clone();
                items.retain(|(n, isdir)| *isdir || crate::glob::gmatch_csh(self, n, &p));
            }
        }
        (items, dirpart, suffix, skip)
    }

    fn comp_prefix_skip(&self, n: usize) -> Str {
        let (_start, word, _qu, _cmd) = self.current_word();
        word[..n.min(word.len())].to_vec()
    }

    /// tw_complete: apply programmable completion rules.
    fn tw_complete(&mut self, word: &[Char], cmdpos: bool) -> Option<(Looking, Option<Str>, Option<Option<Char>>, usize)> {
        if self.completions.is_empty() {
            return None;
        }
        // the command line from the start of this command up to the cursor
        let buf = self.ed.buf[..self.ed.cursor].to_vec();
        let mut cmd_start = 0;
        let mut qu: Char = 0;
        for (i, &c) in buf.iter().enumerate() {
            if c == '\'' as Char || c == '"' as Char {
                if qu == 0 {
                    qu = c;
                } else if qu == c {
                    qu = 0;
                }
            }
            if qu == 0 && any(";&|(`", c) {
                cmd_start = i + 1;
            }
        }
        let line: Str = buf[cmd_start..].to_vec();
        let mut wl: Vec<Str> = Vec::new();
        for t in line.split(|&c| is_space(c)) {
            if t.is_empty() {
                continue;
            }
            if t.iter().any(|&c| cmap(c, _META) || c == '#' as Char) {
                return None;
            }
            wl.push(t.iter().map(|&c| c & !QUOTE).collect());
        }
        if wl.is_empty() {
            return None;
        }
        let cmdname = wl[0].clone();
        // tw_find
        let keys: Vec<Str> = self.completions.keys().cloned().collect();
        let mut vec: Option<Vec<Str>> = None;
        for k in keys {
            if cmdpos {
                if k.first() != Some(&('-' as Char)) {
                    continue;
                }
                if crate::glob::gmatch_csh(self, &cmdname, &k[1..]) {
                    vec = self.completions.get(&k).map(|v| v.vec.clone());
                    break;
                }
            } else if crate::glob::gmatch_csh(self, &cmdname, &k) {
                vec = self.completions.get(&k).map(|v| v.vec.clone());
                break;
            }
        }
        let vec = vec?;
        if word.is_empty() {
            wl.push(Vec::new());
        }
        let wordno = wl.len();
        for rule in vec {
            if rule.is_empty() {
                continue;
            }
            let cmd = rule[0];
            let pos: Option<Str> = match char::from_u32(cmd).unwrap_or('\0') {
                'N' => Some(if wordno < 3 { vec![!0u32] } else { wl[wordno - 3].clone() }),
                'n' => Some(if wordno < 2 { vec![!0u32] } else { wl[wordno - 2].clone() }),
                'c' | 'C' => Some(if wordno < 1 { vec![!0u32] } else { wl[wordno - 1].clone() }),
                'p' => None,
                _ => {
                    let cs = c2bytes(&[cmd]);
                    self.stderror(ERR_COMPINV, &[Arg::S(b"command"), Arg::S(&cs)]);
                }
            };
            if rule.len() < 2 {
                continue;
            }
            let sep = rule[1];
            if !is_punct(sep) {
                self.stderror(ERR_COMPINV, &[Arg::S(b"separator"), Arg::C(sep as i64)]);
            }
            let mut k = 2;
            let ran = tw_dollar(&rule, &mut k, sep, &wl);
            let ran = match ran {
                None => {
                    let rs = c2bytes(&rule[2..]);
                    self.stderror(ERR_COMPMIS, &[Arg::C(sep as i64), Arg::S(b"pattern"), Arg::S(&rs)]);
                }
                Some(r) => r,
            };
            if ran.is_empty() {
                let what: &[u8] = if cmd == 'p' as Char { b"range" } else { b"pattern" };
                self.stderror(ERR_COMPINC, &[Arg::S(what), Arg::S(b"")]);
            }
            let com = match tw_dollar(&rule, &mut k, sep, &wl) {
                None => {
                    let rs = c2bytes(&rule[2..]);
                    self.stderror(ERR_COMPMIS, &[Arg::C(sep as i64), Arg::S(b"completion"), Arg::S(&rs)]);
                }
                Some(c) => c,
            };
            let suf: Option<Option<Char>> = if k < rule.len() {
                if rule[k] == sep {
                    Some(None)
                } else {
                    Some(Some(rule[k]))
                }
            } else {
                None
            };
            let mut skip = 0usize;
            match char::from_u32(cmd).unwrap_or('\0') {
                'p' => {
                    if !self.tw_pos(&ran, wordno as i64 - 1) {
                        continue;
                    }
                }
                'N' | 'n' | 'c' | 'C' => {
                    let exact = cmd == 'N' as Char || cmd == 'n' as Char;
                    let p = pos.unwrap();
                    let n = if exact {
                        if crate::glob::gmatch_csh(self, &p, &ran) {
                            p.len() as i64
                        } else {
                            -1
                        }
                    } else {
                        let mut end = 0usize;
                        if crate::glob::gnmatch(self, &p, &ran, Some(&mut end)) {
                            end as i64
                        } else {
                            -1
                        }
                    };
                    if n < 0 {
                        continue;
                    }
                    if cmd == 'c' as Char {
                        skip = n as usize;
                    }
                }
                _ => {}
            }
            let r = self.tw_result(&com)?;
            return Some((r.0, r.1, suf, skip));
        }
        None
    }

    fn tw_pos(&mut self, ran: &[Char], wno: i64) -> bool {
        if eq(ran, "*") {
            return true;
        }
        match ran.iter().position(|&c| c == '-' as Char) {
            None => wno == self.getn(ran),
            Some(0) => wno <= self.getn(&ran[1..]),
            Some(i) => {
                let lo = self.getn(&ran[..i]);
                if i + 1 >= ran.len() {
                    lo <= wno
                } else {
                    let hi = self.getn(&ran[i + 1..]);
                    lo <= wno && wno <= hi
                }
            }
        }
    }

    fn tw_result(&mut self, act: &[Char]) -> Option<(Looking, Option<Str>)> {
        let a0 = act.first().map(|&c| c & !QUOTE).unwrap_or(0);
        let looking = match char::from_u32(a0).unwrap_or('\0') {
            'X' => Looking::Completion,
            'S' => Looking::Signal,
            'a' => Looking::Alias,
            'b' => Looking::Binding,
            'c' => Looking::Command,
            'C' => Looking::PathCommand,
            'd' => Looking::Directory,
            'D' => Looking::PathDirectory,
            'e' => Looking::EnvVar,
            'f' => Looking::File,
            'F' => Looking::PathFile,
            'g' => Looking::Group,
            'j' => Looking::Job,
            'l' => Looking::Limit,
            'n' => Looking::NoneL,
            's' => Looking::ShellVar,
            't' => Looking::Text,
            'T' => Looking::PathText,
            'v' => Looking::Variable,
            'u' => Looking::User,
            'x' => Looking::Explain,
            '$' => {
                let v = stripped(&act[1..]);
                return Some((Looking::VarList(v), None));
            }
            '(' => {
                let mut v = stripped(&act[1..]);
                if let Some(p) = v.iter().position(|&c| c == ')' as Char) {
                    v.truncate(p);
                }
                let words: Vec<Str> = v.split(|&c| is_space(c)).filter(|w| !w.is_empty()).map(|w| w.to_vec()).collect();
                return Some((Looking::WordList(words), None));
            }
            '`' => {
                let mut res: Str = act.to_vec();
                if let Some(p) = res[1..].iter().position(|&c| c == '`' as Char) {
                    res.truncate(p + 2);
                }
                if !self.didfds {
                    self.dcopy(self.shin, 0);
                    self.dcopy(self.shout, 1);
                    self.dcopy(self.shdiag, 2);
                }
                let r = self.catch_reset(|s| s.globone(&res, crate::glob::G_APPEND));
                return match r {
                    Ok(p) => {
                        let words: Vec<Str> = p.split(|&c| is_space(c)).filter(|w| !w.is_empty()).map(|w| w.to_vec()).collect();
                        Some((Looking::WordList(words), None))
                    }
                    Err(_) => None,
                };
            }
            _ => {
                let ab = c2bytes(act);
                self.stderror(ERR_COMPCOM, &[Arg::S(&ab)]);
            }
        };
        match act.get(1).map(|&c| c & !QUOTE) {
            None | Some(0) => Some((looking, None)),
            Some(c) if c == ':' as Char => Some((looking, Some(stripped(&act[2..])))),
            _ => {
                let ab = c2bytes(act);
                self.stderror(ERR_COMPCOM, &[Arg::S(&ab)]);
            }
        }
    }

    /// Collect candidates for a completion type.
    fn collect(&mut self, looking: Looking, word: &[Char], _pat: Option<&[Char]>) -> (Vec<(Str, bool)>, Str) {
        let mut out: Vec<(Str, bool)> = Vec::new();
        // SPECIAL HARDCODED COMPLETIONS: ~user and foo$variable
        if word.first() == Some(&('~' as Char)) && !word.contains(&('/' as Char)) {
            let pre = &word[1..];
            unsafe {
                libc::setpwent();
                loop {
                    let pw = libc::getpwent();
                    if pw.is_null() {
                        break;
                    }
                    let n = bytes2c(std::ffi::CStr::from_ptr((*pw).pw_name).to_bytes());
                    if n.starts_with(pre) && !out.iter().any(|(x, _)| *x == n) {
                        out.push((n, true));
                    }
                }
                libc::endpwent();
            }
            out.sort();
            return (out, s2c("~"));
        }
        if !word.contains(&('/' as Char)) {
            if let Some(d) = strrchr(word, '$') {
                let mut t = d + 1;
                let brace = word.get(t) == Some(&('{' as Char));
                if !brace || !word[d..].contains(&('}' as Char)) {
                    if brace {
                        t += 1;
                    }
                    let pre: Str = word[t..].to_vec();
                    let mut names: Vec<Str> = self.shvhed.keys().cloned().collect();
                    for e in &self.str_environ {
                        let n: Str = e.iter().take_while(|&&c| c != '=' as Char).copied().collect();
                        if !names.contains(&n) {
                            names.push(n);
                        }
                    }
                    names.sort();
                    for n in names {
                        if n.starts_with(&pre) {
                            out.push((n, false));
                        }
                    }
                    return (out, word[..t].to_vec());
                }
            }
        }
        let names_from = |out: &mut Vec<(Str, bool)>, names: Vec<Str>, pre: &[Char]| {
            for n in names {
                if n.starts_with(pre) && !out.iter().any(|(x, _)| *x == n) {
                    out.push((n, false));
                }
            }
        };
        match looking {
            Looking::Zero | Looking::Command => {}
            Looking::NoneL | Looking::Explain | Looking::Completion | Looking::Binding => return (out, Vec::new()),
            Looking::WordList(ws) => {
                names_from(&mut out, ws, word);
                out.sort_by(|a, b| a.0.cmp(&b.0));
                return (out, Vec::new());
            }
            Looking::VarList(v) => {
                let ws = self.adrof_c(&v).unwrap_or_default();
                names_from(&mut out, ws, word);
                out.sort_by(|a, b| a.0.cmp(&b.0));
                return (out, Vec::new());
            }
            Looking::Alias => {
                let ks: Vec<Str> = self.aliases.keys().cloned().collect();
                names_from(&mut out, ks, word);
                return (out, Vec::new());
            }
            Looking::ShellVar | Looking::EnvVar | Looking::Variable => {
                let mut ks: Vec<Str> = Vec::new();
                if !matches!(looking, Looking::EnvVar) {
                    ks.extend(self.shvhed.keys().cloned());
                }
                if !matches!(looking, Looking::ShellVar) {
                    for e in &self.str_environ {
                        ks.push(e.iter().take_while(|&&c| c != '=' as Char).copied().collect());
                    }
                }
                ks.sort();
                names_from(&mut out, ks, word);
                return (out, Vec::new());
            }
            Looking::Job => {
                let ks: Vec<Str> = self.procs.iter().filter(|p| p.uid == p.job && p.procid != 0).map(|p| p.command.clone()).collect();
                names_from(&mut out, ks, word);
                return (out, Vec::new());
            }
            Looking::Limit => {
                let ks: Vec<Str> = crate::func::limits().iter().map(|l| s2c(l.name)).collect();
                names_from(&mut out, ks, word);
                return (out, Vec::new());
            }
            Looking::Signal => {
                let ks: Vec<Str> = crate::proc::SIGNALS.iter().map(|x| s2c(x.1)).collect();
                names_from(&mut out, ks, word);
                return (out, Vec::new());
            }
            Looking::User => {
                let mut ks: Vec<Str> = Vec::new();
                unsafe {
                    libc::setpwent();
                    loop {
                        let pw = libc::getpwent();
                        if pw.is_null() {
                            break;
                        }
                        ks.push(bytes2c(std::ffi::CStr::from_ptr((*pw).pw_name).to_bytes()));
                    }
                    libc::endpwent();
                }
                ks.sort();
                names_from(&mut out, ks, word);
                return (out, Vec::new());
            }
            Looking::Group => {
                let mut ks: Vec<Str> = Vec::new();
                unsafe {
                    libc::setgrent();
                    loop {
                        let g = libc::getgrent();
                        if g.is_null() {
                            break;
                        }
                        ks.push(bytes2c(std::ffi::CStr::from_ptr((*g).gr_name).to_bytes()));
                    }
                    libc::endgrent();
                }
                ks.sort();
                names_from(&mut out, ks, word);
                return (out, Vec::new());
            }
            _ => {}
        }
        let cmdpos = matches!(looking, Looking::Command);
        let slash = strrchr(word, '/');
        let (dirpart, name): (Str, Str) = match slash {
            Some(i) => (word[..=i].to_vec(), word[i + 1..].to_vec()),
            None => (Vec::new(), word.to_vec()),
        };
        if cmdpos && slash.is_none() {
            let mut names: Vec<(Str, bool)> = Vec::new();
            for k in self.aliases.keys() {
                if k.starts_with(&name) {
                    names.push((k.clone(), false));
                }
            }
            for b in crate::func::BFUNC {
                let nm = s2c(b.0);
                if nm.starts_with(&name) {
                    names.push((nm, false));
                }
            }
            if let Some(path) = self.adrof("path") {
                for d in path {
                    let dd = if d.is_empty() { s2c(".") } else { d.clone() };
                    let entries = crate::glob::read_dir_names(&c2bytes(&dd)).unwrap_or_default();
                    for e in entries {
                        let nm = bytes2c(&e);
                        if !nm.starts_with(&name) || e == b"." || e == b".." {
                            continue;
                        }
                        if nm.first() == Some(&('.' as Char)) && name.first() != Some(&('.' as Char)) {
                            continue;
                        }
                        let mut full = dd.clone();
                        full.push('/' as Char);
                        full.extend_from_slice(&nm);
                        if crate::exec::executable(None, &full, false) {
                            names.push((nm, false));
                        }
                    }
                }
            }
            names.sort_by(|a, b| a.0.cmp(&b.0));
            names.dedup_by(|a, b| a.0 == b.0);
            return (names, dirpart);
        }
        // files (optionally relative to a path variable for F/D/T/C)
        let mut dirs: Vec<Str> = Vec::new();
        let is_path = matches!(looking, Looking::PathFile | Looking::PathDirectory | Looking::PathText | Looking::PathCommand);
        if is_path {
            let mut d: Str = _pat.map(|p| p.to_vec()).unwrap_or_default();
            if !d.is_empty() && d.last() != Some(&('/' as Char)) {
                d.push('/' as Char);
            }
            d.extend_from_slice(&dirpart);
            if d.is_empty() {
                d = s2c(".");
            }
            dirs.push(d);
        } else if dirpart.is_empty() {
            dirs.push(s2c("."));
        } else {
            let mut d = dirpart.clone();
            if d.first() == Some(&('~' as Char)) {
                let end = d.iter().position(|&c| c == '/' as Char).unwrap_or(d.len());
                let user: Str = d[1..end].to_vec();
                if let Some(h) = self.gethdir(&user) {
                    let mut nd = h;
                    nd.extend_from_slice(&d[end..]);
                    d = nd;
                }
            }
            if d.contains(&('$' as Char)) {
                if let Some(x) = self.dollar(&d) {
                    d = stripped(&x);
                }
            }
            dirs.push(d);
        }
        let lf = self.varval("listflags");
        let showall = lf.contains(&('a' as Char));
        let showdot = lf.contains(&('A' as Char)) || showall;
        for exp_dir in dirs {
            let entries = crate::glob::read_dir_names(&c2bytes(&exp_dir)).unwrap_or_default();
            for e in entries {
                let nm = bytes2c(&e);
                if !nm.starts_with(&name) {
                    continue;
                }
                if (e == b"." || e == b"..") && !(showall && name.first() == Some(&('.' as Char))) {
                    continue;
                }
                if nm.first() == Some(&('.' as Char)) && name.is_empty() && !showdot {
                    continue;
                }
                let mut full = exp_dir.clone();
                if full.last() != Some(&('/' as Char)) {
                    full.push('/' as Char);
                }
                full.extend_from_slice(&nm);
                let isdir = crate::exp::stat_path(&c2bytes(&full)).map(|s| (s.st_mode & libc::S_IFMT) == libc::S_IFDIR).unwrap_or(false);
                match looking {
                    Looking::Directory | Looking::PathDirectory if !isdir => continue,
                    Looking::Text | Looking::PathText if isdir => continue,
                    _ => {}
                }
                out.push((nm, isdir));
            }
        }
        out.sort_by(|a, b| crate::lsf::collate(&a.0, &b.0));
        (out, dirpart)
    }

    /// RECOGNIZE: 0 no match, 1 unique, 2 ambiguous (prefix grew),
    /// 3 ambiguous (no progress).
    fn tenematch_recognize(&mut self) -> i32 {
        let (start, word, qu, cmdpos) = self.current_word();
        let (mut items, dirpart) = self.complete_items(&word, cmdpos);
        if items.len() > 1 {
            if let Some(fi) = self.adrof("fignore") {
                let filtered: Vec<(Str, bool)> =
                    items.iter().filter(|(n, _)| !fi.iter().any(|s| !s.is_empty() && n.ends_with(s))).cloned().collect();
                if !filtered.is_empty() {
                    items = filtered;
                }
            }
        }
        if items.is_empty() {
            return 0;
        }
        let mut lcp: Str = items[0].0.clone();
        for (nm, _) in &items[1..] {
            let k = lcp.iter().zip(nm.iter()).take_while(|(a, b)| a == b).count();
            lcp.truncate(k);
        }
        let unique = items.len() == 1 || (self.adrof("recexact").is_some() && items.iter().any(|(nm, _)| *nm == lcp));
        let is_var = word.first() == Some(&('$' as Char));
        let is_user = word.first() == Some(&('~' as Char)) && !word.contains(&('/' as Char));
        let mut newword: Str = if is_user { s2c("~") } else { Vec::new() };
        if !is_user {
            for &c in &dirpart {
                if qu == 0 && !is_var && c != '~' as Char && c != '$' as Char && (cmap(c, _META | _GLOB | _QF | _QB | _ESC) || c == '!' as Char) {
                    newword.push('\\' as Char);
                }
                newword.push(c);
            }
        }
        for &c in &lcp {
            if qu == 0 && !is_var && (cmap(c, _META | _GLOB | _QF | _QB | _ESC | _DOL) || c == '!' as Char) {
                newword.push('\\' as Char);
            }
            newword.push(c);
        }
        if unique {
            let isdir = items.iter().find(|(nm, _)| *nm == lcp).map(|x| x.1).unwrap_or(items[0].1);
            if let Some(sfx) = self.comp_suffix.clone() {
                if let Some(c) = sfx {
                    newword.push(c);
                }
            } else if is_user || (isdir && !is_var) {
                newword.push('/' as Char);
            } else if self.adrof("addsuffix").is_some() {
                if qu != 0 {
                    newword.push(qu);
                }
                newword.push(' ' as Char);
            }
        }
        let cur = self.ed.cursor;
        let old: Str = self.ed.buf[start..cur].to_vec();
        let progressed = old != newword;
        self.ed.buf.splice(start..cur, newword.iter().copied());
        self.ed.cursor = start + newword.len();
        if unique {
            1
        } else if progressed {
            2
        } else {
            3
        }
    }

    /// LIST: print the choices. Returns false if none.
    fn tenematch_list(&mut self) -> bool {
        let (_start, word, _qu, cmdpos) = self.current_word();
        let (items, dirpart) = self.complete_items(&word, cmdpos);
        if items.is_empty() {
            return false;
        }
        let is_var = word.first() == Some(&('$' as Char));
        let is_user = word.first() == Some(&('~' as Char)) && !word.contains(&('/' as Char));
        if let Ok(m) = c2s(&self.varval("listmax")).parse::<usize>() {
            if m > 0 && items.len() > m {
                self.xprintf("There are %d items, list them anyway? [n/y] ", &[Arg::I(items.len() as i64)]);
                self.flush();
                let c = self.get_next_char().unwrap_or(0);
                self.xputchar('\n' as i32);
                if c != 'y' as Char && c != 'Y' as Char {
                    return true;
                }
            }
        }
        if (cmdpos && dirpart.is_empty()) || is_var || is_user {
            let mut ns: Vec<Str> = items
                .iter()
                .map(|(nm, isd)| {
                    let mut v = nm.clone();
                    v.push(if is_user && *isd { '/' as Char } else { ' ' as Char });
                    v
                })
                .collect();
            ns.sort_by(|a, b| crate::lsf::collate(a, b));
            self.print_by_column(None, &ns, true);
        } else {
            let d = if dirpart.is_empty() { s2c("./") } else { dirpart.clone() };
            let mut withsuf: Vec<Str> = Vec::new();
            for (nm, _) in items {
                let ft = self.get_filetype(Some(&d), &nm, true);
                let mut w = nm;
                w.push(ft.suffix);
                withsuf.push(w);
            }
            withsuf.sort_by(|a, b| crate::lsf::collate(a, b));
            self.print_by_column(Some(&d), &withsuf, true);
        }
        self.flush();
        true
    }

    fn expand_word(&mut self, how: CC) -> bool {
        let (start, word, _qu, _cmdpos) = self.current_word();
        if word.is_empty() {
            return false;
        }
        let result: Vec<Str> = match how {
            CC::ExpandGlob | CC::ListGlob => {
                let w = word.clone();
                match self.catch_reset(|s| s.glob_all_or_error(&[w])) {
                    Ok(v) => v,
                    Err(_) => return false,
                }
            }
            CC::ExpandVars => match self.dollar(&word) {
                Some(x) => vec![stripped(&x)],
                None => return false,
            },
            CC::NormalizePath => vec![self.dnormalize(&word, true)],
            CC::NormalizeCommand => {
                let mut lex = vec![word.clone(), s2c("\n")];
                match self.tellmewhat(&mut lex, true) {
                    (true, Some(p)) => vec![p],
                    _ => return false,
                }
            }
            _ => return false,
        };
        if how == CC::ListGlob {
            self.past_bottom();
            let mut r: Vec<Str> = result
                .iter()
                .map(|w| {
                    let mut v = w.clone();
                    v.push(' ' as Char);
                    v
                })
                .collect();
            r.sort_by(|a, b| crate::lsf::collate(a, b));
            self.print_by_column(None, &r, true);
            return true;
        }
        let mut nw: Str = Vec::new();
        for (i, w) in result.iter().enumerate() {
            if i > 0 {
                nw.push(' ' as Char);
            }
            nw.extend_from_slice(w);
        }
        let cur = self.ed.cursor;
        self.ed.buf.splice(start..cur, nw.iter().copied());
        self.ed.cursor = start + nw.len();
        true
    }


    // ---------------------------------------------------------------
    // Spelling correction (tw.spell.c, SpellLine)
    // ---------------------------------------------------------------

    /// spell_me: correct each path component. Returns (-1 hopeless,
    /// 0 unchanged, 1 changed, new word).
    fn spell_me(&mut self, old: &[Char], cmdpos: bool) -> (i32, Str) {
        let mut newname: Str = Vec::new();
        let mut i = 0;
        let mut foundslash = false;
        loop {
            while i < old.len() && old[i] == '/' as Char {
                newname.push(old[i]);
                i += 1;
                foundslash = true;
            }
            if i + 1 == old.len() {
                newname.push(old[i]);
                i += 1;
            }
            if i >= old.len() {
                let changed = stripped(&newname) != stripped(old);
                return (changed as i32, newname);
            }
            let mut comp: Str = Vec::new();
            while i < old.len() && old[i] != '/' as Char {
                comp.push(old[i]);
                i += 1;
            }
            let more = i < old.len();
            let as_cmd = cmdpos && !foundslash && !more;
            let looking = if as_cmd { Looking::Command } else { Looking::File };
            let (items, _) = self.collect(looking, &newname, None);
            let mut d = 4;
            let mut best: Option<Str> = None;
            for (item, _isdir) in items {
                if item == s2c(".") || item == s2c("..") {
                    continue;
                }
                let nd = spdist(&comp, &item);
                if nd <= d && nd != 4 {
                    best = Some(item);
                    d = nd;
                    if d == 0 {
                        break;
                    }
                }
            }
            match best {
                None => return (-1, old.to_vec()),
                Some(b) => newname.extend(b),
            }
        }
    }

    /// Spell-correct the word ending at `end`. Returns -1, 0 or 1.
    fn spell_current_word(&mut self, end: usize) -> i32 {
        let save = self.ed.cursor;
        self.ed.cursor = end;
        let (start, word, qu, cmdpos) = self.current_word();
        self.ed.cursor = save;
        if word.is_empty() || word.iter().any(|&c| isglob(c)) {
            return 0;
        }
        if cmdpos && word.contains(&('/' as Char)) && crate::exec::executable(None, &word, false) {
            return 0;
        }
        if word.first() == Some(&('~' as Char)) || word.contains(&('$' as Char)) {
            return 0;
        }
        let (r, nw) = self.spell_me(&word, cmdpos);
        if r != 1 {
            return r;
        }
        let mut q: Str = Vec::new();
        for &c in &nw {
            if qu == 0 && (cmap(c, _META | _GLOB | _QF | _QB | _ESC | _DOL) || c == '!' as Char) {
                q.push('\\' as Char);
            }
            q.push(c);
        }
        let oldlen = end - start;
        self.ed.buf.splice(start..end, q.iter().copied());
        if self.ed.cursor >= end {
            self.ed.cursor = self.ed.cursor + q.len() - oldlen;
        } else if self.ed.cursor > start {
            self.ed.cursor = start + q.len();
        }
        1
    }

    fn mismatch(&self, c: Char) -> bool {
        c == 0 || c == self.hist || c == self.histsub || any("\\-%", c)
    }

    /// Word end positions (exclusive) of all words, in order.
    fn line_word_spans(&self) -> Vec<(usize, usize)> {
        let b = &self.ed.buf;
        let isdelim = |c: Char| (ismeta(c) && c != '#' as Char) || iscmdmeta(c);
        let mut out = Vec::new();
        let mut p = 0;
        while p < b.len() {
            while p < b.len() && isdelim(b[p]) {
                p += 1;
            }
            let s = p;
            while p < b.len() && ((p != s && b[p - 1] == '\\' as Char) || !isdelim(b[p])) {
                p += 1;
            }
            if p > s {
                out.push((s, p));
            }
        }
        out
    }

    /// SpellLine: 1 if something was corrected, -1 if something could not
    /// be, 0 otherwise.
    fn spell_line(&mut self, cmdonly: bool) -> i32 {
        let mut matchval = 0;
        let mut k = 0;
        loop {
            let spans = self.line_word_spans();
            if k >= spans.len() {
                break;
            }
            let (s, e) = spans[k];
            k += 1;
            if self.mismatch(self.ed.buf[s]) {
                continue;
            }
            let save = self.ed.cursor;
            self.ed.cursor = e;
            let (_st, _w, _q, cmdpos) = self.current_word();
            self.ed.cursor = save;
            if cmdonly && !cmdpos {
                continue;
            }
            match self.spell_current_word(e) {
                1 => matchval = 1,
                -1 => {
                    if matchval == 0 {
                        matchval = -1
                    }
                }
                _ => {}
            }
        }
        matchval
    }

    /// CompleteLine: complete every command word. 0 none, 1 ok, 2 ambiguous.
    fn complete_line(&mut self) -> i32 {
        let save = self.ed.cursor;
        let mut k = 0;
        loop {
            let spans = self.line_word_spans();
            if k >= spans.len() {
                break;
            }
            let (s, e) = spans[k];
            k += 1;
            if self.mismatch(self.ed.buf[s]) {
                continue;
            }
            self.ed.cursor = e;
            let (_st, _w, _q, cmdpos) = self.current_word();
            if !cmdpos {
                continue;
            }
            let ol = self.ed.buf.len();
            let r = self.tenematch_recognize();
            if r <= 0 {
                self.ed.cursor = save.min(self.ed.buf.len());
                return 0;
            } else if r > 1 {
                self.ed.cursor = save.min(self.ed.buf.len());
                return 2;
            }
            // drop the space addsuffix appended; the line goes on
            if self.ed.buf.len() > ol && self.ed.cursor > 0 && self.ed.buf[self.ed.cursor - 1] == ' ' as Char && self.ed.cursor < self.ed.buf.len() {
                self.ed.buf.remove(self.ed.cursor - 1);
            }
        }
        self.ed.cursor = self.ed.buf.len();
        1
    }

    // ---------------------------------------------------------------
    // bindkey (tc.bind.c)
    // ---------------------------------------------------------------
    pub fn dobindkey(&mut self, v: &[Str]) {
        let mut i = 1;
        let mut remove = false;
        let mut strmode = false;
        while i < v.len() && v[i].first() == Some(&('-' as Char)) {
            let w = &v[i];
            if w.len() == 2 {
                match char::from_u32(w[1]).unwrap_or('\0') {
                    'a' | 'b' | 'k' | 'c' => {}
                    'e' => {
                        self.ed.vi = false;
                        self.ed.map = EMACS_MAP.to_vec();
                        self.ed.xmap.clear();
                        default_arrow_keys(&mut self.ed);
                        if self.is_set("vimode") {
                            self.unsetv("vimode");
                        }
                        self.vimode = false;
                        return;
                    }
                    'v' => {
                        self.ed.vi = true;
                        self.ed.map = VI_MAP.to_vec();
                        self.ed.xmap.clear();
                        default_arrow_keys(&mut self.ed);
                        self.set_ns("vimode");
                        self.vimode = true;
                        return;
                    }
                    'd' => {
                        self.ed.map = if self.ed.vi { VI_MAP.to_vec() } else { EMACS_MAP.to_vec() };
                        self.ed.xmap.clear();
                        default_arrow_keys(&mut self.ed);
                        return;
                    }
                    'l' => {
                        for (nm, _, d) in FUNC_NAMES {
                            self.xprintf("%s\n          %s\n", &[Arg::S(nm.as_bytes()), Arg::S(d.as_bytes())]);
                        }
                        return;
                    }
                    'r' => remove = true,
                    's' => strmode = true,
                    '-' => {
                        i += 1;
                        break;
                    }
                    _ => {
                        self.bindkey_usage();
                        return;
                    }
                }
            } else {
                self.bindkey_usage();
                return;
            }
            i += 1;
        }
        if i >= v.len() {
            self.print_bindings();
            return;
        }
        let key = parse_key(&v[i]);
        if remove {
            self.ed.xmap.retain(|(k, _)| *k != key);
            if key.len() == 1 && key[0] < 256 {
                self.ed.map[key[0] as usize] = F_UNASSIGNED;
            }
            return;
        }
        if i + 1 >= v.len() {
            let b = self.binding_of(&key);
            let kd = key_display(&key);
            self.xprintf("%-15S->  %s\n", &[Arg::W(&kd), Arg::S(b.as_bytes())]);
            return;
        }
        let target = &v[i + 1];
        if strmode {
            let s = parse_key(target);
            self.ed.xmap.retain(|(k, _)| *k != key);
            self.ed.xmap.push((key, Binding::Str(s)));
            return;
        }
        let tname = c2s(target);
        let f = match FUNC_NAMES.iter().find(|(nm, _, _)| *nm == tname) {
            None => {
                let b = c2bytes(target);
                self.xprintf("%s: Invalid editor command.\n", &[Arg::S(&b)]);
                self.stderror(ERR_SILENT, &[]);
            }
            Some(x) => x.1,
        };
        if key.len() == 1 && key[0] < 256 {
            self.ed.map[key[0] as usize] = f;
            self.ed.xmap.retain(|(k, _)| *k != key);
        } else if key.len() == 2 && key[0] == 0x1b && key[1] < 0x80 {
            self.ed.map[(key[1] | 0x80) as usize] = f;
        } else {
            self.ed.xmap.retain(|(k, _)| *k != key);
            self.ed.xmap.push((key, Binding::Func(f)));
        }
    }

    fn bindkey_usage(&mut self) {
        self.xprintf(
            "%s",
            &[Arg::S(
                b"Usage: bindkey [options] [--] [KEY [COMMAND]]\n    -a   list or bind KEY in alternative key map\n    -b   interpret KEY as a C-, M-, F- or X- key name\n    -s   interpret COMMAND as a literal string to be output\n    -c   interpret COMMAND as a builtin or external command\n    -v   bind all keys to vi bindings\n    -e   bind all keys to emacs bindings\n    -d   bind all keys to default editor's bindings (=emacs)\n    -l   list editor commands with descriptions\n    -r   remove KEY's binding\n    --   force a break from option processing\n    -u   (or any invalid option) this message\n\nWithout KEY or COMMAND, prints all bindings\nWithout COMMAND, prints the binding for KEY.\n",
            )],
        );
    }

    fn binding_of(&self, key: &[Char]) -> String {
        if let Some((_, b)) = self.ed.xmap.iter().find(|(k, _)| *k == key) {
            return match b {
                Binding::Func(f) => func_name(*f).to_string(),
                Binding::Str(s) => format!("\"{}\"", c2s(&key_display(s))),
            };
        }
        if key.len() == 1 && key[0] < 256 {
            return func_name(self.ed.map[key[0] as usize]).to_string();
        }
        if key.len() == 2 && key[0] == 0x1b && key[1] < 0x80 {
            return func_name(self.ed.map[(key[1] | 0x80) as usize]).to_string();
        }
        "undefined-key".to_string()
    }

    fn print_bindings(&mut self) {
        self.xprintf("Standard key bindings\n", &[]);
        let map = self.ed.map.clone();
        let mut i = 0usize;
        while i < 256 {
            let f = map[i];
            let mut j = i;
            while j + 1 < 256 && map[j + 1] == f {
                j += 1;
            }
            if f != F_UNASSIGNED {
                let a = key_display(&[i as Char]);
                if j > i {
                    let b = key_display(&[j as Char]);
                    let mut s = a.clone();
                    s.extend(s2c(" to "));
                    s.extend(b);
                    self.xprintf("%-15S->  %s\n", &[Arg::W(&s), Arg::S(func_name(f).as_bytes())]);
                } else {
                    self.xprintf("%-15S->  %s\n", &[Arg::W(&a), Arg::S(func_name(f).as_bytes())]);
                }
            }
            i = j + 1;
        }
        self.xprintf("Multi-character bindings\n", &[]);
        let xm = self.ed.xmap.clone();
        for (k, b) in xm {
            let kd = key_display(&k);
            match b {
                Binding::Func(f) => self.xprintf("%-15S->  %s\n", &[Arg::W(&kd), Arg::S(func_name(f).as_bytes())]),
                Binding::Str(s) => {
                    let sd = key_display(&s);
                    self.xprintf("%-15S-> %S\n", &[Arg::W(&kd), Arg::W(&sd)]);
                }
            }
        }
    }
}

/// spdist (Kernighan & Pike): 0 exact, 1 transposition/missing char,
/// 2 extra char, 3 one mismatch, 4 hopeless.
fn spdist(s: &[Char], t: &[Char]) -> i32 {
    let eqs = |a: &[Char], b: &[Char]| a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x & TRIM == y & TRIM);
    let mut i = 0;
    while i < s.len() && i < t.len() && s[i] & TRIM == t[i] & TRIM {
        i += 1;
    }
    if i == s.len() && i == t.len() {
        return 0;
    }
    let (s, t) = (&s[i..], &t[i..]);
    if !s.is_empty() {
        if !t.is_empty() {
            if s.len() > 1 && t.len() > 1 && s[0] & TRIM == t[1] & TRIM && t[0] & TRIM == s[1] & TRIM && eqs(&s[2..], &t[2..]) {
                return 1;
            }
            if eqs(&s[1..], &t[1..]) {
                return 3;
            }
        }
        if eqs(&s[1..], t) {
            return 2;
        }
    }
    if !t.is_empty() && eqs(s, &t[1..]) {
        return 1;
    }
    4
}

/// tw_dollar: read a field up to `sep`, expanding $:n word references.
fn tw_dollar(rule: &[Char], k: &mut usize, sep: Char, wl: &[Str]) -> Option<Str> {
    let mut out: Str = Vec::new();
    let at = |i: usize| rule.get(i).copied().unwrap_or(0);
    while *k < rule.len() && rule[*k] != sep {
        if at(*k) == '$' as Char && at(*k + 1) == ':' as Char && is_digit(at(*k + if at(*k + 2) == '-' as Char { 3 } else { 2 })) {
            *k += 2;
            let mut neg = false;
            if at(*k) == '-' as Char {
                neg = true;
                *k += 1;
            }
            let mut num: i64 = (at(*k) - '0' as Char) as i64;
            *k += 1;
            while is_digit(at(*k)) {
                num = num * 10 + (at(*k) - '0' as Char) as i64;
                *k += 1;
            }
            if neg {
                num = wl.len() as i64 - num - 1;
            }
            if num >= 0 && (num as usize) < wl.len() {
                out.extend_from_slice(&wl[num as usize]);
            }
        } else {
            out.push(rule[*k]);
            *k += 1;
        }
    }
    if *k < rule.len() && rule[*k] == sep {
        *k += 1;
        Some(out)
    } else {
        None
    }
}

fn func_name(f: u8) -> &'static str {
    FUNC_NAMES.iter().find(|x| x.1 == f).map(|x| x.0).unwrap_or("undefined-key")
}

/// Parse a bindkey key spec: ^X, \e, \nnn, M-x, etc.
fn parse_key(s: &[Char]) -> Str {
    let mut out: Str = Vec::new();
    let mut i = 0;
    while i < s.len() {
        let c = s[i] & TRIM;
        if c == '^' as Char && i + 1 < s.len() {
            let nc = s[i + 1] & TRIM;
            out.push(if nc == '?' as Char { 0x7f } else { nc & 0o37 });
            i += 2;
        } else if c == '\\' as Char && i + 1 < s.len() {
            let nc = s[i + 1] & TRIM;
            i += 2;
            match char::from_u32(nc).unwrap_or('\0') {
                'e' | 'E' => out.push(0x1b),
                'n' => out.push('\n' as Char),
                'r' => out.push('\r' as Char),
                't' => out.push('\t' as Char),
                'a' => out.push(7),
                'b' => out.push(8),
                'f' => out.push(12),
                'v' => out.push(11),
                '0'..='7' => {
                    let mut v = nc - '0' as Char;
                    let mut k = 0;
                    while k < 2 && i < s.len() && (s[i] & TRIM) >= '0' as Char && (s[i] & TRIM) <= '7' as Char {
                        v = v * 8 + ((s[i] & TRIM) - '0' as Char);
                        i += 1;
                        k += 1;
                    }
                    out.push(v);
                }
                _ => out.push(nc),
            }
        } else if c == 'M' as Char && i + 2 < s.len() && (s[i + 1] & TRIM) == '-' as Char {
            out.push(0x1b);
            i += 2;
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

fn key_display(k: &[Char]) -> Str {
    let mut out: Str = Vec::new();
    out.push('"' as Char);
    for &c in k {
        let c = c & CHAR;
        if c == 0x1b {
            out.extend(s2c("^["));
        } else if c < 0x20 {
            out.push('^' as Char);
            out.push(c | 0x40);
        } else if c == 0x7f {
            out.extend(s2c("^?"));
        } else if (0x80..0x100).contains(&c) {
            out.extend(s2c("M-"));
            let b = c & 0x7f;
            if b < 0x20 {
                out.push('^' as Char);
                out.push(b | 0x40);
            } else if b == 0x7f {
                out.extend(s2c("^?"));
            } else {
                out.push(b);
            }
        } else {
            out.push(c);
        }
    }
    out.push('"' as Char);
    out
}
