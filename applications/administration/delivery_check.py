"""Queue tests on a disposable installation. The only worker used here is file-only."""

import base64
import hmac
import json
import secrets
import socket
import subprocess
import time
from pathlib import Path
from urllib.error import HTTPError
from urllib.request import Request, urlopen

from demo import BINARY, DB, docker, serve


def verify():
    key = secrets.token_bytes(32)
    provider = {
        "SUITEMOD_MAIL": "resend",
        "RESEND_KEY": secrets.token_hex(),
        "RESEND_WEBHOOK_SECRET": "whsec_" + base64.b64encode(key).decode(),
        "MAIL_FROM_ADDRESS": "mail@example.test",
    }
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    with serve(port, installed=True, provider=provider) as (base, _, cid, server):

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

        def command(command, ok=True, **options):
            env = {**server.test_settings, **options, "SUITEMOD_MAIL": "file"}
            result = subprocess.run(
                [BINARY, "accounts:" + command],
                env=env,
                capture_output=True,
                check=False,
            )
            assert (result.returncode == 0) == ok
            assert provider["RESEND_KEY"].encode() not in result.stderr + result.stdout

        command("check")
        command("check", False, SUITEMOD_OIDC_ISSUER="http://untrusted.test")
        command("check", False, SUITEMOD_MAIL_DIR="/")
        mail = Path(server.mail_dir)
        assert not list(mail.glob("*.eml"))
        assert (
            sql(
                "SELECT count(*) FROM platform_mail WHERE state='pending' AND payload NOT LIKE '%operator@example.test%'"
            )
            == "1"
        )
        sql("""UPDATE platform_mail SET transport='file',state='sending',due_at=now()-interval '1 minute';
            INSERT INTO platform_mail(id,user_id,purpose,recipient_key,link_digest,payload,transport,expires_at)
            SELECT 'expired',user_id,purpose,recipient_key,link_digest,payload,transport,now()-interval '1 minute' FROM platform_mail;
            INSERT INTO platform_mail(id,user_id,purpose,recipient_key,link_digest,payload,transport,expires_at)
            SELECT 'stale',user_id,purpose,recipient_key,'superseded',payload,transport,expires_at FROM platform_mail WHERE state='sending';
            INSERT INTO platform_mail(id,user_id,purpose,recipient_key,payload,transport,expires_at)
            SELECT 'receipt',user_id,'notice',recipient_key,payload,'resend',expires_at FROM platform_mail WHERE state='sending';
            UPDATE platform_mail SET remote_id='remote',payload=NULL,state='accepted' WHERE id='receipt';""")
        command("deliver")
        command("deliver")
        assert len(list(mail.glob("*.eml"))) == 1
        assert (
            sql(
                "SELECT count(*) FROM platform_mail WHERE state='cancelled' AND payload IS NULL"
            )
            == "2"
        )
        assert (
            sql("SELECT count(*) FROM platform_mail WHERE payload IS NOT NULL") == "0"
        )

        def event(name, signed=True, offset=0, extra=None):
            message = json.dumps(
                {
                    "type": "email." + name,
                    "data": {"email_id": "remote", "bounce": {"type": "Permanent"}},
                }
            ).encode()
            stamp = str(int(time.time()) + offset)
            signature = hmac.digest(
                key, f"{name}.{stamp}.".encode() + message, "sha256"
            )
            request = Request(
                base + "/api/accounts/webhook",
                data=message if signed else message + b" ",
                headers={
                    "Content-Type": "application/json",
                    "svix-id": name,
                    **(extra or {}),
                    "svix-timestamp": stamp,
                    "svix-signature": "v1," + base64.b64encode(signature).decode(),
                },
            )
            try:
                with urlopen(request, timeout=5) as response:
                    return response.status
            except HTTPError as e:
                return e.code

        assert event("delivered", False) == 403
        assert event("delivered", offset=-600) == 403
        assert event("delivered", offset=600) == 403
        assert event("delivered", extra={"webhook-id": "other"}) == 403
        assert sql("SELECT count(*) FROM platform_mail_events") == "0"
        assert event("delivered") == event("delivered") == 200
        assert sql("SELECT count(*) FROM platform_mail_events") == "1"
        assert sql("SELECT state FROM platform_mail WHERE id='receipt'") == "delivered"
        assert event("bounced") == 200
        assert sql("SELECT count(*) FROM platform_suppression") == "1"
        sql(
            "UPDATE platform_mail SET state='pending',payload='suppressed' WHERE id='receipt'"
        )
        command("deliver")
        assert sql("SELECT state FROM platform_mail WHERE id='receipt'") == "suppressed"
        print(
            "PASS private configuration checks, lease recovery, expired and stale mail, signed webhooks, deduplication and suppression"
        )


if __name__ == "__main__":
    verify()
