"""Run the extracted, local-only Administration preview."""

import base64
import errno
import os
import secrets
import signal
import socket
import subprocess
import sys
import time
from contextlib import contextmanager
from pathlib import Path
from urllib.request import ProxyHandler, build_opener


def stop(signum, frame):
    raise KeyboardInterrupt


@contextmanager
def serve(root, check):
    if not (root / "app/suitemod").is_file():
        sys.exit("Run this launcher from an extracted preview bundle.")
    host = (
        os.environ.get("DOCKER_HOST")
        or subprocess.check_output(
            ["docker", "context", "inspect", "--format", "{{.Endpoints.docker.Host}}"],
            text=True,
        ).strip()
    )
    if not host.startswith("unix://"):
        sys.exit("Use a local Docker Unix socket.")
    with socket.socket() as sock:
        try:
            sock.bind(("127.0.0.1", 0 if check else 8134))
        except OSError as error:
            if error.errno != errno.EADDRINUSE:
                raise
            sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    project = "suitemod-preview-" + secrets.token_hex(8)
    password = secrets.token_urlsafe(16)
    env = {
        "PATH": os.environ["PATH"],
        "HOME": os.environ["HOME"],
        "DOCKER_HOST": host,
        "PREVIEW_PORT": str(port),
        "PREVIEW_DB_PASSWORD": secrets.token_hex(24),
        "PREVIEW_KEY": "base64:" + base64.b64encode(secrets.token_bytes(32)).decode(),
        "PREVIEW_LOGIN": password,
    }
    compose = [
        "docker",
        "compose",
        "--env-file",
        "/dev/null",
        "-f",
        str(root / "compose.yaml"),
        "-p",
        project,
    ]
    url = f"http://localhost:{port}/administration/login"
    print(
        f"Emergency cleanup from an empty directory: docker compose -p {project} down",
        flush=True,
    )
    signal.signal(signal.SIGTERM, stop)
    try:
        subprocess.run([*compose, "up", "-d"], env=env, check=True)
        http = build_opener(ProxyHandler({}))
        for _ in range(100):
            try:
                with http.open(url, timeout=2) as response:
                    if b"avery@example.test" in response.read():
                        break
            except OSError:
                pass
            time.sleep(0.15)
        else:
            subprocess.run(
                [*compose, "logs", "--tail", "12", "administration"],
                env=env,
                check=False,
            )
            sys.exit("Preview did not serve the sign-in form.")
        yield url, password, compose, env
    finally:
        subprocess.run([*compose, "down", "--timeout", "3"], env=env, check=True)


def main(check):
    with serve(Path(__file__).resolve().parent, check) as (url, password, compose, env):
        if check:
            print("Administration sign-in form is ready.")
            return
        print(
            f"Open {url}\nSign in as avery@example.test\nTemporary password: {password}\nPress Ctrl+C to stop.",
            flush=True,
        )
        while True:
            time.sleep(5)
            running = subprocess.check_output(
                [*compose, "ps", "--status", "running", "--services"],
                env=env,
                text=True,
            )
            if set(running.split()) != {"administration", "database"}:
                sys.exit("Preview service stopped.")


if __name__ == "__main__":
    if sys.argv[1:] not in ([], ["--check"]):
        sys.exit("Usage: python3 preview.py [--check]")
    try:
        main(bool(sys.argv[1:]))
    except KeyboardInterrupt:
        sys.exit(130 if sys.argv[1:] else 0)
