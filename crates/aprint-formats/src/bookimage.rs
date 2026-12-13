//! `.bookimage` zip of square JPEG tiles named `image_NNNN.jpg`.

use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::FormatError;

/// One square of a strip, packed RGBA, row by row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BookTile {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Writes `tiles` as `image_0000.jpg` onward. A failed write removes the file.
pub fn write_bookimage(path: &Path, tiles: &[BookTile]) -> Result<(), FormatError> {
    if tiles.is_empty() {
        return Err(FormatError::message("a book image needs at least one tile"));
    }
    let result = write_tiles(path, tiles);
    if result.is_err() {
        let _ = std::fs::remove_file(path);
    }
    result
}

/// How many `image_NNNN.jpg` entries the zip holds.
pub fn bookimage_tile_count(path: &Path) -> Result<u32, FormatError> {
    let file = File::open(path)?;
    let mut archive =
        ZipArchive::new(file).map_err(|err| FormatError::message(err.to_string()))?;
    let mut count = 0u32;
    for index in 0..archive.len() {
        let name = archive
            .by_index(index)
            .map_err(|err| FormatError::message(err.to_string()))?
            .name()
            .to_string();
        if tile_index(&name).is_some() {
            count += 1;
        }
    }
    if count == 0 {
        return Err(FormatError::message("book image has no tiles"));
    }
    Ok(count)
}

/// Decodes `image_{index:04}.jpg`.
pub fn read_bookimage_tile(path: &Path, index: u32) -> Result<BookTile, FormatError> {
    let file = File::open(path)?;
    let mut archive =
        ZipArchive::new(file).map_err(|err| FormatError::message(err.to_string()))?;
    let name = tile_name(index as usize);
    let mut entry = archive
        .by_name(&name)
        .map_err(|_| FormatError::message(format!("missing {name}")))?;
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes)?;
    decode_jpeg(&bytes)
}

fn write_tiles(path: &Path, tiles: &[BookTile]) -> Result<(), FormatError> {
    let file = File::create(path)?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for (index, tile) in tiles.iter().enumerate() {
        let jpeg = encode_jpeg(tile)?;
        zip.start_file(tile_name(index), options)
            .map_err(|err| FormatError::message(err.to_string()))?;
        zip.write_all(&jpeg)?;
    }
    zip.finish()
        .map_err(|err| FormatError::message(err.to_string()))?;
    Ok(())
}

fn tile_name(index: usize) -> String {
    format!("image_{index:04}.jpg")
}

fn tile_index(name: &str) -> Option<u32> {
    let name = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let rest = name.strip_prefix("image_")?.strip_suffix(".jpg")?;
    if rest.len() != 4 || !rest.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    rest.parse().ok()
}

fn encode_jpeg(tile: &BookTile) -> Result<Vec<u8>, FormatError> {
    let expected = (tile.width as usize)
        .saturating_mul(tile.height as usize)
        .saturating_mul(4);
    if tile.width == 0 || tile.height == 0 || tile.rgba.len() != expected {
        return Err(FormatError::message("tile pixels do not match its size"));
    }
    let rgba = image::RgbaImage::from_raw(tile.width, tile.height, tile.rgba.clone())
        .ok_or_else(|| FormatError::message("tile pixels do not match its size"))?;
    let rgb = image::DynamicImage::ImageRgba8(rgba).into_rgb8();
    let mut bytes = Vec::new();
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 90);
    rgb.write_with_encoder(encoder)
        .map_err(|err| FormatError::message(err.to_string()))?;
    Ok(bytes)
}

/// Writes tiles one at a time. Dropping it before [`BookImageWriter::finish`] deletes the file.
pub struct BookImageWriter {
    path: PathBuf,
    zip: Option<ZipWriter<File>>,
    count: u32,
}

impl BookImageWriter {
    pub fn create(path: &Path) -> Result<Self, FormatError> {
        let file = File::create(path)?;
        Ok(Self {
            path: path.to_path_buf(),
            zip: Some(ZipWriter::new(file)),
            count: 0,
        })
    }

    pub fn push_tile(&mut self, tile: &BookTile) -> Result<(), FormatError> {
        let jpeg = encode_jpeg(tile)?;
        let name = tile_name(self.count as usize);
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        let zip = self
            .zip
            .as_mut()
            .ok_or_else(|| FormatError::message("the book image is already finished"))?;
        zip.start_file(name, options)
            .map_err(|err| FormatError::message(err.to_string()))?;
        zip.write_all(&jpeg)?;
        self.count += 1;
        Ok(())
    }

    pub fn finish(mut self) -> Result<u32, FormatError> {
        if self.count == 0 {
            return Err(FormatError::message("a book image needs at least one tile"));
        }
        let zip = self
            .zip
            .take()
            .ok_or_else(|| FormatError::message("the book image is already finished"))?;
        if let Err(err) = zip.finish() {
            let _ = std::fs::remove_file(&self.path);
            return Err(FormatError::message(err.to_string()));
        }
        Ok(self.count)
    }
}

impl Drop for BookImageWriter {
    fn drop(&mut self) {
        if self.zip.take().is_some() {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

fn decode_jpeg(bytes: &[u8]) -> Result<BookTile, FormatError> {
    let image = image::load_from_memory(bytes)
        .map_err(|err| FormatError::message(err.to_string()))?
        .to_rgba8();
    let width = image.width();
    let height = image.height();
    Ok(BookTile {
        width,
        height,
        rgba: image.into_raw(),
    })
}
