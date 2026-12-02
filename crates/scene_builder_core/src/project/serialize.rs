use serde::{Deserializer, de::{self}};
use std::{collections::HashMap, fmt};

/// `f32` values are written as fixed-point i32 with this scale (3 decimal places).
const FIXED_POINT_SCALE: f32 = 1000.0;

/// Fixed-point i32 encoding shared by all `f32` binary fields.
pub(crate) fn fixed_point_i32(value: f32) -> i32 {
    (value * FIXED_POINT_SCALE).round() as i32
}

pub struct DeserializeVecOrString;
impl<'de> de::Visitor<'de> for DeserializeVecOrString {
    type Value = Vec<String>;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a vector or a string")
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: de::SeqAccess<'de>,
    {
        let mut ret = Vec::new();
        while let Some(data) = seq.next_element()? {
            ret.push(data);
        }
        Ok(ret)
    }

    fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(vec![v.to_string()])
    }
}
pub fn deserialize_vec_or_string<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: Deserializer<'de>,
{
    deserializer.deserialize_any(DeserializeVecOrString)
}

pub fn make_fnis_lines(
    events: &[String],
    hash: &str,
    fixed_len: bool,
    anim_obj: &[String],
) -> Vec<String> {
    // SexLab P+: singular `b` lines, hash prefixes the event, always -md
    let opts = slsb_fnis_options(fixed_len, !anim_obj.is_empty());
    events
        .iter()
        .map(|event| make_fnis_line("b", event, event, hash, &opts, anim_obj))
        .collect()
}

fn slsb_fnis_options(fixed_len: bool, has_anim_obj: bool) -> String {
    match (has_anim_obj, fixed_len) {
        (false, false) => "md".into(),
        (false, true) => "md,a,Tn".into(),
        (true, false) => "o,md".into(),
        (true, true) => "o,md,a,Tn".into(),
    }
}

// Classic SexLab / SLAL previously used `s`/`+` sequences. For P+ / Pandora we
// emit singular `b` lines (md/o/a,Tn) so Behavior.hkx can be generated in-app.
// Event names are un-hashed to match SLAL JSON stage ids. FootIK is out of v1.
// Stage rows are `(event, file_stem, anim_objs, fixed_len)`.
pub fn make_fnis_lines_slal_sequence(
    anim_id: &str,
    stages: &[(String, String, Vec<String>, bool)],
) -> Vec<String> {
    let mut lines = vec![format!("' {}", anim_id)];
    for (event, file, anim_obj, fixed_len) in stages {
        let options = slsb_fnis_options(*fixed_len, !anim_obj.is_empty());
        lines.push(make_fnis_line("b", event, file, "", &options, anim_obj));
    }
    lines
}

/// One FNIS AnimList line: `<type><options> <hash><event> <file>.hkx<animobjs>`.
/// An empty `hash` omits the prefix (SLAL sequence lines are un-hashed).
fn make_fnis_line(
    anim_type: &str,
    event: &str,
    file: &str,
    hash: &str,
    options: &str,
    anim_obj: &[String],
) -> String {
    format!(
        "{}{} {}{} {}.hkx{}",
        anim_type,
        fnis_option_token(options),
        hash,
        event,
        file,
        anim_obj
            .iter()
            .fold(String::from(""), |acc, x| format!("{} {}", acc, x))
    )
}

fn fnis_option_token(options: &str) -> String {
    if options.is_empty() {
        String::new()
    } else {
        format!(" -{}", options)
    }
}

pub trait EncodeBinary {
    fn get_byte_size(&self) -> usize;
    fn write_byte(&self, buf: &mut Vec<u8>);
}

impl EncodeBinary for String {
    fn get_byte_size(&self) -> usize {
        size_of::<u64>() + self.len() // u64 for length + string bytes
    }

    fn write_byte(&self, buf: &mut Vec<u8>) {
        let len = self.len() as u64;
        buf.extend_from_slice(&len.to_be_bytes());
        buf.extend_from_slice(self.as_bytes());
    }
}

impl EncodeBinary for f32 {
    fn get_byte_size(&self) -> usize {
        size_of::<f32>()
    }

    fn write_byte(&self, buf: &mut Vec<u8>) {
        buf.extend_from_slice(&fixed_point_i32(*self).to_be_bytes());
    }
}

impl EncodeBinary for bool {
    fn get_byte_size(&self) -> usize {
        size_of::<bool>()
    }

    fn write_byte(&self, buf: &mut Vec<u8>) {
        buf.push(*self as u8);
    }
}

impl EncodeBinary for u8 {
    fn get_byte_size(&self) -> usize {
        size_of::<u8>()
    }

    fn write_byte(&self, buf: &mut Vec<u8>) {
        buf.push(*self);
    }
}

impl EncodeBinary for u32 {
    fn get_byte_size(&self) -> usize {
        size_of::<u32>()
    }

    fn write_byte(&self, buf: &mut Vec<u8>) {
        buf.extend_from_slice(&self.to_be_bytes());
    }
}

impl EncodeBinary for u64 {
    fn get_byte_size(&self) -> usize {
        size_of::<u64>()
    }

    fn write_byte(&self, buf: &mut Vec<u8>) {
        buf.extend_from_slice(&self.to_be_bytes());
    }
}

impl<T: EncodeBinary> EncodeBinary for Vec<T> {
    fn get_byte_size(&self) -> usize {
        size_of::<u64>() + self.iter().map(|item| item.get_byte_size()).sum::<usize>()
    }

    fn write_byte(&self, buf: &mut Vec<u8>) {
        let len = self.len() as u64;
        buf.extend_from_slice(&len.to_be_bytes());
        for item in self {
            item.write_byte(buf);
        }
    }
}

impl<K: EncodeBinary, V: EncodeBinary> EncodeBinary for HashMap<K, V> {
    fn get_byte_size(&self) -> usize {
        size_of::<u64>() + self
            .iter()
            .map(|(key, value)| key.get_byte_size() + value.get_byte_size())
            .sum::<usize>()
    }

    fn write_byte(&self, buf: &mut Vec<u8>) {
        let len = self.len() as u64;
        buf.extend_from_slice(&len.to_be_bytes());
        for (key, value) in self {
            key.write_byte(buf);
            value.write_byte(buf);
        }
    }
}
