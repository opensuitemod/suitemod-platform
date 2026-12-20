# Local Administration preview

From the extracted folder run `python3 preview.py`. Use a Linux x86_64 Docker Engine 28 or later with Compose v2 or later on a local Unix socket and Python 3.10+. The first launch may download Debian and PostgreSQL. Only the application port is published on [loopback](https://docs.docker.com/engine/network/port-publishing/). The [database health check](https://docs.docker.com/compose/how-tos/startup-order/) runs before migrations.

The launcher prefers port 8134 and selects another free loopback port if needed. It prints the address, a demo account and a temporary password after sign-in is reachable. Press Ctrl+C to discard the containers and database. Use `python3 preview.py --check` to start on a free port and exit after checking the sign-in page. A forced shutdown may leave containers behind. Use the cleanup command printed at startup for that project only.

This is a local development build with sample administrators and an in-memory database. Never load real data or expose it publicly. There is no upgrade, backup, TLS or persistent operations policy. Keep the archive local.

The preview uses private file delivery and no external identity provider. The sign-in form asks for the temporary password. An enrolled account then needs its authenticator code. Use the printed localhost URL to try browser passkeys.
