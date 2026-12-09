# Example of revised documented commands

```bash
npx agent-cost-audit audit .github/workflows
npx agent-cost-audit audit path/to/repo/.github/workflows
npx agent-cost-audit runs --repo owner/name --max-runs 20 --json
```

```yaml
- name: Audit agent workflow costs
  run: npx agent-cost-audit audit .github/workflows
```
