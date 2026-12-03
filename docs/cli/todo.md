# Todo Module

The `todo` module reads and updates plain-text Markdown task lists under `$CHUQIN_DIR/Todo/`.

## Commands

- `chuqin todo` / `chuqin todo list [--scope my-day|inbox|important|planned|all|completed] [--list <id>] [--json]`
- `chuqin todo add <title> [--list <id>] [--today] [--important] [--due YYYY-MM-DD] [--notes <text>] [--dir <path>]`
- `chuqin todo done <id>`
- `chuqin todo reopen <id>`
- `chuqin todo remove <id>`
- `chuqin todo archive`
- `chuqin todo lists`
