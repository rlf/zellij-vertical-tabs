use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TodoStatus {
    Unknown = 0,
    Pending,
    InProgress,
    Done,
}

#[derive(Debug, Clone)]
pub struct SubRow {
    pub icon: String,
    pub glyph: String,
}

#[derive(Debug, Clone)]
pub struct Todo {
    pub status: TodoStatus,
    pub text: String,
}

#[derive(Debug, Clone, Default)]
pub struct Activity {
    pub subagents: Vec<SubRow>,
    pub todos: Vec<Todo>,
}

#[derive(Deserialize)]
struct RawSub {
    icon: Option<String>,
    glyph: Option<String>,
}

#[derive(Deserialize)]
struct RawTodo {
    status: Option<String>,
    text: Option<String>,
}

#[derive(Deserialize)]
struct RawState {
    name: Option<String>,
    subagents: Option<std::collections::BTreeMap<String, RawSub>>,
    todos: Option<Vec<RawTodo>>,
}

fn status_from(s: &str) -> TodoStatus {
    match s {
        "pending" => TodoStatus::Pending,
        "in_progress" => TodoStatus::InProgress,
        "done" => TodoStatus::Done,
        _ => TodoStatus::Unknown,
    }
}

fn status_glyph(s: TodoStatus) -> &'static str {
    match s {
        TodoStatus::Done => "✓",
        TodoStatus::InProgress => "▶",
        _ => "▸",
    }
}

pub fn parse_activity(payload: &str) -> Option<(String, Activity)> {
    let raw: RawState = serde_json::from_str(payload).ok()?;
    let name = raw.name?;
    let subagents = raw
        .subagents
        .unwrap_or_default()
        .into_values()
        .map(|s| SubRow {
            icon: s.icon.unwrap_or_else(|| "⊜".into()),
            glyph: s.glyph.unwrap_or_else(|| "⚙".into()),
        })
        .collect();
    let todos = raw
        .todos
        .unwrap_or_default()
        .into_iter()
        .map(|t| Todo {
            status: status_from(t.status.as_deref().unwrap_or("")),
            text: t.text.unwrap_or_default(),
        })
        .collect();
    Some((name, Activity { subagents, todos }))
}

fn truncate(s: &str, cols: usize) -> String {
    if s.chars().count() <= cols {
        return s.to_string();
    }
    s.chars().take(cols).collect()
}

pub fn render_activity(a: &Activity, cols: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if !a.subagents.is_empty() {
        for s in &a.subagents {
            out.push(truncate(&format!("  {} {}", s.icon, s.glyph), cols));
        }
        return out;
    }
    if !a.todos.is_empty() {
        let total = a.todos.len();
        let done = a.todos.iter().filter(|t| t.status == TodoStatus::Done).count();
        let active = a
            .todos
            .iter()
            .find(|t| t.status == TodoStatus::InProgress)
            .map(|t| format!(" ▶ {}", t.text))
            .unwrap_or_default();
        out.push(truncate(&format!("  ▸ {}/{}{}", done, total, active), cols));
        let cap = 4usize;
        for t in a.todos.iter().take(cap - 1) {
            out.push(truncate(&format!("  {} {}", status_glyph(t.status), t.text), cols));
        }
        if total > cap - 1 {
            out.push(truncate("  …", cols));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_subagents() {
        let payload = r#"{"name":"login-fix","subagents":{"a1":{"icon":"⌕","glyph":"◉","last_seen":1}},"todos":[]}"#;
        let (name, act) = parse_activity(payload).unwrap();
        assert_eq!(name, "login-fix");
        assert_eq!(act.subagents.len(), 1);
        assert_eq!(act.subagents[0].icon, "⌕");
        assert_eq!(act.subagents[0].glyph, "◉");
    }

    #[test]
    fn renders_subagent_rows_indented() {
        let act = Activity {
            subagents: vec![SubRow { icon: "⌕".into(), glyph: "◉".into() }],
            todos: vec![],
        };
        let rows = render_activity(&act, 24);
        assert_eq!(rows, vec!["  ⌕ ◉".to_string()]);
    }

    #[test]
    fn renders_todo_summary_then_rows_capped() {
        let act = Activity {
            subagents: vec![],
            todos: vec![
                Todo { status: TodoStatus::Done, text: "scaffold".into() },
                Todo { status: TodoStatus::InProgress, text: "run tests".into() },
                Todo { status: TodoStatus::Pending, text: "a".into() },
                Todo { status: TodoStatus::Pending, text: "b".into() },
                Todo { status: TodoStatus::Pending, text: "c".into() },
            ],
        };
        let rows = render_activity(&act, 40);
        assert_eq!(rows[0], "  ▸ 1/5 ▶ run tests");
        assert_eq!(rows.len(), 5);
        assert_eq!(rows[4], "  …");
    }

    #[test]
    fn subagents_take_priority_over_todos() {
        let act = Activity {
            subagents: vec![SubRow { icon: "◆".into(), glyph: "✎".into() }],
            todos: vec![Todo { status: TodoStatus::Pending, text: "x".into() }],
        };
        let rows = render_activity(&act, 24);
        assert_eq!(rows, vec!["  ◆ ✎".to_string()]);
    }

    #[test]
    fn truncates_to_cols() {
        let act = Activity {
            subagents: vec![],
            todos: vec![Todo { status: TodoStatus::Pending, text: "a-very-long-task-name-here".into() }],
        };
        let rows = render_activity(&act, 10);
        for r in &rows {
            assert!(r.chars().count() <= 10, "row too wide: {:?}", r);
        }
    }

    #[test]
    fn empty_activity_renders_nothing() {
        let act = Activity::default();
        assert!(render_activity(&act, 30).is_empty());
    }
}
