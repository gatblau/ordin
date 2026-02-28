# Unsafe diagram

A diagram whose label holds a script and whose node links to a script address. It is drawn without either.

```mermaid
flowchart LR
  A["<script>window.__unsafe = 1</script>Start"] --> B[End]
  click B "javascript:alert(1)"
```

The paragraph after the diagram.
