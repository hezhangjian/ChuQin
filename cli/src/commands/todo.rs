use anyhow::{Result, anyhow};
use chuqin_core::AppContext;
use chuqin_todo::{CreateTaskInput, Scope, TodoStatus, TodoStore, UpdateTaskInput};
use clap::{Args, Subcommand, ValueEnum};

#[derive(Args, Debug)]
pub struct TodoCommand {
    #[command(subcommand)]
    pub command: Option<TodoSubcommand>,
}

#[derive(Subcommand, Debug)]
pub enum TodoSubcommand {
    Add(AddArgs),
    Archive,
    Done(TaskIdArgs),
    List(ListArgs),
    Lists,
    Note(NoteArgs),
    Remove(TaskIdArgs),
    RenameList(RenameListArgs),
    Reopen(TaskIdArgs),
    Show(TaskIdArgs),
    Status(StatusArgs),
}

#[derive(Clone, Copy, Debug, Default, ValueEnum)]
pub enum ScopeArg {
    All,
    Completed,
    Important,
    Inbox,
    #[default]
    MyDay,
    Planned,
    Waiting,
}

impl From<ScopeArg> for Scope {
    fn from(value: ScopeArg) -> Self {
        match value {
            ScopeArg::All => Scope::All,
            ScopeArg::Completed => Scope::Completed,
            ScopeArg::Important => Scope::Important,
            ScopeArg::Inbox => Scope::Inbox,
            ScopeArg::MyDay => Scope::MyDay,
            ScopeArg::Planned => Scope::Planned,
            ScopeArg::Waiting => Scope::Waiting,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, ValueEnum)]
pub enum StatusArg {
    #[default]
    Active,
    Cancelled,
    Done,
    Paused,
    Waiting,
}

impl From<StatusArg> for TodoStatus {
    fn from(value: StatusArg) -> Self {
        match value {
            StatusArg::Active => TodoStatus::Active,
            StatusArg::Cancelled => TodoStatus::Cancelled,
            StatusArg::Done => TodoStatus::Done,
            StatusArg::Paused => TodoStatus::Paused,
            StatusArg::Waiting => TodoStatus::Waiting,
        }
    }
}

#[derive(Args, Debug)]
pub struct AddArgs {
    pub title: String,
    #[arg(long)]
    pub dir: Option<String>,
    #[arg(long)]
    pub due: Option<String>,
    #[arg(long)]
    pub important: bool,
    #[arg(short, long)]
    pub list: Option<String>,
    #[arg(short, long)]
    pub notes: Option<String>,
    #[arg(long, value_enum, default_value_t = StatusArg::Active)]
    pub status: StatusArg,
    #[arg(long)]
    pub today: bool,
}

#[derive(Args, Debug)]
pub struct ListArgs {
    #[arg(long)]
    pub json: bool,
    #[arg(short, long)]
    pub list: Option<String>,
    #[arg(short, long, value_enum, default_value_t = ScopeArg::MyDay)]
    pub scope: ScopeArg,
}

#[derive(Args, Debug)]
pub struct NoteArgs {
    pub id: String,
    pub text: String,
    #[arg(long, value_enum)]
    pub status: Option<StatusArg>,
}

#[derive(Args, Debug)]
pub struct RenameListArgs {
    pub list_id: String,
    pub title: String,
}

#[derive(Args, Debug)]
pub struct StatusArgs {
    pub id: String,
    #[arg(value_enum)]
    pub status: StatusArg,
}

#[derive(Args, Debug)]
pub struct TaskIdArgs {
    pub id: String,
}

pub fn run(ctx: &AppContext, command: TodoCommand) -> Result<()> {
    let mut store = TodoStore::new(ctx.todo_dir.clone());
    match command.command.unwrap_or(TodoSubcommand::List(ListArgs {
        json: false,
        list: None,
        scope: ScopeArg::MyDay,
    })) {
        TodoSubcommand::Add(args) => {
            let created = store.create_task(CreateTaskInput {
                chat_session_id: None,
                directory: args.dir,
                due_date: args.due,
                important: args.important,
                list_id: args.list,
                my_day: args.today,
                notes: args.notes.unwrap_or_default(),
                status: args.status.into(),
                title: args.title,
            })?;
            println!("Added [{}] {} ({})", created.id, created.title, created.list_title);
        }
        TodoSubcommand::Archive => {
            let count = store.archive_completed()?;
            println!("Archived {count} closed task(s)");
        }
        TodoSubcommand::Done(args) => {
            let item = store.update_task(
                &args.id,
                UpdateTaskInput {
                    status: Some(TodoStatus::Done),
                    ..Default::default()
                },
            )?;
            println!("Completed [{}] {}", item.id, item.title);
        }
        TodoSubcommand::List(args) => {
            let items = store.query(args.scope.into(), args.list.as_deref())?;
            if args.json {
                println!("{}", serde_json::to_string_pretty(&items)?);
                return Ok(());
            }
            if items.is_empty() {
                println!("No matching tasks.");
                return Ok(());
            }
            for item in items {
                let mark = match item.status {
                    TodoStatus::Active => " ",
                    TodoStatus::Cancelled => "-",
                    TodoStatus::Done => "x",
                    TodoStatus::Paused => "P",
                    TodoStatus::Waiting => "W",
                };
                let star = if item.important { " ★" } else { "" };
                let due = item
                    .due_date
                    .as_deref()
                    .map(|d| format!(" (due {d})"))
                    .unwrap_or_default();
                println!(
                    "[{mark}] {:<6} {}{star}{due}  [{}]",
                    item.id, item.title, item.list_title
                );
            }
        }
        TodoSubcommand::Lists => {
            let snap = store.snapshot()?;
            for list in snap.lists {
                println!("{:<16} {} ({} active)", list.id, list.title, list.active_count);
            }
        }
        TodoSubcommand::Note(args) => {
            let item = store.append_note(&args.id, &args.text, args.status.map(Into::into), None)?;
            println!("Updated note on [{}] {}", item.id, item.title);
        }
        TodoSubcommand::Remove(args) => {
            store.delete_task(&args.id)?;
            println!("Removed [{}]", args.id);
        }
        TodoSubcommand::RenameList(args) => {
            let renamed = store.rename_list(&args.list_id, &args.title)?;
            println!("Renamed list [{}] -> {}", renamed.id, renamed.title);
        }
        TodoSubcommand::Reopen(args) => {
            let item = store.update_task(
                &args.id,
                UpdateTaskInput {
                    status: Some(TodoStatus::Active),
                    ..Default::default()
                },
            )?;
            println!("Reopened [{}] {}", item.id, item.title);
        }
        TodoSubcommand::Show(args) => {
            let snap = store.snapshot()?;
            let item = snap
                .items
                .into_iter()
                .find(|t| t.id == args.id)
                .ok_or_else(|| anyhow!("Task not found: {}", args.id))?;
            println!("{}", serde_json::to_string_pretty(&item)?);
        }
        TodoSubcommand::Status(args) => {
            let item = store.update_task(
                &args.id,
                UpdateTaskInput {
                    status: Some(args.status.into()),
                    ..Default::default()
                },
            )?;
            println!("Updated [{}] {} -> {:?}", item.id, item.title, item.status);
        }
    }

    Ok(())
}
