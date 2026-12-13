use std::collections::BTreeMap;

use crate::scale_build::{build_scale, fmt_f64, non_empty, ScaleParts};
use crate::{
    midi_code, midi_label, Constraint, FormatError, Mm, PipeStop, PipeStopGroup, Scale, TrackDef,
};

/// Read a `.gamme` document. Missing `version` means 0. Versions 0 through 6 are accepted.
pub fn read_gamme(text: &str) -> Result<Scale, FormatError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let version = scan_version(text)?;
    parse_gamme(text, version)
}

/// Write a scale as gamme version 6.
///
/// Note labels are stored an octave below the MIDI number (`midi_label(midi - 12)`),
/// which is what version 6 readers add back.
pub fn write_gamme(scale: &Scale) -> Result<String, FormatError> {
    let mut out = String::new();
    let name = scale.name();
    let name = name.replace(['\n', '\r'], " ");
    out.push_str("# Gamme File ");
    out.push_str(&name);
    out.push('\n');
    write_kv(&mut out, "version", "6");
    out.push_str("# Gamme description \n");
    write_kv(&mut out, "width", &fmt_f64(mm_value(scale.width())));
    write_kv(&mut out, "name", scale.name());
    write_kv(
        &mut out,
        "intertrack",
        &fmt_f64(mm_value(scale.intertrack())),
    );
    write_kv(
        &mut out,
        "firsttrackoffset",
        &fmt_f64(mm_value(scale.first_track_axis())),
    );
    write_kv(
        &mut out,
        "perforationwidth",
        &fmt_f64(mm_value(scale.track_width())),
    );
    write_kv(&mut out, "speed", &fmt_f64(scale.speed_mm_s()));
    write_kv(&mut out, "tracknumber", &scale.tracks().len().to_string());
    write_kv(&mut out, "infos", scale.informations());
    if let Some(state) = scale.state() {
        write_kv(&mut out, "state", state);
    }
    if scale.book_moving_right_to_left() {
        write_kv(&mut out, "rightToLeft", "true");
    }
    if let Some(contact) = scale.contact() {
        write_kv(&mut out, "contact", contact);
    }
    write_kv(
        &mut out,
        "preferredviewedinverted",
        if scale.preferred_viewed_inverted() {
            "true"
        } else {
            "false"
        },
    );
    if let Some(rendering) = scale.rendering() {
        write_kv(&mut out, "rendering", rendering);
    }
    out.push_str("\n\n\n");

    let groups = scale.pipe_stops();
    if !groups.is_empty() {
        out.push_str("# registers description \n");
        write_kv(&mut out, "pipestopgroupcount", &groups.len().to_string());
        for (index, group) in groups.iter().enumerate() {
            write_kv(
                &mut out,
                &format!("pipestopgroup.{index}"),
                group_name(group),
            );
            for stop in group_stops(group) {
                write_kv(
                    &mut out,
                    &format!("pipestopdefname.{index}"),
                    stop_name(stop),
                );
                write_kv(
                    &mut out,
                    &format!("pipestopdefregistercontrolled.{index}"),
                    if stop_controlled(stop) {
                        "true"
                    } else {
                        "false"
                    },
                );
            }
        }
    }

    let constraints = scale.constraints();
    if !constraints.is_empty() {
        out.push_str("# constraints description \n");
        for constraint in constraints {
            match constraint {
                Constraint::MinimumHoleLength(mm) => {
                    write_kv(&mut out, "minimumholelength", &fmt_f64(mm_value(*mm)));
                }
                Constraint::MinimumInterHoleLength(mm) => {
                    write_kv(&mut out, "minimuminterholelength", &fmt_f64(mm_value(*mm)));
                }
            }
        }
    }

    out.push_str("# properties \n");
    let mut properties: Vec<(&str, &str)> = scale
        .properties()
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    properties.sort_by(|a, b| a.0.cmp(b.0));
    for (index, (key, value)) in properties.iter().enumerate() {
        write_kv(
            &mut out,
            &format!("property.{index}"),
            &format!("{key}|{value}"),
        );
    }

    out.push_str("# track description \n");
    let mut current_group: Option<String> = None;
    for (index, track) in scale.tracks().iter().enumerate() {
        match track {
            TrackDef::Silent => {}
            TrackDef::Note {
                midi,
                pipe_stop_group,
            } => {
                let group = pipe_stop_group.as_deref();
                if group != current_group.as_deref() {
                    write_kv(&mut out, "registerset", group.unwrap_or(""));
                    current_group = pipe_stop_group.clone();
                }
                let label = midi_label(i32::from(*midi) - 12);
                write_kv(&mut out, &index.to_string(), &label);
            }
            TrackDef::Percussion {
                midi,
                delay,
                length,
            } => {
                write_kv(
                    &mut out,
                    &index.to_string(),
                    &format_timed(&format!("p{midi}"), *delay, *length),
                );
            }
            TrackDef::RegisterReset {
                group,
                length,
                delay,
            } => {
                write_kv(
                    &mut out,
                    &index.to_string(),
                    &format_timed(&format!("rr:{group}"), *delay, *length),
                );
            }
            TrackDef::RegisterStart {
                group,
                stop,
                length,
                delay,
            } => {
                write_kv(
                    &mut out,
                    &index.to_string(),
                    &format_timed(&format!("rs:{group}:{stop}"), *delay, *length),
                );
            }
        }
    }
    Ok(out)
}

fn write_kv(out: &mut String, key: &str, value: &str) {
    out.push_str(key);
    out.push('=');
    out.push_str(&value.replace('\n', "<EOL>"));
    out.push('\n');
}

fn format_timed(head: &str, delay: Option<Mm>, length: Option<Mm>) -> String {
    let Some(delay) = delay else {
        return head.to_string();
    };
    match length {
        Some(length) => format!(
            "{head},{},{}",
            fmt_f64(mm_value(delay)),
            fmt_f64(mm_value(length))
        ),
        None => format!("{head},{}", fmt_f64(mm_value(delay))),
    }
}

fn scan_version(text: &str) -> Result<u32, FormatError> {
    let mut version = 0u32;
    for (idx, raw) in text.lines().enumerate() {
        let line_no = idx + 1;
        let Some((key, value)) = split_entry(raw) else {
            continue;
        };
        if key.eq_ignore_ascii_case("version") {
            if value.is_empty() {
                return Err(FormatError::gamme(line_no, "empty version"));
            }
            version = value
                .parse::<u32>()
                .map_err(|_| FormatError::gamme(line_no, format!("invalid version {value}")))?;
        }
    }
    if version > 6 {
        return Err(FormatError::message(format!(
            "unsupported gamme version {version}"
        )));
    }
    Ok(version)
}

struct GroupBuild {
    name: String,
    stops: Vec<PipeStop>,
    pending_name: Option<String>,
}

struct IndexedGroup {
    name: String,
    stops: Vec<PipeStop>,
}

fn parse_gamme(text: &str, version: u32) -> Result<Scale, FormatError> {
    let mut name = String::new();
    let mut width = None;
    let mut intertrack = None;
    let mut first_track = None;
    let mut track_width = None;
    let mut speed = None;
    let mut tracks = Vec::new();
    let mut sized = false;
    let mut infos = String::new();
    let mut state = None;
    let mut contact = None;
    let mut preferred = false;
    let mut right_to_left = false;
    let mut rendering = None;
    let mut constraints = Vec::new();
    let mut properties = BTreeMap::new();
    let mut current_group: Option<String> = None;
    let mut open_group: Option<GroupBuild> = None;
    let mut groups = Vec::new();
    let mut indexed_groups: Vec<IndexedGroup> = Vec::new();

    for (idx, raw) in text.lines().enumerate() {
        let line_no = idx + 1;
        let Some((key_raw, value_raw)) = split_entry(raw) else {
            continue;
        };
        let key = key_raw.to_ascii_lowercase();
        let value = value_raw.replace("<EOL>", "\n");

        if key == "registerset" || key == "classification" {
            current_group = non_empty(&value);
            continue;
        }
        if value.is_empty() {
            continue;
        }

        let result = (|| match key.as_str() {
            "version" => Ok(()),
            "width" => {
                width = Some(parse_f64(&value)?);
                Ok(())
            }
            "name" => {
                name = value;
                Ok(())
            }
            "intertrack" => {
                intertrack = Some(parse_f64(&value)?);
                Ok(())
            }
            "firsttrackoffset" => {
                first_track = Some(parse_f64(&value)?);
                Ok(())
            }
            "perforationwidth" => {
                track_width = Some(parse_f64(&value)?);
                Ok(())
            }
            "speed" => {
                speed = Some(parse_f64(&value)?);
                Ok(())
            }
            "tracknumber" => {
                let count = parse_usize(&value)?;
                resize_tracks(&mut tracks, count);
                sized = true;
                Ok(())
            }
            "infos" => {
                infos = value;
                Ok(())
            }
            "state" => {
                state = non_empty(&value);
                Ok(())
            }
            "contact" => {
                contact = non_empty(&value);
                Ok(())
            }
            "preferredviewedinverted" => {
                preferred = parse_bool(&value);
                Ok(())
            }
            "righttoleft" => {
                right_to_left = parse_bool(&value);
                Ok(())
            }
            "rendering" => {
                rendering = non_empty(&value);
                Ok(())
            }
            "minimumholelength" => {
                constraints.push(Constraint::MinimumHoleLength(Mm(parse_f64(&value)?)));
                Ok(())
            }
            "minimuminterholelength" => {
                constraints.push(Constraint::MinimumInterHoleLength(Mm(parse_f64(&value)?)));
                Ok(())
            }
            "pipestopgroupcount" | "registersetcount" => Ok(()),
            _ if key.starts_with("pipestopgroup.") => {
                push_group(&mut open_group, &mut groups);
                open_group = Some(GroupBuild {
                    name: value,
                    stops: Vec::new(),
                    pending_name: None,
                });
                Ok(())
            }
            _ if key.starts_with("pipestopdefname.") => {
                let group = open_group.as_mut().ok_or_else(|| {
                    FormatError::message("pipe stop name without a pipe stop group")
                })?;
                group.pending_name = Some(value);
                Ok(())
            }
            _ if key.starts_with("pipestopdefregistercontrolled.") => {
                let group = open_group.as_mut().ok_or_else(|| {
                    FormatError::message("pipe stop flag without a pipe stop group")
                })?;
                let stop_name = group.pending_name.take().ok_or_else(|| {
                    FormatError::message("pipe stop flag without a pipe stop name")
                })?;
                group.stops.push(PipeStop {
                    name: stop_name,
                    register_controlled: value == "true",
                });
                Ok(())
            }
            _ if key.starts_with("registersetcomposition.") => {
                let index = suffix_index(&key)?;
                let slot = indexed_slot(&mut indexed_groups, index);
                slot.stops.push(PipeStop {
                    name: value,
                    register_controlled: true,
                });
                Ok(())
            }
            _ if key.starts_with("registerset.") => {
                let index = suffix_index(&key)?;
                indexed_slot(&mut indexed_groups, index).name = value;
                Ok(())
            }
            _ if key.starts_with("property.") => {
                let mut pieces = value.splitn(2, '|');
                let prop_key = pieces.next().unwrap_or("").to_string();
                let Some(prop_value) = pieces.next() else {
                    return Ok(());
                };
                if !prop_key.is_empty() {
                    properties.insert(prop_key, prop_value.to_string());
                }
                Ok(())
            }
            _ => {
                push_group(&mut open_group, &mut groups);
                let index = parse_usize(&key)?;
                let def = parse_track(
                    &value,
                    version,
                    current_group.as_deref(),
                    &groups,
                    &indexed_groups,
                )?;
                set_track(&mut tracks, index, def, sized)?;
                Ok(())
            }
        })();
        if let Err(err) = result {
            return Err(match err {
                FormatError::Gamme { .. } => err,
                other => FormatError::gamme(line_no, other.to_string()),
            });
        }
    }

    push_group(&mut open_group, &mut groups);
    for group in indexed_groups {
        if group.name.is_empty() && group.stops.is_empty() {
            continue;
        }
        groups.push(PipeStopGroup {
            name: group.name,
            stops: group.stops,
        });
    }

    let width = width.ok_or_else(|| FormatError::message("gamme is missing width"))?;
    let intertrack =
        intertrack.ok_or_else(|| FormatError::message("gamme is missing intertrack"))?;
    let first_track =
        first_track.ok_or_else(|| FormatError::message("gamme is missing firsttrackoffset"))?;
    let track_width =
        track_width.ok_or_else(|| FormatError::message("gamme is missing perforationwidth"))?;
    let speed = speed.ok_or_else(|| FormatError::message("gamme is missing speed"))?;

    build_scale(ScaleParts {
        name,
        width,
        first_track_axis: first_track,
        track_width,
        intertrack,
        speed_mm_s: speed,
        tracks,
        pipe_stops: groups,
        constraints,
        informations: infos,
        contact,
        state,
        preferred_viewed_inverted: preferred,
        book_moving_right_to_left: right_to_left,
        properties,
        rendering,
    })
}

fn parse_track(
    value: &str,
    version: u32,
    current_group: Option<&str>,
    groups: &[PipeStopGroup],
    indexed: &[IndexedGroup],
) -> Result<TrackDef, FormatError> {
    if is_percussion(value) {
        let parts: Vec<&str> = value.split(',').collect();
        let midi = midi_u8(parse_i32(&parts[0][1..])?)?;
        let (delay, length) = delay_length(&parts)?;
        return Ok(TrackDef::Percussion {
            midi,
            delay,
            length,
        });
    }
    let parts: Vec<&str> = value.split(',').collect();
    let head = parts[0];
    if head.len() >= 3 && head[..3].eq_ignore_ascii_case("rr:") {
        let group = head[3..].to_string();
        ensure_group(&group, groups, indexed)?;
        let (delay, length) = delay_length(&parts)?;
        return Ok(TrackDef::RegisterReset {
            group,
            length,
            delay,
        });
    }
    if head.len() >= 3 && head[..3].eq_ignore_ascii_case("rs:") {
        let rest = &head[3..];
        let (group, stop) = rest.split_once(':').ok_or_else(|| {
            FormatError::message(format!("register start {value} is missing a stop"))
        })?;
        ensure_stop(group, stop, groups, indexed)?;
        let (delay, length) = delay_length(&parts)?;
        return Ok(TrackDef::RegisterStart {
            group: group.to_string(),
            stop: stop.to_string(),
            length,
            delay,
        });
    }
    if head.to_ascii_lowercase().starts_with('r') {
        return Err(FormatError::message(format!(
            "bad register command {value}"
        )));
    }
    let mut code =
        midi_code(head).map_err(|err| FormatError::message(format!("note {head}: {err}")))?;
    if version >= 2 {
        code += 12;
    }
    Ok(TrackDef::Note {
        midi: midi_u8(code)?,
        pipe_stop_group: current_group.map(str::to_string),
    })
}

fn is_percussion(value: &str) -> bool {
    let Some(rest) = value.get(1..) else {
        return false;
    };
    if !value.starts_with(['p', 'P']) {
        return false;
    }
    let head = rest.split(',').next().unwrap_or("");
    !head.is_empty() && head.bytes().all(|byte| byte.is_ascii_digit())
}

fn delay_length(parts: &[&str]) -> Result<(Option<Mm>, Option<Mm>), FormatError> {
    let delay = if parts.len() > 1 && !parts[1].is_empty() {
        Some(Mm(parse_f64(parts[1])?))
    } else {
        None
    };
    let length = if parts.len() > 2 && !parts[2].is_empty() {
        Some(Mm(parse_f64(parts[2])?))
    } else {
        None
    };
    Ok((delay, length))
}

fn ensure_group(
    name: &str,
    groups: &[PipeStopGroup],
    indexed: &[IndexedGroup],
) -> Result<(), FormatError> {
    if name == "ALL"
        || groups.iter().any(|group| group_name(group) == name)
        || indexed.iter().any(|group| group.name == name)
    {
        return Ok(());
    }
    Err(FormatError::message(format!(
        "pipe stop group {name} not found"
    )))
}

fn ensure_stop(
    group: &str,
    stop: &str,
    groups: &[PipeStopGroup],
    indexed: &[IndexedGroup],
) -> Result<(), FormatError> {
    let found = groups.iter().any(|candidate| {
        group_name(candidate) == group
            && group_stops(candidate)
                .iter()
                .any(|item| stop_name(item) == stop && stop_controlled(item))
    }) || indexed.iter().any(|candidate| {
        candidate.name == group
            && candidate
                .stops
                .iter()
                .any(|item| stop_name(item) == stop && stop_controlled(item))
    });
    if found {
        Ok(())
    } else {
        Err(FormatError::message(format!(
            "pipe stop {stop} not found in {group}"
        )))
    }
}

fn push_group(open: &mut Option<GroupBuild>, groups: &mut Vec<PipeStopGroup>) {
    if let Some(group) = open.take() {
        groups.push(PipeStopGroup {
            name: group.name,
            stops: group.stops,
        });
    }
}

fn indexed_slot(groups: &mut Vec<IndexedGroup>, index: usize) -> &mut IndexedGroup {
    if groups.len() <= index {
        groups.resize_with(index + 1, || IndexedGroup {
            name: String::new(),
            stops: Vec::new(),
        });
    }
    &mut groups[index]
}

fn suffix_index(key: &str) -> Result<usize, FormatError> {
    let Some((_, suffix)) = key.split_once('.') else {
        return Err(FormatError::message(format!("missing index on {key}")));
    };
    parse_usize(suffix)
}

fn set_track(
    tracks: &mut Vec<TrackDef>,
    index: usize,
    def: TrackDef,
    sized: bool,
) -> Result<(), FormatError> {
    if sized && index >= tracks.len() {
        return Err(FormatError::message(format!(
            "track {index} is outside tracknumber"
        )));
    }
    if index >= tracks.len() {
        resize_tracks(tracks, index + 1);
    }
    tracks[index] = def;
    Ok(())
}

fn resize_tracks(tracks: &mut Vec<TrackDef>, count: usize) {
    if tracks.len() < count {
        tracks.resize_with(count, || TrackDef::Silent);
    } else {
        tracks.truncate(count);
    }
}

fn split_entry(raw: &str) -> Option<(String, String)> {
    let line = raw.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let line = match line.find(';') {
        Some(index) => line[..index].trim(),
        None => line,
    };
    if line.is_empty() {
        return None;
    }
    let (key, value) = line.split_once('=')?;
    Some((key.trim().to_string(), value.trim().to_string()))
}

fn parse_f64(value: &str) -> Result<f64, FormatError> {
    let parsed: f64 = value
        .parse()
        .map_err(|_| FormatError::message(format!("invalid number {value}")))?;
    if !parsed.is_finite() {
        return Err(FormatError::message(format!("invalid number {value}")));
    }
    Ok(parsed)
}

fn parse_i32(value: &str) -> Result<i32, FormatError> {
    value
        .parse()
        .map_err(|_| FormatError::message(format!("invalid integer {value}")))
}

fn parse_usize(value: &str) -> Result<usize, FormatError> {
    let parsed = parse_i32(value)?;
    usize::try_from(parsed).map_err(|_| FormatError::message(format!("invalid count {value}")))
}

fn midi_u8(code: i32) -> Result<u8, FormatError> {
    u8::try_from(code).map_err(|_| FormatError::message(format!("midi {code} is outside 0..=255")))
}

fn parse_bool(value: &str) -> bool {
    value.eq_ignore_ascii_case("true")
}

fn mm_value(mm: Mm) -> f64 {
    mm.0
}

fn group_name(group: &PipeStopGroup) -> &str {
    group.name.as_str()
}

fn group_stops(group: &PipeStopGroup) -> &[PipeStop] {
    group.stops.as_slice()
}

fn stop_name(stop: &PipeStop) -> &str {
    stop.name.as_str()
}

fn stop_controlled(stop: &PipeStop) -> bool {
    stop.register_controlled
}
