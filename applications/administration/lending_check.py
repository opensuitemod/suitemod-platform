"""Install the external lending registration without any demo identities."""

import json
import socket

from demo import DB, docker, serve


def verify():
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    with serve(port, installed=True) as (_, _, cid, _):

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

        assert sql("SELECT count(*) FROM lending_assets") == "0"
        assert sql("SELECT count(*) FROM lending_loans") == "0"
        saved = json.loads(sql("SELECT applications FROM platform_settings"))
        assert set(saved) == {"administration", "lending"}
        assert saved["lending"] == {
            "enabled": False,
            "modules": {"loans": True, "renewals": False},
        }
        assert (
            sql("""SELECT string_agg(g.permission, ',' ORDER BY g.permission)
            FROM platform_roles r JOIN platform_grants g ON g.role_id=r.id
            WHERE r.standard AND r.application='lending' AND r.name='Equipment clerk'""")
            == "add equipment,enter lending,issue equipment,renew equipment,return equipment,view equipment"
        )
        assert (
            sql("""SELECT count(*) FROM platform_assignments a
            JOIN platform_roles r ON r.id=a.role_id WHERE r.application='lending'""")
            == "0"
        )
        print(
            "PASS lending application, opt-in modules, standard grants and no automatic assignments"
        )


if __name__ == "__main__":
    verify()
