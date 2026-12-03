// SPDX-License-Identifier: LGPL-2.1-or-later
// Copyright (c) 2026 Madis Väin

use std::ffi::CString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{CommandFactory, Parser};

mod ffi;

#[derive(Parser)]
#[command(
    name = "sonasober",
    about = "Check Estonian spelling, analyse words and generate word forms with Vabamorf",
    disable_version_flag = true
)]
struct Cli {
    /// Print the Vabamorf commit baked into the library and exit.
    #[arg(long)]
    version: bool,

    /// Dictionary path. Overrides VABAMORF_DICT and ./et.dct.
    #[arg(long)]
    dict: Option<String>,

    /// Print each word's lemma, part of speech and form instead of checking it.
    #[arg(long, conflicts_with = "forms")]
    analyze: bool,

    /// Print every form of each word's lemma (cases, or verb forms).
    #[arg(long)]
    forms: bool,

    /// With --forms: the singular genitive that picks one paradigm, such as palga.
    #[arg(long, requires = "forms")]
    hint: Option<String>,

    words: Vec<String>,
}

/// Vabamorf form codes, in the order a grammar table lists them.
const NOUN_FORMS: &[&str] = &[
    "sg n", "sg g", "sg p", "adt", "sg ill", "sg in", "sg el", "sg all", "sg ad", "sg abl",
    "sg tr", "sg ter", "sg es", "sg ab", "sg kom", "pl n", "pl g", "pl p", "pl ill", "pl in",
    "pl el", "pl all", "pl ad", "pl abl", "pl tr", "pl ter", "pl es", "pl ab", "pl kom",
];
const VERB_FORMS: &[&str] = &[
    "ma", "mas", "mast", "mata", "maks", "da", "des", "n", "d", "b", "me", "te", "vad", "sin", "s",
    "sime", "site", "sid", "ksin", "ks", "o", "ge", "gu", "nud", "tud", "takse", "ti", "tav", "v",
    "vat", "nuks", "tuks", "tagu", "neg o",
];

/// Form codes for a part of speech. Uninflected words have none.
fn forms_for(pos: &str) -> &'static [&'static str] {
    match pos {
        "V" => VERB_FORMS,
        "S" | "H" | "A" | "C" | "U" | "N" | "O" | "P" => NOUN_FORMS,
        _ => &[],
    }
}

struct DictionaryQuery<'a> {
    flag: Option<&'a Path>,
    env: Option<&'a str>,
    cwd_has_dictionary: bool,
    beside_executable: Option<&'a Path>,
}

fn resolve_dictionary(query: DictionaryQuery<'_>) -> Result<PathBuf, &'static str> {
    if let Some(path) = query.flag {
        return Ok(path.to_path_buf());
    }
    if let Some(value) = query.env.filter(|value| !value.is_empty()) {
        return Ok(PathBuf::from(value));
    }
    if query.cwd_has_dictionary {
        return Ok(PathBuf::from("et.dct"));
    }
    query
        .beside_executable
        .map(Path::to_path_buf)
        .ok_or("dictionary not found")
}

fn dictionary_beside_executable() -> Option<PathBuf> {
    let executable = std::env::current_exe().ok()?;
    let executable = std::fs::canonicalize(executable).ok()?;
    Some(executable.parent()?.join("et.dct"))
}

fn path_bytes(path: &Path) -> Result<CString, String> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        ffi::c_string(path.as_os_str().as_bytes())
            .map_err(|()| "dictionary path contains a NUL byte".to_string())
    }
    #[cfg(not(unix))]
    {
        let text = path
            .to_str()
            .ok_or_else(|| "dictionary path is not UTF-8".to_string())?;
        ffi::c_string(text.as_bytes())
            .map_err(|()| "dictionary path contains a NUL byte".to_string())
    }
}

fn check_word(speller: &ffi::Speller, word: &str) -> Result<(), ffi::CheckFailure> {
    let c_word = CString::new(word).map_err(|_| ffi::CheckFailure::Spell)?;
    if speller.spell(&c_word)? {
        println!("{word} -- OK");
        return Ok(());
    }
    let suggestions = speller.suggest(&c_word)?;
    print!("{word} -- Vigane, soovitan:");
    for suggestion in suggestions {
        print!(" {suggestion}");
    }
    println!();
    Ok(())
}

fn analyze_word(speller: &ffi::Speller, word: &str) -> Result<(), ffi::CheckFailure> {
    let c_word = CString::new(word).map_err(|_| ffi::CheckFailure::Analyze)?;
    let readings = speller.analyze(&c_word)?;
    if readings.is_empty() {
        println!("{word} -- tundmatu");
        return Ok(());
    }
    let readings: Vec<String> = readings
        .iter()
        .map(|r| format!("{} {} {}", r.lemma, r.pos, r.form))
        .collect();
    println!("{word} -- {}", readings.join("; "));
    Ok(())
}

fn print_forms(speller: &ffi::Speller, word: &str, hint: &str) -> Result<(), ffi::CheckFailure> {
    let c_word = CString::new(word).map_err(|_| ffi::CheckFailure::Analyze)?;
    let c_hint = CString::new(hint).map_err(|_| ffi::CheckFailure::Synthesize)?;
    let readings = speller.analyze(&c_word)?;
    if readings.is_empty() {
        println!("{word} -- tundmatu");
        return Ok(());
    }
    let mut lemmas: Vec<(String, String)> = Vec::new();
    for reading in &readings {
        let key = (reading.lemma.clone(), reading.pos.clone());
        if !forms_for(&key.1).is_empty() && !lemmas.contains(&key) {
            lemmas.push(key);
        }
    }
    if lemmas.is_empty() {
        let first = &readings[0];
        println!("{} {} -- muutumatu", first.lemma, first.pos);
        return Ok(());
    }
    for (lemma, pos) in lemmas {
        println!("{lemma} {pos}");
        let c_lemma = CString::new(lemma.as_str()).map_err(|_| ffi::CheckFailure::Synthesize)?;
        let c_pos = CString::new(pos.as_str()).map_err(|_| ffi::CheckFailure::Synthesize)?;
        for form in forms_for(&pos) {
            let c_form = CString::new(*form).map_err(|_| ffi::CheckFailure::Synthesize)?;
            let words = speller.synthesize(&c_lemma, &c_pos, &c_form, &c_hint)?;
            if !words.is_empty() {
                println!("  {form:<7} {}", words.join(", "));
            }
        }
    }
    Ok(())
}

fn run() -> ExitCode {
    let cli = Cli::parse();
    if cli.version {
        println!("{}", ffi::version());
        return ExitCode::SUCCESS;
    }
    if cli.words.is_empty() {
        Cli::command()
            .error(
                clap::error::ErrorKind::MissingRequiredArgument,
                "the following required arguments were not provided:\n  [WORD]...",
            )
            .exit();
    }

    let from_env = std::env::var("VABAMORF_DICT").ok();
    let beside = dictionary_beside_executable();
    let dictionary = match resolve_dictionary(DictionaryQuery {
        flag: cli.dict.as_deref().map(Path::new),
        env: from_env.as_deref(),
        cwd_has_dictionary: Path::new("et.dct").is_file(),
        beside_executable: beside.as_deref(),
    }) {
        Ok(path) => path,
        Err(message) => {
            eprintln!("sonasober: {message}");
            return ExitCode::from(1);
        }
    };

    let c_dictionary = match path_bytes(&dictionary) {
        Ok(path) => path,
        Err(message) => {
            eprintln!("sonasober: {message}");
            return ExitCode::from(1);
        }
    };
    let speller = match ffi::Speller::open(&c_dictionary) {
        Ok(speller) => speller,
        Err(message) => {
            eprintln!("sonasober: {message}");
            return ExitCode::from(1);
        }
    };

    let hint = cli.hint.as_deref().unwrap_or("");
    for word in &cli.words {
        let result = if cli.analyze {
            analyze_word(&speller, word)
        } else if cli.forms {
            print_forms(&speller, word, hint)
        } else {
            check_word(&speller, word)
        };
        if let Err(failure) = result {
            let verb = match failure {
                ffi::CheckFailure::Spell => "check",
                ffi::CheckFailure::Suggest => "suggest for",
                ffi::CheckFailure::Analyze => "analyze",
                ffi::CheckFailure::Synthesize => "generate forms for",
            };
            eprintln!("sonasober: cannot {verb} '{word}'");
            return ExitCode::from(1);
        }
    }
    ExitCode::SUCCESS
}

#[cfg(unix)]
unsafe extern "C" {
    fn signal(signum: std::ffi::c_int, handler: usize) -> usize;
}

fn main() -> ExitCode {
    // Rust ignores SIGPIPE, so `sonasober --forms x | head` would panic on a
    // closed pipe. Restore the default: the process ends quietly.
    #[cfg(unix)]
    unsafe {
        const SIGPIPE: std::ffi::c_int = 13;
        const SIG_DFL: usize = 0;
        signal(SIGPIPE, SIG_DFL);
    }
    run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flag_overrides_environment_and_cwd() {
        let path = resolve_dictionary(DictionaryQuery {
            flag: Some(Path::new("/given/et.dct")),
            env: Some("/env/et.dct"),
            cwd_has_dictionary: true,
            beside_executable: Some(Path::new("/beside/et.dct")),
        })
        .unwrap();
        assert_eq!(path, PathBuf::from("/given/et.dct"));
    }

    #[test]
    fn environment_overrides_cwd_when_nonempty() {
        let path = resolve_dictionary(DictionaryQuery {
            flag: None,
            env: Some("/env/et.dct"),
            cwd_has_dictionary: true,
            beside_executable: Some(Path::new("/beside/et.dct")),
        })
        .unwrap();
        assert_eq!(path, PathBuf::from("/env/et.dct"));
    }

    #[test]
    fn empty_environment_falls_through_to_cwd() {
        let path = resolve_dictionary(DictionaryQuery {
            flag: None,
            env: Some(""),
            cwd_has_dictionary: true,
            beside_executable: None,
        })
        .unwrap();
        assert_eq!(path, PathBuf::from("et.dct"));
    }

    #[test]
    fn beside_executable_is_the_fallback() {
        let path = resolve_dictionary(DictionaryQuery {
            flag: None,
            env: None,
            cwd_has_dictionary: false,
            beside_executable: Some(Path::new("/beside/et.dct")),
        })
        .unwrap();
        assert_eq!(path, PathBuf::from("/beside/et.dct"));
    }

    #[test]
    fn reading_strips_compound_markers_and_completes_verbs() {
        let noun = ffi::Reading::parse("raamatu_kogu\t0\t\tS\tadt").unwrap();
        assert_eq!(
            (noun.lemma.as_str(), noun.pos.as_str(), noun.form.as_str()),
            ("raamatukogu", "S", "adt")
        );
        let verb = ffi::Reading::parse("kirjuta\tsime\t\tV\tsime").unwrap();
        assert_eq!(verb.lemma, "kirjutama");
        assert!(ffi::Reading::parse("broken").is_none());
    }

    #[test]
    fn only_inflecting_words_have_forms() {
        assert_eq!(forms_for("V").first(), Some(&"ma"));
        assert_eq!(forms_for("S").len(), 29);
        assert!(forms_for("D").is_empty());
    }

    #[test]
    fn missing_everywhere_is_an_error() {
        let error = resolve_dictionary(DictionaryQuery {
            flag: None,
            env: Some(""),
            cwd_has_dictionary: false,
            beside_executable: None,
        })
        .unwrap_err();
        assert_eq!(error, "dictionary not found");
    }
}
