//! Development tool of Undora OS: builds the image, runs it and tests it.

mod arch;
mod checks;
mod image;
mod linux;
mod vm;
mod words;

use arch::Arch;
use std::process::ExitCode;

const USAGE: &str = "\
Usage: cargo undora <command> [amd64 | arm64]

  build         builds the image
  package       builds the packages, with which installed systems are updated
  release       builds the image for a USB stick: nobody gets in as root
  unit          runs the tests of the programs that need Linux
  run           boots the image in this terminal; changes are thrown away
  words         brings the files with translations up to date with the texts in the code
  test [name]   boots the image and checks it, or only the checks with this name

The last word is the architecture; without it, it is that of this computer.";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if let Ok(target) = std::env::var(image::LINKING) {
        return finish(image::link(&target, &arguments));
    }
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    // The words after `exec` belong to another program.
    finish(match arguments[..] {
        ["exec", program, ref rest @ ..] => linux::execute(program, rest),
        _ => arch::choose(&arguments).and_then(|(arch, words)| command(words, arch)),
    })
}

fn command(words: &[&str], arch: &'static Arch) -> Result<(), String> {
    match words {
        ["build"] => image::build(false, arch),
        ["package"] => image::package(arch),
        ["release"] => image::build(true, arch),
        ["words"] => words::update(),
        ["unit"] => image::unit_tests(arch),
        ["run"] => ready(arch).and_then(|paths| vm::run(&paths)),
        ["test"] => ready(arch).and_then(|paths| checks::run(&paths, "")),
        ["test", name] => ready(arch).and_then(|paths| checks::run(&paths, name)),
        _ => Err(USAGE.to_string()),
    }
}

fn finish(result: Result<(), String>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn ready(arch: &'static Arch) -> Result<image::Paths, String> {
    image::check_programs(arch)?;
    let paths = image::paths(arch)?;
    image::require_image(&paths)?;
    Ok(paths)
}
