//! Writes the Undora sound theme into a folder.

mod score;
mod synth;

use std::path::Path;
use std::process::ExitCode;

const THEME: &str = "[Sound Theme]
Name=Undora
Comment=The sounds of Undora OS
Directories=stereo

[stereo]
OutputProfile=stereo
";

fn main() -> ExitCode {
    let Some(folder) = std::env::args().nth(1) else {
        eprintln!("Usage: undora-sounds <folder>");
        return ExitCode::FAILURE;
    };
    match write(Path::new(&folder)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("cannot write the sounds to {folder}: {error}");
            ExitCode::FAILURE
        }
    }
}

fn write(folder: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(folder.join("stereo"))?;
    std::fs::write(folder.join("index.theme"), THEME)?;
    for piece in score::pieces() {
        let sound = synth::render(&piece.notes, piece.peak);
        std::fs::write(folder.join("stereo").join(format!("{}.wav", piece.name)), sound.to_wav())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_are_clean_and_short() {
        for piece in score::pieces() {
            let sound = synth::render(&piece.notes, piece.peak);
            let name = piece.name;
            let seconds = sound.samples.len() as f32 / synth::RATE as f32;
            let limit = if name.starts_with("service-") { 4.5 } else { 1.8 };
            assert!(seconds <= limit, "{name} takes {seconds} s");
            let samples: Vec<f32> = sound.samples.iter().flatten().copied().collect();
            assert!(
                samples.iter().all(|value| value.is_finite() && value.abs() <= piece.peak + 1e-4),
                "{name}"
            );
            // A jump at either end would be heard as a click.
            assert!(samples[0].abs() < 0.01 && samples[samples.len() - 1].abs() < 0.001, "{name}");
            let average = samples.iter().sum::<f32>() / samples.len() as f32;
            assert!(average.abs() < 0.01, "{name} is off centre by {average}");
        }
    }

    #[test]
    fn a_wav_file_says_its_true_size() {
        let piece = &score::pieces()[2];
        let file = synth::render(&piece.notes, piece.peak).to_wav();
        assert_eq!(&file[..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(file[4..8].try_into().unwrap()) as usize, file.len() - 8);
        assert_eq!(u32::from_le_bytes(file[40..44].try_into().unwrap()) as usize, file.len() - 44);
    }
}
