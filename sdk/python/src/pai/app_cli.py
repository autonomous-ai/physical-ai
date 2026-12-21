"""pai app and pai login: an app for the Store, from a folder (the library's lamp.store).

    pai app check my-app              check an app's folder or packed tar as the Store's reader does
    pai app pack my-app               pack it as the Store's unsigned tar, NAME-VERSION.tar
    pai login                         sign in to the Store with your Autonomous account's emailed code
    pai app submit my-app             check, then upload it for review (it stays unlisted)
    pai logout                        forget the Store sign-in kept here

The rules and the words are the SDK's `lamp app check|pack|submit` and `lamp login|logout`, and the
sign-in is kept where the SDK keeps it, so one sign-in serves both. Nothing here talks to a robot:
check and pack stay on this computer; submit and login talk to the Store. The Store commands take
--staging, or --store URL and --account URL. Plain lines by default; --json gives one document a line.

pai's own helpers are imported in each function, never at the top: pai imports this module.
"""

from __future__ import annotations

import argparse
import sys
from collections.abc import Callable
from pathlib import Path
from typing import Any

Run = Callable[[argparse.Namespace], int]


def add(command, verb) -> None:
    command("login", _login, "Sign in to robot.autonomous.ai")
    _store_options(command("logout", _logout, "Sign out on this device"))
    check = verb("check", _check, "check app folders or packed tars as the Store's reader does")
    check.add_argument("paths", nargs="+", help="each an app's folder (with app.json) or a packed .tar")
    submit = _store_options(verb("publish", _submit, "check, then upload an app for review (it stays unlisted)"))
    submit.add_argument("path", help="an app's folder (packed for you) or a packed .tar")
    submit.add_argument("--icon", help="a PNG, exactly 1024x1024, 2 MB at most")
    submit.add_argument("--cover", help="a PNG, exactly 1600x900, 2 MB at most")
    submit.add_argument("--title", help="the Store's title, 100 characters at most")
    submit.add_argument("--description", help="plain text, 1000 characters at most")
    submit.add_argument("--category", help="a Store category slug")


def _store_options(sub: argparse.ArgumentParser) -> argparse.ArgumentParser:
    sub.add_argument("--staging", action="store_true", help="the staging Store and account, not production's")
    sub.add_argument("--store", help="the Store developer API's base URL (PAI_STORE_URL)")
    sub.add_argument("--account", help="the account sign-in's base URL (PAI_ACCOUNT_URL)")
    return sub


def _where(args: argparse.Namespace) -> Any:
    from .store import endpoints

    return endpoints(staging=args.staging, store=args.store, account=args.account)


def _report_lines(report: Any) -> None:
    name = report.folder.name
    for line in report.errors:
        print(f"{name}: error: {line}")
    for line in report.warnings:
        print(f"{name}: warning: {line}")


def _check(args: argparse.Namespace) -> int:
    from . import cli
    from .store import check

    failed = 0
    for path in args.paths:
        report = check(path)
        if args.json:
            cli._print_json({"path": path, "ok": report.ok, "errors": report.errors, "warnings": report.warnings})
        else:
            _report_lines(report)
            if report.ok:
                print(f"{report.folder.name}: ok, an app (format 2)")
        failed += not report.ok
    return cli.FAILED if failed else cli.OK


def _package_for_upload(path: str, as_json: bool) -> tuple[bytes, str] | None:
    """The bytes to upload and their file name: a folder packed, a tar as it is; either refused
    here, before anything is sent, if the check refuses it."""
    from . import cli
    from .store import check, pack

    report = check(path)
    if as_json:
        cli._print_json({"path": path, "ok": report.ok, "errors": report.errors, "warnings": report.warnings})
    else:
        _report_lines(report)
    if not report.ok:
        print(f"pai: {report.folder.name}: refused by the check, so nothing was sent", file=sys.stderr)
        return None
    if Path(path).is_dir():
        package = pack(path)
        return package.data, f"{package.name}-{package.version}.tar"
    return Path(path).read_bytes(), Path(path).name


def _submit(args: argparse.Namespace) -> int:
    from . import cli
    from .store import Store, describe

    upload = _package_for_upload(args.path, args.json)
    if upload is None:
        return cli.FAILED
    data, filename = upload
    art = {key: Path(value).read_bytes() for key, value in (("icon", args.icon), ("cover", args.cover)) if value}
    from .store.client import kept_token
    where = _where(args)
    token, _ = kept_token(where)
    if not token:
        if not sys.stdin or not sys.stdin.isatty():
            raise cli._Usage("Run pai skill publish in a terminal to sign in or set PAI_STORE_TOKEN.")
        print(f"Sign in to {where.account} to submit to {where.store}", file=sys.stderr)
        email = _typed("Account email: ", "Enter your Store email.")
        account = Store(where=where)
        account.send_code(email)
        token = account.sign_in(email, _typed("Code from your email: ", "Enter the emailed code."))
        from .store import save_token
        save_token(token, where, email)
    store = Store(token, where=where)
    app = store.submit(data, filename=filename, title=args.title, description=args.description, category=args.category, **art)
    if args.json:
        cli._print_json(app)
    else:
        print(describe(app))
        print("Skill submitted for review.")
    return cli.OK


def _typed(prompt: str, without: str) -> str:
    """What the person types at `prompt`. With no one to type (stdin closed, or a script), `without` says what to do."""
    from . import cli

    try:
        print(prompt, end="", file=sys.stderr, flush=True)
        return input().strip()
    except EOFError:
        print(file=sys.stderr)  # the prompt's line is still open
        raise cli._Usage(without) from None


def _login(args: argparse.Namespace) -> int:
    from . import env_submit
    return env_submit.sign_in(args, logout=False)


def _logout(args: argparse.Namespace) -> int:
    from . import env_submit, store
    store.forget_token(_where(args))
    return env_submit.sign_in(args, logout=True)
