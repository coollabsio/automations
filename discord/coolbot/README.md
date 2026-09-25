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

To enable Orbit task creation, set `ORBIT_API_URL` to the Orbit origin and
`ORBIT_API_TOKEN` to a token with write access. Set `ORBIT_PROJECT_ID` for one
fixed project, or set `ORBIT_PROJECTS` to a JSON object of display names and
project IDs, for example
`{"Coolify":"project-uuid-1","Orbit":"project-uuid-2"}`. Do not set both.
The token must have write access to every listed project. When you add a project,
create a new token that covers the full list; existing token scopes cannot be edited.
Authorized moderators
can use **Apps > Create Orbit task** on a Discord message. If more than one
project is configured, Coolbot shows a private project menu before it creates
the task. The selected message text and Discord URL are sent to Orbit. When a
new task is created, Coolbot replies to the message in public so the author
knows the team tracks it. The reply contains no Orbit links or other internal details.

Deployment instructions are in [`coolify/README.md`](coolify/README.md).
