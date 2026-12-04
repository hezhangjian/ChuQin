use std::env;
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

fn main() {
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .expect("failed to read RunRequest from stdin");

    let req: Value = serde_json::from_str(input.trim()).expect("invalid RunRequest JSON");
    let cwd = env::current_dir()
        .expect("failed to resolve cwd")
        .to_string_lossy()
        .into_owned();

    if let Some(log_path) = env::args().nth(1) {
        let mut record = req.clone();
        if let Some(obj) = record.as_object_mut() {
            obj.insert("cwd".into(), Value::String(cwd.clone()));
        }
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(log_path)
            .expect("failed to open requests log");
        writeln!(file, "{record}").expect("failed to append request log");
    }

    let session_id = req["session_id"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or("mock-session-1");

    println!("{}", json!({ "type": "session", "id": session_id }));
    println!(
        "{}",
        json!({
            "type": "tool",
            "id": "t1",
            "name": "扫描工作目录",
            "details": cwd,
            "failed": false
        })
    );

    thread::sleep(Duration::from_millis(40));

    println!(
        "{}",
        json!({
            "type": "text",
            "id": "a1",
            "text": "## 已结合目录完成初步梳理\n\n- 建议先固定评测基线指标\n- 补充异常边界样本集"
        })
    );
}
