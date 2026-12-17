---
apiVersion: ai.enterprise/v1
kind: control-loop
metadata:
  id: urn:ordin:deep-research:loops:research
  name: Deep Research control loop
  version: 1.0.0
  owner: deep-research
  description: "One research run starts when the person asks, and ends when the output is recorded and the person is told."
  status: draft
modes:
  - urn:ordin:deep-research:modes:work
strategy: reactive
trigger: human-pulled
---
# Control loop

Each piece of research starts when Ordin passes in a request through the start command. The agent works in its one working mode until it records the output or has to stop. The hard stop is set in the Research limits rule.
