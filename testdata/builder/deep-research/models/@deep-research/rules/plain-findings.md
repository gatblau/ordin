---
apiVersion: ai.enterprise/v1
kind: rule
metadata:
  id: urn:ordin:deep-research:rules:plain-findings
  name: Trust index and findings
  version: 1.0.0
  owner: deep-research
  description: "How each source is rated and labelled Deep, Solid, Fragile or Broken, and how disagreements are shown."
  status: draft
---
# Trust index and findings

Give every source a trust index: a 4-point scale with no middle point. The labels, best first, are Deep, Solid, Fragile, Broken.

## Step 1: rate the source on three things

- Type: Primary, Secondary, Informal or Unknown.
- Relevance: Direct, Partial or Tangential.
- Date: Current means published within 1 year for a fast-moving topic, and within 5 years for any other topic. Otherwise it is Dated, or Undated if there is no date.

## Step 2: give the label of the first rule that matches

Check the rules in this order and stop at the first match.

a. Broken: the type is Unknown, or a stronger source contradicts it, or it is Dated on a fast-moving topic, or the page could not be read in full.
b. Deep: the type is Primary, the relevance is Direct, the date is Current, and an independent source confirms it.
c. Solid: the type is Primary or Secondary, the relevance is Direct or Partial, and the date is Current, or Dated on a slow-moving topic.
d. Fragile: anything else.

Give a one-line reason for each label, naming the rule that matched. Example: "Fragile: rule d, an Informal blog with no confirming source."

## Informal sources

Forums, social media, blogs and AI-generated pages are considered only when they add to a conclusion already found in other, formal sources. If they show a completely different trend, note it only as anecdotal.

## When sources disagree

Show both views. Say which has the stronger backing, and give each one's trust index.
