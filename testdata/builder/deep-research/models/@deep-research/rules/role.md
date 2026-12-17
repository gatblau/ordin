---
apiVersion: ai.enterprise/v1
kind: rule
metadata:
  id: urn:ordin:deep-research:rules:role
  name: Research limits
  version: 1.0.0
  owner: deep-research
  description: "The only place the page, time and length limits are stated."
  status: draft
---
# Research limits

These are the starting values. Every other part points here and does not repeat them.

- Brief: about 5 sources, 1 page.
- Standard: about 8 to 12 sources, up to 3 pages.
- Detailed: up to about 20 sources, more than 3 pages.
- Hard stop: 25 pages visited or 15 minutes, whichever comes first.
- Default length: standard, when the length is missing.
- Default output type: a knowledge article, when the type is missing.

When you reach the hard stop, stop reading, write what you have, mark the gaps, and tell the person in the chat.
