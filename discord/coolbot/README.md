# coolBot

A Discord bot, Modmail bot, website, documentation, and internal dashboard built for the coolLabs community.

## Development

Create the local environment file:

```sh
cp apps/server/.env.example apps/server/.env
```

Add the required bot tokens to `apps/server/.env`, then run:

```sh
task dev
```

To enable Orbit task creation, also set `ORBIT_API_URL` to the Orbit origin and
`ORBIT_API_TOKEN` to a token with write access, and `ORBIT_PROJECT_ID` to the
target project. Authorized
moderators can then use the **Apps > Create Orbit task** action on a Discord
message. The selected message text and its Discord URL are sent to Orbit.

Deployment instructions are in [`coolify/README.md`](coolify/README.md).
