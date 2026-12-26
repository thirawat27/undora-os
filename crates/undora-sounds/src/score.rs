//! The sounds, written as notes. All of them use D major pentatonic (D E F# A B),
//! so any two that play at the same time fit together.

use crate::synth::{Note, Voice};

pub struct Piece {
    /// The name of the freedesktop.org sound naming specification, where there is one.
    pub name: &'static str,
    pub notes: Vec<Note>,
    pub peak: f32,
}

fn mallet(start: f32, pitch: f32, length: f32, volume: f32) -> Note {
    // Higher notes sit a little to the right, as on a real instrument.
    let pan = ((pitch - 74.0) / 24.0).clamp(-0.5, 0.5);
    Note { start, pitch, length, volume, pan, voice: Voice::Mallet }
}

fn pad(start: f32, pitch: f32, length: f32, volume: f32, pan: f32) -> Note {
    Note { start, pitch, length, volume, pan, voice: Voice::Pad }
}

pub fn pieces() -> Vec<Piece> {
    let piece = |name, peak, notes| Piece { name, notes, peak };
    vec![
        // Music: a figure that rises and stays open, and its answer that comes home.
        piece(
            "service-login",
            0.5,
            vec![
                pad(0.0, 50.0, 3.4, 0.5, 0.0),
                pad(0.2, 57.0, 3.2, 0.4, -0.5),
                pad(0.5, 66.0, 2.9, 0.25, 0.5),
                mallet(0.10, 74.0, 1.4, 0.8),
                mallet(0.38, 78.0, 1.4, 0.7),
                mallet(0.66, 81.0, 1.5, 0.8),
                mallet(1.08, 88.0, 2.2, 0.6),
                mallet(1.36, 86.0, 2.2, 0.5),
            ],
        ),
        piece(
            "service-logout",
            0.4,
            vec![
                pad(0.0, 50.0, 2.4, 0.5, 0.0),
                pad(0.0, 57.0, 2.2, 0.35, 0.4),
                mallet(0.05, 86.0, 1.2, 0.6),
                mallet(0.33, 81.0, 1.3, 0.6),
                mallet(0.61, 78.0, 1.4, 0.6),
                mallet(1.00, 74.0, 1.7, 0.7),
            ],
        ),
        // Short sounds: up means begun or gained, down means ended or lost.
        piece("message-new-instant", 0.35, vec![mallet(0.0, 81.0, 0.5, 0.8), mallet(0.09, 86.0, 0.7, 0.7)]),
        piece("dialog-information", 0.3, vec![mallet(0.0, 78.0, 0.7, 0.8)]),
        piece("dialog-warning", 0.35, vec![mallet(0.0, 76.0, 0.5, 0.8), mallet(0.16, 76.0, 0.7, 0.7)]),
        piece("dialog-error", 0.4, vec![mallet(0.0, 66.0, 0.5, 0.9), mallet(0.13, 59.0, 0.8, 0.9)]),
        piece(
            "complete",
            0.35,
            vec![mallet(0.0, 74.0, 0.5, 0.7), mallet(0.10, 81.0, 0.6, 0.7), mallet(0.20, 86.0, 0.9, 0.7)],
        ),
        piece("device-added", 0.3, vec![mallet(0.0, 69.0, 0.4, 0.8), mallet(0.10, 76.0, 0.6, 0.8)]),
        piece("device-removed", 0.3, vec![mallet(0.0, 76.0, 0.4, 0.8), mallet(0.10, 69.0, 0.6, 0.8)]),
        piece("audio-volume-change", 0.25, vec![mallet(0.0, 81.0, 0.18, 0.8)]),
        piece(
            "battery-low",
            0.4,
            vec![mallet(0.0, 74.0, 0.5, 0.8), mallet(0.18, 69.0, 0.5, 0.8), mallet(0.36, 64.0, 0.9, 0.8)],
        ),
        piece("bell", 0.25, vec![mallet(0.0, 74.0, 0.4, 0.8)]),
        // An AI waits for a decision: it rises like a question and does not end.
        piece(
            "dialog-question",
            0.38,
            vec![mallet(0.0, 74.0, 0.5, 0.7), mallet(0.14, 78.0, 0.5, 0.7), mallet(0.34, 83.0, 1.0, 0.8)],
        ),
    ]
}
