# Sandbox

**Code that agents write runs locked away from your files and the network, and your passwords never reach it.**

Category: [Trust and safety](README.md#trust-and-safety) · Status: In ordin 0.2.1 for Python and shell scripts. JavaScript isn't in it

## What you get

- Python and shell scripts written by agents run in ordin's sandbox. JavaScript is planned.
- No network of its own and no files except those in your work folder that the run is given.
- A shell script can reach only the web services the run is allowed to use.

## How it works

1. An agent writes code to do a job, such as bulk work on data.
2. ordin gives it only the files the job needs.
3. Results can be saved into your workspace. Your passwords never enter the sandbox.

## Good to know

- The [`sandbox/`](../../sandbox/) folder also holds a separate background service, `sandboxd`, for use with other AI assistants.

## See also

[Approvals and rules](approvals-and-rules.md) · [Code workspace](code-workspace.md)
