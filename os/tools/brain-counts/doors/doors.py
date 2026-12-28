"""Does each door on the bus open? A service can have the right name on both sides, and its folder can be shut to whoever is to
ask it: so it was with mail and calendar on every lamp (#13038, 28 December 2026). The code doesn't show it, only a lamp does.

1. in the repository, who answers and who asks, by the programs' pages and the units:  python3 -B doors.py --expect > doors.json
2. on the lamp, both files beside each other:                                          sudo python3 -I doors.py doors.json

It asks nobody anything and sends nothing. It looks at folders' owners and modes, and whether somebody holds each service's socket
(a connection, and not a byte on it). It prints names of services and programs, and never what one of them holds."""
import errno, glob, json, os, re, socket, stat, sys

ROOT = "/run/pai-bus"


def lines(name):
    with open(name) as file:
        return file.read().split("\n")


def expected(repo):
    """{service: {"by": programs, "asked_by": programs}} and {program: how it runs}, out of the pages and the units."""
    services, runs = {}, {}
    for page in sorted(glob.glob(os.path.join(repo, "os/docs/programs/pai-*.md"))):
        program, inside = os.path.basename(page)[:-3], False
        for line in lines(page):
            cells = [cell.strip() for cell in line.strip().strip("|").split("|")]
            if not line.startswith("|"):
                inside = False
            elif cells == ["It answers", "Asked by"]:
                inside = True
            elif inside and cells[0].startswith("`"):
                one = services.setdefault(cells[0].strip("`"), {"by": [], "asked_by": []})
                one["by"].append(program)
                one["asked_by"] = sorted({*one["asked_by"], *re.findall(r"`(pai-[a-z-]+)`", cells[1])})
    for unit in glob.glob(os.path.join(repo, "os/deploy/product/*.service")):
        of = {}
        for line in lines(unit):
            key, _, value = line.strip().partition("=")
            if key in ("User", "Group", "SupplementaryGroups", "CapabilityBoundingSet"):
                of.setdefault(key, []).extend(value.split())
        user = (of.get("User") or ["root"])[0]
        # Root that has kept its capabilities goes through every door, whatever its mode.
        through = user == "root" and ("CapabilityBoundingSet" not in of or "CAP_DAC_OVERRIDE" in of["CapabilityBoundingSet"])
        runs[os.path.basename(unit)[: -len(".service")]] = {
            "user": user, "groups": (of.get("Group") or [user]) + of.get("SupplementaryGroups", []), "through": through}
    return {"services": services, "runs": runs}


class Who:
    def __init__(self, run, ids):
        users, groups, member_of = ids
        self.uid, self.through = users.get(run["user"]), run["through"]
        self.gids = {groups[name] for name in run["groups"] if name in groups} | set(member_of.get(run["user"], ()))

    def may(self, path, need):
        """Whether the kernel lets it do `need` (4 read, 2 write, 1 enter) at `path`: the first of owner, group and others that fits."""
        at = os.stat(path)
        shift = 6 if at.st_uid == self.uid else 3 if at.st_gid in self.gids else 0
        return self.through or (stat.S_IMODE(at.st_mode) >> shift) & need == need


def of_this_machine():
    import grp, pwd
    users = {one.pw_name: one.pw_uid for one in pwd.getpwall()}
    first = {one.pw_name: one.pw_gid for one in pwd.getpwall()}
    groups = {one.gr_name: one.gr_gid for one in grp.getgrall()}
    member_of = {name: [first[name], *(one.gr_gid for one in grp.getgrall() if name in one.gr_mem)] for name in users}
    return users, groups, member_of


def held(folder):
    """Whether somebody holds the service's socket. By its short name, as a socket's whole path has to fit in 103 bytes."""
    before = os.getcwd()
    os.chdir(folder)
    try:
        with socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM) as one:
            one.connect("service.sock")
        return True
    except OSError as error:
        if error.errno in (errno.ECONNREFUSED, errno.ENOENT):
            return False
        raise
    finally:
        os.chdir(before)


def shut(root, name, who, end, need_last):
    """The first folder on the way to `name`/`end` that `who` can't enter, or that doesn't let it do what it has to there: the last
    one, or the one in which it has to make the next as nobody has yet."""
    at, parts = root, [*name.split("/"), *end.split("/")]
    for n in range(len(parts) + 1):
        at = os.path.join(root, *parts[:n])
        if not os.path.isdir(at):
            return None
        last = n == len(parts) or not os.path.isdir(os.path.join(at, parts[n]))
        need = need_last if last else 1
        if not who.may(at, need):
            return "/".join(parts[:n]) or "the bus itself"
    return None


def looked_at(told, root, ids):
    rows, runs = [], {name: Who(run, ids) for name, run in told["runs"].items()}
    for name, one in sorted(told["services"].items()):
        folder = os.path.join(root, name, "request/subs")
        sock = os.path.join(folder, "service.sock")
        there, wrong = os.path.lexists(sock), []
        for asker in one["asked_by"]:
            who = runs.get(asker)
            if who is None:
                continue
            at = shut(root, name, who, "request/subs", 1)
            if at is None and there and not who.may(sock, 2):
                at = "its socket"
            if at:
                wrong.append((asker, "can't get to it", at))
            back = shut(root, name, who, "reply/subs", 3)
            if back:
                wrong.append((asker, "can't be answered", back))
        rows.append((name, one, "nobody there" if not there else "there" if held(folder) else "left behind", wrong))
    return rows


def tell(rows):
    count = lambda state: sum(1 for row in rows if row[2] == state)
    wrong = [row for row in rows if row[3]]
    print(f"{len(rows)} services by the code: {count('there')} there, {count('left behind')} with a socket nobody holds, {count('nobody there')} not there.")
    print(f"Shut to somebody who is to ask: {len(wrong)}.")
    if wrong:
        print("\n| service | answered by | who | what | at |\n|---|---|---|---|---|")
        for name, one, _, each in wrong:
            for asker, what, at in each:
                print(f"| `{name}` | {', '.join(one['by'])} | {asker} | {what} | {at} |")
    for state, why in (("left behind", "its program has ended"), ("nobody there", "switched off, not started, or it never could begin")):
        some = [f"`{name}` ({', '.join(one['by'])})" for name, one, is_, _ in rows if is_ == state]
        if some:
            print(f"\n{state[0].upper() + state[1:]}, {why}: " + ", ".join(some))


def main(args):
    if args == ["--expect"]:
        here = os.path.dirname(os.path.abspath(__file__))
        return print(json.dumps(expected(os.path.join(here, "../../../..")), indent=1, sort_keys=True))
    if not args or len(args) > 2:
        sys.exit(__doc__)
    if os.geteuid() != 0:
        sys.exit("as root, please: another user sees a shut folder as one that isn't there")
    tell(looked_at(json.loads("\n".join(lines(args[0]))), args[1] if len(args) == 2 else ROOT, of_this_machine()))


if __name__ == "__main__":
    main(sys.argv[1:])
