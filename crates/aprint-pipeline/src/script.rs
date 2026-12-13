//! Script boxes. The script names its ports and returns outputs by name.
//!
//! Lua is created for one call and then dropped. The functions registered on
//! that state are the host binding: repository, book files, the active book,
//! and opening a book. They call [`PipelineHost`] and do not know whether a
//! window is attached.

use std::collections::HashMap;
use std::path::PathBuf;

use aprint_kernel::{Book, Hole, Scale, TimeUs, TrackIndex};
use mlua::{
    Error as LuaError, Function, IntoLua, Lua, LuaOptions, StdLib, Table, UserData,
    UserDataMethods, UserDataRef, Value as LuaValue, Variadic,
};

use crate::host::HostHandle;
use crate::model::{DataType, Direction, Port};
use crate::value::Value;

#[derive(Clone, Debug)]
pub struct HoleList(pub Vec<Hole>);

/// Lua view of a hole. The kernel type stays out of the Lua trait.
#[derive(Clone, Copy)]
struct LuaHole(Hole);

/// Lua view of a book. Scripts can read it. They do not edit it.
#[derive(Clone)]
struct LuaBook(Book);

/// Lua view of a scale.
#[derive(Clone)]
struct LuaScale(Scale);

pub struct ScriptOutput {
    pub values: HashMap<String, Value>,
    pub printed: Vec<String>,
}

pub fn label(source: &str, host: &HostHandle) -> Result<String, String> {
    let lua = prepare(host)?;
    load(&lua, source)?;
    match lua
        .globals()
        .get::<Option<Function>>("label")
        .map_err(show)?
    {
        Some(function) => function.call::<String>(()).map_err(show),
        None => Ok(String::new()),
    }
}

pub fn ports(source: &str, host: &HostHandle) -> Result<Vec<Port>, String> {
    if source.trim().is_empty() {
        return Err("the script is empty".into());
    }
    let lua = prepare(host)?;
    load(&lua, source)?;
    let function = lua
        .globals()
        .get::<Option<Function>>("ports")
        .map_err(show)?
        .ok_or_else(|| "the script does not define ports()".to_string())?;
    let rows: Table = function.call(()).map_err(show)?;
    let mut ports = Vec::new();
    for row in rows.sequence_values::<Table>() {
        ports.push(port_from_table(&row.map_err(show)?)?);
    }
    Ok(ports)
}

pub fn execute(
    source: &str,
    inputs: &HashMap<String, Value>,
    host: &HostHandle,
) -> Result<ScriptOutput, String> {
    let lua = prepare(host)?;
    let printed = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let log = std::sync::Arc::clone(&printed);
    lua.globals()
        .set(
            "print",
            lua.create_function(move |lua, values: Variadic<LuaValue>| {
                let mut parts = Vec::new();
                for value in values.iter() {
                    parts.push(lua_text(lua, value)?);
                }
                log.lock()
                    .unwrap_or_else(|err| err.into_inner())
                    .push(parts.join("\t"));
                Ok(())
            })
            .map_err(show)?,
        )
        .map_err(show)?;
    load(&lua, source)?;
    let table = lua.create_table().map_err(show)?;
    for (name, value) in inputs {
        if let Some(lua_value) = value_to_lua(&lua, value).map_err(show)? {
            table.set(name.as_str(), lua_value).map_err(show)?;
        }
    }
    let function = lua
        .globals()
        .get::<Option<Function>>("run")
        .map_err(show)?
        .ok_or_else(|| "the script does not define run()".to_string())?;
    let result: LuaValue = function.call(table).map_err(show)?;
    let declared = ports(source, host)?;
    let values = outputs_from_lua(result, &declared)?;
    let printed = printed
        .lock()
        .unwrap_or_else(|err| err.into_inner())
        .clone();
    Ok(ScriptOutput { values, printed })
}

fn prepare(host: &HostHandle) -> Result<Lua, String> {
    let lua = Lua::new_with(
        StdLib::TABLE | StdLib::STRING | StdLib::MATH | StdLib::UTF8,
        LuaOptions::new(),
    )
    .map_err(show)?;
    bind(&lua, host)?;
    let globals = lua.globals();
    globals.set("dofile", LuaValue::Nil).map_err(show)?;
    globals.set("loadfile", LuaValue::Nil).map_err(show)?;
    globals
        .set(
            "print",
            lua.create_function(|_, _: Variadic<LuaValue>| Ok(()))
                .map_err(show)?,
        )
        .map_err(show)?;
    Ok(lua)
}

fn load(lua: &Lua, source: &str) -> Result<(), String> {
    lua.load(source).set_name("script").exec().map_err(show)
}

fn show(err: LuaError) -> String {
    err.to_string()
}

fn port_from_table(row: &Table) -> Result<Port, String> {
    let name = field_string(row, "name")?;
    let label = row
        .get::<Option<String>>("label")
        .map_err(show)?
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| name.clone());
    let direction = match field_string(row, "direction")?.as_str() {
        "in" => Direction::In,
        "out" => Direction::Out,
        other => return Err(format!("unknown port direction {other}")),
    };
    let ty = DataType::parse(&field_string(row, "type")?)
        .ok_or_else(|| format!("unknown port type on {name}"))?;
    let optional = row
        .get::<Option<bool>>("optional")
        .map_err(show)?
        .unwrap_or(direction == Direction::Out);
    Ok(Port {
        name,
        label,
        direction,
        ty,
        optional,
    })
}

fn field_string(row: &Table, key: &str) -> Result<String, String> {
    row.get::<Option<String>>(key)
        .map_err(show)?
        .filter(|text| !text.is_empty())
        .ok_or_else(|| format!("port is missing {key}"))
}

fn bind(lua: &Lua, host: &HostHandle) -> Result<(), String> {
    let names = host.clone();
    lua.globals()
        .set(
            "repository_scales",
            lua.create_function(move |_, ()| Ok(names.with(|host| host.scale_names())))
                .map_err(show)?,
        )
        .map_err(show)?;
    let scales = host.clone();
    lua.globals()
        .set(
            "repository_scale",
            lua.create_function(move |_, name: String| {
                scales
                    .with(|host| host.scale(&name).map(LuaScale))
                    .ok_or_else(|| LuaError::runtime(format!("scale {name} not found")))
            })
            .map_err(show)?,
        )
        .map_err(show)?;
    let instruments = host.clone();
    lua.globals()
        .set(
            "repository_instruments",
            lua.create_function(move |_, ()| Ok(instruments.with(|host| host.instrument_names())))
                .map_err(show)?,
        )
        .map_err(show)?;
    let instrument = host.clone();
    lua.globals()
        .set(
            "repository_instrument_scale",
            lua.create_function(move |_, name: String| {
                instrument
                    .with(|host| host.instrument_scale(&name).map(LuaScale))
                    .map_err(LuaError::runtime)
            })
            .map_err(show)?,
        )
        .map_err(show)?;

    let books = host.clone();
    lua.globals()
        .set(
            "book_read",
            lua.create_function(move |_, path: String| {
                books
                    .with(|host| host.read_book(PathBuf::from(&path).as_path()).map(LuaBook))
                    .map_err(LuaError::runtime)
            })
            .map_err(show)?,
        )
        .map_err(show)?;
    let active = host.clone();
    lua.globals()
        .set(
            "book_active",
            lua.create_function(move |_, ()| {
                active
                    .with(|host| host.active_book().map(LuaBook))
                    .ok_or_else(|| LuaError::runtime("no active book"))
            })
            .map_err(show)?,
        )
        .map_err(show)?;
    lua.globals()
        .set(
            "book_holes",
            lua.create_function(|_, book: UserDataRef<LuaBook>| {
                Ok(HoleList(
                    book.0.holes().into_iter().map(|(_, hole)| hole).collect(),
                ))
            })
            .map_err(show)?,
        )
        .map_err(show)?;
    lua.globals()
        .set(
            "scale_name",
            lua.create_function(|_, scale: UserDataRef<LuaScale>| Ok(scale.0.name().to_string()))
                .map_err(show)?,
        )
        .map_err(show)?;
    lua.globals()
        .set(
            "hole",
            lua.create_function(|_, (track, start, length): (i64, i64, i64)| {
                let track =
                    u16::try_from(track).map_err(|_| LuaError::runtime("track does not fit"))?;
                Ok(LuaHole(Hole::new(
                    TrackIndex(track),
                    TimeUs(start),
                    TimeUs(length),
                )))
            })
            .map_err(show)?,
        )
        .map_err(show)?;
    lua.globals()
        .set(
            "holes",
            lua.create_function(|_, items: Table| {
                let mut holes = Vec::new();
                for item in items.sequence_values::<UserDataRef<LuaHole>>() {
                    holes.push(item?.0);
                }
                Ok(HoleList(holes))
            })
            .map_err(show)?,
        )
        .map_err(show)?;

    let open = host.clone();
    lua.globals()
        .set(
            "window_open",
            lua.create_function(move |_, (value, instrument): (LuaValue, String)| {
                let rust = openable(&value)?;
                crate::run::open_value(&open, &rust, &instrument)
                    .map(|_| ())
                    .map_err(LuaError::runtime)
            })
            .map_err(show)?,
        )
        .map_err(show)?;
    Ok(())
}

fn openable(value: &LuaValue) -> Result<Value, LuaError> {
    match value {
        LuaValue::UserData(data) if data.is::<LuaBook>() => {
            Ok(Value::Book(data.borrow::<LuaBook>()?.0.clone()))
        }
        LuaValue::UserData(data) if data.is::<HoleList>() => {
            Ok(Value::Holes(data.borrow::<HoleList>()?.0.clone()))
        }
        LuaValue::Table(_) => holes_from_lua(value)
            .map(Value::Holes)
            .map_err(LuaError::runtime),
        _ => Err(LuaError::runtime("window_open expects a book or holes")),
    }
}

impl UserData for LuaHole {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("track", |_, this, ()| Ok(i64::from(this.0.track.0)));
        methods.add_method("start", |_, this, ()| Ok(this.0.start.0));
        methods.add_method("length", |_, this, ()| Ok(this.0.length.0));
    }
}

impl UserData for HoleList {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("count", |_, this, ()| Ok(this.0.len() as i64));
    }
}

impl UserData for LuaBook {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("title", |_, this, ()| Ok(this.0.title().to_string()));
        methods.add_method("hole_count", |_, this, ()| Ok(this.0.hole_count() as i64));
    }
}

impl UserData for LuaScale {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("name", |_, this, ()| Ok(this.0.name().to_string()));
        methods.add_method(
            "track_count",
            |_, this, ()| Ok(this.0.tracks().len() as i64),
        );
    }
}

fn value_to_lua(lua: &Lua, value: &Value) -> Result<Option<LuaValue>, LuaError> {
    Ok(Some(match value {
        Value::Empty => return Ok(None),
        Value::Text(text) => LuaValue::String(lua.create_string(text)?),
        Value::File(path) => LuaValue::String(lua.create_string(path.display().to_string())?),
        Value::Integer(number) => LuaValue::Integer(*number),
        Value::Decimal(number) => LuaValue::Number(*number),
        Value::Bool(flag) => LuaValue::Boolean(*flag),
        Value::Scale(scale) => LuaScale(scale.clone()).into_lua(lua)?,
        Value::Book(book) => LuaBook(book.clone()).into_lua(lua)?,
        Value::Holes(holes) => HoleList(holes.clone()).into_lua(lua)?,
        Value::Midi(_) => return Ok(None),
    }))
}

fn outputs_from_lua(result: LuaValue, declared: &[Port]) -> Result<HashMap<String, Value>, String> {
    let outputs: Vec<&Port> = declared
        .iter()
        .filter(|port| port.direction == Direction::Out)
        .collect();
    if outputs.is_empty() {
        return Ok(HashMap::new());
    }
    let LuaValue::Table(table) = result else {
        return Err("run must return a table of output names".into());
    };
    let mut values = HashMap::new();
    for port in outputs {
        let dynamic = table.get::<LuaValue>(port.name.as_str()).map_err(show)?;
        if matches!(dynamic, LuaValue::Nil) {
            if port.optional {
                continue;
            }
            return Err(format!("output {} was not returned", port.name));
        }
        values.insert(port.name.clone(), lua_to_value(&dynamic, port.ty)?);
    }
    Ok(values)
}

fn lua_to_value(dynamic: &LuaValue, ty: DataType) -> Result<Value, String> {
    let mismatch = || format!("returned value is not {}", ty.name());
    Ok(match ty {
        DataType::Text | DataType::File => {
            let LuaValue::String(text) = dynamic else {
                return Err(mismatch());
            };
            let text = text.to_string_lossy();
            if ty == DataType::File {
                Value::File(PathBuf::from(text))
            } else {
                Value::Text(text)
            }
        }
        DataType::Integer => {
            let LuaValue::Integer(number) = dynamic else {
                return Err(mismatch());
            };
            Value::Integer(*number)
        }
        DataType::Decimal => match dynamic {
            LuaValue::Number(number) => Value::Decimal(*number),
            LuaValue::Integer(number) => Value::Decimal(*number as f64),
            _ => return Err(mismatch()),
        },
        DataType::Bool => {
            let LuaValue::Boolean(flag) = dynamic else {
                return Err(mismatch());
            };
            Value::Bool(*flag)
        }
        DataType::Scale => {
            let LuaValue::UserData(data) = dynamic else {
                return Err(mismatch());
            };
            Value::Scale(data.borrow::<LuaScale>().map_err(show)?.0.clone())
        }
        DataType::Book | DataType::BookOrHoles => {
            if let LuaValue::UserData(data) = dynamic {
                if data.is::<LuaBook>() {
                    return Ok(Value::Book(
                        data.borrow::<LuaBook>().map_err(show)?.0.clone(),
                    ));
                }
                if data.is::<HoleList>() {
                    return Ok(Value::Holes(
                        data.borrow::<HoleList>().map_err(show)?.0.clone(),
                    ));
                }
            }
            if matches!(dynamic, LuaValue::Table(_)) {
                return Ok(Value::Holes(holes_from_lua(dynamic)?));
            }
            return Err(mismatch());
        }
        DataType::Holes => Value::Holes(holes_from_lua(dynamic)?),
        DataType::Midi => return Err("a script cannot return midi events".into()),
    })
}

fn holes_from_lua(dynamic: &LuaValue) -> Result<Vec<Hole>, String> {
    match dynamic {
        LuaValue::UserData(data) if data.is::<HoleList>() => {
            Ok(data.borrow::<HoleList>().map_err(show)?.0.clone())
        }
        LuaValue::Table(table) => {
            let mut holes = Vec::new();
            for item in table.sequence_values::<UserDataRef<LuaHole>>() {
                holes.push(item.map_err(show)?.0);
            }
            Ok(holes)
        }
        _ => Err("returned value is not holes".into()),
    }
}

fn lua_text(lua: &Lua, value: &LuaValue) -> Result<String, LuaError> {
    match value {
        LuaValue::Nil => Ok("nil".into()),
        LuaValue::Boolean(flag) => Ok(flag.to_string()),
        LuaValue::Integer(number) => Ok(number.to_string()),
        LuaValue::Number(number) => Ok(number.to_string()),
        LuaValue::String(text) => Ok(text.to_string_lossy()),
        _ => {
            let tostring: Function = lua.globals().get("tostring")?;
            let text: mlua::String = tostring.call(value.clone())?;
            Ok(text.to_string_lossy())
        }
    }
}
