"""Build an explicit allowlist of local preview files. Never copy checkout state."""

import os
import platform
import shutil
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

from preview import serve


def package(stage):
    root = stage / "suitemod-preview"
    app = root / "app"
    (app / "storage").mkdir(parents=True)
    (app / "resources/views").mkdir(parents=True)
    (root / "licenses").mkdir()
    binary = app / "suitemod"
    subprocess.run(
        ["strip", "-o", binary, "target/debug/suitemod-administration"], check=True
    )
    binary.chmod(0o755)
    shutil.copytree("public/build", app / "public/build")
    shutil.copy("public/account.js", app / "public")
    shutil.copy("public/platform-login.css", app / "public")
    for view in [
        "app.html",
        "platform-login.html",
        "account.html",
        "kit.html",
        "factor.html",
    ]:
        shutil.copy(Path("resources/views") / view, app / "resources/views")
    for name in ["compose.yaml", "preview.py"]:
        shutil.copy(name, root)
    for name in [
        "../../LICENSE",
        "LARAVEL-LICENSE.md",
        "node_modules/@suitemod/admin/SHADCN-LICENSE.md",
    ]:
        shutil.copy(name, root / "licenses")
    shutil.copy(
        "node_modules/@fontsource-variable/inter/LICENSE",
        root / "licenses/INTER-LICENSE",
    )
    shutil.copy("PREVIEW.md", root / "README.md")
    archive = stage / "suitemod-preview-linux-x86_64.tar.gz"
    with tarfile.open(archive, "w:gz", compresslevel=5) as output:
        output.add(root, arcname=root.name)
    return archive


def test_preview(archive):
    # Extract our own freshly built bundle in isolation.
    with tempfile.TemporaryDirectory(dir="target") as directory:
        subprocess.run(["tar", "-xzf", archive, "-C", directory], check=True)
        root = Path(directory).resolve() / "suitemod-preview"
        with serve(root, True) as (url, password, _, _):
            subprocess.run(
                ["npm", "test", "--", "--output=target/preview-results"],
                env={
                    **os.environ,
                    "DEMO_URL": url.removesuffix("/administration/login"),
                    "DEMO_PASSWORD": password,
                },
                check=True,
            )


if __name__ == "__main__":
    if (platform.system(), platform.machine()) != ("Linux", "x86_64"):
        sys.exit("Build the preview on Linux x86_64.")
    with tempfile.TemporaryDirectory(dir="target") as directory:
        archive = package(Path(directory))
        if sys.argv[1:] == ["--test-bundle"]:
            test_preview(archive)
        result = archive.replace(Path("target") / archive.name)
        print("Local preview archive", result.resolve())
