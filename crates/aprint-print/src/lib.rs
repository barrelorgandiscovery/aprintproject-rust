//! A PDF of the printed book, one page per slice of the strip, and a PDF of a scale.
//!
//! The book print is the Java `CartonVirtuelPrintDocument`. Each page holds one length
//! of the book at 100%: 1 mm on the page is 1 mm of carton, so the sheet can
//! be punched. A carton wider than the page stops the export, which names a
//! taller page that still fits at 100%. Time runs from
//! right to left when the scale says the book moves that way, which is the
//! usual organ book and the direction the Java print always used. The next
//! page continues where this page stopped. The reference edge is the top of
//! the sheet, scale distance 0, with the word beside an arrow, on every page.
//!
//! The scale print is the Java `ScalePrintDocument`: one page, the paper at
//! its millimetre size, tracks labelled, at 100%.

#![forbid(unsafe_code)]

mod measures;
mod scale;

pub use scale::{
    export_scale_pdf, plan_scale, ScaleDoesNotFit, ScalePlan, ScalePrintCopy, ScalePrintOptions,
    SCALE_ALONG_MM,
};

use aprint_kernel::{Book, Event, Hole, Mm, TimeUs, TrackDef, TrackIndex};
use std::fmt;

use printpdf::{
    BuiltinFont, Color, Line, LineDashPattern, LinePoint, Op, PdfDocument, PdfFontHandle, PdfPage,
    PdfSaveOptions, Point, Pt, Rgb, TextItem,
};

/// Inset from each edge of the paper, in millimetres.
///
/// Half an inch, so the carton stays inside the area a normal printer can reach.
/// The page number sits in the top margin, above the carton.
pub const MARGIN_MM: f64 = 12.7;

const MAX_PAGES: usize = 2000;

/// Paper the pages are laid out on. The sizes are the portrait sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paper {
    /// 210 × 297 mm.
    A4,
    /// 297 × 420 mm.
    A3,
    /// 215.9 × 279.4 mm.
    Letter,
}

impl Paper {
    pub const ALL: [Paper; 3] = [Paper::A4, Paper::A3, Paper::Letter];

    /// Short name, the same in every language.
    pub fn label(self) -> &'static str {
        match self {
            Paper::A4 => "A4",
            Paper::A3 => "A3",
            Paper::Letter => "Letter",
        }
    }

    /// Portrait width and height, in millimetres.
    pub fn size_mm(self) -> (f64, f64) {
        match self {
            Paper::A4 => (210.0, 297.0),
            Paper::A3 => (297.0, 420.0),
            Paper::Letter => (215.9, 279.4),
        }
    }

    /// Width and height of one page, in millimetres.
    pub fn page_mm(self, orientation: Orientation) -> (f64, f64) {
        let (width, height) = self.size_mm();
        match orientation {
            Orientation::Portrait => (width, height),
            Orientation::Landscape => (height, width),
        }
    }
}

/// Which way the sheet is turned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    Portrait,
    Landscape,
}

impl Orientation {
    pub const ALL: [Orientation; 2] = [Orientation::Portrait, Orientation::Landscape];
}

/// Words drawn on the page. `{n}` is the page number, starting at 1.
///
/// The studio fills these from the interface language. The command line uses
/// the English [`Default`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrintCopy {
    pub page: String,
    pub next_page: String,
    pub file: String,
    pub reference: String,
}

impl Default for PrintCopy {
    fn default() -> Self {
        Self {
            page: "Page {n}".into(),
            next_page: "<- Page {n}".into(),
            file: "File".into(),
            reference: "Reference".into(),
        }
    }
}

/// Paper, turn, and the words on the page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrintOptions {
    pub paper: Paper,
    pub orientation: Orientation,
    pub copy: PrintCopy,
}

impl Default for PrintOptions {
    fn default() -> Self {
        Self {
            paper: Paper::A4,
            orientation: Orientation::Portrait,
            copy: PrintCopy::default(),
        }
    }
}

/// How many pages the book becomes at 100%.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PagePlan {
    pub pages: usize,
    /// Millimetres of book along each page. The same length on the sheet.
    pub span_mm: f64,
    pub page_width_mm: f64,
    pub page_height_mm: f64,
}

/// A paper and a turn that can hold the carton at 100%.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageChoice {
    pub paper: Paper,
    pub orientation: Orientation,
}

/// The carton is wider than the page. Scaling it would make the holes short of the real book.
#[derive(Clone, Debug, PartialEq)]
pub struct TooWide {
    /// Carton width, in millimetres.
    pub carton_mm: f64,
    /// Room for that width on the chosen page, in millimetres.
    pub usable_mm: f64,
    /// Taller pages that still print at 100%, shortest first.
    pub fits: Vec<PageChoice>,
}

/// Why a PDF could not be written.
#[derive(Debug)]
pub enum PrintError {
    Message(String),
    TooWide(TooWide),
    ScaleDoesNotFit(ScaleDoesNotFit),
}

impl fmt::Display for PrintError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Message(message) => f.write_str(message),
            Self::TooWide(wide) => f.write_str(&wide.english()),
            Self::ScaleDoesNotFit(fit) => f.write_str(&fit.english()),
        }
    }
}

impl std::error::Error for PrintError {}

impl TooWide {
    /// English sentence for the command line. The studio translates the same facts.
    pub fn english(&self) -> String {
        let width = format!("{:.1}", self.carton_mm);
        let usable = format!("{:.1}", self.usable_mm);
        if self.fits.is_empty() {
            let need = format!("{:.1}", self.carton_mm + 2.0 * MARGIN_MM);
            format!(
                "the book is {width} mm wide and this page has {usable} mm for it. The PDF stays at 100% so the holes can be punched. No A4, A3, or Letter page is tall enough. The page must be at least {need} mm tall"
            )
        } else {
            let formats = self
                .fits
                .iter()
                .map(PageChoice::english)
                .collect::<Vec<_>>()
                .join(", ");
            format!(
                "the book is {width} mm wide and this page has {usable} mm for it. The PDF stays at 100% so the holes can be punched. Use a taller page: {formats}"
            )
        }
    }
}

impl PageChoice {
    fn english(&self) -> String {
        let turn = match self.orientation {
            Orientation::Portrait => "portrait",
            Orientation::Landscape => "landscape",
        };
        format!("{} {turn}", self.paper.label())
    }
}

/// Page count for this paper at 100%, without writing a file.
///
/// A carton wider than the page is [`PrintError::TooWide`].
pub fn plan(book: &Book, paper: Paper, orientation: Orientation) -> Result<PagePlan, PrintError> {
    let layout = layout(book, paper, orientation)?;
    Ok(PagePlan {
        pages: layout.pages,
        span_mm: layout.span_mm,
        page_width_mm: layout.page_w,
        page_height_mm: layout.page_h,
    })
}

/// Writes the printed book. The bytes are a PDF, one page per slice.
pub fn export_pdf(book: &Book, options: &PrintOptions) -> Result<Vec<u8>, PrintError> {
    let layout = layout(book, options.paper, options.orientation)?;
    let events: Vec<(TimeUs, Event)> = book
        .events()
        .into_iter()
        .map(|(_, time, event)| (time, event))
        .collect();
    let bars = measures::bars(&events);
    let title = book.title().trim();
    let doc_title = if title.is_empty() { "Book" } else { title };
    let mut doc = PdfDocument::new(doc_title);
    let mut pages = Vec::with_capacity(layout.pages);
    for index in 0..layout.pages {
        let ops = draw_page(book, &layout, &options.copy, &bars, index);
        pages.push(PdfPage::new(
            pdf_mm(layout.page_w),
            pdf_mm(layout.page_h),
            ops,
        ));
    }
    let mut warnings = Vec::new();
    let bytes = doc
        .with_pages(pages)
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
    carton_h: f64,
    span_mm: f64,
    pages: usize,
    rtl: bool,
    origin_x: f64,
    origin_y: f64,
}

fn layout(book: &Book, paper: Paper, orientation: Orientation) -> Result<Layout, PrintError> {
    let (page_w, page_h) = paper.page_mm(orientation);
    let imageable_w = page_w - 2.0 * MARGIN_MM;
    let imageable_h = page_h - 2.0 * MARGIN_MM;
    if imageable_w < 20.0 || imageable_h < 20.0 {
        return Err(PrintError::Message(
            "the margins are larger than the page".into(),
        ));
    }
    let carton_h = book.scale().width().0;
    if !carton_h.is_finite() || carton_h <= 0.0 {
        return Err(PrintError::Message(
            "the scale width is not a usable length".into(),
        ));
    }
    if carton_h > imageable_h {
        return Err(PrintError::TooWide(TooWide {
            carton_mm: carton_h,
            usable_mm: imageable_h,
            fits: pages_that_fit(carton_h),
        }));
    }
    let span_mm = imageable_w;
    let length_mm = book.scale().time_to_mm(book.length_us()).0.max(0.0);
    if !length_mm.is_finite() || !span_mm.is_finite() || span_mm <= 0.0 {
        return Err(PrintError::Message(
            "the book length is not a usable number".into(),
        ));
    }
    let pages = if length_mm <= 0.0 {
        1
    } else {
        let count = (length_mm / span_mm).ceil();
        if !count.is_finite() || count < 1.0 {
            return Err(PrintError::Message(
                "the book length is not a usable number".into(),
            ));
        }
        if count > MAX_PAGES as f64 {
            return Err(PrintError::Message(format!(
                "the book needs {count:.0} pages, which is more than {MAX_PAGES}"
            )));
        }
        count as usize
    };
    Ok(Layout {
        page_w,
        page_h,
        carton_h,
        span_mm,
        pages,
        rtl: book.scale().book_moving_right_to_left(),
        origin_x: MARGIN_MM,
        origin_y: MARGIN_MM + (imageable_h - carton_h) / 2.0,
    })
}

fn usable_height(paper: Paper, orientation: Orientation) -> f64 {
    paper.page_mm(orientation).1 - 2.0 * MARGIN_MM
}

/// Pages tall enough for `carton_h`, shortest first.
fn pages_that_fit(carton_h: f64) -> Vec<PageChoice> {
    let mut fits = Vec::new();
    for paper in Paper::ALL {
        for orientation in Orientation::ALL {
            if usable_height(paper, orientation) >= carton_h {
                fits.push(PageChoice { paper, orientation });
            }
        }
    }
    fits.sort_by(|left, right| {
        usable_height(left.paper, left.orientation)
            .total_cmp(&usable_height(right.paper, right.orientation))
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
    /// PDF x, in millimetres from the left of the sheet, of a point on the book.
    fn pdf_x(&self, page_index: usize, book_mm: f64) -> f64 {
        let page_start = page_index as f64 * self.span_mm;
        let local = book_mm - page_start;
        let cx = if self.rtl {
            self.span_mm - local
        } else {
            local
        };
        self.origin_x + cx
    }

    /// PDF y, in millimetres from the bottom of the sheet.
    /// `from_top_mm` is the distance down from the top edge of the carton.
    fn pdf_y(&self, from_top_mm: f64) -> f64 {
        self.origin_y + (self.carton_h - from_top_mm)
    }

    fn page_mm(&self, page_index: usize) -> (f64, f64) {
        let start = page_index as f64 * self.span_mm;
        (start, start + self.span_mm)
    }
}

fn draw_page(
    book: &Book,
    layout: &Layout,
    copy: &PrintCopy,
    bars: &[measures::Bar],
    page_index: usize,
) -> Vec<Op> {
    let mut ops = Vec::new();
    let black = Color::Rgb(Rgb::new(0.0, 0.0, 0.0, None));
    ops.push(Op::SetFillColor { col: black.clone() });
    ops.push(Op::SetOutlineColor { col: black });
    ops.push(Op::SetOutlineThickness { pt: Pt(0.6) });

    let page_start = page_index as f64 * layout.span_mm;
    let page_end = page_start + layout.span_mm;
    let scale = book.scale();

    text(
        &mut ops,
        MARGIN_MM,
        layout.page_h - 6.0,
        9.0,
        &header_line(copy, page_index + 1, book.title()),
    );
    if page_index + 1 < layout.pages {
        text(
            &mut ops,
            MARGIN_MM,
            layout.page_h - 10.5,
            9.0,
            &fill_n(&copy.next_page, page_index + 2),
        );
    }

    let left = layout.pdf_x(page_index, page_start);
    let right = layout.pdf_x(page_index, page_end);
    let x0 = left.min(right);
    let x1 = left.max(right);
    let top = layout.pdf_y(0.0);
    let bottom = layout.pdf_y(layout.carton_h);
    stroke_rect(&mut ops, x0, bottom, x1, top);

    ops.push(Op::SaveGraphicsState);
    ops.push(Op::SetOutlineColor {
        col: Color::Rgb(Rgb::new(0.65, 0.65, 0.65, None)),
    });
    ops.push(Op::SetOutlineThickness { pt: Pt(0.3) });
    ops.push(Op::SetLineDashPattern {
        dash: LineDashPattern::new(0.0, &[1.2, 1.0]),
    });
    for (track, _) in scale.tracks().iter().enumerate() {
        let Ok(index) = u16::try_from(track) else {
            continue;
        };
        let axis = scale.track_axis(TrackIndex(index)).0;
        if axis < 0.0 || axis > layout.carton_h {
            continue;
        }
        let y = layout.pdf_y(axis);
        stroke_line(&mut ops, x0, y, x1, y);
    }
    let start_us = scale.mm_to_time(Mm(page_start)).0.max(0);
    let end_us = scale.mm_to_time(Mm(page_end)).0.max(start_us);
    let first_second = start_us / 1_000_000;
    let last_second = end_us / 1_000_000;
    for second in first_second..=last_second {
        let mm = scale.time_to_mm(TimeUs(second * 1_000_000)).0;
        if mm < page_start + 0.4 || mm >= page_end - 0.4 {
            continue;
        }
        let x = layout.pdf_x(page_index, mm);
        stroke_line(&mut ops, x, bottom, x, top);
    }
    ops.push(Op::RestoreGraphicsState);

    ops.push(Op::SetOutlineColor {
        col: Color::Rgb(Rgb::new(0.0, 0.0, 0.0, None)),
    });
    ops.push(Op::SetOutlineThickness { pt: Pt(0.35) });
    draw_bars(&mut ops, layout, book, bars, page_index);

    ops.push(Op::SetOutlineThickness { pt: Pt(0.5) });
    let window = end_us.saturating_sub(start_us).saturating_add(1);
    for (track, _) in scale.tracks().iter().enumerate() {
        let Ok(index) = u16::try_from(track) else {
            continue;
        };
        let ids = book.holes_intersecting(TrackIndex(index), TimeUs(start_us), TimeUs(window));
        for id in ids {
            let Some(hole) = book.hole(id) else {
                continue;
            };
            draw_hole(&mut ops, layout, book, page_index, hole);
        }
    }

    draw_reference(&mut ops, layout, copy, x0, x1, top);
    draw_seconds(&mut ops, layout, book, page_index);
    ops
}

fn draw_bars(
    ops: &mut Vec<Op>,
    layout: &Layout,
    book: &Book,
    bars: &[measures::Bar],
    page_index: usize,
) {
    if bars.is_empty() {
        return;
    }
    let (page_start, page_end) = layout.page_mm(page_index);
    let bottom = layout.pdf_y(layout.carton_h);
    let top = layout.pdf_y(0.0);
    let page_start_us = book.scale().mm_to_time(Mm(page_start)).0;
    let page_end_us = book.scale().mm_to_time(Mm(page_end)).0;
    let mut index = 0;
    while index < bars.len() && bars[index].time_us < page_start_us {
        index += 1;
    }
    index = index.saturating_sub(1);
    let mut time = bars[index].time_us;
    let mut number = bars[index].number;
    let mut measure_us = bars[index].measure_us.max(1);
    let mut guard = 0;
    while time < page_end_us && guard < 10_000 {
        guard += 1;
        if time >= page_start_us {
            let mm = book.scale().time_to_mm(TimeUs(time)).0;
            if mm >= page_start + 0.2 && mm < page_end - 0.2 {
                let x = layout.pdf_x(page_index, mm);
                stroke_line(ops, x, bottom, x, top);
                text(ops, x + 0.8, layout.pdf_y(6.0), 7.0, &format!("[{number}]"));
            }
        }
        let next_time = time.saturating_add(measure_us);
        if next_time <= time {
            break;
        }
        time = next_time;
        number += 1;
        if index + 1 < bars.len() && bars[index + 1].time_us < time {
            index += 1;
            number = bars[index].number;
            time = bars[index].time_us;
            measure_us = bars[index].measure_us.max(1);
        }
    }
}

fn draw_hole(ops: &mut Vec<Op>, layout: &Layout, book: &Book, page_index: usize, hole: &Hole) {
    let (page_start, page_end) = layout.page_mm(page_index);
    let scale = book.scale();
    let start_mm = scale.time_to_mm(hole.start).0;
    let end_mm = start_mm + scale.time_to_mm(hole.length).0;
    let mut vis0 = start_mm.max(page_start);
    let mut vis1 = end_mm.min(page_end);
    if vis1 < vis0 {
        return;
    }
    if vis1 - vis0 < 0.15 {
        let mid = ((vis0 + vis1) / 2.0).clamp(page_start, page_end);
        vis0 = (mid - 0.075).max(page_start);
        vis1 = (mid + 0.075).min(page_end);
    }
    if vis1 <= vis0 {
        return;
    }
    let x_a = layout.pdf_x(page_index, vis0);
    let x_b = layout.pdf_x(page_index, vis1);
    let axis = scale.track_axis(hole.track).0;
    let half = scale.track_width().0 / 2.0;
    let y0 = layout.pdf_y(axis + half);
    let y1 = layout.pdf_y(axis - half);
    stroke_rect(ops, x_a.min(x_b), y0.min(y1), x_a.max(x_b), y0.max(y1));

    let Some(label) = register_label(scale.tracks().get(hole.track.0 as usize)) else {
        return;
    };
    let start_x = layout.pdf_x(page_index, start_mm.clamp(page_start, page_end));
    let y = layout.pdf_y((axis - half - 0.6).max(0.0));
    text(ops, start_x.min(x_a.max(x_b) - 1.0), y, 5.0, &label);
}

fn register_label(track: Option<&TrackDef>) -> Option<String> {
    match track? {
        TrackDef::RegisterStart { stop, .. } if !stop.is_empty() => Some(stop.clone()),
        _ => None,
    }
}

fn draw_reference(
    ops: &mut Vec<Op>,
    layout: &Layout,
    copy: &PrintCopy,
    x0: f64,
    x1: f64,
    top: f64,
) {
    let shaft = 8.0_f64
        .min((top - layout.origin_y).max(0.0) * 0.45)
        .max(3.0);
    let x = (x1 - 14.0).max(x0 + 8.0);
    stroke_line(ops, x, top - shaft, x, top);
    stroke_line(ops, x - 3.0, top - 3.5, x, top);
    stroke_line(ops, x + 3.0, top - 3.5, x, top);
    let label = copy.reference.trim();
    if label.is_empty() {
        return;
    }
    let width = text_width_mm(label, 8.0);
    text(ops, (x - 2.0 - width).max(x0), top - shaft, 8.0, label);
}

fn draw_seconds(ops: &mut Vec<Op>, layout: &Layout, book: &Book, page_index: usize) {
    let (page_start, page_end) = layout.page_mm(page_index);
    let scale = book.scale();
    let start_us = scale.mm_to_time(Mm(page_start)).0.max(0);
    let end_us = scale.mm_to_time(Mm(page_end)).0.max(start_us);
    let first_second = start_us / 1_000_000;
    let last_second = end_us / 1_000_000;
    let from_top = (layout.carton_h - 4.0).clamp(0.0, layout.carton_h);
    let y = layout.pdf_y(from_top);
    for second in first_second..=last_second {
        let mm = scale.time_to_mm(TimeUs(second * 1_000_000)).0;
        if mm < page_start + 0.4 || mm >= page_end - 0.4 {
            continue;
        }
        let x = layout.pdf_x(page_index, mm);
        let minutes = second.div_euclid(60);
        let secs = second.rem_euclid(60);
        let metres = mm / 1000.0;
        text(
            ops,
            x + 0.6,
            y,
            6.0,
            &format!("{minutes}:{secs:02}  {metres:.2} m"),
        );
    }
}

fn header_line(copy: &PrintCopy, page: usize, title: &str) -> String {
    let line = fill_n(&copy.page, page);
    let title = clip_title(title.trim());
    if title.is_empty() {
        line
    } else {
        format!("{line} - {}: {title}", copy.file.trim())
    }
}

fn clip_title(title: &str) -> String {
    let mut chars = title.chars();
    let head: String = chars.by_ref().take(80).collect();
    if chars.next().is_none() {
        head
    } else {
        let mut short: String = head.chars().take(77).collect();
        short.push_str("...");
        short
    }
}

fn fill_n(template: &str, page: usize) -> String {
    template.replace("{n}", &page.to_string())
}

pub(crate) fn text(ops: &mut Vec<Op>, x_mm: f64, y_mm: f64, size_pt: f64, value: &str) {
    if value.is_empty() {
        return;
    }
    ops.push(Op::StartTextSection);
    ops.push(Op::SetFont {
        font: PdfFontHandle::Builtin(BuiltinFont::Helvetica),
        size: Pt(size_pt as f32),
    });
    ops.push(Op::SetTextCursor {
        pos: Point::new(pdf_mm(x_mm), pdf_mm(y_mm)),
    });
    ops.push(Op::ShowText {
        items: vec![TextItem::Text(value.to_string())],
    });
    ops.push(Op::EndTextSection);
}

pub(crate) fn text_width_mm(value: &str, size_pt: f64) -> f64 {
    value.chars().count() as f64 * size_pt * 0.5 * (25.4 / 72.0)
}

pub(crate) fn stroke_line(ops: &mut Vec<Op>, x0: f64, y0: f64, x1: f64, y1: f64) {
    ops.push(Op::DrawLine {
        line: Line {
            points: vec![
                LinePoint {
                    p: Point::new(pdf_mm(x0), pdf_mm(y0)),
                    bezier: false,
                },
                LinePoint {
                    p: Point::new(pdf_mm(x1), pdf_mm(y1)),
                    bezier: false,
                },
            ],
            is_closed: false,
        },
    });
}

pub(crate) fn stroke_rect(ops: &mut Vec<Op>, x0: f64, y0: f64, x1: f64, y1: f64) {
    ops.push(Op::DrawLine {
        line: Line {
            points: vec![
                LinePoint {
                    p: Point::new(pdf_mm(x0), pdf_mm(y0)),
                    bezier: false,
                },
                LinePoint {
                    p: Point::new(pdf_mm(x1), pdf_mm(y0)),
                    bezier: false,
                },
                LinePoint {
                    p: Point::new(pdf_mm(x1), pdf_mm(y1)),
                    bezier: false,
                },
                LinePoint {
                    p: Point::new(pdf_mm(x0), pdf_mm(y1)),
                    bezier: false,
                },
            ],
            is_closed: true,
        },
    });
}

pub(crate) fn pdf_mm(value: f64) -> printpdf::Mm {
    printpdf::Mm(value as f32)
}

pub(crate) fn fill_rect(ops: &mut Vec<Op>, x0: f64, y0: f64, x1: f64, y1: f64) {
    ops.push(Op::DrawPolygon {
        polygon: printpdf::Polygon {
            rings: vec![printpdf::PolygonRing {
                points: vec![
                    LinePoint {
                        p: Point::new(pdf_mm(x0), pdf_mm(y0)),
                        bezier: false,
                    },
                    LinePoint {
                        p: Point::new(pdf_mm(x1), pdf_mm(y0)),
                        bezier: false,
                    },
                    LinePoint {
                        p: Point::new(pdf_mm(x1), pdf_mm(y1)),
                        bezier: false,
                    },
                    LinePoint {
                        p: Point::new(pdf_mm(x0), pdf_mm(y1)),
                        bezier: false,
                    },
                ],
            }],
            mode: printpdf::PaintMode::Fill,
            winding_order: printpdf::WindingOrder::NonZero,
        },
    });
}

pub(crate) fn set_fill(ops: &mut Vec<Op>, r: f32, g: f32, b: f32) {
    ops.push(Op::SetFillColor {
        col: Color::Rgb(Rgb::new(r, g, b, None)),
    });
}

pub(crate) fn set_stroke(ops: &mut Vec<Op>, r: f32, g: f32, b: f32, thickness: f32) {
    ops.push(Op::SetOutlineColor {
        col: Color::Rgb(Rgb::new(r, g, b, None)),
    });
    ops.push(Op::SetOutlineThickness { pt: Pt(thickness) });
}

#[cfg(test)]
mod tests {
    use super::*;
    use aprint_kernel::{ScaleBuilder, TrackDef};
    use printpdf::PdfParseOptions;

    fn book(width: f64, speed: f64, rtl: bool, length_us: i64) -> Book {
        let scale = ScaleBuilder::new("print")
            .width(Mm(width))
            .first_track_axis(Mm(8.0))
            .track_width(Mm(2.0))
            .intertrack(Mm(4.0))
            .speed_mm_s(speed)
            .book_moving_right_to_left(rtl)
            .tracks(vec![
                TrackDef::Note {
                    midi: 60,
                    pipe_stop_group: None,
                },
                TrackDef::RegisterStart {
                    group: "CHANT".into(),
                    stop: "bourdon".into(),
                    length: None,
                    delay: None,
                },
            ])
            .build()
            .expect("scale");
        let mut book = Book::new(scale, "Surprise");
        if length_us > 0 {
            book.add_hole(Hole::new(TrackIndex(0), TimeUs(0), TimeUs(length_us)))
                .expect("hole");
            book.add_hole(Hole::new(
                TrackIndex(1),
                TimeUs(0),
                TimeUs(length_us.min(500_000)),
            ))
            .expect("register");
        }
        book
    }

    #[test]
    fn an_empty_book_is_one_page_at_real_size() {
        let book = book(80.0, 60.0, true, 0);
        let plan = plan(&book, Paper::A4, Orientation::Portrait).expect("plan");
        assert_eq!(plan.pages, 1);
        let (page_w, _) = Paper::A4.page_mm(Orientation::Portrait);
        assert!((plan.span_mm - (page_w - 2.0 * MARGIN_MM)).abs() < 1e-6);
    }

    #[test]
    fn pages_follow_the_imageable_width() {
        let book = book(80.0, 10.0, true, 20_000_000);
        let plan = plan(&book, Paper::A4, Orientation::Portrait).expect("plan");
        let length = 200.0;
        let expect = (length / plan.span_mm).ceil() as usize;
        assert_eq!(plan.pages, expect);
        assert!(plan.pages >= 2);
        assert!((plan.span_mm - (plan.page_width_mm - 2.0 * MARGIN_MM)).abs() < 1e-6);
    }

    #[test]
    fn a_carton_wider_than_the_page_is_not_scaled() {
        let book = book(300.0, 60.0, true, 1_000_000);
        let err = plan(&book, Paper::A4, Orientation::Portrait).expect_err("too wide");
        let PrintError::TooWide(wide) = err else {
            panic!("expected the page to be too short");
        };
        assert!((wide.carton_mm - 300.0).abs() < 1e-6);
        assert_eq!(
            wide.fits,
            vec![PageChoice {
                paper: Paper::A3,
                orientation: Orientation::Portrait,
            }]
        );
        assert!(wide.english().contains("A3 portrait"));
        assert!(wide.english().contains("100%"));
        let taller = plan(&book, Paper::A3, Orientation::Portrait).expect("A3 portrait");
        let (page_w, _) = Paper::A3.page_mm(Orientation::Portrait);
        assert!((taller.span_mm - (page_w - 2.0 * MARGIN_MM)).abs() < 1e-6);
        let options = PrintOptions {
            paper: Paper::A4,
            orientation: Orientation::Portrait,
            copy: PrintCopy::default(),
        };
        assert!(export_pdf(&book, &options).is_err());
    }

    #[test]
    fn a_carton_wider_than_every_paper_names_no_format() {
        let book = book(400.0, 60.0, true, 1_000_000);
        let err = plan(&book, Paper::A3, Orientation::Portrait).expect_err("too wide");
        let PrintError::TooWide(wide) = err else {
            panic!("expected every page to be too short");
        };
        assert!(wide.fits.is_empty());
        assert!(wide.english().contains("at least"));
    }

    #[test]
    fn the_start_of_a_right_to_left_book_is_on_the_right() {
        let book = book(80.0, 60.0, true, 1_000_000);
        let layout = layout(&book, Paper::A4, Orientation::Portrait).expect("layout");
        let x = layout.pdf_x(0, 0.0);
        assert!((x - (layout.page_w - MARGIN_MM)).abs() < 1e-6);
    }

    #[test]
    fn the_start_of_a_left_to_right_book_is_on_the_left() {
        let book = book(80.0, 60.0, false, 1_000_000);
        let layout = layout(&book, Paper::A4, Orientation::Portrait).expect("layout");
        let x = layout.pdf_x(0, 0.0);
        assert!((x - MARGIN_MM).abs() < 1e-6);
    }

    #[test]
    fn the_pdf_has_one_page_per_slice_on_a4() {
        let book = book(80.0, 10.0, true, 20_000_000);
        let expected = plan(&book, Paper::A4, Orientation::Portrait)
            .expect("plan")
            .pages;
        let bytes = export_pdf(&book, &PrintOptions::default()).expect("pdf");
        assert!(bytes.starts_with(b"%PDF"));
        let mut warnings = Vec::new();
        let doc =
            PdfDocument::parse(&bytes, &PdfParseOptions::default(), &mut warnings).expect("parse");
        assert_eq!(doc.pages.len(), expected);
        let width_pt: Pt = printpdf::Mm(210.0).into();
        let height_pt: Pt = printpdf::Mm(297.0).into();
        let page = &doc.pages[0];
        assert!(
            (page.media_box.width.0 - width_pt.0).abs() < 0.2,
            "{}",
            page.media_box.width.0
        );
        assert!(
            (page.media_box.height.0 - height_pt.0).abs() < 0.2,
            "{}",
            page.media_box.height.0
        );
    }
}
