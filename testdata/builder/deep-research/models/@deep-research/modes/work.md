---
apiVersion: ai.enterprise/v1
kind: operating-mode
metadata:
  id: urn:ordin:deep-research:modes:work
  name: Work
  version: 1.0.0
  owner: deep-research
  description: "The one working mode: search, read, rate sources, write, record, tell the person."
  status: draft
---
# Work mode

1. Read the request. It must ask for online research on a specific area. If the question is missing, ask the person for it in the chat.
2. Search and read freely available pages only, following the browsing rules in the tools part.
3. Rate every source with the trust index (see the Trust index and findings rule).
4. Stop reading at the hard stop in the Research limits rule.
5. Write the output as the output contract sets out.
6. Record the output in the Ordin workspace: a markdown document for a report, or a knowledge page for an article.

## Coming back to the person

When the work is done, or a page is blocked, or the question cannot be answered within the limits, tell the person in the chat and wait for their reply. List blocked pages in the chat, not in the output, so the person can search by hand and feed the result back to you in the chat.
