#!/usr/bin/env python3
"""Translations of both apps. `lang/<code>.txt` has one line `key<TAB>text` each; this script writes what Android and GNOME read.

  lang/build.py source   writes lang/source.tsv from the English texts in the code
  lang/build.py          checks every language and writes values-*/strings.xml and linux/data/lang/*.tsv
"""
import html, json, pathlib, re, sys
ROOT = pathlib.Path(__file__).resolve().parent.parent
RES = ROOT / 'app/app/src/main/res'
LANG = ROOT / 'lang'
BY_HAND = {'de', 'fr', 'it', 'rm'}  # Android; GNOME has only German by hand
QUALIFIER = {'he': 'iw', 'id': 'in', 'ckb': 'b+ckb', 'yue': 'b+yue', 'zh-Hant': 'b+zh+Hant', 'fil': 'b+fil'}
FORMS = {
    **dict.fromkeys('ja ko zh zh-Hant yue vi th lo km my ms id'.split(), ['other']),
    **dict.fromkeys('ru uk be pl'.split(), ['one', 'few', 'many', 'other']),
    **dict.fromkeys('sr hr bs ro'.split(), ['one', 'few', 'other']),
    **dict.fromkeys('cs sk lt'.split(), ['one', 'few', 'many', 'other']),
    **dict.fromkeys('es pt it fr ca'.split(), ['one', 'many', 'other']),
    'sl': ['one', 'two', 'few', 'other'], 'lv': ['zero', 'one', 'other'], 'he': ['one', 'two', 'other'],
    'ar': ['zero', 'one', 'two', 'few', 'many', 'other'], 'ga': ['one', 'two', 'few', 'many', 'other'], 'cy': ['zero', 'one', 'two', 'few', 'many', 'other'],
}

# Here the form `one` stands for more numbers than one, so the number has to be in the text.
WIDE = set('am as be bn bs fa gu hi hr hy is kn lt lv mk pa pt ru si sl sr uk'.split())


def forms(code):
    return FORMS.get(code, ['one', 'other'])


def plain(text):
    return html.unescape(text).replace("\\'", "'").replace('\\"', '"')


def android(code=''):
    """All keys with their English text, plurals as {form: text}."""
    xml = (RES / ('values-' + code if code else 'values') / 'strings.xml').read_text()
    for m in re.finditer(r'<string name="(\w+)">(.*?)</string>|<plurals name="(\w+)">(.*?)</plurals>', xml, re.S):
        if m[1] == 'website_page':  # no text, see build()
            continue
        if m[1]:
            yield m[1], plain(m[2])
        else:
            yield 'p_' + m[3], {q: plain(t) for q, t in re.findall(r'quantity="(\w+)">(.*?)</item>', m[4])}


def gnome():
    """English texts in the order of the code. Keys stay the same as long as the text does."""
    seen = {}
    for file in sorted((ROOT / 'linux/src').glob('*.rs')):
        for m in re.finditer(r'(?:\btr|\bcalled)\(\s*"((?:[^"\\]|\\.)*)",\s*"((?:[^"\\]|\\.)*)"', file.read_text()):
            seen.setdefault(json.loads('"' + m[2] + '"'))
    import hashlib
    return {'g_' + hashlib.sha256(t.encode()).hexdigest()[:6]: t for t in seen}


def holes(text):
    return sorted(re.findall(r'%\d\$[sd]|%d|\{\d?\}', text))


def desk_holes(text):
    """As GNOME writes the same text: {} for a single value, {0} and {1} for several."""
    return re.sub(r'%(\d)\$[sd]', lambda m: '{%d}' % (int(m[1]) - 1) if '%2$' in text else '{}', text)


def source():
    lines = []
    for key, text in android():
        lines += [f'{key}\t{text}'] if isinstance(text, str) else [f'{key}.{q}\t{t}' for q, t in text.items()]
    lines += [f'{k}\t{t}' for k, t in gnome().items()]
    (LANG / 'source.tsv').write_text('\n'.join(l.replace('\n', '\\n') for l in lines) + '\n')
    print(len(lines), 'lines')


def escape(text):
    return html.escape(text, quote=False).replace("'", "\\'").replace('"', '\\"')


def build():
    english, desk, bad, codes = dict(android()), gnome(), 0, []
    twins = {}
    for key, text in english.items():
        for form, words in ({'': text} if isinstance(text, str) else {'.other': text['other'], '.one': text['one']}).items():
            twins.setdefault(desk_holes(words).lower(), key + form)
    for file in sorted(LANG.glob('*.txt')):
        code = file.stem
        have = dict(l.split('\t', 1) for l in file.read_text().splitlines() if '\t' in l)
        problems, out, ones = [], [], set()

        # What Android already says in this language, GNOME need not have again.
        said = have if code not in BY_HAND else {k + form: words for k, t in android(code) for form, words in ({'': t} if isinstance(t, str) else {'.' + q: w for q, w in t.items()}).items()}
        for key, text in desk.items():
            twin = twins.get(text.lower())
            if key not in have and twin:
                form = twin.replace('.other', '.many') if code in ('ru', 'uk', 'be', 'pl') else twin
                if form not in said:  # no form of its own for one
                    form = form.replace('.one', '.other')
                if form in said:
                    have[key] = desk_holes(said[form])
                    if form.endswith('.one'):
                        ones.add(key)

        def check(key, source, optional='', other=None):
            text = have.get(key, '').strip()
            if not text:
                problems.append(f'{key}: missing')
            elif holes(text) not in (holes(source), holes(other or source)) and not (optional and [h for h in holes(source) if h != optional] == holes(text)):
                problems.append(f'{key}: placeholders {holes(source)} became {holes(text)}')
            else:
                return text
        for key, text in english.items():
            if code in BY_HAND:
                break
            if isinstance(text, str):
                if t := check(key, text):
                    out.append(f'    <string name="{key}">{escape(t)}</string>')
            else:
                items = []
                for form in forms(code):
                    full = text['other']
                    # "One picture" may say the number in words; but only where the form means exactly one number.
                    number = '%2$d' if key in ('p_takeover_why', 'p_back_again_why') else '%d' if '%d' in full else '%1$d'
                    source = text.get(form, full)
                    if t := check(f'{key}.{form}', full, number if form in ('zero', 'one', 'two') and code not in WIDE else '', full if code in WIDE else source):
                        items.append(f'        <item quantity="{form}">{escape(t)}</item>')
                out.append(f'    <plurals name="{key[2:]}">\n' + '\n'.join(items) + '\n    </plurals>')
        rows = [f'{t}\t{have_t}' for k, t in desk.items() if (have_t := check(k, t, '{}' if k in ones else ''))]
        unknown = [k for k in have if k.split('.')[0] not in english and k not in desk]
        if unknown:
            problems.append(f'unknown keys: {unknown[:5]}')
        if problems:
            bad += 1
            print(f'{code}: {len(problems)} problems'); [print('   ', p) for p in problems[:12]]
            continue
        if code not in BY_HAND:
            out.append(f'    <string name="website_page">{code}/</string>')
            folder = RES / ('values-' + QUALIFIER.get(code, code))
            folder.mkdir(exist_ok=True)
            (folder / 'strings.xml').write_text('<?xml version="1.0" encoding="utf-8"?>\n<!-- Written by lang/build.py from lang/%s.txt -->\n<resources>\n%s\n</resources>\n' % (code, '\n'.join(out)))
        target = ROOT / 'linux/data/lang'
        target.mkdir(exist_ok=True)
        (target / f'{code}.tsv').write_text('\n'.join(r.replace('\n', '\\n') for r in rows) + '\n')
        codes.append(code)
    (ROOT / 'linux/src/languages.rs').write_text('//! Written by lang/build.py.\n\npub const LANGUAGES: &[(&str, &str)] = &[\n' + ''.join(f'    ("{c}", include_str!("../data/lang/{c}.tsv")),\n' for c in codes) + '];\n')
    print(len(codes), 'languages fine,', bad, 'with problems')
    return bad


if __name__ == '__main__':
    sys.exit(source() if sys.argv[1:] == ['source'] else build())
