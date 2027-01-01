//! Živá jízda: nahrávka toho, co jsi při hraní udělal s jedním cílem, a její
//! přehrávání ve smyčce.
//!
//! Nahrávka nese jen zásahy a jejich časy – přepnutí efektu, tah posuvníkem,
//! změnu barvy –, ne celé materiály, takže zůstává malá a v souboru čitelná.
//! Smyčka pak na cíl sype tytéž zásahy ve stejném rytmu, zatímco ty hraješ
//! na jiné skupině.
//!
//! Po dobu nahrávání i přehrávání se nezapisuje historie a po zastavení se
//! cíl vrátí do podoby, ve které smyčka začala: jízda je představení, ne
//! úprava projektu.

use serde::{Deserialize, Serialize};

use crate::material::Effect;
use crate::session::{Recording, Running, Session};
use crate::target::Target;

/// Nejvíc zásahů v jedné nahrávce; dost na několik minut hraní.
pub const MAX_MOVES: usize = 4096;
/// Nejvíc nahrávek v projektu (jedna na cíl).
pub const MAX_RIDES: usize = 32;
/// Nejdelší smyčka v sekundách.
pub const MAX_LENGTH_S: f64 = 600.0;

/// Jeden zásah: co se stalo s ovládaným materiálem cíle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "co", rename_all = "snake_case")]
pub enum Change {
    /// Přepnutí na vestavěný efekt nebo na vlastní shader.
    Effect {
        effect: Effect,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        shader: Option<String>,
    },
    /// Posuvník.
    Number { key: String, value: f32 },
    /// Barva deklarovaná shaderem.
    Color { key: String, value: [u8; 3] },
    /// Barva vzoru a pozadí u vestavěných efektů.
    Pattern { color: [u8; 3], background: [u8; 3] },
}

impl Change {
    /// Provede zásah na materiálu `id`.
    pub fn apply(&self, session: &mut Session, id: &str) {
        match self {
            Self::Effect { effect, shader } => match shader {
                Some(shader) => session.set_shader(id, shader),
                None => session.set_effect(id, *effect),
            },
            Self::Number { key, value } => session.set_param(id, key, *value),
            Self::Color { key, value } => session.set_color(id, key, *value),
            Self::Pattern { color, background } => {
                if let Some(material) = session.project.material_mut(id) {
                    material.color = *color;
                    material.background = *background;
                }
            }
        }
    }
}

/// Zásah s časem od začátku nahrávky. Neznámá pole se nehlídají, protože
/// `flatten` a `deny_unknown_fields` se v serde nesnesou.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Moment {
    pub time_s: f64,
    #[serde(flatten)]
    pub change: Change,
}

/// Nahraná jízda jednoho cíle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ride {
    pub target: Target,
    /// Délka smyčky; po ní se začíná znovu.
    pub length_s: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moves: Vec<Moment>,
}

impl Ride {
    pub fn new(target: Target) -> Self {
        Self {
            target,
            length_s: 0.0,
            moves: Vec::new(),
        }
    }

    /// Kolikátý zásah je první s časem po `time` (včetně).
    pub fn next_after(&self, time: f64) -> usize {
        self.moves.partition_point(|m| m.time_s < time)
    }
}

impl Session {
    /// Nahrávka cíle, pokud nějaká je.
    pub fn ride(&self, target: &Target) -> Option<&Ride> {
        self.project.rides.iter().find(|r| r.target == *target)
    }

    /// Cíl, na kterém se právě nahrává.
    pub fn recording(&self) -> Option<&Target> {
        self.recording.as_ref().map(|r| &r.target)
    }

    /// Čas od začátku nahrávání, nebo poloha ve smyčce.
    pub fn ride_time(&self, target: &Target) -> Option<f64> {
        if let Some(recording) = &self.recording
            && recording.target == *target
        {
            return Some(recording.time_s);
        }
        self.running
            .iter()
            .find(|r| r.target == *target)
            .map(|r| r.time_s)
    }

    pub fn ride_playing(&self, target: &Target) -> bool {
        self.running.iter().any(|r| r.target == *target)
    }

    /// Začne nahrávat zásahy na cíl; starou nahrávku téhož cíle zahodí.
    /// Nahrává se vždy jen jedna jízda, ostatní smyčky hrají dál.
    pub fn start_ride(&mut self, target: &Target) -> Result<(), String> {
        if !self.target_exists(target) {
            return Err("Cíl už v projektu není.".into());
        }
        self.stop_ride();
        self.play_ride(target, false);
        let known = self.ride(target).is_some();
        if !known && self.project.rides.len() >= MAX_RIDES {
            return Err(format!("Víc než {MAX_RIDES} nahrávek projekt neunese."));
        }
        // Stav před jízdou se uloží do historie, aby šla celá vrátit.
        self.commit_history();
        // Místní kopie materiálu vznikne hned, ať je co vrátit a ať jízda
        // nesahá na nic mimo cíl.
        let id = self.isolate(target)?;
        let Some(baseline) = self.project.material(&id).cloned() else {
            return Err("Cíl nemá materiál, na kterém by šlo hrát.".into());
        };
        self.project.rides.retain(|r| r.target != *target);
        self.project.rides.push(Ride::new(target.clone()));
        self.recording = Some(Recording {
            target: target.clone(),
            time_s: 0.0,
            baseline,
        });
        Ok(())
    }

    /// Ukončí nahrávání a rovnou spustí smyčku. Vrací její délku; prázdná
    /// nahrávka (žádný zásah) se zahodí.
    pub fn stop_ride(&mut self) -> Option<f64> {
        let Recording {
            target,
            time_s,
            baseline,
        } = self.recording.take()?;
        let length = time_s.clamp(0.1, MAX_LENGTH_S);
        let ride = self.project.rides.iter_mut().find(|r| r.target == target)?;
        if ride.moves.is_empty() {
            // Nahrávka bez jediného zásahu nemá co hrát.
            self.project.rides.retain(|r| r.target != target);
            let id = baseline.id.clone();
            if let Some(material) = self.project.material_mut(&id) {
                *material = baseline;
            }
            return None;
        }
        ride.length_s = length;
        // Smyčka přebírá podobu cíle z doby před nahráváním, ne tu
        // nahráním vzniklou: zastavení má vrátit, co bylo před jízdou.
        self.running.push(Running {
            target,
            time_s: 0.0,
            next: 0,
            baseline,
        });
        Some(length)
    }

    /// Zapíše zásah do probíhající nahrávky; jinde nedělá nic.
    pub fn record_change(&mut self, target: &Target, change: Change) {
        let Some(recording) = &self.recording else {
            return;
        };
        if recording.target != *target {
            return;
        }
        let time_s = recording.time_s;
        let Some(ride) = self.project.rides.iter_mut().find(|r| r.target == *target) else {
            return;
        };
        if ride.moves.len() >= MAX_MOVES {
            return;
        }
        // Tah posuvníkem sype stejný klíč každý snímek; stačí poslední hodnota
        // v tomtéž okamžiku.
        if let Some(last) = ride.moves.last_mut()
            && last.time_s >= time_s - f64::EPSILON
            && same_kind(&last.change, &change)
        {
            last.change = change;
            return;
        }
        ride.moves.push(Moment { time_s, change });
    }

    /// Spustí nebo zastaví smyčku cíle. Při zastavení se cíl vrátí do
    /// podoby, ve které smyčka začala.
    pub fn play_ride(&mut self, target: &Target, on: bool) -> bool {
        let at = self.running.iter().position(|r| r.target == *target);
        match (on, at) {
            (true, Some(_)) => true,
            (false, None) => false,
            (false, Some(at)) => {
                let stopped = self.running.remove(at);
                let id = stopped.baseline.id.clone();
                if let Some(material) = self.project.material_mut(&id) {
                    *material = stopped.baseline;
                }
                false
            }
            (true, None) => {
                if self.ride(target).is_none_or(|r| r.moves.is_empty()) {
                    return false;
                }
                // Místní kopie materiálu vznikne hned, ať smyčka nesahá na
                // nic mimo cíl a ať je co vrátit.
                let Ok(id) = self.isolate(target) else {
                    return false;
                };
                let Some(baseline) = self.project.material(&id).cloned() else {
                    return false;
                };
                self.running.push(Running {
                    target: target.clone(),
                    time_s: 0.0,
                    next: 0,
                    baseline,
                });
                true
            }
        }
    }

    /// Zruší nahrávku cíle i její smyčku.
    pub fn delete_ride(&mut self, target: &Target) {
        if let Some(recording) = self.recording.take_if(|r| r.target == *target) {
            let id = recording.baseline.id.clone();
            if let Some(material) = self.project.material_mut(&id) {
                *material = recording.baseline;
            }
        }
        self.play_ride(target, false);
        self.project.rides.retain(|r| r.target != *target);
    }

    /// Posune nahrávání i smyčky. Volá se stále, i když animační osa stojí.
    pub fn tick_rides(&mut self, dt: f64) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        if let Some(recording) = &mut self.recording {
            recording.time_s = (recording.time_s + dt).min(MAX_LENGTH_S);
            if recording.time_s >= MAX_LENGTH_S {
                self.stop_ride();
            }
        }
        let mut running = std::mem::take(&mut self.running);
        running.retain_mut(|play| advance(self, play, dt));
        // Co se spustilo mezitím (třeba koncem nahrávání), zůstane.
        running.append(&mut self.running);
        self.running = running;
    }
}

/// Posune jednu smyčku o `dt` a provede zásahy, na které došlo. `false` =
/// smyčka skončila (cíl nebo nahrávka zmizely).
fn advance(session: &mut Session, play: &mut Running, dt: f64) -> bool {
    let Some(ride) = session.ride(&play.target) else {
        return false;
    };
    let (length, count) = (ride.length_s.max(0.1), ride.moves.len());
    if count == 0 || !session.target_exists(&play.target) {
        return false;
    }
    let Ok(id) = session.isolate(&play.target) else {
        return false;
    };
    let mut remaining = dt.min(length);
    while remaining > 0.0 {
        let until = (play.time_s + remaining).min(length);
        // Zásahy, na které v tomhle kroku došlo.
        while play.next < count {
            let Some(moment) = session
                .ride(&play.target)
                .and_then(|r| r.moves.get(play.next))
            else {
                break;
            };
            if moment.time_s > until {
                break;
            }
            let change = moment.change.clone();
            change.apply(session, &id);
            play.next += 1;
        }
        remaining -= until - play.time_s;
        play.time_s = until;
        if play.time_s >= length {
            // Konec smyčky: začíná se znovu od prvního zásahu.
            play.time_s = 0.0;
            play.next = 0;
        }
        if remaining <= f64::EPSILON {
            break;
        }
    }
    true
}

/// Dva zásahy téhož druhu na téže věci (aby šel přepsat poslední).
fn same_kind(a: &Change, b: &Change) -> bool {
    match (a, b) {
        (Change::Number { key: one, .. }, Change::Number { key: two, .. }) => one == two,
        (Change::Color { key: one, .. }, Change::Color { key: two, .. }) => one == two,
        (Change::Pattern { .. }, Change::Pattern { .. }) => true,
        _ => false,
    }
}
