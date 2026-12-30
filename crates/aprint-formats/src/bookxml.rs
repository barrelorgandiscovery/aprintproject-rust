use std::collections::BTreeMap;

use quick_xml::events::{BytesCData, BytesDecl, BytesEnd, BytesStart, BytesText, Event};
use quick_xml::name::ResolveResult;
use quick_xml::reader::NsReader;
use quick_xml::Writer;

use crate::scale_build::{build_scale, fmt_f64, non_empty, ScaleParts};
use crate::{
    midi_code, midi_label, Book, Event as BookEvent, FormatError, Hole, Mm, PipeStop,
    PipeStopGroup, TimeUs, TrackDef, TrackIndex,
};

const NS_2010: &str = "http://barrelorgandiscovery.org/virtualbook/2010";
const NS_2012: &str = "http://barrelorgandiscovery.org/virtualbook/2012";
const NS_2014: &str = "http://barrelorgandiscovery.org/virtualbook/2014";
const NS_2016: &str = "http://barrelorgandiscovery.org/virtualbook/2016";

/// Read a virtual book from the 2010, 2012, 2014, or 2016 namespace.
pub fn read_book(xml: &str) -> Result<Book, FormatError> {
    let root = parse_dom(xml)?;
    if root.local != "virtualBook" {
        return Err(FormatError::message("root element is not virtualBook"));
    }
    match root.ns.as_str() {
        NS_2010 | NS_2012 | NS_2014 | NS_2016 => book_from_xml(&root),
        other => Err(FormatError::message(format!(
            "unsupported virtual book namespace {other}"
        ))),
    }
}

/// Write a book in the 2016 namespace.
pub fn write_book(book: &Book) -> Result<String, FormatError> {
    write_book_ns(book, NS_2016)
}

/// Write a book in the 2010 namespace, with the same element shape as 2016.
pub fn write_book_2010(book: &Book) -> Result<String, FormatError> {
    write_book_ns(book, NS_2010)
}

fn write_book_ns(book: &Book, namespace: &str) -> Result<String, FormatError> {
    let mut writer = Writer::new_with_indent(Vec::new(), b' ', 2);
    writer.write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))?;

    let title = book.title().to_string();
    let mut root = BytesStart::new("virtualBook");
    root.push_attribute(("xmlns", namespace));
    root.push_attribute(("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance"));
    root.push_attribute(("title", title.as_str()));
    writer.write_event(Event::Start(root))?;

    let meta = book.meta();
    if meta_present(meta) {
        writer.write_event(Event::Start(BytesStart::new("metadata")))?;
        write_optional(&mut writer, "Author", &meta.author)?;
        write_optional(&mut writer, "Arranger", &meta.arranger)?;
        write_optional(&mut writer, "Genre", &meta.genre)?;
        write_optional(&mut writer, "DesignedInstrumentName", &meta.instrument_name)?;
        write_optional(&mut writer, "Description", &meta.description)?;
        writer.write_event(Event::End(BytesEnd::new("metadata")))?;
    }

    write_scale(&mut writer, book.scale())?;
    write_holes(&mut writer, book)?;
    write_events(&mut writer, book)?;

    writer.write_event(Event::End(BytesEnd::new("virtualBook")))?;
    let bytes = writer.into_inner();
    String::from_utf8(bytes).map_err(|err| FormatError::message(err.to_string()))
}

fn meta_present(meta: &crate::BookMeta) -> bool {
    !meta.author.is_empty()
        || !meta.arranger.is_empty()
        || !meta.genre.is_empty()
        || !meta.instrument_name.is_empty()
        || !meta.description.is_empty()
}

fn write_scale(writer: &mut Writer<Vec<u8>>, scale: &crate::Scale) -> Result<(), FormatError> {
    let mut start = BytesStart::new("scale");
    let name = scale.name().to_string();
    start.push_attribute(("name", name.as_str()));
    writer.write_event(Event::Start(start))?;

    writer.write_event(Event::Start(BytesStart::new("infos")))?;
    write_text(writer, "contact", scale.contact().unwrap_or(""))?;
    write_text(writer, "state", scale.state().unwrap_or(""))?;
    write_text(writer, "description", scale.informations())?;
    writer.write_event(Event::End(BytesEnd::new("infos")))?;

    writer.write_event(Event::Start(BytesStart::new("definition")))?;
    write_text(writer, "speed", &fmt_f64(scale.speed_mm_s()))?;
    write_text(writer, "width", &fmt_f64(scale.width().0))?;
    write_text(
        writer,
        "firsttrackdistance",
        &fmt_f64(scale.first_track_axis().0),
    )?;
    write_text(writer, "intertrackdistance", &fmt_f64(scale.intertrack().0))?;
    write_text(
        writer,
        "defaulttrackheight",
        &fmt_f64(scale.track_width().0),
    )?;

    writer.write_event(Event::Start(BytesStart::new("tracks")))?;
    for (index, track) in scale.tracks().iter().enumerate() {
        write_track(writer, index, track)?;
    }
    writer.write_event(Event::End(BytesEnd::new("tracks")))?;

    for group in scale.pipe_stops() {
        writer.write_event(Event::Start(BytesStart::new("pipestopsets")))?;
        write_text(writer, "name", &group.name)?;
        for stop in &group.stops {
            writer.write_event(Event::Start(BytesStart::new("pipestop")))?;
            write_text(writer, "name", &stop.name)?;
            write_text(
                writer,
                "isPartOfRegister",
                if stop.register_controlled {
                    "true"
                } else {
                    "false"
                },
            )?;
            writer.write_event(Event::End(BytesEnd::new("pipestop")))?;
        }
        writer.write_event(Event::End(BytesEnd::new("pipestopsets")))?;
    }

    if let Some(rendering) = scale.rendering() {
        write_text(writer, "scaletype", rendering)?;
    }
    write_text(
        writer,
        "ispreferredviewinverted",
        if scale.preferred_viewed_inverted() {
            "true"
        } else {
            "false"
        },
    )?;
    write_text(writer, "tracknb", &scale.tracks().len().to_string())?;
    write_text(
        writer,
        "bookmovefromrighttoleft",
        if scale.book_moving_right_to_left() {
            "true"
        } else {
            "false"
        },
    )?;
    writer.write_event(Event::End(BytesEnd::new("definition")))?;
    writer.write_event(Event::End(BytesEnd::new("scale")))?;
    Ok(())
}

fn write_track(
    writer: &mut Writer<Vec<u8>>,
    index: usize,
    track: &TrackDef,
) -> Result<(), FormatError> {
    let kind = match track {
        TrackDef::Silent => return Ok(()),
        TrackDef::Note { .. } => "TrackNoteDef",
        TrackDef::Percussion { .. } => "TrackDrum",
        TrackDef::RegisterStart { .. } => "TrackRegisterControlStartDef",
        TrackDef::RegisterReset { .. } => "TrackRegisterControlResetDef",
    };
    let mut start = BytesStart::new("track");
    start.push_attribute(("xsi:type", kind));
    writer.write_event(Event::Start(start))?;
    write_text(writer, "no", &index.to_string())?;
    match track {
        TrackDef::Silent => {}
        TrackDef::Note {
            midi,
            pipe_stop_group,
        } => {
            write_text(writer, "note", &midi_label(i32::from(*midi)))?;
            if let Some(group) = pipe_stop_group {
                write_text(writer, "pipestopsetname", group)?;
            }
        }
        TrackDef::Percussion {
            midi,
            delay,
            length,
        } => {
            write_optional_mm(writer, "delay", *delay)?;
            write_optional_mm(writer, "fixedlength", *length)?;
            write_text(writer, "mididef", &drum_code(*midi))?;
        }
        TrackDef::RegisterStart {
            group,
            stop,
            length,
            delay,
        } => {
            write_optional_mm(writer, "delay", *delay)?;
            write_optional_mm(writer, "fixedlength", *length)?;
            write_text(writer, "pipestopsetname", group)?;
            write_text(writer, "pipestopnameinset", stop)?;
        }
        TrackDef::RegisterReset {
            group,
            length,
            delay,
        } => {
            write_optional_mm(writer, "delay", *delay)?;
            write_optional_mm(writer, "fixedlength", *length)?;
            if group.is_empty() {
                write_text(writer, "resetall", "true")?;
            } else {
                write_text(writer, "resetpipestopsetname", group)?;
            }
        }
    }
    writer.write_event(Event::End(BytesEnd::new("track")))?;
    Ok(())
}

fn write_holes(writer: &mut Writer<Vec<u8>>, book: &Book) -> Result<(), FormatError> {
    writer.write_event(Event::Start(BytesStart::new("holes")))?;
    for (_, hole) in book.holes() {
        let timestamp = hole.start.0.to_string();
        let length = hole.length.0.to_string();
        let track = hole.track.0.to_string();
        let mut element = BytesStart::new("hole");
        element.push_attribute(("timestamp", timestamp.as_str()));
        element.push_attribute(("length", length.as_str()));
        element.push_attribute(("track", track.as_str()));
        writer.write_event(Event::Empty(element))?;
    }
    writer.write_event(Event::End(BytesEnd::new("holes")))?;
    Ok(())
}

fn write_events(writer: &mut Writer<Vec<u8>>, book: &Book) -> Result<(), FormatError> {
    for (_, time, event) in book.events() {
        let timestamp = time.0.to_string();
        let mut element = BytesStart::new("annotations");
        element.push_attribute(("timestamp", timestamp.as_str()));
        match &event {
            BookEvent::Tempo { crotchet } => {
                let beat = crotchet.0.to_string();
                element.push_attribute(("xsi:type", "TempoAnnotation"));
                element.push_attribute(("beatlength", beat.as_str()));
            }
            BookEvent::Signature {
                numerator,
                denominator,
            } => {
                let numerator = numerator.to_string();
                let denominator = denominator.to_string();
                element.push_attribute(("xsi:type", "SignatureAnnotation"));
                element.push_attribute(("numerator", numerator.as_str()));
                element.push_attribute(("denominator", denominator.as_str()));
            }
            BookEvent::Marker { name } => {
                element.push_attribute(("xsi:type", "MarkerAnnotation"));
                element.push_attribute(("name", name.as_str()));
            }
        }
        writer.write_event(Event::Empty(element))?;
    }
    Ok(())
}

fn write_text(writer: &mut Writer<Vec<u8>>, name: &str, text: &str) -> Result<(), FormatError> {
    writer.write_event(Event::Start(BytesStart::new(name)))?;
    let escaped = quick_xml::escape::escape(text);
    writer.write_event(Event::Text(BytesText::from_escaped(escaped.as_ref())))?;
    writer.write_event(Event::End(BytesEnd::new(name)))?;
    Ok(())
}

fn write_optional(writer: &mut Writer<Vec<u8>>, name: &str, text: &str) -> Result<(), FormatError> {
    if !text.is_empty() {
        write_text(writer, name, text)?;
    }
    Ok(())
}

fn write_optional_mm(
    writer: &mut Writer<Vec<u8>>,
    name: &str,
    value: Option<Mm>,
) -> Result<(), FormatError> {
    if let Some(value) = value {
        write_text(writer, name, &fmt_f64(value.0))?;
    }
    Ok(())
}

fn book_from_xml(root: &XmlNode) -> Result<Book, FormatError> {
    let title = root
        .attrs
        .get("title")
        .map(|value| value.trim().to_string())
        .unwrap_or_default();
    let scale_node = root
        .child("scale")
        .ok_or_else(|| FormatError::message("book is missing scale"))?;
    let scale = scale_from_xml(scale_node)?;
    let mut book = Book::new(scale, title);
    if let Some(metadata) = root.child("metadata") {
        let meta = book.meta_mut();
        meta.author = metadata.child_text("Author").unwrap_or("").to_string();
        meta.arranger = metadata.child_text("Arranger").unwrap_or("").to_string();
        meta.genre = metadata.child_text("Genre").unwrap_or("").to_string();
        meta.instrument_name = metadata
            .child_text("DesignedInstrumentName")
            .unwrap_or("")
            .to_string();
        meta.description = metadata.child_text("Description").unwrap_or("").to_string();
    }
    if let Some(holes) = root.child("holes") {
        for hole in holes.children_named("hole") {
            let timestamp = req_attr_i64(hole, "timestamp")?;
            let length = req_attr_i64(hole, "length")?;
            let track = req_attr_u16(hole, "track")?;
            book.add_hole(Hole {
                track: TrackIndex(track),
                start: TimeUs(timestamp),
                length: TimeUs(length),
            })
            .map_err(|err| FormatError::message(err.to_string()))?;
        }
    }
    for annotation in root.children_named("annotations") {
        let time = TimeUs(req_attr_i64(annotation, "timestamp")?);
        let kind = xsi_type(annotation).unwrap_or("");
        let event = match kind {
            "TempoAnnotation" => BookEvent::Tempo {
                crotchet: TimeUs(req_attr_i64(annotation, "beatlength")?),
            },
            "SignatureAnnotation" => BookEvent::Signature {
                numerator: req_attr_u8(annotation, "numerator")?,
                denominator: req_attr_u8(annotation, "denominator")?,
            },
            "MarkerAnnotation" => BookEvent::Marker {
                name: annotation.attrs.get("name").cloned().unwrap_or_default(),
            },
            _ => continue,
        };
        book.add_event(time, event);
    }
    Ok(book)
}

fn scale_from_xml(node: &XmlNode) -> Result<crate::Scale, FormatError> {
    let name = node
        .attrs
        .get("name")
        .map(|value| value.trim().to_string())
        .unwrap_or_default();
    let infos = node.child("infos");
    let definition = node
        .child("definition")
        .ok_or_else(|| FormatError::message("scale is missing definition"))?;
    let mut parsed = Vec::new();
    if let Some(tracks) = definition.child("tracks") {
        for track in tracks.children_named("track") {
            parsed.push(parse_track(track)?);
        }
    }
    let mut count = definition
        .child_text("tracknb")
        .map(parse_usize)
        .transpose()?
        .unwrap_or(0);
    for (index, _) in &parsed {
        count = count.max(index + 1);
    }
    let mut tracks = Vec::new();
    tracks.resize_with(count, || TrackDef::Silent);
    for (index, def) in parsed {
        if index >= tracks.len() {
            tracks.resize_with(index + 1, || TrackDef::Silent);
        }
        tracks[index] = def;
    }
    let mut pipe_stops = Vec::new();
    for group in definition.children_named("pipestopsets") {
        let group_name = group.child_text("name").unwrap_or("").trim().to_string();
        let mut stops = Vec::new();
        for stop in group.children_named("pipestop") {
            stops.push(PipeStop {
                name: stop.child_text("name").unwrap_or("").trim().to_string(),
                register_controlled: stop
                    .child_text("isPartOfRegister")
                    .map(|value| value.eq_ignore_ascii_case("true"))
                    .unwrap_or(false),
            });
        }
        pipe_stops.push(PipeStopGroup {
            name: group_name,
            stops,
        });
    }
    build_scale(ScaleParts {
        name,
        width: req_f64(definition, "width")?,
        first_track_axis: req_f64(definition, "firsttrackdistance")?,
        track_width: req_f64(definition, "defaulttrackheight")?,
        intertrack: req_f64(definition, "intertrackdistance")?,
        speed_mm_s: req_f64(definition, "speed")?,
        tracks,
        pipe_stops,
        constraints: Vec::new(),
        informations: infos
            .and_then(|node| node.child_text("description"))
            .unwrap_or("")
            .to_string(),
        contact: infos.and_then(|node| node.child_text("contact").and_then(non_empty)),
        state: infos.and_then(|node| node.child_text("state").and_then(non_empty)),
        preferred_viewed_inverted: definition
            .child_text("ispreferredviewinverted")
            .map(|value| value.eq_ignore_ascii_case("true"))
            .unwrap_or(false),
        book_moving_right_to_left: definition
            .child_text("bookmovefromrighttoleft")
            .map(|value| value.eq_ignore_ascii_case("true"))
            .unwrap_or(false),
        properties: BTreeMap::new(),
        rendering: definition.child_text("scaletype").and_then(non_empty),
    })
}

fn parse_track(node: &XmlNode) -> Result<(usize, TrackDef), FormatError> {
    let kind = xsi_type(node).ok_or_else(|| FormatError::message("track is missing xsi:type"))?;
    let index = req_child_usize(node, "no")?;
    let def = match kind {
        "TrackNoteDef" => {
            let label = req_child(node, "note")?;
            let code = midi_code(label.trim())
                .map_err(|err| FormatError::message(format!("note {}: {err}", label.trim())))?;
            TrackDef::Note {
                midi: midi_u8(code)?,
                pipe_stop_group: node
                    .child_text("pipestopsetname")
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .map(str::to_string),
            }
        }
        "TrackDrum" => TrackDef::Percussion {
            midi: parse_drum_midi(req_child(node, "mididef")?)?,
            delay: opt_mm(node, "delay")?,
            length: opt_mm(node, "fixedlength")?,
        },
        "TrackRegisterControlStartDef" => TrackDef::RegisterStart {
            group: req_child(node, "pipestopsetname")?.trim().to_string(),
            stop: req_child(node, "pipestopnameinset")?.trim().to_string(),
            length: opt_mm(node, "fixedlength")?,
            delay: opt_mm(node, "delay")?,
        },
        "TrackRegisterControlResetDef" => {
            let named = node
                .child_text("resetpipestopsetname")
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string);
            let reset_all = node
                .child_text("resetall")
                .map(|value| value.eq_ignore_ascii_case("true"))
                .unwrap_or(false);
            let group = named.unwrap_or_else(|| {
                if reset_all {
                    "ALL".to_string()
                } else {
                    String::new()
                }
            });
            TrackDef::RegisterReset {
                group,
                length: opt_mm(node, "fixedlength")?,
                delay: opt_mm(node, "delay")?,
            }
        }
        other => {
            return Err(FormatError::message(format!("unknown track type {other}")));
        }
    };
    Ok((index, def))
}

fn parse_drum_midi(raw: &str) -> Result<u8, FormatError> {
    let text = raw.trim();
    let digit_len = text
        .bytes()
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    if digit_len > 0 {
        let number: i32 = text[..digit_len]
            .parse()
            .map_err(|_| FormatError::message(format!("invalid percussion {text}")))?;
        return midi_u8(number);
    }
    for (name, midi) in DRUMS {
        if name.eq_ignore_ascii_case(text) {
            return Ok(*midi);
        }
    }
    Err(FormatError::message(format!("unknown percussion {text}")))
}

/// The name APrint Java looks for. It does not read a number here. A key
/// without a name keeps its number.
fn drum_code(midi: u8) -> String {
    DRUMS
        .iter()
        .find(|(_, code)| *code == midi)
        .map_or_else(|| midi.to_string(), |(name, _)| (*name).to_string())
}

fn midi_u8(code: i32) -> Result<u8, FormatError> {
    u8::try_from(code).map_err(|_| FormatError::message(format!("midi {code} is outside 0..=255")))
}

/// Java `ReferencedPercussion` name codes (`english label` upper-cased, spaces to `_`).
const DRUMS: &[(&str, u8)] = &[
    ("ACOUSTIC_BASS_DRUM", 35),
    ("RIDE_CYMBAL_2", 59),
    ("BASS_DRUM_1", 36),
    ("HI_BONGO", 60),
    ("SIDE_STICK", 37),
    ("LOW_BONGO", 61),
    ("ACOUSTIC_SNARE", 38),
    ("MUTE_HI_CONGA", 62),
    ("HAND_CLAP", 39),
    ("OPEN_HI_CONGA", 63),
    ("ELECTRIC_SNARE", 40),
    ("LOW_CONGA", 64),
    ("LOW_FLOOR_TOM", 41),
    ("HIGH_TIMBALE", 65),
    ("CLOSED_HI-HAT", 42),
    ("LOW_TIMBALE", 66),
    ("HIGH_FLOOR_TOM", 43),
    ("HIGH_AGOGO", 67),
    ("PEDAL_HI-HAT", 44),
    ("LOW_AGOGO", 68),
    ("LOW_TOM", 45),
    ("CABASA", 69),
    ("OPEN_HI-HAT", 46),
    ("MARACAS", 70),
    ("LOW-MID_TOM", 47),
    ("SHORT_WHISTLE", 71),
    ("HI-MID_TOM", 48),
    ("LONG_WHISTLE", 72),
    ("CRASH_CYMBAL_1", 49),
    ("SHORT_GUIRO", 73),
    ("HIGH_TOM", 50),
    ("LONG_GUIRO", 74),
    ("RIDE_CYMBAL_1", 51),
    ("CLAVES", 75),
    ("CHINESE_CYMBAL", 52),
    ("HI_WOOD_BLOCK", 76),
    ("RIDE_BELL", 53),
    ("LOW_WOOD_BLOCK", 77),
    ("TAMBOURINE", 54),
    ("MUTE_CUICA", 78),
    ("SPLASH_CYMBAL", 55),
    ("OPEN_CUICA", 79),
    ("COWBELL", 56),
    ("MUTE_TRIANGLE", 80),
    ("CRASH_CYMBAL_2", 57),
    ("OPEN_TRIANGLE", 81),
    ("VIBRASLAP", 58),
];

struct XmlNode {
    local: String,
    ns: String,
    attrs: BTreeMap<String, String>,
    children: Vec<XmlNode>,
    text: String,
}

impl XmlNode {
    fn child(&self, name: &str) -> Option<&XmlNode> {
        self.children.iter().find(|child| child.local == name)
    }

    fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a XmlNode> {
        self.children
            .iter()
            .filter(move |child| child.local == name)
    }

    fn child_text(&self, name: &str) -> Option<&str> {
        self.child(name).map(|child| child.text.trim())
    }
}

fn xsi_type(node: &XmlNode) -> Option<&str> {
    node.attrs
        .get("type")
        .map(|value| value.trim().rsplit(':').next().unwrap_or(value.trim()))
}

fn req_child<'a>(node: &'a XmlNode, name: &str) -> Result<&'a str, FormatError> {
    node.child_text(name)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| FormatError::message(format!("missing {name}")))
}

fn req_child_usize(node: &XmlNode, name: &str) -> Result<usize, FormatError> {
    parse_usize(req_child(node, name)?)
}

fn req_f64(node: &XmlNode, name: &str) -> Result<f64, FormatError> {
    parse_f64(req_child(node, name)?)
}

fn opt_mm(node: &XmlNode, name: &str) -> Result<Option<Mm>, FormatError> {
    match node.child_text(name).filter(|value| !value.is_empty()) {
        Some(value) => Ok(Some(Mm(parse_f64(value)?))),
        None => Ok(None),
    }
}

fn req_attr_i64(node: &XmlNode, name: &str) -> Result<i64, FormatError> {
    let value = node
        .attrs
        .get(name)
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| FormatError::message(format!("missing attribute {name}")))?;
    value
        .parse()
        .map_err(|_| FormatError::message(format!("invalid integer {value}")))
}

fn req_attr_u16(node: &XmlNode, name: &str) -> Result<u16, FormatError> {
    let value = req_attr_i64(node, name)?;
    u16::try_from(value).map_err(|_| FormatError::message(format!("track {value} is out of range")))
}

fn req_attr_u8(node: &XmlNode, name: &str) -> Result<u8, FormatError> {
    let value = req_attr_i64(node, name)?;
    u8::try_from(value).map_err(|_| FormatError::message(format!("{name} {value} is out of range")))
}

fn parse_f64(value: &str) -> Result<f64, FormatError> {
    let parsed: f64 = value
        .trim()
        .parse()
        .map_err(|_| FormatError::message(format!("invalid number {value}")))?;
    if !parsed.is_finite() {
        return Err(FormatError::message(format!("invalid number {value}")));
    }
    Ok(parsed)
}

fn parse_usize(value: &str) -> Result<usize, FormatError> {
    let parsed: i64 = value
        .trim()
        .parse()
        .map_err(|_| FormatError::message(format!("invalid integer {value}")))?;
    usize::try_from(parsed).map_err(|_| FormatError::message(format!("invalid count {value}")))
}

fn parse_dom(xml: &str) -> Result<XmlNode, FormatError> {
    let mut reader = NsReader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut buf = Vec::new();
    let mut stack: Vec<XmlNode> = Vec::new();
    loop {
        let (ns_res, event) = reader.read_resolved_event_into(&mut buf)?;
        let ns = match &ns_res {
            ResolveResult::Bound(ns) => String::from_utf8_lossy(ns.as_ref()).into_owned(),
            _ => String::new(),
        };
        match event {
            Event::Start(element) => stack.push(node_from_start(&ns, &element)?),
            Event::Empty(element) => {
                let node = node_from_start(&ns, &element)?;
                push_child(&mut stack, node)?;
            }
            Event::Text(text) => {
                let owned = text.unescape()?.into_owned();
                if let Some(parent) = stack.last_mut() {
                    parent.text.push_str(&owned);
                }
            }
            Event::CData(data) => {
                let owned = cdata_text(&data);
                if let Some(parent) = stack.last_mut() {
                    parent.text.push_str(&owned);
                }
            }
            Event::End(_) => {
                let node = stack
                    .pop()
                    .ok_or_else(|| FormatError::message("unexpected XML end tag"))?;
                if stack.is_empty() {
                    return Ok(node);
                }
                push_child(&mut stack, node)?;
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Err(FormatError::message("XML document has no root element"))
}

fn node_from_start(
    ns: &str,
    element: &quick_xml::events::BytesStart<'_>,
) -> Result<XmlNode, FormatError> {
    let local = String::from_utf8_lossy(element.local_name().as_ref()).into_owned();
    let mut attrs = BTreeMap::new();
    for attr in element.attributes() {
        let attr = attr.map_err(|err| FormatError::message(err.to_string()))?;
        let key = String::from_utf8_lossy(attr.key.local_name().as_ref()).into_owned();
        if key == "xmlns" {
            continue;
        }
        let value = attr.unescape_value()?.into_owned();
        attrs.insert(key, value);
    }
    Ok(XmlNode {
        local,
        ns: ns.to_string(),
        attrs,
        children: Vec::new(),
        text: String::new(),
    })
}

fn push_child(stack: &mut [XmlNode], node: XmlNode) -> Result<(), FormatError> {
    let Some(parent) = stack.last_mut() else {
        return Err(FormatError::message("XML has more than one root element"));
    };
    parent.children.push(node);
    Ok(())
}

fn cdata_text(data: &BytesCData<'_>) -> String {
    String::from_utf8_lossy(data).into_owned()
}
