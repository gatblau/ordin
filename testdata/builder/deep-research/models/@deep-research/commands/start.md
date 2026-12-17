---
apiVersion: ai.enterprise/v1
kind: command
metadata:
  id: urn:ordin:deep-research:commands:start
  name: Start research
  version: 1.0.0
  owner: deep-research
  description: Starts one run of the Deep Research skill.
  status: draft
argument-hint: "question, report or article, length, sources to include or avoid"
inputs:
  - hint: The area to research online
    kind: long-text
    label: Question
    name: question
    required: true
  - choices:
      - report
      - article
    kind: choice
    label: Output type
    name: output_type
    required: false
  - choices:
      - brief
      - standard
      - detailed
    kind: choice
    label: Length
    name: length
    required: false
  - kind: long-text
    label: Sources to include
    name: include_sources
    required: false
  - kind: long-text
    label: Sources to avoid
    name: avoid_sources
    required: false
title: Start research
---
This command starts one run of the Deep Research skill. The question is required.

Question: ${input:question}
Output type: ${input:output_type}
Length: ${input:length}
Sources to include: ${input:include_sources}
Sources to avoid: ${input:avoid_sources}

If the output type or length is empty, use the defaults in the Research limits rule.
