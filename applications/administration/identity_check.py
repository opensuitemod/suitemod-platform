"""Disposable local OpenID Connect issuer. No external provider or real accounts."""

import base64
import hashlib
import json
import secrets
import socket
import subprocess
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlencode, urlsplit

from demo import BINARY, DB, docker, serve
from smoke import Client, token


def issuer_crypto(data=None):
    return json.loads(
        subprocess.check_output(
            ["node", "tests/issuer.mjs"], input=json.dumps(data), text=True
        )
    )


class Issuer(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def reply(self, data):
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(json.dumps(data).encode())

    def do_GET(self):
        host = self.server.url
        if self.server.down:
            return self.send_error(503)
        if self.path == "/.well-known/openid-configuration":
            return self.reply(
                {
                    "issuer": self.server.advertised_issuer,
                    "authorization_endpoint": host + "/authorize",
                    "token_endpoint": self.server.token_endpoint,
                    "jwks_uri": host + "/keys",
                    "response_types_supported": ["code"],
                    "subject_types_supported": ["public"],
                    "id_token_signing_alg_values_supported": ["RS256"],
                }
            )
        if self.path == "/keys":
            return self.reply(
                {
                    "keys": [
                        dict(key["public"], kid=kid, alg="RS256", use="sig")
                        for kid, key in self.server.keys.items()
                    ]
                }
            )
        assert self.path.startswith("/authorize?")
        params = parse_qs(urlsplit(self.path).query)
        assert params["scope"] == ["openid"]
        assert params["code_challenge_method"] == ["S256"]
        assert params["redirect_uri"] == [self.server.callback]
        code = secrets.token_hex(16)
        self.server.codes[code] = params
        target = (
            self.server.callback
            + "?"
            + urlencode({"code": code, "state": params["state"][0]})
        )
        if self.server.bad_state:
            target = target.replace("state=", "state=changed")
        target += self.server.extra
        self.server.last = urlsplit(target)
        self.send_response(302)
        self.send_header("Location", target)
        self.end_headers()

    def do_POST(self):
        assert self.path == "/token"
        params = parse_qs(self.rfile.read(int(self.headers["Content-Length"])).decode())
        assert self.headers.get("Authorization") == self.server.authorization
        assert params["redirect_uri"] == [self.server.callback]
        original = self.server.codes.pop(params["code"][0])
        check = hashlib.sha256(params["code_verifier"][0].encode()).digest()
        assert (
            base64.urlsafe_b64encode(check).decode().rstrip("=")
            == original["code_challenge"][0]
        )
        now = int(time.time())
        claims = {
            "iss": self.server.url,
            "sub": "user-99",
            "aud": "local",
            "exp": now + 180,
            "iat": now,
            "nonce": original["nonce"][0],
            "acr": "mfa",
            "tid": "tenant",
            "hd": "northline.test",
        }
        claims.update(self.server.claims)
        signed = issuer_crypto(
            {
                "key": self.server.signer["private"],
                "kid": self.server.kid,
                "claims": claims,
            }
        )
        self.reply(
            {"access_token": "unused", "token_type": "Bearer", "id_token": signed}
        )


def verify(scope="installation"):
    with (
        ThreadingHTTPServer(("127.0.0.1", 0), Issuer) as server,
        socket.socket() as sock,
    ):
        server.keys = {"local": issuer_crypto(), "rotated": issuer_crypto()}
        server.kid = "local"
        server.signer = server.keys[server.kid]
        server.extra = ""
        server.bad_state = False
        server.url = f"http://127.0.0.1:{server.server_port}"
        server.advertised_issuer = server.url
        server.token_endpoint = server.url + "/token"
        server.codes = {}
        server.claims = {}
        server.down = False
        threading.Thread(target=server.serve_forever, daemon=True).start()
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
        sock.close()
        settings = {
            "SUITEMOD_OIDC_ISSUER": server.url,
            "SUITEMOD_OIDC_CLIENT_ID": "local",
            "SUITEMOD_OIDC_CLIENT_SECRET": secrets.token_hex(),
            "SUITEMOD_OIDC_TENANT": "tenant",
            "SUITEMOD_OIDC_DOMAIN": "northline.test",
            "SUITEMOD_OIDC_SCOPE": scope,
            "SUITEMOD_OIDC_CENTRAL": "allow",
            "SUITEMOD_OIDC_ACR": "mfa",
        }
        credentials = "local:" + settings["SUITEMOD_OIDC_CLIENT_SECRET"]
        server.authorization = (
            "Basic " + base64.b64encode(credentials.encode()).decode()
        )
        with serve(port, provider=settings) as (base, password, cid, process):
            server.callback = base + "/administration/oidc/callback"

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

            def login(status=403, **claims):
                client = Client(base)
                server.claims = claims
                csrf = token(client.request("/administration/login"))
                client.request("/administration/oidc", {"_token": csrf}, status)
                return client

            if scope == "1":
                scoped(base, sql, login, process.test_settings, password)
                server.shutdown()
                return
            login()
            subprocess.run(
                [BINARY, "accounts:link"],
                env={
                    **process.test_settings,
                    "SUITEMOD_USER_ID": "1",
                    "SUITEMOD_SUBJECT": "user-99",
                },
                check=True,
            )
            # This host does not accept provider-initiated logout.
            Client(base).request("/auth/suitemod/backchannel-logout", {}, 404)
            for invalid in [
                {"iss": base},
                {"tid": "other"},
                {"hd": "other.test"},
                {"iat": None},
                {"aud": ["local", "other"], "azp": "local"},
                {"aud": "other"},
                {"azp": "other"},
                {"nonce": "wrong"},
                {"acr": "password"},
                {"exp": 1},
                {"sub": "other"},
            ]:
                login(**invalid)
            server.signer = issuer_crypto()
            login()
            server.signer = server.keys[server.kid]
            server.bad_state = True
            login()
            server.bad_state = False
            for extra in ("&state=duplicate", "&code=duplicate"):
                server.extra = extra
                login()
            server.extra = ""
            server.advertised_issuer = base
            login(503)
            server.advertised_issuer = server.url
            server.token_endpoint = "http://localhost/token"
            login(503)
            server.token_endpoint = server.url + "/token"
            client = login(200)
            client.request(server.last.path + "?" + server.last.query, status=403)
            client.request("/administration/security")
            # Publish both keys before changing the active signing key.
            server.kid = "rotated"
            server.signer = server.keys[server.kid]
            login(200)
            sql("DELETE FROM platform_identities")
            client.request("/administration/home", status=403)
            client.request("/staff/1/directory.csv", status=403)
            server.down = True
            login(503)
            print(
                "PASS OIDC PKCE, subject, tenant, audience, issuer, expiry, nonce, MFA, key rotation, replay, revocation and outage"
            )
        server.shutdown()


def scoped(base, sql, login, settings, password):
    sql("""INSERT INTO platform_delegation VALUES (2,'[]','[1]'),(4,'["recovery"]','[]'),(5,'[]','[1]');
        INSERT INTO platform_identity(user_id,verified_at,otp) VALUES(3,now(),'unavailable');
        INSERT INTO platform_identity(user_id,verified_at) VALUES(2,now());""")

    def local(email, status=200):
        client = Client(base)
        path = "/administration/login"
        client.request(
            path,
            {
                "_token": token(client.request(path)),
                "email": email,
                "password": password,
            },
            status,
        )
        return client

    def approve(client, status=200):
        path = "/administration/assist"
        return client.request(
            path,
            {
                "_token": token(client.request(path)),
                "password": password,
                "target": "maya@northline.test",
            },
            status,
        )

    approve(local("amara@northline.test"), 403)
    owner = local("avery@example.test")
    check_invitation(owner, sql)
    check_retention(sql, settings)
    assert "First approval recorded" in approve(owner)
    approve(owner, 403)
    assert "Recovery email queued" in approve(local("rafael@northline.test"))
    assert sql("SELECT recovering FROM platform_identity WHERE user_id=3") == "t"
    assert (
        sql("SELECT count(*) FROM platform_links WHERE user_id=3 AND purpose='support'")
        == "1"
    )
    print(
        "PASS independent assisted recovery, repeated approval and membership-only refusal"
    )
    subprocess.run(
        [BINARY, "accounts:link"],
        env={
            **settings,
            "SUITEMOD_USER_ID": "2",
            "SUITEMOD_SUBJECT": "user-99",
            "SUITEMOD_LOGIN_MODE": "sso",
        },
        check=True,
    )
    denied = local("sam@example.test", 403)
    path = "/administration/recover"
    denied.request(
        path, {"_token": token(denied.request(path)), "email": "sam@example.test"}
    )
    assert sql("SELECT count(*) FROM platform_links WHERE user_id=2") == "0"
    client = login(200)
    client.request("/administration/organizations/1/view")
    client.request("/administration/organizations/2/view", status=403)
    client.request("/administration/authentication", status=403)
    sql("UPDATE platform_delegation SET organizations='[1,2]' WHERE user_id=2")
    client.request("/administration/home", status=403)
    client.request("/staff/1/directory.csv", status=403)
    print(
        "PASS SSO-only password and reset refusal, scope expansion, direct page and export checks"
    )


def check_retention(sql, settings):
    sql("""INSERT INTO platform_operations(area,status,created_at)
              VALUES ('Directory',500,now()-interval '31 days'),('Directory',500,now());
           INSERT INTO platform_notifications(recipient,category,created_at,read_at)
              VALUES (4,'access',now()-interval '92 days',now()-interval '91 days'),
                     (4,'membership',now()-interval '92 days',NULL),
                     (4,'delegation',now()-interval '92 days',now());""")
    subprocess.run([BINARY, "accounts:deliver"], env=settings, check=True)
    assert sql("SELECT count(*) FROM platform_operations WHERE area='Directory'") == "1"
    assert (
        sql(
            "SELECT string_agg(category,',' ORDER BY category) FROM platform_notifications WHERE recipient=4"
        )
        == "delegation,membership"
    )
    print("PASS retention for logs, read items and unread items")


def check_invitation(owner, sql):
    csrf = token(owner.request("/administration/login"))
    owner.request(
        "/administration/change",
        {
            "kind": "profile",
            "name": "Jamie Lane",
            "email": "jamie@example.test",
            "active": True,
            "revision": 0,
        },
        csrf=csrf,
    )
    uid = sql("SELECT id FROM users WHERE email='jamie@example.test'")
    message = sql(
        f"SELECT id FROM platform_mail WHERE purpose='invite' AND user_id={uid}"
    )
    path = "/administration/delivery/resend"
    form = {"_token": csrf, "from_profile": "yes", "id": message}
    owner.request(path, form, 409)
    sql(
        f"UPDATE platform_mail SET state='failed',payload=NULL,error='Retries exhausted' WHERE user_id={uid}"
    )
    assert "Retries exhausted" in owner.request(
        "/administration/troubleshooting?tab=jobs"
    )
    sql(
        f"UPDATE platform_links SET issued=now()-interval '2 minutes' WHERE user_id={uid}"
    )
    assert message in owner.request(f"/administration/users/{uid}/view")
    owner.request(path, form)
    owner.request(path, form, 409)
    assert (
        sql(
            f"SELECT count(*) FROM platform_mail WHERE purpose='invite' AND user_id={uid}"
        )
        == "2"
    )
    print("PASS failed job, profile invitation cooldown, replacement and replay")

    sql("UPDATE platform_identity SET email_access=true WHERE user_id=3")
    for revision in [1, 2]:
        owner.request(
            "/administration/change",
            {
                "kind": "access",
                "id": 3,
                "roles": [2],
                "direct": [],
                "revision": revision,
            },
            csrf=csrf,
        )
    assert (
        sql(
            "SELECT count(*) FROM platform_notifications WHERE recipient=3 AND category='access'"
        )
        == "1"
    )
    assert (
        sql("SELECT count(*) FROM platform_mail WHERE user_id=3 AND purpose='access'")
        == "1"
    )
    print("PASS actual access change sent once to opted-in account")


if __name__ == "__main__":
    verify()
    verify("1")
