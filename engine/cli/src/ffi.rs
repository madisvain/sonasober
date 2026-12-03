// SPDX-License-Identifier: LGPL-2.1-or-later
// Copyright (c) 2026 Madis Väin

//! Calls into `libvabamorf.dylib`. The engine is not thread-safe, and
//! `Speller` must stay on the thread that opened it.

use std::ffi::{CStr, CString, c_char, c_int, c_void};

enum SpellerHandle {}

unsafe extern "C" {
    fn vm_open(dct_path_utf8: *const c_char, err_out: *mut *mut c_char) -> *mut SpellerHandle;
    fn vm_spell(speller: *mut SpellerHandle, word_utf8: *const c_char) -> c_int;
    fn vm_suggest(
        speller: *mut SpellerHandle,
        word_utf8: *const c_char,
        out: *mut *mut *mut c_char,
        count: *mut c_int,
    ) -> c_int;
    fn vm_analyze(
        speller: *mut SpellerHandle,
        word_utf8: *const c_char,
        out: *mut *mut *mut c_char,
        count: *mut c_int,
    ) -> c_int;
    fn vm_synthesize(
        speller: *mut SpellerHandle,
        lemma_utf8: *const c_char,
        pos_utf8: *const c_char,
        form_utf8: *const c_char,
        hint_utf8: *const c_char,
        out: *mut *mut *mut c_char,
        count: *mut c_int,
    ) -> c_int;
    fn vm_free_suggestions(list: *mut *mut c_char, count: c_int);
    fn vm_close(speller: *mut SpellerHandle);
    fn vm_version() -> *const c_char;
    fn free(ptr: *mut c_void);
}

pub struct Speller {
    // Raw pointer: the engine is not thread-safe, so this type stays !Send.
    handle: *mut SpellerHandle,
}

pub enum CheckFailure {
    Spell,
    Suggest,
    Analyze,
    Synthesize,
}

/// One morphological reading of a word.
#[derive(Debug, PartialEq)]
pub struct Reading {
    /// Dictionary form without compound markers. Verbs end in `ma`.
    pub lemma: String,
    /// One-letter part of speech, such as `S` or `V`.
    pub pos: String,
    /// Vabamorf form code, such as `sg ill`.
    pub form: String,
}

impl Reading {
    /// Parses a `vm_analyze` line: lemma, ending, clitic, part of speech, form.
    pub fn parse(line: &str) -> Option<Self> {
        let mut fields = line.split('\t');
        let root = fields.next()?;
        let (_ending, _clitic) = (fields.next()?, fields.next()?);
        let pos = fields.next()?.to_string();
        let form = fields.next()?.trim().to_string();
        let mut lemma: String = root.chars().filter(|c| *c != '_' && *c != '=').collect();
        if pos == "V" {
            lemma.push_str("ma");
        }
        Some(Self { lemma, pos, form })
    }
}

impl Speller {
    pub fn open(path: &CStr) -> Result<Self, String> {
        let mut error = std::ptr::null_mut();
        let handle = unsafe { vm_open(path.as_ptr(), &mut error) };
        if handle.is_null() {
            return Err(take_error(error));
        }
        if !error.is_null() {
            unsafe { free(error.cast()) };
        }
        Ok(Self { handle })
    }

    pub fn spell(&self, word: &CStr) -> Result<bool, CheckFailure> {
        match unsafe { vm_spell(self.handle, word.as_ptr()) } {
            1 => Ok(true),
            0 => Ok(false),
            _ => Err(CheckFailure::Spell),
        }
    }

    pub fn suggest(&self, word: &CStr) -> Result<Vec<String>, CheckFailure> {
        take_list(CheckFailure::Suggest, |out, count| unsafe {
            vm_suggest(self.handle, word.as_ptr(), out, count)
        })
    }

    pub fn analyze(&self, word: &CStr) -> Result<Vec<Reading>, CheckFailure> {
        let lines = take_list(CheckFailure::Analyze, |out, count| unsafe {
            vm_analyze(self.handle, word.as_ptr(), out, count)
        })?;
        let mut readings: Vec<Reading> = Vec::new();
        for reading in lines.iter().filter_map(|line| Reading::parse(line)) {
            if !readings.contains(&reading) {
                readings.push(reading);
            }
        }
        Ok(readings)
    }

    /// The forms of `lemma` for one form code. Empty `hint` keeps every paradigm.
    pub fn synthesize(
        &self,
        lemma: &CStr,
        pos: &CStr,
        form: &CStr,
        hint: &CStr,
    ) -> Result<Vec<String>, CheckFailure> {
        let words = take_list(CheckFailure::Synthesize, |out, count| unsafe {
            vm_synthesize(
                self.handle,
                lemma.as_ptr(),
                pos.as_ptr(),
                form.as_ptr(),
                hint.as_ptr(),
                out,
                count,
            )
        })?;
        let mut unique: Vec<String> = Vec::new();
        for word in words {
            if !unique.contains(&word) {
                unique.push(word);
            }
        }
        Ok(unique)
    }
}

impl Drop for Speller {
    fn drop(&mut self) {
        unsafe { vm_close(self.handle) };
    }
}

pub fn version() -> String {
    unsafe { CStr::from_ptr(vm_version()) }
        .to_string_lossy()
        .into_owned()
}

pub fn c_string(bytes: &[u8]) -> Result<CString, ()> {
    CString::new(bytes).map_err(|_| ())
}

/// Runs a call that writes a string list, copies it, and frees it.
fn take_list(
    failure: CheckFailure,
    call: impl FnOnce(*mut *mut *mut c_char, *mut c_int) -> c_int,
) -> Result<Vec<String>, CheckFailure> {
    let mut out = std::ptr::null_mut();
    let mut count = 0;
    if call(&mut out, &mut count) < 0 {
        return Err(failure);
    }
    let list = if out.is_null() || count <= 0 {
        Vec::new()
    } else {
        let pointers = unsafe { std::slice::from_raw_parts(out, count as usize) };
        pointers
            .iter()
            .map(|pointer| {
                if pointer.is_null() {
                    String::new()
                } else {
                    unsafe { CStr::from_ptr(*pointer) }
                        .to_string_lossy()
                        .into_owned()
                }
            })
            .collect()
    };
    unsafe { vm_free_suggestions(out, count) };
    Ok(list)
}

fn take_error(error: *mut c_char) -> String {
    if error.is_null() {
        return "cannot open dictionary".to_string();
    }
    let message = unsafe { CStr::from_ptr(error) }
        .to_string_lossy()
        .into_owned();
    unsafe { free(error.cast()) };
    message
}
