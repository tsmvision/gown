"""Refresh the article and both navigation menus within the hand-styled HTML manual."""
from html import escape
from pathlib import Path
import argparse
import re

from release_id import release_id

DOCS = Path(__file__).resolve().parents[1] / "docs"
PAGE = DOCS / "gown-one-page.html"
LABELS = {"library": "Library · requires a C implementation", "ebnf": "EBNF", "gown": "Runnable program", "go": "Design draft", "text": "Reference"}


def inline(s):
    # Match code spans first so type arguments such as Min[int](a, b)
    # cannot turn into links. Project links are checked by check-project.py.
    def token(m):
        if m[1] is not None:
            return f"<code>{m[1]}</code>"
        return f'<a href="{m[3]}">{m[2]}</a>'

    pattern = r"`([^`]+)`|\[([^\]\n]+)\]\(((?:https://|#|\.\.?/)[^\s)]+)\)"
    marked = re.sub(pattern, token, escape(s))
    return re.sub(r"\*\*(.*?)\*\*", r"<strong>\1</strong>", marked)


def table(s):
    def cells(row):
        # Pipes in inline code are operators. Markdown may also escape a pipe.
        fields = [""]
        for part in re.findall(r"`[^`]*`|\\\||[^|`\\]+|.", row[1:-1]):
            if part == "|":
                fields.append("")
            else:
                fields[-1] += part
        return [inline(field.strip().replace(r"\|", "|")) for field in fields]

    header, separator, *rows = s.splitlines()
    columns = cells(header)
    if separator != "|" + "---|" * len(columns):
        raise ValueError(f"Invalid manual table header {header}")
    headings = "".join(f'<th scope="col">{cell}</th>' for cell in columns)
    body = []
    for row in rows:
        values = cells(row)
        if len(values) != len(columns) or not row.startswith("|") or not row.endswith("|"):
            raise ValueError(f"Invalid manual table row {row}")
        body.append("<tr>" + "".join(f"<td>{v}</td>" for v in values) + "</tr>")
    return (f'<div class="table-wrap"><table><thead><tr>{headings}</tr></thead>\n'
            "<tbody>" + "\n".join(body) + "</tbody></table></div>")


def prose(s):
    if s.startswith("|") and "\n|---|" in s:
        return table(s)
    if s.startswith(("- ", "1. ")):
        tag = "ol" if s.startswith("1. ") else "ul"
        items = [line.split(" ", 1)[1] for line in s.splitlines()]
        return f"<{tag}>" + "".join(f"<li>{inline(item)}</li>" for item in items) + f"</{tag}>"
    return f"<p>{inline(s)}</p>"


def example(lang, code, number):
    if code.startswith("Rejected · E201"):
        left, right = [], []
        for row in code.splitlines()[1:]:
            a, b = re.split(r"  +", row)
            left.append(a)
            right.append(b)
        def column(label, lines):
            content = escape("\n".join(lines)).replace("n++", "<strong>n++</strong>")
            return f"<figure><figcaption>{label}</figcaption><pre><code>{content}</code></pre></figure>"
        return ('<div class="comparison">' + column("E201 · Conflict", left)
                + column("OK · Prints 40", right) + "</div>")
    size = " wide" if lang == "ebnf" else ""
    return (f'<figure class="example{size}"><figcaption class="bar">{LABELS[lang]}'
            f'<button type="button" hidden data-copy="ex{number}">Copy</button></figcaption>'
            f'<pre><code id="ex{number}">{escape(code)}</code></pre></figure>')


def render(page, source):
    version = re.search(r"^\*\*Version ([0-9A-Za-z.-]+)\*\*", source, re.M)
    if not version or version[1] != release_id():
        raise SystemExit("Match the manual version to VERSION")
    page, labels = re.subn(r'(Gown language manual · |<span class="version">)[0-9A-Za-z.-]+(?=<)',
                            lambda match: match[1] + version[1], page)
    if labels != 3:
        raise SystemExit("Expected a version in the title, navigation and footer")
    source = source[source.index("## Implemented syntax"):]
    nav, body = [], []
    section = topic = False
    count = examples = 0
    for i, piece in enumerate(source.split("```")):
        if i % 2:
            lang, code = piece.rstrip().split("\n", 1)
            examples += 1
            body.append(example(lang, code, examples))
            continue
        for block in piece.strip().split("\n\n"):
            if not block:
                continue
            if not block.startswith("##"):
                body.append(prose(block))
                continue
            level, title = block.split(" ", 1)
            slug = title.lower().replace(",", "").replace(" ", "-")
            if topic:
                body.append("</div>")
            topic = level == "###"
            if topic:
                count += 1
                nav.append(f'<a href="#{slug}">{title}</a>')
                body.append(f'<div class="topic" id="{slug}"><h3><span class="num">{count:02}</span>{title}</h3>')
            else:
                if section:
                    body.append("</section>")
                section = True
                extra = " draft-link" if slug == "proposed-syntax" else ""
                nav.append(f'<a class="group{extra}" href="#{slug}">{title}</a>')
                body.append(f'<section id="{slug}"><h2>{title}</h2>')
    body.append("</section>")
    page = page[:page.index("<article>")] + "<article>\n" + "\n".join(body) + "\n" + page[page.index("</article>"):]
    page, n = re.subn(r'(<(?:nav|aside) class="toc"[^>]*>).*?(?=</(?:nav|aside)>)',
                      lambda m: m[1] + "\n".join(nav), page, flags=re.S)
    ids = re.findall(r' id="([^"]+)"', page)
    targets = re.findall(r'(?:href="#|data-copy=")([^"]+)"', page)
    if n != 2 or len(ids) != len(set(ids)) or set(targets) - set(ids):
        raise SystemExit("Invalid manual navigation or copy target")
    return page


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    page = PAGE.read_text(encoding="utf-8")
    result = render(page, PAGE.with_suffix(".md").read_text(encoding="utf-8"))
    if parser.parse_args().check:
        if page != result:
            raise SystemExit("Refresh the manual with python3 scripts/render-manual.py")
    else:
        PAGE.write_text(result, encoding="utf-8")
