//! Lua scripts and model graphs run by an agent.
//!
//! Child of `studio`, next to `agent_desk`. A book script edits the open book.
//! A graph runs in the model editor the person sees and opens a new book.

use std::time::Duration;

use aprint_host::AgentReply;
use aprint_kernel::{replace_all_holes, Book, Edit, Hole, HoleId};
use aprint_pipeline::{
    check_book_script, graph_from_json, graph_json, run_book_script, share, BookEffect, Kind, Line,
    ParamKind, ParamValue, PipelineHost, ScriptParam, SessionBinding,
};
use serde_json::{json, Value};

use super::agent_facts::{rows, summary};
use super::{selection_edit, StudioApp};
use crate::model_tool::ModelRun;

/// A longer run goes on in the editor. The studio does not redraw while an
/// agent waits.
const RUN_WAIT: Duration = Duration::from_secs(5);

/// Rows of printed text or console an agent gets back.
const LISTED_LINES: usize = 60;

impl StudioApp {
    /// Runs a book script. `args`: `source` or `name`, `parameters`,
    /// `hole_ids` for the selection, and `dry_run` to count without editing.
    pub(super) fn cmd_script(&mut self, args: &Value) -> AgentReply {
        match self.run_agent_script(args) {
            Ok(value) => AgentReply::ok(value),
            Err(err) => AgentReply::err(err),
        }
    }

    fn run_agent_script(&mut self, args: &Value) -> Result<Value, String> {
        let book = self.host.active_book().cloned().ok_or("no active book")?;
        let source = self.script_source(args)?;
        let mut parameters = check_book_script(&source)?.parameters;
        fill_parameters(&mut parameters, args.get("parameters"))?;
        let ids: Vec<HoleId> = match args.get("hole_ids").and_then(Value::as_array) {
            Some(ids) => ids.iter().filter_map(Value::as_u64).map(HoleId).collect(),
            None => self.selection.iter().copied().collect(),
        };
        let selection = ids
            .iter()
            .map(|id| {
                book.hole(*id)
                    .copied()
                    .ok_or_else(|| format!("missing hole {id}"))
            })
            .collect::<Result<Vec<Hole>, String>>()?;
        let host = share(self.script_binding(&book)?);
        let run = run_book_script(
            &source,
            &book,
            &selection,
            self.selected_instrument.as_deref(),
            &parameters,
            &host,
        )?;
        let opened = host.with(|host| host.take_opened());

        let after = book_after(&book, &ids, &run.effect)?;
        let changed = after.as_ref().is_some_and(|next| rows(next) != rows(&book));
        let dry_run = args.get("dry_run").and_then(Value::as_bool) == Some(true);
        let mut reply = json!({
            "changed": changed,
            "dry_run": dry_run,
            "before": summary(&book),
            "after": summary(after.as_ref().unwrap_or(&book)),
            "opened_books": opened.len(),
            "printed": listed(&run.printed),
        });
        if dry_run {
            return Ok(reply);
        }
        if changed {
            let applied = match &run.effect {
                BookEffect::None => true,
                BookEffect::ReplaceHoles(holes) => self.apply_script_holes(holes),
                BookEffect::ReplaceSelection(holes) => self.apply_script_selection(&ids, holes),
            };
            if !applied {
                return Err(self.status.clone());
            }
        }
        self.open_script_books(opened);
        if let Some(reply) = reply.as_object_mut() {
            reply.insert("desk".into(), self.desk_json());
        }
        Ok(reply)
    }

    fn script_source(&self, args: &Value) -> Result<String, String> {
        if let Some(source) = args.get("source").and_then(Value::as_str) {
            return Ok(source.to_string());
        }
        let name = args
            .get("name")
            .and_then(Value::as_str)
            .ok_or("script.run needs name or source")?;
        self.library
            .as_ref()
            .ok_or("open an instrument folder first")?
            .read_book_script(name)
            .map_err(|err| err.to_string())
    }

    fn script_binding(&self, book: &Book) -> Result<SessionBinding, String> {
        let mut binding = SessionBinding::default();
        binding.sync(self.scales.clone(), self.named_scales(), Some(book.clone()));
        if let Some(library) = &self.library {
            binding.set_repository(Some(library.root().to_path_buf()))?;
        }
        Ok(binding)
    }

    fn named_scales(&self) -> Vec<(String, aprint_kernel::Scale)> {
        self.instruments
            .iter()
            .map(|item| (item.instrument.name.clone(), item.instrument.scale.clone()))
            .collect()
    }

    pub(super) fn open_script_books(&mut self, opened: Vec<(Book, String)>) {
        for (book, instrument) in opened {
            let prefix = crate::i18n::fill(crate::i18n::t().opened_book, &[("name", &instrument)]);
            self.open_generated_book(book, instrument, prefix);
        }
    }

    /// Gives the graphs the repository and the open book of this moment.
    fn sync_models(&mut self) {
        let active = self.host.active_book().cloned();
        self.sync_models_on(active);
    }

    /// Same, with `book` as the one `book_active()` returns.
    fn sync_models_on(&mut self, book: Option<Book>) {
        self.ensure_instrument_library();
        self.model_tools
            .sync_now(self.scales.clone(), self.named_scales(), book);
    }

    /// Book index a run reads: `args.book`, else the book of the previous run
    /// when its result is still the active one, else the active book.
    fn model_source(&self, args: &Value) -> Result<Option<usize>, String> {
        let open_books = self.host.open_books().len();
        if let Some(index) = args.get("book").and_then(Value::as_u64) {
            return usize::try_from(index)
                .ok()
                .filter(|index| *index < open_books)
                .map(Some)
                .ok_or_else(|| format!("no book at index {index}"));
        }
        let last = self
            .model_tools
            .last_run
            .zip(self.model_tools.latest_window_id());
        Ok(self.host.active_index().map(|active| match last {
            Some((run, window)) => run.source_for(window, active, open_books),
            None => active,
        }))
    }

    /// The graph of the editor opened last.
    pub(super) fn query_model(&mut self) -> AgentReply {
        self.sync_models();
        let host = self.model_tools.host();
        match self.model_tools.latest() {
            Some(editor) => {
                let mut graph = graph_json(&editor.graph(), &host);
                if let Some(graph) = graph.as_object_mut() {
                    graph.insert("running".into(), json!(editor.is_running()));
                    graph.insert("console".into(), listed(&editor.console_text()));
                }
                AgentReply::ok(graph)
            }
            None => AgentReply::err(NO_EDITOR),
        }
    }

    /// Opens a new editor on a graph. A graph already open stays as it is.
    pub(super) fn cmd_model_build(&mut self, args: &Value) -> AgentReply {
        self.sync_models();
        let host = self.model_tools.host();
        let boxes = args.get("boxes").unwrap_or(&Value::Null);
        let links = args.get("links").unwrap_or(&Value::Null);
        match graph_from_json(boxes, links, &host) {
            Ok(graph) => {
                self.model_tools.open_graph(graph);
                if let Some(editor) = self.model_tools.latest() {
                    editor.arrange();
                }
                self.focus_window = "model".into();
                self.query_model()
            }
            Err(err) => AgentReply::err(err),
        }
    }

    /// Replaces the source of one script box.
    pub(super) fn cmd_model_script(&mut self, args: &Value) -> AgentReply {
        let (Some(id), Some(source)) = (
            args.get("box").and_then(Value::as_u64),
            args.get("source").and_then(Value::as_str),
        ) else {
            return AgentReply::err(format!(
                "model.script needs source, and box as a number. Script boxes: {}",
                self.script_boxes()
            ));
        };
        self.sync_models();
        let written = match self.model_tools.latest() {
            Some(editor) => editor.set_script(id, source),
            None => Err(NO_EDITOR.into()),
        };
        match written {
            Ok(()) => self.query_model(),
            Err(err) => AgentReply::err(err),
        }
    }

    /// Id and label of each script box, for an agent that guessed an id.
    fn script_boxes(&mut self) -> String {
        self.sync_models();
        let host = self.model_tools.host();
        let Some(editor) = self.model_tools.latest() else {
            return "none, no model editor is open".into();
        };
        editor
            .graph()
            .nodes()
            .iter()
            .filter(|node| matches!(node.kind, Kind::Script { .. }))
            .map(|node| format!("{} {}", node.id, node.kind.block_name(&host).english()))
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Runs the graph and opens the books it makes.
    pub(super) fn cmd_model_run(&mut self, args: &Value) -> AgentReply {
        let source = match self.model_source(args) {
            Ok(source) => source,
            Err(err) => return AgentReply::err(err),
        };
        let book = source.and_then(|index| self.host.book(index)).cloned();
        let read = book
            .as_ref()
            .map(|book| json!({ "index": source, "title": book.title() }));
        self.sync_models_on(book);
        let Some(editor) = self.model_tools.latest() else {
            return AgentReply::err(NO_EDITOR);
        };
        if editor.is_running() {
            return AgentReply::err("the model is already running");
        }
        let Some(lines) = editor.run_within(RUN_WAIT) else {
            return AgentReply::ok(json!({
                "running": true,
                "note": "The run goes on. query model gives its console.",
            }));
        };
        let opened = self.model_tools.take_opened();
        let report = match run_report(&lines) {
            Ok(printed) => printed,
            Err(err) => return AgentReply::err(err),
        };
        let books: Vec<Value> = opened
            .iter()
            .map(|(book, instrument)| {
                let mut row = summary(book);
                if let Some(row) = row.as_object_mut() {
                    row.insert("instrument".into(), json!(instrument));
                    row.insert("title".into(), json!(book.title()));
                }
                row
            })
            .collect();
        let changed = !opened.is_empty();
        self.open_script_books(opened);
        if let (true, Some(source), Some(result), Some(window)) = (
            changed,
            source,
            self.host.active_index(),
            self.model_tools.latest_window_id(),
        ) {
            self.model_tools.last_run = Some(ModelRun {
                window,
                source,
                result,
                open_books: self.host.open_books().len(),
            });
        }
        AgentReply::ok(json!({
            "changed": changed,
            "read_book": read,
            "opened_books": books,
            "printed": listed(&report),
            "desk": self.desk_json(),
        }))
    }
}

const NO_EDITOR: &str = "no model editor is open. model.build opens one on a graph";

/// Printed lines of a finished run, or what stopped it.
fn run_report(lines: &[Line]) -> Result<Vec<String>, String> {
    let mut printed = Vec::new();
    let mut issues = Vec::new();
    for line in lines {
        match line {
            Line::Printed(text) => printed.push(text.clone()),
            Line::Issue(issue) => issues.push(issue.to_string()),
            Line::ModelHasErrors => {
                return Err(format!("the model cannot run: {}", issues.join("; ")));
            }
            Line::Failed { block, message } => {
                return Err(format!("{}: {message}", block.english()));
            }
            Line::Cancelled => return Err("the run was stopped".into()),
            _ => {}
        }
    }
    Ok(printed)
}

/// Writes the values an agent gave over the declared defaults.
fn fill_parameters(parameters: &mut [ScriptParam], given: Option<&Value>) -> Result<(), String> {
    let Some(given) = given.filter(|value| !value.is_null()) else {
        return Ok(());
    };
    let given = given
        .as_object()
        .ok_or("parameters must be an object of name and value")?;
    for (name, value) in given {
        let param = parameters
            .iter_mut()
            .find(|param| &param.name == name)
            .ok_or_else(|| format!("the script does not declare the parameter {name}"))?;
        param.value = match param.kind {
            ParamKind::Integer => value.as_i64().map(ParamValue::Integer),
            ParamKind::Decimal => value.as_f64().map(ParamValue::Decimal),
            ParamKind::Bool => value.as_bool().map(ParamValue::Bool),
            ParamKind::Text => value.as_str().map(|text| ParamValue::Text(text.into())),
            ParamKind::Instrument => value
                .as_str()
                .map(|text| ParamValue::Instrument(text.into())),
        }
        .ok_or_else(|| format!("the parameter {name} has another type"))?;
    }
    Ok(())
}

/// The book once the script is applied, or nothing when it returns no holes.
fn book_after(book: &Book, ids: &[HoleId], effect: &BookEffect) -> Result<Option<Book>, String> {
    let edit: Edit = match effect {
        BookEffect::None => return Ok(None),
        BookEffect::ReplaceHoles(holes) => {
            replace_all_holes(book, holes).map_err(|err| err.to_string())?
        }
        BookEffect::ReplaceSelection(holes) => selection_edit(book, ids, holes)?.0,
    };
    let mut next = book.clone();
    edit.apply(&mut next).map_err(|err| err.to_string())?;
    Ok(Some(next))
}

fn listed(lines: &[String]) -> Value {
    if lines.len() <= LISTED_LINES {
        return json!(lines);
    }
    json!({
        "last": lines[lines.len() - LISTED_LINES..],
        "left_out": lines.len() - LISTED_LINES,
    })
}

#[cfg(test)]
mod tests {
    use super::{book_after, fill_parameters, rows, run_report, summary};
    use aprint_kernel::{Book, Hole, Mm, Scale, TimeUs, TrackDef, TrackIndex};
    use aprint_pipeline::{check_book_script, BookEffect, Line, ParamValue};
    use serde_json::json;

    fn book() -> Book {
        let scale = Scale::builder("two")
            .width(Mm(100.0))
            .first_track_axis(Mm(5.0))
            .track_width(Mm(2.0))
            .intertrack(Mm(3.0))
            .speed_mm_s(50.0)
            .tracks(vec![
                TrackDef::Note {
                    midi: 60,
                    pipe_stop_group: None,
                };
                2
            ])
            .build()
            .expect("scale");
        let mut book = Book::new(scale, "two");
        for (start, length) in [(0, 300_000), (200_000, 300_000)] {
            book.add_hole(hole(0, start, length)).expect("hole");
        }
        book
    }

    fn hole(track: u16, start: i64, length: i64) -> Hole {
        Hole {
            track: TrackIndex(track),
            start: TimeUs(start),
            length: TimeUs(length),
        }
    }

    #[test]
    fn given_parameters_replace_the_defaults() {
        let source = r#"
            function parameters()
                return { { name = "gap", type = "decimal", default = 3 },
                         { name = "keep", type = "integer", default = 2 } }
            end
            function run(book, parameters) end
        "#;
        let mut params = check_book_script(source).expect("script").parameters;
        fill_parameters(&mut params, Some(&json!({ "gap": 4 }))).expect("fill");
        assert_eq!(params[0].value, ParamValue::Decimal(4.0));
        assert_eq!(params[1].value, ParamValue::Integer(2));
        let unknown = fill_parameters(&mut params, Some(&json!({ "gaps": 4 })));
        assert!(unknown.unwrap_err().contains("gaps"));
        let wrong = fill_parameters(&mut params, Some(&json!({ "keep": "two" })));
        assert!(wrong.unwrap_err().contains("another type"));
    }

    #[test]
    fn the_same_holes_in_another_order_change_nothing() {
        let book = book();
        let same = BookEffect::ReplaceHoles(vec![hole(0, 200_000, 300_000), hole(0, 0, 300_000)]);
        let next = book_after(&book, &[], &same).expect("edit").expect("book");
        assert_eq!(rows(&next), rows(&book));
    }

    #[test]
    fn the_summary_counts_the_checks_after_the_script() {
        let book = book();
        assert_eq!(summary(&book)["checks"].as_object().unwrap().len(), 1);
        let kept = BookEffect::ReplaceHoles(vec![hole(0, 0, 100_000)]);
        let next = book_after(&book, &[], &kept).expect("edit").expect("book");
        let after = summary(&next);
        assert_eq!(after["holes"], 1);
        assert_eq!(after["shortest_hole_mm"], 5.0);
        assert!(after["checks"].as_object().unwrap().is_empty());
    }

    #[test]
    fn a_stopped_run_is_an_error() {
        assert!(run_report(&[Line::Cancelled]).is_err());
        assert!(run_report(&[Line::ModelHasErrors]).is_err());
        let printed = run_report(&[Line::Printed("12".into()), Line::End { seconds: 0.1 }]);
        assert_eq!(printed, Ok(vec!["12".to_string()]));
    }
}
