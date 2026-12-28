//! Script boxes. The script names its ports and returns outputs by name.
//!
//! Lua is created for one call and then dropped. The functions registered on
//! that state are the host binding: repository, book files, the active book,
//! and opening a book. They call [`PipelineHost`] and do not know whether a
//! window is attached.

use std::collections::HashMap;
use std::path::PathBuf;

use aprint_kernel::{midi_label, Book, Hole, Scale, TimeUs, TrackIndex};
use mlua::{
    Error as LuaError, Function, IntoLua, Lua, LuaOptions, StdLib, Table, UserData,
    UserDataMethods, UserDataRef, Value as LuaValue, Variadic,
};

use crate::host::HostHandle;
use crate::midi_events::{read_midi, MidiFile};
use crate::model::{DataType, Direction, Port};
use crate::value::Value;

#[derive(Clone, Debug)]
pub struct HoleList(pub Vec<Hole>);

/// Lua view of a hole. The kernel type stays out of the Lua trait.
#[derive(Clone, Copy)]
pub(crate) struct LuaHole(pub Hole);

/// Lua view of a book. Scripts can read it. They do not edit it.
#[derive(Clone)]
pub(crate) struct LuaBook(pub Book);

/// Lua view of a scale.
#[derive(Clone)]
pub(crate) struct LuaScale(pub Scale);

/// Lua view of a MIDI or KAR file. Scripts can read it. They do not edit it.
#[derive(Clone)]
pub(crate) struct LuaMidi(pub(crate) MidiFile);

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

pub(crate) fn prepare(host: &HostHandle) -> Result<Lua, String> {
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

pub(crate) fn load(lua: &Lua, source: &str) -> Result<(), String> {
    lua.load(source).set_name("script").exec().map_err(show)
}

pub(crate) fn show(err: LuaError) -> String {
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
    lua.globals()
        .set(
            "holes_merge",
            lua.create_function(|_, value: LuaValue| {
                let holes = holes_from_lua(&value).map_err(LuaError::runtime)?;
                Ok(HoleList(merge_holes(holes)))
            })
            .map_err(show)?,
        )
        .map_err(show)?;
    lua.globals()
        .set(
            "midi_read",
            lua.create_function(|_, path: String| {
                let bytes = std::fs::read(&path)
                    .map_err(|err| LuaError::runtime(format!("Could not read {path}: {err}")))?;
                read_midi(&bytes).map(LuaMidi).map_err(LuaError::runtime)
            })
            .map_err(show)?,
        )
        .map_err(show)?;
    lua.globals()
        .set(
            "midi_holes",
            lua
                .create_function(
                    |lua,
                     (song, scale, semitones): (
                        UserDataRef<LuaMidi>,
                        UserDataRef<LuaScale>,
                        i64,
                    )| {
                        let shift = i32::try_from(semitones)
                            .map_err(|_| LuaError::runtime("semitones do not fit"))?;
                        let imported = aprint_formats::import_midi(song.0.bytes(), &scale.0, shift)
                            .map_err(LuaError::runtime)?;
                        let holes = HoleList(
                            imported
                                .book
                                .holes()
                                .into_iter()
                                .map(|(_, hole)| hole)
                                .collect(),
                        );
                        let missed = lua.create_table()?;
                        for (index, note) in imported.unmatched.iter().enumerate() {
                            let row = lua.create_table()?;
                            row.set("key", i64::from(note.midi))?;
                            row.set("start", note.start.0)?;
                            row.set("length", note.length.0)?;
                            missed.set(index + 1, row)?;
                        }
                        Ok((holes, missed))
                    },
                )
                .map_err(show)?,
        )
        .map_err(show)?;
    lua.globals()
        .set(
            "midi_lyrics",
            lua.create_function(|_, (song, texts): (UserDataRef<LuaMidi>, Table)| {
                let mut lines = Vec::new();
                for text in texts.sequence_values::<String>() {
                    lines.push(text?);
                }
                song.0
                    .with_lyrics(lines)
                    .map(LuaMidi)
                    .map_err(LuaError::runtime)
            })
            .map_err(show)?,
        )
        .map_err(show)?;
    lua.globals()
        .set(
            "midi_write",
            lua.create_function(|_, (song, path): (UserDataRef<LuaMidi>, String)| {
                let bytes = song.0.to_bytes().map_err(LuaError::runtime)?;
                std::fs::write(&path, bytes)
                    .map_err(|err| LuaError::runtime(format!("Could not write {path}: {err}")))?;
                Ok(())
            })
            .map_err(show)?,
        )
        .map_err(show)?;
    Ok(())
}

/// Overlapping or touching holes on one track become one span.
pub(crate) fn merge_holes(holes: Vec<Hole>) -> Vec<Hole> {
    let mut by_track: std::collections::BTreeMap<u16, Vec<Hole>> =
        std::collections::BTreeMap::new();
    for hole in holes {
        by_track.entry(hole.track.0).or_default().push(hole);
    }
    let mut merged = Vec::new();
    for (track, mut list) in by_track {
        list.sort_by_key(|hole| (hole.start.0, hole.length.0));
        let mut clusters: Vec<Hole> = Vec::new();
        for hole in list {
            if let Some(last) = clusters.last_mut() {
                let last_end = last.start.0.saturating_add(last.length.0);
                let hole_end = hole.start.0.saturating_add(hole.length.0);
                let touches = !(last.start.0 > hole_end || last_end < hole.start.0);
                if touches {
                    let start = last.start.0.min(hole.start.0);
                    let end = last_end.max(hole_end);
                    *last = Hole::new(TrackIndex(track), TimeUs(start), TimeUs(end - start));
                    continue;
                }
            }
            clusters.push(hole);
        }
        merged.extend(clusters);
    }
    merged
}

fn openable(value: &LuaValue) -> Result<Value, LuaError> {
    match value {
        LuaValue::UserData(data) if data.is::<LuaBook>() => {
            Ok(Value::Book(Box::new(data.borrow::<LuaBook>()?.0.clone())))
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
        methods.add_method("holes", |lua, this, ()| {
            let list = lua.create_table()?;
            for (index, (_, hole)) in this.0.holes().into_iter().enumerate() {
                list.set(index + 1, LuaHole(hole))?;
            }
            Ok(list)
        });
        methods.add_method("scale", |_, this, ()| Ok(LuaScale(this.0.scale().clone())));
        methods.add_method("tempos", |lua, this, ()| book_tempo_rows(lua, &this.0));
        methods.add_method("signatures", |lua, this, ()| {
            book_signature_rows(lua, &this.0)
        });
    }
}

impl UserData for LuaScale {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("name", |_, this, ()| Ok(this.0.name().to_string()));
        methods.add_method(
            "track_count",
            |_, this, ()| Ok(this.0.tracks().len() as i64),
        );
        methods.add_method("track", |lua, this, index: i64| {
            track_table(lua, &this.0, index)
        });
        methods.add_method("mm_to_time", |_, this, mm: LuaValue| {
            let mm = lua_number(mm)?;
            Ok(this.0.mm_to_time(aprint_kernel::Mm(mm)).0)
        });
        methods.add_method("time_to_mm", |_, this, us: LuaValue| {
            let us = lua_integer(us)?;
            Ok(this.0.time_to_mm(TimeUs(us)).0)
        });
    }
}

impl UserData for LuaMidi {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("title", |_, this, ()| Ok(this.0.title().to_string()));
        methods.add_method("note_count", |_, this, ()| Ok(this.0.notes().len() as i64));
        methods.add_method(
            "lyric_count",
            |_, this, ()| Ok(this.0.lyrics().len() as i64),
        );
        methods.add_method("karaoke", |_, this, ()| Ok(this.0.karaoke()));
        methods.add_method("format", |_, this, ()| Ok(i64::from(this.0.format())));
        methods.add_method("track_count", |_, this, ()| Ok(this.0.track_count() as i64));
        methods.add_method("notes", |lua, this, ()| note_rows(lua, &this.0));
        methods.add_method("lyrics", |lua, this, ()| lyric_rows(lua, &this.0));
        methods.add_method("tempos", |lua, this, ()| tempo_rows(lua, &this.0));
        methods.add_method("signatures", |lua, this, ()| signature_rows(lua, &this.0));
    }
}

fn note_rows(lua: &Lua, song: &MidiFile) -> Result<Table, LuaError> {
    let list = lua.create_table()?;
    for (index, note) in song.notes().iter().enumerate() {
        let row = lua.create_table()?;
        row.set("channel", i64::from(note.channel))?;
        row.set("key", i64::from(note.note))?;
        row.set("name", midi_label(i32::from(note.note)))?;
        row.set("start", note.start_us)?;
        row.set("length", note.length_us)?;
        row.set("velocity", i64::from(note.velocity))?;
        row.set("track", i64::from(note.track))?;
        list.set(index + 1, row)?;
    }
    Ok(list)
}

fn lyric_rows(lua: &Lua, song: &MidiFile) -> Result<Table, LuaError> {
    let list = lua.create_table()?;
    for (index, lyric) in song.lyrics().iter().enumerate() {
        let row = lua.create_table()?;
        row.set("start", lyric.start_us)?;
        row.set("text", lyric.text.clone())?;
        row.set("kind", lyric.kind.name())?;
        row.set("track", i64::from(lyric.track))?;
        list.set(index + 1, row)?;
    }
    Ok(list)
}

/// Tempo events of a book, with the fields of a MIDI file.
fn book_tempo_rows(lua: &Lua, book: &Book) -> Result<Table, LuaError> {
    let list = lua.create_table()?;
    for (_, time, event) in book.events() {
        if let aprint_kernel::Event::Tempo { crotchet } = event {
            let row = lua.create_table()?;
            row.set("start", time.0)?;
            row.set("crotchet", crotchet.0)?;
            list.push(row)?;
        }
    }
    Ok(list)
}

fn book_signature_rows(lua: &Lua, book: &Book) -> Result<Table, LuaError> {
    let list = lua.create_table()?;
    for (_, time, event) in book.events() {
        if let aprint_kernel::Event::Signature {
            numerator,
            denominator,
        } = event
        {
            let row = lua.create_table()?;
            row.set("start", time.0)?;
            row.set("numerator", i64::from(numerator))?;
            row.set("denominator", i64::from(denominator))?;
            list.push(row)?;
        }
    }
    Ok(list)
}

fn tempo_rows(lua: &Lua, song: &MidiFile) -> Result<Table, LuaError> {
    let list = lua.create_table()?;
    for (index, tempo) in song.tempos().iter().enumerate() {
        let row = lua.create_table()?;
        row.set("start", tempo.start_us)?;
        row.set("crotchet", tempo.crotchet_us)?;
        list.set(index + 1, row)?;
    }
    Ok(list)
}

fn signature_rows(lua: &Lua, song: &MidiFile) -> Result<Table, LuaError> {
    let list = lua.create_table()?;
    for (index, signature) in song.signatures().iter().enumerate() {
        let row = lua.create_table()?;
        row.set("start", signature.start_us)?;
        row.set("numerator", i64::from(signature.numerator))?;
        row.set("denominator", i64::from(signature.denominator))?;
        list.set(index + 1, row)?;
    }
    Ok(list)
}

fn track_table(lua: &Lua, scale: &Scale, index: i64) -> Result<Table, LuaError> {
    let index = usize::try_from(index).map_err(|_| LuaError::runtime("track does not fit"))?;
    let Some(track) = scale.tracks().get(index) else {
        return Err(LuaError::runtime(format!(
            "track {index} is outside the scale"
        )));
    };
    let table = lua.create_table()?;
    match track {
        aprint_kernel::TrackDef::Silent => {
            table.set("kind", "silent")?;
        }
        aprint_kernel::TrackDef::Note {
            midi,
            pipe_stop_group,
        } => {
            table.set("kind", "note")?;
            table.set("midi", i64::from(*midi))?;
            if let Some(group) = pipe_stop_group {
                table.set("group", group.clone())?;
            }
        }
        aprint_kernel::TrackDef::Percussion { midi, .. } => {
            table.set("kind", "percussion")?;
            table.set("midi", i64::from(*midi))?;
        }
        aprint_kernel::TrackDef::RegisterStart { group, stop, .. } => {
            table.set("kind", "register_start")?;
            table.set("group", group.clone())?;
            table.set("stop", stop.clone())?;
        }
        aprint_kernel::TrackDef::RegisterReset { group, .. } => {
            table.set("kind", "register_reset")?;
            table.set("group", group.clone())?;
        }
    }
    Ok(table)
}

pub(crate) fn lua_number(value: LuaValue) -> Result<f64, LuaError> {
    match value {
        LuaValue::Integer(number) => Ok(number as f64),
        LuaValue::Number(number) => Ok(number),
        _ => Err(LuaError::runtime("expected a number")),
    }
}

pub(crate) fn lua_integer(value: LuaValue) -> Result<i64, LuaError> {
    match value {
        LuaValue::Integer(number) => Ok(number),
        LuaValue::Number(number) if number.fract() == 0.0 => Ok(number as i64),
        _ => Err(LuaError::runtime("expected an integer")),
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
        Value::Book(book) => LuaBook(book.as_ref().clone()).into_lua(lua)?,
        Value::Holes(holes) => HoleList(holes.clone()).into_lua(lua)?,
        Value::Midi(file) => LuaMidi(file.clone()).into_lua(lua)?,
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
                    return Ok(Value::Book(Box::new(
                        data.borrow::<LuaBook>().map_err(show)?.0.clone(),
                    )));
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
        DataType::Midi => {
            let LuaValue::UserData(data) = dynamic else {
                return Err(mismatch());
            };
            if !data.is::<LuaMidi>() {
                return Err(mismatch());
            }
            Value::Midi(data.borrow::<LuaMidi>().map_err(show)?.0.clone())
        }
    })
}

pub(crate) fn holes_from_lua(dynamic: &LuaValue) -> Result<Vec<Hole>, String> {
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

pub(crate) fn lua_text(lua: &Lua, value: &LuaValue) -> Result<String, LuaError> {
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
