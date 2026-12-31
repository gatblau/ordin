# Jira

**Keep the tickets you work on in your workspace. Later, hand work over on a ticket.**

Category: [Teamwork](README.md#teamwork) · Status: In ordin 0.2.1 for linking tickets. Handovers on a ticket aren't in it

## What you get

- *Planned:* a handover can travel on a Jira ticket. ordin adds the note and the results to the ticket and assigns it to the next person.
- *Planned:* the next person's ordin finds the ticket and shows it as handed to them. Accepting starts a workspace that already links the ticket.
- Link any Jira ticket to a workspace. Its description, comments, attachments and related tickets become items Ordin and the agents can read.
- When the ticket changes in Jira, the workspace shows it as changed. Nothing you have locally is overwritten.

## How it works

1. Connect Jira with an API token you create in your own Atlassian account. If your organisation has set up an Atlassian sign-in, you can use that instead.
2. Paste a ticket's address under **Add to this workspace**.
3. Ask Ordin or an agent about the ticket.

## You stay in charge

- Nothing is written to Jira without your approval.
- Removing a linked ticket removes your local copy only. Nothing in Jira changes.

## Good to know

- Jira Cloud only for now.
- Jira is not offered on the [ordin server](own-server.md).
- Agents can also use Jira as a tool through an MCP connection, as before.

## See also

[Handovers](handovers.md) · [Lifecycles](lifecycles.md) · [Confluence](confluence.md)
