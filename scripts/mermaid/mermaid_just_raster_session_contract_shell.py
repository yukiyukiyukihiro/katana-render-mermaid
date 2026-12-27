from __future__ import annotations

import json
import os
import shlex
import subprocess
from pathlib import Path

from mermaid_just_raster_session_contract_routes import RasterProducerRoute


ROOT = Path(__file__).resolve().parents[2]


def producer_argv(
    route: RasterProducerRoute,
    config: str | None,
    sha: str | None,
) -> list[str]:
    env = os.environ.copy()
    for name, value in ((route.config_env, config), (route.sha_env, sha)):
        if value is None:
            env.pop(name, None)
        else:
            env[name] = value
    env["MERMAID_RASTER_ARG_CANARY"] = "unexpected-shell-expansion"
    result = subprocess.run(
        [
            "just",
            "--dry-run",
            route.recipe,
            "tests/fixtures/mermaid/representative",
        ],
        cwd=ROOT,
        env=env,
        capture_output=True,
        text=True,
        check=True,
    )
    prefix = f"{' '.join((*route.command_prefix, route.producer))} "
    commands = [line for line in (result.stdout + result.stderr).splitlines() if line.startswith(prefix)]
    if len(commands) != 1:
        raise AssertionError(f"expected one producer command, got {commands!r}")
    # WHY: 描画を実行せず、just が作った quoting を実 shell の引数展開で検査する。
    arguments = commands[0][len(prefix) :]
    serializer = "import json, sys; print(json.dumps(sys.argv[1:]))"
    shell = subprocess.run(
        [
            "bash",
            "-uc",
            f"set -- {arguments}; exec python3 -c {shlex.quote(serializer)} \"$@\"",
        ],
        cwd=ROOT,
        env=env,
        capture_output=True,
        text=True,
        check=True,
    )
    decoded: object = json.loads(shell.stdout)
    if not isinstance(decoded, list):
        raise AssertionError("shell argv must be a JSON list")
    argv: list[str] = []
    for value in decoded:
        if not isinstance(value, str):
            raise AssertionError("shell argv entries must be strings")
        argv.append(value)
    return argv


def flag_value(argv: list[str], flag: str) -> str:
    if argv.count(flag) != 1:
        raise AssertionError(f"expected exactly one {flag}, got {argv!r}")
    index = argv.index(flag)
    if index + 1 == len(argv):
        raise AssertionError(f"missing argument for {flag}")
    return argv[index + 1]
