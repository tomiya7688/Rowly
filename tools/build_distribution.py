#!/usr/bin/env python3
import argparse
import hashlib
import importlib.metadata as metadata
import json
import platform
import shutil
import subprocess
import sys
import sysconfig
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
EXPECTED_PYTHON = (3, 12, 10)
BRIDGE_NAME = (
    "rowly-excel-bridge.exe" if sys.platform == "win32" else "rowly-excel-bridge"
)
ROWLY_NAME = "rowly.exe" if sys.platform == "win32" else "rowly"


# {
#   責務: [run: package build用subprocessをrepository rootで実行し、失敗時に停止する。]
#   引数: [*args: 実行するprogramとargument。]
#   戻り値: [None: command成功時は値を返さない。]
#   副作用: [外部commandを起動する。]
#   エラー: [command失敗時はsubprocess.CalledProcessErrorを送出する。]
# }
def run(*args: str) -> None:
    subprocess.run(args, cwd=ROOT, check=True)


# {
#   責務: [copy_distribution_licenses: Python・Excel backend依存物の取得可能なlicense fileを配布先へコピーする。]
#   引数: [output: license subdirectoryを作成する配布root。]
#   戻り値: [list[str]: output/licensesへコピーしたfile名。]
#   副作用: [output/licenses directoryとlicense copiesを作成する。]
# }
def copy_distribution_licenses(output: Path) -> list[str]:
    licenses = output / "licenses"
    licenses.mkdir(parents=True, exist_ok=True)
    font_license = licenses / "NotoSansCJKJP-OFL.txt"
    shutil.copy2(ROOT / "assets" / "fonts" / "OFL.txt", font_license)
    font_copyright = licenses / "NotoSansCJKJP-COPYRIGHT.txt"
    shutil.copy2(ROOT / "assets" / "fonts" / "COPYRIGHT.txt", font_copyright)
    copied: list[str] = [font_license.name, font_copyright.name]

    for package in ("openpyxl", "et-xmlfile", "pyinstaller"):
        distribution = metadata.distribution(package)
        for entry in distribution.files or ():
            name = Path(str(entry)).name.lower()
            if not (
                name.startswith("license")
                or name.startswith("copying")
                or name.startswith("notice")
            ):
                continue
            source = Path(distribution.locate_file(entry))
            if not source.is_file():
                continue
            destination = licenses / f"{package}-{source.name}"
            shutil.copy2(source, destination)
            copied.append(destination.name)

    for base in {Path(sys.base_prefix), Path(sys.prefix)}:
        for name in ("LICENSE.txt", "LICENSE", "LICENSE.md"):
            source = base / name
            if source.is_file():
                destination = licenses / f"python-{source.name}"
                shutil.copy2(source, destination)
                copied.append(destination.name)
                return copied
    return copied


# {
#   責務: [write_notices: runtime・dependency versionと同梱license一覧を配布manifest・noticeへ記録する。]
#   引数: [output: noticeとmanifestを書き込む配布root。 copied_licenses: 収集済みlicense file名。]
#   戻り値: [None: 値を返さない。]
#   副作用: [THIRD_PARTY_NOTICES.mdとrowly-distribution.jsonを上書き作成する。]
# }
def write_notices(output: Path, copied_licenses: list[str]) -> None:
    versions = {
        "python": platform.python_version(),
        "openpyxl": metadata.version("openpyxl"),
        "et-xmlfile": metadata.version("et-xmlfile"),
        "pyinstaller": metadata.version("pyinstaller"),
    }
    notice = f"""# Rowly 配布物の第三者コンポーネント

Excel backend はユーザー環境の Python に依存しないよう、PyInstaller で Python runtime と
openpyxl を自己完結 executable にしています。

- Noto Sans CJK JP Regular — SIL Open Font License 1.1 (GUI font)
- Python {versions["python"]} — Python Software Foundation License
- openpyxl {versions["openpyxl"]} — MIT License
- et-xmlfile {versions["et-xmlfile"]} — MIT License
- PyInstaller {versions["pyinstaller"]} — GPL-2.0-or-later with the PyInstaller bootloader exception

ライセンス本文としてビルド環境から取得できたファイルは `licenses/` に同梱しています。
Noto Sans CJK JP: https://github.com/notofonts/noto-cjk/tree/main/Sans/OTF/Japanese
Python: https://www.python.org/psf/license/
openpyxl: https://foss.heptapod.net/openpyxl/openpyxl
et-xmlfile: https://foss.heptapod.net/openpyxl/et_xmlfile
PyInstaller: https://pyinstaller.org/
"""
    (output / "THIRD_PARTY_NOTICES.md").write_text(notice, encoding="utf-8")

    cargo = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
    manifest = {
        "format": "rowly-distribution",
        "version": 1,
        "rowly_version": cargo["package"]["version"],
        "excel_backend": BRIDGE_NAME,
        "python": versions["python"],
        "openpyxl": versions["openpyxl"],
        "et_xmlfile": versions["et-xmlfile"],
        "pyinstaller": versions["pyinstaller"],
        "license_files": sorted(copied_licenses),
    }
    (output / "rowly-distribution.json").write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
    )


# {
#   責務: [main: Python runtimeとRust appをbundleしたRowly配布directoryを組み立てる。]
#   処理: [Python versionを検査し、release app・PyInstaller bridge・licenses・manifestを順に構成する。]
#   戻り値: [None: 成功した配布pathをstdoutへ表示する。]
#   引数: [CLI: --outputとPython version mismatch許可flagを受け取る。]
#   副作用: [指定outputとtarget/excel-backend-packageを削除・再作成し、build subprocessを起動する。]
#   エラー: [必要Python version・build出力・依存packageに問題がある場合はbuild errorで停止する。]
# }
# {
#   責務: [report_ca_bundle: 同梱に使う certifi の版と CA 束のハッシュを確認し、下限より古ければ失敗させる。]
#   引数: [なし]
#   戻り値: [None: 確認が通れば値を返さない。]
#   副作用: [certifi の版と CA 束の SHA-256 を標準出力へ書く。]
#   エラー: [certifi が無い、または下限より古い場合は SystemExit を送出する。]
# }
def report_ca_bundle() -> None:
    minimum = (2026, 10, 19)
    version = metadata.version("certifi")
    installed = tuple(int(part) for part in version.split(".")[:3])
    if installed < minimum:
        raise SystemExit(f"certifi {version} is older than required 2026.10.19")
    import certifi

    digest = hashlib.sha256(Path(certifi.where()).read_bytes()).hexdigest()
    print(f"certifi {version} CA bundle {certifi.where()} sha256={digest}")


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, default=ROOT / "dist" / "rowly")
    parser.add_argument(
        "--allow-python-version-mismatch",
        action="store_true",
        help="開発用。正式配布相当ビルドでは使用しない。",
    )
    args = parser.parse_args()

    current = sys.version_info[:3]
    if current != EXPECTED_PYTHON and not args.allow_python_version_mismatch:
        expected = ".".join(map(str, EXPECTED_PYTHON))
        actual = ".".join(map(str, current))
        raise SystemExit(
            f"distribution build requires Python {expected}; current interpreter is {actual}"
        )

    output = args.output.resolve()
    if output.exists():
        shutil.rmtree(output)
    output.mkdir(parents=True)

    build_root = ROOT / "target" / "excel-backend-package"
    if build_root.exists():
        shutil.rmtree(build_root)
    bridge_dist = build_root / "dist"

    run("cargo", "build", "--release", "--locked")
    run(
        sys.executable,
        "-m",
        "PyInstaller",
        "--clean",
        "--noconfirm",
        "--onefile",
        "--noupx",
        "--name",
        "rowly-excel-bridge",
        "--distpath",
        str(bridge_dist),
        "--workpath",
        str(build_root / "work"),
        "--specpath",
        str(build_root / "spec"),
        "--collect-all",
        "openpyxl",
        str(ROOT / "python" / "excel_bridge.py"),
    )

    rowly = ROOT / "target" / "release" / ROWLY_NAME
    bridge = bridge_dist / BRIDGE_NAME
    if not rowly.is_file():
        raise SystemExit(f"Rowly release executable was not created: {rowly}")
    if not bridge.is_file():
        raise SystemExit(f"bundled Excel backend was not created: {bridge}")

    report_ca_bundle()
    shutil.copy2(rowly, output / ROWLY_NAME)
    shutil.copy2(bridge, output / BRIDGE_NAME)
    copied_licenses = copy_distribution_licenses(output)
    write_notices(output, copied_licenses)

    print(output)


if __name__ == "__main__":
    main()
