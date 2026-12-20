"""Fresh install and one-time credential tests, using only the launcher's disposable DB."""

import base64
import hmac
import re
import secrets
import time

from demo import DB, docker
from smoke import Client, token


def authenticator(key, step):
    digest = hmac.digest(base64.b32decode(key), step.to_bytes(8, "big"), "sha1")
    offset = digest[-1] & 15
    return f"{(int.from_bytes(digest[offset : offset + 4], 'big') & 0x7FFFFFFF) % 1000000:06d}"


def verify(base, cid, mail, gateway, settings):
    def sql(statement):
        return docker(
            "exec",
            cid,
            "psql",
            "-XAtq",
            "-U",
            "postgres",
            "-d",
            DB,
            "-v",
            "ON_ERROR_STOP=1",
            "-c",
            statement,
        )

    assert sql("SELECT to_regclass('lending_assets') IS NULL") == "t"
    assert sql("SELECT to_regclass('lending_loans') IS NULL") == "t"
    assert sql("SELECT count(*) FROM users") == "1"
    assert sql("SELECT count(*) FROM organizations") == "0"
    assert sql("SELECT count(*) FROM platform_roles") == "1"
    assert (
        sql("SELECT jsonb_object_keys(applications) FROM platform_settings")
        == "administration"
    )

    def code(subject):
        messages = [p for p in mail.glob("*.eml") if subject in p.read_text()]
        assert len(messages) == 1 and messages[0].stat().st_mode & 0o777 == 0o600
        return re.search(r"^([0-9a-f]{64})$", messages[0].read_text(), re.MULTILINE)[1]

    client = Client(base, origin="https://administration.example.test")
    client.request("/lending/1", status=404)
    email = "operator@example.test"
    password = secrets.token_urlsafe(24)

    def post(route, status=200, **fields):
        path = "/administration/" + route
        return client.request(
            path, {"_token": token(client.request(path)), **fields}, status=status
        )

    def sign_in(otp, status=200):
        page = post("login", email=email, password=password)
        assert "Two-factor authentication" in page and 'name="password"' not in page
        assert "Sign in" in client.request("/administration/users")
        result = client.request(
            "/administration/step-up",
            {"_token": token(page), "code": otp},
            status=status,
        )
        if status == 403:
            assert "That code didn’t work" in result
        return result

    assert 'name="code"' not in client.request("/administration/login")
    assert "Sign in" in client.request("/administration/step-up")
    invitation = code("Set up your account")
    claim = client.request("/administration/claim")
    key = re.search(r'id="setup-key">([A-Z2-7]+)', claim)[1]
    step = int(time.time()) // 30
    used = authenticator(key, step)
    kit = client.request(
        "/administration/claim",
        {
            "_token": token(claim),
            "token": invitation,
            "password": password,
            "code": used,
        },
    )
    assert (
        sql("SELECT verified_at IS NOT NULL AND otp IS NOT NULL FROM platform_identity")
        == "t"
    )
    post("claim", 422, token=invitation, password=password, code=used)
    sign_in(used, 403)
    assert "Sign in" in client.request("/administration/users")
    assert "Administrator" in sign_in(authenticator(key, step + 1))
    assert "avery@example.test" not in client.request("/administration/login")
    assert "Stock counter" not in client.request("/administration/users/1/access")
    post("recover", email=email)
    password = secrets.token_urlsafe(24)
    post("claim", token=code("Reset your password"), password=password)
    assert "Sign in" in client.request("/administration/users")
    sign_in("", 403)
    assert sql("SELECT count(*) FROM platform_links") == "0"
    assert sql("SELECT count(*) FROM platform_identity WHERE otp IS NOT NULL") == "1"
    print(
        "PASS clean installation, repeat refusal, invitation, MFA replay, reset and session invalidation"
    )

    def external(subject, status, secret=gateway):
        return client.request(
            "/administration/external",
            {"_token": token(client.request("/administration/login"))},
            status=status,
            headers={"X-Suitemod-Subject": subject, "X-Suitemod-Gateway": secret},
        )

    subject = "example.test:operator"
    external(subject, 403)
    sql(
        "UPDATE platform_identity SET external_subject='example.test:operator' WHERE user_id=1"
    )
    external(subject, 403, "invalid")
    assert "Administrator" in external(subject, 200)
    client.request(
        "/administration/verify",
        {"_token": token(client.request("/administration/login"))},
    )
    post("claim", token=code("Verify your email"))
    assert "Sign in" in client.request("/administration/security")
    assert sql("SELECT count(*) FROM platform_links") == "0"
    print("PASS explicit external subject mapping and email verification")

    import subprocess

    from demo import BINARY

    def command(action, text="", ok=True, **extra):
        run = subprocess.run(
            [BINARY, "accounts:" + action],
            env={**settings, **extra},
            text=True,
            input=text,
            capture_output=True,
            check=False,
        )
        assert (run.returncode == 0) == ok, action
        return run.stdout + run.stderr

    codes = re.findall(r"(?:[a-f0-9]{8}-){3}[a-f0-9]{8}", kit)
    assert len(set(codes)) == 11
    assert sql("SELECT count(*) FROM platform_recovery") == "11"
    assert all(
        v not in "".join(p.read_text() for p in mail.glob("*.eml")) for v in codes
    )

    def lost(value, status=200):
        return post("lost", status, email=email, password=password, recovery=value)

    lost("incorrect", 403)
    ready = lost(codes[0])
    assert sql("SELECT recovering FROM platform_identity") == "t"
    assert "Sign in" in client.request("/administration/home")
    external(subject, 403)
    lost(codes[0], 403)
    ready = lost(codes[1])

    def replace(page):
        new_key = re.search(r'id="setup-key">([A-Z2-7]+)', page)[1]
        current = int(time.time()) // 30
        new_kit = client.request(
            "/administration/finish",
            {"_token": token(page), "code": authenticator(new_key, current)},
        )
        assert "Save your recovery codes" in new_kit
        return new_key, new_kit

    changed, second = replace(ready)
    lost(codes[2], 403)
    assert "Administrator" in sign_in(
        authenticator(changed, int(time.time()) // 30 + 1)
    )
    assert sql("SELECT recovering FROM platform_identity") == "f"
    command("emergency", codes[-1], False)
    offline = re.search(r'id="offline">([^<]+)', second)[1]
    emergency = command("emergency", offline)
    command("emergency", offline, False)
    restore = re.search(r"[0-9a-f]{64}", emergency)[0]
    page = client.request("/administration/claim")
    secret = re.search(r'id="setup-key">([A-Z2-7]+)', page)[1]
    result = client.request(
        "/administration/claim",
        {
            "_token": token(page),
            "token": restore,
            "password": password,
            "code": authenticator(secret, int(time.time()) // 30),
        },
    )
    assert "Save your recovery codes" in result
    assert "Administrator" in sign_in(authenticator(secret, int(time.time()) // 30 + 1))
    print(
        "PASS lost authenticator, replacement, replay refusal and offline administrator recovery"
    )
