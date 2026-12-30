#!/usr/bin/env python3
from __future__ import annotations

import json
import os
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts/mermaid"))
sys.path.insert(0, str(ROOT / "scripts/build"))
from native_cli_shared import install_capacity_import_path

install_capacity_import_path()
import cargo_capacity_guard_native_cli_observation as observation


def fixture_rtk() -> Path:
    # WHY: シェルの起動設定ではなくRTK自身が子プロセスへ渡す環境を検証する。
    pinned = os.environ.get("KRR_CONTRACT_RTK_DIRECTORY")
    for directory in (pinned,) if pinned else os.get_exec_path():
        candidate = shutil.which("rtk", path=directory)
        if candidate is None:
            continue
        executable = Path(candidate).resolve(strict=True)
        with executable.open("rb") as stream:
            if stream.read(2) != b"#!":
                return executable
    raise AssertionError("native RTK fixture provenance unavailable")


class ToolEnvironment:
    def __init__(self, directory: Path, action: str = "") -> None:
        directory = directory.resolve()
        self.root = directory / "repository"
        self.root.mkdir()
        self.tools = directory / "tools"
        self.tools.mkdir()
        self.home = directory / "home"
        self.home.mkdir()
        self.nonce = "a" * 64
        self.attempt = self.root / "tmp" / self.nonce
        self.attempt.mkdir(parents=True)
        self.target = self.root / "target"
        self.binary = self.target / "debug/mermaid-score"
        self.binary.parent.mkdir(parents=True)
        self.binary.write_bytes(b"before")
        self.request_path = self.attempt / "request.json"
        toolchain = directory / "toolchain"
        toolchain.mkdir()
        self.cargo = toolchain / "cargo"
        rustc = toolchain / "rustc"
        rustc.write_text("#!/usr/bin/false\n")
        rustc.chmod(0o700)
        child = (
            "import json,os,pathlib,signal,subprocess,sys,time\n"
            f"root=pathlib.Path({str(self.root)!r}); attempt=pathlib.Path({str(self.attempt)!r})\n"
            "(attempt/'child.json').write_text(json.dumps({'argv':sys.argv,'environment':dict(os.environ),"
            "'pid':os.getpid(),'parent':os.getppid(),'sid':os.getsid(0),'pgid':os.getpgrp()}))\n"
            + action + "\n"
            "binary=root/'target/debug/mermaid-score'; binary.write_bytes(b'after')\n"
            "event={'reason':'compiler-artifact','package_id':'cli-id','target':{'name':'mermaid-score','kind':['bin'],"
            "'src_path':str(root/'crates/katana-mermaid-score-cli/src/main.rs')},"
            "'executable':str(binary),'filenames':[str(binary)],'fresh':False,'features':[],"
            "'profile':{'opt_level':'0','debuginfo':2,'debug_assertions':True,'overflow_checks':True,'test':False}}\n"
            "print(json.dumps(event),flush=True); print(json.dumps({'reason':'build-finished','success':True}),flush=True)\n"
        )
        self.cargo.write_text("#!" + str(Path(sys.executable).resolve()) + "\n" + child)
        self.cargo.chmod(0o700)
        rustup = self.tools / "rustup"
        rustup.write_text(
            "#!" + str(Path(sys.executable).resolve()) + "\n"
            "import os,sys\n"
            f"tools = {{'cargo': {str(self.cargo)!r}, 'rustc': {str(rustc)!r}}}\n"
            "if sys.argv[1] == 'which':\n"
            "    sys.stdout.write(tools[sys.argv[2]] + '\\n')\n"
            "else:\n"
            "    cargo = tools['cargo']\n"
            "    os.execv(cargo, [cargo, *sys.argv[1:]])\n"
        )
        rustup.chmod(0o700)
        cargo_launcher = self.tools / "cargo"
        rustc_launcher = self.tools / "rustc"
        cargo_launcher.symlink_to(rustup)
        rustc_launcher.symlink_to(rustup)
        self.rtk = fixture_rtk()
        proxy = self.tools / "rtk"
        proxy.symlink_to(self.rtk)
        self.command = [str(proxy), "proxy", "cargo", *observation.BUILD_FLAGS]
        self.protected = self.root / "tmp/protected.bin"
        self.protected.write_bytes(b"protected")
        self.environment = {
            "PATH": os.pathsep.join((str(self.tools), os.defpath)),
            "HOME": str(self.home),
            "RUSTFLAGS": "-D warnings",
            "__CARGO_TEMPORARY_BUILD_DIR_NEW_LAYOUT_OPT_OUT": "1",
            "LC_CTYPE": "C.UTF-8" if sys.platform.startswith("linux") else "UTF-8",
            "CARGO_TARGET_DIR": str(self.target),
            "CARGO_CAPACITY_PROTECTED_REFS": json.dumps([str(self.protected)]),
        }
        self.environment.update({"CARGO": " ".join(observation.cargo_proxy_command(self.environment)),
                                 "CARGO_BUILD_JOBS": observation.JUST_DEFAULT_CONCURRENCY,
                                 "TEST_THREADS": observation.JUST_DEFAULT_CONCURRENCY})
        self.environment.update({key: "" for key in observation.EMPTY_JUST_ENVIRONMENT_KEYS})
        self.environment.update(PWD=str(self.root), SHLVL="0", _=shutil.which("python3", path=self.environment["PATH"]) or "")
        if sys.platform == "darwin":
            self.environment["__CF_USER_TEXT_ENCODING"] = os.environ.get("__CF_USER_TEXT_ENCODING", f"0x{os.getuid():X}:0x0:0x0")

        self.rustc = rustc
        self.rustup = rustup
        self.cargo_launcher = cargo_launcher
        self.rustc_launcher = rustc_launcher
