//! Zápis GLB (metry), OBJ (centimetry) a STL (milimetry) a zpětné čtení
//! vlastního GLB. Barvy v `ScannedMesh` jsou sRGB, v glTF lineární.

use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::Path;

use serde_json::{Value, json};

use super::types::ScannedMesh;

/// Největší mesh, který projekt přijme.
pub const MAX_GLB_BYTES: u64 = 64 * 1024 * 1024;

const GLB_MAGIC: u32 = 0x4654_6C67;
const CHUNK_JSON: u32 = 0x4E4F_534A;
const CHUNK_BIN: u32 = 0x004E_4942;

fn to_linear(c: f32) -> f32 {
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn to_srgb(c: f32) -> f32 {
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Barva vrcholu v lineárním prostoru, jak ji chtějí glTF i renderer.
pub fn linear_color(srgb: [f32; 3]) -> [f32; 3] {
    srgb.map(to_linear)
}

fn words(list: &[[f32; 3]]) -> impl Iterator<Item = [u8; 4]> {
    list.iter().flatten().map(|v| v.to_le_bytes())
}

pub fn glb(mesh: &ScannedMesh, name: &str) -> Vec<u8> {
    let count = mesh.positions.len();
    let mut bin = Vec::with_capacity(count * 36 + mesh.indices.len() * 4);
    let mut views = Vec::new();
    let mut push = |data: &mut dyn Iterator<Item = [u8; 4]>, target: u32| {
        let offset = bin.len();
        for word in data {
            bin.extend_from_slice(&word);
        }
        views.push(json!({
            "buffer": 0,
            "byteOffset": offset,
            "byteLength": bin.len() - offset,
            "target": target
        }));
    };
    let colors: Vec<[f32; 3]> = mesh.colors.iter().map(|c| linear_color(*c)).collect();
    for list in [&mesh.positions, &mesh.normals, &colors] {
        push(&mut words(list), 34962);
    }
    push(&mut mesh.indices.iter().map(|i| i.to_le_bytes()), 34963);

    let (min, max) = mesh.bounds();
    let document = json!({
        "asset": {"version": "2.0", "generator": "TMS Scan"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0, "name": name}],
        "meshes": [{"name": name, "primitives": [{
            "attributes": {"POSITION": 0, "NORMAL": 1, "COLOR_0": 2},
            "indices": 3,
            "material": 0
        }]}],
        "materials": [{"pbrMetallicRoughness": {"metallicFactor": 0.04, "roughnessFactor": 0.5}}],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": count, "type": "VEC3", "min": min, "max": max},
            {"bufferView": 1, "componentType": 5126, "count": count, "type": "VEC3"},
            {"bufferView": 2, "componentType": 5126, "count": count, "type": "VEC3"},
            {"bufferView": 3, "componentType": 5125, "count": mesh.indices.len(), "type": "SCALAR"}
        ],
        "bufferViews": views,
        "buffers": [{"byteLength": bin.len()}],
        "extras": {
            "widthM": mesh.width_m,
            "heightM": mesh.height_m,
            "depthM": mesh.depth_m,
            "accuracy": mesh.accuracy,
            "viewCount": mesh.view_count,
            "usedInflation": mesh.used_inflation
        }
    });
    let mut text = document.to_string().into_bytes();
    text.resize(text.len().next_multiple_of(4), b' ');
    bin.resize(bin.len().next_multiple_of(4), 0);

    let total = 12 + 8 + text.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total);
    for word in [GLB_MAGIC, 2, total as u32, text.len() as u32, CHUNK_JSON] {
        out.extend_from_slice(&word.to_le_bytes());
    }
    out.extend_from_slice(&text);
    for word in [bin.len() as u32, CHUNK_BIN] {
        out.extend_from_slice(&word.to_le_bytes());
    }
    out.extend_from_slice(&bin);
    out
}

fn damaged() -> String {
    "soubor meshe je poškozený nebo ho nezapsala TMS.".to_owned()
}

/// Přečte GLB zapsaný funkcí [`glb`]. Cokoli jiného odmítne.
pub fn read_glb(data: &[u8]) -> Result<ScannedMesh, String> {
    let word = |at: usize| -> Result<u32, String> {
        data.get(at..at.saturating_add(4))
            .and_then(|b| b.try_into().ok())
            .map(u32::from_le_bytes)
            .ok_or_else(damaged)
    };
    if word(0)? != GLB_MAGIC || word(4)? != 2 || word(16)? != CHUNK_JSON {
        return Err(damaged());
    }
    let text_end = (word(12)? as usize).saturating_add(20);
    let text = data.get(20..text_end).ok_or_else(damaged)?;
    let document: Value = serde_json::from_slice(text).map_err(|_| damaged())?;
    if word(text_end + 4)? != CHUNK_BIN {
        return Err(damaged());
    }
    let bin = data
        .get(text_end + 8..(text_end + 8).saturating_add(word(text_end)? as usize))
        .ok_or_else(damaged)?;

    let slice = |index: usize, item: usize| -> Result<&[u8], String> {
        let number = |v: &Value| v.as_u64().map(|v| v as usize).ok_or_else(damaged);
        let accessor = &document["accessors"][index];
        let view = &document["bufferViews"][number(&accessor["bufferView"])?];
        let offset = number(&view["byteOffset"])?;
        let length = number(&accessor["count"])?
            .checked_mul(item)
            .ok_or_else(damaged)?;
        bin.get(offset..offset.saturating_add(length))
            .ok_or_else(damaged)
    };
    let float = |b: &[u8]| f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let vectors = |index| -> Result<Vec<[f32; 3]>, String> {
        let list: Vec<[f32; 3]> = slice(index, 12)?
            .chunks_exact(12)
            .map(|c| [float(&c[0..]), float(&c[4..]), float(&c[8..])])
            .collect();
        if list.iter().flatten().all(|v| v.is_finite()) {
            Ok(list)
        } else {
            Err(damaged())
        }
    };
    let positions = vectors(0)?;
    let normals = vectors(1)?;
    let colors: Vec<[f32; 3]> = vectors(2)?.into_iter().map(|c| c.map(to_srgb)).collect();
    let indices: Vec<u32> = slice(3, 4)?
        .chunks_exact(4)
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    if positions.is_empty()
        || normals.len() != positions.len()
        || colors.len() != positions.len()
        || !indices.len().is_multiple_of(3)
        || indices.iter().any(|i| *i as usize >= positions.len())
    {
        return Err(damaged());
    }
    let extras = &document["extras"];
    let number = |key: &str| extras[key].as_f64().unwrap_or(0.0) as f32;
    Ok(ScannedMesh {
        width_m: number("widthM"),
        height_m: number("heightM"),
        depth_m: number("depthM"),
        accuracy: number("accuracy"),
        view_count: extras["viewCount"].as_u64().unwrap_or(0) as usize,
        used_inflation: extras["usedInflation"].as_bool().unwrap_or(false),
        warnings: Vec::new(),
        positions,
        normals,
        colors,
        indices,
    })
}

pub fn obj(mesh: &ScannedMesh, name: &str) -> String {
    let cm = |v: f32| v * 100.0;
    let name: String = name.chars().filter(|c| !c.is_control()).collect();
    let mut out = format!(
        "# TMS Scan — centimetry\n# {:.2} x {:.2} x {:.2} cm\no {name}\n",
        cm(mesh.width_m),
        cm(mesh.height_m),
        cm(mesh.depth_m)
    );
    for (p, c) in mesh.positions.iter().zip(&mesh.colors) {
        let [x, y, z] = p.map(cm);
        let [r, g, b] = *c;
        let _ = writeln!(out, "v {x:.4} {y:.4} {z:.4} {r:.4} {g:.4} {b:.4}");
    }
    for [x, y, z] in &mesh.normals {
        let _ = writeln!(out, "vn {x:.4} {y:.4} {z:.4}");
    }
    for t in mesh.indices.chunks_exact(3) {
        let [a, b, c] = [t[0] + 1, t[1] + 1, t[2] + 1];
        let _ = writeln!(out, "f {a}//{a} {b}//{b} {c}//{c}");
    }
    out
}

pub fn stl(mesh: &ScannedMesh) -> Vec<u8> {
    let mut out = b"TMS Scan - millimetres".to_vec();
    out.resize(80, 0);
    out.extend_from_slice(&(mesh.triangle_count() as u32).to_le_bytes());
    for t in mesh.indices.chunks_exact(3) {
        let [a, b, c] =
            [t[0], t[1], t[2]].map(|i| glam::Vec3::from_array(mesh.positions[i as usize]) * 1000.0);
        let normal = (b - a).cross(c - a).normalize_or_zero();
        for v in [normal, a, b, c] {
            for value in v.to_array() {
                out.extend_from_slice(&value.to_le_bytes());
            }
        }
        out.extend_from_slice(&[0, 0]);
    }
    out
}

/// Zapíše soubor přes dočasný, aby přerušení nezanechalo poškozený.
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<(), String> {
    let text = |e: std::io::Error| format!("Soubor „{}“ nejde zapsat: {e}", path.display());
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = Path::new(&tmp);
    let mut file = fs::File::create(tmp).map_err(text)?;
    file.write_all(data).map_err(text)?;
    file.sync_all().map_err(text)?;
    drop(file);
    fs::rename(tmp, path).map_err(|e| {
        let _ = fs::remove_file(tmp);
        text(e)
    })
}
