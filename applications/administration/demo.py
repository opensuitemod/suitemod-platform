"""Run the local demo or its HTTP tests with a fresh, owned PostgreSQL container."""

import base64
import errno
import os
import secrets
import shutil
import socket
import subprocess
import sys
import tempfile
import time
from contextlib import contextmanager
from pathlib import Path
from urllib.request import urlopen

ROOT = Path(__file__).resolve().parent
IMAGE = "postgres:19.0-trixie@sha256:4ea94de574c17f0372722806c949757050fbb1cd7648410fe45d6bba275cc00e"
DB = "suitemod_staff_test"
BINARY = ROOT / "target/debug/suitemod-administration"


def docker(*args, env=None):
    return subprocess.check_output(["docker", *args], text=True, env=env).strip()


@contextmanager
def postgres():
    host = os.environ.get("DOCKER_HOST") or docker(
        "context", "inspect", "--format", "{{.Endpoints.docker.Host}}"
    )
    if not host.startswith("unix://"):
        raise RuntimeError("Use a local Docker socket for the disposable demo.")
    secret = secrets.token_hex(24)
    cid = docker(
        "run",
        "-d",
        "--rm",
        "--tmpfs",
        "/var/lib/postgresql",
        "-e",
        "POSTGRES_PASSWORD",
        "-e",
        f"POSTGRES_DB={DB}",
        "-p",
        "127.0.0.1::5432",
        IMAGE,
        env={**os.environ, "POSTGRES_PASSWORD": secret},
    )
    try:
        port = docker("port", cid, "5432/tcp").split(":")[-1]
        for _ in range(100):
            if (
                subprocess.run(
                    [
                        "docker",
                        "exec",
                        cid,
                        "pg_isready",
                        "-q",
                        "-h",
                        "127.0.0.1",
                        "-d",
                        DB,
                        "-U",
                        "postgres",
                    ],
                    check=False,
                ).returncode
                == 0
            ):
                break
            time.sleep(0.2)
        else:
            raise RuntimeError("Disposable PostgreSQL did not become ready")
        yield cid, f"postgres://postgres:{secret}@127.0.0.1:{port}/{DB}"
    finally:
        docker("stop", "--time", "3", cid)


@contextmanager
def serve(port, *, installed=False, provider=None):
    if (ROOT / ".env").exists():
        raise RuntimeError("The demo needs a clean checkout without a local .env file.")
    with (
        postgres() as (cid, database),
        tempfile.TemporaryDirectory(prefix="suitemod-mail-") as mail,
        tempfile.TemporaryDirectory(prefix="suitemod-views-") as runtime,
    ):
        base = f"http://localhost:{port}"
        password = secrets.token_urlsafe(15)
        # Do not inherit database overrides, application secrets or service settings from another host.
        env = {
            "PATH": os.environ["PATH"],
            "HOME": os.environ["HOME"],
            "APP_ENV": "local",
            "APP_DEBUG": "false",
            "APP_URL": base,
            "APP_NAME": "Suitemod",
            "SUITEMOD_MAIL_DIR": mail,
            "APP_KEY": "base64:" + base64.b64encode(secrets.token_bytes(32)).decode(),
            "DATABASE_URL": database,
            "DB_CONNECTION": "postgres",
            "SESSION_DRIVER": "database",
            "CACHE_STORE": "database",
            "LOG_CHANNEL": "stderr",
            "LOG_LEVEL": "error",
            **(provider or {}),
        }
        if installed:
            env["APP_URL"] = "https://administration.example.test"
            env["SUITEMOD_GATEWAY_KEY"] = secrets.token_urlsafe(32)
            env["SESSION_SECURE_COOKIE"] = (
                "false"  # Loopback-only disposable HTTP test.
            )
        subprocess.run([BINARY, "migrate"], env=env, check=True)
        seed = (
            {**env, "SUITEMOD_BOOTSTRAP_EMAIL": "operator@example.test"}
            if installed
            else {**env, "STAFF_DEMO_PASSWORD": password}
        )
        subprocess.run([BINARY, "db:seed"], env=seed, check=True)
        if installed:
            again = subprocess.run(
                [BINARY, "db:seed"], env=seed, check=False, capture_output=True
            )
            if not again.returncode:
                raise AssertionError("Bootstrap must refuse an existing installation")
        # Keep an open demo on its original Vite manifest, even if a later
        # test rebuilds the checkout and replaces the hashed frontend assets.
        site = Path(runtime)
        shutil.copytree(ROOT / "resources/views", site / "resources/views")
        shutil.copytree(ROOT / "public", site / "public")
        (site / "storage").mkdir()
        server = subprocess.Popen(
            [BINARY, "serve", "--host", "127.0.0.1", "--port", str(port)],
            env=env,
            cwd=site,
        )
        try:
            for _ in range(100):
                if server.poll() is not None:
                    raise RuntimeError("Local server stopped")
                try:
                    with urlopen(base + "/up", timeout=1) as response:
                        if response.status == 200:
                            break
                except OSError:
                    time.sleep(0.1)
            else:
                raise RuntimeError("Local server did not become ready")
            server.mail_dir = mail
            server.test_gateway = env.get("SUITEMOD_GATEWAY_KEY")
            server.test_settings = env
            yield base, password, cid, server
        finally:
            server.terminate()
            try:
                server.wait(timeout=5)
            except subprocess.TimeoutExpired:
                server.kill()
                server.wait()


if __name__ == "__main__":
    os.chdir(ROOT)
    if sys.argv[1:] not in (
        [],
        ["--test"],
        ["--admin"],
        ["--test-admin"],
        ["--test-install"],
    ):
        sys.exit("Use ./run.sh [--admin|--test|--test-admin|--test-install]")
    tests = any(arg.startswith("--test") for arg in sys.argv[1:])
    admin = any(arg.endswith("admin") for arg in sys.argv[1:])
    with socket.socket() as sock:
        try:
            sock.bind(("127.0.0.1", 0 if tests else 8134))
        except OSError as error:
            if error.errno != errno.EADDRINUSE:
                raise
            sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    if tests and not __debug__:
        sys.exit("Run the checks with Python assertions enabled.")
    installed = "--test-install" in sys.argv
    with serve(port, installed=installed) as (base, password, cid, server):
        if installed:
            from install_check import verify

            verify(
                base,
                cid,
                Path(server.mail_dir),
                server.test_gateway,
                server.test_settings,
            )
        elif tests:
            from smoke import check

            check(base, password, cid, admin=admin)
            if admin:
                subprocess.run(
                    ["npm", "test"],
                    env={
                        **os.environ,
                        "DEMO_URL": base,
                        "DEMO_PASSWORD": password,
                        "DEMO_MAIL_DIR": server.mail_dir,
                    },
                    check=True,
                )
        else:
            url = base + "/administration" if admin else base
            account = (
                "avery@example.test"
                if admin
                else "avery@example.test or sam@example.test"
            )
            print(
                f"Open {url}\nSign in as {account}\nTemporary password: {password}\nLocal email preview: {server.mail_dir}\nPress Ctrl+C to stop and discard the demo.",
                flush=True,
            )
            try:
                sys.exit(server.wait())
            except KeyboardInterrupt:
                pass
