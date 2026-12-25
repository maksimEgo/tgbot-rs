"""Update the local API snapshot. Only the standard library is needed."""
import argparse
import html
import json
from pathlib import Path
import re
from urllib.request import urlopen

ROOT = Path(__file__).resolve().parents[1]
BASE = 'https://core.telegram.org/bots/api'


def read(url, path):
    if path:
        return Path(path).read_text()
    with urlopen(url, timeout=30) as response:
        return response.read().decode()


def plain(s):
    return ' '.join(html.unescape(re.sub('<[^>]+>', '', s)).split())


def entry(section, kind, docs):
    data = {}
    intro = re.search(r'<p>(.*?)</p>', section.split('<table')[0], re.S)
    if intro:
        docs[''] = plain(intro[1])
    if kind == 'methods' and 'True' in plain(section.split('<table')[0]):
        data['returns_true'] = True
    table = re.search(r'<table\b.*?</table>', section, re.S)
    if table:
        fields = {}
        for row in re.findall(r'<tr>(.*?)</tr>', table[0], re.S):
            cells = [plain(x) for x in re.findall(r'<td>(.*?)</td>', row, re.S)]
            if not cells:
                continue
            name, ty, flag, *_ = cells
            if kind == 'methods' and flag not in ('Yes', 'Optional'):
                raise ValueError(cells)
            required = flag == 'Yes' if kind == 'methods' else not flag.startswith('Optional')
            if name in fields:
                raise ValueError(name)
            fields[name] = ty + ('' if required else '?')
            docs[name] = cells[-1]
        if not fields:
            raise ValueError(section[:100])
        data['fields'] = fields
    elif kind == 'types':
        variants = re.findall(r'<li><a [^>]*>(\w+)</a>', section)
        if variants:
            data['variants'] = variants
    return data


def main():
    parser = argparse.ArgumentParser()
    for name in ('html', 'methods', 'types'):
        parser.add_argument('--' + name)
    args = parser.parse_args()
    page = read(BASE, args.html)
    version = re.search(r'<strong>Bot API ([\d.]+)</strong>', page)[1]
    sections = {}
    for part in re.split(r'<h[34]>', page):
        match = re.match(r'<a .*?</a>(\w+)</h4>', part)
        if match:
            sections[match[1]] = part[match.end():]
    schema = {'version': version}
    docs = {}
    for kind, url in [('methods', BASE + '.md'), ('types', BASE + '/types.md')]:
        index = read(url, getattr(args, kind))
        names = re.findall(r'^- \[(\w+)\]\(/bots/api/' + kind + '/', index, re.M)
        if not names or len(names) != len(set(names)):
            raise ValueError(kind)
        # Rich messages are documented outside the main Markdown indexes.
        for name in sections:
            if name.startswith(("Rich", "InputRich", "sendRich")) and name not in names:
                if name[0].islower() == (kind == "methods"):
                    names.append(name)
        docs[kind] = {name: {} for name in names}
        schema[kind] = {name: entry(sections[name], kind, docs[kind][name]) for name in names}
        print(kind, len(names))
    missing = set(sections) - schema['methods'].keys() - schema['types'].keys()
    if missing:
        raise ValueError(f'Unclassified API sections: {sorted(missing)}')
    for name, spec in schema['types'].items():
        if name in ('MaybeInaccessibleMessage', 'InputMessageContent'):
            continue
        for child in spec.get('variants', []):
            field, _, desc = re.findall(r'<td>(.*?)</td>', sections[child], re.S)[:3]
            match = re.search(r'“(\w+)”|<em>(\w+)</em>', desc)
            if not match or field not in ('type', 'status', 'source'):
                raise ValueError((child, field, desc))
            schema['types'][child]['tag'] = [field, match[1] or match[2]]
    (ROOT / 'schema/api.json').write_text(json.dumps(schema, indent=2) + '\n')
    (ROOT / 'schema/docs.json').write_text(
        json.dumps(docs, indent=1, ensure_ascii=False) + '\n')


if __name__ == '__main__':
    main()
