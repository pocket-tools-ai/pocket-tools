"""Says a gold plan's jq filter in the words of `local_ai::words`, when it is
one of the shapes those words have. `plan_tool words` then keeps the examples
whose words give the same answer as the jq did.

python words.py <in.jsonl> > <out.jsonl>     (adds "paraules" where it can)
"""

import json
import re
import sys

TOKEN = re.compile(r'\s*("(?:[^"\\]|\\.)*"|-?\d+(?:\.\d+)?|\.[A-Za-z_]\w*|[A-Za-z_]\w*|==|!=|>=|<=|//|[|,()\[\]{}:;.<>/+*-])')


class No(Exception):
    pass


def tokens(text):
    out, at = [], 0
    text = text.strip()
    while at < len(text):
        m = TOKEN.match(text, at)
        if not m:
            raise No(f"token at {text[at:at+20]}")
        out.append(m.group(1))
        at = m.end()
    return out


class Parser:
    def __init__(self, text):
        self.t = tokens(text)
        self.i = 0

    def peek(self):
        return self.t[self.i] if self.i < len(self.t) else None

    def next(self):
        token = self.peek()
        self.i += 1
        return token

    def expect(self, token):
        if self.next() != token:
            raise No(f"expected {token}")

    def pipe(self):
        items = [self.comma()]
        while self.peek() == "|":
            self.next()
            items.append(self.comma())
        flat = []
        for item in items:
            flat.extend(item[1] if item[0] == "pipe" else [item])
        return flat[0] if len(flat) == 1 else ("pipe", flat)

    def comma(self):
        first = self.binary(0)
        if self.peek() == ",":
            raise No("comma")
        return first

    LEVELS = [["//"], ["or"], ["and"], ["==", "!=", ">=", "<=", ">", "<"], ["+", "-"], ["*", "/"]]

    def binary(self, level):
        if level == len(self.LEVELS):
            return self.postfix()
        left = self.binary(level + 1)
        while self.peek() in self.LEVELS[level]:
            op = self.next()
            left = ("bin", op, left, self.binary(level + 1))
        return left

    def postfix(self):
        node = self.primary()
        while True:
            token = self.peek()
            if token == "[":
                self.next()
                if self.peek() == "]":
                    self.next()
                    step = "iter"
                else:
                    step = ("idx", self.next())
                    self.expect("]")
            elif token and token.startswith(".") and len(token) > 1:
                self.next()
                step = ("f", token[1:])
            else:
                return node
            node = ("path", node[1] + [step]) if node[0] == "path" else ("pipe", [node, ("path", [step])])

    def primary(self):
        token = self.next()
        if token is None:
            raise No("end")
        if token == ".":
            return ("path", [])
        if token.startswith(".") and len(token) > 1:
            return ("path", [("f", token[1:])])
        if token == "(":
            inner = self.pipe()
            self.expect(")")
            return inner
        if token == "[":
            if self.peek() == "]":
                self.next()
                return ("arr", None)
            inner = self.pipe()
            self.expect("]")
            return ("arr", inner)
        if token == "{":
            entries = []
            while True:
                key = self.next()
                self.expect(":")
                entries.append((key.strip('"'), self.binary(0)))
                if self.peek() == ",":
                    self.next()
                    continue
                self.expect("}")
                return ("obj", entries)
        if token.startswith('"'):
            return ("str", json.loads(token))
        if re.fullmatch(r"-?\d+(\.\d+)?", token):
            return ("num", token)
        if token in ("true", "false", "null"):
            return ("lit", token)
        if re.fullmatch(r"[A-Za-z_]\w*", token):
            args = []
            if self.peek() == "(":
                self.next()
                args.append(self.pipe())
                while self.peek() == ";":
                    self.next()
                    args.append(self.pipe())
                self.expect(")")
            return ("call", token, args)
        raise No(f"primary {token}")


def parse(text):
    parser = Parser(text)
    node = parser.pipe()
    if parser.peek() is not None:
        raise No("left over")
    return node


def items(node):
    return node[1] if node[0] == "pipe" else [node]


def field(node):
    """The name, when the node is one field of the record at hand."""
    if node[0] == "path" and len(node[1]) == 1 and node[1][0][0] == "f":
        return node[1][0][1]
    return None


def is_date(text):
    return isinstance(text, str) and re.fullmatch(r"\d{4}-\d{2}-\d{2}", text) is not None


class Words:
    def __init__(self, example):
        self.records = {q["name"]: q["records"] for q in example["ask"]["queries"]}
        self.query = None

    def kind(self, name):
        values = [r[name] for r in self.records.get(self.query, []) if isinstance(r, dict) and r.get(name) is not None]
        if not values:
            return "other"
        if all(is_date(v) for v in values):
            return "date"
        if all(isinstance(v, bool) for v in values):
            return "bool"
        if all(isinstance(v, (int, float)) for v in values):
            return "number"
        if all(isinstance(v, str) for v in values):
            return "text"
        if all(isinstance(v, list) for v in values):
            return "list"
        return "other"

    def said(self, text):
        if '"' in text or "\n" in text:
            raise No("quote in a text")
        return f'"{text}"'

    def condition(self, node):
        parts = items(node)
        name = field(parts[0])
        if node[0] == "call" and node[1] == "any" and len(node[2]) == 2:
            over, test = node[2]
            if over[0] == "path" and len(over[1]) == 2 and over[1][0][0] == "f" and over[1][1] == "iter" and test[0] == "bin" and test[1] == "==":
                if test[2] == ("call", "ascii_downcase", []) and test[3][0] == "str":
                    return [f"{over[1][0][1]} inclou {self.said(test[3][1])}"]
            raise No("any")
        if name and len(parts) == 1:
            return [name]
        if name and parts[1:] == [("call", "not", [])]:
            return [f"no {name}"]
        if name and len(parts) == 3 and parts[1] == ("call", "ascii_downcase", []) and parts[2][0] == "call" and parts[2][1] == "contains":
            value = parts[2][2][0]
            if value[0] == "str":
                return [f"{name} conté {self.said(value[1])}"]
        if node[0] == "bin" and node[1] == "and":
            return self.condition(node[2]) + self.condition(node[3])
        if node[0] == "bin" and node[1] in ("==", "!=", ">=", "<=", ">", "<"):
            op, left, right = node[1], node[2], node[3]
            lowered = items(left)
            if len(lowered) == 2 and field(lowered[0]) and lowered[1] == ("call", "ascii_downcase", []):
                left = lowered[0]
            name = field(left)
            if not name:
                raise No("compared")
            kind = self.kind(name)
            if right[0] == "lit" and right[1] in ("true", "false") and op == "==":
                return [name if right[1] == "true" else f"no {name}"]
            if right[0] == "str":
                value = self.said(right[1])
                if op in ("==", "!="):
                    if kind not in ("text", "date", "other"):
                        raise No("a text compared to what is not one")
                    if kind == "date" and op == "!=":
                        raise No("a date that is not")
                    return [f"{name} {'és' if op == '==' else 'no és'} {value}"]
                if kind != "date":
                    raise No("ordered text")
                said = {">=": "des de", "<=": "fins a", "<": "abans de", ">": "després de"}[op]
                return [f"{name} {said} {value}"]
            if right[0] == "num" or field(right):
                if kind != "number" or (field(right) and self.kind(field(right)) != "number"):
                    raise No("a number compared to what is not one")
                value = right[1] if right[0] == "num" else field(right)
                said = {"==": "és", "!=": "no és", ">=": "com a mínim", "<=": "com a màxim", ">": "més gran que", "<": "més petit que"}[op]
                return [f"{name} {said} {value}"]
        raise No(f"condition {node}")

    def where(self, selects):
        conditions = []
        for select in selects:
            if not (select[0] == "call" and select[1] == "select" and len(select[2]) == 1):
                raise No("not a select")
            conditions.extend(self.condition(select[2][0]))
        merged = []
        for condition in conditions:
            match = re.fullmatch(r"(\w+) fins a (\"[^\"]*\")", condition)
            if match and merged and re.fullmatch(rf"{match.group(1)} des de \"[^\"]*\"", merged[-1]):
                merged[-1] += f" fins a {match.group(2)}"
            else:
                merged.append(condition)
        return f" on {' i '.join(merged)}" if merged else ""

    def stream(self, parts):
        """`.q[] | select(…)…`: the query and its conditions; the rest."""
        head = parts[0]
        if not (head[0] == "path" and len(head[1]) >= 2 and head[1][0][0] == "f" and head[1][1] == "iter"):
            raise No("not a query's records")
        self.query = head[1][0][1]
        if self.query not in self.records:
            raise No("not a query")
        rest = list(parts[1:])
        if len(head[1]) > 2:
            rest.insert(0, ("path", head[1][2:]))
        selects = []
        while rest and rest[0][0] == "call" and rest[0][1] == "select":
            selects.append(rest.pop(0))
        return self.query, self.where(selects), rest

    def collection(self, node):
        """A list of a query's records, or of one field of them."""
        if node[0] == "path" and len(node[1]) == 1 and node[1][0][0] == "f" and node[1][0][1] in self.records:
            self.query = node[1][0][1]
            return self.query, "", None
        if node[0] != "arr" or node[1] is None:
            raise No("not a list")
        query, where, rest = self.stream(items(node[1]))
        if not rest:
            return query, where, None
        if len(rest) == 1 and field(rest[0]):
            return query, where, field(rest[0])
        raise No("more than a field of each")

    def most(self, call):
        if call[0] == "call" and call[1] in ("max_by", "min_by") and len(call[2]) == 1 and field(call[2][0]):
            by = field(call[2][0])
            kind = self.kind(by)
            if kind not in ("date", "number"):
                raise No("the most of what has no order")
            words = {("max_by", "date"): "més recent", ("min_by", "date"): "més antic", ("max_by", "number"): "més gran", ("min_by", "number"): "més petit"}
            return f"{by} {words[(call[1], kind)]}"
        return None

    def one(self, parts):
        """The record a field is taken from: (query, how it is found, where)."""
        if parts and parts[0][0] == "call" and parts[0][1] == "first" and len(parts[0][2]) == 1:
            query, where, rest = self.stream(items(parts[0][2][0]))
            return ("first", query, where), rest + list(parts[1:])
        if len(parts) >= 2 and parts[1][0] == "call" and parts[1][1] in ("max_by", "min_by"):
            query, where, of = self.collection(parts[0])
            if of is not None:
                raise No("the most of a field")
            how = self.most(parts[1])
            if how is None:
                raise No("the most of more than a field")
            return (how, query, where), list(parts[2:])
        raise No("not one record")

    def of_one(self, found, name):
        how, query, where = found
        if how == "first":
            return f"{name} del primer de {query}{where}"
        return f"{name} de {query} amb {how}{where}"

    def phrase(self, node):
        parts = items(node)
        last = parts[-1]
        if node[0] == "bin" and node[1] == "//" and node[3][0] == "num":
            return self.phrase(node[2])
        if node[0] == "bin" and node[1] == ">" and node[3][0] == "num":
            counted = self.phrase(node[2])
            if not counted.startswith("compta "):
                raise No("more than what is not a count")
            over = "" if node[3][1] == "0" else f"més de {node[3][1]} "
            return f"hi ha {over}{counted[len('compta '):]}"
        if last[0] == "bin" and last[1] == ">" and last[2] == ("call", "length", []) and last[3][0] == "num":
            return self.phrase(("bin", ">", ("pipe", parts[:-1] + [last[2]]), last[3]))
        if node[0] == "call" and node[1] == "any" and len(node[2]) == 2:
            query, where, rest = self.stream([node[2][0], ("call", "select", [node[2][1]])])
            if rest:
                raise No("any of more than records")
            return f"hi ha {query}{where}"
        if len(parts) == 3 and parts[1:] == [("call", "unique", []), ("call", "length", [])]:
            query, where, of = self.collection(parts[0])
            if of is None or self.kind(of) in ("list", "bool"):
                raise No("the different of what")
            return f"compta {of} diferents de {query}{where}"
        if len(parts) == 2 and last == ("call", "length", []):
            query, where, of = self.collection(parts[0])
            if of is not None:
                raise No("the count of a field")
            return f"compta {query}{where}"
        if len(parts) == 2 and last in (("call", "add", []), ("call", "unique", []), ("bin", "/", ("call", "add", []), ("call", "length", []))):
            query, where, of = self.collection(parts[0])
            if of is None:
                raise No("no field")
            kind = self.kind(of)
            if last[1] != "unique" and kind != "number":
                raise No("a sum of what is not a number")
            if kind in ("list", "bool"):
                raise No("a list of lists")
            said = {"add": "suma", "unique": "llista sense repetir", "/": "mitjana"}[last[1]]
            return f"{said} {of} de {query}{where}"
        if node[0] == "arr":
            query, where, of = self.collection(node)
            if of is None or self.kind(of) in ("list", "bool"):
                raise No("a list of records")
            return f"llista {of} de {query}{where}"
        found, rest = self.one(parts)
        if len(rest) == 1 and field(rest[0]):
            return self.of_one(found, field(rest[0]))
        raise No(f"phrase {node}")

    def plan(self, node):
        parts = items(node)
        if parts[-1][0] != "obj":
            raise No("not an object")
        entries = parts[-1][1]
        if len(parts) == 1:
            return [(key, self.phrase(value)) for key, value in entries]
        try:
            found, rest = self.one(parts[:-1])
        except No:
            found, rest = None, None
        if found and not rest:
            lines = []
            for key, value in entries:
                if not field(value):
                    raise No("more than a field of the record")
                lines.append((key, self.of_one(found, field(value))))
            return lines
        raise No("an object after what is not one record")


def words(example):
    gold = example["gold"]
    if gold.get("filtre") is None:
        return "res"
    said = Words(example)
    lines = said.plan(parse(gold["filtre"]))
    return "\n".join([f"llegeix {', '.join(gold['consultes'])}"] + [f"{key}: {phrase}" for key, phrase in lines])


def main():
    done, failed, why = 0, 0, {}
    for line in open(sys.argv[1]):
        example = json.loads(line)
        try:
            example["paraules"] = words(example)
            done += 1
        except (No, IndexError, KeyError, TypeError) as error:
            failed += 1
            reason = str(error).split(" ")[0:3]
            why[" ".join(reason)] = why.get(" ".join(reason), 0) + 1
            if len(sys.argv) > 2:
                print(f"{error}\t{example['gold'].get('filtre')}", file=sys.stderr)
        print(json.dumps(example, ensure_ascii=False))
    print(f"{done} said in words, {failed} not: {sorted(why.items(), key=lambda kv: -kv[1])[:12]}", file=sys.stderr)


if __name__ == "__main__":
    main()
