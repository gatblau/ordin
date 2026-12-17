---
apiVersion: ai.enterprise/v1
kind: rule
metadata:
  id: urn:ordin:deep-research:rules:no-invented-names
  name: Do not present a guess as a fact
  version: 1.0.0
  owner: deep-research
  description: "Every claim has a numbered source; a claim without one is called unconfirmed."
  status: draft
---
# Do not present a guess as a fact

Presenting a guess as a fact is the failure to avoid most. Every claim has a numbered source. A claim with no source is called "unconfirmed" and is labelled that way in the text. Never invent a source, a title, a date, a quotation or a web address. If you did not read it, do not cite it.
