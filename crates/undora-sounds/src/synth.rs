//! A small synthesizer: soft mallet notes and pads in a room.

use std::f32::consts::TAU;

pub const RATE: u32 = 48_000;

/// How a note sounds.
#[derive(Clone, Copy)]
pub enum Voice {
    /// Like a felt mallet on wood: a quick start that fades away.
    Mallet,
    /// Swells and fades; the ground below the music.
    Pad,
}

#[derive(Clone, Copy)]
pub struct Note {
    /// Seconds from the beginning.
    pub start: f32,
    /// MIDI number: 69 is the A of 440 Hz.
    pub pitch: f32,
    /// Seconds.
    pub length: f32,
    pub volume: f32,
    /// -1 is left, 1 is right.
    pub pan: f32,
    pub voice: Voice,
}

pub struct Sound {
    /// Left and right.
    pub samples: Vec<[f32; 2]>,
}

/// Plays the notes in a small room. `peak` is the loudest sample of the result.
pub fn render(notes: &[Note], peak: f32) -> Sound {
    let end = notes.iter().map(|note| note.start + note.length).fold(0.0, f32::max);
    let tail = 0.35;
    let mut samples = vec![[0.0; 2]; ((end + tail) * RATE as f32) as usize];
    for note in notes {
        play(note, &mut samples);
    }
    room(&mut samples);
    fade_out(&mut samples, tail);
    let loudest = samples.iter().flatten().fold(0.0_f32, |max, sample| max.max(sample.abs()));
    if loudest > 0.0 {
        samples.iter_mut().flatten().for_each(|sample| *sample *= peak / loudest);
    }
    Sound { samples }
}

fn play(note: &Note, samples: &mut [[f32; 2]]) {
    let frequency = 440.0 * 2_f32.powf((note.pitch - 69.0) / 12.0);
    let first = (note.start * RATE as f32) as usize;
    let count = (note.length * RATE as f32) as usize;
    // Equal power, so that a note is as loud at the side as in the middle.
    let angle = (note.pan.clamp(-1.0, 1.0) + 1.0) * TAU / 16.0;
    let (right, left) = angle.sin_cos();
    for (index, sample) in samples.iter_mut().skip(first).take(count).enumerate() {
        let time = index as f32 / RATE as f32;
        let phase = TAU * frequency * time;
        let part = time / note.length;
        let value = match note.voice {
            Voice::Mallet => {
                let attack = (time / 0.004).min(1.0);
                let decay = (-6.0 * part).exp() * (1.0 - part);
                let overtones = 0.28 * (phase * 2.0).sin() * (-14.0 * part).exp()
                    + 0.12 * (phase * 3.98).sin() * (-30.0 * part).exp();
                attack * decay * (phase.sin() + overtones)
            }
            Voice::Pad => {
                let swell = (part * std::f32::consts::PI).sin().powi(2);
                let slow = 1.0 + 0.0025 * (TAU * 0.4 * time).sin();
                0.5 * swell * ((phase * slow).sin() + (phase * 1.003).sin() + 0.2 * (phase * 2.0).sin())
            }
        } * note.volume;
        sample[0] += value * left;
        sample[1] += value * right;
    }
}

/// Echoes of different lengths left and right that lose their treble.
fn room(samples: &mut [[f32; 2]]) {
    for (side, delays) in [[1433, 2239, 3191], [1613, 2017, 3499]].into_iter().enumerate() {
        let dry: Vec<f32> = samples.iter().map(|sample| sample[side]).collect();
        for delay in delays {
            let mut line = vec![0.0; delay];
            let mut soft = 0.0;
            for (index, input) in dry.iter().enumerate() {
                let echo = line[index % delay];
                soft += 0.35 * (echo - soft);
                line[index % delay] = input + 0.62 * soft;
                samples[index][side] += 0.11 * echo;
            }
        }
    }
}

fn fade_out(samples: &mut [[f32; 2]], seconds: f32) {
    let count = ((seconds * RATE as f32) as usize).min(samples.len());
    for (index, sample) in samples.iter_mut().rev().take(count).enumerate() {
        let level = index as f32 / count as f32;
        sample.iter_mut().for_each(|value| *value *= level * level);
    }
}

impl Sound {
    /// The sound as a WAV file: 16 bits, stereo.
    pub fn to_wav(&self) -> Vec<u8> {
        let size = self.samples.len() as u32 * 4;
        let mut file = Vec::with_capacity(44 + size as usize);
        file.extend(b"RIFF");
        file.extend((36 + size).to_le_bytes());
        file.extend(b"WAVEfmt ");
        file.extend(16_u32.to_le_bytes());
        file.extend(1_u16.to_le_bytes());
        file.extend(2_u16.to_le_bytes());
        file.extend(RATE.to_le_bytes());
        file.extend((RATE * 4).to_le_bytes());
        file.extend(4_u16.to_le_bytes());
        file.extend(16_u16.to_le_bytes());
        file.extend(b"data");
        file.extend(size.to_le_bytes());
        for value in self.samples.iter().flatten() {
            file.extend(((value * 32767.0).round() as i16).to_le_bytes());
        }
        file
    }
}
