"""Exercise the real lending routes with isolated identities and a disposable database."""

import json
import os
import socket
import subprocess
from concurrent.futures import ThreadPoolExecutor

from demo import DB, docker, serve
from smoke import Client, token


def verify():
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    with serve(port) as (base, password, cid, _):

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

        def login(email):
            c = Client(base)
            path = "/administration/login"
            c.request(
                path,
                {
                    "email": email,
                    "password": password,
                    "_token": token(c.request(path)),
                },
            )
            return c, token(c.request(path))

        clerk = login("sam@example.test")
        root = login("avery@example.test")
        borrower = login("maya@northline.test")

        def change(who, data, status=200, org=1):
            return who[0].request(
                "/lending/change", {"org": org, "change": data}, status, who[1]
            )

        clerk[0].request("/lending/1")
        for path in [
            "/lending/2",
            "/administration/users",
            "/administration/activity",
            "/staff/1",
        ]:
            clerk[0].request(path, status=403)
        borrower[0].request("/lending/1", status=403)
        root[0].request("/lending/2")
        guide = "/administration/guidance"
        title = "Check out and return equipment"
        assert title in clerk[0].request(guide)
        borrower_feed = borrower[0].request(guide)
        assert title not in borrower_feed and "Equipment lending" not in borrower_feed
        clerk[0].request(
            "/administration/change",
            {"revision": 0, "kind": "appearance", "color": "#acde22"},
            403,
            clerk[1],
        )
        add = {"kind": "add", "name": "Conference projector", "tag": "av-105"}
        change(borrower, add, 403)
        change(clerk, add, 403, 2)
        change(clerk, add)
        change(clerk, add, 409)
        asset = int(sql("SELECT id FROM lending_assets WHERE tag='AV-105'"))
        issue = {"kind": "issue", "asset": asset, "revision": 0, "borrower": 3}
        change(root, issue, 404, 2)
        change(clerk, {**issue, "borrower": 9}, 422)
        change(clerk, {**issue, "borrower": 8}, 422)
        change(clerk, {**issue, "extra": 1}, 422)
        sql(
            "ALTER TABLE platform_history ADD CONSTRAINT reject_loan CHECK (detail->>'kind' <> 'lending') NOT VALID"
        )
        change(clerk, issue, 500)
        assert sql(f"SELECT count(*) FROM lending_loans WHERE asset_id={asset}") == "0"
        assert (
            sql("SELECT count(*) FROM platform_notifications WHERE recipient=3") == "0"
        )
        sql("ALTER TABLE platform_history DROP CONSTRAINT reject_loan")
        with ThreadPoolExecutor(max_workers=2) as pool:
            assert sorted(
                pool.map(lambda who: change(who, issue, None), [clerk, root])
            ) == [200, 409]
        assert "AV-105" in borrower[0].request("/administration/profile")
        assert "AV-105" not in clerk[0].request("/administration/profile")
        renew = {"kind": "renew", "asset": asset, "revision": 1}
        sql(
            "UPDATE platform_settings SET applications=jsonb_set(applications,'{lending,modules,renewals}','false')"
        )
        change(clerk, renew, 403)
        sql(
            "UPDATE platform_settings SET applications=jsonb_set(applications,'{lending,modules,renewals}','true')"
        )
        change(clerk, renew)
        change(clerk, {**renew, "revision": 2}, 409)
        assert (
            sql(
                f"SELECT due_on-(issued_at AT TIME ZONE 'UTC')::date FROM lending_loans WHERE asset_id={asset}"
            )
            == "14"
        )
        change(clerk, {"kind": "return", "asset": asset, "revision": 2})
        assert "AV-105" not in borrower[0].request("/administration/profile")
        assert (
            sql(f"SELECT returned_by FROM lending_loans WHERE asset_id={asset}") == "2"
        )
        items = json.loads(borrower[0].request("/administration/notifications"))[
            "items"
        ]
        assert len(items) == 3 and all(
            i["href"] == "/administration/profile#loans" for i in items
        )
        change(clerk, {**issue, "revision": 3})
        sql("UPDATE memberships SET active=false WHERE user_id=2 AND org_id=1")
        change(clerk, add, 403)
        sql("UPDATE memberships SET active=true WHERE user_id=2 AND org_id=1")
        sql("DELETE FROM platform_scoped_roles WHERE user_id=2")
        change(clerk, add, 403)
        sql(
            "UPDATE platform_settings SET applications=jsonb_set(applications,'{lending,enabled}','false')"
        )
        root[0].request("/lending/1", status=403)
        change(root, add, 403)
        hidden_feed = root[0].request(guide)
        assert title not in hidden_feed and "Equipment lending" not in hidden_feed
        sql(
            "UPDATE platform_settings SET applications=jsonb_set(applications,'{lending,enabled}','true')"
        )
        print(
            "PASS scoped lending, concurrent checkout, renewals, returns, receipts and rollback"
        )
        subprocess.run(
            ["npm", "test", "--", "--output=target/lending-results", "lending.spec.ts"],
            check=True,
            env={
                **os.environ,
                "DEMO_URL": base,
                "DEMO_PASSWORD": password,
                "LENDING_TEST": "1",
            },
        )


if __name__ == "__main__":
    verify()
