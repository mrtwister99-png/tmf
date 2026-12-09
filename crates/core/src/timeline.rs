//! Klíčové snímky jednoho objektu. Časy jsou v sekundách s rozlišením 1 ms.

use crate::math::{Pose, Xform};
use crate::project::Keyframe;

/// Zaokrouhlí čas na milisekundy.
pub fn quantize(time_s: f64) -> f64 {
    (time_s * 1000.0).round() / 1000.0
}

/// Dva časy jsou „stejné“, pokud padnou na stejnou milisekundu.
pub fn same_time(a: f64, b: f64) -> bool {
    quantize(a) == quantize(b)
}

enum Sample<'a> {
    /// Přesně na klíči, před prvním nebo po posledním klíči.
    Key(&'a Keyframe),
    Between(&'a Keyframe, &'a Keyframe, f32),
}

fn sample(keys: &[Keyframe], time_s: f64) -> Option<Sample<'_>> {
    let first = keys.first()?;
    let last = keys.last()?;
    if let Some(key) = keys.iter().find(|k| same_time(k.time_s, time_s)) {
        return Some(Sample::Key(key));
    }
    if time_s < first.time_s {
        return Some(Sample::Key(first));
    }
    if time_s > last.time_s {
        return Some(Sample::Key(last));
    }
    let next = keys.iter().position(|k| k.time_s > time_s)?;
    let (a, b) = (&keys[next - 1], &keys[next]);
    let t = ((time_s - a.time_s) / (b.time_s - a.time_s)) as f32;
    Some(Sample::Between(a, b, t))
}

/// Relativní póza v daném čase. Bez klíčů je neutrální.
/// `keys` musí být seřazené podle času.
pub fn evaluate(keys: &[Keyframe], time_s: f64) -> Pose {
    match sample(keys, time_s) {
        None => Pose::IDENTITY,
        Some(Sample::Key(k)) => k.offset.pose(),
        Some(Sample::Between(a, b, t)) => Pose::interpolate(&a.offset.pose(), &b.offset.pose(), t),
    }
}

/// Totéž jako [`evaluate`], ale jako hodnoty pro inspektor. Na klíči vrací
/// přesně uložená čísla (bez převodu přes kvaternion).
pub fn evaluate_xform(keys: &[Keyframe], time_s: f64) -> Xform {
    match sample(keys, time_s) {
        None => Xform::IDENTITY,
        Some(Sample::Key(k)) => k.offset,
        Some(Sample::Between(..)) => evaluate(keys, time_s).to_xform(),
    }
}

/// Vloží klíč; klíč na stejném čase nahradí. Vrací `true`, pokud nahrazoval.
pub fn insert(keys: &mut Vec<Keyframe>, time_s: f64, offset: Xform) -> bool {
    let key = Keyframe {
        time_s: quantize(time_s),
        offset,
    };
    match keys.iter().position(|k| same_time(k.time_s, time_s)) {
        Some(i) => {
            keys[i] = key;
            true
        }
        None => {
            let i = keys.partition_point(|k| k.time_s < key.time_s);
            keys.insert(i, key);
            false
        }
    }
}

/// Smaže klíč na daném čase. Vrací `true`, pokud nějaký byl.
pub fn remove(keys: &mut Vec<Keyframe>, time_s: f64) -> bool {
    let before = keys.len();
    keys.retain(|k| !same_time(k.time_s, time_s));
    keys.len() != before
}
