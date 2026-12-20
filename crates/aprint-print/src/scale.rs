//! One-page PDF of a scale, at 100%.
//!
//! The drawing is the same slice as the scale component: 130 mm along the
//! book, the paper width down the page. 1 mm on the page is 1 mm of the
//! scale. A drawing larger than the page is refused.

use aprint_kernel::{Constraint, Scale, TrackDef, TrackIndex};
use printpdf::{PdfDocument, PdfPage, PdfSaveOptions};

use crate::{
    fill_rect, pdf_mm, set_fill, set_stroke, stroke_line, stroke_rect, text, text_width_mm,
    Orientation, PageChoice, Paper, PrintError, MARGIN_MM,
};

/// Length of the drawn slice, along the book. Same as the scale component.
pub const SCALE_ALONG_MM: f64 = 130.0;

/// Words drawn on the scale page. The studio fills these from the interface language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScalePrintCopy {
    pub width: String,
    pub tracks: String,
    pub first_track: String,
    pub between: String,
    pub perforation: String,
    pub speed: String,
    pub stops: String,
    pub group: String,
    pub group_stops: String,
    pub hole_limit: String,
    pub gap_limit: String,
    pub state: String,
    pub state_not_set: String,
    pub state_in_progress: String,
    pub state_completed: String,
    pub contact: String,
    pub contact_none: String,
    pub reference: String,
    pub kind_empty: String,
    pub kind_percussion: String,
    pub kind_register_on: String,
    pub kind_register_off: String,
}

impl Default for ScalePrintCopy {
    fn default() -> Self {
        Self {
            width: "Width".into(),
            tracks: "{n} tracks".into(),
            first_track: "First track".into(),
            between: "Between tracks".into(),
            perforation: "Perforation".into(),
            speed: "Speed".into(),
            stops: "Pipe stops".into(),
            group: "{n}  {name}".into(),
            group_stops: "{n}  {name} ({stops})".into(),
            hole_limit: "Minimum hole {hole} mm".into(),
            gap_limit: "Minimum gap {gap} mm".into(),
            state: "State".into(),
            state_not_set: "Not set".into(),
            state_in_progress: "In progress".into(),
            state_completed: "Completed".into(),
            contact: "Contact".into(),
            contact_none: "none".into(),
            reference: "Reference".into(),
            kind_empty: "Empty".into(),
            kind_percussion: "Percussion".into(),
            kind_register_on: "Register on".into(),
            kind_register_off: "Register off".into(),
        }
    }
}

/// Paper, turn, and the words on the scale page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScalePrintOptions {
    pub paper: Paper,
    pub orientation: Orientation,
    pub copy: ScalePrintCopy,
}

impl Default for ScalePrintOptions {
    fn default() -> Self {
        Self {
            paper: Paper::A4,
            orientation: Orientation::Portrait,
            copy: ScalePrintCopy::default(),
        }
    }
}

/// The page can hold the scale drawing at 100%.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScalePlan {
    pub page_width_mm: f64,
    pub page_height_mm: f64,
    pub along_mm: f64,
    pub width_mm: f64,
}

/// The scale drawing is larger than the page. Scaling it would lose the real size.
#[derive(Clone, Debug, PartialEq)]
pub struct ScaleDoesNotFit {
    pub along_mm: f64,
    pub width_mm: f64,
    pub usable_w: f64,
    pub usable_h: f64,
    pub fits: Vec<PageChoice>,
}

impl ScaleDoesNotFit {
    /// English sentence for the command line. The studio translates the same facts.
    pub fn english(&self) -> String {
        let along = format!("{:.1}", self.along_mm);
        let width = format!("{:.1}", self.width_mm);
        let usable_w = format!("{:.1}", self.usable_w);
        let usable_h = format!("{:.1}", self.usable_h);
        if self.fits.is_empty() {
            format!(
                "the scale drawing is {along} mm by {width} mm and this page has {usable_w} mm by {usable_h} mm. The PDF stays at 100%. No A4, A3, or Letter page is large enough"
            )
        } else {
            let formats = self
                .fits
                .iter()
                .map(|choice| {
                    let turn = match choice.orientation {
                        Orientation::Portrait => "portrait",
                        Orientation::Landscape => "landscape",
                    };
                    format!("{} {turn}", choice.paper.label())
                })
                .collect::<Vec<_>>()
                .join(", ");
            format!(
                "the scale drawing is {along} mm by {width} mm and this page has {usable_w} mm by {usable_h} mm. The PDF stays at 100%. Use a larger page: {formats}"
            )
        }
    }
}

/// Whether this paper can hold the scale drawing at 100%.
pub fn plan_scale(
    scale: &Scale,
    paper: Paper,
    orientation: Orientation,
) -> Result<ScalePlan, PrintError> {
    let layout = layout(scale, paper, orientation)?;
    Ok(ScalePlan {
        page_width_mm: layout.page_w,
        page_height_mm: layout.page_h,
        along_mm: SCALE_ALONG_MM,
        width_mm: layout.width,
    })
}

/// Writes the scale drawing. The bytes are a one-page PDF.
pub fn export_scale_pdf(scale: &Scale, options: &ScalePrintOptions) -> Result<Vec<u8>, PrintError> {
    let layout = layout(scale, options.paper, options.orientation)?;
    let mut doc = PdfDocument::new(scale.name());
    let ops = draw_scale(scale, &layout, &options.copy);
    let page = PdfPage::new(pdf_mm(layout.page_w), pdf_mm(layout.page_h), ops);
    let mut warnings = Vec::new();
    let bytes = doc
        .with_pages(vec![page])
        .save(&PdfSaveOptions::default(), &mut warnings);
    if !bytes.starts_with(b"%PDF") {
        let detail = warnings
            .iter()
            .map(|warning| warning.msg.clone())
            .collect::<Vec<_>>()
            .join("; ");
        let detail = if detail.is_empty() {
            "the writer returned no PDF".to_string()
        } else {
            detail
        };
        return Err(PrintError::Message(detail));
    }
    Ok(bytes)
}

struct Layout {
    page_w: f64,
    page_h: f64,
    width: f64,
    origin_x: f64,
    origin_top: f64,
}

fn layout(scale: &Scale, paper: Paper, orientation: Orientation) -> Result<Layout, PrintError> {
    let (page_w, page_h) = paper.page_mm(orientation);
    let usable_w = page_w - 2.0 * MARGIN_MM;
    let usable_h = page_h - 2.0 * MARGIN_MM;
    if usable_w < 20.0 || usable_h < 20.0 {
        return Err(PrintError::Message(
            "the margins are larger than the page".into(),
        ));
    }
    let width = scale.width().0;
    if !width.is_finite() || width <= 0.0 {
        return Err(PrintError::Message(
            "the scale width is not a usable length".into(),
        ));
    }
    if SCALE_ALONG_MM > usable_w || width > usable_h {
        return Err(PrintError::ScaleDoesNotFit(ScaleDoesNotFit {
            along_mm: SCALE_ALONG_MM,
            width_mm: width,
            usable_w,
            usable_h,
            fits: pages_that_fit(SCALE_ALONG_MM, width),
        }));
    }
    Ok(Layout {
        page_w,
        page_h,
        width,
        origin_x: MARGIN_MM,
        origin_top: page_h - MARGIN_MM,
    })
}

fn pages_that_fit(along: f64, width: f64) -> Vec<PageChoice> {
    let mut fits = Vec::new();
    for paper in Paper::ALL {
        for orientation in Orientation::ALL {
            let (page_w, page_h) = paper.page_mm(orientation);
            if page_w - 2.0 * MARGIN_MM >= along && page_h - 2.0 * MARGIN_MM >= width {
                fits.push(PageChoice { paper, orientation });
            }
        }
    }
    fits.sort_by(|left, right| {
        let left_area = left.paper.size_mm().0 * left.paper.size_mm().1;
        let right_area = right.paper.size_mm().0 * right.paper.size_mm().1;
        left_area
            .total_cmp(&right_area)
            .then_with(|| left.paper.label().cmp(right.paper.label()))
            .then_with(|| turn_order(left.orientation).cmp(&turn_order(right.orientation)))
    });
    fits
}

fn turn_order(orientation: Orientation) -> u8 {
    match orientation {
        Orientation::Portrait => 0,
        Orientation::Landscape => 1,
    }
}

impl Layout {
    fn x(&self, from_left_mm: f64) -> f64 {
        self.origin_x + from_left_mm
    }

    /// PDF y of a point `from_top_mm` down from the top of the drawing.
    fn y(&self, from_top_mm: f64) -> f64 {
        self.origin_top - from_top_mm
    }
}

fn draw_scale(scale: &Scale, layout: &Layout, copy: &ScalePrintCopy) -> Vec<printpdf::Op> {
    let mut ops = Vec::new();
    let x0 = layout.x(0.0);
    let x1 = layout.x(SCALE_ALONG_MM);
    let y_top = layout.y(0.0);
    let y_bot = layout.y(layout.width);

    set_fill(&mut ops, 216.0 / 255.0, 181.0 / 255.0, 141.0 / 255.0);
    fill_rect(&mut ops, x0, y_bot, x1, y_top);
    set_fill(&mut ops, 0.0, 0.0, 0.0);
    set_stroke(&mut ops, 0.0, 0.0, 0.0, 1.2);
    stroke_rect(&mut ops, x0, y_bot, x1, y_top);

    draw_tracks(&mut ops, scale, layout, copy);
    draw_reference(&mut ops, scale, layout, copy);
    draw_direction(&mut ops, scale, layout);
    draw_info(&mut ops, scale, layout, copy);
    ops
}

fn displayed_axis(scale: &Scale, index: usize) -> f64 {
    let Ok(index) = u16::try_from(index) else {
        return 0.0;
    };
    let axis = scale.track_axis(TrackIndex(index)).0;
    if scale.preferred_viewed_inverted() {
        scale.width().0 - axis
    } else {
        axis
    }
}

fn draw_tracks(ops: &mut Vec<printpdf::Op>, scale: &Scale, layout: &Layout, copy: &ScalePrintCopy) {
    let mid = SCALE_ALONG_MM / 2.0;
    let hole = scale.track_width().0.min(scale.intertrack().0);
    let gap = scale.intertrack().0;
    let font = (gap * 72.0 / 25.4 * 0.62).clamp(5.0, 9.0);
    set_stroke(ops, 0.15, 0.12, 0.09, 0.4);
    for (index, track) in scale.tracks().iter().enumerate() {
        let axis = displayed_axis(scale, index);
        let y_line = layout.y(axis - gap * 0.5);
        stroke_line(ops, layout.x(mid), y_line, layout.x(SCALE_ALONG_MM), y_line);
        let band_top = axis - hole * 0.5;
        let band_bot = axis + hole * 0.5;
        set_fill(ops, 196.0 / 255.0, 160.0 / 255.0, 118.0 / 255.0);
        fill_rect(
            ops,
            layout.x(mid),
            layout.y(band_bot),
            layout.x(SCALE_ALONG_MM),
            layout.y(band_top),
        );
        set_fill(ops, 0.0, 0.0, 0.0);
        let label = track_mark(index, track, copy);
        text(
            ops,
            layout.x(mid + 1.5),
            layout.y(axis) - font * 0.12,
            font,
            &label,
        );
    }
    if !scale.tracks().is_empty() {
        let last = scale.tracks().len() - 1;
        let axis = displayed_axis(scale, last);
        let y = layout.y(axis + gap * 0.5);
        stroke_line(ops, layout.x(mid), y, layout.x(SCALE_ALONG_MM), y);
    }
}

fn draw_reference(
    ops: &mut Vec<printpdf::Op>,
    scale: &Scale,
    layout: &Layout,
    copy: &ScalePrintCopy,
) {
    let inverted = scale.preferred_viewed_inverted();
    let x = layout.x(SCALE_ALONG_MM / 2.0);
    let y = if inverted {
        layout.y(layout.width)
    } else {
        layout.y(0.0)
    };
    let tick = (layout.width / 30.0).clamp(6.0, 18.0);
    let y2 = if inverted { y + tick } else { y - tick };
    set_stroke(ops, 0.0, 0.0, 0.0, 0.8);
    stroke_line(ops, x, y, x, y2);
    stroke_line(ops, x, y, x + 3.0, y2);
    stroke_line(ops, x, y, x - 3.0, y2);
    let label_y = if inverted { y + 1.5 } else { y - 4.5 };
    let label_w = text_width_mm(&copy.reference, 9.0);
    text(ops, x - label_w - 2.0, label_y, 9.0, &copy.reference);
}

fn draw_direction(ops: &mut Vec<printpdf::Op>, scale: &Scale, layout: &Layout) {
    let y = layout.y(layout.width - 10.0);
    let left = layout.x(5.0);
    let right = layout.x(45.0);
    let (start, end) = if scale.book_moving_right_to_left() {
        (right, left)
    } else {
        (left, right)
    };
    set_stroke(ops, 0.0, 0.0, 0.0, 0.8);
    stroke_line(ops, start, y, end, y);
    let dir = if end >= start { 1.0 } else { -1.0 };
    stroke_line(ops, end, y, end - dir * 3.0, y + 1.6);
    stroke_line(ops, end, y, end - dir * 3.0, y - 1.6);
}

fn draw_info(ops: &mut Vec<printpdf::Op>, scale: &Scale, layout: &Layout, copy: &ScalePrintCopy) {
    let wrap = SCALE_ALONG_MM / 2.5;
    let x = layout.x(SCALE_ALONG_MM / 25.0);
    let mut from_top = SCALE_ALONG_MM / 20.0;
    from_top = write_wrapped(ops, layout, x, from_top, wrap, 12.0, scale.name());
    from_top += 3.0;
    for line in info_lines(scale, copy) {
        if line.is_empty() {
            from_top += 3.0;
            continue;
        }
        from_top = write_wrapped(ops, layout, x, from_top, wrap, 8.0, &line);
    }
}

fn write_wrapped(
    ops: &mut Vec<printpdf::Op>,
    layout: &Layout,
    x: f64,
    mut from_top: f64,
    wrap: f64,
    size_pt: f64,
    value: &str,
) -> f64 {
    let line_h = size_pt * 25.4 / 72.0 + 0.8;
    for piece in wrap_text(value, wrap, size_pt) {
        from_top += line_h;
        text(ops, x, layout.y(from_top), size_pt, &piece);
    }
    from_top
}

fn wrap_text(value: &str, wrap: f64, size_pt: f64) -> Vec<String> {
    let mut lines = Vec::new();
    for raw in value.split('\n') {
        if raw.is_empty() {
            lines.push(String::new());
            continue;
        }
        let mut current = String::new();
        for word in raw.split_whitespace() {
            let trial = if current.is_empty() {
                word.to_string()
            } else {
                format!("{current} {word}")
            };
            if text_width_mm(&trial, size_pt) <= wrap || current.is_empty() {
                current = trial;
            } else {
                lines.push(current);
                current = word.to_string();
            }
        }
        if !current.is_empty() {
            lines.push(current);
        }
    }
    lines
}

fn info_lines(scale: &Scale, copy: &ScalePrintCopy) -> Vec<String> {
    let mut lines = vec![
        format!("{} {} mm", copy.width, mm_text(scale.width().0)),
        copy.tracks
            .replace("{n}", &scale.tracks().len().to_string()),
        format!(
            "{} {} mm",
            copy.first_track,
            mm_text(scale.first_track_axis().0)
        ),
        format!("{} {} mm", copy.between, mm_text(scale.intertrack().0)),
        format!("{} {} mm", copy.perforation, mm_text(scale.track_width().0)),
        format!("{} {} mm/s", copy.speed, mm_text(scale.speed_mm_s())),
    ];
    if !scale.pipe_stops().is_empty() {
        lines.push(String::new());
        lines.push(copy.stops.clone());
        for (index, group) in scale.pipe_stops().iter().enumerate() {
            let stops = group
                .stops
                .iter()
                .map(|stop| stop.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            let line = if stops.is_empty() {
                copy.group
                    .replace("{n}", &(index + 1).to_string())
                    .replace("{name}", &group.name)
            } else {
                copy.group_stops
                    .replace("{n}", &(index + 1).to_string())
                    .replace("{name}", &group.name)
                    .replace("{stops}", &stops)
            };
            lines.push(line);
        }
    }
    if !scale.constraints().is_empty() {
        lines.push(String::new());
        for constraint in scale.constraints() {
            lines.push(constraint_line(constraint, copy));
        }
    }
    if let Some(state) = scale.state() {
        lines.push(format!("{} {}", copy.state, state_label(state, copy)));
    }
    let contact = scale
        .contact()
        .filter(|value| !value.is_empty())
        .unwrap_or(copy.contact_none.as_str());
    lines.push(format!("{} {contact}", copy.contact));
    if !scale.informations().is_empty() {
        lines.push(String::new());
        lines.push(scale.informations().replace("<EOL>", "\n"));
    }
    lines
}

fn constraint_line(constraint: &Constraint, copy: &ScalePrintCopy) -> String {
    match constraint {
        Constraint::MinimumHoleLength(mm) => copy.hole_limit.replace("{hole}", &mm_text(mm.0)),
        Constraint::MinimumInterHoleLength(mm) => copy.gap_limit.replace("{gap}", &mm_text(mm.0)),
    }
}

fn state_label<'a>(value: &'a str, copy: &'a ScalePrintCopy) -> &'a str {
    match value {
        "" => &copy.state_not_set,
        "INPROGRESS" => &copy.state_in_progress,
        "COMPLETED" => &copy.state_completed,
        other => other,
    }
}

fn track_mark(index: usize, track: &TrackDef, copy: &ScalePrintCopy) -> String {
    match track {
        TrackDef::Silent => format!("{index}  {}", copy.kind_empty),
        TrackDef::Note {
            midi,
            pipe_stop_group,
        } => {
            let note = note_text(*midi);
            match pipe_stop_group {
                Some(group) if !group.is_empty() => format!("{index}  {group}  {note}"),
                _ => format!("{index}  {note}"),
            }
        }
        TrackDef::Percussion { midi, .. } => {
            format!("{index}  {}  {}", copy.kind_percussion, note_text(*midi))
        }
        TrackDef::RegisterStart { group, stop, .. } => {
            format!("{index}  {}  {group} {stop}", copy.kind_register_on)
        }
        TrackDef::RegisterReset { group, .. } => {
            format!("{index}  {}  {group}", copy.kind_register_off)
        }
    }
}

fn note_text(midi: u8) -> String {
    format!("{} ({midi})", aprint_kernel::midi_label(i32::from(midi)))
}

fn mm_text(mm: f64) -> String {
    if (mm - mm.round()).abs() < 0.05 {
        format!("{}", mm.round() as i64)
    } else {
        format!("{mm:.1}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aprint_kernel::{Mm, ScaleBuilder};
    use printpdf::PdfParseOptions;

    fn scale(width: f64) -> Scale {
        ScaleBuilder::new("52 Limonaire")
            .width(Mm(width))
            .first_track_axis(Mm(8.5))
            .track_width(Mm(3.0))
            .intertrack(Mm(3.5))
            .speed_mm_s(60.0)
            .tracks(vec![
                TrackDef::Note {
                    midi: 60,
                    pipe_stop_group: None,
                },
                TrackDef::Percussion {
                    midi: 35,
                    delay: None,
                    length: None,
                },
            ])
            .build()
            .expect("scale")
    }

    #[test]
    fn a_200_mm_scale_fits_a4_portrait_at_real_size() {
        let plan = plan_scale(&scale(200.0), Paper::A4, Orientation::Portrait).expect("plan");
        assert!((plan.along_mm - 130.0).abs() < 1e-6);
        assert!((plan.width_mm - 200.0).abs() < 1e-6);
        let bytes = export_scale_pdf(&scale(200.0), &ScalePrintOptions::default()).expect("pdf");
        assert!(bytes.starts_with(b"%PDF"));
        let mut warnings = Vec::new();
        let doc =
            PdfDocument::parse(&bytes, &PdfParseOptions::default(), &mut warnings).expect("parse");
        assert_eq!(doc.pages.len(), 1);
    }

    #[test]
    fn a_scale_taller_than_the_page_is_not_scaled() {
        let err = plan_scale(&scale(280.0), Paper::A4, Orientation::Portrait).expect_err("fit");
        let PrintError::ScaleDoesNotFit(fit) = err else {
            panic!("expected the page to be too small");
        };
        assert!((fit.width_mm - 280.0).abs() < 1e-6);
        assert!(fit.fits.iter().any(|choice| choice.paper == Paper::A3));
        assert!(fit.english().contains("100%"));
        assert!(export_scale_pdf(
            &scale(280.0),
            &ScalePrintOptions {
                paper: Paper::A4,
                orientation: Orientation::Portrait,
                copy: ScalePrintCopy::default(),
            }
        )
        .is_err());
        plan_scale(&scale(280.0), Paper::A3, Orientation::Portrait).expect("A3");
    }
}
