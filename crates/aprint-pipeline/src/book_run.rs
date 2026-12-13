//! Compile and run a book script.
//!
//! Check loads the chunk and reads `parameters()`. It does not call `run`.
//! Run calls `run(book, parameters)` and returns the holes to apply. The
//! caller applies them as one undo.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aprint_kernel::{Book, Hole, Scale};
use mlua::{ChunkMode, Function, HookTriggers, Lua, Table, Value as LuaValue, Variadic, VmState};

use crate::host::{share, FolderHost, HostHandle};
use crate::script::{self, LuaBook, LuaHole};

/// One field the book window shows before Run.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptParam {
    pub name: String,
    pub label: String,
    pub kind: ParamKind,
    pub value: ParamValue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamKind {
    Integer,
    Decimal,
    Text,
    Bool,
    Instrument,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ParamValue {
    Integer(i64),
    Decimal(f64),
    Text(String),
    Bool(bool),
    Instrument(String),
}

/// What Check learned without running the script.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptReport {
    pub title: String,
    pub parameters: Vec<ScriptParam>,
}

/// What Run produced. The book is unchanged until the caller applies `effect`.
#[derive(Clone, Debug, PartialEq)]
pub struct BookRun {
    pub printed: Vec<String>,
    pub effect: BookEffect,
}

#[derive(Clone, Debug, PartialEq)]
pub enum BookEffect {
    None,
    ReplaceHoles(Vec<Hole>),
    ReplaceSelection(Vec<Hole>),
}

/// Compiles `source` and loads it. A syntax error is the Lua message, which
/// names the line. `run` is not called.
pub fn check_book_script(source: &str) -> Result<ScriptReport, String> {
    if source.trim().is_empty() {
        return Err("the script is empty".into());
    }
    let host = share(FolderHost::default());
    let lua = script::prepare(&host)?;
    lua.load(source)
        .set_name("script")
        .set_mode(ChunkMode::Text)
        .into_function()
        .map_err(script::show)?;
    script::load(&lua, source)?;
    let has_run = lua
        .globals()
        .get::<Option<Function>>("run")
        .map_err(script::show)?
        .is_some();
    if !has_run {
        return Err("the script does not define run()".into());
    }
    let title = match lua
        .globals()
        .get::<Option<Function>>("title")
        .map_err(script::show)?
    {
        Some(function) => function.call::<String>(()).unwrap_or_default(),
        None => String::new(),
    };
    let parameters = match lua
        .globals()
        .get::<Option<Function>>("parameters")
        .map_err(script::show)?
    {
        Some(function) => {
            let rows: Table = function.call(()).map_err(script::show)?;
            params_from_table(&rows)?
        }
        None => Vec::new(),
    };
    Ok(ScriptReport { title, parameters })
}

/// Runs `run(book, parameters)` on a copy of `book`.
///
/// Stop and the 5 second budget are checked every 1000 instructions.
pub fn run_book_script(
    source: &str,
    book: &Book,
    selection: &[Hole],
    instrument: Option<&str>,
    parameters: &[ScriptParam],
    host: &HostHandle,
) -> Result<BookRun, String> {
    let cancel = Arc::new(AtomicBool::new(false));
    run_book_script_limited(
        source,
        book,
        selection,
        instrument,
        parameters,
        host,
        BookScriptLimit {
            cancel: &cancel,
            budget: Duration::from_secs(5),
        },
    )
}

/// Cancel flag and time budget for [`run_book_script_limited`].
pub struct BookScriptLimit<'a> {
    pub cancel: &'a Arc<AtomicBool>,
    pub budget: Duration,
}

/// Same as [`run_book_script`], with a cancel flag and a time budget.
pub fn run_book_script_limited(
    source: &str,
    book: &Book,
    selection: &[Hole],
    instrument: Option<&str>,
    parameters: &[ScriptParam],
    host: &HostHandle,
    limit: BookScriptLimit<'_>,
) -> Result<BookRun, String> {
    let lua = script::prepare(host)?;
    arm_hook(&lua, limit.cancel, limit.budget)?;
    let printed = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&printed);
    lua.globals()
        .set(
            "print",
            lua.create_function(move |lua, values: Variadic<LuaValue>| {
                let mut parts = Vec::new();
                for value in values.iter() {
                    parts.push(script::lua_text(lua, value)?);
                }
                log.lock()
                    .unwrap_or_else(|err| err.into_inner())
                    .push(parts.join("\t"));
                Ok(())
            })
            .map_err(script::show)?,
        )
        .map_err(script::show)?;
    script::load(&lua, source)?;
    let selected = lua.create_table().map_err(script::show)?;
    for (index, hole) in selection.iter().enumerate() {
        selected
            .set(index + 1, LuaHole(*hole))
            .map_err(script::show)?;
    }
    lua.globals()
        .set("selection", selected)
        .map_err(script::show)?;
    match instrument {
        Some(name) if !name.is_empty() => {
            lua.globals()
                .set("instrument", name)
                .map_err(script::show)?;
        }
        _ => {
            lua.globals()
                .set("instrument", LuaValue::Nil)
                .map_err(script::show)?;
        }
    }
    let params = params_table(&lua, parameters)?;
    lua.globals()
        .set("parameters", params.clone())
        .map_err(script::show)?;
    let function = lua
        .globals()
        .get::<Option<Function>>("run")
        .map_err(script::show)?
        .ok_or_else(|| "the script does not define run()".to_string())?;
    let result: LuaValue = function
        .call((LuaBook(book.clone()), params))
        .map_err(script::show)?;
    let effect = effect_from_lua(&result, book.scale())?;
    if matches!(effect, BookEffect::ReplaceSelection(_)) && selection.is_empty() {
        return Err("the selection is empty".into());
    }
    let printed = printed
        .lock()
        .unwrap_or_else(|err| err.into_inner())
        .clone();
    Ok(BookRun { printed, effect })
}

fn params_from_table(rows: &Table) -> Result<Vec<ScriptParam>, String> {
    let mut params = Vec::new();
    for row in rows.sequence_values::<Table>() {
        let row = row.map_err(script::show)?;
        let name = row
            .get::<Option<String>>("name")
            .map_err(script::show)?
            .filter(|text| !text.is_empty())
            .ok_or_else(|| "a parameter is missing name".to_string())?;
        let label = row
            .get::<Option<String>>("label")
            .map_err(script::show)?
            .filter(|text| !text.is_empty())
            .unwrap_or_else(|| name.clone());
        let kind_name = row
            .get::<Option<String>>("type")
            .map_err(script::show)?
            .unwrap_or_else(|| "text".into());
        let kind = match kind_name.as_str() {
            "integer" => ParamKind::Integer,
            "decimal" => ParamKind::Decimal,
            "text" => ParamKind::Text,
            "bool" => ParamKind::Bool,
            "instrument" => ParamKind::Instrument,
            other => return Err(format!("unknown parameter type {other}")),
        };
        let value = row.get::<LuaValue>("default").map_err(script::show)?;
        let value = param_value(kind, value)?;
        params.push(ScriptParam {
            name,
            label,
            kind,
            value,
        });
    }
    Ok(params)
}

fn param_value(kind: ParamKind, value: LuaValue) -> Result<ParamValue, String> {
    if matches!(value, LuaValue::Nil) {
        return Ok(match kind {
            ParamKind::Integer => ParamValue::Integer(0),
            ParamKind::Decimal => ParamValue::Decimal(0.0),
            ParamKind::Text => ParamValue::Text(String::new()),
            ParamKind::Instrument => ParamValue::Instrument(String::new()),
            ParamKind::Bool => ParamValue::Bool(false),
        });
    }
    match kind {
        ParamKind::Integer => Ok(ParamValue::Integer(
            script::lua_integer(value).map_err(script::show)?,
        )),
        ParamKind::Decimal => Ok(ParamValue::Decimal(
            script::lua_number(value).map_err(script::show)?,
        )),
        ParamKind::Text => text_param(value).map(ParamValue::Text),
        ParamKind::Instrument => text_param(value).map(ParamValue::Instrument),
        ParamKind::Bool => match value {
            LuaValue::Boolean(flag) => Ok(ParamValue::Bool(flag)),
            _ => Err("a bool parameter default must be true or false".into()),
        },
    }
}

fn text_param(value: LuaValue) -> Result<String, String> {
    match value {
        LuaValue::String(text) => Ok(text.to_string_lossy()),
        LuaValue::Integer(number) => Ok(number.to_string()),
        LuaValue::Number(number) => Ok(number.to_string()),
        _ => Err("a text parameter default must be a string".into()),
    }
}

fn params_table(lua: &Lua, parameters: &[ScriptParam]) -> Result<Table, String> {
    let table = lua.create_table().map_err(script::show)?;
    for param in parameters {
        let value = match &param.value {
            ParamValue::Integer(number) => LuaValue::Integer(*number),
            ParamValue::Decimal(number) => LuaValue::Number(*number),
            ParamValue::Text(text) | ParamValue::Instrument(text) => {
                LuaValue::String(lua.create_string(text).map_err(script::show)?)
            }
            ParamValue::Bool(flag) => LuaValue::Boolean(*flag),
        };
        table
            .set(param.name.as_str(), value)
            .map_err(script::show)?;
    }
    Ok(table)
}

fn effect_from_lua(result: &LuaValue, scale: &Scale) -> Result<BookEffect, String> {
    let LuaValue::Table(table) = result else {
        if matches!(result, LuaValue::Nil) {
            return Ok(BookEffect::None);
        }
        return Err("run must return a table".into());
    };
    let replace = table
        .get::<LuaValue>("replace_holes")
        .map_err(script::show)?;
    let selection = table
        .get::<LuaValue>("replace_selection")
        .map_err(script::show)?;
    let has_replace = !matches!(replace, LuaValue::Nil);
    let has_selection = !matches!(selection, LuaValue::Nil);
    if has_replace && has_selection {
        return Err("run returned both replace_holes and replace_selection".into());
    }
    if has_replace {
        let holes = script::holes_from_lua(&replace)?;
        validate(scale, &holes)?;
        return Ok(BookEffect::ReplaceHoles(holes));
    }
    if has_selection {
        let holes = script::holes_from_lua(&selection)?;
        validate(scale, &holes)?;
        return Ok(BookEffect::ReplaceSelection(holes));
    }
    Ok(BookEffect::None)
}

fn arm_hook(lua: &Lua, cancel: &Arc<AtomicBool>, budget: Duration) -> Result<(), String> {
    let cancel = Arc::clone(cancel);
    let started = Instant::now();
    lua.set_hook(
        HookTriggers::new().every_nth_instruction(1_000),
        move |_lua, _debug| {
            if cancel.load(Ordering::Relaxed) {
                Err(mlua::Error::external("the script was stopped"))
            } else if started.elapsed() >= budget {
                Err(mlua::Error::external(
                    "the script ran for more than 5 seconds",
                ))
            } else {
                Ok(VmState::Continue)
            }
        },
    )
    .map_err(script::show)
}

fn validate(scale: &Scale, holes: &[Hole]) -> Result<(), String> {
    let count = scale.tracks().len();
    for hole in holes {
        if hole.track.0 as usize >= count {
            return Err(format!("track {} is outside the scale", hole.track.0));
        }
        if hole.length.0 < 1 {
            return Err("a hole length must be at least 1 microsecond".into());
        }
    }
    Ok(())
}
