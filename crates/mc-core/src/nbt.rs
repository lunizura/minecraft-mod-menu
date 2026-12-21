//! Lossless Big-Endian NBT Parser & Serializer.
//! Supports all 13 official Minecraft Java Edition tag types (TAG_End 0 through TAG_Long_Array 12).
//! Handles Gzip-compressed, Zlib-compressed, and uncompressed NBT streams with a 256 MiB
//! decompression cap and 512-level recursion guard.

use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::Path;

use flate2::read::{GzDecoder, ZlibDecoder};
use flate2::write::GzEncoder;
use flate2::Compression;
use indexmap::IndexMap;
use thiserror::Error;

pub const TAG_END: u8 = 0;
pub const TAG_BYTE: u8 = 1;
pub const TAG_SHORT: u8 = 2;
pub const TAG_INT: u8 = 3;
pub const TAG_LONG: u8 = 4;
pub const TAG_FLOAT: u8 = 5;
pub const TAG_DOUBLE: u8 = 6;
pub const TAG_BYTE_ARRAY: u8 = 7;
pub const TAG_STRING: u8 = 8;
pub const TAG_LIST: u8 = 9;
pub const TAG_COMPOUND: u8 = 10;
pub const TAG_INT_ARRAY: u8 = 11;
pub const TAG_LONG_ARRAY: u8 = 12;

/// Cap decompressed NBT payloads so malformed/zip-bomb files cannot OOM the app.
pub const MAX_DECOMPRESSED: u64 = 256 * 1024 * 1024;
/// Guard against deeply nested compound/list recursion attacks.
pub const MAX_DEPTH: usize = 512;

#[derive(Debug, Error)]
pub enum NbtError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("NBT decompressed size exceeds 256 MiB cap")]
    DecompressedTooLarge,
    #[error("NBT recursion depth exceeded {MAX_DEPTH}")]
    MaxDepthExceeded,
    #[error("NBT root tag must be TAG_Compound, found type {0}")]
    InvalidRootType(u8),
    #[error("Unknown NBT tag type: {0}")]
    UnknownTagType(u8),
    #[error("Invalid array length: {0}")]
    InvalidLength(i32),
    #[error("Invalid UTF-8 string in NBT: {0}")]
    InvalidUtf8(#[from] std::string::FromUtf8Error),
}

#[derive(Debug, Clone, PartialEq)]
pub enum NbtTag {
    End,
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<u8>),
    String(String),
    List { elem_type: u8, items: Vec<NbtTag> },
    Compound(IndexMap<String, NbtTag>),
    IntArray(Vec<i32>),
    LongArray(Vec<i64>),
}

impl NbtTag {
    pub fn tag_type(&self) -> u8 {
        match self {
            NbtTag::End => TAG_END,
            NbtTag::Byte(_) => TAG_BYTE,
            NbtTag::Short(_) => TAG_SHORT,
            NbtTag::Int(_) => TAG_INT,
            NbtTag::Long(_) => TAG_LONG,
            NbtTag::Float(_) => TAG_FLOAT,
            NbtTag::Double(_) => TAG_DOUBLE,
            NbtTag::ByteArray(_) => TAG_BYTE_ARRAY,
            NbtTag::String(_) => TAG_STRING,
            NbtTag::List { .. } => TAG_LIST,
            NbtTag::Compound(_) => TAG_COMPOUND,
            NbtTag::IntArray(_) => TAG_INT_ARRAY,
            NbtTag::LongArray(_) => TAG_LONG_ARRAY,
        }
    }

    pub fn tag_name(&self) -> &'static str {
        match self {
            NbtTag::End => "TAG_End",
            NbtTag::Byte(_) => "TAG_Byte",
            NbtTag::Short(_) => "TAG_Short",
            NbtTag::Int(_) => "TAG_Int",
            NbtTag::Long(_) => "TAG_Long",
            NbtTag::Float(_) => "TAG_Float",
            NbtTag::Double(_) => "TAG_Double",
            NbtTag::ByteArray(_) => "TAG_Byte_Array",
            NbtTag::String(_) => "TAG_String",
            NbtTag::List { .. } => "TAG_List",
            NbtTag::Compound(_) => "TAG_Compound",
            NbtTag::IntArray(_) => "TAG_Int_Array",
            NbtTag::LongArray(_) => "TAG_Long_Array",
        }
    }

    pub fn as_i8(&self) -> Option<i8> {
        match self {
            NbtTag::Byte(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_i32(&self) -> Option<i32> {
        match self {
            NbtTag::Byte(v) => Some(*v as i32),
            NbtTag::Short(v) => Some(*v as i32),
            NbtTag::Int(v) => Some(*v),
            NbtTag::Long(v) => Some(*v as i32),
            _ => None,
        }
    }

    pub fn as_f32(&self) -> Option<f32> {
        match self {
            NbtTag::Float(v) => Some(*v),
            NbtTag::Double(v) => Some(*v as f32),
            NbtTag::Byte(v) => Some(*v as f32),
            NbtTag::Short(v) => Some(*v as f32),
            NbtTag::Int(v) => Some(*v as f32),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            NbtTag::Double(v) => Some(*v),
            NbtTag::Float(v) => Some(*v as f64),
            NbtTag::Byte(v) => Some(*v as f64),
            NbtTag::Short(v) => Some(*v as f64),
            NbtTag::Int(v) => Some(*v as f64),
            NbtTag::Long(v) => Some(*v as f64),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            NbtTag::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_compound(&self) -> Option<&IndexMap<String, NbtTag>> {
        match self {
            NbtTag::Compound(m) => Some(m),
            _ => None,
        }
    }

    pub fn as_compound_mut(&mut self) -> Option<&mut IndexMap<String, NbtTag>> {
        match self {
            NbtTag::Compound(m) => Some(m),
            _ => None,
        }
    }

    pub fn as_list(&self) -> Option<&[NbtTag]> {
        match self {
            NbtTag::List { items, .. } => Some(items.as_slice()),
            _ => None,
        }
    }

    pub fn as_list_mut(&mut self) -> Option<&mut Vec<NbtTag>> {
        match self {
            NbtTag::List { items, .. } => Some(items),
            _ => None,
        }
    }

    pub fn as_int_array(&self) -> Option<&[i32]> {
        match self {
            NbtTag::IntArray(v) => Some(v.as_slice()),
            _ => None,
        }
    }

    pub fn empty_compound() -> Self {
        NbtTag::Compound(IndexMap::new())
    }

    pub fn list_of(elem_type: u8, items: Vec<NbtTag>) -> Self {
        NbtTag::List { elem_type, items }
    }
}

/// High-level NBT document matching Minecraft's root TAG_Compound format.
#[derive(Debug, Clone, PartialEq)]
pub struct NbtFile {
    pub root: IndexMap<String, NbtTag>,
    pub name: String,
    pub compressed: bool,
}

impl Default for NbtFile {
    fn default() -> Self {
        Self {
            root: IndexMap::new(),
            name: String::new(),
            compressed: true,
        }
    }
}

impl NbtFile {
    pub fn new(root: IndexMap<String, NbtTag>, name: impl Into<String>, compressed: bool) -> Self {
        Self {
            root,
            name: name.into(),
            compressed,
        }
    }

    pub fn load_path(path: &Path) -> Result<Self, NbtError> {
        let raw = fs::read(path)?;
        Self::load_bytes(&raw)
    }

    pub fn load_bytes(raw: &[u8]) -> Result<Self, NbtError> {
        let mut compressed = false;
        let decompressed: Vec<u8>;

        let payload = if raw.len() >= 2 && raw[0] == 0x1F && raw[1] == 0x8B {
            compressed = true;
            decompressed = decompress_capped(GzDecoder::new(raw))?;
            decompressed.as_slice()
        } else if raw.len() >= 2 && raw[0] == 0x78 && matches!(raw[1], 0x01 | 0x5E | 0x9C | 0xDA) {
            match decompress_capped(ZlibDecoder::new(raw)) {
                Ok(buf) => {
                    compressed = true;
                    decompressed = buf;
                    decompressed.as_slice()
                }
                Err(NbtError::DecompressedTooLarge) => return Err(NbtError::DecompressedTooLarge),
                Err(_) => raw,
            }
        } else {
            raw
        };

        let mut reader = Cursor::new(payload);
        let root_type = read_u8(&mut reader)?;
        if root_type == TAG_END {
            return Ok(Self::new(IndexMap::new(), "", compressed));
        }
        if root_type != TAG_COMPOUND {
            return Err(NbtError::InvalidRootType(root_type));
        }

        let root_name = read_string(&mut reader)?;
        let root_tag = read_payload(&mut reader, TAG_COMPOUND, 0)?;
        let root = match root_tag {
            NbtTag::Compound(map) => map,
            _ => IndexMap::new(),
        };

        Ok(Self {
            root,
            name: root_name,
            compressed,
        })
    }

    pub fn to_bytes(&self, compress: Option<bool>) -> Result<Vec<u8>, NbtError> {
        let should_compress = compress.unwrap_or(self.compressed);
        let mut buf = Vec::with_capacity(4096);
        buf.push(TAG_COMPOUND);
        write_string(&mut buf, &self.name)?;
        write_compound_payload(&mut buf, &self.root, 0)?;

        if should_compress {
            let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
            encoder.write_all(&buf)?;
            Ok(encoder.finish()?)
        } else {
            Ok(buf)
        }
    }

    pub fn save_path(&self, path: &Path, compress: Option<bool>) -> Result<(), NbtError> {
        let bytes = self.to_bytes(compress)?;
        fs::write(path, bytes)?;
        Ok(())
    }

    /// Navigate a `/`-separated path inside the root compound (e.g. `"Data/Player/abilities/mayfly"`).
    pub fn get_path(&self, path: &str) -> Option<&NbtTag> {
        get_compound_path(&self.root, path)
    }

    /// Set a tag at a `/`-separated path, creating intermediate compounds as needed.
    pub fn set_path(&mut self, path: &str, tag: NbtTag) {
        set_compound_path(&mut self.root, path, tag);
    }
}

pub fn get_compound_path<'a>(map: &'a IndexMap<String, NbtTag>, path: &str) -> Option<&'a NbtTag> {
    let mut parts = path.split('/').filter(|p| !p.is_empty());
    let first = parts.next()?;
    let mut current = map.get(first)?;
    for part in parts {
        current = current.as_compound()?.get(part)?;
    }
    Some(current)
}

pub fn set_compound_path(map: &mut IndexMap<String, NbtTag>, path: &str, tag: NbtTag) {
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    if parts.is_empty() {
        return;
    }
    let mut current = map;
    for &part in &parts[..parts.len() - 1] {
        let needs_compound = !matches!(current.get(part), Some(NbtTag::Compound(_)));
        if needs_compound {
            current.insert(part.to_string(), NbtTag::empty_compound());
        }
        current = current
            .get_mut(part)
            .and_then(|t| t.as_compound_mut())
            .expect("just inserted compound");
    }
    current.insert(parts[parts.len() - 1].to_string(), tag);
}

fn decompress_capped<R: Read>(decoder: R) -> Result<Vec<u8>, NbtError> {
    let mut limited = decoder.take(MAX_DECOMPRESSED + 1);
    let mut out = Vec::new();
    limited.read_to_end(&mut out)?;
    if out.len() as u64 > MAX_DECOMPRESSED {
        return Err(NbtError::DecompressedTooLarge);
    }
    Ok(out)
}

fn read_u8(r: &mut Cursor<&[u8]>) -> Result<u8, NbtError> {
    let mut b = [0u8; 1];
    r.read_exact(&mut b)?;
    Ok(b[0])
}

fn read_i8(r: &mut Cursor<&[u8]>) -> Result<i8, NbtError> {
    Ok(read_u8(r)? as i8)
}

fn read_i16(r: &mut Cursor<&[u8]>) -> Result<i16, NbtError> {
    let mut b = [0u8; 2];
    r.read_exact(&mut b)?;
    Ok(i16::from_be_bytes(b))
}

fn read_u16(r: &mut Cursor<&[u8]>) -> Result<u16, NbtError> {
    let mut b = [0u8; 2];
    r.read_exact(&mut b)?;
    Ok(u16::from_be_bytes(b))
}

fn read_i32(r: &mut Cursor<&[u8]>) -> Result<i32, NbtError> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)?;
    Ok(i32::from_be_bytes(b))
}

fn read_i64(r: &mut Cursor<&[u8]>) -> Result<i64, NbtError> {
    let mut b = [0u8; 8];
    r.read_exact(&mut b)?;
    Ok(i64::from_be_bytes(b))
}

fn read_f32(r: &mut Cursor<&[u8]>) -> Result<f32, NbtError> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)?;
    Ok(f32::from_be_bytes(b))
}

fn read_f64(r: &mut Cursor<&[u8]>) -> Result<f64, NbtError> {
    let mut b = [0u8; 8];
    r.read_exact(&mut b)?;
    Ok(f64::from_be_bytes(b))
}

fn read_string(r: &mut Cursor<&[u8]>) -> Result<String, NbtError> {
    let len = read_u16(r)? as usize;
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf)?;
    // Use lossy decoding for Minecraft's modified UTF-8 edge cases if needed,
    // while keeping valid UTF-8 zero-overhead.
    Ok(match String::from_utf8(buf) {
        Ok(s) => s,
        Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned(),
    })
}

fn read_payload(r: &mut Cursor<&[u8]>, tag_type: u8, depth: usize) -> Result<NbtTag, NbtError> {
    if depth > MAX_DEPTH {
        return Err(NbtError::MaxDepthExceeded);
    }

    match tag_type {
        TAG_END => Ok(NbtTag::End),
        TAG_BYTE => Ok(NbtTag::Byte(read_i8(r)?)),
        TAG_SHORT => Ok(NbtTag::Short(read_i16(r)?)),
        TAG_INT => Ok(NbtTag::Int(read_i32(r)?)),
        TAG_LONG => Ok(NbtTag::Long(read_i64(r)?)),
        TAG_FLOAT => Ok(NbtTag::Float(read_f32(r)?)),
        TAG_DOUBLE => Ok(NbtTag::Double(read_f64(r)?)),
        TAG_BYTE_ARRAY => {
            let len = read_i32(r)?;
            if len < 0 {
                return Err(NbtError::InvalidLength(len));
            }
            let mut buf = vec![0u8; len as usize];
            r.read_exact(&mut buf)?;
            Ok(NbtTag::ByteArray(buf))
        }
        TAG_STRING => Ok(NbtTag::String(read_string(r)?)),
        TAG_LIST => {
            let elem_type = read_u8(r)?;
            let len = read_i32(r)?;
            if len < 0 {
                return Err(NbtError::InvalidLength(len));
            }
            let mut items = Vec::with_capacity((len as usize).min(1024));
            for _ in 0..len {
                items.push(read_payload(r, elem_type, depth + 1)?);
            }
            Ok(NbtTag::List { elem_type, items })
        }
        TAG_COMPOUND => {
            let mut map = IndexMap::new();
            loop {
                let sub_type = read_u8(r)?;
                if sub_type == TAG_END {
                    break;
                }
                let name = read_string(r)?;
                let val = read_payload(r, sub_type, depth + 1)?;
                map.insert(name, val);
            }
            Ok(NbtTag::Compound(map))
        }
        TAG_INT_ARRAY => {
            let len = read_i32(r)?;
            if len < 0 {
                return Err(NbtError::InvalidLength(len));
            }
            let mut items = Vec::with_capacity((len as usize).min(1024));
            for _ in 0..len {
                items.push(read_i32(r)?);
            }
            Ok(NbtTag::IntArray(items))
        }
        TAG_LONG_ARRAY => {
            let len = read_i32(r)?;
            if len < 0 {
                return Err(NbtError::InvalidLength(len));
            }
            let mut items = Vec::with_capacity((len as usize).min(1024));
            for _ in 0..len {
                items.push(read_i64(r)?);
            }
            Ok(NbtTag::LongArray(items))
        }
        other => Err(NbtError::UnknownTagType(other)),
    }
}

fn write_string(w: &mut Vec<u8>, s: &str) -> Result<(), NbtError> {
    let bytes = s.as_bytes();
    let len = bytes.len().min(u16::MAX as usize);
    w.extend_from_slice(&(len as u16).to_be_bytes());
    w.extend_from_slice(&bytes[..len]);
    Ok(())
}

fn write_compound_payload(
    w: &mut Vec<u8>,
    map: &IndexMap<String, NbtTag>,
    depth: usize,
) -> Result<(), NbtError> {
    if depth > MAX_DEPTH {
        return Err(NbtError::MaxDepthExceeded);
    }
    for (name, tag) in map {
        let t = tag.tag_type();
        if t == TAG_END {
            continue;
        }
        w.push(t);
        write_string(w, name)?;
        write_payload(w, tag, depth + 1)?;
    }
    w.push(TAG_END);
    Ok(())
}

fn write_payload(w: &mut Vec<u8>, tag: &NbtTag, depth: usize) -> Result<(), NbtError> {
    if depth > MAX_DEPTH {
        return Err(NbtError::MaxDepthExceeded);
    }
    match tag {
        NbtTag::End => {}
        NbtTag::Byte(v) => w.push(*v as u8),
        NbtTag::Short(v) => w.extend_from_slice(&v.to_be_bytes()),
        NbtTag::Int(v) => w.extend_from_slice(&v.to_be_bytes()),
        NbtTag::Long(v) => w.extend_from_slice(&v.to_be_bytes()),
        NbtTag::Float(v) => w.extend_from_slice(&v.to_be_bytes()),
        NbtTag::Double(v) => w.extend_from_slice(&v.to_be_bytes()),
        NbtTag::ByteArray(bytes) => {
            w.extend_from_slice(&(bytes.len() as i32).to_be_bytes());
            w.extend_from_slice(bytes);
        }
        NbtTag::String(s) => write_string(w, s)?,
        NbtTag::List { elem_type, items } => {
            let effective_type = if items.is_empty() {
                *elem_type
            } else if *elem_type == TAG_END {
                items[0].tag_type()
            } else {
                *elem_type
            };
            w.push(effective_type);
            w.extend_from_slice(&(items.len() as i32).to_be_bytes());
            for item in items {
                write_payload(w, item, depth + 1)?;
            }
        }
        NbtTag::Compound(map) => write_compound_payload(w, map, depth)?,
        NbtTag::IntArray(vals) => {
            w.extend_from_slice(&(vals.len() as i32).to_be_bytes());
            for v in vals {
                w.extend_from_slice(&v.to_be_bytes());
            }
        }
        NbtTag::LongArray(vals) => {
            w.extend_from_slice(&(vals.len() as i32).to_be_bytes());
            for v in vals {
                w.extend_from_slice(&v.to_be_bytes());
            }
        }
    }
    Ok(())
}
