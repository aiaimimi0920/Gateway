#!/usr/bin/env python3
"""Prepare a private diff for a reviewed Gateway site, without modifying Nginx.

Read one individual site or njs source from stdin. Never feed an entire nginx -T
dump. Write the diff only to a private file and review it on the target host.
This is a narrow edit for the stock and legacy layouts, not a syntax checker.
"""
import argparse
import difflib
import re
import sys


PATHS = ("/v1/responses", "/v1/responses/compact")


def unique(pattern, text):
    matches = list(re.finditer(pattern, text, re.MULTILINE))
    if len(matches) != 1:
        raise ValueError()
    return matches[0]


def section(lines, opener):
    # Both supported templates close blocks at the same indentation as
    # their opener, with all directives on separate, indented lines.
    start = [i for i, line in enumerate(lines) if re.fullmatch(opener, line.strip())]
    if len(start) != 1:
        raise ValueError()
    index, = start
    indent = re.match(r"[ \t]*", lines[index])[0]
    for end in range(index + 1, len(lines)):
        line = lines[end]
        if line.strip() == "}" and line.startswith(indent + "}"):
            return index, end
        if line.strip() and not line.lstrip().startswith("#"):
            if not line.startswith((indent + " ", indent + "\t")):
                raise ValueError()
    raise ValueError()


def site(text):
    lines = text.splitlines(keepends=True)
    name = unique(r"^[ \t]*proxy_set_header[ \t]+Upgrade[ \t]+\$(neuro|gateway_vps)_ws_upgrade[ \t]*;[ \t]*$",
                  location_text(lines, PATHS[0]))[1]
    variable = "$" + name + "_request_encoding"
    var = re.escape(variable)
    locations = []
    for path in PATHS:
        start, end = location(lines, path)
        raw = "".join(lines[start + 1:end])
        unique(r"^[ \t]*client_max_body_size[ \t]+128m;[ \t]*$", raw)
        unique(r"^[ \t]*proxy_pass[ \t]+https?://[^/ \t;#]+" + re.escape(path) + r";[ \t]*$", raw)
        if re.search(r"(?m)^[ \t]*proxy_set_header[ \t]+(?:content-length|transfer-encoding)\b", raw, re.I):
            raise ValueError()
        locations.append((start, end))
    if locations[0][1] >= locations[1][0]:
        raise ValueError()
    header = "proxy_set_header Content-Encoding " + variable + ";"
    existing = re.findall(r"(?im)^[ \t]*proxy_set_header[ \t]+content-encoding\b.*$", text)
    if existing or variable in text:
        mapping = unique(r"^[ \t]*map[ \t]+\$request_method[ \t]+" + var + r"[ \t]*\{[^{}]*\}", text)
        if (len(existing) != 2 or text.count(variable) != 3
                or mapping[0].split() != ["map", "$request_method", variable, "{", "default",
                                          '"";', "POST", "$http_content_encoding;", "}"]
                or not all(sum(line.strip() == header for line in lines[start + 1:end]) == 1
                           for start, end in locations)):
            raise ValueError()
        return text
    # Use the existing HTTP-scope rate declaration as an unambiguous anchor.
    rate = unique(r"^([ \t]*)limit_req_zone[ \t]+\$binary_remote_addr[ \t]+zone=[\w-]+:10m"
                  r"[ \t]+rate=2000r/m;[ \t]*$", text)
    if rate.start() >= len("".join(lines[:locations[0][0]])):
        raise ValueError()
    for start, end in reversed(locations):
        body = [i for i in range(start + 1, end)
                if re.fullmatch(r"client_max_body_size[ \t]+128m;", lines[i].strip())]
        index, = body
        indent = re.match(r"[ \t]*", lines[index])[0]
        lines.insert(index + 1, indent + header + "\n")
    amended = "".join(lines)
    mapping = [f"map $request_method {variable} {{", '    default "";', "    POST $http_content_encoding;", "}"]
    return amended[:rate.start()] + "".join(rate[1] + line + "\n" for line in mapping) + amended[rate.start():]


def location(lines, path):
    return section(lines, r"location[ \t]+=[ \t]+" + re.escape(path) + r"[ \t]*\{")


def location_text(lines, path):
    start, end = location(lines, path)
    return "".join(lines[start + 1:end])


def validator(text):
    old = "authorization|x-api-key|x-goog-api-key|upgrade|sec-websocket-key|sec-websocket-version|x-cmd-zdr"
    new = old.replace("|upgrade", "|content-type|content-encoding|upgrade")
    item = '    "content-type": true,\n'
    extra = '    "content-encoding": true,\n'
    rule = '            if (name === "content-encoding" && !raw[i][1].trim()) return "invalid";\n'
    marker = '            if (name === "x-cmd-zdr") {\n'
    if "content-encoding" in text.lower():
        if all(text.count(v) == 1 for v in (item + extra, new, rule + marker)) and not text.count(old):
            return text
        raise ValueError()
    anchors = (item, marker, "var PROTECTED_HYPHEN_HEADERS = {", "function header(r) {",
               'if (/^(' + old + ')$/.test(name)) {', 'if (seen[name]) return "invalid";',
               'PROTECTED_HYPHEN_HEADERS[lower.replace(/_/g, "-")]', 'var raw = rawHeaders(r);')
    if any(text.count(v) != 1 for v in anchors[:-1]) or anchors[-1] not in text:
        raise ValueError()
    return text.replace(item, item + extra).replace(old, new).replace(marker, rule + marker)


def prepare(source, kind):
    if not source or len(source) > 1024 * 1024 or "\r" in source or "\0" in source or not source.endswith("\n"):
        raise ValueError()
    transform = {"site": site, "validator": validator}[kind]
    result = transform(source)
    if transform(result) != result:
        raise ValueError()
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("kind", choices=("site", "validator"))
    args = parser.parse_args()
    if sys.stdout.isatty():
        parser.error("Redirect the diff to a private file outside the active include tree.")
    try:
        data = sys.stdin.buffer.read(1024 * 1024 + 1)
        if len(data) > 1024 * 1024:
            raise ValueError()
        source = data.decode("utf-8")
        candidate = prepare(source, args.kind)
    except (ValueError, KeyError, IndexError):
        parser.error("Unrecognized or partial configuration. Review locally. No changes were made.")
    label = "gateway-site.conf" if args.kind == "site" else "gateway-validator.js"
    delta = difflib.unified_diff(source.splitlines(True), candidate.splitlines(True),
                                 "a/" + label, "b/" + label, n=2)
    sys.stdout.buffer.write("".join(delta).encode("utf-8"))


if __name__ == "__main__":
    main()
