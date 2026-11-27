#!/usr/bin/env python3
"""Regenerate the Rust tables that are derived from the C sources.

usage: gen_tables.py <c-src-dir> <configured-c-build-dir>

The build dir is needed for config.h: ed.defns.c, ed.term.c and ed.init.c are
run through the C preprocessor because their tables depend on OS #ifdefs.
Writes src/errors.rs, src/cmap_table.rs and src/gen/*.rs (gen/ttymodes_<os>.rs
for the OS it runs on).
"""
import os, platform, re, subprocess, sys

SRC, BUILD = (os.path.abspath(a) for a in sys.argv[1:3])
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'src')


def read(name):
    return open(os.path.join(SRC, name), encoding='latin1').read()


def cpp(name):
    return subprocess.run(['cc', '-E', '-P', '-DHAVE_CONFIG_H', '-I' + BUILD, '-I' + SRC,
                           os.path.join(SRC, name)], capture_output=True, check=True,
                          encoding='latin1').stdout


def write(rel, lines):
    with open(os.path.join(OUT, rel), 'w') as f:
        f.write('\n'.join(lines) + '\n')


def gen_errors():
    src = read('sh.err.c')
    defs = re.findall(r'#define\s+(ERR_\w+)\s+(\d+)\s*$', src, re.M)
    msgs = dict(re.findall(r'elst\[(ERR_\w+)\]\s*=\s*(?:#ifdef \w+\s*)?CSAVS\(\d+,\s*\d+,\s*\n?\s*("(?:[^"\\]|\\.)*")', src))
    out = ["// Generated from sh.err.c. Error ids and message formats.", "#![allow(dead_code)]", ""]
    names = []
    for n, v in defs:
        if n in ('ERR_SILENT', 'ERR_OLD', 'ERR_INTERRUPT'):
            continue
        out.append(f"pub const {n}: u32 = {v};")
        names.append((int(v), n))
    out += ["pub const ERR_NAME: u32 = 0x1000_0000;", "pub const ERR_SILENT: u32 = 0x2000_0000;",
            "pub const ERR_OLD: u32 = 0x4000_0000;", "pub const ERR_INTERRUPT: u32 = 0x8000_0000;",
            "pub const ERR_FLAGS: u32 = 0xF000_0000;", ""]
    names.sort()
    out.append(f"pub static ELST: [&str; {len(names)}] = [")
    for v, n in names:
        out.append(f"    /* {n} */ {msgs.get(n, chr(34) + 'Unknown Error' + chr(34))},")
    out.append("];")
    write('errors.rs', out)


def gen_cmap():
    src = read('sh.char.c')
    start = 'unsigned short _cmap[256] = {'
    i = src.index(start)
    j = src.index('};', i)
    body = re.sub(r'/\*.*?\*/', '', src[i + len(start):j], flags=re.S)
    vals = [e.strip() for e in body.split(',') if e.strip()][:128]
    out = ["// Generated from sh.char.c (_cmap, ASCII half).", "pub static CMAP: [u16; 128] = ["]
    for k in range(0, 128, 4):
        out.append("    " + ", ".join(vals[k:k + 4]) + ",")
    out.append("];")
    write('cmap_table.rs', out)


def gen_keymaps():
    pp = cpp('ed.defns.c')
    src = read('ed.defns.c')
    i = src.index('PFCmd   CcFuncTbl[] = {')
    allc = re.findall(r'#define\s+([FV]_\w+)\s+(\d+)', src[i:src.index('};', i)])
    num2name = {}
    for f, n in allc:
        num2name.setdefault(int(n), f)

    def maparr(name):
        i = pp.index(name + '[] = {')
        j = pp.index('};', i)
        return [int(x.strip()) for x in pp[i + len(name) + 6:j].split(',') if x.strip()]

    maps = [('EMACS_MAP', maparr('CcEmacsMap')), ('VI_MAP', maparr('CcViMap')), ('VICMD_MAP', maparr('CcViCmdMap'))]
    i = pp.index('CcFuncTbl[] = {')
    fns = [x.strip() for x in pp[i + 15:pp.index('};', i)].split(',') if x.strip()]
    ei = src[src.index('editinit(void)'):]
    names = re.findall(r'f->name = "([^"]+)";\s*\n\s*f->func = ([FV]_\w+);\s*\n\s*f->desc = CSAVS\(\d+, \d+,\s*\n?\s*"((?:[^"\\]|\\.)*)"\);', ei)
    out = ['// Generated from ed.defns.c', '#![allow(dead_code)]', '']
    out += [f'pub const {f}: u8 = {n};' for f, n in allc]
    out += ['', '/// C editor function for each code (CcFuncTbl), for reference.', 'pub static FUNC_TBL: &[&str] = &[']
    for k in range(0, len(fns), 6):
        out.append('    ' + ', '.join('"%s"' % f for f in fns[k:k + 6]) + ',')
    out += ['];', '/// (name, function, description) as listed by bindkey -l', 'pub static FUNC_NAMES: &[(&str, u8, &str)] = &[']
    out += [f'    ("{nm}", {f}, "{d}"),' for nm, f, d in names]
    out.append('];')
    for nm, arr in maps:
        out.append(f'pub static {nm}: [u8; {len(arr)}] = [')
        for k in range(0, len(arr), 8):
            out.append('    ' + ', '.join(num2name.get(x, str(x)) for x in arr[k:k + 8]) + ',')
        out.append('];')
    write('gen/keymaps.rs', out)


def gen_termcaps():
    s = read('ed.screen.c')
    idx = {n: int(v) for n, v in re.findall(r'#define\s+(T_\w+)\s+(\d+)', read('ed.h') + s)}
    t = re.findall(r'tstr\[(T_\w+)\]\.name = "([\w@]+)";\s*\n\s*tstr\[\1\]\.long_name = CSAVS\(\d+, \d+, "([^"]*)"\);', s)
    t.sort(key=lambda x: idx.get(x[0], 999))
    out = ["// Generated from ed.screen.c (terminit): termcap string capabilities in tstr[] order",
           "pub static TSTR: &[(&str, &str)] = &["]
    out += [f'    ("{n}", "{l}"),' for _, n, l in t]
    out.append("];")
    write('gen/termcaps.rs', out)


def ceval(expr):
    """Evaluate a preprocessed C integer expression: octal literals (glibc
    writes the termios masks as 0000001) and U/L suffixes are not Python."""
    expr = re.sub(r'\b0([0-7]+)\b', r'0o\1', expr)
    expr = re.sub(r'\b((?:0[xX][0-9a-fA-F]+)|(?:0o[0-7]+)|\d+)[uUlL]+\b', r'\1', expr)
    return eval(expr, {})


def gen_ttymodes():
    pp = cpp('ed.term.c')
    i = pp.index('modelist[] = {')
    ents = re.findall(r'\{\s*"([^"]+)",\s*([^,]+?),\s*(\d+)\s*\}', pp[i + 14:pp.index('};', i)])
    modes = [(n, ceval(v), int(t)) for n, v, t in ents]
    i = pp.index('ttyperm_t ttylist = {')
    rows = []
    for name, rest in re.findall(r'\{\s*"(\w+:)",(.*?)\}', pp[i:pp.index('};', i)], re.S):
        depth = k = 0
        for p, ch in enumerate(rest):
            depth += (ch == '(') - (ch == ')')
            if ch == ',' and depth == 0:
                k = p
                break
        rows.append((name, ceval(rest[:k].strip() or '0'), ceval(rest[k + 1:].strip() or '0')))
    out = ["// Generated from ed.term.c (modelist, ttylist)", "pub static MODELIST: &[(&str, u64, usize)] = &["]
    out += [f'    ("{n}", {v:#x}, {t}),' for n, v, t in modes]
    out += ["];", "/// ttylist[EX_IO, ED_IO, QU_IO][iflag, oflag, cflag, lflag, chars] = (name, setmask, clrmask)",
            "pub static TTYLIST: [[(&str, u64, u64); 5]; 3] = ["]
    for b in range(3):
        out.append("    [" + ", ".join(f'("{n}", {s:#x}, {c:#x})' for n, s, c in rows[b * 5:b * 5 + 5]) + "],")
    out.append("];")
    # The masks come from the OS's termios headers, so each OS gets its own
    # file (selected by #[cfg] in main.rs); run this on each OS to refresh it.
    osname = {'Darwin': 'macos'}.get(platform.system(), platform.system().lower())
    write(f'gen/ttymodes_{osname}.rs', out)


for g in (gen_errors, gen_cmap, gen_keymaps, gen_termcaps, gen_ttymodes):
    g()
