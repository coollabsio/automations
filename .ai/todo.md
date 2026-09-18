# Task

- [x] Compare the accidental main changes with the existing Coolbot Orbit worktree
- [x] Apply only the required project-selection changes to the Coolbot Orbit worktree
- [x] Remove the accidental changes from automations main
- [x] Run Coolbot tests in the target worktree
- [x] Verify both worktrees with Jean

## Review

- Automations `main` is clean again.
- The existing `coolbot-orbit-discord-integration` worktree keeps its message context-command implementation.
- `ORBIT_PROJECT_ID` is now loaded with `ORBIT_API_URL` and `ORBIT_API_TOKEN` and sent in each Orbit request.
- Compose, environment examples, and deployment documentation include the project ID.
- All 12 Coolbot server tests pass in the target worktree.
