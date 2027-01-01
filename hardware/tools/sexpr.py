# -*- coding: utf-8 -*-
"""KiCad's S-expression text: read it, write it. No dependencies."""


class Q(str):
    """A string that was quoted in the file."""


def parse(text):
    stack, cur, i, n = [], [], 0, len(text)
    while i < n:
        c = text[i]
        if c == '(':
            stack.append(cur)
            cur = []
            i += 1
        elif c == ')':
            done = cur
            cur = stack.pop()
            cur.append(done)
            i += 1
        elif c == '"':
            j, chunk = i + 1, []
            while text[j] != '"':
                if text[j] == '\\':
                    j += 1
                chunk.append(text[j])
                j += 1
            cur.append(Q(''.join(chunk)))
            i = j + 1
        elif c.isspace():
            i += 1
        else:
            j = i
            while j < n and not text[j].isspace() and text[j] not in '()"':
                j += 1
            cur.append(text[i:j])
            i = j
    assert not stack, 'unbalanced brackets'
    return cur


def dump(node, depth=0):
    if isinstance(node, list):
        flat = all(not isinstance(x, list) for x in node) or len(node) < 4 and all(
            not isinstance(x, list) or all(not isinstance(y, list) for y in x) for x in node)
        if flat:
            return '(' + ' '.join(dump(x) for x in node) + ')'
        pad = '\n' + '  ' * (depth + 1)
        out, i = '(', 0
        while i < len(node) and not isinstance(node[i], list):
            out += (' ' if i else '') + dump(node[i])
            i += 1
        for x in node[i:]:
            out += pad + dump(x, depth + 1)
        return out + ')'
    if isinstance(node, Q):
        return '"%s"' % node.replace('\\', '\\\\').replace('"', '\\"').replace('\n', '\\n')
    if isinstance(node, float):
        t = ('%.6f' % node).rstrip('0').rstrip('.')
        return '0' if t in ('', '-0') else t
    return str(node)


def kids(node, name):
    return [x for x in node if isinstance(x, list) and x and x[0] == name]


def kid(node, name):
    found = kids(node, name)
    return found[0] if found else None
