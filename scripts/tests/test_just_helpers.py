# Copyright The Pit Project Owners. All rights reserved.
# SPDX-License-Identifier: Apache-2.0
#
# Licensed under the Apache License, Version 2.0 (the "License");
# you may not use this file except in compliance with the License.
# You may obtain a copy of the License at
#
#     http://www.apache.org/licenses/LICENSE-2.0
#
# Unless required by applicable law or agreed to in writing, software
# distributed under the License is distributed on an "AS IS" BASIS,
# WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
# See the License for the specific language governing permissions and
# limitations under the License.
#
# Please see https://openpit.dev and the OWNERS file for details.

from __future__ import annotations

import importlib.util
import io
import json
import os
import re
import shutil
import subprocess
import sys
import time
from collections.abc import Iterable, Iterator
from pathlib import Path
from typing import NamedTuple

import pytest

SCRIPT_PATH = Path(__file__).resolve().parents[1] / "just_helpers.py"


def load_module():
    spec = importlib.util.spec_from_file_location("just_helpers", SCRIPT_PATH)
    assert spec is not None
    assert spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_clean_keeps_project_local_tools(tmp_path, monkeypatch) -> None:
    module = load_module()
    target = tmp_path / "target"
    for name in ("node", "cargo-about", "debug"):
        (target / name).mkdir(parents=True)
    monkeypatch.setattr(module, "ROOT", tmp_path)

    module.command_clean(module.argparse.Namespace())

    assert sorted(entry.name for entry in target.iterdir()) == ["cargo-about", "node"]


def test_c_readme_syntax_command_prefers_windows_clang(monkeypatch) -> None:
    module = load_module()

    monkeypatch.setattr(module, "is_windows", lambda: True)
    monkeypatch.delenv("CC", raising=False)
    monkeypatch.setattr(
        module.shutil,
        "which",
        lambda name: r"C:\LLVM\bin\clang.exe" if name == "clang" else None,
    )

    command = module.c_readme_syntax_command(Path("example.c"))

    assert command == [
        r"C:\LLVM\bin\clang.exe",
        "-std=c11",
        "-fsyntax-only",
        "-I",
        "bindings/c",
        "example.c",
    ]


def test_c_compiler_command_uses_cc_environment(monkeypatch) -> None:
    module = load_module()

    monkeypatch.setenv("CC", "custom-cc -Wall")

    assert module.c_compiler_command() == ["custom-cc", "-Wall"]


def test_shell_command_from_parts_preserves_argument_boundaries(monkeypatch) -> None:
    module = load_module()
    command = [
        "go",
        "test",
        "path with spaces",
        'embedded "quote"',
        "semi;colon",
        "pipe|value",
        "dollar$PATH",
    ]

    for windows in (False, True):
        monkeypatch.setattr(module, "is_windows", lambda windows=windows: windows)

        assert module.shell_command_from_parts(command) == command


def test_shell_command_from_parts_dequotes_cli_parts() -> None:
    module = load_module()

    command = module.shell_command_from_parts(
        ['"go"', "'path with spaces'", 'embedded "quote"', "semi;colon"]
    )

    assert command == ["go", "path with spaces", 'embedded "quote"', "semi;colon"]


def test_clean_cli_value_dequotes_matching_outer_quotes() -> None:
    module = load_module()

    assert module.clean_cli_value('"path with spaces"') == "path with spaces"
    assert module.clean_cli_value("'embedded \"quote\"'") == 'embedded "quote"'
    assert module.clean_cli_value("\"mismatched'") == "\"mismatched'"
    assert module.clean_cli_value(["'go'", '"test path"', "plain"]) == [
        "go",
        "test path",
        "plain",
    ]


def test_clean_cli_args_dequotes_namespace_values() -> None:
    module = load_module()
    args = module.argparse.Namespace(
        directory='"bindings/go"',
        command=["'go'", '"test path"', "plain"],
    )

    cleaned = module.clean_cli_args(args)

    assert cleaned is args
    assert cleaned.directory == "bindings/go"
    assert cleaned.command == ["go", "test path", "plain"]


def test_run_passes_argv_without_shell(tmp_path, monkeypatch) -> None:
    module = load_module()
    observed = {}
    command = ["tool", "path with spaces", "semi;colon", "pipe|value"]

    def fake_subprocess_run(args, **kwargs):
        observed["args"] = args
        observed["kwargs"] = kwargs
        return module.subprocess.CompletedProcess(args, 0)

    monkeypatch.setattr(module.subprocess, "run", fake_subprocess_run)

    module.run(command, cwd=tmp_path, env={"OPENPIT_TEST": "1"})

    assert observed["args"] == command
    assert "shell" not in observed["kwargs"]
    assert observed["kwargs"]["cwd"] == tmp_path
    assert observed["kwargs"]["env"] == {"OPENPIT_TEST": "1"}
    assert observed["kwargs"]["check"] is True


def test_run_missing_executable_raises_system_exit(tmp_path) -> None:
    module = load_module()
    missing = "__openpit_missing_executable_for_just_helper_tests__"

    with pytest.raises(SystemExit, match=missing):
        module.run([missing], cwd=tmp_path)


def test_run_shell_missing_executable_raises_system_exit(tmp_path) -> None:
    module = load_module()
    missing = "__openpit_missing_shell_executable_for_just_helper_tests__"

    with pytest.raises(SystemExit, match=missing):
        module.run_shell([missing], cwd=tmp_path, env={})


def test_run_shell_delegates_argv(tmp_path, monkeypatch) -> None:
    module = load_module()
    observed = {}
    command = ["go", "test", "path with spaces", "semi;colon"]

    def fake_run(args, **kwargs):
        observed["args"] = args
        observed["kwargs"] = kwargs

    monkeypatch.setattr(module, "run", fake_run)

    module.run_shell(command, cwd=tmp_path, env={"OPENPIT_TEST": "1"})

    assert observed["args"] == command
    assert observed["kwargs"] == {"cwd": tmp_path, "env": {"OPENPIT_TEST": "1"}}


@pytest.mark.parametrize(
    ("system", "machine", "expected"),
    [
        ("Darwin", "arm64", "node-v22.12.0-darwin-arm64.tar.xz"),
        ("Linux", "x86_64", "node-v22.12.0-linux-x64.tar.xz"),
        ("Windows", "AMD64", "node-v22.12.0-win-x64.zip"),
    ],
)
def test_node_archive_name_uses_supported_platforms(
    monkeypatch, system: str, machine: str, expected: str
) -> None:
    module = load_module()
    monkeypatch.setattr(module.platform, "system", lambda: system)
    monkeypatch.setattr(module.platform, "machine", lambda: machine)

    assert module.node_archive_name("22.12.0") == expected


def test_node_archive_name_rejects_unpinned_version() -> None:
    module = load_module()

    with pytest.raises(SystemExit, match="invalid CI_NODE"):
        module.node_archive_name("22")


def test_ensure_node_skips_download_when_runtime_matches_ci(
    tmp_path, monkeypatch
) -> None:
    module = load_module()
    monkeypatch.setattr(module, "ci_version", lambda name: "22.12.0")
    monkeypatch.setattr(module, "node_runtime_version", lambda path: "22.12.0")
    monkeypatch.setattr(
        module,
        "install_node_runtime",
        lambda path, version: pytest.fail("install should not be called"),
    )

    module.command_ensure_node(module.argparse.Namespace(node_dir=str(tmp_path)))


def test_ensure_node_replaces_outdated_runtime(tmp_path, monkeypatch) -> None:
    module = load_module()
    observed = {}
    monkeypatch.setattr(module, "ci_version", lambda name: "22.12.0")
    monkeypatch.setattr(module, "node_runtime_version", lambda path: "26.4.0")

    def install(path, version) -> None:
        observed["path"] = path
        observed["version"] = version

    monkeypatch.setattr(module, "install_node_runtime", install)

    module.command_ensure_node(module.argparse.Namespace(node_dir=str(tmp_path)))

    assert observed == {"path": tmp_path, "version": "22.12.0"}


def test_golangci_lint_version_accepts_plain_version() -> None:
    module = load_module()

    version = module.golangci_lint_version(
        "golangci-lint has version 2.12.2 built with go1.26.2 "
        "from c0d3ddc9 on 2026-05-06T11:07:58Z\n"
    )

    assert version == "2.12.2"


def test_golangci_lint_version_accepts_prefixed_version() -> None:
    module = load_module()

    version = module.golangci_lint_version(
        "golangci-lint has version v2.12.2 built with go1.26.2\n"
    )

    assert version == "2.12.2"


def test_golangci_lint_version_rejects_unparseable_output() -> None:
    module = load_module()

    assert module.golangci_lint_version("golangci-lint dev build\n") is None


def test_golangci_lint_version_rejects_empty_output() -> None:
    module = load_module()

    assert module.golangci_lint_version("") is None


@pytest.mark.parametrize("suffix", ["-rc.1", "-dev", "+custom"])
def test_golangci_lint_version_rejects_nonrelease_build(suffix) -> None:
    module = load_module()

    assert (
        module.golangci_lint_version(f"golangci-lint has version 2.12.2{suffix}")
        is None
    )


@pytest.fixture
def golangci_lint_check(tmp_path, monkeypatch):
    module = load_module()
    monkeypatch.setattr(module, "ROOT", tmp_path)
    pins = tmp_path / ".github" / "ci-versions.env"
    pins.parent.mkdir()
    pins.write_text("CI_GOLANGCI_LINT=2.12.2\n", encoding="utf-8")
    monkeypatch.setattr(module.shutil, "which", lambda name: "/tools/golangci-lint")

    def version_command(command, *, cwd, capture):
        assert command == ["/tools/golangci-lint", "version"]
        assert cwd != tmp_path
        assert cwd.is_dir()
        assert capture
        return module.subprocess.CompletedProcess(
            command, 0, stdout="golangci-lint has version 2.12.2 built with go1.26.2\n"
        )

    monkeypatch.setattr(module, "run", version_command)
    monkeypatch.setattr(
        module.urllib.request,
        "urlopen",
        lambda *args, **kwargs: pytest.fail(
            "offline version check must not use the network"
        ),
    )
    return module


def test_check_golangci_lint_matches_ci_without_network(golangci_lint_check, capsys):
    module = golangci_lint_check

    module.command_check_golangci_lint(
        module.build_parser().parse_args(["check-golangci-lint"])
    )

    output = capsys.readouterr().out
    assert "pinned: v2.12.2 (.github/ci-versions.env)" in output
    assert "matches CI/CD (/tools/golangci-lint)" in output


@pytest.mark.parametrize(
    "output",
    [
        "golangci-lint has version 2.11.0",
        "golangci-lint has version 2.15.0",
        "golangci-lint has version 2.12.2-rc.1",
        "golangci-lint dev build",
        "",
    ],
)
def test_check_golangci_lint_rejects_drift(golangci_lint_check, monkeypatch, output):
    module = golangci_lint_check
    monkeypatch.setattr(
        module,
        "run",
        lambda *args, **kwargs: module.subprocess.CompletedProcess(
            [], 0, stdout=output
        ),
    )

    with pytest.raises(SystemExit, match="version mismatch") as error:
        module.command_check_golangci_lint(
            module.build_parser().parse_args(["check-golangci-lint"])
        )

    assert "v2.12.2 is required to match CI/CD" in str(error.value)
    assert repr(output) in str(error.value)


def test_check_golangci_lint_rejects_missing_tool(golangci_lint_check, monkeypatch):
    module = golangci_lint_check
    monkeypatch.setattr(module.shutil, "which", lambda name: None)

    with pytest.raises(
        SystemExit, match="v2.12.2 is required; it was not found on PATH"
    ):
        module.command_check_golangci_lint(
            module.build_parser().parse_args(["check-golangci-lint"])
        )


@pytest.mark.parametrize("pin", ["", "latest", "2.12", "2.12.2-rc.1"])
def test_check_golangci_lint_rejects_invalid_pin(golangci_lint_check, monkeypatch, pin):
    module = golangci_lint_check
    monkeypatch.setattr(module, "ci_version", lambda name: pin)

    with pytest.raises(SystemExit, match="invalid CI_GOLANGCI_LINT version pin"):
        module.command_check_golangci_lint(
            module.build_parser().parse_args(["check-golangci-lint"])
        )


@pytest.mark.parametrize(
    ("latest", "message"),
    [
        ("2.15.0", "UPDATE AVAILABLE: pinned v2.12.2, latest stable v2.15.0"),
        ("2.12.2", "latest stable: v2.12.2; pin is current"),
        ("2.9.0", "pinned v2.12.2 is newer than latest stable v2.9.0"),
    ],
)
def test_check_golangci_lint_reports_updates_without_changing_pin(
    golangci_lint_check, monkeypatch, capsys, latest, message
):
    module = golangci_lint_check
    monkeypatch.setattr(module, "latest_golangci_lint_version", lambda: latest)

    module.command_check_golangci_lint(
        module.build_parser().parse_args(["check-golangci-lint", "--check-updates"])
    )

    assert message in capsys.readouterr().out
    assert module.ci_version("CI_GOLANGCI_LINT") == "2.12.2"


def test_latest_golangci_lint_version_reads_stable_release(monkeypatch):
    module = load_module()

    def latest_release(request, *, timeout):
        assert request.full_url == (
            "https://api.github.com/repos/golangci/golangci-lint/releases/latest"
        )
        assert request.get_header("Accept") == "application/vnd.github+json"
        assert timeout == 10
        return io.BytesIO(b'{"tag_name":"v2.15.0","draft":false,"prerelease":false}')

    monkeypatch.setattr(module.urllib.request, "urlopen", latest_release)

    assert module.latest_golangci_lint_version() == "2.15.0"


def test_check_golangci_lint_reports_update_and_drift_together(
    golangci_lint_check, monkeypatch, capsys
):
    module = golangci_lint_check
    monkeypatch.setattr(module, "latest_golangci_lint_version", lambda: "2.15.0")
    monkeypatch.setattr(
        module,
        "run",
        lambda *args, **kwargs: module.subprocess.CompletedProcess(
            [], 0, stdout="golangci-lint has version 2.15.0"
        ),
    )

    with pytest.raises(SystemExit, match="version mismatch"):
        module.command_check_golangci_lint(
            module.build_parser().parse_args(["check-golangci-lint", "--check-updates"])
        )

    assert (
        "UPDATE AVAILABLE: pinned v2.12.2, latest stable v2.15.0"
        in capsys.readouterr().out
    )


@pytest.mark.parametrize(
    "release",
    [
        [],
        {},
        {"tag_name": 215},
        {"tag_name": "v2.15.0-rc.1", "draft": False, "prerelease": True},
        {"tag_name": "v2.15.0", "draft": True, "prerelease": False},
        {"tag_name": "v2.15.0", "draft": False, "prerelease": True},
    ],
)
def test_latest_golangci_lint_version_rejects_invalid_release(monkeypatch, release):
    module = load_module()
    monkeypatch.setattr(
        module.urllib.request,
        "urlopen",
        lambda *args, **kwargs: io.BytesIO(json.dumps(release).encode()),
    )

    with pytest.raises(SystemExit, match="invalid .*golangci-lint release"):
        module.latest_golangci_lint_version()


@pytest.mark.parametrize("payload", [b"not JSON", b"\xff"])
def test_latest_golangci_lint_version_reports_bad_response(monkeypatch, payload):
    module = load_module()
    monkeypatch.setattr(
        module.urllib.request, "urlopen", lambda *args, **kwargs: io.BytesIO(payload)
    )

    with pytest.raises(SystemExit, match="could not check golangci-lint updates"):
        module.latest_golangci_lint_version()


@pytest.mark.parametrize("failure", ["http", "timeout"])
def test_latest_golangci_lint_version_reports_network_failure(monkeypatch, failure):
    module = load_module()

    def unavailable(*args, **kwargs):
        if failure == "timeout":
            raise TimeoutError("request timed out")
        raise module.urllib.error.HTTPError(
            "https://api.github.com", 403, "rate limit", {}, None
        )

    monkeypatch.setattr(module.urllib.request, "urlopen", unavailable)

    with pytest.raises(SystemExit, match="could not check golangci-lint updates"):
        module.latest_golangci_lint_version()


def test_lint_go_checks_version_on_unix_and_windows():
    recipes = (SCRIPT_PATH.parents[1] / "justfile").read_text(encoding="utf-8")
    lint_go = [line for line in recipes.splitlines() if line.startswith("lint-go:")]

    assert len(lint_go) == 2
    assert all(line.split()[1] == "check-golangci-lint" for line in lint_go)


def test_ci_version_missing_file_raises_clear_error(tmp_path, monkeypatch) -> None:
    module = load_module()
    monkeypatch.setattr(module, "ROOT", tmp_path)

    with pytest.raises(SystemExit, match="ci-versions.env not found"):
        module.ci_version("CI_GOLANGCI_LINT")


def test_windows_cgo_compiler_command_filters_mthreads(tmp_path, monkeypatch) -> None:
    module = load_module()
    created_dirs = []

    def fake_mkdtemp(prefix: str) -> str:
        wrapper_dir = tmp_path / f"{prefix}{len(created_dirs)}"
        wrapper_dir.mkdir()
        created_dirs.append(wrapper_dir)
        return str(wrapper_dir)

    monkeypatch.setattr(module.tempfile, "mkdtemp", fake_mkdtemp)

    command = module.windows_cgo_compiler_command(["clang", "-fuse-ld=lld"])

    wrapper = created_dirs[0] / "cc_wrapper.py"
    assert wrapper.is_file()
    assert str(wrapper) in command
    assert "clang" in command
    assert "-fuse-ld=lld" in command

    assert module.windows_cgo_compiler_command(["clang", "-fuse-ld=lld"]) == command
    assert len(created_dirs) == 1

    result = module.subprocess.run(
        [
            sys.executable,
            str(wrapper),
            sys.executable,
            "-c",
            "import sys; print(' '.join(sys.argv[1:]))",
            "-mthreads",
            "-s",
            "kept",
        ],
        check=True,
        stdout=module.subprocess.PIPE,
        text=True,
    )
    assert result.stdout.strip() == "kept"

    module._cleanup_windows_cgo_wrapper_dirs()
    assert not created_dirs[0].exists()


def test_go_env_uses_wrapped_windows_cgo_default(tmp_path, monkeypatch) -> None:
    module = load_module()
    monkeypatch.setattr(module, "is_windows", lambda: True)
    monkeypatch.setattr(
        module, "runtime_library_path", lambda mode: Path("runtime.dll")
    )
    created_dirs = []

    def fake_mkdtemp(prefix: str) -> str:
        wrapper_dir = tmp_path / f"{prefix}{len(created_dirs)}"
        wrapper_dir.mkdir()
        created_dirs.append(wrapper_dir)
        return str(wrapper_dir)

    monkeypatch.setattr(module.tempfile, "mkdtemp", fake_mkdtemp)
    monkeypatch.delenv("CC", raising=False)
    monkeypatch.delenv("CXX", raising=False)
    monkeypatch.delenv("PIT_WINDOWS_CGO_CC", raising=False)
    monkeypatch.delenv("PIT_WINDOWS_CGO_CXX", raising=False)

    env = module.go_env("debug")

    assert env["CGO_ENABLED"] == "1"
    assert env["OPENPIT_RUNTIME_LIBRARY_PATH"] == "runtime.dll"
    assert str(created_dirs[0] / "cc_wrapper.py") in env["CC"]
    assert str(created_dirs[1] / "cc_wrapper.py") in env["CXX"]
    assert "clang" in env["CC"]
    assert "clang++" in env["CXX"]

    second_env = module.go_env("debug")

    assert second_env["CC"] == env["CC"]
    assert second_env["CXX"] == env["CXX"]
    assert len(created_dirs) == 2


def test_go_env_uses_existing_compiler_environment_without_wrappers(
    monkeypatch,
) -> None:
    module = load_module()
    monkeypatch.setattr(module, "is_windows", lambda: True)
    monkeypatch.setattr(
        module, "runtime_library_path", lambda mode: Path("runtime.dll")
    )
    monkeypatch.setenv("CC", "custom-cc")
    monkeypatch.setenv("CXX", "custom-cxx")
    monkeypatch.setattr(
        module.tempfile,
        "mkdtemp",
        lambda **kwargs: pytest.fail("mkdtemp should not be called"),
    )

    env = module.go_env("debug")

    assert env["CC"] == "custom-cc"
    assert env["CXX"] == "custom-cxx"


def test_cargo_command_uses_plain_cargo_when_windows_host_matches(monkeypatch) -> None:
    module = load_module()
    monkeypatch.setattr(module, "is_windows", lambda: True)
    monkeypatch.setattr(
        module, "windows_target_triple", lambda: "x86_64-pc-windows-msvc"
    )
    monkeypatch.setattr(
        module, "rust_host_triple", lambda prefix=(): "x86_64-pc-windows-msvc"
    )

    assert module.cargo_command() == ["cargo"]


def test_cargo_command_uses_rustup_when_path_rustc_is_wrong_host(monkeypatch) -> None:
    module = load_module()
    target = "x86_64-pc-windows-msvc"

    def rust_host(prefix=()):
        if prefix == ["rustup", "run", f"stable-{target}"]:
            return target
        return "i686-pc-windows-msvc"

    monkeypatch.setattr(module, "is_windows", lambda: True)
    monkeypatch.setattr(module, "windows_target_triple", lambda: target)
    monkeypatch.setattr(module, "rust_host_triple", rust_host)
    monkeypatch.setattr(module, "rustup_toolchain_installed", lambda toolchain: True)

    assert module.cargo_command() == ["rustup", "run", f"stable-{target}", "cargo"]


def test_configure_windows_rust_env_sets_rustup_proxy_path(
    tmp_path, monkeypatch
) -> None:
    module = load_module()
    target = "x86_64-pc-windows-msvc"
    rustup = tmp_path / "rustup.exe"
    rustup.write_text("", encoding="utf-8")
    env = {"Path": "existing"}

    monkeypatch.setattr(module, "is_windows", lambda: True)
    monkeypatch.setattr(module, "windows_target_triple", lambda: target)
    monkeypatch.setattr(module.shutil, "which", lambda name: str(rustup))

    configured = module.configure_windows_rust_env(
        env, ["rustup", "run", f"stable-{target}", "cargo"]
    )

    assert configured is True
    assert env["Path"].startswith(str(tmp_path))
    assert env["RUSTUP_TOOLCHAIN"] == f"stable-{target}"
    assert Path(env["CARGO_TARGET_DIR"]).parts[-2:] == ("target", f"rustup-{target}")


def test_configure_windows_temp_env_uses_workspace_tmp(tmp_path, monkeypatch) -> None:
    module = load_module()
    env = {}
    monkeypatch.setattr(module, "is_windows", lambda: True)
    monkeypatch.setattr(module, "ROOT", tmp_path)

    module.configure_windows_temp_env(env)

    assert env["TEMP"] == str(tmp_path / ".tmp" / "subprocess-temp")
    assert env["TMP"] == env["TEMP"]
    assert Path(env["TEMP"]).is_dir()


def test_configure_windows_msvc_linker_env_uses_vc_tools_dir(
    tmp_path, monkeypatch
) -> None:
    module = load_module()
    linker = tmp_path / "VC" / "bin" / "Hostx64" / "x64" / "link.exe"
    linker.parent.mkdir(parents=True)
    linker.write_text("", encoding="utf-8")
    env = {"vctoolsinstalldir": str(tmp_path / "VC")}

    monkeypatch.setattr(module, "is_windows", lambda: True)
    monkeypatch.setattr(module, "host_arch", lambda: "amd64")
    monkeypatch.setattr(
        module, "windows_target_triple", lambda: "x86_64-pc-windows-msvc"
    )

    module.configure_windows_msvc_linker_env(env)

    linker_var = "CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER"
    assert env[linker_var] == str(linker)


def test_configure_windows_msvc_linker_env_preserves_existing(monkeypatch) -> None:
    module = load_module()
    linker_var = "CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER"
    env = {linker_var: r"C:\Custom\link.exe"}

    monkeypatch.setattr(module, "is_windows", lambda: True)
    monkeypatch.setattr(
        module, "windows_target_triple", lambda: "x86_64-pc-windows-msvc"
    )

    module.configure_windows_msvc_linker_env(env)

    assert env[linker_var] == r"C:\Custom\link.exe"


def test_configure_windows_msvc_linker_env_rejects_git_linker(monkeypatch) -> None:
    module = load_module()

    monkeypatch.setattr(module, "is_windows", lambda: True)
    monkeypatch.setattr(
        module, "windows_target_triple", lambda: "x86_64-pc-windows-msvc"
    )
    monkeypatch.setattr(module, "msvc_linker_candidates", lambda env, target: [])
    monkeypatch.setattr(
        module.shutil,
        "which",
        lambda name, **_: (
            r"C:\Program Files\Git\usr\bin\link.exe" if name == "link" else None
        ),
    )

    with pytest.raises(SystemExit, match="Git for Windows link.exe"):
        module.configure_windows_msvc_linker_env({})


def test_ensure_windows_runtime_import_library_generates_missing_implib(
    tmp_path, monkeypatch
) -> None:
    module = load_module()
    dll = tmp_path / "openpit_ffi.dll"
    dll.write_bytes(b"dll")
    readobj = tmp_path / "llvm-readobj.exe"
    lib_tool = tmp_path / "llvm-lib.exe"
    readobj.write_text("", encoding="utf-8")
    lib_tool.write_text("", encoding="utf-8")
    observed_definition = ""

    monkeypatch.setattr(module, "runtime_library_path", lambda: dll)
    monkeypatch.setattr(
        module, "windows_target_triple", lambda: "x86_64-pc-windows-msvc"
    )

    def which(name: str) -> str | None:
        if name == "llvm-readobj":
            return str(readobj)
        if name == "llvm-lib":
            return str(lib_tool)
        return None

    def fake_run(args, **kwargs):
        nonlocal observed_definition
        if args[0] == str(readobj):
            return module.subprocess.CompletedProcess(
                args,
                0,
                stdout=(
                    "Export {\n"
                    "  Name: openpit_create_engine_builder\n"
                    "}\n"
                    "Export {\n"
                    "  Name: openpit_destroy_engine\n"
                    "}\n"
                ),
            )
        if args[0] == str(lib_tool):
            definition = next(
                arg.removeprefix("/def:") for arg in args if arg.startswith("/def:")
            )
            output = next(
                arg.removeprefix("/out:") for arg in args if arg.startswith("/out:")
            )
            observed_definition = Path(definition).read_text(encoding="utf-8")
            Path(output).write_bytes(b"lib")
            return module.subprocess.CompletedProcess(args, 0)
        raise AssertionError(f"unexpected command: {args}")

    monkeypatch.setattr(module.shutil, "which", which)
    monkeypatch.setattr(module, "run", fake_run)

    implib = module.ensure_windows_runtime_import_library()

    assert implib == Path(str(dll) + ".lib")
    assert implib.is_file()
    assert "LIBRARY openpit_ffi.dll" in observed_definition
    assert "openpit_create_engine_builder" in observed_definition
    assert "openpit_destroy_engine" in observed_definition


def test_ensure_windows_runtime_import_library_regenerates_stale_implib(
    tmp_path, monkeypatch
) -> None:
    module = load_module()
    dll = tmp_path / "openpit_ffi.dll"
    implib = tmp_path / "openpit_ffi.dll.lib"
    dll.write_bytes(b"dll")
    implib.write_bytes(b"old")
    now_ns = time.time_ns()
    os.utime(implib, ns=(now_ns - 2_000_000_000, now_ns - 2_000_000_000))
    os.utime(dll, ns=(now_ns, now_ns))
    calls = 0

    monkeypatch.setattr(module, "runtime_library_path", lambda: dll)

    def fake_generate(library, output):
        nonlocal calls
        calls += 1
        assert library == dll
        assert output == implib
        output.write_bytes(b"new")

    monkeypatch.setattr(module, "generate_windows_import_library", fake_generate)

    assert module.ensure_windows_runtime_import_library() == implib
    assert calls == 1


# Every FFI build replaces the native runtime under target/<profile>, and every
# embed copy replaces the one under bindings/go. The checks below read the
# recipe graph just reports and fail when a gate could do either while a
# concurrent branch links, loads or embeds that file.
#
# Known limits: a script must keep its mode in a variable named `profile`; a
# build is `cargo build` or the build-ffi helper, not another script or a shell
# function; a package named by a variable or a glob is not resolved; a nested
# just with options before its recipe is not followed; a consumer names the
# runtime by its file, $lib, lib= or OPENPIT_RUNTIME_*=; the runtime reaches the
# embed tree through cp, not a redirection; a background command is reported
# only in a recipe that reaches a runtime build or an embed copy, and a bitwise
# & counts as one there; backticks and strings that span lines are read as plain
# text.
GO_CONSUMERS = ("_go-in", "_go-examples")
RUNTIME_CONSUMERS = ("_build-cpp", "_build-examples-cpp", *GO_CONSUMERS)
# A word keeps its quoted parts and $(...) whole. A quote left open on the line
# is a plain character: it starts a string that spans lines, or it is an
# apostrophe under cmd.exe. shlex rejects both.
SHELL_TOKEN = re.compile(
    r"""(?P<comment>(?<![^\s;&|()])\#.*)|(?P<redirection>\d*[<>]+[&|]?|&>+)"""
    r"""|(?P<separator>[;&|()]+)"""
    r"""|(?:"(?:\\.|[^"\\])*"|'[^']*'|\$\([^()]*\)|\\.|[^\s;&|()<>])+"""
)
BACKGROUND = re.compile(r"(?<![;&|])&(?!&)")
WORD_PART = re.compile(r""""((?:\\.|[^"\\])*)"|'([^']*)'|\\(.)|(\$\([^()]*\))""")
ESCAPED = re.compile(r"\\\$\([^()]*\)|\\.")
COMMAND_PREFIX = re.compile(r"[!{]|do|else|if|then|time|until|while|\w+=.*")
EMBED_WRITE = re.compile(
    r"(?<![\w-])go-embed-runtime\b|\bcp\b.*bindings/go/internal/runtime"
)
# The runtime a recipe names: the path of the library, the path it gives the
# loader or the linker, or the mode it gives the helper.
RUNTIME_SOURCE = re.compile(
    r"(?:\btarget/(?=[^/\s]+/\S*(?:\$\{?lib\b|openpit_ffi\b))"
    r"|(?:\b\w*lib|OPENPIT_RUNTIME_\w+)=\S*\btarget/"
    r"|(?<![\w-])(?:go-embed-runtime|go-in|go-examples|build-cpp \w+) )([^/\s]+)"
)
GO = r"go (?:--?C[ =]\S+ )?"  # Go takes -C <dir> before the subcommand.
GO_COMMAND = re.compile(
    rf"(?<![\w./-])(?:{GO}(?:build|generate|list|run|test|tool|vet)"
    r"|golangci-lint|go-in|go-examples)\b|\{\{args\}\}"
)
GO_RUNTIME_LOAD = re.compile(
    rf"(?<![\w./-]){GO}(?:run|test)\b"
    rf"|(?<![\w-])(?:go-in|go-examples)\b(?!.*(?:{GO}vet|golangci-lint))"
)
RUNTIME_LOAD = re.compile(
    r"(?<![\w./-])(?:ctest|run-cpp)\b|\./examples/cpp/build-|" + GO_RUNTIME_LOAD.pattern
)
LOADED_PROFILE = re.compile(
    r"(?:\bbuild-|\b(?:go-in|go-examples|run-cpp) |\bprofile=\")"
    r"(debug\b|release\b|\{\{mode\}\})"
)

Call = tuple[str, tuple[str, ...]]


class Step(NamedTuple):
    """A recipe with its parameters bound."""

    name: str
    priors: list[Call]
    subsequents: list[Call]
    body: list[str]
    commands: list[list[str]]
    nested: list[Call]

    @property
    def command_lines(self) -> list[str]:
        return [" ".join(words) for words in self.commands]


class RecipeGraph:
    def __init__(self, justfile: Path) -> None:
        just = shutil.which("just")
        if just is None:
            pytest.fail("just is not on PATH; the recipe graph is read through it")
        dump = subprocess.run(
            [just, "--justfile", str(justfile), "--dump", "--dump-format", "json"],
            capture_output=True,
            encoding="utf-8",
        )
        assert dump.returncode == 0, dump.stderr
        self.recipes = json.loads(dump.stdout)["recipes"]

    def step(self, name: str, arguments: tuple[str, ...]) -> Step:
        recipe = self.recipes[name]
        values, rest = {}, list(arguments)
        for parameter in recipe["parameters"]:
            if parameter["kind"] != "singular":
                values[parameter["name"]] = " ".join(rest)
            else:
                value = rest.pop(0) if rest else parameter["default"]
                values[parameter["name"]] = value

        def text(expression) -> str:
            if isinstance(expression, str):
                return expression
            kind, *operands = expression
            if kind == "variable" and operands[0] in values:
                return values[operands[0]]
            return "{{" + " ".join(map(str, operands)) + "}}"

        calls = [
            (call["recipe"], tuple(map(text, call["arguments"])))
            for call in recipe["dependencies"]
        ]
        lines = [
            "".join(part if isinstance(part, str) else text(part[0]) for part in line)
            for line in recipe["body"]
        ]
        body = "\n".join(lines).replace("\\\n", " ").split("\n")
        commands = [words for line in body for words in shell_commands(line)]
        return Step(
            name,
            calls[: recipe["priors"]],
            calls[recipe["priors"] :],
            body,
            commands,
            [call for words in commands for call in self.nested(words)],
        )

    def nested(self, command: list[str]) -> Iterator[Call]:
        """The recipes a just command runs: each takes a word per parameter, a
        variadic one the rest, and the next word names another recipe. A word
        that names none comes out as a call too."""
        program, *words = command
        if program != "just" or (words and words[0].startswith("-")):
            return
        while words:
            name, *words = words
            parameters = self.recipes.get(name, {"parameters": []})["parameters"]
            variadic = any(p["kind"] != "singular" for p in parameters)
            count = len(words) if variadic else len(parameters)
            yield name, tuple(words[:count])
            words = words[count:]

    def symbolic_call(self, name: str) -> Call:
        """The call that leaves every parameter as {{parameter}}."""
        parameters = self.recipes[name]["parameters"]
        return name, tuple(f"{{{{{p['name']}}}}}" for p in parameters)

    def symbolic(self, name: str) -> Step:
        return self.step(*self.symbolic_call(name))

    def closure(self, call: Call, *, priors_only: bool = False) -> dict[Call, Step]:
        steps, pending = {}, [call]
        while pending:
            call = pending.pop()
            # recipe_violations reports a nested call of no recipe.
            if call not in steps and call[0] in self.recipes:
                step = steps[call] = self.step(*call)
                pending += step.priors
                if not priors_only:
                    pending += step.subsequents + step.nested
        return steps


def shell_commands(line: str) -> Iterator[list[str]]:
    """The unquoted words of each command in the line, without redirections and
    the keywords and assignments before it. Commands in $(...) and `sh -c`
    strings come out too, and a printed message does not. An `&` that runs a
    command in the background comes out as a command of its own."""
    words: list[str] = []
    is_target = False
    for token in SHELL_TOKEN.finditer(line.lstrip(" \t@-") + "\n;"):
        kind = token.lastgroup
        if kind == "separator":
            if words and words[0] not in ("echo", "printf"):
                yield words
            words = []
            if BACKGROUND.search(token[0]):
                yield ["&"]
        elif kind is None:
            word = WORD_PART.sub(lambda part: "".join(part.groups("")), token[0])
            # A $(...) in single quotes or after a backslash is plain text.
            live = WORD_PART.sub(
                lambda part: ESCAPED.sub("", part[1] or "") + (part[4] or ""), token[0]
            )
            scripts = re.findall(r"\$\((.*)\)", live)
            if words and words[-1] in ("-c", "/c"):
                scripts.append(word)
            for script in scripts:
                yield from shell_commands(script)
            if not is_target and (words or not COMMAND_PREFIX.fullmatch(word)):
                words.append(word)
        is_target = kind == "redirection"


def builds_runtime(command: str) -> bool:
    if re.search(r"(?<![\w-])build-ffi\b", command):
        return True
    build = re.search(r"(?<!\S)cargo build(?!\S)(.*)", command)
    if build is None:
        return False
    packages = re.findall(r"(?<!\S)(?:-p|--package)[ =]?(\S+)", build[1])
    excluded = re.findall(r"(?<!\S)--exclude[ =](\S+)", build[1])
    everything = not packages or "--workspace" in build[1]
    return "openpit-ffi" in packages or (everything and "openpit-ffi" not in excluded)


def rebuilds(steps: Iterable[Step]) -> bool:
    return any(builds_runtime(line) for step in steps for line in step.command_lines)


def writes_runtime(steps: dict[Call, Step]) -> bool:
    """Whether the steps build the runtime or copy it into the embed tree."""
    return rebuilds(steps.values()) or any(
        name == "_go-embed-runtime" for name, _ in steps
    )


def runtime_modes(step: Step) -> set[str]:
    """The modes whose runtime the recipe names."""
    body = "\n".join(step.body)
    profile = re.search(r'\bprofile="([^"]*)"', body)
    if profile:
        body = re.sub(r"\$(?:profile\b|\{profile\})", lambda _: profile[1], body)
    return set(RUNTIME_SOURCE.findall(body))


def go_order_violations(graph: RecipeGraph, name: str) -> Iterator[str]:
    """What the recipe breaks in the order build, embed copy, Go command."""
    step = graph.symbolic(name)
    built = graph.closure(graph.symbolic_call(name), priors_only=True)
    copied, ran_go = None, False
    for words in step.commands:
        command = " ".join(words)
        for called, arguments in graph.nested(words):
            if called == "_go-embed-runtime":
                copied = arguments
                if ("_build-ffi", copied) not in built:
                    yield f"{name} copies a runtime no prior _build-ffi built"
                if ran_go:
                    yield f"{name} copies the runtime after a Go command"
        if words[0] != "just" and (
            GO_RUNTIME_LOAD.search(command)
            or (name in GO_CONSUMERS and "{{args}}" in words)
        ):
            loaded = LOADED_PROFILE.search("\n".join([command, *step.body]))
            mode = loaded[1] if loaded else "unknown"
            if ("_build-ffi", (mode,)) not in built:
                yield f"{name} runs Go on the {mode} runtime with no prior build"
            if copied != (mode,):
                yield f"{name} runs Go on the {mode} runtime without copying it first"
        ran_go = ran_go or GO_COMMAND.search(command) is not None


def recipe_violations(
    graph: RecipeGraph, tests: dict[str, tuple[str, str]]
) -> Iterator[str]:
    """What each recipe breaks on its own, wherever it is reached from."""
    for name in RUNTIME_CONSUMERS:
        step = graph.symbolic(name)
        if ("_build-ffi", ("{{mode}}",)) not in step.priors:
            yield f"{name} has no prior _build-ffi of its mode"
        if runtime_modes(step) != {"{{mode}}"}:
            yield f"{name} does not use the runtime of its mode"
    for name in GO_CONSUMERS:
        if ("_go-embed-runtime", ("{{mode}}",)) not in graph.symbolic(name).nested:
            yield f"{name} does not copy the runtime of its mode"
    for name, (mode, command) in tests.items():
        if graph.symbolic(name).priors != [
            ("_go-in", (mode, "bindings/go", command)),
            ("_go-examples", (mode, command)),
        ]:
            yield f"{name} does not run `{command}` on the {mode} runtime"
    if rebuilds(graph.closure(("_go-embed-runtime", ("debug",))).values()):
        yield "_go-embed-runtime builds the runtime"
    if runtime_modes(graph.symbolic("_go-embed-runtime")) != {"{{mode}}"}:
        yield "_go-embed-runtime does not copy the runtime of its mode"

    for name in graph.recipes:
        yield from go_order_violations(graph, name)
        step = graph.symbolic(name)
        dependencies = step.priors + step.subsequents
        if any(called == "_go-embed-runtime" for called, _ in dependencies):
            yield f"{name} takes _go-embed-runtime as a dependency"
        if name != "_go-embed-runtime" and any(
            map(EMBED_WRITE.search, step.command_lines)
        ):
            yield f"{name} writes the embed tree itself"
        for called, _ in step.nested:
            if called not in graph.recipes:
                yield f"{name} runs just {called}, which is not a recipe"
        for call in step.subsequents:
            if rebuilds(graph.closure(call).values()):
                yield f"{name} rebuilds the runtime through &&"
        public_cpp = re.fullmatch(r"[a-z].*cpp.*-(debug|release)", name)
        if public_cpp:
            literals = {a for _, arguments in dependencies for a in arguments}
            if literals & {"debug", "release"} - {public_cpp[1]}:
                yield f"{name} names the other profile"


def parallel_violations(graph: RecipeGraph, name: str) -> Iterator[str]:
    """What the parallel recipe `name` breaks in the steps it reaches."""
    for call, step in graph.closure((name, ())).items():
        if step.name != "_build-ffi" and rebuilds([step]):
            yield f"{step.name} builds the runtime in its body"
        for nested in step.nested:
            if step.name in GO_CONSUMERS and nested[0] == "_go-embed-runtime":
                continue
            if writes_runtime(graph.closure(nested)):
                yield f"{step.name} writes the runtime through just {nested[0]}"
        built = graph.closure(call, priors_only=True)
        for line in filter(RUNTIME_LOAD.search, step.command_lines):
            loaded = LOADED_PROFILE.search("\n".join([line, *step.body]))
            profile = loaded[1] if loaded else "unknown"
            if ("_build-ffi", (profile,)) not in built:
                yield f"{step.name} loads the {profile} runtime with no prior build"

    branches = {
        call: graph.closure(call).values() for call in graph.step(name, ()).priors
    }
    for writer, steps in branches.items():
        if not any(step.name == "_go-embed-runtime" for step in steps):
            continue
        for reader, others in branches.items():
            lines = (line for step in others for line in step.command_lines)
            if reader != writer and any(map(GO_COMMAND.search, lines)):
                yield f"{reader[0]} runs Go while {writer[0]} copies the runtime"


def background_violations(graph: RecipeGraph) -> Iterator[str]:
    """Recipes that may still write or read the runtime after they moved on."""
    for name in graph.recipes:
        if ["&"] in graph.symbolic(name).commands and writes_runtime(
            graph.closure(graph.symbolic_call(name))
        ):
            yield f"{name} runs a command in the background"


def runtime_order_violations(justfile_text: str, tmp_path: Path) -> set[str]:
    """Check the recipes of both platforms; just reports only its own."""
    host, other = ("windows", "unix") if os.name == "nt" else ("unix", "windows")
    names = {host: other, other: host}
    swapped = re.sub(
        r"^\[(unix|windows)\]$",
        lambda attribute: f"[{names[attribute[1]]}]",
        justfile_text,
        flags=re.MULTILINE,
    )
    violations = set()
    for platform, text in ((host, justfile_text), (other, swapped)):
        path = tmp_path / f"{platform}.just"
        path.write_text(text, encoding="utf-8")
        graph = RecipeGraph(path)
        tests = {
            "test-go-debug": ("debug", "go test ./..."),
            "test-go-release": ("release", "go test ./..."),
        }
        if platform == "unix":  # Windows has no Go race run.
            tests["test-go-race"] = ("debug", "go test -race ./...")
            # cmd.exe runs `a & b` one after the other.
            violations |= {f"{platform}: {v}" for v in background_violations(graph)}
        violations |= {f"{platform}: {v}" for v in recipe_violations(graph, tests)}
        for name, recipe in graph.recipes.items():
            if "parallel" in recipe["attributes"]:
                violations |= {
                    f"{platform}: {name}: {v}" for v in parallel_violations(graph, name)
                }
    return violations


def edited_justfile(edits: dict[str, str]) -> str:
    text = (SCRIPT_PATH.parents[1] / "justfile").read_text(encoding="utf-8")
    for old, new in edits.items():
        assert text.count(old) == 1, old
        text = text.replace(old, new)
    return text


def probed_justfile(command: str) -> str:
    """The justfile with the command in a branch parallel to a Go run."""
    return edited_justfile({}) + (
        '\n[parallel]\n_probe-gate: _probe (_go-in "debug" "bindings/go" "go vet .")\n'
        f'\n_probe: (_build-ffi "debug")\n    {command}\n'
    )


def test_no_gate_replaces_the_runtime_under_a_concurrent_reader(tmp_path) -> None:
    assert runtime_order_violations(edited_justfile({}), tmp_path) == set()


HELPER = "    {{ python_path }} {{ just_helper }} "
WINDOWS_TABLE_COPY = "    just _go-embed-runtime release\n"
WINDOWS_TABLE_RUN = (
    f'{HELPER}go-in release "examples/go/spot_table" go run . '
    '-table "%CD%\\{{ test_file }}"\n'
)


@pytest.mark.parametrize(
    ("edits", "violation"),
    [
        pytest.param(
            {
                "_go-in mode dir +args: (_build-ffi mode)\n": (
                    "_go-in mode dir +args: (_build-ffi mode) "
                    "(_go-embed-runtime mode)\n"
                )
            },
            "unix: _go-in takes _go-embed-runtime as a dependency",
            id="embed-copy-as-dependency",
        ),
        pytest.param(
            {
                f"_build-cpp mode: (_build-ffi mode)\n{HELPER}": (
                    f'_build-cpp mode: (_build-ffi "debug")\n{HELPER}'
                )
            },
            "windows: _build-cpp has no prior _build-ffi of its mode",
            id="fixed-profile",
        ),
        pytest.param(
            {
                'test-go-release: (_go-in "release"': (
                    'test-go-release: (_go-in "debug"'
                )
            },
            "unix: test-go-release does not run `go test ./...` on the release runtime",
            id="release-tests-on-debug",
        ),
        pytest.param(
            {
                'OPENPIT_RUNTIME_LIBRARY_PATH="$lib" {{ args }} )\n': (
                    'OPENPIT_RUNTIME_LIBRARY_PATH="$lib" {{ args }} )\n'
                    "    just _go-embed-runtime {{ mode }}\n"
                )
            },
            "unix: _go-in copies the runtime after a Go command",
            id="late-embed-copy",
        ),
        pytest.param(
            {
                "_go-examples mode +args: (_build-ffi mode) _ensure-python-env": (
                    "_go-examples mode +args: _ensure-python-env"
                )
            },
            "windows: _go-examples has no prior _build-ffi of its mode",
            id="missing-windows-dependency",
        ),
        pytest.param(
            {
                'build-cpp-debug: (_build-cpp "debug")': (
                    'build-cpp-debug: (_build-cpp "debug") && (_build-ffi "debug")'
                )
            },
            "unix: build-cpp-debug rebuilds the runtime through &&",
            id="subsequent-rebuild",
        ),
        pytest.param(
            {
                f"_build-cpp mode: (_build-ffi mode)\n{HELPER}": (
                    "_build-cpp mode: (_build-ffi mode)\n"
                    f"    just _build-ffi {{{{ mode }}}}\n{HELPER}"
                )
            },
            "windows: test-all-debug: _build-cpp writes the runtime through just "
            "_build-ffi",
            id="nested-rebuild",
        ),
        pytest.param(
            {"\ntest-all-debug: ": "\ntest-all-debug: build-debug "},
            "unix: test-all-debug: build-debug builds the runtime in its body",
            id="workspace-build",
        ),
        pytest.param(
            {
                "test-examples-cpp-debug test-js-debug\n": (
                    "test-examples-cpp-debug test-js-debug\n    cargo build --locked\n"
                )
            },
            "unix: test-all-debug: test-all-debug builds the runtime in its body",
            id="default-package-build",
        ),
        pytest.param(
            {
                "[parallel]\ntest-all-debug: ": (
                    "vet-go:\n    cd bindings/go && go vet ./...\n\n"
                    "[parallel]\ntest-all-debug: vet-go "
                )
            },
            "unix: test-all-debug: vet-go runs Go while test-go-debug-suite copies "
            "the runtime",
            id="second-go-branch",
        ),
        pytest.param(
            {
                "    just _go-in {{ mode }} bindings/go {{ args }}": (
                    f"{HELPER}go-in {{{{ mode }}}} bindings/go {{{{ args }}}}"
                ),
                "test-go-debug-suite: test-go-debug test-go-race": (
                    'test-go-debug-suite: (_go "debug" "go test ./...")'
                ),
            },
            "windows: test-all-debug: _go loads the debug runtime with no prior build",
            id="windows-go-without-build",
        ),
        pytest.param(
            {
                'test-go-release: (_go-in "release" "bindings/go" "go test ./...") '
                '(_go-examples "release" "go test ./...")\n': (
                    f"test-go-release:\n{HELPER}go-in release bindings/go "
                    "go test ./...\n"
                )
            },
            "windows: test-all-release: test-go-release loads the release runtime "
            "with no prior build",
            id="windows-go-release-without-build",
        ),
        pytest.param(
            {
                f"{HELPER}check-gofmt examples/go\n": (
                    f"{HELPER}check-gofmt examples/go\n{HELPER}go-embed-runtime debug\n"
                )
            },
            "windows: lint-go writes the embed tree itself",
            id="embed-copy-in-lint",
        ),
        pytest.param(
            {
                'build-cpp-release: (_build-cpp "release")': (
                    'build-cpp-release: (_build-cpp "debug")'
                )
            },
            "unix: build-cpp-release names the other profile",
            id="release-build-on-debug",
        ),
        pytest.param(
            {WINDOWS_TABLE_COPY + WINDOWS_TABLE_RUN: WINDOWS_TABLE_RUN},
            "windows: run-examples-go-table-release runs Go on the release runtime "
            "without copying it first",
            id="windows-table-without-embed-copy",
        ),
        pytest.param(
            {
                'spot/coverage.md": (_build-ffi "debug")\n': 'spot/coverage.md":\n',
            },
            "windows: run-examples-go-table-debug runs Go on the debug runtime with "
            "no prior build",
            id="windows-table-without-build",
        ),
        pytest.param(
            {
                f"{HELPER}go-embed-runtime {{{{ mode }}}}\n": (
                    f"{HELPER}go-embed-runtime debug\n"
                )
            },
            "windows: _go-embed-runtime does not copy the runtime of its mode",
            id="windows-embed-copy-of-a-fixed-profile",
        ),
        pytest.param(
            {'cp "target/${profile}/$lib"': 'cp "target/debug/$lib"'},
            "unix: _go-embed-runtime does not copy the runtime of its mode",
            id="unix-embed-copy-of-a-fixed-profile",
        ),
        pytest.param(
            {
                '"bindings/go/internal/runtime/$plat/$lib"\n': (
                    '"bindings/go/internal/runtime/$plat/$lib" &\n'
                )
            },
            "unix: _go-embed-runtime runs a command in the background",
            id="embed-copy-in-the-background",
        ),
        pytest.param(
            {
                'OPENPIT_RUNTIME_LIBRARY_PATH="$lib" {{ args }}': (
                    'OPENPIT_RUNTIME_LIBRARY_PATH="$(pwd)/target/debug/$lib" {{ args }}'
                )
            },
            "unix: _go-in does not use the runtime of its mode",
            id="unix-go-on-a-fixed-profile",
        ),
        pytest.param(
            {
                'OPENPIT_RUNTIME_LIBRARY_PATH="$lib" {{ args }}': (
                    'OPENPIT_RUNTIME_LIBRARY_PATH="target/debug/$name" {{ args }}'
                )
            },
            "unix: _go-in does not use the runtime of its mode",
            id="unix-go-on-a-fixed-profile-by-another-name",
        ),
        pytest.param(
            {
                '-DOPENPIT_RUNTIME_LIBRARY="$lib" -DCMAKE_BUILD_TYPE="$config")\n'
                '    if [[ -n "${OPENPIT_PACKAGE_VERSION': (
                    '-DOPENPIT_RUNTIME_LIBRARY="target/debug/$lib")\n'
                    '    if [[ -n "${OPENPIT_PACKAGE_VERSION'
                )
            },
            "unix: _build-cpp does not use the runtime of its mode",
            id="unix-cpp-on-a-fixed-profile",
        ),
        pytest.param(
            {"build-cpp examples {{ mode }}": "build-cpp examples debug"},
            "windows: _build-examples-cpp does not use the runtime of its mode",
            id="windows-cpp-on-a-fixed-profile",
        ),
    ],
)
def test_runtime_order_check_rejects(edits, violation, tmp_path) -> None:
    assert violation in runtime_order_violations(edited_justfile(edits), tmp_path)


@pytest.mark.parametrize(
    ("command", "violation"),
    [
        *(
            pytest.param(
                command,
                "unix: _probe-gate: _probe builds the runtime in its body",
                id=name,
            )
            for name, command in {
                "quoted-package": 'cargo build -p "openpit-ffi" --locked',
                "quoted-package-option": "cargo build --package='openpit-ffi' --locked",
                "second-build-on-the-line": (
                    "cargo build -p openpit --locked && cargo build --locked"
                ),
                "build-in-a-substitution": 'log="$(cargo build --locked 2>&1)"',
                "build-in-a-shell-string": 'bash -c "cargo build --locked"',
            }.items()
        ),
        pytest.param(
            "just test-c-examples _build-ffi debug",
            "unix: _probe-gate: _probe writes the runtime through just _build-ffi",
            id="second-recipe-of-a-nested-just",
        ),
        pytest.param(
            "just test-c-examples debug",
            "unix: _probe runs just debug, which is not a recipe",
            id="argument-of-a-recipe-without-parameters",
        ),
        *(
            pytest.param(
                command, "unix: _probe runs a command in the background", id=name
            )
            for name, command in {
                "background-copy": "just _go-embed-runtime debug &",
                "background-group": "( just _go-embed-runtime debug ) & wait",
                "redirected-background": "just _go-embed-runtime debug >log 2>&1 &",
            }.items()
        ),
        pytest.param(
            "go -C bindings/go vet -all ./...",
            "unix: _probe-gate: _probe runs Go while _go-in copies the runtime",
            id="go-vet-in-a-directory",
        ),
        pytest.param(
            "go -C=bindings/go test ./...",
            "unix: _probe-gate: _probe loads the unknown runtime with no prior build",
            id="go-test-in-a-directory",
        ),
    ],
)
def test_runtime_order_check_rejects_command(command, violation, tmp_path) -> None:
    assert violation in runtime_order_violations(probed_justfile(command), tmp_path)


@pytest.mark.parametrize(
    "edits",
    [
        pytest.param(
            {
                "debug examples/go/spot_table go run . -table "
                "$(pwd)/{{ test_file }}\n": (
                    "debug examples/go/spot_table go run . -table "
                    '"$(pwd)/{{ test_file }}"\n'
                )
            },
            id="quoted-substitution",
        ),
        pytest.param(
            {"@echo Skipping Go race tests on": "@echo Can't run go test -race on"},
            id="windows-apostrophe",
        ),
        pytest.param(
            {
                '"bindings/cpp/build-${profile}" --config "$config"\n': (
                    '"bindings/cpp/build-${profile}" --config "$config" '
                    "> target/cpp.log\n    mkdir -p target/logs\n"
                )
            },
            id="unrelated-target-paths-in-a-consumer",
        ),
    ],
)
def test_runtime_order_check_accepts(edits, tmp_path) -> None:
    assert runtime_order_violations(edited_justfile(edits), tmp_path) == set()


@pytest.mark.parametrize(
    "command",
    [
        pytest.param(command, id=name)
        for name, command in {
            "quoted-other-package": 'cargo build -p "openpit" --locked',
            "wrapped-other-package": "cargo build \\\n      -p openpit --locked",
            "excluded-package": "cargo build --workspace --exclude openpit-ffi",
            "message": 'echo "the runtime isn\'t built: run cargo build"',
            "comment": "# This isn't a cargo build.",
            "duplicated-output": "just test-c-examples 2>&1",
            "discarded-output": "just test-c-examples &>/dev/null",
            "output-in-a-file": "just test-c-examples > target/c-examples.log",
            "command-after-a-command": "just test-c-examples && just fmt-rust",
            "two-recipes-of-a-nested-just": "just test-c-examples fmt-check-cpp",
            "substitution-in-single-quotes": "echo '$(cargo build)'",
            "escaped-substitution": 'echo "\\$(cargo build)"',
        }.items()
    ],
)
def test_runtime_order_check_accepts_command(command, tmp_path) -> None:
    assert runtime_order_violations(probed_justfile(command), tmp_path) == set()
