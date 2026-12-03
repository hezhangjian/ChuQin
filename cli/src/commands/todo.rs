use anyhow::Result;
use chuqin_core::AppContext;
use chuqin_todo::{CreateTaskInput, Scope, TodoStore, UpdateTaskInput};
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
    Remove(TaskIdArgs),
    Reopen(TaskIdArgs),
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
                title: args.title,
            })?;
            println!("Added [{}] {} ({})", created.id, created.title, created.list_title);
        }
        TodoSubcommand::Archive => {
            let count = store.archive_completed()?;
            println!("Archived {count} completed task(s)");
        }
        TodoSubcommand::Done(args) => {
            let item = store.update_task(
                &args.id,
                UpdateTaskInput {
                    completed: Some(true),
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
                let mark = if item.completed { "x" } else { " " };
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
        TodoSubcommand::Remove(args) => {
            store.delete_task(&args.id)?;
            println!("Removed [{}]", args.id);
        }
        TodoSubcommand::Reopen(args) => {
            let item = store.update_task(
                &args.id,
                UpdateTaskInput {
                    completed: Some(false),
                    ..Default::default()
                },
            )?;
            println!("Reopened [{}] {}", item.id, item.title);
        }
    }

    Ok(())
}
