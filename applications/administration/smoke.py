"""HTTP checks against the demo process and its own temporary PostgreSQL instance."""

import json
import re
import subprocess
from concurrent.futures import ThreadPoolExecutor
from http.cookiejar import CookieJar
from urllib.error import HTTPError
from urllib.parse import urlencode
from urllib.request import HTTPCookieProcessor, Request, build_opener


class Client:
    def __init__(self, base, origin=None):
        self.base = base
        self.origin = origin or base
        self.jar = CookieJar()
        self.opener = build_opener(HTTPCookieProcessor(self.jar))

    def request(self, path, form=None, status=200, csrf=None, headers=None):
        body = urlencode(form).encode() if form is not None else None
        req = Request(
            self.base + path,
            data=body,
            headers={"Referer": self.origin + "/", **(headers or {})},
        )
        if form is not None and path in (
            "/administration/change",
            "/lending/change",
            "/administration/directory",
            "/administration/notifications",
        ):
            key = "change" if path.endswith("change") else "filter"
            req.data = json.dumps(
                form
                if path.endswith("/notifications") or path == "/lending/change"
                else {key: form}
            ).encode()
            req.add_header("Content-Type", "application/json")
            if csrf:
                req.add_header("X-CSRF-TOKEN", csrf)
            req.add_header("Accept", "application/json")
        try:
            response = self.opener.open(req, timeout=15)
        except HTTPError as e:
            response = e
        with response:
            data = response.read().decode()
            if status is None:
                return response.status
            if response.status != status:
                raise AssertionError((path, response.status, status))
            return data

    def login(self, email, password):
        page = self.request("/")
        return self.request(
            "/login", {"_token": token(page), "email": email, "password": password}
        )


def token(page):
    return re.search(r'name="_token" value="([^"]+)"', page)[1]


def check(base, password, cid, *, admin=False):
    def sql(statement):
        return subprocess.check_output(
            [
                "docker",
                "exec",
                cid,
                "psql",
                "-XAt",
                "-v",
                "ON_ERROR_STOP=1",
                "-q",
                "-U",
                "postgres",
                "-d",
                "suitemod_staff_test",
                "-c",
                statement,
            ],
            text=True,
        ).strip()

    if admin:
        return check_panel(sql, base, password)

    def history():
        return sql(
            "SELECT revision || '/' || export::text || '/' || "
            "(SELECT count(*) FROM export_history) FROM organizations WHERE id=1"
        )

    client = Client(base)
    path = "/staff/1"
    csv = path + "/directory.csv"
    change = path + "/exports"
    assert "Sign in" in client.request(csv)
    client.request(
        "/login", {"email": "avery@example.test", "password": password}, status=403
    )
    assert "Sign-in failed" in client.login("avery@example.test", "incorrect")
    page = client.login("avery@example.test", password)
    assert "Amira Patel" in page and "Nora Chen" not in page
    assert "body" in client.request("/staff.css")
    rows = client.request(csv)
    assert "Amira Patel" in rows and "Nora Chen" not in rows
    summit = client.request("/staff/2")
    assert "Nora Chen" in summit and "Amira Patel" not in summit
    assert "Disable exports" not in summit
    client.request("/staff/2/directory.csv", status=403)
    client.request("/staff/999", status=404)
    print("PASS login, CSRF, scoped rows and disabled exports")
    sql(
        "DELETE FROM direct_grants WHERE org_id=1 AND user_id=1 AND permission='enter staff'"
    )
    remaining = client.request("/staff")
    assert "Nora Chen" in remaining and "Harbor Works" not in remaining
    client.request(path, status=403)
    client.request(csv, status=403)
    sql("UPDATE memberships SET active=false WHERE org_id=2 AND user_id=1")
    client.request("/staff", status=403)
    sql("UPDATE memberships SET active=true WHERE org_id=2 AND user_id=1")
    sql("INSERT INTO direct_grants VALUES (1,1,'enter staff')")
    print("PASS navigation and direct links after loss of entry")
    reader = Client(base)
    page2 = reader.login("sam@example.test", password)
    assert "Amira Patel" in page2 and "Export CSV" not in page2
    reader.request("/staff/2", status=404)
    reader.request(csv, status=403)
    reader.request(
        change, {"_token": token(page2), "revision": 0, "enabled": "false"}, status=403
    )
    assert history() == "0/true/0"
    print("PASS profile with entry only and rejected write")
    old = {"_token": token(page), "revision": 0, "enabled": "false"}
    client.request(change, {"revision": 0, "enabled": "false"}, status=403)
    client.request(change, {**old, "enabled": "true"})
    assert history() == "0/true/0"
    sql("DELETE FROM role_grants WHERE org_id=1 AND permission='export staff'")
    client.request(csv, status=403)
    assert "Amira Patel" in client.request(path)
    sql("INSERT INTO direct_grants VALUES (1,1,'export staff')")
    assert "Amira Patel" in client.request(csv)
    sql(
        "DELETE FROM direct_grants WHERE org_id=1 AND permission='manage staff exports'"
    )
    client.request(change, old, status=403)
    assert history() == "0/true/0"
    sql("INSERT INTO direct_grants VALUES (1,1,'manage staff exports')")
    print("PASS same-session revocation, independent direct grant and stale authority")
    # Make the audit write fail and ensure that the preceding settings edit rolls back.
    sql("ALTER TABLE export_history ADD CONSTRAINT demo_reject CHECK (revision < 0)")
    client.request(change, old, status=500)
    assert history() == "0/true/0"
    sql("ALTER TABLE export_history DROP CONSTRAINT demo_reject")
    print("PASS rollback on failed audit insert")
    other = Client(base)
    page3 = other.login("avery@example.test", password)

    def save(pair):
        session, data = pair
        return session.request(change, data, status=None)

    with ThreadPoolExecutor(max_workers=2) as pool:
        codes = list(
            pool.map(save, [(client, old), (other, {**old, "_token": token(page3)})])
        )
    assert sorted(codes) == [200, 409], codes
    assert history() == "1/false/1"
    assert sql("SELECT actor_id FROM export_history") == "1"
    client.request(csv, status=403)
    client.request(change, old, status=409)
    sql("UPDATE organizations SET reports=false WHERE id=1")
    client.request(change, {**old, "revision": 1, "enabled": "true"}, status=422)
    assert history() == "1/false/1"
    sql("UPDATE organizations SET reports=true WHERE id=1")
    client.request(change, {**old, "revision": 1, "enabled": "true"})
    assert history() == "2/true/2"
    assert "Amira Patel" in client.request(csv)
    print("PASS concurrent edits, stale form, audit history, disable and restore")
    for statement, undo in [
        (
            "UPDATE users SET active=false WHERE id=1",
            "UPDATE users SET active=true WHERE id=1",
        ),
        (
            "UPDATE memberships SET eligible=false WHERE user_id=1 AND org_id=1",
            "UPDATE memberships SET eligible=true WHERE user_id=1 AND org_id=1",
        ),
        (
            "UPDATE organizations SET directory=false WHERE id=1",
            "UPDATE organizations SET directory=true WHERE id=1",
        ),
    ]:
        sql(statement)
        client.request(csv, status=403)
        sql(undo)
    assert "Administration" not in client.request(path)
    client.request("/administration", status=404)
    client.request("/logout", {"_token": token(client.request(path))})
    assert "Sign in" in client.request(path)
    print("PASS inactive identity, eligibility, prerequisite checks and logout")


def check_panel(sql, base, password):
    client = Client(base)
    reader = Client(base)
    reader.request("/staff", status=404)
    form = reader.request("/administration/users")
    assert "Sign in" in form
    reader.request(
        "/administration/login",
        {"email": "sam@example.test", "password": password, "_token": token(form)},
        status=403,
    )
    assert "Set up a user profile" not in reader.request("/administration/guidance")
    page = client.request(
        "/administration/login",
        {
            "email": "avery@example.test",
            "password": password,
            "_token": token(client.request("/administration")),
        },
    )
    feed = json.loads(client.request("/administration/guidance"))
    assert feed["updates"].strip()
    assert feed["releases"][0]["id"] == "profile-tour"
    client.request("/administration/home")
    client.request("/administration/home")
    assert sql("SELECT count(*) FROM guidance_notices WHERE actor_id=1") == "1"
    contexts = [item for guide in feed["guides"] for item in guide["contexts"]]
    assert len(contexts) == len(set(contexts))
    assert set(contexts) == {
        "organizations",
        "organizations/view",
        "security",
        "authentication",
        "delivery",
        "troubleshooting",
        "profile",
        "activity",
        "staff",
        "home",
        "users",
        "users/create",
        "users/view",
        "users/edit",
        "users/access",
        "roles",
        "roles/create",
        "roles/view",
        "roles/edit",
        "roles/permissions",
        "applications",
        "appearance",
    }
    assert "Maya Chen" not in page and "Staff directory" in page
    assert "Amira Patel" in client.request("/staff/1")
    assert "Amira Patel" not in client.request("/staff/2")
    client.request("/staff/2/directory.csv", status=403)
    client.request("/staff/999", status=404)
    sql("UPDATE memberships SET eligible=false WHERE user_id=1")
    assert "Staff directory" not in client.request("/administration/home")
    assert "before exporting" not in client.request("/administration/guidance")
    assert "staff-export" not in client.request("/administration/guidance")
    client.request("/staff/1", status=403)
    client.request("/staff/1/directory.csv", status=403)
    sql("UPDATE memberships SET eligible=true WHERE user_id=1")
    for suffix in [
        "home",
        "users",
        "users/create",
        "help?guide=profile",
        "whats-new",
        "users/3/view",
        "users/3/edit",
        "users/3/access",
        "security",
        "authentication",
        "delivery",
        "troubleshooting",
        "profile",
        "organizations",
        "organizations/1/view",
        "activity",
        "roles",
        "roles/create",
        "roles/4/view",
        "roles/4/edit",
        "roles/4/permissions",
        "appearance",
        "applications",
    ]:
        assert "Administration" in client.request("/administration/" + suffix)
    client.request("/administration/roles/999/edit", status=404)
    client.request("/administration/users/999/access", status=404)
    csrf = token(client.request("/administration/login"))

    inbox = "/administration/notifications"
    initial = json.loads(client.request(inbox))
    assert initial["unread"] == 2 and len(initial["items"]) == 3
    newest = initial["items"][0]["id"]
    assert len(json.loads(client.request(inbox + "?before=" + newest))["items"]) == 2
    client.request(inbox, {"action": "dismiss", "id": newest}, 403)
    client.request("/administration/external", {"_token": csrf}, 404)
    listing = {
        "resource": "users",
        "query": "",
        "page": 0,
        "sort": "",
        "filter": "",
        "descending": False,
    }
    endpoint = "/administration/directory"

    def read(**options):
        return json.loads(client.request(endpoint, {**listing, **options}, csrf=csrf))

    assert len(read()["rows"]) == 10 and read()["total"] == 11
    assert read(page=1)["rows"][0]["name"] == "Liam Davis"
    assert read(query="receiving clerk")["total"] == 2
    assert not read()["rows"][0]["editable"]
    assert read(query="maya")["rows"][0]["editable"]
    assert not any(
        row["editable"] for row in read(resource="roles", filter="standard")["rows"]
    )
    assert read(filter="inactive")["total"] == 1
    assert (
        read(resource="roles", filter="custom", sort="assigned", descending=True)[
            "total"
        ]
        > 0
    )
    ascending = read(sort="name")["rows"]
    assert ascending == sorted(ascending, key=lambda row: row["name"].lower())
    assert (
        read(sort="name", descending=True)["rows"][0]
        == read(sort="name", page=1)["rows"][0]
    )
    assert read(query="%")["total"] == 0
    client.request(endpoint, {**listing, "sort": "unknown"}, status=422, csrf=csrf)
    client.request(endpoint, listing, status=403)

    def post(data, status):
        client.request(
            "/administration/change", {"revision": 0, **data}, status=status, csrf=csrf
        )

    change = {"kind": "appearance", "color": "#123456"}
    client.request("/administration/change", change, status=403)
    post({"kind": "set_active", "id": 1, "active": False}, 403)
    post({"kind": "set_active", "id": 3, "active": False, "revision": 1}, 409)
    post({"kind": "set_active", "id": 3, "active": True}, 409)
    post({"kind": "set_active", "id": 999, "active": False}, 404)
    post({"kind": "access", "id": 1, "roles": [], "direct": []}, 403)
    post({"kind": "access", "id": 3, "roles": [1], "direct": []}, 403)
    sql("""INSERT INTO platform_roles(id,name,application,standard)
        VALUES (9200,'Outside reviewer','detached',false)""")
    post({"kind": "access", "id": 3, "roles": [9200], "direct": []}, 403)
    sql("INSERT INTO platform_assignments VALUES(3,9200)")
    post(
        {
            "kind": "membership",
            "org": 1,
            "member": {
                "id": 3,
                "active": True,
                "roles": [],
                "direct": [],
                "scoped": [9200],
            },
        },
        403,
    )
    sql("DELETE FROM platform_assignments WHERE role_id=9200")
    sql("DELETE FROM platform_roles WHERE id=9200")
    print("PASS unavailable roles cannot be newly assigned or copied across scopes")
    post(
        {"kind": "access", "id": 3, "roles": [], "direct": ["manage role grants"]}, 422
    )
    post({"kind": "permissions", "id": 1, "permissions": []}, 403)
    post({"kind": "delete_role", "id": 4}, 409)
    post({**change, "revision": 5}, 409)
    settings = json.loads(sql("SELECT applications FROM platform_settings"))
    settings["administration"]["enabled"] = False
    post({"kind": "applications", "settings": settings}, 422)
    settings["administration"]["enabled"] = True
    settings["inventory"]["modules"]["counts"] = False
    post({"kind": "applications", "settings": settings}, 422)
    sql("ALTER TABLE platform_history ADD CONSTRAINT reject_change CHECK (id<0)")
    post(change, 500)
    post({"kind": "access", "id": 3, "roles": [2], "direct": []}, 500)
    assert sql("SELECT count(*) FROM platform_notifications WHERE recipient=3") == "0"
    assert (
        sql(
            "SELECT count(*) FROM platform_operations WHERE status=500 AND area='Administration changes'"
        )
        == "2"
    )
    assert "Administration changes" in client.request("/administration/troubleshooting")
    assert sql("SELECT color FROM platform_settings") == "#2456dc"
    sql("ALTER TABLE platform_history DROP CONSTRAINT reject_change")
    sql("DELETE FROM platform_grants WHERE role_id=1 AND permission='update users'")
    client.request("/administration/users/3/view", status=403)
    client.request("/administration/roles/4/view", status=403)
    post({"kind": "set_active", "id": 3, "active": False}, 403)
    client.request("/administration/users", status=403)
    client.request("/administration/guidance", status=403)
    client.request("/administration/help?guide=profile", status=403)
    client.request(endpoint, listing, status=403, csrf=csrf)
    client.request("/staff/1", status=403)
    client.request("/staff/1/directory.csv", status=403)
    post(change, 403)
    sql("INSERT INTO platform_grants VALUES (1,'update users')")
    assert sql("SELECT count(*) FROM platform_assignments WHERE user_id=3") == "2"
    assert sql("SELECT count(*) FROM platform_history") == "0"
    sql(
        "INSERT INTO platform_history(actor_id,subject_id,action) VALUES(1,3,'Old entry for Maya')"
    )
    sql(
        "INSERT INTO platform_history(actor_id,subject_id,action) SELECT 1,2,'Other entry '||i FROM generate_series(1,101) i"
    )
    account = client.request("/administration/users/3/access")
    assert "Old entry for Maya" in account and "Other entry" not in account
    home = client.request("/administration/home")
    assert (
        "Other entry 101" in home
        and "Other entry 96" in home
        and "Other entry 95" not in home
    )
    sql(
        "DELETE FROM platform_history WHERE action LIKE 'Other entry %' OR action='Old entry for Maya'"
    )
    print(
        "PASS original routes, missing IDs, grant revocation, protected records, rollback and module dependencies"
    )
    # Exercise the same endpoints a delegate could reach using a direct request.
    delegate = Client(base)
    sql("INSERT INTO platform_delegation VALUES(4,'[]','[1]')")
    delegate.request(
        "/administration/login",
        {
            "email": "rafael@northline.test",
            "password": password,
            "_token": token(delegate.request("/administration")),
        },
    )
    dcsrf = token(delegate.request("/administration/login"))
    delegate.request(endpoint, listing, 403, csrf=dcsrf)
    delegate.request("/administration/troubleshooting", status=403)
    assert json.loads(delegate.request(inbox))["items"] == []
    for action in ["read", "unread", "dismiss"]:
        delegate.request(inbox, {"action": action, "id": newest}, 404, csrf=dcsrf)
    delegate.request(inbox, {"action": "all", "id": newest}, csrf=dcsrf)
    delegate.request(inbox, {"action": "email", "enabled": True}, 422, csrf=dcsrf)
    assert initial == json.loads(client.request(inbox))
    assert "Investigate an operational failure" not in delegate.request(
        "/administration/guidance"
    )
    assert "Warehouse lead" in delegate.request("/administration/profile")
    sql(
        "INSERT INTO platform_notifications(recipient,category) SELECT 4,'access' FROM generate_series(1,21)"
    )
    first = json.loads(delegate.request(inbox))
    assert first["more"] and len(first["items"]) == 20 and first["unread"] == 21
    remaining = json.loads(
        delegate.request(inbox + "?before=" + first["items"][-1]["id"])
    )
    assert not remaining["more"] and len(remaining["items"]) == 1
    sql("INSERT INTO platform_notifications(recipient,category) VALUES(4,'membership')")
    delegate.request(
        inbox, {"action": "all", "id": first["items"][0]["id"]}, csrf=dcsrf
    )
    assert json.loads(delegate.request(inbox + "?count")) == {"unread": 1}
    assert initial == json.loads(client.request(inbox))
    print("PASS inbox isolation, paging and a new arrival while marking all read")
    delegate.request("/administration/delivery", status=403)
    delegate.request("/administration/authentication", status=403)
    member = {"id": 2, "roles": [], "direct": [], "scoped": [], "active": False}
    for attempted in [
        {"kind": "membership", "org": 2, "member": member},
        {
            "kind": "membership",
            "org": 1,
            "member": {**member, "direct": ["export staff"]},
        },
        {"kind": "membership", "org": 1, "member": {**member, "id": 1}},
        {"kind": "delegate", "id": 3, "powers": ["access"], "organizations": []},
        {"kind": "set_active", "id": 3, "active": False},
        {"kind": "sync"},
    ]:
        delegate.request(
            "/administration/change", {"revision": 0, **attempted}, 403, csrf=dcsrf
        )
    sql("DELETE FROM platform_delegation WHERE user_id=4")
    delegate.request("/administration/organizations", status=403)
    delegate.request(inbox, status=403)
    delegate.request(inbox, {"action": "all", "id": newest}, 403, csrf=dcsrf)
    # Deliberately drift a package role. A same-name custom role must block synchronization.
    sql("UPDATE platform_roles SET standard=false WHERE id=2")
    post({"kind": "sync"}, 409)
    sql("UPDATE platform_roles SET standard=true WHERE id=2")
    sql("DELETE FROM platform_grants WHERE role_id=2 AND permission='count stock'")
    before = sql(
        "SELECT string_agg(permission,',' ORDER BY permission) FROM platform_grants WHERE role_id=4"
    )
    assert "count stock" in client.request("/administration/applications")
    post({"kind": "sync"}, 200)
    assert (
        sql(
            "SELECT count(*) FROM platform_grants WHERE role_id=2 AND permission='count stock'"
        )
        == "1"
    )
    assert before == sql(
        "SELECT string_agg(permission,',' ORDER BY permission) FROM platform_grants WHERE role_id=4"
    )
    assert (
        sql(
            "SELECT detail->'before'->0->>'role' FROM platform_history WHERE action='Synchronized standard roles'"
        )
        == "Stock counter"
    )
    print(
        "PASS delegated command scope, synchronized standard roles and preserved custom grants"
    )
    # A read-only reviewer sees sources and history, but cannot change profiles or roles.
    sql("""INSERT INTO platform_delegation VALUES(4,'["review"]','[]')""")
    delegate.request("/administration/users/3/access")
    delegate.request("/administration/activity")
    delegate.request("/administration/users/create", status=403)
    delegate.request("/administration/roles/4/edit", status=403)
    delegate.request(
        "/administration/change",
        {"revision": 1, "kind": "access", "id": 3, "roles": [], "direct": []},
        403,
        csrf=dcsrf,
    )
    delegate.request(
        "/administration/change",
        {"revision": 1, "kind": "permissions", "id": 4, "permissions": []},
        403,
        csrf=dcsrf,
    )
    sql("DELETE FROM platform_delegation WHERE user_id=4")
    print("PASS read-only reviewer boundaries")
    # Preserve dormant data while editing active assignments. Once revoked,
    # an unavailable package cannot be granted again by replaying saved IDs.
    sql("""INSERT INTO platform_roles(id,name,application,standard)
        VALUES(9201,'Offline editor','detached',false);
        INSERT INTO platform_assignments VALUES(10,9201);
        INSERT INTO platform_direct VALUES(10,'edit detached')""")
    dormant = {
        "kind": "access",
        "id": 10,
        "roles": [5, 9201],
        "direct": ["edit detached"],
    }
    revision = int(sql("SELECT revision FROM platform_settings"))
    post({**dormant, "revision": revision}, 200)
    assert (
        sql(
            "SELECT count(*) FROM platform_assignments WHERE user_id=10 AND role_id=9201"
        )
        == "1"
    )
    assert (
        sql(
            "SELECT count(*) FROM platform_direct WHERE user_id=10 AND permission='edit detached'"
        )
        == "1"
    )
    cleared = {
        "kind": "access",
        "id": 10,
        "roles": [5],
        "direct": [],
        "revision": revision + 1,
    }
    post(cleared, 200)
    post({**dormant, "direct": [], "revision": revision + 2}, 403)
    post({**dormant, "roles": [5], "revision": revision + 2}, 422)
    sql("DELETE FROM platform_roles WHERE id=9201")
    print("PASS dormant role and permission retention, removal and replay refusal")
