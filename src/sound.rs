//! Sons curtos da interface, sintetizados na hora: nenhum arquivo de áudio.
use crate::system;
use std::{
    f32::consts::TAU,
    sync::mpsc::{Sender, channel},
};

const RATE: u32 = 44_100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Boot,
    Move,
    Confirm,
    Back,
    Open,
    Launch,
}

impl Cue {
    const ALL: [Cue; 6] = [Cue::Boot, Cue::Move, Cue::Confirm, Cue::Back, Cue::Open, Cue::Launch];

    /// (início em s, frequência em Hz, duração em s, volume)
    fn notes(self) -> &'static [(f32, f32, f32, f32)] {
        match self {
            Cue::Move => &[(0., 1180., 0.045, 0.07)],
            Cue::Confirm => &[(0., 659.3, 0.10, 0.11), (0.055, 987.8, 0.16, 0.11)],
            Cue::Back => &[(0., 523.3, 0.09, 0.09), (0.05, 392., 0.13, 0.09)],
            Cue::Open => &[(0., 440., 0.09, 0.08), (0.04, 659.3, 0.14, 0.08)],
            Cue::Launch => {
                &[(0., 220., 0.9, 0.10), (0.05, 440., 0.8, 0.08), (0.15, 659.3, 0.8, 0.08), (0.27, 880., 0.9, 0.08)]
            }
            Cue::Boot => &[
                (0., 146.8, 2.1, 0.11),
                (0.05, 293.7, 1.9, 0.07),
                (0.25, 440., 1.7, 0.07),
                (0.45, 587.3, 1.6, 0.06),
                (0.7, 880., 1.4, 0.05),
            ],
        }
    }

    fn wave(self) -> Vec<u8> {
        let length = self.notes().iter().map(|(start, _, duration, _)| start + duration).fold(0., f32::max);
        let samples: Vec<i16> = (0..(length * RATE as f32) as usize)
            .map(|index| {
                let time = index as f32 / RATE as f32;
                let level: f32 = self
                    .notes()
                    .iter()
                    .filter(|(start, _, duration, _)| (*start..start + duration).contains(&time))
                    .map(|(start, frequency, duration, volume)| {
                        let at = time - start;
                        // Entra em 4 ms e morre devagar, sem estalo em nenhuma ponta.
                        let envelope = (at / 0.004).min(1.) * (1. - at / duration).powf(2.2);
                        let phase = TAU * frequency * at;
                        (phase.sin() + 0.22 * (2. * phase).sin() + 0.06 * (3. * phase).sin()) * envelope * volume
                    })
                    .sum();
                (level.clamp(-1., 1.) * i16::MAX as f32) as i16
            })
            .collect();
        let size = (samples.len() * 2) as u32;
        let mut wave = Vec::with_capacity(44 + size as usize);
        wave.extend(b"RIFF");
        wave.extend((36 + size).to_le_bytes());
        wave.extend(b"WAVEfmt ");
        wave.extend(16u32.to_le_bytes());
        wave.extend(1u16.to_le_bytes()); // PCM
        wave.extend(1u16.to_le_bytes()); // mono
        wave.extend(RATE.to_le_bytes());
        wave.extend((RATE * 2).to_le_bytes());
        wave.extend(2u16.to_le_bytes());
        wave.extend(16u16.to_le_bytes());
        wave.extend(b"data");
        wave.extend(size.to_le_bytes());
        wave.extend(samples.into_iter().flat_map(i16::to_le_bytes));
        wave
    }
}

/// Toca em uma thread própria, porque abrir o dispositivo de som pode demorar.
pub struct Player(Sender<Cue>);

impl Player {
    pub fn start() -> Self {
        let (tx, rx) = channel::<Cue>();
        std::thread::spawn(move || {
            // Vazado de propósito: o sistema ainda lê o som depois que a chamada volta.
            let bank: Vec<(Cue, &'static [u8])> = Cue::ALL.into_iter().map(|cue| (cue, &*cue.wave().leak())).collect();
            while let Ok(cue) = rx.recv() {
                if let Some((_, wave)) = bank.iter().find(|(known, _)| *known == cue) {
                    system::play_wave(wave);
                }
            }
        });
        Self(tx)
    }

    pub fn play(&self, cue: Cue) {
        _ = self.0.send(cue);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ondas_validas_e_sem_estouro() {
        for cue in Cue::ALL {
            let wave = cue.wave();
            assert_eq!(&wave[..4], b"RIFF");
            assert_eq!(u32::from_le_bytes(wave[40..44].try_into().unwrap()) as usize, wave.len() - 44);
            let samples: Vec<i16> = wave[44..].chunks(2).map(|pair| i16::from_le_bytes([pair[0], pair[1]])).collect();
            let peak = samples.iter().map(|sample| sample.unsigned_abs()).max().unwrap();
            assert!((1000..20_000).contains(&peak), "{cue:?}: pico {peak}");
            assert!(samples.last().unwrap().abs() < 50, "{cue:?} termina com estalo");
        }
    }
}
