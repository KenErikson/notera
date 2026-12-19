Read [PLAN.md](PLAN.md) before making changes. Unless the user explicitly requests otherwise, every change should advance the tablet-first playing experience described there. Preserve the Rust and Laravel Rust direction and check the relevant plan criteria when verifying changes.

Commit and push changes frequently as coherent, verified units of work. Leave unrelated changes out of each commit.

After every push, run `systemctl --user start notera-deploy.service` and verify that `~/.local/share/notera/current` points to the main revision and `/login` responds on port 8000.
