//! Reads the `.glb` models of what the hand holds (`tools/models/held` writes them): one
//! mesh of loose triangles, its poses as morph targets, its skin as a PNG inside it, and
//! named empty nodes for places on it. Anything else in a file is passed over; what these
//! need and a file lacks is an error in words.

use std::collections::BTreeMap;

use bevy::math::Vec3;
use serde_json::Value;

/// One pose's corners, three a triangle.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pose {
    pub at: Vec<[f32; 3]>,
    pub normal: Vec<[f32; 3]>,
}

/// A model as read.
#[derive(Clone, Debug)]
pub struct Glb {
    /// Its first pose, then one a morph target.
    pub poses: Vec<Pose>,
    /// Where on the skin each corner is, 0 to 1.
    pub uv: Vec<[f32; 2]>,
    pub skin: Vec<[u8; 4]>,
    pub width: u32,
    pub anchors: BTreeMap<String, Vec3>,
}

/// The most corners one model may have, and the most poses.
const MOST: usize = 60_000;
const MOST_POSES: usize = 16;

fn at<'a>(value: &'a Value, path: &[&str]) -> Option<&'a Value> {
    path.iter().try_fold(value, |v, key| match key.parse::<usize>() {
        Ok(index) => v.get(index),
        Err(_) => v.get(key),
    })
}

fn index(value: Option<&Value>) -> Option<usize> {
    value?.as_u64().map(|n| n as usize)
}

impl Glb {
    pub fn read(bytes: &[u8]) -> Result<Self, String> {
        let word = |from: usize| bytes.get(from..from + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).ok_or("the file is cut short");
        if word(0)? != 0x4654_6c67 || word(4)? != 2 {
            return Err("not a glTF 2 binary file".into());
        }
        let (mut json, mut blob) = (None, &[][..]);
        let mut from = 12;
        while from + 8 <= bytes.len() {
            let (length, kind) = (word(from)? as usize, word(from + 4)?);
            let chunk = bytes.get(from + 8..from + 8 + length).ok_or("a chunk is cut short")?;
            match kind {
                0x4e4f_534a => json = Some(serde_json::from_slice::<Value>(chunk).map_err(|e| format!("its JSON: {e}"))?),
                0x004e_4942 => blob = chunk,
                _ => {}
            }
            from += 8 + length;
        }
        let json = json.ok_or("it has no JSON")?;
        let view = |i: usize| -> Option<&[u8]> {
            let view = json.get("bufferViews")?.get(i)?;
            let start = index(view.get("byteOffset")).unwrap_or(0);
            blob.get(start..start.checked_add(index(view.get("byteLength"))?)?)
        };
        // An accessor of floats, `N` a row, close packed.
        fn floats<const N: usize>(json: &Value, view: &dyn Fn(usize) -> Option<Vec<u8>>, i: usize) -> Option<Vec<[f32; N]>> {
            let accessor = json.get("accessors")?.get(i)?;
            let kind = accessor.get("type")?.as_str()?;
            let stride = at(json, &["bufferViews", &index(accessor.get("bufferView"))?.to_string(), "byteStride"]);
            if index(accessor.get("componentType"))? != 5126 || kind != format!("VEC{N}") || stride.is_some_and(|s| s.as_u64() != Some(4 * N as u64)) {
                return None;
            }
            let count = index(accessor.get("count"))?;
            let start = index(accessor.get("byteOffset")).unwrap_or(0);
            if count > MOST {
                return None;
            }
            let bytes = view(index(accessor.get("bufferView"))?)?;
            let bytes = bytes.get(start..start + count * N * 4)?;
            Some(bytes.chunks_exact(4 * N).map(|row| std::array::from_fn(|k| f32::from_le_bytes(row[k * 4..k * 4 + 4].try_into().unwrap()))).collect())
        }
        let owned = |i: usize| view(i).map(<[u8]>::to_vec);
        let primitive = at(&json, &["meshes", "0", "primitives", "0"]).ok_or("it has no mesh")?;
        if primitive.get("indices").is_some() {
            return Err("its mesh is indexed; its corners must be loose".into());
        }
        let attribute = |of: &Value, name: &str| index(of.get(name));
        let attributes = primitive.get("attributes").ok_or("its mesh has no attributes")?;
        let read3 = |i: Option<usize>, what: &str| i.and_then(|i| floats::<3>(&json, &owned, i)).ok_or(format!("its {what} cannot be read"));
        let base = Pose { at: read3(attribute(attributes, "POSITION"), "corners")?, normal: read3(attribute(attributes, "NORMAL"), "normals")? };
        let uv = attribute(attributes, "TEXCOORD_0").and_then(|i| floats::<2>(&json, &owned, i)).ok_or("its skin's places cannot be read")?;
        let corners = base.at.len();
        if corners == 0 || !corners.is_multiple_of(3) || base.normal.len() != corners || uv.len() != corners {
            return Err("its corners, normals and skin places do not match".into());
        }
        let mut poses = vec![base];
        for target in primitive.get("targets").and_then(Value::as_array).into_iter().flatten().take(MOST_POSES - 1) {
            let (at, normal) = (read3(attribute(target, "POSITION"), "pose's corners")?, read3(attribute(target, "NORMAL"), "pose's normals")?);
            if at.len() != corners || normal.len() != corners {
                return Err("a pose has another number of corners".into());
            }
            let add = |a: &[[f32; 3]], b: Vec<[f32; 3]>| a.iter().zip(b).map(|(a, b)| std::array::from_fn(|k| a[k] + b[k])).collect();
            poses.push(Pose { at: add(&poses[0].at, at), normal: add(&poses[0].normal, normal) });
        }
        if poses.iter().any(|p| p.at.iter().flatten().chain(p.normal.iter().flatten()).any(|x| !x.is_finite() || x.abs() > 8.0)) {
            return Err("it has a corner more than 8 blocks away, or nowhere".into());
        }
        let png = index(at(&json, &["images", "0", "bufferView"])).and_then(view).ok_or("it has no skin inside it")?;
        let skin = image::load_from_memory_with_format(png, image::ImageFormat::Png).map_err(|e| format!("its skin: {e}"))?.into_rgba8();
        let anchors = json
            .get("nodes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|node| node.get("mesh").is_none())
            .filter_map(|node| {
                let place = node.get("translation")?.as_array()?;
                let place: Vec<f32> = place.iter().filter_map(|v| v.as_f64()).map(|v| v as f32).collect();
                Some((node.get("name")?.as_str()?.to_owned(), Vec3::from_slice(place.get(..3)?)))
            })
            .collect();
        Ok(Self { poses, uv, width: skin.width(), skin: skin.pixels().map(|p| p.0).collect(), anchors })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/models/held")
    }

    #[test]
    fn every_shipped_model_reads_whole() {
        let mut read = 0;
        for entry in std::fs::read_dir(held()).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "glb") {
                let glb = Glb::read(&std::fs::read(&path).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                assert_eq!(glb.width, crate::render::models::SKIN_WIDTH, "{}", path.display());
                assert!(glb.uv.iter().flatten().all(|x| (0.0..=1.0).contains(x)), "{}", path.display());
                read += 1;
            }
        }
        assert!(read >= 2);
    }

    /// A hand closes from pose to pose: the same corners, moved.
    #[test]
    fn the_hand_has_its_poses_and_anchors() {
        let glb = Glb::read(&std::fs::read(held().join("hand.glb")).unwrap()).unwrap();
        assert_eq!(glb.poses.len(), 5);
        assert!(glb.poses.windows(2).all(|p| p[0].at != p[1].at));
        assert!(["wrist", "palm", "pinch"].iter().all(|a| glb.anchors.contains_key(*a)));
    }

    #[test]
    fn a_broken_file_is_refused_in_words() {
        let bytes = std::fs::read(held().join("hand.glb")).unwrap();
        assert!(Glb::read(b"glTF").is_err());
        assert!(Glb::read(&bytes[..bytes.len() / 2]).is_err());
        assert!(Glb::read(&[0; 64]).unwrap_err().contains("not a glTF"));
    }
}
