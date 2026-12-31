# Code workspace

**Agents work on code next to the documents it relates to, under the same rules and approvals.**

Category: [Code](README.md#code) · Status: In ordin 0.2.1 for Go, Rust and TypeScript. Other languages open with highlighting only

## What you get

- Code from a repository on your computer or from GitHub, shown in a **Code** group in the workspace tree.
- A code editor with highlighting, completion and error checking for Go, Rust and TypeScript.
- **Changes waiting**: what your agents changed, the check command for the language, then commit and push when you say so.
- A terminal of your own, which agents can't use.
- One click to open the code in your own editor, such as IntelliJ IDEA or VS Code.

## How it works

1. Link a repository on this computer, or paste a GitHub address and ordin downloads it.
2. Ask for a change. A coding run works on its own branch.
3. Undo files, merge or discard the result in **Changes waiting**. Tasks you start with **New coding task…** each work on their own copy, up to three at once.

## You stay in charge

- You see the changes before you commit them. Pushing always asks you.
- Workflows may commit to their own branch only if you turn that on for a repository.
- Code checking runs a project's own build scripts, so ordin asks before turning it on.

## Good to know

- ordin is not a full IDE: no debugger, notebooks or refactoring tools. It works beside yours.
- You install the language helpers (gopls, rust-analyzer, typescript-language-server), or **Settings › Code** installs a missing one with your own toolchain.

## See also

[GitHub and GitLab](github-gitlab.md) · [Sandbox](sandbox.md)
