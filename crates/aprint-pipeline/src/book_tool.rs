//! A Lua canvas tool. The state stays alive while the tool is loaded.
//!
//! Check compiles the chunk and reads `title()`. Pointer, key, and paint
//! callbacks run later on that same state. The book userdata stays read-only.
//! A callback returns an edit; the caller applies it as one undo.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aprint_kernel::{Book, Hole, Scale};
use mlua::{ChunkMode, Function, HookTriggers, Lua, Table, Value as LuaValue, Variadic, VmState};

use crate::host::HostHandle;
use crate::script::{self, LuaBook, LuaHole};

/// Time a single tool callback may spend in Lua.
const CALLBACK_BUDGET: Duration = Duration::from_millis(50);

/// What Check learned without activating the tool.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolReport {
    pub title: String,
}

/// Pointer on the book, in millimetres. `track` is set when the pointer is on a track.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolPointer {
    pub x_mm: f64,
    pub y_mm: f64,
    pub track: Option<u16>,
    pub start_us: Option<i64>,
    pub button: Option<ToolButton>,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolButton {
    Left,
    Right,
    Middle,
}

/// One overlay the tool asked the canvas to draw.
#[derive(Clone, Debug, PartialEq)]
pub enum ToolOverlay {
    Hole {
        track: u16,
        start_us: i64,
        length_us: i64,
        label: Option<String>,
    },
    Label {
        x_mm: f64,
        y_mm: f64,
        text: String,
    },
    Line {
        x1_mm: f64,
        y1_mm: f64,
        x2_mm: f64,
        y2_mm: f64,
    },
    Rect {
        x_mm: f64,
        y_mm: f64,
        w_mm: f64,
        h_mm: f64,
    },
    Circle {
        x_mm: f64,
        y_mm: f64,
        r_mm: f64,
    },
}

/// What one callback asked the session to do.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolTurn {
    pub printed: Vec<String>,
    pub effect: ToolEffect,
    pub status: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ToolEffect {
    None,
    AddAndMerge(Vec<Hole>),
    Cut(Vec<Hole>),
    ReplaceHoles(Vec<Hole>),
    ReplaceSelection(Vec<Hole>),
    Select(Vec<Hole>),
}

/// A loaded tool. Dropping it drops the Lua state.
pub struct BookTool {
    lua: Lua,
    printed: Arc<Mutex<Vec<String>>>,
    title: String,
}

impl BookTool {
    /// Compiles `source` and keeps the state. Callbacks are not run yet.
    pub fn load(source: &str, host: &HostHandle) -> Result<Self, String> {
        let report = check_book_tool(source)?;
        let lua = script::prepare(host)?;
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
        Ok(Self {
            lua,
            printed,
            title: report.title,
        })
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    /// Snapshot the open book, the selection, and the instrument for the next callback.
    pub fn bind(
        &self,
        book: &Book,
        selection: &[Hole],
        instrument: Option<&str>,
    ) -> Result<(), String> {
        let selected = self.lua.create_table().map_err(script::show)?;
        for (index, hole) in selection.iter().enumerate() {
            selected
                .set(index + 1, LuaHole(*hole))
                .map_err(script::show)?;
        }
        self.lua
            .globals()
            .set("selection", selected)
            .map_err(script::show)?;
        self.lua
            .globals()
            .set("book", LuaBook(book.clone()))
            .map_err(script::show)?;
        match instrument {
            Some(name) if !name.is_empty() => {
                self.lua
                    .globals()
                    .set("instrument", name)
                    .map_err(script::show)?;
            }
            _ => {
                self.lua
                    .globals()
                    .set("instrument", LuaValue::Nil)
                    .map_err(script::show)?;
            }
        }
        Ok(())
    }

    pub fn activated(&self, scale: &Scale) -> Result<ToolTurn, String> {
        self.call_turn("activated", (), scale)
    }

    pub fn unactivated(&self, scale: &Scale) -> Result<ToolTurn, String> {
        self.call_turn("unactivated", (), scale)
    }

    pub fn mouse_moved(&self, event: &ToolPointer, scale: &Scale) -> Result<ToolTurn, String> {
        self.call_pointer("mouse_moved", event, scale)
    }

    pub fn mouse_pressed(&self, event: &ToolPointer, scale: &Scale) -> Result<ToolTurn, String> {
        self.call_pointer("mouse_pressed", event, scale)
    }

    pub fn mouse_released(&self, event: &ToolPointer, scale: &Scale) -> Result<ToolTurn, String> {
        self.call_pointer("mouse_released", event, scale)
    }

    pub fn mouse_dragged(&self, event: &ToolPointer, scale: &Scale) -> Result<ToolTurn, String> {
        self.call_pointer("mouse_dragged", event, scale)
    }

    pub fn key_typed(&self, key: &str, scale: &Scale) -> Result<ToolTurn, String> {
        self.arm_hook()?;
        let table = self.lua.create_table().map_err(script::show)?;
        table.set("key", key).map_err(script::show)?;
        self.call_turn("key_typed", table, scale)
    }

    /// Overlay for this frame. A missing `paint` draws nothing.
    pub fn paint(&self) -> Result<Vec<ToolOverlay>, String> {
        self.arm_hook()?;
        self.printed
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .clear();
        let Some(function) = self.function("paint")? else {
            return Ok(Vec::new());
        };
        let result: LuaValue = function.call(()).map_err(script::show)?;
        overlays_from_lua(&result)
    }

    fn call_pointer(
        &self,
        name: &str,
        event: &ToolPointer,
        scale: &Scale,
    ) -> Result<ToolTurn, String> {
        self.arm_hook()?;
        let table = pointer_table(&self.lua, event)?;
        self.call_turn(name, table, scale)
    }

    fn call_turn(
        &self,
        name: &str,
        args: impl mlua::IntoLuaMulti,
        scale: &Scale,
    ) -> Result<ToolTurn, String> {
        self.arm_hook()?;
        self.printed
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .clear();
        let Some(function) = self.function(name)? else {
            return Ok(ToolTurn {
                printed: Vec::new(),
                effect: ToolEffect::None,
                status: None,
            });
        };
        let result: LuaValue = function.call(args).map_err(script::show)?;
        let (effect, status) = turn_from_lua(&result, scale)?;
        let printed = self
            .printed
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .clone();
        Ok(ToolTurn {
            printed,
            effect,
            status,
        })
    }

    fn function(&self, name: &str) -> Result<Option<Function>, String> {
        self.lua
            .globals()
            .get::<Option<Function>>(name)
            .map_err(script::show)
    }

    fn arm_hook(&self) -> Result<(), String> {
        let started = Instant::now();
        self.lua
            .set_hook(
                HookTriggers::new().every_nth_instruction(1_000),
                move |_lua, _debug| {
                    if started.elapsed() >= CALLBACK_BUDGET {
                        Err(mlua::Error::external(
                            "the tool ran for more than 50 milliseconds",
                        ))
                    } else {
                        Ok(VmState::Continue)
                    }
                },
            )
            .map_err(script::show)
    }
}

/// Compiles `source` and reads `title()`. Callbacks are not called.
pub fn check_book_tool(source: &str) -> Result<ToolReport, String> {
    if source.trim().is_empty() {
        return Err("the tool is empty".into());
    }
    let host = crate::share(crate::FolderHost::default());
    let lua = script::prepare(&host)?;
    lua.load(source)
        .set_name("tool")
        .set_mode(ChunkMode::Text)
        .into_function()
        .map_err(script::show)?;
    script::load(&lua, source)?;
    let title = match lua
        .globals()
        .get::<Option<Function>>("title")
        .map_err(script::show)?
    {
        Some(function) => function.call::<String>(()).unwrap_or_default(),
        None => String::new(),
    };
    Ok(ToolReport { title })
}

fn pointer_table(lua: &Lua, event: &ToolPointer) -> Result<Table, String> {
    let table = lua.create_table().map_err(script::show)?;
    table.set("x_mm", event.x_mm).map_err(script::show)?;
    table.set("y_mm", event.y_mm).map_err(script::show)?;
    match event.track {
        Some(track) => table.set("track", i64::from(track)).map_err(script::show)?,
        None => table.set("track", LuaValue::Nil).map_err(script::show)?,
    }
    match event.start_us {
        Some(start) => table.set("start_us", start).map_err(script::show)?,
        None => table.set("start_us", LuaValue::Nil).map_err(script::show)?,
    }
    match event.button {
        Some(ToolButton::Left) => table.set("button", "left").map_err(script::show)?,
        Some(ToolButton::Right) => table.set("button", "right").map_err(script::show)?,
        Some(ToolButton::Middle) => table.set("button", "middle").map_err(script::show)?,
        None => table.set("button", LuaValue::Nil).map_err(script::show)?,
    }
    table.set("shift", event.shift).map_err(script::show)?;
    table.set("ctrl", event.ctrl).map_err(script::show)?;
    table.set("alt", event.alt).map_err(script::show)?;
    Ok(table)
}

fn turn_from_lua(result: &LuaValue, scale: &Scale) -> Result<(ToolEffect, Option<String>), String> {
    let LuaValue::Table(table) = result else {
        if matches!(result, LuaValue::Nil) {
            return Ok((ToolEffect::None, None));
        }
        return Err("a tool callback must return a table".into());
    };
    let status = table
        .get::<Option<String>>("status")
        .map_err(script::show)?
        .filter(|text| !text.is_empty());
    let keys = [
        "add_and_merge",
        "cut",
        "replace_holes",
        "replace_selection",
        "select",
    ];
    let mut chosen: Option<(&str, LuaValue)> = None;
    for key in keys {
        let value = table.get::<LuaValue>(key).map_err(script::show)?;
        if matches!(value, LuaValue::Nil) {
            continue;
        }
        if chosen.is_some() {
            return Err("a tool callback returned more than one edit".into());
        }
        chosen = Some((key, value));
    }
    let Some((key, value)) = chosen else {
        return Ok((ToolEffect::None, status));
    };
    let holes = script::holes_from_lua(&value)?;
    validate(scale, &holes)?;
    let effect = match key {
        "add_and_merge" => ToolEffect::AddAndMerge(holes),
        "cut" => ToolEffect::Cut(holes),
        "replace_holes" => ToolEffect::ReplaceHoles(holes),
        "replace_selection" => ToolEffect::ReplaceSelection(holes),
        "select" => ToolEffect::Select(holes),
        _ => ToolEffect::None,
    };
    Ok((effect, status))
}

fn overlays_from_lua(result: &LuaValue) -> Result<Vec<ToolOverlay>, String> {
    let LuaValue::Table(table) = result else {
        if matches!(result, LuaValue::Nil) {
            return Ok(Vec::new());
        }
        return Err("paint must return a table".into());
    };
    let mut overlays = Vec::new();
    for row in table.sequence_values::<Table>() {
        let row = row.map_err(script::show)?;
        let kind = row
            .get::<Option<String>>("kind")
            .map_err(script::show)?
            .unwrap_or_else(|| "hole".into());
        match kind.as_str() {
            "hole" => {
                let track = row
                    .get::<i64>("track")
                    .map_err(script::show)
                    .and_then(|track| {
                        u16::try_from(track).map_err(|_| "overlay track does not fit".into())
                    })?;
                let start_us = row.get::<i64>("start_us").map_err(script::show)?;
                let length_us = row.get::<i64>("length_us").map_err(script::show)?;
                if length_us < 1 {
                    return Err("a hole length must be at least 1 microsecond".into());
                }
                let label = row
                    .get::<Option<String>>("label")
                    .map_err(script::show)?
                    .filter(|text| !text.is_empty());
                overlays.push(ToolOverlay::Hole {
                    track,
                    start_us,
                    length_us,
                    label,
                });
            }
            "label" => {
                let x_mm = overlay_mm(&row, "x_mm")?;
                let y_mm = overlay_mm(&row, "y_mm")?;
                let text = row
                    .get::<Option<String>>("text")
                    .map_err(script::show)?
                    .filter(|text| !text.is_empty())
                    .ok_or_else(|| "a label overlay needs text".to_string())?;
                overlays.push(ToolOverlay::Label { x_mm, y_mm, text });
            }
            "line" => {
                overlays.push(ToolOverlay::Line {
                    x1_mm: overlay_mm(&row, "x1_mm")?,
                    y1_mm: overlay_mm(&row, "y1_mm")?,
                    x2_mm: overlay_mm(&row, "x2_mm")?,
                    y2_mm: overlay_mm(&row, "y2_mm")?,
                });
            }
            "rect" => {
                overlays.push(ToolOverlay::Rect {
                    x_mm: overlay_mm(&row, "x_mm")?,
                    y_mm: overlay_mm(&row, "y_mm")?,
                    w_mm: overlay_positive_mm(&row, "w_mm")?,
                    h_mm: overlay_positive_mm(&row, "h_mm")?,
                });
            }
            "circle" => {
                overlays.push(ToolOverlay::Circle {
                    x_mm: overlay_mm(&row, "x_mm")?,
                    y_mm: overlay_mm(&row, "y_mm")?,
                    r_mm: overlay_positive_mm(&row, "r_mm")?,
                });
            }
            other => return Err(format!("unknown overlay kind {other}")),
        }
    }
    Ok(overlays)
}

fn overlay_mm(row: &Table, key: &str) -> Result<f64, String> {
    let value = script::lua_number(row.get::<LuaValue>(key).map_err(script::show)?)
        .map_err(script::show)?;
    if !value.is_finite() {
        return Err(format!("{key} must be a finite number"));
    }
    Ok(value)
}

fn overlay_positive_mm(row: &Table, key: &str) -> Result<f64, String> {
    let value = overlay_mm(row, key)?;
    if value <= 0.0 {
        return Err(format!("{key} must be greater than 0"));
    }
    Ok(value)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{share, FolderHost};
    use aprint_kernel::{Mm, TimeUs, TrackDef, TrackIndex};

    fn scale() -> Scale {
        Scale::builder("notes")
            .width(Mm(40.0))
            .first_track_axis(Mm(5.0))
            .track_width(Mm(2.0))
            .intertrack(Mm(3.0))
            .speed_mm_s(10.0)
            .tracks(vec![
                TrackDef::Note {
                    midi: 60,
                    pipe_stop_group: None,
                },
                TrackDef::Note {
                    midi: 62,
                    pipe_stop_group: None,
                },
            ])
            .build()
            .expect("scale")
    }

    fn book() -> Book {
        Book::new(scale(), "tool")
    }

    const PUNCH: &str = r#"
local size_mm = 5
local hover = nil

function title()
    return "Punch"
end

function mouse_moved(event)
    hover = event
end

function mouse_released(event)
    if event.track == nil then
        return
    end
    local length = book:scale():mm_to_time(size_mm)
    local h = hole(event.track, event.start_us, length)
    if event.button == "right" then
        return { cut = { h } }
    end
    return { add_and_merge = { h } }
end

function key_typed(event)
    if event.key == "+" then
        size_mm = size_mm + 1
    elseif event.key == "-" then
        size_mm = math.max(1, size_mm - 1)
    end
end

function paint()
    if hover == nil or hover.track == nil then
        return {}
    end
    local length = book:scale():mm_to_time(size_mm)
    return {
        { kind = "hole", track = hover.track, start_us = hover.start_us, length_us = length, label = tostring(size_mm) .. " mm" },
    }
end
"#;

    #[test]
    fn punch_tool_keeps_size_and_returns_a_hole() {
        let host = share(FolderHost::default());
        let tool = BookTool::load(PUNCH, &host).expect("load");
        assert_eq!(tool.title(), "Punch");
        let book = book();
        tool.bind(&book, &[], None).expect("bind");
        tool.activated(book.scale()).expect("activated");
        let hover = ToolPointer {
            x_mm: 10.0,
            y_mm: 5.0,
            track: Some(0),
            start_us: Some(100_000),
            button: None,
            shift: false,
            ctrl: false,
            alt: false,
        };
        tool.mouse_moved(&hover, book.scale()).expect("moved");
        let overlay = tool.paint().expect("paint");
        assert_eq!(overlay.len(), 1);
        tool.key_typed("+", book.scale()).expect("plus");
        let overlay = tool.paint().expect("paint after plus");
        match &overlay[0] {
            ToolOverlay::Hole {
                length_us, label, ..
            } => {
                assert_eq!(*length_us, book.scale().mm_to_time(Mm(6.0)).0);
                assert_eq!(label.as_deref(), Some("6 mm"));
            }
            other => panic!("expected a hole overlay, got {other:?}"),
        }
        let click = ToolPointer {
            button: Some(ToolButton::Left),
            ..hover
        };
        let turn = tool.mouse_released(&click, book.scale()).expect("release");
        match turn.effect {
            ToolEffect::AddAndMerge(holes) => {
                assert_eq!(holes.len(), 1);
                assert_eq!(holes[0].track, TrackIndex(0));
                assert_eq!(holes[0].start, TimeUs(100_000));
                assert_eq!(holes[0].length.0, book.scale().mm_to_time(Mm(6.0)).0);
            }
            other => panic!("expected add_and_merge, got {other:?}"),
        }
    }

    #[test]
    fn empty_source_and_two_edits_fail() {
        assert!(check_book_tool("").is_err());
        let host = share(FolderHost::default());
        let tool = BookTool::load(
            r#"
function mouse_released(event)
    return { add_and_merge = { hole(0, 0, 10) }, cut = { hole(0, 0, 10) } }
end
"#,
            &host,
        )
        .expect("load");
        let book = book();
        tool.bind(&book, &[], None).expect("bind");
        let event = ToolPointer {
            x_mm: 0.0,
            y_mm: 5.0,
            track: Some(0),
            start_us: Some(0),
            button: Some(ToolButton::Left),
            shift: false,
            ctrl: false,
            alt: false,
        };
        let err = tool
            .mouse_released(&event, book.scale())
            .expect_err("two edits");
        assert!(err.contains("more than one edit"), "{err}");
    }

    #[test]
    fn a_loop_hits_the_callback_budget() {
        let host = share(FolderHost::default());
        let tool = BookTool::load(
            r#"
function mouse_moved(event)
    while true do end
end
"#,
            &host,
        )
        .expect("load");
        let book = book();
        tool.bind(&book, &[], None).expect("bind");
        let event = ToolPointer {
            x_mm: 0.0,
            y_mm: 5.0,
            track: Some(0),
            start_us: Some(0),
            button: None,
            shift: false,
            ctrl: false,
            alt: false,
        };
        let err = tool.mouse_moved(&event, book.scale()).expect_err("budget");
        assert!(err.contains("50 milliseconds"), "{err}");
    }

    #[test]
    fn paint_returns_line_rect_and_circle() {
        let host = share(FolderHost::default());
        let tool = BookTool::load(
            r#"
function paint()
    return {
        { kind = "line", x1_mm = 1, y1_mm = 2, x2_mm = 8, y2_mm = 4 },
        { kind = "rect", x_mm = 3, y_mm = 5, w_mm = 6, h_mm = 2 },
        { kind = "circle", x_mm = 10, y_mm = 7, r_mm = 1.5 },
    }
end
"#,
            &host,
        )
        .expect("load");
        let book = book();
        tool.bind(&book, &[], None).expect("bind");
        let overlay = tool.paint().expect("paint");
        assert_eq!(
            overlay,
            vec![
                ToolOverlay::Line {
                    x1_mm: 1.0,
                    y1_mm: 2.0,
                    x2_mm: 8.0,
                    y2_mm: 4.0,
                },
                ToolOverlay::Rect {
                    x_mm: 3.0,
                    y_mm: 5.0,
                    w_mm: 6.0,
                    h_mm: 2.0,
                },
                ToolOverlay::Circle {
                    x_mm: 10.0,
                    y_mm: 7.0,
                    r_mm: 1.5,
                },
            ]
        );
    }

    #[test]
    fn a_circle_overlay_needs_a_positive_radius() {
        let host = share(FolderHost::default());
        let tool = BookTool::load(
            r#"
function paint()
    return { { kind = "circle", x_mm = 1, y_mm = 1, r_mm = 0 } }
end
"#,
            &host,
        )
        .expect("load");
        let book = book();
        tool.bind(&book, &[], None).expect("bind");
        let err = tool.paint().expect_err("radius");
        assert!(err.contains("r_mm must be greater than 0"), "{err}");
    }
}
