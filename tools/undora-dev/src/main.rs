//! Development tool of Undora OS: builds the image, runs it and tests it.

mod checks;
mod image;
mod linux;
mod vm;

use std::process::ExitCode;

const USAGE: &str = "\
Usage: cargo undora <command>

  build         builds the image
  package       builds the package `undora`, with which installed systems are updated
  release       builds the image for a USB stick: nobody gets in as root
  unit          runs the tests of the programs that need Linux
  run           boots the image in this terminal; changes are thrown away
  test [name]   boots the image and checks it, or only the checks with this name";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if std::env::var_os(image::LINKING).is_some() {
        return finish(image::link(&arguments));
    }
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let result = match arguments[..] {
        ["build"] => image::build(false),
        ["package"] => image::package(),
        ["release"] => image::build(true),
        ["unit"] => image::unit_tests(),
        ["exec", program, ref rest @ ..] => linux::execute(program, rest),
        ["run"] => ready().and_then(|paths| vm::run(&paths)),
        ["test"] => ready().and_then(|paths| checks::run(&paths, "")),
        ["test", name] => ready().and_then(|paths| checks::run(&paths, name)),
        _ => Err(USAGE.to_string()),
    };
    finish(result)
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

fn ready() -> Result<image::Paths, String> {
    image::check_programs()?;
    let paths = image::paths()?;
    image::require_image(&paths)?;
    Ok(paths)
}
